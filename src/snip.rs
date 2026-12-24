//! Snippets: a short word and Tab give a block to fill in. They only come when the list at the caret shows them, and one undo brings the word back.
use crate::words::tr;
use crate::{app::*, doc::{Doc, Sel, Then, Why}, enc, lang::{Kind, LANGS}, os};
use std::{ops::Range, path::PathBuf, sync::{LazyLock, RwLock}};

#[derive(Clone, PartialEq, Debug)]
pub struct Snip { pub word: String, /** Languages. None: everywhere. */ langs: Vec<String>, pub body: String, pub own: bool }
static ALL: LazyLock<RwLock<Vec<Snip>>> = LazyLock::new(|| RwLock::new(read(BUILT, false)));

const BUILT: &str = include_str!("snippets.txt");
/// What a new file of one's own starts with.
const HELP: &str = "Your snippets. Type the short word and press Tab, and the block takes its place.\r\n\r\nA line with >> starts a snippet: the word, then the languages it works in. Without a language it works everywhere, also in notes.\r\n$1, $2 and so on are places to fill in, and Tab goes from one to the next. ${1:like this} starts with a text. $0 is where you end up. \\$ is a plain dollar sign.\r\nSave this file and it counts at once. Lines above the first >> are only for you.\r\n\r\n>> addr\r\nAya Example\r\n12 River Street\r\n\r\n>> log | js, ts\r\nconsole.log(\"${1:here}\", $2);$0\r\n";

pub fn file() -> PathBuf { os::home().join("snippets.txt") }
fn read(t: &str, own: bool) -> Vec<Snip> {
    let mut v: Vec<Snip> = vec![];
    for l in t.lines() {
        if let Some(h) = l.strip_prefix(">>") {
            let (w, g) = h.split_once('|').unwrap_or((h, ""));
            v.push(Snip { word: w.trim().into(), langs: g.split(',').map(|g| g.trim().to_lowercase()).filter(|g| !g.is_empty()).collect(), body: String::new(), own });
        } else if let Some(s) = v.last_mut() { s.body += l; s.body.push('\n'); }
    }
    for s in &mut v { s.body.truncate(s.body.trim_end_matches('\n').len()); }
    v.retain(|s| !s.word.is_empty() && !s.body.is_empty());
    v
}
/// Reads the person's own again. Theirs come before Zakki's.
pub fn load() -> usize {
    let mut v = std::fs::read(file()).map(|b| read(&enc::read(&b, None).buf.all(), true)).unwrap_or_default();
    let n = v.len();
    v.extend(read(BUILT, false));
    *ALL.write().unwrap() = v;
    n
}
impl Snip {
    fn fits(&self, lang: usize) -> bool { let l = &LANGS[lang]; self.langs.is_empty() || self.langs.iter().any(|g| g == l.id || *g == l.name.to_lowercase()) }
    /// The block on one line, for lists.
    pub fn about(&self) -> String { let s = expand(&self.body, "", "\n", "").0; let s = s.split_whitespace().collect::<Vec<_>>().join(" "); if s.chars().count() > 60 { s.chars().take(60).collect::<String>() + "…" } else { s } }
}
pub fn of(lang: usize, word: &str) -> Option<Snip> { ALL.read().unwrap().iter().find(|s| s.word == word && s.fits(lang)).cloned() }
pub fn list(lang: usize) -> Vec<Snip> { ALL.read().unwrap().iter().filter(|s| s.fits(lang)).cloned().collect() }

/// The text of a block, and its places: number and range. Lines after the first are indented as the first one is, and a tab in the body is one step.
pub fn expand(body: &str, lead: &str, eol: &str, step: &str) -> (String, Vec<(u32, Range<usize>)>) {
    let (mut o, mut v) = (String::new(), vec![]);
    let mut it = body.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '\\' if body[i + 1..].starts_with('$') => { it.next(); o.push('$'); }
            '\n' => { o += eol; o += lead; }
            '\t' if !step.is_empty() => o += step,
            '$' => {
                let r = &body[i + 1..];
                let (braced, d) = match r.strip_prefix('{') { Some(d) => (true, d), None => (false, r) };
                let n = d.bytes().take_while(|c| c.is_ascii_digit()).count();
                let rest = &d[n..];
                let Some(num) = d[..n].parse::<u32>().ok().filter(|k| *k < 100) else { o.push('$'); continue };
                let text = match (braced, rest.as_bytes().first()) { (false, _) => Some(("", n)), (_, Some(b'}')) => Some(("", n + 2)), (_, Some(b':')) => rest.find('}').map(|e| (&rest[1..e], n + e + 2)), _ => None };
                let Some((t, len)) = text else { o.push('$'); continue };
                let t = t.replace("\\$", "$");
                v.push((num, o.len()..o.len() + t.len()));
                o += &t;
                while it.peek().is_some_and(|x| x.0 < i + 1 + len) { it.next(); }
            }
            c => o.push(c),
        }
    }
    // The last place is at the end, unless it says otherwise.
    if !v.iter().any(|s| s.0 == 0) { v.push((0, o.len()..o.len())); }
    (o, v)
}

impl Doc {
    /// Puts a block where `r` is, and goes to its first place.
    pub fn put_snippet(&mut self, r: Range<usize>, body: &str) {
        let l = self.buf.line_of(r.start);
        let line = self.buf.slice(self.buf.line_start(l)..r.start);
        let lead: String = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
        let step = if self.spaces { " ".repeat(self.tab) } else { "\t".into() };
        let (t, stops) = expand(body, &lead, self.eol.str(), &step);
        let stops: Vec<(u32, Range<usize>)> = stops.into_iter().map(|(n, x)| (n, x.start + r.start..x.end + r.start)).collect();
        self.stops.clear();
        let rev = self.rev;
        let first = turn(&stops, None, false);
        self.apply(vec![(r, t)], Then::At(picks(&stops, first.unwrap_or(0))), Why::Other);
        if self.rev != rev { self.stops = stops; self.stop = first.unwrap_or(0); if self.stop == 0 { self.stops.clear(); } }
    }
    /// On to the next place, or back. False if there is none, or the caret has left.
    pub fn next_stop(&mut self, back: bool) -> bool {
        if self.stops.is_empty() { return false; }
        let here = self.stops.iter().any(|s| s.0 == self.stop && s.1.start <= self.main().range().start && self.main().range().end <= s.1.end);
        let Some(n) = turn(&self.stops, Some(self.stop), back).filter(|_| here) else { if !here || !back { self.stops.clear(); } return here && back; };
        self.stop = n;
        self.sels = picks(&self.stops, n);
        self.tidy();
        if n == 0 { self.stops.clear(); }
        true
    }
    /// The places move along with a change. One that goes over an edge ends it.
    pub fn move_stops(&mut self, edits: &[(Range<usize>, String)]) {
        if self.stops.is_empty() { return; }
        let on = self.stop;
        let mut fine = edits.len() < 100;
        for (n, s) in &mut self.stops {
            let (mut a, mut b) = (s.start as isize, s.end as isize);
            for (r, t) in edits {
                let d = t.len() as isize - r.len() as isize;
                // Letters at the edge belong to the place that is being filled in.
                let mine = *n == on && r.start >= s.start && r.end <= s.end;
                if mine || r.start > s.start && r.end < s.end { b += d; }
                else if r.end <= s.start { a += d; b += d; }
                else if r.start < s.end { fine = false; }
            }
            *s = a.max(0) as usize..b.max(a).max(0) as usize;
        }
        if !fine { self.stops.clear(); }
    }
}
/// Which place comes after this one: 1, 2, 3, and 0 at the end.
fn turn(v: &[(u32, Range<usize>)], now: Option<u32>, back: bool) -> Option<u32> {
    let mut n: Vec<u32> = v.iter().map(|s| s.0).collect();
    n.sort_by_key(|n| if *n == 0 { u32::MAX } else { *n });
    n.dedup();
    let i = now.and_then(|x| n.iter().position(|y| *y == x));
    match i { None => n.first().copied(), Some(i) => if back { i.checked_sub(1).map(|i| n[i]) } else { n.get(i + 1).copied() } }
}
/// The same number twice is filled in twice at once. The first of them is the one that is followed.
fn picks(v: &[(u32, Range<usize>)], n: u32) -> Vec<Sel> { let mut o: Vec<Sel> = v.iter().filter(|s| s.0 == n).map(|s| Sel::new(s.1.start, s.1.end)).collect(); o.reverse(); o }

impl App {
    /// Opens the person's own snippets, and makes the file if there is none.
    pub fn edit_snippets(&mut self) {
        let p = file();
        if !p.exists() { let _ = std::fs::write(&p, HELP); load(); }
        self.open(&p);
    }
    pub fn put_snippet(&mut self, word: &str) {
        let d = self.doc();
        let (rev, id) = (d.rev, d.id);
        if d.ro { return self.say(tr(RO)); }
        if d.locked { return self.say(tr("This file cannot be changed here")); }
        let Some(s) = of(d.lang, word) else { return };
        let d = self.d();
        let r = d.main().range();
        d.sels = vec![d.main()];
        d.put_snippet(r, &s.body);
        self.touched(rev, id);
    }
}
/// In code, or the person's own anywhere.
pub fn offered(lang: usize, word: &str) -> Option<Snip> { of(lang, word).filter(|s| s.own || !matches!(LANGS[lang].kind, Kind::Note | Kind::Text | Kind::Log | Kind::Csv)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang;
    fn doc(t: &str, l: &str) -> Doc { let mut d = Doc::new(t); (d.lang, d.auto, d.eol, d.sels) = (lang::by_id(l), false, enc::Eol::Lf, vec![Sel::at(t.len())]); d }
    #[test]
    fn built_in_ones_are_right() {
        let v = read(BUILT, false);
        assert!(v.len() > 50);
        for s in &v { for l in &s.langs { assert_eq!(LANGS[lang::by_id(l)].id, l, "{}", s.word); } assert!(!s.langs.is_empty()); assert!(s.word.chars().all(|c| c.is_alphanumeric() || c == '_'), "{}", s.word); }
    }
    #[test]
    fn reads_blocks() {
        assert_eq!(expand("a $1 ${2:two} \\$3 $x $0!", "", "\n", ""), ("a  two $3 $x !".into(), vec![(1, 2..2), (2, 3..6), (0, 13..13)]));
        assert_eq!(expand("if $1\n\tx\nend", "  ", "\r\n", "    ").0, "if \r\n      x\r\n  end");
        for s in ["$", "${", "${1", "${1:", "\\", "日$", "${x}", "$999999999999"] { expand(s, "", "\n", ""); }
    }
    #[test]
    fn fills_in() {
        let mut d = doc("  fo", "rust");
        d.put_snippet(2..4, "for ${1:x} in $2 {\n\t$0\n}");
        assert_eq!(d.buf.all(), "  for x in  {\n      \n  }");
        d.insert("item", Why::Type);
        assert!(d.next_stop(false));
        d.insert("all", Why::Type);
        assert!(d.next_stop(true));
        assert_eq!(d.buf.slice(d.main().range()), "item");
        assert!(d.next_stop(false) && d.next_stop(false));
        d.insert("go", Why::Type);
        assert_eq!(d.buf.all(), "  for item in all {\n      go\n  }");
        assert!(!d.next_stop(false));
        // One undo for the block.
        while d.buf.all() != "  fo" { assert!(d.undo(true)); }
        // The same number twice is written twice.
        let mut d = doc("", "html");
        d.put_snippet(0..0, "<$1></$1>");
        for c in ["b", "r"] { d.insert(c, Why::Type); }
        assert_eq!(d.buf.all(), "<br></br>");
        // Gone elsewhere, Tab is a tab again.
        d.sels = vec![Sel::at(0)];
        assert!(!d.next_stop(false) && d.stops.is_empty());
    }
    #[test]
    fn tab_in_the_window() {
        let mut a = crate::shots::app(0, 1.0);
        a.add(doc("", "rust"));
        for c in "fn".chars() { a.typed(c); }
        assert!(a.words_on());
        a.key(9, false, false, false);
        assert!(a.doc().buf.all().starts_with("fn name("));
        a.run("undo");
        assert_eq!(a.doc().buf.all(), "fn");
        // Enter is still only Enter, and in a note nothing comes.
        for c in " fn".chars() { a.typed(c); }
        a.key(13, false, false, false);
        assert_eq!(a.doc().buf.all(), "fn fn\n");
        a.add(doc("", "note"));
        for c in "fn".chars() { a.typed(c); }
        assert!(!a.words_on());
    }
}
