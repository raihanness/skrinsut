//! Pins own only the flattened crop. The capture session can drop the desktop
//! immediately, and changing display size or opacity never resamples the export.
use crate::{
    editor::*,
    error,
    graphics::Surface,
    session::{self, down, pointer},
    wide,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const CLASS: &str = "Skrinsut.Pin.v1";
struct Pin {
    image: Surface,
    size: Area,
    zoom: Cell<f64>,
    opacity: Cell<i32>,
    drag: Cell<Option<Pt>>,
    busy: Cell<bool>,
}
thread_local! {
 static PINS:RefCell<HashMap<HWND,Rc<Pin>>>=RefCell::new(HashMap::new());
}
pub fn count() -> usize {
    PINS.with_borrow(HashMap::len)
}
pub fn close_all() {
    let windows = PINS.with_borrow(|pins| pins.keys().copied().collect::<Vec<_>>());
    for hwnd in windows {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}
pub fn open(image: Surface, area: Area) -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(null());
        let name = wide(CLASS);
        let class = WNDCLASSW {
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window),
            hInstance: module,
            lpszClassName: name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_SIZEALL),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            name.as_ptr(),
            wide("Skrinsut pin").as_ptr(),
            WS_POPUP,
            area.x - 1,
            area.y - 1,
            area.w + 2,
            area.h + 2,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return None;
        }
        if SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) == 0 {
            DestroyWindow(hwnd);
            return None;
        }
        let pin = Pin {
            image,
            size: rect(0, 0, area.w, area.h),
            zoom: Cell::new(1.),
            opacity: Cell::new(100),
            drag: Cell::new(None),
            busy: Cell::new(false),
        };
        PINS.with_borrow_mut(|pins| pins.insert(hwnd, Rc::new(pin)));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
        Some(hwnd)
    }
}
impl Pin {
    fn paint(&self, hwnd: HWND) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let border = CreateSolidBrush(0x00343030);
            FrameRect(dc, &r, border);
            DeleteObject(border);
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchBlt(
                dc,
                1,
                1,
                r.right - 2,
                r.bottom - 2,
                self.image.dc,
                0,
                0,
                self.size.w,
                self.size.h,
                SRCCOPY,
            );
            EndPaint(hwnd, &ps);
        }
    }
    fn alpha(&self, hwnd: HWND, percent: i32) {
        let n = percent.clamp(20, 100);
        self.opacity.set(n);
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, (255 * n / 100) as u8, LWA_ALPHA);
        }
    }
    fn resize(&self, hwnd: HWND, zoom: f64, anchor: Pt) {
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r) == 0 {
                return;
            }
            let zoom = zoom
                .clamp(0.1, 6.)
                .min((16380. / self.size.w.max(self.size.h) as f64).max(1.));
            self.zoom.set(zoom);
            let n = |v: i32| ((v as f64 * zoom).round() as i32).max(1) + 2;
            let (w, h) = (n(self.size.w), n(self.size.h));
            let x = anchor.x - (anchor.x - r.left) * w / (r.right - r.left).max(1);
            let y = anchor.y - (anchor.y - r.top) * h / (r.bottom - r.top).max(1);
            SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
    fn menu(&self, hwnd: HWND) -> i32 {
        unsafe {
            let m = CreatePopupMenu();
            let status = format!(
                "Zoom {:.0}%, Opacity {}%",
                self.zoom.get() * 100.,
                self.opacity.get()
            );
            AppendMenuW(m, MF_GRAYED, 0, wide(&status).as_ptr());
            for (id, title) in [
                (1, "Copy image\tCtrl+C"),
                (2, "Save image\tCtrl+S"),
                (3, "Reset view\t0"),
                (4, "Close pin\tEsc"),
            ] {
                if id == 1 || id == 4 {
                    AppendMenuW(m, MF_SEPARATOR, 0, null());
                }
                AppendMenuW(m, MF_STRING, id, wide(title).as_ptr());
            }
            let p = pointer();
            let cmd = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(m);
            cmd
        }
    }
    fn command(&self, hwnd: HWND, cmd: i32) {
        match cmd {
            1 => {
                let copied = Surface::new(self.size.w, self.size.h).is_some_and(|tmp| {
                    tmp.copy(&self.image, self.size, pt(0, 0)) && tmp.clipboard(hwnd)
                });
                if !copied {
                    error(hwnd, "Could not copy the pinned image.")
                } else {
                    crate::feedback(hwnd, crate::Action::Copy)
                }
            }
            2 => {
                self.busy.set(true);
                match session::save_dialog(hwnd, &self.image) {
                    Ok(true) => crate::feedback(hwnd, crate::Action::Save),
                    Ok(false) => (),
                    Err(msg) => error(hwnd, msg),
                }
                self.busy.set(false);
            }
            3 => {
                let mut r = RECT::default();
                unsafe {
                    GetWindowRect(hwnd, &mut r);
                }
                self.resize(hwnd, 1., pt((r.left + r.right) / 2, (r.top + r.bottom) / 2));
                self.alpha(hwnd, 100)
            }
            4 => unsafe {
                DestroyWindow(hwnd);
            },
            _ => (),
        }
    }
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCDESTROY {
        PINS.with_borrow_mut(|pins| pins.remove(&hwnd));
        return DefWindowProcW(hwnd, msg, w, l);
    }
    // Keep a strong reference across reentrant messages from menus and dialogs.
    let Some(pin) = PINS.with_borrow(|pins| pins.get(&hwnd).cloned()) else {
        return DefWindowProcW(hwnd, msg, w, l);
    };
    match msg {
        WM_PAINT => pin.paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_CLOSE if pin.busy.get() => return 0,
        WM_LBUTTONDOWN => {
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r);
            let p = pointer();
            pin.drag.set(Some(pt(p.x - r.left, p.y - r.top)));
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            if let Some(d) = pin.drag.get() {
                let p = pointer();
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    p.x - d.x,
                    p.y - d.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            pin.drag.set(None);
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
        }
        WM_MOUSEWHEEL => {
            let delta = (w >> 16) as i16 as f64 / 120.;
            if w & 8 != 0 {
                pin.alpha(hwnd, pin.opacity.get() + (delta * 10.).round() as i32)
            } else {
                pin.resize(hwnd, pin.zoom.get() * 1.15_f64.powf(delta), pointer())
            }
        }
        WM_LBUTTONDBLCLK => pin.command(hwnd, 4),
        WM_RBUTTONUP => pin.command(hwnd, pin.menu(hwnd)),
        WM_KEYDOWN => match w as u16 {
            VK_ESCAPE => pin.command(hwnd, 4),
            VK_0 => pin.command(hwnd, 3),
            VK_C if down(VK_CONTROL) => pin.command(hwnd, 1),
            VK_S if down(VK_CONTROL) => pin.command(hwnd, 2),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        },
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}
