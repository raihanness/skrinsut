//! In-place pixel editor. Only Apply changes the actual selection.
use crate::{dialog::*, editor::*, graphics::Canvas};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Dimensions {
    values: [String; 2],
    focus: usize,
    replace: bool,
}

pub enum Result {
    Editing,
    Cancel,
    Apply(Area),
}

impl Dimensions {
    pub fn new(c: Area) -> Self {
        Self {
            values: [c.w.to_string(), c.h.to_string()],
            focus: 0,
            replace: true,
        }
    }
    fn select(&mut self, i: usize) {
        self.focus = i;
        self.replace = true;
    }
    fn apply(&self, c: Area, b: Area) -> Result {
        let Ok(w) = self.values[0].parse::<i32>() else {
            return Result::Editing;
        };
        let Ok(h) = self.values[1].parse::<i32>() else {
            return Result::Editing;
        };
        if (1..=b.w).contains(&w) && (1..=b.h).contains(&h) {
            Result::Apply(rect(c.x, c.y, w, h).within(b))
        } else {
            Result::Editing
        }
    }
    pub fn key(&mut self, k: u16, c: Area, b: Area) -> Result {
        match k {
            VK_ESCAPE => return Result::Cancel,
            VK_RETURN => return self.apply(c, b),
            VK_TAB => self.select(1 - self.focus),
            VK_X | VK_RIGHT => self.select(1),
            VK_LEFT => self.select(0),
            VK_BACK | VK_DELETE => {
                if self.replace || k == VK_DELETE {
                    self.values[self.focus].clear();
                } else {
                    self.values[self.focus].pop();
                }
                self.replace = false;
            }
            VK_0..=VK_9 | VK_NUMPAD0..=VK_NUMPAD9 => {
                let digit = if k >= VK_NUMPAD0 {
                    k - VK_NUMPAD0
                } else {
                    k - VK_0
                };
                let field = &mut self.values[self.focus];
                if self.replace {
                    field.clear();
                }
                if field.len() < 6 {
                    field.push((b'0' + digit as u8) as char);
                }
                self.replace = false;
            }
            _ => {}
        }
        Result::Editing
    }

    fn layout(c: Area, mon: Area, dpi: f32) -> (Area, [Area; 3], f32) {
        let scale = dpi.min((mon.w - 16) as f32 / 286.);
        let s = |v: i32| (v as f32 * scale).round() as i32;
        let badge = crate::ui::badge(c, mon, dpi);
        let panel = rect(badge.x, badge.y, s(286), s(78)).within(mon.expand(-s(8)));
        let fields = [(10, 82), (112, 82), (204, 72)]
            .map(|(x, w)| rect(panel.x + s(x), panel.y + s(10), s(w), s(32)));
        (panel, fields, scale)
    }
    pub fn click(&mut self, p: Pt, c: Area, b: Area, mon: Area, dpi: f32) -> Result {
        let (panel, fields, _) = Self::layout(c, mon, dpi);
        match fields.iter().position(|r| r.has(p)) {
            Some(2) => return self.apply(c, b),
            Some(i) => self.select(i),
            None if !panel.has(p) => return Result::Cancel,
            None => {}
        }
        Result::Editing
    }
    pub fn draw(&self, g: &Canvas, c: Area, b: Area, mon: Area, dpi: f32) {
        let (panel, fields, scale) = Self::layout(c, mon, dpi);
        let s = |v: i32| (v as f32 * scale).round() as i32;
        g.round(panel, s(10), BACK);
        g.stroke_round(panel, s(10), BORDER_ACTIVE, scale);
        for (i, &r) in fields[..2].iter().enumerate() {
            let focus = i == self.focus;
            g.round(
                r,
                s(6),
                if focus && self.replace {
                    RAISED_DOWN
                } else {
                    WELL
                },
            );
            g.stroke_round(r, s(6), if focus { INK } else { BORDER_ACTIVE }, scale);
            let mut label = self.values[i].clone();
            if focus && !self.replace {
                label.push('|');
            }
            g.ui_text(r, &label, s(14), INK, true, 1);
        }
        g.ui_text(
            rect(fields[0].right(), fields[0].y, s(20), fields[0].h),
            "×",
            s(14),
            SECONDARY,
            false,
            1,
        );
        let valid = matches!(self.apply(c, b), Result::Apply(_));
        let msg = if valid {
            "Tab to switch   ·   Enter to apply   ·   Esc to cancel".to_owned()
        } else {
            format!("Enter 1–{} × 1–{} px", b.w, b.h)
        };
        g.round(fields[2], s(6), if valid { PRIMARY } else { RAISED });
        g.ui_text(
            fields[2],
            "Apply",
            s(13),
            if valid { PRIMARY_INK } else { SECONDARY },
            true,
            1,
        );
        g.ui_text(
            rect(panel.x, panel.y + s(46), panel.w, s(24)),
            &msg,
            s(11),
            if valid { SECONDARY } else { WARN },
            false,
            1,
        );
    }
}
