//! The text of one file, as a list of small pieces. An edit touches one piece, a copy of the whole text costs almost
//! nothing (pieces are shared until changed), and the pieces of a huge file stay on disk until they are looked at.
use std::{cell::Cell, ops::Range, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}};

const SIZE: usize = 8 << 10;
const MOST: usize = 16 << 10;

#[derive(Clone)]
enum Src { Own(Arc<String>), /** Where it is in the file, and how many bytes there. */ Page(u64, u32) }
#[derive(Clone)]
struct Piece { len: usize, nl: usize, src: Src }

fn stamp(f: &std::fs::File) -> Option<(std::time::SystemTime, u64)> { let m = f.metadata().ok()?; Some((m.modified().ok()?, m.len())) }
/// Reads pieces of a huge file. The newest few stay in memory.
pub struct Pager { file: std::fs::File, enc: &'static encoding_rs::Encoding, near: Mutex<Vec<(u64, Arc<String>)>>, pub broken: AtomicBool, /** Its time and size when it was opened. */ stamp: Option<(std::time::SystemTime, u64)> }
impl Pager {
    pub fn new(file: std::fs::File, enc: &'static encoding_rs::Encoding) -> Pager { let stamp = stamp(&file); Pager { file, enc, near: Mutex::new(vec![]), broken: AtomicBool::new(false), stamp } }
    /// Its bytes are not the ones that the pages were made for any more.
    fn changed(&self) -> bool { self.stamp.is_some() && stamp(&self.file).is_some_and(|s| Some(s) != self.stamp) }
    pub fn read(&self, at: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::os::windows::fs::FileExt;
        let mut n = 0;
        while n < buf.len() { let k = self.file.seek_read(&mut buf[n..], at + n as u64)?; if k == 0 { break; } n += k; }
        Ok(n)
    }
    pub fn copy(&self) -> std::io::Result<std::fs::File> { self.file.try_clone() }
    pub fn decode(&self, b: &[u8]) -> String { self.enc.decode_without_bom_handling(b).0.into_owned() }
    fn get(&self, at: u64, raw: u32, len: usize) -> Arc<String> {
        let mut near = self.near.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = near.iter().position(|p| p.0 == at) { let p = near.remove(i); near.push(p.clone()); return p.1; }
        let mut b = vec![0; raw as usize];
        let s = match self.read(at, &mut b) { Ok(n) if n == b.len() => self.decode(&b), _ => String::new() };
        // The file was changed or its disk is gone. The positions must still add up, so nothing else goes wrong.
        let s = Arc::new(if s.len() == len { s } else { self.broken.store(true, Relaxed); "?".repeat(len) });
        near.push((at, s.clone()));
        if near.len() > 64 { near.remove(0); }
        s
    }
}

#[derive(Clone)]
pub struct Buf { p: Vec<Piece>, len: usize, nl: usize, pager: Option<Arc<Pager>>, /** Piece, its first byte, its first line: where the last look ended. */ hint: Cell<(usize, usize, usize)> }

pub fn newlines(s: &[u8]) -> usize { memchr::memchr_iter(b'\n', s).count() }
/// The last place at or before `i` that does not cut a character.
pub fn floor(s: &str, mut i: usize) -> usize { if i >= s.len() { return s.len(); } while !s.is_char_boundary(i) { i -= 1; } i }

fn split(mut s: &str, out: &mut Vec<Piece>) {
    while !s.is_empty() {
        let n = if s.len() <= MOST { s.len() } else { floor(s, SIZE) };
        out.push(Piece { len: n, nl: newlines(&s.as_bytes()[..n]), src: Src::Own(Arc::new(s[..n].to_string())) });
        s = &s[n..];
    }
}

impl Buf {
    pub fn new(s: &str) -> Buf {
        let mut p = Vec::with_capacity(s.len() / SIZE + 1);
        split(s, &mut p);
        Buf { len: s.len(), nl: p.iter().map(|p| p.nl).sum(), p, pager: None, hint: Cell::default() }
    }
    /// `pages`: place and size in the file, then length and newlines once decoded.
    pub fn paged(pager: Pager, pages: Vec<(u64, u32, usize, usize)>) -> Buf {
        let p: Vec<_> = pages.into_iter().map(|(at, raw, len, nl)| Piece { len, nl, src: Src::Page(at, raw) }).collect();
        Buf { len: p.iter().map(|p| p.len).sum(), nl: p.iter().map(|p| p.nl).sum(), p, pager: Some(Arc::new(pager)), hint: Cell::default() }
    }
    pub fn len(&self) -> usize { self.len }
    pub fn lines(&self) -> usize { self.nl + 1 }
    pub fn is_paged(&self) -> bool { self.pager.is_some() }
    pub fn broken(&self) -> bool { self.pager.as_ref().is_some_and(|p| p.broken.load(Relaxed) || p.changed()) }
    fn text(&self, i: usize) -> Arc<String> { match &self.p[i].src { Src::Own(s) => s.clone(), Src::Page(at, raw) => self.pager.as_ref().unwrap().get(*at, *raw, self.p[i].len) } }

    /// The piece that `ok` settles on, walking from the last one used. `before`: the target is before this place. `past`: it is after it.
    fn walk(&self, before: impl Fn(usize, usize) -> bool, past: impl Fn(usize, usize) -> bool) -> (usize, usize, usize) {
        let (mut i, mut b, mut l) = self.hint.get();
        while i > 0 && before(b, l) { i -= 1; b -= self.p[i].len; l -= self.p[i].nl; }
        while i + 1 < self.p.len() && past(b + self.p[i].len, l + self.p[i].nl) { b += self.p[i].len; l += self.p[i].nl; i += 1; }
        self.hint.set((i, b, l));
        (i, b, l)
    }
    /// The piece with byte `at` in it.
    fn find(&self, at: usize) -> (usize, usize, usize) { self.walk(|b, _| b > at, |b, _| b <= at) }

    pub fn line_of(&self, at: usize) -> usize {
        if self.p.is_empty() { return 0; }
        let at = at.min(self.len);
        let (i, b, l) = self.find(at);
        l + newlines(&self.text(i).as_bytes()[..at - b])
    }
    pub fn line_start(&self, line: usize) -> usize {
        if line == 0 || self.p.is_empty() { return 0; }
        if line > self.nl { return self.len; }
        // The piece that holds newline number `line`.
        let (i, b, l) = self.walk(|_, l| l >= line, |_, l| l < line);
        b + memchr::memchr_iter(b'\n', self.text(i).as_bytes()).nth(line - l - 1).map_or(0, |k| k + 1)
    }
    /// Where the line's own text ends, before its line ending.
    pub fn line_end(&self, line: usize) -> usize {
        if line >= self.nl { return self.len; }
        let e = self.line_start(line + 1).saturating_sub(1).max(self.line_start(line));
        if e > 0 && e > self.line_start(line) && self.byte(e - 1) == b'\r' { e - 1 } else { e }
    }
    pub fn line(&self, line: usize) -> String { self.slice(self.line_start(line)..self.line_end(line)) }
    pub fn byte(&self, at: usize) -> u8 { if at >= self.len { return 0; } let (i, b, _) = self.find(at); self.text(i).as_bytes()[at - b] }
    pub fn each(&self, r: Range<usize>, mut f: impl FnMut(&str)) {
        if r.start >= r.end || self.p.is_empty() { return; }
        let (mut i, mut b, _) = self.find(r.start);
        while i < self.p.len() && b < r.end {
            let t = self.text(i);
            // A place inside a character means the whole character, never a crash.
            f(&t[floor(&t, r.start.max(b) - b)..floor(&t, (r.end - b).min(t.len()))]);
            b += t.len(); i += 1;
        }
    }
    pub fn slice(&self, r: Range<usize>) -> String { let mut s = String::with_capacity(r.end.saturating_sub(r.start)); self.each(r, |t| s.push_str(t)); s }
    pub fn all(&self) -> String { self.slice(0..self.len) }
    /// The nearest place at or before `at` that does not cut a character.
    pub fn floor(&self, at: usize) -> usize { if at >= self.len { return self.len; } let (i, b, _) = self.find(at); b + floor(&self.text(i), at - b) }

    pub fn replace(&mut self, r: Range<usize>, s: &str) {
        debug_assert!(r.start <= r.end && r.end <= self.len);
        if self.p.is_empty() { *self = Buf { pager: self.pager.take(), ..Buf::new(s) }; return; }
        let (i, b, _) = self.find(r.start.min(self.len));
        let (from, gone) = (r.start - b, r.end - r.start);
        self.len = self.len - gone + s.len();
        let old = self.p[i].len;
        if from + gone <= old && old - gone + s.len() <= MOST && matches!(self.p[i].src, Src::Own(_)) && old - gone + s.len() > 0 {
            let p = &mut self.p[i];
            let Src::Own(t) = &mut p.src else { unreachable!() };
            let t = Arc::make_mut(t);
            let lost = newlines(&t.as_bytes()[from..from + gone]);
            t.replace_range(from..from + gone, s);
            let new = newlines(s.as_bytes());
            p.len = t.len(); p.nl = p.nl + new - lost; self.nl = self.nl + new - lost;
            return;
        }
        let (mut j, mut e) = (i, b);
        while j + 1 < self.p.len() && e + self.p[j].len < r.end { e += self.p[j].len; j += 1; }
        let mut t = String::with_capacity(MOST + s.len());
        t.push_str(&self.text(i)[..from]); t.push_str(s); t.push_str(&self.text(j)[r.end - e..]);
        // A crumb joins the next piece, so many small deletions do not leave many small pieces.
        if t.len() < SIZE / 8 && j + 1 < self.p.len() && self.p[j + 1].len <= SIZE { j += 1; t.push_str(&self.text(j)); }
        let mut new = vec![];
        split(&t, &mut new);
        self.nl = self.nl + new.iter().map(|p| p.nl).sum::<usize>() - self.p[i..=j].iter().map(|p| p.nl).sum::<usize>();
        self.p.splice(i..=j, new);
        let (b, l) = if i > 0 && !self.p.is_empty() { let (_, _, l) = self.hint.get(); (b - self.p[i - 1].len, l - self.p[i - 1].nl) } else { (0, 0) };
        self.hint.set((i.saturating_sub(1), b, l));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub struct Rng(pub u64);
    impl Rng { pub fn n(&mut self, most: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % most.max(1) as u64) as usize } }

    fn same(b: &Buf, s: &str, r: &mut Rng) {
        assert_eq!((b.len(), b.lines()), (s.len(), s.matches('\n').count() + 1));
        let at = floor(s, r.n(s.len() + 1));
        assert_eq!(b.line_of(at), s[..at].matches('\n').count());
        let l = r.n(b.lines());
        let want = s.split('\n').nth(l).unwrap();
        assert_eq!(b.line(l), if l + 1 < b.lines() { want.strip_suffix('\r').unwrap_or(want) } else { want });
        assert_eq!(b.floor(at), at);
    }
    /// Thousands of random edits, each checked against a plain string.
    #[test]
    fn random_edits_match_a_string() {
        let mut r = Rng(88172645463325252);
        let bits = ["a", "\n", "\r\n", "日本語", "👩‍👩‍👧 ok", "line of text\n", ""];
        let mut s = "start 日本\r\n".repeat(9000);
        let mut b = Buf::new(&s);
        let first = b.clone();
        for i in 0..6000 {
            let a = floor(&s, r.n(s.len() + 1));
            let e = floor(&s, a + if i % 50 == 0 { r.n(60_000) } else { r.n(12) });
            let e = e.max(a);
            let mut t = bits[r.n(bits.len())].to_string();
            if i % 97 == 0 { t = t.repeat(r.n(5000)); }
            s.replace_range(a..e, &t);
            b.replace(a..e, &t);
            same(&b, &s, &mut r);
        }
        assert_eq!(b.all(), s);
        assert_eq!(first.all(), "start 日本\r\n".repeat(9000), "a copy taken earlier does not change");
        b.replace(0..b.len(), "");
        assert_eq!((b.len(), b.lines(), b.line(0).as_str()), (0, 1, ""));
        b.replace(0..0, "x\ny");
        assert_eq!((b.line(1).as_str(), b.line_start(1)), ("y", 2));
    }
}
