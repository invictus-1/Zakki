//! Finding and replacing: in a text, and over many files on threads of their own.
use crate::{buf::Buf, enc};
use fancy_regex::{Regex, RegexBuilder};
use std::{ops::Range, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Arc}};

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Opt { pub case: bool, pub word: bool, pub regex: bool }
#[derive(Clone)]
pub struct Finder { re: Regex, opt: Opt, lines: bool }

/// More matches than this are not counted.
pub const MOST: usize = 200_000;

impl Finder {
    pub fn new(what: &str, opt: Opt) -> Result<Finder, String> {
        let p = if opt.regex { what.to_string() } else { fancy_regex::escape(what).replace('\n', "\\r?\\n") };
        // A whole word may start or end with a sign, as in "c++".
        let edge = |c: Option<char>| if c.is_some_and(|c| c.is_alphanumeric() || c == '_') { "\\b" } else { "" };
        let p = if opt.word { if opt.regex { format!("\\b(?:{p})\\b") } else { format!("{}{p}{}", edge(what.chars().next()), edge(what.chars().next_back())) } } else { p };
        let p = format!("(?m{}){p}", if opt.case { "" } else { "i" });
        let re = RegexBuilder::new(&p).backtrack_limit(200_000).build().map_err(|_| "This pattern is not finished".to_string())?;
        Ok(Finder { re, opt, lines: what.contains('\n') || opt.regex && (what.contains("\\n") || what.contains("\\s") || what.contains("\\r") || what.contains("(?s") || what.contains("[^") || what.contains("\\W") || what.contains("\\D")) })
    }
    pub fn ranges(&self, s: &str) -> Vec<Range<usize>> { self.re.find_iter(s).map_while(|m| m.ok()).filter(|m| m.end() > m.start()).map(|m| m.range()).take(MOST).collect() }
    /// Every match in a text. One that is too big to hold at once is read in parts, as long as `on` wants it.
    pub fn all(&self, b: &Buf, on: impl Fn() -> bool) -> Vec<Range<usize>> {
        if b.len() <= 64 << 20 { return self.ranges(&b.all()); }
        let (mut v, mut at, mut rest, mut from) = (vec![], 0, String::new(), 0);
        while from < b.len() && v.len() < MOST && on() {
            let to = b.floor((from + (4 << 20)).min(b.len()));
            b.each(from..to, |s| rest.push_str(s));
            from = to;
            // Whole lines only, so no match is cut in two.
            let Some(e) = (if from < b.len() { rest.rfind('\n').map(|e| e + 1) } else { Some(rest.len()) }) else { continue };
            v.extend(self.ranges(&rest[..e]).into_iter().map(|r| r.start + at..r.end + at));
            at += e;
            rest.drain(..e);
        }
        v.truncate(MOST);
        v
    }
    /// What one match becomes. In a pattern, $1 and so on are its groups and \n, \t mean what they say.
    pub fn new_text(&self, s: &str, m: &Range<usize>, with: &str) -> String {
        if !self.opt.regex { return with.into(); }
        let w = { let mut o = String::new(); let mut it = with.chars().peekable(); while let Some(c) = it.next() { if c == '\\' { match it.next() { Some('n') => o.push('\n'), Some('r') => o.push('\r'), Some('t') => o.push('\t'), Some(d @ '0'..='9') => { o.push_str("${"); o.push(d); o.push('}'); } Some('\\') => o.push('\\'), Some(x) => { o.push('\\'); o.push(x); } None => o.push('\\') } } else { o.push(c); } } o };
        match self.re.captures_from_pos(s, m.start) { Ok(Some(c)) if c.get(0).map(|g| g.range()) == Some(m.clone()) => { let mut o = String::new(); c.expand(&w, &mut o); o } _ => w }
    }
    pub fn replace_all(&self, s: &str, with: &str) -> Vec<(Range<usize>, String)> { self.ranges(s).into_iter().map(|m| { let t = self.new_text(s, &m, with); (m, t) }).collect() }
    pub fn spans_lines(&self) -> bool { self.lines }
}

// ---- many files ----

pub struct Hit { pub line: usize, pub col: usize, pub len: usize, pub text: String }
pub struct Found { pub path: PathBuf, pub hits: Vec<Hit>, pub total: usize }
pub enum News { File(Found), /** Files read, and whether there were too many matches. */ End(usize, bool) }

/// Folders that hold no text anyone wrote.
const SKIP: &[&str] = &[".git", "node_modules", "target", ".svn", ".hg", "$RECYCLE.BIN", "System Volume Information", "__pycache__", ".stversions", ".stfolder", ".vs", ".idea"];

pub fn files(root: &Path, mask: &str, stop: &AtomicBool, mut f: impl FnMut(PathBuf)) {
    let masks: Vec<String> = mask.split([';', ',', ' ']).map(|m| m.trim().to_lowercase()).filter(|m| !m.is_empty() && m != "*" && m != "*.*").collect();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        if stop.load(Relaxed) { return; }
        let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let Ok(t) = e.file_type() else { continue };
            let n = e.file_name().to_string_lossy().to_lowercase();
            if t.is_dir() { if !SKIP.iter().any(|s| s.eq_ignore_ascii_case(&n)) { todo.push(e.path()); } }
            else if t.is_file() && (masks.is_empty() || masks.iter().any(|m| fits(m, &n))) { f(e.path()); }
        }
    }
}
/// `*.rs`, `a?.txt`, or part of a name.
pub fn fits(m: &str, n: &str) -> bool {
    if !m.contains(['*', '?']) { return n.ends_with(m); }
    fn go(m: &[char], n: &[char]) -> bool { match m.split_first() { None => n.is_empty(), Some(('*', r)) => (0..=n.len()).any(|i| go(r, &n[i..])), Some(('?', r)) => !n.is_empty() && go(r, &n[1..]), Some((c, r)) => n.first() == Some(c) && go(r, &n[1..]) } }
    go(&m.chars().collect::<Vec<_>>(), &n.chars().collect::<Vec<_>>())
}
pub fn in_text(f: &Finder, s: &str) -> (Vec<Hit>, usize) {
    let v = f.ranges(s);
    let (mut line, mut start, mut out) = (0, 0, vec![]);
    for m in v.iter().take(1000) {
        while let Some(i) = s[start..].find('\n').filter(|i| start + i < m.start) { start += i + 1; line += 1; }
        let end = s[start..].find('\n').map_or(s.len(), |i| start + i);
        let a = crate::buf::floor(s, m.start.saturating_sub(80)).max(start);
        out.push(Hit { line, col: m.start - start, len: m.end - m.start, text: s[a..crate::buf::floor(s, (a + 240).min(end)).max(a)].trim().to_string() });
    }
    (out, v.len())
}
/// Searches a folder. `open` holds texts that are open here and may not be saved yet.
pub fn start(f: Finder, roots: Vec<PathBuf>, mask: String, open: Vec<(PathBuf, String)>, wake: impl Fn() + Send + Sync + 'static) -> (mpsc::Receiver<News>, Arc<AtomicBool>) {
    let (send, get) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    std::thread::spawn(move || {
        let mut v = vec![];
        for root in &roots { files(root, &mask, &s, |p| v.push(p)); }
        // A folder inside another one counts once.
        if roots.len() > 1 { let mut seen = std::collections::HashSet::new(); v.retain(|p: &PathBuf| seen.insert(p.to_string_lossy().to_lowercase())); }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let total = std::sync::atomic::AtomicUsize::new(0);
        let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
        std::thread::scope(|t| for _ in 0..n { t.spawn(|| loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= v.len() || s.load(Relaxed) || total.load(Relaxed) > 50_000 { return; }
            let p = &v[i];
            let text = match open.iter().find(|o| same(&o.0, p)) {
                Some(o) => o.1.clone(),
                None => { if std::fs::metadata(p).map_or(true, |m| m.len() > enc::BIG) { continue; } let Ok(b) = std::fs::read(p) else { continue }; if b[..b.len().min(8000)].contains(&0) && !b.starts_with(b"\xff\xfe") && !b.starts_with(b"\xfe\xff") { continue; } let o = enc::read(&b, None); if o.hex { continue; } o.buf.all() }
            };
            let (hits, k) = in_text(&f, &text);
            if k > 0 { total.fetch_add(k, Relaxed); let _ = send.send(News::File(Found { path: p.clone(), hits, total: k })); wake(); }
        }); });
        let _ = send.send(News::End(v.len(), total.load(Relaxed) > 50_000));
        wake();
    });
    (get, stop)
}
pub fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn f(w: &str, case: bool, word: bool, regex: bool) -> Finder { Finder::new(w, Opt { case, word, regex }).unwrap() }
    #[test]
    fn finds_and_replaces() {
        let s = "Cat cat catalog c++ (cat)";
        assert_eq!((f("cat", false, false, false).ranges(s).len(), f("cat", true, true, false).ranges(s).len(), f("c++", false, true, false).ranges(s).len()), (4, 2, 1));
        let r = f(r"(\w+)@(\w+)", false, false, true);
        assert_eq!(r.replace_all("a@b c@d", r"$2-\1").iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["b-a", "d-c"]);
        assert_eq!(f("a.b", false, false, false).replace_all("a.b axb", "$1")[0], (0..3, "$1".into()));
        assert_eq!(f(r"(?<=x)a\b", false, false, true).ranges("xa xab a").len(), 1);
        assert_eq!(f("a\nb", false, false, false).ranges("a\r\nb a\nb").len(), 2);
        assert!(Finder::new("(a", Opt { regex: true, ..Default::default() }).is_err());
        assert!(f("x*", false, false, true).ranges("aaa").is_empty(), "a match of nothing is no match");
        let (h, n) = in_text(&f("日", false, false, false), "a\n  本日 x\n日");
        assert_eq!((n, h[0].line, h[0].col, h[1].line, h[0].text.as_str()), (2, 1, 5, 2, "本日 x"));
    }
    #[test]
    fn file_masks() { assert!(fits("*.rs", "a.rs") && !fits("*.rs", "a.rsx") && fits("a?.t*", "ab.txt") && fits(".md", "x.md")); }
    #[test]
    fn searches_a_folder() {
        let d = std::env::temp_dir().join(format!("zakki find {}", std::process::id()));
        std::fs::create_dir_all(d.join("node_modules")).unwrap();
        std::fs::write(d.join("a.txt"), "one\ntwo needle\n").unwrap();
        std::fs::write(d.join("b.rs"), "needle needle").unwrap();
        std::fs::write(d.join("c.bin"), b"needle\0").unwrap();
        std::fs::write(d.join("node_modules/d.txt"), "needle").unwrap();
        let (get, _) = start(f("needle", true, false, false), vec![d.clone(), d.clone()], "".into(), vec![(d.join("a.txt"), "needle\nneedle\nneedle".into())], || {});
        let mut n = 0;
        for x in get { if let News::File(f) = x { n += f.total; } }
        assert_eq!(n, 5, "the open text counts, not the file under it");
        std::fs::remove_dir_all(d).unwrap();
    }
}
