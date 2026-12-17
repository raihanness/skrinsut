use super::*;
use editor::*;
use graphics::{Canvas, Surface};
use ui::Toolbar;

pub(crate) struct GdiPlus(usize, Option<graphics::Fonts>);
impl GdiPlus {
    pub(crate) fn start() -> Self {
        unsafe {
            let mut token = 0;
            let opts = gp::GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            assert_eq!(gp::GdiplusStartup(&mut token, &opts, null_mut()), 0);
            Self(token, Some(graphics::Fonts::load()))
        }
    }
}
impl Drop for GdiPlus {
    fn drop(&mut self) {
        self.1.take();
        unsafe { gp::GdiplusShutdown(self.0) }
    }
}

// Keep the real desktop and the user's clipboard out of render fixtures.
#[test]
fn render_and_export() {
    let _gdip = GdiPlus::start();
    let mut e = Editor::new(960, 540);
    let src = Surface::new(960, 540).unwrap();
    {
        let g = Canvas::new(&src).unwrap();
        g.fill(e.bounds, 0xffd9e4f7);
        g.round(rect(115, 105, 730, 306), 20, 0xffffffff);
        g.ui_text(rect(150, 135, 400, 44), "Skrinsut", 32, 0xff181f32, true, 0);
        g.ui_text(
            rect(150, 196, 520, 40),
            "Capture, annotate and share.",
            23,
            0xff415072,
            true,
            0,
        );
        g.round(rect(165, 277, 150, 52), 11, 0xff334eae);
        g.ui_text(
            rect(165, 277, 150, 52),
            "Get started",
            18,
            0xffffffff,
            true,
            1,
        );
    }
    let out = Surface::new(960, 540).unwrap();
    let render = |editor: &Editor, name: &str, menu| {
        out.copy(&src, editor.bounds, pt(0, 0));
        Canvas::new(&out).unwrap().fill(editor.bounds, 0x8c09090b);
        if let Some(c) = editor.crop {
            out.copy(&src, c, pt(c.x, c.y));
            assert!(out.compose(editor, pt(0, 0), true));
        }
        let bar = editor
            .crop
            .map(|r| Toolbar::new(r, editor.bounds, 1., menu, &color::dominant(&out, r)));
        ui::overlay(
            &Canvas::new(&out).unwrap(),
            editor,
            editor.bounds,
            1.,
            bar.as_ref(),
            None,
        );
        assert!(out.png(&wide(name)));
    };
    render(&e, "target/guide.png", None);
    out.copy(&src, e.bounds, pt(0, 0));
    let focus = pt(290, 282);
    assert_eq!(color::sample(&src, focus), Some(0xff334eae));
    color::Loupe {
        focus,
        monitor: e.bounds,
        scale: 1.,
        full: true,
        contrast: None,
    }
    .draw(&src, &out, e.bounds);
    assert!(out.png(&wide("target/picker.png")));
    let crop = rect(91, 76, 778, 360);
    let palette = color::dominant(&src, crop);
    assert_eq!(palette[0], 0xffffffff);
    assert!(palette.contains(&0xff334eae));
    e.crop = Some(crop);
    for (tool, a, b) in [
        (Tool::Highlight, pt(155, 217), pt(344, 217)),
        (Tool::Box, pt(154, 266), pt(327, 340)),
        (Tool::Arrow, pt(477, 312), pt(340, 305)),
        (Tool::Text, pt(491, 290), pt(0, 0)),
    ] {
        e.tool = tool;
        e.start(a, 5, false);
        if tool == Tool::Text {
            e.draft.as_mut().unwrap().text.push_str("Click here");
            e.commit()
        } else {
            e.finish(b, false);
        }
    }
    e.tool = Tool::Arrow;
    render(&e, "target/preview.png", Some(Action::Palette));
    let img = src.export(&e).unwrap();
    assert!(img.png(&wide("target/example.png")));
    unsafe {
        assert_eq!(GetPixel(img.dc, 0, 0), GetPixel(src.dc, crop.x, crop.y));
        assert_eq!(GetPixel(img.dc, 154 - crop.x, 300 - crop.y), 0x005c46ff);
        assert_eq!(
            GetPixel(img.dc, 200 - crop.x, 312 - crop.y),
            GetPixel(out.dc, 200, 312)
        );
    }
    for (tool, a, b) in [
        (Tool::Number, pt(530, 157), pt(530, 157)),
        (Tool::Number, pt(530, 214), pt(530, 214)),
        (Tool::Ellipse, pt(135, 126), pt(320, 188)),
    ] {
        e.tool = tool;
        e.start(a, 5, false);
        e.finish(b, false);
    }
    render(&e, "target/shapes.png", Some(Action::Shapes));
    render(&e, "target/privacy.png", Some(Action::Privacy));
    render(&e, "target/compact.png", None);
    {
        let g = Canvas::ui(&out).unwrap();
        dimensions::Dimensions::new(crop).draw(&g, crop, e.bounds, e.bounds, 1.);
    }
    assert!(out.png(&wide("target/dimensions.png")));
    let marked = src.export(&e).unwrap();
    for p in [pt(530, 148), pt(530, 205), pt(135, 157)] {
        assert_eq!(
            color::sample(&marked, pt(p.x - crop.x, p.y - crop.y)),
            color::sample(&out, p)
        );
        assert_ne!(color::sample(&src, p), color::sample(&out, p));
    }
    let png = std::fs::read("target/example.png").unwrap();
    assert_eq!(img.png_bytes().unwrap(), png);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&png[16..20], &crop.w.to_be_bytes());
    assert_eq!(&png[20..24], &crop.h.to_be_bytes());
}
#[test]
#[ignore = "Requires an interactive Windows desktop. Pixels remain in memory."]
fn desktop_capture() {
    let _gdip = GdiPlus::start();
    let start = std::time::Instant::now();
    let mut s = Session::capture(1).unwrap();
    let frame = Surface::new(s.bounds.w, s.bounds.h).unwrap();
    s.paint(frame.dc);
    println!(
        "First offscreen paint for {:?} in {:?}",
        s.bounds,
        start.elapsed()
    );
    s.press(pt(12, 20));
    s.move_mouse(pt(400, 300));
    s.release(pt(400, 300));
    assert_eq!(s.editor.crop, Some(rect(12, 20, 388, 280)));
    assert!(s.double_click(pt(180, 180)));
    assert!(!s.double_click(pt(12, 180)));
    s.apply(Action::Pick(Tool::Pen));
    assert!(!s.double_click(pt(180, 180)));
    let width = s.editor.width;
    s.scroll(60);
    assert_eq!(s.editor.width, width);
    s.scroll(60);
    assert_eq!(s.editor.width, width + 1);
    s.scroll(-120);
    assert_eq!(s.editor.width, width);
    s.press(pt(40, 50));
    s.move_mouse(pt(80, 90));
    s.release(pt(150, 125));
    s.paint(frame.dc);
    let img = s.output().unwrap();
    unsafe { assert_eq!(GetPixel(img.dc, 80 - 12, 90 - 20), 0x005c46ff) }
    assert!(s.picker());
    s.move_mouse(pt(80, 90));
    assert_eq!(s.sample(), Some(0xffff465c));
    s.leave_picker();
    assert_eq!(s.editor.crop, Some(rect(12, 20, 388, 280)));
    s.apply(Action::Pick(Tool::Redact));
    s.press(pt(45, 45));
    s.release(pt(100, 100));
    assert!(s.picker());
    s.move_mouse(pt(80, 90));
    assert_eq!(s.sample(), Some(0xff000000));
    s.leave_picker();
    s.apply(Action::Undo);
    assert!(s.picker());
    s.move_mouse(pt(80, 90));
    assert_eq!(s.sample(), Some(0xffff465c));
    s.leave_picker();
    let crop = s.editor.crop.unwrap();
    assert_eq!(
        s.press(ui::badge(crop, s.editor.bounds, 1.).center()),
        Some(Action::Dimensions)
    );
    s.apply(Action::Dimensions);
    for key in [VK_2, VK_0, VK_0, VK_TAB, VK_1, VK_0, VK_0, VK_RETURN] {
        assert!(s.key(key).is_none());
    }
    assert_eq!(s.editor.crop, Some(rect(12, 20, 200, 100)));
    assert_eq!(s.key(VK_N), Some(Action::Pick(Tool::Number)));
    assert_eq!(s.key(VK_E), Some(Action::Pick(Tool::Ellipse)));
    LAST_REGION.set(Some((s.bounds, s.editor.crop.unwrap())));
    let repeat = Session::capture(5).unwrap();
    assert_eq!(repeat.editor.crop, s.editor.crop);
    assert!(repeat.editor.marks.is_empty());
    drop(repeat);
    LAST_REGION.set(None);
    let mut keys = [0u8; 256];
    unsafe { assert_ne!(GetKeyboardState(keys.as_mut_ptr()), 0) }
    let mut copy_save = [0u8; 256];
    copy_save[VK_CONTROL as usize] = 128;
    copy_save[VK_SHIFT as usize] = 128;
    unsafe {
        assert_ne!(SetKeyboardState(copy_save.as_ptr()), 0);
    }
    assert_eq!(s.key(VK_S), Some(Action::CopySave));
    for (mode, ctrl, action) in [
        (1, false, Some(Action::Copy)),
        (2, false, Some(Action::QuickSave)),
        (2, true, None),
    ] {
        prefs::set(prefs::Options {
            mode,
            ..Default::default()
        });
        let mut modifiers = [0u8; 256];
        modifiers[VK_CONTROL as usize] = if ctrl { 128 } else { 0 };
        unsafe { assert_ne!(SetKeyboardState(modifiers.as_ptr()), 0) }
        s.editor.crop = None;
        s.press(pt(40, 50));
        assert_eq!(s.release(pt(320, 240)), action);
        s.press(pt(180, 180));
        assert_eq!(s.release(pt(185, 180)), None);
    }
    unsafe {
        SetKeyboardState(keys.as_ptr());
    }
    prefs::set(Default::default());
}

#[test]
fn mask_covers_filtered_pixels_and_excludes_hidden_content() {
    let _gdip = GdiPlus::start();
    let src = Surface::new(300, 180).unwrap();
    let frame = Surface::new(300, 180).unwrap();
    let mut e = Editor::new(300, 180);
    e.crop = Some(rect(25, 15, 240, 140));
    let secret = rect(86, 46, 28, 29);
    for (tool, a, b) in [
        (Tool::Redact, pt(114, 75), pt(86, 46)),
        (Tool::Blur, pt(50, 36), pt(300, 90)),
        (Tool::Pixelate, pt(60, 96), pt(200, 142)),
    ] {
        e.tool = tool;
        e.start(a, 4, false);
        e.finish(b, false);
    }
    let output = |color| {
        let g = Canvas::new(&src).unwrap();
        g.fill(e.bounds, 0xffffffff);
        g.fill(secret, color);
        g.fill(rect(121, 25, 10, 120), 0xff00cc44);
        drop(g);
        assert_eq!(color::sample(&src, pt(85, 46)), Some(0xffffffff));
        assert_eq!(color::sample(&src, pt(86, 46)), Some(color));
        assert_eq!(color::sample(&src, pt(114, 46)), Some(0xffffffff));
        frame.copy(&src, e.bounds, pt(0, 0));
        assert!(frame.compose(&e, pt(0, 0), true));
        src.export(&e).unwrap()
    };
    let a = output(0xffff0000);
    let b = output(0xff0000ff);
    for y in 32..96 {
        for x in 60..148 {
            let export = color::sample(&a, pt(x - 25, y - 15)).unwrap();
            assert_eq!(
                Some(export),
                color::sample(&b, pt(x - 25, y - 15)),
                "different inputs at {x},{y}"
            );
            assert_eq!(
                Some(export),
                color::sample(&frame, pt(x, y)),
                "preview at {x},{y}"
            );
            if secret.has(pt(x, y)) {
                assert_eq!(export, 0xff000000)
            }
        }
    }
    assert_ne!(color::sample(&frame, pt(120, 57)), Some(0xffffffff));
    assert_eq!(
        color::sample(&frame, pt(116, 110)),
        color::sample(&frame, pt(124, 110))
    );
    assert_eq!(color::sample(&frame, pt(266, 60)), Some(0xffffffff));
}

#[test]
#[ignore = "Creates temporary floating test windows on an interactive Windows desktop."]
fn floating_pins() {
    let _gdip = GdiPlus::start();
    unsafe {
        let new_pin = |x| {
            let s = Surface::new(120, 60).unwrap();
            Canvas::new(&s)
                .unwrap()
                .fill(rect(0, 0, 120, 60), 0xff63efc4);
            pin::open(s, rect(x, 200, 120, 60)).unwrap()
        };
        let hwnd = new_pin(210);
        let other = new_pin(380);
        assert_eq!(pin::count(), 2);
        assert_ne!(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST, 0);
        let size = || {
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r);
            (r.right - r.left, r.bottom - r.top)
        };
        assert_eq!(size(), (122, 62));
        SendMessageW(hwnd, WM_MOUSEWHEEL, 120 << 16, 0);
        assert!(size().0 > 122);
        SendMessageW(hwnd, WM_MOUSEWHEEL, (0xff88 << 16) | 8, 0);
        let mut alpha = 0;
        assert_ne!(
            GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, null_mut()),
            0
        );
        assert_eq!(alpha, 229);
        SendMessageW(hwnd, WM_KEYDOWN, VK_0.into(), 0);
        assert_eq!(size(), (122, 62));
        SendMessageW(hwnd, WM_LBUTTONDBLCLK, 1, 0);
        assert_eq!(pin::count(), 1);
        SendMessageW(other, WM_KEYDOWN, VK_ESCAPE.into(), 0);
        assert_eq!(pin::count(), 0);
    }
}

#[test]
fn text_matches_crop_with_no_color_fringe() {
    let _gdip = GdiPlus::start();
    let mut e = Editor::new(160, 112);
    let src = Surface::new(160, 112).unwrap();
    Canvas::new(&src).unwrap().fill(e.bounds, 0xffffffff);
    e.crop = Some(e.bounds);
    e.tool = Tool::Text;
    e.start(pt(15, 6), 3, false);
    let text = e.draft.as_mut().unwrap();
    text.text.push_str("Test & crop\n0123456789");
    text.color = 0xff000000;
    e.commit();
    let crop = rect(27, 10, 84, 75);
    e.crop = Some(crop);
    let png = src.export(&e).unwrap();
    assert!(src.compose(&e, pt(0, 0), true));
    let mut rows = [0; 2];
    unsafe {
        for y in 0..112 {
            for x in 0..160 {
                let pixel = GetPixel(src.dc, x, y);
                if !crop.has(pt(x, y)) {
                    assert_eq!(pixel, 0xffffff);
                    continue;
                }
                assert_eq!(pixel, GetPixel(png.dc, x - crop.x, y - crop.y));
                assert_eq!(pixel, (pixel & 255) * 0x010101);
                if pixel != 0xffffff {
                    rows[usize::from(y >= 45)] += 1;
                }
            }
        }
    }
    assert!(rows.into_iter().all(|n| n > 10));
}

#[test]
fn ui_uses_both_geist_faces() {
    let _gdip = GdiPlus::start();
    let surface = Surface::new(64, 64).unwrap();
    unsafe {
        for bold in [false, true] {
            let font = graphics::geist(14, bold, DEFAULT_QUALITY);
            let prev = SelectObject(surface.dc, font);
            let mut name = [0u16; 64];
            let mut metrics = TEXTMETRICW::default();
            assert_ne!(
                GetTextFaceW(surface.dc, name.len() as i32, name.as_mut_ptr()),
                0
            );
            assert_ne!(GetTextMetricsW(surface.dc, &mut metrics), 0);
            SelectObject(surface.dc, prev);
            DeleteObject(font);
            assert_eq!(&name[..6], wide("Geist"));
            assert_eq!(metrics.tmWeight, if bold { 700 } else { 400 });
        }
    }
}

#[test]
#[ignore = "Offscreen overlay timing on the current Windows desktop. No pixels saved."]
fn overlay_timing() {
    let _gdip = GdiPlus::start();
    let mut s = Session::capture(1).unwrap();
    let frame = Surface::new(s.bounds.w, s.bounds.h).unwrap();
    println!("Desktop {} x {}", s.bounds.w, s.bounds.h);
    s.paint(frame.dc);
    s.press(pt(64, 100));
    for batch in 0..5 {
        let start = std::time::Instant::now();
        for i in 0..60 {
            s.move_mouse(pt(560 + i, 400 + i));
            s.paint(frame.dc);
            unsafe {
                GdiFlush();
            }
        }
        println!(
            "Drag batch {batch}: {:.2} ms/frame",
            start.elapsed().as_secs_f64() * 1000. / 60.
        );
    }
}

#[test]
fn numbers_follow_undo_and_reset_on_fresh_crop() {
    let mut e = Editor::new(800, 600);
    e.crop = Some(rect(30, 30, 400, 300));
    e.tool = Tool::Number;
    let mark = |e: &mut Editor| {
        e.start(pt(60, 60), 4, false);
        e.finish(pt(64, 65), false);
    };
    mark(&mut e);
    mark(&mut e);
    e.undo();
    e.redo();
    assert_eq!(e.marks[1].text, "2");
    e.undo();
    mark(&mut e);
    assert_eq!(e.marks[1].text, "2");
    assert_eq!(e.marks[1].path, [pt(64, 65)]);
    e.start(pt(10, 10), 4, false);
    assert!(e.finish(pt(400, 400), false));
    e.tool = Tool::Number;
    mark(&mut e);
    assert_eq!(e.marks[0].text, "1");
    e.tool = Tool::Ellipse;
    e.start(pt(200, 200), 4, false);
    e.finish(pt(120, 180), true);
    assert_eq!(e.marks[1].path[1], pt(120, 120));
}

#[test]
fn size_editor_preserves_requested_pixels_and_rejects_invalid_sizes() {
    use dimensions::{Dimensions, Result::*};
    let c = rect(600, 400, 120, 100);
    let b = rect(0, 0, 800, 600);
    let mut d = Dimensions::new(c);
    for k in [VK_6, VK_4, VK_0, VK_X, VK_NUMPAD4, VK_8, VK_0] {
        d.key(k, c, b);
    }
    assert!(matches!(d.key(VK_RETURN,c,b),Apply(r) if r==rect(160,120,640,480)));
    for k in [VK_TAB, VK_8, VK_0, VK_1] {
        d.key(k, c, b);
    }
    assert!(matches!(d.key(VK_RETURN, c, b), Editing));
    d.key(VK_DELETE, c, b);
    d.key(VK_0, c, b);
    assert!(matches!(d.key(VK_RETURN, c, b), Editing));
    assert!(matches!(d.key(VK_ESCAPE, c, b), Cancel));
    assert!(matches!(d.click(pt(0, 0), c, b, b, 1.), Cancel));
}

#[test]
fn dirty_strips_restore_each_exposed_pixel_once() {
    let old = rect(3, 2, 11, 9);
    for crop in [
        rect(0, 0, 0, 0),
        rect(0, 0, 50, 50),
        rect(4, 4, 3, 3),
        rect(10, 8, 10, 10),
        rect(0, 5, 5, 20),
        rect(20, 0, 5, 5),
    ] {
        let strips = old.outside(crop);
        for x in 0..30 {
            for y in 0..30 {
                let p = pt(x, y);
                assert_eq!(
                    strips.iter().filter(|r| r.has(p)).count(),
                    usize::from(old.has(p) && !crop.has(p))
                );
            }
        }
    }
}

#[test]
fn delayed_capture_can_be_replaced_and_canceled() {
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        schedule(hwnd, 10);
        let first = DELAY.get().unwrap();
        schedule(hwnd, 3);
        assert!(DELAY.get().unwrap() < first);
        proc(hwnd, WM_TIMER, DELAY_TIMER, 0);
        assert!(delay_pending());
        cancel_delay(hwnd);
        proc(hwnd, WM_TIMER, DELAY_TIMER, 0);
        assert!(!delay_pending() && !active());
        DestroyWindow(hwnd);
    }
}
