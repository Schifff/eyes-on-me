//! The letter she writes you about your day. It fills while she talks: her remarks, a heart that shows how good
//! you were, a stamp, and what she wants from you next. No Windows calls here, so it can be looked at without a screen.

use crate::day::{Day, Grade};
use crate::draw::{fill, heart, stroke, Align, Font, Label};
use tiny_skia::*;

pub const SIZE: (f32, f32) = (440.0, 640.0);
const ROW_MS: u64 = 900;
const FILL_MS: u64 = 1_400;
const STAMP_MS: u64 = 220;

const RED: u32 = 0xd9304f;
const PLUM: u32 = 0x3a1f3d;
const HEART: (f32, f32) = (128.0, 362.0);
const STAMP: [f32; 4] = [226.0, 392.0, 412.0, 446.0];
const STAMP_TURN: f32 = -11.0;

/// How much of the letter is there already.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub rows: usize,
    /// How far the heart has filled, 0 to 1.
    pub filled: f32,
    /// The stamp comes down from above: its size, 1 once it is on the paper.
    pub stamp: Option<f32>,
    pub closing: bool,
}

impl Step {
    /// `verdict_for`: milliseconds since she began to say what she thinks of your day.
    pub fn at(rows: usize, shown_for: u64, verdict_for: Option<u64>, closing: bool) -> Step {
        Step {
            rows: if verdict_for.is_some() { rows } else { rows.min((shown_for / ROW_MS) as usize) },
            filled: verdict_for.map_or(0.0, |ms| (ms as f32 / FILL_MS as f32).min(1.0)),
            stamp: verdict_for.and_then(|ms| ms.checked_sub(FILL_MS)).map(|ms| 2.2 - 1.2 * (ms as f32 / STAMP_MS as f32).min(1.0)),
            closing,
        }
    }
}

/// All texts of one letter.
pub struct Letter {
    grade: Grade,
    level: f32,
    date: String,
    rows: Vec<(String, &'static str, bool)>,
    percent: String,
}

impl Letter {
    pub fn new(day: &Day) -> Letter {
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let month = MONTHS[(day.date / 100 % 100).clamp(1, 12) as usize - 1];
        let level = day.level();
        Letter { grade: day.grade(), level, date: format!("{} {month}. Sit still while I read you this.", day.date % 100), rows: day.rows(), percent: format!("good boy level: {level:.0} %") }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row_top(&self, i: usize) -> f32 {
        102.0 + i as f32 * 200.0 / self.rows.len() as f32
    }

    pub fn labels(&self, step: Step) -> Vec<Label<'_>> {
        let label = |text, area, size, rgb, font, turn| Label { text, area, size, rgb, font, align: Align::Middle, turn };
        let mut all = vec![label("To my sweet boy", [28.0, 28.0, 412.0, 72.0], 25.0, RED, Font::Pen, 0.0), label(&self.date, [28.0, 70.0, 412.0, 92.0], 11.5, 0x8d6b86, Font::Note, 0.0)];
        for (i, (fact, note, _)) in self.rows.iter().enumerate().take(step.rows) {
            let top = self.row_top(i);
            all.push(Label { align: Align::Left, ..label(fact, [62.0, top - 2.0, 412.0, top + 26.0], 16.0, PLUM, Font::NoteBold, 0.0) });
            all.push(Label { align: Align::Left, ..label(note, [62.0, top + 24.0, 412.0, top + 46.0], 13.0, RED, Font::Pen, 0.0) });
        }
        if step.filled > 0.0 {
            all.push(label(&self.percent, [28.0, 478.0, 228.0, 500.0], 12.5, PLUM, Font::NoteBold, 0.0));
        }
        if let Some(size) = step.stamp {
            all.push(label(self.grade.stamp(), STAMP, 19.0 * size, RED, Font::Bold, STAMP_TURN));
        }
        if step.closing {
            all.push(label(self.grade.wish(), [32.0, 508.0, 408.0, 562.0], 15.0, PLUM, Font::Pen, 0.0));
            all.push(Label { align: Align::Left, ..label("Your girl. And you're mine.", [40.0, 574.0, 300.0, 604.0], 15.0, RED, Font::Pen, -3.0) });
        }
        all
    }

    pub fn paint(&self, map: &mut Pixmap, scale: f32, step: Step) {
        let at = Transform::from_scale(scale, scale);
        paper(map, at);
        for (i, row) in self.rows.iter().enumerate().take(step.rows) {
            let place = at.pre_translate(45.0, self.row_top(i) + 6.0).pre_scale(0.85, 0.85);
            if let Some(small) = heart() {
                if row.2 {
                    fill(map, &small, 0xff8aa3, RED, place);
                }
                stroke(map, &small, RED, 1.6, place);
            }
        }
        if step.filled > 0.0 {
            self.big_heart(map, at, step.filled);
        }
        if let Some(size) = step.stamp {
            let [left, top, right, bottom] = STAMP;
            let place = at.pre_translate((left + right) / 2.0, (top + bottom) / 2.0).pre_concat(Transform::from_rotate(STAMP_TURN)).pre_scale(size, size);
            let (w, h) = (right - left, bottom - top);
            for (inset, width) in [(3.0, 3.2), (9.0, 1.2)] {
                if let Some(frame) = Rect::from_xywh(inset - w / 2.0, inset - h / 2.0, w - 2.0 * inset, h - 2.0 * inset).map(PathBuilder::from_rect) {
                    stroke(map, &frame, RED, width, place);
                }
            }
        }
        if step.closing {
            kiss(map, at.pre_translate(358.0, 586.0).pre_concat(Transform::from_rotate(-16.0)).pre_scale(1.15, 1.15));
        }
    }

    /// Fills from below like a glass.
    fn big_heart(&self, map: &mut Pixmap, at: Transform, filled: f32) {
        const TIMES: f32 = 6.0;
        let Some(shape) = heart() else { return };
        let place = at.pre_translate(HEART.0, HEART.1).pre_scale(TIMES, TIMES);
        fill(map, &shape, 0xffffff, 0xffe9ee, place);
        let bounds = shape.bounds();
        let empty = (1.0 - self.level / 100.0 * filled * (2.0 - filled)).clamp(0.0, 1.0);
        let stops = [(0.0, 0x00d9304f_u32), (empty, 0x00d9304f), (empty, 0xffff7f9b), (1.0, 0xffc81e45)];
        let stops = stops.into_iter().map(|(p, c)| GradientStop::new(p, Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8))).collect();
        if let Some(shader) = LinearGradient::new(Point::from_xy(0.0, bounds.top()), Point::from_xy(0.0, bounds.bottom()), stops, SpreadMode::Pad, Transform::identity()) {
            if self.level > 0.0 {
                map.fill_path(&shape, &Paint { shader, anti_alias: true, ..Paint::default() }, FillRule::Winding, place, None);
            }
        }
        stroke(map, &shape, PLUM, 0.5, place);
        if self.grade == Grade::Star && filled >= 1.0 {
            let mut b = PathBuilder::new();
            b.move_to(-26.0, 0.0);
            for (x, y) in [(-31.0, -27.0), (-14.0, -13.0), (0.0, -34.0), (14.0, -13.0), (31.0, -27.0), (26.0, 0.0)] {
                b.line_to(x, y);
            }
            b.close();
            if let Some(crown) = b.finish() {
                let place = at.pre_translate(HEART.0 + 42.0, HEART.1 - 8.0).pre_concat(Transform::from_rotate(17.0));
                fill(map, &crown, 0xffe27a, 0xf0a92e, place);
                stroke(map, &crown, PLUM, 2.0, place);
            }
        }
    }
}

/// Rose paper with black lace around it.
fn paper(map: &mut Pixmap, at: Transform) {
    let (w, h) = SIZE;
    let (mut lace, mut holes) = (PathBuilder::new(), PathBuilder::new());
    let steps = |length: f32| {
        let n = ((length - 26.0) / 23.0).round();
        (0..=n as u32).map(move |i| 13.0 + (length - 26.0) * i as f32 / n)
    };
    let edge = steps(w).flat_map(|x| [(x, 13.0), (x, h - 13.0)]).chain(steps(h).flat_map(|y| [(13.0, y), (w - 13.0, y)]));
    for (x, y) in edge {
        lace.push_circle(x, y, 12.5);
        holes.push_circle(x + (w / 2.0 - x).signum() * if x == 13.0 || x == w - 13.0 { -5.0 } else { 0.0 }, y + (h / 2.0 - y).signum() * if y == 13.0 || y == h - 13.0 { -5.0 } else { 0.0 }, 2.6);
    }
    if let (Some(lace), Some(holes)) = (lace.finish(), holes.finish()) {
        fill(map, &lace, 0x2a1a2c, 0x2a1a2c, at);
        fill(map, &holes, 0xffc2cf, 0xffc2cf, at);
    }
    for (inset, line) in [(15.0, None), (22.0, Some(0xf2a3b5))] {
        let Some(sheet) = Rect::from_xywh(inset, inset, w - 2.0 * inset, h - 2.0 * inset).map(PathBuilder::from_rect) else { return };
        match line {
            Some(rgb) => stroke(map, &sheet, rgb, 1.0, at),
            None => fill(map, &sheet, 0xfff8f6, 0xffe1e8, at),
        }
    }
}

/// Lipstick on the paper.
fn kiss(map: &mut Pixmap, at: Transform) {
    let mut b = PathBuilder::new();
    b.move_to(-30.0, 0.0);
    b.cubic_to(-20.0, -10.0, -10.0, -18.0, -5.0, -14.0);
    b.quad_to(0.0, -10.0, 5.0, -14.0);
    b.cubic_to(10.0, -18.0, 20.0, -10.0, 30.0, 0.0);
    b.cubic_to(15.0, -4.0, 8.0, -1.0, 0.0, -1.0);
    b.cubic_to(-8.0, -1.0, -15.0, -4.0, -30.0, 0.0);
    b.close();
    b.move_to(-27.0, 3.0);
    b.cubic_to(-12.0, 2.0, -6.0, 4.0, 0.0, 4.0);
    b.cubic_to(6.0, 4.0, 12.0, 2.0, 27.0, 3.0);
    b.cubic_to(16.0, 19.0, -16.0, 19.0, -27.0, 3.0);
    b.close();
    if let Some(lips) = b.finish() {
        fill(map, &lips, 0xd42a4f, 0xb81c40, at);
    }
    let mut b = PathBuilder::new();
    for (x, top, bottom) in [(-17.0, -8.0, -4.0), (-9.0, -13.0, -4.0), (8.0, -12.0, -5.0), (16.0, -8.0, -4.0), (-15.0, 6.0, 11.0), (-6.0, 6.0, 14.0), (3.0, 7.0, 14.0), (12.0, 6.0, 12.0)] {
        b.move_to(x, top);
        b.line_to(x * 0.93, bottom);
    }
    if let Some(gaps) = b.finish() {
        stroke(map, &gaps, 0xffd3dc, 1.1, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_step_by_step() {
        assert_eq!(Step::at(4, 0, None, false), Step { rows: 0, filled: 0.0, stamp: None, closing: false });
        assert_eq!(Step::at(4, 1_900, None, false).rows, 2);
        assert_eq!(Step::at(3, 60_000, None, false).rows, 3);
        let early = Step::at(4, 100, Some(700), false);
        assert!(early.rows == 4 && early.filled == 0.5 && early.stamp.is_none());
        assert_eq!(Step::at(4, 100, Some(FILL_MS), false).stamp, Some(2.2));
        assert!((Step::at(4, 100, Some(99_999), true).stamp.unwrap() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn is_solid_where_it_is_written_on() {
        let letter = Letter::new(&Day { date: 20261228, worked: 24_000, sprints: 1, ..Day::default() });
        let step = Step::at(4, 0, Some(99_999), true);
        let mut map = Pixmap::new(SIZE.0 as u32, SIZE.1 as u32).unwrap();
        letter.paint(&mut map, 1.0, step);
        for l in letter.labels(step) {
            let [left, top, right, bottom] = l.area.map(|v| v as u32);
            assert!((left..right).all(|x| (top..bottom).all(|y| map.pixel(x, y).unwrap().alpha() == 255)), "{}", l.text);
        }
    }
}
