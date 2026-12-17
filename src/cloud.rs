//! Desktop configuration holds an upload-only key. Only the flattened crop
//! crosses the network, and a redirect can never forward the key elsewhere.
use crate::{color, dismiss, error, tray, wide, with_session, Session, MODAL};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    fs,
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::Mutex,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::{
    Foundation::*,
    Networking::WinHttp::*,
    UI::{Controls::Dialogs::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub const DONE: u32 = WM_APP + 4;
const INVALID: &str = "Invalid settings. Import a Cloud.skrinsut file from your gallery.";
const NO_CONFIG:&str="Start Skrinsut Cloud on this PC or import your server settings from the tray menu under Skrinsut Cloud.";
const NETWORK:&str="Could not reach Skrinsut Cloud. Check the server and your connection. If the upload timed out, check the gallery before retrying.";
const BAD_RESPONSE: &str = "Unexpected response from the screenshot server.";
pub const OPTIONS: [(&str, &str); 5] = [
    ("never", "Keep uploads indefinitely"),
    ("hour", "Expire after 1 hour"),
    ("day", "Expire after 1 day"),
    ("week", "Expire after 7 days"),
    ("month", "Expire after 30 days"),
];
type Outcome<T> = Result<T, &'static str>;
struct Settings {
    origin: String,
    host: String,
    port: u16,
    tls: bool,
    token: String,
    expiry: String,
}
fn token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')
}
fn path() -> Outcome<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("Skrinsut").join("cloud.ini"))
        .ok_or(NO_CONFIG)
}
impl Settings {
    fn parse(data: &str) -> Outcome<Self> {
        let mut lines = data.lines();
        let origin = lines
            .next()
            .and_then(|s| s.strip_prefix("server="))
            .ok_or(INVALID)?;
        let token = lines
            .next()
            .and_then(|s| s.strip_prefix("token="))
            .ok_or(INVALID)?;
        let expiry = match lines.next() {
            Some(line) => line.strip_prefix("expiry=").ok_or(INVALID)?,
            None => "never",
        };
        if !OPTIONS.iter().any(|(key, _)| *key == expiry)
            || lines.next().is_some()
            || !(32..=128).contains(&token.len())
            || !token.bytes().all(token_char)
        {
            return Err(INVALID);
        }
        let (scheme, authority) = origin.split_once("://").ok_or(INVALID)?;
        let tls = scheme == "https";
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, port.parse::<u16>().map_err(|_| INVALID)?),
            None => (authority, if tls { 443 } else { 80 }),
        };
        if (!tls && (scheme != "http" || !matches!(host, "127.0.0.1" | "localhost")))
            || port == 0
            || host.is_empty()
            || host.len() > 253
            || !host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'.')
        {
            return Err(INVALID);
        }
        Ok(Self {
            origin: origin.into(),
            host: host.into(),
            port,
            tls,
            token: token.into(),
            expiry: expiry.into(),
        })
    }
    fn load() -> Outcome<Self> {
        Self::parse(&fs::read_to_string(path()?).map_err(|_| NO_CONFIG)?)
    }
    fn save(&self) -> Outcome<()> {
        let p = path()?;
        let temp = p.with_extension("new");
        let text = format!(
            "server={}\ntoken={}\nexpiry={}\n",
            self.origin, self.token, self.expiry
        );
        fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(&temp, text))
            .and_then(|_| fs::rename(temp, p))
            .map_err(|_| "Could not save server settings.")
    }
}
thread_local! {
 static BUSY:Cell<bool>=const{Cell::new(false)};
 static LAST:RefCell<Option<String>>=const{RefCell::new(None)};
}
static RESULT: Mutex<Option<Outcome<String>>> = Mutex::new(None);
pub fn busy() -> bool {
    BUSY.get()
}
pub fn has_link() -> bool {
    LAST.with_borrow(Option::is_some)
}
pub fn lifetime() -> String {
    Settings::load().map(|s| s.expiry).unwrap_or_default()
}

struct Handle(*mut c_void);
impl Handle {
    fn new(ptr: *mut c_void) -> Outcome<Self> {
        if ptr.is_null() {
            Err(NETWORK)
        } else {
            Ok(Self(ptr))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn link(base: &str, body: &[u8]) -> Outcome<String> {
    if body.len() != 24 || !body.iter().copied().all(token_char) {
        return Err(BAD_RESPONSE);
    }
    Ok(format!("{base}/s/{}", String::from_utf8_lossy(body)))
}
fn upload(settings: &Settings, bytes: &[u8]) -> Outcome<String> {
    unsafe {
        let agent = wide("Skrinsut/0.5");
        let policy = if settings.tls {
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        } else {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        };
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), policy, null(), null(), 0))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 20000, 25000) == 0 {
            return Err(NETWORK);
        }
        let connection = Handle::new(WinHttpConnect(
            session.0,
            wide(&settings.host).as_ptr(),
            settings.port,
            0,
        ))?;
        let route = wide(&format!("/api/images?expiry={}", settings.expiry));
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            wide("POST").as_ptr(),
            route.as_ptr(),
            null(),
            null(),
            null(),
            if settings.tls { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        let redirect = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&redirect as *const u32).cast(),
            4,
        ) == 0
        {
            return Err(NETWORK);
        }
        let headers = wide(&format!(
            "Authorization: Bearer {}\r\nContent-Type: image/png\r\nAccept: text/plain\r\n",
            settings.token
        ));
        let length = bytes.len() as u32;
        if WinHttpSendRequest(
            req.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            bytes.as_ptr().cast(),
            length,
            length,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(NETWORK);
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        ) == 0
        {
            return Err(NETWORK);
        }
        match status {
            201 => (),
            401 | 403 => {
                return Err("Upload rejected. Import fresh server settings from your gallery.")
            }
            409 => return Err("Upload storage limit reached. Contact the gallery owner."),
            413 | 422 => {
                return Err("The image exceeds the server limits. Try a smaller selection.")
            }
            300..=399 => {
                return Err("The server redirected the upload. Configure the final HTTPS address.")
            }
            500..=599 => {
                return Err(
                    "The screenshot server is unavailable. Check the gallery before retrying.",
                )
            }
            _ => return Err(BAD_RESPONSE),
        }
        let mut result = [0u8; 25];
        let mut used = 0;
        while used < result.len() {
            let mut n = 0;
            if WinHttpReadData(
                req.0,
                result[used..].as_mut_ptr().cast(),
                (result.len() - used) as u32,
                &mut n,
            ) == 0
            {
                return Err(NETWORK);
            }
            if n == 0 {
                break;
            }
            used += n as usize;
        }
        link(&settings.origin, &result[..used])
    }
}
pub fn start(hwnd: HWND) -> Outcome<()> {
    if busy() {
        return Ok(());
    }
    let cfg = Settings::load()?;
    let bytes = with_session(Session::output)
        .flatten()
        .and_then(|s| s.png_bytes())
        .ok_or("Could not encode the PNG. Select a smaller region (20 MiB maximum).")?;
    let window = hwnd as usize;
    std::thread::Builder::new()
        .name("upload".into())
        .spawn(move || {
            let result = upload(&cfg, &bytes);
            *RESULT.lock().unwrap() = Some(result);
            unsafe {
                PostMessageW(window as HWND, DONE, 0, 0);
            }
        })
        .map_err(|_| "Could not start upload.")?;
    BUSY.set(true);
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
    Ok(())
}
pub fn finish(hwnd: HWND) {
    let Some(result) = RESULT.lock().unwrap().take() else {
        return;
    };
    BUSY.set(false);
    match result {
        Ok(link) => {
            dismiss(hwnd);
            let ok = color::copy_text(hwnd, &link);
            let local = link.starts_with("http://");
            LAST.set(Some(link));
            tray::notice(
                hwnd,
                if !ok {
                    "Uploaded. Use Copy last share link in the tray menu."
                } else if local {
                    "Local link copied. It only works on this PC."
                } else {
                    "Uploaded and copied the share link."
                },
            )
        }
        Err(message) => {
            MODAL.set(true);
            if with_session(|_| ()).is_some() {
                unsafe {
                    ShowWindow(hwnd, SW_SHOW);
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                }
            }
            error(hwnd, message);
            MODAL.set(false);
        }
    }
}
fn configure(hwnd: HWND, item: i32) -> Outcome<()> {
    unsafe {
        match item {
            30 => {
                let cfg = Settings::load()?;
                if ShellExecuteW(
                    hwnd,
                    wide("open").as_ptr(),
                    wide(&cfg.origin).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                ) as usize
                    <= 32
                {
                    return Err("Could not open the gallery.");
                }
            }
            31 => {
                let text = LAST
                    .with_borrow(Clone::clone)
                    .ok_or("Upload a screenshot first.")?;
                if !color::copy_text(hwnd, &text) {
                    return Err("The clipboard is busy. Try again.");
                }
            }
            32 => {
                let mut file = vec![0u16; 32768];
                let filter = wide("Skrinsut settings\0*.skrinsut\0");
                let mut dialog = OPENFILENAMEW {
                    lStructSize: size_of::<OPENFILENAMEW>() as u32,
                    hwndOwner: hwnd,
                    lpstrFilter: filter.as_ptr(),
                    lpstrFile: file.as_mut_ptr(),
                    nMaxFile: file.len() as u32,
                    Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
                    ..Default::default()
                };
                if GetOpenFileNameW(&mut dialog) == 0 {
                    return Ok(());
                }
                let name = String::from_utf16_lossy(
                    &file[..file.iter().position(|&u| u == 0).ok_or(INVALID)?],
                );
                if fs::metadata(&name).map_err(|_| INVALID)?.len() > 1024 {
                    return Err(INVALID);
                }
                let cfg = Settings::parse(&fs::read_to_string(name).map_err(|_| INVALID)?)?;
                let msg = format!(
                    "Send future Ctrl+D uploads to\n\n{}\n\nOnly connect to a server you trust.",
                    cfg.origin
                );
                if MessageBoxW(
                    hwnd,
                    wide(&msg).as_ptr(),
                    wide("Connect Skrinsut Cloud").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                ) == IDYES
                {
                    cfg.save()?;
                    LAST.take();
                    tray::notice(hwnd, "Server settings saved.")
                }
            }
            40..=44 => {
                let mut cfg = Settings::load()?;
                cfg.expiry = OPTIONS[(item - 40) as usize].0.into();
                cfg.save()?;
            }
            _ => (),
        }
        Ok(())
    }
}
pub fn menu(hwnd: HWND, item: i32) {
    MODAL.set(true);
    if let Err(msg) = configure(hwnd, item) {
        error(hwnd, msg)
    }
    MODAL.set(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_config_and_response() {
        let cfg = |host: &str| {
            Settings::parse(&format!(
                "server={host}\ntoken={}\nexpiry=day\n",
                "f".repeat(43)
            ))
        };
        for v in [
            "http://example.com",
            "http://localhost.example",
            "https://abc/path",
            "https://user@host",
            "ftp://localhost",
        ] {
            assert!(cfg(v).is_err())
        }
        assert!(cfg("https://shots.example.com").is_ok());
        assert!(cfg("http://127.0.0.1:47831").is_ok());
        assert!(link("https://example.com", b"https://example.com/test").is_err())
    }
    #[test]
    #[ignore = "Requires a temporary local Skrinsut integration server."]
    fn upload_synthetic() {
        let cfg = Settings::parse(&std::env::var("SKRINSUT_TEST_SETTINGS").unwrap()).unwrap();
        assert_eq!(cfg.host, "127.0.0.1");
        use crate::{
            editor::*,
            graphics::{Canvas, Surface},
        };
        let _gdip = crate::tests::GdiPlus::start();
        let src = Surface::new(900, 500).unwrap();
        let mut e = Editor::new(900, 500);
        Canvas::new(&src).unwrap().fill(e.bounds, 0xffffffff);
        e.crop = Some(rect(10, 10, 778, 360));
        e.tool = Tool::Line;
        e.start(pt(30, 234), 4, false);
        e.finish(pt(400, 234), false);
        let png = src.export(&e).unwrap().png_bytes().unwrap();
        let result = upload(&cfg, &png).unwrap();
        assert!(result.starts_with(&(cfg.origin + "/s/")));
    }
}
