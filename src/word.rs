//! Finishing words. Only ever adds the letters that are missing: nothing that was typed is replaced, and Enter stays Enter.
//! Only a snippet takes the place of its word. It is in the list first, and needs Tab.
use crate::words::tr;
use crate::{app::*, doc::{Doc, Sel, Then, Why}, lang::{self, Kind, LANGS}, snip};
use std::{collections::HashMap, time::Instant};

pub struct Words {
    id: u64, rev: u64, caret: usize, /** Where the word starts. */ start: usize, /** What was typed when the words were looked for. */ from: String, all: Vec<String>,
    pub list: Vec<String>, pub sel: usize, /** The arrows chose one, so Enter takes it. */ pub moved: bool, /** Titles of notes. */ link: bool, /** The first one of the list is this. */ snip: Option<snip::Snip>,
}
/// How far from the caret words are looked for, each way.
const FAR: usize = 512 << 10;
fn ident(c: char) -> bool { c.is_alphanumeric() || c == '_' }

impl App {
    /// The list is there, and still belongs to what is on the page.
    pub fn words_on(&self) -> bool {
        let d = self.doc();
        self.words.as_ref().is_some_and(|w| !w.list.is_empty() && w.id == d.id && w.rev == d.rev && w.caret == d.main().h && d.sels.len() == 1 && d.main().empty()) && self.focus == Focus::Page && matches!(self.over, Over::None) && !self.every.on
    }
    /// Looks for words that start like the one at the caret. `asked`: with the keys, so anywhere will do.
    pub fn suggest(&mut self, asked: bool) {
        let old = self.words.take();
        if self.recording || self.playing || self.quick || !self.set.words && !self.set.sums && !asked { return; }
        let i = self.cur;
        let d = &mut self.tabs[i].d;
        let h = d.main().h;
        if d.locked || d.sels.len() > 1 || !d.main().empty() { return; }
        let l = d.buf.line_of(h);
        let a = d.buf.line_start(l).max(d.buf.floor(h.saturating_sub(400)));
        let line = d.buf.slice(a..h);
        let kind = LANGS[d.lang].kind;
        let (id, rev) = (d.id, d.rev);
        // In words that are not code, the answer to a sum.
        if line.trim_end().ends_with('=') && (self.set.sums && matches!(kind, Kind::Note | Kind::Text) || asked) {
            if let Some(s) = crate::sums::offered(&line) { self.words = Some(Words { id, rev, caret: h, start: h, from: String::new(), all: vec![], list: vec![s], sel: 0, moved: false, link: false, snip: None }); return; }
        }
        if !self.set.words && !asked { return; }
        if kind == Kind::Note {
            // In a note, [[ starts a link to another one.
            if let Some(k) = line.rfind("[[").filter(|k| !line[*k..].contains("]]")) {
                let (from, me) = (line[k + 2..].to_string(), d.name.to_lowercase());
                let (low, n) = (from.to_lowercase(), from.chars().count());
                let mut list: Vec<String> = vec![];
                for t in self.notes.iter().map(|n| &n.title).chain(self.tabs.iter().filter(|t| t.d.is_note()).map(|t| &t.d.name)) {
                    if list.len() < 50 && t.to_lowercase().starts_with(&low) && t.chars().count() > n && t.to_lowercase() != me && !list.contains(t) && !t.contains(['[', ']', '|', '#']) { list.push(t.clone()); }
                }
                self.words = Some(Words { id, rev, caret: h, start: a + k + 2, from, all: vec![], list, sel: 0, moved: false, link: true, snip: None });
                return;
            }
        }
        let from = &line[line.char_indices().rev().take_while(|c| ident(c.1)).last().map_or(line.len(), |c| c.0)..];
        let start = h - from.len();
        // In the middle of a word there is nothing to finish.
        if from.is_empty() || d.buf.slice(h..d.buf.floor((h + 4).min(d.buf.len())).max(h)).starts_with(ident) { return; }
        // Comments and strings are for people. There the list stays away unless it is asked for.
        if !asked && !matches!(kind, Kind::Note | Kind::Text) && a == d.buf.line_start(l) { let st = d.state(l); let mut runs = vec![]; lang::paint(d.lang, &line, st, &mut runs); if runs.last().is_some_and(|r| matches!(r.1, lang::COM | lang::STR)) { return; } }
        let snip = snip::offered(d.lang, from);
        let none = from.chars().count() < if asked { 1 } else { 3 } || from.starts_with(|c: char| c.is_ascii_digit()) || matches!(kind, Kind::Text | Kind::Note) && !asked;
        if none && snip.is_none() { return; }
        let (first, all) = match old { _ if none => (from.to_string(), vec![]), Some(w) if w.id == id && w.start == start && !w.link && !w.all.is_empty() && from.starts_with(&w.from) => (w.from, w.all), _ => (from.to_string(), near(d, start, from)) };
        let list: Vec<String> = snip.iter().map(|s| format!("{from}   {}", s.about())).chain(all.iter().filter(|w| w.len() > from.len() && w.starts_with(from)).take(50).cloned()).collect();
        if asked && list.is_empty() { self.said = Some((fill!("No other word starts with “{from}”", from = from), Instant::now())); }
        self.words = Some(Words { id, rev, caret: h, start, from: first, all, list, sel: 0, moved: false, link: false, snip });
    }
    /// Writes the answer behind the sum that is selected, or that this line ends with.
    pub fn work_out(&mut self) {
        let (rev, id, d) = (self.doc().rev, self.doc().id, self.d());
        if d.locked { return self.say(tr("This file cannot be changed here")); }
        let (m, l) = (d.main(), d.buf.line_of(d.main().h));
        let r = if m.empty() { d.buf.line_start(l)..d.buf.line_end(l) } else { m.range() };
        if r.len() > 1000 { return self.say(tr("Select a sum first, such as 12*4")); }
        let t = d.buf.slice(r.clone());
        let t = t.trim_end();
        let Some(a) = crate::sums::offered(&if t.ends_with('=') { t.to_string() } else { format!("{t}=") }) else { return self.say(tr("Select a sum first, such as 12*4")) };
        let (at, s) = (r.start + t.len(), if t.ends_with('=') { a } else if t.contains(' ') { format!(" = {}", a.trim()) } else { format!("={a}") });
        d.apply(vec![(at..at, s.clone())], Then::At(vec![Sel::at(at + s.len())]), Why::Other);
        self.touched(rev, id);
    }
    pub fn take_word(&mut self, k: usize) {
        if !self.words_on() { return; }
        let Some(w) = self.words.take() else { return };
        let Some(t) = w.list.get(k) else { return };
        let (rev, id) = (self.doc().rev, self.doc().id);
        let d = self.d();
        if let Some(s) = w.snip.filter(|_| k == 0) { d.put_snippet(w.start..w.caret, &s.body); return self.touched(rev, id); }
        let n = d.buf.slice(w.start..w.caret).chars().count();
        let mut rest: String = t.chars().skip(n).collect();
        if w.link && !d.buf.slice(w.caret..d.buf.floor((w.caret + 2).min(d.buf.len())).max(w.caret)).starts_with("]]") { rest += "]]"; }
        d.insert(&rest, Why::Other);
        self.touched(rev, id);
    }
    /// The keys that the list takes while it is there. True if it did.
    pub fn word_key(&mut self, k: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        if ctrl || shift || alt || !self.words_on() { return false; }
        let Some(w) = &mut self.words else { return false };
        let (n, s) = (w.list.len(), w.sel);
        match k {
            9 => self.take_word(s),
            13 if w.moved => self.take_word(s),
            0x28 | 0x26 => { w.sel = if k == 0x28 { (s + 1) % n } else { (s + n - 1) % n }; w.moved = true; }
            27 => self.words = None,
            _ => return false,
        }
        true
    }
}
/// Every other word that starts this way, the nearest first, then the language's own.
fn near(d: &Doc, start: usize, from: &str) -> Vec<String> {
    let (a, b) = (d.buf.floor(start.saturating_sub(FAR)), d.buf.floor((start + FAR).min(d.buf.len())));
    let t = d.buf.slice(a..b);
    let mut m: HashMap<&str, usize> = HashMap::new();
    for i in memchr::memmem::find_iter(t.as_bytes(), from.as_bytes()) {
        if a + i == start || t[..i].ends_with(ident) { continue; }
        let r = &t[i..];
        let w = &r[..r.find(|c: char| !ident(c)).unwrap_or(r.len())];
        if w.len() > from.len() && w.len() < 100 { let far = (a + i).abs_diff(start); let e = m.entry(w).or_insert(far); *e = far.min(*e); }
    }
    for w in lang::known(d.lang) { if w.len() > from.len() && w.starts_with(from) { m.entry(w).or_insert(FAR); } }
    let mut v: Vec<(&str, usize)> = m.into_iter().collect();
    v.sort_by(|x, y| x.1.cmp(&y.1).then(x.0.cmp(y.0)));
    v.into_iter().take(2000).map(|w| w.0.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn typed(text: &str, id: &str, s: &str) -> App {
        let mut a = crate::shots::app(0, 1.0);
        let mut d = Doc::new(text);
        (d.lang, d.auto, d.sels) = (lang::by_id(id), false, vec![Sel::at(text.len())]);
        a.add(d);
        for c in s.chars() { a.typed(c); }
        a
    }
    #[test]
    fn only_adds_letters() {
        let mut a = typed("let counter = 1;\r\nlet country = 2;\r\n", "rust", "cou");
        assert_eq!(a.words.as_ref().unwrap().list, ["country", "counter"]);
        // Enter is a new line until the arrows have chosen something.
        a.key(13, false, false, false);
        assert!(a.doc().buf.all().ends_with("cou\r\n") && !a.words_on());
        for c in "coun".chars() { a.typed(c); }
        a.key(0x28, false, false, false);
        a.key(13, false, false, false);
        assert!(a.doc().buf.all().ends_with("cou\r\ncounter"));
        a.run("undo");
        assert!(a.doc().buf.all().ends_with("\r\ncoun"));
        for c in "try".chars() { a.typed(c); }
        assert!(!a.words_on());
        // Nothing in comments, and nothing in plain text.
        assert!(!typed("counter\r\n", "rust", "// cou").words_on() && !typed("counter\r\n", "text", "cou").words_on());
        assert!(typed("", "rust", "ret").words.unwrap().list.contains(&"return".to_string()));
    }
    #[test]
    fn answers_to_sums() {
        let mut a = typed("", "note", "12*4=");
        assert_eq!(a.words.as_ref().unwrap().list, ["48"]);
        // Enter is Enter. Only Tab takes it.
        a.key(13, false, false, false);
        assert!(a.doc().buf.all().starts_with("12*4=\r\n") && !a.words_on());
        let mut a = typed("", "text", "Tea 3 * 2.5 =");
        a.key(9, false, false, false);
        assert_eq!(a.doc().buf.all(), "Tea 3 * 2.5 = 7.5");
        assert!(!typed("", "rust", "let x = 12*4=").words_on() && !typed("", "note", "2026-12-07=").words_on());
        let mut a = typed("let x = 12*4", "rust", "");
        a.d().sels = vec![Sel::new(8, 12)];
        a.run("sum");
        assert_eq!(a.doc().buf.all(), "let x = 12*4=48");
    }
    #[test]
    fn links_to_notes() {
        let mut a = typed("", "note", "see [[lap");
        assert_eq!(a.words.as_ref().unwrap().list, ["Laptop"]);
        a.key(9, false, false, false);
        assert_eq!(a.doc().buf.all(), "see [[laptop]]");
    }
}
