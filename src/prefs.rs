//! Local preferences. Portable sessions deliberately use a separate profile.
use crate::{editor::*, tray};
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};
static PORTABLE: OnceLock<PathBuf> = OnceLock::new();
pub fn portable() -> Option<&'static Path> {
    PORTABLE.get().map(PathBuf::as_path)
}
pub fn init() -> Result<(), &'static str> {
    let mut dir = std::env::current_exe().map_err(|_| "Cannot locate Skrinsut.")?;
    dir.pop();
    if std::env::args_os().any(|arg| arg == "--portable") || dir.join("Skrinsut.portable").is_file()
    {
        dir.push("SkrinsutData");
        fs::create_dir_all(&dir)
            .map_err(|_| "Portable mode needs a writable folder beside the EXE.")?;
        let _ = PORTABLE.set(dir);
    }
    set(Options::load());
    Ok(())
}
pub fn local_read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join("settings.ini"))
        .unwrap_or_default()
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once('=')?;
            (k == name).then(|| v.to_string())
        })
        .unwrap_or_default()
}
pub fn local_write(dir: &Path, name: &str, value: &str) -> bool {
    if value.contains(['\r', '\n']) {
        return false;
    }
    let path = dir.join("settings.ini");
    let prev = match fs::read_to_string(&path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return false,
    };
    let mut next = String::new();
    for line in prev
        .lines()
        .filter(|s| s.split_once('=').is_some_and(|(k, _)| k != name))
    {
        next.push_str(line);
        next.push('\n');
    }
    if !value.is_empty() {
        next.push_str(&format!("{name}={value}\n"));
    }
    let temp = path.with_extension("new");
    fs::write(&temp, next)
        .and_then(|_| fs::rename(temp, path))
        .is_ok()
}
pub const MODES: [&str; 3] = ["Edit first", "Copy immediately", "Save immediately"];
pub const FORMATS: [&str; 3] = ["PNG", "JPEG", "WebP (lossless)"];
pub const QUALITY: [&str; 5] = ["70%", "80%", "90%", "95%", "100%"];
pub const PATTERNS: [&str; 3] = [
    "Skrinsut YYYY-MM-DD HH.mm.ss",
    "YYYY-MM-DD_HH-mm-ss",
    "Screenshot_YYYYMMDD_HHmmss",
];
pub const THEMES: [&str; 3] = ["Dark", "Light", "Follow Windows"];
pub const ACCENTS: [&str; 5] = ["Neutral", "Blue", "Mint", "Amber", "Rose"];
pub const DIMS: [&str; 5] = ["Off", "25%", "40%", "55%", "70%"];

// Persist stable names and validate every index before using it in a menu.
macro_rules! options {
    ($($flag:ident=$default:literal,)*; $($field:ident=$index:literal => $choices:ident,)*)=>{
        #[derive(Clone,Copy,PartialEq,Eq,Debug)]
        pub struct Options {$(pub $flag:bool,)* $(pub $field:usize,)*}
        impl Default for Options {
            fn default()->Self{Self{$($flag:$default,)* $($field:$index,)*}}
        }
        impl Options{
            fn load()->Self{
                Self{
                    $($flag:tray::setting(stringify!($flag)).parse().unwrap_or($default),)*
                    $($field:tray::setting(stringify!($field)).parse().ok().filter(|&v: &usize|v<$choices.len()).unwrap_or($index),)*
                }
            }
            pub fn changes(self,old:Self)->Vec<(&'static str,String)>{
                let mut changes=Vec::new();
                $(if self.$flag!=old.$flag {changes.push((stringify!($flag),self.$flag.to_string()));})*
                $(if self.$field!=old.$field {changes.push((stringify!($field),self.$field.to_string()));})*
                changes
            }
        }
    };
}
options! {
    cursor=false,region=false,tools=false,feedback=false,sound=false,thumbnail=false,
    protect=false,double_click=true,animate=true,;
    mode=0=>MODES,format=0=>FORMATS,quality=2=>QUALITY,pattern=0=>PATTERNS,
    theme=0=>THEMES,accent=0=>ACCENTS,dim=3=>DIMS,
}
thread_local! {
    static CURRENT:Cell<Options>=Cell::new(Options::default());
    static LIGHT:Cell<bool>=const{Cell::new(false)};
}
pub fn get() -> Options {
    CURRENT.get()
}
pub fn set(options: Options) {
    CURRENT.set(options);
    LIGHT.set(options.theme == 1 || options.theme == 2 && tray::windows_light());
}
pub fn light() -> bool {
    LIGHT.get()
}
pub fn accent() -> u32 {
    let i = get().accent;
    if light() {
        [0xff222226, 0xff1d57b6, 0xff08714c, 0xff945507, 0xffb52155][i]
    } else {
        [0xffededef, 0xff8abaff, 0xff69dcaf, 0xffffc269, 0xffff95b5][i]
    }
}
pub fn sound() {
    if get().sound {
        use windows_sys::Win32::Media::Audio::*;
        unsafe {
            PlaySoundW(
                crate::wide("SystemAsterisk").as_ptr(),
                std::ptr::null_mut(),
                SND_ALIAS | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

const TOOLS: [Tool; 12] = [
    Tool::Move,
    Tool::Pen,
    Tool::Line,
    Tool::Arrow,
    Tool::Box,
    Tool::Highlight,
    Tool::Text,
    Tool::Blur,
    Tool::Pixelate,
    Tool::Redact,
    Tool::Ellipse,
    Tool::Number,
];
pub fn remember(e: &Editor, b: Area, region: bool) {
    let opts = get();
    if opts.tools {
        let tool = TOOLS.iter().position(|&t| t == e.tool).unwrap_or(0);
        tray::store(
            "LastTool",
            &format!("{tool} {} {} {}", e.width, e.color, e.highlight),
        );
    }
    if let Some(c) = e.crop.filter(|_| opts.region && region) {
        tray::store(
            "LastRegion",
            &format!(
                "{} {} {} {} {} {} {} {}",
                b.x, b.y, b.w, b.h, c.x, c.y, c.w, c.h
            ),
        );
    }
}
pub fn restore(e: &mut Editor, b: Area, region: bool) {
    let opts = get();
    if opts.tools {
        let values = tray::setting("LastTool");
        let mut parts = values.split_whitespace().map(|v| v.parse::<u32>().ok());
        if let (Some(Some(i)), Some(Some(width)), Some(Some(color)), Some(Some(highlight))) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            e.tool = TOOLS.get(i as usize).copied().unwrap_or(Tool::Move);
            e.width = width.clamp(1, 20) as i32;
            e.color = color | 0xff000000;
            e.highlight = highlight | 0xff000000;
        }
    }
    if region && opts.region {
        e.crop = parse_region(b, &tray::setting("LastRegion"));
    }
}
fn parse_region(b: Area, data: &str) -> Option<Area> {
    let v = data
        .split_whitespace()
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let [bx, by, bw, bh, x, y, w, h] = v[..] else {
        return None;
    };
    (rect(bx, by, bw, bh) == b
        && x >= 0
        && y >= 0
        && w > 0
        && h > 0
        && x.checked_add(w)? <= b.w
        && y.checked_add(h)? <= b.h)
        .then(|| rect(x, y, w, h))
}
// The palette is applied to interface drawing only. Image pixels, swatches
// and annotations always keep their exact colors.
pub fn ui_color(c: u32) -> u32 {
    if !light() {
        return c;
    }
    let rgb = match c & 0xffffff {
        0x141416 | 0x161618 | 0x18181b => 0xf9f9fb,
        0x0f0f11 => 0xffffff,
        0x222226 | 0x242428 => 0xe9e9ee,
        0x2f2f35 | 0x2d2d33 => 0xdcdde5,
        0x26262c | 0x29292f | 0x2e2e34 | 0x3b3b42 => 0xd4d4de,
        0x4c4c56 | 0x45454e => 0xb0b1bd,
        0xededef | 0xffffff => 0x18181b,
        0xd4d4d8 | 0xc4c4cc => 0x34343c,
        0x111113 => 0xffffff,
        0xa1a1aa | 0x92929d => 0x545460,
        0x898993 | 0x82828c => 0x787881,
        0x5f5f68 => 0xaaaab3,
        0xe5585d => 0xb52135,
        _ => return c,
    };
    c & 0xff000000 | rgb
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn region_requires_matching_desktop() {
        let b = rect(-90, 0, 1920, 1080);
        assert_eq!(
            parse_region(b, "-90 0 1920 1080 1 2 300 200"),
            Some(rect(1, 2, 300, 200))
        );
        for bad in [
            "0 0 1920 1080 1 2 300 200",
            "-90 0 1920 1080 1 2 2147483647 10",
            "-90 0 1920 1080 0 -1 100 100",
        ] {
            assert!(parse_region(b, bad).is_none());
        }
    }
    #[test]
    fn portable_file_roundtrip() {
        let path = std::env::temp_dir().join(format!("skrinsut-pref-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        assert!(local_write(&path, "color", "a=b"));
        assert!(local_write(&path, "color2", "keep"));
        assert_eq!(local_read(&path, "color"), "a=b");
        assert!(!local_write(&path, "color", "bad\nnew=true"));
        assert!(local_write(&path, "color", ""));
        assert!(local_read(&path, "color").is_empty());
        assert_eq!(local_read(&path, "color2"), "keep");
        fs::remove_file(path.join("settings.ini")).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
