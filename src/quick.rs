//! The quick note: a small window over any app, opened by Ctrl+Alt+N. What is written goes to Inbox.md.
//! A tiny helper waits for the keys, tells of reminders, and puts the sticky notes back when Windows starts.
use crate::words::tr;
use crate::{app::{App, After}, day, doc::{Doc, Sel, Then, Why}, enc, lang, notes, os, problem_list::Problem, problems::Detail, ring, setup, stick, store, trouble};
use std::{fs, io::ErrorKind, path::PathBuf, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, OnceLock}};
use windows_sys::{core::PCWSTR, w, Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Shell::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

pub const CLASS: PCWSTR = w!("ZakkiQuick");
const HELPER: PCWSTR = w!("ZakkiHelper");
fn draft() -> PathBuf { os::home().join("quick.txt") }
pub fn inbox() -> PathBuf { os::notes().join("Inbox.md") }

// ---- the window ----

/// The draft is there and couldn't be read yet. Until it is, it is neither written over nor deleted.
static HELD: AtomicBool = AtomicBool::new(false);
/// What was written the last time and is not in the inbox yet. Nothing if there is none.
fn earlier(tries: u32) -> String {
    let mut r = fs::read_to_string(draft());
    for _ in 0..tries { if !matches!(&r, Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData)) { break; } std::thread::sleep(std::time::Duration::from_millis(40)); r = fs::read_to_string(draft()); }
    let Err(e) = &r else { HELD.store(false, Relaxed); return r.unwrap_or_default() };
    if tries > 0 && e.kind() != ErrorKind::NotFound { trouble::note(Problem::Open, e); }
    // One that is damaged goes aside, whole, so that a new one has room.
    let aside = || (1..99).map(|n| os::home().join(if n == 1 { "quick (unread).txt".into() } else { format!("quick (unread {n}).txt") })).find(|p| !p.exists()).is_some_and(|p| fs::rename(draft(), p).is_ok());
    HELD.store(match e.kind() { ErrorKind::NotFound => false, ErrorKind::InvalidData => !aside(), _ => true }, Relaxed);
    String::new()
}
pub fn begin(a: &mut App) {
    let mut d = Doc::new(&earlier(8));
    d.auto = false;
    d.sels = vec![Sel::at(d.buf.len())];
    a.set.top = true;
    a.set.side = false;
    a.add(d);
}
/// Until it is in the inbox, the text waits in a file of its own.
pub fn keep(a: &App) { if HELD.load(Relaxed) { return; } let t = a.doc().buf.all(); if t.trim().is_empty() { let _ = fs::remove_file(draft()); } else if let Err(e) = os::write(&draft(), true, |w| w.write_all(t.as_bytes())) { trouble::note(Problem::Keep, &e); } }
/// The same, after another look at a draft that couldn't be read: its words come in above the new ones. If it still can't
/// be, the new words are kept apart from it, and at the end, with `last`, they are a recovered draft.
pub fn keep_all(a: &mut App, last: bool) {
    if HELD.load(Relaxed) {
        let t = earlier(0);
        if !t.trim().is_empty() { let d = a.d(); let gap = if d.buf.len() == 0 { "" } else { "\r\n\r\n" }; d.apply(vec![(0..0, format!("{}{gap}", t.trim_end()))], Then::Stay, Why::Other); }
    }
    let (held, id) = (HELD.load(Relaxed) && !a.doc().buf.all().trim().is_empty(), a.doc().id);
    if held && store::keep(a.doc()) { if last && store::protect_draft(id).is_ok() { store::forget(id); } return; }
    keep(a);
    if !HELD.load(Relaxed) { store::forget(id); }
}
/// Puts the note in the inbox. False if it could not, so the window stays.
pub fn finish(a: &mut App) -> bool {
    a.commit();
    std::mem::take(&mut a.after).into_iter().for_each(|x| if let After::Call(_) = x { a.after.push(x) });
    let t = a.doc().buf.all();
    if t.trim().is_empty() { keep(a); return true; }
    let id = a.doc().id;
    // An open Zakki may have the inbox in a tab, with changes.
    let h = crate::other(false);
    let done = if !h.is_null() && crate::send(h, crate::INBOX, &t) { Ok(()) } else { write(&t) };
    if done.is_ok() { if !HELD.load(Relaxed) { let _ = fs::remove_file(draft()); } store::forget(id); return true; }
    if let Err(e) = done { trouble::note(Problem::Save, e); }
    keep_all(a, false);
    a.say(tr("The inbox could not be written. Try again."));
    false
}
/// The main window's part.
pub fn add(a: &mut App, t: &str) -> bool {
    if let Some(i) = a.has(&inbox()) {
        a.rouse(i);
        let d = &mut a.tabs[i].d;
        if d.locked || d.gone { return false; }
        append(d, t);
        a.keep_tab(i, false);
        a.after.push(After::Keep);
        return true;
    }
    // If not, the small window tries it itself.
    let ok = write(t).is_ok();
    if ok { a.read_notes(); }
    ok
}
fn write(t: &str) -> Result<(), Detail> {
    let p = inbox();
    let _ = fs::create_dir_all(os::notes());
    let mut d = match store::open(&p, None) { Ok(d) if d.locked => return Err(Detail::None), Ok(d) => d, Err(e) if e.kind() == std::io::ErrorKind::NotFound => { let mut d = Doc::new(""); d.lang = lang::NOTE; d } Err(e) => return Err((&e).into()) };
    append(&mut d, t);
    store::save(&mut d, &p).map_err(|e| match e { store::Wrong::Io(e) => Detail::from(&e), store::Wrong::Char(_) => Detail::None })?;
    day::put(&[(&p, &notes::scan(&d.buf.all()))], false);
    stick::tell(stick::WM_SEEN, 0);
    Ok(())
}
/// At the end, under the time. The caret of an open tab stays where it is.
fn append(d: &mut Doc, t: &str) {
    let n = d.buf.len();
    let tail = d.buf.slice(d.buf.floor(n.saturating_sub(4))..n).replace('\r', "");
    let gap = if n == 0 { "# Inbox\n\n" } else if tail.ends_with("\n\n") { "" } else if tail.ends_with('\n') { "\n" } else { "\n\n" };
    let s = format!("{gap}### {}, {}\n\n{}\n", crate::app::date("d MMMM yyyy"), crate::app::date("HH:mm"), t.trim().replace("\r\n", "\n"));
    d.apply(vec![(n..n, enc::with_eol(&s, d.eol))], Then::Stay, Why::Other);
}
/// In the upper part of the screen the mouse is on.
pub fn place(w: i32, h: i32) -> [i32; 4] {
    unsafe {
        let (mut p, mut m): (POINT, MONITORINFO) = (POINT { x: 0, y: 0 }, std::mem::zeroed());
        m.cbSize = size_of::<MONITORINFO>() as u32;
        GetCursorPos(&mut p);
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut m);
        let r = m.rcWork;
        [(r.left + r.right - w) / 2, r.top + (r.bottom - r.top - h) / 3, w, h]
    }
}
pub fn open() { unsafe { let h = FindWindowW(CLASS, null()); if !h.is_null() { if IsWindowVisible(h) == 0 { ShowWindow(h, SW_SHOW); } SetForegroundWindow(h); return; } } if let Ok(e) = std::env::current_exe() { if let Some(p) = os::start(&e, "--quick") { unsafe { AllowSetForegroundWindow(p); } } } }

// ---- the helper ----

/// On some keyboards, such as Polish, AltGr+N writes a letter, and Windows cannot tell AltGr from Ctrl+Alt.
fn typed() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| unsafe {
        let mut v = [null_mut(); 32];
        let n = GetKeyboardLayoutList(32, v.as_mut_ptr());
        let mut k = [0u8; 256];
        for i in [VK_CONTROL, VK_MENU, VK_LCONTROL, VK_RMENU] { k[i as usize] = 0x80; }
        v[..n.clamp(0, 32) as usize].iter().any(|l| { let mut b = [0u16; 8]; ToUnicodeEx(b'N' as u32, MapVirtualKeyExW(b'N' as u32, 0, *l), k.as_ptr(), b.as_mut_ptr(), 8, 4, *l) != 0 && b[0] >= 32 })
    })
}
pub fn keys() -> &'static str { if typed() { "Ctrl+Alt+Shift+N" } else { "Ctrl+Alt+N" } }
fn there() -> HWND { unsafe { FindWindowW(HELPER, null()) } }
pub fn stop() { unsafe { let h = there(); if !h.is_null() { PostMessageW(h, WM_CLOSE, 0, 0); } } }
/// Whether there is something for the helper to do.
pub fn wanted() -> bool { store::Set::load().quick || day::next().is_some() || stick::any() || ring::any() }
/// Only an installed Zakki starts with Windows.
pub fn ensure() {
    let Some(e) = setup::is_installed() else { return };
    if there().is_null() { setup::Place::real().stay(true); os::start(&e, "--stay"); }
}
/// Something that the helper goes by is another now.
pub fn poke() { unsafe { let h = there(); if !h.is_null() { PostMessageW(h, WM_LOOK, 0, 0); } else if wanted() { ensure(); } } }

const WM_LOOK: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
/// What the reminder on the screen opens.
static SHOWN: Mutex<Option<String>> = Mutex::new(None);
fn tray(h: HWND, what: u32, title: &str, text: &str) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        (n.cbSize, n.hWnd, n.uID, n.uCallbackMessage, n.uFlags) = (size_of::<NOTIFYICONDATAW>() as u32, h, 1, WM_TRAY, NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_INFO);
        n.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED);
        // Cut between letters, with room for the end mark.
        let fill = |to: &mut [u16], s: &str| { let mut n = 0; for c in s.chars() { if n + c.len_utf16() >= to.len() { break; } n += c.encode_utf16(&mut to[n..]).len(); } };
        fill(&mut n.szInfoTitle, title);
        fill(&mut n.szInfo, text);
        fill(&mut n.szTip, &format!("Zakki: {text}"));
        n.dwInfoFlags = NIIF_USER | NIIF_RESPECT_QUIET_TIME;
        Shell_NotifyIconW(what, &n);
    }
}
fn hide(h: HWND) -> Option<String> { let s = SHOWN.lock().unwrap().take(); if s.is_some() { tray(h, NIM_DELETE, "", ""); } s }
/// Tells what has come due, waits for what comes next, and leaves if there is nothing to wait for.
fn look(h: HWND) {
    os::notes_again();
    // Another language may have been chosen since the last look.
    crate::words::speak(store::Set::spoken());
    let v = day::due();
    ring::add(&v);
    if !v.is_empty() { stick::tell(ring::WM_DUE, 0); }
    // On the whole screen a game or a film comes first: then only Windows tells of it, as quietly as it likes.
    let waits = ring::any() && ring::busy();
    if ring::any() && !waits { hide(h); if !v.is_empty() || !ring::open() { ring::show(); } }
    if let Some(d) = v.first().filter(|_| waits) {
        let text = v.iter().map(|d| day::without(&d.line)).collect::<Vec<_>>().join("\n");
        hide(h);
        *SHOWN.lock().unwrap() = Some(if v.len() == 1 { day::place(d) } else { "--tasks".into() });
        tray(h, NIM_ADD, &if v.len() == 1 { tr("Reminder").to_string() } else { count!("{n} reminders", v.len()) }, &text);
    }
    unsafe {
        let on = store::Set::load().quick;
        UnregisterHotKey(h, 1);
        if on { RegisterHotKey(h, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT | if typed() { MOD_SHIFT } else { 0 }, b'N' as u32); }
        let next = day::next();
        match next {
            // A second past the minute, and never long, because a clock can be changed.
            Some(t) => { let mut s: SYSTEMTIME = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut s); SetTimer(h, 1, (((t - day::now()).clamp(1, 10) * 60 - s.wSecond as i64).max(1) * 1000 + 500) as u32, None); }
            None if ring::any() => {}
            None => { KillTimer(h, 1); }
        }
        // A card that waits for a film to end, or that was closed without an answer.
        if ring::any() { SetTimer(h, 1, 60_000.min(next.map_or(60_000, |t| ((t - day::now()).clamp(1, 10) * 60_000) as u32)), None); }
        if !on && next.is_none() && !stick::any() && !ring::any() && SHOWN.lock().unwrap().is_none() { if setup::is_installed().is_some() { setup::Place::real().stay(false); } DestroyWindow(h); }
    }
    small();
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_HOTKEY => { open(); small(); 0 }
        WM_LOOK | WM_TIMER | WM_TIMECHANGE | WM_POWERBROADCAST => { if m != WM_POWERBROADCAST || wp == PBT_APMRESUMEAUTOMATIC as usize { look(h); } 1 }
        // A click opens the note. One with the right button only takes the icon away.
        WM_TRAY => {
            let e = lp as u32 & 0xffff;
            if matches!(e, NIN_BALLOONUSERCLICK | WM_LBUTTONUP | WM_RBUTTONUP) { if let Some(s) = hide(h) { ring::clear(); if e != WM_RBUTTONUP { if let Some(p) = std::env::current_exe().ok().and_then(|x| os::start(&x, &s)) { AllowSetForegroundWindow(p); } } look(h); } }
            0
        }
        WM_DESTROY => { hide(h); PostQuitMessage(0); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
/// Gives back the memory that starting took.
fn small() { unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); } }
pub fn stay() {
    if !there().is_null() { return; }
    unsafe {
        let me = GetModuleHandleW(null());
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: HELPER, ..std::mem::zeroed() };
        RegisterClassW(&c);
        let h = CreateWindowExW(0, HELPER, w!("Zakki quick note"), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), me, null());
        if h.is_null() { return; }
        stick::all();
        look(h);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Not a test by itself: `an_inbox_that_cannot_be_written` starts it.
    #[test]
    #[ignore]
    fn another_zakki() {
        if std::env::var_os("ZAKKI_TEST_HOME").is_none() { return; }
        trouble::start(true);
        let mut a = App::new(1.0, store::Set::default());
        let left = || trouble::page().list.into_iter().map(|p| p.code).collect::<Vec<_>>();
        fs::create_dir_all(inbox()).unwrap();
        assert!(matches!(write("diary"), Err(Detail::System(5))));
        fs::create_dir_all(draft()).unwrap();
        // Nothing is in the note, so nothing is to be kept.
        a.add(Doc::new(""));
        keep(&a);
        assert!(left().is_empty());
        a.add(Doc::new("diary"));
        keep(&a);
        assert_eq!(left(), [Problem::Keep as u16]);
        os::did_it();
    }
    #[test]
    fn an_inbox_that_cannot_be_written() { os::again("quick::tests::another_zakki", "quick", &[]); }
    /// Not a test by itself: `a_draft_that_cannot_be_read_is_not_deleted` starts it.
    #[test]
    #[ignore]
    fn held_draft() {
        use std::os::windows::fs::OpenOptionsExt;
        if std::env::var_os("ZAKKI_TEST_HOME").is_none() { return; }
        trouble::start(true);
        fs::write(draft(), "an earlier thought").unwrap();
        let mut a = App::new(1.0, store::Set::default());
        a.quick = true;
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(draft()).unwrap();
        begin(&mut a);
        // Nothing written, and then something: the earlier one stays either way.
        a.keep(false);
        a.d().insert("new words", Why::Type);
        a.keep(false);
        drop(lock);
        assert_eq!(fs::read_to_string(draft()).unwrap(), "an earlier thought");
        // Once it can be read, both are in the window and in the file.
        a.keep(false);
        assert!(["an earlier thought", "new words"].iter().all(|w| a.doc().buf.all().contains(w) && fs::read_to_string(draft()).unwrap().contains(w)));
        // The person is done while it can't be read again: only the new words are in the inbox, and the draft is not deleted.
        fs::write(draft(), "an earlier thought").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(draft()).unwrap();
        let mut b = App::new(1.0, store::Set::default());
        b.quick = true;
        begin(&mut b);
        b.d().insert("the last words", Why::Type);
        // Windows shuts down now.
        b.keep(true);
        assert!(store::drafts().iter().any(|d| store::draft_text(&d.1).is_some_and(|t| t == "the last words")));
        drop(lock);
        assert_eq!(fs::read_to_string(draft()).unwrap(), "an earlier thought");
        // One that is damaged is put aside.
        fs::write(draft(), b"caf\xe9").unwrap();
        let mut c = App::new(1.0, store::Set::default());
        c.quick = true;
        begin(&mut c);
        c.keep(false);
        assert_eq!(fs::read(os::home().join("quick (unread).txt")).unwrap(), b"caf\xe9");
        os::did_it();
    }
    #[test]
    fn a_draft_that_cannot_be_read_is_not_deleted() { os::again("quick::tests::held_draft", "held draft", &[]); }
    #[test]
    fn notes_go_under_the_time() {
        let mut d = Doc::new("# Inbox\r\n\r\nold");
        d.eol = enc::Eol::Crlf;
        append(&mut d, " tea \n日本\n");
        let t = d.buf.all();
        assert!(t.starts_with("# Inbox\r\n\r\nold\r\n\r\n### ") && t.ends_with("\r\n\r\ntea \r\n日本\r\n"), "{t:?}");
        append(&mut d, "two");
        assert!(d.buf.all().contains("日本\r\n\r\n### ") && d.main().h == 0);
    }
}
