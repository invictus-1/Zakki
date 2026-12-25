//! Draws the whole window, and notes where everything is for the mouse, the Tab key and screen readers.
use crate::words::{self, tr, Lang};
use crate::{access::{self, Node, Role, Tree}, app::*, cmds, gfx::*, lang::{Kind, LANGS}, os, path, read::Page, store, trouble::{self, Keeper}, update, theme, view::Paper};
use std::path::{Path, PathBuf};

pub const TITLE_H: f32 = 40.0;
pub const DISPLAY: Font = Font { fam: Fam::Display, px: 17.0, bold: true, italic: false };
#[derive(Clone, Copy, PartialEq)]
pub enum Look2 { Main, Plain, Ghost }
use Look2::*;

fn hue(c: u8) -> u32 { crate::more::HUES[(c as usize).clamp(1, 5) - 1].1 }
use crate::bar::unsaved;
fn help(dirty: bool, color: u8) -> String { let c = if color > 0 { tr(crate::more::HUES[(color as usize).clamp(1, 5) - 1].0) } else { "" }; [c, if dirty { tr("Kept, not saved to its file") } else { "" }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ") }
fn size(n: u64) -> String { if n >= 1 << 20 { fill!("{n} MB", n = crate::words::tenth(n as f64 / 1048576.0)) } else { fill!("{n} KB", n = n.div_ceil(1024)) } }
fn counted(d: &crate::doc::Doc) -> String { let mut n = 0; let mut inside = false; d.buf.each(0..d.buf.len().min(4 << 20), |s| for c in s.chars() { if c.is_whitespace() { inside = false; } else if matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}') { n += 1; inside = false; } else if !inside { inside = c.is_alphanumeric(); n += inside as usize; } }); count!("{n} words", n) }

impl App {
    // ---- small parts ----

    /// Notes that something is here. True if the mouse is on it.
    pub fn put(&mut self, r: R, a: Act, role: Role, name: &str) -> bool {
        let hot = r.has(self.hover.0, self.hover.1) && matches!(self.drag, Drag::None);
        if role != Role::Text { let mut n = Node::new(access::id(&a), role, name, r); n.press = matches!(role, Role::Button | Role::Item | Role::Row | Role::Tab | Role::Choice); self.nodes.push(n); }
        self.hits.push((r, a));
        hot
    }
    fn last(&mut self) -> &mut Node { self.nodes.last_mut().unwrap() }
    /// Words that are drawn, for whoever has the window read out.
    fn spoken(&mut self, r: R, role: Role, s: &str) { if !s.is_empty() { self.nodes.push(Node::new(access::id((self.chapter, "words", s)), role, s, r)); } }
    /// The last thing noted is one that only looks unavailable: said as well, but there is nothing to press.
    fn told_dead(&mut self, r: R, a: &Act, role: Role, s: &str) { let mut n = Node::new(access::id(a), role, s, r); n.dead = true; self.nodes.push(n); }
    /// Everything noted from `at` on is a choice of this group.
    fn grouped(&mut self, at: usize, r: R, name: &str) {
        let g = Node::new(access::id(("group", name)), Role::Group, name, r);
        let n = (self.nodes.len() - at) as i32;
        for (i, k) in self.nodes[at..].iter_mut().enumerate() { (k.role, k.of, k.place) = (Role::Choice, Some(g.id), (i as i32 + 1, n, 0)); }
        self.nodes.insert(at, g);
    }
    fn ringed(&mut self, r: R, a: &Act) { if self.ring.as_ref() == Some(a) && self.active { let t = self.cv.th(); let rad = self.cv.ch().r; self.cv.ring(r.inset(-1), rad, t.focus, 2.0); } }
    pub fn icon_btn(&mut self, r: R, icon: &'static str, size: f32, name: &str, act: Act, on: bool, dead: bool) {
        let t = self.cv.th();
        let hot = !dead && self.put(r, act.clone(), Role::Button, name);
        if hot { self.tips.push((r, name.into())); }
        if on { let rad = self.cv.ch().r; self.cv.round(r, rad, t.accent_soft); } else if hot { let rad = self.cv.ch().r; self.cv.round(r, rad, t.surface_raised); }
        let c = if dead { t.ink_faint } else if on { t.accent_ink } else if hot { t.ink } else { t.ink_muted };
        let n = self.cv.px(size);
        let m = r.mid(n, n);
        self.cv.icon(icon, m.x, m.y, n, c);
        self.ringed(r, &act);
    }
    fn text_btn(&mut self, r: R, s: &str, name: &str, act: Act, on: bool) {
        let t = self.cv.th();
        let hot = self.put(r, act.clone(), Role::Switch, name);
        self.last().on = Some(on);
        if hot { self.tips.push((r, name.into())); }
        let rad = self.cv.ch().r;
        if on { self.cv.round(r, rad, t.accent_soft); } else if hot { self.cv.round(r, rad, t.surface_raised); }
        self.cv.text_c(SMALL_CODE, r, if on { t.accent_ink } else { t.ink_muted }, s);
        self.ringed(r, &act);
    }
    pub fn button_w(&mut self, s: &str) -> i32 { self.cv.width(STRONG, s) + self.cv.px(26.0) }
    pub fn button(&mut self, r: R, s: &str, act: Act, look: Look2, dead: bool) {
        let t = self.cv.th();
        if dead { self.told_dead(r, &act, Role::Button, s); }
        let hot = !dead && self.put(r, act.clone(), Role::Button, s);
        let (rad, edge) = (self.cv.ch().r, self.cv.ch().edge);
        match look { Main => self.cv.boxed(r, rad, if dead { t.surface_raised } else if hot { blend(t.ink, t.accent, 28) } else { t.accent }, if dead { t.line } else { t.accent }, 1.0), Plain => self.cv.boxed(r, rad, if hot { t.surface_raised } else { t.surface }, if dead { t.line } else { t.line_strong }, edge), Ghost => if hot { self.cv.round(r, rad, t.surface_raised); } }
        self.cv.text_c(STRONG, r, if dead { t.ink_faint } else { match look { Main => t.on_accent, Plain => t.ink, Ghost => t.accent_ink } }, s);
        self.ringed(r, &act);
    }
    /// One line to write in.
    pub fn field(&mut self, r: R, f: Focus, hint: &str, icon: &'static str) {
        let t = self.cv.th();
        let on = self.focus == f && self.ring.is_none();
        self.put(r, Act::Field(f), Role::Edit, hint);
        let v = self.fields[f as usize].s.clone();
        self.last().value = Some(v);
        let (rad, e) = (self.cv.ch().r, self.cv.ch().edge);
        self.cv.boxed(r, rad, t.surface_sunken, if on { t.focus } else { t.line_strong }, if on { e.max(1.5) } else { e });
        let mut q = r.inset(self.cv.px(2.0));
        q.lead(self.cv.px(6.0));
        if !icon.is_empty() { let n = self.cv.px(14.0); let i = q.lead(n + self.cv.px(6.0)); self.cv.icon(icon, i.x, r.y + (r.h - n) / 2, n, t.ink_faint); }
        q.tail(self.cv.px(4.0));
        self.field_at[f as usize] = q;
        self.field_text(q, f, BODY, hint);
    }
    fn field_text(&mut self, q: R, f: Focus, font: Font, hint: &str) {
        let t = self.cv.th();
        let on = self.focus == f && self.ring.is_none() && self.active;
        let mut v = self.fields[f as usize].clone();
        if on && !self.view.comp.is_empty() { let c = self.view.comp.clone(); v.put(&c); }
        if f == Focus::Pal && self.secret { let n = |b: usize| v.s[..b].chars().count() * 3; (v.a, v.h) = (n(v.a), n(v.h)); v.s = "•".repeat(v.s.chars().count()); }
        let u: Vec<u16> = v.s.encode_utf16().collect();
        let text = self.cv.place(&u, font, &[], None, font.px * 1.4, 0.0);
        let p = |b: usize| v.s[..b].encode_utf16().count() as u32;
        let x = text.at(p(v.h)).0;
        // The caret stays in sight.
        let mut left = self.fields[f as usize].x;
        if x - left > q.w as f32 - 4.0 { left = x - q.w as f32 + 4.0; }
        if x < left { left = x; }
        left = left.min((text.w - q.w as f32 + 4.0).max(0.0));
        self.fields[f as usize].x = left;
        let old = self.cv.clip(q);
        let y = q.y as f32 + ((q.h as f32 - text.h) / 2.0).round();
        if v.s.is_empty() { self.cv.text(font, R::new(q.x + self.cv.px(2.0), q.y, q.w, q.h), t.ink_faint, hint); }
        if on { let r = v.range(); for b in text.boxes(p(r.start)..p(r.end)) { self.cv.fill(R::new((q.x as f32 + b.0 - left) as i32, (y + b.1) as i32, b.2.ceil() as i32, b.3 as i32), t.selection); } }
        self.cv.draw(&text, q.x as f32 - left, y, |_| t.ink);
        if on { let c = R::new((q.x as f32 + x - left).round() as i32, y as i32, self.cv.px(1.5).max(1), text.h as i32); self.comp_at = c; self.view.carets = vec![c]; if self.lit { self.cv.fill(c, t.accent); } }
        self.cv.unclip(old);
    }
    /// The place in a field under the mouse.
    pub fn field_hit(&mut self, f: Focus, x: i32) -> usize {
        if f == Focus::Pal && self.masked() { return self.fields[f as usize].s.len(); }
        let v = self.fields[f as usize].clone();
        let u: Vec<u16> = v.s.encode_utf16().collect();
        let font = if f == Focus::Pal { FIELD } else { BODY };
        let n = self.cv.place(&u, font, &[], None, font.px * 1.4, 0.0).hit((x - self.field_at[f as usize].x) as f32 + v.x, 4.0) as usize;
        let mut k = 0;
        v.s.char_indices().find(|(_, c)| { let at = k >= n; k += c.len_utf16(); at }).map_or(v.s.len(), |c| c.0)
    }
    fn seg(&mut self, r: R, parts: &[(&'static str, &str, Act, bool)]) {
        let t = self.cv.th();
        let (rad, e) = (self.cv.ch().r, self.cv.ch().edge);
        self.cv.boxed(r, rad, t.surface_sunken, t.line, e);
        let mut q = r.inset(self.cv.px(2.0));
        // All the same width, unless one needs more.
        let need: Vec<i32> = parts.iter().map(|p| if p.0.is_empty() { self.cv.width(CAP_STRONG, p.1) + self.cv.px(8.0) } else { 0 }).collect();
        let (w, spare) = (q.w / parts.len() as i32, q.w - need.iter().sum::<i32>());
        let even = spare < 0 || need.iter().all(|n| *n <= w);
        for ((icon, name, act, on), need) in parts.iter().zip(need) {
            let b = q.lead(if even { w } else { need + spare / parts.len() as i32 });
            let hot = self.put(b, act.clone(), Role::Tab, name);
            self.last().chosen = Some(*on);
            if *on { self.cv.round(b, (rad - 1.0).max(0.0), t.surface_raised); }
            let c = if *on { t.ink } else if hot { t.ink } else { t.ink_muted };
            if icon.is_empty() { self.cv.text_c(if *on { CAP_STRONG } else { CAPTION }, b, c, name); } else { if hot { self.tips.push((b, name.to_string())); } let n = self.cv.px(15.0); let m = b.mid(n, n); self.cv.icon(icon, m.x, m.y, n, if *on { t.accent_ink } else { c }); }
            self.ringed(b, act);
        }
    }
    /// Sets a part that scrolls. Gives the place of its first row.
    fn roll(&mut self, k: usize, r: R, all: i32) -> i32 {
        self.rolls[k].r = r;
        self.rolls[k].all = all;
        self.roll_tidy(k);
        let s = self.rolls[k];
        self.rolls[k].thumb = R::default();
        if all > r.h { let h = (r.h as i64 * r.h as i64 / all as i64).max(self.cv.px(24.0) as i64) as i32; let w = self.cv.px(10.0); self.rolls[k].thumb = R::new(r.right() - w, r.y + ((r.h - h) as i64 * s.top as i64 / (all - r.h) as i64) as i32, w, h); }
        r.y - s.top
    }
    /// The thumb goes over the rows.
    fn roll_bar(&mut self, k: usize) { let s = self.rolls[k]; if s.thumb.h > 0 { let t = self.cv.th(); let w = s.thumb.w; let hot = self.put(R::new(s.r.right() - w, s.r.y, w, s.r.h), Act::Roll(k), Role::Text, "") || self.drag == Drag::Roll(k, 0); let q = R::new(s.thumb.x + self.cv.px(3.0), s.thumb.y + 2, self.cv.px(5.0), s.thumb.h - 4); self.cv.round(q, 4.0, if hot { t.ink_muted } else { t.line_strong }); } }

    // ---- the window ----

    pub fn render(&mut self) {
        if self.cv.w <= 0 || self.cv.h <= 0 || self.tabs.is_empty() { return; }
        self.hits.clear();
        self.nodes.clear();
        self.tips.clear();
        self.layer = 0;
        let t = self.cv.th();
        let mut all = self.cv.full();
        self.cv.fill(all, t.bg);
        if self.quick { return self.draw_quick(all); }
        let top = all.top(self.cv.px(TITLE_H));
        self.draw_title(top);
        let mut edge = R::default();
        let foot = if self.calm { R::default() } else { all.foot(self.cv.px(24.0)) };
        if self.set.side && !self.calm && all.w > self.cv.px(520.0) {
            // In a small window the page keeps enough room, and the width that was chosen comes back later.
            let s = all.lead(self.cv.px(self.set.side_w).min(all.w - self.cv.px(288.0)));
            self.draw_side(s);
            edge = R::new(s.right() - self.cv.px(5.0), s.y, self.cv.px(9.0), s.h);
        }
        let pane = all;
        self.compared();
        for i in [Some(self.cur), self.split.as_ref().and_then(|s| self.find(s.id))].into_iter().flatten() { self.git_marks(i, false); let d = &self.tabs[i].d; let (id, off) = (d.id, d.sift.is_none()); if off { self.hush("sift", id); } }
        for i in [Some(self.cur), self.split.as_ref().and_then(|s| self.find(s.id))].into_iter().flatten() { self.know_styled(i); }
        self.draw_notices(&mut all);
        if self.bar_on() && all.h > self.cv.px(260.0) { let r = all.top(self.cv.px(34.0)); self.draw_bar(r); }
        if self.every.on { self.draw_every(all); } else {
            let (mut mine, other) = self.halves(all);
            if let Some((mut r, bar)) = other {
                self.half_head(&mut mine, false);
                self.half_head(&mut r, true);
                let o = self.other_opts();
                let f = if self.search.on { self.search.finder.clone() } else { None };
                // The pages must know their size before they can go along.
                let v = &mut self.view;
                v.arrange(&mut self.cv, &self.tabs[self.cur].d, mine, &o);
                self.with_other(|a, s, i| s.view.arrange(&mut a.cv, &a.tabs[i].d, r, &o));
                self.together();
                let mut name = String::new();
                self.with_other(|a, s, i| { s.view.draw(&mut a.cv, &mut a.tabs[i].d, r, &o, f.as_ref(), false, (-1, -1)); name = a.tabs[i].d.name.clone(); });
                self.put(r, Act::Half, Role::Button, &fill!("The other half: {name}", name = name));
                let hot = self.put(bar, Act::Divide, Role::Text, "") || matches!(self.drag, Drag::Split(_));
                self.cv.fill(bar, if hot { t.line_strong } else { t.line });
            }
            let all = mine;
            let o = self.opts();
            if self.search.on { self.seek(); }
            let i = self.cur;
            let f = if self.search.on { self.search.finder.clone() } else { None };
            let hover = if matches!(self.over, Over::None) { self.hover } else { (-1, -1) };
            self.view.draw(&mut self.cv, &mut self.tabs[i].d, all, &o, f.as_ref(), self.lit, hover);
            self.put(all, Act::Page, Role::Edit, "");
            let d = self.doc();
            let (name, note) = (d.name.clone(), d.is_note());
            let value = if access::listening() { let d = self.doc(); Some(d.buf.slice(0..d.buf.floor(200_000.min(d.buf.len())))) } else { Some(String::new()) };
            let n = self.last();
            n.name = if note { fill!("{name}, note", name = name) } else { fill!("{name}, text", name = name) };
            n.value = value;
            for (r, a) in [(self.view.gutter, Act::Gutter), (self.view.map, Act::Map), (self.view.bar, Act::Bar)] { if r.w > 0 { self.put(r, a, Role::Text, ""); } }
            self.draw_grips(all);
            if self.search.on { self.draw_find(all); }
            if o.focus { if let Some(c) = self.view.carets.last() { self.comp_at = *c; } }
            if self.hint_on() { self.draw_hint(all); }
            if self.words_on() { self.draw_words(all); }
        }
        if edge.w > 0 && (self.put(edge, Act::Edge, Role::Text, "") && matches!(self.over, Over::None) || matches!(self.drag, Drag::Side(_))) { let w = self.cv.px(2.0); self.cv.fill(R::new(edge.x + self.cv.px(5.0) - w, edge.y, w, edge.h), t.accent); }
        if !self.calm { self.draw_status(foot); }
        // However the settings closed: the next time they read the list of problems again.
        if !matches!(self.over, Over::Settings) { self.problems = None; }
        if self.offer && !self.calm && matches!(self.over, Over::None) { self.draw_offer(pane); }
        match &self.over { Over::None => {} Over::Menu { .. } => self.draw_menu(), Over::Pal { .. } => self.draw_pal(), Over::Settings => self.draw_settings(), Over::Ask { .. } => self.draw_ask() }
        self.draw_peek();
        self.draw_tip();
        if self.set.spell && self.window != 0 { crate::spell::ask(&self.send, self.window); }
        if self.window != 0 { crate::pic::ask(&self.send, self.window); }
        if self.set.theme == 3 { let r = self.cv.full(); self.cv.ring(r, 0.0, t.line, 1.0); }
    }
    /// The name of what a half shows. The half with the keyboard has the stronger one.
    fn half_head(&mut self, r: &mut R, other: bool) {
        let t = self.cv.th();
        let Some(i) = (if other { self.split.as_ref().and_then(|s| self.find(s.id)) } else { Some(self.cur) }) else { return };
        let d = &self.tabs[i].d;
        let (name, l, dirty) = (d.name.clone(), d.lang, d.dirty());
        let mut h = r.top(self.cv.px(25.0));
        if other { self.put(h, Act::Half, Role::Text, ""); }
        self.cv.fill(h, if other { t.bg } else { t.surface });
        self.cv.fill(R::new(h.x, h.bottom() - 1, h.w, 1), t.line);
        if !other { self.cv.fill(R::new(h.x, h.bottom() - self.cv.px(2.0), h.w, self.cv.px(2.0)), t.accent); }
        let b = h.tail(self.cv.px(26.0)).mid(self.cv.px(20.0), self.cv.px(20.0));
        self.icon_btn(b, path::CLOSE, 12.0, if other { tr("Close the other half") } else { tr("Close this half") }, Act::HalfShut(other), false, false);
        h.lead(self.cv.px(10.0));
        let n = self.cv.px(13.0);
        let c = h.lead(n + self.cv.px(6.0));
        self.cv.icon(icon(l), c.x, h.y + (h.h - n) / 2, n, if other { t.ink_faint } else { t.accent_ink });
        self.cv.text(if other { CAPTION } else { CAP_STRONG }, h, if other { t.ink_muted } else { t.ink }, &if dirty { fill!("{name}, not saved", name = name) } else { name });
    }
    /// What the function expects, above the caret. The part being written is strong and has a line under it.
    fn draw_hint(&mut self, pane: R) {
        let (Some(h), Some(c)) = (self.hint.as_ref(), self.view.carets.last().copied()) else { return };
        let (s, now) = (h.text.clone(), h.now.clone());
        let t = self.cv.th();
        let strong = Font { bold: true, ..SMALL_CODE };
        // Too long for the pane: start near the part that counts.
        let hard = |s: &str| s.replace(' ', "\u{a0}");
        let parts = [(hard(&s[..now.start]), SMALL_CODE, t.ink_muted), (hard(&s[now.clone()]), strong, t.ink), (hard(&s[now.end..]), SMALL_CODE, t.ink_muted)];
        let w: Vec<i32> = parts.iter().map(|p| if p.0.is_empty() { 0 } else { self.cv.width(p.1, &p.0) }).collect();
        let pad = self.cv.px(10.0);
        let wide = (w.iter().sum::<i32>() + 2 * pad).min(pane.w - self.cv.px(8.0));
        let tall = self.cv.px(26.0);
        let y = if c.y - tall - self.cv.px(6.0) >= pane.y { c.y - tall - self.cv.px(6.0) } else { c.bottom() + self.cv.px(6.0) };
        let b = R::new(c.x.min(pane.right() - wide - self.cv.px(4.0)).max(pane.x), y, wide, tall);
        let (rad, e) = (self.cv.ch().r, self.cv.ch().edge);
        self.put(b, Act::No, Role::Text, "");
        let mut node = Node::new(access::id((0, "hint")), Role::Text, s.clone(), b);
        node.press = false;
        self.nodes.push(node);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, e);
        let q = R::new(b.x + pad, b.y, b.w - 2 * pad, b.h);
        let old = self.cv.clip(q);
        let skip = (w[0] + w[1] - q.w).max(0).min(w[0]);
        let mut x = q.x - skip;
        for (i, (s, f, c)) in parts.iter().enumerate() { if !s.is_empty() { self.cv.text(*f, R::new(x, q.y, w[i] + 2, q.h), *c, s); if i == 1 { let y = q.bottom() - self.cv.px(5.0); self.cv.fill(R::new(x, y, w[i], self.cv.px(2.0).max(1)), t.accent); } } x += w[i]; }
        self.cv.unclip(old);
    }
    /// The words that could be meant, under the caret or above it.
    fn draw_words(&mut self, pane: R) {
        let Some(w) = self.words.take() else { return };
        let Some(c) = self.view.carets.last().copied() else { self.words = Some(w); return };
        let t = self.cv.th();
        let (h, n) = (self.cv.px(24.0), w.list.len().min(8));
        let from = w.sel.saturating_sub(n - 1);
        let hint = if w.moved { tr("Tab or Enter") } else { tr("Tab") };
        let wide = w.list.iter().skip(from).take(n).map(|s| self.cv.width(SMALL_CODE, s)).max().unwrap_or(0) + self.cv.width(KEY, hint) + self.cv.px(44.0);
        let wide = wide.clamp(self.cv.px(150.0), self.cv.px(420.0)).min(pane.w);
        let tall = n as i32 * h + self.cv.px(8.0);
        let y = if c.bottom() + self.cv.px(4.0) + tall < pane.bottom() { c.bottom() + self.cv.px(4.0) } else { c.y - tall - self.cv.px(4.0) };
        let b = R::new((c.x - self.cv.px(12.0)).min(pane.right() - wide).max(pane.x), y, wide, tall);
        let (rad, e) = (self.cv.ch().r, self.cv.ch().edge);
        self.put(b, Act::No, Role::Text, "");
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, e);
        let mut q = b.inset(self.cv.px(4.0));
        for (k, s) in w.list.iter().enumerate().skip(from).take(n) {
            let mut r = q.top(h);
            let hot = self.put(r, Act::Word(k), Role::Row, s);
            self.last().chosen = Some(k == w.sel);
            if k == w.sel { self.cv.round(r, rad, t.accent_soft); } else if hot { self.cv.round(r, rad, t.line_current); }
            r.lead(self.cv.px(8.0));
            r.tail(self.cv.px(8.0));
            if k == w.sel { let z = self.cv.width(KEY, hint) + self.cv.px(8.0); let x = r.tail(z); self.cv.text_r(KEY, x, t.ink_muted, hint); }
            self.cv.text(SMALL_CODE, r, t.ink, s);
        }
        self.words = Some(w);
    }
    /// The small window that Ctrl+Alt+N opens.
    fn draw_quick(&mut self, mut all: R) {
        let t = self.cv.th();
        let mut top = all.top(self.cv.px(if self.stick.is_some() { 30.0 } else { 36.0 }));
        if let Some(s) = self.stick.clone() { return self.draw_stick(top, all, hue(s.hue)); }
        let foot = all.foot(self.cv.px(26.0));
        let (n, i) = (self.cv.px(30.0), self.cur);
        for (icon, name, act, on) in [(path::CLOSE, tr("Close and keep (Esc)"), Act::Close, false), (path::PIN, tr("Keep on top"), Act::Set("pin"), self.set.top)] { let b = top.tail(self.cv.px(34.0)).mid(n, n); self.icon_btn(b, icon, 14.0, name, act, on, false); }
        top.lead(self.cv.px(12.0));
        let k = top.lead(self.cv.px(36.0));
        self.cv.text(Font { px: 14.0, ..DISPLAY }, k, t.accent_ink, "雑記");
        self.cv.text(CAPTION, top, t.ink_muted, tr("Quick note"));
        let o = self.page_opts();
        self.view.draw(&mut self.cv, &mut self.tabs[i].d, all, &o, None, self.lit, self.hover);
        self.put(all, Act::Page, Role::Edit, tr("Quick note"));
        let d = self.doc();
        let (value, some) = (d.buf.slice(0..d.buf.floor(200_000.min(d.buf.len()))), d.buf.len() > 0);
        self.last().value = Some(value);
        if self.view.bar.w > 0 { let b = self.view.bar; self.put(b, Act::Bar, Role::Text, ""); }
        if let Some(c) = self.view.carets.last() { self.comp_at = *c; }
        self.cv.fill(foot, t.page);
        let mut f = foot;
        f.lead(self.cv.px(12.0));
        f.tail(self.cv.px(12.0));
        let said = self.said.as_ref().map(|s| s.0.clone());
        let esc = f.tail(self.cv.width(CAPTION, "Esc") + self.cv.px(10.0));
        let mut line = said.as_deref().unwrap_or(if some { tr("Goes to your Inbox when you close it") } else { tr("Goes to your Inbox") });
        if self.cv.width(CAPTION, line) > f.w {
            // The friendlier words first, the shortest when even those would run under Esc (Phosphor's wide letters).
            let short = match said.as_deref() {
                Some(s) if crate::words::is(s, "The inbox could not be written. Try again.") => vec![tr("Inbox not saved. Try again."), tr("Not saved. Try again.")],
                None => vec![tr("Goes to Inbox on close"), tr("To Inbox on close")],
                _ => vec![],
            };
            line = short.iter().copied().find(|s| self.cv.width(CAPTION, s) <= f.w).or(short.last().copied()).unwrap_or(line);
        }
        self.cv.text(CAPTION, f, if said.is_some() { t.warn } else { t.ink_muted }, line);
        self.cv.text_r(CAPTION, esc, t.ink_faint, "Esc");
        if !matches!(self.over, Over::None) { self.draw_menu(); }
        self.draw_tip();
        if self.set.spell && self.window != 0 { crate::spell::ask(&self.send, self.window); }
    }
    /// A note on the desktop.
    fn draw_stick(&mut self, mut top: R, mut all: R, c: u32) {
        let t = self.cv.th();
        let (b, i) = (self.cv.px(26.0), self.cur);
        self.cv.tint(top, c, 70);
        self.cv.fill(R::new(top.x, top.y, top.w, self.cv.px(3.0)), c);
        let on = self.set.top;
        for (icon, name, act, on) in [(path::CLOSE, tr("Take it off the desktop"), Act::Do("stick-off"), false), (path::PIN, tr("Keep on top"), Act::Set("pin"), on), (path::PALETTE, tr("Another colour"), Act::Do("stick-hue"), false), (path::MAX, tr("Open in Zakki"), Act::Do("stick-open"), false)] { let z = top.tail(b + self.cv.px(2.0)).mid(b, b); let z = R::new(z.x, z.y + self.cv.px(1.0), b, b); self.icon_btn(z, icon, 13.0, name, act, on, false); }
        top.lead(self.cv.px(10.0));
        let name = self.doc().name.clone();
        self.cv.text(CAP_STRONG, top, t.ink, &name);
        let said = self.said.as_ref().filter(|s| s.1.elapsed().as_secs() < 5).map(|s| s.0.clone());
        if let Some(s) = &said { let h = self.cv.words_h(CAPTION, all.w - self.cv.px(20.0), 16.0, s) + self.cv.px(10.0); let f = all.foot(h); self.cv.fill(f, t.surface_raised); self.cv.words(CAPTION, f.inset(self.cv.px(5.0)), t.ink, 16.0, s); }
        let o = self.page_opts();
        self.view.draw(&mut self.cv, &mut self.tabs[i].d, all, &o, None, self.lit, self.hover);
        self.put(all, Act::Page, Role::Edit, &name);
        let d = self.doc();
        let value = d.buf.slice(0..d.buf.floor(200_000.min(d.buf.len())));
        self.last().value = Some(value);
        if self.view.bar.w > 0 { let b = self.view.bar; self.put(b, Act::Bar, Role::Text, ""); }
        if let Some(c) = self.view.carets.last() { self.comp_at = *c; }
        if !matches!(self.over, Over::None) { self.draw_menu(); }
        self.draw_tip();
        if self.window != 0 { if self.set.spell { crate::spell::ask(&self.send, self.window); } crate::pic::ask(&self.send, self.window); }
    }
    fn draw_tip(&mut self) {
        let Some((r, s)) = self.tips.last().cloned().filter(|_| self.tip_on && !s_empty(&self.tips)) else { return };
        let t = self.cv.th();
        let (w, h) = (self.cv.width(CAPTION, &s) + self.cv.px(16.0), self.cv.px(26.0));
        let y = if r.bottom() + h + self.cv.px(8.0) < self.cv.h { r.bottom() + self.cv.px(6.0) } else { r.y - h - self.cv.px(6.0) };
        let b = R::new((r.x + (r.w - w) / 2).clamp(4, (self.cv.w - w - 4).max(4)), y, w, h);
        let rad = self.cv.ch().r;
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, 1.0);
        self.cv.text_c(CAPTION, b, t.ink, &s);
    }
    fn draw_title(&mut self, mut r: R) {
        let t = self.cv.th();
        // A narrow window gives its tabs the room it keeps for dragging: the 雑記 mark is still there to take hold of it.
        let narrow = r.w < self.cv.px(640.0);
        self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
        let w = self.cv.px(42.0);
        if !self.full {
            for (i, (icon, act, name)) in [(path::CLOSE, Act::Close, tr("Close")), (if self.maximized { path::RESTORE } else { path::MAX }, Act::Max, if self.maximized { tr("Restore") } else { tr("Maximize") }), (path::MIN, Act::Min, tr("Minimize"))].into_iter().enumerate() {
                let b = r.tail(w);
                let b = R::new(b.x, b.y, b.w, b.h - 1);
                let hot = self.put(b, act, Role::Button, name);
                if hot { self.cv.fill(b, if i == 0 { t.danger_fill } else { t.surface_raised }); }
                let n = self.cv.px(15.0);
                let m = b.mid(n, n);
                self.cv.icon(icon, m.x, m.y, n, if hot && i == 0 { t.on_danger } else if self.active { t.ink_muted } else { t.ink_faint });
            }
        }
        let b = self.cv.px(30.0);
        r.tail(self.cv.px(4.0));
        let open = match &self.over { Over::Menu { name, .. } => !matches!(*name, "tab" | "page" | "note" | "stick" | "day" | "remind" | "marks" | "text-more"), _ => false };
        let dot = !self.offer && matches!(self.up, Up::Out | Up::Getting(_) | Up::Ready(_));
        let tip = |a: &App, id: &str, name: &str| { let k = a.keys_of(id); if k.is_empty() { name.to_string() } else { format!("{name} ({k})") } };
        let (go, side) = (tip(self, "go", tr("Go to a note or file")), tip(self, "side", tr("Sidebar")));
        for (icon, name, act, on) in [(path::SETTINGS, tr("Settings (Ctrl+,)"), Act::Do("settings"), matches!(self.over, Over::Settings)), (path::MENU, tr("Menu"), Act::Menu("main"), open), (path::SEARCH, go.as_str(), Act::Do("go"), false)] {
            let q = r.tail(b + self.cv.px(2.0)).mid(b, b);
            self.icon_btn(q, icon, 16.0, name, act, on, false);
            if dot && icon == path::SETTINGS { let n = self.cv.px(8.0); self.cv.round(R::new(q.right() - n - 2, q.y + 3, n, n), n as f32, t.accent); }
        }
        r.tail(self.cv.px(if narrow { 8.0 } else { 40.0 })); // room to take hold of the window
        r.lead(self.cv.px(10.0));
        let k = r.lead(self.cv.px(40.0));
        self.cv.text(DISPLAY, k, t.accent_ink, "雑記");
        let q = r.lead(b + self.cv.px(6.0)).mid(b, b);
        self.icon_btn(q, path::SIDEBAR, 16.0, &side, Act::Do("side"), false, false);
        // In the sidebar they have all the room they want.
        if self.tabs_aside() {
            let q = r.tail(b + self.cv.px(6.0)).mid(b, b);
            self.icon_btn(q, path::PLUS, 16.0, tr("New note (Ctrl+N)"), Act::Do("new"), false, false);
            let name = self.doc().name.clone();
            self.cv.text_c(STRONG, r, t.ink_muted, &name);
            return;
        }
        // Tabs share the room until they are too narrow. Then they scroll.
        let plus = b + self.cv.px(6.0);
        let room = (r.w - plus).max(0);
        let n = self.tabs.len() as i32;
        // Never wider than the room, so the current tab is seen whole, however narrow the window.
        let w = (room / n.max(1)).clamp(self.cv.px(116.0).min(room.max(1)), self.cv.px(172.0));
        let most = (w * n - room).max(0);
        if std::mem::take(&mut self.tab_show) { let x = self.cur as i32 * w; self.tab_x = self.tab_x.min(x).max(x + w - room); }
        self.tab_x = self.tab_x.clamp(0, most);
        let strip = R::new(r.x, r.y, room.min(w * n), r.h);
        let old = self.cv.clip(strip);
        for i in 0..self.tabs.len() {
            let d = &self.tabs[i].d;
            let (id, name, lang, dirty, pinned, color) = (d.id, d.name.clone(), d.lang, unsaved(d), d.pinned, d.color);
            let b = R::new(strip.x + i as i32 * w - self.tab_x, r.y + r.h - self.cv.px(34.0), w - self.cv.px(2.0), self.cv.px(34.0));
            let seen = b.and(strip);
            if seen.w <= 0 { continue; }
            let on = i == self.cur;
            let note = LANGS[lang].kind == Kind::Note;
            let hot = self.put(seen, Act::Tab(id), Role::Tab, &name);
            let full = self.tabs[i].d.path.as_ref().map(|p| p.display().to_string());
            { let l = self.last(); l.chosen = Some(on); l.help = help(dirty, color); }
            if hot && full.as_ref().is_some_and(|p| !note || p.len() < 3) { self.tips.push((seen, full.unwrap())); }
            if on { let c = if self.every.on { t.surface } else { t.page }; let rad = self.cv.ch().r; self.cv.round(R::new(b.x, b.y, b.w, b.h + self.cv.px(8.0)), rad, t.line); self.cv.round(R::new(b.x + 1, b.y + 1, b.w - 2, b.h + self.cv.px(8.0)), rad, c); self.cv.fill(R::new(b.x + self.cv.px(3.0), b.y, b.w - self.cv.px(6.0), self.cv.px(2.0)), if note { t.second } else { t.accent }); }
            else if hot { let rad = self.cv.ch().r; self.cv.round(R::new(b.x, b.y, b.w, b.h - self.cv.px(3.0)), rad, t.surface_raised); }
            if color > 0 { let c = hue(color); self.cv.tint(R::new(b.x + 1, b.y + 1, b.w - 2, b.h - self.cv.px(if on { 1.0 } else { 4.0 })), c, 46); self.cv.fill(R::new(b.x + self.cv.px(3.0), b.y, b.w - self.cv.px(6.0), self.cv.px(3.0)), c); }
            if !on && self.split.as_ref().is_some_and(|s| s.id == id) { self.cv.fill(R::new(b.x + self.cv.px(10.0), b.bottom() - self.cv.px(4.0), b.w - self.cv.px(20.0), self.cv.px(2.0)), t.line_strong); }
            let mut q = b.inset(0);
            q.lead(self.cv.px(10.0));
            let n = self.cv.px(14.0);
            // A narrow tab keeps its room for the name.
            if w >= self.cv.px(100.0) { let ic = q.lead(n + self.cv.px(6.0)); self.cv.icon(icon(lang), ic.x, b.y + (b.h - n) / 2, n, if on { if note { t.second } else { t.accent_ink } } else { t.ink_faint }); }
            let whole = q;
            let x = q.tail(self.cv.px(24.0)).mid(self.cv.px(20.0), self.cv.px(20.0));
            let m = self.cv.px(12.0);
            let over = x.has(self.hover.0, self.hover.1);
            if pinned { let z = x.mid(m, m); self.cv.icon(path::PIN, z.x, z.y, m, t.ink_muted); }
            else if hot && matches!(self.over, Over::None) || on && !dirty { self.put(x.and(strip), Act::Shut(id), Role::Button, &fill!("Close {name}", name = name)); if over { let rad = self.cv.ch().r; self.cv.round(x, rad, if on { t.surface_raised } else { t.line }); } let z = x.mid(m, m); self.cv.icon(path::CLOSE, z.x, z.y, m, if over { t.ink } else { t.ink_muted }); }
            else if dirty { let k = self.cv.px(8.0); self.cv.round(x.mid(k, k), k as f32, t.warn); }
            // Nothing at the end, so the name may have that room.
            else { q = whole; q.tail(self.cv.px(6.0)); }
            self.cv.text(if on { STRONG } else { BODY }, q, if on { t.ink } else { t.ink_muted }, &name);
            self.ringed(seen.inset(self.cv.px(2.0)), &Act::Tab(id));
        }
        self.cv.unclip(old);
        let q = R::new(strip.right() + self.cv.px(3.0), r.y, b, r.h).mid(b, b);
        self.icon_btn(q, path::PLUS, 16.0, tr("New note (Ctrl+N)"), Act::Do("new"), false, false);
    }
    fn draw_side(&mut self, r: R) {
        let t = self.cv.th();
        self.cv.fill(r, t.surface);
        self.cv.fill(R::new(r.right() - 1, r.y, 1, r.h), t.line);
        let mut q = R::new(r.x, r.y, r.w - 1, r.h).inset(self.cv.px(8.0));
        let p = self.set.panel;
        let s = q.top(self.cv.px(28.0));
        self.seg(s, &[(path::NOTE, tr("Notes"), Act::Panel(0), p == 0), (path::FOLDER, tr("Folder"), Act::Panel(1), p == 1), (path::OUTLINE, tr("Outline"), Act::Panel(2), p == 2), (path::MENU, tr("Tabs"), Act::Panel(3), p == 3), (path::TASKS, tr("Open tasks"), Act::Panel(4), p == 4), (path::DAYS, tr("Calendar"), Act::Panel(5), p == 5)]);
        q.top(self.cv.px(8.0));
        if p < 2 { let f = q.top(self.cv.px(28.0)); self.field(f, Focus::Side, if p == 0 { tr("Search notes") } else { tr("Find a file") }, path::SEARCH); q.top(self.cv.px(6.0)); }
        q.h += self.cv.px(8.0);
        let cur = self.doc().path.clone();
        let ask = self.fields[Focus::Side as usize].s.trim().to_lowercase();
        let old = self.cv.clip(q);
        match p {
            0 => {
                let pins = self.set.pins.clone();
                let mut v: Vec<(store::Note, bool)> = self.notes.iter().filter(|n| if let Some(t) = ask.strip_prefix('#') { return n.scan.tags.iter().any(|x| { let x = x.to_lowercase(); x.starts_with(t) && (t.is_empty() || x.len() == t.len() || x[t.len()..].starts_with('/')) }); } else { ask.is_empty() } || fit(&ask, &n.title).is_some_and(|s| s > 10) || n.line.to_lowercase().contains(&ask) || self.side_hits.as_ref().is_some_and(|h| h.1.contains(&n.path))).map(|n| (n.clone(), pins.contains(&n.path))).collect();
                v.sort_by_key(|n| !n.1);
                let h = self.cv.px(52.0);
                let y = self.roll(0, q, v.len() as i32 * h);
                for (i, (n, pin)) in v.iter().enumerate() {
                    let b = R::new(q.x, y + i as i32 * h, q.w, h - self.cv.px(2.0));
                    if b.bottom() < q.y || b.y > q.bottom() { continue; }
                    let on = cur.as_ref().is_some_and(|c| crate::find::same(c, &n.path));
                    let a = Act::Open(n.path.clone());
                    let hot = self.put(b.and(q), a.clone(), Role::Row, &n.title);
                    let shut = store::secret(&n.path);
                    self.last().help = n.line.clone();
                    self.row_back(b, on, hot, t.second);
                    let mut x = b.inset(self.cv.px(8.0));
                    let half = x.h / 2;
                    let mut one = x.top(half);
                    let when = ago(n.when);
                    let w = if *pin { self.cv.px(14.0) } else { self.cv.width(CAPTION, &when) } + self.cv.px(6.0);
                    let e = one.tail(w);
                    if *pin { let m = self.cv.px(12.0); self.cv.icon(path::PIN, e.right() - m, e.y + (e.h - m) / 2, m, t.ink_muted); } else { self.cv.text_r(CAPTION, e, t.ink_muted, &when); }
                    if shut { let m = self.cv.px(12.0); let z = one.lead(m + self.cv.px(5.0)); self.cv.icon(path::LOCK, z.x, one.y + (one.h - m) / 2, m, t.ink_muted); }
                    self.cv.text(STRONG, one, t.ink, &n.title);
                    self.cv.text(CAPTION, x, t.ink_muted, if n.line.is_empty() { tr("No other text") } else { &n.line });
                    self.ringed(b, &a);
                }
                if v.is_empty() { let s = if self.notes.is_empty() { tr("Your notes show up here. Press Ctrl+N and write one.").to_string() } else { fill!("No note contains “{ask}”.", ask = ask) }; self.cv.words(CAPTION, R::new(q.x + self.cv.px(4.0), q.y + self.cv.px(8.0), q.w - self.cv.px(8.0), q.h), t.ink_muted, 17.0, &s); }
            }
            1 => {
                let mut rows: Vec<(usize, PathBuf, bool)> = vec![];
                let roots = self.folders();
                match roots.first() {
                    Some(_) if ask.is_empty() => for f in &roots { self.tree(f, 0, &mut rows); },
                    Some(_) => rows = self.files.iter().filter(|p| fit(&ask, &p.file_name().unwrap_or_default().to_string_lossy()).is_some_and(|s| s > 10)).take(500).map(|p| (0, p.clone(), false)).collect(),
                    None => {}
                }
                let h = self.cv.px(28.0);
                let y = self.roll(0, q, (rows.len() as i32 + 2) * h + self.cv.px(12.0));
                for (i, (deep, p, dir)) in rows.iter().enumerate() {
                    let b = R::new(q.x, y + i as i32 * h, q.w, h);
                    if b.bottom() < q.y || b.y > q.bottom() { continue; }
                    let name = p.file_name().map_or(p.display().to_string(), |n| n.to_string_lossy().into_owned());
                    let a = if *dir { Act::Dir(p.clone()) } else { Act::Open(p.clone()) };
                    let hot = self.put(b.and(q), a.clone(), Role::Row, &name);
                    if *dir { let o = self.open_dirs.contains(p); self.last().open = Some(o); }
                    self.row_back(b, cur.as_ref().is_some_and(|c| crate::find::same(c, p)), hot, t.accent);
                    let mut x = b;
                    x.lead(self.cv.px(8.0 + *deep as f32 * 14.0));
                    let n = self.cv.px(14.0);
                    let ic = x.lead(n + self.cv.px(6.0));
                    let l = crate::lang::by_file(&name, "").unwrap_or(1);
                    let sign = if *dir { if self.open_dirs.contains(p) { path::DOWN } else { path::RIGHT } } else { icon(l) };
                    self.cv.icon(sign, ic.x, b.y + (b.h - n) / 2, n, t.ink_faint);
                    if *deep == 0 && *dir { let k = x.tail(h); if b.and(q).has(self.hover.0, self.hover.1) { self.icon_btn(k.inset(self.cv.px(3.0)).and(q), path::CLOSE, 12.0, tr("Take this folder off the list"), Act::DropFolder(p.clone()), false, false); } }
                    x.tail(self.cv.px(4.0));
                    self.cv.text(if *deep == 0 && *dir { STRONG } else { BODY }, x, if *dir { t.ink } else { t.ink_muted }, &name);
                    self.ringed(b, &a);
                }
                let b = R::new(q.x, y + rows.len() as i32 * h + self.cv.px(6.0), q.w, h);
                if rows.is_empty() && self.set.folder.is_some() { self.cv.text(CAPTION, b, t.ink_muted, tr("No file has that name.")); } else { self.button(b, if self.set.folder.is_some() { tr("Open another folder") } else { tr("Open a folder") }, Act::Do("open-folder"), Ghost, false); if self.set.folder.is_some() { self.button(R::new(b.x, b.y + h, b.w, h), tr("Add a folder"), Act::Do("add-folder"), Ghost, false); } }
            }
            3 => {
                let h = self.cv.px(30.0);
                let n = self.tabs.len();
                let y = self.roll(0, q, n as i32 * h);
                for i in 0..n {
                    let b = R::new(q.x, y + i as i32 * h, q.w, h - self.cv.px(1.0));
                    if b.bottom() < q.y || b.y > q.bottom() { continue; }
                    let d = &self.tabs[i].d;
                    let (id, name, lang, dirty, pinned, color, on) = (d.id, d.name.clone(), d.lang, unsaved(d), d.pinned, d.color, i == self.cur);
                    let full = d.path.as_ref().map(|p| p.display().to_string());
                    let hot = self.put(b.and(q), Act::Tab(id), Role::Tab, &name);
                    { let l = self.last(); l.chosen = Some(on); l.help = help(dirty, color); }
                    if let (true, Some(p)) = (hot, full) { self.tips.push((b.and(q), p)); }
                    self.row_back(b, on, hot, if LANGS[lang].kind == Kind::Note { t.second } else { t.accent });
                    if color > 0 { let c = hue(color); self.cv.tint(b, c, 40); self.cv.fill(R::new(b.right() - self.cv.px(4.0), b.y, self.cv.px(4.0), b.h), c); }
                    let mut x = b;
                    x.lead(self.cv.px(10.0));
                    let m = self.cv.px(14.0);
                    let ic = x.lead(m + self.cv.px(6.0));
                    self.cv.icon(icon(lang), ic.x, b.y + (b.h - m) / 2, m, if on { t.accent_ink } else { t.ink_faint });
                    x.tail(self.cv.px(6.0));
                    let e = x.tail(self.cv.px(24.0)).mid(self.cv.px(20.0), self.cv.px(20.0));
                    if pinned { let z = e.mid(self.cv.px(12.0), self.cv.px(12.0)); self.cv.icon(path::PIN, z.x, z.y, z.w, t.ink_muted); }
                    else if hot && matches!(self.over, Over::None) { self.icon_btn(e.and(q), path::CLOSE, 12.0, &fill!("Close {name}", name = name), Act::Shut(id), false, false); }
                    else if dirty { let k = self.cv.px(8.0); self.cv.round(e.mid(k, k), k as f32, t.warn); }
                    self.cv.text(if on { STRONG } else { BODY }, x, if on { t.ink } else { t.ink_muted }, &name);
                    self.ringed(b, &Act::Tab(id));
                }
            }
            4 => {
                let off = !self.doc().dresses() || self.doc().locked || self.doc().ro || self.doc().part;
                let label = fill!("In {name}", name = self.doc().name);
                self.cv.text(CAPTION, q.top(self.cv.px(21.0)), t.ink_muted, &label);
                let h = self.cv.px(29.0);
                let mut row = q.top(h);
                let a = self.button_w(tr("Clear finished"));
                let b = self.button_w(tr("Restore||finished tasks"));
                let first = if row.w >= a + b + self.cv.px(4.0) { row.lead(a) } else { let wide = row; row = q.top(h); wide };
                // Each is grey with nothing to do: no ticked task, or nothing archived. Worked out once for each change.
                let (id, rev) = (self.doc().id, self.doc().rev);
                if !off && (self.finished.0, self.finished.1) != (id, rev) {
                    let (text, nl) = (self.doc().buf.all(), self.doc().eol.str());
                    self.finished = (id, rev, crate::notes::finished_tasks(&text, nl, false).is_ok(), crate::notes::finished_tasks(&text, nl, true).is_ok());
                }
                self.button(first, tr("Clear finished"), Act::Do("clear-finished"), Plain, off || !self.finished.2);
                self.button(row, tr("Restore||finished tasks"), Act::Do("restore-finished"), Ghost, off || !self.finished.3);
                q.top(self.cv.px(8.0));
                let v = self.tasks();
                let now = crate::day::now();
                let h = self.cv.px(46.0);
                let y = self.roll(0, q, v.len() as i32 * h);
                for (i, (due, p, note, l, s)) in v.iter().enumerate() {
                    let b = R::new(q.x, y + i as i32 * h, q.w, h - self.cv.px(2.0));
                    if b.bottom() < q.y || b.y > q.bottom() { continue; }
                    // Its time is shown under it.
                    let text = if due.is_some() { crate::day::without(s) } else { crate::md::plain(s) };
                    let a = Act::At(p.clone(), *l);
                    let hot = self.put(b.and(q), a.clone(), Role::Row, &text);
                    let late = due.is_some_and(|d| d < now);
                    let when = due.map(|d| { let s = crate::day::say(d, now); if late { fill!("Was due {when}||a time, such as: Yesterday 9:00", when = s) } else { s } });
                    self.last().help = format!("{note}{}", when.as_ref().map_or(String::new(), |w| format!(", {w}")));
                    self.row_back(b, false, hot, t.second);
                    let mut x = b.inset(self.cv.px(6.0));
                    let k = x.lead(self.cv.px(26.0));
                    let n = self.cv.px(16.0);
                    let c = R::new(k.x + self.cv.px(2.0), b.y + self.cv.px(6.0), n, n);
                    let tick = Act::Tick(p.clone(), *l, s.clone());
                    let on = self.put(R::new(b.x, b.y, self.cv.px(30.0), b.h).and(q), tick.clone(), Role::Button, &fill!("Done: {text}", text = text));
                    let rad = self.cv.ch().r.min(4.0);
                    self.cv.boxed(c, rad, t.page, if on { t.accent } else { t.line_strong }, 2.0);
                    if on { let m = c.mid(self.cv.px(10.0), self.cv.px(10.0)); self.cv.icon(path::CHECK, m.x, m.y, m.w, t.accent_ink); }
                    let half = x.h / 2;
                    let one = x.top(half);
                    self.cv.text(BODY, one, t.ink, &text);
                    if let Some(w) = &when { let n = self.cv.text(CAP_STRONG, x, if late { t.warn } else { t.second }, w); x.lead(n + self.cv.px(8.0)); }
                    self.cv.text(CAPTION, x, t.ink_muted, note);
                    self.ringed(b, &a);
                    self.ringed(c, &tick);
                }
                if v.is_empty() { self.cv.words(CAPTION, R::new(q.x + self.cv.px(4.0), q.y + self.cv.px(4.0), q.w - self.cv.px(8.0), q.h), t.ink_muted, 17.0, tr("No open tasks. Alt+T in a note makes one. Write @tomorrow 9:00 in it to be reminded.")); }
            }
            5 => self.draw_days(q),
            2 if LANGS[self.doc().lang].id == "json" => self.draw_tree(q),
            _ => {
                self.outlined();
                let v = self.outline.1.clone();
                let d = self.doc();
                let here = { let l = d.buf.line_of(d.main().h); v.iter().rposition(|o| o.0 <= l) };
                let h = self.cv.px(28.0);
                let y = self.roll(0, q, v.len() as i32 * h);
                for (i, (l, deep, name)) in v.iter().enumerate() {
                    let b = R::new(q.x, y + i as i32 * h, q.w, h);
                    if b.bottom() < q.y || b.y > q.bottom() { continue; }
                    let a = Act::Line(*l);
                    let hot = self.put(b.and(q), a.clone(), Role::Row, name);
                    self.row_back(b, here == Some(i), hot, t.second);
                    let mut x = b;
                    x.lead(self.cv.px(8.0 + *deep as f32 * 14.0));
                    let n = (l + 1).to_string();
                    let w = self.cv.width(CAPTION, &n) + self.cv.px(14.0);
                    let e = x.tail(w);
                    self.cv.text(CAPTION, R::new(e.x + self.cv.px(6.0), e.y, e.w, e.h), t.ink_faint, &n);
                    self.cv.text(if *deep == 0 { STRONG } else { BODY }, x, t.ink, name);
                    self.ringed(b, &a);
                }
                if v.is_empty() { self.cv.words(CAPTION, R::new(q.x + self.cv.px(4.0), q.y + self.cv.px(4.0), q.w - self.cv.px(8.0), q.h), t.ink_muted, 17.0, tr("No headings or functions in this file.")); }
            }
        }
        self.roll_bar(0);
        self.cv.unclip(old);
    }
    /// JSON as a tree: the mark opens a part, the name goes to it.
    fn draw_tree(&mut self, q: R) {
        let t = self.cv.th();
        self.treed();
        let v = self.tree.1.clone();
        let (p, h) = (self.doc().main().h, self.cv.px(24.0));
        let (mut rows, mut shut) = (vec![], usize::MAX);
        for (i, n) in v.iter().enumerate() { if n.deep > shut { continue; } shut = if n.more && !self.is_open(n) { n.deep } else { usize::MAX }; rows.push(i); }
        let here = rows.iter().rposition(|i| v[*i].at <= p);
        let y = self.roll(0, q, rows.len() as i32 * h);
        for (k, i) in rows.iter().enumerate() {
            let (n, b) = (&v[*i], R::new(q.x, y + k as i32 * h, q.w, h));
            if b.bottom() < q.y || b.y > q.bottom() { continue; }
            let (a, fold) = (Act::Spot(n.at), Act::Node(n.id));
            let hot = self.put(b.and(q), a.clone(), Role::Row, &format!("{}: {}", n.key, n.value));
            self.last().place = (0, 0, n.deep as i32 + 1);
            self.row_back(b, here == Some(k), hot, t.second);
            let mut x = b;
            x.lead(self.cv.px(2.0 + n.deep.min(12) as f32 * 14.0));
            let c = x.lead(self.cv.px(18.0));
            if n.more {
                let open = self.is_open(n);
                let on = self.put(c.and(q), fold.clone(), Role::Button, &if open { fill!("Close {name}", name = n.key) } else { fill!("Open {name}", name = n.key) });
                let z = self.cv.px(12.0);
                self.cv.icon(if open { path::DOWN } else { path::RIGHT }, c.x + (c.w - z) / 2, c.y + (h - z) / 2, z, if on { t.accent_ink } else { t.ink_muted });
                self.ringed(c, &fold);
            }
            x.tail(self.cv.px(6.0));
            let w = self.cv.text(BODY, x, if n.key.bytes().all(|c| c.is_ascii_digit()) { t.ink_muted } else { t.ink }, &n.key);
            x.lead(w + self.cv.px(8.0));
            if x.w > self.cv.px(16.0) { self.cv.text(CAPTION, x, if n.more || n.value.ends_with(" names") || n.value.ends_with(" items") { t.ink_faint } else { t.second }, &n.value); }
            self.ringed(b, &a);
        }
        if rows.is_empty() { let s = if self.doc().buf.len() > 8 << 20 { tr("This file is too big to show as a tree.") } else { tr("Nothing to show as a tree yet.") }; self.cv.words(CAPTION, R::new(q.x + self.cv.px(4.0), q.y + self.cv.px(4.0), q.w - self.cv.px(8.0), q.h), t.ink_muted, 17.0, s); }
    }
    /// A month. Days with a note have a line under them, days with a reminder a dot.
    fn draw_days(&mut self, mut q: R) {
        use crate::day;
        let t = self.cv.th();
        self.roll(0, q, 0);
        let today = day::today();
        let (y, m) = if self.month == 0 { let d = day::date(today); (d.0, d.1) } else { (self.month.div_euclid(12), self.month.rem_euclid(12) + 1) };
        let start = day::number(y, m, 1);
        let mut h = q.top(self.cv.px(30.0));
        let b = self.cv.px(28.0);
        for (icon, name, by) in [(path::RIGHT, tr("Next month"), 1), (path::LEFT, tr("Last month"), -1)] { let z = h.tail(b); self.icon_btn(z.mid(b, b), icon, 14.0, name, Act::Month(by), false, false); }
        if self.month != 0 { let w = self.button_w(tr("Today")); let z = h.tail(w); self.button(R::new(z.x, z.y + 1, z.w, b), tr("Today"), Act::Month(0), Ghost, false); }
        h.lead(self.cv.px(4.0));
        self.cv.text(STRONG, h, t.ink, &day::said(start, tr("MMMM yyyy||a date as Windows writes it: month and year")));
        let (w, first) = (q.w / 7, day::first());
        let high = w.min(self.cv.px(40.0));
        let mut n = q.top(self.cv.px(22.0));
        for k in 0..7 { let z = n.lead(w); self.cv.text_c(CAPTION, z, t.ink_muted, &day::said(4 + first + k, "ddd").chars().take(2).collect::<String>()); }
        let have: std::collections::HashSet<String> = self.notes.iter().map(|n| n.title.to_lowercase()).collect();
        let lead = (day::weekday(start) - first).rem_euclid(7);
        let open = self.doc().name.to_lowercase();
        let rows = (lead + day::length(y, m) + 6) / 7;
        for i in 0..day::length(y, m) {
            let (d, k) = (start + i, (i + lead) as i32);
            let z = R::new(q.x + k % 7 * w, q.y + k / 7 * high, w, high).inset(self.cv.px(1.0));
            let title = day::title(d);
            let note = have.contains(&title.to_lowercase());
            let due = self.due.iter().filter(|x| x.at.div_euclid(day::DAY) == d).count();
            let a = Act::Day(d);
            let hot = self.put(z, a.clone(), Role::Button, &title);
            self.last().help = [if d == today { tr("Today") } else { "" }, if note { tr("Has a note") } else { "" }, if due > 0 { tr("Has a reminder") } else { "" }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            let rad = self.cv.ch().r;
            if open == title.to_lowercase() { self.cv.round(z, rad, t.accent_soft); } else if hot { self.cv.round(z, rad, t.surface_raised); }
            if d == today { self.cv.ring(z, rad, t.accent, 1.5); }
            self.cv.text_c(if note || d == today { STRONG } else { BODY }, z, if d == today { t.accent_ink } else if note { t.ink } else { t.ink_muted }, &(i + 1).to_string());
            let n = self.cv.px(3.0);
            if note { self.cv.fill(R::new(z.x + z.w / 2 - n * 2, z.bottom() - n - 1, n * 4, self.cv.px(2.0)), t.second); }
            if due > 0 { self.cv.round(R::new(z.right() - n * 2, z.y + n, n + 1, n + 1), n as f32, t.warn); }
            self.ringed(z, &a);
        }
        q.top(rows as i32 * high + self.cv.px(10.0));
        // What comes next, under the month.
        let now = day::now();
        let v: Vec<day::Due> = day::coming(&self.due, now).into_iter().take(20).collect();
        if v.is_empty() { self.cv.words(CAPTION, R::new(q.x + self.cv.px(4.0), q.y, q.w - self.cv.px(8.0), q.h), t.ink_muted, 17.0, tr("Click a day to open its note. Right-click it to add a note, a task or a reminder. Write @tomorrow 9:00 in any note to be reminded.")); return; }
        for d in v {
            if q.h < self.cv.px(42.0) { break; }
            let b = q.top(self.cv.px(42.0));
            let l = self.notes.iter().find(|n| n.path == d.path).and_then(|n| n.scan.tasks.iter().find(|x| x.1 == d.line)).map_or(0, |x| x.0);
            let (a, text) = (Act::At(d.path.clone(), l), crate::day::without(&d.line));
            let hot = self.put(b, a.clone(), Role::Row, &text);
            let when = day::say(d.at, now);
            self.last().help = when.clone();
            self.row_back(b, false, hot, t.second);
            let mut x = b.inset(self.cv.px(5.0));
            let n = self.cv.px(24.0);
            let shut = x.tail(n).mid(n, n);
            x.tail(self.cv.px(4.0));
            let one = x.top(b.h / 2 - self.cv.px(5.0));
            self.cv.text(CAP_STRONG, one, t.second, &when);
            self.cv.text(BODY, x, t.ink, &text);
            self.ringed(b, &a);
            self.icon_btn(shut, path::CLOSE, 12.0, tr("Remove this reminder"), Act::Unremind(d.path.clone(), d.line.clone()), false, false);
        }
    }
    /// The list in the sidebar stands in for the tabs on top, as long as it can be seen.
    fn tabs_aside(&self) -> bool { self.set.tabs_side && self.set.panel == 3 && self.set.side && !self.calm && self.cv.w > self.cv.px(520.0) }
    fn row_back(&mut self, b: R, on: bool, hot: bool, c: u32) { let t = self.cv.th(); let rad = self.cv.ch().r; if on { self.cv.round(b, rad, t.surface_raised); let w = self.cv.px(3.0); self.cv.fill(R::new(b.x, b.y + self.cv.px(6.0), w, b.h - self.cv.px(12.0)), c); } else if hot { self.cv.round(b, rad, blend(t.surface_raised, t.surface, 150)); } }
    fn tree(&mut self, d: &Path, deep: usize, out: &mut Vec<(usize, PathBuf, bool)>) {
        out.push((deep, d.into(), true));
        if !self.open_dirs.contains(d) || out.len() > 5000 { return; }
        let v = self.dirs.entry(d.into()).or_insert_with(|| {
            let mut v: Vec<(bool, PathBuf)> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| Some((e.file_type().ok()?.is_dir(), e.path()))).collect();
            v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| crate::tools::natural(&a.1.to_string_lossy().to_lowercase(), &b.1.to_string_lossy().to_lowercase())));
            v
        }).clone();
        for (dir, p) in v { if dir { self.tree(&p, deep + 1, out); } else { out.push((deep + 1, p, false)); } }
    }
    fn draw_notices(&mut self, all: &mut R) {
        let t = self.cv.th();
        let id = self.doc().id;
        let v: Vec<(usize, bool, String, Vec<(&'static str, &'static str)>)> = self.notices.iter().filter(|n| n.doc == id || n.doc == 0).rev().take(2).map(|n| (n.n, n.warn, n.text.clone(), n.buttons.clone())).collect();
        for (n, warn, text, buttons) in v {
            let bw: i32 = buttons.iter().map(|b| self.button_w(b.0) + self.cv.px(4.0)).sum();
            let w = all.w - self.cv.px(40.0 + 34.0) - bw;
            let h = self.cv.words_h(BODY, w.max(self.cv.px(120.0)), 18.0, &text).max(self.cv.px(18.0)) + self.cv.px(18.0);
            let mut r = all.top(h);
            self.cv.fill(r, t.surface_raised);
            self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
            self.cv.fill(R::new(r.x, r.y, self.cv.px(3.0), r.h), if warn { t.warn } else { t.second });
            let i = r.lead(self.cv.px(40.0));
            let k = self.cv.px(16.0);
            self.cv.icon(if warn { path::WARN } else { path::INFO }, i.x + self.cv.px(14.0), r.y + self.cv.px(10.0), k, if warn { t.warn } else { t.second });
            let x = r.tail(self.cv.px(34.0));
            let s = self.cv.px(24.0);
            self.icon_btn(R::new(x.x, r.y + self.cv.px(6.0), s, s), path::CLOSE, 14.0, tr("Dismiss"), Act::Hush(n), false, false);
            for (label, cmd) in buttons.iter().rev() { let w = self.button_w(label); let b = r.tail(w + self.cv.px(4.0)); self.button(R::new(b.x, r.y + self.cv.px(5.0), w, self.cv.px(26.0)), label, Act::Do(cmd), Ghost, false); }
            self.cv.words(BODY, R::new(r.x, r.y + self.cv.px(9.0), r.w, r.h), t.ink, 18.0, &text);
            let mut node = Node::new(access::id((n, "notice")), Role::Text, text, r);
            node.press = false;
            self.nodes.push(node);
        }
    }
    fn draw_find(&mut self, pane: R) {
        let t = self.cv.th();
        let (row, gap) = (self.cv.px(28.0), self.cv.px(6.0));
        // Wider where a language needs it. Never by what was just found, or it would jump about.
        let said = [tr("No matches"), tr("Counting"), tr("Not a pattern")].map(|s| self.cv.width(CAPTION, s)).into_iter().max().unwrap_or(0).max(self.cv.px(70.0)) + self.cv.px(8.0);
        let below = if self.search.replace { self.cv.px(24.0 + 16.0 + 48.0) + 2 * gap + self.button_w(tr("Replace all")) + self.cv.px(44.0) + self.button_w(tr("Replace")) + self.cv.width(BODY, tr("Replace with")) } else { 0 };
        let w = (self.cv.px(440.0 - 78.0) + said).max(below).min(pane.w - self.cv.px(28.0));
        let rows = 2 + self.search.replace as i32;
        let b = R::new(pane.right() - w - self.cv.px(16.0), pane.y + self.cv.px(8.0), w, rows * (row + gap) + gap + self.cv.px(4.0));
        self.put(b, Act::No, Role::Text, "");
        let (rad, e) = (self.cv.ch().rm, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, e);
        let mut q = b.inset(self.cv.px(8.0));
        let mut r = q.top(row);
        let hits = self.search.hits.len();
        let m = self.doc().main().range();
        let at = self.search.hits.binary_search_by_key(&m.start, |r| r.start).ok().filter(|i| self.search.hits[*i] == m);
        let count = if self.query().is_empty() { String::new() } else if self.search.bad { tr("Not a pattern").into() } else if self.search.busy { tr("Counting").into() } else if hits == 0 { tr("No matches").into() } else { fill!("{n} of {all}||which match, such as: 3 of 12", n = at.map_or("–".into(), |a| (a + 1).to_string()), all = if hits >= crate::find::MOST { format!("{hits}+") } else { hits.to_string() }) };
        for (icon, name, act, dead) in [(path::CLOSE, tr("Close (Esc)"), "find-off", false), (path::DOWN, tr("Next (F3)"), "next", hits == 0), (path::UP, tr("Previous (Shift+F3)"), "prev", hits == 0)] { let x = r.tail(row); self.icon_btn(x.inset(1), icon, 15.0, name, Act::Do(act), false, dead); }
        let c = r.tail(said);
        self.cv.text_r(CAPTION, R::new(c.x, c.y, c.w - self.cv.px(4.0), c.h), if hits == 0 { t.warn } else { t.ink_muted }, &count);
        let o = self.search.opt;
        for (s, name, k, on) in [(".*", tr("Regular expression"), 2, o.regex), ("“ab”", tr("Whole word"), 1, o.word), ("Aa", tr("Match case"), 0, o.case)] { let x = r.tail(self.cv.px(if k == 1 { 34.0 } else { 28.0 })); self.text_btn(x.inset(1), s, name, Act::Opt(k), on); }
        let x = r.lead(self.cv.px(22.0));
        self.icon_btn(x.inset(0), if self.search.replace { path::DOWN } else { path::RIGHT }, 13.0, tr("Replace (Ctrl+H)"), Act::Do("with"), false, false);
        r.lead(self.cv.px(2.0));
        r.tail(self.cv.px(4.0));
        self.field(r, Focus::Find, tr("Find"), path::SEARCH);
        if self.search.replace {
            q.top(gap);
            let mut r = q.top(row);
            r.lead(self.cv.px(24.0));
            let label = if hits > 1 { fill!("Replace all {hits}", hits = hits) } else { tr("Replace all").into() };
            let w = self.button_w(&label);
            let x = r.tail(w);
            self.button(x, &label, Act::Do("swap-every"), Plain, hits == 0);
            r.tail(gap);
            let w = self.button_w(tr("Replace"));
            let x = r.tail(w);
            self.button(x, tr("Replace"), Act::Do("swap-one"), Plain, hits == 0);
            r.tail(gap);
            self.field(r, Focus::With, tr("Replace with"), path::REPLACE);
        }
        q.top(gap);
        let mut r = q.top(row);
        r.lead(self.cv.px(24.0));
        self.scopes(r);
    }
    fn scopes(&mut self, r: R) { let s = if self.every.on { self.every.scope + 1 } else { 0 }; self.seg(r, &[("", tr("This file"), Act::Scope(0), s == 0), ("", tr("Open tabs"), Act::Scope(1), s == 1), ("", tr("All notes"), Act::Scope(2), s == 2), ("", tr("Folder"), Act::Scope(3), s == 3)]); }
    fn draw_every(&mut self, pane: R) {
        let t = self.cv.th();
        self.cv.fill(pane, t.surface);
        self.put(pane, Act::No, Role::Text, "");
        let mut q = pane.inset(self.cv.px(20.0));
        let w = q.w.min(self.cv.px(900.0));
        q = R::new(q.x + (q.w - w) / 2, q.y, w, pane.bottom() - q.y);
        let (row, gap) = (self.cv.px(30.0), self.cv.px(8.0));
        let mut r = q.top(row);
        let x = r.tail(row);
        self.icon_btn(x.inset(1), path::CLOSE, 15.0, tr("Close (Esc)"), Act::Do("every-off"), false, false);
        self.cv.text(TITLE, r, t.ink, tr("Find everywhere"));
        q.top(gap);
        let mut r = q.top(row);
        let w = self.button_w(tr("Find"));
        let x = r.tail(w);
        self.button(x, tr("Find"), Act::Scope(self.every.scope + 1), Main, self.query().is_empty());
        r.tail(gap);
        let o = self.search.opt;
        for (s, name, k, on) in [(".*", tr("Regular expression"), 2, o.regex), ("“ab”", tr("Whole word"), 1, o.word), ("Aa", tr("Match case"), 0, o.case)] { let x = r.tail(self.cv.px(34.0)); self.text_btn(x.inset(1), s, name, Act::Opt(k), on); }
        r.tail(self.cv.px(4.0));
        self.field(r, Focus::Find, tr("Find"), path::SEARCH);
        q.top(gap);
        let mut r = q.top(row);
        let n: usize = self.every.hits.iter().map(|f| f.total).sum();
        let done = self.every.get.is_none() && self.every.asked == self.query();
        let label = count!("Replace {total} in {n} files", self.every.hits.len(), total = n);
        let w = self.button_w(&label);
        let x = r.tail(w);
        self.button(x, &label, Act::Do("swap-files"), Plain, n == 0 || !done || self.every.many);
        r.tail(gap);
        self.field(r, Focus::With, tr("Replace with"), path::REPLACE);
        q.top(gap);
        let mut r = q.top(row);
        if self.every.scope > 0 { let s = tr("Only files like *.rs"); let w = self.cv.width(BODY, s) + self.cv.px(18.0); let x = r.tail(self.cv.px(200.0).max(w).min(r.w / 3)); self.field(x, Focus::Mask, s, ""); r.tail(gap); }
        self.scopes(r);
        q.top(gap);
        let c = q.top(self.cv.px(24.0));
        let place = match self.every.scope { 0 => tr("Open tabs").to_string(), 1 => tr("Your notes").into(), _ => match &self.folders()[..] { [] => tr("A folder").into(), [f] => f.display().to_string(), v => count!("{n} folders", v.len()) } };
        let s = if self.search.bad { tr("This pattern is not finished").into() } else if self.every.asked.is_empty() { match self.every.scope { 0 => tr("Looks in open tabs. Unsaved text counts too.").into(), 1 => tr("Looks in your notes. Unsaved text counts too.").into(), _ => fill!("Looks in: {place}. Unsaved text counts too.", place = place) } } else if self.every.get.is_some() { fill!("Looking. {n} so far ({place})", place = place, n = n) } else if n == 0 { count!("“{asked}” was not found ({place}). {n} files read.", self.every.read, asked = self.every.asked, place = place) } else { crate::words::sentences(&[&if self.every.many { count!("{total} or more in {files} of {n} files.", self.every.read, total = n, files = self.every.hits.len()) } else { count!("{total} in {files} of {n} files.", self.every.read, total = n, files = self.every.hits.len()) }, tr("Enter opens one, the arrows choose.")]) };
        self.cv.text(CAPTION, c, t.ink_muted, &s);
        q.top(self.cv.px(4.0));
        // Only what is in sight is drawn, however long the list is.
        let h = self.cv.px(26.0);
        let total: usize = self.every.hits.iter().enumerate().map(|(i, f)| 1 + if self.every.shut.contains(&i) { 0 } else { f.hits.len() }).sum();
        let mut y = self.roll(1, q, total as i32 * h + self.cv.px(20.0));
        let old = self.cv.clip(q);
        let finder = self.search.finder.clone();
        let with = if self.fields[1].s.is_empty() { None } else { Some(self.fields[1].s.clone()) };
        let mut k = 0;
        for i in 0..self.every.hits.len() {
            let b = R::new(q.x, y, q.w - self.cv.px(14.0), h);
            y += h;
            let shut = self.every.shut.contains(&i);
            let f = &self.every.hits[i];
            let m = f.hits.len();
            if b.bottom() > q.y && b.y < q.bottom() {
                let tab = self.tab_of(&f.path);
                let name = tab.map_or(f.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), |t| self.tabs[t].d.name.clone());
                let dir = if f.path.starts_with("\\\\tab\\") { String::new() } else { f.path.parent().map_or(String::new(), |d| d.display().to_string()) };
                let total = f.total.to_string();
                let hot = self.put(b.and(q), Act::Found(i, usize::MAX), Role::Row, &count!("{name}, {n} matches", f.total, name = name));
                self.last().open = Some(!shut);
                let rad = self.cv.ch().r;
                if hot { self.cv.round(b, rad, t.surface_raised); }
                let mut x = b;
                let n = self.cv.px(12.0);
                let ic = x.lead(self.cv.px(22.0));
                self.cv.icon(if shut { path::RIGHT } else { path::DOWN }, ic.x + self.cv.px(4.0), b.y + (h - n) / 2, n, t.ink_muted);
                let e = x.tail(h);
                if hot { self.icon_btn(e.inset(self.cv.px(2.0)), path::CLOSE, 12.0, tr("Leave this file out"), Act::Drop(i), false, false); }
                let w = self.cv.width(CAP_STRONG, &total);
                let e = x.tail(w + self.cv.px(10.0));
                self.cv.text_r(CAP_STRONG, e, t.accent_ink, &total);
                let w = self.cv.text(STRONG, x, t.ink, &name);
                x.lead(w + self.cv.px(10.0));
                self.cv.text(CAPTION, x, t.ink_faint, &dir);
            }
            if shut { continue; }
            for j in 0..m {
                let b = R::new(q.x, y, q.w - self.cv.px(14.0), h);
                y += h;
                let here = k == self.every.sel;
                k += 1;
                if here && self.focus != Focus::Page { let s = &mut self.rolls[1]; if b.bottom() > q.bottom() && self.last_sel != self.every.sel { s.top += b.bottom() - q.bottom() + h; } else if b.y < q.y && self.last_sel != self.every.sel { s.top -= q.y - b.y + h; } }
                if b.bottom() <= q.y || b.y >= q.bottom() { continue; }
                let x = &self.every.hits[i].hits[j];
                let (line, text) = ((x.line + 1).to_string(), x.text.clone());
                let hot = self.put(b.and(q), Act::Found(i, j), Role::Row, &text);
                let rad = self.cv.ch().r;
                if here { self.cv.round(b, rad, t.surface_raised); self.cv.fill(R::new(b.x, b.y + 4, self.cv.px(3.0), b.h - 8), t.accent); } else if hot { self.cv.round(b, rad, blend(t.surface_raised, t.surface, 150)); }
                let mut x = b;
                let l = x.lead(self.cv.px(64.0));
                self.cv.text_r(SMALL_CODE, R::new(l.x, l.y, l.w - self.cv.px(10.0), l.h), t.ink_faint, &line);
                let v = finder.as_ref().map_or(vec![], |f| f.ranges(&text));
                let old = self.cv.clip(x);
                let put = |cv: &mut Canvas, x: &mut R, s: &str, back: Option<u32>, c: u32, cut: bool| { if s.is_empty() || x.w <= 0 { return; } let w = cv.width(SMALL_CODE, &s.replace(' ', "\u{a0}")); if let Some(b) = back { cv.round(R::new(x.x - 1, x.y + 4, w + 2, x.h - 8), 2.0, b); } cv.text(SMALL_CODE, *x, c, &s.replace(' ', "\u{a0}")); if cut { let y = x.y + x.h / 2; cv.fill(R::new(x.x, y, w, 1), c); } x.lead(w); };
                let mut a = 0;
                for r in v { put(&mut self.cv, &mut x, &text[a..r.start], None, t.ink_muted, false); put(&mut self.cv, &mut x, &text[r.clone()], Some(t.matched), t.ink, with.is_some()); if let (Some(w), Some(f)) = (&with, &finder) { let n = f.new_text(&text, &r, w); x.lead(self.cv.px(4.0)); put(&mut self.cv, &mut x, &n, Some(t.selection), t.ink, false); } a = r.end; }
                put(&mut self.cv, &mut x, &text[a..], None, t.ink_muted, false);
                self.cv.unclip(old);
            }
        }
        self.last_sel = self.every.sel;
        self.roll_bar(1);
        self.cv.unclip(old);
    }
    fn draw_status(&mut self, r: R) {
        let t = self.cv.th();
        self.cv.fill(r, t.surface);
        self.cv.fill(R::new(r.x, r.y, r.w, 1), t.line);
        let d = self.doc();
        let code = !d.is_note();
        let m = d.main();
        let saved = if d.shut { tr("Locked") } else if d.ro { tr("Read-only") } else if d.locked && (!d.hex || d.part) { tr("Shown only") } else if d.gone && d.disk.is_none() { tr("A new file") } else if d.path.is_none() { if d.buf.len() == 0 { "" } else if code { tr("Kept, not saved to a file") } else { tr("Saving||at the bottom, while a note is being written") } } else if d.dirty() { if code || !d.path.as_ref().is_some_and(|p| store::in_notes(p)) { tr("Kept, not saved to its file") } else { tr("Saving||at the bottom, while a note is being written") } } else { tr("Saved") };
        let l = d.buf.line_of(m.h);
        let sel: usize = d.sels.iter().map(|s| s.range().len()).sum();
        let place = if sel > 0 { let n = if sel < 1 << 20 { d.sels.iter().map(|s| d.buf.slice(s.range()).chars().filter(|c| *c != '\r').count()).sum() } else { sel }; if d.sels.len() > 1 { count!("{chars} selected, {n} carets", d.sels.len(), chars = n) } else { fill!("{n} selected||characters", n = n) } } else if d.sels.len() > 1 { count!("{n} carets", d.sels.len()) } else if code { let a = d.buf.line_start(l); let col = if m.h - a > 100_000 { m.h - a } else { d.buf.slice(a..m.h).chars().count() }; fill!("Ln {line}, Col {col}||line and column, short", line = l + 1, col = col + 1) } else { if self.counted.0 != (d.id, d.rev) { self.counted = ((d.id, d.rev), counted(&self.tabs[self.cur].d)); } self.counted.1.clone() };
        let d = self.doc();
        let hex = d.hex;
        let name = if hex { tr("Bytes") } else { crate::lang::name(d.lang) };
        let name = if d.detected { fill!("{name} (detected)", name = name) } else { name.to_string() };
        let indent = if d.spaces { count!("{n} spaces", d.tab) } else { fill!("Tabs, {tab} wide", tab = d.tab) };
        let (eol, enc, over, warn) = (d.eol.name(), d.enc.name(), d.over, code && (saved == tr("Kept, not saved to a file") || saved == tr("Kept, not saved to its file")));
        let said = self.said.as_ref().filter(|s| s.1.elapsed().as_secs() < 5).map(|s| s.0.clone());
        let mut q = R::new(r.x + self.cv.px(6.0), r.y + 1, r.w - self.cv.px(12.0), r.h - 1);
        let mut right: Vec<(String, &'static str, &'static str)> = vec![(format!("{}%", (self.zoom * 100.0).round()), "normal", tr("Back to 100%"))];
        if !hex { right.push((enc.into(), "enc", tr("Change the encoding"))); }
        if code && !hex && q.w > self.cv.px(560.0) { right.push((eol.into(), "eol", tr("Change the line endings"))); right.push((indent, "tabs", tr("Change the indent"))); }
        right.push((place, "line", tr("Go to line")));
        if let Some((k, n)) = self.column() { right.push((if n.is_empty() { fill!("Column {n}", n = k + 1) } else { fill!("Column {n}: {name}", n = k + 1, name = n) }, "sheet-menu", tr("What can be done with this column"))); }
        for (s, cmd, tip) in right { let w = self.cv.width(CAPTION, &s) + self.cv.px(16.0); let b = q.tail(w); let a = Act::Do(cmd); let hot = self.put(b, a.clone(), Role::Button, &format!("{tip}: {s}")); if hot { self.cv.fill(b, t.surface_raised); self.tips.push((b, tip.into())); } self.cv.text_c(CAPTION, b, t.ink_muted, &s); self.ringed(b, &a); }
        if over { let w = self.cv.width(CAP_STRONG, tr("Overtype")) + self.cv.px(16.0); let b = q.tail(w); self.put(b, Act::Do("overtype"), Role::Button, tr("Overtype is on. Turn it off")); self.cv.text_c(CAP_STRONG, b, t.warn, tr("Overtype")); }
        if self.recording { let w = self.cv.width(CAP_STRONG, tr("Recording")) + self.cv.px(16.0); let b = q.tail(w); self.put(b, Act::Do("record"), Role::Button, tr("Stop recording")); self.cv.text_c(CAP_STRONG, b, t.accent_ink, tr("Recording")); }
        let w = self.cv.width(CAPTION, &name) + self.cv.px(16.0);
        let b = q.lead(w);
        let a = Act::Do("lang");
        let hot = self.put(b, a.clone(), Role::Button, &fill!("Change the language: {name}", name = name));
        if hot { self.cv.fill(b, t.surface_raised); self.tips.push((b, tr("Change the language").into())); }
        self.cv.text_c(CAPTION, b, t.ink_muted, &name);
        self.ringed(b, &a);
        q.lead(self.cv.px(8.0));
        match said { Some(s) => { self.cv.text(CAP_STRONG, q, t.ink, &s); } None => { self.cv.text(CAPTION, q, if warn { t.warn } else { t.ink_faint }, saved); } }
    }

    // ---- what lies on top ----

    pub fn cover(&mut self, dim: bool) { let r = self.cv.full(); if dim { let (c, a) = self.cv.ch().scrim; self.cv.tint(r, c, a); } self.layer = self.hits.len(); self.nodes.clear(); self.put(r, Act::Away, Role::Text, ""); self.tips.clear(); }
    fn draw_menu(&mut self) {
        let Over::Menu { x, y, rows, sel, name } = std::mem::replace(&mut self.over, Over::None) else { return };
        self.cover(false);
        let t = self.cv.th();
        let (h, pad) = (self.cv.px(28.0), self.cv.px(6.0));
        let w = rows.iter().map(|r| self.cv.width(BODY, &r.title) + self.cv.width(KEY, &r.key)).max().unwrap_or(0) + self.cv.px(76.0);
        let w = w.max(self.cv.px(if name == "main" { 220.0 } else { 264.0 }));
        let sub = MENUS.contains(&name);
        let tall = rows.len() as i32 * h + rows.iter().filter(|r| r.line).count() as i32 * self.cv.px(9.0) + 2 * pad + if sub { h + self.cv.px(5.0) } else { 0 };
        let m = self.cv.px(6.0);
        let mut b = R::new(x.min(self.cv.w - w - m).max(m), y, w, tall);
        if b.bottom() > self.cv.h - m { b.y = (self.cv.h - m - tall).max(m); }
        // Too long for a small window: closer together.
        let h = if tall > self.cv.h - 2 * m { b.h = self.cv.h - 2 * m; ((b.h - 2 * pad - rows.iter().filter(|r| r.line).count() as i32 * self.cv.px(9.0)) / (rows.len() as i32 + sub as i32)).max(self.cv.px(17.0)) } else { h };
        let (rad, e) = (self.cv.ch().rm, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, e);
        self.put(b, Act::No, Role::Menu, if sub { tr(name) } else { name });
        let mut q = b.inset(pad);
        let r = self.cv.ch().r;
        if sub {
            let c = q.top(h);
            let hot = self.put(c, Act::Menu("main"), Role::Item, tr("Back"));
            if hot { self.cv.round(c, r, t.line_current); }
            let n = self.cv.px(14.0);
            self.cv.icon(path::LEFT, c.x + self.cv.px(6.0), c.y + (h - n) / 2, n, t.ink_muted);
            self.cv.text(STRONG, R::new(c.x + self.cv.px(28.0), c.y, c.w - self.cv.px(28.0), c.h), t.ink, tr(name));
            q.top(self.cv.px(5.0));
            self.cv.fill(R::new(q.x, q.y - self.cv.px(3.0), q.w, 1), t.line);
        }
        for (i, row) in rows.iter().enumerate() {
            if row.line { let l = q.top(self.cv.px(9.0)); self.cv.fill(R::new(l.x, l.y + l.h / 2, l.w, 1), t.line); }
            let mut c = q.top(h);
            if row.dead { self.hits.push((c, Act::No)); } else { self.put(c, Act::Pick(i), Role::Item, &row.title); self.last().chosen = Some(sel == Some(i)); }
            if sel == Some(i) { self.cv.round(c, r, t.accent_soft); }
            let ink = if row.dead { t.ink_faint } else { t.ink };
            let k = c.lead(self.cv.px(28.0));
            if row.on { let n = self.cv.px(14.0); self.cv.icon(path::CHECK, k.x + self.cv.px(6.0), c.y + (h - n) / 2, n, t.accent_ink); }
            // The colour itself, with its line under it.
            if let Act::Mark(m) = row.act { let n = self.cv.px(14.0); let (a, b) = crate::theme::marker(t, m); let z = R::new(k.x + self.cv.px(6.0), c.y + (h - n) / 2, n, n); self.cv.boxed(z, 3.0, a, b, 1.5); }
            c.tail(self.cv.px(8.0));
            if row.key == "›" { let n = self.cv.px(14.0); let z = c.tail(n); self.cv.icon(path::RIGHT, z.x, c.y + (h - n) / 2, n, t.ink_muted); } else { self.cv.text_r(KEY, c, t.ink_faint, &row.key); }
            self.cv.text(BODY, c, ink, &row.title);
        }
        self.over = Over::Menu { x, y, rows, sel, name };
    }
    fn draw_pal(&mut self) {
        self.secret = self.masked();
        let Over::Pal { kind, rows, sel } = std::mem::replace(&mut self.over, Over::None) else { return };
        self.cover(true);
        let t = self.cv.th();
        let w = self.cv.px(560.0).min(self.cv.w - self.cv.px(24.0));
        let (h, pad) = (self.cv.px(34.0), self.cv.px(8.0));
        let room = ((self.cv.h - self.cv.px(150.0)) / h).clamp(2, 10);
        let n = (rows.len() as i32).clamp(1, room);
        let b = R::new((self.cv.w - w) / 2, self.cv.px(64.0).min(self.cv.h / 8), w, self.cv.px(38.0) + n * h + 3 * pad);
        let (rad, e) = (self.cv.ch().rl, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface, t.line_strong, e);
        self.put(b, Act::No, Role::Dialog, tr("Go to anything"));
        let mut q = b.inset(pad);
        let f = q.top(self.cv.px(38.0));
        let hint = match kind { Pal::When => tr("When? Such as: 5 min, 1h30, 18:30 or every monday 9:00"), Pal::Day(_, 0) => tr("A quick note for this day"), Pal::Day(_, 1) => tr("What is there to do?"), Pal::Day(..) => tr("What, and when? Such as: Dentist 14:30"), Pal::Go => tr("Open a note or file, or type > for commands"), Pal::Lang => tr("Choose a language"), Pal::Enc => tr("Save in which encoding?"), Pal::EncOpen => tr("Read again in which encoding?"), Pal::Eol => tr("Line endings"), Pal::Indent => tr("Indent||the heading of a list: spaces or tabs"), Pal::Theme => tr("Choose a theme"), Pal::Speak => tr("Which language should Zakki speak?"), Pal::Clips => tr("Paste something copied earlier"), Pal::Links => tr("Notes that link here"), Pal::Compare => tr("Compare this text with what?"), Pal::Run => tr("Run a command on this file"), Pal::Macros => tr("Play a macro"), Pal::MacroDrop => tr("Delete a macro"), Pal::MacroName => tr("A name for the macro"), Pal::LangName => tr("A name for the language"), Pal::Column => tr("Text or numbers for this column"), Pal::Chars => tr("Find a character by name or code"), Pal::Color => tr("A colour for this tab"), Pal::SetName => tr("A name for this set of tabs"), Pal::Sets(0) => tr("Open which tabs?"), Pal::Sets(1) => tr("Open which tabs instead of these?"), Pal::Sets(_) => tr("Delete which set? Its files stay"), Pal::Folders => tr("Take which folder off the list?"), Pal::Tags => tr("Notes with which tag?"), Pal::Past => tr("How it was. Pick one to see it beside your text."), Pal::Drafts => tr("Recovered drafts. Open a copy"), Pal::Lost => tr("Bring which note back?"), Pal::Snips => tr("Insert which snippet?"), Pal::Regex => tr("Write a pattern, such as \\d+"), Pal::Templates => tr("A new note from which template?"), Pal::TemplateName => tr("A name for the template"), Pal::Rename => tr("A new name"), Pal::Lock(false) => tr("A password for this note"), Pal::Lock(true) => tr("The same password once more"), Pal::Unlock => tr("The password of this note") };
        self.put(f, Act::Field(Focus::Pal), Role::Edit, hint);
        let v = self.fields[Focus::Pal as usize].s.clone();
        let secret = self.secret;
        let l = self.last();
        (l.value, l.secret) = (Some(if secret { String::new() } else { v.clone() }), secret);
        let r = self.cv.ch().r;
        self.cv.boxed(f, r, t.surface_sunken, t.focus, 1.5);
        let x = f.inset(self.cv.px(3.0));
        let x = R::new(x.x + self.cv.px(8.0), x.y, x.w - self.cv.px(16.0), x.h);
        self.field_at[Focus::Pal as usize] = x;
        self.field_text(x, Focus::Pal, FIELD, hint);
        q.top(pad);
        let y = self.roll(3, q, rows.len() as i32 * h);
        let old = self.cv.clip(q);
        for (i, row) in rows.iter().enumerate() {
            let c = R::new(q.x, y + i as i32 * h, q.w, h);
            if c.bottom() <= q.y || c.y >= q.bottom() { continue; }
            let hot = self.put(c.and(q), Act::Pick(i), Role::Row, &row.title);
            { let l = self.last(); l.chosen = Some(i == sel); l.help = row.note.clone(); l.place = (i as i32 + 1, rows.len() as i32, 0); }
            if i == sel { self.cv.round(c, r, t.accent_soft); } else if hot { self.cv.round(c, r, t.surface_raised); }
            let mut x = c;
            x.lead(self.cv.px(10.0));
            x.tail(self.cv.px(14.0));
            if !row.icon.is_empty() { let n = self.cv.px(16.0); let z = x.lead(n + self.cv.px(10.0)); self.cv.icon(row.icon, z.x, c.y + (h - n) / 2, n, if i == sel { t.accent_ink } else { t.ink_faint }); }
            if !row.key.is_empty() { let w = self.cv.width(KEY, &row.key) + self.cv.px(12.0); let k = x.tail(w); let k = k.mid(k.w, self.cv.px(20.0)); self.cv.boxed(k, 4.0, t.surface_raised, t.line, 1.0); self.cv.text_c(KEY, k, t.ink_muted, &row.key); x.tail(self.cv.px(8.0)); }
            let w = self.cv.text(BODY, x, t.ink, &row.title);
            x.lead(w + self.cv.px(10.0));
            if x.w > self.cv.px(30.0) { self.cv.text(CAPTION, x, t.ink_faint, &row.note); }
        }
        if rows.is_empty() { let s = if v.is_empty() { tr("Nothing here yet").into() } else { fill!("Nothing matches “{text}”", text = v.trim_start_matches(['>', '@'])) }; self.cv.text(BODY, R::new(q.x + pad, q.y, q.w - pad, h), t.ink_muted, &s); }
        self.roll_bar(3);
        self.cv.unclip(old);
        self.over = Over::Pal { kind, rows, sel };
    }
    /// Zakki's sign: 記 in a square of manuscript paper.
    /// Zakki's icon, the pocket notebook.
    pub fn tile(&mut self, r: R) { crate::mark::draw(&mut self.cv, r); }
    fn draw_offer(&mut self, pane: R) {
        let Some(rel) = self.release.clone() else { return };
        let t = self.cv.th();
        let (w, pad) = (self.cv.px(340.0).min(pane.w - 20), self.cv.px(14.0));
        let news: Vec<String> = rel.news.iter().take(3).cloned().collect();
        let s = match (&self.up, self.set.by_itself) { (Up::Getting(p), _) if self.eager => fill!("Getting it: {p}%", p = p), (_, true) => tr("Later installs it when Zakki closes.").into(), _ => fill!("The download is {size}.", size = size(rel.size)) };
        let head = (self.cv.words_h(CAPTION, w - 2 * pad - self.cv.px(48.0), 17.0, &s) + self.cv.px(20.0)).max(self.cv.px(40.0));
        let mut tall = head + self.cv.px(14.0 + 30.0) + 2 * pad;
        for n in &news { tall += self.cv.words_h(BODY, w - 2 * pad - self.cv.px(14.0), 18.0, n) + self.cv.px(4.0); }
        let m = self.cv.px(16.0);
        let b = R::new(pane.right() - w - m, pane.bottom() - tall - m, w, tall);
        let (rad, e) = (self.cv.ch().rl, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong, e);
        self.put(b, Act::No, Role::Dialog, tr("Update available"));
        let mut q = b.inset(pad);
        let mut h = q.top(head);
        let k = h.lead(self.cv.px(36.0));
        self.tile(R::new(k.x, k.y, k.w, k.w));
        h.lead(self.cv.px(12.0));
        let one = h.top(self.cv.px(20.0));
        self.cv.text(TITLE, one, t.ink, &fill!("Zakki {version} is out", version = rel.version));
        self.cv.words(CAPTION, h, t.ink_muted, 17.0, &s);
        q.top(self.cv.px(4.0));
        for n in &news { let d = self.cv.px(4.0); self.cv.fill(R::new(q.x + 2, q.y + self.cv.px(8.0), d, d), t.accent); let u = self.cv.words(BODY, R::new(q.x + self.cv.px(14.0), q.y, q.w - self.cv.px(14.0), q.h), t.ink, 18.0, n); q.top(u + self.cv.px(4.0)); }
        let mut r = q.foot(self.cv.px(30.0));
        let w = self.button_w(tr("Update now"));
        let x = r.tail(w);
        self.button(x, tr("Update now"), Act::Do("update-now"), Main, self.eager);
        r.tail(self.cv.px(8.0));
        let w = self.button_w(tr("Later"));
        let x = r.tail(w);
        self.button(x, tr("Later"), Act::Do("later"), Plain, false);
    }
    /// A switch with its words. Returns the height used.
    fn toggle(&mut self, q: &mut R, label: &str, about: &str, act: Act, on: bool, dead: bool) {
        let t = self.cv.th();
        let w = q.w - self.cv.px(64.0);
        let h = self.cv.px(20.0) + if about.is_empty() { 0 } else { self.cv.words_h(CAPTION, w, 17.0, about) } + self.cv.px(20.0);
        let r = q.top(h);
        self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
        if dead { self.told_dead(r, &act, Role::Switch, label); } else { self.put(r, act.clone(), Role::Switch, label); }
        let l = self.last();
        (l.on, l.help) = (Some(on), about.into());
        let (x, y) = (r.x, r.y + self.cv.px(10.0));
        self.cv.text(STRONG, R::new(x, y, w, self.cv.px(20.0)), if dead { t.ink_faint } else { t.ink }, label);
        if !about.is_empty() { self.cv.words(CAPTION, R::new(x, y + self.cv.px(20.0), w, h), t.ink_muted, 17.0, about); }
        let s = R::new(r.right() - self.cv.px(40.0), r.y + (h - self.cv.px(22.0)) / 2, self.cv.px(40.0), self.cv.px(22.0));
        let rad = if self.cv.ch().r == 0.0 { 0.0 } else { 11.0 };
        self.cv.boxed(s, rad, if on && !dead { t.accent } else { t.surface_sunken }, if on && !dead { t.accent } else { t.line_strong }, 1.5);
        let n = self.cv.px(14.0);
        self.cv.round(R::new(if on { s.right() - n - self.cv.px(4.0) } else { s.x + self.cv.px(4.0) }, s.y + self.cv.px(4.0), n, n), rad, if dead { t.line_strong } else if on { t.on_accent } else { t.ink_muted });
        self.ringed(s.inset(-2), &act);
    }
    fn line_set(&mut self, q: &mut R, label: &str) -> R { let t = self.cv.th(); let r = q.top(self.cv.px(50.0)); self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line); self.cv.text(STRONG, r, t.ink, label); self.spoken(r, Role::Text, label); r }
    fn draw_settings(&mut self) {
        self.cover(true);
        let t = self.cv.th();
        let m = self.cv.px(24.0);
        let (w, h) = (self.cv.px(830.0).min(self.cv.w - m), self.cv.px(560.0).min(self.cv.h - m));
        let b = self.cv.full().mid(w, h);
        let (rad, e) = (self.cv.ch().rl, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface, t.line_strong, e);
        self.put(b, Act::No, Role::Dialog, tr("Settings"));
        let mut q = b.inset(self.cv.px(14.0));
        let mut nav = q.lead(self.cv.px(if w < self.cv.px(620.0) { 44.0 } else { 168.0 }));
        let small = nav.w < self.cv.px(100.0);
        let c = nav.top(self.cv.px(32.0));
        if !small { self.cv.text(TITLE, R::new(c.x + self.cv.px(8.0), c.y, c.w, c.h), t.ink, tr("Settings")); }
        nav.top(self.cv.px(8.0));
        nav.tail(self.cv.px(10.0));
        // In the lowest window they move closer together.
        let row = self.cv.px(32.0).min(nav.h / 6);
        for (i, (name, icon)) in [(tr("Appearance"), path::PALETTE), (tr("Typing"), path::TEXT), (tr("Windows"), path::MAX), (tr("Updates"), path::UPDATE), (tr("Keys"), path::KEYS), (tr("Problems"), path::WARN)].into_iter().enumerate() {
            let r = nav.top(row);
            let on = self.chapter as usize == i;
            let a = Act::Chapter(i as u8);
            let hot = self.put(r, a.clone(), Role::Tab, name);
            self.last().chosen = Some(on);
            self.row_back(r, on, hot, t.accent);
            let n = self.cv.px(16.0);
            self.cv.icon(icon, r.x + self.cv.px(10.0), r.y + (r.h - n) / 2, n, if on { t.accent_ink } else { t.ink_muted });
            if !small { self.cv.text(if on { STRONG } else { BODY }, R::new(r.x + self.cv.px(36.0), r.y, r.w, r.h), if on { t.ink } else { t.ink_muted }, name); }
            if i == 3 && matches!(self.up, Up::Out | Up::Ready(_)) { let n = self.cv.px(8.0); self.cv.round(R::new(r.right() - n - self.cv.px(10.0), r.y + (r.h - n) / 2, n, n), n as f32, t.accent); }
            self.ringed(r, &a);
        }
        self.cv.fill(R::new(q.x, b.y + 1, 1, b.h - 2), t.line);
        q.lead(self.cv.px(18.0));
        let mut top = q.top(self.cv.px(32.0));
        let x = top.tail(self.cv.px(30.0));
        self.icon_btn(x.mid(x.w, x.w), path::CLOSE, 15.0, tr("Close (Esc)"), Act::Away, false, false);
        let title = [tr("Appearance"), tr("Typing"), tr("Windows"), tr("Updates"), tr("Keys"), tr("Problems")][self.chapter as usize];
        self.cv.text(TITLE, top, t.ink, title);
        self.spoken(top, Role::Heading, title);
        q.top(self.cv.px(6.0));
        if self.chapter == 5 {
            if self.problems.is_none() { self.problems = Some(trouble::page()); }
            // Below the part that scrolls, so it is seen from wherever the button was.
            if let Some((s, fine)) = self.problem_said() {
                let h = self.cv.words_h(CAP_STRONG, q.w, 17.0, s);
                let f = q.foot(h + self.cv.px(10.0));
                self.cv.fill(R::new(f.x, f.y, f.w, 1), t.line);
                self.cv.words(CAP_STRONG, R::new(f.x, f.bottom() - h, f.w, h), if fine { t.ink } else { t.danger }, 17.0, s);
            }
        }
        let y = self.roll(2, q, self.rolls[2].all);
        let old = self.cv.clip(q);
        let (at, words) = (self.hits.len(), self.nodes.len());
        let mut r = R::new(q.x, y, q.w - self.cv.px(14.0), 1 << 20);
        match self.chapter { 0 => self.set_look(&mut r), 1 => self.set_typing(&mut r), 2 => self.set_windows(&mut r), 3 => self.set_updates(&mut r), 5 => self.set_problems(&mut r, q), _ => self.set_keys(&mut r, q) }
        self.rolls[2].all = r.y - y + self.cv.px(10.0);
        // What is scrolled out of sight cannot be clicked.
        for h in &mut self.hits[at..] { h.0 = h.0.and(q); }
        for n in &mut self.nodes[words..] { if matches!(n.role, Role::Text | Role::Heading | Role::Group) { n.r = n.r.and(q); } }
        self.cv.unclip(old);
        self.roll(2, q, self.rolls[2].all);
        self.roll_bar(2);
    }
    fn set_look(&mut self, q: &mut R) {
        let t = self.cv.th();
        let gap = self.cv.px(10.0);
        let n = if q.w > self.cv.px(480.0) { 4 } else { 2 };
        let w = (q.w - (n - 1) * gap) / n;
        let h = self.cv.px(112.0);
        let many = theme::count();
        let at = self.nodes.len();
        for i in 0..many {
            let (th, ch) = theme::of(i);
            let r = R::new(q.x + (i as i32 % n) * (w + gap), q.y + (i as i32 / n) * (h + gap) + self.cv.px(3.0), w, h);
            let a = Act::Theme(i);
            let hot = self.put(r, a.clone(), Role::Choice, tr(th.name));
            let on = i == self.set.theme;
            let l = self.last();
            (l.chosen, l.help) = (Some(on), tr(ch.line).into());
            self.cv.boxed(r, ch.rm, th.page, if hot { t.line_strong } else { th.line }, 1.0);
            let mut x = r.inset(self.cv.px(10.0));
            let k = Font { px: 26.0, ..DISPLAY };
            self.cv.text_r(k, R::new(x.x, x.y, x.w, self.cv.px(34.0)), th.accent_ink, ch.kanji);
            let one = x.top(self.cv.px(22.0));
            let two = x.top(self.cv.px(14.0));
            self.cv.text_or_two(STRONG, R::new(one.x, one.y, one.w - self.cv.px(30.0), one.h + two.h), one.h, th.ink, 17.0, tr(th.name));
            let mut c = x.top(self.cv.px(18.0));
            for (s, col) in [("let\u{a0}", th.syn_keyword), ("idea\u{a0}=\u{a0}", th.ink), ("\"tea\"", th.syn_string)] { let w = self.cv.text(SMALL_CODE, c, col, s); c.lead(w); }
            x.top(self.cv.px(6.0));
            self.cv.text_or_two(CAPTION, x, x.h, th.ink_muted, 15.0, tr(ch.line));
            if i == self.set.theme { self.cv.ring(r.inset(-self.cv.px(2.0)), ch.rm + 2.0, t.accent, 2.0); }
            self.ringed(r.inset(-self.cv.px(3.0)), &a);
        }
        let all = q.top(((many as i32 + n - 1) / n) * (h + gap) + self.cv.px(6.0));
        self.grouped(at, all, tr("Change the theme"));
        // Whoever chose a language they can't read still finds this row by its English name.
        let label = if words::lang() == Lang::En { tr("Language").to_string() } else { format!("{} (Language)", tr("Language")) };
        let now = self.set.lang.map_or(tr("Same as Windows"), Lang::name);
        self.offer_line(q, &label, now, &[(tr("Change||button: another language"), "speak")]);
        self.offer_line(q, tr("Your own theme"), tr("A few colours in a text file. They change as you type."), &[(if many > theme::OWN { tr("Change it") } else { tr("Make one") }, "my-theme")]);
        let f = self.set.follow;
        self.toggle(q, tr("Go along with light and dark in Windows"), tr("With one theme for each. Choose a theme while Windows is light, and another while it is dark."), Act::Set("follow"), f, false);
        let r = self.line_set(q, tr("Note paper"));
        let p = self.set.paper;
        let (w, h) = (self.cv.px(220.0), self.cv.px(28.0));
        let at = self.nodes.len();
        self.seg(R::new(r.right() - w, r.y + (r.h - h) / 2, w, h), &[("", tr("Plain"), Act::Paper(0), p == Paper::Plain), ("", tr("Ruled"), Act::Paper(1), p == Paper::Ruled), ("", tr("Grid"), Act::Paper(2), p == Paper::Grid)]);
        self.grouped(at, r, tr("Note paper"));
        for (label, note, v) in [(tr("Size of text in notes"), true, self.set.note_size), (tr("Size of code"), false, self.set.size)] {
            let mut r = self.line_set(q, label);
            let b = self.cv.px(28.0);
            // Each button is there twice, so it says of what, and how big that is now.
            let of = |a: &mut App, s: &str| { let l = a.last(); (l.name, l.help) = (format!("{label}: {s}"), format!("{v}")); };
            let x = r.tail(b);
            self.icon_btn(x.mid(b, b), path::PLUS, 14.0, tr("Bigger"), Act::Size(note, 1), false, false);
            of(self, tr("Bigger"));
            let x = r.tail(self.cv.px(36.0));
            self.cv.text_c(STRONG, x, t.ink, &format!("{v}"));
            let x = r.tail(b);
            self.icon_btn(x.mid(b, b), path::MIN, 14.0, tr("Smaller"), Act::Size(note, -1), false, false);
            of(self, tr("Smaller"));
        }
        let s = self.set.clone();
        self.toggle(q, tr("Bar with bold, lists and more"), tr("Above notes and text files."), Act::Set("bar"), s.bar, false);
        self.toggle(q, tr("Colour bold and italic words in notes"), tr("In colours of the theme. Code and crossed-out words have their own too."), Act::Set("tint"), s.tint, false);
        self.toggle(q, tr("Show what a link leads to"), tr("While the mouse rests on it: the first lines of a note, or where an address really goes. Nothing is opened or downloaded."), Act::Set("peek"), s.peek, false);
        self.toggle(q, tr("Keep the line you write in the middle"), tr("Like a typewriter: the page moves, and your eyes stay where they are."), Act::Set("middle"), s.middle, false);
        self.toggle(q, tr("Open text files like notes"), tr("For .txt files: long lines go on below, and there are no line numbers. One that holds code or a log still opens as code. A right click changes a single file."), Act::Set("soft"), s.soft, false);
        self.toggle(q, tr("Word wrap"), tr("Long lines of code go on below. Notes always do."), Act::Set("wrap"), s.wrap, false);
        self.toggle(q, tr("Line numbers"), "", Act::Set("numbers"), s.numbers, false);
        self.toggle(q, tr("Document map"), tr("A small picture of the whole file beside it."), Act::Set("map"), s.map, false);
        self.toggle(q, tr("Line up the columns of CSV files"), tr("Only on screen. Nothing in the file changes."), Act::Set("sheet"), s.sheet, false);
        self.toggle(q, tr("Show colours beside their codes"), tr("A small box before codes such as #ff6655."), Act::Set("swatch"), s.swatch, false);
        self.toggle(q, tr("Mark what changed since the last commit"), tr("For files in a Git repository. Off: only since the last save."), Act::Set("git"), s.git, false);
        self.toggle(q, tr("Tabs at the side"), tr("A list in the sidebar takes the place of the tabs on top."), Act::Set("tabs_side"), s.tabs_side, false);
    }
    fn set_typing(&mut self, q: &mut R) {
        let s = self.set.clone();
        self.toggle(q, tr("Insert key turns on overtype"), tr("Off: typing always moves text along and never replaces it."), Act::Set("insert"), s.insert, false);
        self.toggle(q, tr("Ask before closing something that is not saved"), tr("Tabs, and Zakki itself. Notes save themselves, so they never ask."), Act::Set("ask"), s.ask, false);
        self.toggle(q, tr("Remove broken characters when pasting"), tr("The kind that cannot be shown and upset other editors. A notice says how many."), Act::Set("tidy"), s.tidy, false);
        self.toggle(q, tr("Ask before pasting a password into a note"), tr("Notes are plain files that any program can read. Paste twice to put it in. Locked notes never ask."), Act::Set("warn"), s.warn, false);
        self.toggle(q, tr("Colour a new note as code when it is code"), tr("A button beside the notice turns it back."), Act::Set("detect"), s.detect, false);
        self.toggle(q, tr("Offer to finish words"), tr("In code, and for links between notes. Only Tab takes one, and Enter stays Enter. A snippet takes the place of its short word."), Act::Set("words"), s.words, false);
        self.toggle(q, tr("Offer the answer to a sum"), tr("After 12*4= in notes and plain text. Only Tab takes it."), Act::Set("sums"), s.sums, false);
        self.toggle(q, tr("Close brackets and quotes"), tr("In code, typing ( also writes the closing one. With words selected, brackets and quotes go around them."), Act::Set("pairs"), s.pairs, false);
        self.toggle(q, tr("Show what a function expects"), tr("Above the line, while you write in its brackets."), Act::Set("hints"), s.hints, false);
        self.toggle(q, tr("Check the spelling in notes"), tr("With the languages that Windows has. It only underlines. A right click shows other words."), Act::Set("spell"), s.spell, false);
        self.toggle(q, tr("Show spaces and line endings"), "", Act::Set("marks"), s.marks, false);
    }
    fn set_windows(&mut self, q: &mut R) {
        let s = self.set.clone();
        self.offer_line(q, tr("Open text files with Zakki"), tr("Windows lets only you choose this, in its own settings."), &[(tr("Open Windows Settings"), "default-apps")]);
        if self.notepad { self.offer_line(q, tr("An older Zakki took Notepad's place"), tr("Antivirus programs object to that. Asks for an administrator once."), &[(tr("Give it back"), "notepad-back")]); }
        if let Some(l) = self.menu_line {
            let others = l == crate::setup::Line::ByOthers;
            let about = if others { tr("It is hidden already, but not by Zakki.") } else { tr("“Edit in Zakki” shows only in the long menu: hold Shift and right-click. Turning this off, or removing Zakki, brings Notepad's line back.") };
            self.toggle(q, tr("Hide Notepad's line in the right-click menu"), about, Act::Set("notepad-line"), l == crate::setup::Line::Hidden, others);
        }
        self.toggle(q, &fill!("Quick note with {keys}", keys = crate::words::keys(crate::quick::keys())), tr("Opens a small note over any app. A tiny helper waits for the keys."), Act::Set("quick"), s.quick, false);
        self.toggle(q, tr("Bring back every tab"), tr("Off: only tabs with text that is in no file come back."), Act::Set("back"), s.back, false);
        self.toggle(q, tr("Keep earlier versions of files"), tr("For 90 days, only on this PC, also of deleted notes. Locked notes and files for keys or passwords are left out."), Act::Set("past"), s.past, false);
        let p = os::notes().display().to_string();
        self.offer_line(q, tr("Your notes"), &p, &[(tr("Move them"), "notes-place"), (tr("Show the folder"), "notes-folder")]);
        let last = match crate::day::today() - s.backed { _ if s.backed == 0 => tr("No backup yet").to_string(), 0 => tr("Last backup: today").into(), 1 => tr("Last backup: yesterday").into(), n => count!("Last backup: {n} days ago", n.max(0) as usize) };
        self.offer_line(q, tr("Backup of your notes"), &last, &[(tr("Back up now"), "backup"), (tr("Choose the folder"), "backup-place")]);
        self.toggle(q, tr("Back up your notes every week"), tr("One zip file, while Zakki is open. The last eight stay."), Act::Set("backup"), s.backup, false);
        let t = self.cv.th();
        let w = q.w;
        let text = tr("To have your notes on your phone, move them to a folder that OneDrive or Syncthing looks after. They are plain Markdown files, so any notes app for Markdown can open them there.");
        let h = self.cv.words_h(CAPTION, w, 17.0, text);
        q.top(self.cv.px(8.0));
        let r = q.top(h);
        self.cv.words(CAPTION, r, t.ink_muted, 17.0, text);
        self.spoken(r, Role::Text, text);
    }
    /// Something that buttons do, with its words.
    fn offer_line(&mut self, q: &mut R, label: &str, about: &str, buttons: &[(&str, &'static str)]) {
        let t = self.cv.th();
        // Words that are too long for one line take more, and get the whole width if the buttons leave too little of it.
        let beside: i32 = buttons.iter().map(|b| self.button_w(b.0) + self.cv.px(8.0)).sum();
        let under = q.w - beside < self.cv.px(180.0);
        let w = if under { q.w } else { q.w - beside };
        let (one, two) = (self.cv.words_h(STRONG, w, 20.0, label), self.cv.words_h(CAPTION, w, 17.0, about));
        let high = one + two + self.cv.px(13.0);
        let mut r = q.top(high.max(self.cv.px(50.0)) + if under { self.cv.px(34.0) } else { 0 });
        self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
        let mut b = if under { let mut f = r.foot(self.cv.px(38.0)); f.foot(self.cv.px(6.0)); f } else { r };
        self.spoken(R::new(r.x, r.y, w, high), Role::Text, label);
        self.spoken(R::new(r.x, r.y, w, high), Role::Text, about);
        for (s, act) in buttons.iter().rev() {
            let w = self.button_w(s);
            let x = b.tail(w);
            self.button(x.mid(w, self.cv.px(30.0)), s, Act::Do(act), Plain, false);
            self.last().name = format!("{label}: {s}");
            b.tail(self.cv.px(8.0));
        }
        self.cv.words(STRONG, R::new(r.x, r.y + self.cv.px(6.0), w, one), t.ink, 20.0, label);
        self.cv.words(CAPTION, R::new(r.x, r.y + self.cv.px(6.0) + one, w, two), t.ink_muted, 17.0, about);
    }
    fn set_updates(&mut self, q: &mut R) {
        let t = self.cv.th();
        let v = update::VERSION;
        let (ver, big) = self.release.as_ref().map_or((String::new(), String::new()), |r| (r.version.clone(), size(r.size)));
        let when = if self.set.looked == 0 { tr("Not checked yet").to_string() } else { match now().saturating_sub(self.set.looked) { 0..120 => tr("Checked just now").into(), s @ 120..7200 => count!("Last checked {n} minutes ago", s as usize / 60), s @ 7200..172_800 => count!("Last checked {n} hours ago", s as usize / 3600), s => count!("Last checked {n} days ago", s as usize / 86_400) } };
        let (one, two) = match &self.up {
            Up::Idle => (format!("Zakki {v}"), when), Up::Newest => (fill!("Zakki {v} is the newest version", v = v), when), Up::Looking => (tr("Looking for a newer version").into(), tr("Asking GitHub").into()),
            Up::Out => (fill!("Zakki {ver} is out", ver = ver), fill!("This is {v}. The download is {big}.", v = v, big = big)), Up::Getting(p) => (fill!("Getting Zakki {ver}", ver = ver), fill!("{p}% of {big}", p = p, big = big)), Up::Ready(_) => (fill!("Zakki {ver} is ready", ver = ver), tr("Every tab comes back after the restart, saved or not.").into()), Up::Failed(e) => (e.clone(), tr("Zakki tries again the next time it starts.").into()),
        };
        let news: Vec<String> = if matches!(self.up, Up::Out | Up::Getting(_) | Up::Ready(_)) { self.release.as_ref().map_or(vec![], |r| r.news.clone()) } else { vec![] };
        let pad = self.cv.px(14.0);
        let (s, act, look, dead) = match &self.up { Up::Out => (tr("Update now"), "update-now", Main, false), Up::Ready(_) => (tr("Restart Zakki"), "update-now", Main, false), Up::Getting(_) if self.eager => (tr("Update now"), "update-now", Main, true), Up::Getting(_) => (tr("Update now"), "update-now", Main, false), u => (tr("Check for updates"), "update", Plain, *u == Up::Looking) };
        let bw = self.button_w(s);
        let tw = q.w - 2 * pad - self.cv.px(40.0 + 12.0 + 8.0) - bw;
        let (one_h, two_h) = (self.cv.words_h(TITLE, tw, 22.0, &one), self.cv.words_h(CAPTION, tw, 17.0, &two));
        let head = (one_h + two_h).max(self.cv.px(40.0));
        let mut h = head + 2 * pad;
        if let Up::Getting(_) = self.up { h += self.cv.px(26.0); }
        for n in &news { h += self.cv.words_h(BODY, q.w - 2 * pad - self.cv.px(14.0), 18.0, n) + self.cv.px(4.0); }
        if !news.is_empty() { h += self.cv.px(10.0); }
        q.top(self.cv.px(2.0));
        let b = q.top(h);
        let (rad, e) = (self.cv.ch().rm, self.cv.ch().edge);
        self.cv.boxed(b, rad, t.surface_raised, t.line, e);
        let mut x = b.inset(pad);
        let mut top = x.top(head);
        let k = top.lead(self.cv.px(40.0));
        self.tile(R::new(k.x, k.y, k.w, k.w));
        top.lead(self.cv.px(12.0));
        let y = top.tail(bw);
        self.spoken(top, Role::Text, &one);
        self.spoken(top, Role::Text, &two);
        self.button(y.mid(bw, self.cv.px(30.0)), s, Act::Do(act), look, dead);
        top.tail(self.cv.px(8.0));
        let a = top.top(one_h);
        self.cv.words(TITLE, a, t.ink, 22.0, &one);
        self.cv.words(CAPTION, top, t.ink_muted, 17.0, &two);
        if let Up::Getting(p) = self.up { x.top(self.cv.px(10.0)); let c = x.top(self.cv.px(16.0)); self.cells(c, p as f32 / 100.0); }
        if !news.is_empty() { x.top(self.cv.px(10.0)); }
        for n in &news { let d = self.cv.px(4.0); self.cv.fill(R::new(x.x + 2, x.y + self.cv.px(8.0), d, d), t.accent); let u = self.cv.words(BODY, R::new(x.x + self.cv.px(14.0), x.y, x.w - self.cv.px(14.0), x.h), t.ink, 18.0, n); let r = x.top(u + self.cv.px(4.0)); self.spoken(r, Role::Text, n); }
        q.top(self.cv.px(8.0));
        let s = self.set.clone();
        self.toggle(q, tr("Check every time Zakki starts"), tr("After the window is open, so it never slows the start. While open, it looks twice a day."), Act::Set("look"), s.look, false);
        self.toggle(q, tr("Install updates by itself"), tr("Downloads in the background and installs when Zakki closes."), Act::Set("by_itself"), s.by_itself && s.look, !s.look);
        q.top(self.cv.px(10.0));
        let r = q.top(self.cv.px(30.0));
        let w = self.button_w(tr("See every version on GitHub"));
        self.button(R::new(r.x - self.cv.px(10.0), r.y, w, r.h), tr("See every version on GitHub"), Act::Do("news"), Ghost, false);
        let two = self.button_w(tr("Licence and thanks"));
        self.button(R::new(r.x - self.cv.px(10.0) + w, r.y, two, r.h), tr("Licence and thanks"), Act::Do("licence"), Ghost, false);
        q.top(self.cv.px(6.0));
        let c = tr("Zakki is free, under the GPLv3 with additional terms. If you paid someone for it, the money didn't go to the people who made it.");
        let h = self.cv.words(CAPTION, *q, t.ink_muted, 16.0, c);
        let r = q.top(h);
        self.spoken(r, Role::Text, c);
    }
    /// Progress as squares of manuscript paper, filled one by one.
    fn cells(&mut self, r: R, v: f32) { let t = self.cv.th(); let (n, g) = (28, self.cv.px(3.0)); let w = ((r.w - (n - 1) * g) / n).min(r.h); for i in 0..n { let c = R::new(r.x + i * (w + g), r.y, w, w); if i < (v * n as f32).round() as i32 { self.cv.round(c, 2.0, t.accent); } else { self.cv.boxed(c, 2.0, t.surface_sunken, t.line_strong, 1.0); } } }
    fn set_keys(&mut self, q: &mut R, seen: R) {
        let t = self.cv.th();
        let r = self.line_set(q, tr("Keys like"));
        let (w, h) = (self.cv.px(220.0), self.cv.px(28.0));
        let n = self.set.npp;
        let at = self.nodes.len();
        self.seg(R::new(r.right() - w, r.y + (r.h - h) / 2, w, h), &[("", "Zakki", Act::Preset(false), !n), ("", tr("Notepad++"), Act::Preset(true), n)]);
        self.grouped(at, r, tr("Keys like"));
        let s = tr("Click a command, then press its new keys. Backspace leaves it without any.");
        let h = self.cv.words_h(CAPTION, q.w, 17.0, s);
        let c = q.top(h + self.cv.px(13.0));
        self.cv.words(CAPTION, R::new(c.x, c.y + self.cv.px(7.0), c.w, h), t.ink_muted, 17.0, s);
        self.spoken(c, Role::Text, s);
        let mut all: Vec<(&'static str, String, String)> = cmds::CMDS.iter().map(|c| (c.id, tr(c.title).to_string(), crate::words::keys(cmds::key_of(c, &self.set.keys, n)))).collect();
        for (m, _) in &self.macros { let id = format!("macro:{m}"); if let Some(s) = cmds::own(&id) { all.push((s, cmds::title(s), self.set.keys.iter().find(|k| k.0 == id).map_or(String::new(), |k| k.1.clone()))); } }
        for (id, title, key) in all {
            let r = q.top(self.cv.px(32.0));
            if r.bottom() < seen.y || r.y > seen.bottom() { continue; }
            let own = self.set.keys.iter().any(|k| k.0 == id);
            let wait = self.catching == Some(id);
            let a = Act::Key(id);
            let hot = self.put(r, a.clone(), Role::Button, &if key.is_empty() { fill!("{title}: no keys", title = title) } else { format!("{title}: {key}") });
            let rad = self.cv.ch().r;
            if wait { self.cv.round(r, rad, t.accent_soft); } else if hot { self.cv.round(r, rad, t.surface_raised); }
            let mut x = r;
            x.lead(self.cv.px(8.0));
            x.tail(self.cv.px(8.0));
            if own && !wait { let k = self.cv.px(24.0); let b = x.tail(k + self.cv.px(4.0)); self.icon_btn(b.mid(k, k), path::UNDO, 14.0, tr("Back to the usual keys"), Act::KeyBack(id), false, false); }
            let s = if wait { tr("Press the keys") } else { &key };
            if !s.is_empty() { let w = self.cv.width(KEY, s) + self.cv.px(14.0); let k = x.tail(w); let k = k.mid(w, self.cv.px(22.0)); self.cv.boxed(k, 4.0, if own { t.accent_soft } else { t.surface_raised }, t.line, 1.0); self.cv.text_c(KEY, k, if own || wait { t.accent_ink } else { t.ink_muted }, s); x.tail(self.cv.px(8.0)); }
            self.cv.text(BODY, x, t.ink, &title);
            self.ringed(r, &a);
        }
    }

    /// Words over the whole width, also for screen readers. `k` tells them apart on this page.
    fn part(&mut self, q: &mut R, seen: R, k: usize, f: Font, c: u32, s: &str) {
        let h = self.cv.words_h(f, q.w, 17.0, s);
        let r = q.top(h);
        self.nodes.push(Node::new(access::id(("problems", k)), Role::Text, s, r.and(seen)));
        if r.and(seen).h > 0 { self.cv.words(f, r, c, 17.0, s); }
    }
    /// What went wrong, as a list for people and as the report to copy. `draw_settings` asked for it.
    fn set_problems(&mut self, q: &mut R, seen: R) {
        let Some(p) = self.problems.take() else { return };
        let t = self.cv.th();
        self.part(q, seen, 0, CAPTION, t.ink_muted, tr("When something in Zakki goes wrong, it is written down here: what, where and when. Never in it: names of files or notes, your texts, or what you searched for. The list stays on this PC, and entries older than 30 days are removed. Most problems are written down only once in a few days, however often they happen."));
        q.top(self.cv.px(6.0));
        let why = match p.keeper {
            Keeper::Here => "",
            Keeper::Another => tr("Another Zakki window keeps the list. Look there, or close that window and open this page again."),
            Keeper::Administrator => tr("Zakki runs as administrator now, and then it writes nothing down. To see the list, close Zakki and open it the normal way."),
            Keeper::Nobody | Keeper::Small => tr("This Zakki window writes nothing down."),
        };
        if !why.is_empty() { q.top(self.cv.px(8.0)); self.part(q, seen, 1, BODY, t.ink, why); self.problems = Some(p); return; }
        self.toggle(q, tr("Write down problems"), tr("Turning it off also empties the list."), Act::Set("problems"), p.on, false);
        if p.list.is_empty() { q.top(self.cv.px(14.0)); self.part(q, seen, 1, BODY, t.ink, if p.on { tr("The list is empty.") } else { tr("Nothing is written down.") }); self.problems = Some(p); return; }
        for (i, e) in p.list.iter().enumerate() {
            let when = if e.times > 1 { count!("{when}, {n} times", e.times as usize, when = e.when) } else { e.when.clone() };
            let (a, b) = (self.cv.words_h(BODY, q.w, 18.0, tr(e.what)), self.cv.words_h(CAPTION, q.w, 17.0, tr(e.fix)));
            let (pad, one, two, gap) = (self.cv.px(9.0), self.cv.px(20.0), self.cv.px(18.0), self.cv.px(3.0));
            let mut r = q.top(a + b + 2 * pad + one + two + gap);
            let v = r.and(seen);
            self.nodes.push(Node::new(access::id(("problem", i)), Role::Text, format!("{}. {when}. {} {}", tr(e.place), tr(e.what), tr(e.fix)), v));
            if v.h == 0 { continue; }
            self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
            r.top(pad);
            let x = r.top(one);
            self.cv.text(STRONG, x, t.ink, tr(e.place));
            let x = r.top(two);
            self.cv.text(CAPTION, x, t.ink_muted, &when);
            let x = r.top(a + gap);
            self.cv.words(BODY, x, t.ink, 18.0, tr(e.what));
            self.cv.words(CAPTION, r, t.ink_muted, 17.0, tr(e.fix));
        }
        q.top(self.cv.px(14.0));
        self.part(q, seen, 2, STRONG, t.ink, tr("The report"));
        q.top(self.cv.px(2.0));
        self.part(q, seen, 3, CAPTION, t.ink_muted, tr("This is all that gets copied. Zakki never sends it: paste it wherever you ask for help."));
        q.top(self.cv.px(8.0));
        let mut r = q.top(self.cv.px(30.0));
        for (s, act, look) in [(tr("Copy report"), "problems-copy", Main), (tr("Delete all"), "problems-clear", Plain)] { let w = self.button_w(s); let x = r.lead(w); self.button(x, s, Act::Do(act), look, false); r.lead(self.cv.px(8.0)); }
        q.top(self.cv.px(10.0));
        // Line by line: a long list is more than one text can hold, and most of it is out of sight.
        let pad = self.cv.px(12.0);
        let w = q.w - 2 * pad;
        let rows: Vec<(i32, &str)> = p.report.lines().map(|l| (if self.cv.px(8.4 * l.len() as f32) <= w { self.cv.px(17.0) } else { self.cv.words_h(SMALL_CODE, w, 17.0, l) }, l)).collect();
        let b = q.top(rows.iter().map(|l| l.0).sum::<i32>() + 2 * pad);
        self.nodes.push(Node::new(access::id(("problems", 4)), Role::Text, p.report.as_str(), b.and(seen)));
        let (rad, e) = (self.cv.ch().rm, self.cv.ch().edge);
        self.cv.boxed(b, rad, t.surface_raised, t.line, e);
        let mut x = b.inset(pad);
        for (h, l) in rows { let r = x.top(h); if r.and(seen).h > 0 { self.cv.words(SMALL_CODE, r, t.ink, 17.0, l); } }
        self.problems = Some(p);
    }

    // ---- for screen readers ----

    /// How the page of this window is drawn, which a small window does more plainly.
    pub fn page_opts(&self) -> crate::view::Opts {
        let o = self.opts();
        if self.quick && self.stick.is_some() { crate::view::Opts { map: false, numbers: false, paper: Paper::Plain, note_size: self.set.note_size * 0.9, ..o } }
        else if self.quick { crate::view::Opts { map: false, numbers: false, ..o } } else { o }
    }
    pub fn describe(&self) -> Option<Tree> {
        let mut t = Tree::new(&format!("{} - Zakki", self.doc().name), self.cv.full());
        let focus = match (&self.ring, &self.over) { (Some(a), _) => Some(access::id(a)), (_, Over::Menu { sel: Some(s), .. }) => Some(access::id(Act::Pick(*s))), (_, Over::Pal { .. }) => Some(access::id(Act::Field(Focus::Pal))), (_, Over::Settings) => Some(access::id(Act::Chapter(self.chapter as u8))), _ if self.focus == Focus::Page => Some(access::id(Act::Page)), _ => Some(access::id(Act::Field(self.focus))) };
        for n in &self.nodes { let up = n.of.and_then(|g| t.at(g)).unwrap_or(0); let i = t.add(up, n.clone()); if n.id == access::id(Act::Page) { t.nodes[i].page = Page::new(self.doc()).map(std::sync::Arc::new); if self.doc().shut { t.nodes[i].help = tr("Locked").into(); } } if Some(n.id) == focus { t.focus = i; } }
        t.news = self.said.as_ref().filter(|s| s.1.elapsed().as_secs() < 5).map_or(String::new(), |s| s.0.clone());
        t.bars = self.nodes.iter().filter(|n| self.notices.iter().any(|x| n.id == access::id((x.n, "notice")))).map(|n| (n.id, n.name.clone())).collect();
        // The keyboard stays in the field above the list. Typing and the arrows change what Enter takes: that row is read.
        if let Over::Pal { rows, sel, .. } = &self.over { if let Some(r) = rows.get(*sel) {
            let row = [r.title.as_str(), r.note.as_str(), r.key.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            t.news = [t.news.as_str(), row.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ");
            if rows.len() > 1 { t.news += &format!(", {}/{}", sel + 1, rows.len()); }
        } }
        // Moving to another line reads it. Where the screen reader has the page's words, it does that by itself.
        if self.focus == Focus::Page && matches!(self.over, Over::None) && t.news.is_empty() { let d = self.doc(); t.news = d.buf.line(d.buf.line_of(d.main().h)).chars().take(500).collect(); t.quiet = !self.moved || t.nodes.iter().any(|n| n.page.is_some()); }
        Some(t)
    }
}
fn s_empty(v: &[(R, String)]) -> bool { v.last().is_none_or(|t| t.1.is_empty()) }
