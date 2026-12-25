//! One open file: its text, carets, undo, colours' state, folds and marks, and every way of changing it.
//! All changes go through `apply`. It replaces exactly the ranges it is given and nothing else.
use crate::{buf::Buf, enc::{self, Enc, Eol}, lang::{self, Kind, LANGS}, md, tools};
use std::{collections::BTreeSet, ops::Range, path::PathBuf, time::{Duration, Instant, SystemTime}};
use unicode_segmentation::UnicodeSegmentation;

/// Where a selection began, where its caret is, and the column that up and down try to keep.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sel { pub a: usize, pub h: usize, pub x: Option<f32> }
impl Sel {
    pub fn at(p: usize) -> Sel { Sel { a: p, h: p, x: None } }
    pub fn new(a: usize, h: usize) -> Sel { Sel { a, h, x: None } }
    pub fn range(&self) -> Range<usize> { self.a.min(self.h)..self.a.max(self.h) }
    pub fn empty(&self) -> bool { self.a == self.h }
}

#[derive(Clone, Debug)]
pub struct Op { pub at: usize, pub del: String, pub ins: String }
enum Act { Ops(Vec<Op>), /** Too much to keep as words: the whole text before and after, which share their pieces. */ Whole(Buf, Buf) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why { Type, Back, Other }
struct Step { act: Act, before: Vec<Sel>, after: Vec<Sel>, why: Why, when: Instant, id: u64 }
/// Where the carets go after a change.
pub enum Then { /** Behind each piece put in. */ End, /** Each piece put in is selected. */ Select, /** Where they were, moved along with the text. */ Stay, At(Vec<Sel>) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark { Changed, Added, /** Lines are gone here. */ Gone }
/// Which lines stay in sight.
#[derive(Clone)]
pub enum Sift { Errors, Warnings, Match(crate::find::Finder) }

pub struct Doc {
    pub id: u64, pub path: Option<PathBuf>, pub name: String,
    pub buf: Buf, pub enc: Enc, pub eol: Eol, pub lang: usize,
    /** The language was worked out from the text. */ pub detected: bool, /** It may still be. */ pub auto: bool,
    /** Not text, or too odd to write back. */ pub locked: bool, /** Shown as numbers, which can be typed over. */ pub hex: bool, /** Not all of it is here as it was, so it is never written. */ pub part: bool, /** Gone when its tab closes: the output of a program, or a text to compare with. */ pub brief: bool, pub pinned: bool,
    /** Lives in the notes folder, saves itself, and takes its file name from its first line. */ pub own_name: bool,
    /** The file's time and size when it was last read or written. */ pub disk: Option<(SystemTime, u64)>, pub gone: bool,
    pub sels: Vec<Sel>, undo: Vec<Step>, redo: Vec<Step>, now: u64, saved: u64, last: u64,
    pub rev: u64, /** The revision that the recovery file holds. */ pub kept: u64, pub touched: Instant,
    /** What each line starts inside of: a comment, a string, a code block. */ states: Vec<u32>,
    pub folds: Vec<(usize, usize)>, pub marks: BTreeSet<usize>, pub changed: Vec<(usize, usize, Mark)>,
    pub top: usize, pub top_part: usize, pub off: f32, pub left: f32,
    pub tab: usize, pub spaces: bool, pub over: bool,
    /** The person wants this tab left as it is. */ pub ro: bool, /** Its tab's colour, 0 for none. */ pub color: u8, /** Words that keep a colour, and which. */ pub paints: Vec<(String, u8)>,
    /** Its file is locked with this. */ pub key: Option<std::sync::Arc<crate::lock::Key>>, /** Locked, and the password is not known yet. */ pub shut: bool, /** How often in a row its locked file could not be written. */ pub missed: u8, /** The title that other notes link to. */ pub was: Option<String>,
    /** Closing brackets that Zakki put in. Only these are stepped over. */ closers: Vec<usize>,
    /** The places of a snippet, and the number that is being filled in. */ pub stops: Vec<(u32, Range<usize>)>, pub stop: u32, /** The folder a program ran in, for the files that its output names. Two: what is compared. */ pub base: Vec<PathBuf>, /** What changed since the last commit. */ pub git: Option<crate::git::Marks>,
    /** Only some lines are shown. */ pub sift: Option<Sift>, /** A text file that shows its bold words. */ pub styled: bool, /** The file this was found out for. */ pub styled_for: Option<PathBuf>, /** A text file that looks like a note. Worked out before each picture. */ pub soft: bool, /** What was chosen for this file. */ pub as_note: Option<bool>, /** How its text wants to be shown. */ pub txt: lang::Txt, /** No fold is inside another, so they can be looked up fast. */ flat: bool,
}

/// A number that no other tab has, however many are made at once.
pub fn fresh_id() -> u64 { static LAST: std::sync::Mutex<u64> = std::sync::Mutex::new(0); let t = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64) * 64; let mut l = LAST.lock().unwrap(); *l = t.max(*l + 1); *l }

impl Doc {
    pub fn new(text: &str) -> Doc {
        Doc { id: fresh_id(), path: None, name: String::new(), buf: Buf::new(text), enc: enc::UTF8, eol: Eol::Crlf, lang: lang::NOTE, detected: false, auto: true, locked: false, hex: false, part: false, brief: false, pinned: false, own_name: false, disk: None, gone: false, sels: vec![Sel::default()], undo: vec![], redo: vec![], now: 0, saved: 0, last: 0,
            rev: 1, kept: 1, touched: Instant::now(), states: vec![], folds: vec![], marks: BTreeSet::new(), changed: vec![], top: 0, top_part: 0, off: 0.0, left: 0.0, tab: 4, spaces: true, over: false, ro: false, color: 0, paints: vec![], key: None, missed: 0, shut: false, was: None, closers: vec![], stops: vec![], stop: 0, base: vec![], git: None, sift: None, styled: false, styled_for: None, soft: false, as_note: None, txt: lang::Txt::Words, flat: false }
    }
    /// What the opened file says about being changed.
    pub fn take(&mut self, hex: bool, lossy: bool) { (self.hex, self.part, self.locked) = (hex, lossy, hex || lossy); if hex { self.lang = lang::TEXT; } }
    /// Types over a number or a letter of a file that is shown as numbers. At its end, the file gets longer.
    pub fn hex_type(&mut self, c: char) -> bool {
        if !self.hex || self.part || self.ro || !c.is_ascii() || c.is_control() { return false; }
        let p = self.main().h;
        let l = self.buf.line_of(p);
        let (start, row) = (self.buf.line_start(l), self.buf.line(l));
        let mut b = enc::hex_bytes(&row);
        // Under a row that is not full yet, typing goes on in that row.
        if row.is_empty() && l > 0 { let n = enc::hex_bytes(&self.buf.line(l - 1)).len(); if n < 16 { let q = self.buf.line_start(l - 1) + enc::hex_col(n); self.sels = vec![Sel::at(q.min(self.buf.line_end(l - 1)))]; return self.hex_type(c); } }
        // Only the last row can have room, or be there before its bytes are.
        let last = (l + 2 >= self.buf.lines() && b.len() < 16 || row.is_empty()) as usize;
        let col = p - start;
        let letters = col >= 60 - (col == 59) as usize;
        let k = if letters { (col.max(60) - 60).min(15) } else { (0..16).find(|k| enc::hex_col(*k) + 1 >= col).unwrap_or(15) };
        let k = if row.is_empty() { 0 } else { k };
        if k >= b.len() + last || k > b.len() { return false; }
        let low = !letters && col == enc::hex_col(k) + 1 && k < b.len();
        let new = k == b.len();
        if new { b.push(0); }
        if letters { b[k] = c as u8; } else { let Some(d) = c.to_digit(16) else { return false }; let d = d as u8; b[k] = if low { b[k] & 0xf0 | d } else if new { d << 4 } else { b[k] & 15 | d << 4 }; }
        let at = if row.is_empty() { if l == 0 { 0 } else { let above = self.buf.line(l - 1); usize::from_str_radix(above.get(..8).unwrap_or("0"), 16).unwrap_or(0) + 16 } } else { usize::from_str_radix(row.get(..8).unwrap_or("0"), 16).unwrap_or(0) };
        let text = enc::hex_row(at, &b);
        let end = row.is_empty() || l + 1 >= self.buf.lines();
        // On to the next digit or letter, over to the next row after the last one.
        let to = if letters { if k == 15 { start + text.len() + 1 + 60 } else { start + 61 + k } } else if !low { start + enc::hex_col(k) + 1 } else if k == 15 { start + text.len() + 1 + 10 } else { start + enc::hex_col(k + 1) };
        let all = if end { text + "\n" } else { text };
        let size = self.buf.len() - row.len() + all.len();
        self.locked = false;
        self.apply(vec![(start..start + row.len(), all)], Then::At(vec![Sel::at(to.min(size))]), Why::Other);
        self.locked = true;
        true
    }
    /// Adds what a program says to the end, and lets go of the oldest when it is too much.
    pub fn feed(&mut self, s: &str) {
        let n = self.buf.len();
        let l = self.buf.lines() - 1;
        self.buf.replace(n..n, s);
        self.lines_moved(l, 0, crate::buf::newlines(s.as_bytes()));
        if self.buf.len() > 4 << 20 { let cut = self.buf.line_start(self.buf.line_of(self.buf.floor(1 << 20))); self.buf.replace(0..cut, ""); self.lines_moved(0, usize::MAX, 0); }
        let end = self.buf.len();
        for x in &mut self.sels { *x = Sel::new(self.buf.floor(x.a.min(end)), self.buf.floor(x.h.min(end))); }
        self.top = self.top.min(self.buf.lines() - 1);
        self.rev += 1;
        (self.kept, self.saved) = (self.rev, self.now);
    }
    pub fn dirty(&self) -> bool { self.now != self.saved }
    pub fn set_saved(&mut self) { self.saved = self.now; self.changed.clear(); }
    pub fn set_dirty(&mut self) { self.saved = u64::MAX; }
    pub fn is_note(&self) -> bool { LANGS[self.lang].kind == Kind::Note }
    /// Folding, the map and exact colours need every line, which is too many here.
    pub fn huge(&self) -> bool { self.buf.len() > 200 << 20 }
    pub fn main(&self) -> Sel { *self.sels.last().unwrap() }
    pub fn set_lang(&mut self, l: usize) { self.lang = l; self.states.clear(); self.folds.clear(); self.rev += 1; }
    pub fn guess_indent(&mut self) {
        let (mut tabs, mut n) = (0, [0usize; 9]);
        let mut before = 0;
        for i in 0..self.buf.lines().min(400) {
            let a = self.buf.line_start(i);
            let s = self.buf.slice(a..self.buf.line_end(i).min(self.buf.floor(a + 64)).max(a));
            if s.starts_with('\t') { tabs += 1; continue; }
            let w = s.len() - s.trim_start_matches(' ').len();
            if s.trim().is_empty() { continue; }
            let d = w.abs_diff(before);
            if (2..=8).contains(&d) { n[d] += 1; }
            before = w;
        }
        let best = [4, 2, 8, 3].into_iter().max_by_key(|k| n[*k] * 10 + (*k == 4) as usize).unwrap();
        if tabs > n.iter().sum::<usize>() { self.spaces = false; } else if n[best] > 0 { self.spaces = true; self.tab = best; }
    }

    // ---- changing ----

    /// `edits` are in order and do not overlap.
    pub fn apply(&mut self, edits: Vec<(Range<usize>, String)>, then: Then, why: Why) {
        if self.locked || self.ro || edits.is_empty() { return; }
        debug_assert!(edits.windows(2).all(|w| w[0].0.end <= w[1].0.start));
        let before = self.sels.clone();
        let many = edits.len() > 500;
        let size: usize = edits.iter().map(|e| e.0.len() + e.1.len()).sum();
        let whole = (size > 4 << 20 || edits.len() > 2000).then(|| self.buf.clone());
        let mut ops = vec![];
        if many { self.lines_moved(self.buf.line_of(edits[0].0.start), usize::MAX, 0); }
        for (r, s) in edits.iter().rev() {
            let l = self.buf.line_of(r.start);
            let lost = self.buf.line_of(r.end) - l;
            let got = crate::buf::newlines(s.as_bytes());
            if whole.is_none() { ops.push(Op { at: r.start, del: self.buf.slice(r.clone()), ins: s.clone() }); }
            self.buf.replace(r.clone(), s);
            if !many { self.lines_moved(l, lost, got); self.paint_mark(l, lost, got); }
        }
        ops.reverse();
        if many { let (a, b) = (self.buf.line_of(edits[0].0.start), edits.len()); self.changed = vec![(a, a + b.min(self.buf.lines() - a), Mark::Changed)]; }
        if !self.closers.is_empty() { self.closers = self.closers.iter().filter_map(|c| { let mut d = 0isize; for (r, s) in &edits { if *c >= r.end { d += s.len() as isize - r.len() as isize; } else if *c >= r.start { return None; } else { break; } } Some((*c as isize + d) as usize) }).collect(); }
        self.move_stops(&edits);
        let mut d = 0isize;
        let places: Vec<Sel> = edits.iter().map(|(r, s)| { let a = (r.start as isize + d) as usize; d += s.len() as isize - r.len() as isize; Sel::new(a, a + s.len()) }).collect();
        self.sels = match then {
            Then::End => places.iter().map(|p| Sel::at(p.h)).collect(),
            Then::Select => places,
            Then::At(v) => v,
            Then::Stay => {
                let go = |p: usize| { let mut d = 0isize; for (r, s) in &edits { if p >= r.end { d += s.len() as isize - r.len() as isize; } else if p > r.start { return (r.start as isize + d) as usize + (p - r.start).min(s.len()); } else { break; } } (p as isize + d) as usize };
                before.iter().map(|s| Sel::new(self.buf.floor(go(s.a)), self.buf.floor(go(s.h)))).collect()
            }
        };
        self.tidy();
        self.redo.clear();
        self.last += 1;
        let (id, after) = (self.last, self.sels.clone());
        self.now = id;
        self.touch();
        if let (Some(p), None) = (self.undo.last_mut(), &whole) {
            // Letters typed one after another are undone together.
            if p.why == why && why != Why::Other && p.after == before && p.when.elapsed() < Duration::from_millis(1500) && p.id != self.saved { if let Act::Ops(old) = &mut p.act { if join(old, &ops, why) { p.after = after; p.when = Instant::now(); p.id = id; return; } } }
        }
        let act = match whole { Some(b) => Act::Whole(b, self.buf.clone()), None => Act::Ops(ops) };
        self.undo.push(Step { act, before, after, why, when: Instant::now(), id });
    }
    fn touch(&mut self) { self.rev += 1; self.touched = Instant::now(); }
    pub fn undo(&mut self, back: bool) -> bool {
        if self.ro || self.locked && (!self.hex || self.part) { return false; }
        self.closers.clear();
        self.stops.clear();
        let Some(s) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return false };
        match &s.act {
            Act::Whole(a, b) => { self.buf = if back { a } else { b }.clone(); self.lines_moved(0, usize::MAX, 0); }
            Act::Ops(v) => {
                let mut d: isize = if back { v.iter().map(|o| o.ins.len() as isize - o.del.len() as isize).sum() } else { 0 };
                let mut go = |o: &Op| {
                    let (gone, put) = if back { d -= o.ins.len() as isize - o.del.len() as isize; (&o.ins, &o.del) } else { (&o.del, &o.ins) };
                    let at = (o.at as isize + d) as usize;
                    let l = self.buf.line_of(at);
                    self.buf.replace(at..at + gone.len(), put);
                    if v.len() <= 500 { let (a, b) = (crate::buf::newlines(gone.as_bytes()), crate::buf::newlines(put.as_bytes())); self.lines_moved(l, a, b); self.paint_mark(l, a, b); }
                };
                // Undoing goes by the places after the change, from the last; doing again by those before it.
                v.iter().rev().for_each(&mut go);
                if v.len() > 500 { self.lines_moved(0, usize::MAX, 0); }
            }
        }
        self.sels = if back { &s.before } else { &s.after }.clone();
        if back { self.redo.push(s); self.now = self.undo.last().map_or(0, |s| s.id); } else { self.now = s.id; self.undo.push(s); }
        if !self.dirty() { self.changed.clear(); }
        self.tidy();
        self.touch();
        // Old Mac line endings were taken back: the text has its own again.
        if self.eol == Eol::Cr && self.buf.lines() > 1 && self.buf.line_start(1) > self.buf.line_end(0) + 1 { self.eol = Eol::Crlf; }
        true
    }
    pub fn can_undo(&self) -> (bool, bool) { (!self.undo.is_empty(), !self.redo.is_empty()) }
    /// In order, inside the text, and carets that meet become one.
    pub fn tidy(&mut self) {
        let end = self.buf.len();
        for s in &mut self.sels { s.a = s.a.min(end); s.h = s.h.min(end); }
        if self.sels.is_empty() { self.sels.push(Sel::at(0)); }
        if self.sels.len() == 1 { return; }
        let main = self.main();
        self.sels.sort_by_key(|s| (s.range().start, s.range().end));
        let mut out: Vec<Sel> = vec![];
        for s in self.sels.drain(..) {
            if let Some(p) = out.last_mut() {
                let (x, y) = (p.range(), s.range());
                if y.start < x.end || y.start == x.end && (x.is_empty() || y.is_empty()) { let r = x.start..x.end.max(y.end); let fwd = if y.is_empty() { p.h >= p.a } else { s.h >= s.a }; *p = if fwd { Sel::new(r.start, r.end) } else { Sel::new(r.end, r.start) }; continue; }
            }
            out.push(s);
        }
        // The newest caret stays last, because it is the one that is followed.
        if let Some(i) = out.iter().position(|s| s.range().start <= main.h && s.range().end >= main.h) { let m = out.remove(i); out.push(m); }
        self.sels = out;
    }
    fn sorted(&self) -> Vec<Sel> { let mut v = self.sels.clone(); v.sort_by_key(|s| s.range().start); v }

    // ---- what moves with the lines ----

    fn lines_moved(&mut self, l: usize, lost: usize, got: usize) {
        if lost == usize::MAX { self.states.truncate(l + 1); self.folds.clear(); self.marks.retain(|m| *m < l); self.changed.clear(); return; }
        if lost != 0 || got != 0 {
            let go = |x: usize| if x <= l { x } else if x <= l + lost { l } else { x - lost + got };
            if !self.marks.is_empty() { self.marks = self.marks.iter().map(|m| go(*m)).collect(); }
            self.folds.retain(|f| f.1 < l || f.0 > l + lost || f.0 < l && f.1 >= l + lost);
            for f in &mut self.folds { *f = (go(f.0), go(f.1)); }
            self.folds.retain(|f| f.1 > f.0);
            for c in &mut self.changed { c.0 = go(c.0); c.1 = go(c.1).max(c.0); }
        }
        if self.states.len() > l + 1 {
            let e = (l + 1 + lost).min(self.states.len());
            self.states.splice(l + 1..e, std::iter::repeat_n(u32::MAX, got));
            // Read on until the lines agree with what was known before.
            let (mut i, stop) = (l, l + got + 5000);
            while i + 1 < self.states.len() {
                let st = self.step(i, self.states[i]);
                if i >= l + got && self.states[i + 1] == st { return; }
                self.states[i + 1] = st;
                i += 1;
                if i > stop { self.states.truncate(i + 1); return; }
            }
        }
    }
    fn paint_mark(&mut self, l: usize, lost: usize, got: usize) {
        if self.path.is_none() { return; }
        let mut put = |a: usize, b: usize, m: Mark| {
            if let Some(c) = self.changed.iter_mut().find(|c| c.2 == m && a <= c.1 && b >= c.0 || c.2 == Mark::Added && a >= c.0 && b <= c.1) { if c.2 == m { c.0 = c.0.min(a); c.1 = c.1.max(b); } return; }
            if self.changed.len() < 5000 { self.changed.push((a, b, m)); }
        };
        put(l, l + 1, Mark::Changed);
        if got > lost { put(l + 1 + lost, l + 1 + got, Mark::Added); }
    }
    /// Lines were taken out above this one. Past the last line too.
    pub fn gone_at(&self, l: usize) -> bool { self.git.as_ref().is_some_and(|g| g.iter().any(|m| m.2 == Mark::Gone && m.0 == l)) }
    /// What a line starts inside of, if that was read already.
    pub fn known(&self, l: usize) -> u32 { self.states.get(l).copied().unwrap_or(0) }
    pub fn mark_of(&self, l: usize) -> Option<Mark> {
        if let Some(g) = &self.git { return g.get(g.partition_point(|m| m.1 <= l)).filter(|m| m.0 <= l).map(|m| m.2); }
        self.changed.iter().filter(|c| (c.0..c.1).contains(&l)).map(|c| c.2).max_by_key(|m| *m == Mark::Added)
    }
    fn step(&self, i: usize, st: u32) -> u32 { let s = self.buf.slice(self.buf.line_start(i)..self.buf.line_end(i).min(self.buf.line_start(i) + 20_000)); if self.is_note() { md::next(&s, st) } else { lang::paint(self.lang, &s, st, &mut vec![]) } }
    /// What line `l` starts inside of. Far from anything known, it looks back a little and guesses.
    pub fn state(&mut self, l: usize) -> u32 {
        if LANGS[self.lang].kind == Kind::Text { return 0; }
        if self.states.is_empty() { self.states.push(0); }
        if l < self.states.len() { return self.states[l]; }
        if self.huge() || l - self.states.len() > 20_000 { return (l.saturating_sub(100)..l).fold(0, |st, i| self.step(i, st)); }
        self.read_on(l + 1);
        self.states[l]
    }
    fn read_on(&mut self, to: usize) { while self.states.len() < to { let i = self.states.len() - 1; let st = self.step(i, self.states[i]); self.states.push(st); } }
    /// Reads some more lines in a quiet moment. True if there are still more.
    pub fn idle(&mut self) -> bool {
        if self.huge() || LANGS[self.lang].kind == Kind::Text { return false; }
        if self.states.is_empty() { self.states.push(0); }
        let n = self.buf.lines();
        self.read_on(n.min(self.states.len() + 10_000));
        self.states.len() < n
    }

    // ---- moving ----

    fn near(&self, p: usize) -> (usize, String) { self.buf.near(p) }
    pub fn next(&self, p: usize) -> usize { self.buf.on(p) }
    pub fn prev(&self, p: usize) -> usize { self.buf.back(p) }
    pub fn next_word(&self, p: usize) -> usize { self.buf.word_on(p) }
    pub fn prev_word(&self, p: usize) -> usize { self.buf.word_back(p) }
    pub fn word(&self, p: usize) -> Range<usize> {
        let (a, s) = self.near(p);
        let i = (p - a).min(s.len());
        let c = s[i..].chars().next().filter(|c| class(*c) != 0).or_else(|| s[..i].chars().next_back()).or_else(|| s[i..].chars().next());
        let Some(k) = c.map(class) else { return p..p };
        let b = s[..i].rfind(|x| class(x) != k).map_or(0, |j| j + s[j..].chars().next().unwrap().len_utf8());
        a + b..a + i + s[i..].find(|x| class(x) != k).unwrap_or(s.len() - i)
    }
    /// The first letter of the line, or its very start if already there.
    pub fn home(&self, p: usize) -> usize { let l = self.buf.line_of(p); let a = self.buf.line_start(l); let s = self.buf.line(l); let t = a + s.len() - s.trim_start().len(); if p == t || s.trim().is_empty() { a } else { t } }
    pub fn each(&mut self, keep: bool, f: impl Fn(&Doc, Sel) -> usize) { let v: Vec<Sel> = self.sels.iter().map(|s| { let h = f(self, *s); Sel::new(if keep { s.a } else { h }, h) }).collect(); self.sels = v; self.tidy(); }
    /// The bracket that belongs to the one beside the caret.
    pub fn bracket(&self, p: usize) -> Option<(usize, usize)> {
        const P: &[u8] = b"()[]{}";
        let at = [p.checked_sub(1), Some(p)].into_iter().flatten().rev().find(|i| *i < self.buf.len() && P.contains(&self.buf.byte(*i)))?;
        let c = self.buf.byte(at);
        let k = P.iter().position(|x| *x == c)?;
        let (other, fwd) = (P[k ^ 1], k % 2 == 0);
        const FAR: usize = 100_000;
        let r = if fwd { at..self.buf.len().min(at + FAR) } else { at.saturating_sub(FAR)..at + 1 };
        let mut t = Vec::with_capacity(r.len());
        self.buf.each(self.buf.floor(r.start)..self.buf.floor(r.end).max(at + 1), |s| t.extend_from_slice(s.as_bytes()));
        let from = self.buf.floor(r.start);
        let mut d = 0;
        let mut hit = |(i, b): (usize, &u8)| { if *b == c { d += 1; } else if *b == other { d -= 1; } (d == 0).then_some(from + i) };
        if fwd { t.iter().enumerate().find_map(&mut hit) } else { t.iter().enumerate().rev().find_map(&mut hit) }.map(|o| (at, o))
    }

    // ---- typing ----

    /// Puts text in at every caret. A selection is replaced; text in front of a caret never is, unless overtype is on.
    pub fn insert(&mut self, s: &str, why: Why) {
        let over = self.over && why == Why::Type;
        let edits = self.sorted().iter().map(|x| { let mut r = x.range(); if over && r.is_empty() && r.end < self.buf.line_end(self.buf.line_of(r.end)) { r.end = self.next(r.end); } (r, s.to_string()) }).collect();
        self.apply(edits, Then::End, why);
    }
    /// One paste is one step. As many lines as carets: each caret gets one.
    pub fn paste(&mut self, s: &str) {
        let parts: Vec<&str> = s.split(self.eol.str()).collect();
        let v = self.sorted();
        if v.len() > 1 && parts.len() == v.len() { self.apply(v.iter().zip(parts).map(|(x, p)| (x.range(), p.into())).collect(), Then::End, Why::Other); } else { self.insert(s, Why::Other); }
    }
    /// Types a bracket or a quote together with the one that closes it. With words selected, it goes around them. False if the letter is just a letter here.
    pub fn pair(&mut self, c: char) -> bool {
        let kind = LANGS[self.lang].kind;
        if self.over || self.locked || self.ro || !c.is_ascii_punctuation() || kind == Kind::Text { return false; }
        let (v, note) = (self.sorted(), kind == Kind::Note);
        if !self.closers.is_empty() { let on: Vec<usize> = v.iter().map(|s| self.buf.line_of(s.h)).collect(); let old = std::mem::take(&mut self.closers); self.closers = old.into_iter().filter(|c| *c < self.buf.len() && on.contains(&self.buf.line_of(*c))).collect(); }
        // Over the closing one that Zakki put in itself. One that the person typed is never swallowed.
        if v.iter().all(|s| s.empty() && self.closers.contains(&s.h) && self.buf.byte(s.h) == c as u8) { self.closers.retain(|p| !v.iter().any(|s| s.h == *p)); self.each(false, |_, s| s.h + 1); return true; }
        let close = match c { '(' => ')', '[' => ']', '{' if !note => '}', '"' | '\'' if !note => c, '`' => c, '*' | '=' if note => c, _ => return false };
        if v.iter().all(|s| !s.empty()) {
            let mut e = vec![];
            for s in &v { let r = s.range(); e.push((r.start..r.start, c.to_string())); e.push((r.end..r.end, close.to_string())); }
            let to = v.iter().enumerate().map(|(i, s)| Sel::new(s.a + 2 * i + 1, s.h + 2 * i + 1)).collect();
            self.apply(e, Then::At(to), Why::Other);
            return true;
        }
        let quote = c == close;
        if note || v.iter().any(|s| !s.empty()) || quote && !lang::quotes(self.lang).contains(c) { return false; }
        for s in &v {
            let l = self.buf.line_of(s.h);
            let a = self.buf.line_start(l);
            if s.h - a > 4000 { return false; }
            let (line, next) = (self.buf.slice(a..s.h), self.buf.slice(s.h..self.buf.floor((s.h + 4).min(self.buf.len())).max(s.h)));
            if next.chars().next().is_some_and(|n| !n.is_whitespace() && !matches!(n, ')' | ']' | '}' | ',' | ';' | ':')) { return false; }
            // Behind a letter a quote ends something, unless it is the f of Python's f"".
            let word = &line[line.char_indices().rev().take_while(|c| c.1.is_alphanumeric() || c.1 == '_').last().map_or(line.len(), |c| c.0)..];
            if quote && (line.ends_with([c, '\\']) || !word.is_empty() && (word.len() > 2 || !word.chars().all(|c| "rbfuRBFUL".contains(c)))) { return false; }
            let st = self.state(l);
            let mut runs = vec![];
            lang::paint(self.lang, &line, st, &mut runs);
            // Inside a text or a comment, an open end means that it goes on.
            if let Some(r) = runs.last().filter(|r| matches!(r.1, lang::COM | lang::STR)) { let mut more = vec![]; lang::paint(self.lang, &format!("{line}a"), st, &mut more); if more.last().is_some_and(|m| m.1 == r.1) { return false; } }
        }
        let to: Vec<Sel> = v.iter().enumerate().map(|(i, s)| Sel::at(s.h + 2 * i + 1)).collect();
        let at: Vec<usize> = to.iter().map(|s| s.h).collect();
        self.apply(v.iter().map(|s| (s.h..s.h, format!("{c}{close}"))).collect(), Then::At(to), Why::Other);
        self.closers.extend(at);
        true
    }
    /// Puts something in the same column of many lines: at every caret, in the selected lines, or from the caret down. Short lines get spaces.
    pub fn fill_column(&mut self, f: impl Fn(usize) -> String) -> usize {
        let v = self.sorted();
        if v.len() > 1 { let n = v.len(); self.apply(v.iter().enumerate().map(|(i, s)| (s.range(), f(i))).collect(), Then::End, Why::Other); return n; }
        let r = v[0].range();
        let a = self.buf.line_of(r.start);
        let many = self.buf.line_of(r.end) > a;
        let b = if many { *self.lines().last().unwrap() } else { let n = self.buf.lines() - 1; if n > a && self.buf.line_start(n) == self.buf.len() { n - 1 } else { n } };
        let wide = |s: &str| s.chars().fold(0, |n, c| if c == '\t' { n + self.tab - n % self.tab } else { n + 1 });
        let col = wide(&self.buf.slice(self.buf.line_start(a)..r.start));
        let e: Vec<_> = (a..=b).enumerate().map(|(i, l)| {
            let (p, s) = (self.buf.line_start(l), self.buf.line(l));
            let (mut n, mut k) = (0, s.len());
            for (j, c) in s.char_indices() { if n >= col { k = j; break; } n += if c == '\t' { self.tab - n % self.tab } else { 1 }; }
            (p + k..p + k, if n < col { " ".repeat(col - n) } else { String::new() } + &f(i))
        }).collect();
        let n = e.len();
        self.apply(e, Then::End, Why::Other);
        // One caret again, behind the first.
        let first = self.sorted()[0];
        self.sels = vec![first];
        n
    }
    /// Takes bytes out of a file that is shown as numbers, or puts a new 00 in.
    pub fn hex_edit(&mut self, add: bool) -> bool {
        if !self.hex || self.part || self.ro { return false; }
        let index = |p: usize| { let l = self.buf.line_of(p); let col = p - self.buf.line_start(l); l * 16 + if col >= 59 { (col.max(60) - 60).min(15) } else { (0..16).find(|k| enc::hex_col(*k) + 1 >= col).unwrap_or(15) } };
        let r = self.main().range();
        let from = index(r.start);
        let l = from / 16;
        let a = self.buf.line_start(l);
        let mut b: Vec<u8> = self.buf.slice(a..self.buf.len()).lines().flat_map(enc::hex_bytes).collect();
        let k = from % 16;
        if k > b.len() || k == b.len() && !add { return false; }
        if add { b.insert(k, 0); } else { let to = if r.is_empty() { k + 1 } else { index(self.prev(r.end)) - l * 16 + 1 }; b.drain(k..to.clamp(k + 1, b.len())); }
        let s: String = b.chunks(16).enumerate().map(|(i, r)| enc::hex_row((l + i) * 16, r) + "\n").collect();
        let to = (a + enc::hex_col(k)).min(a + s.len());
        self.locked = false;
        let end = self.buf.len();
        self.apply(vec![(a..end, s)], Then::At(vec![Sel::at(to)]), Why::Other);
        self.locked = true;
        true
    }
    /// Hides the selected lines under the one above them.
    pub fn hide_lines(&mut self) -> bool {
        let v = self.lines();
        let (a, b) = (v[0].saturating_sub(1), v[v.len() - 1]);
        if b <= a || self.huge() { return false; }
        self.folds.retain(|f| f.1 < a || f.0 > b || f.0 < a && f.1 > b);
        self.folds.push((a, b));
        self.folds.sort();
        self.flat = false;
        self.sels = vec![Sel::at(self.buf.line_end(a))];
        true
    }
    pub fn typed(&mut self, c: char) {
        // A closing brace on an empty line goes back under its opening one.
        if matches!(c, '}' | ')' | ']') && !self.over && self.sels.len() == 1 && self.main().empty() && LANGS[self.lang].kind != Kind::Note {
            let p = self.main().h;
            let a = self.buf.line_start(self.buf.line_of(p));
            let lead = self.buf.slice(a..p);
            if !lead.is_empty() && lead.trim().is_empty() {
                let mut t = self.buf.slice(self.buf.floor(a.saturating_sub(50_000))..a);
                t.push(c);
                let open = match c { '}' => '{', ')' => '(', _ => '[' };
                let mut d = 0;
                if let Some((i, _)) = t.char_indices().rev().find(|(_, x)| { if *x == c { d += 1; } else if *x == open { d -= 1; } d == 0 }) {
                    let s = t[..i].rfind('\n').map_or(0, |i| i + 1);
                    let pad: String = t[s..].chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
                    if pad.len() < lead.len() { self.apply(vec![(a..p, pad + &c.to_string())], Then::End, Why::Other); return; }
                }
            }
        }
        self.insert(c.encode_utf8(&mut [0; 4]), Why::Type);
    }
    /// A new line that starts where this one does. In a note, a list goes on.
    pub fn enter(&mut self) {
        let eol = self.eol.str();
        let unit = self.unit();
        let mut edits = vec![];
        for x in self.sorted() {
            let r = x.range();
            let l = self.buf.line_of(r.start);
            let a = self.buf.line_start(l);
            let s = self.buf.slice(a..r.start.min(a + 4000).max(a));
            if self.listy() && self.state(l) == 0 {
                if let Some((lead, next)) = md::list(&s) {
                    // Enter on an empty item ends the list.
                    if s.len() == lead && self.buf.line_end(l) == r.end { edits.push((a..r.end, String::new())); } else { edits.push((r, format!("{eol}{next}"))); }
                    continue;
                }
            }
            let mut pad: String = s.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
            let t = s.trim_end();
            let g = &LANGS[self.lang];
            let next = self.buf.slice(r.end..self.buf.floor(r.end + 1).max(r.end));
            if g.kind != Kind::Note && g.kind != Kind::Text && (t.ends_with(['{', '[', '(']) || t.ends_with(':') && g.flags & lang::INDENT != 0) {
                // Between two brackets the closing one goes on a line of its own.
                if matches!((t.chars().next_back(), next.as_str()), (Some('{'), "}") | (Some('['), "]") | (Some('('), ")")) && self.sels.len() == 1 {
                    let at = r.start + eol.len() + pad.len() + unit.len();
                    self.apply(vec![(r, format!("{eol}{pad}{unit}{eol}{pad}"))], Then::At(vec![Sel::at(at)]), Why::Other);
                    return;
                }
                pad.push_str(&unit);
            }
            edits.push((r, format!("{eol}{pad}")));
        }
        self.apply(edits, Then::End, Why::Other);
    }
    pub fn unit(&self) -> String { if self.spaces { " ".repeat(self.tab) } else { "\t".into() } }
    pub fn back(&mut self, word: bool) {
        // An empty pair that Zakki made goes as a whole.
        if !word && !self.closers.is_empty() && self.sels.iter().all(|s| s.empty() && s.h > 0 && self.closers.contains(&s.h) && matches!((self.buf.byte(s.h - 1), self.buf.byte(s.h)), (b'(', b')') | (b'[', b']') | (b'{', b'}') | (b'"', b'"') | (b'\'', b'\'') | (b'`', b'`'))) { let e = self.sorted().iter().map(|s| (s.h - 1..s.h + 1, String::new())).collect(); self.remove(e, Why::Other); return; }
        let edits: Vec<_> = self.sorted().iter().map(|x| {
            if !x.empty() { return (x.range(), String::new()); }
            let p = x.h;
            let a = self.buf.line_start(self.buf.line_of(p));
            let s = self.buf.slice(a..p.min(a + 1000));
            // In the spaces that start a line, one step back.
            // At the start of a list item's words, its marks go at once.
            if self.listy() && !word { if let Some((n, _)) = md::list(&self.buf.line(self.buf.line_of(p))) { if p == a + n { return (p - n + (s.len() - s.trim_start().len())..p, String::new()); } } }
            let q = if word { self.prev_word(p) } else if self.spaces && a + s.len() == p && s.len() > 1 && s.bytes().all(|c| c == b' ') && !self.is_note() { a + (s.len() - 1) / self.tab * self.tab } else { self.prev(p) };
            (q..p, String::new())
        }).collect();
        self.remove(edits, Why::Back);
    }
    pub fn delete(&mut self, word: bool) { let e = self.sorted().iter().map(|x| (if x.empty() { x.h..if word { self.next_word(x.h) } else { self.next(x.h) } } else { x.range() }, String::new())).collect(); self.remove(e, Why::Other); }
    fn remove(&mut self, v: Vec<(Range<usize>, String)>, why: Why) {
        let mut out: Vec<(Range<usize>, String)> = vec![];
        for (r, s) in v { match out.last_mut() { Some(l) if r.start < l.0.end => l.0.end = l.0.end.max(r.end), _ => out.push((r, s)) } }
        if out.iter().any(|e| !e.0.is_empty()) { self.apply(out, Then::End, why); }
    }
    pub fn tab(&mut self, back: bool) {
        let many = self.sels.iter().any(|s| self.buf.line_of(s.a) != self.buf.line_of(s.h));
        let list = self.listy() && self.sels.len() == 1 && md::list(&self.buf.line(self.buf.line_of(self.main().h))).is_some();
        if many || back || list { self.indent(back); return; }
        let edits = self.sorted().iter().map(|x| {
            let r = x.range();
            if !self.spaces { return (r, "\t".into()); }
            let a = self.buf.line_start(self.buf.line_of(r.start));
            let col = self.buf.slice(a..r.start).chars().fold(0, |n, c| if c == '\t' { n + self.tab - n % self.tab } else { n + 1 });
            (r, " ".repeat(self.tab - col % self.tab))
        }).collect();
        self.apply(edits, Then::End, Why::Other);
    }
    pub fn indent(&mut self, back: bool) {
        let unit = self.unit();
        let edits = self.lines().into_iter().filter_map(|l| {
            let (a, s) = (self.buf.line_start(l), self.buf.line(l));
            if !back { return (!s.trim().is_empty()).then(|| (a..a, unit.clone())); }
            let n = if s.starts_with('\t') { 1 } else { s.bytes().take(self.tab).take_while(|c| *c == b' ').count() };
            (n > 0).then(|| (a..a + n, String::new()))
        }).collect();
        // Text at a caret that sits at the line's start moves, and so does the caret.
        self.apply(edits, Then::Stay, Why::Other);
    }

    // ---- lines ----

    /// Every line that a caret or selection touches. A selection that ends at a line's very start does not touch it.
    pub fn lines(&self) -> Vec<usize> {
        let mut v = BTreeSet::new();
        for s in &self.sels { let r = s.range(); let (a, b) = (self.buf.line_of(r.start), self.buf.line_of(r.end)); v.extend(a..=if b > a && self.buf.line_start(b) == r.end { b - 1 } else { b }); }
        v.into_iter().collect()
    }
    fn full(&self, a: usize, b: usize) -> Range<usize> { self.buf.line_start(a)..if b + 1 < self.buf.lines() { self.buf.line_start(b + 1) } else { self.buf.len() } }
    /// What copying takes: the selections, or the whole line if there are none. True in that case.
    pub fn copy(&self) -> (String, bool) {
        let eol = self.eol.str();
        if self.sels.iter().all(|s| s.empty()) { let v: Vec<String> = self.lines().into_iter().map(|l| self.buf.line(l) + eol).collect(); return (v.concat(), true); }
        (self.sorted().iter().filter(|s| !s.empty()).map(|s| self.buf.slice(s.range())).collect::<Vec<_>>().join(eol), false)
    }
    pub fn cut(&mut self) { if self.sels.iter().all(|s| s.empty()) { self.delete_lines(); } else { let v = self.sorted().iter().map(|s| (s.range(), String::new())).collect(); self.remove(v, Why::Other); } }
    pub fn delete_lines(&mut self) {
        let v = self.lines();
        let mut e: Vec<_> = v.iter().map(|l| (self.full(*l, *l), String::new())).collect();
        // The last line takes the ending before it along.
        if v.last() == Some(&(self.buf.lines() - 1)) && v[0] > 0 && v.len() == v[v.len() - 1] - v[0] + 1 { let a = self.buf.line_end(v[0] - 1); e = vec![(a..self.buf.len(), String::new())]; }
        self.remove(e, Why::Other);
    }
    pub fn duplicate(&mut self) {
        let eol = self.eol.str();
        let v = self.sorted();
        if v.iter().all(|s| s.empty()) { let e = self.lines().into_iter().map(|l| { let p = self.buf.line_end(l); (p..p, format!("{eol}{}", self.buf.line(l))) }).collect::<Vec<_>>(); let to = v.iter().enumerate().map(|(i, s)| { let grow: usize = e.iter().take(i + 1).map(|e| e.1.len()).sum(); Sel::at(s.h + grow) }).collect(); self.apply(e, Then::At(to), Why::Other); }
        else { let e = v.iter().map(|s| { let r = s.range(); (r.end..r.end, self.buf.slice(r)) }).collect(); self.apply(e, Then::Select, Why::Other); }
    }
    pub fn move_lines(&mut self, down: bool) {
        let v = self.lines();
        let (a, b) = (v[0], v[v.len() - 1]);
        if if down { b + 1 >= self.buf.lines() } else { a == 0 } { return; }
        let (x, y) = if down { ((a, b), (b + 1, b + 1)) } else { ((a - 1, a - 1), (a, b)) };
        let text = |p: (usize, usize)| self.buf.slice(self.buf.line_start(p.0)..self.buf.line_end(p.1));
        let (s, t) = (text(x), text(y));
        let mid = self.buf.slice(self.buf.line_end(x.1)..self.buf.line_start(y.0));
        let r = self.buf.line_start(x.0)..self.buf.line_end(y.1);
        let d = if down { (t.len() + mid.len()) as isize } else { -((s.len() + mid.len()) as isize) };
        let to = self.sels.iter().map(|q| Sel::new((q.a as isize + d).max(0) as usize, (q.h as isize + d).max(0) as usize)).collect();
        self.apply(vec![(r, format!("{t}{mid}{s}"))], Then::At(to), Why::Other);
    }
    /// Runs a line command on the selected lines, or on the whole text if none are. Gives lines before and after.
    pub fn run_lines(&mut self, id: &str) -> Option<(usize, usize)> {
        let some = self.sels.iter().any(|s| self.buf.line_of(s.a) != self.buf.line_of(s.h));
        let (a, b) = if some { let v = self.lines(); (v[0], v[v.len() - 1]) } else if id == "join" { let l = self.buf.line_of(self.main().h); (l, (l + 1).min(self.buf.lines() - 1)) } else { (0, self.buf.lines() - 1) };
        let r = self.buf.line_start(a)..self.buf.line_end(b);
        let text = self.buf.slice(r.clone()).replace("\r\n", "\n");
        let mut v: Vec<&str> = text.split('\n').collect();
        // An empty last line is the end of the file, not a line to sort.
        let tail = !some && v.len() > 1 && v[v.len() - 1].is_empty() && !matches!(id, "join" | "trim" | "trim-both");
        if tail { v.pop(); }
        let mut out = tools::lines(id, &v, self.tab)?;
        let n = (v.len(), out.len());
        if tail { out.push(String::new()); }
        let new = out.join(self.eol.str());
        if new != self.buf.slice(r.clone()) { self.apply(vec![(r, new)], if some { Then::Select } else { Then::Stay }, Why::Other); }
        Some(n)
    }
    pub fn run_letters(&mut self, id: &str) {
        if self.sels.iter().all(|s| s.empty()) { let w = self.word(self.main().h); self.sels = vec![Sel::new(w.start, w.end)]; }
        let e = self.sorted().iter().filter_map(|s| Some((s.range(), tools::letters(id, &self.buf.slice(s.range()))?))).collect();
        self.apply(e, Then::Select, Why::Other);
    }
    pub fn comment(&mut self) -> bool {
        let g = &LANGS[self.lang];
        if let Some(m) = g.line.first().map(|m| m.trim_end()) {
            let v: Vec<(usize, String)> = self.lines().into_iter().map(|l| (self.buf.line_start(l), self.buf.line(l))).filter(|(_, s)| !s.trim().is_empty()).collect();
            let lead = |s: &str| s.len() - s.trim_start().len();
            let on = v.iter().all(|(_, s)| s.trim_start().starts_with(m));
            let least = v.iter().map(|(_, s)| lead(s)).min().unwrap_or(0);
            let e = v.iter().map(|(a, s)| if on { let i = lead(s); let n = m.len() + s[i + m.len()..].starts_with(' ') as usize; (a + i..a + i + n, String::new()) } else { (a + least..a + least, format!("{m} ")) }).collect();
            self.apply(e, Then::Stay, Why::Other);
        } else if let Some((o, c)) = g.block.first() {
            let s = self.main();
            let r = if s.empty() { let l = self.buf.line_of(s.h); self.buf.line_start(l)..self.buf.line_end(l) } else { s.range() };
            let t = self.buf.slice(r.clone());
            let new = match t.trim().strip_prefix(o).and_then(|t| t.strip_suffix(c)) { Some(t) => t.trim().to_string(), None => format!("{o} {t} {c}") };
            self.apply(vec![(r, new)], Then::Select, Why::Other);
        } else { return false; }
        true
    }
    /// Replaces the whole text, keeping the caret near its line.
    pub fn rewrite(&mut self, s: &str) { let s = enc::with_eol(s, self.eol); self.rewrite_as(s); }
    /// The same, with the line endings that the new text has.
    pub fn rewrite_as(&mut self, s: String) {
        if self.ro || self.locked { return; }
        let l = self.buf.line_of(self.main().h);
        let len = self.buf.len();
        self.apply(vec![(0..len, s)], Then::End, Why::Other);
        self.sels = vec![Sel::at(self.buf.line_start(l.min(self.buf.lines() - 1)))];
        if let Some(u) = self.undo.last_mut() { u.after = self.sels.clone(); }
    }
    pub fn set_eol(&mut self, eol: Eol) {
        if self.buf.len() > 200 << 20 || eol == self.eol || self.ro { return; }
        let s = self.buf.all().replace("\r\n", "\n");
        self.eol = eol;
        let l = self.buf.line_of(self.main().h);
        let len = self.buf.len();
        self.apply(vec![(0..len, if eol == Eol::Crlf { s.replace('\n', "\r\n") } else { s })], Then::End, Why::Other);
        self.sels = vec![Sel::at(self.buf.line_start(l))];
        self.set_dirty();
    }

    // ---- folds ----

    pub fn depth(&self, l: usize) -> Option<usize> {
        let a = self.buf.line_start(l);
        let s = self.buf.slice(a..self.buf.line_end(l).min(self.buf.floor(a + 400)).max(a));
        if s.trim().is_empty() { return None; }
        Some(s.chars().take_while(|c| matches!(c, ' ' | '\t')).fold(0, |n, c| if c == '\t' { n + self.tab - n % self.tab } else { n + 1 }))
    }
    /// The last line that hides when `l` is folded.
    pub fn fold_end(&self, l: usize) -> Option<usize> {
        let n = self.buf.lines();
        if self.huge() || l + 1 >= n { return None; }
        let end = n.min(l + 50_000);
        if self.is_note() {
            // What looks like a heading inside a block of code is none.
            let mut st = self.known(l);
            let head = |i: usize, st: &mut u32| { let s = self.buf.line(i); let in_code = *st != 0; *st = crate::md::next(&s, *st); if in_code { None } else { lang::outline(self.lang, &s) } };
            let (d, _) = head(l, &mut st)?;
            let e = (l + 1..end).find(|i| head(*i, &mut st).is_some_and(|o| o.0 <= d)).unwrap_or(end) - 1;
            return (e > l).then_some(e);
        }
        let d = self.depth(l)?;
        let mut last = l;
        for i in l + 1..end { match self.depth(i) { None => {} Some(k) if k > d => last = i, _ => break } }
        (last > l).then_some(last)
    }
    /// Quick to answer for every line on screen.
    pub fn can_fold(&self, l: usize) -> bool {
        if self.huge() { return false; }
        if self.is_note() { return self.known(l) == 0 && lang::outline(self.lang, &self.buf.line(l)).is_some(); }
        let Some(d) = self.depth(l) else { return false };
        (l + 1..self.buf.lines().min(l + 20)).find_map(|i| self.depth(i)).is_some_and(|k| k > d)
    }
    pub fn fold(&mut self, l: usize) {
        if let Some(i) = self.folds.iter().position(|f| f.0 == l) { self.folds.remove(i); return; }
        if self.is_note() { self.state(l); }
        if let Some(e) = self.fold_end(l) {
            self.folds.push((l, e));
            self.folds.sort();
            self.flat = false;
            let p = self.buf.line_end(l);
            for s in &mut self.sels { let k = self.buf.line_of(s.h); if k > l && k <= e { *s = Sel::at(p); } }
            self.tidy();
        }
    }
    /// Hides every line that does not matter now. Gives how many stay, or nothing if it is too much to read. The very first line always stays.
    pub fn sift_now(&mut self) -> Option<usize> {
        if self.buf.len() > 64 << 20 || self.hex || self.buf.is_paged() { self.sift = None; return None; }
        let what = self.sift.clone()?;
        let t = self.buf.all();
        let mut n = 0;
        let mut v: Vec<(usize, usize)> = vec![];
        let hits = if let Sift::Match(f) = &what { f.all(&self.buf, || true).iter().map(|r| self.buf.line_of(r.start)).collect::<BTreeSet<_>>() } else { BTreeSet::new() };
        let (mut seen, mut under) = (0, false);
        for (l, s) in t.split('\n').enumerate() {
            let keep = match &what {
                Sift::Match(_) => hits.contains(&l),
                w => { use crate::code::{goes_on, level, Level}; match level(s) { None if under && goes_on(s) => true, k => k.is_some_and(|k| k == Level::Error || k == Level::Warn && matches!(w, Sift::Warnings)) } }
            };
            under = keep;
            n += keep as usize;
            if keep || l == 0 { seen = l; } else if let Some(f) = v.last_mut().filter(|f| f.0 == seen) { f.1 = l; } else { v.push((seen, l)); }
        }
        (self.folds, self.flat) = (v, true);
        let v: Vec<Sel> = self.sels.iter().map(|s| { let k = self.buf.line_of(s.h); match self.hidden(k) { Some(f) => Sel::at(self.buf.line_end(f.0)), None => *s } }).collect();
        self.sels = v;
        self.tidy();
        Some(n)
    }
    pub fn fold_all(&mut self, on: bool) {
        self.folds.clear();
        (self.sift, self.flat) = (None, true);
        if !on || self.huge() { return; }
        if self.is_note() { self.state(self.buf.lines() - 1); }
        let mut l = 0;
        let n = self.buf.lines().min(200_000);
        while l < n { match if self.can_fold(l) { self.fold_end(l) } else { None } { Some(e) => { self.folds.push((l, e)); l = e + 1; } None => l += 1 } }
        let v: Vec<Sel> = self.sels.iter().map(|s| { let k = self.buf.line_of(s.h); match self.hidden(k) { Some(f) => Sel::at(self.buf.line_end(f.0)), None => *s } }).collect();
        self.sels = v;
        self.tidy();
    }
    /// The fold that starts at this line.
    pub fn fold_at(&self, l: usize) -> Option<(usize, usize)> { self.folds.get(self.folds.partition_point(|f| f.0 < l)).filter(|f| f.0 == l).copied() }
    pub fn hidden(&self, l: usize) -> Option<(usize, usize)> {
        if self.flat { return self.folds.get(self.folds.partition_point(|f| f.1 < l)).filter(|f| l > f.0).copied(); }
        self.folds.iter().find(|f| l > f.0 && l <= f.1).copied()
    }
    pub fn unhide(&mut self) { if self.folds.is_empty() { return; } let v: Vec<usize> = self.sels.iter().map(|s| self.buf.line_of(s.h)).collect(); self.folds.retain(|f| !v.iter().any(|l| *l > f.0 && *l <= f.1)); }
    /// The next line that can be seen, after or before this one.
    pub fn down(&self, l: usize) -> Option<usize> { let mut n = l + 1; while let Some(f) = self.hidden(n) { n = f.1 + 1; } (n < self.buf.lines()).then_some(n) }
    pub fn up(&self, l: usize) -> Option<usize> { let mut n = l.checked_sub(1)?; while let Some(f) = self.hidden(n) { n = f.0; } Some(n) }

    // ---- keeping undo over a restart ----

    /// The newest steps, for after an update. Small ones only.
    pub fn pack(&self) -> Vec<u8> {
        let mut out = vec![];
        let mut size = 0;
        let keep: Vec<&Step> = self.undo.iter().rev().take(500).take_while(|s| match &s.act { Act::Ops(v) => { size += v.iter().map(|o| o.del.len() + o.ins.len() + 32).sum::<usize>(); size < 1 << 20 } _ => false }).collect();
        let n = |out: &mut Vec<u8>, x: usize| out.extend((x as u64).to_le_bytes());
        let sels = |out: &mut Vec<u8>, v: &[Sel]| { n(out, v.len().min(1000)); for s in v.iter().take(1000) { n(out, s.a); n(out, s.h); } };
        n(&mut out, self.buf.len());
        for s in keep.into_iter().rev() {
            let Act::Ops(v) = &s.act else { continue };
            n(&mut out, v.len());
            for o in v { n(&mut out, o.at); n(&mut out, o.del.len()); out.extend(o.del.as_bytes()); n(&mut out, o.ins.len()); out.extend(o.ins.as_bytes()); }
            sels(&mut out, &s.before); sels(&mut out, &s.after);
        }
        out
    }
    pub fn unpack(&mut self, mut b: &[u8]) {
        let text = |b: &mut &[u8]| -> Option<String> { let n = num(b)?; let s = String::from_utf8(b.get(..n)?.to_vec()).ok()?; *b = &b[n..]; Some(s) };
        let sels = |b: &mut &[u8]| -> Option<Vec<Sel>> { (0..num(b)?.min(1000)).map(|_| Some(Sel::new(num(b)?, num(b)?))).collect() };
        // Only for exactly this text.
        if num(&mut b) != Some(self.buf.len()) { return; }
        let mut v = vec![];
        while !b.is_empty() {
            let Some(s) = (|| { let ops = (0..num(&mut b)?.min(500)).map(|_| Some(Op { at: num(&mut b)?, del: text(&mut b)?, ins: text(&mut b)? })).collect::<Option<Vec<_>>>()?; Some((ops, sels(&mut b)?, sels(&mut b)?)) })() else { return };
            v.push(s);
        }
        // Try every step on a copy first, so a damaged file can do no harm.
        let mut t = self.buf.clone();
        for (ops, ..) in v.iter().rev() {
            let mut d: isize = ops.iter().map(|o| o.ins.len() as isize - o.del.len() as isize).sum();
            for o in ops.iter().rev() {
                d -= o.ins.len() as isize - o.del.len() as isize;
                let Ok(at) = usize::try_from(o.at as isize + d) else { return };
                if at + o.ins.len() > t.len() || t.floor(at) != at || t.floor(at + o.ins.len()) != at + o.ins.len() || t.slice(at..at + o.ins.len()) != o.ins { return; }
                t.replace(at..at + o.ins.len(), &o.del);
            }
        }
        let dirty = self.dirty();
        for (ops, before, after) in v { self.last += 1; self.undo.push(Step { act: Act::Ops(ops), before, after, why: Why::Other, when: Instant::now(), id: self.last }); }
        self.now = self.last;
        self.saved = if dirty { u64::MAX } else { self.now };
    }
}
fn num(b: &mut &[u8]) -> Option<usize> { let (a, r) = b.split_first_chunk::<8>()?; *b = r; usize::try_from(u64::from_le_bytes(*a)).ok().filter(|n| *n < 1 << 40) }

/// Where letters and words begin, for the keys and for screen readers.
impl Buf {
    /// The text around a place, for finding where characters and words begin.
    fn near(&self, p: usize) -> (usize, String) {
        let l = self.line_of(p);
        let (a, b) = (self.line_start(l), self.line_end(l));
        let a = if p - a > 600 { self.floor(p - 600) } else { a };
        let b = if b.saturating_sub(p) > 600 { self.floor(p + 600) } else { b.max(a) };
        (a, self.slice(a..b))
    }
    /// One whole visible character on: never inside an emoji, an accent or a line ending.
    pub fn on(&self, p: usize) -> usize {
        let (a, s) = self.near(p);
        let i = p - a;
        if i >= s.len() { let l = self.line_of(p); return if l + 1 < self.lines() { self.line_start(l + 1) } else { self.len() }; }
        a + s.grapheme_indices(true).map(|g| g.0 + g.1.len()).find(|e| *e > i).unwrap_or(s.len())
    }
    pub fn back(&self, p: usize) -> usize {
        let (a, s) = self.near(p);
        let i = (p - a).min(s.len());
        if i == 0 { let l = self.line_of(p); return if l > 0 && p == self.line_start(l) { self.line_end(l - 1) } else { p.saturating_sub((p > 0) as usize) }; }
        a + s.grapheme_indices(true).map(|g| g.0).take_while(|b| *b < i).last().unwrap_or(0)
    }
    pub fn word_on(&self, p: usize) -> usize {
        let (a, s) = self.near(p);
        let t = &s[(p - a).min(s.len())..];
        if t.is_empty() { return self.on(p); }
        let k = class(t.chars().next().unwrap());
        let e = if k == 0 { 0 } else { t.find(|c| class(c) != k).unwrap_or(t.len()) };
        p + e + t[e..].find(|c| class(c) != 0).unwrap_or(t.len() - e)
    }
    pub fn word_back(&self, p: usize) -> usize {
        let (a, s) = self.near(p);
        let t = s[..(p - a).min(s.len())].trim_end();
        let Some(c) = t.chars().next_back() else { return if p > a { a } else { self.back(p) } };
        a + t.rfind(|x| class(x) != class(c)).map_or(0, |i| i + t[i..].chars().next().unwrap().len_utf8())
    }
}
/// Kinds of letters that make a word together. Japanese changes kind from word to word.
fn class(c: char) -> u8 {
    match c { _ if c.is_whitespace() => 0, '\u{3041}'..='\u{309f}' => 2, '\u{30a0}'..='\u{30ff}' => 3, '\u{3400}'..='\u{9fff}' | '々' => 4, _ if c.is_alphanumeric() || c == '_' || c == '\u{200d}' || c == '\u{fe0f}' => 1, '\u{300}'..='\u{36f}' => 1, _ => 5 }
}
/// Adds a change to the one before it, if they run on.
fn join(old: &mut [Op], new: &[Op], why: Why) -> bool {
    if old.len() != new.len() || new.iter().any(|o| o.ins.contains('\n') || o.del.contains('\n')) || old.iter().any(|o| o.ins.len() > 2000) { return false; }
    if why == Why::Back {
        if old.len() != 1 || !old[0].ins.is_empty() || !new[0].ins.is_empty() || new[0].at + new[0].del.len() != old[0].at { return false; }
        old[0].at = new[0].at;
        old[0].del.insert_str(0, &new[0].del);
        return true;
    }
    let mut d = 0isize;
    for (o, n) in old.iter().zip(new) {
        if n.at as isize != o.at as isize + d + o.ins.len() as isize { return false; }
        d += o.ins.len() as isize - o.del.len() as isize;
    }
    // A new word after a space is a new step.
    if old[0].ins.ends_with(char::is_whitespace) && !new[0].ins.starts_with(char::is_whitespace) && old[0].ins.trim().len() > 20 { return false; }
    for (o, n) in old.iter_mut().zip(new) { o.ins.push_str(&n.ins); o.del.push_str(&n.del); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(s: &str) -> Doc { let mut d = Doc::new(s); d.eol = Eol::Lf; d.lang = lang::TEXT; d }
    fn at(d: &mut Doc, v: &[usize]) { d.sels = v.iter().map(|p| Sel::at(*p)).collect(); }

    /// What this program was made for: nothing in front of the caret is ever replaced.
    /// Closing brackets come by themselves, but nothing that somebody typed is ever swallowed or replaced.
    #[test]
    fn brackets_close_themselves() {
        let code = |s: &str, at: usize, l: &str| { let mut d = Doc::new(s); d.lang = lang::by_id(l); d.sels = vec![Sel::at(at)]; d };
        let go = |d: &mut Doc, s: &str| { for c in s.chars() { if !d.pair(c) { d.typed(c); } } };
        let mut d = code("", 0, "rust");
        go(&mut d, "f(a[1], \"x\")");
        assert_eq!(d.buf.all(), "f(a[1], \"x\")");
        // A bracket that was there before stays, and a new one is added.
        let mut d = code("f)", 1, "rust");
        go(&mut d, ")");
        assert_eq!(d.buf.all(), "f))");
        // Backspace takes an empty pair, but only one that was made here.
        let mut d = code("", 0, "js");
        go(&mut d, "(");
        assert_eq!((d.buf.all().as_str(), d.main().h), ("()", 1));
        d.back(false);
        assert_eq!(d.buf.all(), "");
        let mut d = code("()", 1, "js");
        d.back(false);
        assert_eq!(d.buf.all(), ")");
        // In front of a word, in a comment, in a text and after a letter there is only what was typed.
        for (s, at, c, want) in [("word", 0, "(", "(word"), ("// a ", 5, "(", "// a ("), ("\"a ", 3, "(", "\"a ("), ("don", 3, "'", "don'"), ("x = \"\"", 6, "\"", "x = \"\"\"")] { let mut d = code(s, at, "js"); go(&mut d, c); assert_eq!(d.buf.all(), want); }
        let mut d = code("print(f)", 7, "python");
        go(&mut d, "\"");
        assert_eq!(d.buf.all(), "print(f\"\")");
        let mut d = code("a b", 0, "js");
        d.sels = vec![Sel::new(0, 1), Sel::new(3, 2)];
        go(&mut d, "(");
        assert_eq!((d.buf.all().as_str(), d.sels[0].range(), d.sels[1].range()), ("(a) (b)", 1..2, 5..6));
        assert!(d.undo(true) && d.buf.all() == "a b");
        // Plain text and notes are left alone.
        let mut d = Doc::new("");
        go(&mut d, "(it's \"a\")");
        assert_eq!(d.buf.all(), "(it's \"a\")");
        // Text that changes before the closing one moves it along.
        let mut d = code("ab\n", 3, "js");
        go(&mut d, "(");
        d.sels = vec![Sel::at(0)];
        d.insert("zz", Why::Other);
        d.sels = vec![Sel::at(6)];
        go(&mut d, ")x");
        assert_eq!(d.buf.all(), "zzab\n()x");
    }
    #[test]
    fn columns_lines_and_bytes() {
        let mut d = Doc::new("abcd\n\nab\nabcdef\n");
        d.sels = vec![Sel::at(3)];
        assert_eq!(d.fill_column(|i| format!("<{i}>")), 4);
        assert_eq!(d.buf.all(), "abc<0>d\n   <1>\nab <2>\nabc<3>def\n");
        assert!(d.undo(true));
        d.sels = vec![Sel::new(5, 8)];
        d.fill_column(|_| "- ".into());
        assert_eq!(d.buf.all(), "abcd\n- \n- ab\nabcdef\n");
        d.sels = vec![Sel::new(5, 9)];
        assert!(d.hide_lines() && d.down(0) == Some(3));
        d.ro = true;
        d.insert("x", Why::Type);
        d.rewrite("y");
        assert!(!d.undo(true) && d.buf.all().starts_with("abcd"));
        let p = std::env::temp_dir().join(format!("zakki bytes {}", std::process::id()));
        std::fs::write(&p, (0..40u8).collect::<Vec<_>>()).unwrap();
        let mut d = Doc::new("");
        d.buf = enc::open_hex(&p).unwrap().buf;
        d.take(true, false);
        let all = |d: &Doc| d.buf.all().lines().flat_map(enc::hex_bytes).collect::<Vec<u8>>();
        let row = d.buf.line_start(1);
        d.sels = vec![Sel::at(row + enc::hex_col(2))];
        assert!(d.hex_edit(false));
        assert_eq!(all(&d), (0..40u8).filter(|b| *b != 18).collect::<Vec<_>>());
        assert!(d.hex_edit(true) && all(&d)[18] == 0 && all(&d).len() == 40);
        d.sels = vec![Sel::new(enc::hex_col(0), enc::hex_col(3) + 2)];
        assert!(d.hex_edit(false) && all(&d)[0] == 4 && d.buf.line(0) == enc::hex_row(0, &all(&d)[..16]));
        while d.undo(true) {}
        assert_eq!(all(&d), (0..40u8).collect::<Vec<_>>());
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn typing_and_pasting_never_eat_text() {
        for s in ["hello world", "日本語テキスト", "a👩‍👩‍👧b", "שלום עולם", "e\u{301}a"] {
            for p in (0..=s.len()).filter(|p| s.is_char_boundary(*p)) {
                for put in ["x", "日", "👍🏽", "two\nlines", "\u{200b}", "مرحبا", "a\tb"] {
                    let mut d = doc(s);
                    at(&mut d, &[p]);
                    d.paste(put);
                    assert_eq!(d.buf.all(), format!("{}{put}{}", &s[..p], &s[p..]));
                    assert_eq!(d.main().h, p + put.len());
                    d.undo(true);
                    assert_eq!(d.buf.all(), s);
                    for c in put.chars().filter(|c| *c != '\n') { d.typed(c); }
                    assert_eq!(d.buf.all(), format!("{}{}{}", &s[..p], put.replace('\n', ""), &s[p..]));
                }
            }
        }
    }
    #[test]
    fn overtype_only_when_asked_for() {
        let mut d = doc("ab\ncd");
        d.over = true;
        for c in ['1', '2', '3'] { d.typed(c); }
        assert_eq!(d.buf.all(), "123\ncd", "stops at the line's end");
        at(&mut d, &[0]);
        d.paste("X");
        assert_eq!(d.buf.all(), "X123\ncd", "a paste never overtypes");
    }
    /// Random edits with one or several carets, then undo to the start and redo to the end.
    #[test]
    fn undo_and_redo_go_all_the_way() {
        let mut r = crate::buf::tests::Rng(99);
        let mut d = doc(&"one two\n  three 日本\n\nfour\n".repeat(40));
        d.lang = lang::by_id("rust");
        let first = d.buf.all();
        let mut seen = vec![];
        for i in 0..800 {
            let n = 1 + r.n(3);
            d.sels = (0..n).map(|_| { let a = d.buf.floor(r.n(d.buf.len() + 1)); Sel::new(a, if r.n(3) == 0 { d.buf.floor(a + r.n(40)) } else { a }) }).collect();
            d.tidy();
            match r.n(14) { 0 => d.enter(), 1 => d.back(false), 2 => d.delete(true), 3 => d.tab(r.n(2) == 0), 4 => d.duplicate(), 5 => d.move_lines(r.n(2) == 0), 6 => d.delete_lines(), 7 => { d.comment(); } 8 => d.paste("p\nq"), 9 => d.run_letters("upper"), 10 => { d.run_lines("sort"); } _ => for c in "a }".chars() { d.typed(c); } }
            if i % 7 == 0 { d.state(d.buf.lines() - 1); }
            assert!(d.sels.iter().all(|s| d.buf.floor(s.h) == s.h && d.buf.floor(s.a) == s.a && s.h <= d.buf.len()));
            // The state kept for each line is the one a fresh reading gives.
            let mut st = 0;
            for (l, k) in d.states.iter().enumerate() { assert_eq!(*k, st, "line {l} after step {i}"); st = d.step(l, st); }
            seen.push(d.buf.all());
        }
        let last = d.buf.all();
        let packed = d.pack();
        while d.undo(true) {}
        assert_eq!(d.buf.all(), first);
        assert!(!d.dirty());
        while d.undo(false) {}
        assert_eq!(d.buf.all(), last);
        let mut again = doc(&last);
        again.unpack(&packed);
        assert!(again.can_undo().0);
        while again.undo(true) {}
        assert!(seen.contains(&again.buf.all()) || again.buf.all() == first);
        let mut other = doc("something else");
        other.unpack(&packed);
        assert!(!other.can_undo().0);
        for i in (0..packed.len()).step_by(37) { let mut p = packed.clone(); p[i] ^= 0x41; let mut d = doc(&last); d.unpack(&p); while d.undo(true) {} d.unpack(&p[..i]); }
    }
    #[test]
    fn a_word_typed_is_one_step() {
        let mut d = doc("");
        for c in "hello".chars() { d.typed(c); }
        d.enter();
        for c in "xyz".chars() { d.typed(c); }
        d.back(false); d.back(false);
        assert_eq!(d.buf.all(), "hello\nx");
        d.undo(true); assert_eq!(d.buf.all(), "hello\nxyz");
        d.undo(true); assert_eq!(d.buf.all(), "hello\n");
        d.undo(true); d.undo(true);
        assert_eq!(d.buf.all(), "");
        // With two carets too.
        let mut d = doc("a\nb");
        at(&mut d, &[1, 3]);
        for c in "12".chars() { d.typed(c); }
        assert_eq!(d.buf.all(), "a12\nb12");
        d.undo(true); assert_eq!(d.buf.all(), "a\nb");
    }
    #[test]
    fn moves_by_whole_characters() {
        let s = "a👩‍👩‍👧e\u{301}\r\n👍🏽z";
        let d = doc(s);
        let (mut p, mut v) = (0, vec![0]);
        while p < s.len() { p = d.next(p); v.push(p); }
        assert_eq!(v.len(), 7);
        let mut back = vec![p];
        while p > 0 { p = d.prev(p); back.push(p); }
        back.reverse();
        assert_eq!(v, back);
        let d = doc("foo.bar  baz 日本語です");
        assert_eq!((d.next_word(0), d.next_word(4), d.prev_word(9), d.word(1)), (3, 9, 4, 0..3));
        assert_eq!(d.word(13), 13..22);
    }
    #[test]
    fn enter_keeps_the_indent_and_lists_go_on() {
        let mut d = doc("    if a {}");
        d.lang = lang::by_id("c");
        at(&mut d, &[10]);
        d.enter();
        assert_eq!((d.buf.all().as_str(), d.main().h), ("    if a {\n        \n    }", 19));
        let mut d = doc("f {\n    x\n    ");
        d.lang = lang::by_id("c");
        at(&mut d, &[14]);
        d.typed('}');
        assert_eq!(d.buf.all(), "f {\n    x\n}");
        let mut d = doc("- [x] a");
        d.lang = lang::NOTE;
        at(&mut d, &[7]);
        d.enter();
        assert_eq!(d.buf.all(), "- [x] a\n- [ ] ");
        d.enter();
        assert_eq!(d.buf.all(), "- [x] a\n");
        let mut d = doc("9. a");
        d.lang = lang::NOTE;
        at(&mut d, &[4]);
        d.enter();
        assert_eq!(d.buf.all(), "9. a\n10. ");
    }
    #[test]
    fn line_commands() {
        let mut d = doc("b\na\nc\n");
        d.run_lines("sort");
        assert_eq!(d.buf.all(), "a\nb\nc\n");
        at(&mut d, &[0]); d.move_lines(true);
        assert_eq!((d.buf.all().as_str(), d.main().h), ("b\na\nc\n", 2));
        d.duplicate();
        assert_eq!(d.buf.all(), "b\na\na\nc\n");
        d.delete_lines();
        assert_eq!(d.buf.all(), "b\na\nc\n");
        at(&mut d, &[0]); d.run_lines("join");
        assert_eq!(d.buf.all(), "b a\nc\n");
        d.lang = lang::by_id("rust");
        d.comment();
        assert_eq!(d.buf.all(), "// b a\nc\n");
        d.comment();
        assert_eq!(d.buf.all(), "b a\nc\n");
        assert_eq!(d.copy(), ("b a\n".into(), true));
        let mut d = doc("x\ny");
        at(&mut d, &[3]); d.delete_lines();
        assert_eq!(d.buf.all(), "x");
    }
    #[test]
    fn folds_follow_the_text() {
        let mut d = doc("a {\n  b\n  c\n}\nd {\n  e\n}");
        d.fold(4);
        d.fold(0);
        assert_eq!(d.folds, [(0, 2), (4, 5)]);
        assert_eq!((d.down(0), d.up(3)), (Some(3), Some(0)));
        at(&mut d, &[0]); d.enter();
        assert_eq!(d.folds, [(5, 6)], "the line that was split opens, the other moves along");
        assert_eq!(doc("({[x]})").bracket(1), Some((1, 5)));
    }
}
