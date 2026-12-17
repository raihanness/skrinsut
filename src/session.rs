use crate::{
    color::{self, Loupe},
    editor::*,
    graphics::{Canvas, Surface},
    prefs,
    ui::{self, Action, Toolbar},
};
use std::mem::size_of;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn down(k: u16) -> bool {
    unsafe { GetKeyState(k.into()) < 0 }
}
pub fn pointer() -> Pt {
    unsafe {
        let mut pos = POINT::default();
        GetCursorPos(&mut pos);
        pt(pos.x, pos.y)
    }
}

// The cursor handle is shared. GetIconInfo creates the two bitmaps we own.
unsafe fn draw_cursor(img: &Surface, bounds: Area) {
    let mut c = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    let mut info = ICONINFO::default();
    if GetCursorInfo(&mut c) == 0
        || c.flags != CURSOR_SHOWING
        || GetIconInfo(c.hCursor, &mut info) == 0
    {
        return;
    }
    DrawIconEx(
        img.dc,
        c.ptScreenPos.x - bounds.x - info.xHotspot as i32,
        c.ptScreenPos.y - bounds.y - info.yHotspot as i32,
        c.hCursor,
        0,
        0,
        0,
        std::ptr::null_mut(),
        DI_NORMAL,
    );
    for handle in [info.hbmMask, info.hbmColor] {
        if !handle.is_null() {
            DeleteObject(handle);
        }
    }
}
// Snapshot visible top-level rectangles in z order before showing our own overlay.
fn windows(bounds: Area) -> Vec<Area> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        use windows_sys::Win32::Graphics::Dwm::*;
        if IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
            || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        if cloaked != 0 {
            return 1;
        }
        let (b, list) = &mut *(data as *mut (Area, Vec<Area>));
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut r as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut r) == 0
        {
            return 1;
        }
        let (x, y) = (r.left.max(b.x), r.top.max(b.y));
        let (w, h) = (r.right.min(b.right()) - x, r.bottom.min(b.bottom()) - y);
        if w > 0 && h > 0 {
            list.push(rect(x - b.x, y - b.y, w, h));
        }
        1
    }
    let mut data = (bounds, Vec::<Area>::new());
    unsafe {
        EnumWindows(Some(visit), (&mut data as *mut _) as isize);
    }
    data.1
}

pub struct Session {
    pub region_mode: bool,
    wheel: i32,
    hover_start: Option<std::time::Instant>,
    destination: String,
    pub bounds: Area,
    pub editor: Editor,
    original: Surface,
    dirty: Area,
    dim: u32,
    frame: Surface,
    monitor: Area,
    scale: f32,
    menu: Option<Action>,
    hover: Option<Action>,
    surrogate: Option<u16>,
    hide_controls: bool,
    pub standalone: bool,
    pub picking: bool,
    magnify: bool,
    windows: Vec<Area>,
    snapping: bool,
    contrast: Option<u32>,
    focus: Pt,
    sampled: Option<Surface>,
    swatches: Vec<u32>,
    dimensions: Option<crate::dimensions::Dimensions>,
}
impl Session {
    pub fn capture(mode: usize) -> Option<Self> {
        unsafe {
            let b = rect(
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            );
            let mut editor = Editor::new(b.w, b.h);
            if mode != 4 {
                prefs::restore(&mut editor, b, matches!(mode, 1 | 5));
            }
            if mode == 5 {
                if let Some((_, crop)) = crate::LAST_REGION.get().filter(|(bounds, _)| *bounds == b)
                {
                    editor.crop = Some(crop);
                }
            }
            if mode == 2 {
                editor.all()
            }
            if mode == 3 {
                let mut r = RECT::default();
                if GetWindowRect(GetForegroundWindow(), &mut r) != 0 {
                    let c = rect((r.left - b.x).max(0), (r.top - b.y).max(0), 0, 0);
                    let w = (r.right - b.x).min(b.w) - c.x;
                    let h = (r.bottom - b.y).min(b.h) - c.y;
                    if w > 0 && h > 0 {
                        editor.crop = Some(rect(c.x, c.y, w, h))
                    }
                }
            }
            let original = Surface::desktop(b)?;
            if mode != 4 && prefs::get().cursor {
                draw_cursor(&original, b);
            }
            let alpha = [0, 64, 102, 140, 179][prefs::get().dim];
            let frame = Surface::new(b.w, b.h)?;
            let mut this = Self {
                region_mode: matches!(mode, 1 | 5),
                wheel: 0,
                hover_start: None,
                destination: crate::cloud::destination(),
                bounds: b,
                editor,
                original,
                dirty: rect(0, 0, b.w, b.h),
                dim: (alpha << 24) | 0x09090b,
                frame,
                monitor: rect(0, 0, b.w, b.h),
                scale: 1.,
                menu: None,
                hover: None,
                surrogate: None,
                hide_controls: false,
                standalone: mode == 4,
                picking: mode == 4,
                magnify: false,
                windows: if mode == 4 { vec![] } else { windows(b) },
                snapping: false,
                contrast: None,
                focus: pt(0, 0),
                sampled: None,
                swatches: Vec::new(),
                dimensions: None,
            };
            this.focus = this.local(pointer());
            this.update_monitor();
            Some(this)
        }
    }
    fn window_at(&self, p: Pt) -> Option<Area> {
        self.windows.iter().find(|w| w.has(p)).copied()
    }
    fn update_monitor(&mut self) {
        unsafe {
            let b = self.bounds;
            let mon = if self.picking || self.magnify && self.editor.adjusting() {
                MonitorFromPoint(
                    POINT {
                        x: b.x + self.focus.x,
                        y: b.y + self.focus.y,
                    },
                    MONITOR_DEFAULTTONEAREST,
                )
            } else if let Some(c) = self.editor.crop {
                MonitorFromRect(
                    &RECT {
                        left: b.x + c.x,
                        top: b.y + c.y,
                        right: b.x + c.right(),
                        bottom: b.y + c.bottom(),
                    },
                    MONITOR_DEFAULTTONEAREST,
                )
            } else {
                let p = pointer();
                MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST)
            };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut info) != 0 {
                let r = info.rcMonitor;
                self.monitor = rect(
                    r.left - b.x,
                    r.top - b.y,
                    r.right - r.left,
                    r.bottom - r.top,
                );
                let (mut dx, mut dy) = (96, 96);
                if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 {
                    self.scale = (dx as f32 / 96.).clamp(1., 3.)
                }
            }
        }
    }
    fn radius(&self) -> i32 {
        (5. * self.scale) as i32
    }
    fn bar(&self) -> Option<Toolbar> {
        if self.editor.dragging() || self.hide_controls || self.dimensions.is_some() {
            return None;
        }
        let mut bar = Toolbar::new(
            self.editor.crop?,
            self.monitor,
            self.scale,
            self.menu,
            &self.swatches,
        );
        if self.hover == Some(Action::Upload) {
            bar.destination = Some(self.destination.clone());
        }
        if let Some(start) = self.hover_start {
            bar.fade = (start.elapsed().as_millis() * 255 / 96).min(255) as u32;
        }
        Some(bar)
    }
    pub fn local(&self, p: Pt) -> Pt {
        pt(p.x - self.bounds.x, p.y - self.bounds.y)
    }
    pub fn pin_bounds(&self) -> Option<Area> {
        let c = self.editor.crop?;
        Some(rect(self.bounds.x + c.x, self.bounds.y + c.y, c.w, c.h))
    }
    pub fn picker(&mut self) -> bool {
        self.dimensions = None;
        self.snapping = false;
        self.contrast = None;
        if self.editor.dragging() {
            return false;
        }
        self.editor.commit();
        // Keep a frozen, full-brightness view without selection chrome. A
        // finished mask must also cover the pixels seen by the eyedropper.
        if !self.editor.marks.is_empty() {
            let Some(src) = Surface::new(self.bounds.w, self.bounds.h) else {
                return false;
            };
            if !src.copy(&self.original, self.editor.bounds, pt(0, 0))
                || !src.compose(&self.editor, pt(0, 0), false)
            {
                return false;
            }
            self.sampled = Some(src);
        }
        self.focus = self.local(pointer());
        self.menu = None;
        self.hover = None;
        self.picking = true;
        self.update_monitor();
        true
    }
    pub fn leave_picker(&mut self) {
        self.picking = false;
        self.sampled = None;
        self.update_monitor();
    }
    pub fn sample(&self) -> Option<u32> {
        color::sample(self.sampled.as_ref().unwrap_or(&self.original), self.focus)
    }
    // The frame retains the dimmed background. Restore only the parts touched
    // by the previous overlay, skipping the crop we are about to redraw.
    fn restore_background(&self) {
        let strips = self.dirty.outside(self.editor.crop.unwrap_or_default());
        for r in strips {
            if r.w > 0 && r.h > 0 {
                self.frame.copy(&self.original, r, pt(r.x, r.y));
            }
        }
        if self.dim >> 24 != 0 {
            if let Some(g) = Canvas::new(&self.frame) {
                for r in strips {
                    g.fill(r, self.dim);
                }
            }
        }
    }
    fn damage(&self, bar: Option<&Toolbar>) -> Area {
        let e = &self.editor;
        let Some(c) = e.crop else { return e.bounds };
        // These overlays can extend beyond the selection on any monitor.
        if self.dimensions.is_some()
            || e.selected.is_some()
            || self.snapping
            || (self.magnify && e.adjusting())
            || e.draft
                .as_ref()
                .is_some_and(|m| matches!(m.tool, Tool::Blur | Tool::Pixelate | Tool::Redact))
        {
            return e.bounds;
        }
        let mut r = c.union(ui::badge(c, self.monitor, self.scale));
        if let Some(bar) = bar {
            r = r.union(bar.panel);
            if let Some(pop) = bar.popup {
                r = r.union(pop);
            } else if self.hover.is_some() {
                // Include tooltips, including long server names.
                let pad = (40. * self.scale).ceil() as i32;
                r = r.union(rect(
                    self.monitor.x,
                    bar.panel.y - pad,
                    self.monitor.w,
                    bar.panel.h + 2 * pad,
                ));
            }
        }
        let pad = (8. * self.scale).ceil() as i32;
        let x = (r.x - pad).max(0);
        let y = (r.y - pad).max(0);
        rect(
            x,
            y,
            (r.right() + pad).min(e.bounds.w) - x,
            (r.bottom() + pad).min(e.bounds.h) - y,
        )
    }
    pub fn paint(&mut self, dc: HDC) {
        let e = &self.editor;
        if self.picking {
            let src = self.sampled.as_ref().unwrap_or(&self.original);
            self.dirty = e.bounds;
            self.frame.copy(src, e.bounds, pt(0, 0));
            Loupe {
                focus: self.focus,
                monitor: self.monitor,
                scale: self.scale,
                full: true,
                contrast: self.contrast,
            }
            .draw(src, &self.frame, e.bounds);
        } else {
            let bar = self.bar();
            self.restore_background();
            self.dirty = self.damage(bar.as_ref());
            if let Some(c) = e.crop {
                self.frame.copy(&self.original, c, pt(c.x, c.y));
                if !self.frame.compose(e, pt(0, 0), true) {
                    unsafe {
                        PatBlt(self.frame.dc, c.x, c.y, c.w, c.h, BLACKNESS);
                    }
                }
            }
            if self.snapping {
                if let Some(c) = self.window_at(self.focus) {
                    self.frame.copy(&self.original, c, pt(c.x, c.y));
                    if let Some(g) = Canvas::ui(&self.frame) {
                        let w = (260. * self.scale) as i32;
                        let h = (34. * self.scale) as i32;
                        let badge = rect(c.center().x - w / 2, c.center().y - h / 2, w, h)
                            .within(self.monitor);
                        g.outline(c, 0xff3386ff, 3.);
                        g.round(badge, 8, 0xff161618);
                        g.ui_text(
                            badge,
                            &format!("{} × {}   ·   Click to select", c.w, c.h),
                            (14. * self.scale) as i32,
                            0xffededef,
                            true,
                            1,
                        );
                    }
                }
            } else if !self.hide_controls || e.crop.is_none() || e.adjusting() {
                if let Some(g) = Canvas::ui(&self.frame) {
                    ui::overlay(&g, e, self.monitor, self.scale, bar.as_ref(), self.hover)
                }
            }
            if let (Some(d), Some(c)) = (&self.dimensions, e.crop) {
                if let Some(g) = Canvas::ui(&self.frame) {
                    d.draw(&g, c, e.bounds, self.monitor, self.scale);
                }
            }
            if self.magnify && (e.adjusting() || e.crop.is_none()) {
                Loupe {
                    focus: self.focus,
                    monitor: self.monitor,
                    scale: self.scale,
                    full: false,
                    contrast: None,
                }
                .draw(&self.original, &self.frame, e.bounds);
            }
        }
        unsafe {
            BitBlt(
                dc,
                0,
                0,
                e.bounds.w,
                e.bounds.h,
                self.frame.dc,
                0,
                0,
                SRCCOPY,
            );
        }
    }
    fn hit(&self, p: Pt) -> Option<Action> {
        let bar = self.bar()?;
        bar.hit(p).or_else(|| {
            ui::badge(self.editor.crop?, self.monitor, self.scale)
                .has(p)
                .then_some(Action::Dimensions)
        })
    }
    fn resize(&mut self, result: crate::dimensions::Result) {
        match result {
            crate::dimensions::Result::Editing => return,
            crate::dimensions::Result::Cancel => {}
            crate::dimensions::Result::Apply(c) => {
                self.editor.crop = Some(c);
                self.update_monitor();
            }
        }
        self.dimensions = None;
    }
    pub fn cursor(&self, p: Pt) -> *const u16 {
        if self.picking || self.snapping {
            return IDC_CROSS;
        }
        if self.dimensions.is_some() {
            return IDC_ARROW;
        }
        if self.hit(p).is_some() {
            return IDC_HAND;
        }
        if let Some(c) = self.editor.crop {
            if let Some((x, y)) = c.edge(p, self.radius()) {
                return if x == 0 {
                    IDC_SIZENS
                } else if y == 0 {
                    IDC_SIZEWE
                } else if x == y {
                    IDC_SIZENWSE
                } else {
                    IDC_SIZENESW
                };
            }
            if c.has(p) {
                if self.editor.tool == Tool::Move || down(VK_SPACE) {
                    return IDC_SIZEALL;
                }
                if self.editor.tool == Tool::Text {
                    return IDC_IBEAM;
                }
            }
        }
        IDC_CROSS
    }
    pub fn move_mouse(&mut self, p: Pt) -> bool {
        let previous = self.focus;
        self.focus = p;
        if self.snapping {
            let changed = self.window_at(previous) != self.window_at(p);
            if changed {
                self.update_monitor();
            }
            return changed;
        }
        if self.picking {
            self.update_monitor();
            return true;
        }
        if self.editor.dragging() {
            self.editor.motion(p, down(VK_SHIFT));
            if self.editor.adjusting() {
                self.update_monitor()
            }
            return true;
        }
        let old = self.hover;
        self.hover = self.hit(p);
        if self.magnify && self.editor.crop.is_none() {
            self.update_monitor();
            return true;
        }
        if old != self.hover {
            self.hover_start = self
                .hover
                .filter(|_| prefs::get().animate)
                .map(|_| std::time::Instant::now());
        }
        old != self.hover
    }
    pub fn press(&mut self, p: Pt) -> Option<Action> {
        self.focus = p;
        if self.snapping {
            self.snapping = false;
            self.editor.crop = self.window_at(p);
            self.update_monitor();
            return None;
        }
        if self.picking {
            return Some(Action::Sample);
        }
        if let (Some(d), Some(c)) = (&mut self.dimensions, self.editor.crop) {
            let result = d.click(p, c, self.editor.bounds, self.monitor, self.scale);
            self.resize(result);
            return None;
        }
        if let Some(a) = self.hit(p) {
            return Some(a);
        }
        self.hover = None;
        if self.menu.take().is_some() {
            return None;
        }
        self.editor.start(p, self.radius(), down(VK_SPACE));
        None
    }
    pub fn update_destination(&mut self) {
        self.destination = crate::cloud::destination();
    }
    pub fn animating(&self) -> bool {
        self.hover_start
            .is_some_and(|t| t.elapsed().as_millis() < 96)
    }
    pub fn over_upload(&self, p: Pt) -> bool {
        !self.picking && self.hit(p) == Some(Action::Upload)
    }
    pub fn double_click(&self, p: Pt) -> bool {
        self.dimensions.is_none()
            && prefs::get().double_click
            && !self.picking
            && !self.editor.dragging()
            && self.menu.is_none()
            && self.editor.tool == Tool::Move
            && self.editor.hit(p).is_none()
            && self.editor.selected.is_none()
            && self.hit(p).is_none()
            && self
                .editor
                .crop
                .is_some_and(|r| r.has(p) && r.edge(p, self.radius()).is_none())
    }
    pub fn scroll(&mut self, delta: i32) {
        if self.dimensions.is_some()
            || self.picking
            || self.editor.dragging()
            || self.editor.crop.is_none()
        {
            return;
        }
        self.wheel += delta;
        let step = self.wheel / 120;
        self.wheel %= 120;
        if step != 0 {
            self.apply(Action::Width((self.editor.stroke() + step).clamp(1, 20)))
        }
    }
    pub fn release(&mut self, p: Pt) -> Option<Action> {
        if !self.editor.dragging() {
            return None;
        }
        let tool = self.editor.tool;
        let fresh = self.editor.finish(p, down(VK_SHIFT));
        self.update_monitor();
        if fresh && prefs::get().tools {
            self.editor.tool = tool
        }
        if fresh && self.region_mode && !down(VK_CONTROL) {
            return match prefs::get().mode {
                1 => Some(Action::Copy),
                2 => Some(Action::QuickSave),
                _ => None,
            };
        }
        None
    }
    pub fn key(&mut self, k: u16) -> Option<Action> {
        use Action::*;
        if let (Some(d), Some(c)) = (&mut self.dimensions, self.editor.crop) {
            let result = d.key(k, c, self.editor.bounds);
            self.resize(result);
            return None;
        }
        if self.picking {
            match k {
                VK_ESCAPE | VK_I => {
                    if self.standalone {
                        return Some(Cancel);
                    }
                    self.leave_picker()
                }
                VK_C if !down(VK_CONTROL) => {
                    self.contrast = if self.contrast.is_some() {
                        None
                    } else {
                        self.sample()
                    }
                }
                VK_F => return self.sample().map(Favorite),
                VK_TAB => color::FORMAT.set((color::FORMAT.get() + 1) % color::FORMATS.len()),
                VK_1..=VK_5 => color::FORMAT.set((k - VK_1) as usize),
                VK_RETURN => return Some(Sample),
                VK_C if down(VK_CONTROL) => return Some(Sample),
                VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                    let mut p = self.focus;
                    match k {
                        VK_LEFT => p.x -= 1,
                        VK_RIGHT => p.x += 1,
                        VK_UP => p.y -= 1,
                        _ => p.y += 1,
                    }
                    if self.editor.bounds.has(p) {
                        self.focus = p;
                        unsafe {
                            SetCursorPos(self.bounds.x + p.x, self.bounds.y + p.y);
                        }
                        self.update_monitor();
                    }
                }
                _ => (),
            }
            return None;
        }
        if self.snapping {
            if matches!(k, VK_W | VK_ESCAPE | VK_RETURN) {
                self.snapping = false;
                if k == VK_RETURN {
                    self.editor.crop = self.window_at(self.focus);
                    self.update_monitor();
                }
            }
            return None;
        }
        if !self.editor.typing() && !down(VK_CONTROL) {
            if k == VK_W && !self.editor.dragging() && self.editor.marks.is_empty() {
                self.editor.crop = None;
                self.hide_controls = false;
                self.menu = None;
                self.hover = None;
                self.snapping = !self.windows.is_empty();
                self.update_monitor();
                return None;
            }
            if k == VK_M {
                self.magnify = !self.magnify;
                self.update_monitor();
                return None;
            }
            if k == VK_I && !self.editor.dragging() {
                return Some(Picker);
            }
        }
        let e = &mut self.editor;
        if k == VK_ESCAPE {
            if self.menu.take().is_some() {
                return None;
            }
            if e.typing() {
                e.cancel_text();
                return None;
            }
            if !e.dragging() && e.selected.take().is_some() {
                return None;
            }
            return Some(Cancel);
        }
        if e.dragging() {
            return None;
        }
        if k == VK_TAB && e.crop.is_some() {
            self.menu = None;
            self.hover = None;
            self.hide_controls = !self.hide_controls;
            return None;
        }
        if down(VK_CONTROL) {
            return match k {
                VK_C => Some(Copy),
                VK_S if down(VK_SHIFT) => Some(CopySave),
                VK_S => Some(Save),
                VK_D => Some(Upload),
                VK_P => Some(Pin),
                VK_Z if down(VK_SHIFT) => Some(Redo),
                VK_Z => Some(Undo),
                VK_Y => Some(Redo),
                VK_A => {
                    e.all();
                    self.update_monitor();
                    None
                }
                _ => None,
            };
        }
        if e.typing() {
            let m = e.draft.as_mut().unwrap();
            match k {
                VK_BACK => {
                    m.text.pop();
                }
                VK_RETURN if down(VK_SHIFT) => m.text.push('\n'),
                VK_RETURN => e.commit(),
                _ => (),
            }
            return None;
        }
        e.crop?;
        match k {
            VK_DELETE => {
                e.delete();
                None
            }
            VK_RETURN if e.edit_text() => None,
            VK_RETURN => Some(Copy),
            VK_V => Some(Pick(Tool::Move)),
            VK_P => Some(Pick(Tool::Pen)),
            VK_L => Some(Pick(Tool::Line)),
            VK_A => Some(Pick(Tool::Arrow)),
            VK_R => Some(Pick(Tool::Box)),
            VK_E => Some(Pick(Tool::Ellipse)),
            VK_N => Some(Pick(Tool::Number)),
            VK_F2 => Some(Dimensions),
            VK_H => Some(Pick(Tool::Highlight)),
            VK_T => Some(Pick(Tool::Text)),
            VK_B => Some(Pick(Tool::Blur)),
            VK_X => Some(Pick(Tool::Pixelate)),
            VK_D => Some(Pick(Tool::Redact)),
            VK_OEM_4 => Some(Width((e.stroke() - 1).max(1))),
            VK_OEM_6 => Some(Width((e.stroke() + 1).min(20))),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                let mut c = e.crop.unwrap();
                let old = c;
                let n = if down(VK_SHIFT) { 10 } else { 1 };
                match k {
                    VK_LEFT => c.x -= n,
                    VK_RIGHT => c.x += n,
                    VK_UP => c.y -= n,
                    _ => c.y += n,
                }
                if e.selected.is_some() {
                    e.modify(|m| {
                        for q in &mut m.path {
                            q.x += c.x - old.x;
                            q.y += c.y - old.y;
                        }
                    });
                } else {
                    e.crop = Some(c.within(e.bounds));
                }
                self.update_monitor();
                None
            }
            _ => None,
        }
    }
    pub fn character(&mut self, u: u16) {
        if !self.editor.typing() || down(VK_CONTROL) {
            return;
        }
        if (0xd800..=0xdbff).contains(&u) {
            self.surrogate = Some(u);
            return;
        }
        for c in char::decode_utf16(self.surrogate.take().into_iter().chain([u])).flatten() {
            if !c.is_control() {
                self.editor.draft.as_mut().unwrap().text.push(c)
            }
        }
    }
    pub fn apply(&mut self, a: Action) {
        use Action::*;
        let e = &mut self.editor;
        self.hover = None;
        let prev = self.menu.take();
        if a == Palette && prev != Some(Palette) {
            self.swatches = e
                .crop
                .and_then(|c| {
                    if e.marks.is_empty() && e.draft.is_none() {
                        Some(color::dominant(&self.original, c))
                    } else {
                        let img = self.original.export(e)?;
                        Some(color::dominant(&img, rect(0, 0, c.w, c.h)))
                    }
                })
                .unwrap_or_default();
        }
        match a {
            Dimensions => {
                e.commit();
                self.hide_controls = false;
                self.dimensions = e.crop.map(crate::dimensions::Dimensions::new);
            }
            Palette | Shapes | Privacy => {
                if prev != Some(a) {
                    self.menu = Some(a)
                }
            }
            Width(n) => {
                e.modify(|m| m.width = n);
                e.width = n;
                if let Some(m) = &mut e.draft {
                    m.width = n
                }
            }
            Color(c) | Swatch(c) => {
                e.modify(|m| m.color = c);
                e.set_color(c);
                if let Some(m) = &mut e.draft {
                    m.color = c
                }
            }
            Pick(tool) => {
                e.commit();
                e.selected = None;
                e.tool = tool
            }
            Undo => e.undo(),
            Redo => e.redo(),
            _ => (),
        }
    }
    pub fn export_palette(&self, json: bool) -> String {
        color::export(&self.swatches, json)
    }
    pub fn output(&mut self) -> Option<Surface> {
        self.editor.commit();
        self.original.export(&self.editor)
    }
}

pub use crate::output::{save_bytes, save_dialog};
