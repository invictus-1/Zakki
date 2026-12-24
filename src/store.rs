//! What Zakki remembers: settings, every tab with its unsaved text, and the folder of notes.
use crate::words::{tr, Lang};
use crate::{doc::{Doc, Sel}, enc::{self, Enc, Eol}, find, lang::{self, LANGS}, md, os, problem_list::Problem, problems::Detail, theme, trouble, view::Paper};
use std::{collections::{BTreeSet, HashMap}, fs, io::{self, Read}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::SystemTime};
/// The settings file was there at the last load, but couldn't be read.
static UNREAD: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub struct Set {
    /** Goes along with light and dark in Windows, with a theme for each. */ pub follow: bool, pub day: usize, pub night: usize, /** The answer to a sum is offered. */ pub sums: bool, /** The line being written stays in the middle. */ pub middle: bool, /** Bold and italic words in notes have colours. */ pub tint: bool, /** How wide the side panel is. */ pub side_w: f32, /** The small bar over notes and text. */ pub bar: bool, /** Asks before something unsaved is closed. */ pub ask: bool, /** Text files that show their bold words. */ pub styled: Vec<PathBuf>, /** What a link leads to shows under the mouse. */ pub peek: bool, /** The colour of highlights. */ pub hue: u8, /** A backup once a week, where to, and the day of the last one. */ pub backup: bool, pub backup_to: Option<PathBuf>, pub backed: i64,
    /** None: the one that Windows speaks. */ pub lang: Option<Lang>, pub theme: usize, pub paper: Paper, pub size: f32, pub note_size: f32, pub wrap: bool, pub numbers: bool, pub map: bool, pub marks: bool, pub side: bool, pub panel: u8,
    pub insert: bool, pub tidy: bool, pub detect: bool, pub quick: bool, pub back: bool, pub words: bool, pub pairs: bool, pub hints: bool, pub spell: bool, /** Tabs in a list at the side, not on top. */ pub tabs_side: bool, /** Earlier versions of files are kept. */ pub past: bool, /** Before a password is pasted into a note. */ pub warn: bool, /** Marks for what changed since the last commit. */ pub git: bool, /** Table files with their columns lined up. */ pub sheet: bool, /** Colours beside their codes. */ pub swatch: bool, /** Text files look like notes. */ pub soft: bool, /** Text files for which that was chosen by hand. */ pub as_note: Vec<(PathBuf, bool)>,
    pub look: bool, pub by_itself: bool, pub looked: u64, pub spaces: bool, pub tab: usize,
    pub npp: bool, pub keys: Vec<(String, String)>, pub recent: Vec<PathBuf>, pub pins: Vec<PathBuf>, pub folder: Option<PathBuf>, /** Folders beside the first one. */ pub more: Vec<PathBuf>,
    /** What runs a file of each language. */ pub runs: Vec<(String, String)>, /** Notepad++'s tabs were offered. */ pub offered: bool, pub rect: Option<[i32; 4]>, pub max: bool, pub top: bool, pub sign: (String, String),
}
/// How wide the side panel is at first, at least and at most.
pub const SIDE_W: f32 = 232.0;
pub const SIDE_LEAST: f32 = 176.0;
pub const SIDE_MOST: f32 = 640.0;
impl Default for Set { fn default() -> Set { Set { follow: false, day: 1, night: 0, sums: true, middle: false, tint: true, side_w: SIDE_W, bar: true, ask: true, styled: vec![], peek: true, hue: 0, backup: false, backup_to: None, backed: 0, lang: None, theme: 0, paper: Paper::Ruled, size: 14.0, note_size: 16.0, wrap: false, numbers: true, map: true, marks: false, side: true, panel: 0, insert: false, tidy: true, detect: true, quick: true, back: true, words: true, pairs: true, hints: true, spell: true, tabs_side: false, past: true, warn: true, git: true, sheet: true, swatch: true, soft: true, as_note: vec![], look: true, by_itself: true, looked: 0, spaces: true, tab: 4, npp: false, keys: vec![], recent: vec![], pins: vec![], folder: None, more: vec![], runs: vec![], offered: false, rect: None, max: false, top: false, sign: Default::default() } } }
/// Each failed load gets its own recovery file, including when the first
/// backup is busy. Only return success once all its bytes are on disk. One that couldn't be written whole goes again,
/// so a full disk doesn't leave a new half file at every save.
fn save_unread(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    for n in 1..=1000 {
        let name = if n == 1 { "settings (unread).txt".into() } else { format!("settings (unread {n}).txt") };
        match fs::File::create_new(dir.join(&name)) {
            Ok(mut out) => {
                let done = out.write_all(bytes).and_then(|_| out.sync_all());
                if done.is_err() { drop(out); let _ = fs::remove_file(dir.join(&name)); }
                return done;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[test]
fn round_two_repeated_unread_settings_keep_both_copies() {
    let dir = os::home().join("old-settings");
    fs::create_dir(&dir).unwrap();
    save_unread(&dir, b"first").unwrap();
    save_unread(&dir, b"second").unwrap();
    assert_eq!(fs::read(dir.join("settings (unread).txt")).unwrap(), b"first");
    assert_eq!(fs::read(dir.join("settings (unread 2).txt")).unwrap(), b"second");
}

impl Set {
    fn file() -> PathBuf { os::home().join("settings.txt") }
    /// At the very first start the theme follows Windows: light, dark or high contrast.
    /// Another program may hold the file for a moment. One that still can't be read is not written over: see `save`.
    pub fn load() -> Set {
        theme::load();
        let mut r = fs::read_to_string(Set::file());
        for _ in 0..8 { if !matches!(&r, Err(e) if e.kind() != io::ErrorKind::NotFound && e.kind() != io::ErrorKind::InvalidData) { break; } std::thread::sleep(std::time::Duration::from_millis(40)); r = fs::read_to_string(Set::file()); }
        // Zeros, as a power cut can leave them, are no settings.
        if r.as_ref().is_ok_and(|t| t.contains('\0')) { r = Err(io::ErrorKind::InvalidData.into()); }
        match r {
            Ok(t) => { UNREAD.store(false, Relaxed); let mut s = Set::read(&t); s.theme = s.suits(); s }
            Err(e) => { let lost = e.kind() != io::ErrorKind::NotFound; UNREAD.store(lost, Relaxed); if lost { trouble::note(Problem::SettingsRead, &e); } Set { theme: theme::by_id(os::looks()).unwrap_or(0), ..Set::default() } }
        }
    }
    /// Only the language that was chosen, for the parts of Zakki that need no other setting.
    pub fn spoken() -> Option<Lang> { fs::read_to_string(Set::file()).ok()?.lines().filter_map(|l| l.strip_prefix("lang=")).next_back().and_then(Lang::from_tag) }
    /// The settings file was there but couldn't be read at the last load.
    pub fn unread() -> bool { UNREAD.load(Relaxed) }
    pub fn read(text: &str) -> Set {
        let mut s = Set::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let on = v == "1";
            match k {
                "lang" => s.lang = Lang::from_tag(v), "theme" => s.theme = theme::by_id(v).unwrap_or(0), "follow" => s.follow = on, "day" => s.day = theme::by_id(v).unwrap_or(1), "night" => s.night = theme::by_id(v).unwrap_or(0), "sums" => s.sums = on, "middle" => s.middle = on, "tint" => s.tint = on, "bar" => s.bar = on, "ask" => s.ask = on, "styled" => s.styled.push(v.into()), "peek" => s.peek = on, "hue" => s.hue = v.parse().unwrap_or(0).min(4), "backup" => s.backup = on, "backup_to" => s.backup_to = Some(PathBuf::from(v)).filter(|p| p.is_absolute()), "backed" => s.backed = v.parse().unwrap_or(0), "side_w" => s.side_w = v.parse().ok().filter(|w: &f32| w.is_finite()).unwrap_or(SIDE_W).clamp(SIDE_LEAST, SIDE_MOST),
                "paper" => s.paper = match v { "plain" => Paper::Plain, "grid" => Paper::Grid, _ => Paper::Ruled },
                "size" => s.size = v.parse().unwrap_or(14.0f32).clamp(8.0, 40.0), "note_size" => s.note_size = v.parse().unwrap_or(16.0f32).clamp(8.0, 40.0),
                "wrap" => s.wrap = on, "numbers" => s.numbers = on, "map" => s.map = on, "marks" => s.marks = on, "side" => s.side = on, "panel" => s.panel = v.parse().unwrap_or(0).min(5),
                "insert" => s.insert = on, "tidy" => s.tidy = on, "detect" => s.detect = on, "quick" => s.quick = on, "back" => s.back = on, "words" => s.words = on, "pairs" => s.pairs = on, "hints" => s.hints = on, "spell" => s.spell = on, "tabs_side" => s.tabs_side = on, "past" => s.past = on, "warn" => s.warn = on, "git" => s.git = on, "sheet" => s.sheet = on, "swatch" => s.swatch = on, "soft" => s.soft = on, "as_note" => s.as_note.push((v.into(), true)), "as_code" => s.as_note.push((v.into(), false)),
                "look" => s.look = on, "by_itself" => s.by_itself = on, "looked" => s.looked = v.parse().unwrap_or(0), "spaces" => s.spaces = on, "tab" => s.tab = v.parse().unwrap_or(4).clamp(1, 16),
                "npp" => s.npp = on, "offered" => s.offered = on, "max" => s.max = on, "top" => s.top = on,
                "recent" => s.recent.push(v.into()), "pin" => s.pins.push(v.into()), "folder" => s.folder = Some(v.into()), "more" => s.more.push(v.into()),
                "sign_path" => s.sign.0 = v.into(), "sign_tag" => s.sign.1 = v.into(),
                "rect" => { let n: Vec<i32> = v.split(',').filter_map(|n| n.parse().ok()).collect(); s.rect = n.try_into().ok(); }
                _ => if let Some(id) = k.strip_prefix("key.") { s.keys.push((id.into(), v.into())); } else if let Some(id) = k.strip_prefix("run.") { s.runs.push((id.into(), v.into())); }
            }
        }
        s
    }
    pub fn text(&self) -> String {
        let b = |v: bool| v as u8;
        let mut o = format!("theme={}\npaper={}\nsize={}\nnote_size={}\nwrap={}\nnumbers={}\nmap={}\nmarks={}\nside={}\npanel={}\ninsert={}\ntidy={}\ndetect={}\nquick={}\nback={}\nwords={}\nlook={}\nby_itself={}\nlooked={}\nspaces={}\ntab={}\nnpp={}\nmax={}\ntop={}\n",
            theme::of(self.theme).0.id, match self.paper { Paper::Plain => "plain", Paper::Ruled => "ruled", Paper::Grid => "grid" }, self.size, self.note_size, b(self.wrap), b(self.numbers), b(self.map), b(self.marks), b(self.side), self.panel, b(self.insert), b(self.tidy), b(self.detect), b(self.quick), b(self.back), b(self.words), b(self.look), b(self.by_itself), self.looked, b(self.spaces), self.tab, b(self.npp), b(self.max), b(self.top));
        if let Some(r) = self.rect { o += &format!("rect={},{},{},{}\n", r[0], r[1], r[2], r[3]); }
        if let Some(l) = self.lang { o += &format!("lang={}\n", l.tag()); }
        if let Some(f) = &self.folder { o += &format!("folder={}\n", f.display()); }
        for (k, v) in &self.keys { o += &format!("key.{k}={v}\n"); }
        o += &format!("follow={}\nday={}\nnight={}\nsums={}\nmiddle={}\ntint={}\nside_w={}\nbar={}\nask={}\n", b(self.follow), theme::of(self.day).0.id, theme::of(self.night).0.id, b(self.sums), b(self.middle), b(self.tint), self.side_w.round(), b(self.bar), b(self.ask));
        o += &format!("peek={}\nhue={}\nbackup={}\nbacked={}\n", b(self.peek), self.hue, b(self.backup), self.backed);
        if let Some(p) = &self.backup_to { o += &format!("backup_to={}\n", p.display()); }
        o += &format!("soft={}\n", b(self.soft));
        for (p, n) in &self.as_note { o += &format!("{}={}\n", if *n { "as_note" } else { "as_code" }, p.display()); }
        for p in &self.styled { o += &format!("styled={}\n", p.display()); }
        o += &format!("pairs={}\nhints={}\nspell={}\ntabs_side={}\npast={}\nwarn={}\ngit={}\nsheet={}\nswatch={}\n", b(self.pairs), b(self.hints), b(self.spell), b(self.tabs_side), b(self.past), b(self.warn), b(self.git), b(self.sheet), b(self.swatch));
        for p in &self.more { o += &format!("more={}\n", p.display()); }
        if self.offered { o += "offered=1\n"; }
        for (k, v) in &self.runs { o += &format!("run.{k}={v}\n"); }
        for p in &self.recent { o += &format!("recent={}\n", p.display()); }
        for p in &self.pins { o += &format!("pin={}\n", p.display()); }
        o
    }
    pub fn save(&self) {
        // Settings that couldn't be read are kept aside before they are written over, or left alone while they still can't be read.
        if UNREAD.load(Relaxed) {
            match fs::read(Set::file()) {
                Ok(b) => { if let Err(e) = save_unread(os::home(), &b) { return trouble::note(Problem::SettingsSave, &e); } }
                Err(e) if e.kind() != io::ErrorKind::NotFound => return trouble::note(Problem::SettingsSave, &e),
                Err(_) => {}
            }
            UNREAD.store(false, Relaxed);
        }
        let t = self.text();
        if let Err(e) = os::write(&Set::file(), true, |w| w.write_all(t.as_bytes())) { trouble::note(Problem::SettingsSave, &e); }
    }
}

// ---- files ----

pub fn disk(p: &Path) -> Option<(SystemTime, u64)> { let m = fs::metadata(p).ok()?; Some((m.modified().ok()?, m.len())) }
/// A note of the person's: not a template.
pub fn in_notes(p: &Path) -> bool { p.starts_with(os::notes()) && !p.starts_with(crate::notes::templates_dir()) }
/// A note locked with a password.
pub fn secret(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zlock")) }
/// Nothing of a locked note's text may stay with the tabs.
pub fn forget(id: u64) { let _ = fs::remove_file(kept(id)); let _ = fs::remove_file(steps(id)); }
fn first(d: &Doc) -> String { d.buf.slice(0..d.buf.floor(400.min(d.buf.line_end(0)))) }

/// Opens a file as a document. Its name decides the language first, its first line second, its contents last.
pub fn open(p: &Path, force: Option<Enc>) -> io::Result<Doc> {
    let disk = disk(p);
    if secret(p) { fs::metadata(p)?; let mut d = Doc::new(""); d.path = Some(p.into()); crate::lock::closed(&mut d, p); return Ok(d); }
    let o = enc::open(p, force)?;
    let mut d = Doc::new("");
    (d.buf, d.enc, d.eol, d.disk) = (o.buf, o.enc, o.eol, disk);
    d.name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    d.path = Some(p.into());
    d.take(o.hex, o.lossy);
    d.auto = false;
    if o.hex { return Ok(d); }
    match lang::by_file(&d.name, &first(&d)) {
        Some(l) => d.lang = l,
        None => { let n = d.buf.floor(20_000.min(d.buf.len())); match lang::detect(&d.buf.slice(0..n)) { Some(l) => { d.lang = l; d.detected = true; } None => d.lang = lang::TEXT } }
    }
    d.guess_indent();
    Ok(d)
}
pub enum Wrong { /** This character does not fit the file's encoding. */ Char(char), Io(io::Error) }
/// The bytes that a file would get, for a document that is not huge.
pub fn bytes(d: &Doc) -> Option<Vec<u8>> { if d.part { return None; } if let Some(k) = &d.key { return crate::lock::seal(k, &d.buf.all()); } if d.hex { return Some(d.buf.all().lines().flat_map(enc::hex_bytes).collect()); } d.enc.encode(&if d.eol == Eol::Cr { d.buf.all().replace('\n', "\r") } else { d.buf.all() }).ok() }
/// The file of an open tab couldn't be read. One that is gone, with or without its folder, is no problem.
pub fn unread(e: &io::Error) { if e.kind() != io::ErrorKind::NotFound { trouble::note(Problem::Open, e); } }
/// Writes a document to its file, in its own encoding.
pub fn save(d: &mut Doc, p: &Path) -> Result<(), Wrong> {
    let r = put(d, p);
    // The same for every kind of file. One that is only shown was never tried.
    if let (Err(Wrong::Io(e)), false) = (&r, d.part) { trouble::note(Problem::Save, e); }
    r
}
fn put(d: &mut Doc, p: &Path) -> Result<(), Wrong> {
    if d.part { return Err(Wrong::Io(io::ErrorKind::Unsupported.into())); }
    // In UTF-16 a letter takes two bytes, so fewer letters are still as long.
    if d.key.is_none() && !d.hex { crate::past::before(p, Some(d.buf.len() as u64 * if d.enc.name().contains("16") { 2 } else { 1 })); }
    // A locked file is only written over by the one who could read what is in it now.
    if let Some(k) = &d.key { match crate::lock::now(p, k) { Ok(_) => {} Err(e) if e.kind() == io::ErrorKind::NotFound => {} Err(e) => return Err(Wrong::Io(e)) } }
    if d.hex || d.key.is_some() { let Some(b) = bytes(d) else { return Err(Wrong::Io(io::ErrorKind::Other.into())) }; os::write(p, true, |w| w.write_all(&b)).map_err(Wrong::Io)?; d.disk = disk(p); d.gone = false; d.set_saved(); return Ok(()); }
    // Find out first whether everything fits.
    let mut bad = None;
    if d.enc.e != encoding_rs::UTF_8 { d.buf.each(0..d.buf.len(), |s| if bad.is_none() { bad = d.enc.encode(s).err(); }); }
    if let Some(c) = bad { return Err(Wrong::Char(c)); }
    if let Some(dir) = p.parent() { let _ = fs::create_dir_all(dir); }
    let (enc, buf) = (d.enc, d.buf.clone());
    if buf.broken() { return Err(Wrong::Io(io::ErrorKind::UnexpectedEof.into())); }
    os::write(p, true, |w| {
        let mut e = Ok(());
        let mark = enc.encode("").unwrap_or_default();
        w.write_all(&mark)?;
        let old_mac = d.eol == Eol::Cr;
        buf.each(0..buf.len(), |s| if e.is_ok() { e = if enc.e == encoding_rs::UTF_8 && !old_mac { w.write_all(s.as_bytes()) } else { let t = if old_mac { std::borrow::Cow::Owned(s.replace('\n', "\r")) } else { s.into() }; w.write_all(&Enc { bom: false, ..enc }.encode(&t).unwrap_or_default()) }; });
        e?;
        // A big file is read as it is written. If a page could not be read, the old file must stay.
        if buf.broken() { return Err(io::ErrorKind::UnexpectedEof.into()); }
        Ok(())
    }).map_err(Wrong::Io)?;
    // It was written into the same file, so the pages are in other places now.
    if buf.broken() { if let Ok(o) = enc::open(p, Some(enc)) { if o.buf.len() == d.buf.len() { d.buf = o.buf; } } }
    d.disk = disk(p);
    d.gone = false;
    d.set_saved();
    Ok(())
}
/// A name that Windows allows, made from a note's first line.
pub fn file_name(title: &str) -> String {
    let t: String = title.chars().map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() || enc::hidden(c) { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().take(60).collect();
    let t = t.trim_matches(['.', ' ']).to_string();
    let stem = t.split('.').next().unwrap_or("").trim().to_uppercase();
    let dev = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit());
    if t.is_empty() { "Note".into() } else if dev { format!("{t} note") } else { t }
}
/// Where a note with this title goes. `now` is its file, which may keep its name.
pub fn note_path(title: &str, now: Option<&Path>) -> PathBuf {
    let n = file_name(title);
    // A note in a folder of its own stays there.
    let dir = now.and_then(Path::parent).unwrap_or(os::notes());
    (1..).map(|i| dir.join(if i == 1 { format!("{n}.md") } else { format!("{n} {i}.md") })).find(|p| now.is_some_and(|q| find::same(p, q)) || !p.exists()).unwrap()
}

// ---- the session ----

fn tabs() -> PathBuf { let d = os::home().join("tabs"); let _ = fs::create_dir_all(&d); d }
fn kept(id: u64) -> PathBuf { tabs().join(format!("{id}.txt")) }
fn steps(id: u64) -> PathBuf { tabs().join(format!("{id}.undo")) }
/// A document as one line. Its text is in a file of its own, if it is not simply the file on the disk.
pub fn pack(d: &Doc, own: bool) -> String {
    let b = |v: bool| if v { "1" } else { "0" }.to_string();
    let m = d.main();
    // Words from a locked note are not for the list of tabs.
    let paints = if d.key.is_some() { &[][..] } else { &d.paints[..] };
    let t = d.disk.and_then(|t| t.0.duration_since(SystemTime::UNIX_EPOCH).ok().map(|s| format!("{}.{}.{}", s.as_secs(), s.subsec_nanos(), t.1))).unwrap_or_default();
    [d.id.to_string(), d.path.as_ref().map_or(String::new(), |p| p.to_string_lossy().into_owned()), d.name.replace(['\t', '\r', '\n'], " "), LANGS[d.lang].id.into(), b(d.detected), b(d.auto), b(d.pinned), b(d.own_name), d.enc.key(), d.eol.name().into(), m.a.to_string(), m.h.to_string(), d.top.to_string(), d.off.to_string(), b(d.dirty()), b(own), d.tab.to_string(), b(d.spaces), d.marks.iter().take(500).map(|m| m.to_string()).collect::<Vec<_>>().join(","), t, b(d.hex), b(d.ro), d.color.to_string(), paints.iter().map(|p| format!("{}{}", p.1, p.0)).collect::<Vec<_>>().join("\u{1f}")].join("\t")
}
/// The document again, still without its text.
pub fn unpack(l: &str) -> Option<(Doc, bool)> {
    let f: Vec<&str> = l.split('\t').collect();
    if f.len() < 20 { return None; }
    let on = |i: usize| f[i] == "1";
    let n = |i: usize| f[i].parse::<usize>().unwrap_or(0);
    let mut d = Doc::new("");
    d.id = f[0].parse().ok()?;
    d.path = (!f[1].is_empty()).then(|| f[1].into());
    d.name = f[2].into();
    d.lang = lang::by_id(f[3]);
    (d.detected, d.auto, d.pinned, d.own_name) = (on(4), on(5), on(6), on(7));
    d.enc = Enc::by_name(f[8]);
    d.eol = match f[9] { "LF" => Eol::Lf, "CR" => Eol::Cr, _ => Eol::Crlf };
    d.sels = vec![Sel::new(n(10), n(11))];
    d.top = n(12);
    d.off = f[13].parse().unwrap_or(0.0);
    if on(14) { d.set_dirty(); }
    d.tab = n(16).clamp(1, 16);
    d.spaces = on(17);
    d.marks = f[18].split(',').filter_map(|m| m.parse().ok()).collect::<BTreeSet<_>>();
    let t: Vec<u64> = f[19].split('.').filter_map(|n| n.parse().ok()).collect();
    if t.len() == 3 { d.disk = SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::new(t[0], t[1] as u32 % 1_000_000_000)).map(|at| (at, t[2])); }
    d.hex = f.get(20) == Some(&"1");
    d.ro = f.get(21) == Some(&"1");
    d.color = f.get(22).and_then(|c| c.parse().ok()).unwrap_or(0);
    d.paints = f.get(23).map_or(vec![], |p| p.split('\u{1f}').filter_map(|w| Some((w.get(1..).filter(|w| !w.is_empty())?.to_string(), w[..1].parse().ok()?))).collect());
    Some((d, on(15)))
}
/// Reads a file once more the way it was read before. If that encoding does not fit it now, the file says what it is.
pub fn again(p: &Path, enc: Option<Enc>, hex: bool) -> io::Result<enc::Opened> { if hex { return enc::open_hex(p); } if disk(p).is_some_and(|d| d.1 <= enc::BIG) { if let (Some(e), Ok(b)) = (enc, fs::read(p)) { if !b.is_empty() && enc::outgrew(e, &b) { return enc::open(p, None); } } } let o = enc::open(p, enc)?; if o.lossy && enc.is_some() && !o.hex { enc::open(p, None) } else { Ok(o) } }
/// The text kept for a tab. Another program may have it for a moment.
pub fn kept_text(id: u64) -> io::Result<String> {
    let mut r = fs::read_to_string(kept(id));
    for _ in 0..8 { if !matches!(&r, Err(e) if !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData)) { break; } std::thread::sleep(std::time::Duration::from_millis(40)); r = fs::read_to_string(kept(id)); }
    r
}
/// Gives a document from the session its text. False if there is none to be found any more, or if it can't be read now: then
/// the document is only shown, with `part`, so that nothing is ever written from it.
pub fn wake(d: &mut Doc, own: bool) -> bool {
    if let Some(p) = d.path.clone().filter(|p| secret(p)) { crate::lock::closed(d, &p); d.set_saved(); d.rev += 1; d.kept = d.rev; d.gone = d.disk.is_none(); return !d.gone; }
    let dirty = d.dirty();
    let text = match own.then(|| kept_text(d.id)) {
        Some(Ok(t)) => Some(t),
        // What was written is still there. The file must not take its place.
        Some(Err(e)) if e.kind() != io::ErrorKind::NotFound => { trouble::note(Problem::Open, &e); (d.locked, d.part) = (true, true); return false; }
        _ => None,
    };
    match text {
        Some(t) => { d.buf = crate::buf::Buf::new(&t); d.take(d.hex, false); }
        None => {
            let Some(p) = d.path.clone() else { return false };
            let o = match again(&p, Some(d.enc).filter(|_| !dirty), d.hex) { Ok(o) => o, Err(e) => {
                unread(&e);
                // Without its old date, a file that comes back is seen as another one, and never written over unasked.
                if e.kind() == io::ErrorKind::NotFound { (d.gone, d.disk) = (true, None); } else { (d.locked, d.part) = (true, true); }
                return false
            } };
            // The file itself is the text now.
            (d.buf, d.disk, d.enc, d.eol) = (o.buf, disk(&p), o.enc, o.eol);
            d.take(o.hex, o.lossy);
            d.set_saved();
        }
    }
    let n = d.buf.len();
    for s in &mut d.sels { s.a = d.buf.floor(s.a.min(n)); s.h = d.buf.floor(s.h.min(n)); }
    let lines = d.buf.lines();
    d.marks.retain(|m| *m < lines);
    d.top = d.top.min(lines - 1);
    if let Ok(b) = fs::read(steps(d.id)) { d.unpack(&b); }
    d.rev += 1;
    d.kept = d.rev;
    true
}
/// Writes down the text of a document that is not simply its file. False if it is too big for that.
pub fn keep(d: &Doc) -> bool {
    if d.key.is_some() || d.shut { return false; }
    let small = d.buf.len() as u64 <= enc::BIG;
    if small { let b = d.buf.clone(); if let Err(e) = os::write(&kept(d.id), true, |w| { let mut e = Ok(()); b.each(0..b.len(), |s| if e.is_ok() { e = w.write_all(s.as_bytes()); }); e }) { trouble::note(Problem::Keep, &e); return false; } }
    small
}
pub fn keep_steps(d: &Doc) { if d.key.is_some() || d.shut { return forget(d.id); } let b = d.pack(); if b.len() > 8 { let _ = fs::write(steps(d.id), b); } else { let _ = fs::remove_file(steps(d.id)); } }
pub fn has_text(id: u64) -> bool { kept(id).is_file() }
fn extras() -> Vec<(PathBuf, u32)> { fs::read_dir(os::home()).into_iter().flatten().flatten().filter_map(|f| { let n = f.file_name().to_string_lossy().into_owned(); Some((f.path(), n.strip_prefix("extra-")?.strip_suffix(".txt")?.parse().ok()?)) }).collect() }
static HURT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// What second windows left behind, and is in this window's tabs now. It goes once they are written down.
static MERGED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]);
/// Every text that is kept for a tab, the newest first.
fn texts() -> Vec<(SystemTime, u64)> {
    let mut v: Vec<(SystemTime, u64)> = fs::read_dir(tabs()).into_iter().flatten().flatten().filter_map(|f| { let m = f.metadata().ok().filter(|m| m.len() > 0)?; Some((m.modified().ok()?, f.file_name().to_string_lossy().strip_suffix(".txt")?.parse().ok()?)) }).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v
}
/// A list of tabs as it was written. Another program may have it for a moment, or be swapping it for a new one.
fn read_list(f: &Path, wait: bool) -> io::Result<Vec<u8>> {
    for _ in 0..if wait { 8 } else { 0 } { if let Ok(b) = fs::read(f) { return Ok(b); } std::thread::sleep(std::time::Duration::from_millis(40)); }
    fs::read(f)
}
/// The tab that a line of the list stands for.
fn line_id(l: &str) -> Option<u64> { let v = l.strip_prefix("tab\t").or_else(|| l.strip_prefix("closed\t"))?; Some(unpack(v)?.0.id) }
/// The lines of a list that are whole, and whether all of them are. A power cut can leave zeros or only a part.
fn whole(b: &[u8]) -> (Vec<&str>, bool) {
    let mut fine = b.ends_with(b"\n");
    let mut seen = std::collections::HashSet::new();
    let mut current = false;
    let v: Vec<&str> = b.split(|c| *c == b'\n').filter_map(|l| {
        // If the word "tab" itself was damaged, look for older texts too.
        let l = std::str::from_utf8(l).ok().filter(|l| !l.split('\t').take(20).any(|f| f.contains('\0')) && match l.split_once('\t') {
            Some(("tab" | "closed", _)) => line_id(l).is_some_and(|id| seen.insert(id)),
            Some(("cur", n)) => n.parse::<usize>().is_ok() && !std::mem::replace(&mut current, true),
            Some(("split", _)) => true,
            _ => l.is_empty(),
        });
        fine &= l.is_some();
        l.filter(|l| !l.is_empty())
    }).collect();
    fine &= v.iter().any(|l| l.starts_with("cur\t"));
    (v, fine)
}
/// The last session, with what second windows left behind.
/// Save orphaned texts outside the tab cache. Keep the old tab fallback if the copy fails.
pub fn session() -> String {
    let f = os::home().join("session.txt");
    let kept = texts();
    let read = read_list(&f, !kept.is_empty() || f.exists());
    // Gone is only normal while there are no texts.
    let gone = read.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::NotFound);
    let mut hurt = read.as_ref().err().filter(|_| !gone).map(Detail::from);
    let mut t: Vec<String> = vec![];
    if let Ok(b) = &read {
        let (v, fine) = whole(b);
        if !fine { hurt = Some(Detail::None); let _ = fs::copy(&f, os::home().join("session-damaged.txt")); }
        t = v.into_iter().map(String::from).collect();
    }
    let mut known: std::collections::HashSet<u64> = t.iter().filter_map(|l| line_id(l)).collect();
    let mut merged = vec![];
    for (p, pid) in extras() {
        // Asked before the list is read: what a window writes while it closes is read too.
        let open = os::alive_here(pid);
        let Ok(b) = read_list(&p, true) else { if !open { hurt = hurt.or(Some(Detail::None)); } continue };
        let (v, fine) = whole(&b);
        // A window that is open has its texts itself.
        if open { known.extend(v.iter().filter_map(|l| line_id(l))); continue; }
        if !fine { hurt = hurt.or(Some(Detail::None)); }
        for l in v { if line_id(l).is_some_and(|i| known.insert(i)) { t.push(l.into()); } }
        merged.push(p);
    }
    *MERGED.lock().unwrap() = merged;
    // The list is always written after the texts. One that is newer than the list never got into it.
    let when = fs::metadata(&f).and_then(|m| m.modified()).ok();
    let lost: Vec<u64> = kept.into_iter().filter(|(at, id)| !known.contains(id) && (gone || hurt.is_some() || when.is_some_and(|w| *at > w))).map(|x| x.1).collect();
    if hurt.is_some() || !lost.is_empty() { HURT.store(true, std::sync::atomic::Ordering::Relaxed); trouble::note(Problem::TabsDamaged, hurt.unwrap_or(Detail::None)); }
    if !lost.is_empty() && !t.iter().any(|l| l.starts_with("cur\t")) || read.is_err() && !gone { t.insert(0, "cur\t0".into()); }
    for id in lost {
        if protect_draft(id).is_ok() { continue; }
        let mut d = Doc::new(""); (d.id, d.name, d.lang, d.auto) = (id, found_name(id), lang::TEXT, false); d.set_dirty(); t.push(format!("tab\t{}", pack(&d, true))); }
    t.iter().map(|l| format!("{l}\n")).collect()
}
/// Copies of orphaned drafts have their own directory outside tabs and past.
/// A second start after a crash recognizes the same bytes by their digest.
static FOUND: AtomicBool = AtomicBool::new(false);
pub fn new_drafts() -> bool { FOUND.swap(false, Relaxed) }
fn recovered_dir() -> PathBuf { os::home().join("recovered") }
fn ordinary(p: &Path, folder: bool) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 == 0 &&
        if folder { m.is_dir() } else { m.is_file() && m.len() <= enc::BIG })
}
fn draft_name(id: u64, b: &[u8]) -> String {
    format!("{id}-{}-{}.txt", b.len(), os::hex(&os::sha256(b)))
}
fn draft_id(p: &Path) -> Option<u64> {
    if p.parent()? != recovered_dir() || !ordinary(p.parent()?, true) || !ordinary(p, false) { return None; }
    let mut parts = p.file_name()?.to_str()?.strip_suffix(".txt")?.split('-');
    let id = parts.next()?.parse().ok()?;
    let size = parts.next()?.parse::<u64>().ok()?;
    let sum = parts.next()?;
    (size > 0 && size == fs::symlink_metadata(p).ok()?.len() && sum.len() == 64 &&
        sum.bytes().all(|c| c.is_ascii_hexdigit()) && parts.next().is_none()).then_some(id)
}
/// The same from its name only, also when the file is gone.
pub fn draft_id_of(p: &Path) -> Option<u64> { p.file_name()?.to_str()?.split('-').next()?.parse().ok() }
pub fn draft_text(p: &Path) -> Option<String> {
    let id = draft_id(p)?;
    let mut b = vec![];
    fs::File::open(p).ok()?.take(enc::BIG + 1).read_to_end(&mut b).ok()?;
    if b.len() as u64 > enc::BIG || p.file_name()?.to_str()? != draft_name(id, &b) { return None; }
    String::from_utf8(b).ok()
}
pub fn protect_draft(id: u64) -> io::Result<()> {
    use std::io::Write;
    let dir = recovered_dir();
    let from = kept(id);
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    if !ordinary(&tabs(), true) || !ordinary(&from, false) { return Err(bad()); }
    fs::create_dir_all(&dir)?;
    if !ordinary(&dir, true) { return Err(bad()); }
    let mut b = vec![];
    fs::File::open(&from)?.take(enc::BIG + 1).read_to_end(&mut b)?;
    if b.is_empty() || b.len() as u64 > enc::BIG || std::str::from_utf8(&b).is_err() { return Err(bad()); }
    let to = dir.join(draft_name(id, &b));
    let same = || draft_text(&to).is_some_and(|t| t.as_bytes() == b);
    // A copy cut short, by a full disk or a crash, would never be listed and would keep its name taken: it goes.
    if !same() && ordinary(&to, false) { fs::remove_file(&to)?; }
    match fs::File::create_new(&to) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(&b).and_then(|_| file.sync_all()) { drop(file); let _ = fs::remove_file(&to); return Err(e); }
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if !same() { return Err(bad()); }
    FOUND.store(true, Relaxed);
    Ok(())
}

pub fn drafts() -> Vec<(SystemTime, PathBuf, String)> {
    let dir = recovered_dir();
    if !ordinary(&dir, true) { return vec![]; }
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| {
        let p = f.path();
        draft_id(&p)?;
        let mut b = vec![];
        fs::File::open(&p).ok()?.take(400).read_to_end(&mut b).ok()?;
        let label = draft_title(&b);
        let title = found(&label).unwrap_or(tr("Untitled draft")).to_string();
        Some((f.metadata().ok()?.modified().ok()?, p, title))
    }).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v
}

#[test]
fn round_two_recovery_is_separate_and_repeatable() {
    let id = 90_001;
    let mut d = Doc::new("# The lantern walk\n\nNo tab");
    d.id = id;
    assert!(keep(&d));
    protect_draft(id).unwrap();
    protect_draft(id).unwrap();
    // A copy that was cut short is made again.
    let whole = recovered_dir().join(draft_name(id, d.buf.all().as_bytes()));
    fs::write(&whole, "# The lan").unwrap();
    protect_draft(id).unwrap();
    assert_eq!(fs::read_to_string(&whole).unwrap(), d.buf.all());
    let files = drafts();
    let matches: Vec<_> = files.iter().filter(|(_,p,_)| draft_id(p) == Some(id)).collect();
    assert_eq!(matches.len(), 1);
    let p = &matches[0].1;
    assert!(!p.starts_with(tabs()));
    assert_eq!(draft_text(p).unwrap(), d.buf.all());
    assert!(draft_text(&kept(id)).is_none());
    let mut a = crate::app::App::new(1., Set { look: false, git: false, spell: false, ..Default::default() });
    a.blank();
    a.open_draft(p);
    assert!(a.doc().id != id && a.doc().path.is_none() && a.doc().dirty());
    a.d().insert("Edited", crate::doc::Why::Other);
    assert_eq!(draft_text(p).unwrap(), d.buf.all());
    d.shut = true;
    d.id += 1;
    assert!(!keep(&d) && protect_draft(d.id).is_err());
}

/// A text that lost its tab, by its first words, so that several of them can be told apart.
fn found_name(id: u64) -> String {
    let mut b = vec![];
    let _ = fs::File::open(kept(id)).and_then(|f| f.take(400).read_to_end(&mut b));
    draft_title(&b)
}
/// The name of a note that is made from a draft.
/// The words after "Found again: ", if there are any.
fn found(label: &str) -> Option<&str> { let (a, b) = tr("Found again: {first}").split_once("{first}")?; label.strip_prefix(a)?.strip_suffix(b) }
pub fn draft_file(t: &str) -> String { let n = draft_title(t.as_bytes()); file_name(found(&n).unwrap_or(tr("Untitled draft"))) }
fn draft_title(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b);
    let first: String = t.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("").chars().map(|c| if c.is_control() { ' ' } else { c }).take(40).collect();
    if first.is_empty() { tr("Found again").into() } else { fill!("Found again: {first}", first = first) }
}
/// One line for each open tab and each closed one that can come back. Texts that belong to neither go.
/// A second window must not write over the first one's.
pub fn save_session(text: &str, alone: bool) { let n = if alone { format!("extra-{}.txt", std::process::id()) } else { "session.txt".into() }; match os::write(&os::home().join(n), true, |w| w.write_all(text.as_bytes())) { Err(e) => trouble::note(Problem::Keep, &e), Ok(()) if !alone => for p in MERGED.lock().unwrap().drain(..) { let _ = fs::remove_file(p); }, Ok(()) => {} } }
pub fn sweep(ids: &[u64]) {
    // Another window's texts are its own.
    if !extras().is_empty() || HURT.load(std::sync::atomic::Ordering::Relaxed) { return; }
    for f in fs::read_dir(tabs()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        // Never one that another window may just have made.
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 3600));
        if old && n.split('.').next().and_then(|i| i.parse().ok()).is_some_and(|i: u64| !ids.contains(&i)) { let _ = fs::remove_file(f.path()); }
    }
}

// ---- notes ----

#[derive(Clone, Debug, PartialEq)]
pub struct Note { pub path: PathBuf, pub title: String, pub line: String, pub when: SystemTime, pub scan: std::sync::Arc<crate::notes::Scan> }
/// A note's title and the first words under it.
pub fn about(text: &str, path: &Path) -> (String, String) {
    let mut l = text.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("```"));
    let stem = || path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let title = l.next().map(md::plain).filter(|t| !t.is_empty()).unwrap_or_else(stem);
    (if in_notes(path) && path.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("inbox")) { "Inbox".into() } else if in_notes(path) && crate::place::twin(path).is_some() { fill!("{title} (other device)", title = title) } else { title }, l.next().map(md::plain).unwrap_or_default())
}
/// Every note, newest first. Only those that changed are read again.
pub fn notes(old: &[Note]) -> Vec<Note> {
    let known: HashMap<&Path, &Note> = old.iter().map(|n| (n.path.as_path(), n)).collect();
    let mut v = vec![];
    // The first folder may not be there yet. One that the person chose should be.
    if let Err(e) = fs::read_dir(os::notes()) { if os::notes() != os::first_notes() { trouble::note(Problem::Folder, &e); } }
    find::files(os::notes(), "*.md;*.txt;*.zlock", &false.into(), |p| {
        if !in_notes(&p) { return; }
        let Some((when, _)) = disk(&p) else { return };
        if let Some(n) = known.get(p.as_path()).filter(|n| n.when == when && !n.scan.unread) { v.push((*n).clone()); return; }
        if secret(&p) { v.push(Note { title: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: p, line: tr("Locked with a password").into(), when, scan: Default::default() }); return; }
        let mut b = vec![];
        // Only online, or held by another program: what was known stays, and the next look tries again.
        if fs::metadata(&p).is_ok_and(|m| find::away(&m)) || enc::share(&p).and_then(|f| f.take(1 << 20).read_to_end(&mut b)).is_err() {
            let mut n = known.get(p.as_path()).map_or_else(|| Note { title: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: p.clone(), line: tr("Cannot be read right now").into(), when, scan: Default::default() }, |n| (*n).clone());
            n.when = when;
            n.scan = crate::notes::Scan { unread: true, ..(*n.scan).clone() }.into();
            return v.push(n);
        }
        let o = enc::read(&b, None).buf.all();
        let (title, line) = about(&o, &p);
        v.push(Note { path: p, title, line, when, scan: crate::notes::scan(&o).into() });
    });
    v.sort_by(|a, b| b.when.cmp(&a.when));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Not a test by itself: `zeros_are_not_settings` starts it.
    #[test]
    #[ignore]
    fn zeros() {
        if std::env::var_os("ZAKKI_TEST_HOME").is_none() { return; }
        crate::trouble::start(true);
        let home = os::home();
        // What a power cut can leave: the right length, and nothing in it.
        for f in ["settings.txt", "notes-folder.txt"] { fs::write(home.join(f), [0; 60]).unwrap(); }
        let s = Set::load();
        assert!(Set::unread());
        s.save();
        assert_eq!(fs::read(home.join("settings (unread).txt")).unwrap(), [0; 60]);
        os::notes_again();
        assert!(os::notes() == os::first_notes() && os::notes_unread());
        // A record of a sticky note that says nothing doesn't keep every note from being locked. One that can't be read still does.
        fs::create_dir_all(home.join("sticks")).unwrap();
        fs::write(home.join("sticks/a.txt"), [0; 60]).unwrap();
        let p = os::notes().join("Plans.md");
        assert!(crate::stick::finish_before_lock(&p, false).is_some());
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(home.join("sticks/a.txt")).unwrap();
        assert!(crate::stick::finish_before_lock(&p, false).is_none());
        drop(held);
        // Another program has the number of a second window that crashed. What that window left is still found.
        let mut other = std::process::Command::new(os::windows("System32\\PING.EXE")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut d = Doc::new("left by the second window");
        d.name = "second".into();
        assert!(keep(&d));
        fs::write(home.join(format!("extra-{}.txt", other.id())), format!("cur\t0\ntab\t{}\n", pack(&d, true))).unwrap();
        let t = session();
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(t.contains(&d.id.to_string()), "{t}");
        os::did_it();
    }
    #[test]
    fn zeros_are_not_settings() { os::again("store::tests::zeros", "zeros in files", &[]); }
    #[test]
    fn a_title_with_tabs_keeps_the_unsaved_text() {
        let text = "# River\t夜\t🌙\nA change that is only in the tab.";
        let mut d = Doc::new(text);
        d.name = crate::app::App::name(&d);
        d.set_dirty();
        assert!(keep(&d));
        let (mut next, own) = unpack(&pack(&d, true)).unwrap();
        assert!(wake(&mut next, own));
        assert_eq!(next.buf.all(), text);
        assert!(next.dirty() && next.is_note());
    }

    #[test]
    fn an_unrecognisable_tab_line_means_the_list_is_damaged() {
        let d = Doc::new("Lanterns");
        let row = format!("tab\t{}\n", pack(&d, true));
        let good = format!("cur\t0\n{row}");
        assert!(whole(good.as_bytes()).1);
        assert!(!whole(good.replacen("tab\t", "ta\t", 1).as_bytes()).1);
        let doubled = format!("{good}{row}");
        let (lines, fine) = whole(doubled.as_bytes());
        assert!(!fine);
        assert_eq!(lines.iter().filter_map(|l| line_id(l)).count(), 1);
    }

    #[test]
    fn round_two_duplicate_tab_ids_do_not_share_one_text() {
        let mut d = Doc::new("one");
        let first = pack(&d, true);
        d.name = "Changed title".into();
        let row = format!("cur\t0\ntab\t{first}\ntab\t{}\n", pack(&d, true));
        let (lines, fine) = whole(row.as_bytes());
        assert!(!fine);
        assert_eq!(lines.iter().filter_map(|l| line_id(l)).count(), 1);
        let legacy = first.split('\t').take(20).collect::<Vec<_>>().join("\t");
        assert!(whole(format!("cur\t0\ntab\t{legacy}\n").as_bytes()).1);
        assert!(!whole(format!("cur\t0\ncur\t0\ntab\t{legacy}\n").as_bytes()).1);
    }

    #[test]
    fn a_painted_word_with_a_zero_byte_keeps_its_tab() {
        let mut d = Doc::new("Lanterns by the river");
        d.paints = vec![("riv\0er".into(), 2)];
        let list = format!("cur\t0\ntab\t{}\n", pack(&d, true));
        let (lines, fine) = whole(list.as_bytes());
        assert!(fine);
        assert_eq!(lines.iter().filter_map(|l| line_id(l)).collect::<Vec<_>>(), [d.id]);
    }

    #[test]
    fn an_impossible_date_does_not_block_the_tab_list() {
        let d = Doc::new("");
        let row = pack(&d, true);
        let mut fields: Vec<_> = row.split('\t').collect();
        fields[19] = "18446744073709551615.0.42";
        let (tab, own) = unpack(&fields.join("\t")).unwrap();
        assert!(own && tab.id == d.id && tab.disk.is_none());
    }

    #[test]
    fn found_texts_are_told_apart() {
        let id = 7_000_000_000 + std::process::id() as u64;
        fs::create_dir_all(tabs()).unwrap();
        fs::write(kept(id), "\n# Plans for May\tand June\nTea at six").unwrap();
        assert_eq!(found_name(id), "Found again: Plans for May and June");
        fs::write(kept(id), " \n\n").unwrap();
        assert_eq!(found_name(id), "Found again");
        fs::write(kept(id), "x".repeat(100)).unwrap();
        assert_eq!(found_name(id).chars().count(), "Found again: ".len() + 40);
        fs::remove_file(kept(id)).unwrap();
    }

    #[test]
    fn names_from_titles() {
        assert_eq!(["Things: to try?", "con", "a/b\\c", "  ..", "日本語のノート", "COM1.x"].map(file_name), ["Things to try", "con note", "a b c", "Note", "日本語のノート", "COM1.x note"]);
        assert!(file_name(&"x".repeat(500)).len() == 60);
    }
    #[test]
    fn settings_come_back() {
        let s = Set { theme: 3, follow: true, day: 5, night: 6, sums: false, middle: true, tint: false, side_w: 300.0, bar: false, ask: false, styled: vec!["C:/a b.txt".into()], peek: false, hue: 3, backup: true, backup_to: Some("C:\\b=c".into()), backed: 20_000, wrap: true, size: 15.0, paper: Paper::Grid, keys: vec![("save".into(), "F9".into())], recent: vec!["C:\\a=b.txt".into()], runs: vec![("python".into(), "py -X a=b \"$(FULL_CURRENT_PATH)\"".into())], offered: true, rect: Some([1, -2, 3, 4]), ..Set::default() };
        assert_eq!(Set::read(&s.text()).text(), s.text());
        assert_eq!(Set::read("theme=gone\nsize=x\ntab=0\nrect=1,2").tab, 1);
    }
    /// A program or a picture must come back as the same bytes, also after a restart.
    #[test]
    fn files_that_are_not_text_stay_whole() {
        let dir = std::env::temp_dir().join(format!("zakki hex {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.bin");
        let b: Vec<u8> = (0..40u8).chain([0xff, 0, 0xfe]).collect();
        fs::write(&p, &b).unwrap();
        let d = open(&p, None).ok().unwrap();
        assert!(d.hex && d.locked && !d.part);
        let (mut d, own) = unpack(&pack(&d, false)).unwrap();
        assert!(wake(&mut d, own) && d.hex && d.locked);
        // As 1.0.0 wrote it down, without knowing about numbers.
        let old = pack(&d, false);
        let (mut d, own) = unpack(&old.split('\t').take(20).collect::<Vec<_>>().join("\t")).unwrap();
        assert!(wake(&mut d, own) && d.hex && d.locked);
        // Typing goes over what is there, and at the end it adds.
        let put = |d: &mut Doc, at: usize, s: &str| { d.sels = vec![Sel::at(at)]; s.chars().all(|c| d.hex_type(c)) };
        assert!(put(&mut d, 10, "4142") && put(&mut d, 62, "C") && !put(&mut d, 10, "x"));
        let n = d.buf.len();
        assert!(put(&mut d, n, "0102030405AB"));
        assert!(save(&mut d, &p).is_ok());
        let mut want = b.clone();
        want[..3].copy_from_slice(b"ABC");
        want.extend([1, 2, 3, 4, 5, 0xab]);
        assert_eq!(fs::read(&p).unwrap(), want);
        assert_eq!(d.buf.all(), enc::open_hex(&p).unwrap().buf.all());
        while d.undo(true) {}
        assert!(save(&mut d, &p).is_ok() && fs::read(&p).unwrap() == b);
        // From nothing, over the end of a row.
        fs::write(&p, "").unwrap();
        let mut d = open(&p, None).ok().unwrap();
        d.buf = enc::open_hex(&p).unwrap().buf;
        d.take(true, false);
        assert!(put(&mut d, 0, "00112233445566778899aabbccddeeff0123") && bytes(&d).unwrap().len() == 18);
        assert_eq!(d.buf.all().lines().count(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
    /// Not a test by itself: `real_problems_are_noted` starts it as a Zakki that can read and write nothing of its own.
    #[test]
    #[ignore]
    fn where_nothing_works() {
        use {crate::app::App, std::os::windows::fs::OpenOptionsExt};
        let Ok(what) = std::env::var("ZAKKI_TEST_AS") else { return };
        let home = os::home();
        let codes = || { let mut v: Vec<(u16, String)> = trouble::page().list.into_iter().map(|p| (p.code, p.detail)).collect(); v.sort(); v };
        trouble::start(true);
        // Away from the real updates, reminders and sticky notes.
        let set = Set { look: false, offered: true, past: false, ..Set::default() };
        let mut a = App::new(1.0, set);
        a.alone = true;
        if what == "after" {
            a.add(Doc::new("x"));
            let id = a.doc().id;
            for k in ["changed", "gone"] { a.tell(k, id, true, "", &[]); }
            a.settle();
            assert_eq!(a.notices.iter().map(|n| n.key).collect::<Vec<_>>(), ["crashed", "changed", "gone"], "nothing more important is pushed away");
            a.hush("crashed", 0);
            a.settle();
            assert!(!a.told("crashed", 0), "it is said once");
            assert_eq!(codes().last().map(|c| c.0), Some(21), "a start like any other notes nothing new");
            trouble::finish();
            return fs::write(home.join("did-after"), "").unwrap();
        }
        // What is normal: a first start, names that aren't there or can't be, and a character that doesn't fit.
        Set::load();
        assert!(session().is_empty() && notes(&[]).is_empty());
        a.add(Doc::new(""));
        assert!(a.open(&home.join("new.txt")) && a.open(&home.join("no folder").join("new.txt")) && !a.open(&home.join("a?b.txt")));
        let p = home.join("diary.txt");
        fs::write(&p, "hunter2").unwrap();
        assert!(a.open(&p));
        let i = a.cur;
        a.d().enc = Enc::by_name("windows-1252");
        a.d().insert("日", crate::doc::Why::Other);
        assert!(!a.write(i, &p));
        a.d().enc = enc::UTF8;
        fs::remove_file(&p).unwrap();
        a.load(i, None);
        assert_eq!(codes(), []);
        // Another program has the file for itself.
        fs::write(&p, "hunter2").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        assert!(!a.write(i, &p) && a.told("save", a.doc().id));
        a.load(i, None);
        a.tabs.remove(i);
        a.cur = 0;
        assert!(!a.open(&p) && a.told("open", 0));
        drop(held);
        // Settings and the place of the notes, held by another program for longer than Zakki waits.
        fs::write(home.join("settings.txt"), "theme=phosphor\n").unwrap();
        fs::write(home.join("notes-folder.txt"), home.join("elsewhere").to_str().unwrap()).unwrap();
        let held = ["settings.txt", "notes-folder.txt"].map(|f| fs::OpenOptions::new().read(true).share_mode(0).open(home.join(f)).unwrap());
        Set::load();
        assert!(Set::unread());
        a.set.save();
        os::notes_again();
        assert!(os::notes() == os::first_notes() && os::notes_unread());
        drop(held);
        assert_eq!(fs::read_to_string(home.join("settings.txt")).unwrap(), "theme=phosphor\n", "not written over while it can't be read");
        a.set.save();
        assert!(!Set::unread() && fs::read_to_string(home.join("settings (unread).txt")).unwrap() == "theme=phosphor\n", "kept aside first");
        os::notes_again();
        assert!(os::notes() == home.join("elsewhere") && !os::notes_unread());
        for f in ["settings.txt", "settings (unread).txt", "notes-folder.txt"] { fs::remove_file(home.join(f)).unwrap(); }
        os::notes_again();
        // A folder where a file should be, and a file where a folder should be.
        for d in ["settings.txt", "session.txt"] { fs::create_dir(home.join(d)).unwrap(); }
        Set::load();
        a.set.save();
        assert!(session().starts_with("cur\t0"));
        save_session("cur\t0\n", false);
        fs::remove_dir_all(home.join("tabs")).unwrap();
        fs::write(home.join("tabs"), "").unwrap();
        assert!(!keep(&Doc::new("hunter2")));
        fs::write(home.join("past"), "").unwrap();
        crate::past::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        crate::past::before(&p, None);
        fs::write(home.join("notes-folder.txt"), home.join("unplugged").to_str().unwrap()).unwrap();
        os::notes_again();
        assert!(notes(&[]).is_empty());
        let c: Vec<u16> = codes().iter().map(|c| c.0).collect();
        let mut once = c.clone();
        once.dedup();
        assert_eq!(once, [10, 11, 12, 13, 14, 17, 20, 21], "{c:?}");
        assert!(codes().contains(&(11, "Windows error 32".into())));
        // The weekly backup, while the chosen folder of notes is on a drive that is away.
        a.backed(home.join("backups").join("x.zip"), true, Err(std::io::ErrorKind::NotFound.into()));
        assert!(a.told("backup", 0));
        fs::write(home.join("did-all"), "").unwrap();
        // As if it had crashed.
        std::process::exit(0);
    }
    #[test]
    fn real_problems_are_noted() {
        let home = std::env::temp_dir().join(format!("zakki problems {}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        for what in ["all", "after"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "store::tests::where_nothing_works", "--nocapture", "--ignored"]).env("ZAKKI_TEST_AS", what).env("ZAKKI_TEST_HOME", &home).output().unwrap();
            assert!(home.join(format!("did-{what}")).exists(), "{what}: {}", String::from_utf8_lossy(&[o.stdout, o.stderr].concat()));
        }
        let t = fs::read_to_string(home.join("Problems/problems.txt")).unwrap();
        for private in ["hunter2", "diary", "unplugged", "Users"] { assert!(!t.contains(private), "{private}"); }
        fs::remove_dir_all(home).unwrap();
    }
    /// Not a test by itself: `texts_come_back` starts it as a Zakki of its own for each way a list of tabs can be lost.
    #[test]
    #[ignore]
    fn a_lost_list() {
        use {crate::app::App, std::{os::windows::fs::OpenOptionsExt, time::Duration}};
        let Ok(what) = std::env::var("ZAKKI_TEST_AS") else { return };
        let (what, home) = (what.as_str(), os::home());
        let list = home.join("session.txt");
        trouble::start(true);
        // Hours ago, so that only the list decides what is a leftover.
        let ago = |p: &Path, h: u64| fs::File::options().write(true).open(p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(h * 3600)).unwrap();
        let text = |id: u64, h: u64| { fs::write(kept(id), format!("text {id}")).unwrap(); ago(&kept(id), h); };
        let line = |kind: &str, id: u64| { let mut d = Doc::new(""); (d.id, d.name, d.lang) = (id, format!("Tab {id}"), lang::TEXT); d.set_dirty(); format!("{kind}\t{}\n", pack(&d, true)) };
        let ids = |t: &str| t.lines().filter(|l| l.starts_with("tab\t")).map(|l| line_id(l).unwrap()).collect::<Vec<_>>();
        // 1 and 2 are open, 3 was closed and can come back, 4 is left over. Nothing is as old as that.
        for id in 1..5 { text(id, 10 + id); }
        let good = format!("cur\t1\n{}{}{}", line("tab", 1), line("tab", 2), line("closed", 3));
        fs::write(&list, &good).unwrap();
        ago(&list, 5);
        let me = std::process::id();
        // A process that has ended already.
        let dead = { let mut c = std::process::Command::new(os::windows("System32\\whoami.exe")).stdout(std::process::Stdio::null()).spawn().unwrap(); c.wait().unwrap(); let id = c.id(); drop(c); id };
        let extra = |pid: u32| home.join(format!("extra-{pid}.txt"));
        let mut held = None;
        let hold = |p: &Path| Some(fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap());
        // What has to be open afterwards, what can come back, and what may go. Everything else has to stay on the disk.
        let (open, closed, go): (&[u64], &[u64], &[u64]) = match what {
            "fine" => (&[1, 2], &[3], &[4]),
            "missing" => { fs::remove_file(&list).unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            "many" => { fs::remove_file(&list).unwrap(); for id in 5..121 { text(id, 10 + id); } (&[], &[], &[]) }
            "damaged" => { fs::write(&list, [0; 300]).unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            "empty" => { fs::write(&list, "").unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            // The end of it is gone, or zeros. What is whole keeps its place and its name.
            "cut" => { fs::write(&list, &good[..good.find("tab\t2").unwrap() + 9]).unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            "zeros" => { let at = good.find("tab\t2").unwrap() + 9; let mut b = good.clone().into_bytes(); b[at..].fill(0); fs::write(&list, b).unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            "unreadable" => { held = hold(&list); (&[1, 2, 3, 4], &[], &[]) }
            // Another program has it for a moment only.
            "busy" => { let h = hold(&list); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(120)); drop(h); }); (&[1, 2], &[3], &[4]) }
            // It could not be written the last time, and 5 is not in it.
            "old" => { text(5, 4); (&[1, 2, 5], &[3], &[]) }
            // 5 is open in another window, which has no tabs of ours.
            "beside" | "beside-missing" => {
                text(5, 20);
                fs::write(extra(me), format!("cur\t0\n{}", line("tab", 5))).unwrap();
                if what == "beside" { (&[1, 2], &[3], &[]) } else { fs::remove_file(&list).unwrap(); (&[1, 2, 3, 4], &[], &[]) }
            }
            // That window has ended.
            "after" | "after-missing" | "after-crash" => {
                text(5, 20);
                fs::write(extra(dead), format!("cur\t0\n{}", line("tab", 5))).unwrap();
                if what == "after-missing" { fs::remove_file(&list).unwrap(); (&[1, 2, 3, 4, 5], &[], &[]) } else { (&[1, 2, 5], &[3], &[4]) }
            }
            "after-damaged" | "after-unreadable" => {
                text(5, 20);
                fs::write(extra(dead), if what == "after-damaged" { "\0\0\0" } else { "cur\t0\n" }).unwrap();
                if what == "after-unreadable" { held = hold(&extra(dead)); }
                (&[1, 2, 4, 5], &[3], &[])
            }
            _ => panic!("{what}"),
        };
        let all: Vec<u64> = if what == "many" { (1..121).collect() } else { [open, closed, go].concat() };
        let open = if what == "many" { &all[..] } else { open };
        let mut t = session();
        // It crashes before anything is written down, and starts once more.
        if what == "after-crash" { assert!(extra(dead).exists()); t = session(); }
        // Everything expected must still be present exactly once, either in
        // the tabs that survived or as a verified copy in Recovered drafts.
        let recovered: Vec<_> = drafts().iter().map(|(_, p, _)| {
            let id = draft_id(p).unwrap();
            assert_eq!(draft_text(p).unwrap(), format!("text {id}"));
            id
        }).collect();
        let mut got = ids(&t);
        got.extend(&recovered);
        if what == "fine" || what == "busy" { assert_eq!(t, good, "nothing is changed in a good list"); }
        if matches!(what, "cut" | "zeros") { assert!(got[0] == 1 && t.contains("\tTab 1\t") && !t.contains("\tTab 2\t"), "what is whole stays"); }
        if what == "missing" { assert!(ids(&t).is_empty() && recovered.len() == 4); }
        got.sort();
        assert_eq!(got, open, "{what}");
        assert_eq!(t.lines().filter(|l| l.starts_with("closed\t")).filter_map(line_id).collect::<Vec<_>>(), closed, "{what}");
        // The window itself, with everything that happens at a start and while it closes.
        let mut a = App::new(1.0, Set { look: false, offered: true, past: false, ..Set::default() });
        a.restore(&t);
        let mut shown: Vec<u64> = a.tabs.iter().filter(|t| has_text(t.d.id)).map(|t| t.d.id).collect();
        shown.extend(&recovered);
        shown.sort();
        assert_eq!(shown, open, "{what}");
        sweep(&a.tabs.iter().map(|t| t.d.id).chain(a.closed.iter().map(|c| c.1)).collect::<Vec<_>>());
        for i in 0..a.tabs.len() { a.show(i); if has_text(a.doc().id) { assert_eq!(a.doc().buf.all(), format!("text {}", a.doc().id)); } }
        a.keep(true);
        // Only so can a text that is newer than the list be one that never got into it.
        if what != "unreadable" { assert!(fs::metadata(&list).unwrap().modified().unwrap().elapsed().unwrap().as_secs() < 60, "the list has the time it was written"); }
        assert_eq!(extra(dead).exists(), what == "after-unreadable", "{what}: its tabs are in the list now");
        assert_eq!(extra(me).exists(), what.starts_with("beside"), "{what}");
        let there = |id: &u64| kept(*id).exists() || drafts().iter().any(|(_,p,_)| draft_id(p) == Some(*id) && draft_text(p).is_some());
        assert!(all.iter().filter(|i| !go.contains(i)).all(there), "{what}");
        // While a second window's list was there at the start, it waits for the next one.
        assert!(what.starts_with("after") || !go.iter().any(there), "{what}: leftovers go");
        if what.starts_with("beside") { assert!(there(&5) && there(&4)); }
        let noted = !matches!(what, "fine" | "busy" | "beside" | "after" | "after-crash");
        assert_eq!(trouble::page().list.iter().map(|p| p.code).filter(|c| *c == 13).count(), noted as usize, "{what}");
        // And the next start, with the list that was just written, or the old one if that was not possible.
        drop(held);
        if what == "unreadable" { a.d().insert("x", crate::doc::Why::Other); a.keep(true); }
        let t = session();
        for id in open { assert!(ids(&t).contains(id) || recovered.contains(id), "{what}: {id} at the next start"); }
        HURT.store(false, std::sync::atomic::Ordering::Relaxed);
        sweep(&t.lines().filter_map(line_id).collect::<Vec<_>>());
        assert!(open.iter().chain(closed).all(there), "{what}: they stay");
        assert!(!go.iter().any(there), "{what}: leftovers go at the next start");
        trouble::finish();
        fs::write(home.join("did"), "").unwrap();
    }
    #[test]
    fn texts_come_back() {
        std::thread::scope(|s| for what in ["fine", "missing", "many", "damaged", "empty", "cut", "zeros", "unreadable", "busy", "old", "beside", "beside-missing", "after", "after-missing", "after-crash", "after-damaged", "after-unreadable"] { s.spawn(move || os::again("store::tests::a_lost_list", what, &[])); });
    }
    #[test]
    fn files_keep_their_encoding() {
        let dir = std::env::temp_dir().join(format!("zakki store {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt");
        for (bytes, put, want) in [(&b"\xff\xfea\0\r\0\n\0"[..], "é", &b"\xff\xfe\xe9\0a\0\r\0\n\0"[..]), (b"a\rb\r", "x", b"xa\rb\r"), (b"\xef\xbb\xbfa\n", "日", b"\xef\xbb\xbf\xe6\x97\xa5a\n"), (b"caf\xe9 au lait, caf\xe9 noir\r\n", "\u{e9}", b"\xe9caf\xe9 au lait, caf\xe9 noir\r\n")] {
            fs::write(&p, bytes).unwrap();
            let mut d = open(&p, None).ok().unwrap();
            d.insert(put, crate::doc::Why::Other);
            assert!(d.dirty() && save(&mut d, &p).is_ok() && !d.dirty());
            assert_eq!(fs::read(&p).unwrap(), want);
        }
        let mut d = open(&p, None).ok().unwrap();
        d.insert("日", crate::doc::Why::Other);
        assert!(matches!(save(&mut d, &p), Err(Wrong::Char('日'))) && fs::read(&p).unwrap()[0] == 0xe9, "nothing is written that would lose a character");
        d.marks.insert(1);
        d.pinned = true;
        let (b, own) = unpack(&pack(&d, true)).unwrap();
        assert!(own && b.pinned && b.dirty() && b.disk == d.disk && b.enc == d.enc && b.main().h == d.main().h && b.marks == d.marks && b.path == d.path);
        assert!(unpack("1\tx").is_none());
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(about("# Shopping\n\n- [ ] **milk** now\n", Path::new("x.md")), ("Shopping".into(), "milk now".into()));
    }
}
