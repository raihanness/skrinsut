//! A non-activating popup. Only the encoded selection survives a failed upload.
use super::{busy, color, error, open, run, tray, wide, Job, MODAL};
use crate::{
    dialog::*,
    editor::{pt, rect, Area, Pt},
    graphics::{Canvas, Surface},
    session,
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::Arc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

const W: i32 = 456;
const H: i32 = 174;
const TIMEOUT: Duration = Duration::from_secs(5);
#[derive(Clone)]
enum Phase {
    Sending(String),
    Success {
        url: String,
        copied: Option<bool>,
    },
    Failed {
        job: Arc<Job>,
        message: &'static str,
    },
}
struct Popup {
    hwnd: HWND,
    owner: HWND,
    thumbnail: Option<Surface>,
    phase: Phase,
    since: Instant,
    auto_close: bool,
    hover: Option<Action>,
}
thread_local! {static POPUP:RefCell<Option<Popup>>=const{RefCell::new(None)};}
thread_local! {static PREVIEW:RefCell<Option<Surface>>=const{RefCell::new(None)};}
// Downsample the flattened selection before the full frame is released.
// Only the UI thread owns the thumbnail, never the network worker.
pub(super) fn prepare(image: &Surface) {
    PREVIEW.take();
    if !crate::prefs::get().thumbnail || !tray::notifications() {
        return;
    }
    let (w, h) = image.size();
    if w <= 0 || h <= 0 {
        return;
    }
    let scale = (240. / w as f32).min(108. / h as f32).min(1.);
    let (tw, th) = (
        (w as f32 * scale).round().max(1.) as i32,
        (h as f32 * scale).round().max(1.) as i32,
    );
    if let Some(thumb) = Surface::new(tw, th) {
        unsafe {
            SetStretchBltMode(thumb.dc, HALFTONE);
            SetBrushOrgEx(thumb.dc, 0, 0, null_mut());
            if StretchBlt(thumb.dc, 0, 0, tw, th, image.dc, 0, 0, w, h, SRCCOPY) != 0 {
                PREVIEW.set(Some(thumb));
            }
        }
    }
}
pub(super) fn discard_preview() {
    PREVIEW.take();
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    Close,
    Primary,
    Secondary,
}
impl Action {
    fn bounds(self) -> Area {
        match self {
            Self::Close => rect(W - 44, 10, 32, 32),
            Self::Primary => rect(20, 120, 114, 34),
            Self::Secondary => rect(144, 120, 120, 34),
        }
    }
}
fn hit(p: Pt, sending: bool) -> Option<Action> {
    [Action::Close, Action::Primary, Action::Secondary]
        .into_iter()
        .find(|a| (!sending || *a == Action::Close) && a.bounds().has(p))
}
fn scaled(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}
fn render(g: &Canvas, dpi: u32, phase: &Phase, hover: Option<Action>, elapsed: Duration) {
    let s = |n| scaled(n, dpi);
    let area = |x, y, w, h| rect(s(x), s(y), s(w), s(h));
    let (title, body, status, accent, buttons) = match phase {
        Phase::Sending(host) => (
            "Uploading screenshot",
            host.as_str(),
            "Sending PNG",
            SECONDARY,
            None,
        ),
        Phase::Success { url, copied } => {
            let info = if copied.is_none() {
                if url.starts_with("http://") {
                    "Local link ready. Only works on this PC."
                } else {
                    "Share link ready"
                }
            } else if *copied == Some(false) {
                "Clipboard busy. Click Copy link."
            } else if url.starts_with("http://") {
                "Link copied. Only works on this PC."
            } else {
                "Link copied to clipboard"
            };
            (
                "Screenshot uploaded",
                url.as_str(),
                info,
                0xff4cc38a,
                Some(["Copy link", "Open"]),
            )
        }
        Phase::Failed { job, message } => (
            "Upload failed",
            *message,
            job.settings.authority(),
            DANGER,
            Some(["Retry", "Save locally"]),
        ),
    };
    g.fill(area(0, 0, W, H), BORDER_ACTIVE);
    g.fill(area(1, 1, W - 2, H - 2), BACK);
    g.round(area(21, 22, 9, 9), s(5), accent);
    g.ui_text(area(38, 11, W - 90, 30), title, s(17), INK, true, 0);
    g.ui_text(area(19, 41, W - 40, 21), status, s(14), SECONDARY, false, 0);
    let close = Action::Close.bounds();
    if hover == Some(Action::Close) {
        g.round(area(close.x, close.y, close.w, close.h), s(8), RAISED_DOWN);
    }
    for d in [-1, 1] {
        g.line(
            &[pt(s(W - 33), s(26 + d * 5)), pt(s(W - 23), s(26 - d * 5))],
            INK,
            1.5 * dpi as f32 / 96.,
        );
    }
    if let Some(labels) = buttons {
        g.paragraph(area(19, 69, W - 38, 48), body, s(14), INK);
        for (action, text) in [Action::Primary, Action::Secondary].into_iter().zip(labels) {
            let r = action.bounds();
            let primary = action == Action::Primary;
            let bg = match (primary, hover == Some(action)) {
                (true, true) => PRIMARY_DOWN,
                (true, false) => PRIMARY,
                (false, true) => RAISED_DOWN,
                (false, false) => RAISED,
            };
            let bounds = area(r.x, r.y, r.w, r.h);
            g.round(bounds, s(8), bg);
            g.ui_text(
                bounds,
                text,
                s(14),
                if primary { PRIMARY_INK } else { INK },
                primary,
                1,
            );
        }
    } else {
        g.paragraph(area(19, 72, W - 38, 48), body, s(15), INK);
        g.round(area(20, 136, W - 40, 4), s(2), RAISED_DOWN);
        let t = (elapsed.as_secs_f32() * 2.8).cos();
        let x = 20 + ((1. - t) * 0.5 * (W - 144) as f32) as i32;
        g.round(area(x, 136, 104, 4), s(2), PRIMARY);
    }
}
fn close() {
    if let Some(p) = POPUP.take() {
        unsafe {
            DestroyWindow(p.hwnd);
        }
    }
}
fn show(owner: HWND, phase: Phase) -> bool {
    close();
    unsafe {
        let Some((work, dpi)) = work_area() else {
            return false;
        };
        let name = wide("Skrinsut.Upload");
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return false;
        }
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            name.as_ptr(),
            wide("Skrinsut Cloud").as_ptr(),
            WS_POPUP,
            work.right - scaled(W + 16, dpi),
            work.bottom - scaled(H + 16, dpi),
            scaled(W, dpi),
            scaled(H, dpi),
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return false;
        }
        let interval = if matches!(phase, Phase::Sending(_)) {
            33
        } else {
            100
        };
        POPUP.set(Some(Popup {
            hwnd,
            owner,
            thumbnail: if matches!(phase, Phase::Success { .. }) {
                PREVIEW.take()
            } else {
                None
            },
            phase,
            since: Instant::now(),
            auto_close: tray::auto_close(),
            hover: None,
        }));
        // Exercise real window messages in tests without covering the user's screen.
        #[cfg(test)]
        SetWindowPos(
            hwnd,
            null_mut(),
            -32000,
            -32000,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, 1, interval, None);
        UpdateWindow(hwnd);
        true
    }
}
pub(super) fn started(owner: HWND, host: String) {
    close();
    if tray::notifications() {
        show(owner, Phase::Sending(host));
    }
}
pub(super) fn success(owner: HWND, url: String, copied: Option<bool>) {
    let visible = POPUP.with_borrow(Option::is_some);
    if visible && tray::notifications() && show(owner, Phase::Success { url, copied }) {
        return;
    }
    close();
    discard_preview();
    if copied == Some(false) {
        tray::notice(
            owner,
            "Uploaded. Use Copy last share link in the tray menu.",
        );
    }
}
pub(super) fn failure(owner: HWND, job: Arc<Job>, message: &'static str) {
    discard_preview();
    if tray::notifications()
        && show(
            owner,
            Phase::Failed {
                job: job.clone(),
                message,
            },
        )
    {
        return;
    }
    close();
    let prev = MODAL.replace(true);
    let msg = format!(
        "Upload to {} failed.\n\n{message}\n\nSave the PNG locally?",
        job.settings.authority()
    );
    if unsafe {
        MessageBoxW(
            owner,
            wide(&msg).as_ptr(),
            wide("Skrinsut Cloud").as_ptr(),
            MB_YESNO | MB_ICONWARNING,
        )
    } == IDYES
    {
        if let Err(msg) = session::save_bytes(owner, &job.png) {
            error(owner, msg)
        }
    }
    MODAL.set(prev);
}
pub(super) fn before_capture(owner: HWND) -> bool {
    if POPUP.with_borrow(|p| matches!(p.as_ref().map(|p| &p.phase), Some(Phase::Failed { .. }))) {
        MODAL.set(true);
        let discard = unsafe {
            MessageBoxW(
                owner,
                wide("Discard the failed upload and start a new capture?").as_ptr(),
                wide("Skrinsut Cloud").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_TOPMOST,
            )
        };
        MODAL.set(false);
        if discard != IDYES {
            return false;
        }
    }
    close();
    true
}
fn click(point: Pt) {
    if MODAL.get() {
        return;
    }
    let Some((hwnd, owner, phase)) =
        POPUP.with_borrow(|p| p.as_ref().map(|p| (p.hwnd, p.owner, p.phase.clone())))
    else {
        return;
    };
    let Some(action) = hit(point, matches!(phase, Phase::Sending(_))) else {
        return;
    };
    MODAL.set(true);
    let result = match (action, phase) {
        (Action::Close, _) => {
            close();
            Ok(())
        }
        (Action::Primary, Phase::Success { url, .. }) => {
            let copied = Some(color::copy_text(owner, &url));
            POPUP.with_borrow_mut(|p| {
                if let Some(p) = p {
                    p.phase = Phase::Success { url, copied };
                    p.since = Instant::now();
                }
            });
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
            Ok(())
        }
        (Action::Secondary, Phase::Success { url, .. }) => open(owner, &url),
        (Action::Primary, Phase::Failed { job, .. }) if !busy() => run(owner, job),
        (Action::Secondary, Phase::Failed { job, .. }) => {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            let saved = session::save_bytes(owner, &job.png);
            if let Ok(true) = saved {
                close()
            } else {
                unsafe {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
            }
            saved.map(|_| ())
        }
        _ => Ok(()),
    };
    if let Err(msg) = result {
        error(owner, msg)
    }
    MODAL.set(false);
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_ERASEBKGND => return 1,
        WM_CLOSE => close(),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let dpi = GetDpiForWindow(hwnd);
            POPUP.with_borrow(|p| {
                if let Some(p) = p {
                    draw(dc, r, |g| {
                        render(g, dpi, &p.phase, p.hover, p.since.elapsed())
                    });
                    if let Some(img) = &p.thumbnail {
                        let (w, h) = img.size();
                        let size = (scaled(120, dpi) as f32 / w as f32)
                            .min(scaled(48, dpi) as f32 / h as f32)
                            .min(1.);
                        let tw = (w as f32 * size).round().max(1.) as i32;
                        let th = (h as f32 * size).round().max(1.) as i32;
                        SetStretchBltMode(dc, HALFTONE);
                        SetBrushOrgEx(dc, 0, 0, null_mut());
                        StretchBlt(
                            dc,
                            scaled(W - 20, dpi) - tw,
                            scaled(135, dpi) - th / 2,
                            tw,
                            th,
                            img.dc,
                            0,
                            0,
                            w,
                            h,
                            SRCCOPY,
                        );
                    }
                }
            });
            EndPaint(hwnd, &ps);
        }
        WM_TIMER => {
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor);
            ScreenToClient(hwnd, &mut cursor);
            let dpi = GetDpiForWindow(hwnd) as i32;
            let point = pt(cursor.x * 96 / dpi, cursor.y * 96 / dpi);
            let expire = POPUP.with_borrow_mut(|p| {
                let Some(p) = p else { return false };
                let sending = matches!(p.phase, Phase::Sending(_));
                let next = hit(point, sending);
                if sending || next != p.hover {
                    p.hover = next;
                    InvalidateRect(hwnd, null(), 0);
                }
                if !sending && rect(0, 0, W, H).has(point) {
                    p.since = Instant::now();
                }
                p.auto_close
                    && matches!(p.phase, Phase::Success { .. })
                    && p.since.elapsed() >= TIMEOUT
            });
            if expire {
                close()
            }
        }
        WM_LBUTTONUP => {
            let dpi = GetDpiForWindow(hwnd) as i32;
            click(pt(
                l as i16 as i32 * 96 / dpi,
                (l >> 16) as i16 as i32 * 96 / dpi,
            ));
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popup_lifetime() {
        let _gdip = crate::tests::GdiPlus::start();
        let current = || POPUP.with_borrow(|p| p.as_ref().unwrap().hwnd);
        let expire = || {
            POPUP.with_borrow_mut(|p| p.as_mut().unwrap().since = Instant::now() - TIMEOUT);
            unsafe {
                SendMessageW(current(), WM_TIMER, 1, 0);
            }
        };
        let owner = null_mut();
        assert!(show(owner, Phase::Sending("shots.example.com".into())));
        let first = current();
        unsafe {
            assert_eq!(
                SendMessageW(first, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            assert_ne!(
                GetWindowLongW(first, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
                0
            );
        }
        expire();
        assert_eq!(first, current());
        assert!(show(
            owner,
            Phase::Success {
                url: "https://shots.example.com/s/test".into(),
                copied: Some(true)
            }
        ));
        assert_eq!(unsafe { IsWindow(first) }, 0);
        POPUP.with_borrow_mut(|p| p.as_mut().unwrap().auto_close = false);
        expire();
        assert!(POPUP.with_borrow(Option::is_some));
        POPUP.with_borrow_mut(|p| p.as_mut().unwrap().auto_close = true);
        expire();
        assert!(POPUP.with_borrow(Option::is_none));
        let settings = super::super::Settings::parse(&format!(
            "server=https://shots.example.com\ntoken={}",
            "a".repeat(43)
        ))
        .unwrap();
        let job = Arc::new(Job {
            password: None,
            settings,
            png: vec![1, 2, 3],
        });
        assert!(show(
            owner,
            Phase::Failed {
                job: job.clone(),
                message: "Failed"
            }
        ));
        expire();
        assert_eq!(Arc::strong_count(&job), 2);
        click(Action::Close.bounds().center());
        assert_eq!(Arc::strong_count(&job), 1);
        assert!(POPUP.with_borrow(Option::is_none));
    }
    #[test]
    fn render_notifications() {
        let _gdip = crate::tests::GdiPlus::start();
        let origin = "https://shots.example.com";
        let settings =
            super::super::Settings::parse(&format!("server={origin}\ntoken={}", "x".repeat(43)))
                .unwrap();
        let job = Arc::new(Job {
            password: None,
            settings,
            png: vec![],
        });
        for (name, phase) in [
            ("uploading", Phase::Sending("shots.example.com".into())),
            (
                "uploaded",
                Phase::Success {
                    url: format!("{origin}/s/Px3BkYH7g2M6F9CNpV5LtQ8R"),
                    copied: Some(true),
                },
            ),
            (
                "failed",
                Phase::Failed {
                    job,
                    message: super::super::NETWORK,
                },
            ),
        ] {
            let image = crate::graphics::Surface::new(W, H).unwrap();
            render(
                &Canvas::new(&image).unwrap(),
                96,
                &phase,
                None,
                Duration::ZERO,
            );
            assert!(image.png(&wide(&format!("target/{name}.png"))));
        }
        assert_eq!(hit(pt(40, 132), true), None);
        assert!(hit(pt(40, 132), false) == Some(Action::Primary));
    }
}
