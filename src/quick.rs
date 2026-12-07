//! The quick note: a small window over any app, opened by Ctrl+Alt+N. What is written goes to Inbox.md.
//! A tiny helper waits for the keys. It loads nothing but itself.
use crate::{app::{App, After}, doc::{Doc, Sel, Then, Why}, enc, lang, os, setup, store};
use std::{fs, path::PathBuf, ptr::{null, null_mut}, sync::OnceLock};
use windows_sys::{core::PCWSTR, w, Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

pub const CLASS: PCWSTR = w!("ZakkiQuick");
const HELPER: PCWSTR = w!("ZakkiHelper");
fn draft() -> PathBuf { os::home().join("quick.txt") }
pub fn inbox() -> PathBuf { os::notes().join("Inbox.md") }

// ---- the window ----

pub fn begin(a: &mut App) {
    let mut d = Doc::new(&fs::read_to_string(draft()).unwrap_or_default());
    d.auto = false;
    d.sels = vec![Sel::at(d.buf.len())];
    a.set.top = true;
    a.set.side = false;
    a.add(d);
}
/// Until it is in the inbox, the text waits in a file of its own.
pub fn keep(a: &App) { let t = a.doc().buf.all(); if t.trim().is_empty() { let _ = fs::remove_file(draft()); } else { let _ = fs::write(draft(), t); } }
/// Puts the note in the inbox. False if it could not, so the window stays.
pub fn finish(a: &mut App) -> bool {
    a.commit();
    std::mem::take(&mut a.after).into_iter().for_each(|x| if let After::Call(_) = x { a.after.push(x) });
    let t = a.doc().buf.all();
    if t.trim().is_empty() { keep(a); return true; }
    // An open Zakki may have the inbox in a tab, with changes.
    let h = crate::other(false);
    if !h.is_null() && crate::send(h, crate::INBOX, &t) || write(&t) { let _ = fs::remove_file(draft()); return true; }
    keep(a);
    a.say("The inbox could not be written. Try again.");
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
    let ok = write(t);
    if ok { a.read_notes(); }
    ok
}
fn write(t: &str) -> bool {
    let p = inbox();
    let _ = fs::create_dir_all(os::notes());
    let mut d = match store::open(&p, None) { Ok(d) if d.locked => return false, Ok(d) => d, Err(e) if e.kind() == std::io::ErrorKind::NotFound => { let mut d = Doc::new(""); d.lang = lang::NOTE; d } Err(_) => return false };
    append(&mut d, t);
    store::save(&mut d, &p).is_ok()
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
pub fn open() { unsafe { let h = FindWindowW(CLASS, null()); if !h.is_null() { SetForegroundWindow(h); return; } } if let Ok(e) = std::env::current_exe() { if let Some(p) = os::start(&e, "--quick") { unsafe { AllowSetForegroundWindow(p); } } } }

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
/// Only an installed Zakki starts with Windows.
pub fn helper(on: bool) {
    if !on { setup::Place::real().stay(false); stop(); return; }
    let Some(e) = setup::is_installed() else { return };
    setup::Place::real().stay(true);
    if there().is_null() { os::start(&e, "--stay"); }
}
pub fn ensure() { if there().is_null() { helper(true); } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m { WM_HOTKEY => { open(); small(); 0 } WM_DESTROY => { PostQuitMessage(0); 0 } _ => DefWindowProcW(h, m, wp, lp) }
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
        if h.is_null() || RegisterHotKey(h, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT | if typed() { MOD_SHIFT } else { 0 }, b'N' as u32) == 0 { return; }
        small();
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
