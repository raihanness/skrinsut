#![windows_subsystem = "windows"]
mod cloud;
mod color;
mod dialog;
mod dimensions;
mod editor;
mod effects;
mod graphics;
mod http;
mod output;
mod pin;
mod prefs;
mod session;
mod settings;
mod shortcut;
#[cfg(test)]
mod tests;
mod tray;
mod ui;
mod update;

use session::{pointer, Session};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use ui::Action;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus as gp},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::NIM_ADD, WindowsAndMessaging::*},
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn error(hwnd: HWND, msg: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(msg).as_ptr(),
            wide("Skrinsut").as_ptr(),
            MB_OK | MB_ICONWARNING | MB_TOPMOST,
        );
    }
}
thread_local! {
 static CURRENT:RefCell<Option<Session>>=const{RefCell::new(None)};
 static MODAL:Cell<bool>=const{Cell::new(false)};
 static LAST_REGION:Cell<Option<(editor::Area,editor::Area)>>=const{Cell::new(None)};
 static DELAY:Cell<Option<std::time::Instant>>=const{Cell::new(None)};
 static TASKBAR:Cell<u32>=const{Cell::new(u32::MAX)};
}
// Window messages may nest during focus changes, mouse capture and native dialogs.
// Release the borrow before calling back into the window manager.
fn with_session<T>(f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    CURRENT.with_borrow_mut(|slot| slot.as_mut().map(f))
}
fn active() -> bool {
    CURRENT.with_borrow(Option::is_some)
}
// Keep only coordinates for repeat. Canceled edits never replace the last capture.
fn complete(hwnd: HWND) {
    with_session(|s| {
        if s.region_mode {
            if let Some(c) = s.editor.crop {
                LAST_REGION.set(Some((s.bounds, c)));
            }
        }
    });
    dismiss(hwnd);
}

const DELAY_TIMER: usize = 2;
fn delay_pending() -> bool {
    DELAY.get().is_some()
}
fn cancel_delay(hwnd: HWND) {
    if DELAY.take().is_some() {
        unsafe {
            KillTimer(hwnd, DELAY_TIMER);
        }
    }
}
fn schedule(hwnd: HWND, seconds: u32) {
    if active() || MODAL.get() {
        return;
    }
    cancel_delay(hwnd);
    let duration = std::time::Duration::from_secs(seconds.into());
    if unsafe { SetTimer(hwnd, DELAY_TIMER, seconds * 1000, None) } != 0 {
        DELAY.set(Some(std::time::Instant::now() + duration));
    } else {
        error(hwnd, "Could not start the capture timer.");
    }
}
fn dismiss(hwnd: HWND) {
    unsafe {
        KillTimer(hwnd, 1);
        if let Some(s) = CURRENT
            .take()
            .filter(|s| !s.standalone && s.editor.crop.is_some() && !s.editor.dragging())
        {
            prefs::remember(&s.editor, s.bounds, s.region_mode);
        }
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
        ShowWindow(hwnd, SW_HIDE);
        // A hidden full-desktop window can keep a large compositor surface alive.
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            1,
            1,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE,
        );
    }
}
fn begin(hwnd: HWND, mode: usize) {
    cancel_delay(hwnd);
    unsafe {
        if cloud::busy() {
            tray::notice(hwnd, "An upload is still in progress.");
            return;
        }
        if MODAL.get() {
            return;
        }
        if mode == 4 && active() {
            if with_session(|s| !s.picking && !s.editor.dragging()) == Some(true) {
                action(hwnd, Action::Picker);
                InvalidateRect(hwnd, null(), 0);
            }
            return;
        }
        if !active() {
            if !cloud::before_capture(hwnd) {
                return;
            }
            let Some(session) = Session::capture(mode) else {
                error(
                    hwnd,
                    "Could not capture this desktop. Check available memory and try again.",
                );
                return;
            };
            let b = session.bounds;
            CURRENT.set(Some(session));
            SetWindowPos(hwnd, HWND_TOPMOST, b.x, b.y, b.w, b.h, SWP_SHOWWINDOW);
            InvalidateRect(hwnd, null(), 0);
            UpdateWindow(hwnd);
        }
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}
fn action(hwnd: HWND, cmd: Action) {
    match cmd {
        Action::Upload => {
            if with_session(|s| s.editor.crop.is_some()) != Some(true) {
                return;
            }
            MODAL.set(true);
            if let Err(msg) = cloud::start(hwnd, false) {
                error(hwnd, msg)
            }
            MODAL.set(false);
        }
        Action::Cancel => dismiss(hwnd),
        Action::Favorite(c) => {
            if let Err(msg) = color::toggle(c) {
                error(hwnd, msg);
            }
        }
        Action::Export(json) => {
            if let Some(text) = with_session(|s| s.export_palette(json)) {
                if color::copy_text(hwnd, &text) {
                    with_session(|s| s.apply(Action::Blank));
                } else {
                    error(hwnd, "Could not copy the palette.")
                }
            }
        }
        Action::Swatch(c) | Action::Color(c) if session::down(VK_CONTROL) => {
            if color::copy_text(hwnd, &color::value(c, 0)) {
                color::remember(c);
                with_session(|s| s.apply(Action::Blank));
            } else {
                MODAL.set(true);
                error(hwnd, "Could not copy the color. Try again.");
                MODAL.set(false);
            }
        }
        Action::Picker => {
            if with_session(Session::picker) == Some(false) {
                error(hwnd, "Could not prepare the color picker.")
            }
        }
        Action::Sample => {
            let Some(c) = with_session(|s| s.sample()).flatten() else {
                return;
            };
            let standalone = with_session(|s| s.standalone) == Some(true);
            if (standalone || !session::down(VK_SHIFT))
                && !color::copy_text(hwnd, &color::value(c, color::FORMAT.get()))
            {
                MODAL.set(true);
                error(hwnd, "Could not copy the color. Try again.");
                MODAL.set(false);
                return;
            }
            color::remember(c);
            if standalone {
                dismiss(hwnd)
            } else {
                with_session(|s| {
                    s.leave_picker();
                    s.apply(Action::Color(c))
                });
            }
        }
        Action::Copy | Action::Save | Action::QuickSave | Action::CopySave | Action::Pin => {
            if !with_session(|s| s.editor.crop.is_some()).unwrap_or(false) {
                return;
            }
            MODAL.set(true);
            let mut opened_pin = None;
            let result = match with_session(Session::output).flatten() {
                None => Err("Could not render the selection."),
                Some(img) if cmd == Action::CopySave => output::quick(&img).and_then(|_| {
                    if img.clipboard(hwnd) {
                        Ok(true)
                    } else {
                        Err("Screenshot saved. The clipboard is busy. Press Ctrl+C to retry copying.")
                    }
                }),
                Some(img) if cmd == Action::QuickSave => output::quick(&img),
                Some(img) if cmd == Action::Save => session::save_dialog(hwnd, &img),
                Some(img) if cmd == Action::Pin => with_session(|s| s.pin_bounds())
                    .flatten()
                    .and_then(|area| pin::open(img, area))
                    .map(|pin| {
                        opened_pin = Some(pin);
                        true
                    })
                    .ok_or("Could not create a floating pin."),
                Some(img) => {
                    if img.clipboard(hwnd) {
                        Ok(true)
                    } else {
                        Err("The clipboard is busy. Try copying again.")
                    }
                }
            };
            match result {
                Ok(true) => {
                    complete(hwnd);
                    if cmd != Action::Pin {
                        feedback(hwnd, cmd);
                    }
                    if let Some(pin) = opened_pin {
                        unsafe {
                            SetForegroundWindow(pin);
                        }
                    }
                }
                Ok(false) => (),
                Err(msg) => error(hwnd, msg),
            }
            MODAL.set(false);
        }
        _ => {
            with_session(|s| s.apply(cmd));
        }
    }
}
fn feedback(hwnd: HWND, cmd: Action) {
    prefs::sound();
    if prefs::get().feedback {
        tray::feedback(
            hwnd,
            match cmd {
                Action::Copy => "Screenshot copied",
                Action::CopySave => "Screenshot copied and saved",
                _ => "Screenshot saved",
            },
        );
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == TASKBAR.get() {
        tray::notify(hwnd, NIM_ADD);
        return 0;
    }
    match msg {
        cloud::DONE => {
            cloud::finish(hwnd);
            return 0;
        }
        WM_HOTKEY => {
            if let Some(mode) = tray::hotkey_mode(w) {
                begin(hwnd, mode);
            }
            return 0;
        }
        tray::BEGIN => {
            begin(hwnd, w);
            return 0;
        }
        tray::TRAY => {
            if !MODAL.get() {
                match l as u32 {
                    WM_LBUTTONUP => {
                        PostMessageW(hwnd, tray::BEGIN, 1, 0);
                    }
                    WM_RBUTTONUP => {
                        tray::menu(hwnd);
                    }
                    _ => (),
                }
            }
            return 0;
        }
        WM_SETTINGCHANGE => {
            prefs::set(prefs::get());
            return 0;
        }
        WM_TIMER if w == DELAY_TIMER => {
            if let Some(due) = DELAY.get() {
                // A queued tick can belong to a previous, canceled countdown.
                let left = due.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    cancel_delay(hwnd);
                    if !MODAL.get() && !active() {
                        begin(hwnd, 1);
                    }
                } else if SetTimer(hwnd, DELAY_TIMER, left.as_millis().max(1) as u32, None) == 0 {
                    cancel_delay(hwnd);
                }
            }
            return 0;
        }
        WM_TIMER if w == 1 => {
            if with_session(|s| s.animating()) != Some(true) {
                KillTimer(hwnd, 1);
            }
            if active() {
                InvalidateRect(hwnd, null(), 0);
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            with_session(|s| s.paint(dc));
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_DISPLAYCHANGE | WM_CANCELMODE if active() && !MODAL.get() => {
            dismiss(hwnd);
            return 0;
        }
        WM_CLOSE if active() => {
            if !MODAL.get() {
                dismiss(hwnd)
            }
            return 0;
        }
        WM_CLOSE | tray::EXIT => {
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            pin::close_all();
            tray::close(hwnd);
            PostQuitMessage(0);
            return 0;
        }
        _ => (),
    }
    if MODAL.get() || !active() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let mouse = || editor::pt(l as i16 as i32, (l >> 16) as i16 as i32);
    match msg {
        WM_SETCURSOR => {
            let p = pointer();
            if let Some(id) = with_session(|s| s.cursor(s.local(p))) {
                SetCursor(LoadCursorW(null_mut(), id));
            }
            return 1;
        }
        WM_MOUSEWHEEL => {
            with_session(|s| s.scroll((w >> 16) as i16 as i32));
        }
        WM_LBUTTONDBLCLK if with_session(|s| s.double_click(mouse())) == Some(true) => {
            action(hwnd, Action::Copy)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            if let Some(cmd) = with_session(|s| s.press(mouse())).flatten() {
                action(hwnd, cmd)
            } else if with_session(|s| s.editor.dragging()) == Some(true) {
                SetCapture(hwnd);
            }
        }
        WM_MOUSEMOVE => {
            if with_session(|s| s.move_mouse(mouse())) != Some(true) {
                return 0;
            }
            if with_session(|s| s.animating()) == Some(true) {
                SetTimer(hwnd, 1, 16, None);
            }
        }
        WM_LBUTTONUP => {
            let cmd = with_session(|s| s.release(mouse())).flatten();
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            if let Some(cmd) = cmd {
                action(hwnd, cmd);
            }
        }
        WM_CAPTURECHANGED => {
            let p = pointer();
            with_session(|s| s.release(s.local(p)));
        }
        WM_RBUTTONDOWN if with_session(|s| s.over_upload(mouse())) == Some(true) => {
            MODAL.set(true);
            if let Err(msg) = cloud::start(hwnd, true) {
                error(hwnd, msg);
            }
            MODAL.set(false);
        }
        WM_RBUTTONDOWN => dismiss(hwnd),
        WM_KEYDOWN => {
            if let Some(cmd) = with_session(|s| s.key(w as u16)).flatten() {
                action(hwnd, cmd)
            }
        }
        WM_CHAR => {
            with_session(|s| s.character(w as u16));
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    InvalidateRect(hwnd, null(), 0);
    0
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide("Skrinsut.Capture.v1");
        let tray_only = std::env::args_os().any(|a| a == "--tray");
        let existing = FindWindowW(class.as_ptr(), null());
        if !existing.is_null() {
            if !tray_only {
                let mut pid = 0;
                GetWindowThreadProcessId(existing, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(existing, tray::BEGIN, 1, 0);
            }
            return;
        }
        if let Err(msg) = prefs::init() {
            error(null_mut(), msg);
            return;
        }
        let mut token = 0;
        let opts = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        if gp::GdiplusStartup(&mut token, &opts, null_mut()) != 0 {
            error(null_mut(), "GDI+ could not start.");
            return;
        }
        let fonts = graphics::Fonts::load();
        let h = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: h,
            lpszClassName: class.as_ptr(),
            hIcon: tray::icon(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("Skrinsut").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            h,
            null(),
        );
        if hwnd.is_null() {
            error(null_mut(), "Could not create the capture window.");
            return;
        }
        TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        tray::init(hwnd);
        if !tray_only {
            begin(hwnd, 1)
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CURRENT.take();
        drop(fonts);
        gp::GdiplusShutdown(token);
    }
}
