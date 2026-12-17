//! Region capture uses a global Windows hotkey. Recording only reads messages
//! delivered to the settings window, with no background keyboard hook.
use crate::{
    editor::rect,
    graphics::{Canvas, Surface},
    session::{down, pointer},
    tray, wide, MODAL,
};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: u32,
    pub key: u16,
}

// These indices are also the preference format used up to v0.4.0.
pub const FALLBACKS: [Shortcut; 4] = [
    Shortcut::new(0, VK_SNAPSHOT),
    Shortcut::new(MOD_CONTROL | MOD_SHIFT, VK_F12),
    Shortcut::new(MOD_CONTROL | MOD_ALT, VK_S),
    Shortcut::new(MOD_CONTROL | MOD_SHIFT, VK_4),
];
const MASK: u32 = MOD_CONTROL | MOD_SHIFT | MOD_ALT | MOD_WIN;

impl Shortcut {
    const fn new(modifiers: u32, key: u16) -> Self {
        Self { modifiers, key }
    }
    pub fn parse(value: &str) -> Option<Self> {
        let Some((mods, key)) = value.split_once(':') else {
            return FALLBACKS.get(value.parse::<usize>().ok()?).copied();
        };
        Self::checked(mods.parse().ok()?, key.parse().ok()?)
    }
    pub fn encode(self) -> String {
        format!("{}:{}", self.modifiers, self.key)
    }
    fn checked(modifiers: u32, key: u16) -> Option<Self> {
        if modifiers & !MASK != 0
            || !(VK_BACK..=254).contains(&key)
            || is_modifier(key)
            || matches!(key, VK_PACKET | VK_PROCESSKEY | VK_ESCAPE)
            || key == VK_RETURN && modifiers == 0
            || key == VK_TAB && modifiers & !MOD_SHIFT == 0
            || key == VK_F4 && modifiers == MOD_ALT
        {
            None
        } else {
            Some(Self::new(modifiers, key))
        }
    }
    pub fn label(self) -> String {
        Self::format(self.modifiers, &key_name(self.key))
    }
    fn format(modifiers: u32, name: &str) -> String {
        let mut parts = vec![];
        for (flag, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
            (MOD_WIN, "Win"),
        ] {
            if modifiers & flag != 0 {
                parts.push(name);
            }
        }
        parts.push(name);
        parts.join(" + ")
    }
    fn typing_key(self) -> bool {
        self.modifiers & !MOD_SHIFT == 0 && !matches!(self.key, VK_SNAPSHOT | VK_F1..=VK_F24)
    }
}
fn is_modifier(vk: u16) -> bool {
    matches!(
        vk,
        VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN | VK_LSHIFT..=VK_RMENU
    )
}
fn held() -> u32 {
    let mut flags = 0;
    for (key, flag) in [
        (VK_CONTROL, MOD_CONTROL),
        (VK_MENU, MOD_ALT),
        (VK_SHIFT, MOD_SHIFT),
        (VK_LWIN, MOD_WIN),
        (VK_RWIN, MOD_WIN),
    ] {
        if down(key) {
            flags |= flag;
        }
    }
    flags
}
fn key_name(key: u16) -> String {
    match key {
        VK_SNAPSHOT => return "Print Screen".into(),
        VK_F1..=VK_F24 => return format!("F{}", key - VK_F1 + 1),
        VK_0..=VK_9 | VK_A..=VK_Z => return (key as u8 as char).to_string(),
        VK_NUMPAD0..=VK_NUMPAD9 => return format!("Num {}", key - VK_NUMPAD0),
        _ => {}
    }
    unsafe {
        let scan = MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC_EX);
        let extended = if scan & 0xff00 == 0xe000 { 1 << 24 } else { 0 };
        let mut buf = [0u16; 48];
        let n = GetKeyNameTextW(
            ((scan & 255) as i32) << 16 | extended,
            buf.as_mut_ptr(),
            buf.len() as i32,
        );
        if n > 0 {
            return String::from_utf16_lossy(&buf[..n as usize]);
        }
    }
    format!("Key {key}")
}

const RESET: i32 = 3;
const BUTTONS: [(i32, &str, i32, i32); 3] = [
    (IDOK, "Save", 348, 92),
    (IDCANCEL, "Cancel", 252, 88),
    (RESET, "Use Print Screen", 24, 148),
];
const BACK: u32 = 0xff141416;
const WELL: u32 = 0xff0f0f11;
const RAISED: u32 = 0xff222226;
const RAISED_DOWN: u32 = 0xff2f2f35;
const BORDER_ACTIVE: u32 = 0xff4c4c56;
const DIVIDER: u32 = 0xff26262c;
const PRIMARY: u32 = 0xffededef;
const PRIMARY_DOWN: u32 = 0xffd4d4d8;
const PRIMARY_INK: u32 = 0xff111113;
const INK: u32 = 0xffededef;
const SECONDARY: u32 = 0xffa1a1aa;
const WARN: u32 = 0xffe0a54b;
const ERROR: u32 = 0xffe5585d;

#[derive(Clone, Copy, Default)]
struct Recorder {
    active: Option<Shortcut>,
    pending: Option<Shortcut>,
    error: Option<&'static str>,
    preview: u32,
}
thread_local! { static STATE:Cell<Recorder>=Cell::new(Recorder::default()); }

fn select(hwnd: HWND, key: Shortcut) {
    STATE.set(Recorder {
        pending: Some(key),
        error: None,
        preview: 0,
        ..STATE.get()
    });
    unsafe {
        SetFocus(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn draw(dc: HDC, r: RECT, render: impl FnOnce(&Canvas)) {
    if let Some(surface) = Surface::new(r.right, r.bottom) {
        if let Some(canvas) = Canvas::new(&surface) {
            canvas.fill(rect(0, 0, r.right, r.bottom), BACK);
            render(&canvas);
            drop(canvas);
            unsafe {
                BitBlt(dc, 0, 0, r.right, r.bottom, surface.dc, 0, 0, SRCCOPY);
            }
        }
    }
}

fn paint(hwnd: HWND, dc: HDC, bounds: RECT) {
    let state = STATE.get();
    let dpi = unsafe { GetDpiForWindow(hwnd) as f32 / 96. };
    let scale = |n: i32| (n as f32 * dpi).round() as i32;
    let area = |x, y, w, h| rect(scale(x), scale(y), scale(w), scale(h));
    let stroke_w = (1. * dpi).max(1.);
    let current = state
        .active
        .map_or_else(|| "Tray only".into(), Shortcut::label);
    let label = if state.preview != 0 {
        Some(Shortcut::format(state.preview, "..."))
    } else {
        state.pending.map(Shortcut::label)
    };
    let (hint, color) = if let Some(error) = state.error {
        (error, ERROR)
    } else if state.pending.is_some_and(Shortcut::typing_key) {
        ("Triggers captures while typing", WARN)
    } else {
        (
            "Press a key or combination, then save. Esc cancels.",
            SECONDARY,
        )
    };
    draw(dc, bounds, |g| {
        g.ui_text(
            area(24, 20, 416, 28),
            "Capture shortcut",
            scale(18),
            INK,
            true,
            0,
        );
        g.ui_text(
            area(24, 48, 416, 20),
            &format!("Current: {current}"),
            scale(13),
            SECONDARY,
            false,
            0,
        );
        let well = area(24, 84, 416, 60);
        g.round(well, scale(10), WELL);
        g.stroke_round(
            well,
            scale(10),
            if state.error.is_some() {
                ERROR
            } else if state.preview != 0 {
                INK
            } else {
                BORDER_ACTIVE
            },
            stroke_w,
        );
        if let Some(text) = label {
            let parts: Vec<&str> = text.split(" + ").collect();
            let cap_h = scale(30);
            let plus_w = scale(20);
            let widths: Vec<i32> = parts
                .iter()
                .map(|p| scale((p.len() as i32 * 9 + 20).max(36)))
                .collect();
            let total: i32 =
                widths.iter().sum::<i32>() + plus_w * (parts.len().saturating_sub(1) as i32);
            if total <= well.w - scale(24) {
                let mut x = well.center().x - total / 2;
                let y = well.center().y - cap_h / 2;
                for (i, (part, w)) in parts.iter().zip(widths).enumerate() {
                    if i > 0 {
                        g.mono(
                            rect(x, y, plus_w, cap_h),
                            "+",
                            scale(13),
                            SECONDARY,
                            false,
                            1,
                        );
                        x += plus_w;
                    }
                    g.keycap(rect(x, y, w, cap_h), part, scale(13), dpi);
                    x += w;
                }
            } else {
                g.mono(area(32, 84, 400, 60), &text, scale(14), INK, false, 1);
            }
        } else {
            g.ui_text(
                area(32, 84, 400, 60),
                "Press any key combination",
                scale(14),
                SECONDARY,
                false,
                1,
            );
        }
        g.ui_text(area(24, 154, 416, 24), hint, scale(12), color, false, 0);
        g.fill(area(0, 192, 464, 1), DIVIDER);
    });
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE if w as u16 == WA_INACTIVE as u16 => {
            STATE.set(Recorder {
                preview: 0,
                ..STATE.get()
            });
            InvalidateRect(hwnd, null(), 0);
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            paint(hwnd, dc, r);
            EndPaint(hwnd, &ps);
        }
        WM_DRAWITEM if (1..=3).contains(&w) && l != 0 => {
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
                g.round(inner, size(8), bg);
                if !primary {
                    g.stroke_round(inner, size(8), BORDER_ACTIVE, (1. * dpi).max(1.));
                }
                g.ui_text(
                    inner,
                    BUTTONS[w - 1].1,
                    size(13),
                    if primary { PRIMARY_INK } else { INK },
                    primary,
                    1,
                );
            });
            return 1;
        }
        WM_COMMAND => match w as u16 as i32 {
            RESET => select(hwnd, FALLBACKS[0]),
            IDCANCEL => {
                DestroyWindow(hwnd);
            }
            IDOK => {
                let mut state = STATE.get();
                let result = state
                    .pending
                    .ok_or("Press a key before saving.")
                    .and_then(|k| tray::change_shortcut(GetWindow(hwnd, GW_OWNER), k));
                if let Err(e) = result {
                    state.error = Some(e);
                    STATE.set(state);
                    SetFocus(hwnd);
                    InvalidateRect(hwnd, null(), 0);
                } else {
                    DestroyWindow(hwnd);
                }
            }
            _ => {}
        },
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(hwnd);
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

unsafe fn layout(hwnd: HWND) {
    let px = |n: i32| (n * GetDpiForWindow(hwnd) as i32 + 48) / 96;
    for (id, _, x, width) in BUTTONS {
        MoveWindow(
            GetDlgItem(hwnd, id),
            px(x - 3),
            px(205),
            px(width + 6),
            px(42),
            1,
        );
    }
    InvalidateRect(hwnd, null(), 0);
}

// Windows routes registered combinations to the tray as WM_HOTKEY. Treat
// those just like ordinary key presses while recording, without capturing.
unsafe fn record(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message == WM_HOTKEY {
        let bits = msg.lParam as u32;
        if let Some(k) = Shortcut::checked(bits & MASK, (bits >> 16) as u16) {
            select(hwnd, k);
        }
        return true;
    }
    if msg.hwnd != hwnd && IsChild(hwnd, msg.hwnd) == 0 {
        return false;
    }
    let key = msg.wParam as u16;
    if is_modifier(key)
        && matches!(
            msg.message,
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP
        )
    {
        if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) || STATE.get().preview != 0 {
            STATE.set(Recorder {
                preview: held(),
                ..STATE.get()
            });
            InvalidateRect(hwnd, null(), 0);
        }
        return true;
    }
    // Some keyboards deliver only a key-up for Print Screen.
    let snapshot_up = matches!(msg.message, WM_KEYUP | WM_SYSKEYUP) && key == VK_SNAPSHOT;
    if !snapshot_up && !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return false;
    }
    if !snapshot_up && msg.lParam & (1 << 30) != 0 {
        return true;
    }
    let mods = held();
    match key {
        VK_ESCAPE => {
            DestroyWindow(hwnd);
        }
        VK_F4 if mods == MOD_ALT => return false,
        VK_TAB if mods & !MOD_SHIFT == 0 => {
            let control = if msg.hwnd == hwnd {
                null_mut()
            } else {
                msg.hwnd
            };
            SetFocus(GetNextDlgTabItem(hwnd, control, (mods != 0) as i32));
        }
        VK_SPACE | VK_RETURN if mods == 0 && msg.hwnd != hwnd => {
            SendMessageW(msg.hwnd, BM_CLICK, 0, 0);
        }
        VK_RETURN if mods == 0 => {
            SendMessageW(hwnd, WM_COMMAND, IDOK as usize, 0);
        }
        _ => {
            if let Some(k) = Shortcut::checked(mods, key) {
                select(hwnd, k)
            }
        }
    }
    true
}

unsafe fn create(owner: HWND) -> Option<HWND> {
    let name = wide("Skrinsut.Shortcut.v1");
    let module = GetModuleHandleW(null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(window),
        hInstance: module,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: tray::icon(),
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return None;
    }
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
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let mut r = RECT {
        right: 464 * dpi as i32 / 96,
        bottom: 264 * dpi as i32 / 96,
        ..Default::default()
    };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let hwnd = CreateWindowExW(
        0,
        name.as_ptr(),
        wide("Capture shortcut").as_ptr(),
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
    for (id, label, _, _) in BUTTONS {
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
    layout(hwnd);
    Some(hwnd)
}

pub fn open(owner: HWND, active: Option<Shortcut>, preferred: Option<Shortcut>) {
    unsafe {
        let Some(hwnd) = create(owner) else {
            crate::error(owner, "Could not open shortcut settings.");
            return;
        };
        STATE.set(Recorder {
            active,
            pending: preferred.or(active),
            preview: 0,
            error: if preferred.is_some() && preferred != active {
                Some("Saved shortcut unavailable. Choose another or retry.")
            } else {
                None
            },
        });
        MODAL.set(true);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        let mut msg = MSG::default();
        while IsWindow(hwnd) != 0 {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                0 => {
                    PostQuitMessage(msg.wParam as i32);
                    break;
                }
                -1 => {
                    DestroyWindow(hwnd);
                    break;
                }
                _ => {}
            }
            if GetForegroundWindow() != hwnd || !record(hwnd, &msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        MODAL.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_legacy_and_custom_shortcuts() {
        for (index, preset) in FALLBACKS.iter().enumerate() {
            assert_eq!(Shortcut::parse(&index.to_string()), Some(*preset));
            assert_eq!(Shortcut::parse(&preset.encode()), Some(*preset));
        }
        for (mods, key, label) in [
            (0, VK_F8, "F8"),
            (MOD_SHIFT | MOD_CONTROL, VK_K, "Ctrl + Shift + K"),
            (MOD_WIN | MOD_ALT, VK_5, "Alt + Win + 5"),
            (MOD_CONTROL, VK_SNAPSHOT, "Ctrl + Print Screen"),
            (MOD_ALT, VK_NUMPAD5, "Alt + Num 5"),
        ] {
            let s = Shortcut::checked(mods, key).unwrap();
            assert_eq!(s.label(), label);
            assert_eq!(Shortcut::parse(&s.encode()), Some(s));
        }
        assert!(Shortcut::new(0, VK_M).typing_key());
        assert!(!Shortcut::new(MOD_ALT, VK_M).typing_key());
    }
    #[test]
    fn reject_unusable_bindings() {
        for s in ["", "4", "1:0", "3:256", "1:2:3", "32:65", "foo", "0:255"] {
            assert_eq!(Shortcut::parse(s), None);
        }
        for vk in [
            VK_CONTROL, VK_LSHIFT, VK_RMENU, VK_LWIN, VK_RWIN, VK_ESCAPE, VK_TAB, VK_RETURN,
        ] {
            assert_eq!(Shortcut::checked(0, vk), None);
        }
        assert_eq!(Shortcut::checked(MOD_ALT, VK_F4), None);
    }

    #[test]
    fn shortcut_window() {
        let _gdip = crate::tests::GdiPlus::start();
        unsafe {
            let hwnd = create(null_mut()).unwrap();
            let current = Shortcut::new(0, VK_SNAPSHOT);
            let pending = Shortcut::new(MOD_CONTROL | MOD_SHIFT, VK_K);
            STATE.set(Recorder {
                active: Some(current),
                ..Default::default()
            });
            let mut msg = MSG {
                hwnd,
                message: WM_KEYDOWN,
                wParam: VK_F8.into(),
                ..Default::default()
            };
            // The test thread has its own keyboard state. No global input events.
            let mut keys = [0u8; 256];
            assert_ne!(SetKeyboardState(keys.as_ptr()), 0);
            assert!(record(hwnd, &msg));
            assert_eq!(STATE.get().pending, Some(Shortcut::new(0, VK_F8)));
            msg.message = WM_KEYUP;
            msg.wParam = VK_SNAPSHOT.into();
            assert!(record(hwnd, &msg));
            assert_eq!(STATE.get().pending, Some(current));
            msg.message = WM_HOTKEY;
            msg.lParam = ((VK_SNAPSHOT as isize) << 16) | MOD_SHIFT as isize;
            assert!(record(hwnd, &msg));
            assert_eq!(
                STATE.get().pending,
                Some(Shortcut::new(MOD_SHIFT, VK_SNAPSHOT))
            );
            keys[VK_CONTROL as usize] = 128;
            keys[VK_SHIFT as usize] = 128;
            assert_ne!(SetKeyboardState(keys.as_ptr()), 0);
            msg.message = WM_KEYDOWN;
            msg.lParam = 0;
            msg.wParam = VK_K.into();
            assert!(record(hwnd, &msg));
            assert_eq!(STATE.get().pending, Some(pending));
            assert_ne!(SetKeyboardState([0u8; 256].as_ptr()), 0);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let image = Surface::new(r.right, r.bottom).unwrap();
            paint(hwnd, image.dc, r);
            for (id, _, _, _) in BUTTONS {
                let child = GetDlgItem(hwnd, id);
                assert!(!child.is_null());
                let mut pos = RECT::default();
                GetWindowRect(child, &mut pos);
                let mut p = POINT {
                    x: pos.left,
                    y: pos.top,
                };
                ScreenToClient(hwnd, &mut p);
                let (w, h) = (pos.right - pos.left, pos.bottom - pos.top);
                let button = Surface::new(w, h).unwrap();
                SendMessageW(
                    child,
                    WM_PRINTCLIENT,
                    button.dc as usize,
                    PRF_CLIENT as isize,
                );
                BitBlt(image.dc, p.x, p.y, w, h, button.dc, 0, 0, SRCCOPY);
            }
            assert!(image.png(&wide("target/shortcut-test.png")));
            SendMessageW(GetDlgItem(hwnd, RESET), BM_CLICK, 0, 0);
            assert_eq!(STATE.get().pending, Some(current));
            SendMessageW(GetDlgItem(hwnd, IDCANCEL), BM_CLICK, 0, 0);
            assert_eq!(IsWindow(hwnd), 0);
        }
    }
}
