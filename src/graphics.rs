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
        g.marks(e, origin, preview);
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
    #[cfg(test)]
    pub fn png(&self, path: &[u16]) -> bool {
        self.encode_png(|image, encoder| unsafe {
            gp::GdipSaveImageToFile(image, path.as_ptr(), encoder, null())
        })
    }
    pub fn png_bytes(&self) -> Option<Vec<u8>> {
        self.encode(None, 20 * 1024 * 1024)
    }
    pub fn size(&self) -> (i32, i32) {
        let mut bitmap = BITMAP::default();
        unsafe {
            GetObjectW(
                self.bitmap,
                std::mem::size_of::<BITMAP>() as i32,
                (&mut bitmap as *mut BITMAP).cast(),
            );
        }
        (bitmap.bmWidth, bitmap.bmHeight)
    }
    pub fn webp(&self) -> Option<Vec<u8>> {
        let (w, h) = self.size();
        if !(1..=16383).contains(&w) || !(1..=16383).contains(&h) {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        unsafe {
            SelectObject(self.dc, self.old);
            let rows = GetDIBits(
                self.dc,
                self.bitmap,
                0,
                h as u32,
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            SelectObject(self.dc, self.bitmap);
            if rows != h {
                return None;
            }
        }
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        let mut encoded = Vec::new();
        image_webp::WebPEncoder::new(&mut encoded)
            .encode(&pixels, w as u32, h as u32, image_webp::ColorType::Rgba8)
            .ok()?;
        Some(encoded)
    }
    pub fn encode(&self, jpeg: Option<u32>, max: u64) -> Option<Vec<u8>> {
        use windows_sys::Win32::UI::Shell::*;
        unsafe {
            let mut stream = SHCreateMemStream(null(), 0);
            if stream.is_null() {
                return None;
            }
            let mut size = 0u64;
            let mut result = None;
            if self.encode_png(|image, encoder| {
                if let Some(mut quality) = jpeg {
                    let params = gp::EncoderParameters {
                        Count: 1,
                        Parameter: [gp::EncoderParameter {
                            Guid: gp::EncoderQuality,
                            NumberOfValues: 1,
                            Type: gp::EncoderParameterValueTypeLong as u32,
                            Value: (&mut quality as *mut u32).cast(),
                        }],
                    };
                    let jpg = GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
                    gp::GdipSaveImageToStream(image, stream, &jpg, &params)
                } else {
                    gp::GdipSaveImageToStream(image, stream, encoder, null())
                }
            }) && IStream_Size(stream, &mut size) == 0
                && size > 0
                && size <= max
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

// Register both static Geist faces privately for this process. Windows can
// then grid-fit the real bold face instead of synthesizing heavier strokes.
pub struct Fonts([windows_sys::Win32::Foundation::HANDLE; 2]);
impl Fonts {
    pub fn load() -> Self {
        let faces: [&[u8]; 2] = [
            include_bytes!("../assets/Geist-Regular.ttf"),
            include_bytes!("../assets/Geist-Bold.ttf"),
        ];
        Self(faces.map(|face| unsafe {
            let mut count = 0;
            let handle = AddFontMemResourceEx(
                face.as_ptr().cast(),
                face.len() as u32,
                null(),
                &raw mut count,
            );
            debug_assert!(!handle.is_null());
            handle
        }))
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for handle in self.0 {
            if !handle.is_null() {
                unsafe {
                    RemoveFontMemResourceEx(handle);
                }
            }
        }
    }
}

pub fn geist(size: i32, bold: bool, quality: FONT_QUALITY) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            quality as u32,
            0,
            wide("Geist").as_ptr(),
        )
    }
}

struct TextOpt {
    size: i32,
    color: u32,
    bold: bool,
    flags: DRAW_TEXT_FORMAT,
    crop: Option<Area>,
}

pub struct Canvas(*mut gp::GpGraphics, std::cell::Cell<bool>);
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
            Some(Self(g, std::cell::Cell::new(false)))
        }
    }
    pub fn ui(s: &Surface) -> Option<Self> {
        let g = Self::new(s)?;
        g.1.set(true);
        Some(g)
    }
    fn color(&self, c: u32) -> u32 {
        if self.1.get() {
            crate::prefs::ui_color(c)
        } else {
            c
        }
    }
    pub fn raw(&self, draw: impl FnOnce()) {
        let ui = self.1.replace(false);
        draw();
        self.1.set(ui)
    }
    fn brush(&self, c: u32, draw: impl FnOnce(*mut gp::GpBrush)) {
        unsafe {
            let mut b = null_mut();
            if gp::GdipCreateSolidFill(self.color(c), &mut b) == 0 {
                draw(b.cast());
                gp::GdipDeleteBrush(b.cast());
            }
        }
    }
    fn pen(&self, c: u32, width: f32, draw: impl FnOnce(*mut gp::GpPen)) {
        unsafe {
            let mut pen = null_mut();
            if gp::GdipCreatePen1(self.color(c), width, gp::UnitPixel, &mut pen) == 0 {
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
        self.ui_text(r, label, font_size, 0xffd4d4d8, false, 1);
    }
    pub fn app_icon(&self, r: Area) {
        unsafe {
            let mut bitmap = null_mut();
            if gp::GdipCreateBitmapFromHICON(crate::tray::icon_at(r.w), &mut bitmap) == 0 {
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
    pub fn ellipse(&self, r: Area, color: u32, width: f32) {
        self.pen(color, width, |pen| unsafe {
            gp::GdipDrawEllipseI(self.0, pen, r.x, r.y, r.w, r.h);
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
    fn draw_text(&self, r: Area, msg: &str, opt: TextOpt) {
        // Use Windows screen smoothing for UI. Render annotations with
        // grayscale edges so an exported PNG has no display-specific fringes.
        let quality = if opt.crop.is_some() {
            ANTIALIASED_QUALITY
        } else {
            DEFAULT_QUALITY
        };
        let font = geist(opt.size, opt.bold, quality);
        if font.is_null() {
            return;
        }
        unsafe {
            let mut dc = null_mut();
            if gp::GdipGetDC(self.0, &mut dc) == 0 {
                let saved = SaveDC(dc);
                if saved != 0 {
                    // A borrowed HDC does not inherit GDI+ clipping or transforms.
                    if let Some(c) = opt.crop {
                        IntersectClipRect(dc, c.x, c.y, c.right(), c.bottom());
                    }
                    SelectObject(dc, font);
                    SetBkMode(dc, TRANSPARENT as i32);
                    SetTextColor(dc, self.color(opt.color).swap_bytes() >> 8);
                    let mut bounds = windows_sys::Win32::Foundation::RECT {
                        left: r.x,
                        top: r.y,
                        right: r.right(),
                        bottom: r.bottom(),
                    };
                    DrawTextW(
                        dc,
                        wide(msg).as_ptr(),
                        -1,
                        &mut bounds,
                        DT_NOPREFIX | opt.flags,
                    );
                    RestoreDC(dc, saved);
                }
                gp::GdipReleaseDC(self.0, dc);
            }
            DeleteObject(font);
        }
    }
    pub fn ui_text(&self, r: Area, msg: &str, size: i32, color: u32, bold: bool, align_h: i32) {
        let align = match align_h {
            1 => DT_CENTER,
            2 => DT_RIGHT,
            _ => DT_LEFT,
        };
        self.draw_text(
            r,
            msg,
            TextOpt {
                size,
                color,
                bold,
                flags: align | DT_SINGLELINE | DT_VCENTER,
                crop: None,
            },
        );
    }
    pub fn paragraph(&self, r: Area, msg: &str, size: i32, color: u32) {
        self.draw_text(
            r,
            msg,
            TextOpt {
                size,
                color,
                bold: false,
                flags: DT_WORDBREAK | DT_EDITCONTROL,
                crop: None,
            },
        );
    }
    fn marks(&self, e: &Editor, origin: Pt, preview: bool) {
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
                Tool::Ellipse => self.ellipse(Area::between(a, b), m.color, w),
                Tool::Number => {
                    let size = 12 + m.width * 2;
                    let radius = size * (m.text.len().max(2) as i32 + 2) / 5;
                    let [_, r, g, b] = m.color.to_be_bytes();
                    let ink = if 299 * r as u32 + 587 * g as u32 + 114 * b as u32 > 145000 {
                        0xff111113
                    } else {
                        0xffffffff
                    };
                    self.dot(a, radius + 2, ink);
                    self.dot(a, radius, m.color);
                    self.draw_text(
                        rect(
                            a.x - origin.x - radius,
                            a.y - origin.y - radius,
                            2 * radius,
                            2 * radius,
                        ),
                        &m.text,
                        TextOpt {
                            size,
                            color: ink,
                            bold: true,
                            flags: DT_CENTER | DT_SINGLELINE | DT_VCENTER,
                            crop: Some(rect(c.x - origin.x, c.y - origin.y, c.w, c.h)),
                        },
                    );
                }
                Tool::Box => self.outline(Area::between(a, b), m.color, w),
                Tool::Highlight => {
                    self.line(&m.path, (m.color & 0xffffff) | 0x78000000, 10. + w * 3.)
                }
                Tool::Text => {
                    let mut label = m.text.clone();
                    if preview && e.draft.as_ref().is_some_and(|d| std::ptr::eq(d, m)) {
                        label.push('|')
                    }
                    self.draw_text(
                        rect(a.x - origin.x, a.y - origin.y, e.bounds.w, e.bounds.h),
                        &label,
                        TextOpt {
                            size: 14 + m.width * 4,
                            color: m.color,
                            bold: true,
                            flags: DT_LEFT,
                            crop: Some(rect(c.x - origin.x, c.y - origin.y, c.w, c.h)),
                        },
                    )
                }
            }
        }
        unsafe {
            gp::GdipResetClip(self.0);
        }
    }
}
