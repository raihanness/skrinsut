use crate::{
    session::pointer,
    shortcut::{Shortcut, FALLBACKS},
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
use crate::prefs;
type Keys = [Option<Shortcut>; 5];
const KEY_NAMES: [&str; 5] = [
    "Shortcut",
    "DesktopKey",
    "WindowKey",
    "PickerKey",
    "RepeatKey",
];
thread_local! {
    static KEYS:Cell<Keys>=const{Cell::new([None;5])};
    static IDS:Cell<[i32;5]>=const{Cell::new([1,2,3,4,5])};
}
pub fn setting(name: &str) -> String {
    read(CONFIG, name)
}
pub fn store(name: &str, value: &str) -> bool {
    set_value(CONFIG, name, value)
}
pub fn windows_light() -> bool {
    unsafe {
        let mut value = 0u32;
        let mut bytes = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        ) == 0
            && value != 0
    }
}
fn read(key: &str, value: &str) -> String {
    if let Some(dir) = prefs::portable() {
        return if key == CONFIG {
            prefs::local_read(dir, value)
        } else {
            String::new()
        };
    }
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
pub fn notifications() -> bool {
    read(CONFIG, "UploadNotifications") != "off"
}
pub fn auto_copy() -> bool {
    read(CONFIG, "AutoCopyLink") != "off"
}
pub fn auto_close() -> bool {
    read(CONFIG, "AutoCloseUpload") != "off"
}

#[derive(Clone, PartialEq)]
pub struct Preferences {
    pub startup: bool,
    pub notifications: bool,
    pub copy: bool,
    pub close: bool,
    pub keys: Keys,
    pub options: prefs::Options,
    pub folder: String,
}
impl Preferences {
    pub fn load() -> Self {
        Self {
            startup: !read(RUN, "Skrinsut").is_empty(),
            notifications: notifications(),
            copy: auto_copy(),
            close: auto_close(),
            keys: KEYS.get(),
            options: prefs::get(),
            folder: setting("Folder"),
        }
    }
}
fn set_value(path: &str, name: &str, value: &str) -> bool {
    if let Some(dir) = prefs::portable() {
        return path == CONFIG && prefs::local_write(dir, name, value);
    }
    if value.is_empty() {
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), wide(name).as_ptr()) == 0
        }
    } else {
        write(path, name, value)
    }
}

// Reserve a new shortcut before touching persistent settings. If another
// setting or the server file fails, roll back the registry writes as well.
pub fn apply(
    hwnd: HWND,
    old: &Preferences,
    new: &Preferences,
    save_profiles: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut changes = Vec::new();
    if old.startup != new.startup {
        let value = if new.startup {
            let exe = std::env::current_exe().map_err(|_| "Cannot find the executable.")?;
            format!("\"{}\" --tray", exe.display())
        } else {
            String::new()
        };
        changes.push((RUN, "Skrinsut", value));
    }
    for (name, from, to) in [
        ("UploadNotifications", old.notifications, new.notifications),
        ("AutoCopyLink", old.copy, new.copy),
        ("AutoCloseUpload", old.close, new.close),
    ] {
        if from != to {
            changes.push((CONFIG, name, if to { "on" } else { "off" }.to_owned()));
        }
    }
    for (name, value) in new.options.changes(old.options) {
        changes.push((CONFIG, name, value));
    }
    if new.folder != old.folder {
        changes.push((CONFIG, "Folder", new.folder.clone()));
    }
    for (i, key) in new.keys.iter().enumerate() {
        if let Some(k) = key.filter(|_| old.keys[i] != new.keys[i]) {
            changes.push((CONFIG, KEY_NAMES[i], k.encode()));
        }
    }
    if old.options.region && !new.options.region {
        changes.push((CONFIG, "LastRegion", String::new()));
    }
    if old.options.tools && !new.options.tools {
        changes.push((CONFIG, "LastTool", String::new()));
    }
    let save = || {
        let mut previous = Vec::new();
        let result = changes
            .iter()
            .try_for_each(|&(path, name, ref value)| {
                let before = read(path, name);
                if before == *value {
                    return Ok(());
                }
                if !set_value(path, name, value) {
                    return Err("Windows could not save your preferences.");
                }
                previous.push((path, name, before));
                Ok(())
            })
            .and_then(|_| save_profiles());
        if result.is_err() {
            for (path, name, value) in previous.into_iter().rev() {
                set_value(path, name, &value);
            }
        }
        result
    };
    replace(hwnd, new.keys, save)?;
    prefs::set(new.options);
    notify(hwnd, NIM_MODIFY);
    Ok(())
}
pub fn icon() -> HICON {
    icon_at(0)
}
pub fn icon_at(size: i32) -> HICON {
    unsafe {
        // MAKEINTRESOURCEW for the icon group compiled into the executable.
        let icon = LoadImageW(
            GetModuleHandleW(null()),
            std::ptr::without_provenance(1),
            IMAGE_ICON,
            size,
            size,
            LR_SHARED | LR_DEFAULTSIZE,
        );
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
        let label = KEYS.get()[0].map_or_else(|| "Click to capture".into(), Shortcut::label);
        let tip = wide(&format!("Skrinsut ({label})"));
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(op, &data) != 0
    }
}
pub fn feedback(hwnd: HWND, msg: &str) {
    let owner = unsafe { FindWindowW(wide("Skrinsut.Capture.v1").as_ptr(), null()) };
    balloon(if owner.is_null() { hwnd } else { owner }, "Skrinsut", msg)
}
pub fn notice(hwnd: HWND, msg: &str) {
    balloon(hwnd, "Skrinsut Cloud", msg)
}
fn balloon(hwnd: HWND, title: &str, msg: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    let title = wide(title);
    data.szInfoTitle[..title.len()].copy_from_slice(&title);
    for (dest, c) in data.szInfo.iter_mut().take(255).zip(msg.encode_utf16()) {
        *dest = c
    }
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}
pub fn hotkey_mode(id: usize) -> Option<usize> {
    let keys = KEYS.get();
    IDS.get()
        .iter()
        .enumerate()
        .position(|(i, &n)| keys[i].is_some() && n as usize == id)
        .map(|i| i + 1)
}
fn register(hwnd: HWND, id: i32, key: Shortcut) -> bool {
    unsafe { RegisterHotKey(hwnd, id, key.modifiers | MOD_NOREPEAT, key.key.into()) != 0 }
}
// Keep existing registrations while validating a whole batch, including
// swaps. A shortcut already owned by Skrinsut only needs a new action.
fn replace(
    hwnd: HWND,
    keys: Keys,
    persist: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let old = KEYS.get();
    let ids = IDS.get();
    let mut next = [0; 5];
    let mut added = Vec::new();
    let result = (|| {
        for (i, key) in keys.iter().enumerate() {
            if key.is_none() {
                continue;
            }
            if keys[..i].contains(key) {
                return Err("Choose a different shortcut for each action.");
            }
            if let Some(j) = old.iter().position(|k| k == key) {
                next[i] = ids[j];
            } else {
                let id = (1..=10)
                    .find(|id| !ids.contains(id) && !added.contains(id))
                    .unwrap();
                if !register(hwnd, id, key.unwrap()) {
                    return Err("Shortcut unavailable. Try a different combination.");
                }
                next[i] = id;
                added.push(id);
            }
        }
        persist()
    })();
    if let Err(e) = result {
        for id in added {
            unsafe {
                UnregisterHotKey(hwnd, id);
            }
        }
        return Err(e);
    }
    for (i, id) in ids.into_iter().enumerate() {
        if old[i].is_some() && !next.contains(&id) {
            unsafe {
                UnregisterHotKey(hwnd, id);
            }
        }
    }
    IDS.set(next);
    KEYS.set(keys);
    Ok(())
}
pub fn init(hwnd: HWND) {
    let mut keys = [None; 5];
    let ids = [1, 2, 3, 4, 5];
    let saved = KEY_NAMES.map(|name| Shortcut::parse(&setting(name)));
    // An existing region binding takes precedence over the new repeat default.
    for i in [1, 2, 3, 0, 4] {
        let candidates = if i == 0 {
            &FALLBACKS[..]
        } else {
            &crate::shortcut::DEFAULTS[i..=i]
        };
        keys[i] = saved[i]
            .into_iter()
            .chain(candidates.iter().copied())
            .find(|&key| !keys.contains(&Some(key)) && register(hwnd, ids[i], key));
    }
    IDS.set(ids);
    KEYS.set(keys);
    if !notify(hwnd, NIM_ADD) {
        crate::error(
            hwnd,
            "Could not add a tray icon. Launch Skrinsut again to capture.",
        )
    }
}
pub fn close(hwnd: HWND) {
    unsafe {
        for id in IDS.get().into_iter().filter(|&id| id != 0) {
            UnregisterHotKey(hwnd, id);
        }
        notify(hwnd, NIM_DELETE);
    }
}
pub fn menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        for (i, (label, id)) in [
            ("Capture region", 1),
            ("Entire desktop", 2),
            ("Active window", 0),
            ("Pick a color", 6),
            ("Repeat last region", 8),
        ]
        .into_iter()
        .enumerate()
        {
            let key = KEYS.get()[i];
            if id == 0 && key.is_none() {
                continue;
            }
            let text = key.map_or_else(
                || label.to_owned(),
                |k| format!("{label}\t{}", k.label().replace('&', "&&")),
            );
            AppendMenuW(
                m,
                if id == 0 { MF_DISABLED } else { MF_STRING },
                id,
                wide(&text).as_ptr(),
            );
        }
        if crate::delay_pending() {
            AppendMenuW(m, MF_STRING, 9, wide("Cancel delayed capture").as_ptr());
        } else {
            let delays = CreatePopupMenu();
            for seconds in [3, 5, 10] {
                AppendMenuW(
                    delays,
                    MF_STRING,
                    40 + seconds,
                    wide(&format!("{seconds} seconds")).as_ptr(),
                );
            }
            AppendMenuW(
                m,
                MF_POPUP,
                delays as usize,
                wide("Delayed capture").as_ptr(),
            );
        }
        let favorites = crate::color::favorites();
        if !favorites.is_empty() {
            let colors = CreatePopupMenu();
            for (i, &c) in favorites.iter().enumerate() {
                AppendMenuW(
                    colors,
                    MF_STRING,
                    60 + i,
                    wide(&crate::color::value(c, 0)).as_ptr(),
                );
            }
            AppendMenuW(
                m,
                MF_POPUP,
                colors as usize,
                wide("Copy favorite color").as_ptr(),
            );
        }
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
        let profiles = crate::cloud::Profiles::load();
        if profiles.as_ref().is_ok_and(|p| p.active().is_some()) {
            AppendMenuW(m, MF_STRING, 30, wide("Open gallery").as_ptr());
        }
        let links = crate::cloud::history();
        if !links.is_empty() {
            let menu = CreatePopupMenu();
            for (i, url) in links.iter().enumerate() {
                let (host, id) = url.rsplit_once("/s/").unwrap();
                let label = format!(
                    "{}   {}   …{}",
                    i + 1,
                    host.replace('&', "&&"),
                    &id[id.len() - 6..]
                );
                AppendMenuW(menu, MF_STRING, 80 + i, wide(&label).as_ptr());
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 90, wide("Clear history").as_ptr());
            AppendMenuW(
                m,
                MF_POPUP,
                menu as usize,
                wide("Copy recent link").as_ptr(),
            );
        }
        if crate::cloud::has_link() {
            AppendMenuW(m, MF_STRING, 31, wide("Copy last share link").as_ptr());
        }
        AppendMenuW(m, MF_STRING, 10, wide("Settings").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 5, wide("Exit Skrinsut").as_ptr());
        SetForegroundWindow(hwnd);
        let pos = pointer();
        crate::MODAL.set(true);
        let result = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        crate::MODAL.set(false);
        DestroyMenu(m);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match result {
            60..=71 => {
                if let Some(&c) = favorites.get(result as usize - 60) {
                    if !crate::color::copy_text(hwnd, &crate::color::value(c, 0)) {
                        crate::error(hwnd, "Could not copy the color.");
                    }
                }
            }
            80..=89 => {
                if let Some(link) = links.get(result as usize - 80) {
                    if !crate::color::copy_text(hwnd, link) {
                        crate::error(hwnd, "Could not copy the link.");
                    }
                }
            }
            90 => crate::cloud::clear_history(),
            30 | 31 => {
                let result = if result == 30 {
                    profiles.and_then(|p| p.open_gallery(hwnd))
                } else {
                    crate::cloud::copy_last(hwnd)
                };
                if let Err(msg) = result {
                    crate::error(hwnd, msg);
                }
            }
            43 | 45 | 50 => crate::schedule(hwnd, (result - 40) as u32),
            9 => crate::cancel_delay(hwnd),
            8 => {
                PostMessageW(hwnd, BEGIN, 5, 0);
            }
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
            5 => {
                PostMessageW(hwnd, EXIT, 0, 0);
            }
            10 => {
                crate::settings::open(hwnd);
                crate::with_session(|s| s.update_destination());
            }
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
            let initial = [Some(a), None, None, None, None];
            KEYS.set(initial);
            IDS.set([1, 2, 3, 4, 5]);
            assert!(register(hwnd, 2, b));
            let pair = [Some(a), Some(b), None, None, None];
            assert!(replace(hwnd, pair, || panic!("busy")).is_err());
            assert_ne!(UnregisterHotKey(hwnd, 2), 0);
            assert!(replace(hwnd, pair, || Err("Save failed")).is_err());
            assert_eq!(KEYS.get(), initial);
            assert!(replace(hwnd, pair, || Ok(())).is_ok());
            assert_eq!(hotkey_mode(1), Some(1));
            assert!(replace(hwnd, [Some(a), Some(a), None, None, None], || Ok(())).is_err());
            assert!(replace(hwnd, [Some(b), Some(a), None, None, None], || Ok(())).is_ok());
            assert_eq!(hotkey_mode(1), Some(2));
            replace(hwnd, [None; 5], || Ok(())).unwrap();
            DestroyWindow(hwnd);
        }
    }
}
