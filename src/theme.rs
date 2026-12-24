//! The eight themes, and one of the person's own: a few colours in <home>/my theme.ini. The rest is worked out from them.
//! Also which theme goes with how Windows looks.
use crate::words::{key, tr};
use crate::{app::*, gfx::{blend, Char, CHARS}, os, store, Theme, THEMES};
use std::{path::PathBuf, sync::RwLock};

/// Comes after the others. It is only there once the person made it.
pub const OWN: usize = 8;
static MINE: RwLock<Option<(&'static Theme, &'static Char)>> = RwLock::new(None);
fn mine() -> Option<(&'static Theme, &'static Char)> { *MINE.read().unwrap() }
pub fn file() -> PathBuf { os::home().join("my theme.ini") }
pub fn count() -> usize { THEMES.len() + mine().is_some() as usize }
pub fn of(i: usize) -> (&'static Theme, &'static Char) { THEMES.get(i).map(|t| (t, &CHARS[i])).or_else(mine).unwrap_or((&THEMES[0], &CHARS[0])) }
pub fn by_id(id: &str) -> Option<usize> { (0..count()).find(|i| of(*i).0.id == id) }
pub fn load() { if let Ok(t) = std::fs::read_to_string(file()) { wear(&t); } }
/// Takes the theme from its text. Returns how well its words can be read, from 1 to 21.
pub fn wear(text: &str) -> f32 {
    let (t, c) = read(text);
    let n = contrast(t.ink, t.page);
    let mut m = MINE.write().unwrap();
    // The last one is a few hundred bytes, and something may still be drawing with it.
    if m.is_none_or(|o| format!("{:?}", o.0) != format!("{t:?}") || !std::ptr::eq(o.1.head, c.head) || o.1.r != c.r) { *m = Some((Box::leak(Box::new(t)), Box::leak(Box::new(c)))); }
    n
}

/// How bright a colour looks, from 0 to 1.
fn light(c: u32) -> f32 { let f = |s: u32| { let v = (c >> s & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0) }
pub fn contrast(a: u32, b: u32) -> f32 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
/// How different two colours are, from 0 to 765.
pub fn far(a: u32, b: u32) -> u32 { [16, 8, 0].iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).sum() }
/// Behind highlighted words, in one of the colours: as strong as the words on it still allow. Also the strong one for the line under them.
pub fn marker(t: &Theme, k: u8) -> (u32, u32) {
    let h = [t.mark, 0x43a047, 0x3d8bdb, 0xe0569b, 0x9463d8][k as usize % 5];
    if k == 0 { return (t.mark, t.mark); }
    let least = if contrast(t.ink, t.page) > 17.0 { 8.0 } else { 6.0f32.min(contrast(t.ink, t.page) * 0.75) };
    ((4..=17).rev().map(|s| blend(h, t.page, s * 9)).find(|c| contrast(t.ink, *c) >= least).unwrap_or(t.page), clear(h, t.ink, t.page, 3.0))
}
/// Moves a colour towards the words' colour until it can be read on the page.
fn clear(c: u32, ink: u32, page: u32, least: f32) -> u32 { (0..=16).map(|k| blend(ink, c, k * 255 / 16)).find(|c| contrast(*c, page) >= least).unwrap_or(ink) }

/// Names in the file, and what they stand for.
type Part = (&'static str, &'static str, fn(&mut Theme) -> &mut u32);
const PARTS: &[Part] = &[
    ("page", "The page you write on", |t| &mut t.page), ("window", "Around the page", |t| &mut t.bg), ("text", "Words", |t| &mut t.ink), ("accent", "The caret, buttons, and bold words in notes", |t| &mut t.accent), ("link", "Links", |t| &mut t.second), ("selection", "Behind selected words", |t| &mut t.selection), ("highlight", "Behind ==highlighted== words", |t| &mut t.mark),
    ("keyword", "", |t| &mut t.syn_keyword), ("string", "Also code in notes", |t| &mut t.syn_string), ("number", "", |t| &mut t.syn_number), ("comment", "", |t| &mut t.syn_comment), ("function", "", |t| &mut t.syn_function), ("type", "", |t| &mut t.syn_type), ("property", "Also italic words in notes", |t| &mut t.syn_property), ("special", "Also bold italic words in notes", |t| &mut t.syn_preproc),
];
fn copy(t: &Theme) -> Theme { Theme { ..*t } }
fn color(s: &str) -> Option<u32> {
    let s = s.trim().strip_prefix('#')?;
    if !s.is_ascii() { return None; }
    let s = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect() } else { s.to_string() };
    if s.len() == 6 { u32::from_str_radix(&s, 16).ok() } else { None }
}
fn read(text: &str) -> (Theme, Char) {
    let get = |k: &str| text.lines().filter(|l| !l.trim_start().starts_with(';')).filter_map(|l| l.split_once('=')).filter(|l| l.0.trim().eq_ignore_ascii_case(k)).map(|l| l.1.trim()).last();
    let from = get("like").and_then(|n| THEMES.iter().position(|t| t.name.eq_ignore_ascii_case(n) || t.id.eq_ignore_ascii_case(n))).unwrap_or(0);
    let base = &THEMES[from];
    let mut t = copy(base);
    let mut own = vec![];
    for (name, _, at) in PARTS { if let Some(c) = get(name).and_then(color) { if *at(&mut t) != c { *at(&mut t) = c; own.push(*name); } } }
    let ch = Char { kanji: "己", line: key("Your own colours"), ..CHARS[from] };
    (t.id, t.name) = ("own", key("My theme"));
    let any = |v: &[&str]| v.iter().any(|n| own.contains(n));
    let (page, ink) = (t.page, t.ink);
    let mix = |share: u32| blend(ink, page, share);
    // What nobody chose goes along with what they did choose.
    if any(&["page", "window", "text"]) {
        let dark = light(page) < 0.2;
        if !own.contains(&"window") { t.bg = if dark { blend(0, page, 70) } else { mix(22) }; }
        t.surface = blend(t.bg, page, 128);
        t.surface_raised = if dark { mix(16) } else { blend(0xffffff, page, 140) };
        t.surface_sunken = if dark { blend(0, t.bg, 70) } else { blend(0, t.bg, 14) };
        // The window's words are the page's words, so the window may not be too different.
        for s in [&mut t.bg, &mut t.surface, &mut t.surface_raised, &mut t.surface_sunken] { let was = *s; *s = (0..=16).map(|k| blend(page, was, k * 255 / 16)).find(|c| contrast(ink, *c) >= contrast(ink, page).min(5.5)).unwrap_or(page); }
        (t.line, t.rule, t.line_current) = (mix(34), mix(28), mix(12));
        (t.line_strong, t.ink_muted, t.ink_faint) = (clear(mix(90), ink, page, 3.2), clear(mix(150), ink, page, 5.5), clear(mix(120), ink, page, 4.6));
        t.focus = ink;
    }
    if any(&["page", "text", "accent"]) {
        t.accent_ink = clear(t.accent, ink, page, 4.5);
        t.accent_soft = blend(t.accent, page, 48);
        t.on_accent = if contrast(0xffffff, t.accent) >= contrast(0x101010, t.accent) { 0xffffff } else { 0x101010 };
    }
    if any(&["page", "text", "highlight"]) { t.matched = blend(t.mark, page, 150); }
    if any(&["page", "text"]) {
        // Only those that were left alone: a colour that was chosen stays as it is.
        for (name, _, at) in PARTS { if !own.contains(name) && !matches!(*name, "page" | "window" | "text" | "accent" | "selection" | "highlight") { let c = at(&mut t); *c = clear(*c, ink, page, 4.5); } }
        // What lies behind words goes by how the page is.
        for (name, at) in [("selection", (|t| &mut t.selection) as fn(&mut Theme) -> &mut u32), ("highlight", |t| &mut t.mark), ("", |t| &mut t.matched)] { if !own.contains(&name) { let c = at(&mut t); *c = (0..=16).map(|k| blend(page, *c, k * 255 / 16)).find(|c| contrast(ink, *c) >= contrast(ink, page).min(4.5)).unwrap_or(page); } }
        for c in [&mut t.ok, &mut t.warn, &mut t.danger] { *c = clear(*c, ink, page, 4.5); }
    }
    (t, ch)
}
/// The file as it starts: the colours of a theme that is there.
pub fn start(i: usize) -> String {
    let (th, _) = of(i);
    let like = if i < THEMES.len() { th.name } else { THEMES[0].name };
    let mut t = copy(th);
    let mut s = format!("; Your own theme. Change a colour and watch.\r\n; Colours are written as #rrggbb. Zakki works out all the others from these.\r\n\r\n; Letters and corners are like this theme's: {}\r\nlike = {like}\r\n\r\n", THEMES.iter().map(|t| t.name).collect::<Vec<_>>().join(", "));
    for (k, (name, about, at)) in PARTS.iter().enumerate() {
        if k == 7 { s += "\r\n; In code\r\n"; }
        if !about.is_empty() { s += &format!("; {about}\r\n"); }
        s += &format!("{name} = #{:06x}\r\n", *at(&mut t));
    }
    s
}

impl App {
    /// Draws with another theme. The choice itself is kept elsewhere.
    pub fn put_on(&mut self, i: usize) { self.set.theme = i; self.cv.set_theme(i); self.forget(); self.after.push(After::Frame); }
    pub fn choose_theme(&mut self, i: usize) {
        self.put_on(i);
        // While Zakki goes along with Windows, the choice is for how Windows looks now.
        if self.set.follow { match os::looks() { "sumi" => self.set.night = i, "genko" => self.set.day = i, _ => {} } }
        self.save_set();
    }
    /// Windows may look different now.
    pub fn look_at_windows(&mut self) -> bool { let i = self.set.suits(); let new = self.set.follow && i != self.set.theme; if new { self.put_on(i); } new }
    pub fn my_theme(&mut self) {
        let p = file();
        if !p.exists() && std::fs::write(&p, start(self.set.theme)).is_err() { return self.say(tr("Windows does not let Zakki write the theme")); }
        load();
        self.over = Over::None;
        self.open(&p);
        self.choose_theme(OWN);
    }
    /// The person writes in the file of their theme: what they chose is there at once.
    pub fn theme_typed(&mut self) {
        let d = self.doc();
        if d.path.as_ref().is_none_or(|p| !crate::find::same(p, &file())) || d.buf.len() > 64 << 10 { return; }
        let n = wear(&d.buf.all());
        self.put_on(OWN);
        const HARD: &str = key("These words are hard to read on this page. Make one lighter or the other darker.");
        if n < 4.5 { self.say(tr(HARD)); } else if self.said.as_ref().is_some_and(|s| crate::words::is(&s.0, HARD)) { self.said = None; }
    }
}
impl store::Set {
    /// The theme for how Windows looks now, if Zakki goes along with it.
    pub fn suits(&self) -> usize { if !self.follow { return self.theme; } match os::looks() { "sumi" => self.night, "genko" => self.day, id => by_id(id).unwrap_or(self.theme) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_theme_of_ones_own() {
        assert_eq!(THEMES.len(), OWN);
        // Nothing changed: the same colours as the theme it started from.
        for (i, b) in THEMES.iter().enumerate() { let (t, c) = read(&start(i)); let same = Theme { id: b.id, name: b.name, ..copy(&t) }; assert_eq!(format!("{same:?}"), format!("{b:?}")); assert_eq!(c.r, CHARS[i].r); }
        // Every page gives words that can be read, whatever was left as it was.
        for (page, ink) in [("#fff8e0", "#302010"), ("#000", "#fff"), ("#203a5c", "#f0f4ff"), ("#ffd0e0", "#400020")] {
            for like in THEMES.iter().map(|t| t.name) {
                let (t, _) = read(&format!("like = {like}\npage = {page}\n; text = #123\ntext={ink}\n"));
                for (n, c) in [("muted", t.ink_muted), ("faint", t.ink_faint), ("accent", t.accent_ink), ("link", t.second), ("keyword", t.syn_keyword), ("comment", t.syn_comment), ("warn", t.warn)] { assert!(contrast(c, t.page) >= 4.4, "{like} {page} {n} {c:06x}"); }
                for c in [t.bg, t.surface, t.surface_raised, t.surface_sunken, t.selection, t.mark, t.matched, t.accent_soft] { assert!(contrast(t.ink, c) >= 4.4, "{like} {page} {c:06x}"); }
                assert!(contrast(t.on_accent, t.accent) >= 4.4);
            }
        }
        // Links, bold, italic, bold italic and code in notes: readable, and none looks like plain words or like each other.
        for t in THEMES.iter() {
            let v = [t.ink, t.second, t.accent_ink, crate::view::slant(t), t.syn_preproc, t.syn_string];
            for (i, a) in v.iter().enumerate() { assert!(contrast(*a, t.page) >= 4.4, "{} {a:06x}", t.name); for b in &v[..i] { assert!(far(*a, *b) >= 60, "{} {a:06x} {b:06x}", t.name); } }
        }
        assert_eq!(read("text = #é1\npage = #12\nlike = nothing").0.page, THEMES[0].page);
        assert_eq!((contrast(0, 0xffffff).round(), color("#f65")), (21.0, Some(0xff6655)));
    }
}
