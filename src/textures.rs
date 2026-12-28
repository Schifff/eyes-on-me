//! Her textures as the graphics card wants them: cut to what is filled, no finer than the screen can show, with all
//! smaller versions, and the large ones packed to a quarter (BC7, which every card since 2009 reads directly).
//! All that is done beforehand and lies in model/textures.bin, because it takes long and a lot of memory.

use crate::vrm::{half, Kind, Model, Part};
use glam::{Vec2, Vec4};
use std::borrow::Cow;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    /// Four bytes for each point
    Plain = 0,
    /// Two of them: a relief needs no more.
    Relief = 1,
    /// Blocks of 4 x 4 points in 16 bytes
    Packed = 2,
    PackedRelief = 3,
}

impl Format {
    /// Bytes of a row, and how many rows of the picture lie in one of these.
    pub fn row(self, width: u32) -> (u32, u32) {
        match self {
            Format::Plain => (width * 4, 1),
            Format::Relief => (width * 2, 1),
            Format::Packed | Format::PackedRelief => (width.div_ceil(4) * 16, 4),
        }
    }

    fn bytes(self, width: u32, height: u32) -> usize {
        let (row, high) = self.row(width);
        (row * height.div_ceil(high)) as usize
    }
}

pub struct Sheet {
    pub format: Format,
    pub size: (u32, u32),
    /// Which part of the whole sheet is there: factors and offsets for its places. None if it is all of it.
    pub part: Option<Vec4>,
    /// It has no holes.
    pub solid: bool,
    /// The largest version first
    pub levels: Vec<Cow<'static, [u8]>>,
}

/// The height of the whole view in points for which the file was made: a screen of 1600 points.
const PACKED_FOR: f32 = 1_540.0;
/// Smaller ones stay as they are: her face is not worth saving at. Those with holes as well, because their edges are
/// made sharp, and that would make every small mistake large.
#[cfg(test)]
const WORTH_PACKING: u32 = 600 * 600;

static FILE: &[u8] = include_bytes!("../model/textures.bin");

/// Her textures, fine enough for a view of this height.
pub fn load(file: &[u8], model: &Model, seen_at: f32) -> Option<Vec<Option<Sheet>>> {
    if seen_at <= PACKED_FOR {
        if let Some(sheets) = read(FILE).filter(|s| s.len() == model.textures) {
            return Some(sheets);
        }
    }
    prepare(file, model, seen_at) // a larger screen, which is rare
}

/// The long way: from the pictures in her file.
pub fn prepare(file: &[u8], model: &Model, seen_at: f32) -> Option<Vec<Option<Sheet>>> {
    let pictures = crate::vrm::textures(file, model)?;
    let is_relief = |i: usize| model.materials.iter().any(|m| m.relief == Some(i));
    // With a relief or a shine it needs the whole sheet, because those have the same places.
    let may_cut = |i: usize| model.materials.iter().all(|m| m.texture != Some(i) || !matches!(m.kind, Kind::Skin | Kind::Hair)) && !is_relief(i) && !model.materials.iter().any(|m| m.shine == Some(i));
    // Some of her hair goes over the edge of its sheet and begins again on the other side.
    let in_sheet = |i: usize| model.meshes.iter().all(|mesh| mesh.parts.iter().filter(|p| model.materials[p.material].texture == Some(i)).all(|p| {
        mesh.indices[p.start as usize..(p.start + p.count) as usize].iter().map(|&v| mesh.vertices[v as usize].uv).all(|uv| uv.min_element() >= 0.0 && uv.max_element() <= 1.0)
    }));
    Some(pictures.into_iter().enumerate().map(|(i, whole)| {
        let whole = whole?;
        let solid = whole.data().iter().skip(3).step_by(4).all(|&a| a == 255);
        // What is finer than the screen is never looked at. A relief only moves the light a little.
        let mut fine = fineness(model, i, &whole, seen_at / (crate::draw::METRES * crate::draw::FULL_HEIGHT));
        let enough = if is_relief(i) { 1.2 } else { 2.0 };
        let (mut map, part) = match Some(&whole).filter(|_| may_cut(i) && in_sheet(i)).and_then(filled_part) {
            Some((map, part)) => (map, Some(part)),
            None => (whole, None),
        };
        while fine >= enough && map.width() > 64 {
            let Some(smaller) = half(&map) else { break };
            map = smaller;
            fine /= 2.0;
        }
        let format = if is_relief(i) { Format::Relief } else { Format::Plain };
        let bytes = |m: &Pixmap| Cow::Owned(if format == Format::Relief { m.data().chunks_exact(4).flat_map(|p| [p[0], p[1]]).collect() } else { m.data().to_vec() });
        let size = (map.width(), map.height());
        let levels = std::iter::successors(Some(map), half).map(|m| bytes(&m)).collect();
        Some(Sheet { format, size, part, solid, levels })
    }).collect())
}

/// Reads the file. None if it is not a whole one.
fn read(file: &'static [u8]) -> Option<Vec<Option<Sheet>>> {
    let mut rest = file.get(8..)?;
    let mut take = |n: usize| {
        let (now, later) = rest.split_at_checked(n)?;
        rest = later;
        Some(now)
    };
    let count = take(1)?[0];
    (0..count).map(|_| {
        let format = match take(1)?[0] {
            255 => return Some(None),
            0 => Format::Plain,
            1 => Format::Relief,
            2 => Format::Packed,
            3 => Format::PackedRelief,
            _ => return None,
        };
        let solid = take(1)?[0] == 1;
        let mut number = || Some(u32::from_le_bytes(take(4)?.try_into().ok()?));
        let size = (number()?, number()?);
        let part = Vec4::new(f32::from_bits(number()?), f32::from_bits(number()?), f32::from_bits(number()?), f32::from_bits(number()?));
        let count = number()?;
        if size.0 == 0 || size.1 == 0 || size.0.max(size.1) > 8_192 || count > 14 {
            return None;
        }
        let levels = (0..count).map(|l| Some(Cow::Borrowed(take(format.bytes((size.0 >> l).max(1), (size.1 >> l).max(1)))?))).collect::<Option<Vec<_>>>()?;
        Some(Some(Sheet { format, size, part: (part != Vec4::ZERO).then_some(part), solid, levels }))
    }).collect()
}

/// How many points of this picture lie on one point of the screen, where it is seen largest, along one side. From 2 on
/// its finest version is never looked at. A small part of the surface may be a little below that.
fn fineness(model: &Model, texture: usize, map: &Pixmap, pixels_per_metre: f32) -> f32 {
    let size = Vec2::new(map.width() as f32, map.height() as f32);
    let uses = |p: &Part| { let m = &model.materials[p.material]; [m.texture, m.shade_texture, m.relief, m.shine].contains(&Some(texture)) };
    let mut all: Vec<(f32, f32)> = Vec::new();
    for mesh in &model.meshes {
        for part in mesh.parts.iter().filter(|p| uses(p)) {
            for t in mesh.indices[part.start as usize..(part.start + part.count) as usize].chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| &mesh.vertices[i as usize]);
                let surface = (b.position - a.position).cross(c.position - a.position).length();
                let points = ((b.uv - a.uv) * size).perp_dot((c.uv - a.uv) * size).abs();
                if surface > 1e-9 {
                    all.push(((points / surface).sqrt() / pixels_per_metre, surface));
                }
            }
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rest = 0.02 * all.iter().map(|a| a.1).sum::<f32>();
    all.iter().find(|a| { rest -= a.1; rest < 0.0 }).map_or(0.0, |a| a.0)
}

/// Some pictures are almost empty: her clothes fill a few corners of a large sheet. Gives the filled part and where it
/// is, in steps that keep the smaller versions the same. None if there is nothing to gain.
fn filled_part(map: &Pixmap) -> Option<(Pixmap, Vec4)> {
    const STEP: usize = 64;
    let (w, h) = (map.width() as usize, map.height() as usize);
    let (mut x, mut y) = ((w, 0), (h, 0));
    for (at, _) in map.data().chunks_exact(4).enumerate().filter(|(_, p)| p[3] != 0) {
        x = (x.0.min(at % w), x.1.max(at % w + 1));
        y = (y.0.min(at / w), y.1.max(at / w + 1));
    }
    // Some empty space around it stays, for the smaller versions.
    let widen = |a: (usize, usize), all: usize| (a.0.saturating_sub(16) / STEP * STEP, (a.1 + 16).next_multiple_of(STEP).min(all));
    let ((left, right), (top, bottom)) = (widen(x, w), widen(y, h));
    if x.0 >= x.1 || w % STEP + h % STEP != 0 || (right - left) * (bottom - top) * 5 > w * h * 4 {
        return None;
    }
    let mut part = Pixmap::new((right - left) as u32, (bottom - top) as u32)?;
    for (to, from) in part.data_mut().chunks_exact_mut((right - left) * 4).zip(map.data().chunks_exact(w * 4).skip(top)) {
        to.copy_from_slice(&from[left * 4..right * 4]);
    }
    let (pw, ph) = ((right - left) as f32, (bottom - top) as f32);
    Some((part, Vec4::new(w as f32 / pw, h as f32 / ph, -(left as f32) / pw, -(top as f32) / ph)))
}

/// Packing, which only happens on the PC where she is built.
#[cfg(test)]
mod pack {
    use super::*;

    const WEIGHTS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

    /// The block of 4 x 4 points at this place. At the edge of a very small version the last points count again.
    fn block<const N: usize>(data: &[u8], (w, h): (usize, usize), x: usize, y: usize) -> [[f32; N]; 16] {
        std::array::from_fn(|i| {
            let at = ((y + i / 4).min(h - 1) * w + (x + i % 4).min(w - 1)) * N;
            std::array::from_fn(|c| data[at + c] as f32)
        })
    }

    /// Mode 6: a line through the colours with 16 steps, and very exact ends.
    pub fn colours(points: &[[f32; 4]; 16]) -> [u8; 16] {
        let middle: [f32; 4] = std::array::from_fn(|c| points.iter().map(|p| p[c]).sum::<f32>() / 16.0);
        // The direction in which the colours differ most
        let mut way = [1.0f32, 1.1, 0.9, 0.7];
        for _ in 0..12 {
            let mut next = [0.0f32; 4];
            for p in points {
                let along: f32 = (0..4).map(|c| (p[c] - middle[c]) * way[c]).sum();
                (0..4).for_each(|c| next[c] += (p[c] - middle[c]) * along);
            }
            let long = next.iter().map(|v| v * v).sum::<f32>().sqrt();
            if long < 1e-6 {
                break;
            }
            way = next.map(|v| v / long);
        }
        let along = |p: &[f32; 4]| (0..4).map(|c| (p[c] - middle[c]) * way[c]).sum::<f32>();
        let (low, high) = points.iter().map(along).fold((0.0f32, 0.0f32), |a, v| (a.0.min(v), a.1.max(v)));
        let mut ends: [[f32; 4]; 2] = [low, high].map(|t| std::array::from_fn(|c| middle[c] + way[c] * t));
        let mut best = (f32::MAX, [[0i32; 4]; 2], [0i32; 2], [0usize; 16]);
        for _ in 0..4 {
            for odd in 0..4 {
                let last = [odd & 1, odd >> 1];
                // Seven bits for each colour, and one that all colours of an end share
                let seven: [[i32; 4]; 2] = std::array::from_fn(|e| std::array::from_fn(|c| (((ends[e][c] - last[e] as f32) / 2.0).round() as i32).clamp(0, 127)));
                let whole = [0, 1].map(|e: usize| seven[e].map(|v| (v << 1 | last[e]) as f32));
                let steps: [[f32; 4]; 16] = WEIGHTS.map(|w| std::array::from_fn(|c| ((whole[0][c] as i32 * (64 - w) + whole[1][c] as i32 * w + 32) >> 6) as f32));
                let mut wrong = 0.0;
                let picks: [usize; 16] = std::array::from_fn(|i| {
                    let (at, off) = steps.iter().enumerate().map(|(k, s)| (k, (0..4).map(|c| (s[c] - points[i][c]).powi(2)).sum::<f32>())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    wrong += off;
                    at
                });
                if wrong < best.0 {
                    best = (wrong, seven, last, picks);
                }
            }
            // With these steps chosen, which ends would have been the best? Then once more.
            let (mut aa, mut ab, mut bb) = (0.0, 0.0, 0.0);
            let (mut a, mut b) = ([0.0f32; 4], [0.0f32; 4]);
            for (p, &pick) in points.iter().zip(&best.3) {
                let t = WEIGHTS[pick] as f32 / 64.0;
                (aa, ab, bb) = (aa + (1.0 - t) * (1.0 - t), ab + t * (1.0 - t), bb + t * t);
                (0..4).for_each(|c| { a[c] += (1.0 - t) * p[c]; b[c] += t * p[c]; });
            }
            let det = aa * bb - ab * ab;
            if best.0 == 0.0 || det.abs() < 1e-4 {
                break;
            }
            ends = [std::array::from_fn(|c| ((a[c] * bb - b[c] * ab) / det).clamp(0.0, 255.0)), std::array::from_fn(|c| ((b[c] * aa - a[c] * ab) / det).clamp(0.0, 255.0))];
        }
        let (_, mut seven, mut last, mut picks) = best;
        // The first step is stored without its highest bit, so it must be in the lower half.
        if picks[0] >= 8 {
            seven.swap(0, 1);
            last.swap(0, 1);
            picks = picks.map(|p| 15 - p);
        }
        let (mut out, mut at) = (1u128 << 6, 7);
        let mut put = |value: u128, bits: u32| { out |= value << at; at += bits; };
        (0..4).for_each(|c| (0..2).for_each(|e| put(seven[e][c] as u128, 7)));
        last.iter().for_each(|&l| put(l as u128, 1));
        picks.iter().enumerate().for_each(|(i, &p)| put(p as u128, if i == 0 { 3 } else { 4 }));
        out.to_le_bytes()
    }

    /// One direction of a relief: two ends and six steps between them.
    fn slope(values: [f32; 16]) -> [u8; 8] {
        let (low, high) = values.iter().fold((255.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        let (first, second) = (high as i32, low as i32);
        let mut out = (first as u64) | (second as u64) << 8;
        if first > second {
            let step = |k: i32| match k { 0 => first as f32, 1 => second as f32, k => ((8 - k) * first + (k - 1) * second) as f32 / 7.0 };
            for (i, v) in values.iter().enumerate() {
                let k = (0..8).min_by(|a, b| (step(*a) - v).abs().total_cmp(&(step(*b) - v).abs())).unwrap();
                out |= (k as u64) << (16 + i * 3);
            }
        }
        out.to_le_bytes()
    }

    pub fn pack(sheet: &Sheet) -> Sheet {
        let relief = sheet.format == Format::Relief;
        let levels = sheet.levels.iter().enumerate().map(|(l, data)| {
            let (w, h) = ((sheet.size.0 >> l).max(1) as usize, (sheet.size.1 >> l).max(1) as usize);
            let rows: Vec<usize> = (0..h).step_by(4).collect();
            let row = |y: usize| -> Vec<u8> {
                (0..w).step_by(4).flat_map(|x| if relief {
                    let b = block::<2>(data, (w, h), x, y);
                    let [r, g] = [slope(b.map(|p| p[0])), slope(b.map(|p| p[1]))];
                    std::array::from_fn(|i| if i < 8 { r[i] } else { g[i - 8] })
                } else {
                    colours(&block::<4>(data, (w, h), x, y))
                }).collect()
            };
            let some = rows.len().div_ceil(8);
            Cow::Owned(std::thread::scope(|s| {
                let work: Vec<_> = rows.chunks(some).map(|rows| s.spawn(move || rows.iter().flat_map(|&y| row(y)).collect::<Vec<u8>>())).collect();
                work.into_iter().flat_map(|w| w.join().unwrap()).collect::<Vec<u8>>()
            }))
        }).collect();
        Sheet { format: if relief { Format::PackedRelief } else { Format::Packed }, size: sheet.size, part: sheet.part, solid: sheet.solid, levels }
    }

    /// What a card makes of a block again, to see how much is lost.
    pub fn unpack(block: &[u8; 16]) -> [[u8; 4]; 16] {
        let (all, mut at) = (u128::from_le_bytes(*block), 7);
        let mut get = |bits: u32| { let v = all >> at & ((1 << bits) - 1); at += bits; v as i32 };
        let mut ends = [[0i32; 4]; 2];
        (0..4).for_each(|c| (0..2).for_each(|e| ends[e][c] = get(7)));
        let last = [get(1), get(1)];
        let ends = [0, 1].map(|e: usize| ends[e].map(|v| v << 1 | last[e]));
        std::array::from_fn(|i| {
            let w = WEIGHTS[get(if i == 0 { 3 } else { 4 }) as usize];
            std::array::from_fn(|c| ((ends[0][c] * (64 - w) + ends[1][c] * w + 32) >> 6) as u8)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HER: &[u8] = include_bytes!("../model/companion.vrm");

    fn mark() -> [u8; 8] {
        HER.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)).to_le_bytes()
    }

    /// Writes model/textures.bin. Run with: cargo test pack_textures -- --ignored --nocapture
    #[test]
    #[ignore = "writes a file"]
    fn pack_textures() {
        let model = crate::vrm::load(HER).unwrap();
        let sheets = prepare(HER, &model, PACKED_FOR).unwrap();
        let mut out = mark().to_vec();
        out.push(sheets.len() as u8);
        for (i, sheet) in sheets.iter().enumerate() {
            let Some(plain) = sheet else {
                out.push(255);
                continue;
            };
            let packed = (plain.solid && plain.size.0 * plain.size.1 >= WORTH_PACKING).then(|| pack::pack(plain));
            let s = packed.as_ref().unwrap_or(plain);
            println!("TEXTURE {i}: {}x{} {:?} {} KB instead of {}", s.size.0, s.size.1, s.format, s.levels.iter().map(|l| l.len()).sum::<usize>() / 1024, plain.levels.iter().map(|l| l.len()).sum::<usize>() / 1024);
            out.extend([s.format as u8, s.solid as u8]);
            let part = s.part.unwrap_or(Vec4::ZERO).to_array().map(f32::to_bits);
            [s.size.0, s.size.1].into_iter().chain(part).chain([s.levels.len() as u32]).for_each(|n| out.extend(n.to_le_bytes()));
            s.levels.iter().for_each(|l| out.extend_from_slice(l));
        }
        println!("TEXTURE all: {} KB", out.len() / 1024);
        std::fs::write("model/textures.bin", out).unwrap();
    }

    #[test]
    fn the_packed_textures_are_up_to_date() {
        assert!(FILE.starts_with(&mark()), "Her model has changed. Run: cargo test pack_textures -- --ignored");
        let model = crate::vrm::load(HER).unwrap();
        let sheets = read(FILE).unwrap();
        assert_eq!(sheets.len(), model.textures);
        for m in &model.materials {
            assert!([m.texture, m.shade_texture, m.relief, m.shine].into_iter().flatten().all(|t| sheets[t].is_some()));
        }
        // A file that is cut off or nonsense is refused.
        assert!([0, 5, 9, 100, FILE.len() / 2, FILE.len() - 1].iter().all(|&n| read(&FILE[..n]).is_none_or(|s| s.is_empty())));
    }

    /// Soft and hard blocks, with and without holes, must come back almost the same.
    #[test]
    fn packing_loses_almost_nothing() {
        let mut random = 7u32;
        let mut next = move |n: u32| { random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345); (random >> 16) % n };
        for case in 0..2_000 {
            let (a, b): ([f32; 4], [f32; 4]) = (std::array::from_fn(|_| next(256) as f32), std::array::from_fn(|_| next(256) as f32));
            let points: [[f32; 4]; 16] = std::array::from_fn(|i| match case % 3 {
                0 => a,                                                                          // one colour
                1 => std::array::from_fn(|c| (a[c] + (b[c] - a[c]) * i as f32 / 15.0).round()), // from one to another
                _ => if i % 3 == 0 { a } else { b },                                             // a line, as in her stockings
            });
            let back = pack::unpack(&pack::colours(&points));
            let most = back.iter().zip(&points).flat_map(|(x, y)| x.iter().zip(y).map(|(x, y)| (*x as f32 - y).abs())).fold(0.0, f32::max);
            assert!(most <= if case % 3 == 1 { 9.0 } else { 2.0 }, "case {case}: {most}\n{points:?}\n{back:?}");
        }
    }
}
