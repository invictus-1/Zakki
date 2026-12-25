//! Installing, updating and removing Zakki. Setup is Zakki itself: named "Zakki-Setup.exe"
//! it opens the setup window, and installing copies that same file. Nothing is packed inside it, and no administrator
//! is needed.
use crate::words::{key, tr};
use crate::{lang::LANGS, os, quick, scene, trouble, update::VERSION};
use std::{path::{Path, PathBuf}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::{w, Win32::{Foundation::{CloseHandle, HANDLE, HWND}, System::{Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

/// What a Zakki that works answers when asked.
const YES: u32 = 77;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Install, Update, Remove }

// ---- where things are ----

/// Where Zakki goes. A test uses a folder and a key of its own.
pub struct Place { dir: PathBuf, links: [Option<PathBuf>; 2], key: String, /** With open windows to close and a helper to start. */ live: bool, /** Where a made-up Zakki keeps its problem log. The real one's place is asked for when it is removed. */ home: Option<PathBuf> }
impl Place {
    pub fn real() -> Place {
        // For trying the whole setup out without installing anything. Never in a real build.
        if let Some(d) = std::env::var_os("ZAKKI_PLACE").filter(|_| cfg!(debug_assertions)).map(PathBuf::from) { return Place { links: [Some(d.join("start.lnk")), Some(d.join("desktop.lnk"))], dir: d.join("Zakki"), key: "Software\\ZakkiTest\\".into(), live: true, home: Some(std::env::var_os("ZAKKI_HOME").map_or_else(|| d.join("home"), |h| std::path::absolute(&h).unwrap_or(h.into()))) }; }
        let l = |p: Option<PathBuf>| p.map(|p| p.join("Zakki.lnk")); Place { dir: PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Zakki"), links: [l(os::programs()), l(os::desktop())], key: String::new(), live: true, home: None }
    }
    pub fn exe(&self) -> PathBuf { self.dir.join("zakki.exe") }
    fn k(&self, s: &str) -> String { format!("{}Software\\{s}", self.key) }
    fn run(&self) -> String { self.k("Microsoft\\Windows\\CurrentVersion\\Run") }
    /// The helper for the quick note starts with Windows, or no longer does.
    pub fn stay(&self, on: bool) { if on { os::reg_put(HKEY_CURRENT_USER, &self.run(), "Zakki", &format!("\"{}\" --stay", self.exe().display())); } else { os::reg_cut(HKEY_CURRENT_USER, &self.run(), "Zakki"); } }
    fn blocked(&self) -> String { self.k("Microsoft\\Windows\\CurrentVersion\\Shell Extensions\\Blocked") }
    /// Whether Windows leaves Notepad's line out of the menu of a right click.
    pub fn notepad_line(&self) -> Line { match os::reg_get(HKEY_CURRENT_USER, &self.blocked(), NOTEPAD) { Some(v) if v.starts_with(OURS) => Line::Hidden, None if !os::reg_has(HKEY_CURRENT_USER, &self.blocked(), NOTEPAD) => Line::There, _ => Line::ByOthers } }
    /// Hides that line, or gives it back. It is one entry in Windows' own list, for this person only. Notepad itself stays as it is,
    /// and an entry that isn't Zakki's is never touched.
    pub fn hide_notepad(&self, on: bool) -> bool {
        let (u, k) = (HKEY_CURRENT_USER, self.blocked());
        match (self.notepad_line(), on) {
            // The entry says whether the list was there before, so that it goes again only if it is Zakki's.
            (Line::There, true) => os::reg_put(u, &k, NOTEPAD, &if os::reg_there(u, &k) { OURS.to_string() } else { format!("{OURS}, new list") }),
            (Line::Hidden, false) => { let new = os::reg_get(u, &k, NOTEPAD).is_some_and(|v| v != OURS); let ok = os::reg_cut(u, &k, NOTEPAD); if ok && new { os::reg_tidy(u, &k); } ok }
            _ => true,
        }
    }
    fn entry(&self) -> String { self.k("Microsoft\\Windows\\CurrentVersion\\Uninstall\\Zakki") }
}
/// The part of Windows 11's Notepad that makes its line in the menu of a right click.
const NOTEPAD: &str = "{CA6CC9F1-867A-481E-951E-A28C5E4F01EA}";
/// How Zakki's own entry in Windows' list begins.
const OURS: &str = "Zakki";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line { There, Hidden, /** Hidden, but not by Zakki. */ ByOthers }
/// What Settings says about Notepad's line. Nothing where there is none, and nothing for a Zakki that isn't installed: no uninstaller would give the line back.
pub fn notepad_menu() -> Option<Line> { is_installed()?; let l = Place::real().notepad_line(); (l != Line::There || os::reg_there(HKEY_LOCAL_MACHINE, &format!("Software\\Classes\\PackagedCom\\ClassIndex\\{NOTEPAD}"))).then_some(l) }
/// The switch in Settings.
pub fn turn_notepad_menu() -> bool { let p = Place::real(); let ok = p.hide_notepad(p.notepad_line() == Line::There); refresh(); ok }
/// The installed Zakki, if this start is that one.
pub fn is_installed() -> Option<PathBuf> { let (e, me) = (Place::real().exe(), std::env::current_exe().ok()?); crate::find::same(&e, &me).then_some(e) }

// ---- the work ----

/// One setup at a time: the hub and Zakki's own update can start together.
struct Turn(windows_sys::Win32::Foundation::HANDLE);
impl Turn {
    fn take() -> Option<Turn> {
        let h = unsafe { CreateMutexW(null(), 0, os::wide("ZakkiSetup").as_ptr()) };
        // Held by a setup that broke off counts as free (0x80).
        (!h.is_null()).then(|| unsafe { (WaitForSingleObject(h, 60_000), Turn(h)) }).filter(|t| matches!(t.0, 0 | 0x80)).map(|t| t.1)
    }
}
impl Drop for Turn { fn drop(&mut self) { unsafe { windows_sys::Win32::System::Threading::ReleaseMutex(self.0); windows_sys::Win32::Foundation::CloseHandle(self.0); } } }
/// The Zakkis that were asked to close. A window writes to the problem log once more after it is gone from the screen.
struct Asked(Vec<(u32, HANDLE)>);
impl Asked {
    fn add(&mut self, h: HWND) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, &mut pid); }
        if pid == 0 || pid == std::process::id() || self.0.iter().any(|a| a.0 == pid) { return; }
        // One that runs as administrator can't be waited for. It keeps no log either.
        let p = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if !p.is_null() { self.0.push((pid, p)); }
    }
    /// Until all of them have ended. One that takes longer than this has got stuck, and nobody waits for that.
    fn wait(&self, ms: u64) { let t = Instant::now(); for a in &self.0 { unsafe { WaitForSingleObject(a.1, ms.saturating_sub(t.elapsed().as_millis() as u64) as u32); } } }
}
impl Drop for Asked { fn drop(&mut self) { for a in &self.0 { unsafe { CloseHandle(a.1); } } } }
/// Asks every open Zakki to close. Each keeps all its tabs first. An update leaves the helper, sticky notes and reminders
/// open: they run on from the old file until the next sign-in. So nothing has to be started out of sight or put back
/// among the programs that start with Windows, which is what an antivirus took the update for an attack for.
/// Nothing if one stays open.
/// What an uninstalling setup gives along with its WM_CLOSE: a window that closes then starts no update that waits.
pub const UNINSTALLING: usize = 0x5A6B;
fn close_open(update: bool) -> Option<Asked> {
    let all = [crate::class(), quick::CLASS, crate::stick::class(), crate::ring::CLASS];
    let mut asked = Asked(vec![]);
    // The helper has a window that nobody sees.
    let these = if update { &all[..2] } else { let h = unsafe { FindWindowW(w!("ZakkiHelper"), null()) }; if !h.is_null() { asked.add(h); } quick::stop(); &all[..] };
    for i in 0..200 {
        let v: Vec<_> = these.iter().flat_map(|&c| { let mut h = std::ptr::null_mut(); std::iter::from_fn(move || { h = unsafe { FindWindowExW(std::ptr::null_mut(), h, c, null()) }; (!h.is_null()).then_some(h) }) }).collect();
        if v.is_empty() { std::thread::sleep(Duration::from_millis(60)); return Some(asked); }
        for h in &v { asked.add(*h); }
        if i % 40 == 0 { for h in v { unsafe { PostMessageW(h, WM_CLOSE, if update { 0 } else { UNINSTALLING }, 0); } } }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}
/// Where a file goes that still runs. Seikatsu or Windows' own cleaning takes it from there.
fn aside() -> PathBuf { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()); std::env::temp_dir().join(format!("zakki-uninstalled-{}{t}.tmp", std::process::id())) }
/// The version before this one, once nothing runs from it.
pub fn tidy() { if let Some(e) = is_installed() { let _ = std::fs::remove_file(e.with_extension("old")); } }
/// Puts the new file in place and proves that it runs. If it does not, the old one comes back.
fn copy(me: &Path, to: &Path, works: impl Fn(&Path) -> bool) -> Result<(), &'static str> {
    const NO: &str = key("Zakki could not be copied. An antivirus may be holding it. Try again.");
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    std::fs::create_dir_all(to.parent().ok_or(NO)?).map_err(|_| NO)?;
    if crate::find::same(me, to) { return Ok(()); }
    // The helper may still run from the file before this one. That can't be deleted, but it can be moved.
    if old.exists() && std::fs::remove_file(&old).is_err() { let _ = std::fs::rename(&old, aside()); }
    std::fs::copy(me, &new).map_err(|_| NO)?;
    // What comes from the internet carries a mark, and Windows would ask about it at every start.
    let _ = std::fs::remove_file(format!("{}:Zone.Identifier", new.display()));
    let patient = |a: &Path, b: &Path| (0..40).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(100)); } std::fs::rename(a, b).is_ok() });
    let had = to.exists();
    if had && !patient(to, &old) { let _ = std::fs::remove_file(&new); return Err(NO); }
    if patient(&new, to) && works(to) { let _ = std::fs::remove_file(&old); return Ok(()); }
    let _ = std::fs::remove_file(to);
    let _ = std::fs::remove_file(&new);
    if had { patient(&old, to); return Err(tr("The new version did not start, so the old one is back.")); }
    Err(tr("Zakki did not start on this PC. An antivirus may have stopped it."))
}
fn types() -> impl Iterator<Item = &'static str> { LANGS.iter().flat_map(|l| l.ext.split(' ')).filter(|e| !e.is_empty() && !e.starts_with('/')) }
/// Types that run, play or open something of their own on a double-click. An editor that offers itself for them gets in the way:
/// Windows then asks what should open a .bat, with the editor as the only choice. "Edit in Zakki" in the menu still opens them.
const RUNS: &[&str] = &["bat", "cmd", "nt", "reg", "vbs", "js", "hta", "url", "py", "pyw", "ahk", "ahk2", "au3", "sh", "vhd", "ts", "mts", "xaml", "sln", "slnx"];
/// Offers Zakki for text files, in "Open with" and in Windows' list of default apps. What opens them now stays as it is.
fn offer(p: &Place) -> bool {
    let (exe, u) = (p.exe().display().to_string(), HKEY_CURRENT_USER);
    let open = format!("\"{exe}\" \"%1\"");
    let (file, app, caps, all) = (p.k("Classes\\Zakki.File"), p.k("Classes\\Applications\\zakki.exe"), p.k("Zakki\\Capabilities"), p.k("Classes\\*\\shell\\Zakki"));
    let ok = os::reg_put(u, &file, "", tr("Text file")) && os::reg_put(u, &format!("{file}\\DefaultIcon"), "", &format!("\"{exe}\",0")) && os::reg_put(u, &format!("{file}\\shell\\open\\command"), "", &open)
        && os::reg_put(u, &app, "FriendlyAppName", "Zakki") && os::reg_put(u, &format!("{app}\\shell\\open\\command"), "", &open)
        && os::reg_put(u, &all, "", tr("Edit in Zakki")) && os::reg_put(u, &all, "Icon", &format!("\"{exe}\"")) && os::reg_put(u, &format!("{all}\\command"), "", &open)
        && os::reg_put(u, &caps, "ApplicationName", "Zakki") && os::reg_put(u, &caps, "ApplicationDescription", tr("One light editor for notes, text and code")) && os::reg_put(u, &p.k("RegisteredApplications"), "Zakki", "Software\\Zakki\\Capabilities");
    for e in types() {
        let (dot, own, apps, files) = (format!(".{e}"), p.k(&format!("Classes\\.{e}")), format!("{app}\\SupportedTypes"), format!("{caps}\\FileAssociations"));
        let with = format!("{own}\\OpenWithProgids");
        // Up to 1.10.0 Zakki was offered for these too.
        if RUNS.contains(&e) { os::reg_cut(u, &apps, &dot); os::reg_cut(u, &files, &dot); os::reg_cut(u, &with, "Zakki.File"); os::reg_tidy(u, &with); os::reg_tidy(u, &own); continue; }
        os::reg_put(u, &apps, &dot, ""); os::reg_put(u, &files, &dot, "Zakki.File"); os::reg_put(u, &with, "Zakki.File", "");
    }
    ok
}
fn unoffer(p: &Place) {
    let u = HKEY_CURRENT_USER;
    for e in types() { let k = p.k(&format!("Classes\\.{e}")); os::reg_cut(u, &format!("{k}\\OpenWithProgids"), "Zakki.File"); os::reg_tidy(u, &format!("{k}\\OpenWithProgids")); os::reg_tidy(u, &k); }
    for k in ["Classes\\Zakki.File", "Classes\\Applications\\zakki.exe", "Classes\\*\\shell\\Zakki", "Zakki"] { os::reg_drop(u, &p.k(k)); }
    os::reg_cut(u, &p.k("RegisteredApplications"), "Zakki");
    p.hide_notepad(false);
}
/// What Windows lists under Installed apps.
fn entry(p: &Place) -> bool {
    let (k, x, u) = (p.entry(), p.exe().display().to_string(), HKEY_CURRENT_USER);
    let size = std::fs::metadata(p.exe()).map_or(0, |m| m.len() as u32 / 1024);
    [("DisplayName", "Zakki"), ("DisplayVersion", VERSION), ("Publisher", "invictus-1"), ("DisplayIcon", &x), ("InstallLocation", &p.dir.display().to_string()), ("UninstallString", &format!("\"{x}\" --uninstall")), ("QuietUninstallString", &format!("\"{x}\" --uninstall --silent"))].iter().all(|(n, v)| os::reg_put(u, &k, n, v))
        && [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", size)].iter().all(|(n, v)| os::reg_num(u, &k, n, *v))
}
fn refresh() { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()); } }

/// `desktop` says whether to have a shortcut there; nothing leaves it as it is. `step` hears how far it is.
pub fn install(p: &Place, me: &Path, desktop: Option<bool>, works: impl Fn(&Path) -> bool, step: impl Fn(usize)) -> Result<(), &'static str> {
    step(0);
    let turn = p.live.then(Turn::take);
    if let Some(None) = turn { return Err(tr("Another Zakki setup is still working. Try again in a minute.")); }
    if p.live && close_open(true).is_none() { return Err(tr("Zakki is still open. Close it and try again.")); }
    copy(me, &p.exe(), works)?;
    step(1);
    if let Some(l) = &p.links[0] { os::link(l, &p.exe(), tr("Notes, text and code")); }
    if let (Some(l), Some(on)) = (&p.links[1], desktop) { if on { os::link(l, &p.exe(), tr("Notes, text and code")); } else { let _ = std::fs::remove_file(l); } }
    step(2);
    if !offer(p) { return Err(tr("Zakki was copied, but Windows did not take its file types. Try again.")); }
    step(3);
    if !entry(p) { return Err(tr("Zakki was copied, but Windows did not add it to Installed apps. Try again.")); }
    if p.live { refresh(); }
    step(4);
    Ok(())
}

// ---- the problem log ----

/// What `problems.rs` makes, in a folder of its own.
const LOG: [&str; 3] = ["problems.txt", "problems.tmp", "open.txt"];
/// Where this person's Zakki keeps its settings and the problem log. An administrator goes by what Windows itself says: any
/// program can change the person's variables, and so lead an uninstaller with more rights to files that aren't Zakki's.
fn own_home(admin: bool) -> Option<PathBuf> {
    // Only worked out: making it here could make it through a link.
    if !admin { return Some(os::home_path()); }
    if std::env::var_os("ZAKKI_HOME").is_some() { return None; }
    use windows_sys::Win32::{Security::TOKEN_QUERY, System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32}};
    unsafe {
        // Only here, so that Zakki doesn't load it at every start.
        let f = GetProcAddress(LoadLibraryExW(w!("userenv.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32), c"GetUserProfileDirectoryW".as_ptr() as *const u8)?;
        let f: unsafe extern "system" fn(HANDLE, *mut u16, *mut u32) -> i32 = std::mem::transmute(f);
        let (mut t, mut b, mut n) = (null_mut(), [0u16; 600], 600);
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return None; }
        let ok = f(t, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(t);
        ok.then(|| PathBuf::from(os::text(&b)).join("AppData\\Local\\Zakki"))
    }
}
fn is_link(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()) }
/// Deletes a file, or a folder if nothing is in it. Of a link only the link itself, never what is behind it.
fn erase(p: &Path, folder: bool, admin: bool) {
    if admin { erase_here(p, folder); } else if !folder { let _ = std::fs::remove_file(p); } else if std::fs::remove_dir(p).is_err() && is_link(p) { let _ = std::fs::remove_file(p); }
}
/// The same for an administrator: only if the file that was opened is really in that place. Someone could put a link
/// on the way to it between a look and the deleting, so Windows is asked about the open file itself.
fn erase_here(p: &Path, folder: bool) {
    use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, Storage::FileSystem::*};
    unsafe {
        let h = CreateFileW(os::wpath(p).as_ptr(), DELETE | FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT | if folder { FILE_FLAG_BACKUP_SEMANTICS } else { 0 }, null_mut());
        if h == INVALID_HANDLE_VALUE { return; }
        let (mut b, mut i): (_, BY_HANDLE_FILE_INFORMATION) = ([0u16; 2000], std::mem::zeroed());
        let n = GetFinalPathNameByHandleW(h, b.as_mut_ptr(), 2000, 0);
        let here = n > 0 && n < 2000 && os::text(&b).to_lowercase() == format!("\\\\?\\{}", p.display()).to_lowercase();
        // A file that happens to have the folder's name isn't ours.
        let kind = !folder || GetFileInformationByHandle(h, &mut i) != 0 && i.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        let how = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE };
        if here && kind { SetFileInformationByHandle(h, FileDispositionInfoEx, &how as *const _ as *const _, size_of::<FILE_DISPOSITION_INFO_EX>() as u32); }
        CloseHandle(h);
    }
}
/// With `admin` nothing behind a link is even looked at, from the drive down.
fn plain(home: &Path, _admin: bool) -> bool { removal_root(home) }
/// Setups that were fetched for an update: an uninstalled Zakki has no use for them, and nothing would delete them.
fn forget_updates(home: &Path, admin: bool) {
    let dir = home.join("update");
    if !plain(home, admin) || is_link(&dir) { return; }
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().into_owned(); if crate::update::setup_number(&n).is_some() { erase(&f.path(), false, admin); } }
    erase(&dir, true, admin);
}
/// Deletes the problem log, as nothing would empty it any more: its own files and their folder, never whatever else is there.
/// Neither mode may follow a redirected home.
/// False if a part of it is still there, held by another program.
fn forget_problems(home: &Path, admin: bool) -> bool {
    let dir = home.join("Problems");
    if !plain(home, admin) { return true; }
    let there = |p: &Path| std::fs::symlink_metadata(p).is_ok();
    // Another program may be reading one of them, so this is tried for a second.
    for wait in [0, 100, 200, 300, 400] {
        std::thread::sleep(Duration::from_millis(wait));
        let mut v = vec![home.join(trouble::CRASH), home.join(trouble::SAVE)];
        // Zakki writes nothing behind a linked folder, so what is there isn't Zakki's.
        let linked = is_link(&dir);
        if !linked { v.extend(LOG.map(|f| dir.join(f))); }
        for f in &v { erase(f, false, admin); }
        erase(&dir, true, admin);
        let theirs = || !linked && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some());
        if !v.iter().any(|f| there(f)) && (!there(&dir) || theirs()) { return true; }
    }
    false
}

/// Notepad gets its place back first. Notes, settings and unsaved tabs stay. The problem log goes, and so does an update
/// that waits. What is left to say once it is done, if anything.
pub fn remove(p: &Place, h: HWND, step: impl Fn(usize)) -> Result<&'static str, &'static str> {
    let admin = trouble::raised();
    // Only the two folders themselves, and those above them. A linked Problems or update folder inside is left alone
    // further down, and without a data folder of its own (an administrator's, set by a variable) the log just stays.
    let data = p.home.clone().or_else(|| own_home(admin));
    if !removal_root(&p.dir) || data.as_ref().is_some_and(|d| !removal_root(d)) {
        return Err(tr("The program or data folder is linked or unreadable. Nothing was removed."));
    }
    step(0);
    if p.live { if p.key.is_empty() && notepad_on() { notepad_back(h); if notepad_on() { return Err(tr("Nothing changed: Windows did not get an administrator's OK to give Notepad its place back.")); } } }
    let asked = if p.live { Some(close_open(false).ok_or(tr("Zakki is still open. Close it and try again."))?) } else { None };
    unoffer(p);
    step(1);
    for l in p.links.iter().flatten() { let _ = std::fs::remove_file(l); }
    if p.live { p.stay(false); refresh(); }
    step(2);
    for e in ["exe", "old", "new"] {
        let f = p.exe().with_extension(e);
        if !f.exists() || std::fs::remove_file(&f).is_ok() { continue; }
        // This very file is running. It can't be deleted, but it can be moved.
        if std::fs::rename(&f, aside()).is_err() { return Err(tr("Zakki's file is in use. Try again in a moment.")); }
    }
    let _ = std::fs::remove_dir(&p.dir);
    os::reg_drop(HKEY_CURRENT_USER, &p.entry());
    // Now that none can start any more, and once the last one has ended: it would write the log again.
    if let Some(a) = asked { a.wait(4000); }
    let mut said = "";
    if let Some(h) = data {
        forget_updates(&h, admin);
        if !forget_problems(&h, admin) { said = tr("Zakki's list of problems couldn't be deleted, as another program has it open. It is in the Problems folder in %LOCALAPPDATA%\\Zakki, and you can delete it yourself."); }
    }
    step(3);
    Ok(said)
}
pub fn works(e: &Path) -> bool { os::run_out(e, "--check", 20_000) == Some(YES) }

/// Windows' own page for what opens which files. No program may choose that for the person.
pub fn choose_types(h: HWND) { os::run(h, "open", "ms-settings:defaultapps?registeredAppUser=Zakki", ""); }

// ---- Notepad's place ----
// Up to 1.6.0 Zakki could have Windows start it whenever anything started notepad.exe. Malware uses that same setting, so
// antivirus programs remove whoever writes there, and then Windows may look for a file that is gone. Zakki no longer
// takes the place. It only still answers where it has it, and gives it back.

const IFEO: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe";
fn safe() -> Option<PathBuf> { Some(PathBuf::from(os::reg_get(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir")?).join("Zakki").join("zakki.exe")) }
/// An older Zakki's entry is still there, whether or not its file is.
pub fn notepad_on() -> bool { safe().is_some_and(|e| os::reg_get(HKEY_LOCAL_MACHINE, IFEO, "Debugger").is_some_and(|v| v == value(&e))) }
fn value(e: &Path) -> String { format!("\"{}\" --notepad", e.display()) }
/// Asks for an administrator to give Notepad its place back, and gives what to tell the person.
pub fn notepad_back(h: HWND) -> &'static str {
    match std::env::current_exe().ok().and_then(|e| os::run_wait(h, "runas", &e, "--notepad-off")) { Some(0) => tr("Notepad is back"), None => tr("Nothing changed: Windows did not get an administrator's OK"), _ => tr("Windows or an antivirus did not allow it") }
}
fn give_back() -> Option<()> {
    let (l, exe) = (HKEY_LOCAL_MACHINE, safe()?);
    if notepad_on() { let ok = match os::reg_get(l, IFEO, "ZakkiBefore") { Some(o) => os::reg_put(l, IFEO, "Debugger", &o), None => os::reg_cut(l, IFEO, "Debugger") }; if !ok { return None; } }
    if os::reg_get_num(l, IFEO, "ZakkiFilter") == Some(1) { os::reg_num(l, IFEO, "UseFilter", 1); }
    for n in ["ZakkiBefore", "ZakkiFilter"] { os::reg_cut(l, IFEO, n); }
    os::reg_tidy(l, IFEO);
    // A copy that is open right now stays until the next time.
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_dir(exe.parent()?);
    Some(())
}
/// The command line after this program's own name. True if Windows started it in Notepad's place: then Notepad's name is gone too.
pub fn after_me(raw: &str) -> (&str, bool) {
    let cut = |s: &'_ str| -> usize { let s2 = s.trim_start(); let lead = s.len() - s2.len(); lead + if let Some(q) = s2.strip_prefix('"') { q.find('"').map_or(s2.len(), |i| i + 2) } else { s2.find(' ').unwrap_or(s2.len()) } };
    let rest = raw[cut(raw)..].trim_start();
    match rest.strip_prefix("--notepad").filter(|r| r.is_empty() || r.starts_with(' ')) { Some(r) => (r[cut(r)..].trim_start(), true), None => (rest, false) }
}
/// The copy in Program Files starts the person's own Zakki, and waits as long as it does.
pub fn hand_over(raw: &str) -> bool {
    let me = std::env::current_exe().ok();
    if !me.is_some_and(|m| safe().is_some_and(|s| crate::find::same(&m, &s))) || os::elevated(None) != Some(false) { return false; }
    let e = Place::real().exe();
    let args = raw.split_once("--notepad").map_or(String::new(), |a| format!("--notepad{}", a.1));
    let Some((h, pid)) = e.is_file().then(|| os::begin(&e, &args, 0)).flatten() else { return false };
    unsafe { AllowSetForegroundWindow(pid); windows_sys::Win32::System::Threading::WaitForSingleObject(h, u32::MAX); }
    true
}

// ---- starts that are not for writing ----

pub fn from_args(a: &[String]) -> Option<i32> {
    let one = a.get(1).map_or("", |s| s);
    let has = |s: &str| a.iter().skip(1).any(|x| x == s);
    let code = |ok: bool| Some(!ok as i32);
    match one {
        "--notepad" => return None,
        // Everything a window needs, short of showing it.
        "--check" => { let mut cv = crate::gfx::Canvas::new(1.0, 0); cv.resize(40, 20); return Some(if cv.width(crate::gfx::BODY, "Zakki") > 10 { YES as i32 } else { 1 }); }
        "--notepad-off" => return code(give_back().is_some()),
        // Saving as administrator: exactly the bytes the person's own Zakki wrote down, or nothing.
        "--put" => { let (hash, from, to) = (a.get(2)?, a.get(3)?, a.get(4)?); let b = std::fs::read(from).ok()?; return code(os::hex(&os::sha256(&b)) == *hash && os::write(Path::new(to), true, |w| w.write_all(&b)).is_ok()); }
        _ => {}
    }
    let named = std::env::current_exe().ok()?.file_stem()?.to_string_lossy().to_lowercase().contains("setup");
    let mode = if one == "--uninstall" { Mode::Remove } else if one == "--update" { Mode::Update } else if one == "--setup" || named { Mode::Install } else { return None };
    if has("--silent") {
        let p = Place::real();
        return code(match mode { Mode::Remove => remove(&p, std::ptr::null_mut(), |_| {}).map(|_| ()), _ => install(&p, &std::env::current_exe().ok()?, None, works, |_| {}) }.is_ok());
    }
    scene::run(mode);
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// In a folder and a registry key of its own.
    #[test]
    fn installs_updates_and_removes() {
        let dir = std::env::temp_dir().join(format!("zakki setup {}", std::process::id()));
        let key = format!("Software\\ZakkiTest{}\\", std::process::id());
        let p = Place { dir: dir.join("in"), links: [Some(dir.join("a.lnk")), Some(dir.join("b.lnk"))], key: key.clone(), live: false, home: Some(dir.join("home")) };
        std::fs::create_dir_all(&dir).unwrap();
        let (left, log) = made_up(&dir.join("home"));
        let me = dir.join("Zakki-Setup.exe");
        std::fs::write(&me, "one").unwrap();
        let steps = std::cell::RefCell::new(vec![]);
        install(&p, &me, Some(true), |e| e.exists(), |s| steps.borrow_mut().push(s)).unwrap();
        assert_eq!(*steps.borrow(), [0, 1, 2, 3, 4]);
        assert!(dir.join("a.lnk").exists() && dir.join("b.lnk").exists());
        let get = |k: String, n: &str| os::reg_get(HKEY_CURRENT_USER, &k, n);
        assert_eq!(get(p.entry(), "DisplayVersion").as_deref(), Some(VERSION));
        assert!(get(p.k("Classes\\.txt\\OpenWithProgids"), "Zakki.File").is_some());
        assert!(get(p.k("Classes\\.bat\\OpenWithProgids"), "Zakki.File").is_none() && RUNS.iter().all(|r| types().any(|t| t == *r)));
        os::reg_put(HKEY_CURRENT_USER, &p.k("Classes\\.bat\\OpenWithProgids"), "Zakki.File", "");
        assert!(p.notepad_line() == Line::There, "installing hides nothing by itself");
        p.hide_notepad(true);
        // An update that does not start gives way to the old version.
        std::fs::write(&me, "two").unwrap();
        assert!(install(&p, &me, None, |_| false, |_| {}).is_err());
        assert_eq!(std::fs::read_to_string(p.exe()).unwrap(), "one");
        install(&p, &me, None, |_| true, |_| {}).unwrap();
        assert_eq!(std::fs::read_to_string(p.exe()).unwrap(), "two");
        assert!(get(p.k("Classes\\.bat\\OpenWithProgids"), "Zakki.File").is_none());
        assert!(log.iter().all(|f| f.exists()), "installing and updating keep the log");
        assert_eq!(p.notepad_line(), Line::Hidden, "an update leaves the switch as it is");
        // An update that was fetched and waits.
        let up = dir.join("home/update");
        std::fs::create_dir_all(&up).unwrap();
        for f in ["Zakki-Setup-9.9.9.exe", "Zakki-Setup-9.9.9.exe.sig"] { std::fs::write(up.join(f), "x").unwrap(); }
        assert_eq!(remove(&p, std::ptr::null_mut(), |_| {}), Ok(""));
        assert!(!up.exists(), "the waiting update goes too");
        assert!(!os::reg_there(HKEY_CURRENT_USER, &p.blocked()), "Notepad's line is back");
        assert!(!p.dir.exists() && !dir.join("a.lnk").exists() && get(p.entry(), "DisplayName").is_none() && get(p.k("Classes\\.txt\\OpenWithProgids"), "Zakki.File").is_none());
        assert!(!dir.join("home/Problems").exists() && !log.iter().any(|f| f.exists()) && left.iter().all(|f| f.exists()));
        std::fs::remove_dir_all(dir).unwrap();
        os::reg_drop(HKEY_CURRENT_USER, key.trim_end_matches('\\'));
    }
    /// Notepad's line in the menu of a right click, with a made-up branch.
    #[test]
    fn notepads_line_goes_and_comes_back_as_it_was() {
        let (u, key) = (HKEY_CURRENT_USER, format!("Software\\ZakkiTestLine{}\\", std::process::id()));
        let p = Place { dir: std::env::temp_dir().join("zakki none"), links: [None, None], key: key.clone(), live: false, home: None };
        let (list, ours) = (p.blocked(), || os::reg_get(u, &p.blocked(), NOTEPAD));
        // Giving back what was never taken changes nothing.
        assert!(p.notepad_line() == Line::There && p.hide_notepad(false) && !os::reg_there(u, &list));
        // Without a list before: it is gone again afterwards. Twice the same makes no difference.
        assert!(p.hide_notepad(true) && p.hide_notepad(true) && p.notepad_line() == Line::Hidden);
        assert!(p.hide_notepad(false) && p.notepad_line() == Line::There && !os::reg_there(u, &list));
        // With an empty list before: that stays.
        assert!(os::reg_put(u, &list, "x", "") && os::reg_cut(u, &list, "x") && os::reg_there(u, &list));
        assert!(p.hide_notepad(true) && p.hide_notepad(false) && os::reg_there(u, &list));
        // Someone else's entries stay, also one that came while Zakki's was there.
        assert!(p.hide_notepad(true) && os::reg_put(u, &list, "{00000000-0000-0000-0000-000000000001}", "other"));
        unoffer(&p);
        assert!(ours().is_none() && os::reg_get(u, &list, "{00000000-0000-0000-0000-000000000001}").as_deref() == Some("other"));
        // Hidden by hand or by another program: Zakki leaves it, also when it is removed.
        for v in ["", "Notepad"] {
            os::reg_put(u, &list, NOTEPAD, v);
            assert_eq!(p.notepad_line(), Line::ByOthers);
            assert!(p.hide_notepad(true) && p.hide_notepad(false));
            unoffer(&p);
            assert_eq!(ours().as_deref(), Some(v));
        }
        assert!(os::reg_cut(u, &list, NOTEPAD) && os::reg_num(u, &list, NOTEPAD, 7));
        assert!(p.hide_notepad(true) && p.notepad_line() == Line::ByOthers && os::reg_get_num(u, &list, NOTEPAD) == Some(7));
        os::reg_drop(u, key.trim_end_matches('\\'));
        assert!(!os::reg_there(u, key.trim_end_matches('\\')));
    }
    /// What a Zakki's folder has in it: what has to stay, and the problem log.
    fn made_up(home: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
        for d in ["Problems", "tabs", "sticks", "notes"] { std::fs::create_dir_all(home.join(d)).unwrap(); }
        let put = |v: &[&str]| v.iter().map(|f| { let f = home.join(f); std::fs::write(&f, "x").unwrap(); f }).collect::<Vec<_>>();
        (put(&["settings.txt", "session.txt", "quick.txt", "tabs/1.txt", "sticks/1.txt", "notes/a.md", "notes/problems.txt", "problems.txt"]), put(&["Problems/problems.txt", "Problems/problems.tmp", "Problems/open.txt", trouble::CRASH, trouble::SAVE]))
    }
    fn junction(at: &Path, to: &Path) { assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success()); }
    /// A folder of its own, by the name that Windows itself has for it.
    fn room(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("zakki forget {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        PathBuf::from(d.canonicalize().unwrap().to_string_lossy().trim_start_matches("\\\\?\\"))
    }
    #[test]
    fn only_the_problem_log_goes() {
        let d = room("log");
        for admin in [false, true] {
            let home = d.join(format!("日本 {admin}"));
            let (left, log) = made_up(&home);
            // Also one that is marked read-only.
            let mut r = std::fs::metadata(&log[0]).unwrap().permissions();
            r.set_readonly(true);
            std::fs::set_permissions(&log[0], r).unwrap();
            forget_problems(&home, admin);
            assert!(!home.join("Problems").exists() && !log.iter().any(|f| f.exists()) && left.iter().all(|f| f.exists()), "{admin}");
            forget_problems(&d.join("nowhere"), admin);
            // Someone else's file in the folder stays, and the folder with it.
            let (_, log) = made_up(&home);
            let theirs = home.join("Problems/theirs.txt");
            std::fs::write(&theirs, "x").unwrap();
            forget_problems(&home, admin);
            let still: Vec<_> = log.iter().filter(|f| f.exists()).collect();
            assert!(theirs.exists() && still.is_empty() && left.iter().all(|f| f.exists()), "{admin} {still:?}");
            // Then there is nothing to wait for. The quickest of a few, as a busy PC can take its time over one.
            let quick = (0..5).map(|_| { let t = Instant::now(); forget_problems(&home, admin); t.elapsed() }).min().unwrap();
            assert!(quick < Duration::from_millis(900), "{admin} {quick:?}");
            // A file by the folder's name isn't ours.
            std::fs::remove_dir_all(home.join("Problems")).unwrap();
            std::fs::write(home.join("Problems"), "x").unwrap();
            forget_problems(&home, admin);
            assert!(home.join("Problems").is_file(), "{admin}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn nothing_behind_a_link_goes() {
        let d = room("links");
        for admin in [false, true] {
            let (home, other) = (d.join(format!("home {admin}")), d.join(format!("other {admin}")));
            let (_, log) = made_up(&other);
            let whole = || log.iter().all(|f| f.exists());
            // The folder of the log is a link: only that goes.
            made_up(&home);
            std::fs::remove_dir_all(home.join("Problems")).unwrap();
            junction(&home.join("Problems"), &other.join("Problems"));
            forget_problems(&home, admin);
            assert!(std::fs::symlink_metadata(home.join("Problems")).is_err() && whole() && !home.join(trouble::CRASH).exists(), "{admin}");
            // Files that are links. Windows only lets some people make those.
            made_up(&home);
            let mine = [home.join("Problems/problems.txt"), home.join(trouble::SAVE)];
            for f in &mine { std::fs::remove_file(f).unwrap(); if std::os::windows::fs::symlink_file(&log[0], f).is_err() { std::fs::hard_link(&log[0], f).unwrap(); } }
            forget_problems(&home, admin);
            assert!(mine.iter().all(|f| std::fs::symlink_metadata(f).is_err()) && whole() && !home.join("Problems").exists(), "{admin}");
            // A link further up. The person may have made it, but for an administrator anyone may have.
            std::fs::remove_dir_all(&home).unwrap();
            junction(&home, &other);
            forget_problems(&home, admin);
            assert!(whole(), "{admin}");
        }
        // Put there after the look from the drive down, it still doesn't lead an administrator away.
        let way = d.join("home true");
        assert!(way.join("Problems/problems.txt").exists());
        erase_here(&way.join("Problems/problems.txt"), false);
        erase_here(&way.join(trouble::CRASH), false);
        assert!(d.join("other true/Problems/problems.txt").exists() && d.join("other true").join(trouble::CRASH).exists());
        for a in ["home true", "home false"] { std::fs::remove_dir(d.join(a)).unwrap(); }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Only the folder itself and those above it count: a link inside it, or a folder not made yet, stops nothing.
    #[test]
    fn a_linked_folder_inside_stops_nothing() {
        let d = room("roots");
        let (home, other) = (d.join("home"), d.join("other"));
        std::fs::create_dir_all(&other).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        junction(&home.join("Problems"), &other);
        junction(&home.join("update"), &other);
        assert!(removal_root(&home) && removal_root(&d.join("not yet")));
        junction(&d.join("linked"), &home);
        assert!(!removal_root(&d.join("linked")) && !removal_root(&d.join("linked").join("Problems")));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_file_in_use_holds_nothing_up() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = room("busy");
        for admin in [false, true] {
            let home = d.join(admin.to_string());
            let (left, log) = made_up(&home);
            let hold = || std::fs::OpenOptions::new().read(true).share_mode(0).open(&log[0]).unwrap();
            let held = hold();
            let t = Instant::now();
            assert!(!forget_problems(&home, admin), "says what is left");
            assert!(t.elapsed() < Duration::from_secs(5) && log[0].exists() && !log[1..].iter().any(|f| f.exists()), "{admin}");
            drop(held);
            // One that is free again soon goes too.
            let held = hold();
            let t = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(250)); drop(held); });
            assert!(forget_problems(&home, admin));
            t.join().unwrap();
            assert!(!home.join("Problems").exists() && left.iter().all(|f| f.exists()), "{admin}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Only looks. The real folder is what Windows and the variables agree on, unless someone moved it.
    #[test]
    fn an_administrator_asks_windows_for_the_folder() {
        assert_eq!(own_home(false).unwrap(), os::home());
        if std::env::var_os("ZAKKI_HOME").is_some() { return assert!(own_home(true).is_none()); }
        let h = own_home(true).unwrap();
        assert!(h.is_absolute() && h.ends_with("AppData\\Local\\Zakki") && h.ancestors().nth(3).unwrap().is_dir(), "{h:?}");
    }
    /// Those that were asked to close are waited for, and a stuck one not for long.
    #[test]
    fn waits_for_the_last_one() {
        let mut c = std::process::Command::new(os::windows("System32\\PING.EXE")).args(["-n", "3", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let a = Asked(vec![(c.id(), unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, c.id()) })]);
        let t = Instant::now();
        a.wait(200);
        assert!(c.try_wait().unwrap().is_none() && t.elapsed() < Duration::from_millis(1500));
        a.wait(30_000);
        assert!(c.try_wait().unwrap().is_some());
    }
    #[test]
    fn reads_notepads_command_line() {
        assert_eq!(after_me("\"C:\\Program Files\\Zakki\\zakki.exe\" --notepad \"C:\\Windows\\system32\\notepad.exe\" C:\\a b.txt"), ("C:\\a b.txt", true));
        assert_eq!(after_me("zakki.exe --notepad notepad.exe"), ("", true));
        assert_eq!(after_me("zakki.exe --notepad.txt"), ("--notepad.txt", false));
        assert_eq!(after_me("\"z k.exe\"  a.txt"), ("a.txt", false));
        assert_eq!(after_me("z.exe"), ("", false));
        assert!(from_args(&["z".into(), "--notepad".into(), "x".into(), "--uninstall".into()]).is_none());
    }
}

/// Check before closing the app, changing registration or removing any shortcuts.
/// A missing leaf is normal. An unreadable or redirected ancestor is not. Only junctions and symbolic links lead
/// elsewhere: a folder that OneDrive or another cloud service keeps is an ordinary folder.
fn removal_root(root: &std::path::Path) -> bool {
    removal_chain(root, |p| match std::fs::symlink_metadata(p) {
        Ok(m) => m.is_dir() && !m.file_type().is_symlink(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}
fn removal_chain(root: &std::path::Path, check: impl FnMut(&std::path::Path) -> bool) -> bool {
    use std::path::{Component, Prefix};
    root.is_absolute() && matches!(root.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && root.file_name().is_some()
        && !root.to_string_lossy().split(['/', '\\']).skip(1).any(|s| s.contains(':') || s.ends_with([' ', '.']))
        && root.ancestors().collect::<Vec<_>>().into_iter().rev().all(check)
}

#[test]
fn both_modes_stop_before_a_linked_root() {
    use std::path::Path;
    let root = Path::new(r"Q:\Sample\Books\Local");
    assert!(removal_chain(root, |_| true));
    for denied in root.ancestors() {
        let mut reached = false;
        assert!(!removal_chain(root, |p| {
            assert!(!reached);
            reached = p == denied;
            !reached
        }));
        assert!(reached);
    }
    for bad in [r"relative", r"Q:\Sample\..\Local", r"Q:\Sample. \Local", r"Q:\", r"\\server\share\App"] {
        assert!(!removal_chain(Path::new(bad), |_| true));
    }
}
