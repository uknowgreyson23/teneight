//! The setup window: a page at a time, on the same sheet as the launcher. Welcome, the game
//! folder, the mods folder, extras, a last look, then the install with each step ticked off. Run
//! with --uninstall it asks whether to keep your things and takes TenEight out instead.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, InvalidateRect, LineTo, MoveToEx, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, UpdateWindow, DT_CENTER, DT_LEFT, DT_PATH_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
    HBRUSH, HDC, HFONT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::Shell::{SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::install::{self, Plan, Step};
use crate::sheet::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    Game,
    Mods,
    Extras,
    Ready,
    Work,
    Remove,
    Removed,
}

const ID_BACK: usize = 101;
const ID_NEXT: usize = 102;
const ID_CANCEL: usize = 103;
const ID_GAME: usize = 201;
const ID_MODS: usize = 202;
const ID_TEX: usize = 203;
const ID_BROWSE_GAME: usize = 211;
const ID_BROWSE_MODS: usize = 212;
const ID_BROWSE_TEX: usize = 213;
const ID_MAKE: usize = 221;
const ID_CHOOSE: usize = 222;
const ID_DESKTOP: usize = 231;
const ID_START: usize = 232;
const ID_CARDS: usize = 233;
const ID_LAUNCH: usize = 234;
const ID_KEEP: usize = 235;
const ID_CAD: usize = 236;

const WM_PROGRESS: u32 = WM_APP + 2;
const EN_CHANGED: usize = 0x0300;

const W: i32 = 720;
const H: i32 = 504;
const BAND: i32 = 90;
const NAV: i32 = 438;

/// Where each control sits (96-dpi pixels) and on which pages.
const CONTROLS: &[(usize, R, &[Page])] = &[
    (ID_CANCEL, r(28, 460, 120, 484), &[Page::Welcome, Page::Game, Page::Mods, Page::Extras, Page::Ready, Page::Remove]),
    (ID_BACK, r(436, 454, 556, 490), &[Page::Game, Page::Mods, Page::Extras, Page::Ready, Page::Work]),
    (ID_NEXT, r(572, 454, 692, 490), &[Page::Welcome, Page::Game, Page::Mods, Page::Extras, Page::Ready, Page::Work, Page::Remove, Page::Removed]),
    (ID_GAME, r(28, 202, 560, 226), &[Page::Game]),
    (ID_BROWSE_GAME, r(576, 198, 692, 232), &[Page::Game]),
    (ID_MAKE, r(28, 172, 692, 198), &[Page::Mods]),
    (ID_CHOOSE, r(28, 234, 692, 260), &[Page::Mods]),
    (ID_MODS, r(58, 268, 560, 292), &[Page::Mods]),
    (ID_BROWSE_MODS, r(576, 264, 692, 298), &[Page::Mods]),
    (ID_DESKTOP, r(28, 138, 692, 164), &[Page::Extras]),
    (ID_START, r(28, 170, 692, 196), &[Page::Extras]),
    (ID_CARDS, r(28, 214, 692, 240), &[Page::Extras]),
    (ID_TEX, r(58, 304, 560, 328), &[Page::Extras]),
    (ID_BROWSE_TEX, r(576, 300, 692, 334), &[Page::Extras]),
    (ID_LAUNCH, r(28, 398, 692, 424), &[]),
    (ID_CAD, r(28, 372, 692, 398), &[Page::Extras]),
    (ID_KEEP, r(28, 262, 692, 288), &[Page::Remove]),
];

#[derive(Clone)]
enum State {
    Waiting,
    Running,
    Done(String),
    Failed(String),
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);
static PROGRESS: Mutex<Vec<(Step, State)>> = Mutex::new(Vec::new());

struct Ui {
    page: Page,
    choose_mods: bool,
    desktop: bool,
    start_menu: bool,
    cards: bool,
    /// Spillman CAD, if it's installed, and whether to link it.
    cad: Option<PathBuf>,
    link_cad: bool,
    launch: bool,
    keep: bool,
    paper: HBRUSH,
    font: HFONT,
    /// What's being installed (from the Ready page on).
    plan: Option<Plan>,
    /// The install being taken out (--uninstall).
    remove_dir: Option<PathBuf>,
    removed: Option<Result<(), String>>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|u| u.try_borrow_mut().ok()?.as_mut().map(f))
}

fn window() -> HWND {
    WINDOW.load(Ordering::Relaxed) as HWND
}

fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(window(), id as i32) }
}

fn field(id: usize) -> String {
    unsafe {
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(item(id), buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().trim_matches('"').to_string()
    }
}

fn set_field(id: usize, s: &str) {
    unsafe { SetWindowTextW(item(id), wide(s).as_ptr()) };
}

fn page() -> Page {
    with(|u| u.page).unwrap_or(Page::Welcome)
}

fn game() -> PathBuf {
    PathBuf::from(field(ID_GAME))
}

fn mods() -> PathBuf {
    if with(|u| u.choose_mods).unwrap_or(false) {
        PathBuf::from(field(ID_MODS))
    } else {
        game().join("mods")
    }
}

fn textures() -> PathBuf {
    PathBuf::from(field(ID_TEX))
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.display().to_string().trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

pub fn run(uninstall: bool) {
    init_scale();
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("TenEightSetup");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1 as _),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = wide(if uninstall { "Remove TenEight" } else { concat!("TenEight Setup v", env!("CARGO_PKG_VERSION")) });
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = RECT { left: 0, top: 0, right: sc(W), bottom: sc(H) };
        AdjustWindowRectEx(&mut frame, style, 0, 0);
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            (GetSystemMetrics(SM_CXSCREEN) - w) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - h) / 2,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        WINDOW.store(hwnd as isize, Ordering::Relaxed);

        let font = font(BODY, 16, 400, false);
        for &(id, at, _) in CONTROLS {
            let a = px(at);
            let edit = matches!(id, ID_GAME | ID_MODS | ID_TEX);
            let style = if edit { WS_TABSTOP | ES_AUTOHSCROLL as u32 } else { BS_OWNERDRAW as u32 | WS_TABSTOP };
            let c = CreateWindowExW(
                0,
                wide(if edit { "EDIT" } else { "BUTTON" }).as_ptr(),
                std::ptr::null(),
                WS_CHILD | style,
                a.left,
                a.top,
                a.right - a.left,
                a.bottom - a.top,
                hwnd,
                id as _,
                instance,
                std::ptr::null(),
            );
            if edit {
                SendMessageW(c, WM_SETFONT, font as usize, 0);
            }
        }

        let remove_dir = if uninstall { install::installed().or_else(here) } else { None };
        UI.with(|u| {
            *u.borrow_mut() = Some(Ui {
                page: if uninstall { Page::Remove } else { Page::Welcome },
                choose_mods: false,
                desktop: true,
                start_menu: true,
                cards: false,
                cad: install::spillman_cad(),
                link_cad: true,
                launch: true,
                keep: true,
                paper: CreateSolidBrush(PAPER),
                font,
                plan: None,
                remove_dir,
                removed: None,
            })
        });
        if let Some(g) = install::guess_game() {
            set_field(ID_GAME, &g.display().to_string());
        }
        refresh();
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// The install setup was started from, when it's the copy in a TenEight folder.
fn here() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    dir.join("TenEight.exe").is_file().then_some(dir)
}

/// Whether Next can be pressed on this page as it's filled in.
fn can_go_on(p: Page) -> bool {
    match p {
        Page::Game => install::is_game(&game()),
        Page::Mods => !field(ID_MODS).is_empty() || !with(|u| u.choose_mods).unwrap_or(false),
        Page::Extras => !with(|u| u.cards).unwrap_or(false) || textures().is_dir(),
        Page::Work => !RUNNING.load(Ordering::Relaxed),
        Page::Remove => with(|u| u.remove_dir.is_some()).unwrap_or(false),
        _ => true,
    }
}

/// Shows the page's controls, sets what can be pressed, and draws it all again.
fn refresh() {
    let p = page();
    let ok = !RUNNING.load(Ordering::Relaxed) && !FAILED.load(Ordering::Relaxed) && !PROGRESS.lock().unwrap().is_empty();
    let (choose, cards) = with(|u| (u.choose_mods, u.cards)).unwrap_or((false, false));
    let has_cad = with(|u| u.cad.is_some()).unwrap_or(false);
    unsafe {
        for &(id, _, pages) in CONTROLS {
            let mut show = pages.contains(&p);
            if id == ID_CAD {
                show = show && has_cad;
            }
            if id == ID_LAUNCH {
                show = p == Page::Work && ok;
            }
            if id == ID_BACK && p == Page::Work {
                show = FAILED.load(Ordering::Relaxed) && !RUNNING.load(Ordering::Relaxed);
            }
            ShowWindow(item(id), if show { SW_SHOW } else { SW_HIDE });
        }
        EnableWindow(item(ID_MODS), choose as i32);
        EnableWindow(item(ID_BROWSE_MODS), choose as i32);
        EnableWindow(item(ID_TEX), cards as i32);
        EnableWindow(item(ID_BROWSE_TEX), cards as i32);
        EnableWindow(item(ID_NEXT), can_go_on(p) as i32);
        InvalidateRect(window(), std::ptr::null(), 0);
        for &(id, _, _) in CONTROLS {
            InvalidateRect(item(id), std::ptr::null(), 0);
        }
    }
}

fn go(p: Page) {
    with(|u| u.page = p);
    refresh();
}

fn next_label(p: Page) -> &'static str {
    match p {
        Page::Ready => "Install",
        Page::Work if RUNNING.load(Ordering::Relaxed) => "Installing...",
        Page::Work if FAILED.load(Ordering::Relaxed) => "Try again",
        Page::Work => "Finish",
        Page::Remove => "Remove",
        Page::Removed => "Close",
        _ => "Next",
    }
}

fn next() {
    match page() {
        Page::Welcome => go(Page::Game),
        Page::Game => {
            if field(ID_MODS).is_empty() {
                set_field(ID_MODS, &game().join("mods").display().to_string());
            }
            go(Page::Mods)
        }
        Page::Mods => go(Page::Extras),
        Page::Extras => {
            let (desktop, start_menu, cards) = with(|u| (u.desktop, u.start_menu, u.cards)).unwrap_or_default();
            let link_cad = with(|u| u.cad.clone().filter(|_| u.link_cad)).flatten();
            let plan = Plan { mods: mods(), desktop, start_menu, textures: cards.then(textures), link_cad };
            with(|u| u.plan = Some(plan));
            go(Page::Ready)
        }
        Page::Ready => start_install(),
        Page::Work if FAILED.load(Ordering::Relaxed) => start_install(),
        Page::Work => {
            let (launch, plan) = with(|u| (u.launch, u.plan.clone())).unwrap_or((false, None));
            if let (true, Some(plan)) = (launch, plan) {
                let dest = plan.dest();
                let _ = std::process::Command::new(dest.join("TenEight.exe")).current_dir(&dest).spawn();
            }
            unsafe { DestroyWindow(window()) };
        }
        Page::Remove => {
            let (dir, keep) = with(|u| (u.remove_dir.clone(), u.keep)).unwrap_or((None, true));
            let result = match dir {
                Some(d) => install::uninstall(&d, keep),
                None => Err("Setup can't find TenEight.".into()),
            };
            with(|u| u.removed = Some(result));
            go(Page::Removed)
        }
        Page::Removed => unsafe {
            DestroyWindow(window());
        },
    }
}

fn back() {
    let p = match page() {
        Page::Game => Page::Welcome,
        Page::Mods => Page::Game,
        Page::Extras => Page::Mods,
        Page::Ready => Page::Extras,
        // After a failed install: back to the last look, to change something and try again.
        Page::Work => {
            PROGRESS.lock().unwrap().clear();
            FAILED.store(false, Ordering::Relaxed);
            Page::Ready
        }
        p => p,
    };
    go(p);
}

fn start_install() {
    let Some(plan) = with(|u| u.plan.clone()).flatten() else { return };
    let steps = plan.steps();
    *PROGRESS.lock().unwrap() = steps.iter().map(|s| (*s, State::Waiting)).collect();
    RUNNING.store(true, Ordering::Relaxed);
    FAILED.store(false, Ordering::Relaxed);
    go(Page::Work);
    std::thread::spawn(move || {
        let post = || unsafe {
            PostMessageW(window(), WM_PROGRESS, 0, 0);
        };
        let mut failed = false;
        for (i, step) in steps.iter().enumerate() {
            PROGRESS.lock().unwrap()[i].1 = State::Running;
            post();
            let state = match plan.run(*step) {
                Ok(note) => State::Done(note),
                Err(e) => {
                    failed = true;
                    State::Failed(e)
                }
            };
            PROGRESS.lock().unwrap()[i].1 = state;
            if failed {
                break;
            }
        }
        FAILED.store(failed, Ordering::Relaxed);
        RUNNING.store(false, Ordering::Relaxed);
        post();
    });
}

/// Picks a folder, starting at `start`.
unsafe fn browse(title: &str, start: &str) -> Option<String> {
    let mut name = [0u16; 260];
    let title = wide(title);
    let start_w = wide(start);
    let bi = BROWSEINFOW {
        hwndOwner: window(),
        pidlRoot: std::ptr::null_mut(),
        pszDisplayName: name.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: Some(browse_start),
        lParam: if Path::new(start).is_dir() { start_w.as_ptr() as LPARAM } else { 0 },
        iImage: 0,
    };
    let pidl = SHBrowseForFolderW(&bi);
    if pidl.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let ok = SHGetPathFromIDListW(pidl, path.as_mut_ptr());
    CoTaskMemFree(pidl as *const c_void);
    if ok == 0 {
        return None;
    }
    let len = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    Some(String::from_utf16_lossy(&path[..len]))
}

/// Opens the folder picker where the field already points.
unsafe extern "system" fn browse_start(hwnd: HWND, msg: u32, _: LPARAM, data: LPARAM) -> i32 {
    // BFFM_INITIALIZED, then BFFM_SETSELECTIONW.
    if msg == 1 && data != 0 {
        SendMessageW(hwnd, WM_USER + 103, 1, data);
    }
    0
}

unsafe fn body(dc: HDC, s: &str, at: R, color: u32) {
    text(dc, s, px(at), ty(BODY, 15, 400, color, DT_LEFT | DT_WORDBREAK));
}

unsafe fn small(dc: HDC, s: &str, at: R, color: u32) {
    text(dc, s, px(at), ty(BODY, 14, 400, color, DT_LEFT | DT_WORDBREAK));
}

/// One line that shortens a long path in the middle.
unsafe fn path_line(dc: HDC, s: &str, at: R, size: i32, color: u32) {
    text(dc, s, px(at), ty(BODY, size, 400, color, DT_LEFT | DT_SINGLELINE | DT_PATH_ELLIPSIS));
}

unsafe fn underline(dc: HDC, at: R) {
    fill(dc, &px(r(at.l, at.b + 3, at.r, at.b + 4)), LINE);
}

fn rect_of(id: usize) -> R {
    CONTROLS.iter().find(|c| c.0 == id).map_or(r(0, 0, 0, 0), |c| c.1)
}

unsafe fn draw_page(dc: HDC) {
    let p = page();
    let step = match p {
        Page::Game => "   step 1 of 4",
        Page::Mods => "   step 2 of 4",
        Page::Extras => "   step 3 of 4",
        Page::Ready => "   step 4 of 4",
        _ => "",
    };
    let title = if matches!(p, Page::Remove | Page::Removed) { "Remove TenEight" } else { "Set up TenEight" };
    band(dc, W, BAND, H, title, &format!("v{}{step}", install::VERSION));
    fill(dc, &px(r(0, NAV, W, NAV + 1)), RULE);

    match p {
        Page::Welcome => {
            heading(dc, "WELCOME", 28, 112, MUTED);
            text(dc, "This puts TenEight in your game and sets it up.", px(r(28, 136, 692, 170)), ty(HEAD, 24, 600, INK, DT_LEFT | DT_SINGLELINE));
            body(
                dc,
                "TenEight goes in the game's mods folder, in a folder of its own called ten_eight. Nothing of the \
                 game's is changed.\n\nYou pick the game folder, then the mods folder (setup can make it), then a \
                 couple of extras: shortcuts, and your ID cards if you've exported the card textures. If TenEight is \
                 already in mods\\TenEight, it's moved over with your settings, cards and signature.",
                r(28, 184, 692, 330),
                INK,
            );
            small(
                dc,
                "You need your own copy of GTA VI for Xbox Series (1.0.2.1), played on a VIctory-based runtime such as \
                 VIctory or Darner.",
                r(28, 352, 692, 400),
                MUTED,
            );
        }
        Page::Game => {
            heading(dc, "THE GAME", 28, 112, MUTED);
            body(dc, "Where is the game? It's the folder with game_scarlett_master.exe in it.", r(28, 136, 692, 180), INK);
            underline(dc, rect_of(ID_GAME));
            let g = field(ID_GAME);
            let (msg, color) = if g.is_empty() {
                ("Type the folder in, or pick it with Browse.", MUTED)
            } else if install::is_game(&game()) {
                ("Found game_scarlett_master.exe.", GREEN)
            } else {
                ("There's no game_scarlett_master.exe in this folder.", RED)
            };
            small(dc, msg, r(28, 242, 692, 266), color);
        }
        Page::Mods => {
            heading(dc, "MODS FOLDER", 28, 112, MUTED);
            body(dc, "TenEight goes in a folder of its own inside the game's mods folder.", r(28, 136, 692, 160), INK);
            let made = game().join("mods");
            let note = if made.is_dir() { "  (it's already there)" } else { "  (setup makes it)" };
            path_line(dc, &format!("{}{note}", made.display()), r(58, 200, 692, 220), 14, MUTED);
            underline(dc, rect_of(ID_MODS));
            if with(|u| u.choose_mods).unwrap_or(false) {
                let m = field(ID_MODS);
                let (msg, color) = if m.is_empty() {
                    ("If there isn't one yet, make a new folder in the Browse window.".to_string(), MUTED)
                } else if same_path(Path::new(&m), &made) {
                    ("That's the game's mods folder.".to_string(), GREEN)
                } else {
                    (format!("The game only loads mods from {}, so TenEight won't start from here.", made.display()), RED)
                };
                small(dc, &msg, r(58, 306, 692, 346), color);
            }
            heading(dc, "TENEIGHT GOES IN", 28, 362, MUTED);
            path_line(dc, &mods().join(install::FOLDER).display().to_string(), r(28, 384, 692, 408), 15, INK);
        }
        Page::Extras => {
            heading(dc, "EXTRAS", 28, 112, MUTED);
            small(
                dc,
                "The ID cards are drawn from the game's own card textures, which can't come with TenEight. If you've \
                 exported them (README.txt lists which), pick the folder they're in. You can also do it later with \
                 ids\\Make-IdCard.ps1.",
                r(58, 244, 692, 300),
                MUTED,
            );
            underline(dc, rect_of(ID_TEX));
            if with(|u| u.cards).unwrap_or(false) {
                let t = textures();
                let (msg, color) = if field(ID_TEX).is_empty() {
                    ("Pick the folder with the PNGs.".to_string(), MUTED)
                } else if !t.is_dir() {
                    ("That folder isn't there.".to_string(), RED)
                } else {
                    let found = install::textures_in(&t);
                    if found.is_empty() {
                        ("None of the card textures are in this folder.".to_string(), RED)
                    } else {
                        (format!("Found: {}.", found.join(", ")), GREEN)
                    }
                };
                small(dc, &msg, r(58, 342, 692, 364), color);
            }
        }
        Page::Ready => {
            heading(dc, "READY", 28, 112, MUTED);
            let Some(plan) = with(|u| u.plan.clone()).flatten() else { return };
            let shortcuts = match (plan.desktop, plan.start_menu) {
                (true, true) => "On the desktop and in the Start menu",
                (true, false) => "On the desktop",
                (false, true) => "In the Start menu",
                _ => "None",
            };
            let mut rows = vec![("Game", game().display().to_string()), ("TenEight goes in", plan.dest().display().to_string())];
            if let Some(old) = plan.old() {
                rows.push(("Moved over", format!("{}, with your settings and cards", old.display())));
            }
            rows.push(("Shortcuts", shortcuts.to_string()));
            if let Some(cad) = &plan.link_cad {
                rows.push(("Spillman CAD", format!("Linked to the game ({})", cad.display())));
            }
            rows.push((
                "ID cards",
                match &plan.textures {
                    Some(t) => format!("Made from {}", t.display()),
                    None => "Later (ids\\Make-IdCard.ps1)".to_string(),
                },
            ));
            for (i, (label, value)) in rows.iter().enumerate() {
                let y = 142 + i as i32 * 34;
                text(dc, label, px(r(28, y, 176, y + 24)), ty(BODY, 14, 400, MUTED, DT_LEFT | DT_SINGLELINE));
                path_line(dc, value, r(180, y - 1, 692, y + 24), 15, INK);
            }
            small(
                dc,
                "Nothing of the game's is changed. TenEight shows up in Settings > Apps > Installed apps, so you can \
                 remove it from there.",
                r(28, 340, 692, 400),
                MUTED,
            );
        }
        Page::Work => {
            let running = RUNNING.load(Ordering::Relaxed);
            let failed = FAILED.load(Ordering::Relaxed);
            heading(dc, if running { "INSTALLING" } else if failed { "IT DIDN'T FINISH" } else { "DONE" }, 28, 112, MUTED);
            let steps = PROGRESS.lock().unwrap().clone();
            let mut y = 142;
            let mut error = None;
            for (step, state) in &steps {
                let (mark, note) = match state {
                    State::Waiting => (RULE, String::new()),
                    State::Running => (GOLD, "working".to_string()),
                    State::Done(n) => (GREEN, n.clone()),
                    State::Failed(e) => {
                        error = Some(e.clone());
                        (RED, "failed".to_string())
                    }
                };
                fill(dc, &px(r(30, y + 7, 40, y + 17)), mark);
                text(dc, step.label(), px(r(52, y, 380, y + 24)), ty(BODY, 15, 400, INK, DT_LEFT | DT_SINGLELINE));
                text(dc, &note, px(r(380, y, 692, y + 24)), ty(BODY, 14, 400, MUTED, DT_RIGHT | DT_SINGLELINE));
                y += 32;
            }
            if let Some(e) = error {
                small(dc, &e, r(28, y + 8, 692, NAV - 10), RED);
            } else if !running {
                let dest = with(|u| u.plan.as_ref().map(Plan::dest)).flatten().unwrap_or_default();
                body(dc, &format!("TenEight is in {}. Start the game, then open TenEight and go on duty.", dest.display()), r(28, y + 8, 692, 392), INK);
            }
        }
        Page::Remove => {
            heading(dc, "REMOVE", 28, 112, MUTED);
            text(dc, "Take TenEight out of the game?", px(r(28, 136, 692, 170)), ty(HEAD, 24, 600, INK, DT_LEFT | DT_SINGLELINE));
            match with(|u| u.remove_dir.clone()).flatten() {
                Some(d) => body(
                    dc,
                    &format!(
                        "This removes TenEight from {}, its shortcuts, and its entry in Installed apps. The game itself \
                         isn't touched.",
                        d.display()
                    ),
                    r(28, 184, 692, 250),
                    INK,
                ),
                None => body(
                    dc,
                    "Setup can't find TenEight. It's in a folder called ten_eight inside the game's mods folder; delete \
                     that folder to remove it.",
                    r(28, 184, 692, 250),
                    RED,
                ),
            }
        }
        Page::Removed => {
            let result = with(|u| u.removed.clone()).flatten();
            let keep = with(|u| u.keep).unwrap_or(true);
            match result {
                Some(Ok(())) => {
                    heading(dc, "REMOVED", 28, 112, MUTED);
                    let msg = if keep {
                        "TenEight is out of the game. Your settings, signature and ID cards are still in its folder, for next time."
                    } else {
                        "TenEight is out of the game."
                    };
                    body(dc, msg, r(28, 140, 692, 220), INK);
                }
                Some(Err(e)) => {
                    heading(dc, "IT DIDN'T FINISH", 28, 112, MUTED);
                    body(dc, &e, r(28, 140, 692, 260), RED);
                }
                None => {}
            }
        }
    }
}

/// A box with a tick (the paper-form kind) and its label; used for choices and options both.
unsafe fn tick(dc: HDC, rc: RECT, on: bool, enabled: bool, label: &str) {
    let s = sc(18);
    let (x, y) = (rc.left, rc.top + (rc.bottom - rc.top - s) / 2);
    let b = RECT { left: x, top: y, right: x + s, bottom: y + s };
    fill(dc, &rc, PAPER);
    fill(dc, &b, if on { if enabled { NAVY } else { FAINT } } else { SHEET });
    frame(dc, &b, sc(1).max(1), if enabled { LINE } else { FAINT });
    if on {
        let pen = CreatePen(PS_SOLID, sc(2).max(2), CREAM);
        let old = SelectObject(dc, pen as _);
        let f = |v: f32| (v * s as f32) as i32;
        MoveToEx(dc, x + f(0.22), y + f(0.52), std::ptr::null_mut());
        LineTo(dc, x + f(0.42), y + f(0.72));
        LineTo(dc, x + f(0.80), y + f(0.28));
        SelectObject(dc, old);
        DeleteObject(pen as _);
    }
    let t = RECT { left: x + s + sc(12), ..rc };
    text(dc, label, t, ty(BODY, 15, 400, if enabled { INK } else { FAINT }, DT_LEFT | DT_VCENTER | DT_SINGLELINE));
}

unsafe fn draw_control(di: &DRAWITEMSTRUCT) {
    let dc = di.hDC;
    let rc = di.rcItem;
    SetBkMode(dc, TRANSPARENT as i32);
    let pressed = di.itemState & ODS_SELECTED != 0;
    let enabled = di.itemState & ODS_DISABLED == 0;
    let one = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    let Some(u) = with(|u| (u.choose_mods, u.desktop, u.start_menu, u.cards, u.launch, u.keep, u.link_cad)) else { return };
    match di.CtlID as usize {
        ID_NEXT => {
            fill(dc, &rc, if !enabled { RULE } else if pressed { NAVY_DOWN } else { NAVY });
            if enabled {
                fill(dc, &RECT { right: rc.left + sc(4), ..rc }, GOLD);
            }
            text(dc, next_label(page()), rc, ty(HEAD, 18, 600, if enabled { CREAM } else { MUTED }, one));
        }
        ID_BACK | ID_BROWSE_GAME | ID_BROWSE_MODS | ID_BROWSE_TEX => {
            fill(dc, &rc, if pressed { RULE } else { PAPER });
            frame(dc, &rc, sc(1).max(1), if enabled { LINE } else { FAINT });
            let label = if di.CtlID as usize == ID_BACK { "Back" } else { "Browse..." };
            text(dc, label, rc, ty(BODY, 15, 400, if enabled { INK } else { FAINT }, one));
        }
        ID_CANCEL => {
            fill(dc, &rc, PAPER);
            text(dc, "Cancel", rc, crate::sheet::Type { underline: true, ..ty(BODY, 14, 400, MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE) });
        }
        ID_MAKE => tick(dc, rc, !u.0, enabled, "Make it for me"),
        ID_CHOOSE => tick(dc, rc, u.0, enabled, "I'll choose the mods folder"),
        ID_DESKTOP => tick(dc, rc, u.1, enabled, "A shortcut on the desktop"),
        ID_START => tick(dc, rc, u.2, enabled, "A shortcut in the Start menu"),
        ID_CARDS => tick(dc, rc, u.3, enabled, "Make my ID cards now"),
        ID_CAD => tick(dc, rc, u.6, enabled, "Link Spillman CAD to the game (it's installed on this PC)"),
        ID_LAUNCH => tick(dc, rc, u.4, enabled, "Open TenEight now"),
        ID_KEEP => tick(dc, rc, u.5, enabled, "Keep my settings, signature and ID cards"),
        _ => {}
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd, W, H, |dc| draw_page(dc), |_, _, _| {});
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = wp as HDC;
            SetTextColor(dc, if msg == WM_CTLCOLOREDIT { INK } else { FAINT });
            SetBkColor(dc, PAPER);
            with(|u| u.paper as LRESULT).unwrap_or(0)
        }
        WM_DRAWITEM => {
            draw_control(&*(lp as *const DRAWITEMSTRUCT));
            1
        }
        WM_COMMAND => {
            let (id, code) = (wp & 0xFFFF, (wp >> 16) & 0xFFFF);
            match id {
                ID_NEXT => next(),
                ID_BACK => back(),
                ID_CANCEL => {
                    DestroyWindow(hwnd);
                }
                ID_BROWSE_GAME | ID_BROWSE_MODS | ID_BROWSE_TEX => {
                    let (field_id, title) = match id {
                        ID_BROWSE_GAME => (ID_GAME, "The game folder (with game_scarlett_master.exe in it)"),
                        ID_BROWSE_MODS => (ID_MODS, "The game's mods folder (Make New Folder if there isn't one)"),
                        _ => (ID_TEX, "The folder with the exported card textures (PNGs)"),
                    };
                    let start = if field(field_id).is_empty() { field(ID_GAME) } else { field(field_id) };
                    if let Some(p) = browse(title, &start) {
                        set_field(field_id, &p);
                    }
                }
                ID_MAKE | ID_CHOOSE => {
                    with(|u| u.choose_mods = id == ID_CHOOSE);
                    refresh();
                }
                ID_DESKTOP | ID_START | ID_CARDS | ID_LAUNCH | ID_KEEP | ID_CAD => {
                    with(|u| {
                        let f = match id {
                            ID_DESKTOP => &mut u.desktop,
                            ID_START => &mut u.start_menu,
                            ID_CARDS => &mut u.cards,
                            ID_CAD => &mut u.link_cad,
                            ID_LAUNCH => &mut u.launch,
                            _ => &mut u.keep,
                        };
                        *f = !*f;
                    });
                    refresh();
                }
                ID_GAME | ID_MODS | ID_TEX if code == EN_CHANGED => refresh(),
                _ => {}
            }
            0
        }
        WM_PROGRESS => {
            refresh();
            0
        }
        WM_CLOSE => {
            // Not in the middle of copying.
            if !RUNNING.load(Ordering::Relaxed) {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if let Some(f) = with(|u| u.font) {
                DeleteObject(f as _);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
