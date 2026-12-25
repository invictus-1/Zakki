//! Zakki: one light editor for notes, text and code. This file is the window; app.rs is what is in it.
#![cfg_attr(not(test), windows_subsystem = "windows")]
include!(concat!(env!("OUT_DIR"), "/themes.rs"));
#[macro_use]
mod words;
#[cfg(test)]
mod words_list;
#[cfg(test)]
mod words_room;
mod access;
mod app;
mod bar;
mod buf;
mod cmds;
mod code;
mod day;
mod diff;
mod doc; mod dress; mod grip; mod peek; mod ring; mod zip;
mod draw;
mod enc;
mod exec;
mod find;
mod gfx;
mod git;
mod glyphs;
mod input;
mod lang;
mod lock;
mod md;
mod more;
mod notes;
mod npp;
mod os;
mod pane;
mod past;
mod mark;
mod path;
mod pic;
mod place;
mod print;
mod problem_list;
mod read;
#[macro_use]
#[allow(clippy::all)]
mod problems;
mod quick;
mod rich;
mod run;
mod scene;
mod setup;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod checks;
#[cfg(test)]
mod reader_test;
mod snip;
mod spell;
mod stick;
mod store;
mod sums;
mod theme;
mod tools;
mod tree;
mod trouble;
mod update;
mod view;
mod word;

use app::{Act, After, App, Drag, Over, WM_DATA};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::atomic::Ordering::Relaxed};
use windows_sys::{w, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{DataExchange::COPYDATASTRUCT, Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX}, Environment::GetCommandLineW, LibraryLoader::*, SystemInformation::GetTickCount, Threading::*}, UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::{Ime::*, KeyboardAndMouse::*}, Shell::*, WindowsAndMessaging::*}}};

const CLASS: *const u16 = w!("ZakkiWindow");
/// A test with a home of its own does not talk to the person's windows, nor they to it.
pub fn class() -> *const u16 { if std::env::var_os("ZAKKI_HOME").is_some() { w!("ZakkiTestWindow") } else { CLASS } }
const OPEN: usize = 0x5a41_4b01;
pub const INBOX: usize = 0x5a41_4b02;
const BLINK: usize = 1;
const KEEP: usize = 2;
const TIP: usize = 3;
const PULL: usize = 4;
const FOLLOW: usize = 5;
const HOURS: usize = 6;
const SAID: usize = 7;
const GUARD: usize = 8;
const WM_SETTLE: u32 = WM_APP + 2;
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
// Set once the window starts closing. Files sent to it then are refused, so the start that sent them opens its own window.
thread_local! { static CLOSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// A start can also get in just before that: what a program sends overtakes a close that is still waiting in line. Windows'
// clock says when the last start was taken in, and when the person asked to close. If the start came after it, Zakki opens
// again once it has closed, with what was sent, instead of leaving nobody there.
thread_local! { static TAKEN: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
thread_local! { static ASKED: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
thread_local! { static AGAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// Since when something waits to be written down.
thread_local! { static WRITING: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
/// A pause in the typing writes it down. Somebody who types without one doesn't put it off any more after five seconds.
fn overdue(first: u32, now: u32) -> bool { now.wrapping_sub(first) >= 5000 }
/// Whether the start came at the same time as the close or after it. Counted back from now, as the clock starts over after 49 days.
fn overtook(taken: Option<u32>, asked: u32, now: u32) -> bool { taken.is_some_and(|t| now.wrapping_sub(t) <= now.wrapping_sub(asked)) }

/// Runs `f` on the app, then does whatever it asked of the window. Window calls wait until the app
/// is released, because Windows answers them by calling `proc` again.
pub fn with<T>(h: HWND, f: impl FnOnce(&mut App) -> T) -> Option<T> {
    let (out, after) = APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(|a| { let o = f(a); (o, std::mem::take(&mut a.after)) })))?;
    if !after.is_empty() { afterwards(h, after); }
    Some(out)
}
fn afterwards(h: HWND, after: Vec<After>) {
    for a in after {
        unsafe {
            match a {
                After::Command(c) => { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); }
                After::Frame => frame_colors(h),
                After::Keep => { let now = GetTickCount(); let first = WRITING.get().unwrap_or(now); WRITING.set(Some(first)); if !overdue(first, now) { SetTimer(h, KEEP, 700, None); } if with(h, |a| a.follow.is_some()) == Some(true) { SetTimer(h, FOLLOW, 1000, None); } }
                After::Top(on) => { SetWindowPos(h, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                After::Full(on) => full(h, on),
                After::Quit => { ASKED.set(Some(GetMessageTime() as u32)); PostMessageW(h, WM_CLOSE, 0, 0); }
                After::Call(f) => { f(h); redraw(h); }
            }
        }
    }
}
/// While a locked note is open, looks now and then whether the person is still there.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // The handle only goes to Windows, which checks it.
pub fn guard(h: HWND, on: bool) { unsafe { if on { SetTimer(h, GUARD, 30_000, None); } else { KillTimer(h, GUARD); } } }
fn redraw(h: HWND) { unsafe { InvalidateRect(h, null(), 0); } }
/// After a key or a click: draw, and let the caret start its blink again.
unsafe fn busy(h: HWND) {
    redraw(h);
    BLINKS.store(0, Relaxed);
    // Windows can be set to a caret that does not blink.
    match GetCaretBlinkTime() { u32::MAX => { KillTimer(h, BLINK); } n => { SetTimer(h, BLINK, n.clamp(200, 2000), None); } }
    if with(h, |a| { a.lit = true; a.said.as_ref().is_some_and(|s| s.1.elapsed().as_secs() < 1) }) == Some(true) { SetTimer(h, SAID, 5100, None); }
}
static BLINKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The window border follows the theme.
fn frame_colors(h: HWND) {
    let c = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| { let t = a.cv.th(); if a.quick { t.line_strong } else { t.line } }))).unwrap_or(0);
    let c = (c >> 16 & 255) | (c & 0xff00) | (c & 255) << 16;
    unsafe { DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, &c as *const _ as *const _, 4); }
}
unsafe fn monitor(h: HWND) -> MONITORINFO { let mut m: MONITORINFO = std::mem::zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m); m }
unsafe fn full(h: HWND, on: bool) {
    static OLD: std::sync::Mutex<Option<[i32; 4]>> = std::sync::Mutex::new(None);
    let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
    if on {
        if IsZoomed(h) != 0 { ShowWindow(h, SW_RESTORE); }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        *OLD.lock().unwrap() = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
        let m = monitor(h).rcMonitor;
        SetWindowLongPtrW(h, GWL_STYLE, ((style & !WS_OVERLAPPEDWINDOW) | WS_POPUP) as isize);
        SetWindowPos(h, HWND_TOP, m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_FRAMECHANGED);
    } else if let Some([x, y, w, t]) = OLD.lock().unwrap().take() {
        SetWindowLongPtrW(h, GWL_STYLE, ((style & !WS_POPUP) | WS_OVERLAPPEDWINDOW) as isize);
        SetWindowPos(h, null_mut(), x, y, w, t, SWP_FRAMECHANGED | SWP_NOZORDER);
    }
}
unsafe fn frame(h: HWND) -> i32 { let d = GetDpiForWindow(h); GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) }
fn xy(l: LPARAM) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }
unsafe fn client(h: HWND, l: LPARAM) -> (i32, i32) { let (x, y) = xy(l); let mut p = POINT { x, y }; ScreenToClient(h, &mut p); (p.x, p.y) }
fn down(k: u16) -> bool { unsafe { GetKeyState(k as i32) < 0 } }
/// AltGr types letters on many keyboards, though Windows reports it as Ctrl and Alt.
fn altgr() -> bool { down(VK_RMENU) && down(VK_CONTROL) }

unsafe fn remember(h: HWND) {
    if with(h, |a| a.stick.is_some()) == Some(true) { let mut r: RECT = std::mem::zeroed(); if IsIconic(h) == 0 && GetWindowRect(h, &mut r) != 0 { with(h, |a| a.stick_rect([r.left, r.top, r.right - r.left, r.bottom - r.top])); } return; }
    if h.is_null() || with(h, |a| a.quick || a.full) != Some(false) { return; }
    let mut p: WINDOWPLACEMENT = std::mem::zeroed();
    p.length = size_of::<WINDOWPLACEMENT>() as u32;
    GetWindowPlacement(h, &mut p);
    let (r, m) = (p.rcNormalPosition, monitor(h));
    // Placement is measured from the work area; the window is made in screen coordinates.
    let (dx, dy) = (m.rcWork.left - m.rcMonitor.left, m.rcWork.top - m.rcMonitor.top);
    with(h, |a| { a.set.max = p.showCmd == SW_SHOWMAXIMIZED as u32 || p.flags & WPF_RESTORETOMAXIMIZED != 0; a.set.rect = Some([r.left + dx, r.top + dy, r.right - r.left, r.bottom - r.top]); a.set.save(); });
}
unsafe fn composing(h: HWND, lp: LPARAM) {
    let c = ImmGetContext(h);
    if c.is_null() { return; }
    let get = |what| { let n = ImmGetCompositionStringW(c, what, null_mut(), 0); let mut b = vec![0u16; n.max(0) as usize / 2]; ImmGetCompositionStringW(c, what, b.as_mut_ptr() as *mut _, n.max(0) as u32); String::from_utf16_lossy(&b) };
    if lp as u32 & GCS_RESULTSTR != 0 { let s = get(GCS_RESULTSTR); with(h, |a| { a.view.comp.clear(); if !s.is_empty() && a.takes_words() { a.write_in(&s); } }); }
    if lp as u32 & GCS_COMPSTR != 0 || lp == 0 { 
        let s = get(GCS_COMPSTR);
        let n = ImmGetCompositionStringW(c, GCS_COMPATTR, null_mut(), 0).max(0);
        let mut b = vec![0u8; n as usize];
        ImmGetCompositionStringW(c, GCS_COMPATTR, b.as_mut_ptr() as *mut _, n as u32);
        let on = |k: &u8| matches!(*k as u32, ATTR_TARGET_CONVERTED | ATTR_TARGET_NOTCONVERTED);
        let part = b.iter().position(on).map_or(0..0, |i| i as u32..(i + b[i..].iter().take_while(|k| on(k)).count()) as u32);
        let at = ImmGetCompositionStringW(c, GCS_CURSORPOS, null_mut(), 0);
        with(h, |a| { (a.view.comp_part, a.view.comp_at) = (part, if at < 0 { u32::MAX } else { at as u32 & 0xffff }); a.view.comp = if a.takes_words() { s } else { String::new() }; });
    }
    if let Some(r) = with(h, |a| { a.render(); a.comp_at }) {
        let f = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: r.x, y: r.y }, rcArea: std::mem::zeroed() };
        ImmSetCompositionWindow(c, &f);
        let f = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: POINT { x: r.x, y: r.bottom() }, rcArea: RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() } };
        ImmSetCandidateWindow(c, &f);
    }
    ImmReleaseContext(h, c);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        // Keep Windows' own side and bottom borders (resizing, shadow, snapping); take over the top.
        WM_NCCALCSIZE => {
            if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME == 0 { return 0; }
            let r = lp as *mut RECT; // either way lp starts with the window rectangle
            let top = (*r).top;
            DefWindowProcW(h, m, wp, lp);
            (*r).top = top + if IsZoomed(h) != 0 { frame(h) } else { 0 };
            return 0;
        }
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, wp, lp);
            if d != HTCLIENT as isize { return d; }
            let (x, y) = client(h, lp);
            let mut c: RECT = std::mem::zeroed();
            GetClientRect(h, &mut c);
            let f = frame(h);
            if IsZoomed(h) == 0 && y < f / 2 && with(h, |a| a.full) == Some(false) { return if x < f { HTTOPLEFT } else if x >= c.right - f { HTTOPRIGHT } else { HTTOP } as isize; }
            let hit = with(h, |a| (a.at(x, y), y < a.cv.px(if a.stick.is_some() { 30.0 } else { draw::TITLE_H }) && matches!(a.over, Over::None) && !a.full));
            return match hit { Some((Some(Act::Max), _)) => HTMAXBUTTON, Some((None, true)) => HTCAPTION, _ => HTCLIENT } as isize;
        }
        WM_NCMOUSEMOVE | WM_MOUSEMOVE => {
            let (x, y) = if m == WM_MOUSEMOVE { xy(lp) } else { client(h, lp) };
            if with(h, |a| { if a.hover != (x, y) { a.tip_on = false; } a.mouse_move(x, y) }) == Some(true) { redraw(h); SetTimer(h, TIP, 550, None); }
            if with(h, |a| a.pulling()) == Some(true) { SetTimer(h, PULL, 30, None); }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | if m == WM_MOUSEMOVE { 0 } else { TME_NONCLIENT }, hwndTrack: h, dwHoverTime: 0 };
            if !(cfg!(debug_assertions) && std::env::var_os("ZAKKI_HOLD").is_some()) { TrackMouseEvent(&mut t); }
            if m == WM_MOUSEMOVE { return 0; }
        }
        // Windows 11 shows its snap menu over the maximize button, so clicks on it arrive here.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp == HTMAXBUTTON as usize => { with(h, |a| a.press = Some(Act::Max)); return 0; }
        WM_NCLBUTTONUP if wp == HTMAXBUTTON as usize => { with(h, |a| if a.press.take() == Some(Act::Max) { a.act(Act::Max) }); return 0; }
        // Outside a menu or the palette, the title bar closes it too.
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => { if with(h, |a| { a.tip_on = false; a.drag == Drag::None && a.mouse_move(-1, -1) }) == Some(true) { redraw(h); } return 0; }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h);
            let (x, y) = xy(lp);
            // Three quick clicks in one place take the whole line.
            static LAST: std::sync::Mutex<(u32, i32, i32, u32)> = std::sync::Mutex::new((0, 0, 0, 0));
            let t = GetMessageTime() as u32;
            let n = { let mut l = LAST.lock().unwrap(); let near = t.wrapping_sub(l.0) < GetDoubleClickTime() && (x - l.1).abs() < 5 && (y - l.2).abs() < 5; let n = if near { l.3 % 3 + 1 } else { 1 }; *l = (t, x, y, n); n };
            with(h, |a| { a.tip_on = false; a.mouse_down(x, y, n, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)) });
            busy(h);
            return 0;
        }
        WM_LBUTTONUP => { let (x, y) = xy(lp); KillTimer(h, PULL); with(h, |a| a.mouse_up(x, y)); ReleaseCapture(); busy(h); return 0; }
        // Something else took the mouse in the middle of a drag.
        WM_CAPTURECHANGED => { with(h, |a| a.mouse_lost()); redraw(h); return 0; }
        WM_MBUTTONUP => { let (x, y) = xy(lp); with(h, |a| a.mouse_middle(x, y)); busy(h); return 0; }
        WM_RBUTTONUP => { let (x, y) = xy(lp); with(h, |a| a.mouse_right(x, y)); redraw(h); return 0; }
        WM_XBUTTONUP => { with(h, |a| a.run(if wp >> 16 == 1 { "tab-prev" } else { "tab-next" })); redraw(h); return 1; }
        WM_MOUSEHWHEEL => { with(h, |a| a.wheel_side((wp >> 16) as i16 as f32 / 120.0)); redraw(h); return 1; }
        WM_MOUSEWHEEL => {
            let by = (wp >> 16) as i16 as f32 / 120.0;
            let mut lines = 3u32;
            SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &mut lines as *mut _ as *mut _, 0);
            with(h, |a| { a.tip_on = false; if wp & 4 != 0 { a.wheel_side(-by) } else { a.wheel(by, wp & 8 != 0, lines.min(100) as f32) } });
            redraw(h);
            return 0;
        }
        WM_SETCURSOR if lp as u32 & 0xffff == HTCLIENT => {
            let c = with(h, |a| match a.at(a.hover.0, a.hover.1) { _ if matches!(a.drag, Drag::Side(_)) => IDC_SIZEWE, _ if matches!(a.drag, Drag::Line(..)) => IDC_SIZENS, Some(Act::Grip(_)) if a.drag == Drag::None => IDC_SIZEALL, Some(Act::Edge) if a.drag == Drag::None => IDC_SIZEWE, _ if matches!(a.drag, Drag::Split(_)) => if a.split.as_ref().is_some_and(|s| s.down) { IDC_SIZENS } else { IDC_SIZEWE }, Some(Act::Divide) if a.drag == Drag::None => if a.split.as_ref().is_some_and(|s| s.down) { IDC_SIZENS } else { IDC_SIZEWE }, Some(Act::Half) if a.drag == Drag::None => match a.split.as_ref().and_then(|s| Some(s.view.hit(&a.tabs[a.find(s.id)?].d, a.hover.0, a.hover.1).1)) { Some(view::On::Place(..)) => IDC_HAND, _ => IDC_IBEAM }, _ if a.drag != Drag::None && !matches!(a.drag, Drag::Text { .. } | Drag::Column(..) | Drag::Field(_)) => IDC_ARROW, Some(Act::Field(_)) => IDC_IBEAM, Some(Act::Page) => a.cursor(down(VK_CONTROL)), _ => IDC_ARROW }).unwrap_or(IDC_ARROW);
            SetCursor(LoadCursorW(null_mut(), c));
            return 1;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let k = wp as u32;
            // An input method is at work.
            if k == VK_PROCESSKEY as u32 { return DefWindowProcW(h, m, wp, lp); }
            let (c, s, a) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
            if k == VK_F4 as u32 && a && !c || k == VK_SPACE as u32 && a { return DefWindowProcW(h, m, wp, lp); }
            // Alt with a number pad types a character by its code.
            let pad = a && !c && (0x60..=0x69).contains(&k) || a && !c && lp >> 24 & 1 == 0 && matches!(k, 0x21..=0x28 | 0x0c | 0x2d);
            if !altgr() && !pad {
                let used = if s && k == VK_F10 as u32 { with(h, |x| x.key(VK_APPS as u32, false, false, false)) } else { with(h, |x| x.key(k, c, s, a)) };
                if used == Some(true) {
                    // The same key must not type a letter as well.
                    let mut q: MSG = std::mem::zeroed();
                    while PeekMessageW(&mut q, h, if m == WM_KEYDOWN { WM_CHAR } else { WM_SYSCHAR }, if m == WM_KEYDOWN { WM_DEADCHAR } else { WM_SYSDEADCHAR }, PM_REMOVE) != 0 {}
                    busy(h);
                    return 0;
                }
                if m == WM_KEYDOWN { return 0; }
            } else if m == WM_KEYDOWN { return 0; }
        }
        WM_KEYUP | WM_SYSKEYUP if wp as u16 == VK_CONTROL => { with(h, |a| a.let_go()); }
        // Alt alone would open a menu this window does not have, and typing would stop.
        // Alt+F4 and the taskbar. Setup and Windows itself close the window without asking.
        WM_SYSCOMMAND if wp & 0xfff0 == SC_CLOSE as usize => { with(h, |a| a.leave()); redraw(h); return 0; }
        WM_SYSCOMMAND if wp & 0xfff0 == SC_KEYMENU as usize && lp == 0 => return 0,
        WM_CHAR | WM_SYSCHAR if m == WM_CHAR || altgr() => {
            static HALF: std::sync::Mutex<u16> = std::sync::Mutex::new(0);
            let u = wp as u16;
            if (0xd800..0xdc00).contains(&u) { *HALF.lock().unwrap() = u; return 0; }
            let first = std::mem::take(&mut *HALF.lock().unwrap());
            let c = if (0xdc00..0xe000).contains(&u) { char::decode_utf16([first, u]).next().and_then(|c| c.ok()) } else { char::from_u32(u as u32) };
            if let Some(c) = c { with(h, |a| a.typed(c)); busy(h); }
            return 0;
        }
        // Other programs, such as the emoji panel's helpers, send whole characters this way.
        WM_UNICHAR => { if wp == UNICODE_NOCHAR as usize { return 1; } if let Some(c) = char::from_u32(wp as u32) { with(h, |a| a.typed(c)); busy(h); } return 0; }
        WM_IME_SETCONTEXT => return DefWindowProcW(h, m, wp, lp & !(ISC_SHOWUICOMPOSITIONWINDOW as isize)),
        WM_IME_STARTCOMPOSITION => { composing(h, 0); return 0; }
        WM_IME_COMPOSITION => { composing(h, lp); busy(h); return 0; }
        WM_IME_ENDCOMPOSITION => { with(h, |a| a.view.comp.clear()); redraw(h); return 0; }
        WM_IME_REQUEST => {}
        WM_ACTIVATE => {
            let on = wp & 0xffff != 0;
            with(h, |a| { a.active = on; if on && a.stick.is_some() { a.check(0); } if on && a.ready && !a.quick { let i = a.cur; a.check(i); a.git_look(i, false); if let Some(o) = a.split.as_ref().and_then(|s| a.find(s.id)).filter(|o| *o != a.cur) { a.check(o); } a.read_notes(); a.dirs.clear(); } if !on { a.let_go(); a.tip_on = false; } });
            if !on { SetTimer(h, KEEP, 10, None); }
            busy(h);
        }
        WM_SETFOCUS => { CreateCaret(h, null_mut(), 1, 20); access::front(); }
        WM_KILLFOCUS => { DestroyCaret(); }
        WM_GETOBJECT => if let Some(r) = access::ask(h, wp, lp) { redraw(h); return r; },
        access::WM_ACCESS if wp == access::PAGE => {
            if let Some((doc, q)) = access::asked(lp) { let show = matches!(q, access::Ask::Show(_) | access::Ask::Select(_)); access::answered(lp, with(h, |a| a.page_says(doc, q)).flatten()); if show { redraw(h); } }
            return 0;
        }
        access::WM_ACCESS => {
            if wp != access::LOOK { with(h, |a| if let Some((r, x)) = a.hits.iter().find(|x| access::id(&x.1) == lp as u64).cloned() { match x { Act::Field(f) if wp == access::WRITE => { a.focus = f; a.fields[f as usize].set(&access::text()); a.field_changed(); } _ if wp == access::SHOW => {}
                // Only the keyboard goes there. What is selected stays as it is.
                Act::Page => (a.focus, a.ring) = (app::Focus::Page, None),
                Act::Field(f) => { (a.focus, a.ring) = (f, None); let t = &mut a.fields[f as usize]; (t.a, t.h) = (0, t.s.len()); }
                Act::Tab(_) => { a.mouse_down(r.x + r.w / 2, r.y + r.h / 2, 1, false, true, false); a.mouse_lost(); }
                x if matches!(wp, access::PRESS | access::MORE) => a.act(x),
                x => { if a.focus == app::Focus::Page && matches!(a.over, app::Over::None) { a.focus = app::Focus::Side; } a.ring = Some(x); }
            } }); busy(h); }
            access::looked(with(h, |a| { a.render(); a.describe() }).flatten());
            return 0;
        }
        WM_TIMER => {
            match wp {
                // After a while without a key the caret stays lit, and nothing runs at all.
                BLINK => { let n = BLINKS.fetch_add(1, Relaxed); let on = with(h, |a| { a.lit = !a.lit || n > 18; a.active }) == Some(true); if n > 18 || !on { KillTimer(h, BLINK); } if let Some(v) = with(h, |a| a.view.carets.clone()) { for r in v.iter().take(50) { InvalidateRect(h, &RECT { left: r.x - 1, top: r.y - 1, right: r.right() + 1, bottom: r.bottom() + 1 }, 0); } } }
                KEEP => { KillTimer(h, KEEP); WRITING.set(None); with(h, |a| if a.drag == Drag::None { a.keep(false) } else { a.after.push(After::Keep) }); redraw(h); }
                TIP => { KillTimer(h, TIP); with(h, |a| { a.tip_on = true; a.peek_up(); }); redraw(h); }
                PULL => { if with(h, |a| { let p = a.pulling(); if p { let (x, y) = a.hover; a.mouse_move(x, y); } p }) != Some(true) { KillTimer(h, PULL); } redraw(h); }
                FOLLOW => { if with(h, |a| { let i = a.follow.and_then(|f| a.find(f)); if let Some(i) = i { a.check(i); } i.is_some() }) != Some(true) { KillTimer(h, FOLLOW); } redraw(h); }
                GUARD => { if with(h, |a| a.watch()) != Some(true) { KillTimer(h, GUARD); } redraw(h); }
                HOURS => { with(h, |a| { if a.set.look { a.look(false) } a.back_up(true); }); }
                SAID => { KillTimer(h, SAID); redraw(h); }
                _ => {}
            }
            return 0;
        }
        stick::WM_FINISH_STICK => {
            let status = with(h, |a| a.finish_requested(wp, lp != 0)).unwrap_or(2);
            if status == 1 && DestroyWindow(h) == 0 { return 2; }
            return status;
        }
        stick::WM_SEEN | stick::WM_STICKS => { with(h, |a| if a.stick.is_some() || a.ready { a.look_again(m == stick::WM_STICKS) }); redraw(h); return 0; }
        ring::WM_DUE => { with(h, |a| if a.ready { a.due = day::load(); }); redraw(h); return 0; }
        WM_EXITSIZEMOVE => { remember(h); return 0; }
        WM_DATA => { if with(h, |a| a.receive()) == Some(true) { redraw(h); } return 0; }
        // The window is up and can be typed in. Now for everything that could wait.
        WM_SETTLE => { if with(h, |a| { if !a.quick { a.settle(); } !a.quick }) == Some(true) && quick::wanted() { quick::ensure(); } DragAcceptFiles(h, 1); SetTimer(h, HOURS, 12 * 3600 * 1000, None); return 0; }
        WM_DROPFILES => {
            let d = wp as HDROP;
            let v: Vec<PathBuf> = (0..DragQueryFileW(d, u32::MAX, null_mut(), 0)).map(|i| { let mut b = vec![0u16; DragQueryFileW(d, i, null_mut(), 0) as usize + 1]; DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32); PathBuf::from(os::text(&b)) }).collect();
            DragFinish(d);
            with(h, |a| {
                // A picture that is dropped on a note goes into it.
                if a.doc().is_note() && !a.doc().locked && !a.doc().shut && v.iter().all(|p| pic::is_picture(p)) { for p in v { match pic::take(&p) { Some(p) => a.put_picture(&p), None => a.say(words::tr("This picture could not be read")) } } }
                else if !a.quick { for p in v { a.open(&p); } }
            });
            SetForegroundWindow(h);
            redraw(h);
            return 0;
        }
        // From a second start, or the quick note. Any program can send this, so it only ever opens files or adds to the inbox.
        WM_COPYDATA if lp != 0 => {
            let d = &*(lp as *const COPYDATASTRUCT);
            if !matches!(d.dwData, OPEN | INBOX) || d.lpData.is_null() || d.cbData > 8 << 20 || CLOSING.get() { return 0; }
            let u: Vec<u16> = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize).chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            let s = String::from_utf16_lossy(&u);
            if d.dwData == OPEN { TAKEN.set(Some(GetTickCount())); }
            let ok = with(h, |a| if d.dwData == INBOX { quick::add(a, &s) } else { open_all(a, &s); true }) == Some(true);
            if d.dwData == OPEN { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } else if IsWindowVisible(h) == 0 { ShowWindow(h, SW_SHOW); } os::front(h, None); }
            redraw(h);
            return ok as LRESULT;
        }
        WM_SIZE => {
            if wp == SIZE_MINIMIZED as usize { return 0; }
            with(h, |a| { a.maximized = wp == SIZE_MAXIMIZED as usize; a.cv.resize(lp as i32 & 0xffff, (lp >> 16) as i32 & 0xffff); a.tab_show = true; });
            redraw(h);
            return 0;
        }
        WM_SETTINGCHANGE => { if with(h, |a| a.look_at_windows()) == Some(true) { busy(h); } }
        WM_DPICHANGED => {
            with(h, |a| { a.cv.set_scale((wp & 0xffff) as f32 / 96.0); a.forget(); });
            let r = &*(lp as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return 0;
        }
        WM_GETMINMAXINFO => { let s = GetDpiForWindow(h) as f32 / 96.0; let (w, t) = if with(h, |a| a.quick) == Some(true) { (240.0, 140.0) } else { (420.0, 260.0) }; (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (w * s) as i32, y: (t * s) as i32 }; return 0; }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let at = with(h, |a| { a.render(); BitBlt(dc, 0, 0, a.cv.w, a.cv.h, a.cv.dc, 0, 0, SRCCOPY); a.comp_at });
            EndPaint(h, &ps);
            // Magnifiers and other helpers follow Windows' own caret, so it goes along unseen.
            if let Some(r) = at { if GetFocus() == h { SetCaretPos(r.x, r.y); } }
            access::drawn(|| with(h, |a| a.describe()).flatten());
            return 0;
        }
        WM_QUERYENDSESSION => { with(h, |a| a.keep(true)); return 1; }
        WM_ENDSESSION => { if wp != 0 { CLOSING.set(true); remember(h); with(h, |a| a.keep(true)); trouble::finish(); } return 0; }
        WM_CLOSE => {
            CLOSING.set(true);
            remember(h);
            let asked = ASKED.take().unwrap_or(GetMessageTime() as u32);
            let again = wp != setup::UNINSTALLING && overtook(TAKEN.get(), asked, GetTickCount());
            if with(h, |a| { if a.stick.is_some() { a.keep(true); return true; } if a.quick { return quick::finish(a); } a.keep(true); a.let_wait(None); a.stop_run(); AGAIN.set(again && !a.leaving); if let (app::Up::Ready(p), true, false) = (a.up.clone(), a.set.by_itself, wp == setup::UNINSTALLING) { if !std::mem::take(&mut a.leaving) { if update::go(&p, again) { AGAIN.set(false); } } } true }) == Some(false) { CLOSING.set(false); redraw(h); return 0; }
            DestroyWindow(h);
            return 0;
        }
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

/// Opens what a start asked for: one path a line, and perhaps a line to go to or an event to set when its tab closes.
fn open_all(a: &mut App, s: &str) {
    let mut any = false;
    for l in s.lines() {
        match l.split_once('\t') {
            Some(("line", n)) => if let (Ok(n), true) = (n.parse::<usize>(), any) { a.act(Act::Line(n.saturating_sub(1))); },
            Some(("wait", e)) => if any { let id = a.doc().id; a.waits.push((id, e.into())); },
            Some(("cmd", c)) => if matches!(c, "new" | "settings" | "tasks") || std::env::var_os("ZAKKI_HOME").is_some() { if let Some(c) = cmds::by(c) { a.run(c.id); } },
            Some(("search", q)) => a.show_search(q),
            Some(("file", p)) => { any = true; a.open(&PathBuf::from(p)); }
            _ => {}
        }
    }
}
/// What the command line asks to open. `text` is everything after the program's own name.
fn wanted(text: &str, notepad: bool) -> (String, bool) {
    let mut out = String::new();
    let mut wait = notepad;
    let put = |out: &mut String, p: &str| { let p = std::path::absolute(p).unwrap_or(p.into()); out.push_str(&format!("file\t{}\n", p.display())); };
    if notepad {
        // Notepad takes everything after its switches as one name, with or without quotes.
        let mut t = text.trim();
        while let Some(r) = t.strip_prefix('/').filter(|r| r.get(1..2).is_none_or(|c| c == " ")) { t = r.get(1..).unwrap_or("").trim_start(); }
        let t = t.trim().trim_matches('"');
        if t.is_empty() { return (out, false); }
        let p = PathBuf::from(t);
        if !p.exists() && p.extension().is_none() { put(&mut out, &format!("{t}.txt")); } else { put(&mut out, t); }
        return (out, true);
    }
    let mut line = None;
    let mut args = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    while let Some(a) = args.next() {
        if let Some(n) = a.strip_prefix("-n").filter(|n| n.parse::<usize>().is_ok()) { line = Some(n.to_string()); }
        else if a == "--wait" { wait = true; }
        else if a == "--settings" { out.push_str("cmd\tsettings\n"); }
        else if a == "--tasks" { out.push_str("cmd\ttasks\n"); }
        else if a == "--search" { if let Some(q) = args.next() { out.push_str(&format!("search\t{}\n", q.split_whitespace().collect::<Vec<_>>().join(" "))); } }
        else if a.starts_with('-') { continue; }
        else { put(&mut out, &a); if let Some(n) = line.take() { out.push_str(&format!("line\t{n}\n")); } }
    }
    if let Some(n) = line { out.push_str(&format!("line\t{n}\n")); }
    (out, wait)
}
/// Hands text to a window that is open already.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // The handle only goes to Windows, which checks it.
pub fn send(to: HWND, what: usize, s: &str) -> bool {
    let u: Vec<u16> = s.encode_utf16().collect();
    let d = COPYDATASTRUCT { dwData: what, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as *mut _ };
    let mut ok = 0;
    unsafe { SendMessageTimeoutW(to, WM_COPYDATA, 0, &d as *const _ as LPARAM, SMTO_ABORTIFHUNG, 8000, &mut ok) != 0 && ok != 0 }
}
/// The window that is open already. An administrator's and the person's own stay apart, as Windows wants it.
/// Waits for it a moment if it is only just starting.
pub fn other(patient: bool) -> HWND { other_than(patient, null_mut()) }
fn other_than(patient: bool, not: HWND) -> HWND {
    let me = os::elevated(None);
    for _ in 0..if patient { 200 } else { 1 } {
        let mut h = null_mut();
        loop { h = unsafe { FindWindowExW(null_mut(), h, class(), null()) }; if h.is_null() { break; } let mut pid = 0; unsafe { GetWindowThreadProcessId(h, &mut pid); } if h != not && os::elevated(Some(pid)) == me { return h; } }
        if patient { std::thread::sleep(std::time::Duration::from_millis(25)); }
    }
    null_mut()
}
/// Held by a start from its last look for another window until its own can be found. Two starts in the same moment would
/// otherwise both open one, with the same tabs, and the one closed last would write its list over the other's.
struct Turn(HANDLE);
impl Turn {
    /// None if another start has had it for `ms` already.
    fn take(name: &str, ms: u32) -> Option<Turn> {
        let t = Turn(unsafe { CreateMutexW(null(), 0, os::wide(name).as_ptr()) });
        // One that can't even be made stops nobody. One whose start ended on the way is free.
        if !t.0.is_null() && unsafe { WaitForSingleObject(t.0, ms) } == WAIT_TIMEOUT { return None; }
        Some(t)
    }
}
impl Drop for Turn { fn drop(&mut self) { if !self.0.is_null() { unsafe { ReleaseMutex(self.0); CloseHandle(self.0); } } } }
/// As with the windows: an administrator's and the person's own stay apart, and so do those of tests.
fn turn_name(elevated: Option<bool>) -> String { format!("Local\\{}Start{}", if std::env::var_os("ZAKKI_HOME").is_some() { "ZakkiTest" } else { "Zakki" }, match elevated { Some(true) => "Administrator", Some(false) => "", None => "Unknown" }) }

fn main() {
    // From System32 only, never beside the exe. The linker's flag for this does not cover libraries loaded later.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX); }
    // A file name may hold half a character, which must not stop Zakki from starting.
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    // Only the first word is an order to Zakki itself: in Notepad's place, the rest is whatever a program wanted of Notepad.
    let has = |s: &str| args.get(1).is_some_and(|a| a == s);
    // Setup goes by Windows' language, everything else by the one that was chosen.
    words::speak(None);
    if let Some(c) = update::from_args(&args).or_else(|| setup::from_args(&args)) { std::process::exit(c); }
    words::speak(store::Set::spoken());
    if has("--find-notes") { return place::print(&args[2..].join(" ")); }
    if has("--stay") { trouble::start(false); return quick::stay(); }
    if has("--remind") { trouble::start(false); return ring::run(); }
    let raw = unsafe { let p = GetCommandLineW(); let mut n = 0; while *p.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) };
    let (rest, notepad) = setup::after_me(&raw);
    if setup::hand_over(&raw) { return; }
    if has("--quick") { return window(true, String::new(), false, None, None); }
    if has("--stick") {
        let Some(s) = args.get(2).and_then(|f| stick::Stick::load(std::path::Path::new(f))).filter(|s| s.ours()) else { return };
        // Its note was deleted. If the whole folder is away, such as on a drive that is not plugged in, it may come back.
        if !s.path.exists() { if os::notes().exists() { let _ = std::fs::remove_file(&s.file); } return; }
        if s.hold() { window(true, String::new(), false, Some(s), None); }
        return;
    }
    let (want, wait) = wanted(rest, notepad);
    // Every path is whole now. The folder that a file was opened from is no place to look for programs, and stays free to be moved.
    let _ = std::env::set_current_dir(os::windows("System32"));
    // Programs that call for Notepad often wait until it closes. So does this start, until that tab is closed.
    let wait = wait && want.contains("file\t");
    let mut h = other(false);
    if wait && h.is_null() { if let Ok(e) = std::env::current_exe() { os::start(&e, ""); h = other(true); } }
    let (mut turn, mut refused) = (None, null_mut());
    // A window may be closing just now, and another start may open one meanwhile. So it looks again, with the turn.
    for _ in 0..4 {
        if h.is_null() {
            turn = Turn::take(&turn_name(os::elevated(None)), 5000);
            h = other_than(false, refused);
            if h.is_null() { break; }
            // Only for opening a window. Handing something over can take long.
            turn = None;
        }
        let name = format!("Local\\ZakkiTab{}", std::process::id());
        let event = if wait { unsafe { CreateEventW(null(), 1, 0, os::wide(&name).as_ptr()) } } else { null_mut() };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, &mut pid); AllowSetForegroundWindow(pid); }
        let s = if wait { format!("{want}wait\t{name}\n") } else if want.is_empty() && notepad { "cmd\tnew\n".into() } else { want.clone() };
        if send(h, OPEN, &s) {
            if wait { unsafe { let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); let v = [event, p]; WaitForMultipleObjects(if p.is_null() { 1 } else { 2 }, v.as_ptr(), 0, INFINITE); } }
            return;
        }
        refused = std::mem::replace(&mut h, null_mut());
    }
    // A window that does not answer, such as an administrator's, keeps its tabs to itself. So does one that is still on its
    // way after all that time: this one gets a list of its own then.
    let alone = turn.is_none() || unsafe { !FindWindowW(class(), null()).is_null() };
    window(false, want, alone, None, turn);
}

#[test]
fn one_start_at_a_time() {
    let name = format!("Local\\ZakkiTest {}", std::process::id());
    let first = Turn::take(&name, 0).unwrap();
    let other = |ms: u32| { let n = name.clone(); std::thread::spawn(move || Turn::take(&n, ms).is_some()).join().unwrap() };
    assert!(!other(50), "another start waits, and no longer than it was told");
    let late = { let n = name.clone(); std::thread::spawn(move || Turn::take(&n, 5000).is_some()) };
    std::thread::sleep(std::time::Duration::from_millis(50));
    drop(first);
    assert!(late.join().unwrap(), "it goes on as soon as the window is there");
    { let n = name.clone(); std::thread::spawn(move || std::mem::forget(Turn::take(&n, 0).unwrap())).join().unwrap(); }
    assert!(other(0), "a start that ended on the way keeps nobody waiting");
    assert_ne!(turn_name(Some(true)), turn_name(Some(false)), "an administrator's has its own");
}

/// Somebody types without a pause: it is written down after five seconds all the same, also while Windows' clock starts over.
#[test]
fn typing_without_a_pause_is_written_down() {
    for start in [0u32, 1000, u32::MAX - 2000] {
        // A letter every 100 ms, and each puts it off by 700 ms unless it is overdue.
        let (mut at, mut t) = (start.wrapping_add(700), start);
        while t.wrapping_sub(start) < 60_000 && at.wrapping_sub(t) as i32 > 0 { t = t.wrapping_add(100); if !overdue(start, t) { at = t.wrapping_add(700); } }
        assert!((5000..=5700).contains(&t.wrapping_sub(start)), "{}", t.wrapping_sub(start));
    }
}

/// How much of a rectangle lies on an area.
fn shared([x, y, w, h]: [i32; 4], r: &RECT) -> i64 {
    let (right, bottom) = (x.saturating_add(w).min(r.right), y.saturating_add(h).min(r.bottom));
    let (a, b) = (right.saturating_sub(x.max(r.left)), bottom.saturating_sub(y.max(r.top)));
    if a <= 0 || b <= 0 { 0 } else { a as i64 * b as i64 }
}
/// A remembered window stays where it was when most of it, or enough of its title to drag it by, is on the screen.
/// Windows' frames have invisible borders of a few pixels, so one put against an edge always sticks out a little.
fn seen(rect: [i32; 4], work: &RECT, min: (i32, i32), k: f32) -> bool {
    let [x, y, w, h] = rect;
    if w < min.0 || h < min.1 { return false; }
    let title = [x, y, w, (30. * k) as i32];
    shared(rect, work) * 2 >= w as i64 * h as i64 || shared(title, work) >= (w.min((120. * k) as i32) as i64) * title[3] as i64
}
/// In the middle of the work area, no bigger than it.
fn fit([_, _, w, h]: [i32; 4], work: &RECT, min: (i32, i32)) -> [i32; 4] {
    let (width, height) = ((work.right - work.left).max(1), (work.bottom - work.top).max(1));
    let (w, h) = (w.max(min.0).min(width), h.max(min.1).min(height));
    [work.left + (width - w) / 2, work.top + (height - h) / 2, w, h]
}
/// Where a remembered window goes: where it was, or on the nearest screen when that one is gone or it is off it.
/// `quick` is any small window: the quick note, or a note on the desktop.
unsafe fn on_screen(rect: [i32; 4], quick: bool, scale: f32) -> [i32; 4] {
    let min = |s: f32| if quick { ((240. * s) as i32, (140. * s) as i32) } else { ((420. * s) as i32, (260. * s) as i32) };
    if rect[0] == CW_USEDEFAULT { return rect; }
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    let r = RECT { left: rect[0], top: rect[1], right: rect[0].saturating_add(rect[2]), bottom: rect[1].saturating_add(rect[3]) };
    let at = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
    if GetMonitorInfoW(at, &mut m) == 0 { return rect; }
    let (mut dx, mut dy) = (0, 0);
    let k = if GetDpiForMonitor(at, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 { dx as f32 / 96. } else { scale };
    if seen(rect, &m.rcWork, min(k), k) { rect } else { fit(rect, &m.rcWork, min(k)) }
}

#[test]
fn a_closing_window_turns_files_away() {
    let mut a = App::new(1.0, Default::default());
    a.alone = true;
    APP.with(|x| *x.borrow_mut() = Some(a));
    let tabs = || with(null_mut(), |a| a.tabs.len()).unwrap();
    let file = os::home().join("sent.txt");
    std::fs::write(&file, "Tea at six.").unwrap();
    let say = |what: usize| { let u: Vec<u16> = format!("file\t{}\n", file.display()).encode_utf16().collect(); let d = COPYDATASTRUCT { dwData: what, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as *mut _ }; unsafe { proc(null_mut(), WM_COPYDATA, 0, &d as *const _ as LPARAM) } };
    let before = tabs();
    CLOSING.set(true);
    assert_eq!((say(OPEN), say(INBOX), tabs()), (0, 0, before), "a closing window takes nothing");
    CLOSING.set(false);
    assert_eq!((say(OPEN), tabs()), (1, before + 1), "an open one takes the file");
    APP.with(|x| x.borrow_mut().take());
}

#[test]
fn a_start_that_overtakes_the_close_opens_zakki_again() {
    let mut a = App::new(1.0, Default::default());
    a.alone = true;
    APP.with(|x| *x.borrow_mut() = Some(a));
    let now = unsafe { GetTickCount() };
    let open = || { let d = COPYDATASTRUCT { dwData: OPEN, cbData: 0, lpData: [0u16].as_ptr() as *mut _ }; unsafe { proc(null_mut(), WM_COPYDATA, 0, &d as *const _ as LPARAM) } };
    let close = |asked: u32, how: usize| { ASKED.set(Some(asked)); unsafe { proc(null_mut(), WM_CLOSE, how, 0); } CLOSING.set(false); AGAIN.take() };
    assert!(!close(now, 0), "nothing was sent");
    assert_eq!(open(), 1);
    assert!(close(now.wrapping_sub(50), 0), "closed first, and the start got in before it");
    assert!(!close(now.wrapping_sub(50), setup::UNINSTALLING), "an uninstall never brings it back");
    APP.with(|x| x.borrow_mut().take());
    // Opened, then closed; and the same over the clock's end.
    assert!(!overtook(Some(1000), 1300, 1310) && overtook(Some(1300), 1000, 1310) && !overtook(None, 1000, 1310));
    assert!(!overtook(Some(u32::MAX - 5), 20, 30) && overtook(Some(20), u32::MAX - 5, 30));
}

#[test]
fn a_window_stays_where_it_was_unless_it_is_lost() {
    let work = RECT { left: -1600, top: 40, right: 0, bottom: 900 };
    let min = (420, 260);
    // Wholly on, and against the left, right and bottom edges with Windows' invisible borders sticking out.
    for rect in [[-1500, 80, 1200, 710], [-1607, 80, 800, 600], [-793, 80, 800, 600], [-1200, 307, 800, 600]] { assert!(seen(rect, &work, min, 1.), "{rect:?}"); }
    // Mostly off, but its title can still be dragged; and most of it on, with only its edge off.
    assert!(seen([-150, 100, 800, 600], &work, min, 1.) && seen([-1300, 500, 800, 600], &work, min, 1.));
    // Lost: off the screen, above it, too small or nonsense.
    for rect in [[200, 80, 500, 400], [-800, -700, 500, 400], [-800, 100, 1, 1], [-600, 100, i32::MAX, i32::MIN], [-60, 100, 800, 600]] {
        assert!(!seen(rect, &work, min, 1.), "{rect:?}");
        assert!(seen(fit(rect, &work, min), &work, min, 1.));
    }
    assert_eq!(fit([5000, 5000, 3000, 300], &work, min), [-1600, 320, 1600, 300]);
}

/// `quick` is any small window: the quick note, or with `stick` a note on the desktop.
fn window(quick: bool, want: String, alone: bool, stick: Option<stick::Stick>, turn: Option<Turn>) {
    trouble::start(!quick);
    show(quick, want, alone, stick, turn);
    // Last of all, as what fails while closing belongs in the list too.
    trouble::finish();
    if AGAIN.take() { if let Some(p) = std::env::current_exe().ok().and_then(|e| os::start(&e, "")) { unsafe { AllowSetForegroundWindow(p); } } }
}
fn show(quick: bool, want: String, alone: bool, stick: Option<stick::Stick>, turn: Option<Turn>) {
    unsafe {
        let me = GetModuleHandleW(null());
        let class = if stick.is_some() { stick::class() } else if quick { quick::CLASS } else { class() };
        let big = LoadImageW(me, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON), LR_SHARED);
        let small = LoadImageW(me, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED);
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: me, hIcon: big, hIconSm: small, hCursor: null_mut(), lpszClassName: class, ..std::mem::zeroed() };
        RegisterClassExW(&c);
        let set = store::Set::load();
        let scale = GetDpiForSystem() as f32 / 96.0;
        past::ON.store(set.past, Relaxed);
        let mut a = App::new(scale, set);
        if !quick { lang::load_own(&App::langs_dir()); snip::load(); }
        (a.quick, a.alone) = (quick, alone);
        let stuck = stick.clone();
        if let Some(s) = stick { a.active = false; if !a.stick_up(s) { return; } } else if quick { quick::begin(&mut a); } else { let s = if alone { String::new() } else { store::session() }; a.restore(&s); open_all(&mut a, &want); }
        let (rect, max, top) = (if let Some(s) = &stuck { s.rect } else { a.set.rect }, a.set.max, a.set.top);
        let p = |v: f32| (v * scale) as i32;
        let requested = if stuck.is_some() { rect.unwrap_or_else(|| stick::place(p(280.0), p(240.0))) } else if quick { quick::place(p(360.0), p(248.0)) } else { rect.unwrap_or([CW_USEDEFAULT, 0, p(1180.0), p(760.0)]) };
        let [x, y, w, t] = if !quick || stuck.is_some() { on_screen(requested, quick, scale) } else { requested };
        let style = if quick { WS_POPUP | WS_THICKFRAME | WS_SYSMENU } else { WS_OVERLAPPEDWINDOW };
        APP.with(|x| *x.borrow_mut() = Some(a));
        let h = CreateWindowExW(if quick && stuck.is_none() || top { WS_EX_TOPMOST } else { 0 } | if quick { WS_EX_TOOLWINDOW } else { 0 }, class, os::wide(if stuck.is_some() { words::tr("Sticky note") } else if quick { words::tr("Quick note") } else { "Zakki" }).as_ptr(), style, x, y, w, t, null_mut(), null_mut(), me, null());
        if h.is_null() { return trouble::note(problem_list::Problem::Page, trouble::windows()); }
        // From here on, other starts find this window.
        drop(turn);
        let dpi = GetDpiForWindow(h) as f32 / 96.0;
        // On a screen that is no longer there: back to one that is.
        if (!quick || stuck.is_some()) && rect.is_some() && MonitorFromWindow(h, MONITOR_DEFAULTTONULL).is_null() { let m = monitor(h).rcWork; SetWindowPos(h, null_mut(), m.left + 40, m.top + 40, w.min(m.right - m.left - 80), t.min(m.bottom - m.top - 80), SWP_NOZORDER); }
        with(h, |a| { a.window = h as isize; if a.cv.scale != dpi { a.cv.set_scale(dpi); a.forget(); } });
        frame_colors(h);
        // The frame is worked out again now that the top belongs to the window.
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
        // Sticky notes come back by themselves, so they never take the keyboard.
        // Never minimized, however it was left: Zakki is only ever started by hand or to open a file. Maximized if it was.
        if stuck.is_some() { ShowWindow(h, SW_SHOWNOACTIVATE); } else { os::front(h, Some(if max && !quick { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL })); }
        UpdateWindow(h);
        if stuck.is_none() { busy(h); }
        if let Some(p) = std::env::var_os("ZAKKI_TIMES") { let _ = std::fs::write(p, format!("{:.1} ms to the first picture\n", os::age())); }
        PostMessageW(h, WM_SETTLE, 0, 0);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
