//! Running programs on a file, with what they say in the lower half. Also macros that are kept, languages people made, and the tabs of Notepad++.
//! Nothing here starts by itself: a program only runs when the person presses the keys or picks the command.
use crate::words::{key, tr};
use crate::{app::*, doc::{Doc, Sel}, enc, lang::{self, LANGS}, npp, os, problem_list::Problem, store, trouble};
use std::{ffi::OsStr, fs, io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, mpsc::Sender, Arc}, thread, time::{Duration, Instant}};

const NO_WINDOW: u32 = 0x0800_0000;
const NEW_WINDOW: u32 = 0x10;
/// What is kept of a program's words that the window has not shown yet.
const AHEAD: usize = 1 << 20;

pub struct Run { n: u64, pid: u32, pub doc: u64, /** Bytes of a line that is not finished. */ rest: Vec<u8>, waiting: Arc<AtomicUsize>, when: Instant }

/// What runs a file of this language, until the person says otherwise.
fn usual(lang: &str) -> String {
    let w = match lang { "python" => "python -u", "js" => "node", "ts" => "npx tsx", "powershell" => "powershell -File", "ruby" => "ruby", "perl" => "perl", "phtml" => "php", "lua" => "lua", "r" => "Rscript", "go" => "go run", "java" => "java", "rust" => return "cargo run".into(), "batch" => return "\"$(FULL_CURRENT_PATH)\"".into(), "html" => "start \"\"", _ => return String::new() };
    format!("{w} \"$(FULL_CURRENT_PATH)\"")
}
/// A file in this folder that has the name of the program which the line starts.
fn imposter(line: &str, dir: Option<&Path>) -> Option<String> {
    let w = line.split(' ').next().filter(|w| !w.is_empty() && !w.contains('"') && *w != "start")?;
    let ends = std::env::var("PATHEXT").unwrap_or_default().to_lowercase();
    let found = ends.split(';').chain([".com", ".exe", ".bat", ".cmd"]).filter(|e| e.starts_with('.')).map(|e| format!("{w}{e}")).find(|f| dir.is_some_and(|d| d.join(f).exists()));
    found
}
/// The names are those of Notepad++.
fn fill_in(s: &str, p: &Path, line: usize) -> String {
    let t = |o: Option<&OsStr>| o.unwrap_or_default().to_string_lossy().into_owned();
    let ext = p.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
    let dir = p.parent().map_or(String::new(), |d| d.display().to_string());
    s.replace("$(FULL_CURRENT_PATH)", &p.display().to_string()).replace("$(CURRENT_DIRECTORY)", &dir).replace("$(FILE_NAME)", &t(p.file_name())).replace("$(NAME_PART)", &t(p.file_stem())).replace("$(EXT_PART)", &ext).replace("$(CURRENT_LINE)", &line.to_string())
}
/// What a console program wrote: UTF-8, or the old encoding of this PC's consoles. Colours and the like are left out.
fn plain(b: &[u8]) -> String {
    let s = match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => unsafe {
            use windows_sys::Win32::Globalization::*;
            let n = MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0).max(0);
            let mut u = vec![0u16; n as usize];
            MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, u.as_mut_ptr(), n);
            String::from_utf16_lossy(&u)
        },
    };
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => { for c in it.by_ref() { if ('@'..='~').contains(&c) { break; } } }
                Some(']') => while let Some(c) = it.next() { if c == '\x07' { break; } if c == '\x1b' { it.next(); break; } },
                _ => {}
            },
            // Alone, it starts a line over. Here that is a new line.
            '\r' => if it.peek().is_some_and(|c| !matches!(c, '\n' | '\r')) { o.push('\n'); },
            c if c.is_control() && !matches!(c, '\n' | '\t') => {}
            c => o.push(c),
        }
    }
    o
}
/// Passes on what a program says. It waits when the window cannot keep up.
fn hear(mut r: impl Read + Send + 'static, n: u64, s: Sender<Msg>, w: impl Fn() + Send + 'static, waiting: Arc<AtomicUsize>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut b = vec![0; 32 << 10];
        while let Ok(k) = r.read(&mut b) {
            if k == 0 { break; }
            waiting.fetch_add(k, Relaxed);
            if s.send(Msg::Out(n, b[..k].to_vec())).is_err() { break; }
            w();
            while waiting.load(Relaxed) > AHEAD { thread::sleep(Duration::from_millis(5)); }
        }
    })
}

/// The tab with what a program says.
pub const OUTPUT: &str = key("Output");
impl App {
    // ---- running ----

    /// The line for this kind of file: the person's own, or the usual one.
    pub fn run_line(&self) -> String { let id = LANGS[self.doc().lang].id; self.set.runs.iter().find(|r| r.0 == id).map_or_else(|| usual(id), |r| r.1.clone()) }
    /// Runs a line of the command prompt on this file, which is saved first. `own`: in a window of its own.
    pub fn start(&mut self, line: &str, own: bool) {
        // Asked from the output itself, it means the file that was run.
        if self.doc().brief { if let Some(i) = self.ran.as_ref().and_then(|r| self.find(r.2)) { self.show(i); } }
        let i = self.cur;
        let d = self.doc();
        let (id, l) = (d.id, d.buf.line_of(d.main().h) + 1);
        if d.brief || line.trim().is_empty() { return; }
        if d.is_note() && d.path.is_none() { self.keep_tab(i, true); }
        if self.doc().path.is_none() { self.say(tr("Save the file first, then run it")); return self.run("save-as"); }
        if (self.doc().dirty() || self.doc().gone) && !self.save(i) { return; }
        let d = self.doc();
        let (Some(p), key) = (d.path.clone(), LANGS[d.lang].id.to_string()) else { return };
        // The command prompt looks in the file's own folder first, so a python.bat beside a script would run in Python's place.
        if line == usual(&key) { if let Some(f) = imposter(line, p.parent()) { return self.say(fill!("This folder has its own “{f}”, which would run instead. Nothing was started.", f = f)); } }
        self.set.runs.retain(|r| r.0 != key);
        if line != usual(&key) { self.set.runs.push((key, line.into())); }
        self.set.save();
        self.ran = Some((line.into(), own, id));
        let text = fill_in(line, &p, l);
        let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
        let shell = |k: &str| { let mut c = Command::new(os::windows("System32\\cmd.exe")); c.raw_arg(format!("/S {k} \"{text}\"")).current_dir(&dir); c };
        if own { if let Err(e) = shell("/K").creation_flags(NEW_WINDOW).spawn() { os::unopened(&e); self.say(tr("It could not be started")); } return; }
        self.stop_run();
        let mut c = match shell("/C").creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() { Ok(c) => c, Err(e) => { os::unopened(&e); return self.say(tr("It could not be started")); } };
        let (doc, n, waiting) = (self.output(&dir), crate::doc::fresh_id(), Arc::new(AtomicUsize::new(0)));
        self.ran = Some((line.into(), own, id));
        self.run = Some(Run { n, pid: c.id(), doc, rest: vec![], waiting: waiting.clone(), when: Instant::now() });
        self.tell_out(&format!("> {text}\n"));
        let (s, w) = (self.send.clone(), wake(self.window));
        let v = [c.stdout.take().map(|r| hear(r, n, s.clone(), w.clone(), waiting.clone())), c.stderr.take().map(|r| hear(r, n, s.clone(), w.clone(), waiting))];
        thread::spawn(move || { for t in v.into_iter().flatten() { let _ = t.join(); } let code = c.wait().ok().and_then(|c| c.code()); let _ = s.send(Msg::Ended(n, code)); w(); });
    }
    /// The tab for what programs say, in the lower half. It is emptied each time.
    fn output(&mut self, dir: &Path) -> u64 {
        self.compare_off();
        let i = match self.tabs.iter().position(|t| t.d.brief && crate::words::is(&t.d.name, OUTPUT)) { Some(i) => i, None => { self.tabs.push(Tab { d: Doc::new(""), asleep: None }); self.tabs.len() - 1 } };
        let d = &mut self.tabs[i].d;
        let id = d.id;
        *d = Doc::new("");
        d.base = vec![dir.into()];
        (d.id, d.name, d.lang, d.auto, d.locked, d.brief, d.eol) = (id, tr(OUTPUT).into(), lang::by_id("log"), false, true, true, enc::Eol::Lf);
        if self.doc().id != id { let new = self.split.is_none(); self.beside(i, true); if let (Some(s), true) = (&mut self.split, new) { (s.first, s.share) = (false, 0.68); } }
        id
    }
    fn tell_out(&mut self, s: &str) {
        let Some(i) = self.run.as_ref().and_then(|r| self.find(r.doc)) else { return };
        let d = &mut self.tabs[i].d;
        // It stays at the end, unless somebody is reading further up.
        let end = d.main().h == d.buf.len();
        d.feed(s);
        if !end { return; }
        d.sels = vec![Sel::at(d.buf.len())];
        let id = d.id;
        if i == self.cur { return self.reveal(false); }
        let o = self.other_opts();
        if self.split.as_ref().is_some_and(|s| s.id == id && s.view.area.h > 0) { self.with_other(|a, s, i| s.view.show(&mut a.cv, &mut a.tabs[i].d, &o, false)); }
    }
    pub fn heard(&mut self, n: u64, b: &[u8]) {
        let Some(r) = self.run.as_mut().filter(|r| r.n == n) else { return };
        r.waiting.fetch_sub(b.len(), Relaxed);
        r.rest.extend_from_slice(b);
        // Up to the end of a line, so that no letter is cut in two.
        let k = r.rest.iter().rposition(|c| *c == b'\n').map_or(if r.rest.len() > 4096 || std::str::from_utf8(&r.rest).is_ok() { r.rest.len() } else { 0 }, |k| k + 1);
        let t: Vec<u8> = r.rest.drain(..k).collect();
        if !t.is_empty() { let s = plain(&t); self.tell_out(&s); }
    }
    pub fn ended(&mut self, n: u64, code: Option<i32>) {
        let Some(r) = self.run.as_mut().filter(|r| r.n == n) else { return };
        let (rest, t) = (std::mem::take(&mut r.rest), r.when.elapsed().as_secs_f32());
        r.pid = 0;
        let mut s = plain(&rest);
        let open = self.find(self.run.as_ref().map_or(0, |r| r.doc)).is_some_and(|i| { let b = &self.tabs[i].d.buf; b.len() > 0 && b.byte(b.len() - 1) != b'\n' });
        if if s.is_empty() { open } else { !s.ends_with('\n') } { s.push('\n'); }
        self.tell_out(&format!("{s}> {}\n", match code { Some(0) => fill!("Finished in {t} s", t = crate::words::tenth(t as f64)), Some(c) => fill!("Ended with code {c} after {t} s", c = c, t = crate::words::tenth(t as f64)), None => tr("Stopped").into() }));
    }
    pub fn running(&self) -> bool { self.run.as_ref().is_some_and(|r| r.pid != 0) }
    /// Stops the program that was started here, and everything it started.
    pub fn stop_run(&mut self) { if let Some(r) = self.run.as_ref().filter(|r| r.pid != 0) { let _ = Command::new(os::windows("System32\\taskkill.exe")).args(["/T", "/F", "/PID", &r.pid.to_string()]).creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status(); } }

    // ---- macros ----

    pub fn keep_macros(&self) { let t = pack(&self.macros); if let Err(e) = os::write(&macro_file(), false, |w| w.write_all(t.as_bytes())) { trouble::note(Problem::SettingsSave, &e); } }
    pub fn read_macros(&mut self) { if let Ok(t) = fs::read_to_string(macro_file()) { self.macros = unpack(&t); } }
    pub fn name_macro(&mut self, n: &str) {
        let n = n.trim().replace('=', "-");
        if n.is_empty() || self.steps.is_empty() { return; }
        self.macros.retain(|m| m.0 != n);
        self.macros.push((n.clone(), self.steps.clone()));
        self.macros.sort_by_key(|m| m.0.to_lowercase());
        self.keep_macros();
        self.say(fill!("Macro “{n}” is kept", n = n));
    }
    /// Plays a kept macro, or lets go of it.
    pub fn use_macro(&mut self, n: &str, drop: bool) {
        let Some(i) = self.macros.iter().position(|m| m.0 == n) else { return };
        if drop { self.macros.remove(i); self.keep_macros(); let id = format!("macro:{n}"); if self.set.keys.iter().any(|k| k.0 == id) { self.set.keys.retain(|k| k.0 != id); self.save_set(); } return self.say(fill!("Macro “{n}” is gone", n = n)); }
        if self.recording || self.playing { return; }
        self.steps = self.macros[i].1.clone();
        self.run("play");
    }

    // ---- languages that people made ----

    pub fn langs_dir() -> PathBuf { os::home().join("languages") }
    pub fn read_langs(&mut self) -> usize { let n = lang::load_own(&App::langs_dir()); for t in &mut self.tabs { let l = t.d.lang; if LANGS[l].id.starts_with("own:") { t.d.set_lang(l); } } self.forget(); n }
    /// Makes a file that describes a language, and opens it.
    pub fn make_lang(&mut self, n: &str) {
        let n: String = n.chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"')).collect::<String>().trim().into();
        if n.is_empty() { return; }
        let p = App::langs_dir().join(format!("{}.xml", store::file_name(&n)));
        let _ = fs::create_dir_all(App::langs_dir());
        if !p.exists() { let ext: String = n.to_lowercase().chars().filter(|c| c.is_alphanumeric()).take(8).collect(); let _ = fs::write(&p, npp::TEMPLATE.replace("NAME2", &ext).replace("NAME", &n).replace('\n', "\r\n")).map_err(|e| trouble::note(Problem::Save, &e)); }
        self.read_langs();
        if self.open(&p) { let id = self.doc().id; self.tell("own-lang", id, false, fill!("{n} is ready to use. Change its words and marks here, and save.", n = n), &[]); }
    }
    /// Copies in language files made for Notepad++. Says how many could be used.
    pub fn take_langs(&mut self, v: &[PathBuf]) -> usize {
        let dir = App::langs_dir();
        let _ = fs::create_dir_all(&dir);
        let fine = |p: &&PathBuf| fs::read(p).is_ok_and(|b| !npp::languages(&enc::read(&b, None).buf.all()).is_empty());
        let k = v.iter().filter(fine).filter(|p| p.parent() == Some(&dir) || fs::copy(p, dir.join(p.file_name().unwrap_or_default())).is_ok()).count();
        if k > 0 { self.read_langs(); }
        k
    }

    // ---- from Notepad++ ----

    /// Opens what Notepad++ has open, with the text that was never saved there. Nothing of Notepad++ is changed.
    pub fn from_npp(&mut self) {
        self.hush("npp", 0);
        let Some(dir) = npp::place() else { return self.say(tr("There are no Notepad++ tabs on this PC")) };
        let f = npp::look(&dir);
        let langs = self.take_langs(&f.langs);
        let (mut n, mut own) = (0, 0);
        for t in f.tabs.into_iter().take(500) {
            if t.path.as_ref().is_some_and(|p| self.has(p).is_some()) { continue; }
            let (mut d, mut asleep) = (Doc::new(""), Some(false));
            let there = t.path.as_ref().is_some_and(|p| !p.to_string_lossy().starts_with("\\\\") && p.is_file());
            match (t.text, &t.path) {
                (None, _) => {}
                // The file as it is, then the unsaved text as a change to it. Undo goes back to the file.
                (Some(x), Some(p)) if there => if let Ok(o) = store::open(p, None) { if !o.locked && !o.buf.is_paged() { (d, asleep) = (o, None); if d.buf.all() != x { d.rewrite(&x); } } },
                (Some(x), p) => { d = Doc::new(&x); asleep = None; (d.eol, d.gone) = (enc::eol_of(&x), p.is_some()); d.rev += 1; d.set_dirty(); d.guess_indent(); d.lang = lang::detect(&x).unwrap_or(lang::TEXT); }
            }
            if let Some(p) = t.path.as_ref().filter(|_| asleep.is_some() || d.gone) { d.lang = lang::by_file(&p.file_name().unwrap_or_default().to_string_lossy(), "").unwrap_or(lang::TEXT); }
            own += (asleep.is_none() && d.dirty()) as usize;
            (d.path, d.name, d.auto, d.top) = (t.path, t.name, false, if asleep.is_some() { t.top } else { t.top.min(d.buf.lines() - 1) });
            self.used.insert(0, d.id);
            self.tabs.push(Tab { d, asleep });
            n += 1;
        }
        for p in f.recent { if !self.set.recent.contains(&p) { self.set.recent.push(p); } }
        self.set.recent.truncate(40);
        self.set.offered = true;
        self.set.save();
        self.after.push(After::Keep);
        let macros = self.npp_macros().0;
        let some = |n: usize, s: String| if n > 0 { s } else { String::new() };
        let text = crate::words::sentences(&[&count!("{n} tabs came over from Notepad++.", n), &some(own, count!("{n} of them have unsaved text.", own)), &some(langs, count!("{n} language files came over too.", langs)), &some(macros, count!("{n} macros came over too.", macros)), tr("Nothing was changed there.||in Notepad++")]);
        self.tell("npp", 0, false, text, &[]);
    }
}
fn macro_file() -> PathBuf { os::home().join("macros.txt") }
/// One line for each step, under the name in brackets.
fn pack(v: &[(String, Vec<Rec>)]) -> String {
    let mut o = String::new();
    for (n, steps) in v {
        o += &format!("[{n}]\n");
        for s in steps { o += &match s { Rec::Key(k, c, s, a) => format!("key {k} {} {} {}\n", *c as u8, *s as u8, *a as u8), Rec::Type(t) => format!("type {}\n", t.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")), Rec::Do(c) => format!("do {c}\n") }; }
    }
    o
}
fn unpack(t: &str) -> Vec<(String, Vec<Rec>)> {
    let mut v: Vec<(String, Vec<Rec>)> = vec![];
    for l in t.split('\n') {
        if let Some(n) = l.strip_prefix('[').and_then(|l| l.trim_end_matches('\r').strip_suffix(']')) { v.push((n.into(), vec![])); continue; }
        let Some(m) = v.last_mut() else { continue };
        if let Some(k) = l.strip_prefix("key ") { let n: Vec<u32> = k.split_whitespace().filter_map(|n| n.parse().ok()).collect(); if let [k, c, s, a] = n[..] { m.1.push(Rec::Key(k, c == 1, s == 1, a == 1)); } }
        if let Some(c) = l.strip_prefix("do ") { m.1.push(Rec::Do(c.trim().into())); }
        if let Some(s) = l.strip_prefix("type ") {
            let (mut o, mut it) = (String::new(), s.chars());
            while let Some(c) = it.next() { o.push(if c == '\\' { match it.next() { Some('n') => '\n', Some('r') => '\r', Some(c) => c, None => '\\' } } else { c }); }
            m.1.push(Rec::Type(o));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn macros_come_back() {
        let v = vec![("To a list".to_string(), vec![Rec::Type("- a\\b ".into()), Rec::Key(40, false, true, false), Rec::Do("trim".into())]), ("日本".into(), vec![Rec::Type("[x]".into())])];
        assert_eq!(format!("{:?}", unpack(&pack(&v))), format!("{v:?}"));
    }
    #[test]
    fn reads_consoles() {
        assert_eq!(plain("\x1b[31mred\x1b[0m ok\r\n50%\r100%\r\n日本\x07".as_bytes()), "red ok\n50%\n100%\n日本");
        assert_eq!(fill_in("a \"$(FULL_CURRENT_PATH)\" $(NAME_PART)$(EXT_PART):$(CURRENT_LINE)", Path::new("C:\\x y\\b.py"), 7), "a \"C:\\x y\\b.py\" b.py:7");
    }
}

#[cfg(test)]
mod strangers {
    use super::*;
    /// A folder that came with its own "python" does not get to run it.
    #[test]
    fn a_program_beside_the_script() {
        let d = std::env::temp_dir().join(format!("zakki beside {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let line = "python \"$(FULL_CURRENT_PATH)\"";
        assert_eq!(imposter(line, Some(&d)), None);
        std::fs::write(d.join("python.py"), "").unwrap();
        std::fs::write(d.join("node.exe"), "").unwrap();
        assert_eq!(imposter("ruby x", Some(&d)), None);
        std::fs::write(d.join("Python.BAT"), "").unwrap();
        assert!(imposter(line, Some(&d)).is_some() && imposter("node x", Some(&d)).is_some());
        assert_eq!(imposter(line, None), None);
        assert_eq!(imposter("\"C:\\a b\\x.exe\" y", Some(&d)), None);
    }
}
