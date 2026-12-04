//! The launcher window: a title, one button and a status line.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, DrawTextW, HBRUSH, HDC, HFONT, PAINTSTRUCT, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, FW_BOLD, FW_NORMAL, TRANSPARENT, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
    CLEARTYPE_QUALITY, DEFAULT_PITCH,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::inject;

const ID_DUTY: usize = 101;
const WM_STATUS: u32 = WM_APP + 1;

const BG: u32 = rgb(18, 22, 30);
const PANEL: u32 = rgb(28, 34, 46);
const TEXT: u32 = rgb(226, 230, 238);
const DIM: u32 = rgb(140, 150, 168);
const BLUE: u32 = rgb(44, 110, 220);

static STATUS: Mutex<String> = Mutex::new(String::new());
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Sets the status line from any thread.
fn status(text: &str) {
    *STATUS.lock().unwrap() = text.to_string();
    let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_STATUS, 0, 0) };
    }
}

pub fn run() {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("TenEightLauncher");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1 as _),
            hbrBackground: CreateSolidBrush(BG),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = wide(concat!("TenEight v", env!("CARGO_PKG_VERSION")));
        let (w, h) = (380, 300);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        WINDOW.store(hwnd as isize, Ordering::Relaxed);
        let label = wide("Go On Duty");
        CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            label.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
            60,
            150,
            244,
            48,
            hwnd,
            ID_DUTY as _,
            instance,
            std::ptr::null(),
        );
        status(if crate::kit::game_dir().is_some() {
            "Start the game, then click Go On Duty."
        } else {
            "Put this folder in <game folder>\\mods\\TenEight."
        });
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn font(height: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        )
    }
}

unsafe fn text(dc: HDC, s: &str, mut r: RECT, size: i32, weight: i32, color: u32, flags: u32) {
    let f = font(size, weight);
    let old = SelectObject(dc, f as _);
    SetTextColor(dc, color);
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, flags);
    SelectObject(dc, old);
    DeleteObject(f as _);
}

unsafe fn fill(dc: HDC, r: &RECT, color: u32) {
    let b: HBRUSH = CreateSolidBrush(color);
    FillRect(dc, r, b);
    DeleteObject(b as _);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            SetBkMode(dc, TRANSPARENT as i32);
            fill(dc, &RECT { left: 0, top: 0, right: 380, bottom: 6 }, BLUE);
            text(dc, "TENEIGHT", RECT { left: 0, top: 26, right: 364, bottom: 66 }, 30, FW_BOLD as i32, TEXT, DT_CENTER | DT_SINGLELINE);
            text(dc, "10-8, in service. Vice City patrol", RECT { left: 0, top: 64, right: 364, bottom: 86 }, 16, FW_NORMAL as i32, DIM, DT_CENTER | DT_SINGLELINE);
            let line = STATUS.lock().unwrap().clone();
            text(dc, &line, RECT { left: 20, top: 96, right: 344, bottom: 142 }, 15, FW_NORMAL as i32, TEXT, DT_CENTER | DT_WORDBREAK);
            text(dc, concat!("v", env!("CARGO_PKG_VERSION")), RECT { left: 0, top: 220, right: 356, bottom: 240 }, 13, FW_NORMAL as i32, DIM, 0x2 /* DT_RIGHT */ | DT_SINGLELINE);
            EndPaint(hwnd, &ps);
            0
        }
        WM_DRAWITEM => {
            let di = &*(lp as *const DRAWITEMSTRUCT);
            let pressed = di.itemState & ODS_SELECTED != 0;
            let busy = BUSY.load(Ordering::Relaxed);
            let colour = if DONE.load(Ordering::Relaxed) {
                rgb(36, 140, 80)
            } else if busy {
                PANEL
            } else if pressed {
                rgb(34, 90, 190)
            } else {
                BLUE
            };
            fill(di.hDC, &di.rcItem, colour);
            SetBkMode(di.hDC, TRANSPARENT as i32);
            let label = if DONE.load(Ordering::Relaxed) {
                "On Duty"
            } else if busy {
                "Working..."
            } else {
                "Go On Duty"
            };
            text(di.hDC, label, di.rcItem, 19, FW_BOLD as i32, TEXT, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            1
        }
        WM_COMMAND if (wp & 0xFFFF) == ID_DUTY => {
            if !BUSY.swap(true, Ordering::Relaxed) {
                DONE.store(false, Ordering::Relaxed);
                InvalidateRect(hwnd, std::ptr::null(), 1);
                std::thread::spawn(duty);
            }
            0
        }
        WM_STATUS => {
            InvalidateRect(hwnd, std::ptr::null(), 1);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// The button's work, off the window thread.
fn duty() {
    status("Looking for the game...");
    let until = Instant::now() + Duration::from_secs(120);
    let game = loop {
        if let Some(g) = inject::find_game() {
            break Some(g);
        }
        if Instant::now() > until {
            break None;
        }
        std::thread::sleep(Duration::from_secs(2));
    };
    let result = match game {
        Some(g) => {
            status(&format!("Found the game (process {}).", g.pid));
            inject::go_on_duty(&g, &status)
        }
        None => Err("The game isn't running. Start it and load into the story first.".into()),
    };
    match result {
        Ok(()) => {
            DONE.store(true, Ordering::Relaxed);
            status("You're in. Watch the top-left of the screen.");
        }
        Err(e) => status(&e),
    }
    BUSY.store(false, Ordering::Relaxed);
    let hwnd = WINDOW.load(Ordering::Relaxed) as HWND;
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 1) };
}
