//! The setup window. A two-ended pencil writes 雑記 on manuscript paper while Zakki goes in, and a seal lands at the end.
//! Removing writes it backwards, until the paper is blank.
use crate::words::{key, tr};
use crate::{access::{self, Node, Role, Tree}, gfx::*, glyphs, os, path::{self, Line}, setup::{self, Mode, Place}, store::Set, update::VERSION, Theme};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::Mutex, time::Instant};
use windows_sys::{w, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

const W: f32 = 700.0;
const H: f32 = 400.0;
const SIDE: f32 = 324.0;
const WM_STEP: u32 = WM_APP + 1;
const WM_END: u32 = WM_APP + 2;
static END: Mutex<Option<Result<&'static str, &'static str>>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen { Hello, Work, Done, Failed }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Min, Close, Go, Open, Desk, Types }

struct Setup {
    cv: Canvas, mode: Mode, screen: Screen, had: bool, desk: bool, /** Shows where Windows lets the person choose what opens text files. */ types: bool,
    /** Seconds since the window opened, and when this screen began. */ now: f32, from: f32,
    step: usize, shown: f32, end: Option<Result<&'static str, &'static str>>, said: &'static str, opened: bool,
    hits: Vec<(R, A)>, told: Vec<String>, names: Vec<(A, String, Option<bool>)>, mouse: (i32, i32), press: Option<A>, at: usize, keys: bool, motion: bool, focused: bool, glyphs: [Vec<Line>; 3],
}
fn clamp(v: f32) -> f32 { v.clamp(0.0, 1.0) }
/// Fast at first, then settling.
fn ease(v: f32) -> f32 { 1.0 - (1.0 - clamp(v)).powi(3) }
fn turn((x, y): (f32, f32), deg: f32) -> (f32, f32) { let (s, c) = deg.to_radians().sin_cos(); (x * c - y * s, x * s + y * c) }
fn rect(x: f32, y: f32, w: f32, h: f32) -> Line { vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)] }
/// A shape with smooth edges, filled or as a line, at some strength.
fn shape(cv: &mut Canvas, v: &[Line], line: Option<f32>, c: u32, a: f32) {
    let pad = line.unwrap_or(0.0) + 2.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in v.iter().flatten() { (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)); }
    if a <= 0.0 || x0 > x1 { return; }
    let (l, t) = ((x0 - pad).floor().max(0.0), (y0 - pad).floor().max(0.0));
    let r = R::new(l as i32, t as i32, ((x1 + pad).min(cv.w as f32) - l) as i32, ((y1 + pad).min(cv.h as f32) - t) as i32);
    if r.w <= 0 || r.h <= 0 { return; }
    let v = path::map(v, |x, y| (x - l, y - t));
    let m = match line { Some(w) => path::stroke(&v, w, r.w as usize, r.h as usize), None => path::fill(&v, r.w as usize, r.h as usize) };
    cv.mask(&m, r, c, (clamp(a) * 255.0) as u32);
}

impl Setup {
    fn new(mode: Mode, scale: f32, theme: usize) -> Setup {
        let mut s = Setup { cv: Canvas::new(scale, theme), mode, screen: Screen::Hello, had: false, desk: true, types: false, now: 0.0, from: 0.0, step: 0, shown: 0.0, end: None, said: "", opened: false, hits: vec![], told: vec![], names: vec![], mouse: (-1, -1), press: None, at: usize::MAX, keys: false, motion: true, focused: true, glyphs: [glyphs::ZATSU, glyphs::KI, glyphs::TILE].map(path::parse) };
        s.sized(scale);
        s
    }
    fn sized(&mut self, scale: f32) { self.cv.set_scale(scale); self.cv.resize((W * scale).round() as i32, (H * scale).round() as i32); }
    fn th(&self) -> &'static Theme { self.cv.th() }
    fn go(&mut self, s: Screen) { (self.screen, self.from, self.keys, self.at) = (s, self.now, false, usize::MAX); }
    fn steps(&self) -> &'static [&'static str] {
        const INSTALL: &[&str] = &[key("Copying Zakki"), key("Adding it to the Start menu"), key("Setting up file types"), key("Putting the seal on it")];
        const UPDATE: &[&str] = &[key("Keeping every tab"), key("Copying the new version"), key("Opening it again")];
        const REMOVE: &[&str] = &[key("Giving back file types"), key("Removing shortcuts"), key("Removing Zakki")];
        match self.mode { Mode::Install => INSTALL, Mode::Update => UPDATE, Mode::Remove => REMOVE }
    }
    /// Moves time on. The pencil follows the real work, but never jumps.
    fn tick(&mut self, dt: f32) {
        self.now += dt;
        if self.screen != Screen::Work { return; }
        let fine = matches!(self.end, Some(Ok(_)));
        let aim = if fine { 1.0 } else { match self.mode { Mode::Install => (self.step as f32 + 0.8) / 4.8, Mode::Update => if self.step == 0 { 0.6 } else { 0.9 }, Mode::Remove => (self.step as f32 + 0.7) / 3.8 } };
        let speed = match self.mode { Mode::Install => 0.3, Mode::Update => 0.45, Mode::Remove => 0.42 };
        self.shown = if self.motion { (self.shown + dt * speed).min(aim).max(self.shown) } else { aim };
        match self.end { Some(Err(e)) => { self.said = e; self.go(Screen::Failed); } Some(Ok(s)) if self.shown >= 1.0 => { self.said = s; self.go(Screen::Done); } _ => {} }
    }

    // ---- the paper ----

    fn stage(&mut self) {
        let t = self.th();
        let gone = self.mode == Mode::Remove;
        let f = match self.screen { Screen::Hello => 0.0, Screen::Done => 1.0, _ => self.shown };
        let p = if gone { 1.0 - f } else { f };
        let (since, now) = if self.motion { (self.now - self.from, self.now) } else { (60.0, 60.0) };
        let (done, hello) = (self.screen == Screen::Done && !gone, self.screen == Screen::Hello);
        // The sheet gives a little when the seal lands.
        let thud = if done { let x = (since - 0.44) / 0.24; if (0.0..1.0).contains(&x) { 3.0 * if x < 0.4 { x / 0.4 } else { (1.0 - x) / 0.6 } } else { 0.0 } } else { 0.0 };
        let k = self.cv.scale * 290.0 / 264.0;
        let (ox, oy) = (5.0 * self.cv.scale, 24.0 * self.cv.scale + thud * k);
        let at = move |v: &[Line]| path::map(v, |x, y| (ox + x * k, oy + y * k));
        let cv = &mut self.cv;
        cv.fill(R::new(0, 0, cv.px(300.0), cv.h), t.surface_sunken);
        let paper = [rect(10.0, 20.0, 244.0, 280.0)];
        shape(cv, &at(&paper), None, t.page, 1.0);
        shape(cv, &at(&paper), Some(k), t.line, 1.0);
        let (full, mut at_step) = ((p * 44.0).round() as i32, p * 44.0);
        for (c, x) in [20.0f32, 46.0, 196.0, 222.0].into_iter().enumerate() { for r in 0..11 {
            let i = (3 - c as i32) * 11 + r;
            let pop = ease((now - (3 - c as i32) as f32 * 0.06 - r as f32 * 0.024) / 0.32);
            if pop <= 0.0 { continue; }
            let g = 10.0 * (1.0 - (0.3 + 0.7 * pop));
            let q = at(&[rect(x + g, 34.0 + r as f32 * 23.0 + g, 20.0 - 2.0 * g, 20.0 - 2.0 * g)]);
            if i < full {
                let blue = (c as i32 * 7 + r * 5) % 9 == 0;
                let ink = if blue { t.second } else { t.accent };
                shape(cv, &q, None, if done { blend(t.accent_soft, ink, (clamp(since / 0.5) * 255.0) as u32) } else { ink }, clamp((at_step - i as f32) / 1.5 + 0.2));
            }
            shape(cv, &q, Some(0.7 * k), t.line_strong, pop);
        } }
        for y in [44.0, 164.0] {
            for l in [[(132.0, y), (132.0, y + 108.0)], [(78.0, y + 54.0), (186.0, y + 54.0)]] { let dots: Vec<Line> = (0..18).map(|i| { let f = |u: f32| (l[0].0 + (l[1].0 - l[0].0) * u, l[0].1 + (l[1].1 - l[0].1) * u); vec![f(i as f32 / 18.0), f((i as f32 + 0.5) / 18.0)] }).collect(); shape(cv, &at(&dots), Some(k), t.rule, 1.0); }
            shape(cv, &at(&[rect(78.0, y, 108.0, 108.0)]), Some(k), t.line_strong, 1.0);
        }
        // The two letters, one after the other: first their outlines, then the ink runs in.
        let mut tip = (200.0, 150.0);
        for (i, y) in [48.0, 168.0].into_iter().enumerate() {
            let v = clamp(p * 2.0 - i as f32);
            if v <= 0.0 { continue; }
            let g = path::map(&self.glyphs[i], |x, q| (x + 82.0, q + y));
            shape(cv, &at(&g), None, t.ink, if v >= 1.0 { clamp((p * 2.0 - i as f32 - 1.0) * 6.0 + if p >= 1.0 { 1.0 } else { 0.0 }) } else { 0.0 });
            let (l, e) = path::part(&g, v);
            shape(cv, &at(&l), Some(1.6 * k), t.ink, 1.0);
            if v < 1.0 || i == 1 { tip = e; }
        }
        at_step = since;
        if done {
            let r = [188.0f32, 246.0, 46.0];
            let mid = (r[0] + 23.0, r[1] + 23.0);
            let round = |grow: f32, deg: f32| -> Vec<Line> { let q = 23.0; let c = 5.0; let mut l = vec![]; for (sx, sy, a) in [(1.0, -1.0, -90.0f32), (1.0, 1.0, 0.0), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0)] { for s in 0..=6 { let z = (a + s as f32 * 15.0).to_radians(); l.push(((q - c) * sx + c * z.cos(), (q - c) * sy + c * z.sin())); } } l.push(l[0]); vec![l.into_iter().map(|p| { let p = turn(p, deg); (mid.0 + p.0 * grow, mid.1 + p.1 * grow) }).collect()] };
            let e = { let x = clamp((at_step - 0.2) / 0.3); x * x * (3.0 - 2.0 * x) };
            if at_step > 0.2 {
                let (deg, grow) = (10.0 - 14.0 * e, 2.4 - 1.4 * e);
                // The seal is Zakki's icon, the pocket notebook, 46 wide.
                let u = 46.0 / 64.0 * grow;
                let place = |v: &[Line]| at(&path::map(v, |x, y| { let p = turn(((x - 32.0) * u, (y - 32.0) * u), deg); (mid.0 + p.0, mid.1 + p.1) }));
                let shapes = crate::mark::shapes();
                shape(cv, &place(&shapes[0].0), Some(3.0 * k), t.page, e);
                for (v, p) in &shapes { crate::mark::paint(cv, &place(v), p, u * k, e); }
            }
            let x = (at_step - 0.48) / 0.8;
            if (0.0..1.0).contains(&x) { let x2 = 1.0 - (1.0 - x).powi(2); shape(cv, &at(&round(1.0 + 1.3 * x2, 0.0)), Some(2.0 * k), t.accent, 0.9 * (1.0 - x2)); }
            let x = (at_step - 0.48) / 0.9;
            if (0.0..1.0).contains(&x) { for i in 0..12 { let (a, go) = (i as f32 * 0.52, ease(x)); let (cx, cy, r) = (mid.0 + a.cos() * (36.0 + (i % 4) as f32 * 11.0) * go, mid.1 + a.sin() * (32.0 + (i % 3) as f32 * 13.0) * go, 1.2 + (i % 3) as f32 * 0.8); shape(cv, &at(&[vec![(cx, cy), (cx + 0.01, cy)]]), Some(r * 2.0 * k), t.accent, 1.0 - go); } }
        }
        // The pencil.
        let a = if gone && !matches!(self.screen, Screen::Work | Screen::Failed) { 0.0 } else if self.screen == Screen::Done { 1.0 - clamp(since / 0.24) } else if hello || since > 0.3 { 1.0 } else { 1.0 };
        if a > 0.0 && self.motion || hello && !gone {
            let sway = if hello { (now * std::f32::consts::PI / 2.4).sin() } else { 0.0 };
            // At the start it flies over to the first stroke.
            let go = if self.screen == Screen::Work && !gone { ease(since / 0.35) } else { 1.0 };
            let tip = if hello { (200.0, 150.0 + sway * 5.5) } else { (200.0 + (tip.0 - 200.0) * go, 150.0 + (tip.1 - 150.0) * go) };
            let deg = 38.0 + sway * 3.0;
            let put = |cv: &mut Canvas, v: &[(f32, f32)], c: u32| { let mut l: Line = v.iter().map(|p| { let p = turn(*p, deg); (tip.0 + p.0, tip.1 + p.1) }).collect(); l.push(l[0]); shape(cv, &at(&[l]), None, c, a); };
            let wood = 0xe2bd8a;
            put(cv, &[(-2.0, -6.0), (-5.5, -17.0), (5.5, -17.0), (2.0, -6.0)], wood);
            put(cv, &[(0.0, 0.0), (-2.2, -6.5), (2.2, -6.5)], t.accent);
            put(cv, &[(-5.5, -17.0), (5.5, -17.0), (5.5, -66.0), (-5.5, -66.0)], t.accent);
            put(cv, &[(-5.5, -66.0), (5.5, -66.0), (5.5, -100.0), (-5.5, -100.0)], t.second);
            put(cv, &[(-5.5, -100.0), (5.5, -100.0), (2.0, -111.0), (-2.0, -111.0)], wood);
            put(cv, &[(-2.2, -110.5), (2.2, -110.5), (0.0, -117.0)], t.second);
        }
    }

    // ---- the words ----

    fn render(&mut self) {
        let t = self.th();
        let all = self.cv.full();
        self.cv.fill(all, t.bg);
        self.stage();
        self.hits.clear();
        self.told.clear();
        self.names.clear();
        let p = |cv: &Canvas, v: f32| cv.px(v);
        for (i, (a, icon, name)) in [(A::Close, path::CLOSE, tr("Close")), (A::Min, path::MIN, tr("Minimize"))].into_iter().enumerate() {
            if a == A::Close && self.screen == Screen::Work { continue; }
            let b = R::new(all.w - p(&self.cv, 42.0) * (i as i32 + 1), 0, p(&self.cv, 42.0), p(&self.cv, 34.0));
            let hot = self.hit(b, a, name, None);
            if hot { self.cv.fill(b, if i == 0 { t.danger_fill } else { t.surface_raised }); }
            let n = p(&self.cv, 14.0);
            let m = b.mid(n, n);
            self.cv.icon(icon, m.x, m.y, n, if hot && i == 0 { t.on_danger } else { t.ink_muted });
        }
        let gone = self.mode == Mode::Remove;
        let title = match (self.screen, self.mode) {
            (Screen::Hello, Mode::Remove) => tr("Remove Zakki?"), (Screen::Hello, _) => "雑記 Zakki",
            (Screen::Work, Mode::Install) => tr("Installing"), (Screen::Work, Mode::Update) => tr("Updating"), (Screen::Work, _) => tr("Removing"),
            (Screen::Done, Mode::Install) => tr("Ready to write"), (Screen::Done, Mode::Update) => tr("Zakki is up to date"), (Screen::Done, _) => tr("Zakki is removed"),
            (Screen::Failed, _) => if gone { tr("Not removed") } else { tr("Not finished") },
        };
        self.line(0, 40.0, 40.0, |s, r| { s.told.push(title.into());
            // One that is too long for the line gets smaller letters.
            let f = Font { fam: Fam::Display, px: 28.0, bold: true, italic: false };
            let w = s.cv.width(f, title);
            s.cv.text(if w > r.w { Font { px: (27.0 * r.w as f32 / w as f32).floor(), ..f } } else { f }, r, t.ink, title); });
        let say: String = match (self.screen, self.mode) {
            (Screen::Hello, Mode::Remove) => tr("Your notes in Documents\\Zakki stay where they are. So does text that was never saved.").into(),
            (Screen::Hello, _) => if self.had { fill!("Version {version}. Every open tab is kept.", version = VERSION) } else { tr("One light editor for notes, text and code.").into() },
            (Screen::Done, Mode::Install) => if self.said.is_empty() { fill!("Open it once. Then {keys} takes a note in any app.", keys = crate::words::keys(crate::quick::keys())) } else { tr(self.said).into() },
            (Screen::Done, Mode::Update) => tr("Every tab is back where it was.").into(),
            (Screen::Done, _) => crate::words::sentences(&[tr("Your notes are still in Documents\\Zakki."), self.said]),
            (Screen::Failed, _) => tr(self.said).into(),
            _ => String::new(),
        };
        if !say.is_empty() { self.line(1, 88.0, 66.0, |s, r| { s.told.push(say.clone()); s.cv.words(BODY, r, t.ink_muted, 19.0, &say); }); }
        match self.screen {
            Screen::Hello if !gone => {
                let (desk, types) = (self.desk, self.types);
                self.line(2, 146.0, 44.0, |s, r| s.choice(r, A::Desk, desk, tr("Desktop shortcut"), "", t));
                self.line(3, 190.0, 60.0, |s, r| s.choice(r, A::Types, types, tr("Open text files with Zakki"), tr("Windows lets only you choose that. Its page opens when you are done here."), t));
                self.buttons(&[(A::Go, if self.had { tr("Update") } else { tr("Install") }, 0), (A::Close, tr("Cancel"), 1)]);
            }
            Screen::Hello => self.buttons(&[(A::Go, tr("Remove"), 2), (A::Close, tr("Keep it"), 1)]),
            Screen::Work => {
                let (v, n) = (self.shown, self.steps().len());
                let now = ((v * n as f32) as usize).min(n - 1);
                for (i, s) in self.steps().iter().enumerate() {
                    self.line(1 + i, 100.0 + i as f32 * 30.0, 22.0, |me, r| {
                        let d = me.cv.px(18.0);
                        let b = R::new(r.x, r.y + (r.h - d) / 2, d, d);
                        me.cv.boxed(b, 2.0, if i < now { t.accent } else { t.bg }, if i <= now { t.accent } else { t.line_strong }, if i == now { 2.0 } else { 1.0 });
                        if i < now { let m = me.cv.px(12.0); let q = b.mid(m, m); me.cv.icon(path::CHECK, q.x, q.y, m, t.on_accent); }
                        if i == now { me.told.push(s.to_string()); }
                        me.cv.text(if i == now { STRONG } else { BODY }, R::new(r.x + me.cv.px(28.0), r.y, r.w, r.h), if i == now { t.ink } else if i < now { t.ink_muted } else { t.ink_faint }, tr(s));
                    });
                }
                // Progress as squares of manuscript paper.
                let (g, c) = (self.cv.px(3.0), self.cv.px(11.0));
                for i in 0..24 { let b = R::new(self.cv.px(SIDE) + i * (c + g), self.cv.px(H - 24.0) - c, c, c); let on = v * 24.0 > i as f32 + 0.001; let a = clamp(v * 24.0 - i as f32); self.cv.boxed(b, 1.0, if on { blend(t.accent, t.bg, (a * 255.0) as u32) } else { t.bg }, if on { t.accent } else { t.line_strong }, 1.0); }
            }
            Screen::Done => match self.mode { Mode::Install => self.buttons(&[(A::Open, tr("Open Zakki"), 0), (A::Close, tr("Close"), 1)]), Mode::Update => {} Mode::Remove => self.buttons(&[(A::Close, tr("Close"), 0)]) },
            Screen::Failed => self.buttons(&[(A::Go, tr("Try again"), 0), (A::Close, tr("Close"), 1)]),
        }
    }
    /// One line of a screen. Each slides in just after the one above.
    fn line(&mut self, i: usize, y: f32, h: f32, f: impl FnOnce(&mut Setup, R)) {
        let wait = if self.screen == Screen::Done && self.mode != Mode::Remove { 0.5 } else { 0.0 };
        let e = if self.motion { ease((self.now - self.from - wait - i as f32 * 0.05) / 0.28) } else { 1.0 };
        if e <= 0.0 { return; }
        let r = R::new(self.cv.px(SIDE + 14.0 * (1.0 - e)), self.cv.px(y), self.cv.px(W - SIDE - 24.0), self.cv.px(h));
        let under = (e < 1.0).then(|| self.cv.grab(r.inset(-self.cv.px(4.0))));
        f(self, r);
        if let Some(u) = under { self.cv.veil(&u, (e * 255.0) as u32); }
    }
    fn hit(&mut self, r: R, a: A, name: &str, on: Option<bool>) -> bool { if self.keys && self.at == self.hits.len() { let t = self.th(); let rad = self.cv.ch().r; let d = self.cv.px(3.0); self.cv.ring(r.inset(-d), rad + 3.0, t.focus, 2.0); } self.hits.push((r, a)); self.names.push((a, name.into(), on)); r.has(self.mouse.0, self.mouse.1) }
    fn choice(&mut self, r: R, a: A, on: bool, name: &str, about: &str, t: &Theme) {
        self.hit(r, a, name, Some(on));
        let sw = R::new(r.right() - self.cv.px(36.0), r.y + self.cv.px(4.0), self.cv.px(36.0), self.cv.px(20.0));
        let round = self.cv.ch().r > 0.0;
        let rad = if round { 10.0 } else { 0.0 };
        self.cv.boxed(sw, rad, if on { t.accent } else { t.surface_sunken }, if on { t.accent } else { t.line_strong }, 1.0);
        let d = self.cv.px(12.0);
        self.cv.round(R::new(if on { sw.right() - d - self.cv.px(4.0) } else { sw.x + self.cv.px(4.0) }, sw.y + (sw.h - d) / 2, d, d), rad, if on { t.on_accent } else { t.ink_muted });
        self.cv.text(STRONG, R::new(r.x, r.y, r.w - self.cv.px(46.0), self.cv.px(28.0)), t.ink, name);
        if !about.is_empty() { self.cv.words(CAPTION, R::new(r.x, r.y + self.cv.px(26.0), r.w - self.cv.px(46.0), self.cv.px(34.0)), t.ink_muted, 17.0, about); }
    }
    /// From the right, the main one first. How: 0 main, 1 plain, 2 takes something away.
    fn buttons(&mut self, v: &[(A, &str, u8)]) {
        let t = self.th();
        let mut right = W - 24.0;
        for (a, name, how) in v {
            let w = self.cv.width(STRONG, name) as f32 / self.cv.scale + 36.0;
            let x = right - w;
            right = x - 8.0;
            self.line(4, H - 24.0 - 34.0, 34.0, |s, r| {
                let b = R::new(s.cv.px(x) + r.x - s.cv.px(SIDE), r.y, s.cv.px(w), r.h);
                let hot = s.hit(b, *a, name, None);
                let (rad, e) = (s.cv.ch().r, s.cv.ch().edge);
                let down = hot && s.press == Some(*a);
                let (fill, edge, ink) = match how { 0 => (t.accent, t.accent, t.on_accent), 1 => (t.surface, t.line_strong, t.ink), _ => (t.danger_fill, t.danger_fill, t.on_danger) };
                s.cv.boxed(b, rad, if down { blend(t.bg, fill, 40) } else if hot { blend(t.ink, fill, 26) } else { fill }, edge, e);
                s.cv.text_c(STRONG, b, ink, name);
            });
        }
    }
    fn describe(&self) -> Tree {
        let mut t = Tree::new(tr("Zakki Setup"), self.cv.full());
        for s in &self.told { t.text(0, Role::Text, s.clone(), R::default()); }
        for (i, ((r, _), (_, name, on))) in self.hits.iter().zip(&self.names).enumerate() { let n = t.add(0, Node { on: *on, press: true, ..Node::new(access::id(("setup", i)), if on.is_some() { Role::Switch } else { Role::Button }, name.clone(), *r) }); if self.keys && self.at == i { t.focus = n; } }
        t.news = self.told.join(". ");
        t
    }
}

// ---- the window ----

thread_local! { static SETUP: RefCell<Option<Setup>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Setup) -> T) -> Option<T> { SETUP.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f))) }
fn at(l: LPARAM) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }
/// Does the work on a thread of its own, so the pencil never stops.
fn begin(h: HWND, s: &mut Setup) {
    (s.step, s.shown, s.end, s.said) = (0, 0.0, None, "");
    s.go(Screen::Work);
    let (to, mode, desk) = (h as usize, s.mode, s.desk);
    std::thread::spawn(move || {
        let (h, p) = (to as HWND, Place::real());
        let step = |n: usize| unsafe { PostMessageW(to as HWND, WM_STEP, n, 0); };
        let me = std::env::current_exe().unwrap_or(PathBuf::new());
        let r = match mode {
            Mode::Remove => setup::remove(&p, h, step),
            _ => setup::install(&p, &me, (mode == Mode::Install).then_some(desk), setup::works, step).map(|_| ""),
        };
        *END.lock().unwrap() = Some(r);
        unsafe { PostMessageW(h, WM_END, 0, 0); }
    });
}
fn open() { if let Some(p) = os::start(&Place::real().exe(), "") { unsafe { AllowSetForegroundWindow(p); } } }
fn choose(h: HWND) { if with(|s| s.types && s.screen == Screen::Done && s.mode == Mode::Install) == Some(true) { setup::choose_types(h); } }
unsafe fn act(h: HWND, a: A) {
    match a {
        A::Min => { ShowWindow(h, SW_MINIMIZE); }
        A::Close => { choose(h); PostMessageW(h, WM_CLOSE, 0, 0); }
        A::Go => { with(|s| begin(h, s)); }
        A::Open => { open(); choose(h); PostMessageW(h, WM_CLOSE, 0, 0); }
        A::Types => { with(|s| s.types = !s.types); }
        A::Desk => { with(|s| s.desk = !s.desk); }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCCALCSIZE if wp != 0 => return 0, // no border of Windows' own, but its shadow and corners stay
        WM_NCHITTEST => { let mut p = POINT { x: at(lp).0, y: at(lp).1 }; ScreenToClient(h, &mut p); return if with(|s| s.hits.iter().any(|b| b.0.has(p.x, p.y))) == Some(false) { HTCAPTION } else { HTCLIENT } as isize; }
        WM_MOUSEMOVE => { with(|s| s.mouse = at(lp)); let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); }
        WM_MOUSELEAVE => { with(|s| s.mouse = (-1, -1)); }
        WM_LBUTTONDOWN => { SetCapture(h); let p = at(lp); with(|s| { s.keys = false; s.press = s.hits.iter().rev().find(|b| b.0.has(p.0, p.1)).map(|b| b.1); }); }
        WM_LBUTTONUP => { ReleaseCapture(); let p = at(lp); if let Some(Some(a)) = with(|s| s.press.take().filter(|a| s.hits.iter().any(|b| b.1 == *a && b.0.has(p.0, p.1)))) { act(h, a); } }
        WM_KEYDOWN => {
            let a = with(|s| {
                let n = s.hits.len();
                match wp as u16 {
                    VK_TAB | VK_DOWN | VK_RIGHT | VK_UP | VK_LEFT if n > 0 => { let back = matches!(wp as u16, VK_UP | VK_LEFT) || wp as u16 == VK_TAB && GetKeyState(VK_SHIFT as i32) < 0; s.at = if s.at >= n { if back { n - 1 } else { 2.min(n - 1) } } else { (s.at + if back { n - 1 } else { 1 }) % n }; s.keys = true; None }
                    VK_RETURN | VK_SPACE if s.keys => s.hits.get(s.at).map(|b| b.1),
                    // Enter takes the main button, except where that removes something.
                    VK_RETURN => match (s.screen, s.mode) { (Screen::Hello, Mode::Remove) | (Screen::Work, _) => None, (Screen::Hello | Screen::Failed, _) => Some(A::Go), (Screen::Done, Mode::Install) => Some(A::Open), _ => Some(A::Close) },
                    VK_ESCAPE => Some(A::Close),
                    _ => None,
                }
            });
            if let Some(Some(a)) = a { act(h, a); }
        }
        WM_STEP => { with(|s| s.step = wp); }
        WM_END => { let r = END.lock().unwrap().take(); with(|s| s.end = r); if with(|s| s.mode == Mode::Remove) == Some(true) { os::front(h, None); } }
        WM_GETOBJECT => return access::ask(h, wp, lp).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
        access::WM_ACCESS => {
            match (wp, with(|s| (0..s.hits.len()).find(|i| access::id(("setup", *i)) == lp as u64).map(|i| (i, s.hits[i].1))).flatten()) { (access::PRESS | access::MORE, Some((_, a))) => act(h, a), (access::FOCUS, Some((i, _))) => { with(|s| (s.at, s.keys) = (i, true)); } _ => {} }
            access::looked(with(|s| { s.render(); s.describe() }));
        }
        WM_ACTIVATE => { with(|s| s.focused = wp & 0xffff != 0); }
        WM_DPICHANGED => { let size = with(|s| { s.sized(fitting(h, (wp & 0xffff) as f32 / 96.0)); (s.cv.w, s.cv.h) }); let r = &*(lp as *const RECT); if let Some((w, t)) = size { SetWindowPos(h, null_mut(), r.left, r.top, w, t, SWP_NOZORDER | SWP_NOACTIVATE); } return 0; }
        WM_ERASEBKGND => return 1,
        WM_PAINT => { let mut ps: PAINTSTRUCT = std::mem::zeroed(); let dc = BeginPaint(h, &mut ps); with(|s| { s.render(); BitBlt(dc, 0, 0, s.cv.w, s.cv.h, s.cv.dc, 0, 0, SRCCOPY); }); EndPaint(h, &ps); access::drawn(|| with(|s| s.describe())); return 0; }
        // Not while files are being changed.
        WM_CLOSE if with(|s| s.screen == Screen::Work) == Some(true) => return 0,
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    InvalidateRect(h, null(), 0);
    if m == WM_ACTIVATE { DefWindowProcW(h, m, wp, lp) } else { 0 }
}
/// Windows' own scaling, unless the window would not fit the screen then.
unsafe fn fitting(h: HWND, scale: f32) -> f32 {
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m) == 0 { return scale; }
    scale.min((m.rcWork.right - m.rcWork.left) as f32 / W).min((m.rcWork.bottom - m.rcWork.top) as f32 / H).max(0.5)
}
pub fn run(mode: Mode) {
    unsafe {
        let mut s = Setup::new(mode, fitting(null_mut(), GetDpiForSystem() as f32 / 96.0), Set::load().theme);
        s.had = Place::real().exe().is_file();
        s.desk = !s.had || os::desktop().is_some_and(|d| d.join("Zakki.lnk").exists());
        let mut anim = 1;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut anim as *mut _ as *mut _, 0);
        s.motion = anim != 0;
        let (cw, ch) = (s.cv.w, s.cv.h);
        let me = GetModuleHandleW(null());
        let icon = |w, h| LoadImageW(me, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_SHARED);
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: me, hIcon: icon(SM_CXICON, SM_CYICON), hIconSm: icon(SM_CXSMICON, SM_CYSMICON), hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: w!("ZakkiSetup"), ..std::mem::zeroed() };
        RegisterClassExW(&wc);
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut _, 0);
        let (x, y) = ((work.left + work.right - cw) / 2, (work.top + work.bottom - ch) / 2);
        let h = CreateWindowExW(0, w!("ZakkiSetup"), crate::os::wide(tr("Zakki Setup")).as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, x, y, cw, ch, null_mut(), null_mut(), me, null());
        if h.is_null() { return; }
        if mode == Mode::Update { begin(h, &mut s); }
        SETUP.with(|c| *c.borrow_mut() = Some(s));
        SetWindowPos(h, null_mut(), x, y, cw, ch, SWP_NOZORDER | SWP_FRAMECHANGED);
        // Windows rounds the corners and draws the edge, in the theme's colour.
        let c = with(|s| s.th().line_strong).unwrap_or(0);
        let c = (c >> 16 & 255) | (c & 0xff00) | (c & 255) << 16;
        DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, &c as *const _ as *const _, 4);
        os::front(h, Some(SW_SHOWNORMAL));
        let (mut msg, mut last): (MSG, Instant) = (std::mem::zeroed(), Instant::now());
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 { if msg.message == WM_QUIT { return; } TranslateMessage(&msg); DispatchMessageW(&msg); }
            let dt = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            with(|s| s.tick(dt));
            // After an update Zakki opens by itself, and this goes away.
            let up = with(|s| (s.mode == Mode::Update && s.screen == Screen::Done).then_some((s.now - s.from, s.opened))).flatten();
            if let Some((t, opened)) = up { if t > 0.9 && !opened { with(|s| s.opened = true); open(); } if t > 1.9 { DestroyWindow(h); continue; } }
            // Out of sight, or asked not to move things: wait instead of drawing.
            let (still, work) = with(|s| (!s.motion, s.screen == Screen::Work || s.mode == Mode::Update)).unwrap_or((false, false));
            InvalidateRect(h, null(), 0);
            UpdateWindow(h);
            if work && still { MsgWaitForMultipleObjects(0, null(), 0, 100, QS_ALLINPUT); continue; }
            if IsIconic(h) != 0 && !work || still { WaitMessage(); last = Instant::now(); continue; }
            // Every refresh of the screen while something moves. The waiting pencil needs less, and less again behind other windows.
            let gap = with(|s| if s.screen == Screen::Work || s.now - s.from < 2.0 { 0.0 } else if s.focused && s.screen == Screen::Hello { 0.0155 } else { 0.1 }).unwrap_or(0.0);
            loop { DwmFlush(); if last.elapsed().as_secs_f32() >= gap || PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) != 0 { break; } }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::THEMES;
    #[test]
    fn the_pencil_follows_the_work() {
        let mut s = Setup::new(Mode::Install, 1.0, 0);
        s.go(Screen::Work);
        for _ in 0..200 { s.tick(0.05); }
        assert!(s.shown < 0.2 && s.screen == Screen::Work);
        s.end = Some(Ok(""));
        for _ in 0..100 { s.tick(0.05); }
        assert!(s.screen == Screen::Done);
        s.go(Screen::Work);
        s.end = Some(Err("no"));
        s.tick(0.01);
        assert!(s.screen == Screen::Failed && s.said == "no");
    }
    /// No language is cut in the setup window, runs into what is below, or needs more buttons' room than there is.
    #[test]
    fn every_language_has_room_in_the_setup() {
        use crate::words::{self, Lang};
        let mut wrong = vec![];
        for l in Lang::ALL.into_iter().chain([Lang::Long]) {
            words::set(l);
            for mode in [Mode::Install, Mode::Update, Mode::Remove] {
                for had in [false, true] {
                    let mut s = Setup::new(mode, 1.0, 1);
                    (s.had, s.now, s.motion) = (had, 9.0, false);
                    let failed = [tr("Zakki was copied, but Windows did not add it to Installed apps. Try again."), tr("Nothing changed: Windows did not get an administrator's OK to give Notepad its place back.")];
                    for (screen, said) in [(Screen::Hello, ""), (Screen::Work, ""), (Screen::Done, ""), (Screen::Failed, failed[0]), (Screen::Failed, failed[1])] {
                        s.go(screen);
                        (s.said, s.shown) = (said, 0.5);
                        s.cv.cut.clear();
                        s.render();
                        for c in std::mem::take(&mut s.cv.cut) { wrong.push(format!("{} {mode:?} {screen:?}: {c:?}", l.tag())); }
                        let w = (W - SIDE - 24.0) as i32;
                        // The sentence below the title ends above the first switch, or above the buttons.
                        if let Some(t) = s.told.get(1).filter(|_| screen != Screen::Work) { let (h, most) = (s.cv.words_h(BODY, w, 19.0, t), if screen == Screen::Hello && mode != Mode::Remove { 57 } else { 230 }); if h > most { wrong.push(format!("{} {mode:?} {screen:?}: {t:?} is {h} high", l.tag())); } }
                        if s.hits.iter().any(|h| h.1 != A::Min && h.1 != A::Close && h.0.x < SIDE as i32 - 1) || s.hits.iter().any(|h| h.0.y > 300 && h.0.x < SIDE as i32 - 1) { wrong.push(format!("{} {mode:?} {screen:?}: the buttons", l.tag())); }
                    }
                    if s.cv.words_h(CAPTION, w_of(), 17.0, tr("Windows lets only you choose that. Its page opens when you are done here.")) > 51 { wrong.push(format!("{}: the second switch", l.tag())); }
                }
            }
        }
        words::set(Lang::En);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    pub fn speaking(dir: &std::path::Path, l: &str) {
        let mut s = Setup::new(Mode::Install, 1.0, 1);
        (s.now, s.motion) = (9.0, false);
        s.render();
        s.cv.png(&dir.join(format!("zakki {l} setup.png")));
    }
    fn w_of() -> i32 { (W - SIDE - 24.0 - 46.0) as i32 }
    pub fn shots(dir: &std::path::Path) {
        let t0 = Instant::now();
        let mut n = 0;
        let mut snap = |s: &mut Setup, name: &str| { s.render(); n += 1; s.cv.png(&dir.join(format!("setup-{name}.png"))); };
        for i in 0..THEMES.len() {
            let mut s = Setup::new(Mode::Install, 1.5, i);
            let id = THEMES[i].id;
            s.now = 3.0;
            snap(&mut s, &format!("hello-{id}"));
            s.shown = 0.72;
            s.go(Screen::Work);
            s.now += 1.0;
            if i < 2 { snap(&mut s, &format!("work-{id}")); }
            s.go(Screen::Done);
            for (t, part) in if i == 0 { vec![(0.35, "fall"), (0.6, "land"), (3.0, "done")] } else { vec![(3.0, "done")] } { s.now = s.from + t; snap(&mut s, &format!("{part}-{id}")); }
        }
        let mut s = Setup::new(Mode::Remove, 1.5, 1);
        s.now = 3.0;
        snap(&mut s, "remove");
        s.shown = 0.6;
        s.go(Screen::Work);
        s.now += 1.0;
        snap(&mut s, "removing");
        s.go(Screen::Done);
        s.now += 2.0;
        snap(&mut s, "removed");
        println!("setup: {:.1} ms a picture, with its file", t0.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }
}
