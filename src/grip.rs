//! Beside the lines of a note: a handle to move a line with the mouse, and an arrow that folds what is under a heading.
use crate::words::tr;
use crate::{access::Role, app::*, doc::{Doc, Sel, Then, Why}, gfx::*, md, path};

/// Numbers of one list count up again after its lines changed places.
fn renumber(v: &mut [String]) {
    let pad = |s: &str| s.len() - s.trim_start().len();
    let Some(deep) = v.iter().map(|s| pad(s)).min() else { return };
    let own = |s: &str| pad(s) == deep && md::kind(s, 0).0 == md::Line::Number;
    if !v.iter().all(|s| own(s) || pad(s) > deep && !s.trim().is_empty()) { return; }
    let num = |s: &str| s[deep..].split('.').next().and_then(|n| n.parse::<u64>().ok());
    let Some(mut n) = v.iter().filter(|s| own(s)).filter_map(|s| num(s)).min() else { return };
    for s in v.iter_mut() { if own(s) { let dot = s.find('.').unwrap_or(deep); s.replace_range(deep..dot, &n.to_string()); n += 1; } }
}

impl Doc {
    /// The first and last line of what moves together: a list item with all under it, a folded part, a block of code, a table.
    pub fn chunk(&mut self, l: usize) -> (usize, usize) {
        if let Some(f) = self.fold_at(l) { return f; }
        let (s, st, n) = (self.buf.line(l), self.state(l), self.buf.lines());
        match md::kind(&s, st).0 {
            md::Line::Code | md::Line::Fence(_) => { let (mut a, mut b) = (l, l); while a > 0 && self.state(a) != 0 { a -= 1; } while b + 1 < n && self.state(b + 1) != 0 { b += 1; } (a, b) }
            md::Line::Table => match self.table(l) { Some(t) if l < t.start + 2 => (t.start, t.end - 1), _ => (l, l) },
            md::Line::Task(_) | md::Line::Item | md::Line::Number => { let deep = self.depth(l); let mut b = l; while b + 1 < n && self.depth(b + 1) > deep { b += 1; } (l, b) }
            _ => (l, l),
        }
    }
    /// The first line is the title, and gives the note its name. It stays where it is.
    fn titled(&self) -> bool { matches!(md::kind(&self.buf.line(0), 0).0, md::Line::Head(_)) }
    /// Where the lines from `a` to `b` may really go, if they are dropped before line `to`.
    pub fn landing(&mut self, (a, b): (usize, usize), mut to: usize) -> Option<usize> {
        let n = self.buf.lines();
        to = to.min(n);
        // An empty last line only ends the text.
        if to == n && n > 1 && b + 1 < n && self.buf.line(n - 1).is_empty() { to = n - 1; }
        if self.titled() { if a == 0 { return None; } to = to.max(1); }
        let row = self.table(a).filter(|t| a >= t.start + 2 && b < t.end);
        if let Some(t) = row { if to < t.start + 2 || to > t.end { return None; } }
        else if to < n {
            while to > 0 && self.state(to) != 0 { to -= 1; }
            if let Some(t) = self.table(to) { if to > t.start { to = t.start; } }
            if let Some(f) = self.hidden(to) { to = f.0; }
        }
        (to < a || to > b + 1).then_some(to)
    }
    pub fn move_chunk(&mut self, (a, b): (usize, usize), to: usize) {
        let n = b - a + 1;
        let (lo, hi) = if to < a { (to, b) } else { (a, to - 1) };
        let mut v: Vec<String> = (lo..=hi).map(|l| self.buf.line(l).to_string()).collect();
        // Line endings stay in their places, so the last line of a text still has none.
        let ends: Vec<String> = (lo..=hi).map(|l| if l + 1 < self.buf.lines() { self.buf.slice(self.buf.line_end(l)..self.buf.line_start(l + 1)) } else { String::new() }).collect();
        if to < a { v.rotate_right(n); } else { v.rotate_left(n); }
        renumber(&mut v);
        let first = if to < a { 0 } else { v.len() - n };
        let start = self.buf.line_start(lo);
        let at = start + v.iter().zip(&ends).take(first).map(|(s, e)| s.len() + e.len()).sum::<usize>() + v[first].len();
        let text: String = v.iter().zip(&ends).flat_map(|(s, e)| [s.as_str(), e.as_str()]).collect();
        let fold = self.fold_at(a).is_some();
        self.apply(vec![(start..self.buf.line_end(hi) + ends[ends.len() - 1].len(), text)], Then::At(vec![Sel::at(at)]), Why::Other);
        let l = self.buf.line_of(at);
        if fold && self.fold_at(l).is_none() { self.fold(l); }
    }
}

impl App {
    fn grips(&self) -> bool { let d = self.doc(); d.is_note() && !self.view.plain && !self.quick && !d.shut && self.compare.is_none() && matches!(self.over, Over::None) }
    /// The line that the mouse is beside or on, to show its handle.
    pub fn row_under(&self, x: i32, y: i32) -> Option<usize> { if self.grips() && matches!(self.at(x, y), Some(Act::Page | Act::Grip(_) | Act::Fold(_))) { self.view.row_at(y) } else { None } }
    pub fn draw_grips(&mut self, all: R) {
        if !self.grips() { return; }
        let t = self.cv.th();
        let (n, i) = (self.cv.px(18.0), self.cur);
        let room = self.view.area.x - all.x;
        let old = self.cv.clip(all);
        if let Drag::Line(c, to) = self.drag.clone() {
            for s in self.view.rows() { if s.0 >= c.0 && s.0 <= c.1 { self.cv.tint(R::new(self.view.area.x - self.cv.px(8.0), s.1.y, self.view.area.w + self.cv.px(16.0), s.1.h), t.accent, 34); } }
            if let Some(y) = to.and_then(|to| self.view.gap_y(to)) { let h = self.cv.px(3.0); self.cv.fill(R::new(self.view.area.x - self.cv.px(8.0), y - h / 2, self.view.area.w + self.cv.px(16.0), h), t.accent); }
        } else if self.drag == Drag::None && room >= self.cv.px(24.0) {
            let here = if all.has(self.hover.0, self.hover.1) { self.view.row_at(self.hover.1) } else { None };
            let can = { let d = self.doc(); !d.locked && !d.ro };
            for (l, r, kind) in self.view.rows() {
                let head = matches!(kind, md::Line::Head(_));
                let folded = self.tabs[i].d.fold_at(l).is_some();
                if here != Some(l) && !folded { continue; }
                let first = self.view.first_of(l).unwrap_or(r);
                let y = first.y + (first.h - n) / 2;
                let mut x = self.view.area.x - self.cv.px(22.0);
                if head && (folded || self.tabs[i].d.fold_end(l).is_some()) { self.icon_btn(R::new(x, y, n, n), if folded { path::RIGHT } else { path::DOWN }, 14.0, if folded { tr("Show what is under this heading") } else { tr("Fold what is under this heading") }, Act::Fold(l), folded, false); x -= n; }
                if here != Some(l) || !can || x < all.x || kind != md::Line::Picture && self.doc().buf.line(l).trim().is_empty() || l == 0 && head { continue; }
                let b = R::new(x, y, n, n);
                let hot = self.put(b, Act::Grip(l), Role::Text, "");
                if hot { self.tips.push((b, tr("Drag to move").into())); }
                let (d, g) = (self.cv.px(2.0).max(2), self.cv.px(5.0));
                for k in 0..6 { self.cv.fill(R::new(b.x + (n - g - d) / 2 + k % 2 * g, b.y + (n - 2 * g - d) / 2 + k / 2 * g, d, d), if hot { t.ink } else { t.ink_muted }); }
            }
        }
        self.cv.unclip(old);
    }
    /// The mouse pulls a line to here.
    pub fn drag_line(&mut self, c: (usize, usize), y: i32) {
        let (o, i, a) = (self.opts(), self.cur, self.view.area);
        if y < a.y || y > a.bottom() { let by = if y < a.y { y - a.y } else { y - a.bottom() }; self.view.scroll(&mut self.cv, &mut self.tabs[i].d, by as f32 * 0.6, &o); }
        let to = self.view.gap_at(&self.tabs[i].d, y.clamp(a.y, a.bottom()));
        let to = self.tabs[i].d.landing(c, to);
        self.drag = Drag::Line(c, to);
    }
    pub fn drop_line(&mut self, c: (usize, usize), to: Option<usize>) {
        let from = self.pulled;
        let Some(to) = to else { return };
        if c.1.max(to) - c.0.min(to) > 20_000 { return self.say(tr("That is too far for one move")); }
        let d = self.d();
        // Another note may have come to the front, or this one may have changed meanwhile.
        if (d.id, d.rev) != from || d.locked || d.ro || d.shut || c.1 >= d.buf.lines() || to > d.buf.lines() { return; }
        let (rev, id) = (d.rev, d.id);
        d.move_chunk(c, to);
        self.touched(rev, id);
        self.reveal(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_move() {
        let go = |t: &str, l: usize, to: usize| { let mut d = Doc::new(t); d.lang = crate::lang::NOTE; let c = d.chunk(l); if let Some(to) = d.landing(c, to) { d.move_chunk(c, to); let s = d.buf.all(); d.undo(true); assert_eq!(d.buf.all(), t); s } else { "no".into() } };
        assert_eq!(go("a\nb\nc", 0, 3), "b\nc\na");
        assert_eq!(go("a\r\nb\r\nc\r\n", 2, 0), "c\r\na\r\nb\r\n");
        assert_eq!(go("a\r\nb\r\n", 0, 3), "b\r\na\r\n");
        assert_eq!((go("a\nb", 0, 1).as_str(), go("a\nb", 0, 0).as_str(), go("a\nb", 1, 2).as_str()), ("no", "no", "no"));
        // What is under an item goes along, and numbers count up.
        assert_eq!(go("- a\n  - b\n- c", 0, 3), "- c\n- a\n  - b");
        assert_eq!(go("1. a\n2. b\n3. 日", 2, 0), "1. 日\n2. a\n3. b");
        assert_eq!(go("3. a\n   x\n4. b", 0, 3), "3. b\n4. a\n   x");
        // The title stays on top, and nothing lands inside code or a table.
        assert_eq!((go("# T\na\nb", 2, 0).as_str(), go("# T\na", 0, 2).as_str()), ("# T\nb\na", "no"));
        assert_eq!(go("x\n```\n# c\n```\ny", 4, 2), "x\ny\n```\n# c\n```");
        assert_eq!(go("x\n```\n# c\n```\ny", 2, 0), "```\n# c\n```\nx\ny");
        let t = "x\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |";
        assert_eq!((go(t, 0, 3).as_str(), go(t, 4, 3).as_str(), go(t, 4, 0).as_str()), ("no", "x\n| a | b |\n|---|---|\n| 3 | 4 |\n| 1 | 2 |", "no"));
        // A folded part moves whole and stays folded. What looks like a heading in code is none.
        let mut d = Doc::new("# T\n## a\n```\n# c\n```\n## b\nz");
        d.lang = crate::lang::NOTE;
        d.state(6);
        d.fold(1);
        assert_eq!((d.fold_at(1), d.fold_end(3)), (Some((1, 4)), None));
        let c = d.chunk(1);
        let to = d.landing(c, 7).unwrap();
        d.move_chunk(c, to);
        assert_eq!((d.buf.all().as_str(), d.fold_at(3)), ("# T\n## b\nz\n## a\n```\n# c\n```", Some((3, 6))));
        // Whatever moves, every line is still there.
        let mut n = 5u32;
        let mut rnd = |m: usize| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as usize % m };
        for _ in 0..5000 {
            let v: Vec<&str> = (0..1 + rnd(9)).map(|_| ["a", "", "- b", "  - c", "```", "# d", "| e | f |", "|---|---|", "> g", "* [ ] 語"][rnd(10)]).collect();
            let t = v.join(if rnd(2) == 0 { "\n" } else { "\r\n" });
            let r = go(&t, rnd(v.len()), rnd(v.len() + 2));
            if r == "no" { continue; }
            let sorted = |s: &str| { let mut v: Vec<String> = s.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(); v.sort(); v };
            assert_eq!((sorted(&r), r.len()), (sorted(&t), t.len()), "{t:?} {r:?}");
        }
    }
}
