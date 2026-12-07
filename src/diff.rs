//! What differs between two texts. Lines that are there only once in both are matched first, then the parts between them.
use std::{collections::HashMap, hash::{Hash, Hasher}, ops::Range};

/// These lines of one text stand where those of the other do. Either may be none.
#[derive(Clone, Debug, PartialEq)]
pub struct Hunk { pub a: Range<usize>, pub b: Range<usize> }
/// Past this many steps the rest counts as replaced, so that two unlike files take no time.
const STEPS: usize = 1500;

fn hash(s: &str) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut h); h.finish() }
/// One number for each line. Without `spaces`, lines that differ only in those are the same.
pub fn lines(text: &str, spaces: bool) -> Vec<u64> { text.split('\n').map(|l| { let l = l.strip_suffix('\r').unwrap_or(l); if spaces { hash(l) } else { hash(&l.split_whitespace().collect::<String>()) } }).collect() }

pub fn diff(a: &[u64], b: &[u64]) -> Vec<Hunk> {
    let mut out = vec![];
    go(a, b, 0..a.len(), 0..b.len(), &mut out, 0);
    let mut v: Vec<Hunk> = vec![];
    for h in out { match v.last_mut() { Some(l) if l.a.end == h.a.start && l.b.end == h.b.start => { l.a.end = h.a.end; l.b.end = h.b.end; } _ => v.push(h) } }
    v
}
fn go(a: &[u64], b: &[u64], mut x: Range<usize>, mut y: Range<usize>, out: &mut Vec<Hunk>, deep: usize) {
    while !x.is_empty() && !y.is_empty() && a[x.start] == b[y.start] { x.start += 1; y.start += 1; }
    while !x.is_empty() && !y.is_empty() && a[x.end - 1] == b[y.end - 1] { x.end -= 1; y.end -= 1; }
    if x.is_empty() && y.is_empty() { return; }
    if x.is_empty() || y.is_empty() { out.push(Hunk { a: x, b: y }); return; }
    let v = if deep < 40 { once(a, b, &x, &y) } else { vec![] };
    if v.is_empty() { return steps(a, b, x, y, out); }
    let (mut p, mut q) = (x.start, y.start);
    for (i, j) in v { go(a, b, p..i, q..j, out, deep + 1); (p, q) = (i + 1, j + 1); }
    go(a, b, p..x.end, q..y.end, out, deep + 1);
}
/// Lines that are in both parts exactly once, as many as keep the same order.
fn once(a: &[u64], b: &[u64], x: &Range<usize>, y: &Range<usize>) -> Vec<(usize, usize)> {
    let mut m: HashMap<u64, (u32, u32, usize)> = HashMap::with_capacity(x.len());
    for i in x.clone() { m.entry(a[i]).or_default().0 += 1; }
    for j in y.clone() { if let Some(e) = m.get_mut(&b[j]) { e.1 += 1; e.2 = j; } }
    let v: Vec<(usize, usize)> = x.clone().filter_map(|i| m.get(&a[i]).filter(|e| e.0 == 1 && e.1 == 1).map(|e| (i, e.2))).collect();
    // The longest run whose second places also go up.
    let (mut piles, mut before): (Vec<usize>, Vec<usize>) = (vec![], vec![usize::MAX; v.len()]);
    for k in 0..v.len() { let p = piles.partition_point(|t| v[*t].1 < v[k].1); if p > 0 { before[k] = piles[p - 1]; } if p == piles.len() { piles.push(k); } else { piles[p] = k; } }
    let (mut out, mut k) = (vec![], piles.last().copied().unwrap_or(usize::MAX));
    while k != usize::MAX { out.push(v[k]); k = before[k]; }
    out.reverse();
    out
}
/// The fewest lines taken out and put in, the way Myers found it.
fn steps(a: &[u64], b: &[u64], x: Range<usize>, y: Range<usize>, out: &mut Vec<Hunk>) {
    let (n, m) = (x.len() as isize, y.len() as isize);
    let most = STEPS.min((n + m) as usize) as isize;
    let z = most + 1;
    let mut v = vec![0isize; 2 * z as usize + 1];
    let mut trace = vec![];
    for d in 0..=most {
        trace.push(v[(z - d) as usize..=(z + d) as usize].to_vec());
        for k in (-d..=d).step_by(2) {
            let at = |k: isize| v[(z + k) as usize];
            let mut i = if k == -d || k != d && at(k - 1) < at(k + 1) { at(k + 1) } else { at(k - 1) + 1 };
            while i < n && i - k < m && i - k >= 0 && a[x.start + i as usize] == b[y.start + (i - k) as usize] { i += 1; }
            v[(z + k) as usize] = i;
            if i < n || i - k < m { continue; }
            // Back along the way that got here. Everything off the diagonal is a change.
            let (mut i, mut j, mut part) = (n, m, vec![]);
            for d in (1..=d).rev() {
                let t = &trace[d as usize];
                let at = |k: isize| if k.abs() > d { -1 } else { t[(k + d) as usize] };
                let k = i - j;
                let down = k == -d || k != d && at(k - 1) < at(k + 1);
                let i0 = if down { at(k + 1) } else { at(k - 1) };
                let j0 = i0 - if down { k + 1 } else { k - 1 };
                let h = |p: isize, q: isize, r: &Range<usize>| r.start + p as usize..r.start + q as usize;
                part.push(if down { Hunk { a: h(i0, i0, &x), b: h(j0, j0 + 1, &y) } } else { Hunk { a: h(i0, i0 + 1, &x), b: h(j0, j0, &y) } });
                (i, j) = (i0, j0);
            }
            part.reverse();
            out.extend(part);
            return;
        }
    }
    out.push(Hunk { a: x, b: y });
}
/// The row of a line when both texts are laid side by side, with empty rows where one of them has nothing.
pub fn row(v: &[Hunk], l: usize, back: bool) -> usize { l + v.iter().map(|h| if back { (&h.b, &h.a) } else { (&h.a, &h.b) }).take_while(|h| h.0.end <= l).map(|h| h.1.len().saturating_sub(h.0.len())).sum::<usize>() }
fn bits(s: &str) -> Vec<Range<usize>> {
    let kind = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else if c.is_whitespace() { 1 } else { 2 };
    let mut v: Vec<(Range<usize>, i32)> = vec![];
    for (i, c) in s.char_indices() { let (k, e) = (kind(c), i + c.len_utf8()); match v.last_mut() { Some(l) if l.1 == k && k < 2 && c.is_ascii() => l.0.end = e, _ => v.push((i..e, k)) } }
    v.into_iter().map(|b| b.0).collect()
}
/// The words of two lines that differ, in bytes. None if the lines have too little in common.
#[allow(clippy::type_complexity)]
pub fn inside(a: &str, b: &str) -> Option<(Vec<Range<usize>>, Vec<Range<usize>>)> {
    if a.len() > 4000 || b.len() > 4000 { return None; }
    let (x, y) = (bits(a), bits(b));
    let h = |s: &str, v: &[Range<usize>]| v.iter().map(|r| hash(&s[r.clone()])).collect::<Vec<_>>();
    let v = diff(&h(a, &x), &h(b, &y));
    let to = |v: &[Range<usize>], r: &Range<usize>| (!r.is_empty()).then(|| v[r.start].start..v[r.end - 1].end);
    let (p, q): (Vec<_>, Vec<_>) = (v.iter().filter_map(|h| to(&x, &h.a)).collect(), v.iter().filter_map(|h| to(&y, &h.b)).collect());
    let size = |v: &[Range<usize>]| v.iter().map(|r| r.len()).sum::<usize>();
    (size(&p) * 10 <= a.len() * 7 && size(&q) * 10 <= b.len() * 7).then_some((p, q))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Taking the changes over must give exactly the other text.
    fn whole(a: &[u64], b: &[u64]) -> Vec<Hunk> {
        let v = diff(a, b);
        let (mut out, mut i, mut j): (Vec<u64>, usize, usize) = (vec![], 0, 0);
        for h in &v { out.extend(&a[i..h.a.start]); assert_eq!(h.a.start - i, h.b.start - j); out.extend(&b[h.b.clone()]); (i, j) = (h.a.end, h.b.end); }
        out.extend(&a[i..]);
        assert_eq!(out, b);
        v
    }
    #[test]
    fn finds_what_changed() {
        let f = |a: &str, b: &str| whole(&lines(a, true), &lines(b, true));
        assert_eq!(f("a\nb\nc", "a\r\nb\r\nc"), []);
        assert_eq!(f("a\nb\nc\nd", "a\nx\nc\nd\ne"), [Hunk { a: 1..2, b: 1..2 }, Hunk { a: 4..4, b: 4..5 }]);
        assert_eq!(f("}\n}\nx\n}\n}", "}\n}\n}\n}"), [Hunk { a: 2..3, b: 2..2 }]);
        assert!(diff(&lines("a  b\n c", false), &lines("a b\nc ", false)).is_empty());
        let v = f("1\n2\n3\n4\n5", "1\n2\na\nb\n3\n5");
        // Lines that are the same are always in the same row.
        for (a, b) in [(0, 0), (1, 1), (2, 4), (4, 5)] { assert_eq!(row(&v, a, false), row(&v, b, true)); }
        // Odd ones, from a small generator.
        let mut s = 7u64;
        let mut r = |n: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % n };
        for _ in 0..3000 { let k = 1 + r(6); let (n, m) = (r(30), r(30)); let a: Vec<u64> = (0..n).map(|_| r(k)).collect(); let b: Vec<u64> = (0..m).map(|_| r(k)).collect(); whole(&a, &b); }
    }
    #[test]
    fn is_quick_on_unlike_files() {
        let t = std::time::Instant::now();
        let a: Vec<u64> = (0..200_000).map(|i| i % 977).collect();
        let b: Vec<u64> = (0..200_000).map(|i| i * 7 % 991).collect();
        whole(&a, &b);
        assert!(t.elapsed().as_secs() < 5);
    }
    #[test]
    fn marks_the_words() {
        assert_eq!(inside("let x = 10;", "let y = 10;"), Some((vec![4..5], vec![4..5])));
        assert_eq!(inside("日本 a", "日本 b"), Some((vec![7..8], vec![7..8])));
        assert_eq!((inside("one", "two"), inside("", "    two")), (None, None));
    }
}
