//! The page: where each line of a text goes, drawing it, and which place a click means.
//! Only lines on screen are ever laid out. A very long line is cut into parts, so a 5 MB line is as quick as a short one.
use crate::words::tr;
use crate::{buf::Buf, code, diff::{self, Hunk}, doc::{Doc, Mark, Sel}, enc, find::Finder, gfx::{blend, Canvas, Fam, Font, Look, Text, R}, lang::{self, Kind, LANGS}, md, more::{painted, HUES}, notes, path, pic, spell, Theme};
use std::{collections::HashMap, hash::{Hash, Hasher}, ops::Range, path::PathBuf, rc::Rc};

/// A line, and which part of it.
pub type At = (usize, usize);
const LONG: usize = 4000;
const PART: usize = 2000;
/// Above the first line, and the edge at the right.
const PAD: f32 = 8.0;
pub const BAR: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paper { Plain, Ruled, Grid }
#[derive(Clone)]
pub struct Opts { /** Bold and italic words in notes have colours. */ pub tint: bool, /** The line being written stays in the middle. */ pub middle: bool, pub zoom: f32, pub wrap: bool, pub marks: bool, pub numbers: bool, pub map: bool, pub paper: Paper, pub size: f32, pub note_size: f32, pub spell: bool, pub focus: bool, /** The columns of table files are lined up. */ pub sheet: bool, /** Colours beside their codes. */ pub swatch: bool }

/// Colours beside the languages' own.
const FAINT: u8 = 20;
const MUTED: u8 = 21;
const LINK: u8 = 22;
const ODD: u8 = 23;
const BOLD: u8 = 24;
const ITALIC: u8 = 25;
const BOTH: u8 = 26;

pub struct Row {
    text: Text,
    /// For each letter on screen, its byte in the line. Marks that are hidden are simply not there.
    map: Vec<u32>,
    class: Vec<(u32, u8)>,
    deco: Vec<(Range<u32>, md::Style)>,
    pub kind: md::Line,
    /// Height of everything, room above the words, and where they start.
    h: f32, pad: f32, x: f32, len: usize,
    comp: Range<u32>,
    /** A picture, and how big it is here. */ pub pic: Option<(PathBuf, i32, i32)>, /** The line under the first row of a table. */ rule: f32,
    /** Colours before their codes. */ swatch: Vec<(u32, [u8; 4])>, /** A file that the line names. */ pub place: Option<code::Place>,
}
pub struct Seen { pub at: At, pub y: f32, pub start: usize, pub row: Rc<Row> }
#[derive(Default)]
pub struct View { /** The widths of the tables in sight, for one state of the text. */ tables: ((u64, u64, i32, u32), HashMap<usize, (usize, Rc<Vec<f32>>)>), widths: HashMap<String, Vec<f32>>, cache: HashMap<u64, Rc<Row>>, pub seen: Vec<Seen>, /** The page without its gutter, map and bar. */ pub area: R, pub gutter: R, pub map: R, pub bar: R, pub thumb: R, left: f32, wide: f32, pub comp: String, /** The part of it that is being chosen, and the caret in it. */ pub comp_part: Range<u32>, pub comp_at: u32, map_top: usize, /** Notes as plain lines, for comparing. */ pub plain: bool, pub side: Option<Side>, pub carets: Vec<R>, map_rows: HashMap<u64, Rc<lang::Runs>>, /** How many letters wide the columns of a table file are, and what that was worked out for. */ cols: Rc<Vec<u16>>, cols_of: (u64, u64, usize, usize) }

/// One text of two that are compared, and the other one. `back`: this is the second.
pub struct Side { pub hunks: Rc<Vec<Hunk>>, pub back: bool, pub other: Buf }
impl Side {
    fn of(&self, h: &Hunk) -> (Range<usize>, Range<usize>) { if self.back { (h.b.clone(), h.a.clone()) } else { (h.a.clone(), h.b.clone()) } }
    /// How many empty rows go above this line, so that the same lines stay side by side.
    fn above(&self, l: usize) -> usize { let i = self.hunks.partition_point(|h| self.of(h).0.end < l); self.hunks.get(i).map(|h| self.of(h)).filter(|h| h.0.end == l).map_or(0, |h| h.1.len().saturating_sub(h.0.len())) }
    /// Whether a line is different, and the line of the other text that it stands for.
    fn line(&self, l: usize) -> Option<Option<usize>> { let i = self.hunks.partition_point(|h| self.of(h).0.end <= l); self.hunks.get(i).map(|h| self.of(h)).filter(|h| h.0.contains(&l)).map(|(x, y)| Some(y.start + l - x.start).filter(|o| *o < y.end)) }
}

/// What a click on the page means, beyond a place in the text.
#[derive(Clone, PartialEq, Debug)]
pub enum On { Text, Check(usize), Link(String), Url(String), Tag(String), Picture(PathBuf), Unfold(usize), /** A file that is named, its line and column. */ Place(PathBuf, usize, usize) }

pub fn parts(d: &Doc, l: usize) -> usize { let n = d.buf.line_end(l).saturating_sub(d.buf.line_start(l)); if n <= LONG { 1 } else { n.div_ceil(PART) } }
fn bounds(d: &Doc, at: At) -> Range<usize> {
    let (a, b) = (d.buf.line_start(at.0), d.buf.line_end(at.0).max(d.buf.line_start(at.0)));
    if b - a <= LONG { return a..b; }
    d.buf.floor(a + at.1 * PART)..if a + (at.1 + 1) * PART >= b { b } else { d.buf.floor(a + (at.1 + 1) * PART) }
}
pub fn block(d: &Doc, p: usize) -> At {
    let l = d.buf.line_of(p);
    let (a, n) = (d.buf.line_start(l), parts(d, l));
    if n == 1 { return (l, 0); }
    let mut k = ((p - a) / PART).min(n - 1);
    if k > 0 && bounds(d, (l, k)).start > p { k -= 1; }
    (l, k)
}
fn down(d: &Doc, at: At) -> Option<At> { if at.1 + 1 < parts(d, at.0) { Some((at.0, at.1 + 1)) } else { d.down(at.0).map(|l| (l, 0)) } }
fn up(d: &Doc, at: At) -> Option<At> { if at.1 > 0 { Some((at.0, at.1 - 1)) } else { d.up(at.0).map(|l| (l, parts(d, l) - 1)) } }

impl Row {
    /// The letter on screen for a byte of the line.
    fn pos(&self, byte: usize) -> u32 { self.map.partition_point(|m| (*m as usize) < byte) as u32 }
    fn byte(&self, pos: u32) -> usize { self.map.get(pos as usize).map_or(self.len, |m| *m as usize) }
    fn class_at(&self, p: u32) -> u8 { self.class.get(self.class.partition_point(|c| c.0 <= p)).map_or(0, |c| c.1) }
}
/// The colour of italic words. In some themes the first choice looks like any other word.
pub fn slant(t: &Theme) -> u32 { if crate::theme::far(t.syn_property, t.ink) > 60 { t.syn_property } else { t.syn_type } }
pub fn ink(t: &Theme, c: u8) -> u32 { match c { lang::KEY => t.syn_keyword, lang::STR => t.syn_string, lang::NUM => t.syn_number, lang::COM => t.syn_comment, lang::FUN => t.syn_function, lang::TYPE => t.syn_type, lang::PROP => t.syn_property, lang::PRE | BOTH => t.syn_preproc, BOLD => t.accent_ink, ITALIC => slant(t), FAINT => t.ink_faint, MUTED => t.ink_muted, LINK => t.second, ODD | lang::WARN => t.warn, lang::BAD => t.danger, lang::DIM => t.ink_faint, _ => t.ink } }

impl View {
    fn note(&self, d: &Doc) -> bool { d.is_note() && !self.plain }
    /// A text file that looks like a note, though every sign in it stays as it is.
    fn soft(&self, d: &Doc) -> bool { d.soft && d.is_txt() && !self.plain && self.side.is_none() }
    /// Words on paper, not code beside numbers.
    fn leaf(&self, d: &Doc) -> bool { self.note(d) || self.soft(d) }
    fn sheeted(d: &Doc, o: &Opts) -> bool { o.sheet && LANGS[d.lang].kind == Kind::Csv && !d.hex }
    fn wraps(&self, d: &Doc, o: &Opts) -> bool { self.leaf(d) || o.wrap && !Self::sheeted(d, o) }
    /// How wide the columns are. A long file is read once; after that they only grow for what is in sight.
    fn measure(&mut self, d: &Doc) {
        let key = (d.id, d.rev, d.lang, d.top);
        if key == self.cols_of { return; }
        let (old, sep) = (std::mem::replace(&mut self.cols_of, key), lang::sep(d.lang));
        let again = (old.0, old.2) != (d.id, d.lang) || old.1 != d.rev && d.buf.len() < 256 << 10;
        let mut v: Vec<u16> = if again { vec![] } else { self.cols.to_vec() };
        let mut take = |s: &str, st: u32| {
            let (c, next) = code::cells(s, sep, st);
            if st & 1 == 0 { for (i, c) in c.into_iter().enumerate().take(500) { let n = (letters(&s[c]) as u16).min(60); if i < v.len() { v[i] = v[i].max(n); } else { v.push(n); } } }
            next
        };
        if again { let t = d.buf.slice(0..d.buf.floor((4 << 20).min(d.buf.len()))); let mut st = 0; for l in t.split('\n') { st = take(l.strip_suffix('\r').unwrap_or(l), st); } }
        else { for l in d.top..(d.top + 120).min(d.buf.lines()) { if d.buf.line_end(l).saturating_sub(d.buf.line_start(l)) <= LONG { take(&d.buf.line(l), d.known(l)); } } }
        if *self.cols != v { self.cols = Rc::new(v); }
    }
    /// Empty room above and below a line, when two texts are compared.
    fn gap(&self, cv: &Canvas, d: &Doc, at: At, o: &Opts) -> (f32, f32) { let Some(s) = &self.side else { return (0.0, 0.0) }; let h = self.line_h(cv, false, o); (if at.1 == 0 { s.above(at.0) as f32 * h } else { 0.0 }, if at.0 + 1 == d.buf.lines() { s.above(at.0 + 1) as f32 * h } else { 0.0 }) }
    pub fn forget(&mut self) { self.cache.clear(); self.widths.clear(); self.tables.1.clear(); self.map_rows.clear(); }
    pub fn line_h(&self, cv: &Canvas, note: bool, o: &Opts) -> f32 { (if note { 28.0 * o.note_size / 16.0 } else { 22.0 * o.size / 14.0 } * o.zoom * cv.scale).round() }
    fn code_w(cv: &mut Canvas, o: &Opts) -> f32 { cv.width(Font { fam: Fam::Code, px: o.size * o.zoom, bold: false, italic: false }, "0000000000000000") as f32 / 16.0 }

    /// Lays out one line or part of one, unless it is already known.
    fn row(&mut self, cv: &mut Canvas, d: &mut Doc, at: At, o: &Opts) -> (usize, Rc<Row>) {
        let r = bounds(d, at);
        let s = d.buf.slice(r.clone());
        let st = if at.1 == 0 { d.state(at.0) } else { 0 };
        let note = self.note(d);
        let head = d.main().h;
        let here = head >= r.start && (head < r.end || head == r.end && at.1 + 1 == parts(d, at.0));
        // In a note, the line with a caret on it shows its marks.
        let open = note && o.focus && d.sels.iter().any(|s| s.h >= r.start && s.h <= r.end);
        let inside = if open { d.sels.iter().filter(|s| s.h >= r.start && s.h <= r.end).map(|s| s.h - r.start).min() } else { None };
        let txt = d.styled && d.is_txt() && !self.plain && self.side.is_none() && parts(d, at.0) == 1;
        // Marks such as ** only show while the caret is at their words.
        let bare: Vec<usize> = if o.focus && (open || txt) { let near: Vec<Range<usize>> = d.sels.iter().map(|s| s.range()).filter(|s| s.start >= r.start && s.end <= r.end).map(|s| s.start - r.start..s.end - r.start).collect(); if near.is_empty() { vec![] } else { md::read(&s, if txt { 0 } else { md::kind(&s, st).1 }, txt).iter().filter(|p| near.iter().any(|n| p.a <= n.start && n.end <= p.d)).map(|p| p.a).collect() } } else { vec![] };
        let comp = if here && o.focus && !self.comp.is_empty() { Some((head - r.start, self.comp.clone())) } else { None };
        let table = if note && st == 0 && md::table(&s) { self.table(cv, d, at.0, o) } else { None };
        let picture = if note && st == 0 { self.picture(cv, d, &s) } else { None };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (table.as_ref().map(|t| (t.0.iter().map(|w| w.to_bits()).collect::<Vec<_>>(), t.1)), &picture).hash(&mut h);
        (&s, d.lang, st, open, inside.map(|i| note && i < md::kind(&s, st).1), o.zoom.to_bits(), self.area.w, o.wrap, &comp, d.tab, self.plain, r.len() > LONG || parts(d, at.0) > 1).hash(&mut h);
        let sheet = Self::sheeted(d, o);
        (&bare, txt, self.soft(d), d.txt == lang::Txt::Even, &d.base, o.swatch, o.tint, sheet.then_some(&self.cols), sheet && at.0 == 0).hash(&mut h);
        let key = h.finish();
        if let Some(r2) = self.cache.get(&key) { return (r.start, r2.clone()); }
        if self.cache.len() > 500 { self.cache.clear(); }
        let row = Rc::new(if note { self.note_row(cv, &s, st, inside, comp, o, table, picture, &bare) } else { self.code_row(cv, d, &s, st, comp, o, at.0, txt.then_some(&bare)) });
        self.cache.insert(key, row.clone());
        (r.start, row)
    }
    /// The picture that a line is, and its size on this page.
    fn picture(&self, cv: &Canvas, d: &Doc, s: &str) -> Option<(PathBuf, i32, i32)> {
        let dir = d.path.as_ref().and_then(|p| p.parent()).unwrap_or(crate::os::notes());
        let p = pic::file(md::picture(s)?.1, dir)?;
        let (w, h) = pic::size(&p)?;
        let most = (cv.px(560.0) as f32 / h as f32).min(self.area.w as f32 / w as f32).min(1.0);
        Some((p, ((w as f32 * most) as i32).max(1), ((h as f32 * most) as i32).max(1)))
    }
    /// How wide each column is, and whether this is the first row. Nothing if the table does not fit, so that it can wrap.
    fn table(&mut self, cv: &mut Canvas, d: &mut Doc, l: usize, o: &Opts) -> Option<(Rc<Vec<f32>>, bool)> {
        let key = (d.id, d.rev, self.area.w, (o.zoom * o.note_size).to_bits());
        if self.tables.0 != key { self.tables = (key, HashMap::new()); }
        let mut w = self.tables.1.iter().find(|(a, t)| **a <= l && l < t.0).map(|(a, t)| (*a, t.1.clone()));
        if w.is_none() {
            let r = d.table(l)?;
            if self.widths.len() > 3000 { self.widths.clear(); }
            let mut v: Vec<f32> = vec![];
            for (k, l) in r.clone().enumerate() {
                let s = d.buf.line(l);
                if md::divider(&s) { continue; }
                let name = format!("{}{s}", if k == 0 { "#" } else { "" });
                let m = match self.widths.get(&name) { Some(m) => m.clone(), None => { let row = self.note_row(cv, &s, 0, None, None, o, Some((Rc::new(vec![-1.0]), k == 0)), None, &[]); let m: Vec<f32> = notes::cells(&s).into_iter().map(|c| row.text.at(row.pos(c.end)).0 - row.text.at(row.pos(c.start)).0).collect(); self.widths.insert(name, m.clone()); m } };
                for (i, w) in m.into_iter().enumerate() { if i < v.len() { v[i] = v[i].max(w); } else { v.push(w); } }
            }
            let bar = 8.0 * cv.scale;
            if v.iter().sum::<f32>() + bar * (v.len() + 2) as f32 > self.area.w as f32 { v.clear(); }
            let v = Rc::new(v);
            self.tables.1.insert(r.start, (r.end, v.clone()));
            w = Some((r.start, v));
        }
        w.map(|(a, w)| (w, a == l))
    }
    #[allow(clippy::too_many_arguments)]
    fn code_row(&mut self, cv: &mut Canvas, d: &Doc, s: &str, st: u32, comp: Option<(usize, String)>, o: &Opts, l: usize, txt: Option<&Vec<usize>>) -> Row {
        let long = parts(d, l) > 1;
        let (kind, sheet) = (LANGS[d.lang].kind, Self::sheeted(d, o) && !long);
        let mut runs = vec![];
        lang::paint(d.lang, s, st, &mut runs);
        let (soft, z) = (self.soft(d), o.zoom * o.note_size / 16.0);
        let font = if !soft { Font { fam: Fam::Code, px: o.size * o.zoom, bold: false, italic: false } } else if d.txt == lang::Txt::Even { Font { fam: Fam::Code, px: 14.0 * z, bold: false, italic: false } } else { Font { fam: Fam::Sans, px: 16.0 * z, bold: false, italic: false } };
        let mut b = Build::new(s, comp);
        b.sheet = sheet;
        let mut looks = vec![];
        let mut i = 0;
        if let Some(bare) = txt { runs.clear(); let done = md::kind(s, 0).0 == md::Line::Task(true); b.dressed(s, &md::spans_txt(s), 0, &[], bare, Wear { font, base: if done { MUTED } else { 0 }, done, first: false, tint: o.tint }, &mut looks); i = s.len(); }
        for (e, c) in runs { let a = b.u.len() as u32; b.put(i..e as usize, c); if c == lang::COM { looks.push(Look { at: a..b.u.len() as u32, font: Font { italic: true, ..font } }); } i = e as usize; }
        b.put(i..s.len(), 0);
        b.end();
        // The names on top of a table are strong.
        if sheet && l == 0 { looks.push(Look { at: 0..b.u.len() as u32, font: Font { bold: true, ..font } }); }
        let width = (soft || o.wrap && !sheet || long).then(|| (self.area.w as f32 / cv.scale - if soft { 0.0 } else { 24.0 }).max(60.0));
        let one = Self::code_w(cv, o);
        let (tab, high) = if soft && d.txt != lang::Txt::Even { (32.0 * z, 28.0 * z) } else if soft { (one * d.tab as f32 / cv.scale * 14.0 * z / (o.size * o.zoom), 28.0 * z) } else { (one * d.tab as f32 / cv.scale, 22.0 * o.size / 14.0 * o.zoom) };
        let pos = |byte: usize| b.map.partition_point(|m| (*m as usize) < byte) as u32;
        let mut gaps = vec![];
        if sheet && st & 1 == 0 {
            // The room that a cell does not need goes behind the sign after it.
            let free = if s.is_ascii() && b.at.is_empty() { None } else { Some(cv.place(&b.u, font, &looks, None, high, tab)) };
            let (mut x, mut want) = (0.0, 0.0);
            let cells = code::cells(s, lang::sep(d.lang), st).0;
            for (k, c) in cells.iter().enumerate().take(cells.len() - 1) {
                x += match &free { Some(f) => f.at(pos(c.end + 1)).0 - f.at(pos(c.start)).0, None => (c.len() + 1) as f32 * one };
                want += (self.cols.get(k).copied().unwrap_or(0) + 3) as f32 * one;
                if want > x + 0.5 { gaps.push((pos(c.end), want - x)); x = want; }
            }
        }
        let swatch: Vec<(u32, [u8; 4])> = if o.swatch && matches!(kind, Kind::Code | Kind::Css | Kind::Markup) { code::colors(s, kind == Kind::Css).into_iter().map(|(i, c)| (pos(i), c)).collect() } else { vec![] };
        gaps.extend(swatch.iter().map(|w| (w.0, -(one * 1.6).round())));
        cv.gaps = gaps;
        let text = cv.place(&b.u, font, &looks, width, high, tab);
        let mut r = b.done(text, md::Line::Text, 0.0, 0.0);
        r.swatch = swatch;
        // Whole rules, so the words sit on the lines of the paper.
        if soft { let k = z * cv.scale; r.h = (r.text.h / (28.0 * k)).round().max(1.0) * (28.0 * k).round(); }
        r.place = match &d.base[..] { [dir] => code::place(s, dir), [_, _] => s.strip_prefix("    ").map(|n| (4..s.len(), n.into(), 0, 0)), _ => None };
        r
    }
    #[allow(clippy::too_many_arguments)]
    fn note_row(&mut self, cv: &mut Canvas, s: &str, st: u32, caret: Option<usize>, comp: Option<(usize, String)>, o: &Opts, table: Option<(Rc<Vec<f32>>, bool)>, picture: Option<(PathBuf, i32, i32)>, bare: &[usize]) -> Row {
        let z = o.zoom * o.note_size / 16.0;
        let (kind, n) = md::kind(s, st);
        let term = cv.ch().head == "Zakki Term";
        let sans = |px: f32| Font { fam: Fam::Sans, px: px * z, bold: false, italic: false };
        let head = |px: f32| Font { fam: Fam::Head, px: px * z, bold: true, italic: false };
        let (font, line, pad) = match kind { md::Line::Head(1) => (head(if term { 36.0 } else { 30.0 }), 36.0, 20.0), md::Line::Head(2) => (head(if term { 28.0 } else { 22.0 }), 28.0, 28.0), md::Line::Head(_) => (head(if term { 21.0 } else { 18.0 }), 28.0, 0.0), md::Line::Code => (Font { fam: Fam::Code, px: 14.0 * z, bold: false, italic: false }, 28.0, 0.0), md::Line::Fence(_) if caret.is_none() => (sans(12.0), 28.0, 0.0), md::Line::Quote => (Font { italic: true, ..sans(16.0) }, 28.0, 0.0), _ => (sans(16.0), 28.0, 0.0) };
        let mut b = Build::new(s, comp);
        let mut looks = vec![];
        let mut x = match kind { md::Line::Code | md::Line::Fence(_) => 14.0, _ => 0.0 };
        // A list keeps its bullet while its words are edited. Its marks only show when the caret goes into them.
        let list = matches!(kind, md::Line::Task(_) | md::Line::Item | md::Line::Quote);
        let shown = match caret { Some(c) => !list || c < n, None => false };
        if list && !shown { x = 28.0 + (s.len() - s.trim_start().len()) as f32 * 8.0; }
        match kind {
            md::Line::Code => { let (l, inner) = md::in_code(st).unwrap_or((1, 0)); let mut runs = vec![]; lang::paint(l, s, inner, &mut runs); let mut i = 0; for (e, c) in runs { b.put(i..e as usize, c); i = e as usize; } b.put(i..s.len(), 0); }
            md::Line::Fence(open) if caret.is_none() => if open { b.word(lang::LANGS[md::in_code(md::next(s, st)).map_or(1, |c| c.0)].name, MUTED); },
            md::Line::Rule if caret.is_none() => {}
            md::Line::Picture if caret.is_none() && picture.is_some() => {}
            md::Line::Table if caret.is_none() && table.is_some() && md::divider(s) => {}
            md::Line::Fence(_) | md::Line::Rule | md::Line::Picture => b.put(0..s.len(), FAINT),
            _ => {
                let done = kind == md::Line::Task(true);
                let base = if done || kind == md::Line::Quote { MUTED } else { 0 };
                if shown { b.put(0..n, FAINT); } else if kind == md::Line::Number { b.put(0..n, MUTED); }
                // Styles can lie inside each other, so work out each letter's, then put them in stretches.
                let sp = md::spans(s, n);
                let first = kind == md::Line::Table && table.as_ref().is_some_and(|t| t.1);
                let cols = if kind == md::Line::Table { notes::cells(s) } else { vec![] };
                b.dressed(s, &sp, n, &cols, bare, Wear { font, base, done, first, tint: o.tint }, &mut looks);
            }
        }
        b.end();
        if cv.ch().caps && matches!(kind, md::Line::Head(_)) && caret.is_none() { for c in &mut b.u { if let Some(k) = char::from_u32(*c as u32).filter(|k| k.is_ascii_lowercase()) { *c = k.to_ascii_uppercase() as u16; } } }
        let lined = table.as_ref().map(|t| t.0.clone()).filter(|w| !w.is_empty());
        if let Some(w) = &lined {
            // Each cell gets the room that is missing behind its last letter.
            let free = cv.place(&b.u, font, &looks, None, line * z, 32.0 * z);
            let pos = |byte: usize| b.map.partition_point(|m| (*m as usize) < byte) as u32;
            let gaps: Vec<(u32, f32)> = notes::cells(s).into_iter().zip(w.iter()).filter_map(|(c, w)| { let (p, q) = (pos(c.start), pos(c.end)); let more = w - (free.at(q).0 - free.at(p).0); (more > 0.5 && q > 0).then(|| (q - 1, more)) }).collect();
            cv.gaps = gaps;
        }
        let width = (self.area.w as f32 / cv.scale - x * z - if kind == md::Line::Code { 14.0 } else { 0.0 }).max(60.0);
        let text = cv.place(&b.u, font, &looks, if lined.is_some() { None } else { Some(width) }, line * z, 32.0 * z);
        let k = z * cv.scale;
        let lines = (text.h / (28.0 * k)).round();
        // Headings take whole rules, so the words under them still sit on the lines.
        let unit = (28.0 * k).round();
        let h = match kind { md::Line::Head(1) => ((text.h + 20.0 * k) / unit).ceil() * unit, md::Line::Head(2) => text.rows as f32 * unit + unit, _ => lines.max(1.0) * unit };
        let shown = !b.u.is_empty();
        let mut r = b.done(text, kind, (pad * k).round(), x * k);
        r.h = h;
        if let Some(p) = &picture { r.h = ((if shown { h } else { 0.0 } + p.2 as f32 + 8.0 * k) / unit).ceil() * unit; }
        if kind == md::Line::Table && !shown { r.rule = lined.map_or(self.area.w as f32, |w| w.iter().sum::<f32>() + (w.len() + 1) as f32 * 5.0 * k); }
        r.pic = picture;
        r
    }

    // ---- where things are ----

    /// Divides the pane into gutter, page, map and bar.
    pub fn arrange(&mut self, cv: &mut Canvas, d: &Doc, mut pane: R, o: &Opts) {
        let old = self.area.w;
        if Self::sheeted(d, o) { self.measure(d); }
        self.bar = pane.tail(cv.px(BAR));
        let note = self.leaf(d);
        self.map = if o.map && !note && !d.huge() && LANGS[d.lang].kind != Kind::Text && pane.w > cv.px(420.0) { pane.tail(cv.px(84.0)) } else { R::default() };
        if note {
            let (w, m) = (cv.px(680.0 * (o.zoom * o.note_size / 16.0).max(1.0)), cv.px(24.0));
            let w = w.min(pane.w - 2 * m).max(cv.px(120.0));
            self.gutter = R::default();
            self.area = R::new(pane.x + ((pane.w - w) / 2).max(m.min(pane.w / 8)), pane.y, w, pane.h);
            self.left = 0.0;
        } else {
            let digits = d.buf.lines().to_string().len().max(3) as f32;
            let w = if o.numbers && !d.hex { digits * Self::code_w(cv, o) + 39.0 * cv.scale } else { 12.0 * cv.scale };
            self.gutter = pane.lead(w.round() as i32);
            self.area = pane;
        }
        if old != self.area.w { self.cache.clear(); }
    }
    fn pad(&self, cv: &Canvas, note: bool) -> f32 { if self.side.is_some() { return 0.0; } (if note { 14.0 } else { PAD } * cv.scale).round() }
    fn height(&mut self, cv: &mut Canvas, d: &mut Doc, at: At, o: &Opts) -> f32 { let g = self.gap(cv, d, at, o); self.row(cv, d, at, o).1.h + g.0 + g.1 }
    pub fn scroll(&mut self, cv: &mut Canvas, d: &mut Doc, by: f32, o: &Opts) {
        let mut at = (d.top.min(d.buf.lines() - 1), d.top_part);
        if let Some(f) = d.hidden(at.0) { at = (f.0, 0); }
        at.1 = at.1.min(parts(d, at.0) - 1);
        let mut off = d.off + by;
        while off < 0.0 { match up(d, at) { Some(u) => { at = u; off += self.height(cv, d, u, o); } None => { off = 0.0; break; } } }
        loop { let h = self.height(cv, d, at, o); if off < h { break; } match down(d, at) { Some(n) => { at = n; off -= h; } None => { off = 0.0; break; } } }
        // Past the end, some lines stay in sight.
        let (mut last, mut room) = ((d.buf.lines() - 1, 0), self.area.h as f32 * if o.middle { 0.5 } else { 0.6 });
        if let Some(f) = d.hidden(last.0) { last = (f.0, 0); }
        last.1 = parts(d, last.0) - 1;
        if last.0 - at.0 < 300 {
            loop { let h = self.height(cv, d, last, o); if room <= h { let most = (last, (h - room).max(0.0)); if (at, off) > most { (at, off) = most; } break; } room -= h; match up(d, last) { Some(u) => last = u, None => { (at, off) = (last, 0.0); break; } } }
        }
        (d.top, d.top_part, d.off) = (at.0, at.1, off.round());
    }
    /// Scrolls just enough to see the caret, or puts it in the middle.
    pub fn show(&mut self, cv: &mut Canvas, d: &mut Doc, o: &Opts, middle: bool) {
        d.unhide();
        let p = d.main().h;
        let at = block(d, p);
        let (start, row) = self.row(cv, d, at, o);
        let (x, y, h) = row.text.at(row.pos(p - start));
        let (y, room) = (y + row.pad + self.gap(cv, d, at, o).0, self.area.h as f32 - self.pad(cv, self.leaf(d)) - h * 1.5);
        let above = |v: &mut View, cv: &mut Canvas, d: &mut Doc, mut room: f32| { // the place this far above the caret
            let mut a = at;
            let mut off = y;
            while off < room { match up(d, a) { Some(u) => { room -= off; a = u; off = v.height(cv, d, u, o); } None => return (a, 0.0) } }
            (a, off - room)
        };
        let top = ((d.top, d.top_part), d.off);
        if middle { let t = above(self, cv, d, self.area.h as f32 * if o.middle { 0.5 } else { 0.4 }); ((d.top, d.top_part), d.off) = t; }
        else if top.0 > at || top.0 == at && d.off > y { ((d.top, d.top_part), d.off) = (at, y); }
        else { let low = above(self, cv, d, room); if (top.0, top.1) < low { ((d.top, d.top_part), d.off) = low; } }
        let edge = 40.0 * cv.scale;
        let w = self.area.w as f32;
        if self.wraps(d, o) { d.left = 0.0; } else if x < d.left + 4.0 { d.left = (x - edge * 2.0).max(0.0); } else if x > d.left + w - edge { d.left = x - w + edge * 2.0; }
        self.scroll(cv, d, 0.0, o);
    }
    /// One row up or down, keeping the column.
    pub fn vertical(&mut self, cv: &mut Canvas, d: &mut Doc, s: Sel, by: i32, o: &Opts) -> Sel {
        let at = block(d, s.h);
        let (start, row) = self.row(cv, d, at, o);
        let (x, y, h) = row.text.at(row.pos(s.h - start));
        let want = s.x.unwrap_or(x + row.x);
        let to = y + h * (0.5 + by as f32);
        let hit = |start: usize, r: &Row, y: f32| { let p = start + r.byte(r.text.hit(want - r.x, y)); Sel { a: s.a, h: p, x: Some(want) } };
        if to > 0.0 && to < row.text.h { let n = hit(start, &row, to); if n.h != s.h { return n; } }
        match if by < 0 { up(d, at) } else { down(d, at) } {
            Some(n) => { let (start, r) = self.row(cv, d, n, o); hit(start, &r, if by < 0 { r.text.h - 1.0 } else { 1.0 }) }
            None => Sel { a: s.a, h: if by < 0 { 0 } else { d.buf.len() }, x: Some(want) },
        }
    }
    /// The start or end of the row that the caret is on, when a line is wrapped.
    pub fn row_edge(&mut self, cv: &mut Canvas, d: &mut Doc, p: usize, end: bool, o: &Opts) -> usize {
        let at = block(d, p);
        let (start, row) = self.row(cv, d, at, o);
        let (_, y, h) = row.text.at(row.pos(p - start));
        if row.text.rows <= 1 { return if end { d.buf.line_end(at.0) } else { d.home(p) }; }
        let q = start + row.byte(row.text.hit(if end { 1e6 } else { 0.0 }, y + h / 2.0));
        if !end && y < 1.0 { return d.home(p); }
        if end && row.text.at(row.pos(q - start)).1 > y { d.prev(q) } else { q }
    }
    /// The row that a place is on, as it is on screen. The last one of a line has the line ending too.
    pub fn row_range(&mut self, cv: &mut Canvas, d: &mut Doc, p: usize, o: &Opts) -> Range<usize> {
        let at = block(d, p);
        let r = bounds(d, at);
        let end = if at.1 + 1 < parts(d, at.0) { r.end } else if at.0 + 1 < d.buf.lines() { d.buf.line_start(at.0 + 1) } else { d.buf.len() };
        let (start, row) = self.row(cv, d, at, o);
        if row.text.rows <= 1 { return r.start..end; }
        let n = row.map.len() as u32;
        let (_, y, h) = row.text.at(row.pos(p.saturating_sub(start)));
        // Letters go down the rows in their order, also where they run from right to left.
        let first = |below: f32| { let (mut a, mut b) = (0, n); while a < b { let m = (a + b) / 2; if row.text.at(m).1 < below { a = m + 1; } else { b = m; } } a };
        let (a, b) = (first(y - h / 2.0), first(y + h / 2.0));
        (if a == 0 { r.start } else { start + row.byte(a) })..if b >= n { end } else { start + row.byte(b) }
    }
    /// The boxes around a stretch of text, as far as they are in sight.
    pub fn boxes(&self, r: Range<usize>) -> Vec<R> {
        let mut out = vec![];
        for s in &self.seen {
            let (a, b) = (r.start.max(s.start), r.end.min(s.start + s.row.len));
            if a >= b { continue; }
            for (x, y, w, h) in s.row.text.boxes(s.row.pos(a - s.start)..s.row.pos(b - s.start)) {
                let q = R::new((self.area.x as f32 + s.row.x - self.left + x) as i32, (s.y + s.row.pad + y) as i32, w.ceil() as i32, h.ceil() as i32).and(self.area);
                if q.w > 0 && q.h > 0 { out.push(q); }
            }
        }
        out
    }
    /// What is in sight, from its first letter to its last.
    pub fn seen_range(&self) -> Option<Range<usize>> { let l = self.seen.last()?; Some(self.seen.first()?.start..l.start + l.row.len) }
    pub fn rows_on_page(&self, cv: &Canvas, d: &Doc, o: &Opts) -> i32 { (self.area.h as f32 / self.line_h(cv, self.leaf(d), o)) as i32 }
    /// The place in the text under a point, and what else is there.
    pub fn hit(&self, d: &Doc, x: i32, y: i32) -> (usize, On) {
        let Some(s) = self.seen.iter().rev().find(|s| y as f32 >= s.y).or(self.seen.first()) else { return (0, On::Text) };
        let r = &s.row;
        let (px, py) = (x as f32 - self.area.x as f32 - r.x + self.left, y as f32 - s.y - r.pad);
        let pos = r.text.hit(px, py.clamp(0.0, (r.text.h - 1.0).max(0.0)));
        let p = d.buf.floor(s.start + r.byte(pos).min(r.len));
        let below = py > r.h - r.pad;
        let mut on = On::Text;
        if let Some((f, w, h)) = &r.pic { let top = s.y + r.h - *h as f32 - 4.0; if px >= 0.0 && px < *w as f32 && y as f32 >= top && (y as f32) < s.y + r.h { return (p, On::Picture(f.clone())); } }
        if self.note(d) && !below && parts(d, s.at.0) == 1 {
            if matches!(r.kind, md::Line::Task(_)) && r.x > 0.0 && px < 0.0 && px > -r.x { on = On::Check(s.at.0); }
            else if px >= 0.0 && px <= r.text.w {
                let line = d.buf.line(s.at.0);
                let (k, n) = md::kind(&line, 0);
                let under = r.text.hit(px, py).min(r.map.len() as u32);
                let q = r.byte(under);
                if let Some(sp) = md::spans(&line, n).iter().rev().find(|p| q >= p.b && q <= p.c && matches!(p.style, md::Style::Link | md::Style::Url | md::Style::Tag)) { if k != md::Line::Code && r.kind != md::Line::Code { let t = md::target(&line, sp).to_string(); on = match sp.style { md::Style::Link => On::Link(t), md::Style::Tag => On::Tag(t), _ => On::Url(t) }; } }
            }
        }
        if d.styled && d.is_txt() && !self.plain && !below && px >= 0.0 && px <= r.text.w && parts(d, s.at.0) == 1 {
            let line = d.buf.line(s.at.0);
            let q = r.byte(r.text.hit(px, py).min(r.map.len() as u32));
            let box_at = line.len() - line.trim_start().len() + 2;
            if matches!(md::kind(&line, 0).0, md::Line::Task(_)) && q >= box_at && q < box_at + 3 { on = On::Check(s.at.0); }
            else if let Some(p) = md::spans_txt(&line).iter().find(|p| p.style == md::Style::Url && q >= p.b && q < p.c) { on = On::Url(md::target(&line, p).to_string()); }
        }
        if let Some((at, f, l, c)) = r.place.as_ref().filter(|_| !below && px >= 0.0 && px <= r.text.w) { let q = r.byte(r.text.hit(px, py)); if at.start <= q && q <= at.end { on = On::Place(f.clone(), *l, *c); } }
        if d.fold_at(s.at.0).is_some() && px > r.text.w && !below { on = On::Unfold(s.at.0); }
        (p, on)
    }
    /// The lines on screen: each with its place and kind.
    pub fn rows(&self) -> Vec<(usize, R, md::Line)> { self.seen.iter().filter(|s| s.at.1 == 0).map(|s| (s.at.0, R::new(self.area.x, s.y as i32, self.area.w, s.row.h as i32), s.row.kind)).collect() }
    pub fn row_at(&self, y: i32) -> Option<usize> { self.seen.iter().find(|s| y as f32 >= s.y && (y as f32) < s.y + s.row.h && y < self.area.bottom()).map(|s| s.at.0) }
    /// The first row of words in a line.
    pub fn first_of(&self, l: usize) -> Option<R> { let s = self.seen.iter().find(|s| s.at == (l, 0))?; let (_, y, h) = s.row.text.at(0); Some(R::new(self.area.x, (s.y + s.row.pad + y) as i32, self.area.w, h as i32)) }
    /// The line before which something lands that is let go at this height.
    pub fn gap_at(&self, d: &Doc, y: i32) -> usize { let Some(s) = self.seen.iter().find(|s| (y as f32) < s.y + s.row.h).or(self.seen.last()) else { return 0 }; let l = s.at.0; if (y as f32) < s.y + s.row.h / 2.0 { l } else { d.down(l).unwrap_or(d.buf.lines()) } }
    pub fn gap_y(&self, l: usize) -> Option<i32> { self.seen.iter().find(|s| s.at.0 >= l).map(|s| s.y as i32).or_else(|| self.seen.last().map(|s| (s.y + s.row.h) as i32)) }
    /// The line whose gutter is at this height.
    pub fn line_at(&self, y: i32) -> usize { self.seen.iter().rev().find(|s| y as f32 >= s.y).or(self.seen.first()).map_or(0, |s| s.at.0) }
    /// A caret for every line between two points, for a block of text.
    pub fn column(&mut self, cv: &mut Canvas, d: &mut Doc, from: (usize, f32), x: i32, y: i32, o: &Opts) -> Vec<Sel> {
        let to = (self.hit(d, x, y).0, x as f32 - self.area.x as f32 + self.left);
        let (a, b) = (d.buf.line_of(from.0), d.buf.line_of(to.0));
        let mut v: Vec<Sel> = (a.min(b)..=a.max(b)).take(10_000).filter(|l| d.hidden(*l).is_none()).collect::<Vec<_>>().into_iter().map(|l| { let (start, r) = self.row(cv, d, (l, 0), o); let p = |x: f32| start + r.byte(r.text.hit(x, 1.0)); Sel::new(p(from.1), p(to.1)) }).collect();
        if b < a { v.reverse(); }
        v
    }
    pub fn x_of(&self, x: i32) -> f32 { x as f32 - self.area.x as f32 + self.left }

    // ---- drawing ----

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, cv: &mut Canvas, d: &mut Doc, pane: R, o: &Opts, find: Option<&Finder>, caret: bool, hover: (i32, i32)) {
        self.arrange(cv, d, pane, o);
        let t = cv.th();
        let (note, hint) = (self.leaf(d), self.note(d));
        cv.fill(pane, t.page);
        self.seen.clear();
        self.carets.clear();
        if d.top >= d.buf.lines() { d.top = d.buf.lines() - 1; d.off = 0.0; }
        d.top_part = d.top_part.min(parts(d, d.top) - 1);
        let at0 = (d.top, d.top_part);
        let first = at0 == (0, 0);
        let mut y = self.area.y as f32 + if first { self.pad(cv, note) - d.off } else { -d.off };
        let mut at = Some(at0);
        while let Some(a) = at {
            if y >= self.area.bottom() as f32 { break; }
            let (start, row) = self.row(cv, d, a, o);
            let (h, g) = (row.h, self.gap(cv, d, a, o));
            y += g.0;
            self.seen.push(Seen { at: a, y, start, row });
            y += h + g.1;
            at = down(d, a);
        }
        let end = y;
        self.wide = self.seen.iter().map(|s| s.row.text.w).fold(0.0, f32::max);
        if self.wraps(d, o) { d.left = 0.0; }
        self.left = d.left;
        let old = cv.clip(pane);
        let unit = self.line_h(cv, note, o);
        if note && o.paper != Paper::Plain {
            let r = R::new(self.area.x - cv.px(8.0), self.area.y, self.area.w + cv.px(16.0), self.area.h);
            let from = self.seen.first().map_or(0.0, |s| s.y) - (4.0 * cv.scale).round();
            let mut y = from + unit;
            while y < r.bottom() as f32 { cv.fill(R::new(r.x, y as i32, r.w, 1), t.rule); y += unit; }
            if o.paper == Paper::Grid { let mut x = r.x as f32; while x <= r.right() as f32 { cv.fill(R::new(x as i32, r.y.max((from) as i32), 1, r.h), t.rule); x += unit; } }
        }
        if self.side.is_some() { for s in &self.seen { let g = self.gap(cv, d, s.at, o); for (y, h) in [(s.y - g.0, g.0), (s.y + s.row.h, g.1)] { if h > 0.0 { let a = (y as i32).max(pane.y); cv.fill(R::new(self.gutter.x, a, self.area.right() - self.gutter.x, ((y + h) as i32).min(pane.bottom()) - a), t.surface_sunken); } } } }
        let inner = cv.clip(R::new(self.area.x - if note { cv.px(16.0) } else { 0 }, self.area.y, self.area.w + if note { cv.px(32.0) } else { 0 }, self.area.h));
        let main = d.main();
        let cur = d.buf.line_of(main.h);
        let pair = if main.empty() && !note { d.bracket(main.h) } else { None };
        // The selected word, wherever else it is on the page.
        let twin = (!main.empty() && d.sels.len() == 1 && main.range().len() < 100).then(|| d.buf.slice(main.range())).filter(|w| !w.trim().is_empty() && !w.contains('\n') && d.word(main.range().start) == main.range());
        let seen = std::mem::take(&mut self.seen);
        for s in &seen { self.draw_row(cv, d, s, o, find, pair, twin.as_deref(), cur, unit); }
        // An empty note says what it is for.
        if d.buf.len() == 0 && self.comp.is_empty() { if let Some(s) = seen.first() { let f = if note { Font { fam: Fam::Sans, px: o.note_size * o.zoom, bold: false, italic: false } } else { Font { fam: Fam::Code, px: o.size * o.zoom, bold: false, italic: false } }; if hint { cv.text(f, R::new(self.area.x + cv.px(3.0), s.y as i32, self.area.w, unit as i32), t.ink_faint, if d.shut { tr("This note is locked") } else { tr("Write something down") }); } } }
        if o.focus {
            for q in &d.sels {
                let b = block(d, q.h);
                let Some(s) = seen.iter().find(|s| s.at == b) else { continue };
                let mut pos = s.row.pos(q.h - s.start);
                if q.h == main.h { pos += (s.row.comp.end - s.row.comp.start).min(self.comp_at); }
                let (x, y, h) = s.row.text.at(pos);
                let ch = (o.size * o.zoom * cv.scale * 1.3).max(h * 0.0);
                let tall = if note { (h * 0.78).min(match s.row.kind { md::Line::Head(1) => 36.0, md::Line::Head(2) => 26.0, _ => 22.0 } * o.zoom * o.note_size / 16.0 * cv.scale) } else { ch.min(h) };
                let x = self.area.x as f32 + s.row.x + x - self.left;
                let w = if d.over && q.empty() && q.h < d.buf.line_end(b.0) { Self::code_w(cv, o).round() as i32 } else { cv.px(2.0).max(1) };
                let r = R::new(x.round() as i32, (s.y + s.row.pad + y + (h - tall) / 2.0).round() as i32, w, tall.round() as i32);
                self.carets.push(r);
                if caret { if w > cv.px(2.0).max(1) { cv.tint(r, t.accent, 150); } else { cv.fill(r, t.accent); } }
            }
        }
        cv.unclip(inner);
        if !note { self.draw_gutter(cv, d, &seen, o, cur, hover); }
        else if !hint { for s in seen.iter().filter(|s| s.at.1 == 0 && d.marks.contains(&s.at.0)) { let n = cv.px(12.0); cv.icon(path::BOOKMARK, self.area.x - cv.px(20.0), s.y as i32 + (unit as i32 - n) / 2, n, t.second); } }
        if self.map.w > 0 { self.draw_map(cv, d, seen.len()); }
        self.seen = seen;
        // The bar shows the place among the lines, which is known even for a huge file.
        self.thumb = R::default();
        let n = d.buf.lines();
        if n > 1 && (end > self.area.bottom() as f32 || d.top > 0 || d.off > 0.0) {
            let vis = self.seen.iter().map(|s| s.at.0).max().unwrap_or(0).saturating_sub(d.top) + 1;
            let h = ((self.bar.h as f32 * vis as f32 / (n + vis) as f32) as i32).max(cv.px(28.0)).min(self.bar.h);
            let f = (d.top as f32 + d.off / unit.max(1.0) / 8.0) / (n - 1) as f32;
            let y = self.bar.y + ((self.bar.h - h) as f32 * f.min(1.0)) as i32;
            self.thumb = R::new(self.bar.x, y, self.bar.w, h);
            // Where the differences are in the whole text.
            if let Some(x) = &self.side { let mut last = -1; for h in x.hunks.iter() { let (m, o) = x.of(h); let y = self.bar.y + (m.start as f64 / n as f64 * self.bar.h as f64) as i32; if y > last + 1 { cv.fill(R::new(self.bar.x, y, cv.px(4.0), cv.px(2.0).max(2)), if o.is_empty() || m.is_empty() { if o.is_empty() == x.back { t.ok } else { t.danger } } else { t.warn }); last = y; } } }
            let hot = self.bar.has(hover.0, hover.1);
            let r = self.thumb.inset(cv.px(if hot { 3.0 } else { 4.0 }));
            cv.round(r, 6.0, if hot { t.ink_muted } else { t.line_strong });
        }
        cv.unclip(old);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_row(&self, cv: &mut Canvas, d: &Doc, s: &Seen, o: &Opts, find: Option<&Finder>, pair: Option<(usize, usize)>, twin: Option<&str>, cur: usize, unit: f32) {
        let t = cv.th();
        let r = &s.row;
        let note = self.leaf(d);
        let k = cv.scale;
        let (x0, y0) = (self.area.x as f32 + r.x - self.left, s.y + r.pad);
        let len = r.len;
        let end = s.start + len;
        let rect = |b: &(f32, f32, f32, f32)| R::new((x0 + b.0).round() as i32, (y0 + b.1).round() as i32, b.2.round() as i32, b.3.round() as i32);
        let area = self.area;
        if s.at.0 == cur && !note && o.focus { let (a, h) = (s.y as i32, r.h as i32); for y in [a, a + h - 1] { cv.fill(R::new(area.x, y, area.w, 1), t.rule); } }
        if let Some((c, q, s2)) = self.side.as_ref().and_then(|x| x.line(s.at.0).map(|q| (if q.is_some() { t.warn } else if x.back { t.ok } else { t.danger }, q, x))) {
            cv.tint(R::new(area.x, s.y as i32, area.w, r.h as i32), c, 30);
            // Of a line that only changed, the words that did.
            if let (Some(q), 0) = (q.filter(|q| *q < s2.other.lines()), s.at.1) { let (a, b) = (d.buf.slice(s.start..end), s2.other.line(q)); for w in diff::inside(&a, &b).map_or(vec![], |w| w.0) { for b in r.text.boxes(r.pos(w.start)..r.pos(w.end)) { let q = rect(&b); cv.tint(R::new(q.x, q.y + 1, q.w, q.h - 2), c, 70); cv.fill(R::new(q.x, q.bottom() - 2, q.w, 1), c); } } }
        }
        match r.kind {
            md::Line::Code | md::Line::Fence(_) if note => {
                // A code block is a box with its language on top.
                let b = R::new(area.x, s.y as i32, area.w, r.h as i32);
                let top = r.kind == md::Line::Fence(true);
                cv.fill(b, if top { t.surface } else { t.page });
                for e in [R::new(b.x, b.y, 1, b.h), R::new(b.right() - 1, b.y, 1, b.h)] { cv.fill(e, t.line); }
                if top { cv.fill(R::new(b.x, b.y, b.w, 1), t.line); cv.fill(R::new(b.x, b.bottom() - 1, b.w, 1), t.line); }
                if r.kind == md::Line::Fence(false) { cv.fill(R::new(b.x, b.bottom() - 1, b.w, 1), t.line); }
            }
            md::Line::Table if r.rule > 0.0 => cv.fill(R::new(area.x, (s.y + r.h / 2.0) as i32, r.rule as i32, cv.px(1.0).max(1)), t.line_strong),
            md::Line::Rule if r.map.is_empty() => cv.fill(R::new(area.x, (s.y + r.h / 2.0) as i32, area.w, cv.px(1.0).max(1)), t.line_strong),
            md::Line::Task(done) if r.x > 0.0 => {
                let n = (18.0 * o.zoom * k).round() as i32;
                let b = R::new((x0 - 28.0 * o.zoom * k).round() as i32, (s.y + (unit - n as f32) / 2.0).round() as i32, n, n);
                if done { cv.round(b, cv.ch().r.min(4.0), t.accent); let i = (12.0 * o.zoom * k).round() as i32; let m = b.mid(i, i); cv.icon(path::CHECK, m.x, m.y, i, t.on_accent); } else { cv.boxed(b, cv.ch().r.min(4.0), t.page, t.line_strong, 2.0); }
            }
            md::Line::Item if r.x > 0.0 => { let n = (6.0 * o.zoom * k).round() as i32; cv.round(R::new((x0 - 20.0 * o.zoom * k).round() as i32, (s.y + (unit - n as f32) / 2.0).round() as i32, n, n), cv.ch().r.min(6.0), t.ink_muted); }
            md::Line::Quote if r.x > 0.0 => cv.fill(R::new((x0 - 16.0 * o.zoom * k).round() as i32, s.y as i32, cv.px(3.0), r.h as i32), t.line_strong),
            _ => {}
        }
        if let Some((f, w, h)) = &r.pic {
            let y = (s.y + r.h) as i32 - h - cv.px(4.0);
            match pic::get(f, *w) { Some(p) => pic::draw(cv, &p, area.x, y), None => cv.fill(R::new(area.x, y, *w, *h), t.surface_sunken) }
            // Selected with its line, it has a frame.
            if d.sels.iter().any(|q| if q.empty() { o.focus && q.h >= s.start && q.h <= end } else { q.range().start <= s.start && q.range().end >= end }) { cv.ring(R::new(area.x, y, *w, *h).inset(-2), 2.0, t.focus, 2.0); }
        }
        if !note {
            // Guides for each step of indent.
            let lead = r.map.iter().zip(0u32..).take_while(|(m, _)| matches!(d.buf.byte(s.start + **m as usize), b' ' | b'\t')).count();
            if lead > 0 { let w = Self::code_w(cv, o); let deep = r.text.at(lead as u32).0; let mut x = w * d.tab as f32; while x < deep - 1.0 { cv.fill(R::new((x0 + x).round() as i32, s.y as i32, 1, r.h as i32), t.rule); x += w * d.tab as f32; } }
        }
        for (a, st) in &r.deco { match st {
            md::Style::Mark => for b in r.text.boxes(a.clone()) { let q = rect(&b); let h = (q.h as f32 * 0.78) as i32; cv.round(R::new(q.x - cv.px(2.0), q.y + (q.h - h) / 2, q.w + cv.px(4.0), h), 2.0, t.mark); },
            // Each colour has its own line under it too, for eyes that see colours differently.
            md::Style::Hue(c) => for b in r.text.boxes(a.clone()) {
                let q = rect(&b);
                let (h, n) = ((q.h as f32 * 0.78) as i32, cv.px(1.5).max(1));
                let (back, line) = crate::theme::marker(t, *c);
                let f = R::new(q.x - cv.px(2.0), q.y + (q.h - h) / 2, q.w + cv.px(4.0), h);
                cv.round(f, 2.0, back);
                let (dash, gap) = match c { 2 => (n * 2, n * 2), 3 => (n * 6, n * 3), _ => (f.w, 0) };
                let mut x = f.x;
                while x < f.right() { let w = dash.min(f.right() - x).max(1); cv.fill(R::new(x, f.bottom() - n, w, n), line); if *c == 4 { cv.fill(R::new(x, f.bottom() - n * 3, w, n), line); } x += (dash + gap).max(1); }
            },
            md::Style::Code => for b in r.text.boxes(a.clone()) { let q = rect(&b); let h = (q.h as f32 * 0.78) as i32; cv.boxed(R::new(q.x - cv.px(4.0), q.y + (q.h - h) / 2, q.w + cv.px(8.0), h), 2.0, t.surface, t.line, 1.0); },
            _ => {}
        } }
        // Words that keep a colour. Each colour has its own line too, for eyes that see colours differently.
        if !d.paints.is_empty() {
            let line = d.buf.slice(s.start..end);
            for (w, c) in &d.paints {
                let h = HUES[(*c as usize).clamp(1, HUES.len()) - 1].1;
                for m in painted(&line, w).take(500) { for b in r.text.boxes(r.pos(m.start)..r.pos(m.end)) {
                    let q = rect(&b);
                    let n = cv.px(2.0).max(1);
                    let y = if note { q.y + (q.h as f32 * 0.82) as i32 } else { q.bottom() - n };
                    cv.tint(R::new(q.x, q.y + 1, q.w, y - q.y - 1), h, 66);
                    let (dash, gap) = match c { 3 => (n, n), 4 => (n * 4, n * 2), _ => (q.w, 0) };
                    let mut x = q.x;
                    while x < q.right() { cv.fill(R::new(x, y, dash.min(q.right() - x).max(1), if *c == 5 { n * 2 } else { n }), h); x += (dash + gap).max(1); }
                    if *c == 2 { cv.fill(R::new(q.x, y - n * 2, q.w, n), h); }
                } }
            }
        }
        let part = |a: usize, b: usize| r.pos(a.max(s.start) - s.start)..r.pos(b.min(end) - s.start);
        if find.is_some() || twin.is_some() {
            let line = d.buf.slice(s.start..end);
            if let Some(w) = twin { for (i, _) in line.match_indices(w) { for b in r.text.boxes(part(s.start + i, s.start + i + w.len())) { let q = rect(&b); cv.round(R::new(q.x, q.y + 1, q.w, q.h - 2), 2.0, t.line_current); cv.ring(R::new(q.x, q.y + 1, q.w, q.h - 2), 2.0, t.line_strong, 1.0); } } }
            if let Some(f) = find { for m in f.ranges(&line).into_iter().take(500) { let (a, b) = (s.start + m.start, s.start + m.end); let now = d.main().range() == (a..b); for b in r.text.boxes(part(a, b)) { let q = rect(&b); let q = R::new(q.x, q.y + 1, q.w, q.h - 2); cv.round(q, 2.0, t.matched); if now { cv.ring(q.inset(-1), 3.0, t.accent_ink, 2.0); } } } }
        }
        for q in &d.sels {
            let m = q.range();
            if m.is_empty() || m.start > end || m.end < s.start || m.end == s.start && s.start != m.start { continue; }
            if find.is_some() && d.sels.len() == 1 && find.is_some_and(|f| f.ranges(&d.buf.slice(s.start..end)).iter().any(|x| s.start + x.start == m.start && s.start + x.end == m.end)) { continue; }
            let v = r.text.boxes(part(m.start, m.end));
            for b in &v { let mut q = rect(b); if note { q.y = q.y.max(s.y as i32); } cv.tint(q, t.selection, if note { 235 } else { 255 }); }
            // A line ending that is selected shows as a little more.
            if m.end > end && s.at.1 + 1 == parts(d, s.at.0) { let (x, y, h) = r.text.at(r.map.len() as u32); cv.fill(rect(&(x, y, 6.0 * k, h)), t.selection); }
        }
        if let Some((a, b)) = pair { for p in [a, b] { if p >= s.start && p < end { for b in r.text.boxes(part(p, p + 1)) { let q = rect(&b); cv.ring(R::new(q.x - 1, q.y + 2, q.w + 2, q.h - 4), 2.0, t.accent_ink, 1.0); } } } }
        let base = match r.kind { md::Line::Head(_) => cv.ch().glow, _ => None };
        if let (Some(g), true) = (base, note) { let c = blend(g, t.page, 70); for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] { cv.draw(&r.text, x0 + dx * k, y0 + dy * k, |_| c); } }
        // Quiet words are as strong as the others where they are selected, and links where they are highlighted.
        let lit: Vec<Range<u32>> = d.sels.iter().map(|q| q.range()).filter(|m| !m.is_empty() && m.start < end && m.end > s.start).map(|m| part(m.start, m.end)).collect();
        cv.draw(&r.text, x0, y0, |p| { let c = r.class_at(p); if matches!(c, FAINT | MUTED) && lit.iter().any(|l| l.contains(&p)) || c == LINK && r.deco.iter().any(|x| matches!(x.1, md::Style::Mark | md::Style::Hue(_)) && x.0.contains(&p)) { t.ink } else { ink(t, c) } });
        for (p, c) in &r.swatch {
            let Some(q) = r.text.boxes(*p..*p + 1).first().map(rect) else { continue };
            let n = (o.size * o.zoom * k * 0.8).round() as i32;
            let solid = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
            cv.boxed(R::new(q.x + cv.px(1.0), q.y + (q.h - n) / 2, n, n), 2.0, blend(solid, t.page, c[3] as u32), t.ink_muted, 1.0);
        }
        if let Some(f) = &r.place { for b in r.text.boxes(r.pos(f.0.start)..r.pos(f.0.end)) { let q = rect(&b); cv.fill(R::new(q.x, q.y + (q.h as f32 * 0.86) as i32, q.w, cv.px(1.0).max(1)), t.second); } }
        for (a, st) in &r.deco { if matches!(st, md::Style::Strike | md::Style::Under | md::Style::Link | md::Style::Url) { for b in r.text.boxes(a.clone()) { let q = rect(&b); let y = if *st == md::Style::Strike { q.y + q.h / 2 + cv.px(1.0) } else { q.y + (q.h as f32 * 0.79) as i32 }; cv.fill(R::new(q.x, y, q.w, cv.px(1.0).max(1)), match st { md::Style::Strike => t.ink_muted, md::Style::Under => t.ink, _ => t.second }); } } }
        if note && o.spell && !d.locked && !matches!(r.kind, md::Line::Code | md::Line::Fence(_) | md::Line::Rule) && parts(d, s.at.0) == 1 {
            let line = d.buf.slice(s.start..end);
            for w in spell::of(&line) {
                // Not while it is still being written.
                if o.focus && d.sels.iter().any(|q| q.h >= s.start + w.start && q.h <= s.start + w.end) || spell::right(&line[w.clone()]) { continue; }
                for b in r.text.boxes(r.pos(w.start)..r.pos(w.end)) { let q = rect(&b); let n = cv.px(1.0).max(1); let y = q.y + (q.h as f32 * 0.80) as i32; for (i, x) in (q.x..q.right()).step_by(2 * n as usize).enumerate() { cv.fill(R::new(x, y + [0, 1, 2, 1][i % 4] * n, 2 * n, n), t.danger); } }
            }
        }
        if r.comp.end > r.comp.start {
            let now = r.comp.start + self.comp_part.start..(r.comp.start + self.comp_part.end).min(r.comp.end);
            for (p, thick) in [(r.comp.clone(), if now.is_empty() { 2.0 } else { 1.0 }), (now, 3.0)] { if p.start < p.end { for b in r.text.boxes(p) { let q = rect(&b); let n = cv.px(thick).max(1); cv.fill(R::new(q.x, q.bottom() - cv.px(1.0) - n, q.w, n), t.accent); } } }
        }
        if o.marks && !note {
            for (i, m) in r.map.iter().enumerate() {
                let c = d.buf.byte(s.start + *m as usize);
                if !matches!(c, b' ' | b'\t') { continue; }
                let Some(q) = r.text.boxes(i as u32..i as u32 + 1).first().map(rect) else { continue };
                if q.x > area.right() { break; }
                if c == b' ' { let n = cv.px(2.0).max(1); cv.fill(q.mid(n, n), t.ink_faint); } else { cv.fill(R::new(q.x + 2, q.y + q.h / 2, (q.w - 5).max(2), 1), t.ink_faint); let n = cv.px(3.0); for i in 0..n { cv.fill(R::new(q.right() - 4 - i, q.y + q.h / 2 - i, 1, 2 * i + 1), t.ink_faint); } }
            }
            if s.at.0 + 1 < d.buf.lines() { let (x, y, h) = r.text.at(r.map.len() as u32); let f = Font { fam: Fam::Code, px: 10.0 * o.zoom, bold: false, italic: false }; let q = rect(&(x + 4.0 * k, y, 60.0 * k, h)); let e = d.buf.line_end(s.at.0); cv.text(f, q, t.ink_faint, if d.buf.byte(e) == b'\r' { "CR LF" } else { "LF" }); }
        }
        if let Some(f) = d.fold_at(s.at.0) { let x = x0 + r.text.w + 8.0 * k; let w = count!("{n} lines", f.1 - f.0); let n = cv.width(crate::gfx::CAPTION, &w) + cv.px(14.0); let h = cv.px(18.0); let b = R::new(x as i32, (s.y + r.pad + (r.h - r.pad - h as f32) / 2.0) as i32, n, h); cv.boxed(b, 4.0, t.surface_raised, t.line_strong, 1.0); cv.text_c(crate::gfx::CAPTION, b, t.ink_muted, &w); }
    }
    fn draw_gutter(&self, cv: &mut Canvas, d: &Doc, seen: &[Seen], o: &Opts, cur: usize, hover: (i32, i32)) {
        let t = cv.th();
        let g = self.gutter;
        cv.fill(g, t.page);
        let font = Font { fam: Fam::Code, px: o.size * o.zoom, bold: false, italic: false };
        let unit = self.line_h(cv, false, o) as i32;
        let hot = g.has(hover.0, hover.1);
        for s in seen.iter().filter(|s| s.at.1 == 0) {
            let l = s.at.0;
            let r = R::new(g.x, s.y as i32, g.w, unit);
            if l == cur && o.focus { cv.fill(R::new(g.x, r.y, g.w, s.row.h as i32), t.line_current); }
            let edge = cv.px(3.0).max(2);
            match d.mark_of(l) { Some(Mark::Added) => cv.fill(R::new(g.right() - edge, r.y, edge, s.row.h as i32), t.ok), Some(Mark::Changed) => { let n = cv.px(3.0).max(2); let mut y = r.y + 1; while y < r.y + s.row.h as i32 - 1 { cv.fill(R::new(g.right() - edge, y, edge, n), t.warn); y += n * 2; } } _ => {} }
            // Lines that are gone since the last commit.
            let n = cv.px(2.0).max(2);
            if d.gone_at(l) { cv.fill(R::new(g.right() - edge * 3, r.y - n / 2, edge * 3, n), t.danger); }
            if l + 1 == d.buf.lines() && d.gone_at(l + 1) { cv.fill(R::new(g.right() - edge * 3, r.y + s.row.h as i32 - n, edge * 3, n), t.danger); }
            if o.numbers && !d.hex { cv.text_r(font, R::new(r.x, r.y, r.w - cv.px(19.0), r.h), if l == cur && o.focus { t.ink } else { t.ink_faint }, &(l + 1).to_string()); }
            if let Some((q, b)) = self.side.as_ref().and_then(|x| x.line(l).map(|q| (q.is_some(), x.back))) { let c = if q { t.warn } else if b { t.ok } else { t.danger }; cv.tint(R::new(g.x, r.y, g.w, s.row.h as i32), c, 30); cv.text(Font { bold: true, ..font }, R::new(g.x + cv.px(4.0), r.y, cv.px(14.0), r.h), c, if q { "~" } else if b { "+" } else { "−" }); }
            else if d.marks.contains(&l) { let n = cv.px(12.0); cv.icon(path::BOOKMARK, g.x + cv.px(3.0), r.y + (r.h - n) / 2, n, t.second); }
            let folded = d.fold_at(l).is_some();
            if (folded || hot && d.can_fold(l)) && o.numbers { let n = cv.px(12.0); cv.icon(if folded { path::RIGHT } else { path::DOWN }, g.right() - cv.px(17.0), r.y + (r.h - n) / 2, n, if folded { t.accent_ink } else { t.ink_muted }); }
        }
    }
    fn draw_map(&mut self, cv: &mut Canvas, d: &mut Doc, rows: usize) {
        let t = cv.th();
        let m = self.map;
        cv.fill(R::new(m.x, m.y, 1, m.h), t.line);
        let (step, n) = (cv.px(3.0).max(2), d.buf.lines());
        let fit = (m.h / step) as usize;
        // A long file's map slides along as the page does.
        self.map_top = if n <= fit { 0 } else { ((n - fit) as f64 * d.top as f64 / n.max(1) as f64) as usize };
        let y = m.y + (d.top.saturating_sub(self.map_top)) as i32 * step;
        let b = R::new(m.x + 1, y, m.w - 1, rows as i32 * step + cv.px(4.0));
        cv.fill(b, t.line_current);
        for y in [b.y, b.bottom() - 1] { cv.fill(R::new(b.x, y, b.w, 1), t.line_strong); }
        if self.map_rows.len() > 4000 { self.map_rows.clear(); }
        let old = cv.clip(m);
        let (w, h) = (m.w - cv.px(8.0), (step as f32 * 0.55).round() as i32);
        for i in 0..fit.min(n - self.map_top.min(n)) {
            let l = self.map_top + i;
            let a = d.buf.line_start(l);
            let s = d.buf.slice(a..d.buf.floor((a + 120).min(d.buf.line_end(l).max(a))).max(a));
            if s.trim().is_empty() { continue; }
            let st = d.state(l);
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            (&s, st, d.lang).hash(&mut hash);
            let runs = self.map_rows.entry(hash.finish()).or_insert_with(|| { let mut v = vec![]; lang::paint(d.lang, &s, st, &mut v); Rc::new(v) }).clone();
            let (mut x, mut k) = (0, 0);
            for (e, c) in runs.iter() {
                let p = &s[k..(*e as usize).min(s.len())];
                k = (*e as usize).min(s.len());
                let wide = p.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum::<i32>();
                let lead = p.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<i32>();
                let on = wide - lead - (p.len() - p.trim_end().len()) as i32;
                if on > 0 { let px = |v: i32| (v as f32 * cv.scale) as i32; cv.tint(R::new(m.x + cv.px(8.0) + px(x + lead), m.y + i as i32 * step + 1, px(on).max(1).min(w - px(x + lead)), h), if *c == 0 { t.ink_faint } else { ink(t, *c) }, 190); }
                x += wide;
            }
        }
        cv.unclip(old);
    }
    /// The line that a click on the map or bar goes to, as a top line.
    pub fn map_line(&self, cv: &Canvas, y: i32) -> usize { self.map_top + ((y - self.map.y) / cv.px(3.0).max(2)).max(0) as usize }
    pub fn bar_line(&self, d: &Doc, y: i32, grab: i32) -> usize { let room = (self.bar.h - self.thumb.h).max(1); (((y - grab - self.bar.y).clamp(0, room)) as f64 / room as f64 * (d.buf.lines() - 1) as f64).round() as usize }
    pub fn widest(&self) -> f32 { (self.wide - self.area.w as f32 * 0.7).max(0.0) }
}

/// How many letters wide a text is. Those of Japanese and the like take two.
fn letters(s: &str) -> usize { if s.is_ascii() { s.len() } else { s.chars().map(|c| if matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0x1f300..=0x1faff | 0x20000..=0x3ffff) { 2 } else { 1 }).sum() } }
/// Puts the letters of a line together with the bytes they stand for.
/// How words look before any style.
struct Wear { font: Font, base: u8, done: bool, first: bool, tint: bool }
struct Build<'a> { s: &'a str, u: Vec<u16>, map: Vec<u32>, class: Vec<(u32, u8)>, deco: Vec<(Range<u32>, md::Style)>, comp: Option<(usize, String)>, at: Range<u32>, /** Tabs stand between cells, so they are as wide as a letter. */ sheet: bool }
impl<'a> Build<'a> {
    fn new(s: &'a str, comp: Option<(usize, String)>) -> Build<'a> { Build { s, u: Vec::with_capacity(s.len()), map: Vec::with_capacity(s.len()), class: vec![], deco: vec![], comp, at: 0..0, sheet: false } }
    fn color(&mut self, c: u8) { let e = self.u.len() as u32; match self.class.last_mut() { Some(l) if l.1 == c => l.0 = e, _ => self.class.push((e, c)) } }
    /// What an input method is still composing goes in at the caret.
    fn compose(&mut self, at: usize) { if self.comp.as_ref().is_some_and(|c| c.0 <= at) { let (p, t) = self.comp.take().unwrap(); let a = self.u.len() as u32; for c in t.encode_utf16() { self.u.push(c); self.map.push(p as u32); } self.at = a..self.u.len() as u32; self.color(0); } }
    fn put(&mut self, r: Range<usize>, class: u8) {
        for (i, c) in self.s[r.clone()].char_indices() {
            let at = r.start + i;
            self.compose(at);
            // What cannot be seen gets a small mark.
            let (c, odd) = if enc::hidden(c) { ('◦', true) } else if c == '\r' { ('␍', true) } else if enc::broken(c) { (char::from_u32(0x2400 + if c as u32 == 127 { 33 } else { c as u32 }).unwrap_or('␦'), true) } else if c == '\t' && self.sheet { (' ', false) } else { (c, false) };
            let mut b = [0; 2];
            for u in c.encode_utf16(&mut b) { self.u.push(*u); self.map.push(at as u32); }
            self.color(if odd { ODD } else { class });
        }
    }
    /// The words of a line with their styles, from `n` on. `bare` says which of them show their marks.
    #[allow(clippy::too_many_arguments)]
    fn dressed(&mut self, s: &str, sp: &[md::Span], n: usize, cols: &[Range<usize>], bare: &[usize], w: Wear, looks: &mut Vec<Look>) {
        let Wear { font, base, done, first, .. } = w;
        let mut cuts: Vec<usize> = sp.iter().flat_map(|p| [p.a, p.b, p.c, p.d]).chain([n, s.len()]).chain(cols.iter().flat_map(|c| [c.start - 1, c.start, c.end, (c.end + 1).min(s.len())])).collect();
        cuts.sort(); cuts.dedup();
        for c in cuts.windows(2) {
            let (a, e) = (c[0], c[1]);
            let on: Vec<&md::Span> = sp.iter().filter(|p| a >= p.a && e <= p.d).collect();
            let mark = on.iter().any(|p| e <= p.b && p.a < p.b || a >= p.c && p.c < p.d);
            if mark { if on.iter().any(|p| (e <= p.b && p.a < p.b || a >= p.c && p.c < p.d) && bare.contains(&p.a)) { self.put(a..e, FAINT); } continue; }
            let bar = !cols.is_empty() && &s[a..e] == "|";
            let has = |st: md::Style| on.iter().any(|p| p.style == st);
            let u = self.u.len() as u32;
            self.put(a..e, if has(md::Style::Link) || has(md::Style::Url) || has(md::Style::Tag) { LINK } else if bar { FAINT } else {
                // What is done stays quiet, and on a highlight only plain words can be read well.
                let (bold, slant) = (has(md::Style::Bold) || has(md::Style::Both), has(md::Style::Italic) || has(md::Style::Both));
                if !w.tint || done || has(md::Style::Mark) { base } else if has(md::Style::Strike) { FAINT } else if has(md::Style::Code) { lang::STR } else if bold && slant { BOTH } else if bold { BOLD } else if slant { ITALIC } else { base }
            });
            let r = u..self.u.len() as u32;
            let code = has(md::Style::Code);
            let f = Font { fam: if code { Fam::Code } else { font.fam }, px: if code { font.px * 14.0 / 16.0 } else { font.px }, bold: font.bold || first && !bar || has(md::Style::Bold) || has(md::Style::Both), italic: font.italic || has(md::Style::Italic) || has(md::Style::Both) };
            if f != font { looks.push(Look { at: r.clone(), font: f }); }
            for p in on { self.deco.push((r.clone(), match (p.style, md::hue(s, p)) { (md::Style::Mark, k) if k > 0 => md::Style::Hue(k), (st, _) => st })); }
        }
        if done { self.deco.push((0..self.u.len() as u32, md::Style::Strike)); }
    }
    fn end(&mut self) { self.compose(usize::MAX); self.color(0); }
    fn word(&mut self, s: &str, class: u8) { for u in s.encode_utf16() { self.u.push(u); self.map.push(0); } self.color(class); }
    fn done(self, text: Text, kind: md::Line, pad: f32, x: f32) -> Row { Row { h: text.h, text, map: self.map, class: self.class, deco: self.deco, kind, pad, x, len: self.s.len(), comp: self.at, pic: None, rule: 0.0, swatch: vec![], place: None } }
}
