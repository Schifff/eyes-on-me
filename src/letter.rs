//! The letter she writes you about your day. It fills while she talks: her remarks, a heart that shows how good
//! you were, a stamp, and what she wants from you next. No Windows calls here, so it can be looked at without a screen.

use crate::day::{Day, Grade, Part};
use crate::draw::{fill, heart as heart_small, stroke, Align, Font, Label};
use std::f32::consts::PI;
use tiny_skia::*;

pub const SIZE: (f32, f32) = (440.0, 680.0);
const FILL_MS: u64 = 1_400;
const STAMP_MS: u64 = 220;

const RED: u32 = 0xd9304f;
const PLUM: u32 = 0x3a1f3d;
/// The middle of the big heart.
pub const HEART: (f32, f32) = (124.0, 390.0);
const STAMP: [f32; 4] = [236.0, 372.0, 416.0, 424.0];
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
    /// Since the heart appeared, for its beating.
    pub seconds: f32,
}

impl Step {
    /// `verdict_for`: milliseconds since she began to say what she thinks of your day.
    pub fn at(rows: usize, part: Part, verdict_for: u64) -> Step {
        let judged = part >= Part::Verdict;
        Step {
            rows: match part {
                Part::Opening => 0,
                Part::Row(i) => i + 1,
                _ => rows,
            },
            filled: if judged { (verdict_for as f32 / FILL_MS as f32).min(1.0) } else { 0.0 },
            stamp: verdict_for.checked_sub(FILL_MS).filter(|_| judged).map(|ms| 2.2 - 1.2 * (ms as f32 / STAMP_MS as f32).min(1.0)),
            closing: part == Part::Closing,
            seconds: if judged { verdict_for as f32 / 1000.0 } else { 0.0 },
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
    verdict: &'static str,
}

impl Letter {
    pub fn new(day: &Day) -> Letter {
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let month = MONTHS[(day.date / 100 % 100).clamp(1, 12) as usize - 1];
        let level = day.level();
        Letter { grade: day.grade(), level, date: format!("{} {month}. Sit still while I read you this.", day.date % 100), rows: day.rows(), percent: match level.round() as u32 {
                0 => "100% missed by me".to_string(),
                100 => "100% good boy. Suspicious.".to_string(),
                l => format!("{l}% good boy, {}% trouble", 100 - l),
            },
            verdict: day.verdict(),
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_top(&self, i: usize) -> f32 {
        102.0 + i as f32 * 196.0 / self.rows.len() as f32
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
            all.push(label(&self.percent, [28.0, 474.0, 246.0, 496.0], 12.0, PLUM, Font::NoteBold, 0.0));
            all.push(label(self.verdict, [32.0, 498.0, 408.0, 550.0], 14.5, RED, Font::Pen, 0.0));
        }
        if let Some(size) = step.stamp {
            all.push(label(self.grade.stamp(), STAMP, 18.0 * size, RED, Font::Bold, STAMP_TURN));
        }
        if step.closing {
            all.push(label(self.grade.wish(), [32.0, 552.0, 408.0, 604.0], 14.5, PLUM, Font::Pen, 0.0));
            all.push(Label { align: Align::Left, ..label("Your girl. And you're mine.", [40.0, 616.0, 300.0, 646.0], 15.0, RED, Font::Pen, -3.0) });
        }
        all
    }

    pub fn paint(&self, map: &mut Pixmap, scale: f32, step: Step) {
        let at = Transform::from_scale(scale, scale);
        paper(map, at);
        for (i, row) in self.rows.iter().enumerate().take(step.rows) {
            let place = at.pre_translate(45.0, self.row_top(i) + 6.0).pre_scale(0.85, 0.85);
            if let Some(small) = heart_small() {
                if row.2 {
                    fill(map, &small, 0xff8aa3, RED, place);
                }
                stroke(map, &small, RED, 1.6, place);
            }
        }
        if step.filled > 0.0 {
            self.big_heart(map, at, step);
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
            kiss(map, at.pre_translate(362.0, 626.0).pre_concat(Transform::from_rotate(-16.0)).pre_scale(1.05, 1.05));
        }
    }

    /// A cheeky little devil of a heart. It fills like a glass, beats, and looks the way she feels about your day.
    fn big_heart(&self, map: &mut Pixmap, at: Transform, step: Step) {
        let t = step.seconds;
        // Two quick beats, then a pause
        let beat = |t: f32| (-((t % 1.1 - 0.12) / 0.07).powi(2)).exp() + 0.6 * (-((t % 1.1 - 0.36) / 0.08).powi(2)).exp();
        let size = 4.2 * (1.0 + 0.045 * beat(t)) * step.filled.min(0.25) * 4.0;
        let tilt = (t * 1.7).sin() * 3.0;
        let place = at.pre_translate(HEART.0, HEART.1).pre_concat(Transform::from_rotate(tilt)).pre_scale(size, size);
        let line = |map: &mut Pixmap, rgb: u32, width: f32, draw: &dyn Fn(&mut PathBuilder)| {
            let mut b = PathBuilder::new();
            draw(&mut b);
            if let Some(path) = b.finish() {
                stroke(map, &path, rgb, width, place);
            }
        };
        let shape = |map: &mut Pixmap, top: u32, bottom: u32, draw: &dyn Fn(&mut PathBuilder)| {
            let mut b = PathBuilder::new();
            draw(&mut b);
            if let Some(path) = b.finish() {
                fill(map, &path, top, bottom, place);
            }
        };

        // Tail and horns behind it
        let wag = (t * 4.0).sin() * 2.0;
        let tip = (22.0 + wag * 0.3, 9.5 + wag);
        line(map, PLUM, 1.3, &|b| {
            b.move_to(6.0, 13.0);
            b.cubic_to(11.0, 19.0, 22.0, 19.0, tip.0, tip.1);
        });
        shape(map, RED, 0xa8153a, &|b| {
            b.move_to(tip.0, tip.1 - 4.4);
            b.line_to(tip.0 + 3.0, tip.1 + 1.6);
            b.quad_to(tip.0, tip.1 - 0.6, tip.0 - 3.0, tip.1 + 1.6);
            b.close();
        });
        for side in [-1.0, 1.0] {
            let horn = |b: &mut PathBuilder| {
                b.move_to(side * 6.5, -11.0);
                b.quad_to(side * 9.0, -16.0, side * 15.0, -20.0);
                b.quad_to(side * 16.0, -13.0, side * 13.0, -9.0);
                b.close();
            };
            shape(map, 0x6b3a63, PLUM, &horn);
            line(map, PLUM, 0.8, &horn);
        }

        let mut b = PathBuilder::new();
        b.move_to(0.0, -7.0);
        b.cubic_to(-4.0, -16.0, -19.0, -15.0, -18.5, -2.0);
        b.cubic_to(-18.0, 8.0, -6.0, 14.0, -1.5, 17.5);
        b.quad_to(0.0, 18.6, 1.5, 17.5);
        b.cubic_to(6.0, 14.0, 18.0, 8.0, 18.5, -2.0);
        b.cubic_to(19.0, -15.0, 4.0, -16.0, 0.0, -7.0);
        b.close();
        let Some(heart) = b.finish() else { return };
        fill(map, &heart, 0xffffff, 0xffe3ea, place);
        // What is in it moves a little, like in a glass that was just put down.
        if let Some(mut inside) = Mask::new(map.width(), map.height()).filter(|_| self.level > 0.0) {
            inside.fill_path(&heart, FillRule::Winding, true, place);
            let level = 18.0 - 32.0 * self.level / 100.0 * step.filled * (2.0 - step.filled);
            let high = 0.5 + 1.6 * (-t * 0.5).exp();
            let mut b = PathBuilder::new();
            b.move_to(-20.0, 20.0);
            for i in 0..=20 {
                let x = i as f32 * 2.0 - 20.0;
                b.line_to(x, level + high * (x * 0.35 + t * 5.0).sin());
            }
            b.line_to(20.0, 20.0);
            b.close();
            if let Some(path) = b.finish() {
                let (from, to) = (Point::from_xy(0.0, -14.0), Point::from_xy(0.0, 18.0));
                let stops = vec![GradientStop::new(0.0, Color::from_rgba8(255, 133, 162, 255)), GradientStop::new(1.0, Color::from_rgba8(214, 34, 84, 255))];
                if let Some(shader) = LinearGradient::new(from, to, stops, SpreadMode::Pad, Transform::identity()) {
                    map.fill_path(&path, &Paint { shader, anti_alias: true, ..Paint::default() }, FillRule::Winding, place, Some(&inside));
                }
            }
        }
        line(map, 0xffffff, 1.7, &|b| {
            b.move_to(-14.5, -5.0);
            b.quad_to(-14.0, -9.5, -10.0, -10.5);
        });
        stroke(map, &heart, PLUM, 0.9, place);

        self.heart_face(map, place, t);

        // Little hearts escape from a happy one.
        if self.grade >= Grade::B && step.filled >= 1.0 {
            for i in 0..4 {
                let way = (t * 0.45 + i as f32 * 0.25) % 1.0;
                let size = 0.75 * (way * PI).sin();
                let x = HEART.0 + 94.0 + i as f32 * 18.0 + (way * 7.0 + i as f32).sin() * 6.0;
                if let Some(small) = heart_small() {
                    fill(map, &small, 0xff9db3, RED, at.pre_translate(x, HEART.1 - 14.0 - way * 56.0).pre_scale(size, size));
                }
            }
        }
        if self.grade == Grade::Star && step.filled >= 1.0 {
            let mut b = PathBuilder::new();
            b.move_to(-26.0, 0.0);
            for (x, y) in [(-31.0, -27.0), (-14.0, -13.0), (0.0, -34.0), (14.0, -13.0), (31.0, -27.0), (26.0, 0.0)] {
                b.line_to(x, y);
            }
            b.close();
            if let Some(crown) = b.finish() {
                let place = at.pre_translate(HEART.0, HEART.1 - 42.0 - 5.0 * beat(t)).pre_concat(Transform::from_rotate(tilt * 1.6)).pre_scale(0.85, 0.85);
                fill(map, &crown, 0xffe27a, 0xf0a92e, place);
                stroke(map, &crown, PLUM, 2.2, place);
            }
        }
    }

    fn heart_face(&self, map: &mut Pixmap, place: Transform, t: f32) {
        // Every line of the face: a start and curves from there
        let mut draw = |rgb: u32, width: f32, filled: bool, from: (f32, f32), curves: &[[f32; 4]]| {
            let mut b = PathBuilder::new();
            b.move_to(from.0, from.1);
            curves.iter().for_each(|c| b.quad_to(c[0], c[1], c[2], c[3]));
            if let Some(path) = b.finish() {
                if filled {
                    fill(map, &path, rgb, rgb, place);
                } else {
                    stroke(map, &path, rgb, width, place);
                }
            }
        };
        for side in [-1.0f32, 1.0] {
            draw(0xff5c86, 2.6, false, (side * 11.0, 3.6), &[[side * 11.6, 3.5, side * 12.2, 3.6]]);
            let x = side * 7.0;
            let blinks = t % 3.4 < 0.13;
            match self.grade {
                // ^ ^
                Grade::A => draw(PLUM, 1.1, false, (x - 2.4, 1.0), &[[x, -3.2, x + 2.4, 1.0]]),
                // Asleep, waiting for you
                Grade::Nothing => draw(PLUM, 1.1, false, (x - 2.4, -0.6), &[[x, 2.0, x + 2.4, -0.6]]),
                // A wink
                Grade::Star if side > 0.0 => draw(PLUM, 1.1, false, (x + 2.2, -2.2), &[[x, -1.0, x - 2.2, 0.0], [x, 0.6, x + 2.2, 1.6]]),
                _ if blinks => draw(PLUM, 1.1, false, (x - 2.2, 0.0), &[[x, 1.0, x + 2.2, 0.0]]),
                _ => {
                    let big = if self.grade == Grade::D { 2.9 } else { 2.3 };
                    let eye = |r: f32, x: f32, y: f32| ((x, y - r), [[x + r, y - r, x + r, y], [x + r, y + r, x, y + r], [x - r, y + r, x - r, y], [x - r, y - r, x, y - r]]);
                    let (from, round) = eye(big, x, -0.2);
                    draw(PLUM, 0.0, true, from, &round);
                    let (from, shine) = eye(big * 0.36, x - 0.8, -1.2);
                    draw(0xffffff, 0.0, true, from, &shine);
                }
            }
            // Brows: one raised for a troublemaker, sad ones for a bad day
            match self.grade {
                Grade::B | Grade::C if side > 0.0 => draw(PLUM, 0.9, false, (x - 2.4, -5.0), &[[x, -7.4, x + 2.6, -5.6]]),
                Grade::C => draw(PLUM, 0.9, false, (x - 2.4, -4.8), &[[x, -4.6, x + 2.4, -3.4]]),
                Grade::D => draw(PLUM, 0.9, false, (x - side * 2.4, -6.0), &[[x, -5.2, x + side * 2.4, -4.0]]),
                _ => {}
            }
        }
        match self.grade {
            // Laughing, with the tongue out
            Grade::Star => {
                draw(0x7c1236, 0.0, true, (-3.6, 3.6), &[[0.0, 4.6, 3.6, 3.6], [3.4, 9.0, 0.0, 9.0], [-3.4, 9.0, -3.6, 3.6]]);
                draw(0xff8fa8, 0.0, true, (-1.6, 7.6), &[[0.0, 5.4, 1.8, 7.4], [0.0, 9.4, -1.6, 7.6]]);
            }
            Grade::A => draw(PLUM, 1.0, false, (-3.4, 3.4), &[[-1.7, 6.4, 0.0, 3.8], [1.7, 6.4, 3.4, 3.4]]), // a cat's smile
            Grade::B => draw(PLUM, 1.0, false, (-2.6, 4.8), &[[1.4, 6.6, 3.6, 3.0]]),                         // a smirk
            Grade::C => draw(PLUM, 1.0, false, (-2.8, 5.2), &[[-1.4, 3.6, 0.0, 5.0], [1.4, 6.4, 2.8, 4.6]]),
            Grade::D => draw(PLUM, 1.0, false, (-2.4, 6.0), &[[0.0, 3.4, 2.4, 6.0]]),
            Grade::Nothing => draw(PLUM, 1.0, false, (-1.2, 5.0), &[[0.0, 6.2, 1.2, 5.0]]),
        }
        if self.grade == Grade::D {
            // A plaster, because she takes care of you
            for (rgb, width) in [(PLUM, 5.4), (0xffd9b8, 4.2)] {
                draw(rgb, width, false, (-13.0, 6.0), &[[-10.5, 8.0, -8.0, 10.0]]);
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
    fn follows_her_voice() {
        let step = Step::at(4, Part::Opening, 0);
        assert!(step.rows == 0 && step.filled == 0.0 && step.stamp.is_none() && !step.closing);
        assert_eq!(Step::at(4, Part::Row(1), 0).rows, 2);
        let early = Step::at(4, Part::Verdict, FILL_MS / 2);
        assert!(early.rows == 4 && early.filled == 0.5 && early.stamp.is_none());
        assert_eq!(Step::at(4, Part::Verdict, FILL_MS).stamp, Some(2.2));
        let done = Step::at(4, Part::Closing, 99_999);
        assert!(done.closing && (done.stamp.unwrap() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn is_solid_where_it_is_written_on() {
        let letter = Letter::new(&Day { date: 20261228, worked: 24_000, sprints: 1, ..Day::default() });
        let step = Step::at(4, Part::Closing, 99_250);
        let mut map = Pixmap::new(SIZE.0 as u32, SIZE.1 as u32).unwrap();
        letter.paint(&mut map, 1.0, step);
        for l in letter.labels(step) {
            let [left, top, right, bottom] = l.area.map(|v| v as u32);
            assert!((left..right).all(|x| (top..bottom).all(|y| map.pixel(x, y).unwrap().alpha() == 255)), "{}", l.text);
        }
    }
}
