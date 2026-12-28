//! What is drawn around her: the speech bubble, hearts and the progress bar. Also how the camera sees her.
//! Coordinates are in a 400 x 820 space, scaled to the screen.

use glam::{Mat4, Vec3};
use tiny_skia::*;

pub const WIDTH: f32 = 400.0;
/// Down to the waist, while you behave.
pub const HEIGHT: f32 = 460.0;
/// Her full height, when you do not.
pub const FULL_HEIGHT: f32 = 820.0;
/// Left, top, right, bottom of the text inside the speech bubble.
pub const TEXT_BOX: [f32; 4] = [80.0, 8.0, 320.0, 64.0];
/// Where her eyes are.
pub const EYES: (f32, f32) = (WIDTH / 2.0, 172.0);

/// Light from the front, a little above and to one side.
pub const LIGHT: Vec3 = Vec3::new(0.35, 0.45, -1.0);
/// What the camera sees at her distance, in metres above the floor. Above her head is room for the bubble.
const TOP: f32 = 1.80;
const BOTTOM: f32 = -0.03;
/// Metres of her world in one unit of this space.
pub const METRES: f32 = (TOP - BOTTOM) / FULL_HEIGHT;

/// Metres above the floor of a height in this space.
pub fn height_at(y: f32) -> f32 {
    TOP - y * METRES
}

/// Looks at her from waist height, so she looks down at you.
pub fn camera(width: f32, height: f32, place: f32) -> Mat4 {
    const DISTANCE: f32 = 4.0;
    const EYE: f32 = 0.95;
    let near = 0.5;
    let side = (TOP - BOTTOM) * width / height / 2.0;
    let k = near / DISTANCE;
    Mat4::frustum_rh(-side * k, side * k, (BOTTOM - EYE) * k, (TOP - EYE) * k, near, 12.0) * Mat4::look_at_rh(Vec3::new(place, EYE, -DISTANCE), Vec3::new(place, EYE, 0.0), Vec3::Y)
}

const LINE: u32 = 0x2b2130;

fn color(rgb: u32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}

pub fn fill(map: &mut Pixmap, path: &Path, top: u32, bottom: u32, at: Transform) {
    let mut paint = Paint { shader: Shader::SolidColor(color(top)), anti_alias: true, ..Paint::default() };
    let (from, to) = (Point::from_xy(0.0, path.bounds().top()), Point::from_xy(0.0, path.bounds().bottom()));
    if let Some(blend) = LinearGradient::new(from, to, vec![GradientStop::new(0.0, color(top)), GradientStop::new(1.0, color(bottom))], SpreadMode::Pad, Transform::identity()) {
        paint.shader = blend;
    }
    map.fill_path(path, &paint, FillRule::Winding, at, None);
}

pub fn stroke(map: &mut Pixmap, path: &Path, rgb: u32, width: f32, at: Transform) {
    let paint = Paint { shader: Shader::SolidColor(color(rgb)), anti_alias: true, ..Paint::default() };
    map.stroke_path(path, &paint, &Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, at, None);
}

pub fn bubble(map: &mut Pixmap, scale: f32) {
    let at = Transform::from_scale(scale, scale);
    let (left, top, right, bottom, r) = (70.0, 3.0, 330.0, 69.0, 14.0);
    let mut b = PathBuilder::new();
    b.move_to(left + r, top);
    b.line_to(right - r, top);
    b.quad_to(right, top, right, top + r);
    b.line_to(right, bottom - r);
    b.quad_to(right, bottom, right - r, bottom);
    b.line_to(220.0, bottom);
    b.line_to(206.0, 84.0);
    b.line_to(198.0, bottom);
    b.line_to(left + r, bottom);
    b.quad_to(left, bottom, left, bottom - r);
    b.line_to(left, top + r);
    b.quad_to(left, top, left + r, top);
    b.close();
    if let Some(path) = b.finish() {
        fill(map, &path, 0xffffff, 0xfff4f7, at);
        stroke(map, &path, LINE, 1.4, at);
    }
}

/// A heart, about 20 wide, its middle at the top.
pub fn heart() -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(0.0, 4.0);
    b.cubic_to(-2.0, -4.0, -11.0, -4.0, -10.0, 4.0);
    b.cubic_to(-9.0, 10.0, -3.0, 13.0, 0.0, 17.0);
    b.cubic_to(3.0, 13.0, 9.0, 10.0, 10.0, 4.0);
    b.cubic_to(11.0, -4.0, 2.0, -4.0, 0.0, 4.0);
    b.close();
    b.finish()
}

/// Her shadow on the floor, under everything that is already painted.
pub fn floor_shadow(map: &mut Pixmap, scale: f32) {
    let at = Transform::from_scale(scale, scale).pre_translate(WIDTH / 2.0, FULL_HEIGHT - 9.0).pre_scale(1.0, 0.085);
    let fade = [(0.0, 105), (0.55, 60), (1.0, 0)].map(|(p, a)| GradientStop::new(p, Color::from_rgba8(0, 0, 0, a))).to_vec();
    let shader = RadialGradient::new(Point::zero(), Point::zero(), 88.0, fade, SpreadMode::Pad, Transform::identity());
    if let (Some(shader), Some(circle)) = (shader, PathBuilder::from_circle(0.0, 0.0, 88.0)) {
        map.fill_path(&circle, &Paint { shader, anti_alias: true, blend_mode: BlendMode::DestinationOver, ..Paint::default() }, FillRule::Winding, at, None);
    }
}

/// Her picture beside the clock: a red heart with a dark edge.
pub fn icon(size: u32) -> Option<Pixmap> {
    let mut map = Pixmap::new(size, size)?;
    let at = Transform::from_scale(size as f32 / 27.0, size as f32 / 27.0).pre_translate(13.5, 6.2);
    let heart = heart()?;
    stroke(&mut map, &heart, 0x2a1a2c, 4.4, at);
    fill(&mut map, &heart, 0xff7f9b, 0xc81e45, at);
    let mut b = PathBuilder::new();
    b.move_to(-6.6, 4.0);
    b.quad_to(-6.4, 1.0, -3.8, 0.8);
    stroke(&mut map, &b.finish()?, 0xffffff, 1.7, at);
    Some(map)
}

/// Hearts that rise around her. `seconds` since they started.
pub fn hearts(map: &mut Pixmap, scale: f32, seconds: f32) {
    let Some(heart) = heart() else { return };
    for (i, x) in [80.0, 316.0, 108.0, 290.0, 60.0, 340.0].into_iter().enumerate() {
        let rise = (seconds * 110.0 + i as f32 * 62.0) % 340.0;
        let size = 0.8 + (i % 3) as f32 * 0.3;
        let at = Transform::from_scale(scale, scale).pre_translate(x + (rise / 22.0).sin() * 6.0, 440.0 - rise).pre_scale(size, size);
        fill(map, &heart, 0xffb3c4, 0xe5486b, at);
        stroke(map, &heart, 0xb52c50, 1.2, at);
    }
}

/// A text on one of her pictures.
pub struct Label<'a> {
    pub text: &'a str,
    /// Left, top, right, bottom. What is painted there must be solid.
    pub area: [f32; 4],
    pub size: f32,
    pub rgb: u32,
    pub font: Font,
    pub align: Align,
    /// In degrees, around the middle of the area.
    pub turn: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Bold,
    /// Her beautiful handwriting.
    Pen,
    /// Her quick handwriting.
    Note,
    NoteBold,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Middle,
}

/// Size of the picture of the light.
pub const LIGHT_SIZE: f32 = 120.0;

/// The light to follow, with a ring that fills up. It is grey and breathes while it waits for you.
pub fn light(map: &mut Pixmap, scale: f32, done: f32, with_you: bool, seconds: f32) {
    map.fill(Color::TRANSPARENT);
    let at = Transform::from_scale(scale, scale).pre_translate(LIGHT_SIZE / 2.0, LIGHT_SIZE / 2.0);
    let (bright, deep) = if with_you { (0xfff3c4, 0xf5b740) } else { (0xe9e6f2, 0x9a94b0) };
    let size = if with_you { 1.0 } else { 1.0 + 0.12 * (seconds * 5.0).sin() };
    let circle = |r: f32| PathBuilder::from_circle(0.0, 0.0, r);
    let mut glow = Paint { anti_alias: true, ..Paint::default() };
    let fade = |alpha: f32| { let mut c = color(deep); c.set_alpha(alpha); c };
    if let Some(shine) = RadialGradient::new(Point::zero(), Point::zero(), 50.0 * size, vec![GradientStop::new(0.0, fade(0.55)), GradientStop::new(1.0, fade(0.0))], SpreadMode::Pad, Transform::identity()) {
        glow.shader = shine;
        if let Some(path) = circle(50.0 * size) {
            map.fill_path(&path, &glow, FillRule::Winding, at, None);
        }
    }
    if let Some(path) = circle(15.0 * size) {
        fill(map, &path, bright, deep, at);
    }
    // The ring starts at the top and goes clockwise.
    let steps = (done.clamp(0.0, 1.0) * 60.0).round() as i32;
    if steps > 0 {
        let mut b = PathBuilder::new();
        for i in 0..=steps {
            let angle = i as f32 / 60.0 * std::f32::consts::TAU;
            let (x, y) = (26.0 * angle.sin(), -26.0 * angle.cos());
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        if let Some(path) = b.finish() {
            stroke(map, &path, bright, 4.0, at);
        }
    }
}

/// `part` of the focus session or sprint is done, 0 to 1.
pub fn progress(map: &mut Pixmap, scale: f32, part: f32, sprint: bool) {
    let y = map.height() as f32 / scale - 8.0;
    let mut bar = |rgb, width, to: f32| {
        let mut b = PathBuilder::new();
        b.move_to(140.0, y);
        b.line_to(to, y);
        if let Some(path) = b.finish() {
            stroke(map, &path, rgb, width, Transform::from_scale(scale, scale));
        }
    };
    bar(LINE, 7.0, 260.0);
    bar(0x6a6480, 4.5, 260.0);
    bar(if sprint { 0xe5486b } else { 0xdc9f45 }, 4.5, 140.0 + 120.0 * part);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_stays_in_the_picture() {
        for (height, scale) in [(HEIGHT, 1.0), (FULL_HEIGHT, 1.86), (HEIGHT, 0.5)] {
            let mut map = Pixmap::new((WIDTH * scale) as u32, (height * scale) as u32).unwrap();
            bubble(&mut map, scale);
            hearts(&mut map, scale, 3.0);
            progress(&mut map, scale, 0.4, scale > 1.0);
            assert_eq!(map.pixel(1, 1).unwrap().alpha(), 0);
            let [left, top, right, bottom] = TEXT_BOX.map(|v| (v * scale) as u32);
            for (x, y) in [(left, top), (right - 1, top), (left, bottom - 1), (right - 1, bottom - 1)] {
                assert_eq!(map.pixel(x, y).unwrap().alpha(), 255, "text must be inside the bubble");
            }
        }
    }

    #[test]
    fn icon_fits_and_shadow_stays_under_her() {
        for size in [16, 20, 24, 32, 48] {
            let map = icon(size).unwrap();
            assert!(map.pixel(size / 2, size / 2).unwrap().alpha() == 255 && map.pixel(0, size - 1).unwrap().alpha() == 0);
            assert!((0..size).all(|i| [(i, 0), (i, size - 1), (0, i), (size - 1, i)].iter().all(|&(x, y)| map.pixel(x, y).unwrap().alpha() < 128)), "{size}");
        }
        let mut map = Pixmap::new(400, 820).unwrap();
        map.fill_rect(Rect::from_xywh(190.0, 700.0, 20.0, 120.0).unwrap(), &Paint::default(), Transform::identity(), None);
        let her = map.pixel(200, 810);
        floor_shadow(&mut map, 1.0);
        assert_eq!(map.pixel(200, 810), her);
        assert!(map.pixel(170, 811).unwrap().alpha() > 30 && map.pixel(20, 811).unwrap().alpha() == 0);
    }

    #[test]
    fn light_fits_its_picture() {
        let mut map = Pixmap::new(240, 240).unwrap();
        for (done, with_you, seconds) in [(0.0, true, 0.0), (0.4, false, 0.3), (1.0, true, 9.0), (7.0, false, 1.0)] {
            light(&mut map, 2.0, done, with_you, seconds);
            assert_eq!(map.pixel(120, 120).unwrap().alpha(), 255);
            assert!((0..240).all(|i| map.pixel(i, 0).unwrap().alpha() == 0 && map.pixel(0, i).unwrap().alpha() == 0), "cut off at the edge");
        }
    }

    #[test]
    fn camera_shows_her_from_floor_to_hair() {
        let see = |y: f32| camera(400.0, 820.0, 2.0).project_point3(Vec3::new(2.0, y, 0.0));
        assert!((see(TOP).y - 1.0).abs() < 1e-4 && (see(BOTTOM).y + 1.0).abs() < 1e-4);
        // Her left, at -X, is on the right of the screen.
        assert!(camera(400.0, 820.0, 0.0).project_point3(Vec3::new(-0.2, 1.0, 0.0)).x > 0.0);
    }
}
