//! The letter she writes you about your day: what happened, a heart that shows how good you were, and a stamp.
//! What she thinks of it is not written there, she says it. No Windows calls here, so it can be looked at without a screen.

use crate::day::{Day, Grade, Part};
use crate::settings::Call;
use crate::draw::{fill, heart as heart_small, stroke, Align, Font, Label};
use std::f32::consts::PI;
use tiny_skia::*;

pub const SIZE: (f32, f32) = (440.0, 600.0);
const FILL_MS: u64 = 1_400;
const STAMP_MS: u64 = 220;

/// Room for the shadow around the letter.
const EDGE: f32 = 7.0;
const RED: u32 = 0xd9304f;
const PLUM: u32 = 0x3a1f3d;
/// The middle of the big heart.
pub const HEART: (f32, f32) = (128.0, 398.0);
const STAMP: [f32; 4] = [222.0, 382.0, 402.0, 434.0];
const STAMP_TURN: f32 = -11.0;

/// The part of the letter that moves: heart, stamp and little hearts. It has a small window of its own, because
/// painting the whole letter for every beat takes too long.
pub const MOVING: [f32; 4] = [24.0, 312.0, 474.0, 492.0];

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
            stamp: verdict_for.checked_sub(FILL_MS).filter(|_| judged).map(|ms| 1.6 - 0.6 * (ms as f32 / STAMP_MS as f32).min(1.0)),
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
    call: Call,
    title: String,
}

impl Letter {
    pub fn new(day: &Day, call: Call) -> Letter {
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let month = MONTHS[(day.date / 100 % 100).clamp(1, 12) as usize - 1];
        let level = day.level();
        let good = ["good boy", "good girl", "darling"][call as usize];
        Letter { grade: day.grade(), level, date: format!("{} {month}", day.date % 100), rows: day.rows(), percent: match level.round() as u32 {
                0 => "100% missed by me".to_string(),
                100 => format!("100% {good}. Suspicious."),
                l => format!("{l}% {good}, {}% trouble", 100 - l),
            }, call, title: format!("For my {}", call.word()),
        }
    }

    /// Whether the letter itself looks the same at both moments.
    pub fn is_same(&self, a: Step, b: Step) -> bool {
        a.rows == b.rows && (a.filled > 0.0) == (b.filled > 0.0) && a.closing == b.closing
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row_top(&self, i: usize) -> f32 {
        112.0 + i as f32 * 196.0 / self.rows.len() as f32
    }

    pub fn labels(&self, step: Step) -> Vec<Label<'_>> {
        let label = |text, area, size, rgb, font, turn| Label { text, area, size, rgb, font, align: Align::Middle, turn };
        let mut all = vec![label(&self.title, [28.0, 28.0, 412.0, 72.0], 25.0, RED, Font::Pen, 0.0), label(&self.date, [28.0, 70.0, 412.0, 92.0], 11.5, 0x8d6b86, Font::Note, 0.0)];
        for (i, (fact, ..)) in self.rows.iter().enumerate().take(step.rows) {
            let top = self.row_top(i);
            all.push(Label { align: Align::Left, ..label(fact, [68.0, top, 412.0, top + 34.0], 18.5, PLUM, Font::NoteBold, 0.0) });
        }
        if step.filled > 0.0 {
            all.push(label(&self.percent, [28.0, 494.0, 412.0, 518.0], 14.0, PLUM, Font::NoteBold, 0.0));
        }
        if step.closing {
            all.push(Label { align: Align::Left, ..label("You're mine. Don't forget it.", [40.0, 515.0, 300.0, 547.0], 16.0, RED, Font::Pen, -3.0) });
            all.push(Label { align: Align::Left, ..label("Vexie", [190.0, 536.0, 320.0, 570.0], 19.0, RED, Font::Pen, -3.0) });
        }
        all
    }

    /// Everything that stands still, on a copy of the empty paper.
    pub fn paint(&self, map: &mut Pixmap, scale: f32, step: Step) {
        let at = Transform::from_scale(scale, scale);
        for (i, row) in self.rows.iter().enumerate().take(step.rows) {
            let place = at.pre_translate(46.0, self.row_top(i) + 9.0).pre_scale(1.05, 1.05);
            if let Some(small) = heart_small() {
                if row.2 {
                    fill(map, &small, 0xff8aa3, RED, place);
                }
                stroke(map, &small, RED, 1.6, place);
            }
        }
        if step.closing {
            kiss(map, at.pre_translate(354.0, 540.0).pre_concat(Transform::from_rotate(-16.0)).pre_scale(1.3, 1.3));
        }
    }

    /// What moves, in a picture that only shows `MOVING`.
    pub fn paint_moving(&self, map: &mut Pixmap, scale: f32, step: Step) {
        let at = Transform::from_scale(scale, scale).pre_translate(-MOVING[0], -MOVING[1]);
        if step.filled > 0.0 {
            self.big_heart(map, at, step);
        }
        if let Some(size) = step.stamp {
            // Solid under the text, like everything that is written on
            let [left, top, right, bottom] = STAMP;
            let place = at.pre_translate((left + right) / 2.0, (top + bottom) / 2.0).pre_concat(Transform::from_rotate(STAMP_TURN)).pre_scale(size, size);
            let (w, h) = (right - left, bottom - top);
            if let Some(ground) = Rect::from_xywh(-w / 2.0, -h / 2.0, w, h).map(PathBuilder::from_rect) {
                fill(map, &ground, 0xf9e3e8, 0xf8e0e6, place);
            }
            for (inset, width) in [(3.0, 3.2), (9.0, 1.2)] {
                if let Some(frame) = Rect::from_xywh(inset - w / 2.0, inset - h / 2.0, w - 2.0 * inset, h - 2.0 * inset).map(PathBuilder::from_rect) {
                    stroke(map, &frame, RED, width, place);
                }
            }
        }
    }

    pub fn moving_labels(&self, step: Step) -> Vec<Label<'_>> {
        let area = [STAMP[0] - MOVING[0], STAMP[1] - MOVING[1], STAMP[2] - MOVING[0], STAMP[3] - MOVING[1]];
        step.stamp.map(|size| Label { text: self.grade.stamp(self.call), area, size: 17.0 * size, rgb: RED, font: Font::Bold, align: Align::Middle, turn: STAMP_TURN }).into_iter().collect()
    }

    /// It fills like a glass and beats.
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

}

/// The empty paper. It takes a while to paint, so it is painted once.
pub fn paper(scale: f32) -> Option<Pixmap> {
    let mut map = Pixmap::new((SIZE.0 * scale) as u32, (SIZE.1 * scale) as u32)?;
    draw_paper(&mut map, Transform::from_scale(scale, scale));
    grain(&mut map, scale);
    Some(map)
}

/// Rose paper with black lace around it.
fn draw_paper(map: &mut Pixmap, at: Transform) {
    let (w, h) = SIZE;
    let (mut lace, mut holes) = (PathBuilder::new(), PathBuilder::new());
    // It hangs a little in front of the screen, so it throws a shadow.
    for i in 0..EDGE as u32 {
        let inset = i as f32 + 1.0;
        let mut dark = Paint { anti_alias: true, ..Paint::default() };
        dark.set_color_rgba8(0, 0, 0, 14);
        if let Some(sheet) = Rect::from_ltrb(inset, inset + 2.0, w - inset, h).map(PathBuilder::from_rect) {
            map.fill_path(&sheet, &dark, FillRule::Winding, at, None);
        }
    }
    let near = EDGE + 12.5;
    let steps = |length: f32| {
        let n = ((length - 2.0 * near) / 23.0).round();
        (0..=n as u32).map(move |i| near + (length - 2.0 * near) * i as f32 / n)
    };
    let edge = steps(w).flat_map(|x| [(x, near), (x, h - near)]).chain(steps(h).flat_map(|y| [(near, y), (w - near, y)]));
    for (x, y) in edge {
        lace.push_circle(x, y, 12.5);
        holes.push_circle(x + (w / 2.0 - x).signum() * if x == near || x == w - near { -5.0 } else { 0.0 }, y + (h / 2.0 - y).signum() * if y == near || y == h - near { -5.0 } else { 0.0 }, 2.6);
    }
    if let (Some(lace), Some(holes)) = (lace.finish(), holes.finish()) {
        fill(map, &lace, 0x2a1a2c, 0x2a1a2c, at);
        fill(map, &holes, 0xffc2cf, 0xffc2cf, at);
    }
    for (inset, line) in [(near + 2.0, None), (near + 8.0, Some(0xf2a3b5))] {
        let Some(sheet) = Rect::from_xywh(inset, inset, w - 2.0 * inset, h - 2.0 * inset).map(PathBuilder::from_rect) else { return };
        match line {
            Some(rgb) => stroke(map, &sheet, rgb, 1.0, at),
            None => fill(map, &sheet, 0xfff8f6, 0xffe1e8, at),
        }
    }
}

/// The same number between 0 and 1 for the same place, and a different one beside it.
fn chance(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

/// Like `chance`, but it changes softly from place to place.
fn cloud(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let soft = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (soft(x - left), soft(y - top));
    let at = |dx: i32, dy: i32| chance(left as i32 + dx, top as i32 + dy);
    let (above, below) = (at(0, 0) * (1.0 - u) + at(1, 0) * u, at(0, 1) * (1.0 - u) + at(1, 1) * u);
    above * (1.0 - v) + below * v
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much lipstick is on the paper at a place, 0 to 1. Lips leave less where they have creases, at the edge
/// and in the corners, where they hardly press.
fn lipstick(x: f32, y: f32) -> f32 {
    // No edge of a lip is a clean line.
    let (x, y) = (x + (cloud(x * 0.7, y * 0.7) - 0.5) * 1.5, y + (cloud(x * 0.8 + 40.0, y * 0.8) - 0.5) * 1.5);
    let bump = |width: f32| (-(x / width).powi(2)).exp();
    let (t, s) = ((x / 31.0).abs().min(1.0), (x / 27.5).abs().min(1.0));
    let upper = (-16.5 * (1.0 - t.powf(1.9)).powf(0.85) * (1.0 - 0.27 * bump(5.5)), -1.4 - 1.5 * (1.0 - t * t) + 2.1 * bump(8.0));
    let lower = (2.0 + 1.6 * (1.0 - s * s) + 0.8 * bump(8.0), 2.0 + 18.0 * (1.0 - s.powf(2.3)).powf(0.8));
    let (depth, height, corner) = if y < 0.8 { ((y - upper.0).min(upper.1 - y), upper.1 - upper.0, t) } else { ((y - lower.0).min(lower.1 - y), lower.1 - lower.0, s) };
    if depth <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    let edge = smooth(0.0, 1.5, depth);
    // The creases run from the mouth outwards and open like a fan.
    let fan = x / (1.0 + 0.016 * y.abs());
    let crease = |fine: f32, seed: f32| {
        let v = cloud(fan * fine + (cloud(x * 0.25, y * 0.22 + seed) - 0.5) * 1.8, y * 0.07 + seed);
        smooth(0.02, 0.17, (v - 0.5).abs())
    };
    let creases = (0.22 + 0.78 * crease(0.85, 3.0)) * (0.55 + 0.45 * crease(1.9, 17.0));
    let pressure = (0.62 + 0.6 * cloud(x * 0.16 + 9.0, y * 0.2)) * (1.0 - 0.6 * corner.powi(3)) * (0.75 + 0.25 * smooth(0.0, height * 0.35, depth));
    let grain = smooth(0.08, 0.5, pressure * creases + (cloud(x * 3.1, y * 3.1) - 0.5) * 0.5);
    (edge * grain * (0.35 + 0.65 * creases) * pressure * 1.12).clamp(0.0, 0.96)
}

/// She kissed the letter.
pub fn kiss(map: &mut Pixmap, at: Transform) {
    let Some(back) = at.invert() else { return };
    let size = (at.sx * at.sx + at.ky * at.ky).sqrt() * 36.0;
    let (w, h) = (map.width() as i32, map.height() as i32);
    let range = |middle: f32, end: i32| ((middle - size) as i32).clamp(0, end)..((middle + size) as i32).clamp(0, end);
    for py in range(at.ty, h) {
        for px in range(at.tx, w) {
            let mut p = Point::from_xy(px as f32 + 0.5, py as f32 + 0.5);
            back.map_point(&mut p);
            let ink = lipstick(p.x, p.y);
            if ink > 0.0 {
                // Thick lipstick is darker.
                let rgb = [214.0 - 44.0 * ink, 40.0 - 26.0 * ink, 78.0 - 28.0 * ink];
                let pixel = &mut map.data_mut()[((py * w + px) * 4) as usize..][..3];
                pixel.iter_mut().zip(rgb).for_each(|(p, ink_color)| *p = (*p as f32 * (1.0 - ink) + ink_color * ink) as u8);
            }
        }
    }
}

/// Real paper has fibres and is never evenly bright.
fn grain(map: &mut Pixmap, scale: f32) {
    let w = map.width() as usize;
    for (i, pixel) in map.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        if pixel[3] == 255 && pixel[0] > 200 {
            let fibre = cloud(x / scale * 0.9, y / scale * 0.16) + cloud(x / scale * 0.14 + 70.0, y / scale * 0.8);
            let darker = (fibre * 3.0 + chance(i as i32, 7) * 3.0 + cloud(x / scale * 0.02, y / scale * 0.02) * 5.0) as u8;
            pixel[..3].iter_mut().for_each(|p| *p = p.saturating_sub(darker));
        }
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
        assert_eq!(Step::at(4, Part::Verdict, FILL_MS).stamp, Some(1.6));
        let done = Step::at(4, Part::Closing, 99_999);
        assert!(done.closing && (done.stamp.unwrap() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn lipstick_looks_like_lips() {
        assert_eq!((lipstick(0.0, -30.0), lipstick(0.0, 30.0), lipstick(40.0, 0.0)), (0.0, 0.0, 0.0));
        let ink = |from: f32, to: f32| (-200..200).flat_map(|x| (0..60).map(move |y| lipstick(x as f32 * 0.1, from + (to - from) * y as f32 / 60.0))).collect::<Vec<_>>();
        let average = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let lip = ink(4.5, 14.0);
        assert!(average(&lip) > 0.35, "{}", average(&lip));
        assert!(lip.iter().any(|&i| i < 0.1) && lip.iter().any(|&i| i > 0.8), "creases and thick places");
    }

    #[test]
    fn is_solid_where_it_is_written_on() {
        let letter = Letter::new(&Day { date: 20261228, worked: 24_000, sprints: 1, ..Day::default() }, Call::Boy);
        let step = Step::at(4, Part::Closing, 99_250);
        let mut map = paper(1.0).unwrap();
        letter.paint(&mut map, 1.0, step);
        for l in letter.labels(step) {
            let [left, top, right, bottom] = l.area.map(|v| v as u32);
            assert!((left..right).all(|x| (top..bottom).all(|y| map.pixel(x, y).unwrap().alpha() == 255)), "{}", l.text);
        }
    }
}
