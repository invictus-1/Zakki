//! The card that a reminder shows in the corner of the screen: got it, or again in a while.
//! What it shows is in <home>/ringing.txt until the person has answered, so a restart loses nothing.
use crate::words::tr;
use crate::{access::{self, Node, Role, Tree}, day::{self, Due, DAY}, gfx::*, os, path, peek, quick, stick, store::Set};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}};
use windows_sys::{core::PCWSTR, w, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW}, UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};

pub const CLASS: PCWSTR = w!("ZakkiRing");
const WM_MORE: u32 = WM_APP + 1;
/// To Zakki's windows: a reminder rang or was answered, so their list is another.
pub const WM_DUE: u32 = WM_APP + 6;
const MOST: usize = 4;
pub fn file() -> PathBuf { os::home().join("ringing.txt") }
pub fn any() -> bool { !day::list(&file()).is_empty() }
pub fn clear() { day::put_list(&file(), &[]); }
/// The same line rings once, however often it came due.
pub fn add(v: &[Due]) { let mut l = day::list(&file()); l.retain(|o| !v.iter().any(|n| n.path == o.path && n.line == o.line)); l.extend(v.iter().cloned()); day::put_list(&file(), &l); }
fn there() -> HWND { unsafe { FindWindowW(CLASS, null()) } }
pub fn open() -> bool { !there().is_null() }
/// A game, a film or a talk is on the whole screen. Then the card waits.
pub fn busy() -> bool { let mut s = 0; unsafe { SHQueryUserNotificationState(&mut s) >= 0 && s != QUNS_ACCEPTS_NOTIFICATIONS && s != QUNS_APP } }
pub fn show() { let h = there(); if !h.is_null() { unsafe { PostMessageW(h, WM_MORE, 0, 0); } } else if let Ok(e) = std::env::current_exe() { os::start(&e, "--remind"); } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum A { /** Got it, for all that can be seen. */ Shut, Open(usize), Fine(usize), /** Again at this time. */ Later(usize, Again) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Again { Soon, Hour, Morning }
fn when(a: Again, now: i64) -> i64 { match a { Again::Soon => now + 10, Again::Hour => now + 60, Again::Morning => (now.div_euclid(DAY) + 1) * DAY + 9 * 60 } }

struct Card { cv: Canvas, list: Vec<Due>, hits: Vec<(R, A, String)>, told: Vec<String>, mouse: (i32, i32), press: Option<A>, at: usize, keys: bool }
impl Card {
    fn new(scale: f32, theme: usize, list: Vec<Due>) -> Card { let mut c = Card { cv: Canvas::new(scale, theme), list, hits: vec![], told: vec![], mouse: (-1, -1), press: None, at: 0, keys: false }; c.render(); c }
    /// Draws it, and makes it as tall as it has to be.
    fn render(&mut self) {
        let (w, pad) = (self.cv.px(380.0), self.cv.px(16.0));
        let now = day::now();
        let v: Vec<(String, String, i32)> = self.list.iter().take(MOST).map(|d| { let t = peek::clean(&day::without(&d.line), 140); (if t.is_empty() { tr("Reminder").into() } else { t }, day::say(d.at, now)) }).collect::<Vec<_>>().into_iter().map(|(t, s)| { let h = self.cv.words_h(BODY, w - 2 * pad, 19.0, &t).min(self.cv.px(60.0)); (t, s, h) }).collect();
        let more = self.list.len().saturating_sub(MOST);
        let h = self.cv.px(40.0) + v.iter().map(|x| x.2 + self.cv.px(72.0)).sum::<i32>() + if more > 0 { self.cv.px(26.0) } else { 0 };
        if (self.cv.w, self.cv.h) != (w, h) { self.cv.resize(w, h); }
        self.hits.clear();
        self.told.clear();
        let t = self.cv.th();
        let all = self.cv.full();
        self.cv.fill(all, t.surface);
        self.cv.ring(all, 0.0, t.line_strong, 1.0);
        self.cv.fill(R::new(0, 0, w, self.cv.px(3.0)), t.accent);
        let mut q = all.inset(pad);
        q.y = self.cv.px(10.0);
        let mut top = q.top(self.cv.px(24.0));
        let n = self.cv.px(24.0);
        let shut = top.tail(n);
        let k = top.lead(self.cv.px(36.0));
        self.cv.text(Font { px: 14.0, ..crate::draw::DISPLAY }, k, t.accent_ink, "雑記");
        self.cv.text(CAPTION, top, t.ink_muted, if self.list.len() == 1 { tr("Reminder") } else { tr("Reminders") });
        for (i, (text, at, high)) in v.into_iter().enumerate() {
            if i > 0 { self.cv.fill(R::new(q.x, q.y, q.w, 1), t.line); }
            q.top(self.cv.px(6.0));
            let r = q.top(high);
            let old = self.cv.clip(r);
            self.cv.words(BODY, r, t.ink, 19.0, &text);
            self.cv.unclip(old);
            let r = q.top(self.cv.px(20.0));
            self.cv.text(CAPTION, r, t.ink_muted, &at);
            self.told.push(fill!("Reminder: {text}. {at}", text = text, at = at));
            let mut r = q.top(self.cv.px(30.0));
            for (a, name, main) in [(A::Fine(i), tr("Got it"), true), (A::Later(i, Again::Soon), tr("10 min"), false), (A::Later(i, Again::Hour), tr("1 hour"), false), (A::Later(i, Again::Morning), tr("Tomorrow"), false), (A::Open(i), tr("Open"), false)] {
                let n = self.cv.width(STRONG, name) + self.cv.px(20.0);
                let b = r.lead(n);
                r.lead(self.cv.px(6.0));
                let hot = b.has(self.mouse.0, self.mouse.1);
                let (rad, e) = (self.cv.ch().r, self.cv.ch().edge);
                let (fill, edge, ink) = if main { (t.accent, t.accent, t.on_accent) } else { (t.page, t.line_strong, t.ink) };
                self.cv.boxed(b, rad, if hot { blend(t.ink, fill, 28) } else { fill }, edge, e);
                self.cv.text_c(STRONG, b, ink, name);
                if self.keys && self.at == self.hits.len() { self.cv.ring(b.inset(-2), rad + 2.0, t.focus, 2.0); }
                let long = match a { A::Later(_, Again::Soon) => tr("Again in 10 minutes"), A::Later(_, Again::Hour) => tr("Again in an hour"), A::Later(_, Again::Morning) => tr("Again tomorrow at 9:00"), A::Open(_) => tr("Open the note"), _ => name };
                self.hits.push((b, a, format!("{long}: {text}")));
            }
            q.top(self.cv.px(16.0));
        }
        let hot = shut.has(self.mouse.0, self.mouse.1);
        let (rad, z) = (self.cv.ch().r, self.cv.px(12.0));
        if hot { self.cv.round(shut, rad, t.surface_raised); }
        let m = shut.mid(z, z);
        self.cv.icon(path::CLOSE, m.x, m.y, z, if hot { t.ink } else { t.ink_muted });
        if self.keys && self.at == self.hits.len() { self.cv.ring(shut, rad, t.focus, 2.0); }
        self.hits.push((shut, A::Shut, tr("Close").into()));
        if more > 0 { let r = q.top(self.cv.px(20.0)); self.cv.text(CAPTION, r, t.ink_muted, &count!("and {n} more", more)); }
    }
    fn describe(&self) -> Tree {
        let mut t = Tree::new(tr("Zakki reminder"), self.cv.full());
        for s in &self.told { t.text(0, Role::Text, s.clone(), R::default()); }
        for (i, (r, _, name)) in self.hits.iter().enumerate() { let n = t.add(0, Node { press: true, ..Node::new(access::id(("ring", i)), Role::Button, name.clone(), *r) }); if self.keys && self.at == i { t.focus = n; } }
        t.news = self.told.join(". ");
        t
    }
}

thread_local! { static CARD: RefCell<Option<Card>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Card) -> T) -> Option<T> { CARD.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f))) }
fn at(l: LPARAM) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }
/// In the lower right corner, as high as it has become.
unsafe fn put(h: HWND) {
    let Some((w, t, gap)) = with(|s| { s.render(); (s.cv.w, s.cv.h, s.cv.px(12.0)) }) else { return };
    let mut r: RECT = std::mem::zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as *mut _, 0);
    SetWindowPos(h, null_mut(), r.right - w - gap, r.bottom - t - gap, w, t, SWP_NOZORDER | SWP_NOACTIVATE);
    InvalidateRect(h, null(), 0);
}
unsafe fn act(h: HWND, a: A) {
    let Some(v) = with(|s| match a { A::Shut => s.list.drain(..s.list.len().min(MOST)).collect::<Vec<_>>(), A::Open(i) | A::Fine(i) | A::Later(i, _) => if i < s.list.len() { vec![s.list.remove(i)] } else { vec![] } }).filter(|v| !v.is_empty()) else { return };
    // Away first: the files may take a moment, when an antivirus looks at them.
    if with(|s| s.list.is_empty()) == Some(true) { ShowWindow(h, SW_HIDE); }
    if let (A::Later(_, how), Some(d)) = (a, v.first()) { day::later(Due { at: when(how, day::now()), ..d.clone() }); }
    // Others may have come in since.
    let mut l = day::list(&file());
    l.retain(|o| !v.iter().any(|d| o.path == d.path && o.line == d.line));
    day::put_list(&file(), &l);
    if let (A::Open(_), Some(d)) = (a, v.first()) { if let Some(p) = std::env::current_exe().ok().and_then(|x| os::start(&x, &day::place(d))) { AllowSetForegroundWindow(p); } }
    let left = l.len();
    with(|s| { s.list = l; s.press = None; s.keys = false; });
    quick::poke();
    stick::tell(WM_DUE, 0);
    if left == 0 { DestroyWindow(h); } else { put(h); ShowWindow(h, SW_SHOWNOACTIVATE); }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE => { with(|s| s.mouse = at(lp)); let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); }
        WM_MOUSELEAVE => { with(|s| s.mouse = (-1, -1)); }
        WM_LBUTTONDOWN => { SetCapture(h); let p = at(lp); with(|s| { s.keys = false; s.press = s.hits.iter().find(|b| b.0.has(p.0, p.1)).map(|b| b.1); }); }
        WM_LBUTTONUP => { ReleaseCapture(); let p = at(lp); if let Some(Some(a)) = with(|s| s.press.take().filter(|a| s.hits.iter().any(|b| b.1 == *a && b.0.has(p.0, p.1)))) { act(h, a); } }
        WM_KEYDOWN => {
            let a = with(|s| {
                let n = s.hits.len();
                match wp as u16 {
                    VK_TAB | VK_DOWN | VK_RIGHT | VK_UP | VK_LEFT if n > 0 => { let back = matches!(wp as u16, VK_UP | VK_LEFT) || wp as u16 == VK_TAB && GetKeyState(VK_SHIFT as i32) < 0; s.at = if !s.keys { 0 } else { (s.at + if back { n - 1 } else { 1 }) % n }; s.keys = true; None }
                    VK_RETURN | VK_SPACE if s.keys => s.hits.get(s.at).map(|b| b.1),
                    _ => None,
                }
            });
            if let Some(Some(a)) = a { act(h, a); }
        }
        WM_MORE => { with(|s| s.list = day::list(&file())); put(h); }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => put(h),
        WM_DPICHANGED => { with(|s| s.cv.set_scale((wp & 0xffff) as f32 / 96.0)); put(h); }
        WM_GETOBJECT => return access::ask(h, wp, lp).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
        access::WM_ACCESS => {
            match (wp, with(|s| (0..s.hits.len()).find(|i| access::id(("ring", *i)) == lp as u64).map(|i| (i, s.hits[i].1))).flatten()) { (access::PRESS | access::MORE, Some((_, a))) => act(h, a), (access::FOCUS, Some((i, _))) => { with(|s| (s.at, s.keys) = (i, true)); } _ => {} }
            access::looked(with(|s| { s.render(); s.describe() }));
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => { let mut ps: PAINTSTRUCT = std::mem::zeroed(); let dc = BeginPaint(h, &mut ps); with(|s| { s.render(); BitBlt(dc, 0, 0, s.cv.w, s.cv.h, s.cv.dc, 0, 0, SRCCOPY); }); EndPaint(h, &ps); access::drawn(|| with(|s| s.describe())); return 0; }
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    InvalidateRect(h, null(), 0);
    0
}
pub fn run() {
    let list = day::list(&file());
    if list.is_empty() || open() { return; }
    unsafe {
        let quiet = std::env::var_os("ZAKKI_QUIET").is_some();
        let me = GetModuleHandleW(null());
        let icon = |w, h| LoadImageW(me, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_SHARED);
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: me, hIcon: icon(SM_CXICON, SM_CYICON), hIconSm: icon(SM_CXSMICON, SM_CYSMICON), hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: CLASS, ..std::mem::zeroed() };
        RegisterClassExW(&wc);
        let h = CreateWindowExW(WS_EX_APPWINDOW | if quiet { 0 } else { WS_EX_TOPMOST }, CLASS, os::wide(tr("Zakki reminder")).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), me, null());
        if h.is_null() { return; }
        CARD.with(|c| *c.borrow_mut() = Some(Card::new(GetDpiForSystem() as f32 / 96.0, Set::load().theme, list)));
        put(h);
        // Small round corners, where Windows has them.
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &DWMWCP_ROUNDSMALL as *const _ as *const _, 4);
        // It never takes the keyboard away from what is being written.
        ShowWindow(h, SW_SHOWNOACTIVATE);
        if !quiet { MessageBeep(MB_ICONASTERISK); }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
