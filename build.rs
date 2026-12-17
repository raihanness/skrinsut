//! Embed the multi-resolution Windows icon without requiring a resource editor.
use std::{env, fs, path::PathBuf, process::Command};
fn resource(res: &mut Vec<u8>, kind: u32, id: u32, data: &[u8]) {
    for word in [
        data.len() as u32,
        32,
        kind << 16 | 65535,
        id << 16 | 65535,
        0,
        0,
        0,
        0,
    ] {
        res.extend(word.to_le_bytes())
    }
    res.extend(data);
    while !res.len().is_multiple_of(4) {
        res.push(0)
    }
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets/skrinsut.ico");
    let ico = include_bytes!("assets/skrinsut.ico");
    let mut group = ico[..6].to_vec();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut res = vec![];
    resource(&mut res, 0, 0, &[]);
    // RT_GROUP_ICON entries use a 16-bit resource ID in place of the file offset.
    for id in 1..=count {
        let start = 6 + usize::from(id - 1) * 16;
        let entry = &ico[start..start + 16];
        let len = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
        resource(&mut res, 3, id.into(), &ico[offset..offset + len]);
    }
    resource(&mut res, 14, 1, &group);
    let path = dir.join("icon.res");
    fs::write(&path, res).unwrap();
    let path = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        let obj = dir.join("icon.o");
        let status = Command::new("windres")
            .args(["-J", "res", "-O", "coff", "-i"])
            .arg(path)
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("Install MinGW binutils and add windres to PATH");
        assert!(status.success());
        obj
    } else {
        path
    };
    println!("cargo:rustc-link-arg={}", path.display());
}
