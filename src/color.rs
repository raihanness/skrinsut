use crate::{
    editor::*,
    graphics::{Canvas, Surface},
    wide,
};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, Memory::*},
};

pub const FORMATS: [&str; 5] = ["HEX", "RGB", "RGBA", "HSL", "HSV"];
thread_local! {
 pub static FORMAT:Cell<usize>=const{Cell::new(0)};
 static FAVORITES:RefCell<Vec<u32>>=RefCell::new(favorites());
 static RECENT:RefCell<Vec<u32>>=const{RefCell::new(Vec::new())};
}
pub fn recent() -> Vec<u32> {
    RECENT.with_borrow(Clone::clone)
}
pub fn remember(c: u32) {
    RECENT.with_borrow_mut(|list| {
        list.retain(|v| *v != c);
        list.insert(0, c);
        list.truncate(6);
    })
}
pub fn favorites() -> Vec<u32> {
    crate::tray::setting("FavoriteColors")
        .split_whitespace()
        .filter(|s| s.len() == 6)
        .filter_map(|s| u32::from_str_radix(s, 16).ok())
        .map(|c| 0xff000000 | c)
        .take(12)
        .collect()
}
pub fn toggle(c: u32) -> Result<(), &'static str> {
    let mut list = favorites();
    if list.contains(&c) {
        list.retain(|x| *x != c);
    } else if list.len() >= 12 {
        return Err("Remove a favorite first. You can keep up to 12 colors.");
    } else {
        list.insert(0, c);
    }
    if !crate::tray::store(
        "FavoriteColors",
        &list
            .iter()
            .map(|v| format!("{:06X}", v & 0xffffff))
            .collect::<Vec<_>>()
            .join(" "),
    ) {
        return Err("Could not save favorite colors.");
    }
    FAVORITES.set(list);
    Ok(())
}
pub fn export(colors: &[u32], json: bool) -> String {
    if json {
        format!(
            "[{}]",
            colors
                .iter()
                .map(|c| format!("\"{}\"", value(*c, 0)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        format!(
            ":root {{\n{}}}",
            colors
                .iter()
                .enumerate()
                .map(|(i, c)| format!("  --color-{}: {};\n", i + 1, value(*c, 0)))
                .collect::<String>()
        )
    }
}
fn contrast(a: u32, b: u32) -> f64 {
    let channel = |x: u8| {
        let v = x as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = |c: u32| {
        let [_, r, g, b] = c.to_be_bytes();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    };
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
pub fn value(c: u32, format: usize) -> String {
    let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
    match format {
        0 => format!("#{:06X}", c & 0xffffff),
        1 => format!("rgb({r}, {g}, {b})"),
        2 => format!("rgba({r}, {g}, {b}, 1)"),
        _ => {
            let [r, g, b] = [r, g, b].map(|v| v as f64 / 255.);
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let d = max - min;
            let h = if d == 0. {
                0.
            } else if max == r {
                ((g - b) / d).rem_euclid(6.)
            } else if max == g {
                2. + (b - r) / d
            } else {
                4. + (r - g) / d
            };
            let h = (60. * h).round() as u32 % 360;
            let (name, v) = if format == 3 {
                ("hsl", (max + min) / 2.)
            } else {
                ("hsv", max)
            };
            let s = if d == 0. {
                0.
            } else if format == 3 {
                d / (1. - (2. * v - 1.).abs())
            } else {
                d / max
            };
            format!("{name}({h}, {:.0}%, {:.0}%)", s * 100., v * 100.)
        }
    }
}
pub fn sample(src: &Surface, p: Pt) -> Option<u32> {
    let c = unsafe { GetPixel(src.dc, p.x, p.y) };
    (c != CLR_INVALID).then_some(0xff000000 | ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255))
}
/// Group similar pixels by their high bits. Keep a real sampled color for
/// each group rather than inventing shades between UI elements.
pub fn dominant(src: &Surface, r: Area) -> Vec<u32> {
    let mut bins = vec![(0u32, 0u32); 4096];
    let (nx, ny) = (r.w.min(48), r.h.min(48));
    for i in 0..ny {
        for j in 0..nx {
            let p = pt(
                r.x + (2 * j + 1) * r.w / (2 * nx),
                r.y + (2 * i + 1) * r.h / (2 * ny),
            );
            if let Some(c) = sample(src, p) {
                let key = ((c >> 12) & 0xf00) | ((c >> 8) & 0xf0) | ((c >> 4) & 0xf);
                let bin = &mut bins[key as usize];
                bin.0 += 1;
                if bin.0 == 1 {
                    bin.1 = c
                }
            }
        }
    }
    bins.retain(|b| b.0 > 0);
    bins.sort_unstable_by_key(|b| std::cmp::Reverse(*b));
    let mut colors: Vec<u32> = Vec::new();
    for (_, c) in bins {
        if colors.iter().all(|&a| {
            [0, 8, 16]
                .into_iter()
                .map(|s| (((a >> s) & 255) as i32 - ((c >> s) & 255) as i32).pow(2))
                .sum::<i32>()
                > 32 * 32
        }) {
            colors.push(c);
            if colors.len() == 6 {
                break;
            }
        }
    }
    colors
}
// CF_UNICODETEXT expects an unlocked, movable, NUL-terminated UTF-16 buffer.
fn text_buffer(text: &str) -> Option<HGLOBAL> {
    unsafe {
        let data = wide(text);
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if mem.is_null() {
            return None;
        }
        let buf = GlobalLock(mem);
        if !buf.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), buf.cast(), data.len());
            GlobalUnlock(mem);
            return Some(mem);
        }
        GlobalFree(mem);
        None
    }
}
pub fn copy_text(owner: HWND, text: &str) -> bool {
    let Some(mem) = text_buffer(text) else {
        return false;
    };
    unsafe {
        for _ in 0..8 {
            if OpenClipboard(owner) != 0 {
                let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
                CloseClipboard();
                // Windows owns the allocation after a successful transfer.
                if ok {
                    return true;
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12))
        }
        GlobalFree(mem);
        false
    }
}

pub struct Loupe {
    pub focus: Pt,
    pub monitor: Area,
    pub scale: f32,
    pub full: bool,
    pub contrast: Option<u32>,
}
impl Loupe {
    pub fn draw(&self, src: &Surface, frame: &Surface, bounds: Area) {
        let p = self.focus;
        let Some(c) = sample(src, p) else { return };
        let size = self
            .scale
            .min(self.monitor.w as f32 / 320.)
            .min(self.monitor.h as f32 / 438.);
        let s = |v: i32| (v as f32 * size).round() as i32;
        let cell = s(if self.full { 16 } else { 12 }).max(1);
        let (cols, rows) = if self.full { (15, 7) } else { (11, 7) };
        let (w, h) = (
            if self.full {
                s(264)
            } else {
                cols * cell + s(24)
            },
            rows * cell + s(if self.full { 282 } else { 52 }),
        );
        let side = |v: i32, len: i32, end: i32| {
            if v + s(24) + len <= end {
                v + s(20)
            } else {
                v - s(20) - len
            }
        };
        let card = rect(
            side(p.x, w, self.monitor.right()),
            side(p.y, h, self.monitor.bottom()),
            w,
            h,
        )
        .within(self.monitor.expand(-s(8)));
        let mid = card.center().x;
        let grid = rect(
            mid - cols * cell / 2,
            card.y + s(12),
            cols * cell,
            rows * cell,
        );
        let panel = 0xff161618;
        let raised = 0xff242428;
        let border = 0xff2e2e34;
        let active_border = 0xff45454e;
        let divider = 0xff29292f;
        let ink = 0xffededef;
        let secondary = 0xffa1a1aa;
        let muted = 0xff92929d;
        let stroke_w = (1. * size).max(1.);
        {
            let Some(g) = Canvas::ui(frame) else { return };
            g.round(
                rect(card.x, card.y + s(3), card.w, card.h).expand(s(2)),
                s(14),
                0x28000000,
            );
            g.round(card, s(12), panel);
            g.stroke_round(card, s(12), border, stroke_w);
            g.fill(grid, 0xff222226);
        }
        let (x, y) = (p.x - cols / 2, p.y - rows / 2);
        let (left, top) = (x.max(0), y.max(0));
        let (nx, ny) = (
            (x + cols).min(bounds.w) - left,
            (y + rows).min(bounds.h) - top,
        );
        unsafe {
            SetStretchBltMode(frame.dc, COLORONCOLOR);
            StretchBlt(
                frame.dc,
                grid.x + (left - x) * cell,
                grid.y + (top - y) * cell,
                nx * cell,
                ny * cell,
                src.dc,
                left,
                top,
                nx,
                ny,
                SRCCOPY,
            );
        }
        let Some(g) = Canvas::ui(frame) else { return };
        for i in 1..cols {
            g.fill(rect(grid.x + i * cell, grid.y, 1, grid.h), 0x2a000000)
        }
        for j in 1..rows {
            g.fill(rect(grid.x, grid.y + j * cell, grid.w, 1), 0x2a000000)
        }
        g.outline(grid, border, 1.);
        let mark = rect(
            grid.x + cols / 2 * cell,
            grid.y + rows / 2 * cell,
            cell,
            cell,
        );
        g.outline(mark.expand(1), 0xcc000000, 1.);
        g.outline(mark, ink, 1.5 * size);
        let y = grid.bottom() + s(10);
        if !self.full {
            let sw = rect(card.x + s(16), y + s(4), s(16), s(16));
            g.raw(|| g.round(sw, s(4), c));
            g.stroke_round(sw, s(4), border, stroke_w);
            g.ui_text(
                rect(
                    sw.right() + s(10),
                    y,
                    card.right() - sw.right() - s(24),
                    s(24),
                ),
                &value(c, 0),
                s(13),
                ink,
                false,
                0,
            );
            return;
        }
        let active = FORMAT.get();
        for (i, name) in FORMATS.iter().enumerate() {
            let row = rect(card.x + s(10), y + s(28 * i as i32), card.w - s(20), s(26));
            if active == i {
                g.round(row, s(6), raised);
                g.stroke_round(row, s(6), active_border, stroke_w);
            }
            g.ui_text(
                rect(row.x + s(10), row.y, s(40), row.h),
                name,
                s(12),
                if active == i { ink } else { muted },
                active == i,
                0,
            );
            if i == 0 {
                let sw = rect(row.x + s(56), row.y + s(5), s(22), s(16));
                g.raw(|| g.round(sw, s(4), c));
                g.stroke_round(sw, s(4), border, stroke_w);
            }
            g.ui_text(
                rect(row.x + s(54), row.y, row.w - s(64), row.h),
                &value(c, i),
                s(if i == 0 { 14 } else { 13 }),
                if active == i { ink } else { secondary },
                active == i,
                2,
            );
        }
        let foot = y + s(146);
        g.fill(rect(card.x + s(12), foot, card.w - s(24), 1), divider);
        let draw_hint = |x: i32, hy: i32, key: &str, label: &str| {
            let kw = s(key.len() as i32 * 7 + 16);
            g.keycap(rect(x, hy, kw, s(18)), key, s(11), size);
            g.ui_text(
                rect(x + kw + s(6), hy, s(56), s(18)),
                label,
                s(12),
                secondary,
                false,
                0,
            );
        };
        draw_hint(card.x + s(14), foot + s(10), "Tab", "Format");
        draw_hint(card.x + s(146), foot + s(10), "Click", "Copy");
        draw_hint(card.x + s(14), foot + s(34), "Arrows", "Nudge");
        draw_hint(card.x + s(146), foot + s(34), "Esc", "Back");
        draw_hint(card.x + s(14), foot + s(58), "C", "Contrast");
        draw_hint(
            card.x + s(146),
            foot + s(58),
            "F",
            if FAVORITES.with_borrow(|list| list.contains(&c)) {
                "Unstar"
            } else {
                "Favorite"
            },
        );
        let text = if let Some(base) = self.contrast {
            let ratio = contrast(c, base);
            format!(
                "{}   {ratio:.2}:1   {}",
                value(base, 0),
                if ratio >= 7. {
                    "AAA"
                } else if ratio >= 4.5 {
                    "AA"
                } else {
                    "Below AA"
                }
            )
        } else {
            "C sets a reference for normal text".into()
        };
        g.ui_text(
            rect(card.x + s(8), foot + s(80), card.w - s(16), s(24)),
            &text,
            s(12),
            ink,
            false,
            1,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_payload_is_unicode_and_terminated() {
        for i in 0..FORMATS.len() {
            let s = value(0xff334eae, i);
            let expected = wide(&s);
            let mem = text_buffer(&s).unwrap();
            unsafe {
                let data = GlobalLock(mem).cast::<u16>();
                assert!(!data.is_null());
                assert_eq!(std::slice::from_raw_parts(data, expected.len()), expected);
                GlobalUnlock(mem);
                GlobalFree(mem);
            }
        }
    }
    #[test]
    fn ratios_and_exports() {
        assert!((contrast(0xff000000, 0xffffffff) - 21.).abs() < 0.0001);
        assert_eq!(contrast(0xff123456, 0xff123456), 1.);
        assert!(contrast(0xff777777, 0xffffffff) < 4.5);
        assert!(contrast(0xff767676, 0xffffffff) >= 4.5);
        assert_eq!(
            export(&[0xff123456, 0xffaabbcc], true),
            r##"["#123456", "#AABBCC"]"##
        );
        assert_eq!(
            export(&[0xff123456], false),
            ":root {\n  --color-1: #123456;\n}"
        );
    }
    #[test]
    fn color_codes() {
        assert_eq!(value(0xff00f1ab, 0), "#00F1AB");
        assert_eq!(value(0xff102030, 1), "rgb(16, 32, 48)");
        assert_eq!(value(0xff00ffff, 2), "rgba(0, 255, 255, 1)");
        assert_eq!(value(0xff00ffff, 3), "hsl(180, 100%, 50%)");
        assert_eq!(value(0xffff0080, 4), "hsv(330, 100%, 100%)");
        assert_eq!(value(0xffffffff, 3), "hsl(0, 0%, 100%)");
        assert_eq!(value(0xff000000, 4), "hsv(0, 0%, 0%)");
    }
    #[test]
    fn history_is_bounded_and_unique() {
        for c in 0..10 {
            remember(c)
        }
        remember(6);
        assert_eq!(recent(), vec![6, 9, 8, 7, 5, 4]);
    }
}
