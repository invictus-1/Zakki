//! Where the notes are kept: in Documents, or in a folder that OneDrive or Syncthing brings to other devices.
//! Moving them copies every file, writes over nothing, and deletes nothing.
//! Also what other programs can ask: `zakki.exe --find-notes "some words"`.
use crate::words::tr;
use crate::{app::*, find, os, problem_list::Problem, store::{self, Note}, trouble};
use std::{collections::HashMap, fs, io, path::{Path, PathBuf}, time::SystemTime};

/// Each file that was copied: where it was, where it is now, and how it was then.
pub type Map = HashMap<PathBuf, (PathBuf, Option<(SystemTime, u64)>)>;
/// Copies what is not there yet, and what changed since the last time.
fn bring(from: &Path, to: &Path, m: &mut Map) -> io::Result<()> {
    if !from.exists() { return fs::create_dir_all(to); }
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let (e, p) = { let e = e?; let p = e.path(); (e, p) };
        let (t, n) = (e.file_type()?, to.join(e.file_name()));
        if t.is_symlink() { continue; }
        if t.is_dir() { bring(&p, &n, m)?; continue; }
        let now = store::disk(&p);
        let known = m.get(&p).cloned();
        let at = match known {
            Some((_, was)) if was == now => continue,
            Some((at, _)) => { fs::copy(&p, &at)?; at }
            None => {
                let (stem, ext) = (n.file_stem().unwrap_or_default().to_string_lossy().into_owned(), n.extension().map_or(String::new(), |x| format!(".{}", x.to_string_lossy())));
                let mut at = n;
                let mut k = 1;
                // Another file by that name stays. The same one is there already.
                let same = |a: &Path| fs::metadata(a).is_ok_and(|m| Some(m.len()) == now.map(|n| n.1)) && fs::read(a).ok() == fs::read(&p).ok();
                while at.exists() && !same(&at) { k += 1; at = to.join(format!("{stem} {k}{ext}")); }
                if !at.exists() { fs::copy(&p, &at)?; }
                at
            }
        };
        m.insert(p, (at, now));
    }
    Ok(())
}
/// The folder to use for the one that was chosen: itself if it is empty or full of notes, else one called Zakki in it.
fn inside(p: &Path) -> PathBuf {
    let v: Vec<_> = fs::read_dir(p).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.') && e.file_name() != "desktop.ini").collect();
    let files = v.iter().filter(|e| e.path().is_file()).count();
    let notes = v.iter().filter(|e| e.path().is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("md"))).count();
    if p.parent().is_some() && (v.is_empty() || p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("zakki")) || notes > 0 && notes * 2 >= files) { p.into() } else { p.join("Zakki") }
}
pub fn within(a: &Path, b: &Path) -> bool { let f = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase()); f(a).starts_with(f(b)) }
/// The note that this file is another version of, if a program that syncs made it.
pub fn twin(p: &Path) -> Option<PathBuf> {
    let (stem, pc) = (p.file_stem()?.to_string_lossy().into_owned(), std::env::var("COMPUTERNAME").unwrap_or_default());
    let s = if let Some((s, _)) = stem.split_once(".sync-conflict-") { s } else if let Some((s, _)) = stem.rsplit_once(" (").filter(|r| r.1.contains("conflicted copy")) { s } else { stem.strip_suffix(&format!("-{pc}")).filter(|_| !pc.is_empty())? };
    (!s.is_empty()).then(|| p.with_file_name(format!("{s}.{}", p.extension().unwrap_or_default().to_string_lossy())))
}

impl App {
    pub fn ask_place(&mut self) {
        self.call(|h| {
            let start = std::env::var_os("OneDrive").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(os::documents);
            let Some(p) = os::ask(h, os::Ask::Named(tr("Where Zakki should keep your notes")), Some(&start)).into_iter().next() else { return };
            crate::with(h, |a| a.move_notes(p));
        });
    }
    /// Copies the notes in the background. What changes meanwhile comes along at the end.
    pub fn move_notes(&mut self, p: PathBuf) {
        let (from, to) = (os::notes().to_path_buf(), inside(&p));
        if self.alone { return self.say(tr("Do this in the other window of Zakki")); }
        if self.moving { return self.say(tr("Your notes are being copied already")); }
        if find::same(&from, &to) || find::same(&from, &p) { return self.say(tr("Your notes are there already")); }
        if within(&to, &from) || within(&from, &to) { return self.say(tr("Choose a folder that is not inside your notes, and does not hold them")); }
        self.keep(false);
        self.moving = true;
        self.say(tr("Copying your notes"));
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || { let mut m = Map::new(); let r = bring(&from, &to, &mut m); let _ = s.send(Msg::Moved(to, m, r.err())); w(); });
    }
    pub fn notes_moved(&mut self, to: PathBuf, mut m: Map, e: Option<io::Error>) {
        self.moving = false;
        let from = os::notes().to_path_buf();
        self.keep(true);
        let e = e.or_else(|| bring(&from, &to, &mut m).err()).or_else(|| os::set_notes(&to).err());
        if let Some(e) = e { trouble::note(Problem::Move, &e); return self.tell("moved", 0, true, fill!("Your notes are still where they were: {why}.", why = why(&e)), &[]); }
        let new: HashMap<String, &PathBuf> = m.iter().map(|(a, b)| (a.to_string_lossy().to_lowercase(), &b.0)).collect();
        let get = |p: &Path| new.get(&p.to_string_lossy().to_lowercase()).map(|p| p.to_path_buf());
        for t in &mut self.tabs { if let Some(n) = t.d.path.as_deref().and_then(get) { t.d.disk = t.d.disk.and_then(|_| store::disk(&n)); t.d.path = Some(n); } }
        for (l, _) in &mut self.closed { let mut f: Vec<String> = l.split('\t').map(|s| s.into()).collect(); if let Some(n) = f.get(1).and_then(|p| get(Path::new(p))) { f[1] = n.to_string_lossy().into_owned(); *l = f.join("\t"); } }
        for r in self.set.recent.iter_mut().chain(&mut self.set.pins) { if let Some(n) = get(r) { *r = n; } }
        for s in crate::stick::list() { if let Some(n) = get(&s.path) { crate::stick::moved(&s.path, &n); } }
        for (a, b) in &m { crate::past::moved(a, &b.0); }
        self.save_set();
        // The folder that Zakki made gets another name, so that nothing goes on writing there. A folder of the person's own keeps its name.
        let old = (1..).map(|k| from.with_file_name(if k == 1 { "Zakki (old copy)".into() } else { format!("Zakki (old copy {k})") })).find(|p| !p.exists()).unwrap();
        let left = if !from.exists() { String::new() } else if find::same(&from, &os::first_notes()) && fs::rename(&from, &old).is_ok() { fill!("The old folder is now called “{name}”. Delete it whenever you like.", name = old.file_name().unwrap().to_string_lossy()) } else { fill!("The old files are still in {path}. Zakki no longer uses them.", path = from.display()) };
        self.tell("moved", 0, false, crate::words::sentences(&[&fill!("Your notes are in {path} now.", path = to.display()), &left]), &[(tr("Show the folder"), "notes-folder")]);
        self.say(tr("Your notes are moved"));
        self.notes.clear();
        self.read_notes();
        self.after.push(After::Keep);
    }
    /// Two devices wrote the same note. Both versions are there, so say so beside the note.
    pub fn tell_twin(&mut self) {
        let d = self.doc();
        let (id, Some(p)) = (d.id, d.path.clone()) else { return };
        if self.compare.is_some() || !store::in_notes(&p) { return; }
        let Some(o) = self.notes.iter().map(|n| &n.path).find(|o| twin(o).is_some_and(|b| find::same(&b, &p)) && !self.twins.contains(*o)).cloned() else { return };
        self.twins.insert(o);
        self.tell("twin", id, false, tr("Another device changed this note at the same time. Its version is kept beside this one."), &[(tr("Compare them"), "twin"), (tr("Delete the other"), "twin-drop")]);
    }
    pub fn twin_of_this(&self) -> Option<PathBuf> { let p = self.doc().path.as_ref()?; self.notes.iter().map(|n| &n.path).find(|o| twin(o).is_some_and(|b| find::same(&b, p)) && o.exists()).cloned() }
    /// Shows the notes with these words.
    pub fn show_search(&mut self, q: &str) { (self.set.side, self.set.panel, self.focus) = (true, 0, Focus::Side); self.fields[Focus::Side as usize].set(q); self.side_asked(); }
}

// ---- for other programs ----

/// Notes with every one of these words, as JSON: those with the words in the title first, then the newest.
pub fn search(notes: &[Note], q: &str, text: impl Fn(&Path) -> String) -> String {
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(|w| w.into()).collect();
    if words.is_empty() { return "[]".into(); }
    let mut v = vec![];
    for n in notes {
        let title = n.title.to_lowercase();
        let lock = store::secret(&n.path);
        let all = if lock { String::new() } else { text(&n.path) };
        let low = all.to_lowercase();
        if !words.iter().all(|w| title.contains(w) || low.contains(w)) { continue; }
        // The line that the words are in, or the first one.
        let line = all.lines().enumerate().skip(1).find(|l| { let l = l.1.to_lowercase(); words.iter().any(|w| l.contains(w)) });
        let about: String = line.map_or(n.line.clone(), |l| crate::md::plain(l.1)).chars().take(160).collect();
        v.push((!words.iter().all(|w| title.contains(w)), format!("{{\"title\":{},\"text\":{},\"path\":{},\"line\":{},\"locked\":{lock}}}", json(&n.title), json(&about), json(&n.path.to_string_lossy()), line.map_or(1, |l| l.0 + 1))));
    }
    v.sort_by_key(|v| v.0);
    format!("[{}]", v.into_iter().take(50).map(|v| v.1).collect::<Vec<_>>().join(","))
}
fn json(s: &str) -> String { let mut o = String::from("\""); for c in s.chars() { match c { '"' | '\\' => { o.push('\\'); o.push(c); } c if (c as u32) < 32 => o += &format!("\\u{:04x}", c as u32), c => o.push(c) } } o + "\"" }
/// Writes the answer where the program that asked can read it.
pub fn print(q: &str) {
    use std::io::{Read, Write};
    let t = search(&store::notes(&[]), q, |p| { let mut b = vec![]; let _ = crate::enc::share(p).and_then(|f| f.take(1 << 20).read_to_end(&mut b)); crate::enc::read(&b, None).buf.all() });
    let _ = writeln!(std::io::stdout(), "{t}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_move_and_nothing_is_lost() {
        let t = std::env::temp_dir().join(format!("zakki-move-{}", std::process::id()));
        let (a, b) = (t.join("a"), t.join("b"));
        let put = |p: PathBuf, s: &str| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); };
        let get = |p: &str| fs::read_to_string(b.join(p)).unwrap_or_default();
        put(a.join("One.md"), "mine"); put(a.join("Same.md"), "same"); put(a.join("Pictures/x.png"), "pic"); put(a.join("日本.md"), "go");
        put(b.join("one.md"), "theirs"); put(b.join("Same.md"), "same");
        let mut m = Map::new();
        bring(&a, &b, &mut m).unwrap();
        assert_eq!([get("One.md"), get("One 2.md"), get("Same.md"), get("Pictures/x.png"), get("日本.md")], ["theirs", "mine", "same", "pic", "go"]);
        assert!(!b.join("Same 2.md").exists() && m.len() == 4);
        // Written while it was being copied.
        put(a.join("One.md"), "mine, and more"); put(a.join("New.md"), "new");
        bring(&a, &b, &mut m).unwrap();
        assert_eq!([get("One.md"), get("One 2.md"), get("New.md")], ["theirs", "mine, and more", "new"]);
        assert_eq!(fs::read_to_string(a.join("One.md")).unwrap(), "mine, and more");
        // Which folder a choice means.
        assert_eq!(inside(&b), b);
        put(t.join("c/photo.jpg"), ""); put(t.join("c/bill.pdf"), ""); put(t.join("c/x.md"), "");
        assert_eq!(inside(&t.join("c")), t.join("c").join("Zakki"));
        assert!(within(Path::new("C:\\A\\b"), Path::new("c:\\a")) && !within(Path::new("C:\\ab"), Path::new("C:\\a")));
        let _ = fs::remove_dir_all(t);
    }
    #[test]
    fn other_versions() {
        let f = |s: &str| twin(Path::new(s)).map(|p| p.to_string_lossy().replace('/', "\\"));
        assert_eq!(f("n/Trip.sync-conflict-20261207-081500-ABCDEFG.md").as_deref(), Some("n\\Trip.md"));
        assert_eq!(f("Trip (Aya's conflicted copy 2026-12-07).md").as_deref(), Some("Trip.md"));
        assert_eq!(f("Trip.md"), None);
        assert_eq!(f("Trip (2026).md"), None);
    }
    #[test]
    fn answers_other_programs() {
        let n = |t: &str, p: &str| Note { path: p.into(), title: t.into(), line: "first".into(), when: SystemTime::now(), scan: Default::default() };
        let v = [n("Trip", "C:\\n\\Trip.md"), n("Tea \"list\"", "C:\\n\\Tea.md"), n("Tea keys", "C:\\n\\Tea keys.zlock")];
        let s = search(&v, "TEA", |p| if p.ends_with("Trip.md") { "# Trip\nfirst\n- buy **green** tea\n".into() } else { "Tea \"list\"\n".into() });
        assert_eq!(s, r#"[{"title":"Tea \"list\"","text":"first","path":"C:\\n\\Tea.md","line":1,"locked":false},{"title":"Tea keys","text":"first","path":"C:\\n\\Tea keys.zlock","line":1,"locked":true},{"title":"Trip","text":"buy green tea","path":"C:\\n\\Trip.md","line":3,"locked":false}]"#);
        assert_eq!(search(&v, "  ", |_| String::new()), "[]");
        assert_eq!(search(&v, "tea nowhere", |_| String::new()), "[]");
    }
}
