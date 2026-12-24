//! The window in two halves, and what differs between them.
//! One half has the keyboard: `view` and `cur` are always its. The other half waits in `split` until it is its turn.
use crate::words::tr;
use crate::{app::*, buf::Buf, diff::{self, Hunk}, doc::{Doc, Sel, Then, Why}, enc, gfx::R, store, view::{Opts, Side, View}};
use std::{ops::Range, path::PathBuf, rc::Rc};

/// Where a half was in a text that both halves show.
#[derive(Clone, Default)]
pub struct Place { sels: Vec<Sel>, top: usize, part: usize, off: f32, left: f32, len: usize, lines: usize }
impl Place {
    pub fn of(d: &Doc) -> Place { Place { sels: d.sels.clone(), top: d.top, part: d.top_part, off: d.off, left: d.left, len: d.buf.len(), lines: d.buf.lines() } }
    /// The other half wrote something: what this one looks at moves along with the text.
    fn settle(&mut self, d: &Doc) {
        let (n, lines, p) = (d.buf.len(), d.buf.lines(), d.main().h);
        let (grow, more) = (n as isize - self.len as isize, lines as isize - self.lines as isize);
        if grow != 0 || more != 0 {
            if (d.buf.line_of(p) as isize - more.max(0)) < self.top as isize { self.top = (self.top as isize + more).max(0) as usize; }
            let by = grow.unsigned_abs();
            let go = |x: usize| if grow >= 0 { if x + by >= p { x + by } else { x } } else if x >= p + by { x - by } else { x.min(p) };
            for s in &mut self.sels { *s = Sel::new(go(s.a), go(s.h)); }
            (self.len, self.lines) = (n, lines);
        }
        for s in &mut self.sels { *s = Sel { a: d.buf.floor(s.a.min(n)), h: d.buf.floor(s.h.min(n)), x: s.x }; }
        self.top = self.top.min(lines - 1);
    }
    fn swap(&mut self, d: &mut Doc) {
        self.settle(d);
        let old = Place::of(d);
        let new = std::mem::replace(self, old);
        if !new.sels.is_empty() { d.sels = new.sels; }
        (d.top, d.top_part, d.off, d.left) = (new.top, new.part, new.off, new.left);
    }
}
pub struct Split {
    /// The other half, and the tab in it.
    pub view: View, pub id: u64,
    /// If both halves show the same tab.
    pub place: Place,
    /// The other half is the left or upper one.
    pub first: bool, pub down: bool,
    /// How much of the room the left or upper one has.
    pub share: f32,
    /// They scroll together.
    pub both: bool, at: (usize, f32, f32),
    /// Both halves with what is between them, as last drawn.
    pub all: R,
}
pub struct Compare { pub a: u64, pub b: u64, revs: (u64, u64), pub hunks: Rc<Vec<Hunk>>, pub spaces: bool, /** The halves were made for it. */ made: bool, now: Option<usize>, pub due: bool }

impl Compare { /** Makes it look at both texts again. */ pub fn again(&mut self) { self.revs = (0, 0); } }

impl App {
    pub fn forget(&mut self) { self.view.forget(); if let Some(s) = &mut self.split { s.view.forget(); } }
    fn pos(d: &Doc) -> (usize, f32, f32) { (d.top, d.off, d.left) }

    // ---- two halves ----

    /// The halves change roles. Nothing on screen moves.
    pub fn flip(&mut self) {
        let Some(mut s) = self.split.take() else { return };
        let Some(o) = self.find(s.id) else { return };
        let id = self.doc().id;
        if s.id == id { s.place.swap(&mut self.tabs[o].d); }
        std::mem::swap(&mut s.view, &mut self.view);
        (s.id, s.first, self.cur) = (id, !s.first, o);
        s.at = App::pos(&self.tabs[o].d);
        self.split = Some(s);
    }
    /// The keyboard goes to the other half.
    pub fn other_half(&mut self) {
        if self.split.is_none() { return; }
        self.commit();
        self.flip();
        let (i, id) = (self.cur, self.doc().id);
        if self.walk.is_none() { self.used.retain(|u| *u != id); self.used.push(id); }
        (self.tab_show, self.focus, self.every.on) = (true, Focus::Page, false);
        self.check(i);
        self.after.push(After::Keep);
    }
    /// A tab leaves this half. If the other half shows it too, the tab is where that half has it from now on.
    pub fn hand_over(&mut self) { let i = self.cur; if let Some(s) = &mut self.split { if s.id == self.tabs[i].d.id { s.place.swap(&mut self.tabs[i].d); } } }
    /// Shows a tab in the other half, and makes the halves if there are none.
    pub fn beside(&mut self, i: usize, down: bool) {
        self.rouse(i);
        let (id, place, at) = (self.tabs[i].d.id, Place::of(&self.tabs[i].d), App::pos(self.doc()));
        match &mut self.split {
            Some(s) => { (s.id, s.place, s.at) = (id, place, at); s.view.forget(); }
            None => self.split = Some(Split { view: View::default(), id, place, first: true, down, share: 0.5, both: false, at, all: R::default() }),
        }
        self.every.on = false;
        self.after.push(After::Keep);
    }
    /// Splits the window. The same again makes it one.
    pub fn halve(&mut self, down: bool) {
        match &mut self.split {
            Some(s) if s.down != down => { s.down = down; self.after.push(After::Keep); }
            Some(_) => self.whole(),
            None => { let i = self.cur; self.beside(i, down); }
        }
    }
    /// One half stays: the one with the keyboard.
    pub fn whole(&mut self) { self.compare_off(); self.split = None; self.after.push(After::Keep); }
    /// This tab goes to the other half, and what was there or was used before it comes here.
    pub fn move_over(&mut self) {
        let (i, id, new) = (self.cur, self.doc().id, self.split.is_none());
        let there = self.split.as_ref().map(|s| s.id).filter(|o| *o != id).or_else(|| self.used.iter().rev().copied().find(|u| *u != id)).and_then(|o| self.find(o));
        self.beside(i, false);
        // The first time, it goes to the right.
        if let (Some(s), true) = (&mut self.split, new) { s.first = false; }
        if let Some(t) = there { self.show(t); }
        self.other_half();
    }
    /// Runs something on the other half, as if its place in the text were the only one.
    pub fn with_other(&mut self, f: impl FnOnce(&mut App, &mut Split, usize)) {
        let Some(mut s) = self.split.take() else { return };
        let Some(o) = self.find(s.id) else { return };
        let same = o == self.cur;
        if same { s.place.swap(&mut self.tabs[o].d); }
        f(self, &mut s, o);
        if same { s.place.swap(&mut self.tabs[o].d); }
        self.split = Some(s);
    }
    /// Where this half goes, then the other one and the bar between them if there is room for two.
    pub fn halves(&mut self, all: R) -> (R, Option<(R, R)>) {
        let n = self.cv.px(5.0);
        let small = (self.cv.px(170.0), self.cv.px(320.0));
        let Some(s) = &mut self.split else { return (all, None) };
        s.all = all;
        if if s.down { all.h < small.0 } else { all.w < small.1 } { return (all, None); }
        let a = ((if s.down { all.h } else { all.w } - n) as f32 * s.share) as i32;
        let mut two = all;
        let (one, bar) = if s.down { (two.top(a), two.top(n)) } else { (two.lead(a), two.lead(n)) };
        if s.first { (two, Some((one, bar))) } else { (one, Some((two, bar))) }
    }
    /// After the half with the keyboard moved, the other one follows.
    pub fn together(&mut self) {
        let now = App::pos(self.doc());
        let Some(s) = &mut self.split else { return };
        let old = std::mem::replace(&mut s.at, now);
        if old == now || !s.both && self.compare.is_none() { return; }
        let c = self.compare.as_ref().map(|c| (c.hunks.clone(), c.b == self.doc().id));
        let o = self.opts();
        self.with_other(|a, s, i| {
            let d = &mut a.tabs[i].d;
            match c {
                Some((v, back)) => {
                    // The same row of the two, counting the empty ones.
                    let h = s.view.line_h(&a.cv, false, &o);
                    let start = |l: usize, back: bool| if l == 0 { 0 } else { diff::row(&v, l - 1, back) + 1 };
                    let y = start(now.0, back) as f32 * h + now.1;
                    let r = (y / h) as usize;
                    let (mut lo, mut hi) = (0, d.buf.lines() - 1);
                    while lo < hi { let m = (lo + hi) / 2; if diff::row(&v, m, !back) >= r { hi = m; } else { lo = m + 1; } }
                    (d.top, d.off) = (lo, (y - start(lo, !back) as f32 * h).max(0.0));
                }
                None => { d.top = (d.top as isize + now.0 as isize - old.0 as isize).clamp(0, d.buf.lines() as isize - 1) as usize; d.off = now.1; }
            }
            (d.top_part, d.left) = (0, now.2);
            s.view.scroll(&mut a.cv, d, 0.0, &o);
        });
    }
    pub fn other_opts(&self) -> Opts { Opts { focus: false, ..self.opts() } }

    // ---- comparing ----

    /// Puts another tab beside this one and compares the two.
    pub fn compare_with(&mut self, i: usize) {
        if i == self.cur { return; }
        let (a, b) = (self.tabs[i].d.id, self.doc().id);
        self.compare_off();
        let Some(i) = self.find(a) else { return };
        self.rouse(i);
        if [&self.tabs[i].d, self.doc()].iter().any(|d| d.buf.len() > 32 << 20 || d.buf.is_paged()) { return self.say(tr("These files are too big to compare")); }
        let made = self.split.is_none();
        if self.split.as_ref().is_none_or(|s| s.id != a) { self.beside(i, false); }
        for id in [a, b] { if let Some(k) = self.find(id) { self.tabs[k].d.fold_all(false); } }
        // The left or upper text is always the first of the two.
        let (a, b) = if self.split.as_ref().is_some_and(|s| s.first) { (a, b) } else { (b, a) };
        self.compare = Some(Compare { a, b, revs: (0, 0), hunks: Rc::default(), spaces: true, made, now: None, due: true });
        self.tell("compare", 0, false, tr("Comparing"), &[]);
        self.forget();
        self.compared();
        if self.compare.as_ref().is_some_and(|c| !c.hunks.is_empty()) { self.difference(true); }
    }
    pub fn compare_file(&mut self, p: PathBuf) {
        let id = self.doc().id;
        if !self.open(&p) { return; }
        let other = self.doc().id;
        if let Some(i) = self.find(id).filter(|_| id != other) { self.show(i); if let Some(i) = self.find(other) { self.compare_with(i); } }
    }
    /// Compares with a text that has no tab of its own.
    pub fn compare_text(&mut self, mut d: Doc, name: String) {
        let (id, other, i) = (self.doc().id, d.id, self.cur);
        (d.name, d.path, d.lang, d.brief, d.auto, d.locked) = (name, None, self.doc().lang, true, false, true);
        d.set_saved();
        self.tabs.insert(i, Tab { d, asleep: None });
        self.cur = self.find(id).unwrap_or(0);
        if let Some(i) = self.find(other) { self.compare_with(i); }
        if self.compare.is_none() { if let Some(i) = self.find(other) { self.drop_tab(i); } }
    }
    pub fn compare_off(&mut self) {
        let Some(c) = self.compare.take() else { return };
        for v in [Some(&mut self.view), self.split.as_mut().map(|s| &mut s.view)].into_iter().flatten() { (v.side, v.plain) = (None, false); v.forget(); }
        self.hush("compare", 0);
        self.hush("past", 0);
        self.said = None;
        if c.made { self.split = None; }
        for id in [c.a, c.b] { if let Some(i) = self.find(id).filter(|i| self.tabs[*i].d.brief) { self.drop_tab(i); } }
    }
    /// Works out the differences again if either text is another now. Ends it when the halves show something else.
    pub fn compared(&mut self) {
        let Some(c) = &self.compare else { return };
        let (id, other) = (self.doc().id, self.split.as_ref().map(|s| s.id));
        let (Some(i), Some(j)) = (self.find(c.a), self.find(c.b)) else { return self.compare_off() };
        if !(id == c.a && other == Some(c.b) || id == c.b && other == Some(c.a)) || !self.told("compare", 0) { return self.compare_off(); }
        let (a, b) = (&self.tabs[i].d, &self.tabs[j].d);
        let revs = (a.rev, b.rev);
        // Big texts wait until the typing stops.
        if revs == c.revs || !c.due && a.buf.len() + b.buf.len() > 1 << 20 { return; }
        let v = Rc::new(diff::diff(&diff::lines(&a.buf.all(), c.spaces), &diff::lines(&b.buf.all(), c.spaces)));
        let (n, spaces) = (v.len(), c.spaces);
        let side = |back: bool| Side { hunks: v.clone(), back, other: if back { a.buf.clone() } else { b.buf.clone() } };
        let (x, y) = (side(id == c.b), side(id != c.b));
        (self.view.side, self.view.plain) = (Some(x), true);
        // Nowhere, so that the other half lines up again.
        if let Some(s) = &mut self.split { (s.view.side, s.view.plain, s.at.0) = (Some(y), true, usize::MAX); }
        if let Some(c) = &mut self.compare { (c.revs, c.hunks, c.due, c.now) = (revs, v, false, None); }
        if let Some(t) = self.notices.iter_mut().find(|t| t.key == "compare") {
            t.text = match (n, spaces) { (0, true) => tr("No differences").into(), (0, _) => tr("No differences but spaces").into(), _ => count!("{n} differences", n) };
            let go = [(tr("Next"), "diff-next"), (tr("Previous"), "diff-prev"), (tr("Copy to the other half"), "diff-take")];
            t.buttons = go.into_iter().filter(|_| n > 0).chain([(if spaces { tr("Ignore spaces") } else { tr("Count spaces") }, "diff-spaces"), (tr("Stop"), "compare-off")]).collect();
        }
    }
    /// Goes to the next difference after the caret, or the one before it.
    pub fn difference(&mut self, on: bool) {
        self.compared();
        let Some(c) = &self.compare else { return self.say(tr("Nothing is being compared")) };
        let (v, back, n) = (c.hunks.clone(), c.b == self.doc().id, c.hunks.len());
        if n == 0 { return self.say(tr("No differences")); }
        let d = self.doc();
        let first = |k: usize| if back { v[k].b.start } else { v[k].a.start }.min(d.buf.lines() - 1);
        let l = d.buf.line_of(d.main().h);
        let k = match c.now.filter(|k| first(*k) == l) {
            Some(k) => if on { (k + 1) % n } else { (k + n - 1) % n },
            None if on => (0..n).find(|k| first(*k) >= l).unwrap_or(0),
            None => (0..n).rev().find(|k| first(*k) < l).unwrap_or(n - 1),
        };
        let p = d.buf.line_start(first(k));
        self.d().sels = vec![Sel::at(p)];
        if let Some(c) = &mut self.compare { c.now = Some(k); }
        self.focus = Focus::Page;
        self.reveal(true);
        self.say(fill!("Difference {k} of {n}", k = k + 1, n = n));
    }
    /// The lines here take the place of those in the other half.
    pub fn take_over(&mut self) {
        self.compared();
        let Some(c) = &self.compare else { return self.say(tr("Nothing is being compared")) };
        let (back, i) = (c.b == self.doc().id, self.cur);
        let Some(o) = self.find(if back { c.a } else { c.b }) else { return };
        let d = self.doc();
        let (l, last) = (d.buf.line_of(d.main().h), d.buf.lines() - 1);
        let of = |h: &Hunk| if back { (h.b.clone(), h.a.clone()) } else { (h.a.clone(), h.b.clone()) };
        let here = |h: &&Hunk| of(h).0.contains(&l) || of(h).0.start.min(last) == l;
        let Some((x, y)) = c.now.and_then(|k| c.hunks.get(k)).filter(here).or_else(|| c.hunks.iter().find(here)).map(of) else { return self.say(tr("The caret is not at a difference")) };
        if self.tabs[o].d.locked { return self.say(tr("The other half cannot be changed here")); }
        let (from, to) = (&self.tabs[i].d.buf, &self.tabs[o].d.buf);
        // At the end of a text, the line before gets or loses its line ending too.
        let end = x.end >= from.lines() || y.end >= to.lines();
        let cut = |b: &Buf, r: &Range<usize>| if end { (if r.start > 0 { b.line_end(r.start - 1) } else { 0 })..b.len() } else { b.line_start(r.start)..b.line_start(r.end) };
        let mut s = from.slice(cut(from, &x)).replace("\r\n", "\n");
        if end && x.start == 0 && y.start > 0 && !x.is_empty() { s.insert(0, '\n'); }
        if end && x.start > 0 && y.start == 0 { s = s.strip_prefix('\n').unwrap_or(&s).into(); }
        let r = cut(to, &y);
        let d = &mut self.tabs[o].d;
        let s = enc::with_eol(&s, d.eol);
        d.apply(vec![(r, s)], Then::Stay, Why::Other);
        self.after.push(After::Keep);
        self.rename(o);
        self.say(tr("Copied to the other half. Undo there takes it back."));
    }
    pub fn compare_saved(&mut self) {
        let d = self.doc();
        let Some(p) = d.path.clone().filter(|_| !d.gone) else { return self.say(tr("This tab has no file yet")) };
        if d.buf.is_paged() { return self.say(tr("These files are too big to compare")); }
        match store::again(&p, Some(d.enc), d.hex) {
            Ok(o) => { let mut x = Doc::new(""); (x.buf, x.enc, x.eol) = (o.buf, o.enc, o.eol); let n = fill!("{name} (saved)", name = self.doc().name); self.compare_text(x, n); }
            Err(e) => self.say(fill!("The file could not be read: {why}", why = why(&e))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang;
    fn two(a: &str, b: &str) -> App {
        let mut x = crate::shots::app(0, 1.0);
        for t in [a, b] { let mut d = Doc::new(t); (d.lang, d.auto, d.eol) = (lang::TEXT, false, enc::Eol::Lf); d.set_saved(); x.add(d); }
        x
    }
    fn text(a: &App, id: u64) -> String { a.tabs[a.find(id).unwrap()].d.buf.all() }
    #[test]
    fn each_half_keeps_its_place() {
        let t = (0..200).map(|i| format!("line {i}\n")).collect::<String>();
        let mut a = two("other", &t);
        a.halve(false);
        a.render();
        // Both show the same text. What is written in one half is in both, and the other one stays where it was.
        a.d().sels = vec![Sel::at(0)];
        a.other_half();
        let p = a.doc().buf.line_start(150);
        a.d().sels = vec![Sel::at(p)];
        a.reveal(true);
        a.render();
        let top = a.doc().top;
        a.other_half();
        assert_eq!((a.doc().main().h, a.doc().top), (0, 0));
        a.write_in("new\nnew\n");
        a.render();
        a.other_half();
        let d = a.doc();
        assert_eq!((d.buf.line_of(d.main().h), d.top), (152, top + 2));
        assert_eq!(d.buf.line(152), "line 150");
        // Another tab in this half: the first one is still in the other, where that had it.
        let (i, id) = (a.tabs.iter().position(|t| t.d.buf.all() == "other").unwrap(), a.doc().id);
        a.show(i);
        assert_eq!(a.split.as_ref().unwrap().id, id);
        a.render();
        let k = a.find(id).unwrap();
        assert!(a.tabs[k].d.top < 10);
        // Going to a tab that is in the other half goes to that half.
        a.show(k);
        assert!(a.doc().id == id && a.split.as_ref().unwrap().id != id);
        a.close_now(id);
        a.render();
        assert!(a.tabs.iter().all(|t| t.d.id != id));
    }
    #[test]
    fn compares_and_copies_over() {
        let mut a = two("a\nb\nc\nd", "a\nx\nc\nd\ne");
        let (left, right) = (a.tabs[a.cur - 1].d.id, a.doc().id);
        let i = a.find(left).unwrap();
        a.compare_with(i);
        a.render();
        assert_eq!(a.compare.as_ref().unwrap().hunks.len(), 2);
        assert_eq!(a.doc().id, right);
        // One after the other, the left text becomes the right one.
        a.take_over();
        assert_eq!(text(&a, left), "a\nx\nc\nd");
        a.difference(true);
        a.take_over();
        assert_eq!(text(&a, left), "a\nx\nc\nd\ne");
        a.render();
        assert!(a.compare.as_ref().unwrap().hunks.is_empty() && a.doc().buf.all() == "a\nx\nc\nd\ne");
        a.run("compare-off");
        assert!(a.split.is_none() && a.compare.is_none());
        // Every way a last line can differ.
        for (x, y) in [("", "a"), ("a", ""), ("a\n", "a"), ("a", "a\n"), ("a\nb", "a"), ("a", "a\nb"), ("b", "a\nb\nc"), ("a\nb\nc", "b"), ("x\ny", "z"), ("\n", "a\n\n")] {
            let mut a = two(x, y);
            let l = a.tabs[a.cur - 1].d.id;
            let i = a.find(l).unwrap();
            a.compare_with(i);
            for _ in 0..5 { if a.compare.as_ref().unwrap().hunks.is_empty() { break; } a.difference(true); a.take_over(); a.compared(); }
            assert_eq!(text(&a, l), y, "from {x:?}");
        }
    }
    #[test]
    fn the_same_lines_stay_side_by_side() {
        let t = |skip: std::ops::Range<usize>| (0..300).filter(|i| !skip.contains(i)).map(|i| format!("line {i}\n")).collect::<String>();
        let mut a = two(&t(50..90), &t(120..125));
        let i = a.cur - 1;
        a.compare_with(i);
        for l in [0, 20, 60, 100, 119, 200] {
            let p = a.doc().buf.line_start(l);
            a.d().sels = vec![Sel::at(p)];
            a.reveal(true);
            a.render();
            let mut there = std::collections::HashMap::new();
            let j = a.find(a.split.as_ref().unwrap().id).unwrap();
            for s in &a.split.as_ref().unwrap().view.seen { there.insert(a.tabs[j].d.buf.line(s.at.0), s.y); }
            let same: Vec<(f32, f32)> = a.view.seen.iter().filter_map(|s| Some((s.y, *there.get(&a.doc().buf.line(s.at.0)).filter(|_| s.at.0 + 1 < a.doc().buf.lines())?))).collect();
            assert!(same.iter().all(|s| s.0 == s.1) && (l == 60 || !same.is_empty()), "at {l}: {same:?}");
        }
    }
}
