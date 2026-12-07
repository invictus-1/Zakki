//! Small readers for what is in a line: how bad a log line is, the cells of a table file, colours, and places such as main.rs:12:5.
use std::{ops::Range, path::{Path, PathBuf}};

// ---- logs ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level { Quiet, Info, Warn, Error }
const BAD: &[&str] = &["FATAL", "ERROR", "ERR", "CRITICAL", "CRIT", "SEVERE", "PANIC", "FAILED", "FAILURE", "EMERG", "ALERT", "EXCEPTION"];
const ODD: &[&str] = &["WARN", "WARNING", "WRN"];
const FINE: &[&str] = &["INFO", "INF", "NOTICE", "INFORMATION"];
const LOW: &[&str] = &["DEBUG", "DBG", "TRACE", "TRC", "VERBOSE"];
/// How bad a line says it is. The first such word counts, so "INFO: no ERROR" is fine.
pub fn level(s: &str) -> Option<Level> {
    let s = &s[..crate::buf::floor(s, 300)];
    if s.starts_with("Traceback (most recent call last)") || s.starts_with("Caused by:") { return Some(Level::Error); }
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_alphabetic() { i += 1; continue; }
        let a = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        let (w, next) = (&s[a..i], b.get(i).copied().unwrap_or(b' '));
        let before = if a == 0 { b' ' } else { b[a - 1] };
        // java.lang.NullPointerException: and ValueError:
        if w.len() > 5 && (w.ends_with("Exception") || w.ends_with("Error")) && (next == b':' || i == b.len() && before != b' ') { return Some(Level::Error); }
        if w == "panicked" { return Some(Level::Error); }
        // In small letters these are ordinary words, unless something marks them.
        let loud = w.bytes().all(|c| c.is_ascii_uppercase());
        let marked = matches!(next, b':' | b'[' | b']' | b'>' | b'|' | b')') || matches!(before, b'[' | b'<' | b'(' | b'=' | b'|') || before == b'"' && next == b'"';
        if w.len() < 3 || !loud && !marked || matches!(before, b'.' | b'/' | b'\\' | b'-') || matches!(next, b'/' | b'\\') { continue; }
        let up = w.to_ascii_uppercase();
        for (v, l) in [(BAD, Level::Error), (ODD, Level::Warn), (FINE, Level::Info), (LOW, Level::Quiet)] { if v.contains(&up.as_str()) { return Some(l); } }
    }
    None
}
/// A line that goes on with what the one before it said, as under an error.
pub fn goes_on(s: &str) -> bool { s.starts_with([' ', '\t']) && !s.trim().is_empty() || s.starts_with("Caused by:") }
/// The date and time that a line starts with.
pub fn stamp(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = (b.first() == Some(&b'[')) as usize;
    let a = i;
    while i < b.len() && i < 40 && (b[i].is_ascii_digit() || matches!(b[i], b':' | b'-' | b'.' | b',' | b'/' | b'+') || matches!(b[i], b'T' | b'Z') && i > a && b[i - 1].is_ascii_digit() || b[i] == b' ' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) && i > a) { i += 1; }
    let t = &s[a..i];
    if t.len() < 5 || !t.contains(':') && t.matches(['-', '/']).count() < 2 { return 0; }
    i + (a == 1 && b.get(i) == Some(&b']')) as usize
}

// ---- tables ----

/// The cells of a line, and what the next line starts inside of: 1, the column above bit 1, and above bit 12 how many lines that has gone on.
/// A quote only counts where a cell starts. One that is never closed is given up on after a while.
pub fn cells(s: &str, sep: u8, st: u32) -> (Vec<Range<usize>>, u32) {
    let b = s.as_bytes();
    let (mut v, mut a, mut i, mut quoted) = (vec![], 0, 0, st & 1 == 1);
    loop {
        if quoted {
            match memchr::memchr(b'"', &b[i..]) {
                None => { let lines = (st >> 12) + 1; v.push(a..b.len()); let col = (first(st) + v.len() - 1).min(2000) as u32; return (v, if lines > 200 { 0 } else { 1 | col << 1 | if st & 1 == 1 { lines << 12 } else { 1 << 12 } }); }
                Some(k) if b.get(i + k + 1) == Some(&b'"') => { i += k + 2; continue; }
                Some(k) => { i += k + 1; quoted = false; }
            }
        } else if i == a && b.get(i) == Some(&b'"') { quoted = true; i += 1; continue; }
        match memchr::memchr(sep, &b[i..]) { Some(k) => { v.push(a..i + k); a = i + k + 1; i = a; } None => { v.push(a..b.len()); return (v, 0); } }
    }
}
/// The column that a line starts in, when a cell goes over more than one line.
pub fn first(st: u32) -> usize { if st & 1 == 1 { (st >> 1 & 0x7ff) as usize } else { 0 } }
/// What a cell says, without its quotes.
pub fn cell(s: &str) -> String { let t = s.trim(); match t.strip_prefix('"').map(|t| t.strip_suffix('"').unwrap_or(t)) { Some(t) => t.replace("\"\"", "\""), None => t.into() } }
/// What stands between the cells, going by the first lines.
pub fn separator(s: &str) -> u8 {
    let v: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).take(5).collect();
    let score = |c: u8| { let n: Vec<usize> = v.iter().map(|l| cells(l, c, 0).0.len()).collect(); let most = n.first().copied().unwrap_or(1); if most > 1 { most * 10 + n.iter().filter(|k| **k == most).count() * 100 } else { 0 } };
    [b',', b';', b'\t', b'|'].into_iter().rev().max_by_key(|c| score(*c)).filter(|c| score(*c) > 0).unwrap_or(b',')
}
pub fn number(s: &str, sep: u8) -> Option<f64> {
    let t: String = s.trim().trim_matches(['$', '€', '£', '¥', '%', ' ', '\u{a0}']).into();
    let t = if sep == b';' && t.matches(',').count() == 1 && t.rfind('.') < t.find(',') { t.replace('.', "").replace(',', ".") } else { t.replace([',', '_', '\u{a0}'], "") };
    if t.is_empty() || t.contains(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')) { return None; }
    t.parse().ok()
}
/// The lines of a table in the order of one column. The first line stays on top unless it is a number too.
pub fn sorted(t: &str, sep: u8, col: usize, down: bool) -> (String, bool) {
    let eol = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let end = t.ends_with('\n');
    let body = if end { t.trim_end_matches('\n').trim_end_matches('\r') } else { t };
    // A row can be more than one line.
    let (mut rows, mut st): (Vec<(String, String)>, u32) = (vec![], 0);
    let mut ending = eol;
    for l in body.split('\n') {
        // Inside a cell, each line keeps the ending it has.
        let inner = ending;
        ending = if l.ends_with('\r') { "\r\n" } else { "\n" };
        let l = l.strip_suffix('\r').unwrap_or(l);
        let (c, next) = cells(l, sep, st);
        if st & 1 == 1 { if let Some(r) = rows.last_mut() { r.0 += inner; r.0 += l; if let Some(k) = col.checked_sub(first(st)).filter(|k| *k > 0 || r.1.is_empty()) { if let Some(x) = c.get(k) { r.1 = cell(&l[x.clone()]); } } } } else { rows.push((l.into(), c.get(col).map_or(String::new(), |x| cell(&l[x.clone()])))); }
        st = next;
    }
    let nums = |v: &[(String, String)]| { let n = v.iter().filter(|r| !r.1.is_empty()).count(); n > 0 && v.iter().filter(|r| number(&r.1, sep).is_some()).count() * 10 >= n * 9 };
    let by_number = rows.len() > 1 && nums(&rows[1..]);
    let head = !(by_number && rows[0].1.is_empty() == rows[1].1.is_empty() && number(&rows[0].1, sep).is_some());
    let k = head as usize;
    let mut v: Vec<(Option<f64>, String, String)> = rows.drain(k.min(rows.len())..).map(|(l, c)| (number(&c, sep), c.to_lowercase(), l)).collect();
    // Empty cells go last, either way round.
    v.sort_by(|x, y| x.1.is_empty().cmp(&y.1.is_empty()).then_with(|| { let o = if by_number { match (x.0, y.0) { (Some(a), Some(b)) => a.total_cmp(&b), (a, b) => b.is_some().cmp(&a.is_some()) } } else { x.1.cmp(&y.1) }; if down { o.reverse() } else { o } }));
    let mut o: Vec<String> = rows.into_iter().map(|r| r.0).collect();
    o.extend(v.into_iter().map(|r| r.2));
    (o.join(eol) + if end { eol } else { "" }, head)
}

// ---- colours ----

/// Colours that are written in a line, as red, green, blue and how solid. `short`: three digits count too, as in a style sheet.
pub fn colors(s: &str, short: bool) -> Vec<(usize, [u8; 4])> {
    let b = s.as_bytes();
    let mut v = vec![];
    if b.len() > 4000 || !b.contains(&b'#') && !s.contains("rgb") && !s.contains("hsl") && !s.contains("0x") { return v; }
    let mut i = 0;
    while i < b.len() && v.len() < 60 {
        let free = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || matches!(b[i - 1], b'_' | b'&' | b'#' | b'-'));
        if b[i] == b'#' && free {
            let n = b[i + 1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            let after = b.get(i + 1 + n).copied().unwrap_or(b' ');
            let quoted = i > 0 && matches!(b[i - 1], b'"' | b'\'') && after == b[i - 1] && !b[..i - 1].ends_with(b"href=");
            if !(after.is_ascii_alphanumeric() || matches!(after, b'_' | b'-')) && (matches!(n, 6 | 8) || matches!(n, 3 | 4) && (short || quoted)) {
                let h = &s[i + 1..i + 1 + n];
                // #123456 in a comment is more likely the number of something.
                if !short && !quoted && !s[..i].trim_end().ends_with(['=', ':']) && h.bytes().all(|c| c.is_ascii_digit()) { i += n + 1; continue; }
                let d = |k: usize| if n < 5 { u8::from_str_radix(&h[k..k + 1], 16).unwrap_or(0) * 17 } else { u8::from_str_radix(&h[2 * k..2 * k + 2], 16).unwrap_or(0) };
                v.push((i, [d(0), d(1), d(2), if matches!(n, 4 | 8) { d(3) } else { 255 }]));
            }
            i += n + 1;
            continue;
        }
        if matches!(b[i], b'r' | b'h') && free { if let Some((n, c)) = function(&s[i..]) { v.push((i, c)); i += n; continue; } }
        i += 1;
    }
    v
}
/// rgb(255, 102, 85), rgb(100% 40% 33% / 50%), hsl(6 100% 67%)
fn function(s: &str) -> Option<(usize, [u8; 4])> {
    let hsl = s.starts_with("hsl");
    let r = s.strip_prefix(if hsl { "hsl" } else { "rgb" })?;
    let r = r.strip_prefix('a').unwrap_or(r).strip_prefix('(')?;
    let e = r.find(')').filter(|e| *e < 60)?;
    let v: Vec<&str> = r[..e].split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&v.len()) { return None; }
    let part = |p: &str, whole: f64| -> Option<f64> { match p.strip_suffix('%') { Some(p) => Some(p.parse::<f64>().ok()? / 100.0), None => Some(p.parse::<f64>().ok()? / whole) } };
    let a = v.get(3).map_or(Some(1.0), |a| part(a, 1.0))?;
    let c = if hsl {
        let (h, s, l) = (v[0].trim_end_matches("deg").parse::<f64>().ok()?.rem_euclid(360.0), part(v[1], 100.0)?.clamp(0.0, 1.0), part(v[2], 100.0)?.clamp(0.0, 1.0));
        [0.0, 8.0, 4.0].map(|n| { let k = (n + h / 30.0) % 12.0; l - s * l.min(1.0 - l) * (k - 3.0f64).min(9.0 - k).clamp(-1.0, 1.0) })
    } else { [part(v[0], 255.0)?, part(v[1], 255.0)?, part(v[2], 255.0)?] };
    let n = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some((s.len() - r.len() + e + 1, [n(c[0]), n(c[1]), n(c[2]), n(a)]))
}

// ---- places ----

/// Where in the line a file is named, the file, its line and its column. Both count from 1, and a column of 0 is not known.
pub type Place = (Range<usize>, PathBuf, usize, usize);
/// The file and line that a message is about. Names without a folder are looked for from the folder it ran in, and those above it.
pub fn place(s: &str, dir: &Path) -> Option<Place> { place_in(s, dir, &|p| p.is_file()) }
fn place_in(s: &str, dir: &Path, there: &dyn Fn(&Path) -> bool) -> Option<Place> {
    if s.len() > 2000 { return None; }
    let b = s.as_bytes();
    let num = |i: usize| -> Option<(usize, usize)> { let n = b[i.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count(); if n == 0 || n > 7 { return None; } Some((s[i..i + n].parse().ok()?, i + n)) };
    let mut tries = 0;
    for i in 1..b.len() {
        let (line, col, end) = match b[i] {
            b':' => { let Some((l, e)) = num(i + 1) else { continue }; match b.get(e).filter(|c| **c == b':').and_then(|_| num(e + 1)) { Some((c, e)) => (l, c, e), None => (l, 0, e) } }
            b'(' => { let Some((l, e)) = num(i + 1) else { continue }; let (c, e) = b.get(e).filter(|c| matches!(c, b',' | b':')).and_then(|_| num(e + 1)).unwrap_or((0, e)); if b.get(e) != Some(&b')') && b.get(e) != Some(&b',') { continue; } (l, c, e + 1) }
            b'"' if s[i..].starts_with("\", line ") => { let Some((l, e)) = num(i + 8) else { continue }; (l, 0, e) }
            _ => continue,
        };
        // The longest name that is a file wins, so that folders with spaces work.
        let starts = (0..i).filter(|a| s.is_char_boundary(*a) && !b[*a].is_ascii_whitespace() && (*a == 0 || matches!(b[a - 1], b' ' | b'\t' | b'(' | b'"' | b'\'' | b'[' | b'=') || s[..*a].ends_with("file:///")));
        for a in starts {
            let n = &s[a..i];
            let name = n.rsplit(['/', '\\']).next().unwrap_or(n);
            // Never a name on the network: only looking for it would already send something there.
            if name.len() < 3 || !name.rfind('.').is_some_and(|k| k > 0) || name.ends_with('.') || n.starts_with("\\\\") || n.starts_with("//") || n.contains(['<', '>', '"', '|', '*', '?', '\0']) || n.contains("://") { continue; }
            tries += 1;
            if tries > 24 { return None; }
            let p = Path::new(n);
            if n.as_bytes().get(1) == Some(&b':') || n.starts_with(['/', '\\']) { if n.as_bytes().get(1) == Some(&b':') && there(p) { return Some((a..end, p.into(), line, col)); } continue; }
            let n = n.trim_start_matches("./").trim_start_matches(".\\");
            if n.starts_with(['/', '\\']) { continue; }
            for d in dir.ancestors().take(5) { let q = d.join(n); if there(&q) { return Some((a..end, q, line, col)); } }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logs() {
        use Level::*;
        for (s, l) in [("2026-12-07 10:00:01 ERROR disk full", Some(Error)), ("error[E0382]: borrow of moved value", Some(Error)), ("warning: unused variable", Some(Warn)), ("[warn] slow", Some(Warn)), ("INFO no ERROR was found", Some(Info)), ("the error was small", None), ("ValueError: bad", Some(Error)), ("java.lang.NullPointerException: x", Some(Error)), ("level=debug msg=x", Some(Quiet)), ("thread 'main' panicked at src/main.rs", Some(Error)), ("npm ERR! code 1", Some(Error)), ("D:\\error\\a.txt", None), ("0 errors, 2 warnings", None), ("{\"level\":\"error\"}", Some(Error)), ("", None), ("日本 ERROR", Some(Error))] { assert_eq!(level(s), l, "{s}"); }
        assert_eq!([stamp("2026-12-07 10:00:01,123 x"), stamp("[10:00:01] x"), stamp("12 apples"), stamp("2026-12-07T10:00:01Z INFO"), stamp("1.5 km")], [23, 10, 0, 20, 0]);
        assert!(goes_on("    at a.b") && !goes_on("x") && !goes_on("  "));
    }
    #[test]
    fn tables() {
        let c = |s: &str| cells(s, b',', 0).0.into_iter().map(|r| s[r].to_string()).collect::<Vec<_>>();
        assert_eq!(c("a,\"b,c\",,d"), ["a", "\"b,c\"", "", "d"]);
        assert_eq!(c("6\" pipe,x"), ["6\" pipe", "x"]);
        assert_eq!(c("\"a\"\"b\",c"), ["\"a\"\"b\"", "c"]);
        // Over two lines.
        let (v, st) = cells("a,\"b", b',', 0);
        assert_eq!((v.len(), first(st)), (2, 1));
        assert_eq!(cells("more\",c", b',', st), (vec![0..5, 6..7], 0));
        let mut st = 0;
        for _ in 0..500 { st = cells("\"x", b',', if st == 0 { 0 } else { st }).1; }
        let _ = st;
        assert_eq!([separator("a;b;c\n1,5;2;3"), separator("a,b\n1,2"), separator("a\tb\n1\t2"), separator("x"), separator("a|b|c")], [b';', b',', b'\t', b',', b'|']);
        assert_eq!(sorted("n,v\r\nb,10\r\na,9\r\nc,\r\n", b',', 1, false), ("n,v\r\na,9\r\nb,10\r\nc,\r\n".into(), true));
        assert_eq!(sorted("n,v\nb,10\na,9\nc,", b',', 1, true).0, "n,v\nb,10\na,9\nc,");
        assert_eq!(sorted("3\n1\n2", b',', 0, false), ("1\n2\n3".into(), false));
        assert_eq!(sorted("n,t\nb,\"1\n2\"\na,x\n", b',', 0, false).0, "n,t\na,x\nb,\"1\n2\"\n");
        assert_eq!((number("1,5", b';'), number("1,500", b','), number("$3", b','), number("x", b',')), (Some(1.5), Some(1500.0), Some(3.0), None));
        assert_eq!(sorted("", b',', 0, false).0, "");
    }
    #[test]
    fn finds_colours() {
        assert_eq!(colors("a: #ff6655; b: #fff", true), [(3, [255, 102, 85, 255]), (15, [255, 255, 255, 255])]);
        assert_eq!(colors("see #123 and '#abc' &#123456; #123456 href='#abc' url(#face-1)", false), [(14, [170, 187, 204, 255])]);
        assert_eq!(colors("rgb(255, 102, 85) rgba(0 0 0 / 50%) hsl(0 100% 50%) hsl(120,100%,25%)", true).iter().map(|c| c.1).collect::<Vec<_>>(), [[255, 102, 85, 255], [0, 0, 0, 128], [255, 0, 0, 255], [0, 128, 0, 255]]);
        assert!(colors("rgb(a, b, c) #12345 rgb(", true).is_empty());
    }
    #[test]
    fn finds_places() {
        let there = |p: &Path| matches!(p.to_str().unwrap().replace('/', "\\").as_str(), "C:\\x\\src\\main.rs" | "C:\\x\\a b\\c.py" | "C:\\x\\src\\app.js" | "C:\\x\\src\\日本.c");
        let at = |s: &str| place_in(s, Path::new("C:\\x\\src"), &there).map(|p| (s[p.0].to_string(), p.2, p.3));
        assert_eq!(at("  --> src/main.rs:3:5"), Some(("src/main.rs:3:5".into(), 3, 5)));
        assert_eq!(at("  File \"C:\\x\\a b\\c.py\", line 12, in <module>"), Some(("C:\\x\\a b\\c.py\", line 12".into(), 12, 0)));
        assert_eq!(at("    at run (C:\\x\\src\\app.js:7:9)"), Some(("C:\\x\\src\\app.js:7:9".into(), 7, 9)));
        assert_eq!(at("app.js(4,2): error TS1"), Some(("app.js(4,2)".into(), 4, 2)));
        assert_eq!(at("C:\\x\\a b\\c.py:9: oh"), Some(("C:\\x\\a b\\c.py:9".into(), 9, 0)));
        assert_eq!(at("日本.c:5:1: error"), Some(("日本.c:5:1".into(), 5, 1)));
        for s in ["12:30:05 all fine", "\\\\server\\a.txt:3", "http://main.rs:80", "none.rs:3", "", ":", "(5)"] { assert_eq!(at(s), None, "{s}"); }
    }
}
