use crate::{
    editor::rect,
    graphics::{Canvas, Surface},
    session::pointer,
    tray, wide,
};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
        HiDpi::*,
        WindowsAndMessaging::*,
    },
};

pub const BACK: u32 = 0xff141416;
pub const WELL: u32 = 0xff0f0f11;
pub const RAISED: u32 = 0xff222226;
pub const RAISED_DOWN: u32 = 0xff2f2f35;
pub const BORDER_ACTIVE: u32 = 0xff4c4c56;
pub const DIVIDER: u32 = 0xff26262c;
pub const PRIMARY: u32 = 0xffededef;
pub const PRIMARY_DOWN: u32 = 0xffd4d4d8;
pub const PRIMARY_INK: u32 = 0xff111113;
pub const INK: u32 = 0xffededef;
pub const SECONDARY: u32 = 0xffa1a1aa;
pub const WARN: u32 = 0xffe0a54b;
pub const DANGER: u32 = 0xffe5585d;

pub fn draw(dc: HDC, r: RECT, render: impl FnOnce(&Canvas)) {
    if let Some(surface) = Surface::new(r.right, r.bottom) {
        if let Some(canvas) = Canvas::ui(&surface) {
            canvas.fill(rect(0, 0, r.right, r.bottom), BACK);
            render(&canvas);
            drop(canvas);
            unsafe {
                BitBlt(dc, 0, 0, r.right, r.bottom, surface.dc, 0, 0, SRCCOPY);
            }
        }
    }
}

pub unsafe fn button(hwnd: HWND, w: WPARAM, l: LPARAM, label: &str) {
    let item = &*(l as *const DRAWITEMSTRUCT);
    let r = item.rcItem;
    let dpi = GetDpiForWindow(hwnd) as f32 / 96.;
    let size = |n: i32| (n as f32 * dpi).round() as i32;
    let focus = item.itemState & ODS_FOCUS != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let primary = w == IDOK as usize;
    draw(item.hDC, r, |g| {
        let bg = match (primary, pressed) {
            (true, true) => PRIMARY_DOWN,
            (true, false) => PRIMARY,
            (false, true) => RAISED_DOWN,
            (false, false) => RAISED,
        };
        let pad = size(3);
        if focus {
            g.stroke_round(
                rect(1, 1, r.right - 2, r.bottom - 2),
                size(10),
                INK,
                (1.5 * dpi).max(1.),
            );
        }
        let inner = rect(pad, pad, r.right - pad * 2, r.bottom - pad * 2);
        if primary && !pressed {
            g.raw(|| g.round(inner, size(8), crate::prefs::accent()))
        } else {
            g.round(inner, size(8), bg);
        }
        if !primary {
            g.stroke_round(inner, size(8), BORDER_ACTIVE, (1. * dpi).max(1.));
        }
        g.ui_text(
            inner,
            label,
            size(13),
            if item.itemState & ODS_DISABLED != 0 {
                0xff82828c
            } else if primary {
                PRIMARY_INK
            } else {
                INK
            },
            primary,
            1,
        );
    });
}
pub unsafe fn work_area() -> Option<(RECT, u32)> {
    let p = pointer();
    let mon = MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(mon, &mut info) == 0 {
        return None;
    }
    let area = info.rcWork;
    let (mut dpi, mut dy) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
    Some((area, dpi))
}
pub unsafe fn create(
    owner: HWND,
    class_name: &str,
    title: &str,
    proc: WNDPROC,
    size: (i32, i32),
    buttons: &[(i32, &str, i32, i32)],
) -> Option<HWND> {
    let name = wide(class_name);
    let module = GetModuleHandleW(null());
    let class = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: module,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: tray::icon(),
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return None;
    }
    let (area, dpi) = work_area()?;
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let mut r = RECT {
        right: size.0 * dpi as i32 / 96,
        bottom: size.1 * dpi as i32 / 96,
        ..Default::default()
    };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let hwnd = CreateWindowExW(
        0,
        name.as_ptr(),
        wide(title).as_ptr(),
        style,
        (area.left + area.right - width) / 2,
        (area.top + area.bottom - height) / 2,
        width,
        height,
        owner,
        null_mut(),
        module,
        null(),
    );
    if hwnd.is_null() {
        return None;
    }
    for &(id, label, _, _) in buttons {
        let button = CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
            0,
            0,
            0,
            0,
            hwnd,
            id as HMENU,
            module,
            null(),
        );
        if button.is_null() {
            DestroyWindow(hwnd);
            return None;
        }
    }
    Some(hwnd)
}
