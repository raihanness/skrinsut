//! The settings dialog edits an in-memory copy. Only OK writes preferences,
//! switches the registered hotkey or changes the upload destination.
use crate::{
    cloud::{Profiles, ServerAction, OPTIONS},
    dialog::*,
    editor::{pt, rect},
    error, output, prefs,
    session::down,
    shortcut::{self, Shortcut},
    tray::{self, Preferences},
    update::{self, Status},
    wide, MODAL,
};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

const GENERAL: i32 = 10;
const CAPTURE: i32 = 11;
const HOTKEYS: i32 = 12;
const OUTPUT: i32 = 13;
const APPEAR: i32 = 14;
const CLOUD: i32 = 15;
const ABOUT: i32 = 16;
const TAB_COUNT: i32 = ABOUT - GENERAL + 1;
const START: i32 = 20;
const COPY: i32 = 21;
const SHOW: i32 = 22;
const CLOSE: i32 = 23;
const FEEDBACK: i32 = 24;
const SOUND: i32 = 25;
const CURSOR: i32 = 26;
const REGION: i32 = 27;
const TOOLS: i32 = 28;
const DOUBLE: i32 = 29;
const CHANGE: i32 = 30;
const LAST_KEY: i32 = 34;
const THUMB: i32 = 37;
const PROTECT: i32 = 35;
const ANIMATE: i32 = 36;
const SERVER: i32 = 40;
const ADD: i32 = 41;
const IMPORT: i32 = 42;
const EDIT: i32 = 43;
const REMOVE: i32 = 44;
const EXPIRY: i32 = 45;
const MODE: i32 = 50;
const FORMAT: i32 = 51;
const QUALITY: i32 = 52;
const PATTERN: i32 = 53;
const THEME: i32 = 54;
const ACCENT: i32 = 55;
const DIM: i32 = 56;
const FOLDER: i32 = 57;
const CLEAR: i32 = 58;
const REPO: i32 = 60;
const UPDATES: i32 = 61;
const CHECK_TIMER: usize = 1;
const ACTION: u32 = WM_APP + 20;
const SIZE: (i32, i32) = (612, 418);
// Page, control ID, caption, logical pixel bounds. Page 0 stays visible.
const ROWS: &[(i32, i32, &str, i32, i32, i32, i32)] = &[
    (0, GENERAL, "General", 12, 8, 84, 44),
    (0, CAPTURE, "Capture", 96, 8, 82, 44),
    (0, HOTKEYS, "Hotkeys", 178, 8, 82, 44),
    (0, OUTPUT, "Output", 260, 8, 76, 44),
    (0, APPEAR, "Appearance", 336, 8, 112, 44),
    (0, CLOUD, "Cloud", 448, 8, 76, 44),
    (0, ABOUT, "About", 524, 8, 74, 44),
    (GENERAL, START, "Start Skrinsut at sign-in", 26, 86, 552, 36),
    (
        GENERAL,
        FEEDBACK,
        "Show a notification after copying or saving",
        26,
        122,
        552,
        36,
    ),
    (
        GENERAL,
        SOUND,
        "Play a sound after copying, saving or uploading",
        26,
        158,
        552,
        36,
    ),
    (
        GENERAL,
        COPY,
        "Automatically copy the link after uploading",
        26,
        224,
        552,
        32,
    ),
    (GENERAL, SHOW, "Show upload notifications", 26, 257, 552, 32),
    (
        GENERAL,
        CLOSE,
        "Close the upload window after 5 seconds",
        50,
        289,
        530,
        32,
    ),
    (
        GENERAL,
        THUMB,
        "Show a thumbnail of the uploaded selection",
        50,
        321,
        530,
        32,
    ),
    (CAPTURE, MODE, "After selection", 24, 90, 564, 40),
    (
        CAPTURE,
        CURSOR,
        "Include the mouse pointer in screenshots",
        26,
        174,
        552,
        36,
    ),
    (
        CAPTURE,
        REGION,
        "Remember the last selected area",
        26,
        216,
        552,
        36,
    ),
    (
        CAPTURE,
        TOOLS,
        "Remember the drawing tool, colors and stroke width",
        26,
        258,
        552,
        36,
    ),
    (
        CAPTURE,
        DOUBLE,
        "Double-click inside the selection to copy with the Move tool",
        26,
        300,
        552,
        36,
    ),
    (HOTKEYS, CHANGE, "Region", 256, 98, 332, 42),
    (HOTKEYS, 31, "Entire desktop", 256, 149, 332, 42),
    (HOTKEYS, 32, "Active window", 256, 200, 332, 42),
    (HOTKEYS, 33, "Color picker", 256, 251, 332, 42),
    (HOTKEYS, LAST_KEY, "Repeat last region", 256, 302, 332, 42),
    (OUTPUT, FOLDER, "Choose folder", 24, 90, 460, 40),
    (OUTPUT, CLEAR, "Reset", 490, 90, 98, 40),
    (OUTPUT, FORMAT, "Format", 24, 176, 300, 40),
    (OUTPUT, QUALITY, "JPEG quality", 332, 176, 256, 40),
    (OUTPUT, PATTERN, "Filename", 24, 258, 564, 40),
    (APPEAR, THEME, "Theme", 24, 90, 564, 40),
    (APPEAR, ACCENT, "Accent color", 24, 176, 564, 40),
    (APPEAR, DIM, "Overlay darkness", 24, 258, 564, 40),
    (
        APPEAR,
        ANIMATE,
        "Animate toolbar highlights",
        26,
        314,
        552,
        36,
    ),
    (CLOUD, SERVER, "Select a server", 24, 90, 564, 40),
    (CLOUD, ADD, "Add server...", 24, 136, 132, 40),
    (CLOUD, IMPORT, "Import file...", 162, 136, 132, 40),
    (CLOUD, EDIT, "Edit...", 350, 136, 110, 40),
    (CLOUD, REMOVE, "Remove", 466, 136, 122, 40),
    (CLOUD, EXPIRY, "Link expiry", 24, 222, 564, 40),
    (
        CLOUD,
        PROTECT,
        "Ask for a password before each upload",
        26,
        279,
        552,
        36,
    ),
    (ABOUT, REPO, "View on GitHub", 426, 87, 162, 42),
    (ABOUT, UPDATES, "Check for updates", 408, 181, 180, 42),
    (0, IDOK, "OK", 396, 365, 92, 40),
    (0, IDCANCEL, "Cancel", 492, 365, 96, 40),
];
type Result<T> = std::result::Result<T, &'static str>;

struct Draft {
    old: Preferences,
    prefs: Preferences,
    original: Result<Profiles>,
    profiles: Result<Profiles>,
    page: i32,
}
impl Draft {
    fn new(prefs: Preferences, profiles: Result<Profiles>) -> Self {
        Self {
            old: prefs.clone(),
            prefs,
            original: profiles.clone(),
            profiles,
            page: GENERAL,
        }
    }
    fn apply(&self, owner: HWND) -> Result<()> {
        tray::apply(owner, &self.old, &self.prefs, || {
            match (&self.profiles, &self.original) {
                (Ok(p), Ok(old)) => p.commit(old),
                _ => Ok(()), // A damaged cloud file must not block local preferences.
            }
        })
    }
    fn action(&mut self, hwnd: HWND, id: i32) -> Result<()> {
        let o = &mut self.prefs.options;
        let select = |value: &mut usize, choices: &[&str]| {
            let labels = choices.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            if let Some(i) = choose(hwnd, id, &labels, Some(*value)) {
                *value = i;
            }
        };
        match id {
            GENERAL..=ABOUT => self.page = id,
            START if prefs::portable().is_none() => self.prefs.startup ^= true,
            COPY => self.prefs.copy ^= true,
            SHOW => self.prefs.notifications ^= true,
            CLOSE if self.prefs.notifications => self.prefs.close ^= true,
            CHANGE..=LAST_KEY => {
                let i = (id - CHANGE) as usize;
                if let Some(key) = shortcut::pick(hwnd, i, self.old.keys[i], self.prefs.keys[i]) {
                    self.prefs.keys[i] = Some(key);
                }
            }
            FEEDBACK => o.feedback ^= true,
            SOUND => o.sound ^= true,
            THUMB if self.prefs.notifications => o.thumbnail ^= true,
            CURSOR => o.cursor ^= true,
            REGION => o.region ^= true,
            TOOLS => o.tools ^= true,
            DOUBLE => o.double_click ^= true,
            ANIMATE => o.animate ^= true,
            PROTECT => o.protect ^= true,
            MODE => select(&mut o.mode, &prefs::MODES),
            THEME => select(&mut o.theme, &prefs::THEMES),
            ACCENT => select(&mut o.accent, &prefs::ACCENTS),
            DIM => select(&mut o.dim, &prefs::DIMS),
            FORMAT => select(&mut o.format, &prefs::FORMATS),
            QUALITY => select(&mut o.quality, &prefs::QUALITY),
            PATTERN => select(&mut o.pattern, &prefs::PATTERNS),
            FOLDER => {
                if let Some(folder) = output::browse(hwnd) {
                    self.prefs.folder = folder;
                }
            }
            CLEAR => self.prefs.folder.clear(),
            REPO => {
                let url = if update::status().available() {
                    update::LATEST
                } else {
                    update::REPO
                };
                crate::cloud::open(hwnd, url)?;
            }
            UPDATES => {
                update::check();
                unsafe { update_controls(hwnd) };
            }
            SERVER..=EXPIRY => {
                let p = self.profiles.as_mut().map_err(|e| *e)?;
                match id {
                    SERVER => {
                        if let Some(index) = choose(hwnd, id, &p.names(), p.active()) {
                            p.select(index);
                        }
                    }
                    EXPIRY => {
                        let options = OPTIONS.map(|(_, label)| label.to_string());
                        if let Some(index) = choose(hwnd, id, &options, p.expiry()) {
                            p.set_expiry(index);
                        }
                    }
                    _ => p.edit_server(
                        hwnd,
                        match id {
                            ADD => ServerAction::Add,
                            IMPORT => ServerAction::Import,
                            EDIT => ServerAction::Edit,
                            _ => ServerAction::Remove,
                        },
                    )?,
                }
            }
            _ => {}
        }
        Ok(())
    }
    unsafe fn refresh(&self, hwnd: HWND) {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, self.page as isize);
        for (i, key) in self.prefs.keys.iter().enumerate() {
            set_text(
                hwnd,
                CHANGE + i as i32,
                &key.map_or_else(|| "Unavailable".to_string(), Shortcut::label),
            );
        }
        let o = self.prefs.options;
        for (id, label) in [
            (MODE, prefs::MODES[o.mode]),
            (THEME, prefs::THEMES[o.theme]),
            (ACCENT, prefs::ACCENTS[o.accent]),
            (DIM, prefs::DIMS[o.dim]),
            (FORMAT, prefs::FORMATS[o.format]),
            (QUALITY, prefs::QUALITY[o.quality]),
            (PATTERN, prefs::PATTERNS[o.pattern]),
        ] {
            set_text(hwnd, id, label);
        }
        set_text(
            hwnd,
            FOLDER,
            &output::folder(&self.prefs.folder).to_string_lossy(),
        );
        EnableWindow(GetDlgItem(hwnd, QUALITY), (o.format == 1) as i32);
        EnableWindow(GetDlgItem(hwnd, START), prefs::portable().is_none() as i32);
        EnableWindow(GetDlgItem(hwnd, THUMB), self.prefs.notifications as i32);
        for (id, value) in [
            (START, self.prefs.startup),
            (SOUND, o.sound),
            (FEEDBACK, o.feedback),
            (THUMB, o.thumbnail),
            (PROTECT, o.protect),
            (ANIMATE, o.animate),
            (CURSOR, o.cursor),
            (TOOLS, o.tools),
            (REGION, o.region),
            (DOUBLE, o.double_click),
            (COPY, self.prefs.copy),
            (SHOW, self.prefs.notifications),
            (CLOSE, self.prefs.close),
        ] {
            SetWindowLongPtrW(GetDlgItem(hwnd, id), GWLP_USERDATA, value as isize);
        }
        EnableWindow(GetDlgItem(hwnd, CLOSE), self.prefs.notifications as i32);
        match &self.profiles {
            Ok(p) => {
                let names = p.names();
                let label = p
                    .active()
                    .map(|i| names[i].as_str())
                    .unwrap_or(if names.is_empty() {
                        "No servers added"
                    } else {
                        "Select a server"
                    });
                set_text(hwnd, SERVER, label);
                set_text(
                    hwnd,
                    EXPIRY,
                    p.expiry()
                        .map(|i| OPTIONS[i].1)
                        .unwrap_or("Choose a server first"),
                );
                EnableWindow(GetDlgItem(hwnd, SERVER), (!names.is_empty()) as i32);
                for id in [EDIT, REMOVE, EXPIRY] {
                    EnableWindow(GetDlgItem(hwnd, id), p.active().is_some() as i32);
                }
            }
            Err(msg) => {
                set_text(hwnd, SERVER, msg);
                for id in SERVER..=EXPIRY {
                    EnableWindow(GetDlgItem(hwnd, id), 0);
                }
            }
        }
        for &(page, id, ..) in ROWS {
            let visible = page == 0 || page == self.page;
            let child = GetDlgItem(hwnd, id);
            ShowWindow(child, if visible { SW_SHOWNA } else { SW_HIDE });
            if visible {
                InvalidateRect(child, null(), 0);
            }
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

fn choose(hwnd: HWND, id: i32, labels: &[String], selected: Option<usize>) -> Option<usize> {
    let mut bounds = RECT::default();
    unsafe {
        GetWindowRect(GetDlgItem(hwnd, id), &mut bounds);
    }
    popup(hwnd, pt(bounds.left, bounds.bottom), labels, selected)
}
pub fn popup(
    hwnd: HWND,
    pos: crate::editor::Pt,
    labels: &[String],
    selected: Option<usize>,
) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (i, label) in labels.iter().enumerate() {
            AppendMenuW(
                menu,
                if Some(i) == selected {
                    MF_CHECKED
                } else {
                    MF_STRING
                },
                i + 1,
                wide(&label.replace('&', "&&")).as_ptr(),
            );
        }
        let item = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        (item as usize).checked_sub(1)
    }
}

unsafe fn set_text(hwnd: HWND, id: i32, text: &str) {
    SetWindowTextW(GetDlgItem(hwnd, id), wide(text).as_ptr());
}
unsafe fn layout(hwnd: HWND) {
    let dpi = GetDpiForWindow(hwnd) as i32;
    let s = |v: i32| (v * dpi + 48) / 96;
    for &(_, id, _, x, y, width, h) in ROWS {
        MoveWindow(GetDlgItem(hwnd, id), s(x), s(y), s(width), s(h), 0);
    }
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn paint(hwnd: HWND, dc: HDC, bounds: RECT) {
    let dpi = GetDpiForWindow(hwnd) as i32;
    let s = |v: i32| (v * dpi + 48) / 96;
    let page = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as i32;
    draw(dc, bounds, |g| {
        let line = |y| g.fill(rect(s(26), s(y), s(560), s(1)), DIVIDER);
        let label = |y, text: &str| {
            g.ui_text(
                rect(s(27), s(y), s(440), s(22)),
                text,
                s(13),
                SECONDARY,
                true,
                0,
            )
        };
        for y in [52, 356] {
            g.fill(rect(0, s(y), bounds.right, s(1)), DIVIDER);
        }
        match page {
            GENERAL => {
                label(
                    62,
                    if prefs::portable().is_some() {
                        "Desktop   /   Portable mode"
                    } else {
                        "Desktop"
                    },
                );
                line(196);
                label(201, "Uploads");
            }
            CAPTURE => {
                label(65, "After dragging a new region");
                g.ui_text(rect(s(27),s(132),s(556),s(22)),"Hold Ctrl as you release to edit instead. Quick save uses your Output settings.",s(13),SECONDARY,false,0);
                line(164);
            }
            HOTKEYS => {
                label(66, "Click a shortcut to change it");
                for (i, name) in [
                    "Capture region",
                    "Entire desktop",
                    "Active window",
                    "Pick a color",
                    "Repeat last region",
                ]
                .iter()
                .enumerate()
                {
                    g.ui_text(
                        rect(s(27), s(98 + i as i32 * 51), s(204), s(42)),
                        name,
                        s(14),
                        INK,
                        false,
                        0,
                    );
                }
            }
            OUTPUT => {
                label(65, "Save folder");
                label(150, "Image format");
                label(232, "Filename pattern");
                g.ui_text(
                    rect(s(336), s(150), s(210), s(22)),
                    "JPEG quality",
                    s(13),
                    SECONDARY,
                    true,
                    0,
                );
                g.ui_text(
                    rect(s(27), s(312), s(556), s(24)),
                    "Cloud uploads and recovery copies always use PNG.",
                    s(13),
                    SECONDARY,
                    false,
                    0,
                );
            }
            APPEAR => {
                label(65, "Theme");
                label(150, "Accent color");
                label(232, "Overlay darkness");
            }
            CLOUD => {
                label(65, "Upload server");
                line(186);
                label(196, "Link expiry for new uploads");
                g.ui_text(
                    rect(s(57), s(315), s(524), s(22)),
                    "Password protection requires Skrinsut Cloud 0.6 or later.",
                    s(13),
                    SECONDARY,
                    false,
                    0,
                );
            }
            ABOUT => {
                g.app_icon(rect(s(26), s(83), s(48), s(48)));
                g.ui_text(
                    rect(s(90), s(80), s(328), s(32)),
                    "Skrinsut",
                    s(24),
                    INK,
                    true,
                    0,
                );
                g.ui_text(
                    rect(s(90), s(113), s(328), s(24)),
                    concat!("Version ", env!("CARGO_PKG_VERSION"), "/Windows x64"),
                    s(14),
                    SECONDARY,
                    false,
                    0,
                );
                line(159);
                let state = update::status();
                label(176, "Latest release on GitHub");
                g.ui_text(
                    rect(s(27), s(201), s(374), s(24)),
                    &state.message(),
                    s(14),
                    if state == Status::Failed { DANGER } else { INK },
                    false,
                    0,
                );
                line(245);
                label(
                    263,
                    if prefs::portable().is_some() {
                        "Portable mode"
                    } else {
                        "Windows profile"
                    },
                );
                let profile = if prefs::portable().is_some() {
                    "Settings and upload keys are in SkrinsutData beside the EXE. Keep this folder private."
                } else {
                    "Run Skrinsut.exe --portable to keep separate preferences and upload keys in SkrinsutData beside the EXE."
                };
                g.paragraph(rect(s(27), s(292), s(546), s(56)), profile, s(14), INK);
            }
            _ => (),
        }
    });
}

unsafe fn paint_control(hwnd: HWND, id: i32, item: &DRAWITEMSTRUCT) {
    let dpi = GetDpiForWindow(hwnd) as i32;
    let s = |v: i32| (v * dpi + 48) / 96;
    let child = item.hwndItem;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let focused = item.itemState & ODS_FOCUS != 0;
    let enabled = IsWindowEnabled(child) != 0;
    let mut buf = [0u16; 512];
    let len = GetWindowTextW(child, buf.as_mut_ptr(), 512);
    let text = String::from_utf16_lossy(&buf[..len as usize]);
    let r = item.rcItem;
    draw(item.hDC, r, |g| {
        let (w, h) = (r.right, r.bottom);
        let ink = if enabled { INK } else { 0xff82828c };
        let inner = rect(s(3), s(3), w - s(6), h - s(6));
        let stroke = (dpi as f32 / 96.).max(1.);
        if focused {
            g.stroke_round(rect(1, 1, w - 2, h - 2), s(9), SECONDARY, stroke);
        }
        match id {
            GENERAL..=ABOUT => {
                let active = GetWindowLongPtrW(hwnd, GWLP_USERDATA) == id as isize;
                if pressed {
                    g.round(inner, s(7), RAISED);
                }
                g.ui_text(
                    inner,
                    &text,
                    s(14),
                    if active { INK } else { SECONDARY },
                    active,
                    1,
                );
                if active {
                    g.raw(|| g.fill(rect(s(10), h - s(2), w - s(20), s(2)), prefs::accent()));
                }
            }
            START..=DOUBLE | PROTECT..=THUMB => {
                let checked = GetWindowLongPtrW(child, GWLP_USERDATA) != 0;
                let b = rect(s(4), s(10), s(16), s(16));
                if checked {
                    g.round(b, s(4), if pressed { PRIMARY_DOWN } else { ink });
                    g.line(
                        &[pt(s(8), s(18)), pt(s(11), s(21)), pt(s(16), s(15))],
                        PRIMARY_INK,
                        stroke * 1.8,
                    );
                } else {
                    g.round(b, s(4), if pressed { RAISED_DOWN } else { WELL });
                    g.stroke_round(
                        b,
                        s(4),
                        if enabled { SECONDARY } else { BORDER_ACTIVE },
                        stroke,
                    );
                }
                g.ui_text(rect(s(31), 0, w - s(34), h), &text, s(14), ink, false, 0);
            }
            SERVER | EXPIRY | CHANGE..=LAST_KEY | MODE..=FOLDER => {
                g.round(inner, s(7), if pressed { RAISED } else { WELL });
                g.stroke_round(inner, s(7), BORDER_ACTIVE, stroke);
                g.ui_text(rect(s(15), 0, w - s(51), h), &text, s(14), ink, false, 0);
                g.line(
                    &[
                        pt(w - s(25), h / 2 - s(2)),
                        pt(w - s(20), h / 2 + s(3)),
                        pt(w - s(15), h / 2 - s(2)),
                    ],
                    ink,
                    stroke * 1.5,
                );
            }
            _ => {}
        }
    });
}

// Only poll while a user-requested check is running. Windows drops the
// timer on close, and reopening Settings picks up the same session result.
unsafe fn update_controls(hwnd: HWND) {
    let state = update::status();
    let checking = state == Status::Checking;
    if checking {
        SetTimer(hwnd, CHECK_TIMER, 100, None);
    } else {
        KillTimer(hwnd, CHECK_TIMER);
    }
    set_text(
        hwnd,
        REPO,
        if state.available() {
            "View release"
        } else {
            "View on GitHub"
        },
    );
    set_text(
        hwnd,
        UPDATES,
        match state {
            Status::Idle => "Check for updates",
            Status::Checking => "Checking...",
            Status::Failed => "Try again",
            Status::Checked(..) => "Check again",
        },
    );
    EnableWindow(GetDlgItem(hwnd, UPDATES), (!checking) as i32);
    InvalidateRect(hwnd, null(), 0);
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if w == CHECK_TIMER => {
            if update::status() != Status::Checking {
                update_controls(hwnd);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(hwnd, &mut ps)
            } else {
                w as HDC
            };
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds);
            paint(hwnd, dc, bounds);
            if msg == WM_PAINT {
                EndPaint(hwnd, &ps);
            }
        }
        WM_DRAWITEM if l != 0 => {
            let id = w as i32;
            if matches!(id,GENERAL..=ABOUT|START..=THUMB|SERVER|EXPIRY|MODE..=FOLDER) {
                paint_control(hwnd, id, &*(l as *const DRAWITEMSTRUCT));
            } else if matches!(id, REPO | UPDATES) {
                let mut text = [0u16; 64];
                let n = GetWindowTextW(GetDlgItem(hwnd, id), text.as_mut_ptr(), text.len() as i32);
                button(hwnd, w, l, &String::from_utf16_lossy(&text[..n as usize]));
            } else if let Some((_, _, label, ..)) = ROWS.iter().find(|c| c.1 == id) {
                button(hwnd, w, l, label);
            }
            return 1;
        }
        WM_COMMAND if w >> 16 == BN_CLICKED as usize => {
            PostMessageW(hwnd, ACTION, w, 0);
        }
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

unsafe fn create_window(owner: HWND, draft: &Draft) -> Option<HWND> {
    let hwnd = create(
        owner,
        "Skrinsut.Settings",
        "Skrinsut Settings",
        Some(window),
        SIZE,
        &ROWS
            .iter()
            .map(|&(_, id, label, x, _, width, _)| (id, label, x, width))
            .collect::<Vec<_>>(),
    )?;
    layout(hwnd);
    update_controls(hwnd);
    draft.refresh(hwnd);
    Some(hwnd)
}

pub fn open(owner: HWND) {
    let mut draft = Draft::new(Preferences::load(), Profiles::load());
    unsafe {
        let Some(hwnd) = create_window(owner, &draft) else {
            error(owner, "Could not open Settings.");
            return;
        };
        MODAL.set(true);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(GetDlgItem(hwnd, GENERAL));
        run_dialog(hwnd, &mut draft, |draft| draft.apply(owner));
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
        MODAL.set(false);
    }
}

// Handle commands outside the window procedure. Opening the hotkey recorder
// or a file picker pumps messages recursively while the draft is being edited.
unsafe fn run_dialog(hwnd: HWND, draft: &mut Draft, mut apply: impl FnMut(&Draft) -> Result<()>) {
    let mut msg = MSG::default();
    while IsWindow(hwnd) != 0 {
        match GetMessageW(&mut msg, null_mut(), 0, 0) {
            0 => {
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            -1 => break,
            _ => {}
        }
        let id = if msg.hwnd == hwnd && msg.message == ACTION {
            msg.wParam as i32
        } else if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || IsChild(hwnd, msg.hwnd) != 0) {
            let focus = GetDlgCtrlID(msg.hwnd);
            match msg.wParam as u16 {
                VK_ESCAPE => break,
                VK_RETURN => {
                    if focus == IDCANCEL || (CHANGE..=UPDATES).contains(&focus) {
                        focus
                    } else {
                        IDOK
                    }
                }
                VK_LEFT | VK_RIGHT if (GENERAL..=ABOUT).contains(&focus) => {
                    GENERAL
                        + (focus - GENERAL
                            + if msg.wParam == VK_LEFT as usize {
                                TAB_COUNT - 1
                            } else {
                                1
                            })
                            % TAB_COUNT
                }
                VK_TAB if down(VK_CONTROL) => {
                    GENERAL
                        + (draft.page - GENERAL + if down(VK_SHIFT) { TAB_COUNT - 1 } else { 1 })
                            % TAB_COUNT
                }
                _ => 0,
            }
        } else {
            0
        };
        if id == 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            continue;
        }
        if id == IDCANCEL {
            break;
        }
        if id == IDOK {
            match apply(draft) {
                Ok(()) => break,
                Err(e) => error(hwnd, e),
            }
            continue;
        }
        let child = matches!(id, CHANGE..=LAST_KEY | ADD | EDIT | FOLDER);
        if child {
            EnableWindow(hwnd, 0);
        }
        let result = draft.action(hwnd, id);
        if child {
            EnableWindow(hwnd, 1);
            SetForegroundWindow(hwnd);
        }
        if let Err(e) = result {
            error(hwnd, e);
        }
        draft.refresh(hwnd);
        let control = GetDlgItem(hwnd, id);
        SetFocus(if IsWindowEnabled(control) != 0 {
            control
        } else {
            GetDlgItem(hwnd, draft.page)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Surface;
    fn draft() -> Draft {
        Draft::new(
            Preferences {
                startup: false,
                notifications: true,
                close: true,
                copy: true,
                keys: shortcut::DEFAULTS.map(Some),
                options: prefs::Options::default(),
                folder: r"C:\Pictures\Skrinsut".into(),
            },
            Ok(Profiles::example()),
        )
    }
    unsafe fn snapshot(hwnd: HWND, name: &str) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let image = Surface::new(r.right, r.bottom).unwrap();
        SendMessageW(hwnd, WM_PRINTCLIENT, image.dc as usize, PRF_CLIENT as isize);
        for &(_, id, ..) in ROWS {
            let child = GetDlgItem(hwnd, id);
            if IsWindowVisible(child) == 0 {
                continue;
            }
            let mut pos = RECT::default();
            GetWindowRect(child, &mut pos);
            let mut p = POINT {
                x: pos.left,
                y: pos.top,
            };
            ScreenToClient(hwnd, &mut p);
            let (w, h) = (pos.right - pos.left, pos.bottom - pos.top);
            assert!(p.x >= 0 && p.y >= 0 && p.x + w <= r.right && p.y + h <= r.bottom);
            let control = Surface::new(w, h).unwrap();
            SendMessageW(
                child,
                WM_PRINTCLIENT,
                control.dc as usize,
                PRF_CLIENT as isize,
            );
            BitBlt(image.dc, p.x, p.y, w, h, control.dc, 0, 0, SRCCOPY);
        }
        assert!(image.png(&wide(&format!("target/settings-{name}.png"))));
    }
    #[test]
    fn ok_applies_once_and_cancel_discards_changes() {
        let _gdip = crate::tests::GdiPlus::start();
        unsafe {
            for last in [IDCANCEL, IDOK] {
                let mut state = draft();
                let hwnd = create_window(null_mut(), &state).unwrap();
                for id in [COPY, SHOW, HOTKEYS, CLOUD, last] {
                    SendMessageW(GetDlgItem(hwnd, id), BM_CLICK, 0, 0);
                }
                // Safety net if a control ever stops forwarding clicks.
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                let mut saves = 0;
                run_dialog(hwnd, &mut state, |pending| {
                    assert!(pending.old.copy && !pending.prefs.copy);
                    assert!(pending.old.notifications && !pending.prefs.notifications);
                    saves += 1;
                    Ok(())
                });
                assert_eq!(state.page, CLOUD);
                assert_eq!(saves, usize::from(last == IDOK));
                if IsWindow(hwnd) != 0 {
                    DestroyWindow(hwnd);
                }
            }
        }
    }
    #[test]
    fn manual_github_check() {
        // Keep ordinary tests offline, including the local cloud suite.
        if std::env::var("SKRINSUT_TEST_GITHUB").as_deref() != Ok("1") {
            return;
        }
        let _gdip = crate::tests::GdiPlus::start();
        let mut draft = draft();
        unsafe {
            let hwnd = create_window(null_mut(), &draft).unwrap();
            draft.action(hwnd, ABOUT).unwrap();
            draft.refresh(hwnd);
            assert_eq!(update::status(), Status::Idle);
            draft.action(hwnd, UPDATES).unwrap();
            DestroyWindow(hwnd);
            let hwnd = create_window(null_mut(), &draft).unwrap();
            SetWindowPos(
                hwnd,
                null_mut(),
                -32000,
                -32000,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
            let start = std::time::Instant::now();
            while IsWindowEnabled(GetDlgItem(hwnd, UPDATES)) == 0 {
                assert!(start.elapsed().as_secs() < 35, "check timed out");
                let mut msg = MSG::default();
                if PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            let status = update::status();
            println!("{}", status.message());
            snapshot(hwnd, "version");
            DestroyWindow(hwnd);
            assert!(matches!(status, Status::Checked(..)));
        }
    }
    #[test]
    fn settings_tabs_and_pending_changes() {
        let _gdip = crate::tests::GdiPlus::start();
        let mut draft = draft();
        unsafe {
            let hwnd = create_window(null_mut(), &draft).unwrap();
            SetWindowPos(
                hwnd,
                null_mut(),
                -32000,
                -32000,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
            let click = |id| {
                SendMessageW(GetDlgItem(hwnd, id), BM_CLICK, 0, 0);
                let mut msg = MSG::default();
                assert_ne!(PeekMessageW(&mut msg, hwnd, ACTION, ACTION, PM_REMOVE), 0);
                assert_eq!(msg.wParam, id as usize);
            };
            snapshot(hwnd, "general");
            for id in [SHOW, START, COPY, HOTKEYS, CLOUD] {
                click(id);
                draft.action(hwnd, id).unwrap();
                draft.refresh(hwnd);
                assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, CLOSE)), 0);
                if id == HOTKEYS {
                    assert_eq!(IsWindowVisible(GetDlgItem(hwnd, START)), 0);
                    assert_ne!(IsWindowVisible(GetDlgItem(hwnd, CHANGE)), 0);
                    snapshot(hwnd, "hotkeys");
                }
            }
            snapshot(hwnd, "cloud");
            assert_ne!(IsWindowVisible(GetDlgItem(hwnd, SERVER)), 0);
            assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, EDIT)), 0);
            assert_eq!(IsWindowVisible(GetDlgItem(hwnd, CHANGE)), 0);
            assert!(draft.prefs.startup && !draft.prefs.copy && !draft.prefs.notifications);
            assert!(!draft.old.startup && draft.old.copy && draft.old.notifications);
            draft.profiles.as_mut().unwrap().set_expiry(4);
            assert_eq!(draft.original.as_ref().unwrap().expiry(), Some(2));
            draft.profiles = Ok(Profiles::default());
            draft.refresh(hwnd);
            assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, EXPIRY)), 0);
            assert_eq!(IsWindowEnabled(GetDlgItem(hwnd, REMOVE)), 0);
            assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, ADD)), 0);
            for (page, name) in [
                (CAPTURE, "capture"),
                (OUTPUT, "output"),
                (APPEAR, "appearance"),
                (ABOUT, "about"),
            ] {
                draft.action(hwnd, page).unwrap();
                draft.refresh(hwnd);
                snapshot(hwnd, name);
            }
            prefs::set(prefs::Options {
                theme: 1,
                accent: 1,
                ..Default::default()
            });
            draft.action(hwnd, GENERAL).unwrap();
            draft.refresh(hwnd);
            snapshot(hwnd, "light");
            prefs::set(Default::default());
            click(IDCANCEL);
            DestroyWindow(hwnd);
        }
    }
}
