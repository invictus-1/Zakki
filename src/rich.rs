//! Text with its colours, for other programs: as a web page (HTML) and as RTF.
use crate::{doc::Doc, lang, md, view, Theme, THEMES};
use std::{fmt::Write, ops::Range};

fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
fn hex(c: u32) -> String { format!("#{:06x}", c & 0xff_ffff) }
/// Other programs have white pages, so what is copied gets the colours of the light theme.
pub fn light() -> &'static Theme { THEMES.iter().find(|t| t.id == "genko").unwrap_or(&THEMES[0]) }

/// Every line of a stretch of code, in pieces of one colour. Whole lines if nothing is selected.
fn pieces(d: &mut Doc, r: Range<usize>, t: &Theme) -> Vec<Vec<(String, u32, bool)>> {
    let (a, b) = (d.buf.line_of(r.start), d.buf.line_of(r.end));
    (a..=b).map(|l| {
        let (p, s, st) = (d.buf.line_start(l), d.buf.line(l), d.state(l));
        let (from, to) = (r.start.saturating_sub(p).min(s.len()), r.end.saturating_sub(p).min(s.len()));
        let mut runs = vec![];
        lang::paint(d.lang, &s, st, &mut runs);
        runs.push((s.len() as u32, 0));
        let mut i = 0;
        runs.into_iter().filter_map(|(e, c)| { let (x, y) = (i.max(from), (e as usize).min(to)); i = i.max(e as usize); (x < y).then(|| (s[x..y].to_string(), view::ink(t, c), c == lang::COM)) }).collect()
    }).collect()
}
pub fn code_html(d: &mut Doc, r: Range<usize>, t: &Theme, back: bool) -> String {
    let mut o = format!("<pre style=\"font-family:'Cascadia Mono',Consolas,monospace;font-size:10.5pt;color:{}{}\">", hex(t.ink), if back { format!(";background:{};padding:16px;margin:0", hex(t.page)) } else { String::new() });
    for (i, l) in pieces(d, r, t).into_iter().enumerate() {
        if i > 0 { o.push('\n'); }
        for (s, c, italic) in l { if c == t.ink { o += &safe(&s); } else { let _ = write!(o, "<span style=\"color:{}{}\">{}</span>", hex(c), if italic { ";font-style:italic" } else { "" }, safe(&s)); } }
    }
    o + "</pre>"
}
pub fn code_rtf(d: &mut Doc, r: Range<usize>, t: &Theme) -> String {
    let v = pieces(d, r, t);
    let mut inks: Vec<u32> = vec![t.ink];
    let mut body = String::new();
    for (i, l) in v.into_iter().enumerate() {
        if i > 0 { body += "\\line\n"; }
        for (s, c, italic) in l {
            let k = inks.iter().position(|x| *x == c).unwrap_or_else(|| { inks.push(c); inks.len() - 1 });
            let _ = write!(body, "{{\\cf{}{} ", k + 1, if italic { "\\i" } else { "" });
            for u in s.encode_utf16() { match u { 92 | 123 | 125 => { body.push('\\'); body.push(u as u8 as char); } 9 => body += "\\tab ", 32..=126 => body.push(u as u8 as char), _ => { let _ = write!(body, "\\u{}?", u as i16); } } }
            body.push('}');
        }
    }
    let table: String = inks.iter().map(|c| format!("\\red{}\\green{}\\blue{};", c >> 16 & 255, c >> 8 & 255, c & 255)).collect();
    format!("{{\\rtf1\\ansi\\deff0{{\\fonttbl{{\\f0\\fmodern Consolas;}}}}{{\\colortbl;{table}}}\\f0\\fs21\n{body}}}")
}

fn inline(s: &str, from: usize) -> String {
    let (mut o, mut i) = (String::new(), from);
    for p in md::spans(s, from) {
        // What lies inside another style is done there.
        if p.a < i { continue; }
        o += &safe(&s[i..p.a]);
        let words = || safe(&s[p.b..p.c]);
        let inner = || inline(&s[..p.c], p.b);
        o += &match p.style {
            md::Style::Bold => format!("<b>{}</b>", inner()), md::Style::Italic => format!("<i>{}</i>", inner()), md::Style::Both => format!("<b><i>{}</i></b>", words()), md::Style::Strike => format!("<s>{}</s>", inner()), md::Style::Under => format!("<u>{}</u>", inner()),
            md::Style::Mark => match md::hue(s, &p) { 0 => format!("<mark>{}</mark>", inner()), k => format!("<mark style=\"background:{}\">{}</mark>", ["", "#c8ecc4", "#c5dffa", "#fbcfe3", "#dfd0f7"][k as usize], inner()) }, md::Style::Hue(_) => inner(), md::Style::Code => format!("<code>{}</code>", words()), md::Style::Link | md::Style::Tag => words(),
            md::Style::Url => { let u = md::target(s, &p); if ["http://", "https://", "mailto:"].iter().any(|h| u.to_lowercase().starts_with(h)) { format!("<a href=\"{}\">{}</a>", safe(u), words()) } else { words() } }
        };
        i = p.d;
    }
    o + &safe(&s[i..])
}
/// A picture that is not simply a file on this PC.
fn far(f: &str) -> bool { let f = f.trim().replace('\\', "/"); f.starts_with("//") || f.find(':').is_some_and(|i| i != 1) }
/// A note as a web page would have it.
pub fn note_html(text: &str) -> String {
    let (mut o, mut st, mut open) = (String::new(), 0, "");
    for s in text.lines() {
        let (k, n) = md::kind(s, st);
        st = md::next(s, st);
        let list = match k { md::Line::Item | md::Line::Task(_) => "ul", md::Line::Number => "ol", md::Line::Quote => "blockquote", md::Line::Table => "table", _ => "" };
        if list != open { if !open.is_empty() { let _ = write!(o, "</{open}>\n"); } if !list.is_empty() { let _ = write!(o, "<{list}>"); } open = list; }
        let pad = (s.len() - s.trim_start().len()) * 6;
        let pad = if pad > 0 { format!(" style=\"margin-left:{pad}px\"") } else { String::new() };
        o += &match k {
            md::Line::Head(h) => format!("<h{h}>{}</h{h}>\n", inline(s, n)),
            md::Line::Task(done) => format!("<li{pad}>{} {}</li>", if done { "☑" } else { "☐" }, inline(s, n)),
            md::Line::Item | md::Line::Number => format!("<li{pad}>{}</li>", inline(s, n)),
            md::Line::Quote => format!("<div>{}</div>", inline(s, n)),
            md::Line::Rule => "<hr>\n".into(),
            // A picture on the network would be fetched by whatever opens this, and tell its owner so.
            md::Line::Picture => md::picture(s).map_or(String::new(), |(a, f)| if far(f) { format!("<p>{}</p>\n", safe(a)) } else { format!("<p><img src=\"{}\" alt=\"{}\" style=\"max-width:100%\"></p>\n", safe(f), safe(a)) }),
            md::Line::Table if md::divider(s) => String::new(),
            md::Line::Table => format!("<tr>{}</tr>", crate::notes::cells(s).into_iter().map(|c| format!("<td>{}</td>", inline(s[c].trim(), 0))).collect::<String>()),
            md::Line::Fence(true) => "<pre><code>".into(),
            md::Line::Fence(false) => "</code></pre>\n".into(),
            md::Line::Code => safe(s) + "\n",
            md::Line::Text => if s.trim().is_empty() { String::new() } else { format!("<p>{}</p>\n", inline(s, 0)) },
        };
    }
    if md::in_code(st).is_some() { o += "</code></pre>"; }
    if !open.is_empty() { let _ = write!(o, "</{open}>"); }
    o
}
/// A whole file to open in a browser.
pub fn page(d: &mut Doc, t: &Theme) -> String {
    let n = d.buf.len();
    let body = if d.is_note() { note_html(&d.buf.all()) } else { code_html(d, 0..n, t, true) };
    let style = if d.is_note() { format!("body{{background:{};color:{};font:17px/1.65 'Segoe UI',sans-serif;max-width:680px;margin:40px auto;padding:0 20px}}a{{color:{}}}mark{{background:{};color:inherit}}pre,code{{font-family:'Cascadia Mono',Consolas,monospace;font-size:15px}}pre{{background:{};padding:14px;overflow:auto}}td{{border:1px solid {};padding:4px 10px}}table{{border-collapse:collapse}}blockquote{{border-left:3px solid {};margin-left:0;padding-left:16px;font-style:italic}}", hex(t.page), hex(t.ink), hex(t.second), hex(t.mark), hex(t.surface), hex(t.line_strong), hex(t.line_strong)) } else { format!("body{{margin:0;background:{}}}", hex(t.page)) };
    format!("<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title><style>{style}</style></head>\n<body>\n{body}\n</body></html>\n", safe(&d.name))
}
/// What Windows wants around HTML on the clipboard: where it starts and ends, in bytes.
pub fn clip(html: &str) -> Vec<u8> {
    let head = |a: usize, b: usize, c: usize, d: usize| format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n");
    let n = head(0, 0, 0, 0).len();
    let (pre, post) = ("<html><body><!--StartFragment-->", "<!--EndFragment--></body></html>");
    let c = n + pre.len();
    (head(n, c + html.len() + post.len(), c, c + html.len()) + pre + html + post + "\0").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn other_programs_can_read_it() {
        let h = note_html("# A <b>\n\n- [x] one **two *three***\n- a & `b<`\n\ntext ==m== [x](javascript:1) [y](https://a.b)\n```rust\nif a < b {}\n```");
        assert_eq!(h, "<h1>A &lt;b&gt;</h1>\n<ul><li>☑ one <b>two *three</b>*</li><li>a &amp; <code>b&lt;</code></li></ul>\n<p>text <mark>m</mark> x <a href=\"https://a.b\">y</a></p>\n<pre><code>if a &lt; b {}\n</code></pre>\n");
        let mut d = Doc::new("let a = \"<{日\";\nb");
        d.lang = lang::by_id("rust");
        let n = d.buf.len();
        let t = light();
        assert!(code_html(&mut d, 0..n, t, false).contains("&quot;&lt;{日&quot;</span>;\nb</pre>"));
        assert!(code_rtf(&mut d, 0..n, t).contains("<\\{\\u26085?"));
        assert!(!code_html(&mut d, 4..5, t, false).contains("let"));
        let c = clip("<p>日</p>");
        let s = String::from_utf8(c.clone()).unwrap();
        let at = |k: &str| s.split(k).nth(1).unwrap()[..10].parse::<usize>().unwrap();
        assert_eq!(&c[at("StartFragment:")..at("EndFragment:")], "<p>日</p>".as_bytes());
    }
}
