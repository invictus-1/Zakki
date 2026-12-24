//! Sticky notes: a note in a small window of its own that stays on top. Each is a start of Zakki by itself.
//! What is on the desktop is in <home>/sticks, one file each, so every one comes back after a restart.
use crate::words::tr;
use crate::{app::*, find, os, problem_list::Problem, store, trouble};
use std::{fs, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::{core::PCWSTR, w, Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*}};

pub const CLASS: PCWSTR = w!("ZakkiStick");
/// A note was written by another window of Zakki.
pub const WM_SEEN: u32 = WM_APP + 3;
/// The sticks may be others now: a note moved, or is off the desktop.
pub const WM_STICKS: u32 = WM_APP + 4;

/// During a lock no new sticky may open the same note. The message carries
/// no text, path or password. Only a matching sticky can complete the request.
pub const WM_FINISH_STICK: u32 = WM_APP + 7;
pub struct Closing(HANDLE);
impl Drop for Closing { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

fn identity(p: &Path) -> (Vec<u16>, usize) {
    let hash = os::sha256(p.to_string_lossy().to_lowercase().as_bytes());
    let tag = u32::from_le_bytes(hash[..4].try_into().unwrap()) as usize;
    (os::wide(&format!("Local\\ZakkiSaving {}", os::hex(&hash))), tag)
}
fn reserve(p: &Path) -> Option<Closing> {
    unsafe {
        let handle = CreateMutexW(null(), 0, identity(p).0.as_ptr());
        if handle.is_null() { return None; }
        let held = Closing(handle);
        if GetLastError() == ERROR_ALREADY_EXISTS { return None; }
        Some(held)
    }
}

/// The normal record can outlive a window. A running copy must acknowledge
/// that it has saved and closed. An older or busy copy stops the lock.
pub fn finish_before_lock(p: &Path, editor_dirty: bool) -> Option<Closing> {
    let guard = reserve(p)?;
    let tag = identity(p).1;
    let entries = match fs::read_dir(dir()) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(guard),
        Err(_) => return None,
    };
    for entry in entries {
        let file = entry.ok()?.path();
        if file.extension().is_none_or(|e| e != "txt") { continue; }
        // One that can't be read may be this note. One that names no note is none.
        if fs::read(&file).is_err() { return None; }
        let Some(s) = Stick::load(&file) else { continue };
        if !find::same(&s.path, p) || !s.open() { continue; }
        let mut h = null_mut();
        loop {
            h = unsafe { FindWindowExW(null_mut(), h, class(), null()) };
            if h.is_null() { return None; }
            let mut answer = 0;
            let ok = unsafe { SendMessageTimeoutW(h, WM_FINISH_STICK, tag, editor_dirty as isize,
                SMTO_ABORTIFHUNG | SMTO_BLOCK, 2000, &mut answer) };
            if ok == 0 || answer == 2 { return None; }
            if answer == 1 { break; }
        }
        if !Stick::load(&s.file).is_some_and(|n| find::same(&n.path, p)) { return None; }
    }
    Some(guard)
}

pub fn class() -> PCWSTR {
    if std::env::var_os("ZAKKI_HOME").is_some() { w!("ZakkiTestStick") } else { CLASS }
}

#[derive(Clone, Debug)]
pub struct Stick { pub file: PathBuf, pub path: PathBuf, pub rect: Option<[i32; 4]>, pub hue: u8, pub top: bool }
fn dir() -> PathBuf { os::home().join("sticks") }
impl Stick {
    pub fn load(file: &Path) -> Option<Stick> {
        let t = fs::read_to_string(file).ok()?;
        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('='));
        Some(Stick { file: file.into(), path: get("path")?.into(), rect: get("rect").and_then(|r| r.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<i32>>().try_into().ok()), hue: get("hue").and_then(|h| h.parse().ok()).unwrap_or(2).clamp(1, 5), top: get("top") != Some("0") })
    }
    pub fn save(&self) {
        let r = self.rect.map_or(String::new(), |r| format!("rect={},{},{},{}\n", r[0], r[1], r[2], r[3]));
        let t = format!("path={}\nhue={}\ntop={}\n{r}", self.path.display(), self.hue, self.top as u8);
        let _ = fs::create_dir_all(dir());
        if let Err(e) = os::write(&self.file, true, |w| w.write_all(t.as_bytes())) { trouble::note(Problem::Save, &e); }
    }
    pub fn ours(&self) -> bool { self.file.parent().is_some_and(|d| find::same(d, &dir())) && store::in_notes(&self.path) }
    fn mutex(&self) -> Vec<u16> { os::wide(&format!("Local\\ZakkiStick {}", self.file.file_stem().unwrap_or_default().to_string_lossy())) }
    /// Only one window for each. False if there is one.
    pub fn hold(&self) -> bool { unsafe { let m = CreateMutexW(null(), 0, self.mutex().as_ptr()); !m.is_null() && GetLastError() != ERROR_ALREADY_EXISTS } }
    fn open(&self) -> bool { unsafe { let m = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, self.mutex().as_ptr()); if m.is_null() { return false; } CloseHandle(m); true } }
}
pub fn any() -> bool { fs::read_dir(dir()).is_ok_and(|mut d| d.next().is_some()) }
pub fn list() -> Vec<Stick> { fs::read_dir(dir()).into_iter().flatten().flatten().filter_map(|f| Stick::load(&f.path())).collect() }
pub fn of(p: &Path) -> Option<Stick> { list().into_iter().find(|s| find::same(&s.path, p)) }
fn begin(s: &Stick) { if let Ok(e) = std::env::current_exe() { os::start(&e, &format!("--stick \"{}\"", s.file.display())); } }
/// Puts every sticky note back that is not there.
pub fn all() { for s in list() { if !s.open() { begin(&s); } } }
pub fn put_up(p: &Path) {
    if of(p).is_some() { return all(); }
    let name = os::hex(&os::sha256(format!("{} {}", p.display(), now()).as_bytes())[..8]);
    let s = Stick { file: dir().join(format!("{name}.txt")), path: p.into(), rect: None, hue: 2, top: true };
    s.save();
    begin(&s);
}
pub fn drop_it(p: &Path) { if let Some(s) = of(p) { let _ = fs::remove_file(&s.file); tell(WM_STICKS, 0); } }
pub fn moved(old: &Path, new: &Path) { if let Some(mut s) = of(old) { s.path = new.into(); s.save(); tell(WM_STICKS, 0); } }
/// Posts to every other window of Zakki.
pub fn tell(m: u32, me: isize) {
    for c in if m == WM_STICKS { vec![class()] } else { vec![class(), crate::class()] } {
        let mut h = null_mut();
        loop { h = unsafe { FindWindowExW(null_mut(), h, c, null()) }; if h.is_null() { break; } if h as isize != me { unsafe { PostMessageW(h, m, 0, 0); } } }
    }
}
/// Where a new one goes: at the right of the screen, each a little further down.
pub fn place(w: i32, h: i32) -> [i32; 4] { let [x, y, ..] = crate::quick::place(w, h); let mut r: RECT = unsafe { std::mem::zeroed() }; unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as *mut _, 0); } let k = (list().len() as i32).saturating_sub(1) % 8 * 36; if r.right > 0 { [r.right - w - 40 - k, r.top + 40 + k, w, h] } else { [x, y, w, h] } }

impl App {
    /// The window's own note. False if it is not there any more.
    pub fn stick_up(&mut self, s: Stick) -> bool {
        let Some(_opening) = reserve(&s.path) else { return false };
        if !Stick::load(&s.file).is_some_and(|current| find::same(&current.path, &s.path)) { return false; }
        let Some(mut d) = store::open(&s.path, None).ok().filter(|d| !d.hex && !d.shut) else { return false };
        // The main window gives files their names.
        d.own_name = false;
        (self.set.side, self.set.top) = (false, s.top);
        self.add(d);
        self.stick = Some(s);
        true
    }
    pub fn finish_requested(&mut self, tag: usize, editor_dirty: bool) -> isize {
        let Some(s) = &self.stick else { return 0 };
        let (name, mine) = identity(&s.path);
        if mine != tag { return 0; }
        let handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
        if handle.is_null() { return 0; }
        let _held = Closing(handle);
        if self.finish_stick(editor_dirty) { 1 } else { 2 }
    }

    /// Never resolve a conflict by writing a second, unlocked note here.
    fn finish_stick(&mut self, editor_dirty: bool) -> bool {
        let Some(s) = &self.stick else { return false };
        let p = s.path.clone();
        if !s.ours() || !Stick::load(&s.file).is_some_and(|n| find::same(&n.path, &p)) { return false; }
        let d = self.doc();
        if !self.view.comp.is_empty() || d.gone || d.shut || d.disk.is_none() || d.disk != store::disk(&p)
            || d.path.as_deref() != Some(p.as_path()) || self.told("changed", d.id) || store::has_text(d.id) { return false; }
        if d.dirty() {
            if editor_dirty || store::save(self.d(), &p).is_err() { return false; }
            let d = self.d();
            d.kept = d.rev;
        }
        store::open(&p, None).is_ok_and(|fresh| !fresh.hex && !fresh.shut && fresh.buf.all() == self.doc().buf.all())
    }
    /// Another window changed something: a note's text, its place, or what is on the desktop.
    pub fn look_again(&mut self, sticks: bool) {
        if sticks { os::notes_again(); }
        let was = crate::words::lang();
        if self.stick.is_some() { crate::words::speak(store::Set::spoken()); }
        if was != crate::words::lang() { self.cv.reword(); }
        if let (Some(s), true) = (&self.stick, sticks) {
            match Stick::load(&s.file) {
                Some(n) => { self.stick.as_mut().unwrap().path = n.path.clone(); let d = self.d(); d.path = Some(n.path); }
                // Can't be read at this moment: it is still on the desktop.
                None if s.file.exists() => {}
                // Another window took it off the desktop, as it does when it locks the note. Whatever was typed here and is
                // not in the note yet is not written in the open any more: the locked note has what that window had.
                None => { let id = self.doc().id; let d = self.d(); d.gone = true; d.set_saved(); self.hush("changed", id); store::forget(id); return self.after.push(After::Quit) }
            }
        }
        for i in 0..self.tabs.len() { if self.tabs[i].asleep.is_none() && self.tabs[i].d.path.as_ref().is_some_and(|p| store::in_notes(p)) { self.check(i); } }
        if self.stick.is_none() && !self.quick { self.read_notes(); }
    }
    /// The file is not there. Zakki may be giving it a new name at this moment; else the note was deleted.
    pub fn stick_lost(&mut self) {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let Some(s) = &self.stick else { return };
        match Stick::load(&s.file) { Some(n) if n.path.exists() => { self.stick.as_mut().unwrap().path = n.path.clone(); self.d().path = Some(n.path); } Some(_) if !os::notes().exists() => {} _ => { let _ = fs::remove_file(&s.file); self.after.push(After::Quit); } }
    }
    /// Takes this note off the desktop. The note itself stays.
    pub fn stick_off(&mut self) { self.keep(false); if let Some(s) = &self.stick { let _ = fs::remove_file(&s.file); self.after.push(After::Quit); } }
    pub fn stick_rect(&mut self, r: [i32; 4]) { if let Some(s) = self.stick.as_mut().filter(|s| s.file.exists() && s.rect != Some(r)) { s.rect = Some(r); s.save(); } }
    /// At the end, with `last`, nothing may stay in a file that no list names.
    pub fn stick_keep(&mut self, last: bool) {
        let id = self.doc().id;
        self.keep_tab(0, false);
        // Written here and elsewhere at once: both stay, this one as a note of its own.
        if self.told("changed", id) {
            let d = self.d();
            let to = store::note_path(&crate::md::title(&d.buf.slice(0..d.buf.floor(2000.min(d.buf.len())))), None);
            if store::save(d, &to).is_ok() { self.hush("changed", id); self.load(0, None); self.say(tr("This note was changed elsewhere too. What you wrote here is a note of its own now.")); }
        }
        // Only while the note can't be written is its text kept with the tabs. A copy left there would come back as a tab.
        let d = self.doc();
        if !d.dirty() && !d.gone && d.path.as_ref().is_some_and(|p| p.is_file()) && store::has_text(id) { store::forget(id); }
        if last && store::has_text(id) && store::protect_draft(id).is_ok() { store::forget(id); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_two_sticky_finishes_only_after_the_last_edit_is_on_disk() {
        let path = os::notes().join("Before locking.md");
        fs::create_dir_all(os::notes()).unwrap();
        let mut out = fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut out, b"# Plans\nTea").unwrap();
        drop(out);
        let s = Stick { file: dir().join("finish.txt"), path: path.clone(), rect: None, hue: 2, top: true };
        s.save();
        let mut a = App::new(1., crate::store::Set { look: false, spell: false, git: false, ..Default::default() });
        assert!(a.stick_up(s.clone()));
        a.d().insert("Last keystrokes ", crate::doc::Why::Other);
        let expected = a.doc().buf.all();
        let tag = identity(&path).1;
        assert_eq!(a.finish_requested(tag, false), 0);
        let _gate = reserve(&path).unwrap();
        assert!(reserve(&path).is_none());
        assert_eq!(a.finish_requested(tag, true), 2);
        assert_eq!(a.finish_requested(tag ^ 1, false), 0);
        a.view.comp = "字".into();
        assert_eq!(a.finish_requested(tag, false), 2);
        a.view.comp.clear();
        assert!(a.doc().dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Plans\nTea");
        assert_eq!(a.finish_requested(tag, false), 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert!(!a.doc().dirty() && !store::has_text(a.doc().id));
        a.d().insert("More ", crate::doc::Why::Other);
        a.d().disk = None;
        assert_eq!(a.finish_requested(tag, false), 2);
        assert!(a.doc().dirty());
    }

    /// Another window locks the note, and so takes it off the desktop: what was typed here and not written yet is not
    /// written in the open, neither as the note again nor as a text kept with the tabs.
    #[test]
    fn a_note_locked_elsewhere_leaves_nothing_in_the_open() {
        let p = os::notes().join(format!("Locked elsewhere {}.md", std::process::id()));
        fs::create_dir_all(os::notes()).unwrap();
        fs::write(&p, "# Plans\n\nTea at six").unwrap();
        let s = Stick { file: dir().join(format!("locked {}.txt", std::process::id())), path: p.clone(), rect: None, hue: 2, top: true };
        s.save();
        let mut a = App::new(1.0, crate::store::Set { look: false, spell: false, git: false, ..Default::default() });
        assert!(a.stick_up(s.clone()));
        a.d().insert("Under the bridge", crate::doc::Why::Other);
        // As `lock` does it, once the locked file is written.
        drop_it(&p);
        fs::remove_file(&p).unwrap();
        a.look_again(true);
        a.keep(true);
        let id = a.doc().id;
        assert!(!p.exists() && !store::has_text(id) && !s.file.exists());
        let open = |d: PathBuf| fs::read_dir(d).into_iter().flatten().flatten().any(|f| fs::read_to_string(f.path()).is_ok_and(|t| t.contains("Under the bridge")));
        assert!(!open(os::notes().to_path_buf()) && !open(os::home().join("tabs")), "nowhere in the open");
    }

    fn up(name: &str, bytes: &[u8]) -> (App, PathBuf) {
        let p = os::notes().join(format!("{name} {}.md", std::process::id()));
        fs::create_dir_all(os::notes()).unwrap();
        fs::write(&p, bytes).unwrap();
        let s = Stick { file: dir().join(format!("{name} {}.txt", std::process::id())), path: p.clone(), rect: None, hue: 2, top: true };
        s.save();
        let mut a = App::new(1.0, crate::store::Set { look: false, spell: false, git: false, ..Default::default() });
        assert!(a.stick_up(s));
        (a, p)
    }
    /// A note with a mark at its start, as Notepad writes it, or in another encoding: what is written on the desktop is in the note.
    #[test]
    fn a_sticky_saves_every_kind_of_note() {
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("Tea at six".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for (name, b) in [("Marked", "\u{feff}Tea at six".as_bytes().to_vec()), ("Wide", wide)] {
            let (mut a, p) = up(name, &b);
            a.d().insert("Rain. ", crate::doc::Why::Other);
            a.keep(true);
            let now = fs::read(&p).unwrap();
            assert_eq!((now[..2].to_vec(), store::open(&p, None).unwrap().buf.all().as_str()), (b[..2].to_vec(), "Rain. Tea at six"), "{name}");
            assert!(!store::has_text(a.doc().id) && !a.doc().dirty());
        }
    }
    /// What can't go into the note when the window closes is with the recovered drafts, and not among texts that nothing names.
    #[test]
    fn a_sticky_that_cannot_save_leaves_a_draft() {
        let (mut a, p) = up("Old letters", b"Caf\xe9 at six, and th\xe9 for two");
        let was = fs::read(&p).unwrap();
        a.d().insert("夜の川 ", crate::doc::Why::Other);
        a.keep(false);
        let id = a.doc().id;
        assert!(store::has_text(id) && fs::read(&p).unwrap() == was);
        a.keep(true);
        assert!(!store::has_text(id));
        assert!(store::drafts().iter().any(|d| store::draft_text(&d.1).is_some_and(|t| t.starts_with("夜の川 "))));
    }
    /// The note changes elsewhere just before the window closes.
    #[test]
    fn a_change_elsewhere_that_only_the_end_sees() {
        let (mut a, p) = up("Two hands", b"Tea at six");
        a.d().insert("Written on the desktop. ", crate::doc::Why::Other);
        fs::write(&p, "Written elsewhere, and longer").unwrap();
        a.keep(true);
        assert_eq!(fs::read_to_string(&p).unwrap(), "Written elsewhere, and longer");
        assert!(!store::has_text(a.doc().id));
        assert!(fs::read_dir(os::notes()).unwrap().flatten().any(|f| fs::read_to_string(f.path()).is_ok_and(|t| t.starts_with("Written on the desktop. "))));
    }
}
