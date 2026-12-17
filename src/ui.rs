use crate::{editor::*, graphics::Canvas};
const PANEL: u32 = 0xff191e28;
const WHITE: u32 = 0xfff4f7ff;
const MINT: u32 = 0xff63efc4;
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
    fn label(self) -> &'static str {
        match self {
            Pick(Tool::Move) => "Move selection   V",
            Pick(Tool::Pen) => "Pen   P",
            Pick(Tool::Line) => "Line   L",
            Pick(Tool::Arrow) => "Arrow   A",
            Pick(Tool::Box) => "Rectangle   R",
            Pick(Tool::Highlight) => "Highlighter   H",
            Pick(Tool::Text) => "Text   T",
            Pick(Tool::Blur) => "Blur   B",
            Pick(Tool::Pixelate) => "Pixelate   X",
            Pick(Tool::Redact) => "Solid redaction   D",
            Picker => "Pick a color   I",
            Pin => "Pin to screen   Ctrl+P",
            Palette => "Color",
            Size => "Stroke width   [ ]",
            Undo => "Undo   Ctrl+Z",
            Redo => "Redo   Ctrl+Y",
            Copy => "Copy   Ctrl+C",
            Save => "Save PNG   Ctrl+S",
            Upload => "Upload & copy link   Ctrl+D",
            Cancel => "Cancel   Esc",
            _ => "",
        }
    }
}
pub struct Toolbar {
    pub panel: Area,
    pub popup: Option<Area>,
    buttons: Vec<(Action, Area)>,
    dividers: Vec<i32>,
    scale: f32,
}
impl Toolbar {
    pub fn new(c: Area, monitor: Area, scale: f32, menu: Option<Action>, swatches: &[u32]) -> Self {
        use Tool::*;
        let scale = scale.min((monitor.w - 16) as f32 / 840.);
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
        let mut x = 7;
        for (i, group) in groups.iter().enumerate() {
            if i != 0 {
                dividers.push(s(x + 5));
                x += 10
            }
            for &a in *group {
                let w = if a == Copy { 78 } else { 36 };
                buttons.push((a, rect(s(x + 1), s(6), s(w - 2), s(34))));
                x += w;
            }
        }
        let (w, h) = (s(x + 7), s(46));
        let y = if c.bottom() + s(12) + h <= monitor.bottom() - s(6) {
            c.bottom() + s(12)
        } else if c.y - s(12) - h >= monitor.y + s(6) {
            c.y - s(12) - h
        } else {
            c.bottom() - h - s(15)
        };
        let panel = rect(c.right() - w, y, w, h).within(monitor.expand(-s(6)));
        for (_, r) in &mut buttons {
            r.x += panel.x;
            r.y += panel.y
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
            let w = s(12 + choices.len() as i32 * 30);
            let extra = kind == Palette && !swatches.is_empty();
            let h = s(if extra { 79 } else { 42 });
            let y = if panel.bottom() + h + s(8) < monitor.bottom() {
                panel.bottom() + s(6)
            } else {
                panel.y - h - s(6)
            };
            let pop = rect(mid.x - w / 2, y, w, h).within(monitor.expand(-s(4)));
            for (i, a) in choices.into_iter().enumerate() {
                buttons.push((
                    a,
                    rect(pop.x + s(6 + 30 * i as i32), pop.y + s(6), s(30), s(30)),
                ))
            }
            if extra {
                for (i, &c) in swatches.iter().enumerate() {
                    buttons.push((
                        Swatch(c),
                        rect(pop.x + s(126 + 30 * i as i32), pop.y + s(43), s(30), s(30)),
                    ));
                }
            }
            popup = Some(pop);
        }
        Self {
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
        for panel in Some(self.panel).into_iter().chain(self.popup) {
            for n in (1..=5).rev() {
                g.round(
                    rect(panel.x, panel.y + s(2), panel.w, panel.h).expand(s(n)),
                    s(11 + n),
                    0x10050910,
                )
            }
            g.round(panel.expand(1), s(12), 0xff434955);
            g.round(panel, s(11), PANEL)
        }
        if let Some(r) = self.popup.filter(|r| r.h > s(60)) {
            g.fill(rect(r.x + s(10), r.y + s(40), r.w - s(20), 1), 0xff394052);
            let label = match hover {
                Some(Swatch(c) | Color(c)) => crate::color::value(c, 0),
                _ => "From selection".to_string(),
            };
            g.text(
                rect(r.x + s(4), r.y + s(43), s(118), s(30)),
                &label,
                s(13),
                MINT,
                true,
            );
        }
        for &d in &self.dividers {
            g.fill(
                rect(self.panel.x + d, self.panel.y + s(12), 1, s(22)),
                0xff3b424e,
            )
        }
        for &(a, r) in &self.buttons {
            let active = a == Pick(e.tool);
            let disabled = (a == Undo && e.marks.is_empty() && !e.typing())
                || (a == Redo && e.redo.is_empty());
            let over = Some(a) == hover;
            let col = if disabled {
                0xff596070
            } else if active {
                MINT
            } else if a == Copy {
                0xff10251e
            } else {
                WHITE
            };
            if a == Copy || active || over && !disabled {
                g.round(
                    r,
                    s(7),
                    if a == Copy {
                        if over {
                            0xffa0f8dc
                        } else {
                            MINT
                        }
                    } else if active {
                        0xff20493f
                    } else {
                        0xff343d4e
                    },
                );
            }
            let mut mid = r.center();
            if a == Copy {
                mid.x -= s(20)
            }
            let p = |x, y| pt(mid.x + s(x), mid.y + s(y));
            let line = |coords: &[(i32, i32)]| {
                let points: Vec<_> = coords.iter().map(|&(x, y)| p(x, y)).collect();
                g.line(&points, col, 1.75 * self.scale)
            };
            match a {
                Pick(Tool::Move) => {
                    line(&[(-8, 0), (8, 0)]);
                    line(&[(0, -8), (0, 8)]);
                    for k in [-1, 1] {
                        line(&[(-3, k * 5), (0, k * 8), (3, k * 5)]);
                        line(&[(k * 5, -3), (k * 8, 0), (k * 5, 3)])
                    }
                }
                Pick(Tool::Pen) => {
                    line(&[(-8, 8), (-7, 3), (4, -8), (8, -4), (-3, 7), (-8, 8)]);
                    line(&[(1, -5), (5, -1)])
                }
                Pick(Tool::Line) => line(&[(-7, 7), (7, -7)]),
                Pick(Tool::Arrow) => {
                    line(&[(-7, 7), (7, -7)]);
                    line(&[(-1, -7), (7, -7), (7, 1)])
                }
                Pick(Tool::Box) => line(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]),
                Pick(Tool::Highlight) => {
                    line(&[(-6, 1), (3, -8), (8, -3), (-1, 6), (-6, 1)]);
                    line(&[(-5, 2), (-8, 5), (-5, 5), (-4, 4)]);
                    g.fill(rect(mid.x - s(8), mid.y + s(8), s(16), s(2)), e.highlight)
                }
                Pick(Tool::Text) => {
                    line(&[(-7, -4), (-7, -7), (7, -7), (7, -4)]);
                    line(&[(0, -7), (0, 7)]);
                    line(&[(-3, 7), (3, 7)])
                }
                Pick(Tool::Blur) => {
                    line(&[
                        (0, -9),
                        (-5, -2),
                        (-6, 2),
                        (-5, 5),
                        (-2, 7),
                        (2, 7),
                        (5, 5),
                        (6, 2),
                        (5, -2),
                        (0, -9),
                    ]);
                    line(&[(-3, 2), (-2, 4), (0, 5)])
                }
                Pick(Tool::Pixelate) => {
                    for y in -1..=1 {
                        for x in -1..=1 {
                            let q = p(x * 6 - 2, y * 6 - 2);
                            g.fill(
                                rect(q.x, q.y, s(4), s(4)),
                                if (x + y) % 2 == 0 { col } else { 0xff778495 },
                            )
                        }
                    }
                }
                Pick(Tool::Redact) => {
                    g.round(rect(mid.x - s(9), mid.y - s(4), s(18), s(8)), s(1), col);
                    line(&[(-7, -7), (3, -7)]);
                    line(&[(-7, 7), (7, 7)])
                }
                Picker => {
                    line(&[(-8, 8), (-7, 3), (1, -5), (5, -1), (-3, 7), (-8, 8)]);
                    line(&[(-1, -7), (7, 1)]);
                    line(&[(2, -4), (6, -8), (8, -6), (4, -2)])
                }
                Pin => {
                    line(&[
                        (-3, -8),
                        (5, -8),
                        (4, -7),
                        (4, -2),
                        (7, 2),
                        (-5, 2),
                        (-2, -2),
                        (-2, -7),
                        (-3, -8),
                    ]);
                    line(&[(1, 2), (1, 8)])
                }
                Palette | Color(_) | Swatch(_) => {
                    let c = if let Color(c) | Swatch(c) = a {
                        c
                    } else {
                        e.color()
                    };
                    if c == e.color() {
                        g.dot(mid, s(11), WHITE);
                        g.dot(mid, s(10), PANEL)
                    }
                    g.dot(mid, s(8), c)
                }
                Size | Width(_) => {
                    let n = if let Width(n) = a { n } else { e.width };
                    g.line(
                        &[p(-7, 0), p(7, 0)],
                        if a == Width(e.width) { MINT } else { col },
                        n as f32 * self.scale,
                    )
                }
                Undo | Redo => {
                    let k = if a == Undo { 1 } else { -1 };
                    line(&[(-3 * k, -8), (-8 * k, -3), (-3 * k, 2)]);
                    line(&[
                        (-8 * k, -3),
                        (2 * k, -3),
                        (6 * k, -2),
                        (8 * k, 1),
                        (8 * k, 6),
                    ])
                }
                Upload => {
                    line(&[(0, 7), (0, -4)]);
                    line(&[(-4, 0), (0, -4), (4, 0)]);
                    line(&[
                        (-5, 5),
                        (-8, 4),
                        (-9, 1),
                        (-8, -2),
                        (-6, -3),
                        (-5, -6),
                        (-2, -8),
                        (2, -8),
                        (5, -6),
                        (6, -3),
                        (8, -2),
                        (9, 1),
                        (8, 4),
                        (5, 5),
                    ])
                }
                Save => {
                    line(&[(0, -8), (0, 3)]);
                    line(&[(-4, -1), (0, 3), (4, -1)]);
                    line(&[(-8, 3), (-8, 7), (8, 7), (8, 3)])
                }
                Copy => {
                    line(&[(-6, 2), (-6, -7), (3, -7)]);
                    line(&[(-2, -3), (7, -3), (7, 7), (-2, 7), (-2, -3)]);
                    g.text(rect(r.x + s(28), r.y, s(43), r.h), "Copy", s(13), col, true)
                }
                Cancel => {
                    line(&[(-5, -5), (5, 5)]);
                    line(&[(-5, 5), (5, -5)])
                }
                Blank | Sample => (),
            }
            if over && !a.label().is_empty() && self.popup.is_none() {
                let w = s(24 + a.label().len() as i32 * 7);
                let y = if self.panel.bottom() + s(38) < monitor.bottom() {
                    self.panel.bottom() + s(7)
                } else {
                    self.panel.y - s(34)
                };
                let tip = rect(r.center().x - w / 2, y, w, s(27)).within(monitor.expand(-4));
                g.round(tip, s(6), PANEL);
                g.text(tip, a.label(), s(12), WHITE, true)
            }
        }
    }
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
    if let Some(c) = e.crop {
        if let Some(m) = &e.draft {
            if matches!(m.tool, Tool::Blur | Tool::Pixelate | Tool::Redact) {
                g.outline(Area::between(m.path[0], *m.path.last().unwrap()), MINT, 1.);
            }
        }
        g.outline(c.expand(1), 0xcc0a141e, 3.);
        g.outline(c.expand(1), MINT, 1.);
        if !e.adjusting() {
            for (p, _, _) in c.handles() {
                let r = rect(p.x - s(4), p.y - s(4), s(8), s(8));
                g.round(r.expand(1), s(3), PANEL);
                g.round(r, s(2), WHITE)
            }
        }
        let title = format!("{} × {}", c.w, c.h);
        let w = s(title.len() as i32 * 8 + 14);
        let y = if c.y - s(37) > monitor.y {
            c.y - s(36)
        } else {
            c.y + s(9)
        };
        let badge = rect(c.x, y, w, s(26)).within(monitor.expand(-3));
        g.round(badge, s(6), PANEL);
        g.text(badge, &title, s(13), WHITE, true);
        if let Some(b) = bar {
            b.draw(g, e, hover, monitor)
        }
    } else if !e.dragging() {
        let mid = monitor.center();
        let r = rect(mid.x - s(288), monitor.y + s(32), s(576), s(48));
        g.round(r.expand(1), s(13), 0xff505561);
        g.round(r, s(12), PANEL);
        let logo = pt(r.x + s(26), r.center().y);
        for x in [-1, 1] {
            for y in [-1, 1] {
                g.line(
                    &[
                        pt(logo.x + s(4 * x), logo.y + s(9 * y)),
                        pt(logo.x + s(9 * x), logo.y + s(9 * y)),
                        pt(logo.x + s(9 * x), logo.y + s(4 * y)),
                    ],
                    MINT,
                    2. * scale,
                )
            }
        }
        g.dot(logo, s(3), MINT);
        g.text(
            rect(r.x + s(42), r.y, s(162), r.h),
            "Drag to select an area",
            s(14),
            WHITE,
            true,
        );
        g.fill(rect(r.x + s(217), r.y + s(14), 1, s(20)), 0xff454c59);
        g.text(
            rect(r.x + s(224), r.y, s(342), r.h),
            "I   Color picker     M   Zoom     Ctrl+A   All     Esc   Exit",
            s(12),
            0xffbcc6d6,
            true,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
