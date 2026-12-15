//! The problem log's place in Zakki: where it is, who keeps it, and what may be noted. The log itself is `problems.rs`,
//! the same in every app of the suite. What can go wrong is in `problem_list.rs`.
//!
//! Zakki can be open many times: its window, the quick note, sticky notes, the helper and the card of a reminder. Only
//! the window keeps the list. The others leave it one of two small files with nothing but a number in them, and it takes
//! those in when it opens, closes or shows the list. A Zakki that runs as administrator keeps nothing and leaves nothing:
//! someone could lead it to a folder that only administrators may write to.
use crate::{os, problem_list::{Problem, FILES, TELLING}, problems::{self, Detail, Shown}};
use std::{fs, io, panic::PanicHookInfo, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU8, Ordering::SeqCst}, Mutex, MutexGuard, PoisonError, TryLockError}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE}, System::Threading::CreateMutexW};

/// Who keeps the list, as this Zakki sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Keeper { /** Nobody: not started, or over. */ Nobody, Here, /** Another window that is open. */ Another, /** Nobody, as this one runs as administrator. */ Administrator, /** A small window or the helper: never keeps it. */ Small }
static KEEPER: AtomicU8 = AtomicU8::new(Keeper::Nobody as u8);
/// The last run ended without closing, and nobody was told yet.
static CRASHED: AtomicBool = AtomicBool::new(false);
/// Held as long as this Zakki keeps the list. Windows lets go of it when a program ends, however it ends.
static HOLD: Mutex<Option<usize>> = Mutex::new(None);

fn own<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }
fn role() -> Keeper { [Keeper::Nobody, Keeper::Here, Keeper::Another, Keeper::Administrator, Keeper::Small][KEEPER.load(SeqCst) as usize] }
fn be(k: Keeper) { KEEPER.store(k as u8, SeqCst); }
fn folder() -> PathBuf { os::home().join("Problems") }

/// Call once, early, and never in the setup. `main`: this is Zakki's window, not a small one or the helper.
pub fn start(main: bool) {
    if raised() { return be(Keeper::Administrator); }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { if matches!(role(), Keeper::Another | Keeper::Small) { leave(CRASH, 0); } before(i); }));
    be(if main { Keeper::Another } else { Keeper::Small });
    // Beside the window, which needn't wait for it. Whoever asks for the list in the meantime does.
    if main { std::thread::spawn(keeper); }
}
/// Who keeps the list. If the window that did is gone by now, this one does from here on.
pub fn keeper() -> Keeper {
    let mut hold = own(&HOLD);
    if role() != Keeper::Another { return role(); }
    let home = os::home();
    // Another folder for tests is another list.
    let name = format!("Local\\ZakkiProblems {}", &os::hex(&os::sha256(home.to_string_lossy().to_lowercase().as_bytes()))[..16]);
    let h: HANDLE = unsafe { CreateMutexW(std::ptr::null(), 0, os::wide(&name).as_ptr()) };
    if h.is_null() { return Keeper::Another; }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { unsafe { CloseHandle(h); } return Keeper::Another; }
    *hold = Some(h as usize);
    if problems::start(&folder()) { CRASHED.store(true, SeqCst); }
    let known = problems::list().into_iter().filter(|p| p.code == Problem::Crash as u16 && p.version == env!("CARGO_PKG_VERSION"));
    *own(&SEEN) = known.filter_map(|p| Some((p.spot, day(&p.when)?))).collect();
    let crash = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| if is_news(i) { crash(i) }));
    be(Keeper::Here);
    collect();
    Keeper::Here
}
/// Call last on the way out, and when Windows signs out or shuts down.
pub fn finish() {
    // Another thread may be taking over right now. It is done in a moment.
    let since = Instant::now();
    let mut hold = loop {
        match HOLD.try_lock() {
            Ok(h) => break h,
            Err(TryLockError::Poisoned(h)) => break h.into_inner(),
            Err(TryLockError::WouldBlock) if since.elapsed() > Duration::from_secs(2) => return,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    if role() == Keeper::Here { collect(); problems::finish(); }
    be(Keeper::Nobody);
    if let Some(h) = hold.take() { unsafe { CloseHandle(h as HANDLE); } }
}
/// Whether the last run ended without closing. Says yes once.
pub fn ended_badly() -> bool { keeper(); CRASHED.swap(false, SeqCst) }

// ---- noting ----

/// What this run noted a moment ago. Something that fails with every letter would ask the list as often.
static SAID: Mutex<Vec<(Problem, Detail, Instant)>> = Mutex::new(Vec::new());
/// For how many days the same problem isn't noted again. A line for each time that something in the background fails would
/// tell when Zakki was open, or how many files there are. A day more than it says, for the time zones.
fn quiet_days(p: Problem) -> i64 {
    use Problem::*;
    // Only when someone does something.
    match p { Save | Move | Bin | Shell | Clipboard | Page => 2, _ => 7 }
}
/// Notes a problem, unless the list has the same one from the last days. The list itself remembers, also after a restart,
/// and an emptied one notes it again. Never from where it was called: the place could say what kind of file it was.
pub fn note(p: Problem, detail: impl Into<Detail>) {
    // Nobody else's error number: what comes below may ask Windows things.
    let detail = detail.into();
    let who = keeper();
    if matches!(who, Keeper::Nobody | Keeper::Administrator) { return; }
    let mut said = own(&SAID);
    said.retain(|s| s.2.elapsed() < Duration::from_secs(600));
    if said.iter().any(|s| (s.0, s.1) == (p, detail)) { return; }
    said.push((p, detail, Instant::now()));
    if who == Keeper::Here { return record(p, detail); }
    // What a window that isn't the keeper couldn't save. The rest is nothing anyone would miss.
    if matches!(p, Problem::Save | Problem::Keep | Problem::SettingsSave) { leave(SAVE, if let Detail::System(n) = detail { n } else { 0 }); }
}
fn record(p: Problem, detail: Detail) {
    let number = match detail { Detail::None => String::new(), Detail::System(n) => format!("Windows error {n}"), Detail::Http(n) => format!("web answer {n}"), Detail::Files(n) => format!("files: {n}"), Detail::Page(l, c) => format!("page {l}:{c}") };
    let today = today();
    if !problems::list().iter().any(|s| s.code == p as u16 && s.detail == number && (p != Problem::Crash || s.spot.starts_with("trouble.rs ")) && s.version == env!("CARGO_PKG_VERSION") && day(&s.when).is_some_and(|d| (today - d).abs() < quiet_days(p))) { problems::note(p, detail); }
}
/// Windows' number for what just failed. Call it right after that.
pub fn windows() -> Detail { Detail::from(&io::Error::last_os_error()) }
fn today() -> i64 { std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() / 86_400) as i64 }
/// "2026-12-13 …" as days since 1970.
fn day(when: &str) -> Option<i64> {
    let mut v = when.get(..10)?.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (v.next()??, v.next()??, v.next()??);
    // Years that start in March, so that the leap day comes last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468)
}

// ---- what the small windows leave ----

/// Two files at most, however much goes wrong, each with one number in it. The uninstaller knows them too.
pub const CRASH: &str = "problem-crash.txt";
pub const SAVE: &str = "problem-save.txt";
/// Also runs in a crash, so it waits for nothing. If recording was turned off while it wrote, what it wrote goes again:
/// the switch writes that it is off before it deletes these files, so one of the two always comes last.
fn leave(file: &str, n: i32) {
    if is_off() { return; }
    let p = os::home().join(file);
    let _ = fs::write(&p, n.to_string());
    if is_off() { let _ = fs::remove_file(&p); }
}
/// Whether the person turned recording off, as the list's file says it. One that can't be read may have said so too.
fn is_off() -> bool { match fs::read_to_string(folder().join("problems.txt")) { Ok(t) => t.lines().take(4).any(|l| l == "Recording is off."), Err(e) => e.kind() != io::ErrorKind::NotFound } }
fn left(p: &Path) -> Option<i32> {
    let small = fs::symlink_metadata(p).ok()?.is_file() && fs::metadata(p).ok()?.len() < 16;
    let t = if small { fs::read_to_string(p).ok() } else { None };
    // What can't be deleted would come again and again.
    fs::remove_file(p).ok()?;
    t?.parse().ok()
}
fn collect() {
    if left(&os::home().join(CRASH)).is_some() { record(Problem::OtherCrash, Detail::None); }
    if let Some(n) = left(&os::home().join(SAVE)) { record(Problem::OtherSave, if n == 0 { Detail::None } else { Detail::System(n) }); }
}

// ---- crashes ----

/// The crashes in the list, and their day. Asking the list itself isn't safe in a crash.
static SEEN: Mutex<Vec<(String, i64)>> = Mutex::new(Vec::new());
/// Whether `problems.rs` should note a crash with its place. The same one once in a week is enough.
fn is_news(i: &PanicHookInfo) -> bool {
    let at = i.location().map(|at| (at.file().rsplit(['/', '\\']).next().unwrap_or_default(), is_ours(at.file()), at.line()));
    let telling = at.is_some_and(|a| a.1 && TELLING.contains(&a.0));
    let spot = match at { _ if telling => "telling".into(), Some((f, true, l)) if FILES.contains(&f) => format!("{f} {l}"), _ => "other-code 0".into() };
    // Waits for nobody in a crash.
    if let Ok(mut seen) = SEEN.try_lock() {
        let today = today();
        if seen.iter().any(|(s, d)| *s == spot && (today - d).abs() < quiet_days(Problem::Crash)) { return false; }
        seen.retain(|s| s.0 != spot);
        seen.push((spot, today));
    }
    // Its place is this line, whichever of those files it was.
    if telling { record(Problem::Crash, Detail::None); }
    !telling
}
/// Cargo names Zakki's files from its own folder, and those of others by their full path.
fn is_ours(file: &str) -> bool { matches!(file.split(['/', '\\']).collect::<Vec<_>>()[..], ["src", _]) }

// ---- for the settings ----

pub struct Page { pub keeper: Keeper, pub on: bool, /** The newest first. */ pub list: Vec<Shown>, /** Exactly what "Copy report" copies. */ pub report: String }
pub fn page() -> Page {
    let keeper = keeper();
    if keeper != Keeper::Here { return Page { keeper, on: false, list: vec![], report: String::new() }; }
    collect();
    // The list first: it reads the file again if that failed before, and so decides what is on.
    let list = problems::list();
    Page { keeper, on: problems::is_on(), list, report: problems::report() }
}
/// Forgets everything. False if the file couldn't be emptied: say so.
pub fn clear() -> bool { keeper() == Keeper::Here && { collect(); anew(problems::clear()) } }
/// On or off, and either way empty. False if the file couldn't be changed, and then nothing is: say so.
pub fn set_on(on: bool) -> bool {
    keeper() == Keeper::Here && {
        collect();
        let done = problems::set_on(on);
        // What another window left just before it knew: see `leave`.
        if done && !on { for f in [CRASH, SAVE] { let _ = fs::remove_file(os::home().join(f)); } }
        anew(done)
    }
}
/// What an emptied list had is news again.
fn anew(done: bool) -> bool { if done { own(&SAID).clear(); own(&SEEN).clear(); } done }

/// Whether someone chose "Run as administrator". Not where Windows gives every program those rights.
pub fn raised() -> bool {
    use windows_sys::Win32::{Security::{GetTokenInformation, TokenElevationType, TokenElevationTypeFull, TOKEN_QUERY}, System::Threading::{GetCurrentProcess, OpenProcessToken}};
    unsafe {
        let (mut t, mut kind, mut n) = (std::ptr::null_mut(), 0i32, 0);
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return true; }
        let asked = GetTokenInformation(t, TokenElevationType, &mut kind as *mut _ as *mut _, 4, &mut n);
        CloseHandle(t);
        asked == 0 || kind == TokenElevationTypeFull
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn days_are_counted_right() {
        assert_eq!([day("1970-01-01 00:00"), day("2024-02-29 12:00"), day("2026-12-13 06:14"), day("nothing")], [Some(0), Some(19782), Some(20800), None]);
    }
    #[test]
    fn our_own_crashes_are_told_apart() {
        assert!(is_ours(file!()) && is_ours("src\\lock.rs"), "{}", file!());
        for other in ["~\\.cargo\\registry\\src\\x\\fancy-regex-0.14.0\\src\\lib.rs", "/rustc/1/library/core/src/option.rs", ""] { assert!(!is_ours(other), "{other}"); }
        assert!(TELLING.iter().all(|t| FILES.contains(t)));
    }
    /// Runs this test program again, as another Zakki that does `what`.
    fn another(home: &Path, what: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "trouble::tests::one_of_several", "--nocapture", "--ignored"]).env("ZAKKI_TEST_AS", what).env("ZAKKI_TEST_HOME", home);
        c
    }
    fn codes() -> Vec<(u16, u32)> { let mut v: Vec<_> = page().list.iter().map(|e| (e.code, e.times)).collect(); v.sort(); v }
    /// Not a test by itself: `one_list_for_all` starts it as the other Zakkis.
    #[test]
    #[ignore]
    fn one_of_several() {
        let Ok(what) = std::env::var("ZAKKI_TEST_AS") else { return };
        let home = os::home();
        // A file each says that it did what it should, as a failure in here isn't seen outside.
        let done = || fs::write(home.join(format!("did-{what}")), "").unwrap();
        let wait = |f: &str| { let t = Instant::now(); while !home.join(f).exists() { assert!(t.elapsed() < Duration::from_secs(30), "{f}"); std::thread::sleep(Duration::from_millis(20)); } };
        start(!what.starts_with("small"));
        match what.as_str() {
            // Each is another run, and still they don't add up.
            "alone" => { assert_eq!(keeper(), Keeper::Here); for _ in 0..5 { note(Problem::Save, Detail::System(112)); } note(Problem::Reach, Detail::None); }
            "small-saves" => { assert_eq!((keeper(), page().keeper), (Keeper::Small, Keeper::Small)); note(Problem::Reach, Detail::None); note(Problem::Keep, Detail::System(5)); assert!(!clear() && !set_on(false)); }
            "small-crashes" => { done(); panic!("diary, hunter2"); }
            "killed" => { assert_eq!(keeper(), Keeper::Here); done(); std::process::exit(0); }
            "keeps" => { assert_eq!(keeper(), Keeper::Here); done(); wait("did-second"); std::process::exit(0); }
            // A second window, while the first one is open and then ends without closing.
            "second" => { assert_eq!((keeper(), page().list.len()), (Keeper::Another, 0)); done(); let t = Instant::now(); while keeper() != Keeper::Here { assert!(t.elapsed() < Duration::from_secs(30)); std::thread::sleep(Duration::from_millis(20)); } assert!(ended_badly() && !ended_badly()); fs::write(home.join("did-take"), "").unwrap(); }
            "main" => {
                assert!(ended_badly() && !ended_badly(), "the one before ended without closing");
                assert_eq!(codes(), [(2, 1), (3, 1), (4, 1), (10, 1), (30, 1)]);
                let p = page();
                assert!(p.on && p.list.iter().all(|e| e.spot.starts_with("trouble.rs ")) && p.report.contains("Windows error 5") && !p.report.contains("diary"));
                // Something else in such a file, or a link to somewhere else, is nothing for the list.
                for bad in ["hunter2", "5 hunter2", "99999999999999", ""] { fs::write(home.join(SAVE), bad).unwrap(); assert_eq!(page().list.len(), 5); assert!(!home.join(SAVE).exists()); }
                // A crash keeps its place, but not in a file whose name or line tells what someone does.
                let _ = std::panic::catch_unwind(|| panic!("diary, hunter2"));
                assert!(page().list.iter().any(|e| e.code == 1 && e.spot.starts_with("trouble.rs ")));
                assert!(clear() && page().list.is_empty() && !fs::read_to_string(folder().join("problems.txt")).unwrap_or_default().contains("code"));
                let _ = std::panic::catch_unwind(crate::sums::crash);
                // One with a place and one without are two.
                let _ = std::panic::catch_unwind(crate::os::crash);
                assert_eq!(codes(), [(1, 1), (1, 1)]);
                assert!(clear());
                let _ = std::panic::catch_unwind(crate::os::crash);
                let _ = std::panic::catch_unwind(crate::sums::crash);
                let _ = std::panic::catch_unwind(crate::sums::crash);
                assert_eq!(codes(), [(1, 1), (1, 1)]);
                assert!(clear());
                let _ = std::panic::catch_unwind(crate::sums::crash);
                note(Problem::Save, Detail::System(112));
                assert_eq!(codes(), [(1, 1), (10, 1)], "what was emptied is news again");
                assert!(set_on(false));
                note(Problem::Save, Detail::System(112));
                assert!(page().list.is_empty() && !page().on);
            }
            "small-when-off" => { note(Problem::Save, Detail::System(5)); assert!(!home.join(SAVE).exists()); }
            _ => unreachable!(),
        }
        finish();
        assert_eq!(keeper(), Keeper::Nobody);
        note(Problem::Save, Detail::System(1));
        done();
    }
    /// Each is a program of its own, so this doesn't touch the other tests' crashes.
    #[test]
    fn one_list_for_all() {
        let home = std::env::temp_dir().join(format!("zakki several {}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let did = |w: &str| home.join(format!("did-{w}")).exists();
        let run = |w: &str| { let o = another(&home, w).output().unwrap(); assert!(did(w), "{w}: {}", String::from_utf8_lossy(&[o.stdout, o.stderr].concat())); };
        run("alone");
        assert!(!home.join("Problems/open.txt").exists());
        run("alone");
        run("small-saves");
        assert_eq!(fs::read_to_string(home.join(SAVE)).unwrap(), "5");
        run("small-crashes");
        run("killed");
        assert!(home.join("Problems/open.txt").exists());
        run("main");
        assert!(!home.join("Problems/open.txt").exists());
        run("small-when-off");
        fs::remove_dir_all(home.join("Problems")).unwrap();
        let first = another(&home, "keeps").spawn().unwrap();
        let t = Instant::now();
        while !did("keeps") && t.elapsed() < Duration::from_secs(30) { std::thread::sleep(Duration::from_millis(20)); }
        run("second");
        assert!(did("take"));
        drop(first);
        let text = fs::read_to_string(home.join("Problems/problems.txt")).unwrap();
        assert!(!text.contains("hunter2") && !text.contains("diary"));
        fs::remove_dir_all(&home).unwrap();
    }
}
