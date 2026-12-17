use crate::{graphics::Surface, prefs, tray, wide};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Com::*, SystemInformation::GetLocalTime},
    UI::{Controls::Dialogs::*, Shell::*},
};

type Result<T> = std::result::Result<T, &'static str>;
const SAVE_ERROR: &str = "Could not save the screenshot. Check the folder and available space.";
const EXT: [&str; 3] = ["png", "jpg", "webp"];

pub fn browse(hwnd: HWND) -> Option<String> {
    unsafe {
        let init = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32);
        let mut name = [0u16; 260];
        let title = wide("Choose a folder for screenshots");
        let info = BROWSEINFOW {
            hwndOwner: hwnd,
            pszDisplayName: name.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            ..Default::default()
        };
        let item = SHBrowseForFolderW(&info);
        let ok = !item.is_null() && SHGetPathFromIDListW(item, name.as_mut_ptr()) != 0;
        CoTaskMemFree(item.cast());
        if init >= 0 {
            CoUninitialize();
        }
        if !ok {
            return None;
        }
        Some(String::from_utf16_lossy(
            &name[..name.iter().position(|&v| v == 0)?],
        ))
    }
}
pub fn folder(choice: &str) -> PathBuf {
    if !choice.is_empty() {
        return choice.into();
    }
    if let Some(portable) = prefs::portable() {
        return portable.join("Captures");
    }
    unsafe {
        let mut path = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Pictures, 0, null_mut(), &mut path) == 0 {
            let mut len = 0;
            while *path.add(len) != 0 {
                len += 1;
            }
            let dir = OsString::from_wide(std::slice::from_raw_parts(path, len));
            CoTaskMemFree(path.cast());
            return PathBuf::from(dir).join("Skrinsut");
        }
    }
    PathBuf::new()
}

fn stem(pattern: usize) -> String {
    let mut t = SYSTEMTIME::default();
    unsafe {
        GetLocalTime(&mut t);
    }
    let (y, m, d, h, min, s) = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    match pattern {
        1 => format!("{y:04}-{m:02}-{d:02}_{h:02}-{min:02}-{s:02}"),
        2 => format!("Screenshot_{y:04}{m:02}{d:02}_{h:02}{min:02}{s:02}"),
        _ => format!("Skrinsut {y:04}-{m:02}-{d:02} {h:02}.{min:02}.{s:02}"),
    }
}
fn bytes(img: &Surface, fmt: usize) -> Result<Vec<u8>> {
    if fmt == 2 {
        return img
            .webp()
            .ok_or("WebP supports dimensions up to 16383 pixels. Try PNG.");
    }
    let quality = (fmt == 1).then(|| [70, 80, 90, 95, 100][prefs::get().quality]);
    img.encode(quality, u32::MAX as u64)
        .ok_or("Could not encode this image.")
}
fn unique(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    if !dir.is_absolute() {
        return Err(SAVE_ERROR);
    }
    fs::create_dir_all(dir).map_err(|_| SAVE_ERROR)?;
    for i in 0..10000 {
        let name = if i == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let path = dir.join(name);
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                if file.write_all(bytes).is_err() {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(SAVE_ERROR);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(SAVE_ERROR),
        }
    }
    Err(SAVE_ERROR)
}
pub fn quick(img: &Surface) -> Result<bool> {
    let opts = prefs::get();
    let dir = folder(&tray::setting("Folder"));
    unique(
        &dir,
        &stem(opts.pattern),
        EXT[opts.format],
        &bytes(img, opts.format)?,
    )?;
    Ok(true)
}
pub fn save_dialog(hwnd: HWND, img: &Surface) -> Result<bool> {
    let Some((path, fmt)) = choose(hwnd, false)? else {
        return Ok(false);
    };
    fs::write(path, bytes(img, fmt)?).map_err(|_| SAVE_ERROR)?;
    Ok(true)
}
pub fn save_bytes(hwnd: HWND, bytes: &[u8]) -> Result<bool> {
    let Some((path, _)) = choose(hwnd, true)? else {
        return Ok(false);
    };
    fs::write(path, bytes).map_err(|_| SAVE_ERROR)?;
    Ok(true)
}
fn choose(hwnd: HWND, png_only: bool) -> Result<Option<(PathBuf, usize)>> {
    let opts = prefs::get();
    let mut path = vec![0u16; 32768];
    let name = wide(&stem(opts.pattern));
    path[..name.len()].copy_from_slice(&name);
    let fmt = if png_only { 0 } else { opts.format };
    let filter = wide(if png_only {
        "PNG image (*.png)\0*.png\0"
    } else {
        "PNG image (*.png)\0*.png\0JPEG image (*.jpg)\0*.jpg;*.jpeg\0WebP image (*.webp)\0*.webp\0"
    });
    let ext = wide(EXT[fmt]);
    let choice = tray::setting("Folder");
    let initial = folder(&choice);
    if choice.is_empty() && initial.is_absolute() {
        // The Windows dialog ignores a location that doesn't exist yet.
        // Let the user browse elsewhere if their Pictures folder is unavailable.
        let _ = fs::create_dir_all(&initial);
    }
    let folder = initial.to_string_lossy();
    let dir = wide(&folder);
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: fmt as u32 + 1,
        lpstrInitialDir: if folder.is_empty() {
            std::ptr::null()
        } else {
            dir.as_ptr()
        },
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    unsafe {
        if GetSaveFileNameW(&mut dialog) == 0 {
            return if CommDlgExtendedError() == 0 {
                Ok(None)
            } else {
                Err("Could not open the save dialog.")
            };
        }
    }
    let path = PathBuf::from(OsString::from_wide(
        &path[..path.iter().position(|&v| v == 0).ok_or(SAVE_ERROR)?],
    ));
    let format = match path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => 0,
        "jpg" | "jpeg" if !png_only => 1,
        "webp" if !png_only => 2,
        _ => return Err("Use the extension for a supported image format."),
    };
    Ok(Some((path, format)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_files_and_collisions() {
        let _gdip = crate::tests::GdiPlus::start();
        let img = Surface::new(13, 11).unwrap();
        crate::graphics::Canvas::new(&img)
            .unwrap()
            .fill(crate::editor::rect(0, 0, 13, 11), 0xff1122aa);
        for (fmt, magic) in [
            (0, &b"\x89PNG"[..]),
            (1, &b"\xff\xd8\xff"[..]),
            (2, &b"RIFF"[..]),
        ] {
            let data = bytes(&img, fmt).unwrap();
            assert!(data.starts_with(magic));
            fs::write(format!("target/encoded.{}", EXT[fmt]), data).unwrap();
        }
        let folder = std::env::temp_dir().join(format!("skr-output-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let a = unique(&folder, "test", "png", b"one").unwrap();
        let b = unique(&folder, "test", "png", b"two").unwrap();
        assert_ne!(a, b);
        assert_eq!(fs::read(&a).unwrap(), b"one");
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
