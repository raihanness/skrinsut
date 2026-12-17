use crate::{
    session::pointer,
    shortcut::{self, Shortcut, FALLBACKS},
    wide,
};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{LibraryLoader::GetModuleHandleW, Registry::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

pub const TRAY: u32 = WM_APP + 1;
pub const BEGIN: u32 = WM_APP + 2;
pub const EXIT: u32 = WM_APP + 3;
const CONFIG: &str = r"Software\Skrinsut";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
thread_local! {
 static KEY:Cell<Option<Shortcut>>=const{Cell::new(None)};
 static REGION_ID:Cell<i32>=const{Cell::new(1)};
 static FULL:Cell<bool>=const{Cell::new(false)};
 static WINDOW:Cell<bool>=const{Cell::new(false)};
 static PICKER:Cell<bool>=const{Cell::new(false)};
}
fn read(key: &str, value: &str) -> String {
    unsafe {
        let mut data = [0u16; 2048];
        let mut bytes = std::mem::size_of_val(&data) as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        ) != 0
        {
            return String::new();
        }
        String::from_utf16_lossy(&data[..(bytes as usize / 2).saturating_sub(1)])
    }
}
fn write(key: &str, value: &str, text: &str) -> bool {
    unsafe {
        let data = wide(text);
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        ) == 0
    }
}
pub fn icon() -> HICON {
    unsafe {
        // MAKEINTRESOURCEW for the icon group compiled into the executable.
        let icon = LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1));
        if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        }
    }
}
pub fn notify(hwnd: HWND, op: u32) -> bool {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon(),
            ..Default::default()
        };
        let label = KEY
            .get()
            .map_or_else(|| "Click to capture".into(), Shortcut::label);
        let tip = wide(&format!("Skrinsut ({label})"));
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(op, &data) != 0
    }
}
pub fn notice(hwnd: HWND, msg: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    let title = wide("Skrinsut Cloud");
    data.szInfoTitle[..title.len()].copy_from_slice(&title);
    for (dest, c) in data.szInfo.iter_mut().take(255).zip(msg.encode_utf16()) {
        *dest = c
    }
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}
pub fn hotkey_mode(id: usize) -> Option<usize> {
    match id {
        2..=4 => Some(id),
        _ if id == REGION_ID.get() as usize && KEY.get().is_some() => Some(1),
        _ => None,
    }
}
fn register(hwnd: HWND, id: i32, key: Shortcut) -> bool {
    unsafe { RegisterHotKey(hwnd, id, key.modifiers | MOD_NOREPEAT, key.key.into()) != 0 }
}
// Keep the current binding live until Windows accepts the new one and the
// registry write succeeds. Use distinct IDs so cleanup never removes both.
pub fn change_shortcut(hwnd: HWND, key: Shortcut) -> Result<(), &'static str> {
    replace(hwnd, key, || write(CONFIG, "Shortcut", &key.encode()))?;
    notify(hwnd, NIM_MODIFY);
    Ok(())
}
fn replace(hwnd: HWND, key: Shortcut, persist: impl FnOnce() -> bool) -> Result<(), &'static str> {
    let old = REGION_ID.get();
    let next = if old == 1 { 5 } else { 1 };
    let changed = KEY.get() != Some(key);
    if changed && !register(hwnd, next, key) {
        return Err("Shortcut unavailable. Try a different combination.");
    }
    if !persist() {
        if changed {
            unsafe {
                UnregisterHotKey(hwnd, next);
            }
        }
        return Err("Could not save the shortcut. Your old setting is unchanged.");
    }
    if changed {
        if KEY.get().is_some() {
            unsafe {
                UnregisterHotKey(hwnd, old);
            }
        }
        REGION_ID.set(next);
        KEY.set(Some(key));
    }
    Ok(())
}
pub fn init(hwnd: HWND) {
    let preferred = Shortcut::parse(&read(CONFIG, "Shortcut"));
    unsafe {
        FULL.set(RegisterHotKey(hwnd, 2, MOD_SHIFT | MOD_NOREPEAT, VK_SNAPSHOT.into()) != 0);
        WINDOW.set(RegisterHotKey(hwnd, 3, MOD_ALT | MOD_NOREPEAT, VK_SNAPSHOT.into()) != 0);
        PICKER.set(RegisterHotKey(hwnd, 4, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_I.into()) != 0);
    }
    KEY.set(
        preferred
            .into_iter()
            .chain(FALLBACKS)
            .find(|&key| register(hwnd, REGION_ID.get(), key)),
    );
    if !notify(hwnd, NIM_ADD) {
        crate::error(
            hwnd,
            "Could not add a tray icon. Launch Skrinsut again to capture.",
        )
    }
}
pub fn close(hwnd: HWND) {
    unsafe {
        for id in [REGION_ID.get(), 2, 3, 4] {
            UnregisterHotKey(hwnd, id);
        }
        notify(hwnd, NIM_DELETE);
    }
}
pub fn menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let check = |on: bool| if on { MF_CHECKED } else { 0 };
        let hotkey = KEY
            .get()
            .map_or_else(|| "Tray only".into(), Shortcut::label)
            .replace('&', "&&");
        AppendMenuW(
            m,
            MF_STRING,
            1,
            wide(&format!("Capture region\t{hotkey}")).as_ptr(),
        );
        AppendMenuW(
            m,
            MF_STRING,
            2,
            wide(if FULL.get() {
                "Entire desktop\tShift + Print Screen"
            } else {
                "Entire desktop"
            })
            .as_ptr(),
        );
        if WINDOW.get() {
            AppendMenuW(
                m,
                MF_DISABLED,
                0,
                wide("Active window\tAlt + Print Screen").as_ptr(),
            );
        }
        AppendMenuW(
            m,
            MF_STRING,
            6,
            wide(if PICKER.get() {
                "Pick a color\tCtrl + Alt + I"
            } else {
                "Pick a color"
            })
            .as_ptr(),
        );
        let recent = crate::color::recent();
        if !recent.is_empty() {
            let colors = CreatePopupMenu();
            for (i, &c) in recent.iter().enumerate() {
                AppendMenuW(
                    colors,
                    MF_STRING,
                    20 + i,
                    wide(&crate::color::value(c, 0)).as_ptr(),
                );
            }
            AppendMenuW(
                m,
                MF_POPUP,
                colors as usize,
                wide("Copy recent color").as_ptr(),
            );
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        if crate::pin::count() > 0 {
            AppendMenuW(
                m,
                MF_STRING,
                7,
                wide(&format!("Close all pins ({})", crate::pin::count())).as_ptr(),
            );
        }
        AppendMenuW(
            m,
            MF_STRING,
            10,
            wide("Change capture shortcut...").as_ptr(),
        );
        let cloud = CreatePopupMenu();
        AppendMenuW(cloud, MF_STRING, 30, wide("Open gallery").as_ptr());
        AppendMenuW(
            cloud,
            MF_STRING
                | if crate::cloud::has_link() {
                    0
                } else {
                    MF_GRAYED
                },
            31,
            wide("Copy last share link").as_ptr(),
        );
        AppendMenuW(cloud, MF_SEPARATOR, 0, null());
        AppendMenuW(
            cloud,
            MF_STRING,
            32,
            wide("Import server settings...").as_ptr(),
        );
        let ttl = crate::cloud::lifetime();
        for (i, (expiry, label)) in crate::cloud::OPTIONS.iter().enumerate() {
            AppendMenuW(
                cloud,
                MF_STRING | check(ttl == *expiry) | if ttl.is_empty() { MF_GRAYED } else { 0 },
                40 + i,
                wide(label).as_ptr(),
            );
        }
        AppendMenuW(m, MF_POPUP, cloud as usize, wide("Skrinsut Cloud").as_ptr());
        let startup = !read(RUN, "Skrinsut").is_empty();
        AppendMenuW(
            m,
            MF_STRING | check(startup),
            4,
            wide("Start at sign-in").as_ptr(),
        );
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 5, wide("Exit Skrinsut").as_ptr());
        SetForegroundWindow(hwnd);
        let pos = pointer();
        let result = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(m);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match result {
            30..=32 | 40..=44 => crate::cloud::menu(hwnd, result),
            7 => crate::pin::close_all(),
            6 => {
                PostMessageW(hwnd, BEGIN, 4, 0);
            }
            20..=25 => {
                if let Some(&c) = recent.get(result as usize - 20) {
                    if !crate::color::copy_text(hwnd, &crate::color::value(c, 0)) {
                        crate::error(hwnd, "Could not copy that color.")
                    }
                }
            }
            1 | 2 => {
                PostMessageW(hwnd, BEGIN, result as usize, 0);
            }
            4 => {
                let ok = if startup {
                    RegDeleteKeyValueW(
                        HKEY_CURRENT_USER,
                        wide(RUN).as_ptr(),
                        wide("Skrinsut").as_ptr(),
                    ) == 0
                } else {
                    std::env::current_exe().is_ok_and(|path| {
                        write(RUN, "Skrinsut", &format!("\"{}\" --tray", path.display()))
                    })
                };
                if !ok {
                    crate::error(hwnd, "Windows could not change the startup setting.")
                }
            }
            5 => {
                PostMessageW(hwnd, EXIT, 0, 0);
            }
            10 => shortcut::open(hwnd, KEY.get(), Shortcut::parse(&read(CONFIG, "Shortcut"))),
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Temporarily registers two global test hotkeys."]
    fn switch_and_reject_conflicts() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!hwnd.is_null());
            let a = Shortcut {
                modifiers: MOD_CONTROL | MOD_SHIFT | MOD_ALT,
                key: VK_F22,
            };
            let b = Shortcut { key: VK_F23, ..a };
            assert!(register(hwnd, 1, a));
            KEY.set(Some(a));
            assert!(register(hwnd, 2, b));
            assert!(replace(hwnd, b, || panic!("Busy hotkey must not be saved")).is_err());
            assert_eq!(KEY.get(), Some(a));
            assert_ne!(UnregisterHotKey(hwnd, 2), 0);
            assert!(replace(hwnd, b, || false).is_err());
            assert!(!register(hwnd, 3, a));
            assert!(replace(hwnd, b, || true).is_ok());
            assert_eq!(KEY.get(), Some(b));
            assert_eq!(hotkey_mode(5), Some(1));
            assert_eq!(hotkey_mode(1), None);
            assert!(replace(hwnd, a, || true).is_ok());
            assert_eq!(hotkey_mode(1), Some(1));
            assert_eq!(hotkey_mode(5), None);
            assert_eq!(hotkey_mode(2), Some(2));
            assert_eq!(hotkey_mode(3), Some(3));
            assert_eq!(hotkey_mode(4), Some(4));
            assert_ne!(UnregisterHotKey(hwnd, 1), 0);
            KEY.set(None);
            DestroyWindow(hwnd);
        }
    }
}
