//! Bold, italic and the like in notes, on and off. Only marks are ever put in or taken out, never a word.
use crate::words::tr;
use crate::{app::*, doc::{Sel, Then, Why}, md::{self, Span, Style}, notes, os};
use std::ops::Range;

type Edit = (Range<usize>, String);

fn marks(w: Style) -> (&'static str, &'static str) { match w { Style::Bold => ("**", "**"), Style::Italic => ("*", "*"), Style::Strike => ("~~", "~~"), Style::Under => ("<u>", "</u>"), Style::Code => ("`", "`"), Style::Hue(1) => ("==", "=={green}"), Style::Hue(2) => ("==", "=={blue}"), Style::Hue(3) => ("==", "=={pink}"), Style::Hue(4) => ("==", "=={purple}"), _ => ("==", "==") } }
fn star(w: Style) -> bool { matches!(w, Style::Bold | Style::Italic) }
fn is(p: &Span, w: Style) -> bool { p.style == w || p.style == Style::Mark && matches!(w, Style::Hue(_)) || p.style == Style::Both && star(w) }
/// Takes one style off. Of *** one stays.
fn strip(p: &Span, w: Style) -> [Edit; 2] { let rest = if p.style != Style::Both { "" } else if w == Style::Bold { "*" } else { "**" }; [(p.a..p.b, rest.into()), (p.c..p.d, rest.into())] }

/// For some words of a line: whether they have the style, and what changes that.
fn words(s: &str, from: usize, r: Range<usize>, w: Style, txt: bool) -> Option<(bool, Vec<Edit>)> {
    let t = s.get(r.start.max(from)..r.end.max(from))?;
    let a = r.start.max(from) + t.len() - t.trim_start().len();
    let mut r = a..a + t.trim().len();
    if r.is_empty() { return None; }
    let v = md::read(s, from, txt);
    let holds = |p: &&Span, r: &Range<usize>| p.a <= r.start && r.end <= p.d;
    if let Some(p) = v.iter().find(|p| is(p, w) && holds(p, &r)) { return Some((true, strip(p, w).into())); }
    // Stars next to other stars: both styles have to be about the same words.
    if let Some(p) = v.iter().find(|p| star(w) && star(p.style) && s[p.a..].starts_with('*') && holds(p, &r)) { r = p.b..p.c; }
    // What is only half in comes in whole.
    for p in &v { if p.a < r.start && p.d > r.start && p.d < r.end { r.start = p.a; } if p.a > r.start && p.a < r.end && p.d > r.end { r.end = p.d; } }
    let (open, close) = marks(w);
    let mut e: Vec<Edit> = vec![(r.start..r.start, open.into())];
    let mut inner: Vec<Edit> = v.iter().filter(|p| is(p, w) && r.start <= p.a && p.d <= r.end).flat_map(|p| strip(p, w)).collect();
    inner.sort_by_key(|e| e.0.start);
    for (q, t) in inner.into_iter().chain([(r.end..r.end, close.to_string())]) { match e.last_mut() { Some(l) if l.0.end == q.start => { l.0.end = q.end; l.1 += &t; } _ => e.push((q, t)) } }
    Some((false, e))
}
/// For a caret: what changes, a place in the old text, and how far behind it the caret goes.
fn caret(s: &str, from: usize, p: usize, word: Range<usize>, w: Style, txt: bool) -> (Vec<Edit>, usize, usize) {
    let v = md::read(s, from, txt);
    // At the end of bold words the same keys end them: the caret goes past the marks.
    if let Some(x) = v.iter().find(|x| is(x, w) && x.c == p) { return (vec![], x.d, 0); }
    // Also behind a space, which then belongs outside.
    let t = s[..p].trim_end_matches(' ');
    if t.len() > from && t.len() < p {
        let one = format!("{t}{}", &s[p..]);
        if let Some(x) = md::read(&one, from, txt).iter().find(|x| is(x, w) && x.c == t.len()) { let n = x.d - x.c; return (vec![(t.len()..p + n, format!("{}{}", &s[p..p + n], &s[t.len()..p]))], p + n, 0); }
    }
    let other = v.iter().find(|x| star(w) && star(x.style) && x.c == p).map(|x| x.b..x.c);
    let within = s[from.min(p)..p].ends_with(char::is_alphanumeric) && s[p..].starts_with(char::is_alphanumeric);
    if let Some((_, e)) = other.or(within.then_some(word)).and_then(|r| words(s, from, r, w, txt)) { return (e, p, 0); }
    let (open, close) = marks(w);
    let n = open.len();
    if star(w) {
        let run = s[from.min(p)..p].bytes().rev().take_while(|c| *c == b'*').count().min(s[p..].bytes().take_while(|c| *c == b'*').count());
        if if n == 2 { run >= 2 } else { run % 2 == 1 } { return (vec![(p - n..p + n, String::new())], p + n, 0); }
    } else if s[from.min(p)..p].ends_with(open) && s[p..].starts_with(close) { return (vec![(p - n..p + close.len(), String::new())], p + close.len(), 0); }
    (vec![(p..p, format!("{open}{close}"))], p, n)
}
/// Where a place is after the changes. What is put in right there counts only if `past`.
pub fn moved(e: &[Edit], p: usize, past: bool) -> usize {
    let mut o = p;
    for (r, t) in e { if r.end < p || r.end == p && (!r.is_empty() || past) { o = o + t.len() - r.len(); } else if r.start < p { return o - (p - r.start) + t.len(); } else { break; } }
    o
}

impl App {
    /// A line of a note, and where its words start. Nothing for code.
    fn wordy(&mut self, l: usize) -> Option<(usize, String, usize, md::Line)> {
        let d = self.d();
        if d.is_txt() { let s = d.buf.line(l); let (k, n) = crate::bar::start(&s, true); return Some((d.buf.line_start(l), s, n, k)); }
        let (st, at, s) = (d.state(l), d.buf.line_start(l), d.buf.line(l));
        let (k, n) = md::kind(&s, st);
        // Marks without words yet can look like a rule.
        match k { md::Line::Code | md::Line::Fence(_) | md::Line::Picture => None, md::Line::Rule => Some((at, s.to_string(), 0, k)), _ => Some((at, s.to_string(), n, k)) }
    }
    pub fn dress(&mut self, w: Style) {
        if !self.doc().dresses() { return self.say(tr("Bold, italic and the like are for notes and text files")); }
        let txt = !self.doc().is_note();
        if txt && w == Style::Code { return self.say(tr("This is for notes")); }
        self.style_txt(true);
        let sels = self.doc().sels.clone();
        let (mut parts, mut to) = (vec![], vec![None; sels.len()]);
        for (i, x) in sels.iter().enumerate() {
            let r = x.range();
            let (a, b) = { let d = self.doc(); (d.buf.line_of(r.start), d.buf.line_of(r.end)) };
            if b - a > 20_000 { return self.say(tr("That is too much at once")); }
            for l in a..=b {
                let Some((at, s, from, k)) = self.wordy(l) else { continue };
                if x.empty() {
                    let g = self.doc().word(x.h);
                    let (e, p, more) = caret(&s, from.min(x.h - at), x.h - at, g.start.max(at) - at..g.end.clamp(at, at + s.len()) - at, w, txt);
                    to[i] = Some((at + p, more));
                    parts.push((None, at, e));
                    continue;
                }
                if k == md::Line::Rule || !txt && md::divider(&s) { continue; }
                let r = r.start.max(at) - at..r.end.min(at + s.len()) - at;
                for c in if k == md::Line::Table { notes::cells(&s) } else { vec![from..s.len()] } { let q = r.start.max(c.start)..r.end.min(c.end); if q.start < q.end { if let Some((on, e)) = words(&s, c.start, q, w, txt) { parts.push((Some(on), at, e)); } } }
            }
        }
        // Only when all of it has the style, it goes.
        let off = parts.iter().all(|p| p.0 != Some(false));
        let mut e: Vec<Edit> = parts.into_iter().filter(|p| p.0.is_none_or(|on| on == off)).flat_map(|(_, at, e)| e.into_iter().map(move |(r, t)| (r.start + at..r.end + at, t))).collect();
        e.sort_by_key(|e| (e.0.start, e.0.end));
        e.dedup();
        // Two carets in one word want the same thing twice.
        if e.windows(2).any(|w| w[0].0.end > w[1].0.start) { return self.say(tr("These places are too close together")); }
        let new = sels.iter().zip(to).map(|(x, to)| match to {
            Some((p, more)) => Sel::at(moved(&e, p, false) + more),
            None if x.empty() => Sel::at(moved(&e, x.h, false)),
            None => { let r = x.range(); let (a, b) = (moved(&e, r.start, true), moved(&e, r.end, false)); if x.a > x.h { Sel::new(b, a) } else { Sel::new(a, b) } }
        }).collect();
        let d = self.d();
        if e.is_empty() { d.sels = new; } else { d.apply(e, Then::At(new), Why::Other); }
        self.reveal(false);
    }
    /// Highlights in a colour. Words that have another one change to it; with the same one, it goes.
    pub fn highlight(&mut self, k: u8) {
        if self.set.hue != k { self.set.hue = k; self.save_set(); }
        let txt = !self.doc().is_note();
        let mut e: Vec<Edit> = vec![];
        for x in self.doc().sels.clone() {
            let r = x.range();
            let l = self.doc().buf.line_of(r.start);
            let Some((at, s, from, _)) = self.wordy(l).filter(|_| self.doc().dresses()) else { continue };
            for p in md::read(&s, from.min(s.len()), txt) { if p.style == Style::Mark && at + p.a <= r.start && r.end <= at + p.d && md::hue(&s, &p) != k { e.push((at + p.c + 2..at + p.d, md::MARKS[k as usize % 5].into())); } }
        }
        e.sort_by_key(|e| e.0.start);
        e.dedup();
        if e.is_empty() { return self.dress(Style::Hue(k)); }
        let d = self.d();
        let to = d.sels.iter().map(|x| Sel::new(moved(&e, x.a, false), moved(&e, x.h, false))).collect();
        d.apply(e, Then::At(to), Why::Other);
        self.reveal(false);
    }
    /// The colours to choose from.
    pub fn mark_menu(&mut self) {
        let k = self.keys_of("highlight");
        let rows = [tr("Yellow"), tr("Green"), tr("Blue"), tr("Pink"), tr("Purple")].iter().enumerate().map(|(i, n)| Item { title: n.to_string(), key: if i as u8 == self.set.hue { k.clone() } else { String::new() }, act: Act::Mark(i as u8), on: false, dead: false, line: false }).collect();
        let (x, y) = self.hits.iter().find(|h| h.1 == Act::Do("mark-menu")).map_or((self.cv.w / 2, self.cv.px(60.0)), |h| (h.0.x, h.0.bottom() + 2));
        self.over = Over::Menu { x, y, rows, sel: None, name: "marks" };
    }
    /// The selected words become a link. An address that was copied goes in at once.
    pub fn link_words(&mut self) {
        if !self.doc().is_note() { return self.say(tr("Links like this are for notes")); }
        let m = self.doc().main();
        let l = self.doc().buf.line_of(m.range().start);
        let Some((at, s, from, _)) = self.wordy(l) else { return };
        if m.range().end > at + s.len() { return self.say(tr("Select words in one line")); }
        let mut r = m.range().start - at..m.range().end - at;
        if r.is_empty() { let g = self.doc().word(m.h); let g = g.start.max(at) - at..g.end.clamp(at, at + s.len()) - at; if s[g.clone()].contains(char::is_alphanumeric) { r = g; } }
        r.start = r.start.max(from.min(r.end));
        // Already a link: its address is selected.
        if let Some(p) = md::spans(&s, from).iter().find(|p| p.style == Style::Url && p.d > p.c && p.a <= r.start && r.end <= p.d) { self.d().sels = vec![Sel::new(at + p.c + 2, at + p.d - 1)]; return; }
        let t = &s[r.clone()];
        let w = t.trim();
        r.start += t.len() - t.trim_start().len();
        r.end = r.start + w.len();
        let web = |t: &str| (t.starts_with("https://") || t.starts_with("http://")) && t.len() < 2000 && !t.contains(|c: char| c.is_whitespace() || matches!(c, '(' | ')'));
        let (new, to) = if web(w) { (format!("[]({w})"), 1) } else {
            let u = os::clip_get(self.window as _).map(|u| u.trim().to_string()).filter(|u| web(u)).unwrap_or_default();
            let new = format!("[{w}]({u})");
            let n = if w.is_empty() { 1 } else if u.is_empty() { new.len() - 1 } else { new.len() };
            (new, n)
        };
        let p = at + r.start + to;
        self.d().apply(vec![(at + r.start..at + r.end, new)], Then::At(vec![Sel::at(p)]), Why::Other);
        self.reveal(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Style::*;
    // [ and ] stand around what is selected, or | where the caret is.
    fn go(s: &str, w: Style) -> String {
        let t = s.replace(['[', ']', '|'], "");
        let put = |t: &str, p: usize, c: &str| format!("{}{c}{}", &t[..p], &t[p..]);
        let from = md::kind(&t, 0).1;
        let change = |e: &[Edit]| { let mut t = t.clone(); for (r, n) in e.iter().rev() { t.replace_range(r.clone(), n); } t };
        if let Some(p) = s.find('|') {
            let c = |c: char| !c.is_alphanumeric();
            let word = t[..p].rfind(c).map_or(0, |i| i + 1)..t[p..].find(c).map_or(t.len(), |i| p + i);
            let (e, at, more) = caret(&t, if md::kind(&t, 0).0 == md::Line::Rule { 0 } else { from }, p, word, w, false);
            return put(&change(&e), moved(&e, at, false) + more, "|");
        }
        let (a, b) = (s.find('[').unwrap(), s.find(']').unwrap() - 1);
        let Some((_, e)) = words(&t, from, a..b, w, false) else { return s.into() };
        put(&put(&change(&e), moved(&e, b, false), "]"), moved(&e, a, true), "[")
    }
    #[test]
    fn marks_go_on_and_off() {
        for (s, w, new) in [
            ("a [word] b", Bold, "a **[word]** b"), ("a **[word]** b", Bold, "a [word] b"), ("a [**word**] b", Bold, "a [word] b"),
            // Bold and italic do not undo each other.
            ("**[word]**", Italic, "***[word]***"), ("***[word]***", Italic, "**[word]**"), ("***[word]***", Bold, "*[word]*"), ("*[word]*", Bold, "***[word]***"), ("*a [b] c*", Bold, "***a [b] c***"),
            ("~~[a]~~", Under, "~~<u>[a]</u>~~"), ("<u>[a b]</u>", Under, "[a b]"), ("[a]", Code, "`[a]`"), ("[日本]語", Mark, "==[日本]==語"), ("[a] b", Hue(1), "==[a]=={green} b"), ("==[a]=={blue} b", Hue(1), "[a] b"), ("a |", Hue(3), "a ==|=={pink}"), ("a ==|=={pink}", Hue(3), "a |"), ("==a|=={green} b", Hue(1), "==a=={green}| b"),
            // Spaces stay outside, and the marks of a list too.
            ("a[ word ]b", Bold, "a[ **word** ]b"), ("[   ]", Bold, "[   ]"),
            ("[a **b** c]", Bold, "**[a b c]**"),
            // The caret: it starts, ends, or takes back what is empty.
            ("a |", Bold, "a **|**"), ("a **|**", Bold, "a |"), ("a **b|**", Bold, "a **b**|"), ("a **b |** c", Bold, "a **b** | c"), ("**|**", Italic, "***|***"), ("***|***", Bold, "*|*"), ("**|**", Bold, "|"), ("|", Under, "<u>|</u>"), ("<u>|</u>", Under, "|"), ("<u>a|</u>", Under, "<u>a</u>|"),
            ("word|", Bold, "word**|**"), ("wo|rd", Bold, "**wo|rd**"), ("**wo|rd**", Bold, "wo|rd"), ("**word|**", Italic, "***word|***"), ("- |", Bold, "- **|**"),
        ] {
            assert_eq!(go(s, w), new, "{s} {w:?}");
        }
        // A list's marks stay in front.
        assert_eq!(words("- one two", 2, 0..9, Bold, false), Some((false, vec![(2..2, "**".into()), (9..9, "**".into())])));
        // Whatever is there, taking the marks out gives the same words, and nothing breaks.
        let mut n = 7u32;
        let mut rnd = |m: usize| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as usize % m };
        let bare = |s: &str| s.replace(['<', '/', 'u', '>', '*', '~', '=', '`', ' '], "");
        for _ in 0..20000 {
            let s: String = (0..rnd(12)).map(|_| ["**", "*", "a", "語", " ", "~~", "`", "==", "<u>", "</u>", "b c", "[[x]]"][rnd(12)]).collect();
            let at: Vec<usize> = s.char_indices().map(|c| c.0).chain([s.len()]).collect();
            let (a, b) = (at[rnd(at.len())], at[rnd(at.len())]);
            let (w, txt) = ([Bold, Italic, Strike, Under, Code, Mark][rnd(6)], rnd(2) == 0);
            let e = if a == b { let (e, p, more) = caret(&s, 0, a, a..a, w, txt); let _ = moved(&e, p, false) + more; e } else { words(&s, 0, a.min(b)..a.max(b), w, txt).map_or(vec![], |e| e.1) };
            assert!(e.windows(2).all(|w| w[0].0.end <= w[1].0.start), "{s} {a} {b} {w:?} {e:?}");
            let mut t = s.clone();
            for (r, n) in e.iter().rev() { t.replace_range(r.clone(), n); }
            assert_eq!(bare(&t), bare(&s), "{s} {a} {b} {w:?}");
            for p in [a, b] { for k in [false, true] { assert!(t.is_char_boundary(moved(&e, p, k)), "{s} {p} {w:?}"); } }
        }
    }
}
