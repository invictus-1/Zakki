//! Formatters, and commands that work on lines or letters. All take text with LF endings and give text back.

/// Neat JSON, or the line where it stops being JSON. `step` 0 puts it all on one line. Numbers and text stay exactly as written.
pub fn json(s: &str, step: usize) -> Result<String, usize> {
    struct P<'a> { b: &'a [u8], s: &'a str, i: usize, out: String, step: usize }
    impl P<'_> {
        fn skip(&mut self) { while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() { self.i += 1; } }
        fn line(&mut self, d: usize) { if self.step > 0 { self.out.push('\n'); self.out.extend(std::iter::repeat_n(' ', d * self.step)); } }
        fn text(&mut self) -> Option<()> {
            let a = self.i;
            if self.b.get(a) != Some(&b'"') { return None; }
            self.i += 1;
            loop { match self.b.get(self.i)? { b'"' => break, b'\\' => self.i += 2, 0..=31 => return None, _ => self.i += 1 } }
            self.i += 1;
            self.out.push_str(self.s.get(a..self.i)?);
            Some(())
        }
        fn value(&mut self, d: usize) -> Option<()> {
            if d > 500 { return None; }
            self.skip();
            let a = self.i;
            match *self.b.get(a)? {
                c @ (b'{' | b'[') => {
                    let end = c + 2;
                    self.i += 1; self.out.push(c as char);
                    self.skip();
                    if self.b.get(self.i) == Some(&end) { self.i += 1; self.out.push(end as char); return Some(()); }
                    loop {
                        self.line(d + 1);
                        self.skip();
                        if c == b'{' { self.text()?; self.skip(); if self.b.get(self.i) != Some(&b':') { return None; } self.i += 1; self.out.push_str(if self.step > 0 { ": " } else { ":" }); }
                        self.value(d + 1)?;
                        self.skip();
                        match *self.b.get(self.i)? { b',' => { self.i += 1; self.out.push(','); } e if e == end => { self.i += 1; break; } _ => return None }
                    }
                    self.line(d);
                    self.out.push(end as char);
                    Some(())
                }
                b'"' => self.text(),
                _ => {
                    while self.i < self.b.len() && (self.b[self.i].is_ascii_alphanumeric() || matches!(self.b[self.i], b'+' | b'-' | b'.')) { self.i += 1; }
                    let w = &self.s[a..self.i];
                    let number = { let t = w.strip_prefix('-').unwrap_or(w); t.starts_with(|c: char| c.is_ascii_digit()) && !(t.len() > 1 && t.starts_with('0') && t.as_bytes()[1].is_ascii_digit()) && !t.ends_with('.') && t.parse::<f64>().is_ok() };
                    if !number && !matches!(w, "true" | "false" | "null") { return None; }
                    self.out.push_str(w);
                    Some(())
                }
            }
        }
    }
    let mut p = P { b: s.as_bytes(), s, i: 0, out: String::with_capacity(s.len() * 2), step };
    let ok = p.value(0).is_some() && { p.skip(); p.i == p.b.len() };
    if ok { if step > 0 && s.ends_with('\n') { p.out.push('\n'); } Ok(p.out) } else { Err(s.as_bytes()[..p.i.min(s.len())].iter().filter(|c| **c == b'\n').count() + 1) }
}

/// XML or HTML with each element on its own line. Text that belongs together, `pre`, scripts and styles stay as they are.
pub fn markup(s: &str, step: usize, html: bool) -> Result<String, usize> {
    const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];
    const INLINE: &[&str] = &["a", "abbr", "b", "bdi", "bdo", "button", "cite", "code", "em", "i", "img", "input", "kbd", "label", "mark", "q", "s", "select", "small", "span", "strong", "sub", "sup", "textarea", "time", "u", "var", "br", "wbr"];
    #[derive(PartialEq)]
    enum T<'a> { Open(&'a str, String), Close(&'a str, &'a str), Alone(&'a str, &'a str), Text(&'a str) }
    let (mut v, mut i, b) = (vec![], 0, s.as_bytes());
    let at = |i: usize| s[..i].matches('\n').count() + 1;
    while i < s.len() {
        if b[i] != b'<' || !b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?' | b'_')) { let n = s[i..].chars().next().map_or(1, |c| c.len_utf8()); let e = s[i + n..].find('<').map_or(s.len(), |e| i + n + e); v.push((T::Text(&s[i..e]), i)); i = e; continue; }
        let close = if s[i..].starts_with("<!--") { "-->" } else if s[i..].starts_with("<![CDATA[") { "]]>" } else if s[i..].starts_with("<?") { "?>" } else { "" };
        let e = if close.is_empty() {
            let (mut q, mut e, mut deep) = (0, i + 1, 0);
            loop { match b.get(e) { None => return Err(at(i)), Some(c) if q != 0 => if *c == q { q = 0; }, Some(c @ (b'"' | b'\'')) if b[i + 1] != b'/' => q = *c, Some(b'[') if b[i + 1] == b'!' => deep += 1, Some(b']') if b[i + 1] == b'!' => deep -= 1, Some(b'>') if deep <= 0 => break e + 1, _ => {} } e += 1; }
        } else { s[i..].find(close).map(|e| i + e + close.len()).ok_or_else(|| at(i))? };
        let t = &s[i..e];
        let name = |k: usize| { let r = &t[k..]; &r[..r.find(|c: char| c.is_whitespace() || matches!(c, '>' | '/')).unwrap_or(r.len())] };
        if t.starts_with("</") { v.push((T::Close(name(2), t), i)); }
        else if t.starts_with("<!") || t.starts_with("<?") || t.ends_with("/>") || html && VOID.contains(&name(1).to_lowercase().as_str()) { v.push((T::Alone(if t.starts_with("<!") || t.starts_with("<?") { "" } else { name(1) }, t), i)); }
        else {
            let n = name(1);
            let low = n.to_lowercase();
            let keep = html && matches!(low.as_str(), "pre" | "script" | "style" | "textarea") || t.contains("xml:space=\"preserve\"");
            if keep {
                let end = format!("</{n}");
                let c = s[e..].to_lowercase().find(&end.to_lowercase()).filter(|c| s.is_char_boundary(e + c)).ok_or_else(|| at(i))?;
                let c = s[e + c..].find('>').map(|k| e + c + k + 1).ok_or_else(|| at(i))?;
                v.push((T::Alone(n, &s[i..c]), i));
                i = c;
                continue;
            }
            v.push((T::Open(n, t.into()), i));
        }
        i = e;
    }
    let inline = |t: &T| match t { T::Text(s) => !s.trim().is_empty(), T::Open(n, _) | T::Close(n, _) | T::Alone(n, _) => html && INLINE.contains(&n.to_lowercase().as_str()) };
    let mut out = String::with_capacity(s.len() * 2);
    let mut stack: Vec<(&str, usize, bool)> = vec![];
    let mut fresh = true; // at the start of a line
    let mut k = 0;
    while k < v.len() {
        let (t, i) = &v[k];
        let pad = |out: &mut String, d: usize, fresh: &mut bool| { if !*fresh { out.push('\n'); } out.extend(std::iter::repeat_n(' ', d * step)); *fresh = false; };
        // Inside an element that mixes words and tags, nothing moves.
        let mixed = stack.last().is_some_and(|s| s.2);
        match t {
            T::Open(n, tag) => {
                let mut d = 0;
                let mut mix = false;
                for (u, _) in &v[k + 1..] { match u { T::Open(..) => { if d == 0 && inline(u) { mix = true; } d += 1; } T::Close(..) => { if d == 0 { break; } d -= 1; } _ if d == 0 && inline(u) => mix = true, _ => {} } if mix { break; } }
                // Spaces that are all there is in an element are its value.
                if !html { if let (Some((T::Text(s), _)), Some((T::Close(..), _))) = (v.get(k + 1), v.get(k + 2)) { mix |= !s.is_empty() && !s.contains('\n'); } }
                if !mixed { pad(&mut out, stack.len(), &mut fresh); }
                out.push_str(tag);
                stack.push((n, *i, mix || mixed));
            }
            T::Close(n, tag) => {
                let Some(open) = stack.pop() else { return Err(at(*i)) };
                if if html { !open.0.eq_ignore_ascii_case(n) } else { open.0 != *n } { return Err(at(*i)); }
                let empty = k > 0 && matches!(v[k - 1].0, T::Open(..)) || k > 1 && matches!((&v[k - 2].0, &v[k - 1].0), (T::Open(..), T::Text(s)) if s.trim().is_empty());
                if !open.2 && !empty { pad(&mut out, stack.len(), &mut fresh); }
                out.push_str(tag);
            }
            T::Alone(_, tag) => { if !mixed { pad(&mut out, stack.len(), &mut fresh); } out.push_str(tag); }
            T::Text(s) => if mixed {
                out.push_str(s);
            } else if !s.trim().is_empty() { pad(&mut out, stack.len(), &mut fresh); out.push_str(s.trim()); },
        }
        k += 1;
    }
    if let Some(open) = stack.last() { return Err(at(open.1)); }
    out.push('\n');
    Ok(out)
}

/// A style sheet with one rule or property on each line.
pub fn css(s: &str, step: usize) -> Result<String, usize> {
    let (b, mut out, mut d, mut i) = (s.as_bytes(), String::with_capacity(s.len() * 2), 0usize, 0);
    let mut word = String::new();
    let mut round = 0;
    let line = |out: &mut String, d: usize, t: &str| { let t = t.trim(); if !t.is_empty() { out.extend(std::iter::repeat_n(' ', d * step)); out.push_str(t); out.push('\n'); } };
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'*') => { let e = s[i + 2..].find("*/").map_or(s.len(), |e| i + 4 + e); if word.trim().is_empty() { word.clear(); line(&mut out, d, &s[i..e]); } else { word.push_str(&s[i..e]); } i = e; continue; }
            q @ (b'"' | b'\'') => { let mut e = i + 1; while e < b.len() && b[e] != q { e += if b[e] == b'\\' { 2 } else { 1 }; } if e >= b.len() { return Err(s[..i].matches('\n').count() + 1); } word.push_str(&s[i..=e]); i = e + 1; continue; }
            b'(' => { round += 1; word.push('('); }
            b')' => { round -= 1; word.push(')'); }
            b'{' if round == 0 => { let t = format!("{} {{", word.trim()); line(&mut out, d, &t); word.clear(); d += 1; }
            b'}' if round == 0 => { if !word.trim().is_empty() { word.push(';'); let t = prop(&word); line(&mut out, d, &t); } word.clear(); if d == 0 { return Err(s[..i].matches('\n').count() + 1); } d -= 1; line(&mut out, d, "}"); if d == 0 { out.push('\n'); } }
            b';' if round == 0 => { word.push(';'); let t = if d > 0 { prop(&word) } else { word.clone() }; line(&mut out, d, &t); word.clear(); }
            c if c.is_ascii_whitespace() => if !word.ends_with(' ') { word.push(' '); },
            _ => { let n = s[i..].chars().next().map_or(1, |c| c.len_utf8()); word.push_str(&s[i..i + n]); i += n; continue; }
        }
        i += 1;
    }
    if d > 0 { return Err(s.matches('\n').count() + 1); }
    line(&mut out, 0, &word);
    Ok(out.trim_end().to_string() + "\n")
}
fn prop(w: &str) -> String { match w.trim().split_once(':') { Some((a, b)) if !a.contains([' ', '&', '(']) => format!("{}: {}", a.trim(), b.trim()), _ => w.trim().into() } }

/// Numbers inside names count as numbers, so "file 9" comes before "file 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let n = |s: &str| s.bytes().take_while(|c| c.is_ascii_digit()).count();
        let (x, y) = (n(a), n(b));
        if x > 0 && y > 0 {
            let (p, q) = (a[..x].trim_start_matches('0'), b[..y].trim_start_matches('0'));
            let o = p.len().cmp(&q.len()).then_with(|| p.cmp(q));
            if o.is_ne() { return o; }
            (a, b) = (&a[x..], &b[y..]);
            continue;
        }
        let (Some(c), Some(e)) = (a.chars().next(), b.chars().next()) else { return a.len().cmp(&b.len()) };
        let o = c.to_lowercase().cmp(e.to_lowercase());
        if o.is_ne() { return o; }
        (a, b) = (&a[c.len_utf8()..], &b[e.len_utf8()..]);
    }
}

/// A command on whole lines. None if there is no such command.
pub fn lines(id: &str, v: &[&str], tab: usize) -> Option<Vec<String>> {
    let own = |s: &&str| s.to_string();
    let sorted = |f: &dyn Fn(&&str, &&str) -> std::cmp::Ordering| { let mut v = v.to_vec(); v.sort_by(|a, b| f(a, b)); v.iter().map(own).collect() };
    // The first number in the line. The dash in img-10 is no minus, and the comma in 1,200 is no end.
    let num = |s: &str| -> f64 {
        let Some(i) = s.find(|c: char| c.is_ascii_digit()) else { return f64::INFINITY };
        let (b, mut t, mut k, mut dot) = (s.as_bytes(), String::new(), i, false);
        while k < b.len() { match b[k] { c if c.is_ascii_digit() => t.push(c as char), b'.' if !dot && b.get(k + 1).is_some_and(|c| c.is_ascii_digit()) => { dot = true; t.push('.'); } b',' if !dot && b.len() >= k + 4 && b[k + 1..k + 4].iter().all(|c| c.is_ascii_digit()) && !b.get(k + 4).is_some_and(|c| c.is_ascii_digit()) => {} _ => break } k += 1; }
        let minus = s[..i].ends_with('-') && !s[..i - 1].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | ')'));
        t.parse().map_or(f64::INFINITY, |n: f64| if minus { -n } else { n })
    };
    Some(match id {
        "sort" => sorted(&|a, b| natural(a, b).then_with(|| a.cmp(b))),
        "sort-down" => sorted(&|a, b| natural(b, a).then_with(|| b.cmp(a))),
        "sort-number" => sorted(&|a, b| num(a).total_cmp(&num(b))),
        "sort-length" => sorted(&|a, b| a.chars().count().cmp(&b.chars().count())),
        "reverse" => v.iter().rev().map(own).collect(),
        "dedupe" => { let mut seen = std::collections::HashSet::new(); v.iter().filter(|s| s.trim().is_empty() || seen.insert(**s)).map(own).collect() }
        "no-empty" => v.iter().filter(|s| !s.trim().is_empty()).map(own).collect(),
        "trim" => v.iter().map(|s| s.trim_end().into()).collect(),
        "trim-both" => v.iter().map(|s| s.trim().into()).collect(),
        "join" => vec![v.iter().enumerate().map(|(i, s)| if i == 0 { s.trim_end() } else { s.trim() }).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")],
        "tabs-to-spaces" => v.iter().map(|s| { let (mut o, mut n) = (String::new(), 0); for c in s.chars() { if c == '\t' { let k = tab - n % tab; o.extend(std::iter::repeat_n(' ', k)); n += k; } else { o.push(c); n += 1; } } o }).collect(),
        "spaces-to-tabs" => v.iter().map(|s| { let t = s.trim_start_matches([' ', '\t']); let w = s[..s.len() - t.len()].chars().fold(0, |n, c| if c == '\t' { n + tab - n % tab } else { n + 1 }); "\t".repeat(w / tab) + &" ".repeat(w % tab) + t }).collect(),
        _ => return None,
    })
}

/// A command on letters.
pub fn letters(id: &str, s: &str) -> Option<String> {
    Some(match id {
        "upper" => s.to_uppercase(),
        "lower" => s.to_lowercase(),
        "title" | "sentence" => {
            // A full stop only ends a sentence if there is room behind it, not in example.com.
            let (mut up, mut stop, mut out) = (true, false, String::with_capacity(s.len()));
            for c in s.chars() {
                if c.is_alphanumeric() { if up { out.extend(c.to_uppercase()); } else { out.extend(c.to_lowercase()); } (up, stop) = (false, false); }
                // An accent of its own belongs to the letter before it.
                else if matches!(c, '\u{300}'..='\u{36f}') { out.push(c); }
                else { out.push(c); if id == "title" { up = !matches!(c, '\'' | '’'); } else if matches!(c, '\n' | '。') || stop && c.is_whitespace() { up = true; } else if matches!(c, '.' | '!' | '?') { stop = true; } }
            }
            out
        }
        "swap" => s.chars().flat_map(|c| if c.is_uppercase() { c.to_lowercase().collect::<Vec<_>>() } else { c.to_uppercase().collect() }).collect(),
        _ => return None,
    })
}

/// Breaks long lines between words.
pub fn split(s: &str, width: usize) -> String {
    let mut out = String::new();
    for (i, l) in s.split('\n').enumerate() {
        if i > 0 { out.push('\n'); }
        let mut n = 0;
        for w in l.trim_end_matches('\r').split_inclusive(' ') {
            let k = w.trim_end().chars().count();
            if n > 0 && n + k > width { out.truncate(out.trim_end_matches(' ').len()); out.push('\n'); n = 0; }
            out.push_str(w);
            n += w.chars().count();
        }
    }
    out
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn base64(b: &[u8]) -> String {
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..4 { o.push(if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); } }
    o
}
pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let (mut o, mut n, mut bits) = (vec![], 0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let c = match c { b'-' => b'+', b'_' => b'/', c => c };
        n = n << 6 | B64.iter().position(|x| *x == c)? as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; o.push((n >> bits) as u8); n &= (1 << bits) - 1; }
    }
    (bits != 6).then_some(o)
}
pub fn url(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn unurl(s: &str) -> Option<String> {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%' { if let Some(h) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())) { o.push(u8::from_str_radix(h, 16).ok()?); i += 3; continue; } }
        o.push(b[i]);
        i += 1;
    }
    String::from_utf8(o).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_json_and_changes_no_value() {
        let j = json("{\"a\":[1,2.50,{}],\"b\":\"x\\\"y\",\"c\":[ ]}", 2).unwrap();
        assert_eq!(j, "{\n  \"a\": [\n    1,\n    2.50,\n    {}\n  ],\n  \"b\": \"x\\\"y\",\n  \"c\": []\n}");
        assert_eq!(json(&j, 0).unwrap(), "{\"a\":[1,2.50,{}],\"b\":\"x\\\"y\",\"c\":[]}");
        assert_eq!(json("{\n\"a\": 1,\n}", 2), Err(3));
        for bad in ["", "{", "[1 2]", "{a:1}", "[01]", "\"\\", "nul", "[1]x", "\"日\\日\"x"] { assert!(json(bad, 2).is_err(), "{bad}"); }
        assert!(json(&"[".repeat(100_000), 2).is_err());
    }
    #[test]
    fn formats_markup() {
        assert_eq!(markup("<a><b x='1>2'>t</b><c/><d></d></a>", 2, false).unwrap(), "<a>\n  <b x='1>2'>t</b>\n  <c/>\n  <d></d>\n</a>\n");
        assert_eq!(markup("<a><b></a>", 2, false), Err(1));
        assert_eq!(markup("<!doctype html><div><p>Some <b>bold</b> words<br>here</p><pre> a\n  b</pre></div>", 2, true).unwrap(), "<!doctype html>\n<div>\n  <p>Some <b>bold</b> words<br>here</p>\n  <pre> a\n  b</pre>\n</div>\n");
        for bad in ["<", "<a", "</a>", "<!--", "<a b=\"", "日<日>"] { let _ = markup(bad, 2, true); }
    }
    #[test]
    fn formats_css() {
        assert_eq!(css("a{color:red;background:url(a;b.png)}@media x{.b{c:d}}/* e */", 2).unwrap(), "a {\n  color: red;\n  background: url(a;b.png);\n}\n\n@media x {\n  .b {\n    c: d;\n  }\n}\n\n/* e */\n");
        assert!(css("a{", 2).is_err() && css("}", 2).is_err());
    }
    #[test]
    fn codes() {
        for s in ["", "a", "ab", "abc", "日本 é\n"] { assert_eq!(unbase64(&base64(s.as_bytes())).unwrap(), s.as_bytes()); assert_eq!(unurl(&url(s)).unwrap(), s); }
        assert_eq!((base64(b"Zakki").as_str(), url("a b&日").as_str(), unurl("100%").as_deref()), ("WmFra2k=", "a%20b%26%E6%97%A5", Some("100%")));
        assert!(unbase64("a*").is_none());
        assert_eq!(split("one two three\nfour", 8), "one two\nthree\nfour");
    }
    #[test]
    fn line_and_letter_tools() {
        let l = |id, s: &str| lines(id, &s.split(' ').collect::<Vec<_>>(), 4).unwrap().join(" ");
        assert_eq!(l("sort", "b10 a b9 B2"), "a B2 b9 b10");
        assert_eq!(l("dedupe", "a b a  c "), "a b  c ");
        assert_eq!(l("sort-number", "x10 x9 x-1"), "x-1 x9 x10");
        assert_eq!(lines("tabs-to-spaces", &["\ta", "ab\tc"], 4).unwrap(), ["    a", "ab  c"]);
        assert_eq!(lines("spaces-to-tabs", &["      a b"], 4).unwrap(), ["\t  a b"]);
        assert_eq!(letters("title", "it's the bIG day").unwrap(), "It's The Big Day");
        assert_eq!(letters("sentence", "HELLO there. new ONE").unwrap(), "Hello there. New one");
    }
}
