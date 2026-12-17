//! GDI surfaces own their DC and bitmap. Drop the Graphics object before using
//! its DC for another operation, including presentation and PNG conversion.
use crate::{editor::*, wide};
use std::ptr::{null, null_mut};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::HWND,
        Graphics::{Gdi::*, GdiPlus as gp},
        System::DataExchange::*,
    },
};

pub struct Surface {
    pub dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}
impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return None;
            }
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let result = Self::from_bitmap(screen, bitmap);
            ReleaseDC(null_mut(), screen);
            result
        }
    }
    /// Takes ownership of the bitmap, including on failure.
    pub(crate) unsafe fn from_bitmap(screen: HDC, bitmap: HBITMAP) -> Option<Self> {
        let dc = CreateCompatibleDC(screen);
        let old = SelectObject(dc, bitmap);
        if old.is_null() {
            DeleteDC(dc);
            DeleteObject(bitmap);
            return None;
        }
        Some(Self { dc, bitmap, old })
    }
    pub fn desktop(bounds: Area) -> Option<Self> {
        unsafe {
            let s = Self::new(bounds.w, bounds.h)?;
            let dc = GetDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let ok = BitBlt(
                s.dc,
                0,
                0,
                bounds.w,
                bounds.h,
                dc,
                bounds.x,
                bounds.y,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(null_mut(), dc);
            (ok != 0).then_some(s)
        }
    }
    pub fn copy(&self, src: &Self, r: Area, dest: Pt) -> bool {
        unsafe { BitBlt(self.dc, dest.x, dest.y, r.w, r.h, src.dc, r.x, r.y, SRCCOPY) != 0 }
    }
    pub fn export(&self, e: &Editor) -> Option<Self> {
        let c = e.crop?;
        let img = Self::new(c.w, c.h)?;
        if !img.copy(self, c, pt(0, 0)) {
            return None;
        }
        img.compose(e, pt(c.x, c.y), false).then_some(img)
    }
    pub fn compose(&self, e: &Editor, origin: Pt, preview: bool) -> bool {
        let Some(g) = Canvas::new(self) else {
            return false;
        };
        unsafe {
            gp::GdipTranslateWorldTransform(
                g.0,
                -(origin.x as f32),
                -(origin.y as f32),
                gp::MatrixOrderPrepend,
            );
        }
        g.marks(e, preview);
        drop(g);
        crate::effects::apply(self, e, origin)
    }
    fn encode_png(&self, save: impl FnOnce(*mut gp::GpImage, &GUID) -> i32) -> bool {
        unsafe {
            let mut image = null_mut();
            SelectObject(self.dc, self.old);
            let status = gp::GdipCreateBitmapFromHBITMAP(self.bitmap, null_mut(), &mut image);
            SelectObject(self.dc, self.bitmap);
            if status != 0 {
                return false;
            }
            let encoder = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
            let result = save(image.cast(), &encoder);
            gp::GdipDisposeImage(image.cast());
            result == 0
        }
    }
    pub fn png(&self, path: &[u16]) -> bool {
        self.encode_png(|image, encoder| unsafe {
            gp::GdipSaveImageToFile(image, path.as_ptr(), encoder, null())
        })
    }
    pub fn png_bytes(&self) -> Option<Vec<u8>> {
        use windows_sys::Win32::UI::Shell::*;
        unsafe {
            let mut stream = SHCreateMemStream(null(), 0);
            if stream.is_null() {
                return None;
            }
            let mut size = 0u64;
            let mut result = None;
            if self.encode_png(|image, encoder| {
                gp::GdipSaveImageToStream(image, stream, encoder, null())
            }) && IStream_Size(stream, &mut size) == 0
                && size > 0
                && size <= 20 * 1024 * 1024
                && IStream_Reset(stream) == 0
            {
                let mut bytes = vec![0; size as usize];
                if IStream_Read(stream, bytes.as_mut_ptr().cast(), size as u32) == 0 {
                    result = Some(bytes)
                }
            }
            IUnknown_AtomicRelease(&mut stream);
            result
        }
    }
    pub fn clipboard(mut self, owner: HWND) -> bool {
        unsafe {
            for _ in 0..8 {
                if OpenClipboard(owner) != 0 {
                    SelectObject(self.dc, self.old);
                    // CF_BITMAP transfers ownership to the OS on success.
                    let ok = EmptyClipboard() != 0 && !SetClipboardData(2, self.bitmap).is_null();
                    if ok {
                        self.bitmap = null_mut()
                    }
                    CloseClipboard();
                    return ok;
                }
                std::thread::sleep(std::time::Duration::from_millis(12))
            }
            false
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

struct TextOpt<'a> {
    families: &'a [&'a str],
    size: i32,
    color: u32,
    bold: bool,
    align_h: i32,
    vcenter: bool,
}

pub struct Canvas(*mut gp::GpGraphics);
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteGraphics(self.0);
        }
    }
}
impl Canvas {
    pub fn new(s: &Surface) -> Option<Self> {
        unsafe {
            let mut g = null_mut();
            if gp::GdipCreateFromHDC(s.dc, &mut g) != 0 {
                return None;
            }
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
            gp::GdipSetTextRenderingHint(g, gp::TextRenderingHintAntiAliasGridFit);
            Some(Self(g))
        }
    }
    fn brush(&self, c: u32, draw: impl FnOnce(*mut gp::GpBrush)) {
        unsafe {
            let mut b = null_mut();
            if gp::GdipCreateSolidFill(c, &mut b) == 0 {
                draw(b.cast());
                gp::GdipDeleteBrush(b.cast());
            }
        }
    }
    fn pen(&self, c: u32, width: f32, draw: impl FnOnce(*mut gp::GpPen)) {
        unsafe {
            let mut pen = null_mut();
            if gp::GdipCreatePen1(c, width, gp::UnitPixel, &mut pen) == 0 {
                gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
                gp::GdipSetPenStartCap(pen, gp::LineCapRound);
                gp::GdipSetPenEndCap(pen, gp::LineCapRound);
                draw(pen);
                gp::GdipDeletePen(pen);
            }
        }
    }
    pub fn fill(&self, r: Area, c: u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        self.brush(c, |b| unsafe {
            // Integer grid cells and screen fills need exact pixel edges.
            gp::GdipSetSmoothingMode(self.0, gp::SmoothingModeNone);
            gp::GdipFillRectangleI(self.0, b, r.x, r.y, r.w, r.h);
            gp::GdipSetSmoothingMode(self.0, gp::SmoothingModeAntiAlias);
        })
    }
    pub fn round(&self, r: Area, radius: i32, c: u32) {
        self.with_round_path(r, radius, |path| {
            self.brush(c, |b| unsafe {
                gp::GdipFillPath(self.0, b, path);
            });
        });
    }
    pub fn stroke_round(&self, r: Area, radius: i32, c: u32, width: f32) {
        self.with_round_path(r, radius, |path| {
            self.pen(c, width, |pen| unsafe {
                gp::GdipDrawPath(self.0, pen, path);
            });
        });
    }
    fn with_round_path(&self, r: Area, radius: i32, draw: impl FnOnce(*mut gp::GpPath)) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        unsafe {
            let d = (radius * 2).min(r.w).min(r.h).max(1) as f32;
            let (x, y, u, v) = (
                r.x as f32,
                r.y as f32,
                r.right() as f32 - d,
                r.bottom() as f32 - d,
            );
            let mut path = null_mut();
            if gp::GdipCreatePath(gp::FillModeWinding, &mut path) != 0 {
                return;
            }
            for (a, b, t) in [(x, y, 180.), (u, y, 270.), (u, v, 0.), (x, v, 90.)] {
                gp::GdipAddPathArc(path, a, b, d, d, t, 90.);
            }
            gp::GdipClosePathFigure(path);
            draw(path);
            gp::GdipDeletePath(path);
        }
    }
    pub fn keycap(&self, r: Area, label: &str, font_size: i32, scale: f32) {
        let rad = (4. * scale).round().max(3.) as i32;
        self.round(r, rad, 0xff222226);
        self.stroke_round(r, rad, 0xff3b3b42, (1. * scale).max(1.));
        self.mono(r, label, font_size, 0xffd4d4d8, false, 1);
    }
    pub fn app_icon(&self, r: Area) {
        unsafe {
            let mut bitmap = null_mut();
            if gp::GdipCreateBitmapFromHICON(crate::tray::icon(), &mut bitmap) == 0 {
                gp::GdipDrawImageRectI(self.0, bitmap.cast(), r.x, r.y, r.w, r.h);
                gp::GdipDisposeImage(bitmap.cast());
            }
        }
    }
    pub fn dot(&self, p: Pt, r: i32, c: u32) {
        self.brush(c, |b| unsafe {
            gp::GdipFillEllipseI(self.0, b, p.x - r, p.y - r, r * 2, r * 2);
        })
    }
    pub fn outline(&self, r: Area, c: u32, w: f32) {
        self.pen(c, w, |pen| unsafe {
            gp::GdipDrawRectangleI(self.0, pen, r.x, r.y, r.w, r.h);
        })
    }
    pub fn line(&self, path: &[Pt], color: u32, width: f32) {
        if path.len() == 1 {
            self.dot(path[0], (width / 2.).ceil() as i32, color);
            return;
        }
        let points: Vec<_> = path.iter().map(|p| gp::Point { X: p.x, Y: p.y }).collect();
        self.pen(color, width, |pen| unsafe {
            gp::GdipDrawLinesI(self.0, pen, points.as_ptr(), points.len() as i32);
        })
    }
    fn arrow(&self, a: Pt, b: Pt, color: u32, width: f32) {
        let (dx, dy) = ((b.x - a.x) as f32, (b.y - a.y) as f32);
        let len = dx.hypot(dy);
        if len < 1. {
            return;
        }
        let size = (width * 4.5 + 5.).min(len * 0.75);
        let base = |f: f32, s: f32| gp::PointF {
            X: b.x as f32 - size * (dx * f + dy * s) / len,
            Y: b.y as f32 - size * (dy * f - dx * s) / len,
        };
        let q = base(0.74, 0.);
        self.pen(color, width, |pen| unsafe {
            gp::GdipDrawLine(self.0, pen, a.x as f32, a.y as f32, q.X, q.Y);
        });
        let tri = [
            base(0., 0.),
            base(1., 0.45),
            base(0.68, 0.),
            base(1., -0.45),
        ];
        self.brush(color, |br| unsafe {
            gp::GdipFillPolygon(self.0, br, tri.as_ptr(), 4, gp::FillModeWinding);
        })
    }
    fn draw_text(&self, r: Area, msg: &str, opt: TextOpt<'_>) {
        unsafe {
            let mut family = null_mut();
            for name in opt.families {
                if gp::GdipCreateFontFamilyFromName(wide(name).as_ptr(), null_mut(), &mut family)
                    == 0
                {
                    break;
                }
            }
            if family.is_null() {
                return;
            }
            let mut font = null_mut();
            let mut format = null_mut();
            let style = if opt.bold {
                gp::FontStyleBold
            } else {
                gp::FontStyleRegular
            };
            if gp::GdipCreateFont(family, opt.size as f32, style, gp::UnitPixel, &mut font) == 0 {
                gp::GdipCreateStringFormat(gp::StringFormatFlagsNoWrap, 0, &mut format);
                let align = match opt.align_h {
                    1 => gp::StringAlignmentCenter,
                    2 => gp::StringAlignmentFar,
                    _ => gp::StringAlignmentNear,
                };
                gp::GdipSetStringFormatAlign(format, align);
                if opt.vcenter {
                    gp::GdipSetStringFormatLineAlign(format, gp::StringAlignmentCenter);
                }
                let bounds = gp::RectF {
                    X: r.x as f32,
                    Y: r.y as f32,
                    Width: r.w as f32,
                    Height: r.h as f32,
                };
                self.brush(opt.color, |b| {
                    gp::GdipDrawString(self.0, wide(msg).as_ptr(), -1, font, &bounds, format, b);
                });
                gp::GdipDeleteStringFormat(format);
                gp::GdipDeleteFont(font);
            }
            gp::GdipDeleteFontFamily(family);
        }
    }
    pub fn text(&self, r: Area, msg: &str, size: i32, color: u32, center: bool) {
        self.draw_text(
            r,
            msg,
            TextOpt {
                families: &["Segoe UI"],
                size,
                color,
                bold: true,
                align_h: if center { 1 } else { 0 },
                vcenter: center,
            },
        );
    }
    pub fn ui_text(&self, r: Area, msg: &str, size: i32, color: u32, semibold: bool, align_h: i32) {
        self.draw_text(
            r,
            msg,
            TextOpt {
                families: if semibold {
                    &["Segoe UI Semibold", "Segoe UI"]
                } else {
                    &["Segoe UI"]
                },
                size,
                color,
                bold: false,
                align_h,
                vcenter: true,
            },
        );
    }
    pub fn mono(&self, r: Area, msg: &str, size: i32, color: u32, bold: bool, align_h: i32) {
        self.draw_text(
            r,
            msg,
            TextOpt {
                families: &["Cascadia Mono", "Consolas", "Segoe UI"],
                size,
                color,
                bold,
                align_h,
                vcenter: true,
            },
        );
    }
    pub fn marks(&self, e: &Editor, preview: bool) {
        let Some(c) = e.crop else { return };
        unsafe {
            gp::GdipSetClipRectI(self.0, c.x, c.y, c.w, c.h, gp::CombineModeIntersect);
        }
        for m in e.marks.iter().chain(&e.draft) {
            let (a, b) = (m.path[0], *m.path.last().unwrap());
            let w = m.width as f32;
            match m.tool {
                Tool::Move | Tool::Blur | Tool::Pixelate | Tool::Redact => (),
                Tool::Line | Tool::Pen => self.line(&m.path, m.color, w),
                Tool::Arrow => self.arrow(a, b, m.color, w),
                Tool::Box => self.outline(Area::between(a, b), m.color, w),
                Tool::Highlight => {
                    self.line(&m.path, (m.color & 0xffffff) | 0x78000000, 10. + w * 3.)
                }
                Tool::Text => {
                    let mut label = m.text.clone();
                    if preview && e.draft.as_ref().is_some_and(|d| std::ptr::eq(d, m)) {
                        label.push('|')
                    }
                    self.text(
                        rect(a.x, a.y, e.bounds.w, e.bounds.h),
                        &label,
                        14 + m.width * 4,
                        m.color,
                        false,
                    )
                }
            }
        }
        unsafe {
            gp::GdipResetClip(self.0);
        }
    }
}
