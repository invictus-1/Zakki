//! Zakki's icon, a pocket notebook, drawn by Zakki itself wherever it shows inside: in the setup, beside an update and in
//! Settings. The same shapes and colours as `small.svg` (64 × 64), so it looks like the icon on the taskbar in every theme.
use crate::{gfx::{blend, Canvas, R}, path::{self, Line}};

/// How a shape is painted.
pub enum Paint { Flat(u32), /** From top to bottom. */ Down(u32, u32), /** A line this wide, in the icon's units. */ Stroke(f32, u32) }

/// A box with round corners, as a closed line.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Line {
    let mut l = vec![];
    for (cx, cy, a) in [(x + w - r, y + r, -90.0f32), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)] {
        for s in 0..=8 { let z = (a + s as f32 * 11.25).to_radians(); l.push((cx + r * z.cos(), cy + r * z.sin())); }
    }
    l.push(l[0]);
    l
}

/// Its shapes, back to front, in the icon's own units.
pub fn shapes() -> Vec<(Vec<Line>, Paint)> {
    let ring = |y: f32| (vec![rounded(6.0, y, 14.0, 6.0, 3.0)], Paint::Flat(0xfff3d9));
    // The turned-up corner: M36 57 L52 42 V53 Q52 57 48 57 Z
    let mut fold = vec![(36.0, 57.0), (52.0, 42.0), (52.0, 53.0)];
    for s in 1..=6 { let t = s as f32 / 6.0; let u = 1.0 - t; fold.push((u * u * 52.0 + 2.0 * u * t * 52.0 + t * t * 48.0, u * u * 53.0 + 2.0 * u * t * 57.0 + t * t * 57.0)); }
    fold.push((36.0, 57.0));
    vec![
        (vec![rounded(0.0, 0.0, 64.0, 64.0, 14.0)], Paint::Down(0x331a24, 0x190f1c)),
        (vec![rounded(0.65, 0.65, 62.7, 62.7, 13.5)], Paint::Stroke(1.3, 0x5c4b53)),
        (vec![rounded(12.0, 9.0, 40.0, 48.0, 5.0)], Paint::Down(0xffb087, 0xff6153)),
        (vec![rounded(18.0, 9.0, 3.0, 48.0, 1.0)], Paint::Flat(0xaa3938)),
        ring(16.0), ring(30.0), ring(44.0),
        (vec![fold], Paint::Flat(0xfff3d9)),
        (vec![vec![(26.0, 23.0), (44.0, 23.0)], vec![(26.0, 32.0), (37.0, 32.0)]], Paint::Stroke(4.0, 0x160f28)),
    ]
}

/// One shape that is in place already. `k`: pixels for one of the icon's units. `a`: how strong, 0 to 1.
pub fn paint(cv: &mut Canvas, v: &[Line], p: &Paint, k: f32, a: f32) {
    let line = match p { Paint::Stroke(w, _) => Some((w * k).max(1.0)), _ => None };
    let pad = line.unwrap_or(0.0) + 2.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for q in v.iter().flatten() { (x0, y0, x1, y1) = (x0.min(q.0), y0.min(q.1), x1.max(q.0), y1.max(q.1)); }
    if a <= 0.0 || x0 > x1 { return; }
    let (l, t) = ((x0 - pad).floor().max(0.0), (y0 - pad).floor().max(0.0));
    let r = R::new(l as i32, t as i32, ((x1 + pad).min(cv.w as f32) - l) as i32, ((y1 + pad).min(cv.h as f32) - t) as i32);
    if r.w <= 0 || r.h <= 0 { return; }
    let v = path::map(v, |x, y| (x - l, y - t));
    let m = match line { Some(w) => path::stroke(&v, w, r.w as usize, r.h as usize), None => path::fill(&v, r.w as usize, r.h as usize) };
    let strength = (a.clamp(0.0, 1.0) * 255.0) as u32;
    match *p {
        Paint::Flat(c) | Paint::Stroke(_, c) => cv.mask(&m, r, c, strength),
        Paint::Down(top, bottom) => for row in 0..r.h {
            let y = r.y as f32 + row as f32 + 0.5;
            let share = ((y1 - y) / (y1 - y0).max(1.0)).clamp(0.0, 1.0);
            let w = r.w as usize;
            cv.mask(&m[row as usize * w..(row as usize + 1) * w], R::new(r.x, r.y + row, r.w, 1), blend(top, bottom, (share * 255.0) as u32), strength);
        },
    }
}

/// The icon in a square.
pub fn draw(cv: &mut Canvas, r: R) {
    let k = r.w.min(r.h) as f32 / 64.0;
    for (v, p) in shapes() { paint(cv, &path::map(&v, |x, y| (r.x as f32 + x * k, r.y as f32 + y * k)), &p, k, 1.0); }
}
