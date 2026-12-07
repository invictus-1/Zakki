//! Notes: Markdown that stays plain text. Each line is read by itself; only a code block reaches over several.
use crate::lang;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line { Text, Head(u8), Task(bool), Item, Number, Quote, Rule, Table, /** A line that is only a picture. */ Picture, /** Opens a code block (true) or closes it. */ Fence(bool), Code }

// What a line starts inside of: 0 nothing, otherwise a code block: its mark in bit 31, its language in 24.., that language's own state below.
const IN: u32 = 1 << 31;
pub fn in_code(st: u32) -> Option<(usize, u32)> { (st & IN != 0).then_some(((st >> 24 & 127) as usize, st & 0xff_ffff)) }
fn fence(s: &str) -> Option<&str> { let t = s.trim_start(); // ```one line``` is only some code in a line. It opens nothing.
    if t.starts_with("```") && t[3..].trim_start_matches('`').contains('`') { return None; }
    (t.starts_with("```") || t.starts_with("~~~")).then(|| t[3..].trim_matches(['`', '~', ' '])) }
pub fn next(s: &str, st: u32) -> u32 {
    match (in_code(st), fence(s)) {
        (Some(_), Some("")) => 0,
        (Some((l, inner)), _) => IN | (l as u32) << 24 | lang::paint(l, s, inner, &mut vec![]) & 0xff_ffff,
        (None, Some(w)) => IN | (lang::by_word(w) as u32) << 24,
        _ => 0,
    }
}

/// What kind of line it is, and how many bytes of marks stand before its words.
pub fn kind(s: &str, st: u32) -> (Line, usize) {
    if in_code(st).is_some() { return if fence(s) == Some("") { (Line::Fence(false), s.len()) } else { (Line::Code, 0) }; }
    if fence(s).is_some() { return (Line::Fence(true), s.len() - s.trim_start().len() + 3); }
    let n = s.bytes().take_while(|c| *c == b'#').count();
    if (1..=6).contains(&n) && s.as_bytes().get(n) == Some(&b' ') { return (Line::Head(n as u8), n + 1); }
    let t = s.trim();
    if t.len() >= 3 && ['-', '*', '_'].iter().any(|m| t.chars().all(|c| c == *m)) { return (Line::Rule, s.len()); }
    let pad = s.len() - s.trim_start().len();
    let t = &s[pad..];
    if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        for (m, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] { if t[2..].starts_with(m) { return (Line::Task(done), pad + 6); } }
        return (Line::Item, pad + 2);
    }
    let d = t.bytes().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&d) && t[d..].starts_with(". ") { return (Line::Number, pad + d + 2); }
    if let Some(r) = t.strip_prefix('>') { return (Line::Quote, pad + 1 + r.starts_with(' ') as usize); }
    if table(t) { return (Line::Table, 0); }
    if picture(t).is_some() { return (Line::Picture, s.len()); }
    (Line::Text, 0)
}
/// A row of a table.
pub fn table(s: &str) -> bool { let t = s.trim(); t.len() > 2 && t.starts_with('|') && t[1..].contains('|') }
/// The row of dashes under a table's first row.
pub fn divider(s: &str) -> bool { let t = s.trim(); table(t) && t.contains('-') && t.bytes().all(|c| matches!(c, b'|' | b'-' | b':' | b' ')) }
/// The words and the file of a line that is only a picture.
pub fn picture(s: &str) -> Option<(&str, &str)> {
    let (a, r) = s.trim().strip_prefix("![")?.split_once("](")?;
    let f = r.strip_suffix(')')?;
    (!a.contains(']') && !f.is_empty() && (f.starts_with('<') && f.ends_with('>') || !f.contains(['(', ')']))).then_some((a, f.trim_start_matches('<').trim_end_matches('>')))
}
/// For a line that is part of a list: how long its marks are, and the marks of the next one.
pub fn list(s: &str) -> Option<(usize, String)> {
    let (k, n) = kind(s, 0);
    let pad = &s[..s.len() - s.trim_start().len()];
    Some((n, match k {
        Line::Task(_) => format!("{}[ ] ", &s[..pad.len() + 2]),
        Line::Item | Line::Quote => s[..n].to_string(),
        Line::Number => format!("{pad}{}. ", s[pad.len()..n - 2].parse::<u64>().ok()? + 1),
        _ => return None,
    }))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Bold, Italic, Both, Strike, Under, Code, Mark, /** A highlight in one of the colours. Never in what is read, only for what is drawn or asked for. */ Hue(u8), /** To a note. */ Link, Url, Tag }
/// A styled stretch: marks from `a` to `b`, words from `b` to `c`, marks to `d`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span { pub style: Style, pub a: usize, pub b: usize, pub c: usize, pub d: usize }

/// The colours of a highlight, as they stand behind it: ==words=={green}. The first has no name.
pub const MARKS: [&str; 5] = ["", "{green}", "{blue}", "{pink}", "{purple}"];
pub fn hue(s: &str, p: &Span) -> u8 { MARKS.iter().skip(1).position(|m| s[p.c..p.d].ends_with(m)).map_or(0, |i| i as u8 + 1) }

pub fn spans(s: &str, from: usize) -> Vec<Span> { read(s, from, false) }
/// For text files. Only what hardly ever stands there by chance: no underscores, tags or links to notes.
pub fn spans_txt(s: &str) -> Vec<Span> { read(s, 0, true) }
pub fn read(s: &str, from: usize, txt: bool) -> Vec<Span> {
    let (b, mut v, mut i) = (s.as_bytes(), vec![], from);
    let word = |i: usize| s[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric());
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) { i += 2; continue; }
        let pair = |open: &str, close: &str, style: Style| -> Option<Span> {
            let r = s[i..].strip_prefix(open)?;
            let e = r.find(close)?;
            let w = &r[..e];
            let ok = !w.is_empty() && (style == Style::Code || style == Style::Link || !w.starts_with(char::is_whitespace) && !w.ends_with(char::is_whitespace));
            let (x, y) = (i + open.len(), i + open.len() + e);
            ok.then_some(Span { style, a: i, b: x, c: y, d: y + close.len() })
        };
        let hit = match b[i] {
            b'`' | b'_' | b'[' | b'#' if txt => None,
            // 2*3*4 and *.txt are not italic.
            b'*' if txt && !s[i..].starts_with("**") => pair("*", "*", Style::Italic).filter(|p| !word(i) && s[p.b..p.c].starts_with(char::is_alphanumeric) && !s[..p.c].ends_with(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | '/' | '\\')) && !s[p.d..].starts_with(char::is_alphanumeric)),
            b'`' => pair("``", "``", Style::Code).or_else(|| pair("`", "`", Style::Code)),
            b'*' => pair("***", "***", Style::Both).or_else(|| pair("**", "**", Style::Bold)).or_else(|| pair("*", "*", Style::Italic)),
            // Underscores inside a word, as in file_name_here, are only underscores.
            b'_' if !word(i) => pair("__", "__", Style::Bold).or_else(|| pair("_", "_", Style::Italic)).filter(|p| !s[p.d..].starts_with(|c: char| c.is_alphanumeric())),
            b'~' => pair("~~", "~~", Style::Strike),
            b'<' => pair("<u>", "</u>", Style::Under),
            b'=' => pair("==", "==", Style::Mark).map(|mut p| { if let Some(m) = MARKS.iter().skip(1).find(|m| s[p.d..].starts_with(**m)) { p.d += m.len(); } p }),
            b'[' => pair("[[", "]]", Style::Link).map(|mut p| { if let Some(k) = s[p.b..p.c].find('|') { p.b += k + 1; } p }).or_else(|| {
                let m = i + s[i..].find("](")?;
                let e = m + s[m..].find(')')?;
                (m > i + 1 && !s[i + 1..m].contains('[')).then_some(Span { style: Style::Url, a: i, b: i + 1, c: m, d: e + 1 })
            }),
            b'h' if !word(i) && (s[i..].starts_with("http://") || s[i..].starts_with("https://")) => {
                let t = s[i..].split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '」' | '。' | '、')).next().unwrap_or("");
                let t = t.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_']);
                let t = if t.ends_with(')') && !t.contains('(') { &t[..t.len() - 1] } else { t };
                (t.len() > 9).then_some(Span { style: Style::Url, a: i, b: i, c: i + t.len(), d: i + t.len() })
            }
            b'#' if i == 0 || s[..i].ends_with(char::is_whitespace) => {
                let n = s[i + 1..].find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))).unwrap_or(s.len() - i - 1);
                (n > 0 && s[i + 1..].starts_with(|c: char| c.is_alphabetic())).then_some(Span { style: Style::Tag, a: i, b: i, c: i + 1 + n, d: i + 1 + n })
            }
            _ => None,
        };
        match hit {
            Some(p) => {
                i = p.d;
                v.push(p);
                // Links and code can stand inside bold words and highlights.
                if matches!(p.style, Style::Bold | Style::Italic | Style::Mark | Style::Strike | Style::Under) { let t = &s[..p.c]; v.extend(read(t, p.b, txt)); }
            }
            None => i += s[i..].chars().next().map_or(1, |c| c.len_utf8()),
        }
    }
    v
}
/// Where a link in a line goes: a note's name, or an address.
pub fn target<'a>(s: &'a str, p: &Span) -> &'a str {
    match p.style {
        Style::Link => s[p.a + 2..p.d - 2].split(['|', '#']).next().unwrap_or(""),
        Style::Url if p.d > p.c => &s[p.c + 2..p.d - 1],
        _ => &s[p.b..p.c],
    }
}

/// A note's title: its first line with words in it, without marks.
pub fn title(s: &str) -> String {
    let l = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    plain(l)
}
/// A line without its marks.
pub fn plain(l: &str) -> String {
    let (k, n) = kind(l, 0);
    if matches!(k, Line::Rule | Line::Fence(_)) || divider(l) { return String::new(); }
    if let Some((words, _)) = picture(l) { return words.trim().into(); }
    if k == Line::Table { return crate::notes::cells(l).into_iter().map(|c| plain(&l[c])).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", "); }
    let mut out = String::new();
    let mut i = n;
    for p in spans(l, n) { if p.a < i { continue; } out.push_str(&l[i..p.a]); out.push_str(&l[p.b..p.c]); i = p.d; }
    out.push_str(&l[i..]);
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_files_keep_their_stars() {
        for s in ["2*3*4", "*.txt, *.log", "a_b_c __init__", "[[x]] #tag `a`", "**********", "/* a */", "== Title ==", "C:\\*a", "* one * two"] { assert_eq!(spans_txt(s), vec![], "{s}"); }
        for (s, st) in [("a **b** c", Style::Bold), ("日本**語**です", Style::Bold), ("*so*", Style::Italic), ("a *b c*.", Style::Italic), ("<u>a</u>", Style::Under), ("~~a~~", Style::Strike), ("==a==", Style::Mark), ("==a=={blue}", Style::Mark), ("see https://example.com now", Style::Url)] { assert_eq!(spans_txt(s).iter().map(|p| p.style).collect::<Vec<_>>(), [st], "{s}"); }
    }
    #[test]
    fn reads_lines() {
        for (s, k, n) in [("# a", Line::Head(1), 2), ("#tag", Line::Text, 0), ("- [x] a", Line::Task(true), 6), ("  - a", Line::Item, 4), ("12. a", Line::Number, 4), ("> a", Line::Quote, 2), ("---", Line::Rule, 3), ("```rs", Line::Fence(true), 3), ("", Line::Text, 0), ("日本", Line::Text, 0), ("**a**", Line::Text, 0), ("| a | b |", Line::Table, 0), ("|x", Line::Text, 0), ("![](<a (1).png>)", Line::Picture, 16), ("![](a.png) x", Line::Text, 0)] { assert_eq!(kind(s, 0), (k, n), "{s}"); }
        let st = next("```rust", 0);
        assert_eq!(in_code(st).map(|c| lang::LANGS[c.0].id), Some("rust"));
        let st = next("/* a", st);
        assert_eq!(kind("# not a heading", st).0, Line::Code);
        assert!(in_code(st).unwrap().1 != 0);
        assert_eq!(next("```", st), 0);
    }
    #[test]
    fn reads_words() {
        let f = |s: &str| spans(s, 0).iter().map(|p| (p.style, s[p.b..p.c].to_string())).collect::<Vec<_>>();
        let t = |s: &str| s.to_string();
        assert_eq!(f("a **b** *c* `d*e*` ==f== [[G h]] #tag"), [(Style::Bold, t("b")), (Style::Italic, t("c")), (Style::Code, t("d*e*")), (Style::Mark, t("f")), (Style::Link, t("G h")), (Style::Tag, t("#tag"))]);
        assert_eq!(f("2 * 3 * 4, file_name_here, a#b, C# x, 5 == 5"), []);
        assert_eq!(f("see (https://a.b/c_d). [x](http://y.z)"), [(Style::Url, t("https://a.b/c_d")), (Style::Url, t("x"))]);
        for (s, h) in [("==a==", 0), ("==a=={green} b", 1), ("==a=={purple}", 4), ("==a=={red}", 0)] { assert_eq!(hue(s, &spans(s, 0)[0]), h, "{s}"); }
        assert_eq!(plain("x ==a=={pink} b"), "x a b");
        assert_eq!(target("[[Note|word]]", &spans("[[Note|word]]", 0)[0]), "Note");
        assert_eq!(target("[x](http://y.z)", &spans("[x](http://y.z)", 0)[0]), "http://y.z");
        assert_eq!(title("\n# The **big** plan\nx"), "The big plan");
        for s in ["****", "[[", "]]", "[](", "``", "*日*本*", "====", "[[a|]]", "~~~~", "___", "\\", "\\*a*", "👍*👍*"] { for p in spans(s, 0) { assert!(p.a <= p.b && p.b <= p.c && p.c <= p.d && s.is_char_boundary(p.b) && s.is_char_boundary(p.d)); target(s, &p); } plain(s); }
    }
}
