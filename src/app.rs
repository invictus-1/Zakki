//! Everything that is open: tabs, saving, finding, the palette. run.rs holds the commands, draw.rs shows it all, input.rs brings mouse and keys.
pub use crate::{exec::Run, pane::{Compare, Split}, word::Words};
use crate::words::{self, key, tr, Lang};
use crate::{more::{Series, HUES}, cmds::{self, CMDS}, doc::{Doc, Sel, Then, Why}, enc::{self, Eol}, find::{self, Finder, Found, News, Opt}, gfx::{Canvas, R}, lang::{self, Kind, LANGS}, md, os, path, problem_list::Problem, store::{self, Note, Set, Wrong}, trouble, update, theme, view::{Opts, View}};
use std::{collections::{HashMap, HashSet}, ops::Range, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, mpsc, Arc}, time::{Duration, Instant, SystemTime}};
use unicode_segmentation::UnicodeSegmentation;
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

pub const WM_DATA: u32 = WM_APP + 1;

/// Where the keyboard is. All but the page are fields of one line.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Focus { Find, With, Side, Pal, Mask, Page }

/// What a click on something does.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Act {
    No, /** Outside of what is on top: closes it. */ Away, Do(&'static str), Min, Max, Close, Tab(u64), Shut(u64), Menu(&'static str), Pick(usize), Field(Focus),
    Panel(u8), Open(PathBuf), Dir(PathBuf), Line(usize), Page, Bar, Map, Gutter, Roll(usize), Opt(u8), Scope(u8), /** A match in a file, or the file itself. */ Found(usize, usize), Drop(usize), Hush(usize),
    Set(&'static str), Theme(usize), /** Zakki in this language, or as Windows. */ Speak(Option<Lang>), Paper(u8), Size(bool, i8), Chapter(u8), Key(&'static str), KeyBack(&'static str), Preset(bool), Lang(usize), Enc(usize, bool), Eol(u8), Indent(u8), Clip(usize),
    /** The other half of the window. */ Half, /** What is between the halves. */ Divide, /** The side panel's edge. */ Edge, /** Reminds of the line at the caret, then. */ Remind(i64), /** The same, again and again. */ Again(String), /** A colour for a highlight. */ Mark(u8), /** The handle beside a line. */ Grip(usize), /** The arrow beside a heading. */ Fold(usize), /** Something for a day: a note, a task, a reminder. Asks for the words, or puts them there. */ DayAsk(i64, u8), DayPut(i64, u8, String), /** Saves first, or not, and closes. */ Answer(bool), /** Closes a half: this one, or the other. */ HalfShut(bool), With(u64), WithFile(PathBuf), RunLine(String, bool), Macro(String, bool), NameMacro(String), NameLang(String), Word(usize),
    /** Into a column: text, or numbers. */ Column(String, bool), Put(String), Color(u8), NameSet(String), /** A set of tabs: beside the others, instead of them, or away with it. */ Tabs(String, u8), DropFolder(PathBuf), /** The right word, or (true) a word to learn. */ Spell(String, bool),
    /** A task in the list: done, or gone to. */ Tick(PathBuf, usize, String), At(PathBuf, usize), /** Takes a reminder out of its line. */ Unremind(PathBuf, String), Tag(String), Template(String), NameTemplate(String), Past(PathBuf), Lost(PathBuf), Draft(PathBuf), Rename(String), /** Opens or closes a part of the tree. */ Node(u64), /** A place in this text. */ Spot(usize), Snip(String), /** A pattern to search with. */ Try(String), /** The note of a day. */ Day(i64), /** Months on or back. */ Month(i64), Password,
}
/// What the window has to do once the app is let go of, because Windows may call back.
pub enum After { Command(u32), Frame, /** Write down what changed, in a moment. */ Keep, Top(bool), Full(bool), Quit, Call(Box<dyn FnOnce(HWND)>) }

#[derive(Clone, Default, Debug)]
pub struct Field { pub s: String, pub a: usize, pub h: usize, pub x: f32 }
impl Field {
    pub fn set(&mut self, s: &str) { self.s = s.into(); self.a = 0; self.h = s.len(); }
    pub fn range(&self) -> Range<usize> { self.a.min(self.h)..self.a.max(self.h) }
    pub fn put(&mut self, t: &str) { let r = self.range(); let t: String = t.chars().filter(|c| !c.is_control()).take(if self.s.len() > 20_000 { 0 } else { 5000 }).collect(); self.s.replace_range(r.clone(), &t); self.h = r.start + t.len(); self.a = self.h; }
    fn step(&self, p: usize, on: bool, word: bool) -> usize {
        if word { if on { self.s.split_word_bound_indices().filter(|w| !w.1.trim().is_empty()).map(|w| w.0 + w.1.len()).find(|e| *e > p).unwrap_or(self.s.len()) } else { self.s.split_word_bound_indices().filter(|w| w.0 < p && !w.1.trim().is_empty()).map(|w| w.0).last().unwrap_or(0) } }
        else if on { self.s[p..].graphemes(true).next().map_or(p, |g| p + g.len()) } else { self.s[..p].graphemes(true).next_back().map_or(0, |g| p - g.len()) }
    }
    /// True if the key was for the field.
    pub fn key(&mut self, k: u32, ctrl: bool, shift: bool) -> bool {
        let r = self.range();
        let to = match k {
            0x25 => if !shift && !r.is_empty() { r.start } else { self.step(self.h, false, ctrl) },
            0x27 => if !shift && !r.is_empty() { r.end } else { self.step(self.h, true, ctrl) },
            0x24 => 0,
            0x23 => self.s.len(),
            0x41 if ctrl => { self.a = 0; self.h = self.s.len(); return true; }
            8 => { if r.is_empty() { self.a = self.step(self.h, false, ctrl); } self.put(""); return true; }
            0x2e if !shift => { if r.is_empty() { self.a = self.step(self.h, true, ctrl); } self.put(""); return true; }
            _ => return false,
        };
        self.h = to;
        if !shift { self.a = to; }
        true
    }
}

pub struct Tab { pub d: Doc, /** From the last session, and not read yet. True: its text is in a file of its own. */ pub asleep: Option<bool> }
pub struct Item { pub title: String, pub key: String, pub act: Act, pub on: bool, pub dead: bool, /** A line above it. */ pub line: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pal { Go, Lang, Enc, EncOpen, Eol, Indent, Theme, /** The language of Zakki itself. */ Speak, Clips, Links, Compare, Run, Macros, MacroDrop, MacroName, LangName, Column, Chars, Color, SetName, Sets(u8), Folders, Tags, Templates, TemplateName, Rename, /** Something to write on a day. */ Day(i64, u8), /** Any time for a reminder. */ When, /** Earlier versions. */ Past, /** Deleted notes. */ Lost, Drafts, Snips, /** Try out a pattern. */ Regex, /** The first or (true) the second time. */ Lock(bool), Unlock }
pub struct Choice { pub icon: &'static str, pub title: String, pub note: String, pub key: String, pub act: Act }
pub enum Over { None, Menu { x: i32, y: i32, rows: Vec<Item>, sel: Option<usize>, name: &'static str }, Pal { kind: Pal, rows: Vec<Choice>, sel: usize }, Settings, /** Before tabs close that are not saved. */ Ask { ids: Vec<u64>, lost: Vec<u64>, quit: bool } }
pub struct Notice { pub n: usize, pub doc: u64, pub key: &'static str, pub warn: bool, pub text: String, pub buttons: Vec<(&'static str, &'static str)> }
#[derive(Default, Clone, Copy)]
pub struct Roll { pub top: i32, pub all: i32, pub r: R, pub thumb: R }
#[derive(Clone, PartialEq, Debug)]
pub enum Drag { None, Text { word: Option<Range<usize>>, line: bool }, Column(usize, f32), Bar(i32), Map, Tab(u64), Field(Focus), Roll(usize, i32), /** Where in the bar it was taken hold of. */ Split(i32), /** The side panel's edge, and how far from it. */ Side(i32), /** Lines of a note, and the line they go before. */ Line((usize, usize), Option<usize>) }
#[derive(Default)]
pub struct Search { pub on: bool, pub replace: bool, pub opt: Opt, pub finder: Option<Finder>, pub bad: bool, pub hits: Vec<Range<usize>>, pub of: (u64, u64, u64), pub turn: u64, pub busy: bool, /** Go there when they are counted: which way. */ pub jump: Option<bool>, /** The same, for letters typed into the field. */ pub along: bool, /** The search that still counts. */ now: Arc<AtomicU64> }
#[derive(Default)]
pub struct Every { pub on: bool, /** Open tabs, notes, a folder. */ pub scope: u8, pub hits: Vec<Found>, pub shut: HashSet<usize>, pub get: Option<(mpsc::Receiver<News>, Arc<AtomicBool>)>, pub read: usize, pub many: bool, pub sel: usize, pub asked: String, pub undo: Vec<Undone> }
#[derive(Clone, Debug)]
pub enum Rec { Key(u32, bool, bool, bool), Type(String), /** A command, from a macro of Notepad++. */ Do(String) }
pub enum Msg { Notes(Vec<Note>), /** The first lines of a linked note. */ Peek(String, Vec<String>), /** A backup, whether it was Zakki's own idea, and how it went. */ Backed(PathBuf, bool, std::io::Result<(usize, usize)>), Files(Vec<PathBuf>, Vec<PathBuf>), Spelled(Vec<(String, bool)>), Pic(crate::pic::Want, Arc<crate::pic::Pic>), Hits((u64, u64, u64), Vec<Range<usize>>), Side(String, HashSet<PathBuf>), Update(update::News), /** What a program that was run says, and how it ended. */ Out(u64, Vec<u8>), Ended(u64, Option<i32>), /** A file as it was committed. */ Git(u64, Option<Vec<u64>>), /** What differs between two folders. */ Folders(PathBuf, PathBuf, String), /** The notes are copied to another folder. */ Moved(PathBuf, crate::place::Map, Option<std::io::Error>) }
#[derive(Clone, PartialEq, Debug)]
pub enum Up { Idle, Looking, Newest, Out, Getting(u32), Ready(PathBuf), Failed(String) }

pub struct App {
    pub window: isize, pub cv: Canvas, pub set: Set, pub keymap: HashMap<String, &'static str>, /** Keys that only count in notes. */ pub note_keys: HashMap<String, &'static str>,
    pub tabs: Vec<Tab>, pub cur: usize, /** Tab ids, the last used one at the end. */ pub used: Vec<u64>, pub closed: Vec<(String, u64)>, pub walk: Option<(Vec<u64>, usize)>,
    pub view: View, pub zoom: f32, pub focus: Focus, pub over: Over, pub active: bool, pub lit: bool, pub maximized: bool, pub full: bool, pub calm: bool,
    pub hits: Vec<(R, Act)>, pub nodes: Vec<crate::access::Node>, /** The first hit of what lies on top. */ pub layer: usize, pub hover: (i32, i32), pub press: Option<Act>, pub drag: Drag, pub ring: Option<Act>, pub tab_x: i32, pub tab_show: bool,
    pub fields: [Field; 5], pub field_at: [R; 5], pub search: Search, pub every: Every, pub notices: Vec<Notice>, pub said: Option<(String, Instant)>,
    pub notes: Vec<Note>, pub side_hits: Option<(String, HashSet<PathBuf>)>, pub files: Vec<PathBuf>, pub open_dirs: HashSet<PathBuf>, pub outline: ((u64, u64), Vec<(usize, usize, String)>),
    pub clips: Vec<String>, pub steps: Vec<Rec>, pub recording: bool, pub playing: bool, /** Sidebar, results, settings, palette. */ pub rolls: [Roll; 4], pub chapter: u8, /** The problem log as the settings show it, asked for once. */ pub problems: Option<crate::trouble::Page>, pub catching: Option<&'static str>,
    pub up: Up, pub release: Option<update::Release>, pub offer: bool, pub by_hand: bool, /** Install as soon as it is here. */ pub eager: bool, pub follow: Option<u64>, pub notepad: bool, /** Notepad's line in the menu of a right click, if Settings has a switch for it. */ pub menu_line: Option<crate::setup::Line>, pub comp_at: R,
    pub tips: Vec<(R, String)>, pub tip_on: bool, pub last_sel: usize, pub counted: ((u64, u64), String), pub moved: bool, pub dirs: HashMap<PathBuf, Vec<(bool, PathBuf)>>,
    /** What closes once it is saved, and whether Zakki does too. */ pub then_close: Option<(Vec<u64>, bool)>, /** The small note window. */ pub quick: bool, /** A second window, beside one that cannot be reached. */ pub alone: bool, /** Programs that wait for a tab to close. */ pub waits: Vec<(u64, String)>, /** The setup of an update is running already. */ pub leaving: bool,
    pub split: Option<Split>, pub compare: Option<Compare>, pub words: Option<Words>, pub hint: Option<crate::more::Hint>, pub run: Option<Run>, /** The line that was run last, if it had its own window, and the tab. */ pub ran: Option<(String, bool, u64)>, pub macros: Vec<(String, Vec<Rec>)>,
    /** A note on the desktop, in this window. */ pub stick: Option<crate::stick::Stick>, pub due: Vec<crate::day::Due>, /** The month in the calendar, counted from year 0. 0 is this one. */ pub month: i64, /** For a tab and its text (id, rev): whether Clear finished and Restore have anything to do. */ pub finished: (u64, u64, bool, bool), /** What the list of earlier versions or deleted notes shows. */ pub past: Vec<(PathBuf, String, String)>, /** The version beside a tab. */ pub old: Option<(u64, PathBuf)>, /** A paste that was held back. */ pub held: Option<(u64, usize, String)>,
    pub git: HashMap<u64, crate::git::Git>, /** The line of the output that was gone to last. */ pub spot: Option<(u64, usize)>, /** The notes are being copied to another folder. */ pub moving: bool, /** Other versions of notes that were told about. */ pub twins: HashSet<PathBuf>, /** The JSON on top as a tree, and what was opened or closed in it. */ pub tree: ((u64, u64), std::rc::Rc<Vec<crate::tree::Node>>), pub turned: HashSet<u64>,
    /** A password typed once. */ pub pass: String, /** Copies of recovered drafts that were opened, and the draft of each. */ pub drafts: HashMap<u64, PathBuf>, /** The copy whose draft gets a password now, and not the note on top. */ pub hiding: Option<u64>, /** The field on top shows dots. */ pub secret: bool, /** The last key or click. */ pub used_at: Instant,
    /** The link under the mouse. */ pub peek: Option<crate::peek::Peek>, /** A backup is being written. */ pub backing: bool, /** The note and its state that a pulled line is from. */ pub pulled: (u64, u64),
    pub after: Vec<After>, pub send: mpsc::Sender<Msg>, get: mpsc::Receiver<Msg>, count: usize, pub ready: bool,
}

pub fn now() -> u64 { SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()) }
pub fn wake(window: isize) -> impl Fn() + Send + Sync + Clone + 'static { move || unsafe { PostMessageW(window as HWND, WM_DATA, 0, 0); } }
/// How well words fit a name. Higher is better.
pub fn fit(q: &str, s: &str) -> Option<i32> {
    let (q, l) = (q.trim().to_lowercase(), s.to_lowercase());
    if q.is_empty() { return Some(0); }
    if l.starts_with(&q) { return Some(100); }
    if let Some(i) = l.find(&q) { return Some(if l[..i].ends_with(|c: char| !c.is_alphanumeric()) { 80 } else { 60 }); }
    if q.contains(' ') && q.split_whitespace().all(|w| l.contains(w)) { return Some(50); }
    let mut it = l.chars();
    (q.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|x| x == c)) && q.chars().count() > 1).then_some(10)
}

impl App {
    pub fn new(scale: f32, set: Set) -> App {
        let (send, get) = mpsc::channel();
        App {
            window: 0, cv: Canvas::new(scale, set.theme), keymap: cmds::keymap(&set.keys, set.npp), note_keys: cmds::note_keys(&set.keys, set.npp), tabs: vec![], cur: 0, used: vec![], closed: vec![], walk: None, view: View::default(), zoom: 1.0, focus: Focus::Page, over: Over::None, active: true, lit: true, maximized: false, full: false, calm: false,
            hits: vec![], nodes: vec![], layer: 0, hover: (-1, -1), press: None, drag: Drag::None, ring: None, tab_x: 0, tab_show: true, fields: Default::default(), field_at: Default::default(), search: Search::default(), every: Every::default(), notices: vec![], said: None,
            notes: vec![], side_hits: None, files: vec![], open_dirs: HashSet::new(), outline: Default::default(), clips: vec![], steps: vec![], recording: false, playing: false, rolls: Default::default(), chapter: 0, problems: None, catching: None,
            up: Up::Idle, release: None, offer: false, then_close: None, drafts: HashMap::new(), hiding: None, by_hand: false, eager: false, follow: None, notepad: false, menu_line: None, comp_at: R::default(), tips: vec![], tip_on: false, last_sel: 0, counted: Default::default(), moved: false, dirs: HashMap::new(), quick: false, alone: false, waits: vec![], leaving: false, split: None, compare: None, words: None, hint: None, run: None, ran: None, macros: vec![], stick: None, due: vec![], month: 0, finished: (0, u64::MAX, false, false), past: vec![], old: None, held: None, git: HashMap::new(), spot: None, moving: false, twins: HashSet::new(), tree: Default::default(), turned: HashSet::new(), pass: String::new(), secret: false, used_at: Instant::now(), peek: None, backing: false, pulled: (0, 0), after: vec![], send, get, count: 0, ready: false, set,
        }
    }
    pub fn d(&mut self) -> &mut Doc { &mut self.tabs[self.cur].d }
    pub fn doc(&self) -> &Doc { &self.tabs[self.cur].d }
    pub fn find(&self, id: u64) -> Option<usize> { self.tabs.iter().position(|t| t.d.id == id) }
    pub fn opts(&self) -> Opts { let s = &self.set; Opts { zoom: self.zoom, wrap: s.wrap && self.compare.is_none(), marks: s.marks, numbers: s.numbers, map: s.map && !self.calm, paper: s.paper, size: s.size, note_size: s.note_size, spell: s.spell, sheet: s.sheet, swatch: s.swatch, middle: s.middle, tint: s.tint, focus: self.active && self.focus == Focus::Page && matches!(self.over, Over::None) && !self.every.on } }
    pub fn say(&mut self, s: impl Into<String>) { self.said = Some((s.into(), Instant::now())); }
    pub fn tell(&mut self, key: &'static str, doc: u64, warn: bool, text: impl Into<String>, buttons: &[(&'static str, &'static str)]) { self.hush(key, doc); self.count += 1; self.notices.push(Notice { n: self.count, doc, key, warn, text: text.into(), buttons: buttons.to_vec() }); }
    pub fn hush(&mut self, key: &str, doc: u64) { self.notices.retain(|n| n.key != key || n.doc != doc); }
    pub fn told(&self, key: &str, doc: u64) -> bool { self.notices.iter().any(|n| n.key == key && n.doc == doc) }
    pub fn call(&mut self, f: impl FnOnce(HWND) + 'static) { self.after.push(After::Call(Box::new(f))); }
    /// The keys of a command, as long as they do this here.
    pub fn keys_of(&self, id: &str) -> String { let k = cmds::by(id).map_or("", |c| cmds::key_of(c, &self.set.keys, self.set.npp)); if !cmds::NOTES.contains(&id) && self.doc().dresses() && self.note_keys.contains_key(k) { String::new() } else { words::keys(k) } }
    /// What some keys do, here and now.
    pub fn meant(&self, k: &str) -> Option<&'static str> {
        let n = self.note_keys.get(k).copied();
        let here = self.focus == Focus::Page && self.doc().dresses();
        if here { n } else { None }.or_else(|| self.keymap.get(k).copied()).or(n.filter(|_| self.focus == Focus::Page))
    }
    /// Zakki speaks another language from now on.
    pub fn speak(&mut self, l: Option<Lang>) {
        self.set.lang = l;
        words::speak(l);
        self.cv.reword();
        self.counted.0 = (0, 0);
        self.save_set();
        crate::quick::poke();
        crate::stick::tell(crate::stick::WM_SEEN, self.window);
        self.run("settings");
    }
    pub fn save_set(&mut self) { self.keymap = cmds::keymap(&self.set.keys, self.set.npp); self.note_keys = cmds::note_keys(&self.set.keys, self.set.npp); self.set.save(); }

    // ---- tabs ----

    /// What a tab is called.
    pub fn name(d: &Doc) -> String {
        let head = || d.buf.slice(0..d.buf.floor(2000.min(d.buf.len())));
        match &d.path {
            // A tab's name is written down with the session, so a locked note only has the name of its file.
            Some(p) if d.key.is_some() => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            Some(p) if !(d.is_note() && store::in_notes(p)) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            p if d.is_note() && d.buf.len() > 0 && !d.brief => store::about(&head(), p.as_deref().unwrap_or(Path::new(tr("New note")))).0,
            Some(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            None if d.brief => d.name.clone(),
            None if d.is_note() => tr("New note").into(),
            None => fill!("New {name}", name = lang::name(d.lang)),
        }
    }
    pub fn rename(&mut self, i: usize) { if self.tabs[i].asleep.is_none() { self.tabs[i].d.name = App::name(&self.tabs[i].d); } }
    pub fn add(&mut self, d: Doc) { let at = (self.cur + 1).min(self.tabs.len()); let at = at.max(self.tabs.iter().filter(|t| t.d.pinned).count()); self.tabs.insert(at, Tab { d, asleep: None }); self.rename(at); self.show(at); self.after.push(After::Keep); }
    pub fn blank(&mut self) { let mut d = Doc::new(""); (d.tab, d.spaces) = (self.set.tab, self.set.spaces); self.add(d); }
    /// Reads a tab from the last session when it is first looked at.
    pub fn rouse(&mut self, i: usize) {
        let Some(own) = self.tabs[i].asleep.take() else { return };
        let d = &mut self.tabs[i].d;
        let was = d.disk;
        let fine = store::wake(d, own);
        let (id, name) = (d.id, d.name.clone());
        if !fine && d.part && !d.shut {
            // There, but another program has it. The tab goes on waiting, with nothing lost and nothing written.
            self.tabs[i].asleep = Some(own);
            return self.tell("unread", id, true, fill!("{name} can't be read right now. Another program may be using it. Nothing is lost.", name = name), &[(tr("Try again"), "wake"), (tr("Close the tab"), "close")]);
        }
        self.hush("unread", id);
        let d = &self.tabs[i].d;
        if !fine {
            let p = d.path.as_ref().map_or(name, |p| p.display().to_string());
            self.tell("gone", id, true, fill!("{p} is not there any more.", p = p), &[(tr("Close the tab"), "close")]);
        } else if own && d.path.as_deref().and_then(store::disk).is_some_and(|n| Some(n) != was) { self.changed(id); }
        self.rename(i);
    }
    pub fn changed(&mut self, id: u64) { self.tell("changed", id, true, tr("Another program changed this file, and this tab has changes too."), &[(tr("Load the file"), "load"), (tr("Keep mine"), "keep-mine")]); }
    pub fn show(&mut self, i: usize) {
        if i >= self.tabs.len() { return; }
        self.rouse(i);
        self.commit();
        let id = self.tabs[i].d.id;
        // A tab that the other half shows is gone to, not shown twice.
        if id != self.doc().id && self.split.is_some() { if self.split.as_ref().is_some_and(|s| s.id == id) { self.flip(); } else { self.hand_over(); } }
        self.cur = i;
        self.tab_show = true;
        if self.walk.is_none() { self.used.retain(|u| *u != id); self.used.push(id); }
        self.every.on = false;
        self.focus = Focus::Page;
        if !self.told("unread", id) { self.check(i); }
        self.git_look(i, false);
        self.tell_twin();
        let d = &mut self.tabs[i].d;
        if d.was.is_none() && d.path.is_some() { d.was = Some(d.name.clone()); }
        if d.shut && !d.gone { if !self.told("shut", id) { self.told_shut(id); } if self.ready { self.pal(Pal::Unlock, ""); } }
    }
    /// Takes a tab away, and shows the one that was used before it.
    pub fn drop_tab(&mut self, i: usize) -> Tab {
        let t = self.tabs.remove(i);
        // Without it, its half goes to the last tab that is not in the other one. With no such tab, the window is whole again.
        let mut other = self.split.as_ref().map(|s| s.id).filter(|o| *o != t.d.id);
        if other.is_none() { self.split = None; }
        if i == self.cur && other.is_some() && !self.used.iter().any(|u| *u != t.d.id && Some(*u) != other && self.find(*u).is_some()) { (self.split, other) = (None, None); }
        self.let_wait(Some(t.d.id));
        self.notices.retain(|n| n.doc != t.d.id);
        self.git.remove(&t.d.id);
        self.used.retain(|u| *u != t.d.id);
        if self.tabs.is_empty() { self.cur = 0; self.blank(); }
        else if i < self.cur { self.cur -= 1; }
        else if i == self.cur { let to = self.used.iter().rev().find(|u| Some(**u) != other).and_then(|u| self.find(*u)).unwrap_or(i.min(self.tabs.len() - 1)); self.cur = to; self.show(to); }
        self.after.push(After::Keep);
        t
    }
    /// Tells a program that waits for this tab, or for all of them, to go on.
    pub fn let_wait(&mut self, id: Option<u64>) {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE}};
        self.waits.retain(|(d, name)| { if id.is_some_and(|i| i != *d) { return true; } if name.starts_with("Local\\ZakkiTab") { unsafe { let e = OpenEventW(EVENT_MODIFY_STATE, 0, os::wide(name).as_ptr()); if !e.is_null() { SetEvent(e); CloseHandle(e); } } } false });
    }
    /// Closing never asks. What is not in a file can come back.
    pub fn close_now(&mut self, id: u64) {
        let Some(i) = self.find(id) else { return };
        self.keep_tab(i, false);
        if self.tabs[i].d.key.is_some() { self.second(i); }
        let t = &self.tabs[i];
        if t.d.brief { if self.run.as_ref().is_some_and(|r| r.doc == id) { self.stop_run(); } self.drop_tab(i); return; }
        let own = t.asleep.unwrap_or(t.d.path.is_none() || t.d.dirty());
        if t.asleep.is_none() && own && !t.d.locked && t.d.buf.len() > 0 && !store::keep(&t.d) { if t.d.key.is_some() { return self.say(tr("This locked note could not be saved, so it stays open")); } let big = t.d.buf.len() as u64 > crate::enc::BIG; self.tell("big", id, true, if big { tr("This text is too big to keep without a file. Save it first.") } else { tr("This text could not be kept without a file. The disk may be full. Save it first.") }, &[(tr("Save"), "save"), (tr("Close without saving"), "close-lose")]); return; }
        self.shut(i, own);
    }
    pub fn shut(&mut self, i: usize, own: bool) {
        let t = self.drop_tab(i);
        if t.d.buf.len() == 0 && t.d.path.is_none() && t.asleep.is_none() { return; }
        if t.asleep.is_none() { store::keep_steps(&t.d); }
        if own { self.say(fill!("{name} is kept. Ctrl+Shift+T brings it back.", name = t.d.name)); }
        if let Some(p) = &t.d.path { self.recent(p.clone()); }
        self.closed.push((store::pack(&t.d, own), t.d.id));
        self.thin();
    }
    /// Thirty closed tabs can come back. Those that are only files go first. A text that is in no file goes to the recovered drafts.
    fn thin(&mut self) {
        while self.closed.len() > 30 {
            let own = |c: &(String, u64)| store::unpack(&c.0).is_some_and(|d| d.1) && store::has_text(c.1);
            let last = self.closed.len() - 1;
            let k = self.closed[..last].iter().position(|c| !own(c)).unwrap_or(0);
            let c = &self.closed[k];
            // One that can't be put there stays in the list.
            if own(c) { if store::protect_draft(c.1).is_err() { return; } store::forget(c.1); }
            self.closed.remove(k);
        }
    }
    pub fn reopen(&mut self) {
        let Some((l, _)) = self.closed.pop() else { self.say(tr("No closed tab to bring back")); return };
        let Some((d, own)) = store::unpack(&l) else { return };
        if let Some(i) = d.path.as_ref().and_then(|p| self.has(p)) { self.show(i); return; }
        let at = (self.cur + 1).min(self.tabs.len());
        self.tabs.insert(at, Tab { d, asleep: Some(own) });
        self.show(at);
        self.after.push(After::Keep);
    }
    pub fn recent(&mut self, p: PathBuf) { self.set.recent.retain(|r| !find::same(r, &p)); self.set.recent.insert(0, p); self.set.recent.truncate(40); }
    pub fn has(&self, p: &Path) -> Option<usize> { self.tabs.iter().position(|t| t.d.path.as_ref().is_some_and(|q| find::same(q, p))) }
    /// Opens a file, or shows it if it is open already. A file that is not there yet is made when it is saved.
    pub fn open(&mut self, p: &Path) -> bool {
        let p = std::path::absolute(p).unwrap_or(p.into());
        if p.is_dir() { self.set.folder = Some(p.clone()); self.set.more.clear(); self.files.clear(); self.open_dirs = HashSet::from([p]); (self.set.side, self.set.panel) = (true, 1); self.read_folder(); return true; }
        if let Some(i) = self.has(&p) { self.show(i); return true; }
        let d = match store::open(&p, None) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => { let mut d = Doc::new(""); d.lang = lang::by_file(&p.file_name().unwrap_or_default().to_string_lossy(), "").unwrap_or(lang::TEXT); d.auto = false; d.gone = true; d.path = Some(p.clone()); (d.tab, d.spaces) = (self.set.tab, self.set.spaces); d }
            // Windows says 123 or 161 to a name that no file can have.
            Err(e) => { if !matches!(e.raw_os_error(), Some(123 | 161)) { trouble::note(Problem::Open, &e); } self.tell("open", 0, true, fill!("{path} could not be opened: {why}.", path = p.display(), why = why(&e)), &[]); return false; }
        };
        self.recent(p);
        let (id, huge, paged, hex, part) = (d.id, d.huge(), d.buf.is_paged(), d.hex, d.part);
        // An untouched new note makes room.
        let spare = self.tabs.get(self.cur).filter(|t| t.asleep.is_none() && t.d.path.is_none() && t.d.buf.len() == 0 && !t.d.pinned && self.split.as_ref().is_none_or(|s| s.id != t.d.id)).map(|t| t.d.id);
        self.add(d);
        if let Some(i) = spare.and_then(|s| self.find(s)) { self.drop_tab(i); }
        if hex { self.told_hex(id, part); }
        else if part { self.tell("hex", id, true, tr("Some bytes of this file do not fit this encoding. It is only shown, so that nothing is lost."), &[(tr("Choose another encoding"), "enc-open")]); }
        else if huge { self.tell("huge", id, false, tr("This file is very big, so the map and folding are off. Save often: unsaved changes to it are not kept."), &[]); }
        else if paged { self.tell("huge", id, false, tr("This file is big. Save often: unsaved changes to it are not kept."), &[]); }
        true
    }

    /// Says what can be done with a file that is shown as numbers.
    pub fn told_hex(&mut self, id: u64, part: bool) { self.tell("hex", id, false, if part { tr("This file is not text. Its first part is shown as numbers and cannot be changed here.") } else { tr("This file is shown as numbers. Type over the numbers or the letters to change it. Delete takes a byte out, Insert puts one in.") }, &[]); }

    // ---- saving and keeping ----

    /// Writes the tab to its file. Without one, asks where.
    pub fn save(&mut self, i: usize) -> bool {
        self.rouse(i);
        let d = &mut self.tabs[i].d;
        if d.locked && (!d.hex || d.part) { let brief = d.brief; self.say(if brief { tr("This is only shown here. Copy it to keep it.") } else { tr("This file is only shown here, so it cannot be saved") }); return false; }
        let Some(p) = d.path.clone() else {
            // A note saves itself. Anything else needs a name.
            if d.is_note() { self.keep_tab(i, true); let d = &self.tabs[i].d; let (ok, blank) = (d.path.is_some(), d.buf.len() < 2000 && d.buf.all().trim().is_empty()); self.say(if ok { tr("Saved in your notes") } else if blank { tr("There is nothing to save yet") } else { tr("This note could not be saved in your notes folder. Try again, or use Save as.") }); return false; }
            self.show(i);
            self.run("save-as");
            return false;
        };
        if store::disk(&p).is_some_and(|n| Some(n) != d.disk) {
            let id = d.id;
            if d.dirty() || d.gone || d.disk.is_none() { if self.both(i) { return false; } self.tell("changed", id, true, tr("Another program changed this file after it was opened here."), &[(tr("Load the file"), "load"), (tr("Save mine over it"), "save-over")]); return false; }
            // Nothing was changed here, so the newer file is the right one.
            self.load(i, None);
            self.say(tr("The file was newer, so it was loaded"));
            return false;
        }
        self.write(i, &p)
    }
    pub fn write(&mut self, i: usize, p: &Path) -> bool {
        let d = &mut self.tabs[i].d;
        let id = d.id;
        match store::save(d, p) {
            Ok(()) => { d.kept = d.rev; let (own, snips) = (p.starts_with(App::langs_dir()), find::same(p, &crate::snip::file())); if store::in_notes(p) { let w = self.window; crate::stick::tell(crate::stick::WM_SEEN, w); } self.notices.retain(|n| n.doc != id || !matches!(n.key, "save" | "changed" | "gone" | "big")); self.note_changed(i); if own { self.read_langs(); } if snips { let n = crate::snip::load(); self.say(count!("Saved. {n} snippets of your own.", n)); } self.git_look(i, false); true }
            Err(Wrong::Char(c)) => { let e = d.enc.name(); self.tell("save", id, true, fill!("“{c}” does not exist in {e}. Nothing was saved yet.", c = c, e = e), &[(tr("Save as UTF-8"), "save-utf8")]); false }
            Err(Wrong::Io(e)) => { let b: &[_] = if e.kind() == std::io::ErrorKind::PermissionDenied { &[(tr("Save as administrator"), "save-admin"), (tr("Save as"), "save-as")] } else { &[(tr("Try again"), "save"), (tr("Save as"), "save-as")] }; self.tell("save", id, true, fill!("Not saved: {why}.", why = why(&e)), b); false }
        }
    }
    pub fn save_to(&mut self, i: usize, p: PathBuf) {
        let d = &mut self.tabs[i].d;
        if d.part { return self.say(tr("This file is only shown here, so it cannot be saved")); }
        if d.key.is_some() { return self.say(tr("Take the password off first")); }
        let l = lang::by_file(&p.file_name().unwrap_or_default().to_string_lossy(), "");
        let old = (d.path.replace(p.clone()), d.own_name);
        d.own_name = false;
        if self.write(i, &p) {
            let d = &mut self.tabs[i].d;
            match l.filter(|_| !d.hex) { Some(l) if d.lang != l => { d.set_lang(l); d.detected = false; } None if d.is_note() => d.set_lang(lang::TEXT), _ => {} }
            d.auto = false;
            self.recent(p);
            self.say(tr("Saved"));
        } else {
            (self.tabs[i].d.path, self.tabs[i].d.own_name) = old;
            // The tab has its old file again, so no button here may write to that one.
            let id = self.tabs[i].d.id;
            if let Some(n) = self.notices.iter_mut().find(|n| n.key == "save" && n.doc == id) { n.buttons = vec![if n.buttons.iter().any(|b| b.1 == "save-utf8") { (tr("Save as UTF-8"), "save-as-utf8") } else { (tr("Save as"), "save-as") }]; }
        }
        self.rename(i);
    }
    /// Puts a note's new title and time in the list.
    fn note_changed(&mut self, i: usize) {
        let d = &self.tabs[i].d;
        let Some(p) = d.path.clone().filter(|p| store::in_notes(p)) else { return };
        if store::secret(&p) { return self.read_notes(); }
        let (title, line) = store::about(&d.buf.slice(0..d.buf.floor(2000.min(d.buf.len()))), &p);
        let scan = crate::notes::scan(&d.buf.slice(0..d.buf.floor((1 << 20).min(d.buf.len())))).into();
        self.notes.retain(|n| !find::same(&n.path, &p));
        self.notes.insert(0, Note { path: p.clone(), title, line, when: SystemTime::now(), scan });
        self.remind(Some(&p));
    }
    /// A note goes to its own file, named after its first line. Anything else that is not saved goes to a recovery file.
    pub fn keep_tab(&mut self, i: usize, now: bool) {
        // A note on the desktop has no other way to be saved, whatever its encoding.
        let any = self.stick.is_some();
        let t = &mut self.tabs[i];
        if t.asleep.is_some() || t.d.kept == t.d.rev && !now || t.d.locked && (!t.d.hex || t.d.part) || t.d.brief { return; }
        let d = &mut t.d;
        let blank = d.buf.len() < 2000 && d.buf.all().trim().is_empty();
        let title = md::title(&d.buf.slice(0..d.buf.floor(2000.min(d.buf.len()))));
        if d.hex { if !d.dirty() || store::keep(d) { d.kept = d.rev; } return; }
        if d.key.is_some() && d.path.is_some() { return self.keep_locked(i); }
        if d.path.is_none() && d.is_note() && !blank {
            let p = store::note_path(&title, None);
            if store::save(d, &p).is_ok() { d.path = Some(p); d.own_name = true; d.kept = d.rev; self.note_changed(i); return; }
        } else if let Some(p) = d.path.clone().filter(|p| store::in_notes(p) && (any || d.enc.e == encoding_rs::UTF_8) && !d.gone) {
            if !d.dirty() { d.kept = d.rev; return; }
            if d.disk.is_some() && store::disk(&p).is_some_and(|n| Some(n) != d.disk) { let id = d.id; if store::keep(d) || d.buf.len() as u64 > enc::BIG { d.kept = d.rev; } if !self.told("changed", id) { self.changed(id); } return; }
            // An emptied note leaves no file behind.
            if d.own_name && blank { crate::past::deleted(&p); let _ = std::fs::remove_file(&p); (d.path, d.disk, d.kept) = (None, None, d.rev); self.notes.retain(|n| !find::same(&n.path, &p)); return; }
            let mut to = p.clone();
            if d.own_name { to = store::note_path(&title, Some(&p)); if to != p && std::fs::rename(&p, &to).is_err() { to = p.clone(); } }
            if to != p { crate::past::moved(&p, &to); crate::stick::moved(&p, &to); self.due.retain(|d| d.path != p); let d = &mut self.tabs[i].d; d.path = Some(to.clone()); self.notes.retain(|n| !find::same(&n.path, &p)); }
            if self.write(i, &to) { return; }
        }
        let d = &mut self.tabs[i].d;
        if d.path.is_some() && !d.dirty() || store::keep(d) || d.buf.len() as u64 > enc::BIG { d.kept = d.rev; }
    }
    /// Writes down everything that changed. With `all`, also how to undo it.
    pub fn keep(&mut self, all: bool) {
        if self.stick.is_some() { return self.stick_keep(all); }
        if self.quick { return crate::quick::keep_all(self, all); }
        if let Some(c) = &mut self.compare { c.due = true; }
        for i in 0..self.tabs.len() { self.git_marks(i, true); }
        for i in 0..self.tabs.len() { self.keep_tab(i, false); if all && self.tabs[i].d.key.is_some() { self.second(i); } if all && self.tabs[i].asleep.is_none() && !self.tabs[i].d.brief { store::keep_steps(&self.tabs[i].d); } }
        store::save_session(&self.listed(), self.alone);
        if !all { self.relink(); }
    }
    /// The list of tabs, one line each.
    pub fn listed(&self) -> String {
        let mut o = format!("cur\t{}\n", self.tabs[..self.cur].iter().filter(|t| !t.d.brief).count());
        if let Some(s) = self.split.as_ref().filter(|s| self.compare.is_none() && self.find(s.id).is_some_and(|i| !self.tabs[i].d.brief)) { o += &format!("split\t{} {} {} {} {}\n", s.id, s.first as u8, s.down as u8, s.share, s.both as u8); }
        for t in self.tabs.iter().filter(|t| !t.d.brief) { o += &format!("tab\t{}\n", store::pack(&t.d, t.asleep.unwrap_or(t.d.path.is_none() || t.d.dirty() || t.d.path.as_ref().is_some_and(|p| p.starts_with(crate::lock::apart()))))); }
        for (l, _) in &self.closed { o += &format!("closed\t{l}\n"); }
        o
    }
    /// Brings back every tab of the last time. Only the one on top is read now.
    pub fn restore(&mut self, text: &str) {
        let (mut cur, mut split) = (0, vec![]);
        for l in text.lines() {
            let Some((k, v)) = l.split_once('\t') else { continue };
            match k {
                "cur" => cur = v.parse().unwrap_or(0),
                "split" => split = v.split(' ').filter_map(|n| n.parse::<f64>().ok()).collect(),
                "tab" => if let Some((d, own)) = store::unpack(v) { if self.set.back || own || d.pinned { self.tabs.push(Tab { d, asleep: Some(own) }); } },
                "closed" => if let Some((d, _)) = store::unpack(v) { self.closed.push((v.into(), d.id)); },
                _ => {}
            }
        }
        // A new note that nothing was written in has no text to bring back.
        let keep = |t: &Tab| t.d.path.is_some() || store::has_text(t.d.id);
        let before = self.tabs.iter().take(cur).filter(|t| !keep(t)).count();
        self.tabs.retain(keep);
        self.used = self.tabs.iter().map(|t| t.d.id).collect();
        if self.tabs.is_empty() { self.blank(); } else { let n = self.tabs.len(); self.cur = 0; self.show((cur - before.min(cur)).min(n - 1)); }
        let id = text.lines().find_map(|l| l.strip_prefix("split\t")?.split(' ').next()?.parse::<u64>().ok());
        if let (Some(i), [_, first, down, share, both]) = (id.and_then(|i| self.find(i)), &split[..]) { self.beside(i, *down == 1.0); if let Some(s) = &mut self.split { (s.first, s.share, s.both) = (*first == 1.0, (*share as f32).clamp(0.15, 0.85), *both == 1.0); } }
    }
    /// Looks whether another program changed the file. Nothing unsaved is ever written over.
    pub fn check(&mut self, i: usize) {
        if self.told("unread", self.tabs[i].d.id) { return self.rouse(i); }
        let t = &mut self.tabs[i];
        let (Some(p), None) = (t.d.path.clone(), t.asleep) else { return };
        let id = t.d.id;
        match store::disk(&p) {
            None if self.stick.is_some() => self.stick_lost(),
            None => if t.d.disk.is_some() && !t.d.gone { let typed = t.d.dirty(); t.d.gone = true; t.d.set_dirty(); t.d.rev += 1; if t.d.key.is_some() && !typed { t.d.kept = t.d.rev; } self.after.push(After::Keep); self.tell("gone", id, true, tr("This file was moved or deleted. Saving makes it again."), &[(tr("Save"), "save"), (tr("Close the tab"), "close")]); },
            // It was away when the tab was first looked at, and nothing was written since.
            _ if t.d.gone && t.d.disk.is_none() && !t.d.dirty() && t.d.buf.len() == 0 => self.load(i, None),
            n if n == t.d.disk || t.d.disk.is_none() => {}
            _ if t.d.dirty() => if !self.both(i) && !self.told("changed", id) { self.changed(id); },
            _ => self.load(i, None),
        }
    }
    /// Takes the file's text again, as one change that can be undone.
    pub fn load(&mut self, i: usize, force: Option<enc::Enc>) {
        if self.tabs[i].asleep.is_some() { return self.rouse(i); }
        if self.load_secret(i) { return; }
        let d = &mut self.tabs[i].d;
        let Some(p) = d.path.clone() else { return };
        // What the file says now comes in, also where nobody may type.
        let ro = std::mem::take(&mut d.ro);
        // A log that grows is not worth a copy each time.
        if self.follow != Some(d.id) && d.disk != store::disk(&p) || d.dirty() { crate::past::text(&p, d, d.dirty()); }
        match if force.is_some() { enc::open(&p, force) } else { store::again(&p, Some(d.enc).filter(|_| !d.locked), d.hex) } {
            Ok(o) => {
                let end = d.main().h == d.buf.len() && d.buf.len() > 0;
                (d.enc, d.disk, d.gone) = (o.enc, store::disk(&p), false);
                if o.buf.is_paged() || d.buf.is_paged() || o.hex || o.lossy || d.locked {
                    let m = d.main();
                    let mut n = Doc::new("");
                    (n.buf, n.enc, n.eol, n.disk, n.path, n.lang, n.id, n.auto, n.pinned, n.color) = (o.buf, o.enc, o.eol, d.disk, d.path.clone(), d.lang, d.id, false, d.pinned, d.color);
                    n.paints = std::mem::take(&mut d.paints);
                    n.take(o.hex, o.lossy);
                    // Back from numbers, it is what its name says.
                    if d.hex && !o.hex { n.lang = lang::by_file(&d.name, "").unwrap_or(lang::TEXT); n.guess_indent(); }
                    n.sels = vec![Sel::new(n.buf.floor(m.a), n.buf.floor(m.h))];
                    n.top = d.top.min(n.buf.lines() - 1);
                    n.rev = d.rev + 1;
                    *d = n;
                } else {
                    d.eol = o.eol;
                    // Only the part that differs, so carets and folds stay.
                    let (a, b) = (d.buf.all(), o.buf.all());
                    let mut s = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
                    while !a.is_char_boundary(s) || !b.is_char_boundary(s) { s -= 1; }
                    let mut e = a[s..].bytes().rev().zip(b[s..].bytes().rev()).take_while(|(x, y)| x == y).count();
                    while !a.is_char_boundary(a.len() - e) || !b.is_char_boundary(b.len() - e) { e -= 1; }
                    if a != b { d.apply(vec![(s..a.len() - e, b[s..b.len() - e].into())], Then::Stay, Why::Other); }
                }
                d.set_saved();
                d.kept = d.rev;
                let (id, odd) = (d.id, d.part && !d.hex);
                if end && self.follow == Some(id) { d.sels = vec![Sel::at(d.buf.len())]; if i == self.cur { self.reveal(false); } }
                self.notices.retain(|n| n.doc != id || !matches!(n.key, "changed" | "gone" | "save"));
                self.rename(i);
                self.hush("hex", id);
                if odd { self.tell("hex", id, true, tr("Some bytes of this file do not fit this encoding. It is only shown, so that nothing is lost."), &[(tr("Choose another encoding"), "enc-open")]); }
            }
            Err(e) => { store::unread(&e); self.say(fill!("Could not load it: {why}", why = why(&e))); }
        }
        self.tabs[i].d.ro = ro;
        self.git_look(i, false);
        if self.tabs[i].d.sift.is_some() { self.sift_again(i); }
    }

    // ---- what happens beside the typing ----

    /// The first things that can wait until the window is up.
    pub fn settle(&mut self) {
        self.ready = true;
        if store::new_drafts() {
            self.tell("drafts", 0, false, tr("Drafts without a tab were kept separately."), &[(tr("See drafts"), "drafts")]);
        }
        // Behind whatever the tabs have to say, as that matters more.
        if store::Set::unread() { self.tell("unread-settings", 0, true, tr("Your settings couldn't be read, so Zakki uses its usual ones for now. Your own settings file is left as it is."), &[(tr("What happened"), "problems")]); }
        if os::notes_unread() { self.tell("unread-where", 0, true, fill!("The file that says where your notes are couldn't be read, so Zakki uses {path} for now. Close Zakki and open it again.", path = os::notes().display()), &[(tr("What happened"), "problems")]); }
        if trouble::ended_badly() { self.tell("crashed", 0, false, tr("Zakki ended without closing the last time. Your text is as it was last kept."), &[(tr("What happened"), "problems")]); self.notices.rotate_right(1); }
        self.due = crate::day::load();
        crate::past::thin();
        if !self.alone { crate::stick::all(); }
        self.read_notes();
        self.read_macros();
        // Once, and only if there is something to bring over.
        if !self.set.offered && !self.alone && crate::npp::place().is_some() { self.set.offered = true; self.set.save(); self.tell("npp", 0, false, tr("Notepad++ has tabs on this PC. Zakki can open them too, with the text that was never saved."), &[(tr("Bring them over"), "npp"), (tr("No, thanks"), "npp-no")]); }
        if self.set.folder.is_some() { self.read_folder(); }
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.d.id).chain(self.closed.iter().map(|c| c.1)).collect();
        let alone = self.alone;
        std::thread::spawn(move || { if !alone { store::sweep(&ids); update::tidy(); crate::setup::tidy(); } });
        if self.set.look { self.look(false); }
        self.back_up(true);
    }
    pub fn look(&mut self, by_hand: bool) {
        if matches!(self.up, Up::Looking | Up::Getting(_) | Up::Ready(_)) { self.by_hand |= by_hand; return; }
        (self.up, self.by_hand) = (Up::Looking, by_hand);
        let (s, w) = (self.send.clone(), wake(self.window));
        update::look(move |n| { let _ = s.send(Msg::Update(n)); w(); });
    }
    pub fn fetch(&mut self) { let Some(r) = self.release.clone() else { return }; self.up = Up::Getting(0); let (s, w) = (self.send.clone(), wake(self.window)); update::get(r, move |n| { let _ = s.send(Msg::Update(n)); w(); }); }
    pub fn read_notes(&mut self) { let (s, w, old) = (self.send.clone(), wake(self.window), self.notes.clone()); std::thread::spawn(move || { let _ = s.send(Msg::Notes(store::notes(&old))); w(); }); }
    pub fn read_folder(&mut self) {
        let Some(first) = self.set.folder.clone() else { return };
        self.open_dirs.insert(first);
        let v = self.folders();
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || { let mut o = vec![]; let stop = AtomicBool::new(false); for f in &v { find::files(f, "", &stop, |p| { o.push(p); if o.len() >= 30_000 { stop.store(true, Relaxed); } }); } let _ = s.send(Msg::Files(v, o)); w(); });
    }
    /// Looks for words inside the notes as well as in their titles.
    pub fn side_asked(&mut self) {
        self.rolls[0].top = 0;
        self.side_hits = None;
        let q = self.fields[Focus::Side as usize].s.clone();
        if self.set.panel != 0 || q.trim().len() < 2 { return; }
        let Ok(f) = Finder::new(q.trim(), Opt::default()) else { return };
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || { let (get, _) = find::start(f, vec![os::notes().into()], "*.md;*.txt".into(), vec![], || {}); let v = get.into_iter().filter_map(|n| match n { News::File(f) => Some(f.path), _ => None }).collect(); let _ = s.send(Msg::Side(q, v)); w(); });
    }
    /// News from threads. True if something on screen is different.
    pub fn receive(&mut self) -> bool {
        let mut any = false;
        while let Ok(m) = self.get.try_recv() {
            any = true;
            match m {
                Msg::Peek(t, v) => self.peek_came(t, v),
                Msg::Backed(p, own, r) => self.backed(p, own, r),
                Msg::Pic(w, p) => crate::pic::came(w, p),
                Msg::Moved(p, m, e) => self.notes_moved(p, m, e),
                Msg::Notes(v) => { self.notes = v; self.remind(None); self.tell_twin(); if matches!(&self.over, Over::Pal { kind: Pal::Go, sel: 0, .. }) { self.fill(); } }
                Msg::Files(f, v) => if self.folders() == f { self.files = v; },
                Msg::Spelled(v) => crate::spell::learnt(v),
                Msg::Hits(of, v) => if of == self.search.of { self.search.hits = v; self.search.busy = false; if let Some(on) = self.search.jump.take() { self.jump(on); } else if std::mem::take(&mut self.search.along) { self.go_along(); } },
                Msg::Out(n, b) => self.heard(n, &b),
                Msg::Ended(n, c) => self.ended(n, c),
                Msg::Git(id, v) => self.git_came(id, v),
                Msg::Folders(a, b, t) => self.folders_came(a, b, t),
                Msg::Side(q, v) => if q == self.fields[Focus::Side as usize].s { self.side_hits = Some((q, v)); },
                Msg::Update(n) => match n {
                    update::News::Newest => { self.up = Up::Newest; self.set.looked = now(); self.set.save(); }
                    update::News::Out(r) => { self.set.looked = now(); self.set.save(); self.release = Some(r); self.up = Up::Out; self.offer = true; if self.set.by_itself { self.fetch(); } }
                    update::News::Part(p) => self.up = Up::Getting(p),
                    update::News::Ready(p) => { self.up = Up::Ready(p); if std::mem::take(&mut self.eager) { self.run("update-now"); } }
                    // Offline, Zakki stays quiet. Only a check by hand reports it.
                    update::News::Failed(e) => { self.eager = false; self.up = if self.by_hand { Up::Failed(e) } else if self.release.is_some() { Up::Out } else { Up::Idle }; }
                },
            }
        }
        if let Some((get, _)) = &self.every.get {
            let mut end = false;
            for n in get.try_iter() { any = true; match n {
                News::File(f) => { let at = self.every.hits.partition_point(|x| x.path < f.path); self.every.hits.insert(at, f); self.every.shut = self.every.shut.iter().map(|s| if *s >= at { s + 1 } else { *s }).collect(); }
                News::End(n, many) => { (self.every.read, self.every.many, end) = (n, many, true); }
            } }
            if end { self.every.get = None; }
        }
        any
    }
    /// After anything that may have changed the text on top.
    pub fn touched(&mut self, rev: u64, id: u64) {
        let i = self.cur;
        if self.tabs[i].d.id != id || self.tabs[i].d.rev == rev { return; }
        self.reveal(false);
        self.after.push(After::Keep);
        self.rename(i);
        self.theme_typed();
        self.hush("paste", id);
    }
    /// Colours a new note as code if it clearly is code.
    pub fn detect(&mut self) {
        let i = self.cur;
        let d = &mut self.tabs[i].d;
        if !self.set.detect || !d.auto || d.lang != lang::NOTE || d.buf.len() < 12 || d.buf.len() > 4 << 20 { return; }
        let Some(l) = lang::detect(&d.buf.slice(0..d.buf.floor(20_000.min(d.buf.len())))).filter(|l| !matches!(LANGS[*l].kind, Kind::Note | Kind::Text)) else { return };
        // One that is in the notes already needs more than a few commands among its words.
        if d.path.is_some() && d.buf.lines() > 3 && !matches!(lang::txt("", &d.buf.slice(0..d.buf.floor(20_000.min(d.buf.len())))), lang::Txt::Code(_)) { return; }
        d.set_lang(l);
        (d.auto, d.detected) = (false, true);
        // The note it was for a moment leaves no file behind.
        if d.own_name { if let Some(p) = d.path.take() { if store::disk(&p) == d.disk { crate::past::deleted(&p); let _ = std::fs::remove_file(&p); } self.notes.retain(|n| n.path != p); } (d.own_name, d.disk) = (false, None); d.set_dirty(); }
        d.guess_indent();
        let id = d.id;
        self.tell("detect", id, false, fill!("This looks like {name}, so it is coloured that way.", name = lang::name(l)), &[(tr("Keep as a note"), "keep-note")]);
        self.rename(i);
    }
    pub fn paste(&mut self, raw: &str, exact: bool) {
        let (rev, id) = { let d = self.doc(); (d.rev, d.id) };
        let d = &mut self.tabs[self.cur].d;
        if d.ro { return self.say(tr(RO)); }
        if d.locked { self.say(tr("This file cannot be changed here")); return; }
        let p = enc::paste(raw, d.eol, self.set.tidy && !exact);
        d.paste(if exact { raw } else { &p.text });
        self.touched(rev, id);
        self.detect();
        if !exact && (p.broken > 0 && self.set.tidy || p.hidden > 0) {
            let b: &[_] = if p.hidden > 0 { &[(tr("Remove invisible"), "hidden")] } else { &[] };
            let text = match (if self.set.tidy { p.broken } else { 0 }, p.hidden) { (b, 0) => count!("{n} broken characters removed from what you pasted.", b), (0, h) => count!("What you pasted has {n} invisible characters, shown as small marks.", h), (b, h) => crate::words::sentences(&[&count!("{n} broken characters removed from what you pasted.", b), &count!("{n} invisible characters are left, shown as small marks.", h)]) };
            self.tell("paste", id, false, text, b);
        }
    }
    pub fn copied(&mut self, s: String) { if s.is_empty() { return; } let secret = self.doc().key.is_some(); if !os::clip_set(self.window as HWND, &s, secret) { trouble::note(Problem::Clipboard, trouble::windows()); self.say(tr("Another program is holding the clipboard. Try again.")); } if secret { return; } self.clips.retain(|c| *c != s); if s.len() < 1 << 20 { self.clips.insert(0, s); self.clips.truncate(20); } }

    // ---- finding ----

    pub fn query(&self) -> &str { &self.fields[Focus::Find as usize].s }
    /// Finds the matches again if the text or the question is another.
    pub fn seek(&mut self) {
        let d = &self.tabs[self.cur].d;
        let of = (d.id, d.rev, self.search.turn);
        if self.search.of == of { return; }
        (self.search.of, self.search.busy) = (of, false);
        self.search.hits.clear();
        let Some(f) = self.search.finder.clone() else { return };
        if d.buf.len() < 1 << 20 { self.search.hits = f.all(&d.buf, || true); return; }
        self.search.busy = true;
        let (b, s, w) = (d.buf.clone(), self.send.clone(), wake(self.window));
        let now = self.search.now.clone();
        now.store(of.1 ^ of.2 << 40 ^ of.0, Relaxed);
        // While letters are still coming in, each one ends the search before it.
        std::thread::spawn(move || { let on = || now.load(Relaxed) == of.1 ^ of.2 << 40 ^ of.0; std::thread::sleep(Duration::from_millis(80)); if !on() { return; } let v = f.all(&b, on); if on() { let _ = s.send(Msg::Hits(of, v)); w(); } });
    }
    /// The question changed.
    pub fn asked(&mut self) {
        let q = self.query().to_string();
        self.search.turn += 1;
        (self.search.finder, self.search.bad) = if q.is_empty() { (None, false) } else { match Finder::new(&q, self.search.opt) { Ok(f) => (Some(f), false), Err(_) => (None, true) } };
    }
    /// The selected words become the question.
    pub fn take_words(&mut self) {
        let d = self.doc();
        let m = d.main().range();
        let s = if m.len() < 500 { d.buf.slice(m) } else { String::new() };
        if !s.is_empty() && !s.contains('\n') { let s = if self.search.opt.regex { fancy_regex::escape(&s).into_owned() } else { s }; self.fields[0].set(&s); }
        let f = &mut self.fields[0];
        (f.a, f.h) = (0, f.s.len());
    }
    pub fn open_find(&mut self, replace: bool) { self.take_words(); self.every.on = false; self.search.on = true; self.search.replace |= replace; self.focus = Focus::Find; self.asked(); }
    /// To the next or the previous match, from the caret. Around the end it goes on at the start.
    pub fn jump(&mut self, on: bool) {
        if self.query().is_empty() { self.open_find(false); return; }
        if self.search.finder.is_none() { self.asked(); }
        self.seek();
        if self.search.busy { self.search.jump = Some(on); return; }
        let m = self.doc().main().range();
        let v = &self.search.hits;
        let i = if on { v.partition_point(|r| r.start < m.end || *r == m) } else { v.partition_point(|r| r.start < m.start).wrapping_sub(1) };
        let Some(r) = v.get(i).or(if on { v.first() } else { v.last() }).cloned() else { self.say(fill!("No match for “{what}”", what = self.query())); return };
        if i >= v.len() { self.say(if on { tr("Went on from the start") } else { tr("Went on from the end") }); }
        self.d().sels = vec![Sel::new(r.start, r.end)];
        self.reveal(true);
    }
    /// To the first match from where the caret is, while the question is still being typed.
    pub fn go_along(&mut self) {
        if self.search.busy { self.search.along = true; return; }
        let s = self.doc().main().range().start;
        if let Some(r) = self.search.hits.get(self.search.hits.partition_point(|r| r.start < s)).or(self.search.hits.first()).cloned() { self.d().sels = vec![Sel::new(r.start, r.end)]; self.reveal(true); }
    }
    /// Scrolls to the caret. Far away, it ends up in the middle.
    pub fn reveal(&mut self, far: bool) {
        let o = self.opts();
        let i = self.cur;
        let l = { let d = &self.tabs[i].d; d.buf.line_of(d.main().h) };
        let away = self.set.middle && !self.tabs[i].d.brief && !self.tabs[i].d.hex || far && !self.view.seen.iter().any(|s| s.at.0 == l && s.y > self.view.area.y as f32 && s.y < (self.view.area.bottom() - self.cv.px(60.0)) as f32);
        self.view.show(&mut self.cv, &mut self.tabs[i].d, &o, away);
    }
    pub fn swap(&mut self, all: bool) {
        self.seek();
        let Some(f) = self.search.finder.clone() else { return };
        let with = crate::enc::with_eol(&self.fields[1].s, self.doc().eol);
        let (rev, id) = (self.doc().rev, self.doc().id);
        if self.doc().ro { return self.say(tr(RO)); }
        if self.doc().locked { return; }
        if all {
            if self.doc().huge() { self.say(tr("This file is too big to replace everything at once")); return; }
            let e = f.replace_all(&self.doc().buf.all(), &with);
            let n = e.len();
            if f.gave_up() { return self.say(tr("This pattern is too much work for a text this long. Nothing was changed.")); }
            self.d().apply(e, Then::Stay, Why::Other);
            self.say(if n == 0 { tr("Nothing to replace").into() } else { count!("{n} replaced", n) });
        } else {
            let m = self.doc().main().range();
            if !self.search.hits.contains(&m) { self.jump(true); return; }
            let d = self.d();
            let (a, b) = (d.buf.floor(m.start.saturating_sub(5000)), d.buf.floor(m.end + 5000));
            let new = f.new_text(&d.buf.slice(a..b), &(m.start - a..m.end - a), &with);
            d.apply(vec![(m, new)], Then::End, Why::Other);
            self.jump(true);
        }
        self.touched(rev, id);
    }
    /// Looks in open tabs, in all notes or in a folder.
    pub fn search_all(&mut self) {
        if let Some((_, s)) = self.every.get.take() { s.store(true, Relaxed); }
        self.asked();
        self.every.hits.clear();
        self.every.shut.clear();
        (self.every.sel, self.every.read, self.every.many) = (0, 0, false);
        self.every.asked = self.query().into();
        self.rolls[1].top = 0;
        let Some(f) = self.search.finder.clone() else { return };
        if self.every.scope == 0 {
            for i in 0..self.tabs.len() {
                self.rouse(i);
                let d = &self.tabs[i].d;
                if d.huge() { continue; }
                let (hits, total) = find::in_text(&f, &d.buf.all());
                if total > 0 { let path = d.path.clone().unwrap_or_else(|| PathBuf::from(format!("\\\\tab\\{}", d.id))); self.every.hits.push(Found { path, hits, total }); }
            }
            self.every.read = self.tabs.len();
            return;
        }
        let root = if self.every.scope == 1 { vec![os::notes().to_path_buf()] } else { self.folders() };
        if root.is_empty() { return self.run("open-folder"); }
        let open = self.tabs.iter().filter(|t| t.asleep.is_none() && !t.d.buf.is_paged() && !t.d.locked).filter_map(|t| Some((t.d.path.clone()?, t.d.buf.all()))).collect();
        self.every.get = Some(find::start(f, root, self.fields[Focus::Mask as usize].s.clone(), open, wake(self.window)));
    }
    /// A tab without a file has a made-up path in the results.
    pub fn tab_of(&self, p: &Path) -> Option<usize> { match p.to_str().and_then(|s| s.strip_prefix("\\\\tab\\")).and_then(|s| s.parse().ok()) { Some(id) => self.find(id), None => self.has(p) } }
    pub fn go_found(&mut self, f: usize, k: usize) {
        let Some(h) = self.every.hits.get(f).and_then(|x| x.hits.get(k)) else { return };
        let (p, l, c, n) = (self.every.hits[f].path.clone(), h.line, h.col, h.len);
        match self.tab_of(&p) { Some(i) => self.show(i), None => if !self.open(&p) { return; } }
        let d = self.d();
        let a = d.buf.floor(d.buf.line_start(l.min(d.buf.lines() - 1)) + c);
        d.sels = vec![Sel::new(a, d.buf.floor(a + n))];
        self.reveal(true);
        self.search.on = true;
    }
    /// Replaces in every file of the list. What they held before is kept for one undo.
    pub fn swap_all(&mut self) {
        let Some(f) = self.search.finder.clone().filter(|_| self.every.asked == self.query() && self.every.get.is_none()) else { return };
        let with = self.fields[1].s.clone();
        let (mut files, mut n, mut failed, mut undo) = (0, 0, 0, vec![]);
        for x in std::mem::take(&mut self.every.hits) {
            if let Some(i) = self.tab_of(&x.path) {
                self.rouse(i);
                self.check(i);
                let d = &mut self.tabs[i].d;
                if d.locked || d.ro || !d.dirty() && d.path.as_ref().is_some_and(|p| store::disk(p) != d.disk) { failed += 1; continue; }
                // A tab with nothing unsaved stays saved. One with changes only gets one more.
                let before = if d.dirty() || d.path.is_none() { None } else { std::fs::read(&x.path).ok() };
                let e = f.replace_all(&d.buf.all(), &enc::with_eol(&with, d.eol));
                n += e.len();
                files += 1;
                d.apply(e, Then::Stay, Why::Other);
                if let Some(b) = before { if self.write(i, &x.path) { undo.push((x.path, b)); } }
                continue;
            }
            let done = (|| { let old = std::fs::read(&x.path).inspect_err(store::unread).ok()?; let mut d = store::open(&x.path, None).ok()?; if d.locked { return None; } let e = f.replace_all(&d.buf.all(), &enc::with_eol(&with, d.eol)); let k = e.len(); d.apply(e, Then::Stay, Why::Other); store::save(&mut d, &x.path).ok()?; undo.push((x.path.clone(), old)); Some(k) })();
            match done { Some(k) => { n += k; files += 1; } None => failed += 1 }
        }
        let some = !undo.is_empty();
        self.every.undo = undo.into_iter().map(|(p, b)| undoable(p, b)).collect();
        self.every.on = false;
        self.focus = Focus::Page;
        self.after.push(After::Keep);
        let text = crate::words::sentences(&[&count!("{total} replaced in {n} files.", files, total = n), &if failed > 0 { count!("{n} files could not be changed.", failed) } else { String::new() }]);
        let undo: &[_] = if some { &[(tr("Undo in every file"), "undo-files")] } else { &[] };
        self.tell("files", 0, failed > 0, text, undo);
        self.read_notes();
    }

    // ---- the palette and menus ----

    pub fn pal(&mut self, kind: Pal, q: &str) { self.fields[Focus::Pal as usize].set(q); self.fields[Focus::Pal as usize].a = q.len(); self.over = Over::Pal { kind, rows: vec![], sel: 0 }; self.focus = Focus::Pal; self.fill(); }
    /// Works out the palette's rows for what is typed.
    pub fn fill(&mut self) {
        let Over::Pal { kind, .. } = &self.over else { return };
        let kind = *kind;
        let q = self.fields[Focus::Pal as usize].s.clone();
        if kind == Pal::Go && q.starts_with('@') { self.outlined(); }
        let mut v: Vec<(i32, Choice)> = vec![];
        let mut put = |q: &str, icon, title: String, note: String, key: &str, act| { if let Some(s) = fit(q, &title).or_else(|| fit(q, &note).filter(|s| *s > 10).map(|s| s / 4)) { v.push((s, Choice { icon, title, note, key: key.into(), act })); } };
        let d = &self.tabs[self.cur].d;
        let is = |on: bool| if on { tr("Now||the choice that is in use").to_string() } else { String::new() };
        match kind {
            Pal::Go if q.starts_with('>') => { for c in CMDS { if c.id != "commands" { put(&q[1..], "", tr(c.title).into(), String::new(), &self.keys_of(c.id), Act::Do(c.id)); } } for (n, _) in &self.macros { put(&q[1..], "", fill!("Play “{n}”", n = n), tr("Macro").into(), &self.set.keys.iter().find(|k| k.0.strip_prefix("macro:") == Some(n)).map_or(String::new(), |k| words::keys(&k.1)), Act::Macro(n.clone(), false)); } }
            Pal::Go if q.starts_with(':') => { let n = q[1..].trim().parse::<usize>().unwrap_or(0); let last = d.buf.lines(); let l = n.clamp(1, last); put("", path::RIGHT, if n == 0 { fill!("Type a line number, 1 to {last}", last = last) } else { fill!("Go to line {l}", l = l) }, String::new(), "", if n == 0 { Act::No } else { Act::Line(l - 1) }); }
            Pal::Go if q.starts_with('@') => for (l, deep, name) in &self.outline.1 { put(&q[1..], path::OUTLINE, format!("{}{name}", "  ".repeat(*deep)), fill!("Line {what}", what = l + 1), "", Act::Line(*l)); },
            Pal::Go => {
                let mut seen = HashSet::new();
                for t in self.used.iter().rev().filter_map(|u| self.tabs.iter().find(|t| t.d.id == *u)) {
                    if let Some(p) = &t.d.path { seen.insert(p.to_string_lossy().to_lowercase()); }
                    if t.d.id == d.id && q.is_empty() { continue; }
                    put(&q, icon(t.d.lang), t.d.name.clone(), tr("Open||this file is open already").into(), "", Act::Tab(t.d.id));
                }
                for n in &self.notes { if seen.insert(n.path.to_string_lossy().to_lowercase()) { put(&q, path::NOTE, n.title.clone(), n.line.clone(), "", Act::Open(n.path.clone())); } }
                for p in self.set.recent.iter().chain(&self.files).take(if q.is_empty() { 60 } else { usize::MAX }) { if seen.insert(p.to_string_lossy().to_lowercase()) { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); put(&q, icon(lang::by_file(&n, "").unwrap_or(lang::TEXT)), n, p.parent().map_or(String::new(), |d| d.display().to_string()), "", Act::Open(p.clone())); } }
            }
            Pal::Lang => { let mut l: Vec<usize> = (0..LANGS.len()).collect(); l[2..].sort_by_key(|i| LANGS[*i].name.to_lowercase()); for i in l { put(&q, icon(i), lang::name(i).into(), is(i == d.lang), "", Act::Lang(i)); } }
            Pal::Compare => {
                put(&q, path::FOLDER, tr("Choose a file").into(), String::new(), "", Act::Do("compare-file"));
                put(&q, path::TEXT, tr("The saved file").into(), tr("What this tab changed").into(), "", Act::Do("compare-saved"));
                if d.git.is_some() { put(&q, path::DAYS, tr("The last commit").into(), tr("Git").into(), "", Act::Do("compare-git")); }
                put(&q, path::PASTE, tr("What was copied").into(), tr("The clipboard").into(), "", Act::Do("compare-clip"));
                let mut seen = HashSet::new();
                for t in self.used.iter().rev().filter_map(|u| self.tabs.iter().find(|t| t.d.id == *u)) { if let Some(p) = &t.d.path { seen.insert(p.to_string_lossy().to_lowercase()); } if t.d.id != d.id { put(&q, icon(t.d.lang), t.d.name.clone(), tr("Open||this file is open already").into(), "", Act::With(t.d.id)); } }
                for p in self.set.recent.iter().chain(&self.files).take(if q.is_empty() { 60 } else { usize::MAX }) { if seen.insert(p.to_string_lossy().to_lowercase()) { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); put(&q, icon(lang::by_file(&n, "").unwrap_or(lang::TEXT)), n, p.parent().map_or(String::new(), |d| d.display().to_string()), "", Act::WithFile(p.clone())); } }
            }
            Pal::Run => {
                if q.trim().is_empty() { put("", "", tr("Write a command, such as python \"$(FULL_CURRENT_PATH)\"").into(), String::new(), "", Act::No); }
                else { put("", path::RIGHT, tr("Run it here").into(), tr("Shows what it says in the lower half").into(), "", Act::RunLine(q.clone(), false)); put("", path::MAX, tr("Run it in its own window").into(), tr("For programs that ask for something").into(), "", Act::RunLine(q.clone(), true)); }
                for (_, r) in self.set.runs.iter().filter(|r| r.1 != q) { put("", "", r.clone(), tr("Used before").into(), "", Act::RunLine(r.clone(), false)); }
            }
            Pal::Macros | Pal::MacroDrop => for (n, s) in &self.macros { put(&q, "", n.clone(), count!("{n} steps||of a macro", s.len()), "", Act::Macro(n.clone(), kind == Pal::MacroDrop)); },
            Pal::MacroName | Pal::LangName => if q.trim().is_empty() { put("", "", tr("Write a name").into(), String::new(), "", Act::No); } else if kind == Pal::MacroName { put("", path::CHECK, fill!("Keep the macro as “{what}”", what = q.trim()), if self.macros.iter().any(|m| m.0 == q.trim()) { tr("Takes the place of the old one").into() } else { String::new() }, "", Act::NameMacro(q.clone())); } else { put("", path::CODE, fill!("Make the language “{what}”", what = q.trim()), String::new(), "", Act::NameLang(q.clone())); },
            Pal::Column => {
                if q.is_empty() { put("", "", tr("Write text, or a number such as 1 or 001").into(), String::new(), "", Act::No); put("", "", tr("+5 after it counts in fives, x2 uses each number twice").into(), "001 +5 x2".into(), "", Act::No); }
                if let Some(s) = Series::read(&q) { put("", path::OUTLINE, fill!("Count: {what}, {what2}, {what3}, {what4}", what = s.at(0), what2 = s.at(1), what3 = s.at(2), what4 = s.at(3)), String::new(), "", Act::Column(q.clone(), true)); }
                if !q.is_empty() { put("", path::TEXT, fill!("“{q}” on every line", q = q), String::new(), "", Act::Column(q.clone(), false)); }
            }
            Pal::Chars => for (c, n) in crate::more::chars(&q) { let own = n == fill!("Code {n}||the number of a character", n = c as u32) || n == tr("This one||the character that was typed"); put(if own { "" } else { q.trim() }, "", format!("{}   {n}", if c.is_whitespace() || enc::hidden(c) || c.is_control() { '␣' } else { c }), format!("U+{:04X}", c as u32), "", Act::Put(c.into())); },
            Pal::Color => { put(&q, "", tr("No colour").into(), is(d.color == 0), "", Act::Color(0)); for (i, (n, _)) in HUES.iter().enumerate() { put(&q, path::PALETTE, tr(n).into(), is(d.color as usize == i + 1), "", Act::Color(i as u8 + 1)); } }
            Pal::SetName => if q.trim().is_empty() { put("", "", tr("Write a name").into(), String::new(), "", Act::No); } else { put("", path::CHECK, fill!("Keep these tabs as “{what}”", what = q.trim()), if App::sets().iter().any(|s| s.eq_ignore_ascii_case(&store::file_name(&q))) { tr("Takes the place of the old one").into() } else { String::new() }, "", Act::NameSet(q.clone())); },
            Pal::Sets(k) => for n in App::sets() { put(&q, path::FOLDER, n.clone(), String::new(), "", Act::Tabs(n, k)); },
            Pal::Tags => for (t, n) in self.tags() { put(q.trim_start_matches('#'), path::TAG, t.clone(), count!("{n} notes", n), "", Act::Tag(t)); },
            Pal::Snips => for s in crate::snip::list(d.lang) { let a = s.about(); put(&q, path::CODE, s.word.clone(), a, if s.own { tr("Yours") } else { "" }, Act::Snip(s.word)); },
            Pal::Regex => {
                if q.is_empty() { for (p, w) in [(r"\d+", tr("Numbers")), (r"\b\w+@\w+\.\w+", tr("E-mail addresses, more or less")), (r"^\s*$", tr("Empty lines")), (r"(\w+) \1", tr("The same word twice"))] { put("", "", w.into(), String::new(), p, Act::Try(p.into())); } }
                else {
                    let n = d.buf.floor(d.buf.len().min(512 << 10));
                    match Finder::new(&q, Opt { regex: true, word: false, case: self.search.opt.case }) {
                        Err(e) => put("", path::WARN, e, String::new(), "", Act::No),
                        Ok(f) => { let t = d.buf.slice(0..n); let v = f.ranges(&t); let few: Vec<String> = v.iter().take(4).map(|r| format!("“{}”", t[r.clone()].split_whitespace().collect::<Vec<_>>().join(" ").chars().take(24).collect::<String>())).collect(); put("", path::SEARCH, match (v.len(), n < d.buf.len()) { (0, false) => tr("No match in this text").into(), (0, true) => tr("No match in the first part of this text").into(), (k, false) => count!("{n} matches in this text", k), (k, true) => count!("{n} matches in the first part of this text", k) }, few.join(", "), "", Act::Try(q.clone())); }
                    }
                    for (p, w, deep) in crate::tree::explain(&q) { put("", "", format!("{}{w}", "      ".repeat(deep)), String::new(), &p.replace(' ', "␣"), Act::No); }
                }
            }
            Pal::Past => for (f, t, n) in &self.past { put(&q, path::DAYS, t.clone(), n.clone(), "", Act::Past(f.clone())); },
            Pal::Drafts => for (f, t, n) in &self.past { put(&q, path::NOTE, t.clone(), n.clone(), "", Act::Draft(f.clone())); },
            Pal::Lost => for (f, t, n) in &self.past { put(&q, path::NOTE, t.clone(), n.clone(), "", Act::Lost(f.clone())); },
            Pal::Templates => for (n, own) in crate::notes::templates() { put(&q, path::NOTE, n.clone(), if own { tr("Yours").into() } else { String::new() }, "", Act::Template(n)); },
            Pal::When => { let (t, note, act) = self.when_row(&q); put("", if act == Act::No { "" } else { path::CHECK }, t, note, "", act); }
            Pal::Day(n, what) => { let (t, note, act) = self.day_row(n, what, &q); put("", if act == Act::No { "" } else { path::CHECK }, t, note, "", act); }
            Pal::TemplateName | Pal::Rename => if q.trim().is_empty() { put("", "", tr("Write a name").into(), String::new(), "", Act::No); } else if kind == Pal::Rename { put("", path::CHECK, fill!("Call it “{what}”", what = q.trim()), String::new(), "", Act::Rename(q.clone())); } else { put("", path::CHECK, fill!("Keep this note as the template “{what}”", what = q.trim()), if q.trim().eq_ignore_ascii_case("daily") { tr("Used for the note of each day").into() } else { String::new() }, "", Act::NameTemplate(q.clone())); },
            Pal::Lock(_) | Pal::Unlock => { if q.is_empty() { put("", "", if kind == Pal::Unlock { if self.said.as_ref().is_some_and(|s| crate::words::is(&s.0, crate::lock::WRONG)) { tr(crate::lock::WRONG) } else { tr("Type the password") } } else { tr("If you forget it, the note is lost. Nobody can get it back.") }.into(), String::new(), "", Act::No); } else { put("", path::LOCK, match kind { Pal::Lock(false) => tr("Next: the same password once more"), Pal::Lock(true) => tr("Lock the note"), _ => tr("Open the note") }.into(), String::new(), "", Act::Password); }
                if self.hiding.is_some() && kind != Pal::Unlock { for t in crate::lock::MOVING { put("", "", tr(t).into(), String::new(), "", Act::No); } } }
            Pal::Folders => for p in self.folders() { put(&q, path::FOLDER, p.display().to_string(), String::new(), "", Act::DropFolder(p)); },
            Pal::Enc | Pal::EncOpen => for (i, e) in enc::ENCODINGS.iter().enumerate() { put(&q, "", tr(e.0).into(), is(e.1 == d.enc), "", Act::Enc(i, kind == Pal::EncOpen)); },
            Pal::Eol => for (i, (n, e)) in [(tr("Windows (CRLF)"), Eol::Crlf), (tr("Linux and macOS (LF)"), Eol::Lf), (tr("Old Mac (CR)"), Eol::Cr)].into_iter().enumerate() { put(&q, "", n.into(), is(e == d.eol), "", Act::Eol(i as u8)); },
            Pal::Indent => for (i, n) in INDENTS.into_iter().enumerate() { put(&q, "", if n.0 { count!("{n} spaces", n.1) } else { fill!("Tabs, {tab} wide", tab = n.1) }, is(n == (d.spaces, d.tab)), "", Act::Indent(i as u8)); },
            Pal::Theme => { for i in 0..theme::count() { let (t, c) = theme::of(i); put(&q, path::PALETTE, tr(t.name).into(), tr(c.line).into(), "", Act::Theme(i)); } put(&q, path::PLUS, if theme::file().exists() { tr("Change my own theme") } else { tr("Make my own theme") }.into(), String::new(), "", Act::Do("my-theme")); }
            Pal::Speak => { put(&q, "", tr("Same as Windows").into(), is(self.set.lang.is_none()), "", Act::Speak(None)); for l in Lang::ALL { put(&q, "", l.name().into(), is(self.set.lang == Some(l)), "", Act::Speak(Some(l))); } }
            Pal::Clips => for (i, c) in self.clips.iter().enumerate() { put(&q, path::PASTE, c.split_whitespace().take(30).collect::<Vec<_>>().join(" ").chars().take(80).collect(), count!("{n} letters", c.chars().count()), "", Act::Clip(i)); },
            Pal::Links => { let me = format!("[[{}", d.name.to_lowercase()); for n in &self.notes { if n.title != d.name && std::fs::read_to_string(&n.path).is_ok_and(|t| t.to_lowercase().contains(&me)) { put(&q, path::NOTE, n.title.clone(), n.line.clone(), "", Act::Open(n.path.clone())); } } }
        }
        if !q.trim_matches(['>', '@']).is_empty() && !matches!(kind, Pal::Run | Pal::Regex | Pal::Column | Pal::Day(..) | Pal::When | Pal::Lock(_) | Pal::Unlock) { v.sort_by_key(|r| -r.0); }
        v.truncate(300);
        let now = if q.is_empty() && kind != Pal::Go { v.iter().position(|r| r.1.note == tr("Now||the choice that is in use") || r.1.act == Act::Theme(self.set.theme)).unwrap_or(0) } else { 0 };
        self.over = Over::Pal { kind, rows: v.into_iter().map(|r| r.1).collect(), sel: now };
        self.rolls[3].top = (now as i32 - 3).max(0) * self.cv.px(34.0);
    }
    /// The headings or functions of the text on top.
    pub fn outlined(&mut self) {
        let d = &self.tabs[self.cur].d;
        if self.outline.0 == (d.id, d.rev) { return; }
        let mut v = vec![];
        if !d.huge() && LANGS[d.lang].kind != Kind::Text {
            let mut st = 0;
            for l in 0..d.buf.lines().min(60_000) {
                let a = d.buf.line_start(l);
                if d.buf.line_end(l).saturating_sub(a) > 2000 { continue; }
                let s = d.buf.line(l);
                let inside = st != 0;
                if d.is_note() { st = md::next(&s, st); if inside { continue; } }
                if let Some((deep, n)) = lang::outline(d.lang, &s) { v.push((l, deep, n)); if v.len() > 5000 { break; } }
            }
        }
        self.outline = ((d.id, d.rev), v);
    }
    /// The JSON on top as a tree. A long one is read again when the typing stops.
    pub fn treed(&mut self) {
        let d = &self.tabs[self.cur].d;
        if self.tree.0 == (d.id, d.rev) || self.tree.0 .0 == d.id && d.buf.len() > 512 << 10 && d.touched.elapsed() < Duration::from_millis(300) { return; }
        if self.tree.0 .0 != d.id { self.turned.clear(); }
        self.tree = ((d.id, d.rev), if d.buf.len() > 8 << 20 { Default::default() } else { crate::tree::json(&d.buf.all()).into() });
    }
    /// Whether a part of the tree is open. Small ones are, as far as they can be seen at once.
    pub fn is_open(&self, n: &crate::tree::Node) -> bool { let all = self.tree.1.len(); (all <= 40 || n.deep == 0 && all <= 400) != self.turned.contains(&n.id) }
    /// Shows only the lines that matter, and says how many.
    pub fn sift(&mut self, what: crate::doc::Sift) { let i = self.cur; self.compare_off(); self.d().sift = Some(what); self.sift_again(i); if i == self.cur { self.reveal(false); } }
    pub fn sift_again(&mut self, i: usize) {
        use crate::doc::Sift;
        let d = &mut self.tabs[i].d;
        let (id, end) = (d.id, d.main().h == d.buf.len());
        let all = d.buf.lines() - (d.buf.len() > 0 && d.buf.byte(d.buf.len() - 1) == b'\n') as usize;
        let name = match &d.sift { Some(Sift::Errors) => 0, Some(Sift::Warnings) => 1, _ => 2 };
        let Some(n) = d.sift_now() else { self.hush("sift", id); return self.say(tr("This file is too big for that")) };
        // A log that is followed stays at its end.
        if end && self.follow == Some(id) { let l = d.buf.lines() - 1; let l = d.hidden(l).map_or(l, |f| f.0); d.sels = vec![Sel::at(d.buf.line_end(l))]; }
        self.tell("sift", id, false, match (name, n) { (0, 0) => tr("There are no errors here.").into(), (1, 0) => tr("There are no errors and warnings here.").into(), (_, 0) => tr("There are no lines with a match here.").into(), (0, n) => fill!("Only errors: {n} of {all} lines.", n = n, all = all), (1, n) => fill!("Only errors and warnings: {n} of {all} lines.", n = n, all = all), (_, n) => fill!("Only lines with a match: {n} of {all} lines.", n = n, all = all) }, &[(tr("Errors"), "sift-errors"), (tr("Errors and warnings"), "sift-warn"), (tr("Show every line"), "sift-off")]);
    }
    /// The column of a table file that the caret is in: its number from 0, and its name.
    pub fn column(&self) -> Option<(usize, String)> {
        let d = self.doc();
        if LANGS[d.lang].kind != Kind::Csv || d.hex { return None; }
        let (p, sep) = (d.main().h, lang::sep(d.lang));
        let l = d.buf.line_of(p);
        let a = d.buf.line_start(l);
        if d.buf.line_end(l).saturating_sub(a) > 100_000 || d.buf.line_end(0) > 100_000 { return None; }
        let st = d.known(l);
        let k = crate::code::first(st) + crate::code::cells(&d.buf.line(l), sep, st).0.iter().position(|c| p - a <= c.end)?;
        let s = d.buf.line(0);
        Some((k, crate::code::cells(&s, sep, 0).0.get(k).map_or(String::new(), |c| crate::code::cell(&s[c.clone()]).chars().take(30).collect())))
    }
    fn item(&self, id: &str) -> Item {
        let c = cmds::by(id).unwrap();
        let d = self.doc();
        let on = match id { "middle" => self.set.middle, "bar" => self.set.bar, "styled" => d.styled && d.is_txt(), "as-note" => d.soft, "wrap" => self.set.wrap, "numbers" => self.set.numbers, "map" => self.set.map, "marks" => self.set.marks, "side" => self.set.side, "top" => self.set.top, "focus" => self.calm, "full" => self.full, "record" => self.recording, "follow" => self.follow == Some(d.id), "overtype" => d.over, "pin" => d.pinned, "split-right" => self.split.as_ref().is_some_and(|s| !s.down), "split-down" => self.split.as_ref().is_some_and(|s| s.down), "split-both" => self.split.as_ref().is_some_and(|s| s.both), "hex" => d.hex, "ro" => d.ro, "spell" => self.set.spell, "stick" => d.path.as_deref().and_then(crate::stick::of).is_some(), "tabs-side" => self.set.tabs_side, "sheet" => self.set.sheet, _ => false };
        let dead = match id { "as-note" => !crate::bar::can_soften(d), "wrap" | "numbers" => d.soft || d.is_note(), "undo" => !d.can_undo().0, "redo" => !d.can_undo().1, "reveal" | "copy-path" | "reload" | "delete-file" | "timeline" | "follow" => d.path.is_none(), "reopen" => self.closed.is_empty(), "play" | "play-end" | "macro-save" => self.steps.is_empty() || self.recording, "macros" | "macro-delete" => self.macros.is_empty(), "split-go" | "split-both" => self.split.is_none(), "diff-next" | "diff-prev" | "diff-take" | "diff-spaces" | "compare-off" => self.compare.is_none(), "compare-saved" | "hex" => d.path.is_none(), "run-again" => self.ran.is_none(), "error-next" => self.tabs.iter().all(|t| t.d.base.len() != 1), "sheet-sort" | "sheet-sort-down" => LANGS[d.lang].kind != Kind::Csv, "json-path" => LANGS[d.lang].id != "json", "sift-off" => d.sift.is_none(), "sift-match" => self.query().is_empty(), "compare-git" => d.git.is_none(), "run-stop" => !self.running(), "paste-old" => self.clips.is_empty(), "paint-off" => d.paints.is_empty(), "hex-add" | "hex-cut" => !d.hex || d.part, "lock" => d.key.is_some() || d.shut || !d.is_note(), "unlock" => !d.shut, "lock-off" => d.key.is_none(), "lock-now" => self.tabs.iter().all(|t| t.d.key.is_none()), "stick" | "template-keep" => !d.is_note() || d.shut, _ => false };
        Item { title: tr(c.title).into(), key: self.keys_of(c.id), act: Act::Do(c.id), on, dead, line: false }
    }
    pub fn menu(&mut self, name: &'static str, x: i32, y: i32) {
        let ids: &[&str] = match name {
            "Notes" => &["today", "calendar", "tasks", "clear-finished", "restore-finished", "tags", "inbox", "-", "template", "template-keep", "table", "rename", "links", "-", "stick", "-", "lock", "unlock", "lock-now", "lock-off", "-", "lost", "drafts", "backup", "notes-place"],
            "File" => &["new", "open", "open-folder", "add-folder", "-", "save", "save-as", "save-all", "reload", "rename", "timeline", "-", "print", "reveal", "copy-path", "delete-file", "-", "close", "close-others", "close-saved", "reopen"],
            "Edit" => &["undo", "redo", "-", "cut", "copy", "paste", "paste-exact", "paste-old", "all", "-", "date", "same-next", "same-all", "bracket", "words", "snippet", "snippets", "sum", "hint", "chars"],
            "Lines" => &["duplicate", "join", "split", "line-up", "line-down", "delete-line", "comment", "-", "sort", "sort-down", "sort-number", "reverse", "dedupe", "no-empty", "trim", "number", "column", "hide"],
            "Text tools" => &["format", "upper", "lower", "title", "sentence", "-", "tabs-to-spaces", "spaces-to-tabs", "hidden", "-", "base64", "unbase64", "url", "unurl", "md5", "sha256", "-", "json-path", "sheet", "sheet-sort", "sheet-sort-down"],
            "Find" => &["find", "replace", "everywhere", "line", "symbol", "regex", "-", "sift-errors", "sift-warn", "sift-match", "sift-off", "-", "match-all", "match-mark", "match-copy", "match-cut", "match-keep", "-", "bookmark", "bookmark-next", "bookmark-clear"],
            "View" => &["side", "bar", "as-note", "wrap", "numbers", "map", "marks", "-", "bigger", "smaller", "normal", "-", "fold-all", "unfold-all", "-", "focus", "full", "top", "middle", "follow", "hex", "spell", "theme"],
            "Split and compare" => &["split-right", "split-down", "split-go", "split-move", "split-both", "-", "compare", "compare-saved", "compare-clip", "compare-git", "compare-folders", "-", "diff-next", "diff-prev", "diff-take", "diff-spaces", "compare-off"],
            "Run and macros" => &["run", "run-again", "run-stop", "error-next", "-", "record", "play", "play-end", "macro-save", "macros", "macro-delete"],
            "Tabs" => &["tab-color", "pin", "ro", "-", "tab-list", "tabs-side", "-", "set-keep", "sets", "sets-only", "set-drop"],
            "Colours" => &["paint1", "paint2", "paint3", "paint4", "paint5", "paint-off", "-", "copy-rich", "export"],
            "tab" => &["close", "close-others", "close-right", "close-saved", "-", "pin", "tab-color", "ro", "split-move", "compare", "copy-path", "reveal"],
            "sheet" => &["sheet-sort", "sheet-sort-down", "-", "sheet"],
            "text-more" => if self.doc().is_note() { &["upper", "lower", "title", "sentence", "-", "sort", "dedupe", "no-empty", "trim", "-", "chars", "template", "spell", "bar"] } else { &["as-note", "styled", "wrap", "-", "upper", "lower", "title", "sentence", "-", "sort", "number", "dedupe", "no-empty", "trim", "split", "-", "chars", "find", "bar"] },
            "stick" => &["cut", "copy", "paste", "all", "-", "bold", "italic", "underline", "strike", "highlight", "link-web", "task"],
            "page" if self.doc().is_txt() => &["cut", "copy", "paste", "all", "-", "bold", "italic", "underline", "strike", "highlight", "list", "task", "-", "as-note", "styled", "bookmark", "lang"],
            "page" if crate::bar::can_soften(self.doc()) => &["cut", "copy", "paste", "all", "-", "as-note", "comment", "format", "bookmark", "copy-rich", "lang"],
            "page" => &["cut", "copy", "paste", "all", "-", "comment", "format", "bookmark", "copy-rich", "lang"],
            "note" => &["cut", "copy", "paste", "all", "-", "bold", "italic", "underline", "strike", "highlight", "link-web", "task", "-", "links", "stick", "copy-rich", "print"],
            _ => &[],
        };
        let mut rows = vec![];
        if name == "main" {
            for n in MENUS { rows.push(Item { title: tr(n).into(), key: "›".into(), act: Act::Menu(n), on: false, dead: false, line: false }); }
            for (i, id) in ["go", "commands", "settings"].into_iter().enumerate() { let mut r = self.item(id); r.line = i == 0; rows.push(r); }
        } else {
            let mut line = false;
            for id in ids { if *id == "-" { line = true; } else { let mut r = self.item(id); r.line = std::mem::take(&mut line); rows.push(r); } }
        }
        self.over = Over::Menu { x, y, rows, sel: None, name };
    }
}
pub const MENUS: [&str; 11] = [key("Notes"), key("File"), key("Edit"), key("Find"), key("Lines"), key("Text tools"), key("Colours"), key("View"), key("Tabs"), key("Split and compare"), key("Run and macros")];
pub const RO: &str = key("This tab is read-only. The Tabs menu turns that off.");
pub const INDENTS: [(bool, usize); 7] = [(true, 2), (true, 3), (true, 4), (true, 8), (false, 2), (false, 4), (false, 8)];
pub fn icon(l: usize) -> &'static str { match LANGS[l].kind { Kind::Note => path::NOTE, Kind::Text => path::TEXT, _ => path::CODE } }
pub fn why(e: &std::io::Error) -> &'static str { match e.raw_os_error() { Some(5) | Some(19) => tr("Windows does not allow it here"), Some(32) | Some(33) => tr("another program is using the file"), Some(39) | Some(112) => tr("the disk is full"), Some(2) | Some(3) => tr("the file or its folder is not there"), Some(21) | Some(53) | Some(67) => tr("the drive cannot be reached"), _ if e.kind() == std::io::ErrorKind::PermissionDenied => tr("the file is read-only"), _ if e.kind() == std::io::ErrorKind::UnexpectedEof => tr("this big file was changed by another program, so it has to be loaded again first"), _ if e.kind() == std::io::ErrorKind::InvalidData => tr("the file has another password now, or is damaged"), _ => tr("Windows had a problem with the disk or the file") } }
/// What a file held before, and what it holds now. Undoing only touches it while that is still so.
pub type Undone = (PathBuf, Vec<u8>, Option<[u8; 32]>);
pub fn undoable(p: PathBuf, old: Vec<u8>) -> Undone { let now = std::fs::read(&p).ok().map(|b| os::sha256(&b)); (p, old, now) }
/// The time now, as Windows writes it. An empty pattern gives the person's own short date.
pub fn date(p: &str) -> String {
    use windows_sys::Win32::Globalization::*;
    let (mut b, f, no) = ([0u16; 80], os::wide(p), std::ptr::null());
    unsafe { if p.contains('H') { GetTimeFormatEx(no, 0, std::ptr::null(), f.as_ptr(), b.as_mut_ptr(), 80); } else { GetDateFormatEx(no, if p.is_empty() { DATE_SHORTDATE } else { 0 }, std::ptr::null(), if p.is_empty() { no } else { f.as_ptr() }, b.as_mut_ptr(), 80, no); } }
    os::text(&b)
}
pub fn ago(t: SystemTime) -> String { let s = t.elapsed().unwrap_or(Duration::ZERO).as_secs(); match s { 0..60 => tr("Now||a moment ago").into(), 60..3600 => fill!("{n} min||how long ago, very short", n = s / 60), 3600..86_400 => fill!("{n} h||how long ago, very short", n = s / 3600), 86_400..172_800 => tr("Yesterday").into(), 172_800..2_592_000 => count!("{n} days||how long ago, very short", (s / 86_400) as usize), 2_592_000..31_536_000 => fill!("{n} mo||how many months ago, very short", n = s / 2_592_000), _ => count!("{n} y||how many years ago, very short", (s / 31_536_000) as usize) } }
