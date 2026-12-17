//! Build a small multi-resolution Windows icon matching the selection prompt.
use std::{env, fs, path::PathBuf, process::Command};
fn pixels(n: u32) -> Vec<u8> {
    let mut image = Vec::new();
    // BITMAPINFOHEADER with stacked XOR and AND masks.
    for field in [40, n, 2 * n, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
        image.extend(field.to_le_bytes())
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let (mut coverage, mut mint) = (0, 0);
            for j in 0..4 {
                for i in 0..4 {
                    let f = |p: u32, k: u32| {
                        ((p as f32 + (k as f32 + 0.5) / 4.) * 32. / n as f32 - 16.).abs()
                    };
                    let (u, v) = (f(x, i), f(y, j));
                    if (u - 8.).max(0.).hypot((v - 8.).max(0.)) <= 7.7 {
                        coverage += 1;
                        if u.hypot(v) < 3.5
                            || (u >= 3.5 && v >= 3.5 && (8.0..11.5).contains(&u.max(v)))
                        {
                            mint += 1;
                        }
                    }
                }
            }
            let mix =
                |dark: i32, light: i32| (dark + (light - dark) * mint / coverage.max(1)) as u8;
            image.extend([
                mix(40, 196),
                mix(30, 239),
                mix(25, 99),
                (coverage * 255 / 16) as u8,
            ]);
        }
    }
    image.resize(image.len() + (4 * n * n.div_ceil(32)) as usize, 0);
    image
}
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
    let mut group = vec![0, 0, 1, 0, 4, 0];
    let mut res = vec![];
    resource(&mut res, 0, 0, &[]);
    for n in [16u8, 32, 48, 64] {
        let img = pixels(n.into());
        group.extend([n, n, 0, 0, 1, 0, 32, 0]);
        group.extend((img.len() as u32).to_le_bytes());
        group.extend([n, 0]);
        resource(&mut res, 3, n.into(), &img);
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
