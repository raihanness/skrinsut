//! Filters operate only on the selected pixels, in native 32-bit BGRX order.
use crate::{editor::*, graphics::Surface};
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Default, Clone, Copy)]
struct Sum([u32; 3]);
impl Sum {
    fn add(&mut self, c: u32) {
        for (i, v) in self.0.iter_mut().enumerate() {
            *v += (c >> (8 * i)) & 255
        }
    }
    fn remove(&mut self, c: u32) {
        for (i, v) in self.0.iter_mut().enumerate() {
            *v -= (c >> (8 * i)) & 255
        }
    }
    fn average(self, n: u32) -> u32 {
        let [b, g, r] = self.0.map(|x| (x + n / 2) / n);
        b | (g << 8) | (r << 16)
    }
}

// Slide a window along each row, then repeat down columns. Work per pixel
// stays constant as the blur radius grows.
fn blur_line(pixels: &mut [u32], stride: usize, tmp: &mut [u32], radius: usize) {
    let n = tmp.len();
    let mut sum = Sum::default();
    let (mut lo, mut hi) = (0, 0);
    for (i, slot) in tmp.iter_mut().enumerate() {
        while hi < (i + radius + 1).min(n) {
            sum.add(pixels[hi * stride]);
            hi += 1
        }
        while lo + radius < i {
            sum.remove(pixels[lo * stride]);
            lo += 1
        }
        *slot = sum.average((hi - lo) as u32);
    }
    for (i, &v) in tmp.iter().enumerate() {
        pixels[i * stride] = v
    }
}
fn blur(pixels: &mut [u32], w: usize, h: usize, radius: usize) {
    let mut tmp = vec![0; w.max(h)];
    for _ in 0..2 {
        for row in pixels.chunks_exact_mut(w) {
            blur_line(row, 1, &mut tmp[..w], radius)
        }
        for x in 0..w {
            blur_line(&mut pixels[x..], w, &mut tmp[..h], radius)
        }
    }
}
fn pixelate(pixels: &mut [u32], w: usize, h: usize, size: usize) {
    for y in (0..h).step_by(size) {
        let end = (y + size).min(h);
        for x in (0..w).step_by(size) {
            let right = (x + size).min(w);
            let mut sum = Sum::default();
            for j in y..end {
                for &v in &pixels[j * w + x..j * w + right] {
                    sum.add(v)
                }
            }
            let color = sum.average(((end - y) * (right - x)) as u32);
            for j in y..end {
                pixels[j * w + x..j * w + right].fill(color)
            }
        }
    }
}
fn filter(frame: &Surface, r: Area, tool: Tool, width: i32) -> bool {
    let (w, h) = (r.w as usize, r.h as usize);
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: r.w,
                biHeight: -r.h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(frame.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return false;
        }
        let Some(tmp) = Surface::from_bitmap(frame.dc, bitmap) else {
            return false;
        };
        if !tmp.copy(frame, r, pt(0, 0)) || GdiFlush() == 0 {
            return false;
        }
        // The DIB is owned by tmp, with exactly w*h packed pixels. No GDI
        // operations touch it between the flush and the final copy back.
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), w * h);
        if tool == Tool::Blur {
            blur(pixels, w, h, 3 + 2 * width as usize)
        } else {
            pixelate(pixels, w, h, 4 + 3 * width as usize)
        }
        frame.copy(&tmp, rect(0, 0, r.w, r.h), pt(r.x, r.y))
    }
}

pub fn apply(frame: &Surface, e: &Editor, origin: Pt) -> bool {
    let Some(c) = e.crop else { return true };
    let regions = || {
        e.marks.iter().chain(&e.draft).filter_map(|m| {
            if !matches!(m.tool, Tool::Redact | Tool::Blur | Tool::Pixelate) {
                return None;
            }
            let a = Area::between(m.path[0], *m.path.last()?);
            let (x, y) = (a.x.max(c.x), a.y.max(c.y));
            let (w, h) = (a.right().min(c.right()) - x, a.bottom().min(c.bottom()) - y);
            (w > 0 && h > 0).then_some((m, rect(x - origin.x, y - origin.y, w, h)))
        })
    };
    // Mask before filtering so overlapping filters cannot spread hidden pixels.
    // Repeat after filtering for an exact, fully opaque rectangle.
    let redact = || {
        regions()
            .filter(|(m, _)| m.tool == Tool::Redact)
            .all(|(_, r)| unsafe { PatBlt(frame.dc, r.x, r.y, r.w, r.h, BLACKNESS) != 0 })
    };
    if !redact() {
        return false;
    }
    let mut filtered = false;
    for (m, r) in regions() {
        if m.tool != Tool::Redact {
            if !filter(frame, r, m.tool, m.width) {
                return false;
            }
            filtered = true;
        }
    }
    !filtered || redact()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixel_blocks_include_partial_edges() {
        let mut p = [0, 0xffffff, 0xff0000, 0xffffff, 0, 0x00ff00];
        pixelate(&mut p, 3, 2, 2);
        assert_eq!(
            p,
            [0x808080, 0x808080, 0x808000, 0x808080, 0x808080, 0x808000]
        );
    }
    #[test]
    fn blur_respects_uniform_color_and_blends_neighbors() {
        let mut p = [0x123456; 15];
        blur(&mut p, 5, 3, 20);
        assert_eq!(p, [0x123456; 15]);
        let mut p = [0, 0, 0xffffff, 0, 0];
        blur(&mut p, 5, 1, 1);
        assert!(0 < p[1] && p[1] < p[2] && p[2] < 0xffffff);
    }
}
