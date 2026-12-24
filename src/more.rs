//! Smaller tools: what a function expects, filling columns, special characters, words that keep a colour, and sets of tabs.
use crate::words::{key, tr};
use crate::{app::*, doc::{Doc, Why}, enc, lang::{self, Kind, LANGS}, npp, os, rich, store};
use std::{fs, ops::Range, path::PathBuf};
use windows_sys::Win32::Foundation::HWND;

/// Colours for tabs and for words. They can be seen on every theme, and each also has a name and a line of its own.
pub const HUES: [(&str, u32); 5] = [(key("Red"), 0xd9534f), (key("Orange"), 0xc9711a), (key("Green"), 0x3c9a45), (key("Blue"), 0x4a90d9), (key("Purple"), 0x9b6dd6)];

fn whole(w: &str) -> bool { w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') }
/// Where a line has a word that keeps its colour. "id" is not in "width".
pub fn painted<'a>(line: &'a str, w: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let (b, one) = (line.as_bytes(), whole(w));
    let in_word = move |c: Option<&u8>| one && c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    line.match_indices(w).map(move |(i, _)| i..i + w.len()).filter(move |r| !in_word(r.start.checked_sub(1).and_then(|k| b.get(k))) && !in_word(b.get(r.end)))
}

// ---- columns ----

/// Numbers for a column, written like "001 +5 x2": the first one, the step, and how often each comes.
#[derive(Debug, PartialEq)]
pub struct Series { from: i64, step: i64, each: usize, base: u32, pad: usize, upper: bool }
impl Series {
    pub fn read(q: &str) -> Option<Series> {
        let mut it = q.split_whitespace();
        let first = it.next()?;
        let (neg, t) = first.strip_prefix('-').map_or((false, first), |t| (true, t));
        let (base, t) = match t.get(..2).map(|p| p.to_lowercase()).as_deref() { Some("0x") => (16, &t[2..]), Some("0b") => (2, &t[2..]), Some("0o") => (8, &t[2..]), _ => (10, t) };
        if t.is_empty() || !t.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
        let n = i64::from_str_radix(t, base).ok()?;
        let mut s = Series { from: if neg { -n } else { n }, step: 1, each: 1, base, pad: if t.len() > 1 && t.starts_with('0') || base != 10 { t.len() } else { 0 }, upper: t.chars().any(|c| c.is_ascii_uppercase()) };
        for w in it { if let Some(k) = w.strip_prefix(['x', 'X', '×']) { s.each = k.parse().ok().filter(|k| *k > 0)?; } else if w.starts_with(['+', '-']) { s.step = w.parse().ok()?; } else { return None; } }
        Some(s)
    }
    pub fn at(&self, i: usize) -> String {
        let n = self.from.saturating_add(self.step.saturating_mul((i / self.each) as i64));
        let (m, w) = (n.unsigned_abs(), self.pad);
        let t = match (self.base, self.upper) { (16, true) => format!("{m:0w$X}"), (16, _) => format!("{m:0w$x}"), (8, _) => format!("{m:0w$o}"), (2, _) => format!("{m:0w$b}"), _ => format!("{m:0w$}") };
        if n < 0 { format!("-{t}") } else { t }
    }
}

// ---- what a function expects ----

pub struct Hint { id: u64, rev: u64, caret: usize, name: String, pub text: String, /** The part that is being written now. */ pub now: Range<usize> }
/// The call that the end of these lines is inside of: the function, and how many commas came before.
fn call(lines: &[(String, Vec<(u32, u8)>)]) -> Option<(String, usize, bool)> {
    let mut v: Vec<(char, String, usize, bool)> = vec![];
    for (s, runs) in lines {
        let mut i = 0;
        for (e, c) in runs {
            let e = (*e as usize).min(s.len());
            if !matches!(*c, lang::STR | lang::COM) {
                for (j, c) in s[i..e].char_indices() {
                    match c {
                        '(' | '[' | '{' => { let h = &s[..i + j]; let a = h.char_indices().rev().take_while(|c| c.1.is_alphanumeric() || c.1 == '_').last().map_or(h.len(), |c| c.0); v.push((c, if c == '(' { h[a..].into() } else { String::new() }, 0, h[..a].ends_with(['.', ':', '>']))); }
                        ')' | ']' | '}' => { v.pop(); }
                        ',' => if let Some(l) = v.last_mut() { l.2 += 1; },
                        _ => {}
                    }
                }
            }
            i = e.max(i);
        }
    }
    v.into_iter().rev().take_while(|x| x.0 != '{').find(|x| !x.1.is_empty()).map(|x| (x.1, x.2, x.3))
}
/// Whether the words before a name make it, rather than call it.
fn makes(before: &str) -> bool {
    let b = before.trim_end();
    let w = b.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
    if w.is_empty() { return b.ends_with(['*', '&', '>', ']']) && !b.ends_with("->") && !b.ends_with("=>") && b.starts_with(char::is_alphabetic) && !b.contains(['=', '(', '.', ';']); }
    !matches!(w, "return" | "else" | "await" | "new" | "in" | "and" | "or" | "not" | "is" | "yield" | "case" | "throw" | "raise" | "if" | "elif" | "while" | "until" | "unless" | "do" | "echo" | "go" | "defer" | "delete" | "typeof" | "then" | "match" | "print" | "with" | "from" | "assert" | "lambda")
}
/// How a function is written where it is made, on one line.
fn made(text: &str, name: &str, l: usize) -> Option<String> {
    text.match_indices(name).take(5000).find_map(|(i, _)| {
        let rest = &text[i + name.len()..];
        if text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') || !rest.trim_start_matches(' ').starts_with(['(', '<']) { return None; }
        let a = text[..i].rfind('\n').map_or(0, |k| k + 1);
        let line = text[a..].lines().next()?;
        // A method of a class can be just its name, with its body after it.
        if !makes(&text[a..i]) && !(text[a..i].trim().is_empty() && line.trim_end().ends_with('{')) { return None; }
        // Over several lines, the first one is made whole so that it can be read as a function.
        lang::outline(l, line).or_else(|| lang::outline(l, &format!("{} {{", line.trim_end()))).filter(|o| o.1 == name || o.1.ends_with(name))?;
        let p = rest.find('(')?;
        let mut deep = 0;
        let e = rest[p..].char_indices().take(1500).find(|(_, c)| { match c { '(' => deep += 1, ')' => deep -= 1, _ => {} } deep == 0 })?.0;
        Some(format!("{name}{}", rest[p..p + e + 1].split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(", )", ")").replace(" )", ")")))
    })
}
/// The most used ones that are in no file.
const PYTHON: &str = "print(*values, sep=' ', end='\\n', file=None, flush=False)|open(file, mode='r', encoding=None)|range(start, stop, step=1)|len(obj)|input(prompt='')|int(x, base=10)|str(object='')|float(x)|sorted(iterable, key=None, reverse=False)|enumerate(iterable, start=0)|zip(*iterables, strict=False)|map(function, *iterables)|filter(function, iterable)|sum(iterable, start=0)|min(*values, key=None)|max(*values, key=None)|round(number, ndigits=None)|isinstance(obj, class_or_tuple)|getattr(obj, name, default)|setattr(obj, name, value)|hasattr(obj, name)|abs(x)|any(iterable)|all(iterable)|format(value, format_spec='')|pow(base, exp, mod=None)|split(sep=None, maxsplit=-1)|replace(old, new, count=-1)|join(iterable)|strip(chars=None)|startswith(prefix, start, end)|endswith(suffix, start, end)|append(object)|extend(iterable)|insert(index, object)|pop(index=-1)|get(key, default=None)|sleep(seconds)";
const JS: &str = "setTimeout(callback, delay, ...args)|setInterval(callback, delay, ...args)|fetch(resource, options)|parseInt(string, radix)|parseFloat(string)|addEventListener(type, listener, options)|querySelector(selectors)|querySelectorAll(selectors)|getElementById(id)|createElement(tagName, options)|log(...data)|error(...data)|stringify(value, replacer, space)|parse(text, reviver)|map(callback(element, index, array), thisArg)|filter(callback(element, index, array), thisArg)|forEach(callback(element, index, array), thisArg)|reduce(callback(total, element, index, array), initialValue)|find(callback(element, index, array), thisArg)|some(callback(element, index, array), thisArg)|every(callback(element, index, array), thisArg)|slice(start, end)|splice(start, deleteCount, ...items)|replace(pattern, replacement)|replaceAll(pattern, replacement)|split(separator, limit)|join(separator)|includes(searchElement, fromIndex)|indexOf(searchElement, fromIndex)|substring(start, end)|padStart(targetLength, padString)|padEnd(targetLength, padString)|push(...items)|sort(compare(a, b))|then(onFulfilled, onRejected)";
const C: &str = "printf(const char *format, ...)|fprintf(FILE *stream, const char *format, ...)|snprintf(char *buffer, size_t size, const char *format, ...)|scanf(const char *format, ...)|sscanf(const char *text, const char *format, ...)|malloc(size_t size)|calloc(size_t count, size_t size)|realloc(void *pointer, size_t size)|free(void *pointer)|memcpy(void *to, const void *from, size_t count)|memmove(void *to, const void *from, size_t count)|memset(void *to, int value, size_t count)|memcmp(const void *a, const void *b, size_t count)|strlen(const char *text)|strcpy(char *to, const char *from)|strncpy(char *to, const char *from, size_t count)|strcmp(const char *a, const char *b)|strncmp(const char *a, const char *b, size_t count)|strchr(const char *text, int letter)|strstr(const char *text, const char *part)|strtol(const char *text, char **end, int base)|fopen(const char *path, const char *mode)|fclose(FILE *stream)|fread(void *to, size_t size, size_t count, FILE *stream)|fwrite(const void *from, size_t size, size_t count, FILE *stream)|fgets(char *to, int size, FILE *stream)|fseek(FILE *stream, long offset, int from)|qsort(void *first, size_t count, size_t size, int (*compare)(const void *, const void *))|exit(int code)";
const PHP: &str = "str_replace($search, $replace, $subject, &$count)|substr($string, $offset, $length)|strpos($haystack, $needle, $offset)|explode($separator, $string, $limit)|implode($separator, $array)|count($value, $mode)|in_array($needle, $haystack, $strict)|array_map($callback, $array, ...$arrays)|array_filter($array, $callback, $mode)|array_merge(...$arrays)|array_push(&$array, ...$values)|array_slice($array, $offset, $length, $preserve_keys)|json_encode($value, $flags, $depth)|json_decode($json, $associative, $depth, $flags)|preg_match($pattern, $subject, &$matches, $flags, $offset)|preg_replace($pattern, $replacement, $subject, $limit, &$count)|file_get_contents($filename)|file_put_contents($filename, $data, $flags)|sprintf($format, ...$values)|htmlspecialchars($string, $flags, $encoding)|date($format, $timestamp)|trim($string, $characters)|round($num, $precision)";
fn usual(l: usize, name: &str) -> Option<String> { let t = match LANGS[l].id { "python" => PYTHON, "js" | "ts" => JS, "c" | "cpp" => C, "phtml" | "php" => PHP, _ => return None }; t.split('|').find(|s| s.split('(').next() == Some(name)).map(|s| s.into()) }
/// The parts between the commas, not counting those inside brackets.
fn parts(s: &str) -> Vec<Range<usize>> {
    let (mut v, mut deep, mut a) = (vec![], 0, s.find('(').map_or(0, |p| p + 1));
    let from = a;
    for (i, c) in s.char_indices().skip_while(move |c| c.0 < from) { match c { '(' | '[' | '{' | '<' => deep += 1, ')' if deep == 0 => { if i > a { v.push(a..i); } break; } ')' | ']' | '}' => deep -= 1, '>' if !s[..i].ends_with(['-', '=']) => deep -= 1, ',' if deep <= 0 => { v.push(a..i); a = i + 1; } _ => {} } }
    v.into_iter().map(|r| r.start + (s[r.clone()].len() - s[r.clone()].trim_start().len())..r.end).collect()
}

// ---- characters ----

pub const CHARS: &str = "→ Right arrow|← Left arrow|↑ Up arrow|↓ Down arrow|↔ Arrow both ways|⇒ Double arrow, follows|⇔ Double arrow both ways|↵ Enter|✓ Check mark|✗ Cross mark|★ Star|☆ White star|♥ Heart|● Black circle|○ White circle|■ Black square|□ White square|▲ Triangle up|▼ Triangle down|◆ Diamond|• Bullet|… Ellipsis, three dots|– En dash|— Em dash|‑ Dash that does not break|“ Opening quote|” Closing quote|„ Low quote|‘ Opening single quote|’ Apostrophe, closing single quote|« Opening French quote|» Closing French quote|\u{a0} Space that does not break|\u{2009} Thin space|\u{200b} Space without width|€ Euro|£ Pound|¥ Yen, yuan|¢ Cent|₩ Won|₹ Rupee|₽ Ruble|₿ Bitcoin|© Copyright|® Registered|™ Trademark|§ Section|¶ Paragraph|† Dagger|‡ Double dagger|° Degree|′ Prime, feet, minutes|″ Double prime, inches, seconds|± Plus or minus|× Times|÷ Divided by|− Minus|≠ Not equal|≈ About the same|≤ Less or equal|≥ Greater or equal|∞ Infinity|√ Square root|∑ Sum|∏ Product|∫ Integral|∂ Partial|∆ Delta, difference|π Pi|µ Micro|Ω Ohm, omega|∈ Is in|∉ Is not in|⊂ Subset|∪ Union|∩ Intersection|∅ Empty set|∀ For all|∃ There is|¬ Not|∧ And|∨ Or|∴ Therefore|½ One half|⅓ One third|¼ One quarter|¾ Three quarters|‰ Per thousand|¹ Superscript one|² Squared|³ Cubed|ⁿ Superscript n|₁ Subscript one|₂ Subscript two|α Alpha|β Beta|γ Gamma|δ Delta, small|ε Epsilon|θ Theta|λ Lambda|σ Sigma|τ Tau|φ Phi|ω Omega, small|ä a umlaut|ö o umlaut|ü u umlaut|ß Sharp s|é e acute|è e grave|ê e circumflex|à a grave|ç c cedilla|ñ n tilde|å a ring|ø o slash|æ ae|œ oe|¿ Question mark upside down|¡ Exclamation mark upside down|─ Box line across|│ Box line down|┌ Box corner top left|┐ Box corner top right|└ Box corner bottom left|┘ Box corner bottom right|├ Box branch right|┤ Box branch left|┬ Box branch down|┴ Box branch up|┼ Box cross|█ Full block|░ Light shade|▒ Shade|⌘ Command key|⌥ Option key|⇧ Shift key|⌫ Backspace key|☀ Sun|☁ Cloud|☂ Umbrella|☎ Telephone|✉ Envelope|✂ Scissors|⚠ Warning|〒 Japanese post|「 Opening Japanese quote|」 Closing Japanese quote|・ Japanese dot|〜 Wave dash";
/// Letters and signs with their names. A code such as U+2192, 0x41 or 65 finds its letter too.
pub fn chars(q: &str) -> Vec<(char, String)> {
    let q = q.trim();
    let mut v: Vec<(char, String)> = vec![];
    let code = q.strip_prefix("U+").or(q.strip_prefix("u+")).or(q.strip_prefix("0x")).map(|h| u32::from_str_radix(h, 16)).unwrap_or_else(|| q.parse());
    if let Some(c) = code.ok().and_then(char::from_u32).filter(|c| *c != '\0') { v.push((c, fill!("Code {n}||the number of a character", n = c as u32))); }
    if q.chars().count() == 1 { let c = q.chars().next().unwrap(); if !c.is_ascii_digit() { v.push((c, tr("This one||the character that was typed").into())); } }
    v.extend(CHARS.split('|').filter_map(|s| { let c = s.chars().next()?; Some((c, tr(&s[c.len_utf8() + 1..]).to_string())) }));
    v
}

impl App {
    /// Shows what the function around the caret expects. `asked`: with the keys.
    pub fn hint(&mut self, asked: bool) {
        let old = self.hint.take();
        if self.recording || self.playing || self.quick || !self.set.hints && !asked && old.is_none() { return; }
        let d = &mut self.tabs[self.cur].d;
        let m = d.main();
        if LANGS[d.lang].kind != Kind::Code || d.sels.len() > 1 || !m.empty() || d.huge() { return; }
        let l = d.buf.line_of(m.h);
        if m.h - d.buf.line_start(l) > 4000 { return; }
        let lines: Vec<(String, Vec<(u32, u8)>)> = (l.saturating_sub(20)..=l).map(|k| { let a = d.buf.line_start(k); let s = d.buf.slice(a..if k == l { m.h } else { d.buf.line_end(k).min(d.buf.floor(a + 4000)) }); let st = d.state(k); let mut r = vec![]; lang::paint(d.lang, &s, st, &mut r); r.push((s.len() as u32, 0)); (s, r) }).collect();
        let (id, rev, lang) = (d.id, d.rev, d.lang);
        let Some((name, k, part)) = call(&lines) else { if asked { self.say(tr("The caret is in no function call")); } return };
        // The line that makes a function needs no help.
        if lines.last().is_some_and(|l| l.0.rfind(&format!("{name}(")).is_some_and(|i| makes(&l.0[..i]))) { return; }
        let text = match old { Some(o) if o.name == name && o.id == id => Some(o.text), _ => {
            let near = |d: &Doc| (d.buf.len() < 2 << 20).then(|| made(&d.buf.all(), &name, d.lang)).flatten();
            near(&self.tabs[self.cur].d).or_else(|| self.tabs.iter().filter(|t| t.asleep.is_none() && t.d.lang == lang && t.d.id != id).take(40).find_map(|t| near(&t.d))).or_else(|| usual(lang, &name)).map(|s| {
                // What a method gets by itself is not written.
                let p = parts(&s);
                match p.first() { Some(r) if part && matches!(s[r.clone()].split(':').next().unwrap_or("").trim(), "self" | "&self" | "&mut self" | "mut self" | "cls" | "this") => { let to = p.get(1).map_or(r.end, |n| n.start); format!("{}{}", &s[..r.start], &s[to..]) } _ => s }
            })
        } };
        let Some(text) = text else { if asked { self.say(fill!("Nothing is known about {name}", name = name)); } return };
        let p = parts(&text);
        let now = p.get(k).or(p.last().filter(|r| text[(*r).clone()].contains("..") || text[(*r).clone()].starts_with('*'))).cloned().unwrap_or(0..0);
        self.hint = Some(Hint { id, rev, caret: m.h, name, text, now });
    }
    pub fn hint_on(&self) -> bool { let d = self.doc(); self.hint.as_ref().is_some_and(|h| h.id == d.id && h.rev == d.rev && h.caret == d.main().h) && self.focus == Focus::Page && matches!(self.over, Over::None) && !self.every.on }
    /// Puts text or numbers in a column.
    pub fn fill_column(&mut self, q: &str, numbers: bool) {
        if self.doc().huge() { return self.say(tr("This file is too big for that")); }
        let (rev, id) = (self.doc().rev, self.doc().id);
        let s = Series::read(q).filter(|_| numbers);
        let n = self.d().fill_column(|i| s.as_ref().map_or(q.into(), |s| s.at(i)));
        self.touched(rev, id);
        self.say(count!("{n} lines filled", n));
    }
    /// Gives a word a colour that stays, or takes the same colour off again.
    pub fn paint(&mut self, k: u8) {
        let d = self.d();
        let m = d.main();
        let mut r = if m.empty() { d.word(m.h) } else { m.range() };
        // Part of a word means the word.
        if !m.empty() && r.len() < 200 && whole(&d.buf.slice(r.clone())) { r = d.word(r.start).start.min(r.start)..d.word(d.prev(r.end)).end.max(r.end); }
        let w = d.buf.slice(r);
        if w.trim().is_empty() || w.contains(['\n', '\r', '\t', '\u{1f}']) || w.len() > 200 { return self.say(tr("Select a word on one line first")); }
        let had = d.paints.iter().any(|p| p.0 == w && p.1 == k);
        d.paints.retain(|p| p.0 != w);
        if !had { d.paints.push((w, k)); if d.paints.len() > 50 { d.paints.remove(0); } }
        self.after.push(After::Keep);
    }
    /// Copies with colours, so that Word or a mail shows them.
    pub fn copy_rich(&mut self) {
        let d = self.d();
        if d.huge() || d.hex { return self.say(tr("That is for text that is not too big")); }
        let m = d.main().range();
        let r = if m.is_empty() { 0..d.buf.len() } else { m };
        if r.len() > 4 << 20 { return self.say(tr("That is too much to copy with colours")); }
        let text = d.buf.slice(r.clone());
        let t = rich::light();
        let (html, rtf) = if d.is_note() { (rich::note_html(&text), None) } else { (rich::code_html(d, r.clone(), t, false), Some(rich::code_rtf(d, r, t))) };
        let ok = os::clip_rich(self.window as HWND, &enc::with_eol(&text, enc::Eol::Crlf), &rich::clip(&html), rtf.as_deref(), self.doc().key.is_some());
        self.say(if ok { tr("Copied with its colours") } else { tr("Another program is holding the clipboard. Try again.") });
    }
    /// Writes a copy with colours to a file: a web page, or RTF if its name ends that way.
    pub fn export(&mut self, p: &std::path::Path) {
        let (t, n) = (self.cv.th(), self.doc().buf.len());
        let d = self.d();
        let s = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf")) && !d.is_note() { rich::code_rtf(d, 0..n, rich::light()) } else { rich::page(d, t) };
        let ok = os::write(p, true, |w| w.write_all(s.as_bytes()));
        match ok { Ok(()) => self.say(tr("The copy is saved")), Err(e) => self.say(fill!("Not saved: {why}", why = why(&e))) }
    }

    // ---- sets of tabs ----

    fn sets_dir() -> PathBuf { os::home().join("sets") }
    pub fn sets() -> Vec<String> { let mut v: Vec<String> = fs::read_dir(App::sets_dir()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "txt")).map(|f| f.path().file_stem().unwrap_or_default().to_string_lossy().into_owned()).collect(); v.sort_by_key(|n| n.to_lowercase()); v }
    pub fn keep_set(&mut self, n: &str) {
        self.keep(false);
        let v: Vec<String> = self.tabs.iter().filter(|t| !t.d.brief).filter_map(|t| Some(format!("{}\t{}\t{}\n", t.d.path.as_ref()?.display(), t.d.top, t.d.color))).collect();
        let left = self.tabs.iter().filter(|t| !t.d.brief && t.d.path.is_none() && t.d.buf.len() > 0).count();
        if v.is_empty() { return self.say(tr("No tab has a file yet, so there is nothing to keep")); }
        let n = store::file_name(n);
        let _ = fs::create_dir_all(App::sets_dir());
        let ok = os::write(&App::sets_dir().join(format!("{n}.txt")), false, |w| w.write_all(v.concat().as_bytes())).is_ok();
        self.say(if !ok { tr("It could not be kept").into() } else { crate::words::sentences(&[&count!("“{name}” is kept, with {n} tabs.", v.len(), name = n), &if left > 0 { count!("{n} tabs without a file were left out.", left) } else { String::new() }]) });
    }
    /// Opens a set of tabs beside the others, or in their place. Closed tabs can come back, so nothing is lost.
    pub fn use_set(&mut self, n: &str, what: u8) {
        let p = App::sets_dir().join(format!("{n}.txt"));
        if what == 2 { let ok = fs::remove_file(&p).is_ok(); return self.say(if ok { fill!("“{n}” is gone. Its files are still there.", n = n) } else { tr("It could not be deleted").into() }); }
        let Ok(t) = fs::read_to_string(&p) else { return self.say(tr("That set could not be read")) };
        let files: Vec<(PathBuf, usize, u8)> = t.lines().filter_map(|l| { let mut f = l.split('\t'); let p = f.next()?; Some((p.into(), f.next()?.parse().unwrap_or(0), f.next().and_then(|c| c.parse().ok()).unwrap_or(0))) }).collect();
        let there: Vec<_> = files.iter().filter(|f| f.0.is_file()).collect();
        let gone = files.len() - there.len();
        if there.is_empty() { return self.say(tr("None of its files are there any more")); }
        if what == 1 { let v: Vec<u64> = self.tabs.iter().filter(|t| !t.d.pinned && !there.iter().any(|f| t.d.path.as_ref().is_some_and(|p| crate::find::same(p, &f.0)))).map(|t| t.d.id).collect(); for d in v { self.close_now(d); } }
        for (p, top, color) in &there {
            if self.has(p).is_some() { continue; }
            let mut d = Doc::new("");
            let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            (d.lang, d.name, d.path, d.auto, d.top, d.color) = (lang::by_file(&n, "").unwrap_or(lang::TEXT), n, Some(p.clone()), false, *top, *color);
            self.used.insert(0, d.id);
            self.tabs.push(Tab { d, asleep: Some(false) });
        }
        if let Some(i) = self.has(&there[0].0) { self.show(i); }
        // An empty note that was only there to have a tab.
        if what == 1 { if let Some(i) = self.tabs.iter().position(|t| t.asleep.is_none() && t.d.path.is_none() && t.d.buf.len() == 0 && !t.d.pinned) { if self.tabs.len() > 1 { self.drop_tab(i); } } }
        self.after.push(After::Keep);
        if gone > 0 { self.say(count!("{n} files are not there any more", gone)); }
    }

    // ---- folders ----

    pub fn folders(&self) -> Vec<PathBuf> { self.set.folder.iter().chain(&self.set.more).cloned().collect() }
    pub fn add_folder(&mut self, p: PathBuf) {
        if self.set.folder.is_none() { self.open(&p); } else if !self.folders().iter().any(|f| crate::find::same(f, &p)) { self.open_dirs.insert(p.clone()); self.set.more.push(p); self.read_folder(); }
        (self.set.side, self.set.panel) = (true, 1);
        self.save_set();
    }
    /// Takes a folder off the list. Nothing in it changes.
    pub fn drop_folder(&mut self, p: &PathBuf) {
        self.set.more.retain(|f| f != p);
        if self.set.folder.as_ref() == Some(p) { self.set.folder = if self.set.more.is_empty() { None } else { Some(self.set.more.remove(0)) }; }
        self.files.clear();
        self.read_folder();
        self.save_set();
    }

    // ---- macros of Notepad++ ----

    /// Takes over the macros that can be done here. Says how many, and how many could not.
    pub fn npp_macros(&mut self) -> (usize, usize) {
        let Some(dir) = npp::place() else { return (0, 0) };
        let (v, odd) = npp::macros(&dir);
        let mut n = 0;
        for (name, steps, key) in v {
            if steps.is_empty() || self.macros.iter().any(|m| m.0 == name) { continue; }
            // Its keys come along if nothing here has them.
            if let Some(k) = key.filter(|k| !self.keymap.contains_key(k) && !self.note_keys.contains_key(k)) { self.set.keys.push((format!("macro:{name}"), k)); }
            self.macros.push((name, steps));
            n += 1;
        }
        self.macros.sort_by_key(|m| m.0.to_lowercase());
        if n > 0 { self.keep_macros(); self.save_set(); }
        (n, odd)
    }
    /// Puts text in at the caret.
    pub fn put_in(&mut self, s: &str) { let (rev, id) = (self.doc().rev, self.doc().id); self.d().insert(s, Why::Other); self.touched(rev, id); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_in_columns() {
        let f = |q: &str| Series::read(q).map(|s| (0..4).map(|i| s.at(i)).collect::<Vec<_>>().join(" "));
        assert_eq!([f("1"), f("001 +5"), f("3 -2 x2"), f("0x0F"), f("0b00 +1")].map(|s| s.unwrap()), ["1 2 3 4", "001 006 011 016", "3 3 1 1", "0F 10 11 12", "00 01 10 11"]);
        assert_eq!([f("a"), f("1 b"), f("- "), f(""), f("日本"), f("1 x0")], [const { None }; 6]);
    }
    #[test]
    fn knows_what_functions_expect() {
        let mut a = App::new(1.0, store::Set::default());
        let mut d = Doc::new("fn add(a: u32,\n    b: Vec<(u8, u8)>,\n) -> u32 { 0 }\nimpl X { }\n    pub fn go(&self, to: &str, n: i32) {\n\nx.go(\"a, b\", \nadd(1, (2, 3\nif (a\n");
        d.lang = lang::by_id("rust");
        a.add(d);
        let at = |a: &mut App, s: &str| { let t = a.doc().buf.all(); let p = t.find(s).unwrap() + s.len(); a.d().sels = vec![crate::doc::Sel::at(p)]; a.hint(false); a.hint.as_ref().map(|h| (h.text.clone(), h.text[h.now.clone()].to_string())) };
        assert_eq!(at(&mut a, "x.go(\"a, b\", "), Some(("go(to: &str, n: i32)".into(), "n: i32".into())));
        assert_eq!(at(&mut a, "add(1, (2"), Some(("add(a: u32, b: Vec<(u8, u8)>)".into(), "b: Vec<(u8, u8)>".into())));
        assert_eq!(at(&mut a, "pub fn go("), None);
        let mut d = Doc::new("print(1, ");
        d.lang = lang::by_id("python");
        a.add(d);
        assert_eq!(at(&mut a, "print(1, ").unwrap().1, "sep=' '");
    }
    #[test]
    fn finds_characters() {
        assert_eq!((chars("U+2192")[0].0, chars("65")[0].0, chars("日")[0].0), ('→', 'A', '日'));
        assert!(chars("").iter().all(|c| !c.1.is_empty()) && chars("").len() > 120);
    }
}
