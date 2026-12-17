//! Desktop configuration holds an upload-only key. Only the flattened crop
//! crosses the network, and a redirect can never forward the key elsewhere.
use crate::{color, complete, error, tray, wide, with_session, Session, MODAL};
use std::{
    cell::{Cell, RefCell},
    fs,
    mem::size_of,
    path::PathBuf,
    ptr::null,
    sync::{Arc, Mutex},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Controls::Dialogs::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub const DONE: u32 = WM_APP + 4;
const INVALID: &str = "Invalid settings. Import a Cloud.skrinsut file from your gallery.";
const NO_CONFIG: &str = "Choose or add a server in Settings > Cloud.";
const NETWORK: &str =
    "Check your connection. If the upload timed out, check the gallery before retrying.";
const BAD_RESPONSE: &str = "Unexpected response from the screenshot server.";
pub const OPTIONS: [(&str, &str); 5] = [
    ("never", "Keep uploads indefinitely"),
    ("hour", "Expire after 1 hour"),
    ("day", "Expire after 1 day"),
    ("week", "Expire after 7 days"),
    ("month", "Expire after 30 days"),
];
type Outcome<T> = Result<T, &'static str>;
#[derive(Clone, PartialEq)]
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
    if let Some(dir) = crate::prefs::portable() {
        return Ok(dir.join("cloud.ini"));
    }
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
            Some((host, port)) if port.bytes().all(|c| c.is_ascii_digit()) => {
                (host, port.parse::<u16>().map_err(|_| INVALID)?)
            }
            Some(_) => return Err(INVALID),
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
    fn authority(&self) -> &str {
        self.origin.split_once("://").unwrap().1
    }
}
mod notification;
mod profiles;
mod server_dialog;
pub use profiles::{Profiles, ServerAction};
thread_local! {
 static BUSY:Cell<bool>=const{Cell::new(false)};
 static LAST:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
}
struct Job {
    password: Option<String>,
    settings: Settings,
    png: Vec<u8>,
}
static RESULT: Mutex<Option<(Arc<Job>, Outcome<String>)>> = Mutex::new(None);
pub fn busy() -> bool {
    BUSY.get()
}
pub fn has_link() -> bool {
    LAST.with_borrow(|v| !v.is_empty())
}
pub fn history() -> Vec<String> {
    LAST.with_borrow(Clone::clone)
}
pub fn clear_history() {
    LAST.take();
}
fn remember_link(url: String) {
    LAST.with_borrow_mut(|list| {
        list.retain(|v| v != &url);
        list.insert(0, url);
        list.truncate(10);
    });
}
pub fn copy_last(hwnd: HWND) -> Outcome<()> {
    let link = LAST
        .with_borrow(|v| v.first().cloned())
        .ok_or("Upload a screenshot first.")?;
    if color::copy_text(hwnd, &link) {
        Ok(())
    } else {
        Err("Could not copy the link.")
    }
}
fn link(base: &str, body: &[u8]) -> Outcome<String> {
    if body.len() != 24 || !body.iter().copied().all(token_char) {
        return Err(BAD_RESPONSE);
    }
    Ok(format!("{base}/s/{}", String::from_utf8_lossy(body)))
}
fn upload(settings: &Settings, png: &[u8], password: Option<&str>) -> Outcome<String> {
    // A distinct endpoint and content type prevent an older server from
    // accepting a password-protected request as an unprotected screenshot.
    let payload;
    let (path, mime, bytes) = if let Some(secret) = password {
        payload = [secret.as_bytes(), b"\n", png].concat();
        (
            "/api/images/protected",
            "application/vnd.skrinsut.protected",
            payload.as_slice(),
        )
    } else {
        ("/api/images", "image/png", png)
    };
    let headers = format!(
        "Authorization: Bearer {}\r\nContent-Type: {mime}\r\nAccept: text/plain\r\n",
        settings.token
    );
    let route = format!("{path}?expiry={}", settings.expiry);
    let response = crate::http::request(
        &settings.host,
        settings.port,
        settings.tls,
        &route,
        Some((&headers, bytes)),
    )
    .ok_or(NETWORK)?;
    match response.status {
        201 => (),
        401 | 403 => {
            return Err("Upload rejected. Import fresh server settings from your gallery.")
        }
        404 | 415 if password.is_some() => {
            return Err("Protected uploads require Skrinsut Cloud 0.6 or later.")
        }
        409 => return Err("Upload storage limit reached. Contact the gallery owner."),
        413 | 422 => return Err("The image exceeds the server limits. Try a smaller selection."),
        300..=399 => {
            return Err("The server redirected the upload. Configure the final HTTPS address.")
        }
        500..=599 => {
            return Err("The screenshot server is unavailable. Check the gallery before retrying.")
        }
        _ => return Err(BAD_RESPONSE),
    }
    let mut result = [0u8; 25];
    let used = response.read(&mut result).ok_or(NETWORK)?;
    link(&settings.origin, &result[..used])
}
pub fn destination() -> String {
    Profiles::load()
        .ok()
        .and_then(|list| list.current().ok().map(|s| s.authority().to_owned()))
        .unwrap_or_else(|| "cloud (no server)".into())
}
pub fn start(hwnd: HWND, once: bool) -> Outcome<()> {
    if busy() {
        return Ok(());
    }
    let mut profiles = Profiles::load()?;
    if once {
        let names = profiles.names();
        if names.is_empty() {
            return Err(NO_CONFIG);
        }
        let Some(i) =
            crate::settings::popup(hwnd, crate::session::pointer(), &names, profiles.active())
        else {
            return Ok(());
        };
        profiles.select(i);
    }
    let cfg = profiles.current()?.clone();
    let password = if crate::prefs::get().protect {
        let Some(secret) = server_dialog::password(hwnd, &cfg.origin)? else {
            return Ok(());
        };
        Some(secret)
    } else {
        None
    };
    let image = with_session(Session::output)
        .flatten()
        .ok_or("Could not render the image.")?;
    let bytes = image
        .png_bytes()
        .ok_or("Could not encode the PNG. Select a smaller region (20 MiB maximum).")?;
    notification::prepare(&image);
    run(
        hwnd,
        Arc::new(Job {
            settings: cfg,
            password,
            png: bytes,
        }),
    )?;
    complete(hwnd);
    Ok(())
}
fn run(hwnd: HWND, job: Arc<Job>) -> Outcome<()> {
    let window = hwnd as usize;
    let host = job.settings.authority().to_owned();
    std::thread::Builder::new()
        .name("upload".into())
        .spawn(move || {
            let result = upload(&job.settings, &job.png, job.password.as_deref());
            *RESULT.lock().unwrap() = Some((job, result));
            unsafe {
                PostMessageW(window as HWND, DONE, 0, 0);
            }
        })
        .map_err(|_| {
            notification::discard_preview();
            "Could not start upload."
        })?;
    BUSY.set(true);
    notification::started(hwnd, host);
    Ok(())
}
pub fn finish(hwnd: HWND) {
    let Some((job, result)) = RESULT.lock().unwrap().take() else {
        return;
    };
    BUSY.set(false);
    match result {
        Ok(link) => {
            let copied = tray::auto_copy().then(|| color::copy_text(hwnd, &link));
            crate::prefs::sound();
            remember_link(link.clone());
            notification::success(hwnd, link, copied);
        }
        Err(message) => notification::failure(hwnd, job, message),
    }
}
pub fn before_capture(hwnd: HWND) -> bool {
    notification::before_capture(hwnd)
}
pub fn open(hwnd: HWND, url: &str) -> Outcome<()> {
    if unsafe {
        ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as usize
        <= 32
    {
        Err("Could not open the link.")
    } else {
        Ok(())
    }
}
fn import(hwnd: HWND) -> Outcome<Option<Settings>> {
    unsafe {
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
            return Ok(None);
        }
        let name =
            String::from_utf16_lossy(&file[..file.iter().position(|&u| u == 0).ok_or(INVALID)?]);
        if fs::metadata(&name).map_err(|_| INVALID)?.len() > 1024 {
            return Err(INVALID);
        }
        let cfg = Settings::parse(&fs::read_to_string(name).map_err(|_| INVALID)?)?;
        Ok(Some(cfg))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_links_are_bounded_and_clearable() {
        for i in 0..13 {
            remember_link(i.to_string());
        }
        remember_link("8".into());
        assert_eq!(history().len(), 10);
        assert_eq!(history()[..2], ["8", "12"]);
        clear_history();
        assert!(!has_link());
    }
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
        let result = upload(&cfg, &png, None).unwrap();
        let locked = upload(&cfg, &png, Some("synthetic-only")).unwrap();
        assert_ne!(locked, result);
        assert!(result.starts_with(&(cfg.origin + "/s/")));
    }
}
