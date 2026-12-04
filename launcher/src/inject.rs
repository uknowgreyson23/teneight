//! Linking our mods into the running game.
//!
//! Same approach as Z-ROX's own injector (third_party/zrox, crates/zrox-inject): link the mods
//! into a copy of the game file in memory with zrox-patch, then write the new section into the
//! game process next to its image and patch the one hook site, with the game's threads paused.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, GetThreadContext, ReadProcessMemory, WriteProcessMemory, CONTEXT, CONTEXT_CONTROL_AMD64,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualProtectEx, VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_FREE, MEM_RESERVE,
    PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessId, OpenProcess, OpenThread, ResumeThread, SuspendThread, PROCESS_ALL_ACCESS, THREAD_GET_CONTEXT,
    THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};
use zrox_layout::game::SUPPORTED;
use zrox_patch::pe::Pe;

use crate::kit;

const SECTION: &str = ".zrox";

/// The game, found in some process.
pub struct Game {
    pub pid: u32,
    process: HANDLE,
    base: usize,
}

impl Drop for Game {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.process) };
    }
}

struct Link {
    image_base: u64,
    size_of_image: u32,
    section_rva: u32,
    section: Vec<u8>,
    relocs: Vec<u32>,
    hook_site: u32,
    hook_old: Vec<u8>,
    hook_new: Vec<u8>,
}

/// Looks for the game once. `None` while it isn't running.
pub fn find_game() -> Option<Game> {
    let me = std::process::id();
    let mut list = processes();
    list.retain(|(pid, _)| *pid != me && *pid > 4);
    // The runtimes first (VIctory, Darner, mandy's leonida.exe); then everything else.
    list.sort_by_key(|(_, name)| {
        let n = name.to_ascii_lowercase();
        !(n.contains("victory") || n.contains("darner") || n.contains("leonida"))
    });
    for (pid, _) in list {
        let p = unsafe { OpenProcess(PROCESS_ALL_ACCESS, 0, pid) };
        if p.is_null() {
            continue;
        }
        if let Some(base) = find_image(p, SUPPORTED.timestamp, SUPPORTED.size_of_image) {
            return Some(Game { pid, process: p, base });
        }
        unsafe { CloseHandle(p) };
    }
    None
}

/// Puts the officer in. `say` gets short progress lines for the window.
pub fn go_on_duty(game: &Game, say: &dyn Fn(&str)) -> Result<(), String> {
    let exe = game_file(game).ok_or("can't tell which game file is running")?;
    let mods = kit::everything()?;
    say(&format!("Linking {} mod(s)...", mods.len()));
    let first = link(&exe, &mods, None)?;
    let at = place(game, &first)?;
    let rva = (at - game.base) as u32;
    let link = if rva == first.section_rva { first } else { link(&exe, &mods, Some(rva))? };
    write_section(game, &link)?;
    say("Hooking in...");
    hook(game, &link)
}

fn game_file(game: &Game) -> Option<PathBuf> {
    if let Some(p) = from_command_line(game.process) {
        return Some(p);
    }
    let guess = kit::game_dir()?.join("game_scarlett_master.exe");
    zrox_patch::find::validate_game(&guess).is_ok().then_some(guess)
}

fn link(exe_path: &Path, mods: &[zrox_patch::mods::ModFile], section_rva: Option<u32>) -> Result<Link, String> {
    let inputs: Vec<_> = mods.iter().map(|m| m.input()).collect();
    let exe = std::fs::read(exe_path).map_err(|e| format!("can't read {}: {e}", exe_path.display()))?;
    let (out, report) = zrox_patch::patch_mods_at(&exe, &inputs, &SUPPORTED, section_rva).map_err(|e| e.0)?;
    let pe = Pe::parse(&exe).map_err(|e| e.0)?;
    let out_pe = Pe::parse(&out).map_err(|e| e.0)?;
    let sec = out_pe
        .sections
        .iter()
        .find(|s| s.name() == SECTION)
        .ok_or("the linked file has no .zrox section")?;
    let raw = out
        .get(sec.raw_offset as usize..(sec.raw_offset + sec.raw_size) as usize)
        .ok_or("the .zrox section runs past the end of the file")?;
    let mut section = raw.to_vec();
    section.resize(sec.virtual_size.max(sec.raw_size) as usize, 0);
    let hook_len = report.trampoline.map_or(5, |t| (t.relocated as usize).max(5));
    let hook_old = pe.bytes(&exe, report.hook_site, hook_len).map_err(|e| e.0)?.to_vec();
    let hook_new = out_pe.bytes(&out, report.hook_site, hook_len).map_err(|e| e.0)?.to_vec();
    Ok(Link {
        image_base: pe.image_base,
        size_of_image: pe.size_of_image,
        section_rva: sec.virtual_address,
        section,
        relocs: report.new_relocs,
        hook_site: report.hook_site,
        hook_old,
        hook_new,
    })
}

/// New memory comes at 64 KiB steps: the first free stretch past the image that fits the
/// section and is still close enough for the game's 32-bit jumps.
fn place(game: &Game, link: &Link) -> Result<usize, String> {
    const GRAIN: usize = 0x1_0000;
    let size = link.section.len();
    let mut at = (game.base + link.section_rva as usize).next_multiple_of(GRAIN);
    let limit = game.base + 0x6000_0000;
    while at + size < limit {
        let Some(m) = query(game.process, at) else { break };
        let end = m.BaseAddress as usize + m.RegionSize;
        if m.State == MEM_FREE && end >= at + size {
            return Ok(at);
        }
        at = end.next_multiple_of(GRAIN);
    }
    Err("no free memory near the game; nothing was changed".into())
}

fn write_section(game: &Game, link: &Link) -> Result<(), String> {
    let site = game.base + link.hook_site as usize;
    let now = read(game.process, site, link.hook_new.len()).ok_or("can't read the game's code")?;
    if now != link.hook_old {
        // Something already hooked here (Z-ROX, or TenEight from an earlier click): a jump out of
        // the image. We take the hook over; the old copy stays in memory, no longer called.
        let jump_out = now.first() == Some(&0xE9) && {
            let rel = i32::from_le_bytes(now[1..5].try_into().unwrap()) as i64;
            let to = (site as i64 + 5 + rel) as usize;
            to >= game.base + link.size_of_image as usize
        };
        if !jump_out {
            return Err("the game's code isn't what this version should have; nothing was changed".into());
        }
    }
    let at = game.base + link.section_rva as usize;
    let mut section = link.section.clone();
    let delta = (game.base as u64).wrapping_sub(link.image_base);
    for &r in &link.relocs {
        let o = (r - link.section_rva) as usize;
        let v = u64::from_le_bytes(section[o..o + 8].try_into().unwrap());
        section[o..o + 8].copy_from_slice(&v.wrapping_add(delta).to_le_bytes());
    }
    let got = unsafe {
        VirtualAllocEx(game.process, at as *const c_void, section.len(), MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE)
    };
    if got as usize != at {
        return Err(format!("couldn't get memory at {at:#x} in the game; nothing was changed"));
    }
    if !write(game.process, at, &section) {
        return Err("couldn't write the mods into the game".into());
    }
    Ok(())
}

/// Writes the hook with every game thread paused and none of them inside the bytes it changes.
fn hook(game: &Game, link: &Link) -> Result<(), String> {
    let site = game.base + link.hook_site as usize;
    let pid = unsafe { GetProcessId(game.process) };
    let len = link.hook_new.len();
    let give_up = Instant::now() + Duration::from_secs(10);
    loop {
        let threads = suspend_all(pid);
        let inside = threads.iter().any(|&t| rip(t).is_some_and(|r| r > site && r < site + len));
        if !inside {
            let mut old = 0u32;
            let ok = unsafe { VirtualProtectEx(game.process, site as *const c_void, len, PAGE_EXECUTE_READWRITE, &mut old) != 0 }
                && write(game.process, site, &link.hook_new);
            unsafe {
                let mut tmp = 0u32;
                if old != 0 {
                    VirtualProtectEx(game.process, site as *const c_void, len, old, &mut tmp);
                }
                FlushInstructionCache(game.process, site as *const c_void, len);
            }
            resume_all(threads);
            return if ok { Ok(()) } else { Err("couldn't write the hook".into()) };
        }
        resume_all(threads);
        if Instant::now() > give_up {
            return Err("a game thread kept sitting in the hooked code; try again".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn read(process: HANDLE, at: usize, len: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let mut got = 0usize;
    let ok = unsafe { ReadProcessMemory(process, at as *const c_void, buf.as_mut_ptr().cast(), len, &mut got) };
    (ok != 0 && got == len).then_some(buf)
}

fn write(process: HANDLE, at: usize, data: &[u8]) -> bool {
    let mut put = 0usize;
    let ok = unsafe { WriteProcessMemory(process, at as *const c_void, data.as_ptr().cast(), data.len(), &mut put) };
    ok != 0 && put == data.len()
}

fn query(process: HANDLE, at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let n = unsafe { VirtualQueryEx(process, at as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
    (n != 0).then_some(m)
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap()))
}

fn find_image(process: HANDLE, timestamp: u32, size_of_image: u32) -> Option<usize> {
    let mut at = 0usize;
    while let Some(m) = query(process, at) {
        let base = m.BaseAddress as usize;
        let readable = m.State == MEM_COMMIT && m.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0 && m.Protect != 0;
        if readable && m.AllocationBase as usize == base && m.RegionSize >= 0x1000 {
            if let Some(h) = read(process, base, 0x400) {
                let nt = u32_at(&h, 0x3C) as usize;
                if h.starts_with(b"MZ")
                    && h.get(nt..nt + 4) == Some(b"PE\0\0".as_slice())
                    && u32_at(&h, nt + 8) == timestamp
                    && u32_at(&h, nt + 24 + 56) == size_of_image
                {
                    return Some(base);
                }
            }
        }
        let next = base.wrapping_add(m.RegionSize);
        if next <= at {
            break;
        }
        at = next;
    }
    None
}

fn command_line(process: HANDLE) -> Option<String> {
    type Query = unsafe extern "system" fn(HANDLE, u32, *mut c_void, u32, *mut u32) -> i32;
    let query: Query = unsafe {
        let ntdll = GetModuleHandleW(windows_sys::core::w!("ntdll.dll"));
        core::mem::transmute(GetProcAddress(ntdll, c"NtQueryInformationProcess".as_ptr().cast())?)
    };
    let mut buf = vec![0u64; 8192];
    let mut got = 0u32;
    // Class 60 = ProcessCommandLineInformation: a UNICODE_STRING pointing into `buf`.
    let status = unsafe { query(process, 60, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut got) };
    if status < 0 {
        return None;
    }
    let bytes: &[u8] = unsafe { core::slice::from_raw_parts(buf.as_ptr().cast(), buf.len() * 8) };
    let len = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
    let ptr = u64::from_le_bytes(bytes[8..16].try_into().ok()?) as usize;
    let start = ptr.checked_sub(buf.as_ptr() as usize)?;
    let text = bytes.get(start..start + len)?;
    let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&wide))
}

/// The game file named on the runtime's command line (`victory.exe play <game.exe> ...`).
fn from_command_line(process: HANDLE) -> Option<PathBuf> {
    let line = command_line(process)?;
    let mut args = Vec::new();
    let (mut cur, mut quoted) = (String::new(), false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' | '\t' if !quoted => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args.into_iter()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_absolute())
        .find(|p| zrox_patch::find::validate_game(p).is_ok())
}

fn processes() -> Vec<(u32, String)> {
    let mut all = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return all;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            all.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    all
}

fn suspend_all(pid: u32) -> Vec<HANDLE> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snap, &mut e);
        while ok != 0 {
            if e.th32OwnerProcessID == pid {
                let t = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, e.th32ThreadID);
                if !t.is_null() {
                    if SuspendThread(t) != u32::MAX {
                        out.push(t);
                    } else {
                        CloseHandle(t);
                    }
                }
            }
            ok = Thread32Next(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

fn resume_all(threads: Vec<HANDLE>) {
    for t in threads {
        unsafe {
            ResumeThread(t);
            CloseHandle(t);
        }
    }
}

fn rip(thread: HANDLE) -> Option<usize> {
    let mut c: CONTEXT = unsafe { std::mem::zeroed() };
    c.ContextFlags = CONTEXT_CONTROL_AMD64;
    (unsafe { GetThreadContext(thread, &mut c) } != 0).then_some(c.Rip as usize)
}
