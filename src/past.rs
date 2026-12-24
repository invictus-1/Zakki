//! Earlier versions of files, and notes that were deleted. Before Zakki writes over a file, a copy of it goes into
//! <home>/past: a folder for each file, a copy for each time. Also the warning before a password lands in a note.
use crate::words::tr;
use crate::{app::*, day, doc::{Doc, Then, Why}, enc, md, os, problem_list::Problem, store, trouble};
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, SystemTime}};

/// Off until the window has read the settings, so tests leave nothing behind.
pub static ON: AtomicBool = AtomicBool::new(false);
/// Copies of one file are at least this far apart, unless a lot of it goes at once.
const APART: Duration = Duration::from_secs(300);
const MOST: u64 = 8 << 20;
const ROOM: u64 = 250 << 20;
const DAYS: u64 = 90;

fn root() -> PathBuf { os::home().join("past") }
fn dir_in(root: &Path, p: &Path) -> PathBuf { root.join(os::hex(&os::sha256(p.to_string_lossy().to_lowercase().as_bytes())[..10])) }
/// Files that are meant for keys and passwords are never copied.
fn private(p: &Path) -> bool {
    let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    n.starts_with(".env") || n.starts_with("id_rsa") || n.starts_with("id_ed25519") || n == ".npmrc" || n == ".netrc" || n == ".pgpass" || n == "credentials" || p.extension().is_some_and(|e| ["pem", "key", "pfx", "p12", "ppk", "kdbx", "zlock"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}
fn millis(t: SystemTime) -> i64 { t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
/// The copies in a folder, newest first: when the text was written, and its file.
fn copies(d: &Path) -> Vec<(i64, PathBuf)> { let mut v: Vec<(i64, PathBuf)> = fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().to_str()?.parse().ok()?, f.path()))).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.0)); v }
fn taken(p: &Path) -> Option<SystemTime> { fs::metadata(p).ok()?.modified().ok() }
fn add(root: &Path, p: &Path, b: &[u8], at: i64) {
    let d = dir_in(root, p);
    let v = copies(&d);
    if v.first().is_some_and(|c| fs::read(&c.1).is_ok_and(|x| x == b)) { return; }
    let _ = fs::create_dir_all(&d);
    let to = (at..).map(|n| d.join(n.to_string())).find(|f| !f.exists()).unwrap();
    if let Err(e) = os::write(&to, false, |w| w.write_all(b)).and_then(|_| fs::write(d.join("path.txt"), p.to_string_lossy().as_bytes())) { trouble::note(Problem::Past, &e); }
}
fn before_in(root: &Path, p: &Path, new: Option<u64>) {
    let Ok(m) = fs::metadata(p) else { return };
    if !m.is_file() || m.len() == 0 || m.len() > MOST { return; }
    let last = copies(&dir_in(root, p)).first().and_then(|c| taken(&c.1));
    // A clock that was set back must not stop it.
    let due = last.is_none_or(|t| t.elapsed().map_or(true, |e| e > APART));
    let much = new.is_none_or(|n| n + 200 < m.len() && n * 10 < m.len() * 7 || m.len() > 20 && n * 10 < m.len() * 3);
    if !due && !much { return; }
    if let Ok(b) = fs::read(p) { add(root, p, &b, m.modified().map_or(0, millis)); }
}
/// Called before a file gets `new` bytes. Without a number, the copy is made whatever the time.
pub fn before(p: &Path, new: Option<u64>) { if ON.load(Relaxed) && !private(p) { before_in(&root(), p, new); } }
/// A note that is about to be deleted. A locked one stays locked.
pub fn deleted(p: &Path) { if ON.load(Relaxed) && (store::secret(p) || !private(p)) { before_in(&root(), p, None); } }
/// A text that is in a tab and about to go, because the file has another.
pub fn text(p: &Path, d: &Doc, all: bool) {
    if !ON.load(Relaxed) || private(p) || d.hex || d.part || d.key.is_some() || d.buf.len() == 0 || d.buf.len() as u64 > MOST { return; }
    if !all && copies(&dir_in(&root(), p)).first().and_then(|c| taken(&c.1)).is_some_and(|t| t.elapsed().is_ok_and(|e| e < APART)) { return; }
    if let Some(b) = store::bytes(d) { add(&root(), p, &b, if all { millis(SystemTime::now()) } else { d.disk.map_or(0, |x| millis(x.0)) }); }
}
/// A file has another name now. Its past goes along.
pub fn moved(old: &Path, new: &Path) {
    let (a, b) = (dir_in(&root(), old), dir_in(&root(), new));
    if a == b || !a.exists() { return; }
    let _ = fs::create_dir_all(&b);
    for (_, f) in copies(&a) { let _ = fs::rename(&f, b.join(f.file_name().unwrap())); }
    let _ = fs::write(b.join("path.txt"), new.to_string_lossy().as_bytes());
    let _ = fs::remove_dir_all(a);
}
/// Nothing of this file may stay.
pub fn forget(p: &Path) { let d = dir_in(&root(), p); if d.exists() { let _ = fs::remove_dir_all(d); } }
/// Which copies go: all of the last day stay, then one an hour for a week, then one a day, for three months.
fn old(ages: &[u64]) -> Vec<bool> {
    let mut last = None;
    ages.iter().map(|a| {
        let k = match a { 0..=86_399 => None, 86_400..=604_799 => Some(a / 3600), _ => Some((1 << 40) + a / 86_400) };
        let go = *a > DAYS * 86_400 || k.is_some() && k == last;
        if !go { last = k; }
        go
    }).collect()
}
fn thin_in(root: &Path, room: u64) {
    let mut all = vec![];
    for d in fs::read_dir(root).into_iter().flatten().flatten() {
        let v: Vec<(SystemTime, u64, PathBuf)> = copies(&d.path()).into_iter().filter_map(|c| { let m = fs::metadata(&c.1).ok()?; Some((m.modified().ok()?, m.len(), c.1)) }).collect();
        let ages: Vec<u64> = v.iter().map(|x| x.0.elapsed().map_or(0, |e| e.as_secs())).collect();
        for (x, go) in v.into_iter().zip(old(&ages)) { if go { let _ = fs::remove_file(x.2); } else { all.push(x); } }
    }
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut sum = 0;
    for x in all { sum += x.1; if sum > room { let _ = fs::remove_file(x.2); } }
    for d in fs::read_dir(root).into_iter().flatten().flatten() { if copies(&d.path()).is_empty() { let _ = fs::remove_dir_all(d.path()); } }
}
/// In the background, after a start.
pub fn thin() { std::thread::spawn(|| thin_in(&root(), ROOM)); }
pub fn clear() -> bool { let r = root(); !r.exists() || fs::remove_dir_all(r).is_ok() }

/// Local minutes, as the reminders count.
fn minutes(ms: i64) -> i64 { let now = SystemTime::now(); day::now() - (millis(now) - ms) / 60_000 }
fn when(ms: i64) -> String { day::say(minutes(ms), day::now()) }
fn words(b: &[u8]) -> String { enc::read(b, None).buf.all() }

impl App {
    /// Every earlier version of this file.
    pub fn timeline(&mut self) {
        self.keep(false);
        let d = self.doc();
        let Some(p) = d.path.clone().filter(|_| !d.brief) else { return self.say(tr("This tab has no file yet, so it has no earlier versions. Undo goes back.")) };
        if d.shut || d.key.is_some() { return self.say(tr("Locked notes keep no earlier versions")); }
        if d.hex || d.part || d.buf.is_paged() { return self.say(tr("Only text files have earlier versions here")); }
        let mine = d.buf.all();
        let n = mine.lines().count() as i64;
        self.past = copies(&dir_in(&root(), &p)).into_iter().filter_map(|(at, f)| {
            let t = words(&fs::read(&f).ok()?);
            if t == mine { return None; }
            let by = t.lines().count() as i64 - n;
            let s = match by { 0 => tr("The same number of lines").into(), _ => if by > 0 { count!("{n} more lines", by as usize) } else { count!("{n} fewer lines", by.unsigned_abs() as usize) } };
            Some((f, when(at), s))
        }).collect();
        if self.past.is_empty() { return self.say(if ON.load(Relaxed) { tr("No earlier versions yet. One is kept each time this file changes, five minutes apart.") } else { tr("Earlier versions are turned off in Settings") }); }
        self.pal(Pal::Past, "");
    }
    /// Shows one beside the text of now.
    pub fn show_past(&mut self, f: &Path) {
        let Ok(o) = store::again(f, Some(self.doc().enc), false) else { return self.say(tr("That version could not be read")) };
        let t = self.past.iter().find(|x| x.0 == f).map_or(String::new(), |x| x.1.clone());
        self.compare_off();
        let (mut x, id) = (Doc::new(""), self.doc().id);
        (x.buf, x.enc, x.eol) = (o.buf, o.enc, o.eol);
        let n = format!("{}, {}", self.doc().name, t.to_lowercase());
        self.compare_text(x, n);
        if self.compare.is_none() { return; }
        self.old = Some((id, f.into()));
        self.tell("past", 0, false, fill!("Beside your text: how it was. {t}.", t = t), &[(tr("Go back to this version"), "past-take"), (tr("Other versions"), "timeline")]);
    }
    pub fn take_past(&mut self) {
        let Some((id, f)) = self.old.take() else { return };
        let (Some(_), Ok(b)) = (self.find(id), fs::read(&f)) else { return self.say(tr("That version could not be read")) };
        self.compare_off();
        if let Some(k) = self.find(id) { self.show(k); }
        let d = self.d();
        if d.ro || d.locked { return self.say(tr(RO)); }
        // What is here now is kept too, so going back can be taken back.
        if let Some(p) = d.path.clone() { text(&p, d, true); }
        // The copy may be from before the file got another encoding.
        let mut o = enc::read(&b, Some(d.enc).filter(|e| !enc::outgrew(*e, &b)));
        if o.lossy { o = enc::read(&b, None); }
        if o.hex { return self.say(tr("That version could not be read")); }
        let (t, n) = (enc::with_eol(&o.buf.all().replace("\r\n", "\n"), d.eol), d.buf.len());
        d.apply(vec![(0..n, t)], Then::Stay, Why::Other);
        self.hush("past", 0);
        self.after.push(After::Keep);
        self.say(tr("This is the earlier version. Undo brings yours back."));
    }
    pub fn recovered_drafts(&mut self) {
        let drafts = store::drafts();
        if drafts.is_empty() { return self.say(tr("No recovered drafts were found")); }
        self.past = drafts.into_iter().map(|(at, p, title)| (p, title, when(millis(at)))).collect();
        self.pal(Pal::Drafts, "");
    }

    /// Open a new, unsaved text. Its ID and all subsequent edits belong to
    /// the new tab, so neither editing nor closing it can change the archive.
    pub fn open_draft(&mut self, p: &Path) {
        let Some(text) = store::draft_text(p) else { return self.say(tr("This draft could not be read. The saved copy is still in Recovered drafts.")) };
        let mut d = Doc::new(&text);
        d.lang = crate::lang::TEXT;
        d.auto = false;
        d.kept = 0;
        d.set_dirty();
        let id = d.id;
        self.add(d);
        self.drafts.insert(id, p.into());
        self.say(tr("Opened a copy"));
        self.tell("draft", id, false, tr("This is a copy. The original stays in Recovered drafts, where any program can read it."), &[(tr("Move into a locked note"), "draft-lock")]);
    }

    /// Notes whose file is not there any more.
    pub fn lost(&mut self) {
        let mut v: Vec<(SystemTime, (PathBuf, String, String))> = fs::read_dir(root()).into_iter().flatten().flatten().filter_map(|d| {
            let p = PathBuf::from(fs::read_to_string(d.path().join("path.txt")).ok()?);
            if !store::in_notes(&p) || p.exists() { return None; }
            let (_, f) = copies(&d.path()).into_iter().next()?;
            let at = taken(&f)?;
            let (title, line) = if store::secret(&p) { (p.file_stem()?.to_string_lossy().into_owned(), tr("Locked with a password").into()) } else { store::about(&words(&fs::read(&f).ok()?), &p) };
            Some((at, (f, title, [when(millis(at)), line].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))))
        }).collect();
        if v.is_empty() { return self.say(tr("No notes were deleted in the last 90 days")); }
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        self.past = v.into_iter().map(|x| x.1).collect();
        self.pal(Pal::Lost, "");
    }
    /// Makes a deleted note again.
    pub fn bring_back(&mut self, f: &Path) {
        let Some(dir) = f.parent() else { return };
        let (Ok(p), Ok(b)) = (fs::read_to_string(dir.join("path.txt")).map(PathBuf::from), fs::read(f)) else { return self.say(tr("That note could not be read")) };
        let to = if !p.exists() { p } else if store::secret(&p) { (2..).map(|n| p.with_file_name(format!("{} {n}.zlock", p.file_stem().unwrap_or_default().to_string_lossy()))).find(|p| !p.exists()).unwrap() } else { store::note_path(&md::title(&words(&b)), None) };
        if let Some(d) = to.parent() { let _ = fs::create_dir_all(d); }
        if let Err(e) = os::write(&to, true, |w| w.write_all(&b)) { trouble::note(Problem::Save, &e); return self.say(tr("That note could not be written")); }
        // A tab that still has it looks at its file again.
        match self.has(&to) { Some(i) => { self.show(i); self.tabs[i].d.gone = false; if !self.tabs[i].d.dirty() { self.load(i, None); } } None => { self.open(&to); } }
        self.read_notes();
        self.say(tr("The note is back"));
    }
    /// Holds a paste back once if it looks like a password. Notes are plain files that any program can read.
    pub fn risky(&mut self, s: &str) -> bool {
        let d = self.doc();
        if !self.set.warn || !d.is_note() || d.key.is_some() || d.locked || d.ro { return false; }
        let me = (d.id, s.len(), s.chars().take(40).collect::<String>());
        if self.held.take() == Some(me.clone()) { self.hush("held", me.0); return false; }
        self.hush("held", me.0);
        if !os::clip_private() && !secretive(s) { return false; }
        let id = me.0;
        self.held = Some(me);
        if self.quick { self.say(tr("Not pasted yet: this looks like a password, and notes are plain files. Paste again to put it in.")); }
        else { self.tell("held", id, true, tr("Not pasted yet: this looks like a password or a key, and notes are plain files. Paste again to put it in."), &[(tr("Paste it"), "paste"), (tr("Never warn me"), "warn-off")]); }
        true
    }
}

/// Whether a text looks like a password, a key or a token.
pub fn secretive(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 8 || t.len() > 20_000 { return false; }
    if t.contains("-----BEGIN") && t.contains("PRIVATE KEY") { return true; }
    let known = |w: &str| {
        let safe = w.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'));
        safe && ([("AKIA", 20), ("ASIA", 20), ("ghp_", 36), ("gho_", 36), ("ghs_", 36), ("ghu_", 36), ("github_pat_", 40), ("glpat-", 20), ("xoxb-", 24), ("xoxp-", 24), ("sk-", 32), ("sk_live_", 20), ("rk_live_", 20), ("AIza", 39), ("npm_", 36)].iter().any(|(p, n)| w.starts_with(p) && w.len() >= *n && w[p.len()..].bytes().any(|c| c.is_ascii_digit())) || w.starts_with("eyJ") && w.len() > 60 && w.matches('.').count() == 2)
    };
    if t.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '=' | ',' | ';' | ':' | '<' | '>' | '(' | ')')).any(known) { return true; }
    // "Password: ..." with one word behind it that is not plain language.
    let named = |l: &str| l.split_once([':', '=']).is_some_and(|(k, v)| {
        let (k, v) = (k.trim().trim_start_matches(['-', '*', ' ']).to_lowercase(), v.trim());
        ["password", "passwort", "passwd", "pwd", "passphrase", "api key", "api_key", "apikey", "secret", "client_secret", "token"].iter().any(|x| k == *x || k.ends_with(&format!(" {x}")) || k.ends_with(&format!("_{x}"))) && v.len() >= 6 && !v.contains(' ') && v.bytes().any(|c| c.is_ascii_digit() || c.is_ascii_punctuation()) && !v.contains("](") && !v.starts_with("http")
    });
    if t.lines().any(named) { return true; }
    // One word by itself that keeps changing between kinds of letters.
    if t.len() > 80 || t.chars().any(|c| !c.is_ascii_graphic()) || t.contains("://") || t.contains(['/', '\\', '(', '[', '{', '<', '`']) || t.split_once('@').is_some_and(|(_, d)| d.contains('.') && d.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))) { return false; }
    let kind = |c: u8| match c { b'a'..=b'z' => 0, b'A'..=b'Z' => 1, b'0'..=b'9' => 2, _ => 3 };
    let b = t.as_bytes();
    let turns = b.windows(2).filter(|w| kind(w[0]) != kind(w[1])).count();
    let all = (0..3).all(|k| b.iter().any(|c| kind(*c) == k));
    let odd = b[..b.len() - 1].iter().any(|c| b"!#$%^&*?~+=@".contains(c)) || b.ends_with(b"!");
    all && (odd && b.len() >= 10 && turns * 10 >= b.len() * 3 || b.len() >= 14 && turns * 20 >= b.len() * 11 && b.iter().all(|c| c.is_ascii_alphanumeric()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_versions_stay_and_thin_out() {
        let d = std::env::temp_dir().join(format!("zakki past {}", std::process::id()));
        let (r, p) = (d.join("past"), d.join("a.txt"));
        fs::create_dir_all(&d).unwrap();
        let n = || copies(&dir_in(&r, &p)).len();
        before_in(&r, &p, Some(5));
        assert_eq!(n(), 0);
        let long = "x".repeat(1000);
        fs::write(&p, &long).unwrap();
        before_in(&r, &p, Some(1001));
        before_in(&r, &p, Some(1002));
        assert_eq!(n(), 1, "once, then not again for a while");
        fs::write(&p, format!("{long}y")).unwrap();
        before_in(&r, &p, Some(1003));
        assert_eq!(n(), 1);
        // Nearly all of it goes at once.
        before_in(&r, &p, Some(10));
        assert_eq!(n(), 2);
        before_in(&r, &p, Some(10));
        assert_eq!(n(), 2, "the same text is not kept twice");
        assert_eq!(fs::read_to_string(&copies(&dir_in(&r, &p))[0].1).unwrap(), format!("{long}y"));
        thin_in(&r, 1500);
        assert_eq!(n(), 1);
        thin_in(&r, 0);
        assert!(fs::read_dir(&r).unwrap().next().is_none());
        fs::remove_dir_all(d).unwrap();
        let (h, d) = (3600, 86_400);
        assert_eq!(old(&[0, 300, 600, d + 10, d + 400, d + h + 10, 8 * d + 5, 8 * d + h, 9 * d + 5, 91 * d]), [false, false, false, false, true, false, false, true, false, true]);
        assert!(private(Path::new("C:\\a\\.env.local")) && private(Path::new("C:\\a\\b.PEM")) && !private(Path::new("C:\\a\\key.txt")));
    }
    #[test]
    fn a_password_asks_once() {
        let mut a = App::new(1.0, store::Set::default());
        a.add(Doc::new("x"));
        let p = "xK9#mP2$vL";
        assert!(a.risky(p) && a.told("held", a.doc().id));
        assert!(!a.risky(p) && !a.told("held", a.doc().id));
        assert!(a.risky(p), "another time it asks again");
        a.d().lang = crate::lang::by_id("rust");
        assert!(!a.risky(p));
    }
    #[test]
    fn passwords_are_noticed_and_words_are_not() {
        // Invented, and put together here so that no scanner takes them for real ones.
        let gh = format!("{}_{}", "ghp", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        for s in ["xK9#mP2$vL", "Tr0ub4dor&3x", "aB3dE5fG7hJ9kL2m", "password: hunter2!", "- Wifi password = kitchen42", &format!("use {gh} here"), &format!("-----BEGIN {} KEY-----\nabc", "RSA PRIVATE")] { assert!(secretive(s), "{s}"); }
        for s in ["", "hello world", "Windows-11-Pro", "https://a.b/C1?d=E2#f", "aya.M1@example.com", "C:\\Users\\A1b", "password: ask Aya", "Passwords: none", "let x = getTokenA1(b);", "2026-12-07T10:00:00Z", "The quick brown Fox jumped 12 times!", "3d10bcee4344f3d10bcee4344f", "日本語のテキスト123Ab", "iPhone15ProMax", "token: [[My list]]", "sk-learn is a library"] { assert!(!secretive(s), "{s}"); }
    }
}
