//! The launcher window, laid out like a patrol sign-in sheet: who you are on the left (name,
//! rank, badge number, and your signature, drawn with the mouse), your VCPD ID card on the right
//! as the game will show it, and the button that puts you on duty. What you fill in is saved when
//! you go on duty or close the window.
//!
//! Everything is drawn by hand into one buffer per paint (GDI for the text, the ID check's own
//! code for the card and the ink), so it doesn't flicker and the card matches the game's.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, FillRect, GdiFlush, InvalidateRect, SelectObject, SetBkColor, SetBkMode, SetTextCharacterExtra,
    SetTextColor, UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::card::{self, Image, Slot};
use crate::profile::{self, Officer};
use crate::{inject, kit, picture, present, sign};

const ID_DUTY: usize = 101;
const ID_NEW_BADGE: usize = 102;
const ID_CLEAR: usize = 103;
/// The four fields, in order: first name, last name, rank, badge number.
const ID_FIELD: usize = 201;
const WM_STATUS: u32 = WM_APP + 1;
const EN_CHANGED: usize = 0x0300;
const EM_LIMIT: u32 = 0x00C5;

// The sheet's colours: a navy band with a gold rule, paper, ink.
const NAVY: u32 = rgb(22, 33, 58);
const NAVY_DOWN: u32 = rgb(12, 20, 38);
const GOLD: u32 = rgb(200, 162, 74);
const CREAM: u32 = rgb(240, 233, 214);
const BAND_DIM: u32 = rgb(150, 162, 190);
const PAPER: u32 = rgb(242, 238, 227);
const SHEET: u32 = rgb(251, 249, 243);
const INK: u32 = rgb(29, 36, 51);
const MUTED: u32 = rgb(112, 104, 88);
const FAINT: u32 = rgb(178, 170, 152);
const RULE: u32 = rgb(206, 198, 180);
const LINE: u32 = rgb(92, 88, 80);
const RED: u32 = rgb(178, 38, 30);

/// The card's ink and the signature's pen (as TenEight.IdCheck's defaults).
const CARD_INK: [u8; 3] = [42, 42, 46];
const PEN: [u8; 3] = [31, 37, 56];

const HEAD: &str = "Bahnschrift";
const BODY: &str = "Segoe UI";

/// A rectangle in 96-dpi pixels; `px` scales it for the screen.
#[derive(Clone, Copy)]
struct R {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

const fn r(l: i32, t: i32, r: i32, b: i32) -> R {
    R { l, t, r, b }
}

const W: i32 = 820;
const H: i32 = 528;
const BAND: i32 = 90;
const FIELD_X: i32 = 130;
const COL_R: i32 = 408;
const ROW0: i32 = 134;
const ROW_STEP: i32 = 42;
const PAD: R = r(28, 330, 408, 450);
const CARD: R = r(446, 136, 792, 336);
const BUTTON: R = r(446, 384, 792, 438);
const STATUS: R = r(446, 450, 792, 516);

static STATUS_TEXT: Mutex<String> = Mutex::new(String::new());
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);
/// Screen pixels per 96-dpi pixel, as f32 bits.
static SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);

type Template = (Image, Vec<(String, Slot)>);

/// What the window keeps (on its own thread).
struct Ui {
    fields: [HWND; 4],
    field_font: HFONT,
    paper: HBRUSH,
    /// The signature as drawn, in 96-dpi pixels from the pad's corner.
    strokes: Vec<Vec<(f32, f32)>>,
    drawing: bool,
    /// The blank VCPD ID (ids\vcpd_id.bmp), if it's been made.
    template: Option<Template>,
    /// The filled-in card as shown, already at screen size.
    preview: Option<Image>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// Runs `f` on the window's state, unless it's busy further up the stack.
fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|u| u.try_borrow_mut().ok()?.as_mut().map(f))
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

fn sc(v: i32) -> i32 {
    (v as f32 * scale()).round() as i32
}

fn px(a: R) -> RECT {
    RECT { left: sc(a.l), top: sc(a.t), right: sc(a.r), bottom: sc(a.b) }
}

fn window() -> HWND {
    WINDOW.load(Ordering::Relaxed) as HWND
}

/// Sets the status line from any thread.
fn status(text: &str) {
    *STATUS_TEXT.lock().unwrap() = text.to_string();
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_STATUS, 0, 0) };
    }
}

pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let dpi = GetDpiForSystem().max(96);
        SCALE.store((dpi as f32 / 96.0).to_bits(), Ordering::Relaxed);

        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("TenEightLauncher");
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
        let title = wide(concat!("TenEight v", env!("CARGO_PKG_VERSION")));
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = RECT { left: 0, top: 0, right: sc(W), bottom: sc(H) };
        AdjustWindowRectEx(&mut frame, style, 0, 0);
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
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

        let button = |id: usize, at: R, tab: bool| {
            let a = px(at);
            CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32 | if tab { WS_TABSTOP } else { 0 },
                a.left,
                a.top,
                a.right - a.left,
                a.bottom - a.top,
                hwnd,
                id as _,
                instance,
                std::ptr::null(),
            )
        };
        let field_font = font(BODY, 18, 400, false);
        let mut fields = [std::ptr::null_mut(); 4];
        for (i, f) in fields.iter_mut().enumerate() {
            let y = ROW0 + i as i32 * ROW_STEP;
            let right = if i == 3 { 300 } else { COL_R };
            let a = px(r(FIELD_X, y + 2, right, y + 26));
            *f = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                a.left,
                a.top,
                a.right - a.left,
                a.bottom - a.top,
                hwnd,
                (ID_FIELD + i) as _,
                instance,
                std::ptr::null(),
            );
            SendMessageW(*f, WM_SETFONT, field_font as usize, 0);
            SendMessageW(*f, EM_LIMIT, if i == 3 { 14 } else { 28 }, 0);
        }
        button(ID_NEW_BADGE, r(312, ROW0 + 3 * ROW_STEP + 2, COL_R, ROW0 + 3 * ROW_STEP + 26), false);
        button(ID_CLEAR, r(PAD.l, PAD.b + 6, PAD.l + 120, PAD.b + 28), false);
        button(ID_DUTY, BUTTON, true);

        let me = profile::load();
        UI.with(|u| {
            *u.borrow_mut() = Some(Ui {
                fields,
                field_font,
                paper: CreateSolidBrush(PAPER),
                strokes: me.strokes.clone(),
                drawing: false,
                template: load_template(),
                preview: None,
            })
        });
        for (f, v) in fields.iter().zip([&me.first, &me.last, &me.rank, &me.badge]) {
            SetWindowTextW(*f, wide(v).as_ptr());
        }
        rebuild();

        status(if kit::game_dir().is_some() {
            "Fill in your details, start the game, then go on duty."
        } else {
            "Put this folder in <game folder>\\mods\\TenEight."
        });
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        if me.first.is_empty() {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(fields[0]);
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            // Tab between the fields and the button.
            if IsDialogMessageW(hwnd, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// The blank VCPD ID and its layout, next to the launcher in ids\.
fn load_template() -> Option<Template> {
    let dir = kit::home().join("ids");
    let img = card::read_bmp(&std::fs::read(dir.join("vcpd_id.bmp")).ok()?)?;
    let layout = card::read_layout(&std::fs::read_to_string(dir.join("vcpd_id.toml")).ok()?);
    Some((img, layout))
}

fn field_text(f: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(f, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string()
    }
}

/// You, as the window has you now.
fn officer() -> Option<Officer> {
    let (fields, strokes) = with(|u| (u.fields, u.strokes.clone()))?;
    Some(Officer {
        first: field_text(fields[0]),
        last: field_text(fields[1]),
        rank: field_text(fields[2]),
        badge: field_text(fields[3]),
        strokes,
    })
}

fn save() {
    if let Some(o) = officer() {
        if let Err(e) = profile::save(&o) {
            status(&e);
        }
    }
}

/// Fills in the card again after a change and shows it.
fn rebuild() {
    let Some(o) = officer() else { return };
    let preview = with(|u| u.template.as_ref().map(|t| card_for(t, &o))).flatten();
    with(|u| u.preview = preview);
    invalidate(r(CARD.l - 20, CARD.t - 20, CARD.r + 20, CARD.b + 20));
}

/// Your VCPD ID filled in, held up as in the game, at the size it's shown here.
fn card_for((blank, layout): &Template, o: &Officer) -> Image {
    let mut img = blank.clone();
    let name = o.name();
    for (key, slot) in layout {
        match key.as_str() {
            "badge" => card::print(&mut img, slot, &o.badge, CARD_INK),
            "name" | "sign_name" => card::print(&mut img, slot, &name, CARD_INK),
            "rank" => card::print(&mut img, slot, &o.rank, CARD_INK),
            "sign" if !o.strokes.is_empty() => sign::drawn(&mut img, slot, &o.strokes, PEN),
            "sign" => card::print(&mut img, slot, &name, PEN),
            _ => {}
        }
    }
    let held = present::hold(&img, -1.5, true);
    let k = sc(CARD.r - CARD.l) as f32 / img.width as f32;
    picture::resize(&held, (held.width as f32 * k).round() as u32)
}

fn invalidate(a: R) {
    let rc = px(a);
    unsafe { InvalidateRect(window(), &rc, 0) };
}

fn font(face: &str, size: i32, weight: i32, underline: bool) -> HFONT {
    let face = wide(face);
    unsafe {
        CreateFontW(
            -sc(size),
            0,
            0,
            0,
            weight,
            0,
            underline as u32,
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

/// Text in rect `at` (screen pixels), `size` in 96-dpi pixels, `spacing` extra between letters.
#[allow(clippy::too_many_arguments)]
unsafe fn text(dc: HDC, s: &str, mut at: RECT, face: &str, size: i32, weight: i32, color: u32, flags: u32, spacing: i32, underline: bool) {
    let f = font(face, size, weight, underline);
    let old = SelectObject(dc, f as _);
    SetTextColor(dc, color);
    SetTextCharacterExtra(dc, sc(spacing));
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut at, flags | DT_NOPREFIX);
    SetTextCharacterExtra(dc, 0);
    SelectObject(dc, old);
    DeleteObject(f as _);
}

unsafe fn fill(dc: HDC, rc: &RECT, color: u32) {
    let b: HBRUSH = CreateSolidBrush(color);
    FillRect(dc, rc, b);
    DeleteObject(b as _);
}

/// A frame `t` screen pixels thick just inside `rc`.
unsafe fn frame(dc: HDC, rc: &RECT, t: i32, color: u32) {
    let RECT { left: l, top: tp, right: rt, bottom: b } = *rc;
    fill(dc, &RECT { left: l, top: tp, right: rt, bottom: tp + t }, color);
    fill(dc, &RECT { left: l, top: b - t, right: rt, bottom: b }, color);
    fill(dc, &RECT { left: l, top: tp, right: l + t, bottom: b }, color);
    fill(dc, &RECT { left: rt - t, top: tp, right: rt, bottom: b }, color);
}

/// A small spaced-out heading over a part of the sheet.
unsafe fn heading(dc: HDC, s: &str, x: i32, y: i32, color: u32) {
    text(dc, s, px(r(x, y, x + 380, y + 18)), HEAD, 13, 600, color, DT_LEFT | DT_SINGLELINE, 2, false);
}

/// The sheet: everything but the ink and the card.
unsafe fn draw_sheet(dc: HDC) {
    let has_sig = with(|u| !u.strokes.is_empty()).unwrap_or(true);
    let has_card = with(|u| u.template.is_some()).unwrap_or(true);

    fill(dc, &px(r(0, 0, W, BAND)), NAVY);
    fill(dc, &px(r(0, BAND, W, BAND + 3)), GOLD);
    fill(dc, &px(r(0, BAND + 3, W, H)), PAPER);
    heading(dc, "VICE CITY POLICE DEPARTMENT", 28, 20, GOLD);
    text(dc, "Patrol sign-in", px(r(26, 38, 520, 80)), HEAD, 32, 600, CREAM, DT_LEFT | DT_SINGLELINE, 0, false);
    text(dc, "TenEight", px(r(520, 24, 792, 48)), HEAD, 20, 600, CREAM, DT_RIGHT | DT_SINGLELINE, 0, false);
    text(dc, concat!("v", env!("CARGO_PKG_VERSION"), "   10-8 means in service"), px(r(420, 52, 792, 70)), BODY, 13, 400, BAND_DIM, DT_RIGHT | DT_SINGLELINE, 0, false);

    heading(dc, "OFFICER", 28, 108, MUTED);
    for (i, label) in ["First name", "Last name", "Rank", "Badge no."].iter().enumerate() {
        let y = ROW0 + i as i32 * ROW_STEP;
        text(dc, label, px(r(28, y + 5, FIELD_X, y + 26)), BODY, 15, 400, MUTED, DT_LEFT | DT_SINGLELINE, 0, false);
        let right = if i == 3 { 300 } else { COL_R };
        fill(dc, &px(r(FIELD_X, y + 28, right, y + 29)), LINE);
    }

    heading(dc, "SIGNATURE", 28, 306, MUTED);
    let pad = px(PAD);
    fill(dc, &pad, SHEET);
    frame(dc, &pad, sc(1).max(1), RULE);
    // The line to sign on, with its x.
    let base = PAD.b - 30;
    let mut x = PAD.l + 36;
    while x < PAD.r - 18 {
        fill(dc, &px(r(x, base, (x + 6).min(PAD.r - 18), base + 1)), FAINT);
        x += 10;
    }
    text(dc, "x", px(r(PAD.l + 14, base - 22, PAD.l + 34, base)), BODY, 18, 400, MUTED, DT_LEFT | DT_SINGLELINE, 0, false);
    if !has_sig {
        text(dc, "Sign here with the mouse", px(r(PAD.l, PAD.t + 18, PAD.r, PAD.t + 40)), BODY, 14, 400, FAINT, DT_CENTER | DT_SINGLELINE, 0, false);
    }

    heading(dc, "YOUR ID CARD", CARD.l, 108, MUTED);
    if !has_card {
        let c = px(CARD);
        fill(dc, &c, SHEET);
        frame(dc, &c, sc(1).max(1), RULE);
        let inner = px(r(CARD.l + 24, CARD.t + 66, CARD.r - 24, CARD.b - 20));
        let msg = "Your VCPD ID shows up here once ids\\vcpd_id.bmp is made. README.txt, \"The ID cards\", says how.";
        text(dc, msg, inner, BODY, 14, 400, MUTED, DT_CENTER | DT_WORDBREAK, 0, false);
    }
    text(dc, "In the game, Shift+I shows this card.", px(r(CARD.l, CARD.b + 10, CARD.r, CARD.b + 30)), BODY, 13, 400, MUTED, DT_CENTER | DT_SINGLELINE, 0, false);

    let line = STATUS_TEXT.lock().unwrap().clone();
    text(dc, &line, px(STATUS), BODY, 14, 400, INK, DT_LEFT | DT_WORDBREAK, 0, false);
}

/// The ink on the pad and the card, straight into the buffer.
fn draw_pixels(buf: &mut [u8], w: i32, h: i32) {
    with(|u| {
        if !u.strokes.is_empty() {
            let pad = px(PAD);
            let (pw, ph) = (pad.right - pad.left, pad.bottom - pad.top);
            let mut img = picture::grab(buf, w, h, pad.left, pad.top, pw, ph);
            let s = scale();
            let strokes: Vec<Vec<(f32, f32)>> = u.strokes.iter().map(|st| st.iter().map(|&(x, y)| (x * s, y * s)).collect()).collect();
            sign::pen_strokes(&mut img, &strokes, 2.4 * s, PEN);
            picture::over(buf, w, h, &img, pad.left, pad.top);
        }
        if let Some(p) = &u.preview {
            let (cx, cy) = (sc((CARD.l + CARD.r) / 2), sc((CARD.t + CARD.b) / 2));
            picture::over(buf, w, h, p, cx - p.width as i32 / 2, cy - p.height as i32 / 2);
        }
    });
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let (w, h) = (sc(W), sc(H));
    let mem = CreateCompatibleDC(dc);
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if !bmp.is_null() && !bits.is_null() {
        let old = SelectObject(mem, bmp as _);
        SetBkMode(mem, TRANSPARENT as i32);
        draw_sheet(mem);
        GdiFlush();
        draw_pixels(std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize), w, h);
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
    }
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

/// Where the mouse is on the pad, in 96-dpi pixels from its corner (kept inside it).
fn on_pad(lp: LPARAM) -> (f32, f32, bool) {
    let (mx, my) = ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    let s = scale();
    let (x, y) = (mx / s - PAD.l as f32, my / s - PAD.t as f32);
    let (w, h) = ((PAD.r - PAD.l) as f32, (PAD.b - PAD.t) as f32);
    let inside = x >= 0.0 && y >= 0.0 && x < w && y < h;
    (x.clamp(3.0, w - 3.0), y.clamp(3.0, h - 3.0), inside)
}

unsafe fn draw_button(di: &DRAWITEMSTRUCT) {
    let dc = di.hDC;
    let rc = di.rcItem;
    SetBkMode(dc, TRANSPARENT as i32);
    let pressed = di.itemState & ODS_SELECTED != 0;
    match di.CtlID as usize {
        ID_DUTY => {
            let pad = sc(20);
            let inner = RECT { left: rc.left + pad, right: rc.right - pad, ..rc };
            if DONE.load(Ordering::Relaxed) {
                // Stamped on the sheet.
                fill(dc, &rc, PAPER);
                frame(dc, &rc, sc(2).max(2), RED);
                text(dc, "10-8   IN SERVICE", rc, HEAD, 24, 700, RED, DT_CENTER | DT_VCENTER | DT_SINGLELINE, 2, false);
            } else if BUSY.load(Ordering::Relaxed) {
                fill(dc, &rc, rgb(58, 70, 96));
                text(dc, "Linking into the game...", inner, HEAD, 20, 600, CREAM, DT_LEFT | DT_VCENTER | DT_SINGLELINE, 0, false);
            } else {
                fill(dc, &rc, if pressed { NAVY_DOWN } else { NAVY });
                fill(dc, &RECT { right: rc.left + sc(4), ..rc }, GOLD);
                text(dc, "Go on duty", inner, HEAD, 22, 600, CREAM, DT_LEFT | DT_VCENTER | DT_SINGLELINE, 0, false);
                text(dc, "10-8", inner, HEAD, 18, 600, GOLD, DT_RIGHT | DT_VCENTER | DT_SINGLELINE, 0, false);
            }
        }
        id => {
            fill(dc, &rc, PAPER);
            let (label, live) = if id == ID_CLEAR {
                ("Clear signature", with(|u| !u.strokes.is_empty()).unwrap_or(false))
            } else {
                ("New number", true)
            };
            let color = if !live { FAINT } else if pressed { INK } else { NAVY };
            text(dc, label, rc, BODY, 14, 400, color, DT_LEFT | DT_VCENTER | DT_SINGLELINE, 0, live);
        }
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            SetTextColor(dc, INK);
            SetBkColor(dc, PAPER);
            with(|u| u.paper as LRESULT).unwrap_or(0)
        }
        WM_DRAWITEM => {
            draw_button(&*(lp as *const DRAWITEMSTRUCT));
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y, inside) = on_pad(lp);
            if inside {
                SetCapture(hwnd);
                with(|u| {
                    u.drawing = true;
                    u.strokes.push(vec![(x, y)]);
                });
                invalidate(PAD);
                if let Some(b) = clear_button() {
                    InvalidateRect(b, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y, _) = on_pad(lp);
            let moved = with(|u| {
                if !u.drawing {
                    return false;
                }
                let Some(st) = u.strokes.last_mut() else { return false };
                let (lx, ly) = st[st.len() - 1];
                if (x - lx).abs() + (y - ly).abs() < 1.2 {
                    return false;
                }
                st.push((x, y));
                true
            })
            .unwrap_or(false);
            if moved {
                invalidate(PAD);
            }
            0
        }
        WM_LBUTTONUP => {
            if with(|u| std::mem::replace(&mut u.drawing, false)).unwrap_or(false) {
                ReleaseCapture();
                rebuild();
            }
            0
        }
        WM_CAPTURECHANGED => {
            if with(|u| std::mem::replace(&mut u.drawing, false)).unwrap_or(false) {
                rebuild();
            }
            0
        }
        WM_COMMAND => {
            let (id, code) = (wp & 0xFFFF, (wp >> 16) & 0xFFFF);
            match id {
                ID_DUTY => {
                    if !BUSY.swap(true, Ordering::Relaxed) {
                        save();
                        DONE.store(false, Ordering::Relaxed);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        std::thread::spawn(duty);
                    }
                }
                ID_NEW_BADGE => {
                    if let Some(f) = with(|u| u.fields[3]) {
                        SetWindowTextW(f, wide(&profile::new_badge()).as_ptr());
                    }
                }
                ID_CLEAR => {
                    with(|u| u.strokes.clear());
                    rebuild();
                    invalidate(PAD);
                    if let Some(b) = clear_button() {
                        InvalidateRect(b, std::ptr::null(), 0);
                    }
                }
                _ if (ID_FIELD..ID_FIELD + 4).contains(&id) && code == EN_CHANGED => rebuild(),
                _ => {}
            }
            0
        }
        WM_STATUS => {
            invalidate(STATUS);
            if let Some(b) = duty_button() {
                InvalidateRect(b, std::ptr::null(), 0);
            }
            0
        }
        WM_CLOSE => {
            save();
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(f) = with(|u| u.field_font) {
                DeleteObject(f as _);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn clear_button() -> Option<HWND> {
    let b = unsafe { GetDlgItem(window(), ID_CLEAR as i32) };
    (!b.is_null()).then_some(b)
}

fn duty_button() -> Option<HWND> {
    let b = unsafe { GetDlgItem(window(), ID_DUTY as i32) };
    (!b.is_null()).then_some(b)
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
    let last = STATUS_TEXT.lock().unwrap().clone();
    status(&last);
}
