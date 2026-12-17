#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
}
pub fn pt(x: i32, y: i32) -> Pt {
    Pt { x, y }
}

/// Physical pixel bounds, with exclusive right and bottom edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    pub fn between(a: Pt, b: Pt) -> Self {
        rect(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn has(self, p: Pt) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }
    pub fn union(self, other: Area) -> Area {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        rect(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }
    // Parts of a previous frame outside the new selection.
    pub fn outside(self, crop: Area) -> [Area; 4] {
        let x = crop.x.clamp(self.x, self.right());
        let y = crop.y.clamp(self.y, self.bottom());
        let right = crop.right().clamp(self.x, self.right());
        let bottom = crop.bottom().clamp(self.y, self.bottom());
        [
            rect(self.x, self.y, self.w, y - self.y),
            rect(self.x, bottom, self.w, self.bottom() - bottom),
            rect(self.x, y, x - self.x, bottom - y),
            rect(right, y, self.right() - right, bottom - y),
        ]
    }
    pub fn expand(self, n: i32) -> Self {
        rect(self.x - n, self.y - n, self.w + 2 * n, self.h + 2 * n)
    }
    pub fn center(self) -> Pt {
        pt(self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn within(self, bounds: Area) -> Self {
        Self {
            x: self
                .x
                .clamp(bounds.x, (bounds.right() - self.w).max(bounds.x)),
            y: self
                .y
                .clamp(bounds.y, (bounds.bottom() - self.h).max(bounds.y)),
            ..self
        }
    }
    pub fn handles(self) -> [(Pt, i32, i32); 8] {
        let (l, t, r, b, c) = (self.x, self.y, self.right(), self.bottom(), self.center());
        [
            (pt(l, t), -1, -1),
            (pt(r, t), 1, -1),
            (pt(r, b), 1, 1),
            (pt(l, b), -1, 1),
            (pt(c.x, t), 0, -1),
            (pt(r, c.y), 1, 0),
            (pt(c.x, b), 0, 1),
            (pt(l, c.y), -1, 0),
        ]
    }
    pub fn edge(self, p: Pt, radius: i32) -> Option<(i32, i32)> {
        if !self.expand(radius + 1).has(p) {
            return None;
        }
        let axis = |v: i32, start: i32, end: i32| {
            let (a, b) = ((v - start).abs(), (v - end).abs());
            if a.min(b) > radius
                || (end - start < radius * 3 && a.min(b) > 1 && v > start && v < end)
            {
                0
            } else if a <= b {
                -1
            } else {
                1
            }
        };
        let d = (
            axis(p.x, self.x, self.right()),
            axis(p.y, self.y, self.bottom()),
        );
        (d != (0, 0)).then_some(d)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Pen,
    Line,
    Arrow,
    Box,
    Highlight,
    Text,
    Blur,
    Pixelate,
    Redact,
    Ellipse,
    Number,
}
#[derive(Debug)]
pub struct Mark {
    pub tool: Tool,
    pub color: u32,
    pub width: i32,
    pub path: Vec<Pt>,
    pub text: String,
}
#[derive(Clone, Copy, Debug)]
enum Drag {
    Select(Pt, Option<Area>),
    Move(Pt, Area),
    Resize(Area, i32, i32),
    Draw,
}

pub const COLORS: [u32; 10] = [
    0xffff465c, 0xffff8b31, 0xffffd43b, 0xff28d681, 0xff24d3ee, 0xff3386ff, 0xff9866ff, 0xffff63bb,
    0xffffffff, 0xff11131b,
];
pub struct Editor {
    pub bounds: Area,
    pub crop: Option<Area>,
    pub tool: Tool,
    pub color: u32,
    pub highlight: u32,
    pub width: i32,
    pub marks: Vec<Mark>,
    pub redo: Vec<Mark>,
    pub draft: Option<Mark>,
    drag: Option<Drag>,
}
impl Editor {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            bounds: rect(0, 0, w, h),
            crop: None,
            tool: Tool::Move,
            color: COLORS[0],
            highlight: COLORS[2],
            width: 3,
            marks: vec![],
            redo: vec![],
            draft: None,
            drag: None,
        }
    }
    pub fn color(&self) -> u32 {
        if self.tool == Tool::Highlight {
            self.highlight
        } else {
            self.color
        }
    }
    pub fn set_color(&mut self, c: u32) {
        if self.tool == Tool::Highlight {
            self.highlight = c
        } else {
            self.color = c
        }
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn adjusting(&self) -> bool {
        matches!(
            self.drag,
            Some(Drag::Resize(..) | Drag::Move(..) | Drag::Select(..))
        )
    }
    pub fn typing(&self) -> bool {
        self.draft.as_ref().is_some_and(|m| m.tool == Tool::Text)
    }
    pub fn commit(&mut self) {
        if let Some(m) = self.draft.take() {
            if m.tool != Tool::Text || !m.text.trim().is_empty() {
                self.marks.push(m);
                self.redo.clear()
            }
        }
    }
    pub fn undo(&mut self) {
        self.commit();
        if let Some(m) = self.marks.pop() {
            self.redo.push(m)
        }
    }
    pub fn redo(&mut self) {
        self.commit();
        if let Some(m) = self.redo.pop() {
            self.marks.push(m)
        }
    }
    pub fn all(&mut self) {
        self.commit();
        self.crop = Some(self.bounds)
    }
    pub fn start(&mut self, p: Pt, radius: i32, space: bool) {
        self.commit();
        if let Some(c) = self.crop {
            if let Some((x, y)) = c.edge(p, radius) {
                self.drag = Some(Drag::Resize(c, x, y));
                return;
            }
            if c.has(p) {
                if space || self.tool == Tool::Move {
                    self.drag = Some(Drag::Move(p, c));
                    return;
                }
                self.draft = Some(Mark {
                    tool: self.tool,
                    color: self.color(),
                    width: self.width,
                    path: vec![p],
                    text: if self.tool == Tool::Number {
                        let next = 1 + self.marks.iter().filter(|m| m.tool == Tool::Number).count();
                        next.to_string()
                    } else {
                        String::new()
                    },
                });
                if self.tool != Tool::Text {
                    self.drag = Some(Drag::Draw)
                }
                return;
            }
        }
        self.drag = Some(Drag::Select(p, self.crop.take()));
    }
    pub fn motion(&mut self, mut p: Pt, shift: bool) {
        // Let the last pixel on a display reach the exclusive capture boundary.
        if p.x >= self.bounds.w - 1 {
            p.x = self.bounds.w
        }
        if p.y >= self.bounds.h - 1 {
            p.y = self.bounds.h
        }
        p.x = p.x.max(0);
        p.y = p.y.max(0);
        match self.drag {
            Some(Drag::Select(a, _)) => {
                let c = Area::between(a, p);
                self.crop = (c.w > 0 && c.h > 0).then_some(c)
            }
            Some(Drag::Move(a, c)) => {
                self.crop =
                    Some(rect(c.x + p.x - a.x, c.y + p.y - a.y, c.w, c.h).within(self.bounds))
            }
            Some(Drag::Resize(c, x, y)) => {
                let mut a = pt(c.x, c.y);
                let mut b = pt(c.right(), c.bottom());
                if x < 0 {
                    a.x = p.x.min(b.x - 1)
                } else if x > 0 {
                    b.x = p.x.max(a.x + 1)
                }
                if y < 0 {
                    a.y = p.y.min(b.y - 1)
                } else if y > 0 {
                    b.y = p.y.max(a.y + 1)
                }
                self.crop = Some(Area::between(a, b))
            }
            Some(Drag::Draw) => {
                let m = self.draft.as_mut().unwrap();
                let a = m.path[0];
                if m.tool == Tool::Number {
                    m.path[0] = p;
                } else if matches!(m.tool, Tool::Pen | Tool::Highlight) && !shift {
                    if m.path.last() != Some(&p) {
                        m.path.push(p)
                    }
                } else {
                    if shift {
                        let (dx, dy) = (p.x - a.x, p.y - a.y);
                        if matches!(
                            m.tool,
                            Tool::Box | Tool::Ellipse | Tool::Blur | Tool::Redact | Tool::Pixelate
                        ) {
                            let n = dx.abs().max(dy.abs());
                            p = pt(
                                a.x + if dx < 0 { -n } else { n },
                                a.y + if dy < 0 { -n } else { n },
                            )
                        } else if dx.abs() > dy.abs() * 2 {
                            p.y = a.y
                        } else if dy.abs() > dx.abs() * 2 {
                            p.x = a.x
                        } else {
                            let n = dx.abs().max(dy.abs());
                            p = pt(a.x + n * dx.signum(), a.y + n * dy.signum())
                        }
                    }
                    m.path.truncate(1);
                    m.path.push(p)
                }
            }
            None => (),
        }
    }
    pub fn finish(&mut self, p: Pt, shift: bool) -> bool {
        let mut fresh = false;
        self.motion(p, shift);
        if matches!(self.drag, Some(Drag::Draw)) {
            self.commit()
        }
        if let Some(Drag::Select(_, previous)) = self.drag {
            if self.crop.is_some() {
                fresh = true;
                self.marks.clear();
                self.redo.clear();
                self.tool = Tool::Move;
            } else {
                // An outside click alone must not lose the current selection.
                self.crop = previous;
            }
        }
        self.drag = None;
        fresh
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outside_click_keeps_crop_and_marks() {
        let mut e = Editor::new(400, 400);
        let c = Some(rect(40, 40, 100, 100));
        e.crop = c;
        e.tool = Tool::Line;
        e.start(pt(70, 70), 5, false);
        e.finish(pt(100, 110), false);
        e.start(pt(15, 20), 5, false);
        e.finish(pt(15, 20), false);
        assert_eq!(e.crop, c);
        assert_eq!(e.marks.len(), 1);
    }
    #[test]
    fn reverse_selection_and_move_clamp() {
        let mut e = Editor::new(800, 600);
        e.start(pt(500, 400), 4, false);
        e.finish(pt(100, 100), false);
        assert_eq!(e.crop, Some(rect(100, 100, 400, 300)));
        e.start(pt(300, 200), 4, false);
        e.finish(pt(700, 599), false);
        assert_eq!(e.crop, Some(rect(400, 300, 400, 300)));
    }
    #[test]
    fn resize_all_handles() {
        for (p, x, y) in rect(100, 100, 200, 200).handles() {
            let mut e = Editor::new(800, 600);
            e.crop = Some(rect(100, 100, 200, 200));
            e.start(p, 4, false);
            e.finish(pt(p.x + x * 10, p.y + y * 10), false);
            let c = e.crop.unwrap();
            assert_eq!((c.w, c.h), (200 + x.abs() * 10, 200 + y.abs() * 10))
        }
    }
    #[test]
    fn undo_and_branch() {
        let mut e = Editor::new(800, 600);
        e.all();
        e.tool = Tool::Line;
        e.start(pt(20, 20), 4, false);
        e.finish(pt(50, 24), true);
        assert_eq!(e.marks[0].path[1], pt(50, 20));
        e.undo();
        e.redo();
        assert_eq!(e.marks.len(), 1);
        e.undo();
        e.tool = Tool::Text;
        e.start(pt(80, 80), 4, false);
        e.draft.as_mut().unwrap().text.push('é');
        e.commit();
        assert!(e.redo.is_empty())
    }
}
