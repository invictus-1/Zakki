//! What changed since the last commit, and what differs between two folders. Git is only read: nothing in a repository is ever changed.
use crate::words::{key, tr};
use crate::{app::*, diff, doc::{Doc, Mark, Sel}, enc, find, lang, os, store};
use std::{io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, sync::atomic::AtomicBool, time::{Duration, Instant}};

/// Bigger files than this get no marks.
const BIG: usize = 2 << 20;
/// A file as it was in the last commit. Only lines count, so line endings do not matter.
#[derive(Default)]
pub struct Git { lines: Vec<u64>, /** The text these marks are for. */ rev: u64, when: Option<Instant>, pub there: bool }
/// Marks for the lines of a text, in order: changed, new, or (an empty range) taken out above.
pub type Marks = Vec<(usize, usize, Mark)>;

fn marks(old: &[u64], new: &[u64]) -> Marks {
    let mut v = vec![];
    for h in diff::diff(old, new) {
        let both = h.a.len().min(h.b.len());
        if both > 0 { v.push((h.b.start, h.b.start + both, Mark::Changed)); }
        if h.b.len() > both { v.push((h.b.start + both, h.b.end, Mark::Added)); }
        if h.b.is_empty() { v.push((h.b.start, h.b.start, Mark::Gone)); }
    }
    v
}
/// Whether only reading this repository stays on this PC. Its own settings could name a file on somebody's server, and Windows would sign in there.
fn harmless(top: &Path) -> bool {
    let far = |s: &str| { let s = s.trim().trim_matches('"').as_bytes(); s.len() > 1 && matches!(s[0], b'/' | b'\\') && matches!(s[1], b'/' | b'\\') };
    let mut dirs = vec![top.join(".git")];
    if !dirs[0].is_dir() {
        let Ok(t) = std::fs::read_to_string(&dirs[0]) else { return false };
        let to = t.trim().trim_start_matches("gitdir:").trim().to_string();
        if far(&to) { return false; }
        dirs = vec![top.join(to)];
    }
    if let Ok(t) = std::fs::read_to_string(dirs[0].join("commondir")) { if far(&t) { return false; } let d = dirs[0].join(t.trim()); dirs.push(d); }
    dirs.iter().all(|d| ["config", "config.worktree"].iter().all(|f| match std::fs::read(d.join(f)) {
        Ok(b) => { let t = String::from_utf8_lossy(&b).to_lowercase(); // A value may go on in the next line, and have quotes in its middle.
            let joined = t.replace('"', "").replace("\\\r\n", "").replace("\\\n", "");
            !["[include", "promisor", "partialclone"].iter().any(|w| t.contains(w)) && !joined.split('=').skip(1).any(far) }
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }) && !d.join("objects/info/alternates").exists())
}
/// The file in the last commit, if it is in one.
fn committed(p: &Path) -> Option<Vec<u8>> {
    let dir = p.parent()?;
    if p.to_string_lossy().starts_with("\\\\") { return None; }
    // All of them: git goes on upwards if the nearest one is not really a repository.
    let mut tops = dir.ancestors().filter(|d| d.join(".git").exists()).peekable();
    tops.peek()?;
    if !tops.all(harmless) { return None; }
    // Nothing that a repository could have set up runs here, and nothing is fetched.
    let mut c = Command::new("git").args(["-c", "core.fsmonitor=false", "-c", "safe.bareRepository=explicit", "cat-file", "blob"]).arg(format!("HEAD:./{}", p.file_name()?.to_str()?)).current_dir(dir)
        .env("GIT_NO_LAZY_FETCH", "1").env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut b = vec![];
    let _ = c.stdout.take()?.take(BIG as u64 * 4 + 1).read_to_end(&mut b);
    if b.len() > BIG * 4 { let _ = c.kill(); }
    (c.wait().ok()?.success() && b.len() <= BIG * 4).then_some(b)
}

impl App {
    /// Asks for the file as it was committed, unless that was only just done.
    pub fn git_look(&mut self, i: usize, now: bool) {
        if !self.set.git || self.window == 0 || self.quick { return; }
        let t = &self.tabs[i];
        let (d, id) = (&t.d, t.d.id);
        let Some(p) = d.path.clone().filter(|p| t.asleep.is_none() && !d.hex && !d.gone && d.key.is_none() && !d.shut && !d.buf.is_paged() && d.buf.len() <= BIG && !store::in_notes(p)) else { return };
        let g = self.git.entry(id).or_default();
        if !now && g.when.is_some_and(|w| w.elapsed() < Duration::from_secs(3)) { return; }
        g.when = Some(Instant::now());
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || { let v = committed(&p).map(|b| enc::read(&b, None)).filter(|o| !o.hex).map(|o| diff::lines(&o.buf.all(), true)); let _ = s.send(Msg::Git(id, v)); w(); });
    }
    pub fn git_came(&mut self, id: u64, v: Option<Vec<u64>>) {
        let Some(i) = self.find(id) else { self.git.remove(&id); return };
        let Some(g) = self.git.get_mut(&id) else { return };
        g.there = v.is_some();
        (g.lines, g.rev) = (v.unwrap_or_default(), 0);
        if !g.there { self.tabs[i].d.git = None; }
    }
    /// Works the marks out again for a text that changed. A long one waits until the typing stops.
    pub fn git_marks(&mut self, i: usize, quiet: bool) {
        let d = &mut self.tabs[i].d;
        let Some(g) = self.git.get_mut(&d.id).filter(|g| g.there) else { return };
        if !self.set.git { d.git = None; return; }
        if g.rev == d.rev && d.git.is_some() || d.buf.len() > if quiet { BIG * 2 } else { 128 << 10 } { return; }
        g.rev = d.rev;
        d.git = Some(marks(&g.lines, &diff::lines(&d.buf.all(), true)));
    }
    /// Puts the last commit's file beside this one.
    pub fn compare_git(&mut self) {
        let d = self.doc();
        let Some(p) = d.path.clone() else { return self.say(tr("This tab has no file yet")) };
        let Some(o) = committed(&p).map(|b| enc::read(&b, None)).filter(|o| !o.hex) else { return self.say(tr("This file is in no commit yet, or Git is not on this PC")) };
        let mut x = Doc::new("");
        // The same line endings, so that only the words count.
        let t = enc::with_eol(&o.buf.all().replace("\r\n", "\n"), d.eol);
        (x.buf, x.eol) = (crate::buf::Buf::new(&t), d.eol);
        let n = fill!("{name} (last commit)", name = d.name);
        self.compare_text(x, n);
    }

    // ---- two folders ----

    pub fn ask_folders(&mut self) {
        let dir = self.set.folder.clone();
        self.call(move |h| {
            let Some(a) = os::ask(h, os::Ask::Named(tr("The first folder")), dir.as_deref()).into_iter().next() else { return };
            let Some(b) = os::ask(h, os::Ask::Named(tr("The folder to compare it with")), a.parent()).into_iter().next() else { return };
            crate::with(h, |x| x.compare_folders(a, b));
        });
    }
    pub fn compare_folders(&mut self, a: PathBuf, b: PathBuf) {
        if find::same(&a, &b) { return self.say(tr("That is the same folder twice")); }
        self.say(tr("Comparing the folders"));
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || { let t = folders(&a, &b); let _ = s.send(Msg::Folders(a, b, t)); w(); });
    }
    pub fn folders_came(&mut self, a: PathBuf, b: PathBuf, text: String) {
        self.compare_off();
        if let Some(i) = self.tabs.iter().position(|t| t.d.brief && crate::words::is(&t.d.name, FOLDERS)) { self.drop_tab(i); }
        let mut d = Doc::new(&text);
        (d.lang, d.auto, d.brief, d.locked, d.eol, d.name) = (lang::TEXT, false, true, true, enc::Eol::Lf, tr(FOLDERS).into());
        d.base = vec![a, b];
        d.set_saved();
        self.add(d);
    }
    /// Two files beside each other, or the one that is there.
    pub fn go_pair(&mut self, p: &Path) {
        let v: Vec<PathBuf> = self.doc().base.iter().map(|d| d.join(p)).filter(|p| p.is_file()).collect();
        match &v[..] { [x, y] => if self.open(y) { self.compare_file(x.clone()); }, [x] => { self.open(x); } _ => self.say(tr("It is not there any more")) }
    }
    /// A place in a file. From the output of a program it opens in the other half.
    pub fn go_place(&mut self, p: &Path, line: usize, col: usize) {
        if self.doc().brief && self.split.is_some() { self.other_half(); }
        if !self.open(p) { return; }
        let d = self.d();
        let l = line.saturating_sub(1).min(d.buf.lines() - 1);
        let a = d.buf.line_start(l);
        let s = d.buf.line(l);
        let at = if col > 0 { a + s.char_indices().nth(col - 1).map_or(s.len(), |c| c.0) } else { a + s.len() - s.trim_start().len() };
        d.sels = vec![Sel::at(at)];
        self.reveal(true);
    }
    /// The next or the last place that the output of a program names.
    pub fn next_place(&mut self, on: bool) {
        let Some(i) = self.tabs.iter().position(|t| t.d.brief && crate::words::is(&t.d.name, crate::exec::OUTPUT)) else { return self.say(tr("Run a program first. This goes through the places it names.")) };
        let d = &self.tabs[i].d;
        let Some(dir) = d.base.first().cloned() else { return };
        let (n, from) = (d.buf.lines(), self.spot.filter(|s| s.0 == d.id).map(|s| s.1));
        let last = from.and_then(|l| crate::code::place(&d.buf.line(l.min(n - 1)), &dir)).map(|p| (p.1, p.2));
        let start = from.unwrap_or(if on { n - 1 } else { 0 });
        // Two lines in a row about the same place count once.
        let found = (1..=n.min(20_000)).map(|k| if on { (start + k) % n } else { (start + n - k % n) % n }).find_map(|l| crate::code::place(&d.buf.line(l), &dir).filter(|p| last.as_ref() != Some(&(p.1.clone(), p.2))).map(|p| (l, p)));
        let Some((l, p)) = found else { return match last { Some((p, line)) => self.go_place(&p, line, 0), None => self.say(tr("The program named no place in a file")) } };
        let d = &mut self.tabs[i].d;
        let id = d.id;
        let at = d.buf.line_start(l);
        let what = d.buf.line(l).trim().chars().take(120).collect::<String>();
        self.spot = Some((id, l));
        if self.split.as_ref().is_some_and(|s| s.id == id) { let o = self.other_opts(); self.with_other(|a, s, i| { a.tabs[i].d.sels = vec![Sel::at(at)]; if s.view.area.h > 0 { s.view.show(&mut a.cv, &mut a.tabs[i].d, &o, false); } }); } else { self.tabs[i].d.sels = vec![Sel::at(at)]; }
        self.go_place(&p.1, p.2, p.3);
        self.say(what);
    }
}
pub const FOLDERS: &str = key("Folders");
/// A list of what differs: by size first, then byte by byte.
fn folders(a: &Path, b: &Path) -> String {
    let stop = AtomicBool::new(false);
    let all = |root: &Path| { let mut v = vec![]; find::files(root, "", &stop, |p| if v.len() < 200_000 { if let Ok(r) = p.strip_prefix(root) { v.push((r.to_string_lossy().to_lowercase(), r.to_path_buf(), p.metadata().map_or(0, |m| m.len()))); } }); v.sort(); v };
    let (x, y) = (all(a), all(b));
    let (mut i, mut j, mut same, mut v) = (0, 0, 0, vec![]);
    while i < x.len() || j < y.len() {
        match (x.get(i), y.get(j)) {
            (Some(p), Some(q)) if p.0 == q.0 => { if p.2 == q.2 && equal(&a.join(&p.1), &b.join(&q.1)) { same += 1; } else { v.push((0, &p.1)); } i += 1; j += 1; }
            (Some(p), q) if q.is_none_or(|q| p.0 < q.0) => { v.push((1, &p.1)); i += 1; }
            (_, Some(q)) => { v.push((2, &q.1)); j += 1; }
            _ => break,
        }
    }
    let count = |k: i32| v.iter().filter(|x| x.0 == k).count();
    let mut o = format!("{}\n{}\n\n{}\n", fill!("First: {path}", path = a.display()), fill!("Second: {path}", path = b.display()), count!("{n} files the same, {other} different, {first} only in the first, {second} only in the second.", same, other = count(0), first = count(1), second = count(2)));
    if !v.is_empty() { o += tr("Click a name to see the two beside each other, or to open the one."); o.push('\n'); }
    if x.len().max(y.len()) >= 200_000 { o += tr("There are very many files, so this is only the first part."); o.push('\n'); }
    for (k, title) in [(0, tr("Different")), (1, tr("Only in the first")), (2, tr("Only in the second"))] { if count(k) > 0 { o += &format!("\n{title}\n"); for p in v.iter().filter(|x| x.0 == k) { o += &format!("    {}\n", p.1.display()); } } }
    o
}
fn equal(a: &Path, b: &Path) -> bool {
    let (Ok(mut x), Ok(mut y)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut p, mut q) = (vec![0; 64 << 10], vec![0; 64 << 10]);
    let full = |f: &mut std::fs::File, b: &mut [u8]| { let mut n = 0; while n < b.len() { match f.read(&mut b[n..]) { Ok(0) => break, Ok(k) => n += k, Err(_) => return None } } Some(n) };
    loop { match (full(&mut x, &mut p), full(&mut y, &mut q)) { (Some(n), Some(m)) if n == m && p[..n] == q[..m] => if n == 0 { return true; }, _ => return false } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_since_a_commit() {
        let l = |s: &str| diff::lines(s, true);
        assert_eq!(marks(&l("a\nb\nc\nd"), &l("a\r\nB\r\nc\r\nnew\r\nd")), [(1, 2, Mark::Changed), (3, 4, Mark::Added)]);
        assert_eq!(marks(&l("a\nb\nc"), &l("a\nc")), [(1, 1, Mark::Gone)]);
        assert!(marks(&l("a\nb"), &l("a\nb")).is_empty());
    }
    #[test]
    fn two_folders() {
        let t = std::env::temp_dir().join(format!("zakki-dirs-{}", std::process::id()));
        for (p, s) in [("a/x.txt", "1"), ("b/x.txt", "2"), ("a/sub/same.txt", "s"), ("b/SUB/same.txt", "s"), ("a/one.txt", ""), ("b/two.txt", "")] { let p = t.join(p); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); }
        let s = folders(&t.join("a"), &t.join("b"));
        assert!(s.contains("1 file the same, 1 different, 1 only in the first, 1 only in the second.") && s.contains("\nDifferent\n    x.txt\n\nOnly in the first\n    one.txt\n\nOnly in the second\n    two.txt\n"), "{s}");
        // A click on a name puts the two beside each other. One that is there only once just opens.
        let mut x = crate::shots::app(0, 1.0);
        x.folders_came(t.join("a"), t.join("b"), s.clone());
        let click = |x: &mut App, name: &str| { x.render(); x.render(); let l = s.lines().position(|l| l.trim() == name).unwrap(); let y = x.view.seen.iter().find(|r| r.at.0 == l).unwrap().y as i32 + 8; let at = x.view.area.x + x.cv.px(40.0); x.mouse_down(at, y, 1, false, false, false); };
        click(&mut x, "x.txt");
        assert_eq!(x.compare.as_ref().unwrap().hunks.len(), 1);
        x.compare_off();
        let i = x.tabs.iter().position(|t| t.d.name == FOLDERS).unwrap();
        x.show(i);
        click(&mut x, "two.txt");
        assert_eq!(x.doc().name, "two.txt");
        // So does a place in the output of a program, in the half with the files.
        let mut d = Doc::new("x\n  --> x.txt:1:2\n");
        (d.lang, d.brief, d.locked, d.name, d.auto, d.base) = (lang::by_id("log"), true, true, "Output".into(), false, vec![t.join("b")]);
        x.tabs.push(Tab { d, asleep: None });
        let i = x.tabs.len() - 1;
        x.beside(i, true);
        x.next_place(true);
        assert_eq!((x.doc().name.as_str(), x.doc().main().h, x.split.is_some()), ("x.txt", 1, true));
        x.other_half();
        assert_eq!(x.doc().name, "Output");
        x.render(); x.render();
        let r = x.view.seen.iter().find(|s| s.at.0 == 1).unwrap().y as i32 + 8;
        let at = x.view.area.x + x.cv.px(60.0);
        x.mouse_down(at, r, 1, false, false, false);
        assert_eq!(x.doc().name, "x.txt");
        let _ = std::fs::remove_dir_all(t);
    }
    #[test]
    fn sifts_a_log() {
        let mut x = crate::shots::app(0, 1.0);
        let mut d = Doc::new("a\nERROR b\n  at c\nINFO d\nWARN e\nf\n");
        (d.lang, d.auto) = (lang::by_id("log"), false);
        x.add(d);
        let seen = |x: &App| { let d = x.doc(); let mut v = vec![0]; while let Some(l) = d.down(*v.last().unwrap()) { v.push(l); } v };
        x.run("sift-errors");
        assert_eq!(seen(&x), [0, 1, 2]);
        x.run("sift-warn");
        assert_eq!(seen(&x), [0, 1, 2, 4]);
        assert!(x.notices.iter().any(|n| n.text == "Only errors and warnings: 3 of 6 lines."));
        assert!(x.doc().buf.all().ends_with("WARN e
f
"));
        x.run("sift-off");
        assert_eq!(seen(&x).len(), 7);
    }
}

#[cfg(test)]
mod repos {
    use super::*;
    use std::fs;
    fn git(dir: &Path, args: &[&str]) -> bool { Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"]).args(args).current_dir(dir).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
    /// Ordinary repositories work, and one that points to a server is not touched.
    #[test]
    fn only_harmless_ones() {
        let d = std::env::temp_dir().join(format!("zakki repos {}", std::process::id()));
        let one = d.join("one");
        fs::create_dir_all(one.join("in")).unwrap();
        fs::write(one.join("in/a.txt"), "hello").unwrap();
        if !git(&one, &["init"]) { return; }
        assert!(git(&one, &["remote", "add", "origin", "https://example.com/a=b.git"]) && git(&one, &["add", "."]) && git(&one, &["commit", "-m", "x"]) && git(&one, &["worktree", "add", "../two"]) && git(&d, &["clone", "one", "three"]));
        for r in ["one", "two", "three"] { assert_eq!(committed(&d.join(r).join("in/a.txt")).as_deref(), Some(&b"hello"[..]), "{r}"); }
        let c = one.join(".git/config");
        let was = fs::read_to_string(&c).unwrap();
        for bad in ["[core]\n worktree = //0.0.0.0/x", "[core]\n worktree = \"\\\\\\\\0.0.0.0\\\\x\"", "[core]\n worktree = \\\n//0.0.0.0/x", "[core]\n worktree = \\\r\n//0.0.0.0/x", "[core]\n worktree = \"/\"/0.0.0.0/x", "[x \"=\"][core]worktree=//0.0.0.0/x", "[Include]\n path = a", "[includeIf \"gitdir:x\"]\n path = a", "[remote \"o\"]\n promisor = true"] {
            fs::write(&c, format!("{was}\n{bad}\n")).unwrap();
            for r in [&one, &d.join("two")] { assert!(!harmless(r), "{bad}"); }
            assert!(committed(&one.join("in/a.txt")).is_none());
        }
        // An empty one in between does not hide it.
        fs::write(&c, format!("{was}\n[core]\n worktree = //0.0.0.0/x\n")).unwrap();
        fs::create_dir_all(one.join("in/.git")).unwrap();
        assert!(committed(&one.join("in/a.txt")).is_none());
        fs::write(&c, &was).unwrap();
        assert!(committed(&one.join("in/a.txt")).is_some());
        fs::write(one.join(".git/objects/info/alternates"), "../../x").unwrap();
        assert!(!harmless(&one));
        let f = d.join("far");
        fs::create_dir_all(&f).unwrap();
        fs::write(f.join(".git"), "gitdir: //0.0.0.0/x").unwrap();
        assert!(!harmless(&f));
    }
}
