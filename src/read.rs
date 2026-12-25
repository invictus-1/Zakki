//! The words of a page for screen readers: by letter, word, row and line. It only reads. A stretch of text is two places
//! in it; every question looks at the page as it is now, so text that was changed meanwhile only shortens a stretch.
use crate::{access::{Ask, Said}, app::App, buf::Buf, doc::{Doc, Sel}, gfx::R, view};
use std::{ops::Range, sync::Mutex};

/// More than this in one answer would only keep both programs busy.
const MOST: usize = 8 << 20;
/// Steps in one question.
const STEPS: i32 = 100_000;
/// Rows are worked out by the window. Further than this, whole lines are counted.
const ROWS: i32 = 500;

/// How far one step goes. A row is a line as it is on screen, a line ends with Enter.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit { Letter, Word, Row, Line, All }
/// The row that a place is on, its line ending included, if the window can say it.
pub type Rows<'a> = &'a dyn Fn(usize) -> Option<Range<usize>>;

/// The text of a page as it was when it was drawn. It shares its pieces with the page itself.
pub struct Page { pub doc: u64, pub rev: u64, /** Where the selection starts, and the caret. */ pub at: (usize, usize), pub ro: bool, buf: Mutex<Buf> }
/// Never the words: this could end up in a report.
impl std::fmt::Debug for Page { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "a page") } }

impl Page {
    /// Nothing for a note that is locked.
    pub fn new(d: &Doc) -> Option<Page> { if d.shut { return None; } let s = d.main(); Some(Page { doc: d.id, rev: d.rev, at: (s.a, s.h), ro: d.ro || d.locked, buf: Mutex::new(d.buf.clone()) }) }
    fn with<T>(&self, f: impl FnOnce(&Buf) -> T) -> T { f(&self.buf.lock().unwrap_or_else(|e| e.into_inner())) }
    pub fn len(&self) -> usize { self.with(Buf::len) }
    /// The same stretch, inside the text and never through the middle of a character.
    pub fn fit(&self, r: Range<usize>) -> Range<usize> { self.with(|b| { let a = b.floor(r.start); a..b.floor(r.end).max(a) }) }
    /// The words of a stretch. `most` counts as Windows does, below 0 means all.
    pub fn text(&self, r: Range<usize>, most: i32) -> String {
        let most = usize::try_from(most).unwrap_or(MOST).min(MOST);
        self.with(|b| {
            let mut s = b.slice(r.start..r.end.min(b.floor(r.start.saturating_add(most * 3))));
            let mut n = 0;
            if let Some((i, _)) = s.char_indices().find(|(_, c)| { n += c.len_utf16(); n > most }) { s.truncate(i); }
            s
        })
    }

    fn row(&self, p: usize, rows: Rows) -> Range<usize> { rows(p).map(|r| self.fit(r)).filter(|r| r.contains(&p) || r.end == p && p == self.len()).unwrap_or_else(|| self.line(p)) }
    fn line(&self, p: usize) -> Range<usize> { self.with(|b| { let l = b.line_of(p); b.line_start(l)..if l + 1 < b.lines() { b.line_start(l + 1) } else { b.len() } }) }
    /// The next place where a word begins or ends, but never inside a letter: an emoji can be made of several.
    fn word(&self, mut p: usize, step: fn(&Buf, usize) -> usize) -> usize { self.with(|b| loop { let q = step(b, p); if q == p || q == 0 || q >= b.len() || b.on(b.back(q)) == q { return q; } p = q; }) }
    /// The next place after `p` where one ends and another begins.
    fn on(&self, u: Unit, p: usize, rows: Rows) -> usize {
        match u { Unit::Letter => self.with(|b| b.on(p)), Unit::Word => self.word(p, Buf::word_on), Unit::Row => self.row(p, rows).end, Unit::Line => self.line(p).end, Unit::All => self.len() }.min(self.len())
    }
    /// The nearest one before `p`.
    fn back(&self, u: Unit, p: usize, rows: Rows) -> usize {
        if p == 0 { return 0; }
        let before = |f: &dyn Fn(usize) -> Range<usize>| { let r = f(p); if r.start < p { r.start } else { f(self.with(|b| b.back(p))).start } };
        match u { Unit::Letter => self.with(|b| b.back(p)), Unit::Word => self.word(p, Buf::word_back), Unit::Row => before(&|p| self.row(p, rows)), Unit::Line => before(&|p| self.line(p)), Unit::All => 0 }
    }
    /// Where the one begins that `p` is in.
    fn start(&self, u: Unit, p: usize, rows: Rows) -> usize {
        match u {
            Unit::Row => self.row(p, rows).start, Unit::Line => self.line(p).start, Unit::All => 0,
            _ => { let q = self.back(u, p, rows); if self.on(u, q, rows) == p { p } else { q } }
        }
    }
    /// The whole letter, word, row or line that a place is in.
    pub fn whole(&self, u: Unit, p: usize, rows: Rows) -> Range<usize> { let a = self.start(u, p, rows); a..self.on(u, a, rows) }
    fn steps(&self, u: Unit, mut p: usize, n: i32, last: bool, rows: Rows) -> (usize, i32) {
        let u = if u == Unit::Row && n.unsigned_abs() > ROWS as u32 { Unit::Line } else { u };
        let (n, mut done) = (n.clamp(-STEPS, STEPS), 0);
        while done < n { let q = self.on(u, p, rows); if q == p || q == self.len() && !last { break; } (p, done) = (q, done + 1); }
        while done > n && p > 0 { (p, done) = (self.back(u, p, rows), done - 1); }
        (p, done)
    }
    /// The stretch some units further on, and how many it really went. One that is empty stays empty.
    pub fn moved(&self, u: Unit, r: Range<usize>, n: i32, rows: Rows) -> (Range<usize>, i32) {
        if r.is_empty() { let (p, done) = self.steps(u, r.start, n, true, rows); return (p..p, done); }
        // The end of the text is a place to be only if a line begins there.
        let last = u != Unit::All && self.with(|b| b.len() > 0 && b.byte(b.len() - 1) == b'\n');
        let (p, done) = self.steps(u, self.start(u, r.start, rows), n, last, rows);
        (p..self.on(u, p, rows), done)
    }
    /// Only one end of it. If that passes the other, both are there.
    pub fn end_moved(&self, u: Unit, r: Range<usize>, end: bool, n: i32, rows: Rows) -> (Range<usize>, i32) {
        let (p, done) = self.steps(u, if end { r.end } else { r.start }, n, true, rows);
        (put_end(r, end, p), done)
    }
    pub fn find(&self, r: Range<usize>, what: &str, back: bool, any_case: bool) -> Option<Range<usize>> {
        if what.is_empty() { return None; }
        let s = self.text(r.clone(), -1);
        let at = |i: usize| i + r.start;
        if !any_case { return if back { s.rfind(what) } else { s.find(what) }.map(|i| at(i)..at(i + what.len())); }
        let what: Vec<char> = what.chars().flat_map(char::to_lowercase).collect();
        let fits = |i: usize| { let mut k = 0; for (j, c) in s[i..].char_indices() { if k == what.len() { return Some(at(i)..at(i + j)); } for l in c.to_lowercase() { if what.get(k) != Some(&l) { return None; } k += 1; } } (k == what.len()).then(|| at(i)..at(s.len())) };
        if back { s.char_indices().rev().find_map(|(i, _)| fits(i)) } else { s.char_indices().find_map(|(i, _)| fits(i)) }
    }
}
/// A stretch with one end somewhere else.
pub fn put_end(r: Range<usize>, end: bool, p: usize) -> Range<usize> { if end { r.start.min(p)..p } else { p..r.end.max(p) } }

impl App {
    /// What only the window knows: where the words are on screen. The page it is about has to be the one that is open.
    pub fn page_says(&mut self, doc: u64, q: Ask) -> Option<Said> {
        let (o, i) = (self.page_opts(), self.cur);
        let d = &mut self.tabs[i].d;
        if d.id != doc || d.shut { return None; }
        let v = &mut self.view;
        match q {
            Ask::Row(p) => { let p = d.buf.floor(p); Some(Said::Text(v.row_range(&mut self.cv, d, p, &o))) }
            Ask::Point(x, y) => { let p = v.hit(d, x, y).0; Some(Said::Text(p..p)) }
            Ask::Boxes(r) => Some(Said::Boxes(v.boxes(r))),
            Ask::Seen => v.seen_range().map(Said::Text),
            Ask::Select(r) => {
                let r = d.buf.floor(r.start)..d.buf.floor(r.end);
                d.sels = vec![Sel::new(r.start, r.end)];
                self.reveal(false);
                Some(Said::Text(r))
            }
            Ask::Show(p) => {
                let at = view::block(d, d.buf.floor(p));
                if !v.seen.iter().any(|s| s.at == at) && d.hidden(at.0).is_none() { (d.top, d.top_part, d.off) = (at.0, at.1, 0.0); v.scroll(&mut self.cv, d, 0.0, &o); }
                None
            }
        }
    }
}
/// Rectangles as Windows wants them: left, top, width and height, one after another.
pub fn flat(v: &[R], by: (i32, i32)) -> Vec<f64> { v.iter().flat_map(|r| [(r.x + by.0) as f64, (r.y + by.1) as f64, r.w as f64, r.h as f64]).collect() }
