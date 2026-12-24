//! The mouse, the keys, and text from an input method.
use crate::words::tr;
use crate::{app::*, cmds, doc::{Sel, Why}, lang::{Kind, LANGS}, os, store, view::On};
use windows_sys::Win32::Foundation::HWND;

impl App {
    // ---- the mouse ----

    pub fn at(&self, x: i32, y: i32) -> Option<Act> { self.hits[self.layer.min(self.hits.len())..].iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1.clone()) }
    /// True if something on screen looks different now.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        let was = (self.at(self.hover.0, self.hover.1), self.hover);
        self.hover = (x, y);
        let o = self.opts();
        let i = self.cur;
        match self.drag.clone() {
            Drag::Text { word, line } => { self.drag_text(x, y, word, line); return true; }
            Drag::Column(p, px) => { let v = self.view.column(&mut self.cv, &mut self.tabs[i].d, (p, px), x, y, &o); if !v.is_empty() { self.tabs[i].d.sels = v; } return true; }
            Drag::Bar(g) => { let l = self.view.bar_line(&self.tabs[i].d, y, g); self.top_line(l); return true; }
            Drag::Map => { let l = self.view.map_line(&self.cv, y); let half = self.view.rows_on_page(&self.cv, &self.tabs[i].d, &o) as usize / 2; self.top_line(l.saturating_sub(half)); return true; }
            Drag::Field(f) => { let p = self.field_hit(f, x); self.fields[f as usize].h = p; return true; }
            Drag::Roll(k, g) => { let r = &mut self.rolls[k]; let room = (r.r.h - r.thumb.h).max(1); r.top = ((y - g - r.r.y) as i64 * (r.all - r.r.h).max(0) as i64 / room as i64) as i32; self.roll_tidy(k); return true; }
            Drag::Tab(id) => {
                // A tab goes where it is pulled, but pinned ones stay together.
                if let (Some(Act::Tab(to)), Some(a)) = (self.at(x, y), self.find(id)) { if let Some(b) = self.find(to).filter(|b| *b != a && self.tabs[*b].d.pinned == self.tabs[a].d.pinned) { let r = self.hits.iter().find(|h| h.1 == Act::Tab(to) && h.0.has(x, y)).map(|h| h.0).unwrap_or_default(); let (p, half) = if r.y > self.cv.px(crate::draw::TITLE_H) { (y, r.y + r.h / 2) } else { (x, r.x + r.w / 2) }; if if b > a { p > half } else { p < half } { let t = self.tabs.remove(a); self.tabs.insert(b, t); self.cur = self.find(id).unwrap_or(0); self.after.push(After::Keep); return true; } } }
                return false;
            }
            Drag::Side(g) => { self.set.side_w = ((x + g) as f32 / self.cv.scale).round().clamp(store::SIDE_LEAST, store::SIDE_MOST); return true; }
            Drag::Split(g) => { if let Some(s) = &mut self.split { let a = s.all; s.share = (if s.down { (y - g - a.y) as f32 / a.h.max(1) as f32 } else { (x - g - a.x) as f32 / a.w.max(1) as f32 }).clamp(0.15, 0.85); } return true; }
            Drag::Line(c, _) => { self.drag_line(c, y); return true; }
            Drag::None => {}
        }
        let row = self.row_under(was.1 .0, was.1 .1) != self.row_under(x, y);
        let link = self.peek_at(x, y);
        let to = self.at(x, y);
        if let (Over::Menu { sel, .. }, Some(Act::Pick(k))) = (&mut self.over, &to) { *sel = Some(*k); }
        // The gutter shows its fold marks only under the mouse.
        row || link || was.0 != to || matches!(to, Some(Act::Gutter)) != self.view.gutter.has(was.1 .0, was.1 .1)
    }
    fn top_line(&mut self, l: usize) { let o = self.opts(); let i = self.cur; let d = &mut self.tabs[i].d; (d.top, d.top_part, d.off) = (l.min(d.buf.lines() - 1), 0, 0.0); self.view.scroll(&mut self.cv, &mut self.tabs[i].d, 0.0, &o); }
    fn drag_text(&mut self, x: i32, y: i32, word: Option<std::ops::Range<usize>>, line: bool) {
        let o = self.opts();
        let i = self.cur;
        let a = self.view.area;
        if y < a.y || y > a.bottom() { let by = if y < a.y { y - a.y } else { y - a.bottom() }; self.view.scroll(&mut self.cv, &mut self.tabs[i].d, by as f32 * 0.6, &o); }
        let p = self.view.hit(&self.tabs[i].d, x, y.clamp(a.y + 1, (a.bottom() - 1).max(a.y + 1))).0;
        let d = &mut self.tabs[i].d;
        let full = |l: usize| d.buf.line_start(l)..if l + 1 < d.buf.lines() { d.buf.line_start(l + 1) } else { d.buf.len() };
        let m = *d.sels.last().unwrap();
        let s = match word { Some(w) => { let n = if line { full(d.buf.line_of(p)) } else { d.word(p) }; if p < w.start { Sel::new(w.end, n.start.min(p)) } else { Sel::new(w.start, n.end.max(w.end)) } } None => Sel::new(m.a, p) };
        *d.sels.last_mut().unwrap() = s;
    }
    /// The mouse pointer over the page.
    pub fn cursor(&self, ctrl: bool) -> windows_sys::core::PCWSTR {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IDC_HAND, IDC_IBEAM};
        let d = self.doc();
        let (p, on) = self.view.hit(d, self.hover.0, self.hover.1);
        let here = !d.is_note() || self.opts().focus && d.sels.iter().any(|s| d.buf.line_of(s.h) == d.buf.line_of(p));
        match on { On::Check(_) | On::Unfold(_) | On::Place(..) => IDC_HAND, On::Picture(_) if ctrl => IDC_HAND, On::Link(_) | On::Url(_) | On::Tag(_) if ctrl || !here => IDC_HAND, _ => IDC_IBEAM }
    }
    /// Scrolls on while a selection is pulled past the edge.
    pub fn pulling(&mut self) -> bool { let (a, y) = (self.view.area, self.hover.1); matches!(self.drag, Drag::Text { .. } | Drag::Line(..)) && (y < a.y || y > a.bottom()) }
    pub fn mouse_down(&mut self, x: i32, y: i32, clicks: u32, ctrl: bool, shift: bool, alt: bool) {
        self.used_at = std::time::Instant::now();
        self.commit();
        self.hover = (x, y);
        self.ring = None;
        self.walk = None;
        self.peek = None;
        let a = self.at(x, y);
        let i = self.cur;
        let o = self.opts();
        match a.clone() {
            Some(Act::Page) => {
                if self.focus != Focus::Page { self.focus = Focus::Page; }
                self.commit();
                let (p, on) = self.view.hit(&self.tabs[i].d, x, y);
                let d = &mut self.tabs[i].d;
                let here = !d.is_note() || d.sels.iter().any(|s| d.buf.line_of(s.h) == d.buf.line_of(p)) && o.focus;
                match on {
                    On::Check(l) => { let (rev, id) = (d.rev, d.id); self.check_task(l); let _ = (rev, id); self.rename(i); return; }
                    On::Unfold(l) => { d.fold(l); return; }
                    // A file that the output of a program names, or one that differs between two folders.
                    On::Place(f, l, c) if clicks == 1 && !ctrl && !shift && !alt => { let at = d.buf.line_of(p); d.sels = vec![Sel::at(p)]; if d.base.len() == 2 { self.go_pair(&f); } else { self.spot = Some((d.id, at)); self.go_place(&f, l, c); } return; }
                    // A link opens, unless its line is being written on.
                    On::Link(t) if clicks == 1 && !shift && !alt && (ctrl || !here) => { self.follow_link(&t); return; }
                    On::Tag(t) if clicks == 1 && !shift && !alt && (ctrl || !here) && !self.quick => { self.show_tag(&t); return; }
                    // Only ever a picture, so nothing else can be started this way.
                    On::Picture(p) if ctrl || clicks == 2 => { self.call(move |h| { os::run(h, "open", &p.display().to_string(), ""); }); return; }
                    On::Url(t) if clicks == 1 && !shift && !alt && (ctrl || !here) => { self.call(move |h| { os::web(h, &t); }); return; }
                    _ => {}
                }
                if alt && !d.is_note() { let px = self.view.x_of(x); d.sels = vec![Sel::at(p)]; self.drag = Drag::Column(p, px); return; }
                if clicks >= 2 { let l = d.buf.line_of(p); let r = if clicks == 2 { d.word(p) } else { d.buf.line_start(l)..if l + 1 < d.buf.lines() { d.buf.line_start(l + 1) } else { d.buf.len() } }; if ctrl { *d.sels.last_mut().unwrap() = Sel::new(r.start, r.end); } else { d.sels = vec![Sel::new(r.start, r.end)]; } self.drag = Drag::Text { word: Some(r), line: clicks > 2 }; return; }
                if shift { let a = d.main().a; d.sels = vec![Sel::new(a, p)]; } else if ctrl { if let (Some(k), true) = (d.sels.iter().position(|s| s.empty() && s.h == p), d.sels.len() > 1) { d.sels.remove(k); return; } d.sels.push(Sel::at(p)); } else { d.sels = vec![Sel::at(p)]; }
                self.drag = Drag::Text { word: None, line: false };
                return;
            }
            Some(Act::Gutter) => {
                self.focus = Focus::Page;
                let l = self.view.line_at(y);
                let g = self.view.gutter;
                let d = &mut self.tabs[i].d;
                if x > g.right() - self.cv.px(20.0) && (d.folds.iter().any(|f| f.0 == l) || d.can_fold(l)) { d.fold(l); return; }
                if x < g.x + self.cv.px(16.0) { if !d.marks.remove(&l) { d.marks.insert(l); } return; }
                let r = d.buf.line_start(l)..if l + 1 < d.buf.lines() { d.buf.line_start(l + 1) } else { d.buf.len() };
                if shift { let a = d.main().a; d.sels = vec![Sel::new(a, if a > r.start { r.start } else { r.end })]; } else { d.sels = vec![Sel::new(r.start, r.end)]; }
                self.drag = Drag::Text { word: Some(r), line: true };
                return;
            }
            Some(Act::Grip(l)) => { self.focus = Focus::Page; let d = self.d(); if l < d.buf.lines() { let c = d.chunk(l); self.pulled = (d.id, d.rev); self.drag = Drag::Line(c, None); } return; }
            Some(Act::Bar) => { let t = self.view.thumb; let g = if t.has(x, y) { y - t.y } else { t.h / 2 }; self.drag = Drag::Bar(g); self.mouse_move(x, y); return; }
            Some(Act::Map) => { self.drag = Drag::Map; self.mouse_move(x, y); return; }
            Some(Act::Roll(k)) => { let t = self.rolls[k].thumb; self.drag = Drag::Roll(k, if t.has(x, y) { y - t.y } else { t.h / 2 }); self.mouse_move(x, y); return; }
            Some(Act::Field(f)) => { self.commit(); self.focus = f; let p = self.field_hit(f, x); let t = &mut self.fields[f as usize]; if clicks == 2 { (t.a, t.h) = (0, t.s.len()); } else { t.h = p; if !shift { t.a = p; } self.drag = Drag::Field(f); } return; }
            Some(Act::Tab(id)) => { self.act(Act::Tab(id)); self.drag = Drag::Tab(id); return; }
            Some(Act::Away) => { self.act(Act::Away); return; }
            // The other half takes the keyboard, and the click is for what is there.
            Some(Act::Half) => { self.other_half(); self.render(); if self.at(x, y) != Some(Act::Half) { self.mouse_down(x, y, clicks, ctrl, shift, alt); } return; }
            // Twice makes it as wide as it was at first.
            Some(Act::Edge) => { if clicks == 2 { self.set.side_w = store::SIDE_W; self.save_set(); } else if let Some(r) = self.hits.iter().find(|h| h.1 == Act::Edge).map(|h| h.0) { self.drag = Drag::Side(r.x + self.cv.px(5.0) - x); } return; }
            Some(Act::Divide) => { let r = self.hits.iter().find(|h| h.1 == Act::Divide).map(|h| h.0).unwrap_or_default(); if let Some(s) = &mut self.split { if clicks == 2 { s.share = 0.5; } else { self.drag = Drag::Split(if s.down { y - r.y } else { x - r.x }); } } self.after.push(After::Keep); return; }
            _ => {}
        }
        self.press = a;
    }
    pub fn mouse_up(&mut self, x: i32, y: i32) { let d = std::mem::replace(&mut self.drag, Drag::None); if matches!(d, Drag::Side(_)) { self.save_set(); } if let Drag::Line(c, to) = d { return self.drop_line(c, to); } let a = self.at(x, y); if let (Drag::Tab(id), Some(Act::Half)) = (d, &a) { if self.doc().id == id { self.move_over(); } } if let Some(p) = self.press.take() { if a.as_ref() == Some(&p) { self.act(p); } } }
    pub fn mouse_lost(&mut self) { if matches!(self.drag, Drag::Side(_)) { self.save_set(); } self.drag = Drag::None; self.press = None; }
    pub fn mouse_middle(&mut self, x: i32, y: i32) { if let Some(Act::Tab(id) | Act::Shut(id)) = self.at(x, y) { self.close(id); } }
    pub fn mouse_right(&mut self, x: i32, y: i32) {
        if self.at(x, y) == Some(Act::Half) { self.other_half(); self.render(); }
        match self.at(x, y) {
            Some(Act::Tab(id)) => { self.act(Act::Tab(id)); self.menu("tab", x, y); }
            Some(Act::Page) => { self.focus = Focus::Page; let p = self.view.hit(self.doc(), x, y).0; let d = self.d(); if !d.sels.iter().any(|s| s.range().contains(&p)) { d.sels = vec![Sel::at(p)]; } self.page_menu(x, y); }
            Some(Act::Open(p)) => { self.act(Act::Open(p)); self.menu("tab", x, y); }
            Some(Act::Day(n)) => self.day_menu(n, x, y),
            Some(Act::Away) => self.act(Act::Away),
            _ => {}
        }
    }
    /// A wrong word at the caret has the right ones on top of the menu.
    pub fn page_menu(&mut self, x: i32, y: i32) {
        let n = if self.quick { "stick" } else if self.doc().is_note() { "note" } else { "page" };
        self.menu(n, x, y);
        let Some((_, w)) = self.misspelt() else { return };
        let item = |title: String, act| Item { title, key: String::new(), act, on: false, dead: false, line: false };
        let mut v: Vec<Item> = crate::spell::suggest(&w).into_iter().map(|s| item(s.clone(), Act::Spell(s, false))).collect();
        if v.is_empty() { v.push(Item { dead: true, ..item(tr("No other word is close").into(), Act::No) }); }
        v.push(item(fill!("“{w}” is right", w = w), Act::Spell(w, true)));
        if let Over::Menu { rows, .. } = &mut self.over { rows[0].line = true; rows.splice(0..0, v); }
    }
    /// The word at the caret, if it is not in the dictionary.
    pub fn misspelt(&self) -> Option<(std::ops::Range<usize>, String)> {
        let d = self.doc();
        if !self.set.spell || !(d.is_note() || d.soft) || d.locked || d.ro || d.sels.len() > 1 || d.buf.len() == 0 { return None; }
        let m = d.main();
        let l = d.buf.line_of(m.h);
        let a = d.buf.line_start(l);
        if d.buf.line_end(l).saturating_sub(a) > 4000 { return None; }
        let s = d.buf.line(l);
        crate::spell::of(&s).into_iter().find(|r| a + r.start <= m.range().start && m.range().end <= a + r.end).filter(|r| !crate::spell::right(&s[r.clone()])).map(|r| (a + r.start..a + r.end, s[r].to_string()))
    }
    pub fn wheel(&mut self, by: f32, ctrl: bool, lines: f32) {
        self.peek = None;
        if ctrl {
            // A touchpad sends many small moves. Only a whole step of them zooms.
            static SUM: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
            let (old, n) = (SUM.load(std::sync::atomic::Ordering::Relaxed), (by * 120.0) as i32);
            let mut sum = if (old < 0) == (n < 0) { old + n } else { n };
            while sum.abs() >= 120 { if matches!(self.over, Over::None) { self.zoomed(sum.signum()); } sum -= 120 * sum.signum(); }
            SUM.store(sum, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        let (x, y) = self.hover;
        if let (Some(Act::Tab(_) | Act::Shut(_)), true) = (self.at(x, y), y < self.cv.px(crate::draw::TITLE_H)) { self.tab_x -= (by * self.cv.px(84.0) as f32) as i32; return; }
        let top = !matches!(self.over, Over::None);
        for k in if top { vec![2, 3] } else { vec![0, 1] } { if self.rolls[k].r.has(x, y) && (k != 1 || self.every.on) { let n = self.cv.px(22.0) as f32 * lines; self.rolls[k].top -= (by * n) as i32; self.roll_tidy(k); return; } }
        if top || self.every.on { return; }
        // The half under the mouse scrolls, and the keyboard stays where it is.
        let other = self.at(x, y) == Some(Act::Half);
        if other { self.flip(); }
        let o = self.opts();
        let i = self.cur;
        let page = self.view.area.h as f32 * 0.9;
        let n = if lines > 50.0 { page } else { (self.cv.px(if self.doc().is_note() || self.doc().soft { 28.0 } else { 22.0 }) as f32 * self.zoom * lines).min(page) };
        self.view.scroll(&mut self.cv, &mut self.tabs[i].d, -by * n, &o);
        self.together();
        if other { self.flip(); }
    }
    pub fn wheel_side(&mut self, by: f32) { let other = self.at(self.hover.0, self.hover.1) == Some(Act::Half); if other { self.flip(); } self.side_by(by); self.together(); if other { self.flip(); } }
    fn side_by(&mut self, by: f32) { let (most, plain) = (self.view.widest(), self.view.plain); let d = self.d(); if matches!(LANGS[d.lang].kind, Kind::Note) && !plain { return; } d.left = (d.left + by * 60.0).clamp(0.0, most.max(0.0)); }
    pub fn roll_tidy(&mut self, k: usize) { let r = &mut self.rolls[k]; r.top = r.top.clamp(0, (r.all - r.r.h).max(0)); }

    // ---- keys ----

    /// The keys Alt and Ctrl went up.
    pub fn let_go(&mut self) { if self.walk.take().is_some() { let id = self.doc().id; self.used.retain(|u| *u != id); self.used.push(id); } }
    /// True if the key meant something here. Then no letter follows from it.
    pub fn key(&mut self, k: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        self.lit = true;
        if matches!(k, 16..=18 | 20 | 91..=92 | 144 | 145 | 160..=165) { return false; }
        let chord = cmds::chord(k, ctrl, shift, alt);
        self.peek = None;
        // While a line is pulled, Esc leaves it where it was, and other keys wait.
        if let Drag::Line(..) = self.drag { if k == 27 { self.drag = Drag::None; } return true; }
        self.moved = matches!(k, 0x21..=0x28);
        self.used_at = std::time::Instant::now();
        if self.quick && self.stick.is_none() && k == 27 { self.after.push(After::Quit); return true; }
        // Waiting for a command's new keys.
        if let Some(id) = self.catching {
            if k == 27 { self.catching = None; return true; }
            let Some(c) = chord else { return true };
            if k == 8 && !ctrl && !alt { self.set.keys.retain(|x| x.0 != id); self.set.keys.push((id.into(), String::new())); self.catching = None; self.save_set(); return true; }
            // A letter alone must stay a letter.
            if !ctrl && !alt && !(0x70..=0x87).contains(&k) && k != 45 { self.say(tr("Use Ctrl, Alt or an F key with it")); return true; }
            let mine = self.set.keys.iter().any(|k| k.1 == c);
            let taken = if cmds::NOTES.contains(&id) { self.note_keys.get(&c).or_else(|| self.keymap.get(&c).filter(|_| mine)) } else { self.keymap.get(&c).or_else(|| self.note_keys.get(&c)) }.copied().filter(|t| *t != id);
            self.set.keys.retain(|x| x.0 != id && Some(x.0.as_str()) != taken);
            if let Some(t) = taken { self.set.keys.push((t.into(), String::new())); self.say(fill!("{title} has no keys now", title = cmds::title(t))); }
            self.set.keys.push((id.into(), c));
            self.catching = None;
            self.save_set();
            return true;
        }
        match &mut self.over {
            Over::Menu { rows, sel, name, .. } => {
                let n = rows.len();
                let free = |i: usize| !rows[i].dead;
                match k {
                    27 => self.act(Act::Away),
                    0x25 => if MENUS.contains(name) { self.act(Act::Menu("main")); },
                    0x28 => *sel = (1..=n).map(|d| (sel.map_or(n - 1, |s| s) + d) % n).find(|i| free(*i)),
                    0x26 => *sel = (1..=n).map(|d| (sel.unwrap_or(0) + n * 2 - d) % n).find(|i| free(*i)),
                    0x24 => *sel = (0..n).find(|i| free(*i)),
                    0x23 => *sel = (0..n).rev().find(|i| free(*i)),
                    13 | 32 | 0x27 => if let Some(s) = *sel { if k != 0x27 || matches!(rows[s].act, Act::Menu(_)) { self.act(Act::Pick(s)); if let Over::Menu { sel, .. } = &mut self.over { *sel = Some(0); } } },
                    // A letter goes to the next row that starts with it.
                    0x41..=0x5a if !ctrl && !alt => { let c = k as u8 as char; let from = sel.map_or(0, |s| s + 1); if let Some(i) = (0..n).map(|d| (from + d) % n).find(|i| rows[*i].title.to_uppercase().starts_with(c)) { *sel = Some(i); } }
                    _ => {}
                }
                return true;
            }
            Over::Pal { rows, sel, .. } => {
                let n = rows.len();
                let to = match k { 27 => { self.act(Act::Away); return true; } 13 => { let s = *sel; self.act(Act::Pick(s)); return true; } 0x28 if n > 0 => (*sel + 1) % n, 0x26 if n > 0 => (*sel + n - 1) % n, 0x22 => (*sel + 8).min(n.saturating_sub(1)), 0x21 => sel.saturating_sub(8), _ => usize::MAX };
                if to != usize::MAX { *sel = to; let h = self.cv.px(34.0); let (r, y) = (&mut self.rolls[3], to as i32 * h); r.top = r.top.min(y).max(y + h - r.r.h); return true; }
            }
            Over::Settings => {
                match k { 27 => { self.act(Act::Away); return true; } 9 => { self.step(!shift); return true; } 13 | 32 => { if let Some(a) = self.ring.clone() { self.act(a); } return true; } 0x28 | 0x26 => { self.rolls[2].top += if k == 0x28 { 1 } else { -1 } * self.cv.px(44.0); self.roll_tidy(2); return true; } 0x21 | 0x22 => { self.rolls[2].top += if k == 0x22 { 1 } else { -1 } * (self.rolls[2].r.h - self.cv.px(44.0)).max(self.cv.px(44.0)); self.roll_tidy(2); return true; } _ => {} }
                if let Some("settings") = chord.as_ref().and_then(|c| self.keymap.get(c).copied()) { self.act(Act::Away); return true; }
                return true;
            }
            Over::Ask { .. } => { match k { 27 => self.act(Act::Away), 9 | 0x25 | 0x27 => self.step(k != 0x25 && !(k == 9 && shift)), 13 | 32 => { let a = self.ring.clone().unwrap_or(Act::Answer(true)); if k == 13 || self.ring.is_some() { self.act(a); } } _ => {} } return true; }
            Over::None => {}
        }
        // Outside the page, Tab goes from one thing to the next.
        if self.focus != Focus::Page {
            if k == 9 && !ctrl && !alt { if self.focus == Focus::Pal { return true; } self.step(!shift); return true; }
            if let Some(r) = self.ring.clone() { match k { 13 | 32 => { self.act(r); return true; } 27 => { self.ring = None; self.focus = Focus::Page; return true; } _ => {} } }
            match (self.focus, k) {
                (_, 27) => { match self.focus { Focus::Find | Focus::With | Focus::Mask => self.run(if self.every.on { "every-off" } else { "find-off" }), Focus::Side => { self.fields[Focus::Side as usize].set(""); self.side_asked(); self.focus = Focus::Page; } _ => self.focus = Focus::Page } return true; }
                (Focus::Find | Focus::With | Focus::Mask, 13) if self.every.on => { if self.every.asked != self.query() || self.every.hits.is_empty() || self.focus == Focus::Mask { self.search_all(); } else { self.go_row(); } return true; }
                (Focus::Find | Focus::With | Focus::Mask, 0x28 | 0x26) if self.every.on => { self.move_row(k == 0x28); return true; }
                (Focus::Find, 13) if !ctrl && !alt => { self.jump(!shift); self.focus = Focus::Find; return true; }
                (Focus::With, 13) if !alt => { self.swap(ctrl); self.focus = Focus::With; return true; }
                (Focus::Side, 13 | 0x28) => { if let Some(a) = self.hits.iter().find(|h| matches!(h.1, Act::Open(_) | Act::Line(_))).map(|h| h.1.clone()) { self.act(a); } return true; }
                _ => {}
            }
            let f = self.focus as usize;
            match (k, ctrl, shift) {
                (0x56, true, _) | (0x2d, false, true) => { if let Some(s) = os::clip_get(self.window as HWND) { let l = s.trim_end_matches(['\r', '\n']).replace(['\r', '\n'], " "); self.fields[f].put(&l); self.field_changed(); } return true; }
                (0x43 | 0x58, true, _) | (0x2d, true, false) => { let r = self.fields[f].range(); let s = self.fields[f].s[r].to_string(); if self.masked() { return true; } self.copied(s.clone()); if k == 0x58 && !s.is_empty() { self.fields[f].put(""); self.field_changed(); } return true; }
                _ => {}
            }
            if !alt { let was = self.fields[f].s.clone(); if self.fields[f].key(k, ctrl, shift) { if was != self.fields[f].s { self.field_changed(); } return true; } }
        }
        if self.word_key(k, ctrl, shift, alt) { return true; }
        if k == 27 && !ctrl && !shift && !alt { self.d().stops.clear(); }
        if k == 27 && !ctrl && !shift && !alt && self.hint_on() { self.hint = None; return true; }
        if let Some(id) = chord.as_ref().and_then(|c| self.meant(c)) {
            if self.recording && id != "record" { self.steps.push(Rec::Key(k, ctrl, shift, alt)); }
            self.run(id);
            return true;
        }
        if self.focus != Focus::Page { return ctrl || alt; }
        if k == 117 { self.ring = None; self.step(true); return true; }
        let was = self.recording;
        let done = self.edit_key(k, ctrl, shift, alt);
        if done && was && self.recording { self.steps.push(Rec::Key(k, ctrl, shift, alt)); }
        done || ctrl != alt
    }
    /// Moves the keyboard to the next thing that can be pressed.
    pub fn step(&mut self, on: bool) {
        let v: Vec<Act> = { let mut v = vec![]; for h in &self.hits[self.layer.min(self.hits.len())..] { if !matches!(h.1, Act::No | Act::Away | Act::Page | Act::Bar | Act::Map | Act::Gutter | Act::Grip(_) | Act::Roll(_) | Act::Shut(_) | Act::Half | Act::Divide | Act::Edge | Act::Word(_) | Act::Min | Act::Max | Act::Close) && !v.contains(&h.1) { v.push(h.1.clone()); } } v };
        if v.is_empty() { return; }
        let now = self.ring.clone().or_else(|| (self.focus != Focus::Page).then_some(Act::Field(self.focus)));
        let i = now.and_then(|n| v.iter().position(|a| *a == n));
        let a = v[match i { Some(i) => if on { (i + 1) % v.len() } else { (i + v.len() - 1) % v.len() }, None => if on { 0 } else { v.len() - 1 } }].clone();
        // Out of sight in a long page of settings: bring it in. The hits know only what is in sight, the nodes know all of it.
        if let (Over::Settings, Some(r)) = (&self.over, self.nodes.iter().rev().find(|n| n.id == crate::access::id(&a)).map(|n| n.r)) { let s = self.rolls[2]; if s.all > s.r.h && r.x >= s.r.x { if r.bottom() > s.r.bottom() { self.rolls[2].top += r.bottom() - s.r.bottom() + self.cv.px(20.0); } else if r.y < s.r.y { self.rolls[2].top -= s.r.y - r.y + self.cv.px(20.0); } self.roll_tidy(2); } }
        match a { Act::Field(f) => { self.focus = f; let t = &mut self.fields[f as usize]; (t.a, t.h) = (0, t.s.len()); self.ring = None; } a => { if self.focus == Focus::Page && matches!(self.over, Over::None) { self.focus = Focus::Side; } self.ring = Some(a); } }
    }
    fn rows(&self) -> Vec<(usize, usize)> { self.every.hits.iter().enumerate().filter(|(i, _)| !self.every.shut.contains(i)).flat_map(|(i, f)| (0..f.hits.len()).map(move |k| (i, k))).collect() }
    fn move_row(&mut self, on: bool) { let n = self.rows().len(); if n > 0 { self.every.sel = (self.every.sel + if on { 1 } else { n - 1 }) % n; } }
    fn go_row(&mut self) { if let Some((f, k)) = self.rows().get(self.every.sel).copied() { self.go_found(f, k); } }
    pub fn field_changed(&mut self) {
        match self.focus {
            Focus::Find if self.every.on => {}
            Focus::Find => {
                self.asked();
                self.seek();
                self.go_along();
            }
            Focus::Side => self.side_asked(),
            Focus::Pal => self.fill(),
            _ => {}
        }
    }
    /// The keys that move and change text.
    fn edit_key(&mut self, k: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
        if alt { return false; }
        let (rev, id, i) = (self.doc().rev, self.doc().id, self.cur);
        let o = self.opts();
        let d = &mut self.tabs[i].d;
        let locked = d.locked && matches!(k, 8 | 9 | 13 | 46);
        if d.ro && (matches!(k, 8 | 9 | 13 | 46) || k == 45 && d.hex) { self.say(tr(RO)); return true; }
        match k {
            46 | 45 if d.hex && !d.part && !ctrl && !shift => { if !d.hex_edit(k == 45) { self.say(tr("There is no byte here")); } }
            0x25 if ctrl => d.each(shift, |d, s| d.prev_word(s.h)),
            0x27 if ctrl => d.each(shift, |d, s| d.next_word(s.h)),
            0x25 => d.each(shift, |d, s| if !shift && !s.empty() { s.range().start } else { d.prev(s.h) }),
            0x27 => d.each(shift, |d, s| if !shift && !s.empty() { s.range().end } else { d.next(s.h) }),
            // With Ctrl the page moves and the caret stays.
            0x26 | 0x28 if ctrl && !shift => { let h = self.cv.px(22.0) as f32 * if k == 0x26 { -1.0 } else { 1.0 }; self.view.scroll(&mut self.cv, d, h, &o); return true; }
            0x26 | 0x28 | 0x21 | 0x22 => {
                let page = k < 0x23;
                let by = if matches!(k, 0x26 | 0x21) { -1 } else { 1 };
                let n = if page { (self.view.rows_on_page(&self.cv, d, &o) - 2).max(1) } else { 1 };
                if page { let h = self.view.area.h as f32 - 2.0 * self.cv.px(22.0) as f32; self.view.scroll(&mut self.cv, d, h * by as f32, &o); }
                let mut v = d.sels.clone();
                if !shift { for s in &mut v { if !s.empty() && !page { let r = s.range(); s.h = if by < 0 { r.start } else { r.end }; s.x = None; } } }
                for s in &mut v { for _ in 0..n { *s = self.view.vertical(&mut self.cv, d, *s, by, &o); } if !shift { s.a = s.h; } }
                d.sels = v;
                d.tidy();
            }
            0x24 | 0x23 => {
                let end = k == 0x23;
                if ctrl { let n = if end { d.buf.len() } else { 0 }; let a = d.main().a; d.sels = vec![if shift { Sel::new(a, n) } else { Sel::at(n) }]; }
                else { let mut v = d.sels.clone(); for s in &mut v { let h = self.view.row_edge(&mut self.cv, d, s.h, end, &o); *s = Sel::new(if shift { s.a } else { h }, h); } d.sels = v; d.tidy(); }
            }
            // Among numbers, Backspace only goes back.
            8 if locked && d.hex && !d.part => d.each(false, |d, s| d.prev(s.h)),
            _ if locked && d.hex && !d.part => self.say(tr("Delete takes a byte out, Insert puts one in")),
            _ if locked => self.say(tr("This file cannot be changed here")),
            8 if ctrl && shift => { let l = d.buf.line_start(d.buf.line_of(d.main().h)); let h = d.main().h; d.sels = vec![Sel::new(l, h)]; d.back(false); }
            8 => { d.back(ctrl); self.touched(rev, id); if self.words.is_some() { self.suggest(false); } if self.hint.is_some() { self.hint(false); } return true; }
            46 => d.delete(ctrl),
            9 if !ctrl => if !d.next_stop(shift) && !d.next_cell(shift) { d.tab(shift); },
            13 => { if shift || !d.new_row() { d.enter(); } self.touched(rev, id); self.detect(); return true; }
            45 if !ctrl && !shift => { if self.set.insert { d.over = !d.over; } return true; }
            27 => { if d.sels.len() > 1 { d.sels = vec![d.main()]; } else if !d.main().empty() { let h = d.main().h; d.sels = vec![Sel::at(h)]; } else if self.search.on { self.search.on = false; self.search.replace = false; } else if self.calm { self.calm = false; } else if self.full { self.run("full"); } else if let Some(n) = self.notices.iter().rposition(|n| n.doc == id || n.doc == 0) { self.notices.remove(n); } return true; }
            93 => { let r = self.view.carets.last().copied().unwrap_or(self.view.area); self.page_menu(r.x, r.bottom()); return true; }
            _ => return false,
        }
        if self.tabs[i].d.rev == rev { self.reveal(false); }
        self.touched(rev, id);
        if self.hint.is_some() { self.hint(false); }
        true
    }
    /// A password is being typed.
    pub fn masked(&self) -> bool { matches!(self.over, Over::Pal { kind: Pal::Lock(_) | Pal::Unlock, .. }) }
    /// Whether letters have anywhere to go: not behind a menu, the settings or a question.
    pub fn takes_words(&self) -> bool { matches!(self.over, Over::None | Over::Pal { .. }) && !(self.every.on && self.focus == Focus::Page) }
    /// A letter from the keyboard.
    pub fn typed(&mut self, c: char) {
        if c.is_control() || !self.takes_words() { return; }
        let mut b = [0; 4];
        self.write_in(c.encode_utf8(&mut b));
    }
    /// Text goes in where the keyboard is: from keys, an input method or a macro.
    pub fn write_in(&mut self, s: &str) {
        self.lit = true;
        if self.focus != Focus::Page { self.ring = None; let f = self.focus as usize; self.fields[f].put(s); self.field_changed(); return; }
        let (rev, id) = (self.doc().rev, self.doc().id);
        if self.doc().ro { return self.say(tr(RO)); }
        // The first letter of the password is not lost.
        if self.doc().shut { self.pal(Pal::Unlock, ""); return self.write_in(s); }
        if self.doc().locked {
            let d = self.d();
            let fine = d.hex && !d.part && s.chars().all(|c| d.hex_type(c));
            self.touched(rev, id);
            if !fine { let hex = self.doc().hex && !self.doc().part; self.say(if hex { tr("Only 0 to 9 and a to f fit here") } else { tr("This file cannot be changed here") }); }
            return;
        }
        if self.recording { match self.steps.last_mut() { Some(Rec::Type(t)) => t.push_str(s), _ => self.steps.push(Rec::Type(s.into())) } }
        let mut it = s.chars();
        let pairs = self.set.pairs && !self.recording && !self.playing && !self.quick;
        match (it.next(), it.next()) { (Some(c), None) => { let d = self.d(); if !(pairs && d.pair(c)) { d.typed(c); } } _ => self.d().insert(s, Why::Type) }
        self.touched(rev, id);
        self.suggest(false);
        if self.hint.is_some() || matches!(s, "(" | ",") { self.hint(false); }
    }
    /// Letters still being put together go in, where they were written, before anything else happens.
    pub fn commit(&mut self) { if !self.view.comp.is_empty() { let s = std::mem::take(&mut self.view.comp); self.write_in(&s); let h = self.window; self.call(move |_| unsafe { use windows_sys::Win32::UI::Input::Ime::*; let c = ImmGetContext(h as HWND); if !c.is_null() { ImmNotifyIME(c, NI_COMPOSITIONSTR, CPS_CANCEL, 0); ImmReleaseContext(h as HWND, c); } }); } }
}
