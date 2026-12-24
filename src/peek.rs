//! What a link leads to, shown while the mouse rests on it: the first lines of a note, or where an address really goes.
//! A note can come from anyone, so this only ever shows plain words:
//! - A link is looked up by its title among the person's own notes. What it says is never used as the name of a file.
//! - Nothing is fetched, opened, run or written. Pictures and links inside are not followed.
//! - A locked note shows nothing, also while it is open.
//! - Only so much is read, and signs that cannot be seen or that turn words around are left out.
use crate::words::tr;
use crate::{app::*, enc, gfx::*, md, store, view::On};
use std::io::Read;

const MOST: u64 = 32 << 10;
const LINES: usize = 8;

pub struct Peek { pub on: On, /** The words of the link. */ pub words: String, /** It is on the screen, from this place. */ pub up: Option<(i32, i32)>, pub got: Option<Vec<String>> }

/// Words from a stranger, safe to show on one line.
pub fn clean(s: &str, most: usize) -> String {
    let odd = |c: char| enc::hidden(c) || c.is_control() || matches!(c, '\u{61c}' | '\u{180e}' | '\u{200c}' | '\u{2028}' | '\u{2029}' | '\u{e0000}'..='\u{e0fff}');
    let mut o: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !odd(*c)).take(most + 1).collect();
    if o.chars().count() > most { o.pop(); o.push('…'); }
    o.trim().into()
}
/// The first lines of a note, as plain words.
pub fn glance(text: &str) -> Vec<String> {
    let (mut v, mut st) = (vec![], 0);
    for s in text.lines().take(200) {
        // Reading marks in a very long line takes long, and nobody sees its end here.
        let mut n = s.len().min(400);
        while !s.is_char_boundary(n) { n -= 1; }
        let s = &s[..n];
        let (k, _) = md::kind(s, st);
        st = md::next(s, st);
        let w = clean(&if k == md::Line::Code { s.to_string() } else { md::plain(s) }, 160);
        if w.is_empty() { continue; }
        v.push(match k { md::Line::Task(true) => format!("✓ {w}"), md::Line::Task(_) => format!("□ {w}"), md::Line::Item => format!("• {w}"), _ => w });
        if v.len() == LINES { break; }
    }
    if v.is_empty() { v.push(tr("This note is empty").into()); }
    v
}
/// The computer that an address goes to, found the way browsers do it: what stands before an @ is only a name.
pub fn host(url: &str) -> Option<String> {
    let l = url.trim().to_lowercase();
    let r = l.strip_prefix("https:").or_else(|| l.strip_prefix("http:")).map(|r| r.trim_start_matches(['/', '\\'])).or_else(|| l.starts_with("www.").then_some(l.as_str()))?;
    let r = r.split(['/', '\\', '?', '#']).next()?;
    let r = r.rsplit('@').next()?;
    let r = if r.starts_with('[') { r.split_inclusive(']').next()? } else { r.split(':').next()? };
    let r = clean(r, 200);
    (!r.is_empty()).then_some(r)
}
/// What to say about an address, and whether to look closely.
pub fn address(words: &str, url: &str) -> (Vec<String>, bool) {
    let l = url.trim().to_lowercase();
    if let Some(m) = l.strip_prefix("mailto:") { return (vec![fill!("Writes a mail to {clean}", clean = clean(m.split('?').next().unwrap_or(""), 80))], false); }
    let Some(h) = host(url) else { return (vec![tr("Zakki does not open addresses like this").into(), clean(url, 100)], false) };
    let mut v = vec![fill!("Opens {h}", h = h), clean(url, 100)];
    let bare = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_string();
    // The words of the link name another place than it goes to.
    let w = words.trim();
    let said = if w.contains(char::is_whitespace) { None } else { host(w).or_else(|| { let h = host(&format!("http://{w}"))?; let end = h.rsplit('.').next()?; (h.contains('.') && end.len() >= 2 && end.chars().all(char::is_alphabetic)).then_some(h) }) };
    let mut odd = false;
    if let Some(s) = said.filter(|s| bare(s) != bare(&h)) { v.push(fill!("Careful: it says {s}, but goes somewhere else", s = s)); odd = true; }
    if !h.is_ascii() || h.split('.').any(|p| p.starts_with("xn--")) { v.push(tr("Look closely: the name has letters beyond a to z").into()); odd = true; }
    (v, odd)
}

impl App {
    /// The link under the mouse. True if it is another one than before.
    pub fn peek_at(&mut self, x: i32, y: i32) -> bool {
        let mut now = None;
        if self.set.peek && !self.every.on && matches!(self.over, Over::None) && self.drag == Drag::None && self.at(x, y) == Some(Act::Page) {
            let (p, on) = self.view.hit(self.doc(), x, y);
            if matches!(on, On::Link(_) | On::Url(_)) {
                let d = self.doc();
                let l = d.buf.line_of(p);
                let (s, at) = (d.buf.line(l), p - d.buf.line_start(l));
                let words = md::read(&s, 0, !d.is_note()).iter().rev().find(|q| matches!(q.style, md::Style::Url | md::Style::Link) && q.a <= at && at <= q.d).map_or(String::new(), |q| s[q.b..q.c].to_string());
                now = Some((on, words));
            }
        }
        if self.peek.as_ref().map(|p| (&p.on, &p.words)) == now.as_ref().map(|n| (&n.0, &n.1)) { return false; }
        self.peek = now.map(|(on, words)| Peek { on, words, up: None, got: None });
        true
    }
    /// The mouse has rested there for a moment.
    pub fn peek_up(&mut self) {
        let at = self.hover;
        let Some(p) = self.peek.as_mut().filter(|p| p.up.is_none()) else { return };
        p.up = Some(at);
        let On::Link(t) = p.on.clone() else { return };
        let got = self.look_in(&t);
        if let Some(p) = &mut self.peek { p.got = got; }
    }
    /// Nothing yet means that it is being read.
    fn look_in(&mut self, t: &str) -> Option<Vec<String>> {
        let name = t.split(['|', '#']).next().unwrap_or(t).trim();
        let l = name.to_lowercase();
        let locked = || Some(vec![tr("This note is locked").to_string()]);
        if let Some(x) = self.tabs.iter().find(|x| x.asleep.is_none() && x.d.is_note() && x.d.name.to_lowercase() == l) {
            if x.d.shut || x.d.key.is_some() { return locked(); }
            return Some(glance(&x.d.buf.slice(0..x.d.buf.floor((MOST as usize).min(x.d.buf.len())))));
        }
        let Some(p) = self.notes.iter().find(|n| n.title.to_lowercase() == l || n.path.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == l)).map(|n| n.path.clone()) else { return Some(vec![fill!("No note is called “{clean}” yet. A click starts it.", clean = clean(name, 60))]) };
        if store::secret(&p) { return locked(); }
        // A drive may be slow, so this never waits for it.
        let (s, w, t) = (self.send.clone(), wake(self.window), t.to_string());
        std::thread::spawn(move || {
            let mut b = vec![];
            let fine = std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) && enc::share(&p).and_then(|f| f.take(MOST).read_to_end(&mut b)).is_ok();
            let v = if fine { glance(&enc::read(&b, None).buf.all()) } else { vec![tr("This note cannot be read now").into()] };
            let _ = s.send(Msg::Peek(t, v));
            w();
        });
        None
    }
    pub fn peek_came(&mut self, t: String, v: Vec<String>) { if let Some(p) = self.peek.as_mut().filter(|p| p.on == On::Link(t)) { p.got = Some(v); } }
    pub fn draw_peek(&mut self) {
        let Some(p) = self.peek.as_ref().filter(|_| matches!(self.over, Over::None)) else { return };
        let Some((x, y)) = p.up else { return };
        let (v, odd, note) = match &p.on { On::Url(u) => { let (v, odd) = address(&p.words, u); (v, odd, false) } _ => match &p.got { Some(v) => (v.clone(), false, true), None => return } };
        let t = self.cv.th();
        let (w, pad, gap) = (self.cv.px(340.0).min(self.cv.w - self.cv.px(16.0)), self.cv.px(12.0), self.cv.px(3.0));
        let rows: Vec<(Font, i32, i32)> = (0..v.len()).map(|i| { let f = if i == 0 && (!note || v.len() > 1) { STRONG } else if note { BODY } else { CAPTION }; let h = self.cv.words_h(f, w - 2 * pad, 18.0, &v[i]); (f, h, h.min(self.cv.px(36.0))) }).collect();
        let h = rows.iter().map(|r| r.2 + gap).sum::<i32>() + 2 * pad - gap;
        let under = y + self.cv.px(20.0);
        let b = R::new(x.min(self.cv.w - w - self.cv.px(8.0)).max(self.cv.px(8.0)), if under + h < self.cv.h { under } else { (y - h - self.cv.px(14.0)).max(0) }, w, h);
        let (rad, e) = (self.cv.ch().rm, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, if odd { t.warn } else { t.line_strong }, e);
        let mut q = b.inset(pad);
        for (i, (f, _, h)) in rows.into_iter().enumerate() {
            let r = q.top(h);
            q.top(gap);
            let old = self.cv.clip(r);
            self.cv.words(f, r, if odd && i > 1 { t.warn } else if i == 0 || note { t.ink } else { t.ink_muted }, 18.0, &v[i]);
            self.cv.unclip(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_say_where_they_go() {
        for (u, h) in [("https://example.com/a", "example.com"), ("http://bank.com@evil.net/x", "evil.net"), ("https://bank.com:pw@evil.net:8080", "evil.net"), ("http://good.com\\@evil.net", "good.com"), ("HTTPS://Example.COM?x=@y.z", "example.com"), ("https:\\\\evil.net/a", "evil.net"), ("www.a.b/c", "www.a.b"), ("http://[::1]:80/", "[::1]"), ("https://a\u{202e}b.com", "ab.com")] { assert_eq!(host(u).as_deref(), Some(h), "{u}"); }
        for u in ["javascript:alert(1)", "file:///c:/a.exe", "\\\\server\\share", "ms-settings:x", "", "https://", "c:\\windows\\system32\\calc.exe", "data:text/html,x"] { assert_eq!(host(u), None, "{u}"); assert!(address("x", u).0[0].starts_with("Zakki does not"), "{u}"); }
        let odd = |w: &str, u: &str| address(w, u).1;
        assert!(odd("bank.com", "http://evil.net") && odd("https://bank.com/login", "https://bank.com.evil.net/login") && odd("x", "https://b\u{430}nk.com") && odd("x", "https://xn--bnk-5cd.com"));
        assert!(!odd("my bank", "https://bank.com") && !odd("bank.com", "https://www.bank.com/a") && !odd("version 1.2", "https://a.b") && !odd("1.2", "https://a.b") && !odd("https://a.b/c", "https://a.b/c"));
    }
    #[test]
    fn a_glance_is_only_words() {
        let t = "# The **plan**\n\n- [ ] call [Aya](file:///c:/x.exe)\n- [x] done\n- one\n![shot](//server/pic.png)\n[[Other]] <script>x</script>\n```\n# code\n```\na\u{202e}b\u{0}c\u{e0041}\n9\n10\n11\n";
        assert_eq!(glance(t), ["The plan", "□ call Aya", "✓ done", "• one", "shot", "Other <script>x</script>", "# code", "abc"]);
        assert_eq!(glance(" \n\n"), ["This note is empty"]);
        // Made to take long, or to break something.
        let t = std::time::Instant::now();
        for s in ["[", "*", "`", "![](", "[[", "==", "<u>", "日*", "\u{301}", "|", "#", ">", "~~**"] { for k in [1, 100, 30_000] { let v = glance(&s.repeat(k)); assert!(v.len() <= LINES && v.iter().all(|l| l.chars().count() < 170)); } }
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
        assert_eq!(clean(&"x".repeat(50), 10), "xxxxxxxxxx…".to_string());
    }
    #[test]
    fn links_never_name_files() {
        let mut a = App::new(1.0, store::Set::default());
        let mut d = crate::doc::Doc::new("secret words");
        (d.lang, d.name, d.key) = (crate::lang::NOTE, "Safe".into(), crate::lock::new("x").map(Into::into));
        a.add(d);
        a.d().name = "Safe".into();
        assert_eq!(a.look_in("Safe"), Some(vec!["This note is locked".to_string()]));
        for t in ["C:\\Windows\\win.ini", "..\\..\\a", "\\\\server\\share\\a", "//server/a", "file:///c:/a", "con", "a\0b", ""] { let v = a.look_in(t).expect("answered without reading anything"); assert!(v[0].starts_with("No note is called"), "{t}"); }
    }
}
