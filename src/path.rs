//! Drawings written as SVG paths: the icons (a 24 grid, 1.75 stroke, round joins) and the letters that setup writes.
pub type Line = Vec<(f32, f32)>;

pub const NOTE: &str = "M5 3h14v18H5zM9 8h6M9 12h6M9 16h3";
pub const CODE: &str = "M8 7l-5 5 5 5M16 7l5 5-5 5";
pub const TEXT: &str = "M5 5h14M12 5v14";
pub const FOLDER: &str = "M3 6h6l2 2h10v11H3z";
pub const OUTLINE: &str = "M4 6h2M10 6h10M7 12h2M13 12h7M7 18h2M13 18h7";
pub const BOLD: &str = "M7 4h6a4 4 0 0 1 0 8H7zM7 12h7a4 4 0 0 1 0 8H7z";
pub const ITALIC: &str = "M10 4h8M6 20h8M14 4l-4 16";
pub const UNDER: &str = "M7 3v8a5 5 0 0 0 10 0V3M5 21h14";
pub const STRIKE: &str = "M4 12h16M17 7a5 3.500 0 0 0-5-3 5 3.500 0 0 0-5 4M7 17a5 3.500 0 0 0 5 3 5 3.500 0 0 0 5-4";
pub const MARKER: &str = "M4 21h16M7 16l9-12 4 3-9 12H7z";
pub const HEADING: &str = "M6 4v16M18 4v16M6 12h12";
pub const LIST: &str = "M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01";
pub const TASK: &str = "M4 4h16v16H4zM8 12l3 3 5-6";
pub const LINK: &str = "M9 7H7a5 5 0 0 0 0 10h2M15 7h2a5 5 0 0 1 0 10h-2M8 12h8";
pub const TABLE: &str = "M4 5h16v14H4zM4 10h16M12 5v14";
pub const BELL: &str = "M6 17v-6a6 6 0 0 1 12 0v6l2 2H4zM10 22h4";
pub const MORE: &str = "M4 12h2.500M10.750 12h2.500M17.500 12h2.500";
pub const SEARCH: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4";
pub const CLOSE: &str = "M6 6l12 12M18 6 6 18";
pub const MIN: &str = "M5 12h14";
pub const MAX: &str = "M5 5h14v14H5z";
pub const RESTORE: &str = "M5 9h10v10H5zM9 9V5h10v10h-4";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const MENU: &str = "M4 7h16M4 12h16M4 17h16";
pub const SIDEBAR: &str = "M3 5h18v14H3zM9 5v14";
pub const UP: &str = "M6 15l6-6 6 6";
pub const DOWN: &str = "M6 9l6 6 6-6";
pub const LEFT: &str = "M15 6l-6 6 6 6";
pub const UNDO: &str = "M9 7 4 12l5 5M4 12h10a5 5 0 0 1 0 10h-3";
pub const RIGHT: &str = "M9 6l6 6-6 6";
pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7";
pub const PIN: &str = "M9 3h6l-1 6 3 3H7l3-3zM12 12v9";
pub const PASTE: &str = "M8 5H5v16h14V5h-3M8 3h8v4H8z";
pub const INFO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5v.5";
pub const WARN: &str = "M12 3 2 20h20zM12 10v5M12 17.5v.5";
pub const SETTINGS: &str = "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4";
pub const UPDATE: &str = "M12 3v12M7 10l5 5 5-5M4 20h16";
pub const PALETTE: &str = "M12 3a9 9 0 0 0 0 18c1.7 0 2-1 2-2s-.5-2 1-2h2a4 4 0 0 0 4-4c0-5-4-8-9-8zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01";
pub const BOOKMARK: &str = "M6 3h12v18l-6-5-6 5z";
pub const KEYS: &str = "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M8 14h8";
pub const TASKS: &str = "M4 5h5v5H4zM4 14h5v5H4zM13 7.5h7M13 16.5h7";
pub const DAYS: &str = "M4 5h16v16H4zM4 10h16M8 3v4M16 3v4";
pub const LOCK: &str = "M6 11h12v10H6zM8 11V8a4 4 0 0 1 8 0v3";
pub const TAG: &str = "M9 4 7 20M17 4l-2 16M4 9h16M4 15h16";
pub const REPLACE: &str = "M4 8h13l-3-3M20 16H7l3 3";

/// A path as lines made of short straight pieces. A closed one ends where it began.
pub fn parse(d: &str) -> Vec<Line> {
    let b = d.as_bytes();
    let (mut i, mut out, mut cur): (usize, Vec<Line>, Line) = (0, vec![], vec![]);
    let (mut x, mut y, mut cmd) = (0f32, 0f32, b'M');
    let mut ctl = (0f32, 0f32);
    let num = |i: &mut usize| -> f32 {
        while *i < b.len() && matches!(b[*i], b' ' | b',' | b'\n') { *i += 1; }
        let a = *i;
        let mut dot = false;
        while *i < b.len() { match b[*i] { b'-' if *i == a => {} b'.' if !dot => dot = true, b'0'..=b'9' => {} _ => break } *i += 1; }
        d[a..*i].parse().unwrap_or(0.0)
    };
    while i < b.len() {
        if matches!(b[i], b' ' | b',' | b'\n') { i += 1; continue; }
        let c = if b[i].is_ascii_alphabetic() { i += 1; b[i - 1] } else { match cmd { b'M' => b'L', b'm' => b'l', c => c } };
        let rel = c.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        let curve = |cur: &mut Line, a: (f32, f32), p: (f32, f32), q: (f32, f32), e: (f32, f32)| for k in 1..=12 { let t = k as f32 / 12.0; let u = 1.0 - t; let f = |a: f32, p: f32, q: f32, e: f32| u * u * u * a + 3.0 * u * u * t * p + 3.0 * u * t * t * q + t * t * t * e; cur.push((f(a.0, p.0, q.0, e.0), f(a.1, p.1, q.1, e.1))); };
        match c.to_ascii_uppercase() {
            b'M' => { if cur.len() > 1 { out.push(std::mem::take(&mut cur)); } cur.clear(); x = ox + num(&mut i); y = oy + num(&mut i); cur.push((x, y)); }
            b'L' => { x = ox + num(&mut i); y = oy + num(&mut i); cur.push((x, y)); }
            b'H' => { x = ox + num(&mut i); cur.push((x, y)); }
            b'V' => { y = oy + num(&mut i); cur.push((x, y)); }
            b'Z' => { if let Some(f) = cur.first().copied() { cur.push(f); (x, y) = f; } if cur.len() > 1 { out.push(std::mem::take(&mut cur)); } cur = vec![(x, y)]; }
            k @ (b'C' | b'S') => {
                let p = if k == b'C' { (ox + num(&mut i), oy + num(&mut i)) } else if matches!(cmd, b'C' | b'c' | b'S' | b's') { (2.0 * x - ctl.0, 2.0 * y - ctl.1) } else { (x, y) };
                ctl = (ox + num(&mut i), oy + num(&mut i));
                let e = (ox + num(&mut i), oy + num(&mut i));
                curve(&mut cur, (x, y), p, ctl, e);
                (x, y) = e;
            }
            k @ (b'Q' | b'T') => {
                ctl = if k == b'Q' { (ox + num(&mut i), oy + num(&mut i)) } else if matches!(cmd, b'Q' | b'q' | b'T' | b't') { (2.0 * x - ctl.0, 2.0 * y - ctl.1) } else { (x, y) };
                let e = (ox + num(&mut i), oy + num(&mut i));
                let third = |a: f32, c: f32| a + (c - a) * 2.0 / 3.0;
                curve(&mut cur, (x, y), (third(x, ctl.0), third(y, ctl.1)), (third(e.0, ctl.0), third(e.1, ctl.1)), e);
                (x, y) = e;
            }
            b'A' => {
                // Only round arcs are used. The flags may run together, as in "0 1 0".
                let r = num(&mut i); num(&mut i); num(&mut i);
                let mut flag = || { while !matches!(b.get(i), Some(b'0' | b'1') | None) { i += 1; } i += 1; b.get(i - 1) == Some(&b'1') };
                let (large, sweep) = (flag(), flag());
                let (ex, ey) = (ox + num(&mut i), oy + num(&mut i));
                let (dx, dy) = (ex - x, ey - y);
                let l = (dx * dx + dy * dy).sqrt().max(1e-6);
                let h = (r * r - l * l / 4.0).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
                let (cx, cy) = ((x + ex) / 2.0 - h * dy / l, (y + ey) / 2.0 + h * dx / l);
                let (a, mut e) = ((y - cy).atan2(x - cx), (ey - cy).atan2(ex - cx));
                let full = std::f32::consts::TAU;
                if sweep { while e <= a { e += full; } } else { while e >= a { e -= full; } }
                let r = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                for k in 1..=24 { let t = a + (e - a) * k as f32 / 24.0; cur.push((cx + r * t.cos(), cy + r * t.sin())); }
                (x, y) = (ex, ey);
            }
            _ => break,
        }
        cmd = c;
    }
    if cur.len() > 1 { out.push(cur); }
    out
}

/// How much of each pixel a closed shape covers, 0 to 255.
pub fn fill(v: &[Line], w: usize, h: usize) -> Vec<u8> {
    const N: usize = 5;
    let mut sum = vec![0f32; w * h];
    let mut hits: Vec<(f32, i32)> = vec![];
    for sy in 0..h * N {
        let y = (sy as f32 + 0.5) / N as f32;
        hits.clear();
        for l in v { for p in l.windows(2).map(|p| (p[0], p[1])).chain(l.first().zip(l.last()).map(|(a, b)| (*b, *a))) { let ((x0, y0), (x1, y1)) = p; if (y0 <= y) != (y1 <= y) { hits.push((x0 + (y - y0) / (y1 - y0) * (x1 - x0), if y1 > y0 { 1 } else { -1 })); } } }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let row = &mut sum[sy / N * w..(sy / N + 1) * w];
        let mut wind = 0;
        for k in 0..hits.len().saturating_sub(1) {
            wind += hits[k].1;
            if wind == 0 { continue; }
            let (a, b) = (hits[k].0.clamp(0.0, w as f32), hits[k + 1].0.clamp(0.0, w as f32));
            let mut x = a as usize;
            while (x as f32) < b && x < w { row[x] += (b.min(x as f32 + 1.0) - a.max(x as f32)).max(0.0); x += 1; }
        }
    }
    sum.into_iter().map(|s| (s / N as f32 * 255.0 + 0.5) as u8).collect()
}
/// The same for lines of some thickness, with round ends.
pub fn stroke(v: &[Line], thick: f32, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let r = thick / 2.0;
    for l in v { for p in l.windows(2) {
        let ((x0, y0), (x1, y1)) = (p[0], p[1]);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let q = (dx * dx + dy * dy).max(1e-9);
        let lim = |a: f32, b: f32, m: usize| ((a.min(b) - r - 1.0).max(0.0) as usize, ((a.max(b) + r + 2.0).max(0.0) as usize).min(m));
        let ((xa, xb), (ya, yb)) = (lim(x0, x1, w), lim(y0, y1, h));
        for y in ya..yb { for x in xa..xb {
            let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
            let t = ((px * dx + py * dy) / q).clamp(0.0, 1.0);
            let d = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
            let c = ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            let o = &mut out[y * w + x];
            *o = (*o).max(c);
        } }
    } }
    out
}
pub fn map(v: &[Line], f: impl Fn(f32, f32) -> (f32, f32)) -> Vec<Line> { v.iter().map(|l| l.iter().map(|p| f(p.0, p.1)).collect()).collect() }
pub fn icon(d: &str, size: i32) -> Vec<u8> {
    let k = size as f32 / 24.0;
    // Dots are lines of almost no length, and a little thicker.
    let thick = if d == PALETTE || d == KEYS { 1.9 } else { 1.75 };
    stroke(&map(&parse(d), |x, y| (x * k, y * k)), (thick * k).max(1.1), size as usize, size as usize)
}
/// The first part of a set of lines, by length, and the point where it stops.
pub fn part(v: &[Line], t: f32) -> (Vec<Line>, (f32, f32)) {
    let len = |p: &[(f32, f32)]| ((p[1].0 - p[0].0).powi(2) + (p[1].1 - p[0].1).powi(2)).sqrt();
    let mut left = v.iter().flat_map(|l| l.windows(2)).map(len).sum::<f32>() * t.clamp(0.0, 1.0);
    let (mut out, mut at) = (vec![], v.first().map_or((0.0, 0.0), |l| l[0]));
    for l in v {
        let mut o = vec![l[0]];
        for p in l.windows(2) {
            let n = len(p);
            if n >= left { let k = left / n.max(1e-6); at = (p[0].0 + (p[1].0 - p[0].0) * k, p[0].1 + (p[1].1 - p[0].1) * k); o.push(at); out.push(o); return (out, at); }
            left -= n;
            at = p[1];
            o.push(at);
        }
        out.push(o);
    }
    (out, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes() {
        let f = fill(&parse("M2 2h4v4h-4z"), 8, 8);
        assert_eq!((f[3 * 8 + 3], f[0], f.iter().map(|c| *c as u32).sum::<u32>() / 255), (255, 0, 16));
        for d in [NOTE, SEARCH, PALETTE, INFO] { let m = icon(d, 16); assert!(m.iter().any(|c| *c > 200), "{d}"); for l in parse(d) { assert!(l.iter().all(|p| p.0.abs() < 25.0 && p.1.abs() < 25.0), "{d} {l:?}"); } }
        assert_eq!(part(&[vec![(0.0, 0.0), (10.0, 0.0)]], 0.5).1, (5.0, 0.0));
    }
}
