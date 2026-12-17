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
}
impl Loupe {
    pub fn draw(&self, src: &Surface, frame: &Surface, bounds: Area) {
        let p = self.focus;
        let Some(c) = sample(src, p) else { return };
        let size = self
            .scale
            .min(self.monitor.w as f32 / 320.)
            .min(self.monitor.h as f32 / 370.);
        let s = |v: i32| (v as f32 * size).round() as i32;
        let cell = s(if self.full { 15 } else { 11 }).max(1);
        let (cols, rows) = if self.full { (15, 7) } else { (11, 7) };
        let (w, h) = (
            if self.full {
                s(254)
            } else {
                cols * cell + s(20)
            },
            rows * cell + s(if self.full { 217 } else { 46 }),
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
        .within(self.monitor.expand(-s(4)));
        let mid = card.center().x;
        let grid = rect(
            mid - cols * cell / 2,
            card.y + s(11),
            cols * cell,
            rows * cell,
        );
        let dark = 0xff191e28;
        let white = 0xfff4f7ff;
        let mint = 0xff63efc4;
        {
            let Some(g) = Canvas::new(frame) else { return };
            g.round(card.expand(s(3)), s(15), 0x48000815);
            g.round(card.expand(1), s(13), 0xff515968);
            g.round(card, s(12), dark);
            g.fill(grid, 0xff394051);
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
        let Some(g) = Canvas::new(frame) else { return };
        for i in 1..cols {
            g.fill(rect(grid.x + i * cell, grid.y, 1, grid.h), 0x35000000)
        }
        for j in 1..rows {
            g.fill(rect(grid.x, grid.y + j * cell, grid.w, 1), 0x35000000)
        }
        let mark = rect(
            grid.x + cols / 2 * cell,
            grid.y + rows / 2 * cell,
            cell,
            cell,
        );
        g.outline(mark, 0xff101521, 4.);
        g.outline(mark, white, 2.);
        let y = grid.bottom() + s(7);
        if !self.full {
            g.dot(pt(mid - s(43), y + s(12)), s(8), c);
            g.text(
                rect(mid - s(34), y, s(81), s(24)),
                &value(c, 0),
                s(15),
                white,
                true,
            );
            return;
        }
        let active = FORMAT.get();
        for (i, name) in FORMATS.iter().enumerate() {
            let row = rect(card.x + s(10), y + s(28 * i as i32), card.w - s(20), s(27));
            let col = if active == i { mint } else { white };
            if active == i {
                g.round(row, s(6), 0xff22483f)
            }
            g.text(
                rect(row.x, row.y, s(55), row.h),
                name,
                s(12),
                if active == i { mint } else { 0xffb2bdd0 },
                true,
            );
            if i == 0 {
                g.round(rect(row.x + s(64), row.y + s(4), s(34), s(19)), s(4), c)
            }
            g.text(
                rect(row.x + s(53), row.y, row.w - s(53), row.h),
                &value(c, i),
                s(if i == 0 { 16 } else { 13 }),
                col,
                true,
            )
        }
        g.fill(
            rect(card.x + s(14), y + s(145), card.w - s(28), 1),
            0xff394052,
        );
        g.text(
            rect(card.x, y + s(150), w, s(21)),
            "Tab   Format      Click   Copy",
            s(13),
            white,
            true,
        );
        g.text(
            rect(card.x, y + s(172), w, s(20)),
            "Arrows   Nudge      Esc   Back",
            s(12),
            0xffb2bdd0,
            true,
        )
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
