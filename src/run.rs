//! What every command and every click does.
use crate::words::{key, tr};
use crate::{app::*, doc::{Sel, Then, Why}, enc::{self, Eol}, find, lang::{self, Kind, LANGS}, md, os, store, tools, trouble, update, view::Paper};
use std::ops::Range;
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

/// How a click on the page of problems went. The page shows it until something else is said.
const COPIED: &str = key("Copied. Paste it wherever you ask for help.");
const NOT_COPIED: &str = key("That didn't work: another program is using the clipboard. Try again in a moment.");
const EMPTIED: &str = key("The list is empty now.");
const STUCK: &str = key("That didn't work, so nothing has changed. Another program may be using the list. Try again in a moment.");
const STARTED: &str = key("Zakki writes down problems from now on.");
const STOPPED: &str = key("Nothing is written down any more, and the list is empty.");
/// What changes the text, so a read-only tab says no to it.
const LICENCE: &str = key("Licence");
const CHANGES: &[&str] = &["undo", "redo", "cut", "duplicate", "delete-line", "cut-line", "join", "split", "line-up", "line-down", "swap-line", "line-above", "line-below", "comment", "indent", "unindent", "upper", "lower", "title", "sentence", "swap", "sort", "sort-down", "sort-number", "sort-length", "reverse", "dedupe", "no-empty", "trim", "trim-both", "tabs-to-spaces", "spaces-to-tabs", "number", "hidden", "format", "sheet-sort", "sheet-sort-down", "bold", "italic", "underline", "strike", "mono", "link-web", "highlight", "mark-menu", "remind", "remind-when", "task", "list", "heading", "date", "day", "base64", "unbase64", "url", "unurl", "match-cut", "match-keep", "column", "table", "hex-add", "hex-cut", "clear-finished", "restore-finished"];
const QUICK: &[&str] = &["undo", "redo", "cut", "copy", "paste", "paste-exact", "all", "duplicate", "delete-line", "cut-line", "copy-line", "line-up", "line-down", "join", "bold", "italic", "underline", "strike", "mono", "link-web", "highlight", "task", "list", "heading", "date", "day", "upper", "lower", "same-next", "same-all", "bigger", "smaller", "normal", "hidden", "table", "stick-off", "stick-open", "stick-hue"];

impl App {
    pub fn act(&mut self, a: Act) {
        match a {
            Act::Half => self.other_half(),
            Act::HalfShut(other) => { if !other { self.other_half(); } self.whole(); }
            Act::With(id) => if let Some(i) = self.find(id) { self.compare_with(i); },
            Act::WithFile(p) => self.compare_file(p),
            Act::RunLine(l, own) => self.start(&l, own),
            Act::Macro(n, drop) => self.use_macro(&n, drop),
            Act::NameMacro(n) => self.name_macro(&n),
            Act::NameLang(n) => self.make_lang(&n),
            Act::Column(q, n) => self.fill_column(&q, n),
            Act::Put(s) => self.put_in(&s),
            Act::Color(c) => { self.d().color = c; self.after.push(After::Keep); }
            Act::NameSet(n) => self.keep_set(&n),
            Act::Tabs(n, k) => self.use_set(&n, k),
            Act::DropFolder(p) => self.drop_folder(&p),
            Act::Spell(w, true) => crate::spell::learn(&w),
            Act::Spell(w, _) => if let Some((r, _)) = self.misspelt() { let (rev, id) = (self.doc().rev, self.doc().id); self.d().apply(vec![(r, w)], Then::End, Why::Other); self.touched(rev, id); },
            Act::Word(k) => self.take_word(k),
            Act::Tick(p, l, s) => self.tick(&p, l, &s),
            Act::At(p, l) => self.open_at(&p, l),
            Act::Unremind(p, s) => self.unremind(&p, &s),
            Act::Tag(t) => self.show_tag(&t),
            Act::Past(f) => self.show_past(&f),
            Act::Lost(f) => self.bring_back(&f),
            Act::Draft(f) => self.open_draft(&f),
            Act::Node(id) => if !self.turned.remove(&id) { self.turned.insert(id); },
            Act::Spot(p) => { self.every.on = false; self.focus = Focus::Page; let d = self.d(); let p = d.buf.floor(p); d.sels = vec![Sel::at(p)]; self.reveal(true); }
            Act::Snip(w) => self.put_snippet(&w),
            Act::Try(p) => { self.search.opt.regex = true; self.fields[0].set(&p); self.every.on = false; self.search.on = true; self.focus = Focus::Find; self.asked(); self.seek(); self.go_along(); }
            Act::Template(n) => self.use_template(&n),
            Act::NameTemplate(n) => self.name_template(&n),
            Act::Rename(n) => self.call_it(&n),
            Act::Day(n) => self.day_note(n),
            Act::Month(by) => { let (y, m, _) = crate::day::date(crate::day::today()); let now = y * 12 + m - 1; let to = if self.month == 0 { now } else { self.month } + by; self.month = if by == 0 || to == now { 0 } else { to }; }
            Act::Password => {} // Picked in the palette, below.
            Act::Divide | Act::Edge | Act::No | Act::Page | Act::Bar | Act::Map | Act::Gutter | Act::Grip(_) | Act::Roll(_) => {}
            Act::Away => { self.over = Over::None; self.catching = None; self.ring = None; self.focus = if self.every.on { Focus::Find } else { Focus::Page }; }
            Act::Do(id) => self.run(id),
            Act::Min => self.after.push(After::Command(SC_MINIMIZE)),
            Act::Max => self.after.push(After::Command(if self.maximized { SC_RESTORE } else { SC_MAXIMIZE })),
            Act::Close => self.leave(),
            Act::Again(s) => { self.over = Over::None; self.remind_as(&s); }
            Act::Mark(k) => { self.over = Over::None; self.highlight(k); }
            Act::Fold(l) => { self.d().fold(l); }
            Act::Remind(t) => { self.over = Over::None; self.remind_at(t); }
            Act::DayAsk(n, w) => self.pal(Pal::Day(n, w), ""),
            Act::DayPut(n, w, q) => self.day_put(n, w, &q),
            Act::Answer(save) => self.answer(save),
            Act::Tab(id) => { self.over = Over::None; if let Some(i) = self.find(id) { self.show(i); } }
            Act::Shut(id) => self.close(id),
            Act::Menu(n) => { let (x, y) = match &self.over { Over::Menu { x, y, .. } => (*x, *y), _ => (self.cv.w, self.cv.px(38.0)) }; self.menu(n, x, y); }
            Act::Pick(i) => {
                let a = match &self.over { Over::Menu { rows, .. } => rows.get(i).filter(|r| !r.dead).map(|r| r.act.clone()), Over::Pal { rows, .. } => rows.get(i).map(|r| r.act.clone()), _ => None };
                let Some(a) = a.filter(|a| *a != Act::No) else { return };
                if let (Act::Password, Over::Pal { kind, .. }) = (&a, &self.over) { let k = *kind; self.over = Over::None; self.focus = Focus::Page; return self.password(k); }
                if !matches!(a, Act::Menu(_)) { self.over = Over::None; if self.focus == Focus::Pal { self.focus = Focus::Page; } }
                self.act(a);
            }
            Act::Field(f) => self.focus = f,
            Act::Panel(p) => { self.set.panel = p; self.fields[Focus::Side as usize] = Field::default(); self.side_hits = None; self.rolls[0].top = 0; if p == 1 && self.set.folder.is_none() { self.run("open-folder"); } }
            Act::Open(p) => { self.over = Over::None; self.open(&p); }
            Act::Dir(p) => if !self.open_dirs.remove(&p) { self.open_dirs.insert(p); },
            Act::Line(l) => { self.every.on = false; self.focus = Focus::Page; let d = self.d(); let p = d.buf.line_start(l.min(d.buf.lines() - 1)); d.sels = vec![Sel::at(p)]; self.reveal(true); }
            Act::Opt(i) => { let o = &mut self.search.opt; match i { 0 => o.case = !o.case, 1 => o.word = !o.word, _ => o.regex = !o.regex } self.asked(); if self.every.on { self.search_all(); } }
            Act::Scope(0) => { self.every.on = false; self.search.on = true; self.focus = Focus::Find; self.asked(); }
            Act::Scope(s) => { self.every.scope = s - 1; self.every.on = true; self.focus = Focus::Find; self.every.hits.clear(); if !self.query().is_empty() { self.search_all(); } }
            Act::Found(f, usize::MAX) => if !self.every.shut.remove(&f) { self.every.shut.insert(f); },
            Act::Found(f, k) => self.go_found(f, k),
            Act::Drop(f) => if f < self.every.hits.len() { self.every.hits.remove(f); self.every.shut = self.every.shut.iter().filter(|s| **s != f).map(|s| if *s > f { s - 1 } else { *s }).collect(); },
            Act::Hush(n) => self.notices.retain(|x| x.n != n),
            Act::Set(k) => self.switch(k),
            Act::Theme(t) => self.choose_theme(t),
            Act::Speak(l) => self.speak(l),
            Act::Paper(p) => { self.set.paper = [Paper::Plain, Paper::Ruled, Paper::Grid][p as usize]; self.save_set(); }
            Act::Size(note, by) => { let s = if note { &mut self.set.note_size } else { &mut self.set.size }; *s = (*s + by as f32).clamp(8.0, 40.0); self.forget(); self.save_set(); }
            Act::Chapter(c) => { self.problems_anew(); self.chapter = c; self.rolls[2].top = 0; self.catching = None; }
            Act::Key(id) => self.catching = if self.catching == Some(id) { None } else { Some(id) },
            Act::KeyBack(id) => { self.set.keys.retain(|k| k.0 != id); self.save_set(); }
            Act::Preset(n) => { self.set.npp = n; self.save_set(); }
            Act::Lang(_) | Act::Enc(_, false) | Act::Eol(_) if self.doc().hex || self.doc().brief => self.say(tr("That is for text")),
            Act::Lang(lang::TEXT) if self.doc().lang != lang::TEXT && crate::bar::can_soften(self.doc()) => { self.show_txt(true); self.rename(self.cur); }
            Act::Lang(l) => { let id = self.doc().id; self.hush("txt", id); let d = self.d(); d.set_lang(l); (d.auto, d.detected) = (false, false); self.hush("detect", id); self.rename(self.cur); self.after.push(After::Keep); }
            Act::Enc(i, open) => {
                let (e, k) = (enc::ENCODINGS[i].1, self.cur);
                if open { if self.doc().dirty() { self.say(tr("Save or undo your changes first")); } else if self.doc().path.is_some() { self.load(k, Some(e)); } }
                else if self.doc().enc != e { let d = self.d(); d.enc = e; d.set_dirty(); d.rev += 1; self.say(fill!("It will be saved as {name}", name = e.name())); self.after.push(After::Keep); }
            }
            Act::Eol(i) => { let e = [Eol::Crlf, Eol::Lf, Eol::Cr][i as usize]; if self.doc().huge() { self.say(tr("This file is too big for that")); } else { self.d().set_eol(e); self.after.push(After::Keep); } }
            Act::Indent(i) => { let d = &mut self.tabs[self.cur].d; (d.spaces, d.tab) = INDENTS[i as usize]; (self.set.spaces, self.set.tab) = INDENTS[i as usize]; self.forget(); self.save_set(); }
            Act::Clip(i) => if let Some(c) = self.clips.get(i).cloned() { self.paste(&c, false); },
        }
    }
    /// The settings read the list of problems again, and what was said about it is over.
    fn problems_anew(&mut self) { self.problems = None; if self.problem_said().is_some() { self.said = None; } }
    /// How the last click on the page of problems went, and whether it worked.
    pub fn problem_said(&self) -> Option<(&'static str, bool)> { let s = &self.said.as_ref()?.0; [(COPIED, true), (NOT_COPIED, false), (EMPTIED, true), (STUCK, false), (STARTED, true), (STOPPED, true)].into_iter().find(|w| crate::words::is(s, w.0)).map(|w| (tr(w.0), w.1)) }
    fn switch(&mut self, k: &'static str) {
        if k == "problems" {
            let Some(on) = self.problems.take().map(|p| !p.on) else { return };
            return self.say(tr(match trouble::set_on(on) { false => STUCK, _ if on => STARTED, _ => STOPPED }));
        }
        if k == "notepad-line" {
            let ok = crate::setup::turn_notepad_menu();
            self.menu_line = crate::setup::notepad_menu();
            if !ok { self.say(tr("Windows or an antivirus did not allow it")); }
            return;
        }
        if k == "pin" { self.set.top = !self.set.top; if let Some(s) = &mut self.stick { s.top = self.set.top; s.save(); } self.after.push(After::Top(self.set.top)); return; }
        let s = &mut self.set;
        let v = match k { "follow" => &mut s.follow, "sums" => &mut s.sums, "middle" => &mut s.middle, "tint" => &mut s.tint, "peek" => &mut s.peek, "backup" => &mut s.backup, "bar" => &mut s.bar, "ask" => &mut s.ask, "insert" => &mut s.insert, "tidy" => &mut s.tidy, "detect" => &mut s.detect, "quick" => &mut s.quick, "back" => &mut s.back, "look" => &mut s.look, "by_itself" => &mut s.by_itself, "wrap" => &mut s.wrap, "numbers" => &mut s.numbers, "map" => &mut s.map, "marks" => &mut s.marks, "words" => &mut s.words, "side" => &mut s.side, "pairs" => &mut s.pairs, "hints" => &mut s.hints, "spell" => &mut s.spell, "tabs_side" => &mut s.tabs_side, "past" => &mut s.past, "warn" => &mut s.warn, "git" => &mut s.git, "sheet" => &mut s.sheet, "swatch" => &mut s.swatch, "soft" => &mut s.soft, _ => return };
        *v = !*v;
        let on = *v;
        match k { "backup" => self.back_up(true), "follow" => if on { match os::looks() { "sumi" => self.set.night = self.set.theme, "genko" => self.set.day = self.set.theme, _ => {} } }, "middle" => self.reveal(false), "insert" => if !on { for t in &mut self.tabs { t.d.over = false; } }, "quick" => self.call(|_| crate::quick::poke()), "past" => crate::past::ON.store(on, std::sync::atomic::Ordering::Relaxed), "wrap" | "marks" | "sheet" | "swatch" | "tint" | "soft" => self.forget(), "git" => { self.git.clear(); for t in &mut self.tabs { t.d.git = None; } let i = self.cur; self.git_look(i, true); } "tabs_side" => if on { (self.set.side, self.set.panel) = (true, 3); } else if self.set.panel == 3 { self.set.panel = 0; }, _ => {} }
        self.save_set();
    }
    /// Replaces each selection, or the whole text, by what `f` makes of it.
    fn turn(&mut self, f: impl Fn(&str) -> Option<String>) {
        let d = self.d();
        if d.locked || d.huge() { return; }
        let r = if d.sels.iter().all(|s| s.empty()) { vec![0..d.buf.len()] } else { let mut v: Vec<_> = d.sels.iter().map(|s| s.range()).collect(); v.sort_by_key(|r| r.start); v };
        match r.into_iter().map(|r| { let s = enc::with_eol(&f(&d.buf.slice(r.clone()))?, d.eol); Some((r, s)) }).collect::<Option<Vec<_>>>() { Some(e) => d.apply(e, Then::Select, Why::Other), None => self.say(tr("This text cannot be read that way")) }
    }
    pub fn check_task(&mut self, l: usize) {
        let d = self.d();
        let (a, s) = (d.buf.line_start(l), d.buf.line(l));
        let Some(i) = s.find('[').filter(|i| s.as_bytes().get(i + 2) == Some(&b']')) else { return };
        let new = if s.as_bytes()[i + 1] == b' ' { "x" } else { " " };
        if new == "x" && self.comes_again(&s) { return; }
        let d = self.d();
        d.apply(vec![(a + i + 1..a + i + 2, new.into())], Then::Stay, Why::Other);
        self.after.push(After::Keep);
    }
    /// Goes to a note by its title, and makes it if there is none.
    pub fn follow_link(&mut self, t: &str) {
        let t = t.split(['|', '#']).next().unwrap_or(t).trim().to_string();
        if t.is_empty() { return; }
        let l = t.to_lowercase();
        if let Some(id) = self.tabs.iter().find(|x| x.d.is_note() && x.d.name.to_lowercase() == l).map(|x| x.d.id) { return self.act(Act::Tab(id)); }
        if let Some(p) = self.notes.iter().find(|n| n.title.to_lowercase() == l || n.path.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == l)).map(|n| n.path.clone()) { self.open(&p); return; }
        let p = os::notes().join(format!("{}.md", store::file_name(&t)));
        if p.is_file() { self.open(&p); return; }
        self.blank();
        let d = self.d();
        d.auto = false;
        d.insert(&format!("# {t}\r\n\r\n"), Why::Other);
        let id = d.id;
        self.touched(0, id);
    }
    fn match_lines(&mut self, others: bool) -> Vec<usize> {
        if self.search.finder.is_none() { self.asked(); }
        self.search.on = true;
        self.seek();
        let d = &self.tabs[self.cur].d;
        let on: std::collections::BTreeSet<usize> = self.search.hits.iter().map(|r| d.buf.line_of(r.start)).collect();
        if others { (0..d.buf.lines()).filter(|l| !on.contains(l)).collect() } else { on.into_iter().collect() }
    }
    fn whole_lines(&self) -> String { let d = self.doc(); d.lines().into_iter().map(|l| d.buf.line(l) + d.eol.str()).collect() }

    pub fn run(&mut self, id: &'static str) {
        // The small window only edits. Closing it puts the note in the inbox.
        if self.quick && !QUICK.contains(&id) { if self.stick.is_some() { return; } if matches!(id, "close" | "quit" | "save") { self.after.push(After::Quit); } return; }
        if let Some(n) = id.strip_prefix("macro:") { return self.use_macro(n, false); }
        if self.doc().ro && CHANGES.contains(&id) { return self.say(tr(RO)); }
        let (rev, doc, i) = (self.doc().rev, self.doc().id, self.cur);
        match id {
            "ro" => { let d = self.d(); d.ro = !d.ro; let on = d.ro; self.say(if on { tr("This tab is read-only now") } else { tr("This tab can be changed again") }); self.after.push(After::Keep); }
            "hide" => { if self.d().hide_lines() { self.say(tr("Hidden. A click on “lines” brings them back.")); } else { self.say(tr("Select the lines first. The very first line always stays.")); } return; }
            "column" => if self.doc().locked { self.say(tr("This file cannot be changed here")) } else { self.pal(Pal::Column, "") },
            "chars" => self.pal(Pal::Chars, ""),
            "hint" => return self.hint(true),
            "spell" => { self.switch(id); let on = self.set.spell; self.say(if on { tr("Spelling is checked in notes") } else { tr("Spelling is not checked") }); }
            "tabs-side" => self.switch("tabs_side"),
            "hex-add" | "hex-cut" => if !self.d().hex_edit(id == "hex-add") { self.say(tr("That is for files shown as numbers")); },
            "paint1" => self.paint(1), "paint2" => self.paint(2), "paint3" => self.paint(3), "paint4" => self.paint(4), "paint5" => self.paint(5),
            "paint-off" => { self.d().paints.clear(); self.after.push(After::Keep); }
            "copy-rich" => self.copy_rich(),
            "export" => {
                let d = self.doc();
                if d.hex || d.buf.len() > 8 << 20 { return self.say(tr("That is for text that is not too big")); }
                let (name, dir) = (format!("{}.html", store::file_name(&d.name)), d.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()));
                self.call(move |h| { let v = os::ask(h, os::Ask::Save(name), dir.as_deref()); crate::with(h, |a| if let (Some(p), Some(i)) = (v.first(), a.find(doc)) { if a.has(p).is_some() { a.say(tr("That file is open here. Choose another name.")); } else { a.show(i); a.export(p); } }); })
            }
            "tab-color" => self.pal(Pal::Color, ""),
            "set-keep" => self.pal(Pal::SetName, ""),
            "sets" | "sets-only" | "set-drop" => if App::sets().is_empty() { self.say(tr("No sets of tabs are kept yet")); } else { self.pal(Pal::Sets(match id { "sets" => 0, "sets-only" => 1, _ => 2 }), ""); },
            "add-folder" => { let dir = self.set.folder.clone(); self.call(move |h| { let v = os::ask(h, os::Ask::Folder, dir.as_deref()); crate::with(h, |a| if let Some(p) = v.into_iter().next() { a.add_folder(p); if a.every.on { a.search_all(); } }); }) }
            "drop-folder" => if self.set.folder.is_none() { self.say(tr("No folder is open")); } else { self.pal(Pal::Folders, ""); },
            "npp-macros" => { let (n, odd) = self.npp_macros(); self.say(if n + odd == 0 { tr("No new macros were found").into() } else { crate::words::sentences(&[&count!("{n} macros came over.", n), &if odd > 0 { count!("{n} of them use something that Zakki does not have.", odd) } else { String::new() }]) }); }
            "new" => self.blank(),
            "open" => { let dir = self.doc().path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()); self.call(move |h| { let v = os::ask(h, os::Ask::Open, dir.as_deref()); crate::with(h, |a| for p in v { a.open(&p); }); }) }
            "open-folder" => { let dir = self.set.folder.clone(); self.call(move |h| { let v = os::ask(h, os::Ask::Folder, dir.as_deref()); crate::with(h, |a| if let Some(p) = v.first() { a.open(p); a.save_set(); if a.every.on { a.search_all(); } } else if a.set.folder.is_none() { a.set.panel = 0; }); }) }
            "go" => self.pal(Pal::Go, ""),
            "commands" => self.pal(Pal::Go, ">"),
            "line" => self.pal(Pal::Go, ":"),
            "symbol" => self.pal(Pal::Go, "@"),
            "save" => if self.save(i) { self.say(tr("Saved")); },
            "save-over" => if let Some(p) = self.doc().path.clone() { if self.write(i, &p) { self.say(tr("Saved")); } },
            "save-all" => { let mut n = 0; for k in 0..self.tabs.len() { if self.tabs[k].d.dirty() && self.tabs[k].d.path.is_some() && self.save(k) { n += 1; } } self.say(count!("{n} files saved", n)); }
            "save-utf8" => { self.d().enc = enc::UTF8; if self.save(i) { self.say(tr("Saved as UTF-8")); } }
            "save-as-utf8" => { self.d().enc = enc::UTF8; self.run("save-as") }
            "save-as" => {
                let d = self.doc();
                let name = match &d.path { Some(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(), None => format!("{}.{}", store::file_name(&d.name), LANGS[d.lang].ext.split(' ').find(|e| !e.is_empty() && !e.starts_with('/')).unwrap_or("txt")) };
                let dir = d.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf());
                self.call(move |h| { let v = os::ask(h, os::Ask::Save(name), dir.as_deref()); crate::with(h, |a| if let (Some(p), Some(i)) = (v.into_iter().next(), a.find(doc)) { a.save_to(i, p); if a.tabs[i].d.dirty() { a.then_close = None; } a.save_and_go(); } else { a.then_close = None; }); })
            }
            "save-admin" => {
                // The administrator's start of Zakki writes exactly these bytes, or nothing.
                let d = self.doc();
                let (Some(p), Some(b)) = (d.path.clone(), store::bytes(d)) else { return };
                let tmp = os::home().join(format!("save-{}.tmp", d.id));
                let args = format!("--put {} \"{}\" \"{}\"", os::hex(&os::sha256(&b)), tmp.display(), p.display());
                if std::fs::write(&tmp, &b).is_err() { return; }
                self.call(move |h| { let ok = std::env::current_exe().ok().and_then(|e| os::run_wait(h, "runas", &e, &args)) == Some(0); let _ = std::fs::remove_file(&tmp); crate::with(h, |a| match a.find(doc) { Some(i) if ok => { let d = &mut a.tabs[i].d; (d.disk, d.gone) = (store::disk(&p), false); d.set_saved(); d.kept = d.rev; a.hush("save", doc); a.say(tr("Saved")); } _ => a.say(tr("Not saved")) }); })
            }
            "close" => self.close(doc),
            "close-lose" => { self.drop_tab(i); }
            "close-others" | "close-right" | "close-saved" => { let v: Vec<u64> = self.tabs.iter().enumerate().filter(|(k, t)| !t.d.pinned && match id { "close-others" => t.d.id != doc, "close-right" => *k > i, _ => !t.d.dirty() && t.d.path.is_some() }).map(|t| t.1.d.id).collect(); self.close_all(v); }
            "reopen" => self.reopen(),
            "pin" => { let d = self.d(); d.pinned = !d.pinned; let on = d.pinned; let t = self.tabs.remove(i); let n = self.tabs.iter().filter(|t| t.d.pinned).count(); let at = if on { n } else { n.max(i.min(self.tabs.len())) }; self.tabs.insert(at, t); self.cur = at; if let Some(p) = self.tabs[at].d.path.clone().filter(|p| store::in_notes(p)) { self.set.pins.retain(|q| !find::same(q, &p)); if on { self.set.pins.push(p); } self.set.save(); } self.after.push(After::Keep); }
            "reload" => if self.doc().dirty() { self.tell("changed", doc, true, tr("Loading the file drops the changes in this tab. Undo brings them back."), &[(tr("Load the file"), "load"), (tr("Keep mine"), "keep-mine")]); } else { self.load(i, None); self.say(tr("Loaded again")); },
            "load" => self.load(i, None),
            "wake" => { self.rouse(i); if !self.told("unread", doc) { self.show(i); } }
            "keep-mine" => { let d = self.d(); d.disk = d.path.as_deref().and_then(store::disk); d.set_dirty(); d.rev += 1; self.hush("changed", doc); self.after.push(After::Keep); }
            "keep-note" => { let d = self.d(); d.set_lang(lang::NOTE); (d.auto, d.detected) = (false, false); self.hush("detect", doc); self.rename(i); self.after.push(After::Keep); }
            "reveal" => if let Some(p) = self.doc().path.clone() { self.call(move |h| os::reveal(h, &p)); },
            "copy-path" => if let Some(p) = self.doc().path.clone() { self.copied(p.display().to_string()); self.say(tr("Path copied")); },
            "copy-name" => { let d = self.doc(); let n = d.path.as_ref().and_then(|p| p.file_name()).map_or(d.name.clone(), |n| n.to_string_lossy().into_owned()); self.copied(n); self.say(tr("Name copied")); }
            "delete-file" => if let Some(p) = self.doc().path.clone() { self.call(move |h| { crate::past::deleted(&p); let ok = os::recycle(&p); crate::with(h, |a| { if ok { a.notes.retain(|n| n.path != p); if let Some(i) = a.find(doc) { a.drop_tab(i); } } a.say(if ok && store::in_notes(&p) { tr("Deleted. “Deleted notes” in the Notes menu brings it back.") } else if ok { tr("Moved to the Recycle Bin") } else { tr("It could not be deleted") }); }); }) },
            "split-right" => self.halve(false),
            "split-down" => self.halve(true),
            "split-go" => if self.split.is_some() { self.other_half() } else { self.say(tr("The window is not split. Ctrl+\\ splits it.")) },
            "split-move" => self.move_over(),
            "split-both" => if let Some(s) = &mut self.split { s.both = !s.both; let on = s.both; self.say(if on { tr("Both halves scroll together") } else { tr("Each half scrolls by itself") }); self.after.push(After::Keep); } else { self.say(tr("The window is not split. Ctrl+\\ splits it.")); },
            // Two texts side by side are the ones that are meant.
            "compare" => match self.split.as_ref().filter(|s| s.id != doc && self.compare.is_none()).and_then(|s| self.find(s.id)).filter(|o| !self.tabs[*o].d.brief) { Some(o) => self.compare_with(o), None => self.pal(Pal::Compare, "") },
            "compare-file" => { let dir = self.doc().path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()); self.call(move |h| { let v = os::ask(h, os::Ask::Open, dir.as_deref()); crate::with(h, |a| if let Some(p) = v.into_iter().next() { a.compare_file(p); }); }) }
            "compare-saved" => if self.doc().key.is_some() { self.say(tr("Locked notes are saved by themselves")); } else { self.compare_saved() },
            "compare-clip" => match os::clip_get(self.window as HWND) { Some(s) => { let d = crate::doc::Doc::new(&enc::with_eol(&s, self.doc().eol)); self.compare_text(d, tr("Copied text").into()); } None => self.say(tr("There is no text on the clipboard")) },
            "compare-off" => self.compare_off(),
            "diff-next" => self.difference(true),
            "diff-prev" => self.difference(false),
            "diff-take" => self.take_over(),
            "diff-spaces" => if let Some(c) = &mut self.compare { c.spaces = !c.spaces; c.due = true; c.again(); },
            "words" => self.suggest(true),
            "hex" => {
                let d = self.doc();
                let Some(p) = d.path.clone().filter(|_| !d.gone) else { return self.say(tr("Save the file first")) };
                if d.dirty() { return self.say(tr("Save or undo your changes first")); }
                let hex = !d.hex;
                if !hex && enc::open(&p, None).is_ok_and(|o| o.hex) { return self.say(tr("This file is not text, so it stays as numbers")); }
                let d = self.d();
                // It is read again, the other way.
                let was = (d.hex, d.locked, d.rev);
                (d.hex, d.locked) = (hex, true);
                self.load(i, None);
                // It could not be read. The tab still has its text, so it must not be taken for numbers.
                if self.doc().rev == was.2 { let d = self.d(); (d.hex, d.locked) = (was.0, was.1); return; }
                if !hex { let d = self.d(); d.lang = lang::by_file(&App::name(d), "").unwrap_or(lang::TEXT); d.guess_indent(); }
                if self.doc().hex { let part = self.doc().part; self.told_hex(doc, part); }
                self.after.push(After::Keep);
                return;
            }
            "own-lang" => self.pal(Pal::LangName, ""),
            "add-lang" => self.call(move |h| { let v = os::ask(h, os::Ask::Open, None); crate::with(h, |a| if !v.is_empty() { let n = a.take_langs(&v); a.say(if n == 0 { tr("That is not a language file of Notepad++").into() } else { count!("{n} language files added", n) }); }); }),
            "langs-folder" => self.call(|h| { let _ = std::fs::create_dir_all(App::langs_dir()); os::reveal(h, &App::langs_dir()); }),
            "npp" => self.from_npp(),
            "npp-no" => self.hush("npp", 0),
            "run" => { let l = self.run_line(); self.pal(Pal::Run, &l); }
            "run-again" => match self.ran.clone() { Some((l, own, _)) => self.start(&l, own), None => self.run("run") },
            "run-stop" => if self.running() { self.stop_run(); } else { self.say(tr("Nothing is running")); },
            "macro-save" => if self.steps.is_empty() { self.say(tr("Record a macro first")); } else { self.pal(Pal::MacroName, ""); },
            "macros" | "macro-delete" => if self.macros.is_empty() { self.say(tr("No macros are kept yet")); } else { self.pal(if id == "macros" { Pal::Macros } else { Pal::MacroDrop }, ""); },
            "print" => { let d = self.doc(); if d.buf.len() > 8 << 20 { self.say(tr("This file is too big to print")); return; } let (t, n, tab, code) = (d.buf.all(), d.name.clone(), d.tab, !d.is_note() && !(d.soft && d.txt != lang::Txt::Even)); self.call(move |h| crate::print::print(h, &t, &n, tab, code)) }
            "tab-last" => { let (v, k) = self.walk.take().unwrap_or_else(|| (self.used.iter().rev().copied().collect(), 0)); let k = (k + 1) % v.len().max(1); let to = v.get(k).and_then(|d| self.find(*d)); self.walk = Some((v, k)); if let Some(t) = to { self.show(t); } }
            "tab-next" => self.show((i + 1) % self.tabs.len()),
            "tab-prev" => self.show((i + self.tabs.len() - 1) % self.tabs.len()),
            "today" => self.day_note(crate::day::today()),
            "compare-git" => self.compare_git(),
            "compare-folders" => self.ask_folders(),
            "snippets" => self.edit_snippets(),
            "snippet" => if crate::snip::list(self.doc().lang).is_empty() { self.say(tr("No snippets for this language. “Edit your snippets” makes one.")); } else { self.pal(Pal::Snips, ""); },
            "error-next" => self.next_place(true),
            "error-prev" => self.next_place(false),
            "regex" => { let q = if self.search.opt.regex { self.query().to_string() } else { String::new() }; self.pal(Pal::Regex, &q); }
            "sift-errors" => self.sift(crate::doc::Sift::Errors),
            "sift-warn" => self.sift(crate::doc::Sift::Warnings),
            "sift-match" => { if self.search.finder.is_none() { self.asked(); } match self.search.finder.clone() { Some(f) => self.sift(crate::doc::Sift::Match(f)), None => self.open_find(false) } }
            "sift-off" => { self.d().fold_all(false); self.hush("sift", doc); self.reveal(true); }
            "json-path" => { self.treed(); let at = self.doc().main().h; match crate::tree::way(&self.tree.1.clone(), at).filter(|_| LANGS[self.doc().lang].id == "json") { Some(w) => { self.say(fill!("Copied: {w}", w = w)); self.copied(w); } None => self.say(tr("That is for a value in JSON")) } }
            "sheet" => { self.switch(id); let on = self.set.sheet; self.say(if on { tr("CSV files are shown with their columns lined up") } else { tr("CSV files are shown as they are") }); }
            "sheet-menu" => { let (x, y) = self.hover; self.menu("sheet", x, y); }
            "sheet-sort" | "sheet-sort-down" => match self.column() {
                Some((k, n)) if !self.doc().locked && self.doc().buf.len() < 64 << 20 => { let (t, head) = crate::code::sorted(&self.doc().buf.all(), lang::sep(self.doc().lang), k, id == "sheet-sort-down"); let was = self.doc().buf.line_of(self.doc().main().h); self.d().rewrite_as(t);
                    // The caret stays in its column, so that it can be sorted the other way round.
                    let (a, sep, d) = (self.doc().buf.line_start(was), lang::sep(self.doc().lang), self.d()); let s = d.buf.line(was); if let Some(c) = crate::code::cells(&s, sep, 0).0.get(k) { d.sels = vec![Sel::at(a + c.start)]; }
                    self.say(if head { fill!("Sorted by {n}. The first line stayed on top.", n = n) } else { fill!("Sorted by column {n}", n = k + 1) }); }
                _ => self.say(tr("That is for CSV files")),
            },
            "timeline" => self.timeline(),
            "past-take" => self.take_past(),
            "lost" => self.lost(),
            "drafts" => self.recovered_drafts(),
            "past-clear" => self.tell("clear", 0, true, tr("This deletes every earlier version and every deleted note that Zakki keeps. Your files and notes stay as they are."), &[(tr("Delete them"), "past-clear-now")]),
            "past-clear-now" => { let ok = crate::past::clear(); self.hush("clear", 0); self.say(if ok { tr("All earlier versions are deleted") } else { tr("Some could not be deleted") }); }
            "warn-off" => { self.set.warn = false; self.set.save(); self.hush("held", doc); self.run("paste"); }
            "clear-finished" | "restore-finished" => {
                let d = self.doc();
                if !d.dresses() || d.part || d.locked || d.ro || d.huge() || d.hex || d.brief || d.sift.is_some() {
                    return self.say(tr("Open an editable note or text file first."));
                }
                if d.buf.len() > 16 << 20 { return self.say(tr("This note is too large to archive tasks safely.")); }
                let restore = id == "restore-finished";
                let (text, count, fold) = match crate::notes::finished_tasks(&d.buf.all(), d.eol.str(), restore) {
                    Ok(result) => result, Err(why) => return self.say(why),
                };
                let d = self.d();
                let caret = fold.and_then(|n| text.match_indices('\n').nth(n.saturating_sub(1)).map(|(a, _)| a + 1)).unwrap_or(0);
                d.apply(vec![(0..d.buf.len(), text)], Then::At(vec![Sel::at(caret)]), Why::Other);
                if let Some(line) = fold { d.folds.push((line, d.buf.lines() - 2)); d.folds.sort(); }
                self.say(if restore { count!("{n} tasks brought back in this note. Ctrl+Z to undo.", count) } else { count!("{n} tasks archived in this note. Ctrl+Z to undo.", count) });
            }
            "tasks" | "calendar" => { self.set.side = true; self.month = 0; self.act(Act::Panel(if id == "tasks" { 4 } else { 5 })); }
            "tags" => if self.tags().is_empty() { self.say(tr("No tags yet. Write #home in a note to make one.")); } else { self.pal(Pal::Tags, ""); },
            "template" => self.pal(Pal::Templates, ""),
            "template-keep" => if self.doc().buf.len() == 0 || self.doc().shut || self.doc().key.is_some() { self.say(tr("Write the note first")); } else { let n = self.doc().name.clone(); self.pal(Pal::TemplateName, &n); },
            "templates-folder" => self.call(|h| { let d = crate::notes::templates_dir(); let _ = std::fs::create_dir_all(&d); os::reveal(h, &d); }),
            "rename" => { let d = self.doc(); let n = match &d.path { Some(p) if store::secret(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), _ => d.name.clone() }; self.pal(Pal::Rename, &n); self.fields[Focus::Pal as usize].a = 0; }
            "table" => self.make_table(),
            "stick" => {
                self.keep_tab(i, true);
                let d = self.doc();
                match d.path.clone().filter(|p| d.is_note() && !d.shut && d.key.is_none() && !d.gone && store::in_notes(p)) { None => self.say(tr("Write a note first. Locked notes stay off the desktop.")), Some(p) if crate::stick::of(&p).is_some() => { let Some(_guard) = crate::stick::finish_before_lock(&p, d.dirty()) else { return self.say(tr("Check the sticky note for unsaved changes first.")); }; crate::stick::drop_it(&p); self.say(tr("Off the desktop. The note is still here.")); } Some(p) => { crate::stick::put_up(&p); self.call(|_| crate::quick::poke()); } }
            }
            "stick-off" => self.stick_off(),
            "stick-hue" => if let Some(s) = &mut self.stick { s.hue = s.hue % 5 + 1; s.save(); },
            "stick-open" => { self.keep(false); if let (Some(p), Ok(e)) = (self.doc().path.clone(), std::env::current_exe()) { self.call(move |_| if let Some(p) = os::start(&e, &format!("\"{}\"", p.display())) { unsafe { AllowSetForegroundWindow(p); } }); } }
            "draft-lock" => self.move_draft(doc),
            "lock" => if self.doc().is_note() && !self.doc().shut && self.doc().key.is_none() && self.doc().buf.len() > 0 { self.hiding = None; self.pal(Pal::Lock(false), ""); } else { self.say(tr("Write the note first")); },
            "unlock" => if self.doc().shut { self.pal(Pal::Unlock, ""); },
            "lock-now" => self.relock(),
            "lock-off" => self.lock_off(),
            "inbox" => { let p = os::notes().join("Inbox.md"); if !p.exists() { let _ = std::fs::create_dir_all(os::notes()); let _ = std::fs::write(&p, "# Inbox\r\n"); } self.open(&p); }
            "links" => { self.keep(false); self.pal(Pal::Links, ""); if matches!(&self.over, Over::Pal { rows, .. } if rows.is_empty()) { self.act(Act::Away); self.say(tr("No note links here")); } }

            "undo" | "redo" => if !self.d().undo(id == "undo") { self.say(if id == "undo" { tr("Nothing to undo") } else { tr("Nothing to redo") }); },
            "cut" => { let s = self.doc().copy().0; self.copied(s); self.d().cut(); }
            "copy" => { let s = self.doc().copy().0; self.copied(s); }
            "copy-line" => { let s = self.whole_lines(); self.copied(s); }
            "cut-line" => { let s = self.whole_lines(); self.copied(s); self.d().delete_lines(); }
            "paste" | "paste-exact" => match os::clip_get(self.window as HWND) { Some(s) => return if !self.risky(&s) { self.paste(&s, id == "paste-exact") }, None => if id == "paste" && self.paste_picture() { return; } else { self.say(tr("There is no text on the clipboard")) } },
            "paste-old" => self.pal(Pal::Clips, ""),
            "all" => { let d = self.d(); d.sels = vec![Sel::new(0, d.buf.len())]; return; }
            "duplicate" => self.d().duplicate(),
            "delete-line" => self.d().delete_lines(),
            "line-up" => self.d().move_lines(false),
            "line-down" => self.d().move_lines(true),
            "swap-line" => { let d = self.d(); let l = d.buf.line_of(d.main().h); if l > 0 { let (a, b, e) = (d.buf.line(l - 1), d.buf.line(l), d.buf.slice(d.buf.line_end(l - 1)..d.buf.line_start(l))); d.apply(vec![(d.buf.line_start(l - 1)..d.buf.line_end(l), format!("{b}{e}{a}"))], Then::End, Why::Other); } }
            "line-above" | "line-below" => { let d = self.d(); let l = d.buf.line_of(d.main().h); if id == "line-above" { let p = d.buf.line_start(l); let e = d.eol.str(); d.apply(vec![(p..p, e.into())], Then::At(vec![Sel::at(p)]), Why::Other); } else { d.sels = vec![Sel::at(d.buf.line_end(l))]; d.enter(); } }
            "split" => self.turn(|s| Some(tools::split(s, 80))),
            "comment" => if !self.d().comment() { self.say(fill!("{name} has no comments", name = lang::name(self.doc().lang))); },
            "indent" => self.d().indent(false),
            "unindent" => self.d().indent(true),
            "same-next" | "same-all" => {
                let d = self.d();
                let m = d.main();
                if m.empty() { let w = d.word(m.h); d.sels = vec![Sel::new(w.start, w.end)]; if id == "same-next" { return; } }
                let r = d.main().range();
                let w = d.buf.slice(r.clone());
                if w.is_empty() || d.huge() { return; }
                let t = d.buf.all();
                if id == "same-all" { d.sels = t.match_indices(&w).take(10_000).map(|(i, _)| Sel::new(i, i + w.len())).collect(); }
                else if let Some(p) = t[r.end..].find(&w).map(|i| r.end + i).or_else(|| t.find(&w)) { if !d.sels.iter().any(|s| s.range().start == p) { d.sels.push(Sel::new(p, p + w.len())); } }
                d.tidy();
                return self.reveal(true);
            }
            "caret-up" | "caret-down" => { let o = self.opts(); let d = &mut self.tabs[i].d; let m = d.main(); let n = self.view.vertical(&mut self.cv, d, Sel { a: m.h, ..m }, if id == "caret-up" { -1 } else { 1 }, &o); d.sels.push(Sel { a: n.h, ..n }); d.tidy(); return self.reveal(false); }
            "bracket" => { let d = self.d(); if let Some((_, b)) = d.bracket(d.main().h) { d.sels = vec![Sel::at(b)]; self.reveal(true); } else { self.say(tr("No bracket here")); } }
            "overtype" => { let d = self.d(); d.over = !d.over; }
            "upper" | "lower" | "title" | "sentence" | "swap" => self.d().run_letters(id),
            "sort" | "sort-down" | "sort-number" | "sort-length" | "reverse" | "dedupe" | "no-empty" | "trim" | "trim-both" | "join" | "tabs-to-spaces" | "spaces-to-tabs" => {
                if self.doc().huge() { self.say(tr("This file is too big for that")); return; }
                match self.d().run_lines(id) { Some((a, b)) if b < a && id != "join" => self.say(count!("{n} lines removed", a - b)), Some((_, b)) if id != "join" => self.say(count!("{n} lines", b)), _ => {} }
            }
            "number" => { let d = self.d(); let v = d.lines(); let v = if v.len() > 1 { v } else { (0..d.buf.lines()).collect() }; let w = v.len().to_string().len(); let e = v.iter().enumerate().map(|(n, l)| { let p = d.buf.line_start(*l); (p..p, format!("{:>w$}. ", n + 1)) }).collect(); d.apply(e, Then::Stay, Why::Other); }
            "hidden" => { let mut n = 0; let d = self.d(); if !d.huge() { let t = d.buf.all(); let e: Vec<_> = t.char_indices().filter(|(_, c)| enc::hidden(*c)).map(|(i, c)| (i..i + c.len_utf8(), String::new())).collect(); n = e.len(); d.apply(e, Then::Stay, Why::Other); } self.hush("paste", doc); self.say(count!("{n} invisible characters removed", n)); }
            "format" => {
                let d = self.doc();
                if d.buf.len() > 64 << 20 { self.say(tr("This file is too big to format")); return; }
                let (t, step, name) = (d.buf.all(), d.tab, LANGS[d.lang].id);
                let name = if matches!(LANGS[d.lang].kind, Kind::Note | Kind::Text) { match t.trim_start().chars().next() { Some('{' | '[') => "json", Some('<') => "xml", _ => name } } else { name };
                let r = match (name, LANGS[lang::by_id(name)].kind) { ("json", _) => tools::json(&t, step), (_, Kind::Markup) => tools::markup(&t, step, name != "xml"), ("css", _) => tools::css(&t, step), _ => { self.say(tr("Zakki formats JSON, XML, HTML and CSS")); return } };
                match r { Ok(s) => { if s != t.replace("\r\n", "\n") { self.d().rewrite(&s); } self.say(tr("Formatted")); } Err(l) => { self.say(fill!("Not formatted: there is a mistake on line {l}", l = l)); return self.act(Act::Line(l.saturating_sub(1))); } }
            }
            "bold" => self.dress(md::Style::Bold),
            "italic" => self.dress(md::Style::Italic),
            "highlight" => { let k = self.set.hue; self.highlight(k); }
            "mark-menu" => self.mark_menu(),
            "remind-when" => self.remind_ask(),
            "underline" => self.dress(md::Style::Under),
            "strike" => self.dress(md::Style::Strike),
            "mono" => self.dress(md::Style::Code),
            "link-web" => self.link_words(),
            "task" => { let d = self.doc(); let (r, t) = (d.main().range(), d.dresses()); let l = d.buf.line_of(d.main().h); if d.buf.line_of(r.start) == d.buf.line_of(r.end) && d.sels.len() == 1 && matches!(md::kind(&d.buf.line(l), 0).0, md::Line::Task(_)) { self.style_txt(t); self.check_task(l); } else { self.lines_as("task"); } }
            "date" => { let t = format!("{} {}", date("HH:mm"), date("")); self.d().insert(&t, Why::Other); }
            "day" => { let t = date(""); self.d().insert(&t, Why::Other); }
            "base64" => self.turn(|s| Some(tools::base64(s.as_bytes()))),
            "unbase64" => self.turn(|s| String::from_utf8(tools::unbase64(s)?).ok()),
            "url" => self.turn(|s| Some(tools::url(s))),
            "unurl" => self.turn(tools::unurl),
            "md5" | "sha1" | "sha256" => { let d = self.doc(); if d.huge() { return self.say(tr("This file is too big for that")); } let m = d.main().range(); let t = if m.is_empty() { d.buf.all() } else { d.buf.slice(m) }; let s = os::hash(id, t.as_bytes()); self.copied(s.clone()); self.say(fill!("Copied: {s}", s = s)); }

            "find" => self.open_find(false),
            "replace" => if self.search.on && self.search.replace && self.focus == Focus::Find { self.focus = Focus::With; } else { self.open_find(true); },
            "find-off" => { self.search.on = false; self.search.replace = false; self.focus = Focus::Page; }
            "with" => self.search.replace = !self.search.replace,
            "next" => self.jump(true),
            "prev" => self.jump(false),
            "next-this" => { let d = self.doc(); let m = d.main(); let r = if m.empty() { d.word(m.h) } else { m.range() }; let s = d.buf.slice(r); self.fields[0].set(&s); self.asked(); self.jump(true); }
            "swap-one" => self.swap(false),
            "swap-every" => self.swap(true),
            "swap-files" => self.swap_all(),
            "everywhere" => { self.take_words(); if !self.every.on && self.every.scope == 0 { self.every.scope = if self.doc().is_note() || self.set.folder.is_none() { 1 } else { 2 }; } self.every.on = true; self.focus = Focus::Find; if !self.query().is_empty() { self.search_all(); } }
            "every-off" => { self.every.on = false; self.focus = Focus::Page; }
            "undo-files" => {
                let (mut n, mut left) = (0, 0);
                for (p, b, now) in std::mem::take(&mut self.every.undo) {
                    // What was written since then is worth more than the undo.
                    let tab = self.has(&p);
                    if now.is_none() || std::fs::read(&p).ok().map(|b| os::sha256(&b)) != now || tab.is_some_and(|i| self.tabs[i].d.dirty()) { left += 1; continue; }
                    if os::write(&p, true, |w| w.write_all(&b)).is_ok() { n += 1; } else { left += 1; }
                    if let Some(i) = tab { self.check(i); }
                }
                self.hush("files", 0);
                self.say(crate::words::sentences(&[&count!("{n} files put back.", n), &if left > 0 { count!("{n} files changed since then, so they stay as they are.", left) } else { String::new() }]));
                self.read_notes();
            }
            "match-all" => { if self.search.finder.is_none() { self.asked(); } self.seek(); let v: Vec<Sel> = self.search.hits.iter().take(10_000).map(|r| Sel::new(r.start, r.end)).collect(); if !v.is_empty() { self.d().sels = v; self.focus = Focus::Page; return self.reveal(true); } }
            "match-mark" => { let v = self.match_lines(false); let n = v.len(); self.d().marks.extend(v); self.say(count!("{n} lines bookmarked", n)); }
            "match-copy" => { let v = self.match_lines(false); let d = self.doc(); let s: String = v.iter().map(|l| d.buf.line(*l) + d.eol.str()).collect(); self.copied(s); self.say(count!("{n} lines copied", v.len())); }
            "match-cut" | "match-keep" => {
                if self.query().is_empty() { return self.open_find(false); }
                let v = self.match_lines(id == "match-keep");
                if self.search.busy { return self.say(tr("Still counting the matches. Try again in a moment.")); }
                if self.search.hits.len() >= find::MOST || self.search.finder.as_ref().is_some_and(|f| f.gave_up()) { return self.say(tr("There are too many matches for this. Nothing was changed.")); }
                let d = self.d();
                let n = d.buf.lines();
                if v.len() == n && id == "match-keep" { return self.say(tr("No line has a match")); }
                let mut e: Vec<(Range<usize>, String)> = vec![];
                for l in &v { let r = d.buf.line_start(*l)..if l + 1 < n { d.buf.line_start(l + 1) } else { d.buf.len() }; match e.last_mut() { Some(p) if p.0.end == r.start => p.0.end = r.end, _ => e.push((r, String::new())) } }
                d.apply(e, Then::Stay, Why::Other);
                self.say(count!("{n} lines removed", v.len()));
            }
            "bookmark" => { let d = self.d(); for l in d.lines() { if !d.marks.remove(&l) { d.marks.insert(l); } } self.after.push(After::Keep); }
            "bookmark-next" | "bookmark-prev" => { let d = self.doc(); let l = d.buf.line_of(d.main().h); let to = if id == "bookmark-next" { d.marks.range(l + 1..).next().or(d.marks.first()) } else { d.marks.range(..l).next_back().or(d.marks.last()) }.copied(); match to { Some(l) => return self.act(Act::Line(l)), None => self.say(tr("No bookmarks in this file")) } }
            "bookmark-clear" => self.d().marks.clear(),

            "as-note" => { if !crate::bar::can_soften(self.doc()) { return self.say(tr("This is for text files")); } let on = !self.doc().soft; self.show_txt(on); self.say(if on { tr("Shown like a note from now on") } else { tr("Shown like code from now on") }); }
            "styled" => { if !self.doc().is_txt() { return self.say(tr("This is for text files")); } let on = !self.doc().styled; self.style_txt(on); self.say(if on { tr("Bold words and lists are shown here") } else { tr("Every sign is shown as it is") }); }
            "list" | "heading" => self.lines_as(id),
            "remind" => self.remind_menu(),
            "text-more" => { let (x, y) = self.hits.iter().find(|h| h.1 == Act::Do("text-more")).map_or((self.cv.w / 2, self.cv.px(60.0)), |h| (h.0.x, h.0.bottom() + 2)); self.menu("text-more", x, y); }
            "side" | "bar" | "wrap" | "numbers" | "map" | "marks" => self.switch(id),
            "notes" | "folder" | "outline" | "tab-list" => { self.set.side = true; self.act(Act::Panel(match id { "notes" => 0, "folder" => 1, "outline" => 2, _ => 3 })); }
            "bigger" => self.zoomed(1),
            "smaller" => self.zoomed(-1),
            "normal" => { self.zoom = 1.0; self.forget(); }
            "fold" => { let d = self.d(); let mut l = d.buf.line_of(d.main().h); while l > 0 && d.fold_end(l).is_none() && !d.folds.iter().any(|f| f.0 == l) { l -= 1; } d.fold(l); self.reveal(false); }
            "fold-all" => { self.d().fold_all(true); self.reveal(false); }
            "unfold-all" => { self.d().fold_all(false); self.reveal(false); }
            "top" => { self.set.top = !self.set.top; self.after.push(After::Top(self.set.top)); self.save_set(); }
            "focus" => { self.calm = !self.calm; if self.calm { self.say(tr("Shift+F11 brings everything back")); } }
            "full" => { self.full = !self.full; self.after.push(After::Full(self.full)); }
            "follow" => { self.follow = if self.follow == Some(doc) || self.doc().path.is_none() { None } else { let d = self.d(); d.sels = vec![Sel::at(d.buf.len())]; self.reveal(false); self.say(tr("Following the end of this file")); Some(doc) }; self.after.push(After::Keep); }
            "theme" => self.pal(Pal::Theme, ""),
            "speak" => self.pal(Pal::Speak, ""),
            "my-theme" => self.my_theme(),
            "middle" => self.switch("middle"),
            "sum" => self.work_out(),
            "notes-place" => { self.over = Over::None; self.ask_place(); }
            "twin" => { self.hush("twin", doc); match self.twin_of_this() { Some(p) => self.compare_file(p), None => self.say(tr("The other version is not there any more")) } }
            "twin-drop" => { self.hush("twin", doc); if let Some(p) = self.twin_of_this() { self.call(move |h| { crate::past::deleted(&p); let ok = os::recycle(&p); crate::with(h, |a| { if ok { a.notes.retain(|n| n.path != p); } a.say(if ok { tr("The other version is deleted. “Deleted notes” in the Notes menu brings it back.") } else { tr("It could not be deleted") }); }); }); } }
            "lang" => self.pal(Pal::Lang, ""),
            "enc" => self.pal(Pal::Enc, ""),
            "enc-open" => self.pal(Pal::EncOpen, ""),
            "eol" => self.pal(Pal::Eol, ""),
            "tabs" => self.pal(Pal::Indent, ""),
            "record" => { self.recording = !self.recording; if self.recording { self.steps.clear(); self.say(tr("Recording. The same keys stop it.")); } else { let n = self.steps.len(); self.say(count!("{n} steps recorded. “Keep the macro” gives it a name.", n)); } }
            "play" | "play-end" => self.play(id == "play-end"),
            "quick" => self.call(|_| crate::quick::open()),
            "settings" => { self.problems_anew(); self.over = Over::Settings; self.ring = None; self.notepad = crate::setup::notepad_on(); self.menu_line = crate::setup::notepad_menu(); }
            "keys" => { self.run("settings"); self.act(Act::Chapter(4)); }
            "update" => { self.run("settings"); self.act(Act::Chapter(3)); self.look(true); }
            "problems" => { self.hush("crashed", 0); self.run("settings"); self.act(Act::Chapter(5)); }
            // Straight to the clipboard: it isn't one of the texts that "Paste something copied earlier" keeps.
            "problems-copy" => if let Some(p) = &self.problems { let ok = os::clip_set(self.window as HWND, &p.report, false); self.say(tr(if ok { COPIED } else { NOT_COPIED })); },
            "problems-clear" => {
                let done = trouble::clear();
                self.problems = None;
                // Its button goes away, so the keyboard needs another place: one where a second Enter does nothing.
                if done && self.ring == Some(Act::Do("problems-clear")) { self.ring = Some(Act::Chapter(5)); }
                self.say(tr(if done { EMPTIED } else { STUCK }));
            }
            "update-now" => match self.up.clone() {
                Up::Ready(p) => { self.keep(true); self.set.save(); if update::go(&p, true) { (self.offer, self.leaving) = (false, true); self.after.push(After::Quit); } else { self.up = Up::Failed(tr("The setup did not start").into()); } }
                Up::Getting(_) => self.eager = true,
                _ => { (self.by_hand, self.eager) = (true, true); self.fetch(); }
            },
            "later" => self.offer = false,
            "licence" => {
                if let Some(i) = self.tabs.iter().position(|t| t.d.brief && crate::words::is(&t.d.name, LICENCE)) { self.drop_tab(i); }
                let mut d = crate::doc::Doc::new(&[include_str!("../ADDITIONAL-TERMS.md"), include_str!("../LICENSE"), include_str!("../licenses/libraries.txt")].join("\n\n").replace('\r', ""));
                (d.lang, d.auto, d.brief, d.locked, d.eol, d.name) = (lang::NOTE, false, true, true, enc::Eol::Lf, tr(LICENCE).into());
                self.over = Over::None;
                self.add(d);
            }
            "news" => { let u = self.release.as_ref().map_or(update::PAGE.into(), |r| r.page.clone()); self.call(move |h| { os::web(h, &u); }) }
            "notepad-back" => self.call(|h| { let m = crate::setup::notepad_back(h); crate::with(h, |a| { a.notepad = crate::setup::notepad_on(); a.say(m); }); }),
            "notepad" | "default-apps" => self.call(crate::setup::choose_types),
            "backup" => self.back_up(false),
            "backup-weekly" => { self.hush("backup", 0); self.set.backup = !self.set.backup; self.save_set(); self.say(if self.set.backup { tr("Your notes are backed up once a week now") } else { tr("No more weekly backups") }); self.back_up(true); }
            "backup-show" => { let p = self.backups(); self.call(move |h| { let _ = std::fs::create_dir_all(&p); os::reveal(h, &p); }); }
            "backup-place" => { let dir = self.backups(); self.call(move |h| { let v = os::ask(h, os::Ask::Named(tr("Where to keep backups of your notes")), dir.parent()); crate::with(h, |a| if let Some(p) = v.into_iter().next() { if crate::place::within(&p, os::notes()) { a.say(tr("Choose a folder that is not inside your notes")); } else { a.say(fill!("Backups go to {path} now", path = p.display())); a.set.backup_to = Some(p); a.save_set(); } }); }) }
            "notes-folder" => self.call(|h| { let _ = std::fs::create_dir_all(os::notes()); os::reveal(h, os::notes()); }),
            "quit" => self.leave(),
            _ => debug_assert!(false, "no command {id}"),
        }
        self.touched(rev, doc);
    }
    pub fn zoomed(&mut self, by: i32) { let k = (self.zoom * 10.0).round() as i32 + by; self.zoom = k.clamp(5, 50) as f32 / 10.0; self.forget(); }
    fn play(&mut self, to_end: bool) {
        if self.recording || self.steps.is_empty() || self.playing { return; }
        let m = self.steps.clone();
        self.playing = true;
        let id = self.doc().id;
        for _ in 0..if to_end { 100_000 } else { 1 } {
            let left = self.doc().buf.len() - self.doc().main().h;
            for r in &m { if self.doc().id != id { break; } match r { Rec::Key(k, c, s, a) => { self.key(*k, *c, *s, *a); } Rec::Type(t) => { let t = enc::with_eol(t, self.doc().eol); self.write_in(&t); } Rec::Do(c) => if let Some(c) = crate::cmds::by(c) { self.run(c.id); } } }
            // It stops when it no longer gets any further.
            let d = self.doc();
            if d.id != id || d.main().h >= d.buf.len() || d.buf.len() - d.main().h >= left { break; }
        }
        self.playing = false;
    }
}
