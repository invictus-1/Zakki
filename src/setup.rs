//! Installing, updating and removing Zakki, and taking Notepad's place. Setup is Zakki itself: named "Zakki-Setup.exe"
//! it opens the setup window, and installing copies that same file. Nothing is packed inside it, and no administrator
//! is needed, except for Notepad's place.
use crate::{lang::LANGS, os, quick, scene, update::VERSION};
use std::{path::{Path, PathBuf}, ptr::null, time::Duration};
use windows_sys::Win32::{Foundation::HWND, System::Registry::*, UI::{Shell::*, WindowsAndMessaging::*}};

/// What a Zakki that works answers when asked.
const YES: u32 = 77;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Install, Update, Remove }

// ---- where things are ----

/// Where Zakki goes. A test uses a folder and a key of its own.
pub struct Place { dir: PathBuf, links: [Option<PathBuf>; 2], key: String, /** With open windows to close and a helper to start. */ live: bool }
impl Place {
    pub fn real() -> Place {
        // For trying the whole setup out without installing anything. Never in a real build.
        if let Some(d) = std::env::var_os("ZAKKI_PLACE").filter(|_| cfg!(debug_assertions)).map(PathBuf::from) { return Place { links: [Some(d.join("start.lnk")), Some(d.join("desktop.lnk"))], dir: d.join("Zakki"), key: "Software\\ZakkiTest\\".into(), live: true }; }
        let l = |p: Option<PathBuf>| p.map(|p| p.join("Zakki.lnk")); Place { dir: PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Zakki"), links: [l(os::programs()), l(os::desktop())], key: String::new(), live: true }
    }
    pub fn exe(&self) -> PathBuf { self.dir.join("zakki.exe") }
    fn k(&self, s: &str) -> String { format!("{}Software\\{s}", self.key) }
    fn run(&self) -> String { self.k("Microsoft\\Windows\\CurrentVersion\\Run") }
    /// The helper for the quick note starts with Windows, or no longer does.
    pub fn stay(&self, on: bool) { if on { os::reg_put(HKEY_CURRENT_USER, &self.run(), "Zakki", &format!("\"{}\" --stay", self.exe().display())); } else { os::reg_cut(HKEY_CURRENT_USER, &self.run(), "Zakki"); } }
    fn entry(&self) -> String { self.k("Microsoft\\Windows\\CurrentVersion\\Uninstall\\Zakki") }
}
/// The installed Zakki, if this start is that one.
pub fn is_installed() -> Option<PathBuf> { let (e, me) = (Place::real().exe(), std::env::current_exe().ok()?); crate::find::same(&e, &me).then_some(e) }

// ---- the work ----

/// Asks every open Zakki to close. Each keeps all its tabs first.
fn close_open() -> bool {
    quick::stop();
    for i in 0..200 {
        let v: Vec<_> = [crate::CLASS, quick::CLASS, crate::stick::CLASS].into_iter().flat_map(|c| { let mut h = std::ptr::null_mut(); std::iter::from_fn(move || { h = unsafe { FindWindowExW(std::ptr::null_mut(), h, c, null()) }; (!h.is_null()).then_some(h) }) }).collect();
        if v.is_empty() { std::thread::sleep(Duration::from_millis(60)); return true; }
        if i % 40 == 0 { for h in v { unsafe { PostMessageW(h, WM_CLOSE, 0, 0); } } }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}
/// Puts the new file in place and proves that it runs. If it does not, the old one comes back.
fn copy(me: &Path, to: &Path, works: impl Fn(&Path) -> bool) -> Result<(), &'static str> {
    const NO: &str = "Zakki could not be copied. An antivirus may be holding it. Try again.";
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    std::fs::create_dir_all(to.parent().ok_or(NO)?).map_err(|_| NO)?;
    if crate::find::same(me, to) { return Ok(()); }
    let _ = std::fs::remove_file(&old);
    std::fs::copy(me, &new).map_err(|_| NO)?;
    // What comes from the internet carries a mark, and Windows would ask about it at every start.
    let _ = std::fs::remove_file(format!("{}:Zone.Identifier", new.display()));
    let patient = |a: &Path, b: &Path| (0..40).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(100)); } std::fs::rename(a, b).is_ok() });
    let had = to.exists();
    if had && !patient(to, &old) { let _ = std::fs::remove_file(&new); return Err(NO); }
    if patient(&new, to) && works(to) { let _ = std::fs::remove_file(&old); return Ok(()); }
    let _ = std::fs::remove_file(to);
    let _ = std::fs::remove_file(&new);
    if had { patient(&old, to); return Err("The new version did not start, so the old one is back."); }
    Err("Zakki did not start on this PC. An antivirus may have stopped it.")
}
fn types() -> impl Iterator<Item = &'static str> { LANGS.iter().flat_map(|l| l.ext.split(' ')).filter(|e| !e.is_empty() && !e.starts_with('/')) }
/// Offers Zakki for text files, in "Open with" and in Windows' list of default apps. What opens them now stays as it is.
fn offer(p: &Place) -> bool {
    let (exe, u) = (p.exe().display().to_string(), HKEY_CURRENT_USER);
    let open = format!("\"{exe}\" \"%1\"");
    let (file, app, caps, all) = (p.k("Classes\\Zakki.File"), p.k("Classes\\Applications\\zakki.exe"), p.k("Zakki\\Capabilities"), p.k("Classes\\*\\shell\\Zakki"));
    let ok = os::reg_put(u, &file, "", "Text file") && os::reg_put(u, &format!("{file}\\DefaultIcon"), "", &format!("\"{exe}\",0")) && os::reg_put(u, &format!("{file}\\shell\\open\\command"), "", &open)
        && os::reg_put(u, &app, "FriendlyAppName", "Zakki") && os::reg_put(u, &format!("{app}\\shell\\open\\command"), "", &open)
        && os::reg_put(u, &all, "", "Edit with Zakki") && os::reg_put(u, &all, "Icon", &format!("\"{exe}\"")) && os::reg_put(u, &format!("{all}\\command"), "", &open)
        && os::reg_put(u, &caps, "ApplicationName", "Zakki") && os::reg_put(u, &caps, "ApplicationDescription", "One light editor for notes, text and code") && os::reg_put(u, &p.k("RegisteredApplications"), "Zakki", "Software\\Zakki\\Capabilities");
    for e in types() { os::reg_put(u, &format!("{app}\\SupportedTypes"), &format!(".{e}"), ""); os::reg_put(u, &format!("{caps}\\FileAssociations"), &format!(".{e}"), "Zakki.File"); os::reg_put(u, &p.k(&format!("Classes\\.{e}\\OpenWithProgids")), "Zakki.File", ""); }
    ok
}
fn unoffer(p: &Place) {
    let u = HKEY_CURRENT_USER;
    for e in types() { let k = p.k(&format!("Classes\\.{e}")); os::reg_cut(u, &format!("{k}\\OpenWithProgids"), "Zakki.File"); os::reg_tidy(u, &format!("{k}\\OpenWithProgids")); os::reg_tidy(u, &k); }
    for k in ["Classes\\Zakki.File", "Classes\\Applications\\zakki.exe", "Classes\\*\\shell\\Zakki", "Zakki"] { os::reg_drop(u, &p.k(k)); }
    os::reg_cut(u, &p.k("RegisteredApplications"), "Zakki");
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
    if p.live && !close_open() { return Err("Zakki is still open. Close it and try again."); }
    let ready = copy(me, &p.exe(), works);
    if let Err(e) = ready { if p.live && p.exe().exists() && quick::wanted() { os::start(&p.exe(), "--stay"); } return Err(e); }
    step(1);
    if let Some(l) = &p.links[0] { os::link(l, &p.exe(), "Notes, text and code"); }
    if let (Some(l), Some(on)) = (&p.links[1], desktop) { if on { os::link(l, &p.exe(), "Notes, text and code"); } else { let _ = std::fs::remove_file(l); } }
    step(2);
    if !offer(p) { return Err("Zakki was copied, but Windows did not take its file types. Try again."); }
    step(3);
    if !entry(p) { return Err("Zakki was copied, but Windows did not add it to Installed apps. Try again."); }
    if p.live { refresh(); if quick::wanted() { p.stay(true); os::start(&p.exe(), "--stay"); } }
    step(4);
    Ok(())
}
/// Notepad gets its place back first. Notes, settings and unsaved tabs stay.
pub fn remove(p: &Place, h: HWND, step: impl Fn(usize)) -> Result<(), &'static str> {
    step(0);
    if p.live { if notepad_on() { ask_notepad(h, false); if notepad_on() { return Err("Nothing changed: Windows did not get an administrator's OK to give Notepad its place back."); } } if !close_open() { return Err("Zakki is still open. Close it and try again."); } }
    unoffer(p);
    step(1);
    for l in p.links.iter().flatten() { let _ = std::fs::remove_file(l); }
    if p.live { p.stay(false); refresh(); }
    step(2);
    for e in ["exe", "old", "new"] {
        let f = p.exe().with_extension(e);
        if !f.exists() || std::fs::remove_file(&f).is_ok() { continue; }
        // This very file is running. It can be moved, and goes a moment after this ends.
        let to = std::env::temp_dir().join(format!("zakki-{}.tmp", std::process::id()));
        if std::fs::rename(&f, &to).is_err() { return Err("Zakki's file is in use. Try again in a moment."); }
        let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\cmd.exe");
        let t = to.display().to_string();
        if !t.contains(['%', '&', '^', '"']) { os::begin(&cmd, &format!("/d /c \"for /l %i in (1,1,60) do @if exist \"{t}\" (ping -n 2 127.0.0.1 >nul & del /f /q \"{t}\" >nul 2>nul)\""), 0x0800_0000); }
    }
    let _ = std::fs::remove_dir(&p.dir);
    os::reg_drop(HKEY_CURRENT_USER, &p.entry());
    step(3);
    Ok(())
}
pub fn works(e: &Path) -> bool { os::run_out(e, "--check", 20_000) == Some(YES) }

// ---- Notepad's place ----
// Windows starts the program named here whenever anything starts notepad.exe. It may start it as administrator, so it
// must be a file that only an administrator can change: a copy in Program Files. Without administrator rights that
// copy hands over to the person's own Zakki at once.

const IFEO: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\notepad.exe";
fn safe() -> Option<PathBuf> { Some(PathBuf::from(os::reg_get(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion", "ProgramFilesDir")?).join("Zakki").join("zakki.exe")) }
pub fn notepad_on() -> bool { safe().is_some_and(|e| e.is_file() && os::reg_get(HKEY_LOCAL_MACHINE, IFEO, "Debugger").is_some_and(|v| v == value(&e))) }
fn value(e: &Path) -> String { format!("\"{}\" --notepad", e.display()) }
/// Asks for an administrator, and gives what to tell the person.
pub fn ask_notepad(h: HWND, on: bool) -> &'static str {
    let c = std::env::current_exe().ok().and_then(|e| os::run_wait(h, "runas", &e, if on { "--notepad-on" } else { "--notepad-off" }));
    match (c, on) { (Some(0), true) => "Zakki opens instead of Notepad", (Some(0), false) => "Notepad is back", (None, _) => "Nothing changed: Windows did not get an administrator's OK", _ => "Windows or an antivirus did not allow it" }
}
fn take(on: bool) -> Option<()> {
    let (l, exe) = (HKEY_LOCAL_MACHINE, safe()?);
    if on {
        copy(&std::env::current_exe().ok()?, &exe, works).ok()?;
        // Another program that has the place gets it back later.
        if let Some(o) = os::reg_get(l, IFEO, "Debugger").filter(|o| *o != value(&exe)) { os::reg_put(l, IFEO, "ZakkiBefore", &o); }
        // Windows 11 looks past this key unless its filter is off.
        if os::reg_get_num(l, IFEO, "UseFilter") == Some(1) { os::reg_num(l, IFEO, "ZakkiFilter", 1); os::reg_num(l, IFEO, "UseFilter", 0); }
        if os::reg_put(l, IFEO, "Debugger", &value(&exe)) && notepad_on() { return Some(()); }
        take(false);
        return None;
    }
    if os::reg_get(l, IFEO, "Debugger").is_some_and(|v| v == value(&exe)) { let ok = match os::reg_get(l, IFEO, "ZakkiBefore") { Some(o) => os::reg_put(l, IFEO, "Debugger", &o), None => os::reg_cut(l, IFEO, "Debugger") }; if !ok { return None; } }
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
        "--notepad-on" | "--notepad-off" => return code(take(one == "--notepad-on").is_some()),
        // Saving as administrator: exactly the bytes the person's own Zakki wrote down, or nothing.
        "--put" => { let (hash, from, to) = (a.get(2)?, a.get(3)?, a.get(4)?); let b = std::fs::read(from).ok()?; return code(os::hex(&os::sha256(&b)) == *hash && os::write(Path::new(to), true, |w| w.write_all(&b)).is_ok()); }
        _ => {}
    }
    let named = std::env::current_exe().ok()?.file_stem()?.to_string_lossy().to_lowercase().contains("setup");
    let mode = if one == "--uninstall" { Mode::Remove } else if one == "--update" { Mode::Update } else if one == "--setup" || named { Mode::Install } else { return None };
    if has("--silent") {
        let p = Place::real();
        return code(match mode { Mode::Remove => remove(&p, std::ptr::null_mut(), |_| {}), _ => install(&p, &std::env::current_exe().ok()?, None, works, |_| {}) }.is_ok());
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
        let p = Place { dir: dir.join("in"), links: [Some(dir.join("a.lnk")), Some(dir.join("b.lnk"))], key: key.clone(), live: false };
        std::fs::create_dir_all(&dir).unwrap();
        let me = dir.join("Zakki-Setup.exe");
        std::fs::write(&me, "one").unwrap();
        let steps = std::cell::RefCell::new(vec![]);
        install(&p, &me, Some(true), |e| e.exists(), |s| steps.borrow_mut().push(s)).unwrap();
        assert_eq!(*steps.borrow(), [0, 1, 2, 3, 4]);
        assert!(dir.join("a.lnk").exists() && dir.join("b.lnk").exists());
        let get = |k: String, n: &str| os::reg_get(HKEY_CURRENT_USER, &k, n);
        assert_eq!(get(p.entry(), "DisplayVersion").as_deref(), Some(VERSION));
        assert!(get(p.k("Classes\\.txt\\OpenWithProgids"), "Zakki.File").is_some());
        // An update that does not start gives way to the old version.
        std::fs::write(&me, "two").unwrap();
        assert!(install(&p, &me, None, |_| false, |_| {}).is_err());
        assert_eq!(std::fs::read_to_string(p.exe()).unwrap(), "one");
        install(&p, &me, None, |_| true, |_| {}).unwrap();
        assert_eq!(std::fs::read_to_string(p.exe()).unwrap(), "two");
        remove(&p, std::ptr::null_mut(), |_| {}).unwrap();
        assert!(!p.dir.exists() && !dir.join("a.lnk").exists() && get(p.entry(), "DisplayName").is_none() && get(p.k("Classes\\.txt\\OpenWithProgids"), "Zakki.File").is_none());
        std::fs::remove_dir_all(dir).unwrap();
        os::reg_drop(HKEY_CURRENT_USER, key.trim_end_matches('\\'));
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
