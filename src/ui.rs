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
const PRIMARY_HOVER: u32 = 0xffffffff;
const PRIMARY_INK: u32 = 0xff111113;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pick(Tool),
    Palette,
    Color(u32),
    Swatch(u32),
    Size,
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
            Palette => ("Color", ""),
            Size => ("Stroke", "[ ]"),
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
    pub panel: Area,
    pub popup: Option<Area>,
    buttons: Vec<(Action, Area)>,
    dividers: Vec<i32>,
    scale: f32,
}
impl Toolbar {
    pub fn new(c: Area, monitor: Area, scale: f32, menu: Option<Action>, swatches: &[u32]) -> Self {
        use Tool::*;
        let scale = scale.min((monitor.w - 16) as f32 / 796.);
        let s = |n: i32| (n as f32 * scale).round() as i32;
        let groups: &[&[Action]] = &[
            &[
                Pick(Move),
                Pick(Pen),
                Pick(Line),
                Pick(Arrow),
                Pick(Box),
                Pick(Highlight),
                Pick(Text),
            ],
            &[Pick(Blur), Pick(Pixelate), Pick(Redact)],
            &[Picker, Palette, Size],
            &[Undo, Redo],
            &[Pin, Save, Upload, Copy, Cancel],
        ];
        let mut dividers = vec![];
        let mut buttons = vec![];
        let mut x = 6;
        for (i, group) in groups.iter().enumerate() {
            if i != 0 {
                dividers.push(s(x + 4));
                x += 9;
            }
            for &a in *group {
                let w = if a == Copy { 76 } else { 34 };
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
        for (_, r) in &mut buttons {
            r.x += panel.x;
            r.y += panel.y;
        }
        let mut popup = None;
        if let Some(kind @ (Palette | Size)) = menu {
            let mid = buttons.iter().find(|(a, _)| *a == kind).unwrap().1.center();
            let choices: Vec<_> = if kind == Palette {
                COLORS
                    .into_iter()
                    .chain(
                        crate::color::recent()
                            .into_iter()
                            .filter(|c| !COLORS.contains(c)),
                    )
                    .map(Color)
                    .collect()
            } else {
                [1, 2, 3, 5, 8, 12].into_iter().map(Width).collect()
            };
            let w = s(16 + choices.len() as i32 * 28).max(s(
                if kind == Palette && !swatches.is_empty() {
                    300
                } else {
                    180
                },
            ));
            let extra = kind == Palette && !swatches.is_empty();
            let h = s(if extra { 80 } else { 44 });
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
            if extra {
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
            popup,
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
                (self.panel.has(p) || self.popup.is_some_and(|r| r.has(p))).then_some(Blank)
            })
    }
    pub fn draw(&self, g: &Canvas, e: &Editor, hover: Option<Action>, monitor: Area) {
        let s = |n: i32| (n as f32 * self.scale).round() as i32;
        let stroke_w = (1. * self.scale).max(1.);
        for panel in Some(self.panel).into_iter().chain(self.popup) {
            g.round(
                rect(panel.x, panel.y + s(3), panel.w, panel.h).expand(s(2)),
                s(14),
                0x26000000,
            );
            g.round(panel, s(12), PANEL);
            g.stroke_round(panel, s(12), BORDER, stroke_w);
        }
        if let Some(r) = self.popup.filter(|r| r.h > s(60)) {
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
        for &d in &self.dividers {
            g.fill(
                rect(self.panel.x + d, self.panel.y + s(12), 1, s(20)),
                DIVIDER,
            );
        }
        for &(a, r) in &self.buttons {
            let active = a == Pick(e.tool);
            let disabled = (a == Undo && e.marks.is_empty() && !e.typing())
                || (a == Redo && e.redo.is_empty());
            let over = Some(a) == hover;
            let col = if disabled {
                MUTED
            } else if a == Copy {
                PRIMARY_INK
            } else if active || over {
                INK
            } else {
                0xffc4c4cc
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
            let p = |x, y| pt(mid.x + s(x), mid.y + s(y));
            let line = |coords: &[(i32, i32)]| {
                let points: Vec<_> = coords.iter().map(|&(x, y)| p(x, y)).collect();
                g.line(&points, col, 1.5 * self.scale);
            };
            match a {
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
                Size | Width(_) => {
                    let n = if let Width(n) = a { n } else { e.width };
                    g.line(
                        &[p(-6, 0), p(6, 0)],
                        if a == Width(e.width) { INK } else { col },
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
                Blank | Sample | QuickSave => (),
            }
            let (mut label, key) = a.tip();
            let detail;
            if over && a == Upload {
                detail = format!(
                    "Upload to {}",
                    self.destination.as_deref().unwrap_or("cloud")
                );
                label = &detail;
            } else if over && a == Size {
                detail = format!("Stroke  {} px", e.width);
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

const HINTS: [(&str, &str); 4] = [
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
        let w = s(title.len() as i32 * 8 + 16);
        let y = if c.y - s(36) > monitor.y {
            c.y - s(32)
        } else {
            c.y + s(8)
        };
        let badge = rect(c.x, y, w, s(24)).within(monitor.expand(-s(4)));
        g.round(badge, s(6), PANEL);
        g.stroke_round(badge, s(6), BORDER, stroke_w);
        g.ui_text(badge, &title, s(13), INK, false, 1);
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
                if width == 1920 || (width == 768 && dpi == 1.5) {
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
                let bar = Toolbar::new(c, monitor, 1.5, Some(Palette), &COLORS[..6]);
                for (a, r) in &bar.buttons {
                    assert!(monitor.has(r.center()));
                    assert_eq!(bar.hit(r.center()), Some(*a))
                }
            }
        }
    }
}
