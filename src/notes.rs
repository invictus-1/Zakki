//! What ties the notes together: open tasks, tags, links that follow a new name, templates, days, and tables.
use crate::words::{key, tr};
use crate::{app::*, day, doc::{Doc, Sel, Then, Why}, enc, find, lang, md, os, problem_list::Problem, store, trouble};
use std::{collections::BTreeMap, ops::Range, path::{Path, PathBuf}};
use windows_sys::Win32::Foundation::HWND;

/// What is in a note, besides its words.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Scan { /** Open ones: the line, and all of it. */ pub tasks: Vec<(usize, String)>, pub tags: Vec<String>, /** Where its links go, in small letters. */ pub links: Vec<String>, /** Lines with a reminder in them. */ pub due: Vec<String>, /** The note could not be read just now, so nothing is known about it. */ pub unread: bool }
pub fn scan(text: &str) -> Scan {
    let (mut o, mut st) = (Scan::default(), 0);
    for (i, s) in text.lines().enumerate() {
        let (k, n) = md::kind(s, st);
        st = md::next(s, st);
        if matches!(k, md::Line::Code | md::Line::Fence(_)) || s.len() > 4000 { continue; }
        if k == md::Line::Task(false) { o.tasks.push((i, s.trim().into())); }
        if k != md::Line::Task(true) && s.contains('@') && day::find(s).is_some() { o.due.push(day::plain_line(s)); }
        if !s.contains(['#', '[']) { continue; }
        for p in md::spans(s, n) { match p.style {
            md::Style::Tag => { let t = s[p.b + 1..p.c].trim_end_matches('/').to_string(); if !t.is_empty() && !o.tags.iter().any(|x| x.to_lowercase() == t.to_lowercase()) { o.tags.push(t); } }
            md::Style::Link => { let t = md::target(s, &p).trim().to_lowercase(); if !o.links.contains(&t) { o.links.push(t); } }
            _ => {}
        } }
    }
    o
}
// Keep the archive in this document. A locked note must never acquire a plaintext side file.
// The numbers preserve original line slots. If the text has changed, restore at the block.
const FINISHED: &str = "~~~zakki-finished-v1";
fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}
fn archive_fits(text: &str) -> bool {
    text.len() <= 16 << 20 && text.as_bytes().iter().filter(|&&c| c == b'\n').take(500_001).count() <= 500_000
}
pub(crate) fn finished_tasks(text: &str, nl: &str, restore: bool) -> Result<(String, usize, Option<usize>), &'static str> {
    let damaged = tr("The task archive was edited. Its contents are still in this note.");
    if !archive_fits(text) {
        return Err(tr("This note is too large to archive tasks safely."));
    }
    let lines: Vec<_> = text.split_inclusive('\n').collect();
    let clean = |i: usize| lines[i].trim_end_matches(['\r', '\n']);
    let mut state = 0;
    let mut archive = None;
    let mut done = vec![];
    for (i, line) in lines.iter().enumerate() {
        let s = clean(i);
        if state == 0 && s == FINISHED { archive = Some(i); }
        if md::kind(s, state).0 == md::Line::Task(true) && day::again(s).is_none() {
            // Do not detach indented children from their parent.
            let indent = s.len() - s.trim_start().len();
            if !lines.get(i + 1).is_some_and(|next| !next.trim().is_empty() && next.len() - next.trim_start().len() > indent) {
                done.push((i, *line));
            }
        }
        state = md::next(s, state);
    }
    if restore {
        let start = archive.ok_or(tr("No archived tasks in this note."))?;
        let end = (start + 1..lines.len()).find(|&i| clean(i) == "~~~").ok_or(damaged)?;
        let meta = lines.get(start + 1).ok_or(damaged)?.trim_end();
        let (stamp, gap) = meta.split_once(' ').ok_or(damaged)?;
        let stamp = u64::from_str_radix(stamp, 16).map_err(|_| damaged)?;
        let sep = match gap { "0" => "", "1" => "\n", "2" => "\r\n", _ => return Err(damaged) };
        let mut rows = vec![];
        for i in start + 2..end {
            let mut parts = clean(i).splitn(3, ' ');
            let slot = parts.next().and_then(|s| s.parse::<usize>().ok()).ok_or(damaged)?;
            let eol = match parts.next() { Some("0") => "", Some("1") => "\n", Some("2") => "\r\n", _ => return Err(damaged) };
            let task = parts.next().ok_or(damaged)?;
            if md::kind(task, 0).0 != md::Line::Task(true) { return Err(damaged); }
            rows.push((slot, task, eol));
        }
        if rows.is_empty() { return Err(damaged); }
        if start == 0 || clean(start - 1) != "## Finished tasks" { return Err(damaged); }
        let before = lines[..start - 1].concat();
        let after = lines[end + 1..].concat();
        let body = before.strip_suffix(sep).filter(|b| fingerprint(b) == stamp && after.is_empty());
        let mut out = String::new();
        if let Some(body) = body {
            let mut rest = body.split_inclusive('\n');
            let mut at = 0;
            for &(slot, s, eol) in &rows {
                if slot < at { return Err(damaged); }
                while at < slot { out.push_str(rest.next().ok_or(damaged)?); at += 1; }
                out.push_str(s);
                out.push_str(eol);
                at += 1;
            }
            out.extend(rest);
        } else {
            out = before;
            for &(_, task, _) in &rows { out.push_str(task); out.push_str(nl); }
            out.push_str(&after);
        }
        return Ok((out, rows.len(), None));
    }
    if state != 0 { return Err(tr("Close the code block first. Nothing was moved.")); }
    if done.is_empty() { return Err(tr("No finished tasks to move. Recurring tasks and parents with indented lines stay.")); }
    let mut out = String::new();
    let mut it = done.iter().peekable();
    for (i, line) in lines.iter().enumerate() {
        if it.peek().is_some_and(|x| x.0 == i) { it.next(); } else { out.push_str(line); }
    }
    let gap = if out.ends_with('\n') { "" } else { nl };
    let stamp = fingerprint(&out);
    out.push_str(gap);
    let fold = out.lines().count();
    out += &format!("## Finished tasks{nl}{FINISHED}{nl}{stamp:x} {}{nl}", gap.len());
    for &(slot, raw) in &done {
        let s = raw.trim_end_matches(['\r', '\n']);
        if !matches!(&raw[s.len()..], "" | "\n" | "\r\n") { return Err(tr("Check the line endings before moving tasks.")); }
        out += &format!("{slot} {} {s}{nl}", raw.len() - s.len());
    }
    out += "~~~";
    out += nl;
    // Leave enough space for Restore to read the complete batch.
    if !archive_fits(&out) { return Err(tr("The task archive would make this note too large. Nothing was moved.")); }
    Ok((out, done.len(), Some(fold)))
}

#[test]
fn finished_tasks_round_trip() {
    let text = "# List\r\n- [x] 日本語\r\n- [ ] keep\n~~~txt\n- [x] sample\n~~~\n- [X] done\n- [x] done";
    let (short, n, _) = finished_tasks(text, "\r\n", false).unwrap();
    assert_eq!(n, 3);
    assert!(short.starts_with("# List\r\n- [ ] keep\n~~~txt\n- [x] sample\n~~~\n"));
    assert_eq!(finished_tasks(&short, "\r\n", true).unwrap().0, text);
    let edited = format!("New\n{short}Tail");
    let full = finished_tasks(&edited, "\n", true).unwrap().0;
    assert!(full.starts_with("New\n") && full.ends_with("- [X] done\n- [x] done\nTail"));
    assert!(finished_tasks(&short.replace("~~~zakki-finished-v1", "~~~other"), "\n", true).is_err());
    assert!(finished_tasks("- [x] parent\n  - [ ] child", "\n", false).is_err());
    assert!(finished_tasks("- [x] done\n~~~txt", "\n", false).is_err());
    let batch = format!("- [x] later\n{short}");
    let (twice, _, _) = finished_tasks(&batch, "\n", false).unwrap();
    assert_eq!(finished_tasks(&twice, "\n", true).unwrap().0, batch);
    assert!(finished_tasks("- [x] read @every day", "\n", false).is_err());
    assert_eq!(scan(&short).tasks.len(), 1);
    let near_limit = format!("- [x] last\n{}", "a".repeat((16 << 20) - 12));
    assert!(archive_fits(&near_limit));
    assert!(finished_tasks(&near_limit, "\n", false).is_err());
    let (one, _, _) = finished_tasks("- [x] last", "\n", false).unwrap();
    assert_eq!(finished_tasks(&one, "\n", true).unwrap().0, "- [x] last");
}

/// The places where a text links to a note that has another name now.
fn relinked(text: &str, old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let (mut v, mut st, mut at) = (vec![], 0, 0);
    for s in text.split_inclusive('\n') {
        let l = s.trim_end_matches(['\r', '\n']);
        let (k, n) = md::kind(l, st);
        st = md::next(l, st);
        if !matches!(k, md::Line::Code | md::Line::Fence(_)) { for p in md::spans(l, n) { if p.style == md::Style::Link { let t = md::target(l, &p); if t.trim().to_lowercase() == old { v.push((at + p.a + 2..at + p.a + 2 + t.len(), new.to_string())); } } } }
        at += s.len();
    }
    v.sort_by_key(|e: &(Range<usize>, String)| e.0.start);
    v.dedup();
    v
}

pub fn templates_dir() -> PathBuf { os::notes().join("Templates") }
const BUILT: [(&str, &str); 3] = [
    (key("Meeting||name of a template"), key("# Meeting, {date}\n\nWith: {here}\n\n## Notes\n\n- \n\n## To do\n\n- [ ] \n")),
    (key("Shopping||name of a template"), key("# Shopping\n\n- [ ] {here}\n")),
    (key("Journal||name of a template"), key("# {date}\n\n## How it went\n\n{here}\n\n## Good things\n\n- \n\n## Tomorrow\n\n- [ ] \n")),
];
/// The person's own come first, and stand in for built-in ones with the same name.
pub fn templates() -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = std::fs::read_dir(templates_dir()).into_iter().flatten().flatten().filter_map(|f| { let p = f.path(); p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")).then(|| (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), true)) }).collect();
    v.sort();
    for n in BUILT.map(|b| tr(b.0)) { if !v.iter().any(|x| x.0.eq_ignore_ascii_case(n)) { v.push((n.into(), false)); } }
    v
}
fn template(name: &str) -> Option<String> {
    let own = store::open(&templates_dir().join(format!("{}.md", store::file_name(name))), None).ok().map(|d| d.buf.all().replace("\r\n", "\n"));
    own.or_else(|| BUILT.iter().find(|b| tr(b.0) == name).map(|b| tr(b.1).into()))
}
/// Fills in a template. Gives the text and where the caret goes.
/// How the note of a day starts: the person's own template called Daily, or only its title.
pub fn daily(n: i64) -> String {
    let t = day::title(n);
    let own = templates().into_iter().find(|x| x.1 && x.0.eq_ignore_ascii_case("daily")).and_then(|x| template(&x.0)).map(|s| filled(&s, n).0);
    match own { Some(s) if md::title(&s).contains(&t) => s, s => format!("# {t}\n\n{}", s.unwrap_or_default()) }
}
fn filled(t: &str, day: i64) -> (String, usize) {
    let s = t.replace("{date}", &day::title(day)).replace("{time}", &day::clock(day::now()));
    match s.find("{here}") { Some(i) => (s.replacen("{here}", "", 1), i), None => { let n = s.len(); (s, n) } }
}

// ---- tables ----

/// Where the cells of a row are, without the bars around them.
pub fn cells(s: &str) -> Vec<Range<usize>> {
    let mut bars = vec![];
    let mut skip = false;
    for (i, c) in s.char_indices() { if std::mem::take(&mut skip) { continue; } match c { '\\' => skip = true, '|' => bars.push(i), _ => {} } }
    let mut v: Vec<Range<usize>> = bars.windows(2).map(|w| w[0] + 1..w[1]).collect();
    // The last bar may be missing.
    if let Some(b) = bars.last() { if !s[b + 1..].trim().is_empty() { v.push(b + 1..s.len()); } }
    v
}
fn wide(s: &str) -> usize { s.chars().map(|c| if enc::hidden(c) { 0 } else if matches!(c, '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ff60}' | '\u{1f300}'..='\u{1faff}') { 2 } else { 1 }).sum() }
/// The rows of a table with spaces put in, so that it lines up in any program.
fn lined(rows: &[String]) -> Vec<String> {
    let v: Vec<Vec<&str>> = rows.iter().map(|r| cells(r).into_iter().map(|c| r[c].trim()).collect()).collect();
    let n = v.iter().map(|r| r.len()).max().unwrap_or(0);
    let w: Vec<usize> = (0..n).map(|k| v.iter().zip(rows).filter(|(_, r)| !md::divider(r)).map(|(r, _)| r.get(k).map_or(0, |c| wide(c))).max().unwrap_or(0).max(3)).collect();
    v.iter().zip(rows).map(|(r, s)| {
        let line = md::divider(s);
        let pad = &s[..s.len() - s.trim_start().len()];
        let c: Vec<String> = (0..n).map(|k| { let c = r.get(k).copied().unwrap_or(""); if line { let (a, b) = (c.starts_with(':'), c.len() > 1 && c.ends_with(':')); format!("{}{}{}", if a { ":" } else { "-" }, "-".repeat(w[k].saturating_sub(2)), if b { ":" } else { "-" }) } else { format!("{c}{}", " ".repeat(w[k] - wide(c))) } }).collect();
        format!("{pad}| {} |", c.join(" | "))
    }).collect()
}
impl Doc {
    /// The rows of the table that a line belongs to. Only with a line of dashes under its first row is it one.
    pub fn table(&self, l: usize) -> Option<Range<usize>> {
        let row = |l: usize| self.buf.line_end(l).saturating_sub(self.buf.line_start(l)) < 4000 && md::table(&self.buf.line(l));
        if !self.is_note() || !row(l) { return None; }
        let (mut a, mut b) = (l, l + 1);
        while a > 0 && l - a < 300 && row(a - 1) { a -= 1; }
        while b < self.buf.lines() && b - l < 300 && row(b) { b += 1; }
        (b - a > 1 && md::divider(&self.buf.line(a + 1))).then_some(a..b)
    }
    /// To the next or the last cell. After the very last one comes a new row.
    pub fn next_cell(&mut self, back: bool) -> bool {
        let m = self.main();
        let l = self.buf.line_of(m.h);
        if self.sels.len() > 1 || self.buf.line_of(m.a) != l { return false; }
        let Some(t) = self.table(l) else { return false };
        let mut all: Vec<Range<usize>> = vec![];
        for k in t.clone() { let s = self.buf.line(k); if md::divider(&s) { continue; } let a = self.buf.line_start(k); for c in cells(&s) { let w = &s[c.clone()]; let lead = (w.len() - w.trim_start().len()).min(1); let n = w.trim().len(); let from = a + c.start + if n == 0 { lead } else { w.len() - w.trim_start().len() }; all.push(from..from + n); } }
        let i = all.partition_point(|c| c.start <= m.range().start);
        let to = if back { i.checked_sub(2) } else { Some(i) };
        match to.map(|k| all.get(k).cloned()) {
            None => {}
            Some(Some(c)) => self.sels = vec![Sel::new(c.start, c.end)],
            Some(None) => { self.sels = vec![Sel::at(self.buf.line_end(t.end - 1))]; self.new_row(); }
        }
        true
    }
    /// Enter in a table: a new row under this one. In an empty last row it ends the table.
    pub fn new_row(&mut self) -> bool {
        let m = self.main();
        let l = self.buf.line_of(m.h);
        if self.sels.len() > 1 || !m.empty() { return false; }
        let Some(t) = self.table(l) else { return false };
        let s = self.buf.line(l);
        let (a, e) = (self.buf.line_start(l), self.buf.line_end(l));
        if m.h == a { return false; }
        if l + 1 == t.end && l > t.start + 1 && cells(&s).into_iter().all(|c| s[c].trim().is_empty()) { self.apply(vec![(a..e, String::new())], Then::Stay, Why::Other); return true; }
        // Not between the first row and its dashes.
        let at = if l == t.start { self.buf.line_end(l + 1) } else { e };
        let n = cells(&self.buf.line(t.start)).len().max(1);
        let eol = self.eol.str();
        self.apply(vec![(at..at, format!("{eol}|{}", "  |".repeat(n)))], Then::At(vec![Sel::at(at + eol.len() + 2)]), Why::Other);
        true
    }
}

impl App {
    /// Changes a text, in its tab if it is open and else in its file. Gives what the file held before, for an undo.
    fn change(&mut self, p: &Path, f: impl Fn(&str) -> Vec<(Range<usize>, String)>) -> Option<(usize, Option<Vec<u8>>)> {
        if let Some(i) = self.has(p) {
            self.rouse(i);
            let d = &mut self.tabs[i].d;
            if d.locked || d.ro || d.gone { return None; }
            let before = if d.dirty() { None } else { std::fs::read(p).ok() };
            let e = f(&d.buf.all());
            let n = e.len();
            if n > 0 { d.apply(e, Then::Stay, Why::Other); self.keep_tab(i, false); }
            return Some((n, before));
        }
        let old = std::fs::read(p).ok()?;
        let mut d = store::open(p, None).ok()?;
        if d.locked { return None; }
        let e = f(&d.buf.all());
        let n = e.len();
        if n > 0 { d.apply(e, Then::Stay, Why::Other); store::save(&mut d, p).ok()?; }
        Some((n, Some(old)))
    }
    /// Ticks a task in the list. If its line is another by now, nothing happens.
    pub fn tick(&mut self, p: &Path, line: usize, text: &str) {
        if self.comes_again(text) { return; }
        let done = self.change(p, |t| {
            let mut at = 0;
            for (i, s) in t.split_inclusive('\n').enumerate() { if i == line { return match s.find("[ ]").filter(|_| s.trim() == text) { Some(k) => vec![(at + k + 1..at + k + 2, "x".into())], None => vec![] }; } at += s.len(); }
            vec![]
        });
        match done { Some((1, _)) => { for n in &mut self.notes { if find::same(&n.path, p) { std::sync::Arc::make_mut(&mut n.scan).tasks.retain(|x| x.0 != line); } } self.say(tr("Done")); } _ => self.say(tr("That task is not there any more")) }
        self.read_notes();
    }
    /// Takes the time out of a line, so it no longer reminds. The words stay.
    pub fn unremind(&mut self, p: &Path, text: &str) {
        let done = self.change(p, |t| {
            let mut at = 0;
            let mut st = 0;
            for s in t.split_inclusive('\n') { let l = s.trim_end_matches(['\r', '\n']); let code = md::in_code(st).is_some(); st = md::next(l, st); if !code && day::plain_line(s) == text { return day::cut(s).map(|r| (at + r.start..at + r.end, String::new())).into_iter().collect(); } at += s.len(); }
            vec![]
        });
        if matches!(done, Some((1, _))) { self.due.retain(|d| d.path != p || d.line != text); self.say(tr("Reminder removed. Its line is still in the note.")); } else { self.say(tr("That reminder could not be removed. Open its note to change it.")); }
        self.read_notes();
    }
    /// A task that comes again stays open for the next time. True if this is one.
    pub fn comes_again(&mut self, s: &str) -> bool {
        let Some(a) = day::again(s) else { return false };
        self.say(fill!("Done. This comes again {say}. To end it, take out the @every part.", say = day::say(a.next(day::now()), day::now())));
        true
    }
    /// Opens a note at one of its lines.
    pub fn open_at(&mut self, p: &Path, line: usize) { self.over = Over::None; if self.open(p) { self.act(Act::Line(line)); } }
    /// Open tasks, the ones with a time first.
    pub fn tasks(&self) -> Vec<(Option<i64>, PathBuf, String, usize, String)> {
        let mut v: Vec<_> = self.notes.iter().flat_map(|n| n.scan.tasks.iter().map(|(l, s)| (self.due.iter().find(|d| d.path == n.path && d.line == *s).map(|d| d.at), n.path.clone(), n.title.clone(), *l, s.clone()))).collect();
        v.sort_by_key(|t| t.0.unwrap_or(i64::MAX));
        v
    }
    /// Reminders in notes that were just read or written.
    pub fn remind(&mut self, one: Option<&Path>) {
        if self.alone { return; }
        let v: Vec<(&Path, &Scan)> = self.notes.iter().filter(|n| one.is_none_or(|p| p == n.path)).map(|n| (n.path.as_path(), &*n.scan)).collect();
        // A note without reminders that never had one has nothing to tell.
        if let (Some(p), [n]) = (one, &v[..]) { if n.1.due.is_empty() && !self.due.iter().any(|d| d.path == p) { return; } }
        let new = day::put(&v, one.is_none());
        self.due = day::load();
        if let Some(d) = new.first().filter(|_| one.is_some()) { let s = day::say(d.at, day::now()); self.say(if crate::setup::is_installed().is_some() { fill!("Reminder: {s}", s = s) } else { crate::words::sentences(&[&fill!("Reminder: {s}.", s = s), tr("It needs Zakki to be installed.||a reminder")]) }); }
    }
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut m: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for n in &self.notes { for t in &n.scan.tags { m.entry(t.to_lowercase()).or_insert((t.clone(), 0)).1 += 1; } }
        let mut v: Vec<_> = m.into_values().collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.1));
        v
    }
    /// The notes with a tag, in the sidebar.
    pub fn show_tag(&mut self, t: &str) { (self.set.side, self.set.panel) = (true, 0); self.fields[Focus::Side as usize].set(&format!("#{}", t.trim_start_matches('#'))); self.side_hits = None; self.rolls[0].top = 0; }

    // ---- names ----

    /// When a note has a new title and the caret has left it, links to it in other notes get the new one too.
    pub fn relink(&mut self) {
        for i in 0..self.tabs.len() {
            let t = &self.tabs[i];
            if t.asleep.is_some() || t.d.shut || t.d.gone || !t.d.is_note() || !t.d.path.as_ref().is_some_and(|p| store::in_notes(p)) { continue; }
            let d = &t.d;
            let first = (0..d.buf.lines().min(50)).find(|l| !d.buf.line(*l).trim().is_empty()).unwrap_or(0);
            if i == self.cur && self.active && d.buf.line_of(d.main().h) <= first { continue; }
            let new = d.name.clone();
            let Some(old) = self.tabs[i].d.was.replace(new.clone()) else { continue };
            if old != new { self.links_to(&old, &new); }
        }
    }
    fn links_to(&mut self, old: &str, new: &str) {
        let l = old.trim().to_lowercase();
        // Another note by that name is the one that is meant now.
        if l.is_empty() || new.trim().is_empty() || new.contains(['[', ']', '|', '#']) || l == new.to_lowercase() && old == new || self.notes.iter().any(|n| n.title.to_lowercase() == l && l != new.to_lowercase()) { return; }
        let v: Vec<PathBuf> = self.notes.iter().filter(|n| n.scan.links.contains(&l)).map(|n| n.path.clone()).collect();
        let (mut n, mut undo) = (0, vec![]);
        for p in v { if let Some((k, b)) = self.change(&p, |t| relinked(t, &l, new)) { if k > 0 { n += 1; undo.extend(b.map(|b| (p, b))); } } }
        if n == 0 { return; }
        self.every.undo = undo.into_iter().map(|(p, b)| undoable(p, b)).collect();
        self.tell("files", 0, false, count!("Links to “{old}” now say “{new}”, in {n} notes.", n, old = old, new = new), &[(tr("Undo"), "undo-files")]);
        self.read_notes();
    }
    /// A new name for a note or a file.
    pub fn call_it(&mut self, q: &str) {
        let (q, i) = (q.trim().to_string(), self.cur);
        if q.is_empty() { return; }
        let d = self.d();
        if d.is_note() && !d.shut && d.key.is_none() && d.path.as_ref().is_none_or(|p| store::in_notes(p)) {
            if d.ro { return self.say(tr(RO)); }
            let l = (0..d.buf.lines().min(50)).find(|l| !d.buf.line(*l).trim().is_empty());
            let was = d.name.clone();
            match l { Some(l) => { let s = d.buf.line(l); let a = d.buf.line_start(l); let n = md::kind(&s, d.state(l)).1.min(s.len()); d.apply(vec![(a + n..a + s.len(), q)], Then::Stay, Why::Other); } None => d.insert(&format!("# {q}"), Why::Other) }
            let own = std::mem::replace(&mut d.own_name, true);
            self.keep_tab(i, true);
            self.tabs[i].d.own_name = own;
            self.rename(i);
            let new = self.tabs[i].d.name.clone();
            self.tabs[i].d.was = Some(new.clone());
            if was != new { self.links_to(&was, &new); }
            self.after.push(After::Keep);
            return self.reveal(false);
        }
        let Some(p) = d.path.clone().filter(|_| !d.gone) else { return self.run("save-as") };
        let secret = store::secret(&p);
        let name = if secret { format!("{}.zlock", store::file_name(&q)) } else { q };
        if !secret && (name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']) || name.ends_with(['.', ' '])) { return self.say(tr("Windows does not allow that name")); }
        let to = p.with_file_name(&name);
        if to.exists() && !find::same(&to, &p) { return self.say(tr("There is a file by that name already")); }
        // A name that Windows doesn't take, or too long a one, is no problem of Zakki's.
        if let Err(e) = std::fs::rename(&p, &to) { if !matches!(e.raw_os_error(), Some(123 | 206)) { trouble::note(Problem::Save, &e); } return self.say(fill!("Not renamed: {why}", why = why(&e))); }
        crate::past::moved(&p, &to);
        crate::stick::moved(&p, &to);
        let d = self.d();
        d.path = Some(to.clone());
        if let Some(l) = lang::by_file(&name, "").filter(|l| !d.hex && !secret && *l != d.lang) { d.set_lang(l); }
        self.set.recent.retain(|r| !find::same(r, &p));
        self.recent(to);
        self.rename(i);
        self.read_notes();
        self.say(tr("Renamed"));
        self.after.push(After::Keep);
    }

    // ---- new notes ----

    pub fn use_template(&mut self, name: &str) { if let Some(t) = template(name) { self.from_text(&t, day::today()); } }
    fn from_text(&mut self, t: &str, day: i64) {
        let (s, at) = filled(t, day);
        self.blank();
        let d = self.d();
        d.auto = false;
        let at = enc::with_eol(&s[..at], d.eol).len();
        d.insert(&enc::with_eol(&s, d.eol), Why::Other);
        d.sels = vec![Sel::at(at.min(d.buf.len()))];
        let id = d.id;
        self.touched(0, id);
    }
    /// The note of a day. A template of the person's own called Daily is used for a new one.
    pub fn day_note(&mut self, n: i64) {
        let t = day::title(n);
        let l = t.to_lowercase();
        let there = self.tabs.iter().any(|x| x.d.is_note() && x.d.name.to_lowercase() == l) || self.notes.iter().any(|x| x.title.to_lowercase() == l) || os::notes().join(format!("{}.md", store::file_name(&t))).is_file();
        let own = templates().into_iter().find(|x| x.1 && x.0.eq_ignore_ascii_case("daily")).and_then(|x| template(&x.0));
        match own.filter(|_| !there) { Some(s) => { let s = if md::title(&filled(&s, n).0).contains(&t) { s } else { format!("# {{date}}\n\n{s}") }; self.from_text(&s, n); } None => self.follow_link(&t) }
    }
    pub fn name_template(&mut self, q: &str) {
        let p = templates_dir().join(format!("{}.md", store::file_name(q)));
        let t = self.doc().buf.all();
        let ok = std::fs::create_dir_all(templates_dir()).and_then(|_| os::write(&p, true, |w| w.write_all(t.as_bytes()))).map_err(|e| trouble::note(Problem::Save, &e)).is_ok();
        self.say(if ok { tr("Kept as a template. {date} and {time} in it are filled in.") } else { tr("The template could not be kept") });
    }
    /// A new table, or the one at the caret with its source lined up.
    pub fn make_table(&mut self) {
        let d = self.d();
        if !d.is_note() || d.locked { return self.say(tr("Tables are for notes")); }
        let l = d.buf.line_of(d.main().h);
        let eol = d.eol.str();
        if let Some(t) = d.table(l) {
            let rows: Vec<String> = t.clone().map(|l| d.buf.line(l)).collect();
            let e: Vec<_> = t.zip(rows.iter().zip(lined(&rows))).filter(|(_, (a, b))| *a != b).map(|(l, (_, b))| (d.buf.line_start(l)..d.buf.line_end(l), b)).collect();
            d.apply(e, Then::Stay, Why::Other);
            return self.say(tr("The table is lined up"));
        }
        let at = d.buf.line_end(l);
        let lead = if d.buf.line(l).trim().is_empty() { String::new() } else { format!("{eol}{eol}") };
        let from = at + lead.len() + 2;
        d.apply(vec![(at..at, format!("{lead}| One | Two | Three |{eol}| --- | --- | --- |{eol}|  |  |  |{eol}"))], Then::At(vec![Sel::new(from, from + 3)]), Why::Other);
    }
    /// A picture from the clipboard goes into a file of its own, and the note shows it.
    pub fn paste_picture(&mut self) -> bool {
        if !self.doc().is_note() || self.doc().locked { return false; }
        let Some(p) = crate::pic::paste(self.window as HWND) else { return false };
        self.put_picture(&p);
        true
    }
    pub fn put_picture(&mut self, p: &Path) {
        let d = self.d();
        let dir = d.path.as_ref().and_then(|p| p.parent()).map_or(os::notes().to_path_buf(), |p| p.into());
        let name = p.strip_prefix(&dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let m = d.main().range();
        let l = d.buf.line_of(m.start);
        let eol = d.eol.str();
        let before = if d.buf.slice(d.buf.line_start(l)..m.start).trim().is_empty() { "" } else { eol };
        let s = format!("{before}![](<{name}>){eol}");
        let (rev, id) = (d.rev, d.id);
        d.insert(&s, Why::Other);
        self.touched(rev, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_are_read() {
        let s = scan("# A #home\n- [ ] call @tomorrow 9:00\n- [x] done @today 9:00\n```\n- [ ] no #no\n```\n  - [ ] sub [[B c|x]] #Home #work/new\nmail a@b.c\nmeet @fri 8:00");
        assert_eq!(s.tasks.iter().map(|t| t.0).collect::<Vec<_>>(), [1, 6]);
        assert_eq!(s.tags, ["home", "work/new"]);
        assert_eq!((s.links, s.due), (vec!["b c".to_string()], vec!["- [ ] call @tomorrow 9:00".to_string(), "meet @fri 8:00".into()]));
    }
    #[test]
    fn links_follow_a_name() {
        let t = "see [[Old plan]] and [[old plan|this]]\r\n```\n[[Old plan]]\n```\n**[[Old plan#x]]** [[Old plans]]";
        let mut s = t.to_string();
        for (r, n) in relinked(t, "old plan", "New").into_iter().rev() { s.replace_range(r, &n); }
        assert_eq!(s, "see [[New]] and [[New|this]]\r\n```\n[[Old plan]]\n```\n**[[New#x]]** [[Old plans]]");
    }
    #[test]
    fn tables_work() {
        assert_eq!(cells("| a | b\\|c |  |").len(), 3);
        assert_eq!(cells("|a|b").len(), 2);
        let r = |v: &[&str]| lined(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(r(&["|a|long one|", "|-|:-:|", "|日本語|x|"]), ["| a      | long one |", "| ------ | :------: |", "| 日本語 | x        |"]);
        let mut d = Doc::new("x\n| a | b |\n|---|---|\n| c | d |\ny");
        d.eol = enc::Eol::Lf;
        assert_eq!((d.table(0), d.table(3)), (None, Some(1..4)));
        d.sels = vec![Sel::at(4)];
        let mut seen = vec![];
        for _ in 0..4 { assert!(d.next_cell(false)); seen.push(d.buf.slice(d.main().range())); }
        assert_eq!(seen, ["b", "c", "d", ""]);
        assert_eq!(d.buf.all(), "x\n| a | b |\n|---|---|\n| c | d |\n|  |  |\ny");
        d.next_cell(true);
        assert_eq!(d.buf.slice(d.main().range()), "d");
        // Enter in an empty last row ends the table.
        d.sels = vec![Sel::at(d.buf.line_start(4) + 2)];
        assert!(d.new_row() && d.buf.all() == "x\n| a | b |\n|---|---|\n| c | d |\n\ny");
        d.sels = vec![Sel::at(5)];
        assert!(d.new_row() && d.buf.all() == "x\n| a | b |\n|---|---|\n|  |  |\n| c | d |\n\ny");
    }
    #[test]
    fn templates_fill_in() { let (s, at) = filled("# {date}\n\n{here}x", 0); assert!(s.contains("1970") && s.ends_with("\n\nx") && at == s.len() - 1); }
}
