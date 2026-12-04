//! The look TenEight's windows share (the launcher and setup): a navy band with a gold rule over
//! a sheet of paper, Bahnschrift for headings and Segoe UI for the rest, all drawn by hand with
//! GDI into one buffer per paint so nothing flickers.

#![allow(dead_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, FillRect, GdiFlush, SelectObject, SetBkMode, SetTextCharacterExtra, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
    DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY,
    TRANSPARENT,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE};

pub const NAVY: u32 = rgb(22, 33, 58);
pub const NAVY_DOWN: u32 = rgb(12, 20, 38);
pub const NAVY_BUSY: u32 = rgb(58, 70, 96);
pub const GOLD: u32 = rgb(200, 162, 74);
pub const CREAM: u32 = rgb(240, 233, 214);
pub const BAND_DIM: u32 = rgb(150, 162, 190);
pub const PAPER: u32 = rgb(242, 238, 227);
pub const SHEET: u32 = rgb(251, 249, 243);
pub const INK: u32 = rgb(29, 36, 51);
pub const MUTED: u32 = rgb(112, 104, 88);
pub const FAINT: u32 = rgb(178, 170, 152);
pub const RULE: u32 = rgb(206, 198, 180);
pub const LINE: u32 = rgb(92, 88, 80);
pub const RED: u32 = rgb(178, 38, 30);
pub const GREEN: u32 = rgb(46, 112, 64);

pub const HEAD: &str = "Bahnschrift";
pub const BODY: &str = "Segoe UI";

/// Screen pixels per 96-dpi pixel, as f32 bits.
static SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Asks Windows for sharp drawing on high-DPI screens and notes the screen's scale.
pub fn init_scale() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let dpi = GetDpiForSystem().max(96);
        SCALE.store((dpi as f32 / 96.0).to_bits(), Ordering::Relaxed);
    }
}

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// 96-dpi pixels to screen pixels.
pub fn sc(v: i32) -> i32 {
    (v as f32 * scale()).round() as i32
}

/// A rectangle in 96-dpi pixels; `px` scales it for the screen.
#[derive(Clone, Copy)]
pub struct R {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

pub const fn r(l: i32, t: i32, r: i32, b: i32) -> R {
    R { l, t, r, b }
}

pub fn px(a: R) -> RECT {
    RECT { left: sc(a.l), top: sc(a.t), right: sc(a.r), bottom: sc(a.b) }
}

pub fn font(face: &str, size: i32, weight: i32, underline: bool) -> HFONT {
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

/// How text is set: face, size (96-dpi pixels), weight, colour, DrawText flags, extra space
/// between letters, underlined.
#[derive(Clone, Copy)]
pub struct Type {
    pub face: &'static str,
    pub size: i32,
    pub weight: i32,
    pub color: u32,
    pub flags: u32,
    pub spacing: i32,
    pub underline: bool,
}

pub const fn ty(face: &'static str, size: i32, weight: i32, color: u32, flags: u32) -> Type {
    Type { face, size, weight, color, flags, spacing: 0, underline: false }
}

/// Text in rect `at` (screen pixels).
pub unsafe fn text(dc: HDC, s: &str, mut at: RECT, t: Type) {
    let f = font(t.face, t.size, t.weight, t.underline);
    let old = SelectObject(dc, f as _);
    SetTextColor(dc, t.color);
    SetTextCharacterExtra(dc, sc(t.spacing));
    let w: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut at, t.flags | DT_NOPREFIX);
    SetTextCharacterExtra(dc, 0);
    SelectObject(dc, old);
    DeleteObject(f as _);
}

pub unsafe fn fill(dc: HDC, rc: &RECT, color: u32) {
    let b: HBRUSH = CreateSolidBrush(color);
    FillRect(dc, rc, b);
    DeleteObject(b as _);
}

/// A frame `t` screen pixels thick just inside `rc`.
pub unsafe fn frame(dc: HDC, rc: &RECT, t: i32, color: u32) {
    let RECT { left: l, top: tp, right: rt, bottom: b } = *rc;
    fill(dc, &RECT { left: l, top: tp, right: rt, bottom: tp + t }, color);
    fill(dc, &RECT { left: l, top: b - t, right: rt, bottom: b }, color);
    fill(dc, &RECT { left: l, top: tp, right: l + t, bottom: b }, color);
    fill(dc, &RECT { left: rt - t, top: tp, right: rt, bottom: b }, color);
}

/// A small spaced-out heading over a part of the sheet.
pub unsafe fn heading(dc: HDC, s: &str, x: i32, y: i32, color: u32) {
    let t = Type { spacing: 2, ..ty(HEAD, 13, 600, color, DT_LEFT | DT_SINGLELINE) };
    text(dc, s, px(r(x, y, x + 400, y + 18)), t);
}

/// The band across the top, `w` wide and `h` tall, with `title` in it and `note` under
/// "TenEight" on the right; paper below it down to `bottom`.
pub unsafe fn band(dc: HDC, w: i32, h: i32, bottom: i32, title: &str, note: &str) {
    fill(dc, &px(r(0, 0, w, h)), NAVY);
    fill(dc, &px(r(0, h, w, h + 3)), GOLD);
    fill(dc, &px(r(0, h + 3, w, bottom)), PAPER);
    heading(dc, "VICE CITY POLICE DEPARTMENT", 28, 20, GOLD);
    text(dc, title, px(r(26, 38, w - 260, 80)), ty(HEAD, 32, 600, CREAM, DT_LEFT | DT_SINGLELINE));
    text(dc, "TenEight", px(r(w - 300, 24, w - 28, 48)), ty(HEAD, 20, 600, CREAM, DT_RIGHT | DT_SINGLELINE));
    text(dc, note, px(r(w - 420, 52, w - 28, 70)), ty(BODY, 13, 400, BAND_DIM, DT_RIGHT | DT_SINGLELINE));
}

/// One paint of `hwnd`'s `w` x `h` client area (96-dpi pixels): `gdi` draws with GDI, then `pixels`
/// gets the buffer (BGRA, screen pixels, width and height) to draw into directly.
pub unsafe fn paint(hwnd: HWND, w: i32, h: i32, gdi: impl FnOnce(HDC), pixels: impl FnOnce(&mut [u8], i32, i32)) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let (w, h) = (sc(w), sc(h));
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
        gdi(mem);
        GdiFlush();
        pixels(std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize), w, h);
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
    }
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}
