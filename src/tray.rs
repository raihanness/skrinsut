use crate::{session::pointer, wide};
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
const KEYS: [(&str, u32, u16); 4] = [
    ("Print Screen", 0, VK_SNAPSHOT),
    ("Ctrl + Shift + F12", MOD_CONTROL | MOD_SHIFT, VK_F12),
    ("Ctrl + Alt + S", MOD_CONTROL | MOD_ALT, VK_S),
    ("Ctrl + Shift + 4", MOD_CONTROL | MOD_SHIFT, VK_4),
];
const CONFIG: &str = r"Software\Skrinsut";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
thread_local! {
 static KEY:Cell<usize>=const{Cell::new(KEYS.len())};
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
        let label = KEYS.get(KEY.get()).map_or("Click to capture", |k| k.0);
        let tip = wide(&format!("Skrinsut  ·  {label}"));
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
fn bind(hwnd: HWND, i: usize) -> bool {
    unsafe {
        let (_, mods, key) = KEYS[i];
        if RegisterHotKey(hwnd, 1, mods | MOD_NOREPEAT, key.into()) != 0 {
            KEY.set(i);
            true
        } else {
            false
        }
    }
}
pub fn init(hwnd: HWND) {
    let preferred = read(CONFIG, "Shortcut").parse().unwrap_or(0usize);
    let _ = std::iter::once(preferred)
        .chain(0..KEYS.len())
        .any(|i| i < KEYS.len() && bind(hwnd, i));
    unsafe {
        FULL.set(RegisterHotKey(hwnd, 2, MOD_SHIFT | MOD_NOREPEAT, VK_SNAPSHOT.into()) != 0);
        WINDOW.set(RegisterHotKey(hwnd, 3, MOD_ALT | MOD_NOREPEAT, VK_SNAPSHOT.into()) != 0);
        PICKER.set(RegisterHotKey(hwnd, 4, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_I.into()) != 0);
    }
    if !notify(hwnd, NIM_ADD) {
        crate::error(
            hwnd,
            "Could not add a tray icon. Launch Skrinsut again to capture.",
        )
    }
}
pub fn close(hwnd: HWND) {
    unsafe {
        for id in 1..=4 {
            UnregisterHotKey(hwnd, id);
        }
        notify(hwnd, NIM_DELETE);
    }
}
pub fn menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let sub = CreatePopupMenu();
        let check = |on: bool| if on { MF_CHECKED } else { 0 };
        for (i, key) in KEYS.iter().enumerate() {
            AppendMenuW(
                sub,
                MF_STRING | check(KEY.get() == i),
                i + 10,
                wide(key.0).as_ptr(),
            );
        }
        let hotkey = KEYS.get(KEY.get()).map_or("Tray only", |k| k.0);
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
        AppendMenuW(m, MF_POPUP, sub as usize, wide("Region shortcut").as_ptr());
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
            wide("Import server settings…").as_ptr(),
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
            10..=13 => {
                let old = KEY.get();
                let new = result as usize - 10;
                if old == new {
                    return;
                }
                UnregisterHotKey(hwnd, 1);
                KEY.set(KEYS.len());
                if bind(hwnd, new) {
                    if !write(CONFIG, "Shortcut", &new.to_string()) {
                        crate::error(
                            hwnd,
                            "This shortcut will apply until exit. Could not save your preference.",
                        )
                    }
                } else {
                    if old < KEYS.len() {
                        bind(hwnd, old);
                    }
                    crate::error(
                        hwnd,
                        "That shortcut is in use. Choose another one in the tray menu.",
                    )
                }
                notify(hwnd, NIM_MODIFY);
            }
            _ => (),
        }
    }
}
