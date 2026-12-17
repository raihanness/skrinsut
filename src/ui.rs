use crate::{editor::*, graphics::Canvas};

const PANEL: u32 = 0xff161618;
const SURFACE: u32 = 0xff242428;
const ACTIVE_BG: u32 = 0xff2d2d33;
const BORDER: u32 = 0xff2e2e34;
const ACTIVE_BORDER: u32 = 0xff45454e;
const DIVIDER: u32 = 0xff29292f;
const INK: u32 = 0xffededef;
const SECONDARY: u32 = 0xffa1a1aa;
const MUTED: u32 = 0xff898993;
// Idle toolbar icons stay quieter than the active tool, and disabled ones recede further.
const IDLE: u32 = 0xffa1a1aa;
const DISABLED: u32 = 0xff5f5f68;
// The toolbar is drawn a little smaller than the rest of the overlay.
const BAR_SCALE: f32 = 0.9;
// Tools, color and history share the first bar. Output actions sit in their own bar.
const BAR_GAP: i32 = 8;
const GROUP_GAP: i32 = 13;
const PRIMARY_HOVER: u32 = 0xffffffff;
const PRIMARY_INK: u32 = 0xff111113;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pick(Tool),
    Shapes,
    Privacy,
    Dimensions,
    CopySave,
    Palette,
    Export(bool),
    Favorite(u32),
    Color(u32),
    Swatch(u32),
    Width(i32),
    Undo,
    Redo,
    Save,
    QuickSave,
    Upload,
    Pin,
    Picker,
    Sample,
    Copy,
    Cancel,
    Blank,
}
use Action::*;
impl Action {
    fn tip(self) -> (&'static str, &'static str) {
        match self {
            Shapes => ("Shapes", ""),
            Privacy => ("Privacy", ""),
            Pick(Tool::Ellipse) => ("Ellipse", "E"),
            Pick(Tool::Number) => ("Number", "N"),
            Pick(Tool::Move) => ("Move", "V"),
            Pick(Tool::Pen) => ("Pen", "P"),
            Pick(Tool::Line) => ("Line", "L"),
            Pick(Tool::Arrow) => ("Arrow", "A"),
            Pick(Tool::Box) => ("Rectangle", "R"),
            Pick(Tool::Highlight) => ("Highlighter", "H"),
            Pick(Tool::Text) => ("Text", "T"),
            Pick(Tool::Blur) => ("Blur", "B"),
            Pick(Tool::Pixelate) => ("Pixelate", "X"),
            Pick(Tool::Redact) => ("Redact", "D"),
            Picker => ("Pick color", "I"),
            Pin => ("Pin", "Ctrl+P"),
            Palette => ("Color and stroke", "[ ]"),
            Undo => ("Undo", "Ctrl+Z"),
            Redo => ("Redo", "Ctrl+Y"),
            Copy => ("Copy", "Ctrl+C"),
            Save => ("Save image", "Ctrl+S"),
            Upload => ("Upload", "Ctrl+D"),
            Cancel => ("Cancel", "Esc"),
            _ => ("", ""),
        }
    }
}
pub struct Toolbar {
    pub destination: Option<String>,
    pub fade: u32,
    /// Bounds of both bars together, used for layout and repainting.
    pub panel: Area,
    /// The two visible bars inside `panel`.
    pills: [Area; 2],
    pub popup: Option<Area>,
    menu: Option<Action>,
    buttons: Vec<(Action, Area)>,
    dividers: Vec<i32>,
    scale: f32,
}
impl Toolbar {
    pub fn new(c: Area, monitor: Area, scale: f32, menu: Option<Action>, swatches: &[u32]) -> Self {
        use Tool::*;
        let scale = (scale * BAR_SCALE).min((monitor.w - 16) as f32 / 708.);
        let s = |n: i32| (n as f32 * scale).round() as i32;
        let groups: &[&[Action]] = &[
            &[
                Pick(Move),
                Pick(Pen),
                Pick(Arrow),
                Shapes,
                Pick(Highlight),
                Pick(Text),
                Pick(Number),
                Privacy,
            ],
            &[Picker, Palette],
            &[Undo, Redo],
            &[Pin, Save, Upload, Copy, Cancel],
        ];
        let mut dividers = vec![];
        let mut buttons = vec![];
        let mut x = 6;
        let mut split = 0;
        for (i, group) in groups.iter().enumerate() {
            if i == groups.len() - 1 {
                // Close the first bar, leave a gap, then open the second one.
                split = x + 6;
                x = split + BAR_GAP + 6;
            } else if i != 0 {
                dividers.push(s(x + GROUP_GAP / 2));
                x += GROUP_GAP;
            }
            for &a in *group {
                let w = match a {
                    Copy => 76,
                    Shapes | Privacy | Palette => 44,
                    _ => 34,
                };
                buttons.push((a, rect(s(x + 1), s(6), s(w - 2), s(32))));
                x += w;
            }
        }
        let (w, h) = (s(x + 6), s(44));
        let y = if c.bottom() + s(12) + h <= monitor.bottom() - s(8) {
            c.bottom() + s(12)
        } else if c.y - s(12) - h >= monitor.y + s(8) {
            c.y - s(12) - h
        } else {
            c.bottom() - h - s(12)
        };
        let panel = rect(c.right() - w, y, w, h).within(monitor.expand(-s(8)));
        let pills = [
            rect(panel.x, panel.y, s(split), h),
            rect(
                panel.x + s(split + BAR_GAP),
                panel.y,
                panel.w - s(split + BAR_GAP),
                h,
            ),
        ];
        for (_, r) in &mut buttons {
            r.x += panel.x;
            r.y += panel.y;
        }
        let mut popup = None;
        if let Some(kind @ (Shapes | Privacy)) = menu {
            let tools = if kind == Shapes {
                [Box, Ellipse, Line]
            } else {
                [Redact, Blur, Pixelate]
            };
            let mid = buttons.iter().find(|(a, _)| *a == kind).unwrap().1.center();
            let (w, h) = (s(160), s(114));
            let y = if panel.bottom() + h + s(16) <= monitor.bottom() {
                panel.bottom() + s(8)
            } else {
                panel.y - h - s(8)
            };
            let pop = rect(mid.x - w / 2, y, w, h).within(monitor.expand(-s(8)));
            for (i, tool) in tools.into_iter().enumerate() {
                buttons.push((
                    Pick(tool),
                    rect(pop.x + s(6), pop.y + s(6 + 34 * i as i32), w - s(12), s(32)),
                ));
            }
            popup = Some(pop);
        } else if menu == Some(Palette) {
            let mid = buttons
                .iter()
                .find(|(a, _)| *a == Palette)
                .unwrap()
                .1
                .center();
            let choices: Vec<_> = COLORS
                .into_iter()
                .chain(
                    crate::color::recent()
                        .into_iter()
                        .filter(|c| !COLORS.contains(c)),
                )
                .map(Color)
                .collect();
            let w = s((16 + choices.len() as i32 * 28).max(300));
            let extra = !swatches.is_empty();
            let h = s(if extra { 158 } else { 82 });
            let y = if panel.bottom() + h + s(8) < monitor.bottom() {
                panel.bottom() + s(8)
            } else {
                panel.y - h - s(8)
            };
            let pop = rect(mid.x - w / 2, y, w, h).within(monitor.expand(-s(8)));
            for (i, a) in choices.into_iter().enumerate() {
                buttons.push((
                    a,
                    rect(pop.x + s(8 + 28 * i as i32), pop.y + s(8), s(28), s(28)),
                ));
            }
            let widths = [1, 2, 3, 5, 8, 12];
            let start = pop.right() - s(8 + 28 * widths.len() as i32);
            for (i, n) in widths.into_iter().enumerate() {
                buttons.push((
                    Width(n),
                    rect(start + s(28 * i as i32), pop.bottom() - s(35), s(28), s(28)),
                ));
            }
            if extra {
                for (i, json) in [false, true].into_iter().enumerate() {
                    buttons.push((
                        Export(json),
                        rect(
                            pop.x + s(10) + (pop.w - s(14)) / 2 * i as i32,
                            pop.y + s(81),
                            (pop.w - s(26)) / 2,
                            s(29),
                        ),
                    ));
                }
                let start = pop.right() - s(8 + 28 * swatches.len() as i32);
                for (i, &c) in swatches.iter().enumerate() {
                    buttons.push((
                        Swatch(c),
                        rect(start + s(28 * i as i32), pop.y + s(46), s(28), s(28)),
                    ));
                }
            }
            popup = Some(pop);
        }
        Self {
            destination: None,
            fade: 255,
            panel,
            pills,
            popup,
            menu,
            buttons,
            dividers,
            scale,
        }
    }
    pub fn hit(&self, p: Pt) -> Option<Action> {
        self.buttons
            .iter()
            .find(|(_, r)| r.has(p))
            .map(|(a, _)| *a)
            .or_else(|| {
                // Keep clicks in the narrow gap from editing the capture underneath.
                (self.panel.has(p) || self.popup.is_some_and(|r| r.has(p))).then_some(Blank)
            })
    }
    pub fn draw(&self, g: &Canvas, e: &Editor, hover: Option<Action>, monitor: Area) {
        let s = |n: i32| (n as f32 * self.scale).round() as i32;
        let stroke_w = (1. * self.scale).max(1.);
        for panel in self.pills.into_iter().chain(self.popup) {
            g.round(
                rect(panel.x, panel.y + s(3), panel.w, panel.h).expand(s(2)),
                s(14),
                0x26000000,
            );
            g.round(panel, s(12), PANEL);
            g.stroke_round(panel, s(12), BORDER, stroke_w);
        }
        if let Some(r) = self
            .popup
            .filter(|r| self.menu == Some(Palette) && r.h > s(100))
        {
            g.fill(rect(r.x + s(12), r.y + s(41), r.w - s(24), 1), DIVIDER);
            match hover {
                Some(Swatch(c) | Color(c)) => {
                    g.ui_text(
                        rect(r.x + s(12), r.y + s(46), s(108), s(28)),
                        &crate::color::value(c, 0),
                        s(12),
                        INK,
                        false,
                        0,
                    );
                }
                _ => {
                    g.ui_text(
                        rect(r.x + s(12), r.y + s(46), s(108), s(28)),
                        "From selection",
                        s(13),
                        SECONDARY,
                        false,
                        0,
                    );
                }
            }
        }
        if let Some(r) = self.popup.filter(|_| self.menu == Some(Palette)) {
            let y = r.bottom() - s(41);
            g.fill(rect(r.x + s(12), y, r.w - s(24), 1), DIVIDER);
            let width = if let Some(Width(w)) = hover {
                w
            } else {
                e.stroke()
            };
            g.ui_text(
                rect(r.x + s(12), y + s(6), s(110), s(28)),
                &format!("Stroke  {width} px"),
                s(13),
                SECONDARY,
                false,
                0,
            );
        }
        for &d in &self.dividers {
            g.fill(
                rect(self.panel.x + d, self.panel.y + s(12), 1, s(20)),
                DIVIDER,
            );
        }
        for &(a, r) in &self.buttons {
            let icon = match a {
                Shapes => Pick(match e.tool {
                    Tool::Ellipse | Tool::Line => e.tool,
                    _ => Tool::Box,
                }),
                Privacy => Pick(match e.tool {
                    Tool::Blur | Tool::Pixelate => e.tool,
                    _ => Tool::Redact,
                }),
                _ => a,
            };
            let active = icon == Pick(e.tool) || self.menu == Some(a) || a == Width(e.stroke());
            let disabled = (a == Undo && !e.can_undo()) || (a == Redo && !e.can_redo());
            let over = Some(a) == hover;
            let col = if disabled {
                DISABLED
            } else if a == Copy {
                PRIMARY_INK
            } else if active || over {
                INK
            } else {
                IDLE
            };
            if a == Copy {
                if over {
                    g.round(r, s(8), PRIMARY_HOVER)
                } else {
                    g.raw(|| g.round(r, s(8), crate::prefs::accent()));
                }
            } else if active {
                g.round(r, s(8), ACTIVE_BG);
                g.stroke_round(r, s(8), ACTIVE_BORDER, stroke_w);
            } else if over && !disabled {
                g.round(r, s(8), (SURFACE & 0xffffff) | (self.fade << 24));
            }
            let mut mid = r.center();
            if a == Copy {
                mid.x -= s(19);
            }
            if matches!(a, Shapes | Privacy | Palette) {
                // A small, faint caret marks the menu without competing with the icon.
                let x = r.right() - s(9);
                g.line(
                    &[
                        pt(x - s(2), mid.y),
                        pt(x, mid.y + s(2)),
                        pt(x + s(2), mid.y),
                    ],
                    if active || over { col } else { MUTED },
                    1.2 * self.scale,
                );
                mid.x -= s(5);
            } else if matches!(a, Pick(_)) && self.popup.is_some_and(|pop| pop.has(mid)) {
                let (label, key) = a.tip();
                mid.x = r.x + s(17);
                g.ui_text(
                    rect(r.x + s(34), r.y, r.w - s(66), r.h),
                    label,
                    s(13),
                    col,
                    false,
                    0,
                );
                g.keycap(
                    rect(r.right() - s(26), r.y + s(7), s(19), s(18)),
                    key,
                    s(11),
                    self.scale,
                );
            }
            let p = |x, y| pt(mid.x + s(x), mid.y + s(y));
            let line = |coords: &[(i32, i32)]| {
                let points: Vec<_> = coords.iter().map(|&(x, y)| p(x, y)).collect();
                g.line(&points, col, 1.5 * self.scale);
            };
            match icon {
                Favorite(_) => (),
                Export(json) => {
                    g.round(r, s(6), if over { ACTIVE_BORDER } else { SURFACE });
                    g.ui_text(
                        r,
                        if json { "Copy JSON" } else { "Copy CSS" },
                        s(12),
                        INK,
                        true,
                        1,
                    );
                }
                Pick(Tool::Number) => {
                    g.ellipse(
                        rect(mid.x - s(8), mid.y - s(8), s(16), s(16)),
                        col,
                        1.5 * self.scale,
                    );
                    line(&[(-2, -2), (0, -4), (0, 4)]);
                }
                Pick(Tool::Ellipse) => g.ellipse(
                    rect(mid.x - s(8), mid.y - s(6), s(16), s(12)),
                    col,
                    1.5 * self.scale,
                ),
                Pick(Tool::Move) => {
                    // Leave space between the four heads, even at small scales.
                    line(&[(-9, 0), (9, 0)]);
                    line(&[(0, -9), (0, 9)]);
                    for k in [-1, 1] {
                        line(&[(-3, k * 6), (0, k * 9), (3, k * 6)]);
                        line(&[(k * 6, -3), (k * 9, 0), (k * 6, 3)]);
                    }
                }
                Pick(Tool::Pen) => {
                    line(&[(-7, 7), (-6, 3), (4, -7), (7, -4), (-3, 6), (-7, 7)]);
                    line(&[(1, -4), (4, -1)]);
                }
                Pick(Tool::Line) => line(&[(-6, 6), (6, -6)]),
                Pick(Tool::Arrow) => {
                    line(&[(-6, 6), (6, -6)]);
                    line(&[(-1, -6), (6, -6), (6, 1)]);
                }
                Pick(Tool::Box) => line(&[(-7, -5), (7, -5), (7, 5), (-7, 5), (-7, -5)]),
                Pick(Tool::Highlight) => {
                    line(&[(-5, 1), (3, -7), (7, -3), (-1, 5), (-5, 1)]);
                    line(&[(-4, 2), (-7, 5), (-4, 5), (-3, 4)]);
                    g.raw(|| g.fill(rect(mid.x - s(7), mid.y + s(7), s(14), s(2)), e.highlight));
                }
                Pick(Tool::Text) => {
                    line(&[(-6, -4), (-6, -6), (6, -6), (6, -4)]);
                    line(&[(0, -6), (0, 6)]);
                    line(&[(-3, 6), (3, 6)]);
                }
                Pick(Tool::Blur) => {
                    line(&[
                        (0, -8),
                        (-5, -2),
                        (-6, 2),
                        (-4, 5),
                        (-2, 7),
                        (2, 7),
                        (4, 5),
                        (6, 2),
                        (5, -2),
                        (0, -8),
                    ]);
                    line(&[(-3, 2), (-2, 4), (0, 5)]);
                }
                Pick(Tool::Pixelate) => {
                    for y in -1..=1 {
                        for x in -1..=1 {
                            let q = p(x * 5 - 2, y * 5 - 2);
                            g.fill(
                                rect(q.x, q.y, s(4), s(4)),
                                if (x + y) % 2 == 0 { col } else { MUTED },
                            );
                        }
                    }
                }
                Pick(Tool::Redact) => {
                    g.round(rect(mid.x - s(8), mid.y - s(3), s(16), s(6)), s(1), col);
                    line(&[(-6, -6), (3, -6)]);
                    line(&[(-6, 6), (6, 6)]);
                }
                Picker => {
                    line(&[(-7, 7), (-6, 3), (1, -4), (4, -1), (-3, 6), (-7, 7)]);
                    line(&[(-1, -6), (6, 1)]);
                    line(&[(2, -3), (5, -7), (7, -5), (3, -2)]);
                }
                Pin => {
                    line(&[
                        (-3, -7),
                        (5, -7),
                        (4, -6),
                        (4, -2),
                        (6, 2),
                        (-4, 2),
                        (-2, -2),
                        (-2, -6),
                        (-3, -7),
                    ]);
                    line(&[(1, 2), (1, 7)]);
                }
                Palette | Color(_) | Swatch(_) => {
                    let c = if let Color(c) | Swatch(c) = a {
                        c
                    } else {
                        e.color()
                    };
                    if c == e.color() {
                        g.dot(mid, s(10), INK);
                        g.dot(mid, s(9), PANEL);
                    } else if c == 0xff11131b {
                        g.dot(mid, s(8), BORDER);
                    }
                    g.raw(|| g.dot(mid, s(7), c));
                }
                Width(n) => {
                    g.line(
                        &[p(-6, 0), p(6, 0)],
                        if a == Width(e.stroke()) { INK } else { col },
                        n as f32 * self.scale,
                    );
                }
                Undo | Redo => {
                    let k = if a == Undo { 1 } else { -1 };
                    line(&[(-3 * k, -7), (-7 * k, -3), (-3 * k, 1)]);
                    line(&[
                        (-7 * k, -3),
                        (2 * k, -3),
                        (5 * k, -2),
                        (7 * k, 1),
                        (7 * k, 5),
                    ]);
                }
                Upload => {
                    line(&[(0, 6), (0, -3)]);
                    line(&[(-3, 0), (0, -3), (3, 0)]);
                    line(&[
                        (-4, 5),
                        (-7, 4),
                        (-8, 1),
                        (-7, -2),
                        (-5, -3),
                        (-4, -5),
                        (-2, -7),
                        (2, -7),
                        (4, -5),
                        (5, -3),
                        (7, -2),
                        (8, 1),
                        (7, 4),
                        (4, 5),
                    ]);
                }
                Save => {
                    line(&[(0, -7), (0, 3)]);
                    line(&[(-4, -1), (0, 3), (4, -1)]);
                    line(&[(-7, 3), (-7, 6), (7, 6), (7, 3)]);
                }
                Copy => {
                    line(&[(-6, 2), (-6, -6), (2, -6)]);
                    line(&[(-2, -2), (6, -2), (6, 6), (-2, 6), (-2, -2)]);
                    g.ui_text(
                        rect(r.x + s(27), r.y, s(42), r.h),
                        "Copy",
                        s(13),
                        col,
                        true,
                        1,
                    );
                }
                Cancel => {
                    line(&[(-5, -5), (5, 5)]);
                    line(&[(-5, 5), (5, -5)]);
                }
                Blank | Sample | QuickSave | CopySave | Dimensions | Shapes | Privacy => (),
            }
            let (mut label, key) = a.tip();
            let detail;
            if over && a == Upload {
                detail = format!(
                    "Upload to {}",
                    self.destination.as_deref().unwrap_or("cloud")
                );
                label = &detail;
            }
            if over && !label.is_empty() && self.popup.is_none() {
                let lw =
                    s(label.chars().count() as i32 * 8 + 8).min((monitor.w - s(128)).max(s(48)));
                let kw = if key.is_empty() {
                    0
                } else {
                    s(key.len() as i32 * 7 + 14)
                };
                let gap = if kw > 0 { s(6) } else { 0 };
                let w = s(18) + lw + gap + kw;
                let y = if self.panel.bottom() + s(38) < monitor.bottom() {
                    self.panel.bottom() + s(8)
                } else {
                    self.panel.y - s(36)
                };
                let tip = rect(r.center().x - w / 2, y, w, s(28)).within(monitor.expand(-s(4)));
                g.round(tip, s(8), PANEL);
                g.stroke_round(tip, s(8), BORDER, stroke_w);
                g.ui_text(
                    rect(tip.x + s(10), tip.y, lw, tip.h),
                    label,
                    s(12),
                    INK,
                    false,
                    0,
                );
                if kw > 0 {
                    g.keycap(
                        rect(tip.x + s(10) + lw + gap, tip.y + s(5), kw, s(18)),
                        key,
                        s(11),
                        self.scale,
                    );
                }
            }
        }
    }
}

const HINTS: [(&str, &str); 5] = [
    ("W", "Window"),
    ("I", "Color"),
    ("M", "Zoom"),
    ("Ctrl+A", "All"),
    ("Esc", "Exit"),
];

// Shorten the hint strip before shrinking type on portrait or scaled displays.
fn hint_layout(monitor: Area, dpi: f32) -> (Area, f32, usize) {
    let available = (monitor.w - 16).max(1);
    let mut width = 40 + 98 + 8;
    let mut count = 0;
    for (key, label) in HINTS {
        let gap = if count == 0 { 32 } else { 12 };
        let next = width + gap + key.len() as i32 * 7 + 14 + 6 + label.len() as i32 * 8 + 8;
        if next > available || next as f32 * dpi > available as f32 * 1.1 {
            break;
        }
        width = next;
        count += 1;
    }
    let scale = dpi.min(available as f32 / width as f32);
    let s = |n: i32| (n as f32 * scale).round() as i32;
    let r = rect(
        monitor.center().x - s(width) / 2,
        monitor.y + s(28),
        s(width),
        s(44),
    );
    (r, scale, count)
}

pub fn badge(c: Area, monitor: Area, scale: f32) -> Area {
    let s = |n: i32| (n as f32 * scale).round() as i32;
    let w = s((c.w.to_string().len() + c.h.to_string().len()) as i32 * 8 + 60);
    let (x, y) = if c.y - s(36) >= monitor.y {
        (c.x, c.y - s(32))
    } else if c.right() + s(16) + w <= monitor.right() {
        (c.right() + s(12), c.y)
    } else if c.x - s(16) - w >= monitor.x {
        (c.x - s(12) - w, c.y)
    } else {
        (c.x + s(8), c.y + s(8))
    };
    rect(x, y, w, s(24)).within(monitor.expand(-s(4)))
}

pub fn overlay(
    g: &Canvas,
    e: &Editor,
    monitor: Area,
    scale: f32,
    bar: Option<&Toolbar>,
    hover: Option<Action>,
) {
    let s = |n: i32| (n as f32 * scale).round() as i32;
    let stroke_w = (1. * scale).max(1.);
    if let Some(c) = e.crop {
        if let Some(m) = &e.draft {
            if matches!(m.tool, Tool::Blur | Tool::Pixelate | Tool::Redact) {
                g.outline(Area::between(m.path[0], *m.path.last().unwrap()), INK, 1.);
            }
        }
        if let Some(m) = e.selected_mark() {
            let r = m.bounds();
            g.outline(r.expand(2), 0xff3386ff, stroke_w);
            if m.resizable() {
                for (p, _, _) in r.handles().into_iter().take(4) {
                    let h = rect(p.x - s(4), p.y - s(4), s(8), s(8));
                    g.fill(h, INK);
                    g.outline(h, 0xff3386ff, stroke_w);
                }
            }
        }
        g.outline(c.expand(2), 0x99000000, 1.);
        g.outline(c.expand(1), INK, 1.);
        if !e.adjusting() {
            for (p, _, _) in c.handles() {
                let r = rect(p.x - s(4), p.y - s(4), s(8), s(8));
                g.round(r, s(2), INK);
                g.stroke_round(r, s(2), PANEL, stroke_w);
            }
        }
        let title = format!("{} × {}", c.w, c.h);
        let badge = badge(c, monitor, scale);
        let hot = hover == Some(Dimensions);
        g.round(badge, s(6), if hot { ACTIVE_BG } else { PANEL });
        g.stroke_round(badge, s(6), if hot { SECONDARY } else { BORDER }, stroke_w);
        g.ui_text(
            rect(badge.x, badge.y, badge.w - s(16), badge.h),
            &title,
            s(13),
            INK,
            false,
            1,
        );
        let mid = pt(badge.right() - s(13), badge.center().y);
        let path = [(-4, 4), (-3, 1), (2, -4), (4, -2), (-1, 3), (-4, 4)]
            .map(|(x, y)| pt(mid.x + s(x), mid.y + s(y)));
        g.line(&path, if hot { INK } else { SECONDARY }, 1.25 * scale);
        if let Some(b) = bar {
            b.draw(g, e, hover, monitor);
        }
    } else if !e.dragging() {
        let (r, scale, count) = hint_layout(monitor, scale);
        let s = |n: i32| (n as f32 * scale).round() as i32;
        g.round(
            rect(r.x, r.y + s(3), r.w, r.h).expand(s(2)),
            s(14),
            0x26000000,
        );
        g.round(r, s(12), PANEL);
        g.stroke_round(r, s(12), BORDER, scale.max(1.));
        g.app_icon(rect(r.x + s(10), r.y + s(10), s(24), s(24)));
        g.ui_text(
            rect(r.x + s(40), r.y, s(98), r.h),
            "Drag to select",
            s(13),
            INK,
            true,
            0,
        );
        if count > 0 {
            g.fill(rect(r.x + s(146), r.y + s(12), 1, s(20)), DIVIDER);
        }
        let mut hx = r.x + s(162);
        for (idx, (k, lbl)) in HINTS.iter().take(count).enumerate() {
            if idx > 0 {
                hx += s(12);
            }
            let kw = s(k.len() as i32 * 7 + 14);
            let lw = s(lbl.len() as i32 * 8 + 8);
            g.keycap(rect(hx, r.y + s(12), kw, s(20)), k, s(11), scale);
            hx += kw + s(6);
            g.ui_text(rect(hx, r.y, lw, r.h), lbl, s(12), SECONDARY, false, 0);
            hx += lw;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_hints_fit_scaled_displays() {
        for width in [320, 480, 768, 1024, 1920] {
            let monitor = rect(-width, 110, width, 1080);
            for dpi in [1., 1.25, 1.5, 2., 2.5, 3.] {
                let (r, scale, count) = hint_layout(monitor, dpi);
                assert!(r.x >= monitor.x + 8 && r.right() <= monitor.right() - 8);
                assert!(scale <= dpi && scale >= 1.);
                if width == 1920 && dpi <= 2.5 {
                    assert_eq!(count, HINTS.len());
                }
            }
        }
    }
    #[test]
    fn bars_stay_on_monitor() {
        for monitor in [rect(0, 0, 1920, 1080), rect(1920, 300, 768, 1024)] {
            for c in [
                monitor,
                rect(monitor.right() - 20, monitor.bottom() - 20, 18, 18),
            ] {
                for scale in [1., 1.25, 1.5, 2.5] {
                    for menu in [None, Some(Palette), Some(Shapes), Some(Privacy)] {
                        let bar = Toolbar::new(c, monitor, scale, menu, &COLORS[..6]);
                        assert!(bar.panel.x >= monitor.x && bar.panel.right() <= monitor.right());
                        let [tools, output] = bar.pills;
                        assert_eq!(tools.x, bar.panel.x);
                        let gap = pt((tools.right() + output.x) / 2, tools.center().y);
                        assert_eq!(bar.hit(gap), Some(Blank));
                        assert!(tools.right() < output.x && output.right() <= bar.panel.right());
                        if menu.is_none() {
                            assert_eq!(bar.buttons.len(), 17);
                            for (_, r) in &bar.buttons {
                                assert!(bar.pills.iter().any(|p| p.has(r.center())));
                            }
                        }
                        if let Some(pop) = bar.popup {
                            assert!(pop.y >= bar.panel.bottom() || pop.bottom() <= bar.panel.y);
                        }
                        for (a, r) in &bar.buttons {
                            assert!(monitor.has(r.center()));
                            assert_eq!(bar.hit(r.center()), Some(*a))
                        }
                    }
                }
            }
        }
    }
}
