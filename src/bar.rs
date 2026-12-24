//! The small bar over a note or text, what a right click on a day offers, and the question before unsaved work is closed.
use crate::words::{key, tr};
use crate::{access::Role, app::*, day, doc::{Doc, Sel, Then, Why}, draw::Look2, enc, gfx::*, lang, md::{self, Style}, notes, os, path, quick, stick, store};

/// Text in a file that Zakki has not been told to leave alone, and that may have been closed by mistake.
pub fn unsaved(d: &Doc) -> bool { !d.brief && (d.dirty() || d.path.is_none() && d.buf.len() > 0 && !d.is_note()) }

impl Doc {
    /// A text file, not the output of a program or something to compare with.
    pub fn is_txt(&self) -> bool { self.lang == lang::TEXT && !self.hex && !self.brief && self.base.is_empty() }
    /// Its lists go on by themselves, and bold words are bold.
    pub fn listy(&self) -> bool { self.is_note() || self.styled && self.is_txt() }
    pub fn dresses(&self) -> bool { !self.shut && (self.is_note() || self.is_txt()) }
}

fn file_name(d: &Doc) -> String { d.path.as_ref().and_then(|p| p.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned()) }
/// A text file that can be shown like a note or like code.
pub fn can_soften(d: &Doc) -> bool { !d.is_note() && !d.hex && !d.brief && d.base.is_empty() && !d.buf.is_paged() && (d.lang == lang::TEXT || lang::txt_name(&file_name(d))) }

/// Where a line's own words start, and what it is. A text file only has lists.
pub fn start(s: &str, txt: bool) -> (md::Line, usize) { let k = md::kind(s, 0); if !txt || matches!(k.0, md::Line::Task(_) | md::Line::Item | md::Line::Number) { k } else { (md::Line::Text, 0) } }

const BAR: &[(&str, &str, &str, bool)] = &[
    ("bold", path::BOLD, key("Bold"), true), ("italic", path::ITALIC, key("Italic"), true), ("underline", path::UNDER, key("Underline"), true), ("strike", path::STRIKE, key("Cross out"), true), ("mark-menu", path::MARKER, key("Highlight"), true), ("", "", "", true),
    ("heading", path::HEADING, key("Heading: big, middle, small, none"), false), ("list", path::LIST, key("List"), true), ("task", path::TASK, key("Task"), true), ("", "", "", true),
    ("link-web", path::LINK, key("Make a link"), false), ("mono", path::CODE, key("Code"), false), ("table", path::TABLE, key("Table"), false), ("remind", path::BELL, key("Remind me of this line"), false), ("date", path::DAYS, key("Time and date"), true), ("", "", "", true),
    ("text-more", path::MORE, key("More for text"), true),
];

impl App {
    // ---- the bar ----

    /// Whether the bar is over the page now.
    pub fn bar_on(&self) -> bool { let d = self.doc(); self.set.bar && !self.calm && !self.quick && !self.every.on && self.compare.is_none() && d.dresses() && !d.locked && !d.ro && self.tabs[self.cur].asleep.is_none() }
    pub fn draw_bar(&mut self, r: R) {
        let t = self.cv.th();
        self.cv.fill(r, t.page);
        self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
        let txt = !self.doc().is_note();
        let on = self.wears();
        let (b, gap) = (self.cv.px(28.0), self.cv.px(13.0));
        let wide = |v: &[&(&str, &str, &str, bool)]| v.iter().map(|x| if x.0.is_empty() { gap } else { b }).sum::<i32>();
        let mut v: Vec<_> = BAR.iter().filter(|x| !txt || x.3).collect();
        // In a narrow window the last ones wait in the menus. The one for more always stays.
        while v.len() > 3 && wide(&v) > r.w - gap { v.remove(v.len() - 2); }
        let mut x = r.x + (r.w - wide(&v)) / 2;
        for (id, icon, name, _) in v {
            if id.is_empty() { self.cv.fill(R::new(x + gap / 2, r.y + self.cv.px(9.0), 1, r.h - self.cv.px(18.0)), t.line_strong); x += gap; continue; }
            let k = self.keys_of(if *id == "mark-menu" { "highlight" } else { id });
            let name = if k.is_empty() { name.to_string() } else { format!("{name} ({k})") };
            self.icon_btn(R::new(x, r.y + (r.h - b) / 2, b, b), icon, 15.0, &name, Act::Do(id), on.contains(id), false);
            x += b;
        }
    }
    /// What the words at the caret have already.
    fn wears(&self) -> Vec<&'static str> {
        let d = self.doc();
        let m = d.main().range();
        let l = d.buf.line_of(m.start);
        let (a, e) = (d.buf.line_start(l), d.buf.line_end(l));
        if m.end > e || e - a > 4000 || d.known(l) != 0 { return vec![]; }
        let (s, txt) = (d.buf.line(l), !d.is_note());
        if txt && !d.styled { return vec![]; }
        let (k, n) = start(&s, txt);
        let mut v = match k { md::Line::Head(_) => vec!["heading"], md::Line::Task(_) => vec!["task"], md::Line::Item => vec!["list"], md::Line::Code | md::Line::Fence(_) => return vec![], _ => vec![] };
        for p in if txt { md::spans_txt(&s) } else { md::spans(&s, n) } { if p.a <= m.start - a && m.end - a <= p.d && (p.b <= m.start - a && m.end - a <= p.c || !m.is_empty()) { match p.style { Style::Bold => v.push("bold"), Style::Italic => v.push("italic"), Style::Both => v.extend(["bold", "italic"]), Style::Under => v.push("underline"), Style::Strike => v.push("strike"), Style::Mark => v.push("mark-menu"), Style::Code => v.push("mono"), Style::Url => v.push("link-web"), _ => {} } } }
        v
    }
    /// This text file shows its bold words and lists from now on. Nothing in the file says so; Zakki remembers it.
    pub fn style_txt(&mut self, on: bool) {
        let d = self.d();
        if d.is_note() || d.styled == on { return; }
        d.styled = on;
        if let Some(p) = d.path.clone() { self.keep_styled(p, on); }
    }
    fn keep_styled(&mut self, p: std::path::PathBuf, on: bool) {
        self.set.styled.retain(|q| !crate::find::same(q, &p));
        if on { self.set.styled.push(p); }
        if self.set.styled.len() > 300 { self.set.styled.remove(0); }
        self.save_set();
    }
    /// Shows this text file like a note or like code from now on.
    pub fn show_txt(&mut self, note: bool) {
        let d = self.d();
        if d.hex || d.brief || d.is_note() || !d.base.is_empty() { return; }
        d.as_note = Some(note);
        let code = if let lang::Txt::Code(l) = d.txt { Some(l) } else { None };
        if note && d.lang != lang::TEXT { d.txt = lang::txt(&file_name(d), &d.buf.slice(0..d.buf.floor(20_000.min(d.buf.len())))); d.set_lang(lang::TEXT); d.detected = false; }
        else if let (false, Some(l)) = (note, code) { d.set_lang(l); d.detected = true; }
        let (id, path) = (d.id, d.path.clone());
        self.hush("txt", id);
        self.forget();
        self.after.push(After::Keep);
        let Some(p) = path else { return };
        self.set.as_note.retain(|q| !crate::find::same(&q.0, &p));
        self.set.as_note.push((p, note));
        if self.set.as_note.len() > 300 { self.set.as_note.remove(0); }
        self.save_set();
    }
    /// A tab that got a file, or another one.
    pub fn know_styled(&mut self, i: usize) {
        let d = &mut self.tabs[i].d;
        if d.path != d.styled_for {
            d.as_note = None;
            if let Some(p) = &d.path { d.as_note = self.set.as_note.iter().find(|q| crate::find::same(&q.0, p)).map(|q| q.1); }
            d.txt = if d.is_txt() && !d.shut { lang::txt(&file_name(d), &d.buf.slice(0..d.buf.floor(20_000.min(d.buf.len())))) } else { lang::Txt::Words };
            if let (lang::Txt::Code(l), None, true, true) = (d.txt, d.as_note, self.set.soft, !d.buf.is_paged() && lang::txt_name(&file_name(d))) {
                d.set_lang(l);
                d.detected = true;
                d.guess_indent();
                let id = d.id;
                self.tell("txt", id, false, fill!("This text file looks like {what}, so it opens as code.", what = if lang::LANGS[l].id == "log" { tr("a log") } else { lang::name(l) }), &[(tr("Show it like a note"), "as-note")]);
            }
        }
        let soft = self.set.soft;
        let d = &mut self.tabs[i].d;
        d.soft = d.is_txt() && !d.buf.is_paged() && d.as_note.unwrap_or(soft && d.txt != lang::Txt::Rough && (d.path.is_none() || lang::txt_name(&file_name(d))));
        if d.path == d.styled_for { return; }
        d.styled_for = d.path.clone();
        let Some(p) = d.path.clone() else { return };
        if d.styled { self.keep_styled(p, true); } else if d.lang == lang::TEXT { d.styled = self.set.styled.iter().any(|q| crate::find::same(q, &p)); }
    }
    /// Makes the selected lines a list, tasks or headings, or takes that off again.
    pub fn lines_as(&mut self, what: &str) {
        let txt = !self.doc().is_note();
        if !self.doc().dresses() || txt && what == "heading" { return self.say(tr("This is for notes")); }
        self.style_txt(true);
        let d = self.d();
        let mut v: Vec<usize> = d.sels.iter().flat_map(|x| { let r = x.range(); let a = d.buf.line_of(r.start); let mut b = d.buf.line_of(r.end); if b > a && d.buf.line_start(b) == r.end { b -= 1; } a..=b.min(a + 20_000) }).collect();
        v.sort();
        v.dedup();
        let many = v.len() > 1;
        let mut at = vec![];
        for l in v { if d.state(l) != 0 { continue; } let s = d.buf.line(l); if many && s.trim().is_empty() { continue; } let (k, n) = start(&s, txt); at.push((d.buf.line_start(l), s.len() - s.trim_start().len(), k, n)); }
        let is = |k: &md::Line| match what { "list" => *k == md::Line::Item, "task" => matches!(k, md::Line::Task(_)), _ => matches!(k, md::Line::Head(_)) };
        let all = at.iter().all(|x| is(&x.2));
        let mut e = vec![];
        for (a, pad, k, n) in at {
            let old = matches!(k, md::Line::Task(_) | md::Line::Item | md::Line::Number | md::Line::Head(_));
            let r = if !old { a + pad..a + pad } else if matches!(k, md::Line::Head(_)) { a..a + n } else { a + pad..a + n };
            let new = match (what, &k) { ("heading", md::Line::Head(h @ 1..=2)) => "#".repeat(*h as usize + 1) + " ", ("heading", md::Line::Head(_)) => String::new(), ("heading", _) => "# ".into(), _ if all => String::new(), ("task", _) if is(&k) => continue, ("task", _) => "- [ ] ".into(), _ => "- ".into() };
            let r = if what == "heading" && !old { a..a + pad } else { r };
            e.push((r, new));
        }
        // What is selected stays selected, from behind the marks of its first line.
        let to = d.sels.iter().map(|x| { let f = |p: usize| crate::dress::moved(&e, p, true); Sel::new(f(x.a), f(x.h)) }).collect();
        d.apply(e, Then::At(to), Why::Other);
        self.rename(self.cur);
        self.reveal(false);
    }

    // ---- reminders ----

    /// The line at the caret, if it can have a reminder.
    fn remindable(&mut self) -> Option<String> {
        let d = self.doc();
        let l = d.buf.line(d.buf.line_of(d.main().h)).to_string();
        let no = if !d.is_note() || d.shut || d.path.as_ref().is_some_and(|p| !store::in_notes(p)) { tr("Reminders work in your notes") } else if d.key.is_some() { tr("Locked notes cannot remind you") } else if md::plain(&l).trim().is_empty() { tr("Write what to remind you of first") } else { return Some(l) };
        self.say(no);
        None
    }
    /// A box for any time.
    pub fn remind_ask(&mut self) { if self.remindable().is_some() { self.pal(Pal::When, ""); } }
    /// The one row of that box: what Zakki understood.
    pub fn when_row(&self, q: &str) -> (String, String, Act) {
        let now = day::now();
        if q.trim().is_empty() { return (tr("A number is minutes from now").into(), tr("or 2h, 18:30, friday 9:00").into(), Act::No); }
        match day::typed(q, day::near()) {
            None => (tr("Zakki does not know this time").into(), tr("Try 5, 2h, 18:30 or friday 9:00").into(), Act::No),
            Some((_, at)) if at <= now => (tr("That time is over").into(), day::say(at, now), Act::No),
            Some((Some(s), at)) => (fill!("Remind me {what}||what was typed, always in English: every monday 9:00", what = &s[1..]), fill!("First: {say}", say = day::say(at, now)), Act::Again(s)),
            Some((None, at)) => (match at - day::near() { n @ 1..=59 => count!("Remind me in {n} minutes", n as usize), n @ 60..=720 if n % 60 == 0 => count!("Remind me in {n} hours", n as usize / 60), n @ 61..=720 => fill!("Remind me in {h} h {m} min", h = n / 60, m = n % 60), _ => tr("Remind me then||at the time beside it").into() }, day::say(at, now), Act::Remind(at)),
        }
    }
    /// Some times to choose from, for the line at the caret.
    pub fn remind_menu(&mut self) {
        let Some(l) = self.remindable() else { return };
        let (now, today, near) = (day::now(), day::today(), day::near());
        let mut v = vec![(tr("In 10 minutes").to_string(), near + 10), (tr("In 30 minutes").into(), near + 30), (tr("In an hour").into(), near + 60)];
        if now < today * day::DAY + 19 * 60 { v.push((tr("This evening").into(), today * day::DAY + 20 * 60)); }
        v.push((tr("Tomorrow morning").into(), (today + 1) * day::DAY + 9 * 60));
        let monday = today + 7 - day::weekday(today);
        if (today + 2..today + 7).contains(&monday) { v.push((tr("Next Monday").into(), monday * day::DAY + 9 * 60)); }
        v.push((tr("In a week").into(), (today + 7) * day::DAY + 9 * 60));
        let mut rows: Vec<Item> = v.into_iter().map(|(t, at)| Item { title: t, key: day::say(at, now), act: Act::Remind(at), on: false, dead: false, line: false }).collect();
        rows.insert(0, Item { title: tr("Type a time").into(), key: tr("5 min, 18:30").into(), act: Act::Do("remind-when"), on: false, dead: false, line: false });
        rows[1].line = true;
        // The same time of day as the line has already, if it has one.
        let t = day::clock(day::find(&l).and_then(|r| day::read(&l[r.start + 1..], now)).map_or(9 * 60, |r| r.1));
        let d = day::date(today).2;
        // What is written in the note is always English, as that is what the reminders are read by.
        let (week, on) = [("monday", tr("Every Monday")), ("tuesday", tr("Every Tuesday")), ("wednesday", tr("Every Wednesday")), ("thursday", tr("Every Thursday")), ("friday", tr("Every Friday")), ("saturday", tr("Every Saturday")), ("sunday", tr("Every Sunday"))][day::weekday(today) as usize];
        let nth = format!("{d}{}", match (d % 10, d / 10) { (1, 0 | 2 | 3) => "st", (2, 0 | 2) => "nd", (3, 0 | 2) => "rd", _ => "th" });
        for (i, w) in ["day".to_string(), week.into(), nth].into_iter().enumerate() { rows.push(Item { title: [tr("Every day"), on, tr("Every month")][i].into(), key: if i < 2 { t.clone() } else if crate::words::lang() == crate::words::Lang::En { format!("{w}, {t}") } else { fill!("day {d}, {t}||of every month, at a time", d = d, t = t) }, act: Act::Again(format!("@every {w} {t}")), on: false, dead: false, line: i == 0 }); }
        rows.push(Item { title: tr("Choose a day").into(), key: String::new(), act: Act::Do("calendar"), on: false, dead: false, line: true });
        let (x, y) = self.hits.iter().find(|h| h.1 == Act::Do("remind")).map_or((self.cv.w / 2, self.cv.px(60.0)), |h| (h.0.x, h.0.bottom() + 2));
        self.over = Over::Menu { x, y, rows, sel: None, name: "remind" };
    }
    /// Writes the time behind the line. One that is there already is changed.
    pub fn remind_at(&mut self, at: i64) { self.remind_with(&stamp(at), at); }
    pub fn remind_as(&mut self, s: &str) { if let Some((_, at, _)) = day::read(&s[1..], day::now()) { self.remind_with(s, at); } }
    fn remind_with(&mut self, put: &str, at: i64) {
        let d = self.d();
        let l = d.buf.line_of(d.main().h);
        let (a, s) = (d.buf.line_start(l), d.buf.line(l));
        let e = match day::find(&s) { Some(r) => (a + r.start..a + r.end, put.to_string()), None => { let n = s.trim_end().len(); (a + n..a + s.len(), format!(" {put}")) } };
        let end = e.0.start + e.1.len() + a + s.len() - e.0.end;
        d.apply(vec![e], Then::At(vec![Sel::at(end)]), Why::Other);
        self.after.push(After::Keep);
        self.say(fill!("You will be reminded: {say}", say = day::say(at, day::now())));
    }

    // ---- a day in the calendar ----

    pub fn day_menu(&mut self, n: i64, x: i32, y: i32) {
        let t = day::title(n);
        let there = self.notes.iter().any(|x| x.title.eq_ignore_ascii_case(&t));
        let row = |title: String, act, dead, line| Item { title, key: String::new(), act, on: false, dead, line };
        let rows = vec![row(if there { fill!("Open {name}||a note", name = t) } else { fill!("Start a note for {day}", day = t) }, Act::Day(n), false, false), row(tr("Add a quick note").into(), Act::DayAsk(n, 0), false, true), row(tr("Add a task").into(), Act::DayAsk(n, 1), false, false), row(tr("Set a reminder").into(), Act::DayAsk(n, 2), n < day::today(), false)];
        self.over = Over::Menu { x, y, rows, sel: None, name: "day" };
    }
    /// The one row of the box that asks what to write.
    pub fn day_row(&self, n: i64, what: u8, q: &str) -> (String, String, Act) {
        let (q, t) = (q.trim(), day::title(n));
        if q.is_empty() { return ([tr("Write a note"), tr("Write what there is to do"), tr("Write what and when, such as: Dentist 14:30")][what as usize % 3].into(), t, Act::No); }
        if what < 2 { return (if what == 0 { fill!("Add “{text}”", text = q) } else { fill!("Add the task “{text}”", text = q) }, t, Act::DayPut(n, what, q.into())); }
        let (words, at) = day::timed(q);
        let at = n * day::DAY + at;
        if words.is_empty() { return (tr("Write what to remind you of too").into(), day::say(at, day::now()), Act::No); }
        if at <= day::now() { return (tr("That time is over. Write a later one, such as 18:30").into(), day::say(at, day::now()), Act::No); }
        (fill!("Remind me: {words}", words = words), day::say(at, day::now()), Act::DayPut(n, 2, q.into()))
    }
    /// Puts a line at the end of a day's note, without going there.
    pub fn day_put(&mut self, n: i64, what: u8, q: &str) {
        let t = day::title(n);
        let line = match what { 0 => q.to_string(), 1 => format!("- [ ] {q}"), _ => { let (w, at) = day::timed(q); format!("- [ ] {w} {}", stamp(n * day::DAY + at)) } };
        let l = t.to_lowercase();
        let tab = self.tabs.iter().position(|x| x.d.is_note() && x.d.name.to_lowercase() == l);
        let p = self.notes.iter().find(|x| x.title.to_lowercase() == l).map(|x| x.path.clone()).unwrap_or_else(|| os::notes().join(format!("{}.md", store::file_name(&t))));
        let ok = if let Some(i) = tab.or_else(|| self.has(&p)) {
            self.rouse(i);
            let d = &mut self.tabs[i].d;
            if d.locked || d.gone || d.shut || d.ro { false } else { append(d, &t, &line); self.keep_tab(i, false); self.after.push(After::Keep); true }
        } else {
            let _ = std::fs::create_dir_all(os::notes());
            let d = match store::open(&p, None) { Ok(d) => (!d.locked && !d.shut).then_some(d), Err(e) if e.kind() == std::io::ErrorKind::NotFound => { let mut d = Doc::new(&enc::with_eol(&notes::daily(n), enc::Eol::Crlf)); d.lang = lang::NOTE; Some(d) } Err(_) => None };
            d.is_some_and(|mut d| { append(&mut d, &t, &line); let ok = store::save(&mut d, &p).is_ok(); if ok { day::put(&[(&p, &notes::scan(&d.buf.all()))], false); stick::tell(stick::WM_SEEN, 0); } ok })
        };
        if ok { self.read_notes(); quick::poke(); }
        self.say(if !ok { fill!("The note of {t} could not be changed", t = t) } else if what == 2 { fill!("You will be reminded: {say}", say = day::say(n * day::DAY + day::timed(q).1, day::now())) } else { fill!("Added to {t}", t = t) });
    }

    // ---- closing ----

    /// Closes tabs. What is not saved is asked about first.
    pub fn close_all(&mut self, ids: Vec<u64>) {
        let lost = self.unsaved_of(&ids);
        if lost.is_empty() || !self.set.ask || self.quick { for id in ids { self.close_now(id); } } else { self.ring = None; self.over = Over::Ask { ids, lost, quit: false }; }
    }
    pub fn close(&mut self, id: u64) { self.close_all(vec![id]); }
    /// The person wants to leave. Setup and Windows close the window without this, and everything is kept then too.
    pub fn leave(&mut self) {
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.d.id).collect();
        let lost = self.unsaved_of(&ids);
        if lost.is_empty() || !self.set.ask || self.quick || self.leaving { self.after.push(After::Quit); } else { self.ring = None; self.over = Over::Ask { ids, lost, quit: true }; }
    }
    /// Those of them with changes that are not in their files. Notes save themselves.
    fn unsaved_of(&mut self, ids: &[u64]) -> Vec<u64> {
        for i in 0..self.tabs.len() { if ids.contains(&self.tabs[i].d.id) && self.tabs[i].d.is_note() { self.keep_tab(i, false); } }
        self.tabs.iter().filter(|t| ids.contains(&t.d.id) && match t.asleep { Some(own) => own && !t.d.brief, None => unsaved(&t.d) && (!t.d.locked || t.d.hex && !t.d.part) }).map(|t| t.d.id).collect()
    }
    /// Saves one after the other, and then closes. Stops where the person has to decide something.
    pub fn save_and_go(&mut self) {
        let Some((ids, quit)) = self.then_close.clone() else { return };
        for id in self.unsaved_of(&ids) {
            let Some(i) = self.find(id) else { continue };
            self.rouse(i);
            let ask = self.tabs[i].d.path.is_none();
            if !unsaved(&self.tabs[i].d) || self.save(i) { continue; }
            // It has no name yet: the window for that is coming, and then this goes on.
            if !ask { self.then_close = None; self.show(i); }
            return;
        }
        self.then_close = None;
        if quit { self.after.push(After::Quit); } else { for id in ids { self.close_now(id); } }
    }
    pub fn answer(&mut self, save: bool) {
        let Over::Ask { ids, quit, .. } = std::mem::replace(&mut self.over, Over::None) else { return };
        (self.ring, self.focus) = (None, Focus::Page);
        if save { self.then_close = Some((ids, quit)); self.save_and_go(); } else if quit { self.after.push(After::Quit); } else { for id in ids { self.close_now(id); } }
    }
    pub fn draw_ask(&mut self) {
        let Over::Ask { lost, quit, .. } = &self.over else { return };
        let (lost, quit) = (lost.clone(), *quit);
        self.cover(true);
        let t = self.cv.th();
        let names: Vec<String> = lost.iter().filter_map(|id| self.find(*id)).map(|i| self.tabs[i].d.name.clone()).collect();
        let title = match &names[..] { [n] => fill!("Save “{name}”?", name = n.chars().take(40).collect::<String>()), v => count!("Save {n} files?", v.len()) };
        let mut text = if names.len() > 1 { format!("{}{}\n\n", names.iter().take(6).map(|n| n.chars().take(44).collect::<String>()).collect::<Vec<_>>().join("\n"), if names.len() > 6 { format!("\n{}", count!("and {n} more", names.len() - 6)) } else { String::new() }) } else { String::new() };
        let big = lost.iter().filter_map(|id| self.find(*id)).any(|i| self.tabs[i].d.buf.len() as u64 > enc::BIG);
        let locked = lost.iter().filter_map(|id| self.find(*id)).any(|i| self.tabs[i].d.key.is_some());
        text += if locked { tr("Your changes are not in the file yet. If you don't save, Zakki keeps what you wrote in a locked note as a second locked note, with the same password.") } else if big { tr("Your changes are not in the file yet. This is too big for Zakki to keep by itself, so without saving, the changes are gone.") } else if quit { tr("Your changes are not in the file yet. If you don't save, Zakki still has them the next time you open it.") } else { tr("Your changes are not in the file yet. If you don't save, Ctrl+Shift+T still brings them back.") };
        let w = self.cv.px(440.0).min(self.cv.w - self.cv.px(24.0));
        let pad = self.cv.px(20.0);
        let high = self.cv.words_h(BODY, w - 2 * pad, 19.0, &text);
        let h = pad * 2 + self.cv.px(34.0) + high + self.cv.px(52.0);
        let b = R::new((self.cv.w - w) / 2, ((self.cv.h - h) / 3).max(0), w, h);
        let (rad, e) = (self.cv.ch().rl, self.cv.ch().edge);
        self.cv.shadow(b);
        self.cv.boxed(b, rad, t.surface, t.line_strong, e);
        self.put(b, Act::No, Role::Dialog, &format!("{title} {text}"));
        let mut q = b.inset(pad);
        let r = q.top(self.cv.px(34.0));
        self.cv.text(TITLE, R::new(r.x, r.y, r.w, self.cv.px(24.0)), t.ink, &title);
        self.cv.words(BODY, q, t.ink_muted, 19.0, &text);
        let mut r = q.foot(self.cv.px(32.0));
        for (name, act, look) in [(if names.len() > 1 { tr("Save all") } else { tr("Save") }, Act::Answer(true), Look2::Main), (tr("Don't save"), Act::Answer(false), Look2::Plain), (tr("Cancel"), Act::Away, Look2::Ghost)] {
            let w = self.button_w(name) + self.cv.px(8.0);
            let z = r.tail(w);
            r.tail(self.cv.px(8.0));
            self.button(z, name, act, look, false);
        }
    }
}
fn stamp(at: i64) -> String { let (y, m, d) = day::date(at.div_euclid(day::DAY)); format!("@{y}-{m:02}-{d:02} {}", day::clock(at)) }
/// At the end. A list goes on, anything else gets a line between.
fn append(d: &mut Doc, title: &str, line: &str) {
    let n = d.buf.len();
    let all = d.buf.slice(d.buf.floor(n.saturating_sub(4000))..n).replace('\r', "");
    let last = all.trim_end().rsplit('\n').next().unwrap_or("");
    let list = |s: &str| md::list(s).is_some();
    let gap = if n == 0 { format!("# {title}\n\n") } else { let have = all.len() - all.trim_end_matches('\n').len(); "\n".repeat((if list(last) && list(line) { 1usize } else { 2 }).saturating_sub(have)) };
    d.apply(vec![(n..n, enc::with_eol(&format!("{gap}{line}\n"), d.eol))], Then::Stay, Why::Other);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_day_takes_lines() {
        let mut d = Doc::new("");
        for (l, all) in [("- [ ] a", "# T\n\n- [ ] a\n"), ("- [ ] b", "# T\n\n- [ ] a\n- [ ] b\n"), ("words", "# T\n\n- [ ] a\n- [ ] b\n\nwords\n"), ("more", "# T\n\n- [ ] a\n- [ ] b\n\nwords\n\nmore\n")] { append(&mut d, "T", l); assert_eq!(d.buf.all().replace('\r', ""), all); }
        let at = day::number(2026, 12, 9) * day::DAY + 14 * 60 + 5;
        let line = format!("- [ ] Dentist {}", stamp(at));
        assert_eq!((stamp(at).as_str(), day::find(&line).map(|r| day::read(&line[r.start + 1..], 0).unwrap().1), day::without(&line).as_str()), ("@2026-12-09 14:05", Some(at), "Dentist"));
        for (q, w, m) in [("Dentist 14:30", "Dentist", 870), ("9am call Aya", "call Aya", 540), ("call Aya at 9:15 pm", "call Aya", 1275), ("buy 2 lamps", "buy 2 lamps", 540), ("18:00", "", 1080), ("日本語 8:05", "日本語", 485), ("", "", 540)] { assert_eq!(day::timed(q), (w.to_string(), m), "{q}"); }
    }
}
