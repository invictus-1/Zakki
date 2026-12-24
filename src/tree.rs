//! JSON as a tree, and patterns in plain words. Both only read the text.
use crate::words::tr;

/// A name or a place in a list: where it is, how deep, what it is called, what it holds, and whether there is more under it.
#[derive(Clone, Debug)]
pub struct Node { pub at: usize, pub line: usize, pub deep: usize, pub key: String, pub value: String, pub more: bool, /** The same as long as the way to it is. */ pub id: u64 }
/// Beyond these a tree helps nobody.
pub const MOST: usize = 50_000;
const DEEP: usize = 200;

struct Open { node: Option<usize>, list: bool, count: usize, key: Option<(usize, String)>, id: u64 }
/// Reads along and forgives: comments, commas too many, or an end that is missing. A text of one JSON after another works too.
pub fn json(t: &str) -> Vec<Node> {
    let b = t.as_bytes();
    let (mut v, mut up, mut i, mut line, mut roots): (Vec<Node>, Vec<Open>, usize, usize, usize) = (vec![], vec![], 0, 0, 0);
    let hash = |id: u64, s: &str| { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); (id, s).hash(&mut h); h.finish() };
    while i < b.len() && v.len() < MOST {
        let a = i;
        let (value, open) = match b[i] {
            b'\n' => { line += 1; i += 1; continue; }
            b'/' if b.get(i + 1) == Some(&b'/') => { i = memchr::memchr(b'\n', &b[i..]).map_or(b.len(), |k| i + k); continue; }
            b'/' if b.get(i + 1) == Some(&b'*') => { let e = memchr::memmem::find(&b[i..], b"*/").map_or(b.len(), |k| i + k + 2); line += memchr::memchr_iter(b'\n', &b[i..e]).count(); i = e; continue; }
            b'}' | b']' => {
                i += 1;
                if let Some(o) = up.pop() { if let Some(n) = o.node { let k = o.count; v[n].more = k > 0; v[n].value = if o.list { count!("{n} items", k) } else { count!("{n} names", k) }; } }
                continue;
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' && b[i] != b'\n' { i += if b[i] == b'\\' { 2 } else { 1 }; }
                i = (i + 1).min(b.len());
                let s = t.get(a..i).unwrap_or("").to_string();
                let colon = b[i..].iter().position(|c| !c.is_ascii_whitespace()).is_some_and(|k| b[i + k] == b':');
                if let Some(o) = up.last_mut().filter(|o| !o.list && colon && o.key.is_none()) { o.key = Some((a, s.trim_matches('"').into())); continue; }
                (s, false)
            }
            b'{' | b'[' => { i += 1; (String::new(), true) }
            c if c.is_ascii_whitespace() || matches!(c, b',' | b':') => { i += 1; continue; }
            _ => { while i < b.len() && !matches!(b[i], b',' | b'}' | b']' | b'\n' | b':' | b'"' | b'{' | b'[') { i += 1; } if i == a { i += 1; while !t.is_char_boundary(i) { i += 1; } } (t.get(a..i).unwrap_or("").trim().to_string(), false) }
        };
        // Names without quotes, as JSON5 has them.
        if !open && b.get(i) == Some(&b':') { if let Some(o) = up.last_mut().filter(|o| !o.list && o.key.is_none()) { o.key = Some((a, value)); continue; } }
        let deep = up.iter().filter(|o| o.node.is_some()).count();
        let (mut node, mut id) = (None, 0);
        match up.last_mut() {
            Some(o) => {
                let (at, key) = o.key.take().unwrap_or_else(|| (a, if o.list { o.count.to_string() } else { "?".into() }));
                o.count += 1;
                id = hash(o.id, &key);
                node = Some(v.len());
                let l = line;
                v.push(Node { at, line: l, deep, key, value: if value.chars().count() > 80 { value.chars().take(80).collect::<String>() + "…" } else { value }, more: false, id });
            }
            None => { roots += 1; if roots > 1 || !open { id = hash(roots as u64, "root"); } }
        }
        if open { if up.len() > DEEP { break; } up.push(Open { node, list: b[a] == b'[', count: 0, key: None, id }); }
    }
    for o in up { if let Some(n) = o.node { v[n].more = o.count > 0; } }
    v
}
/// The way to a place, as programs write it: users[2].name
pub fn way(v: &[Node], at: usize) -> Option<String> {
    let k = v.partition_point(|n| n.at <= at).checked_sub(1)?;
    let (mut o, mut deep) = (vec![&v[k]], v[k].deep);
    for n in v[..k].iter().rev() { if n.deep < deep { deep = n.deep; o.push(n); } if deep == 0 { break; } }
    let mut s = String::new();
    for n in o.into_iter().rev() {
        if !n.key.is_empty() && n.key.bytes().all(|c| c.is_ascii_digit()) { s += &format!("[{}]", n.key); }
        else if n.key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') { if !s.is_empty() { s.push('.'); } s += &n.key; }
        else { s += &format!("[\"{}\"]", n.key); }
    }
    Some(s)
}

// ---- patterns ----

/// Each part of a pattern, and what it means. Parts inside brackets are further in.
pub fn explain(p: &str) -> Vec<(String, String, usize)> {
    let c: Vec<char> = p.chars().collect();
    let (mut v, mut i, mut deep, mut group): (Vec<(String, String, usize)>, usize, usize, usize) = (vec![], 0, 0, 0);
    let mut plain = String::new();
    let end = |c: &[char], i: usize| -> (usize, String) {
        let (mut k, what) = match c.get(i) {
            Some('*') => (i + 1, tr("any number of times, or not at all").into()),
            Some('+') => (i + 1, tr("once or more").into()),
            Some('?') => (i + 1, tr("once or not at all").into()),
            Some('{') => { let e = c[i..].iter().position(|x| *x == '}').map_or(0, |e| i + e); let n: String = if e > i { c[i + 1..e].iter().collect() } else { String::new() }; if n.is_empty() || !n.chars().all(|x| x.is_ascii_digit() || x == ',') || n.starts_with(',') { return (i, String::new()); } (e + 1, match n.split_once(',') { None => count!("{n} times", n.parse().unwrap_or(0)), Some((a, "")) => count!("{n} times or more", a.parse().unwrap_or(0)), Some((a, b)) => fill!("{a} to {b} times", a = a, b = b) }) }
            _ => return (i, String::new()),
        };
        let what = match c.get(k) { Some('?') => { k += 1; fill!("{times}, as few as will do", times = what) } Some('+') => { k += 1; fill!("{times}, and it never gives any back", times = what) } _ => what };
        (k, what)
    };
    let flush = |plain: &mut String, v: &mut Vec<(String, String, usize)>, deep: usize| if !plain.is_empty() { let s = std::mem::take(plain); let w = if s == " " { tr("a space").into() } else if s.chars().count() == 1 { fill!("the character “{s}”", s = s) } else { fill!("the letters “{s}”", s = s) }; v.push((s, w, deep)); };
    while i < c.len() {
        let a = i;
        let what: Option<String> = match c[i] {
            '\\' => {
                i += 2;
                Some(match c.get(a + 1) {
                    None => tr("a backslash that is not finished").into(),
                    Some('d') => tr("a digit").into(), Some('D') => tr("anything but a digit").into(), Some('w') => tr("a letter, a digit or _").into(), Some('W') => tr("anything but a letter, a digit or _").into(),
                    Some('s') => tr("a space, a tab or a new line").into(), Some('S') => tr("anything but a space").into(), Some('b') => tr("the edge of a word").into(), Some('B') => tr("not the edge of a word").into(),
                    Some('n') => tr("a new line").into(), Some('r') => tr("a carriage return").into(), Some('t') => tr("a tab").into(), Some('A') => tr("the start of the text").into(), Some('z' | 'Z') => tr("the end of the text").into(), Some('h') => tr("a space or a tab").into(), Some('K') => tr("what was found up to here is left out").into(), Some('G') => tr("where the last match ended").into(),
                    Some(d) if d.is_ascii_digit() => fill!("the same text as group {d} again", d = d),
                    Some('x' | 'u') => { if c.get(i) == Some(&'{') { while i < c.len() && c[i - 1] != '}' { i += 1; } } else { let most = if c[a + 1] == 'x' { 2 } else { 4 }; let mut n = 0; while n < most && c.get(i).is_some_and(|x| x.is_ascii_hexdigit()) { i += 1; n += 1; } } tr("the character with this number").into() }
                    Some('p' | 'P') => { if c.get(i) == Some(&'{') { while i < c.len() && c[i - 1] != '}' { i += 1; } } else if i < c.len() { i += 1; } if c[a + 1] == 'p' { tr("a character of this kind").into() } else { tr("a character of any other kind").into() } }
                    Some('k') => { while i < c.len() && c[i - 1] != '>' { i += 1; } tr("the same text as that group again").into() }
                    Some(x) => fill!("the sign {x}", x = x),
                })
            }
            '[' => {
                let not = c.get(i + 1) == Some(&'^');
                i += 1 + not as usize;
                let from = i;
                if c.get(i) == Some(&']') { i += 1; }
                let mut inner = 0;
                while i < c.len() && (c[i] != ']' || inner > 0) { match c[i] { '\\' => i += 1, '[' => inner += 1, ']' => inner -= 1, _ => {} } i += 1; }
                let done = i < c.len();
                let s: Vec<char> = c[from.min(c.len())..i.min(c.len())].to_vec();
                i = (i + 1).min(c.len());
                Some(if done { if not { fill!("one character, but not {list}", list = class(&s)) } else { fill!("one of {list}", list = class(&s)) } } else { tr("a list in brackets that is not finished").into() })
            }
            '(' => {
                let rest: String = c[i..c.len().min(i + 4)].iter().collect();
                let (n, w) = if rest.starts_with("(?:") { (3, tr("Together").into()) } else if rest.starts_with("(?=") { (3, tr("Only if this comes next").into()) } else if rest.starts_with("(?!") { (3, tr("Only if this does not come next").into()) } else if rest.starts_with("(?<=") { (4, tr("Only if this is before it").into()) } else if rest.starts_with("(?<!") { (4, tr("Only if this is not before it").into()) } else if rest.starts_with("(?>") { (3, tr("Together, and it never gives any back").into()) }
                    else if rest.starts_with("(?<") || rest.starts_with("(?P<") { let e = c[i..].iter().position(|x| *x == '>').map_or(c.len() - i, |e| e + 1); group += 1; let n: String = c[i..i + e].iter().collect(); (e, fill!("Group {group}, called {name}", group = group, name = n.trim_start_matches("(?").trim_start_matches('P').trim_matches(['<', '>']))) }
                    else if rest.starts_with("(?") { let e = c[i..].iter().position(|x| matches!(x, ')' | ':')).unwrap_or(c.len() - i - 1); let f: String = c[i + 2..(i + e).max(i + 2)].iter().collect(); let w: Vec<&str> = f.chars().take_while(|x| *x != '-').filter_map(|x| match x { 'i' => Some(tr("small and capital letters are the same")), 's' => Some(tr("a dot is also a new line")), 'm' => Some(tr("^ and $ work on every line")), 'x' => Some(tr("spaces do not count")), _ => None }).collect(); let own = c[i + e] != ':'; if own { flush(&mut plain, &mut v, deep); let s: String = c[i..=i + e].iter().collect(); v.push((s, if w.is_empty() { tr("From here on other rules work").into() } else { fill!("From here on: {rules}", rules = w.join(", ")) }, deep)); i += e + 1; continue; } (e + 1, if w.is_empty() { tr("Together, where other rules work").into() } else { fill!("Together, with this rule: {rules}", rules = w.join(", ")) }) }
                    else { group += 1; (1, fill!("Group {group}, which {sign} puts in again", group = group, sign = format!("${group}"))) };
                i += n;
                flush(&mut plain, &mut v, deep);
                v.push((c[a..i].iter().collect(), w, deep));
                deep += 1;
                continue;
            }
            ')' => { flush(&mut plain, &mut v, deep); deep = deep.saturating_sub(1); let (e, w) = end(&c, i + 1); i = e; v.push((c[a..i].iter().collect(), if w.is_empty() { tr("The end of it").into() } else { fill!("All of that {times}||how often: once or more", times = w) }, deep)); continue; }
            '.' => { i += 1; Some(tr("any character").into()) }
            '^' => { i += 1; Some(tr("the start of a line").into()) }
            '$' => { i += 1; Some(tr("the end of a line").into()) }
            '|' => { i += 1; Some(tr("or").into()) }
            _ => None,
        };
        i = i.min(c.len());
        match what {
            None => {
                // A letter that is counted stands alone.
                i += 1;
                let (e, w) = end(&c, i);
                if w.is_empty() { plain.push(c[a]); continue; }
                flush(&mut plain, &mut v, deep);
                i = e;
                v.push((c[a..i].iter().collect(), fill!("“{sign}” {times}||a sign and how often: once or more", sign = c[a], times = w), deep));
            }
            Some(s) => {
                flush(&mut plain, &mut v, deep);
                let (e, w) = end(&c, i);
                i = e;
                v.push((c[a..i].iter().collect(), if w.is_empty() { s } else { fill!("{what}, {times}||what is meant and how often: a digit, once or more", what = s, times = w) }, deep));
            }
        }
    }
    flush(&mut plain, &mut v, deep);
    for x in &mut v { let mut k = x.1.chars(); if let Some(f) = k.next() { x.1 = f.to_uppercase().collect::<String>() + k.as_str(); } }
    v
}
/// What is in square brackets, in words.
fn class(c: &[char]) -> String {
    let (mut v, mut i, mut own): (Vec<String>, usize, String) = (vec![], 0, String::new());
    while i < c.len() {
        if c[i] == '\\' && i + 1 < c.len() { match c[i + 1] { 'd' => v.push(tr("digits").into()), 'w' => v.push(tr("letters, digits, _").into()), 's' => v.push(tr("spaces").into()), 'D' => v.push(tr("no digits").into()), 'W' => v.push(tr("no letters").into()), 'S' => v.push(tr("no spaces").into()), 'n' => v.push(tr("new lines").into()), 't' => v.push(tr("tabs||the character").into()), 'r' => v.push(tr("carriage returns").into()), x => own.push(x) } i += 2; continue; }
        if c.get(i + 1) == Some(&'-') && i + 2 < c.len() { v.push(match (c[i], c[i + 2]) { ('a', 'z') => tr("small letters").into(), ('A', 'Z') => tr("capital letters").into(), ('0', '9') => tr("digits").into(), (a, b) => fill!("{a} to {b}||letters, such as: a to f", a = a, b = b) }); i += 3; continue; }
        own.push(c[i]);
        i += 1;
    }
    if !own.is_empty() { v.push(fill!("the signs {signs}", signs = own.chars().map(|c| if c == ' ' { tr("space||the character").into() } else { c.to_string() }).collect::<Vec<_>>().join(" "))); }
    if v.is_empty() { tr("nothing").into() } else { crate::words::list(&v) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trees() {
        let t = "{\n  \"name\": \"Aya\",\n  \"list\": [1, {\"deep key\": null}],\n  \"on\": true\n}";
        let v = json(t);
        let s: Vec<String> = v.iter().map(|n| format!("{}{} = {}{}", "-".repeat(n.deep), n.key, n.value, if n.more { " +" } else { "" })).collect();
        assert_eq!(s, ["name = \"Aya\"", "list = 2 items +", "-0 = 1", "-1 = 1 name +", "--deep key = null", "on = true"]);
        assert_eq!((v[0].line, v[1].line, v[5].line), (1, 2, 3));
        assert_eq!(way(&v, t.find("null").unwrap()).unwrap(), "list[1][\"deep key\"]");
        assert_eq!(way(&v, t.find("true").unwrap()).unwrap(), "on");
        // Unfinished, odd, or many in one text: never stuck.
        for s in ["{", "[1,2", "{\"a", "{a: 1, // x\n b: [", "}}}]", "日本", "{\"a\": 日本}", "{\"a\":1}\n{\"a\":2}", "\\", "\"\\", "{\"日\\"] { json(s); way(&json(s), 3); }
        assert_eq!(json("{a: 1, b: 'x'}").len(), 2);
        assert_eq!(json(&"[".repeat(5000)).len(), DEEP + 1);
    }
    #[test]
    fn patterns() {
        let e = |p: &str| explain(p).into_iter().map(|x| format!("{}{} {}", "-".repeat(x.2), x.0, x.1)).collect::<Vec<_>>();
        assert_eq!(e(r"^(\d+)-ab*[a-z_]?$"), [r"^ The start of a line", "( Group 1, which $1 puts in again", r"-\d+ A digit, once or more", ") The end of it", "-a The letters “-a”", "b* “b” any number of times, or not at all", "[a-z_]? One of small letters, the signs _, once or not at all", "$ The end of a line"]);
        assert_eq!(e("(?:x|y){2,}"), ["(?: Together", "-x The character “x”", "-| Or", "-y The character “y”", "){2,} All of that 2 times or more"]);
        for p in ["(", "[", "\\", "a{", "(?", "(?i", "(?<", "\\x{", "\\p", "[^", "[]", "a{,", ")", "(?i)x", "\\k<a", "[\\", "日+", "\\x", "(?P<n>"] { explain(p); }
    }
}
