//! What Notepad++ leaves on a PC: its open tabs with their unsaved text, its recent files, and the languages people made for it.
//! All of it is only read, never changed.
use crate::{enc, lang};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

pub struct Tag { pub name: String, pub at: HashMap<String, String>, pub text: String }
fn plain(s: &str) -> String {
    if !s.contains('&') { return s.into(); }
    let mut o = String::with_capacity(s.len());
    let mut s = s;
    while let Some(i) = s.find('&') {
        o.push_str(&s[..i]);
        s = &s[i..];
        let Some(e) = s.find(';').filter(|e| *e < 12) else { o.push('&'); s = &s[1..]; continue };
        let c = match &s[1..e] { "lt" => Some('<'), "gt" => Some('>'), "amp" => Some('&'), "quot" => Some('"'), "apos" => Some('\''), n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32) };
        match c { Some(c) => { o.push(c); s = &s[e + 1..]; } None => { o.push('&'); s = &s[1..]; } }
    }
    o + s
}
/// Every opening tag, with the text right behind it. Enough for the files Notepad++ writes.
pub fn tags(mut s: &str) -> Vec<Tag> {
    let mut out = vec![];
    while let Some(i) = s.find('<') {
        s = &s[i + 1..];
        if let Some(r) = s.strip_prefix("!--") { s = r.split_once("-->").map_or("", |r| r.1); continue; }
        // The end of the tag is not one inside quotes.
        let mut q = None;
        let Some(e) = s.char_indices().find(|(_, c)| match q { Some(x) => { if x == *c { q = None; } false } None => { if matches!(c, '"' | '\'') { q = Some(*c); } *c == '>' } }).map(|c| c.0) else { break };
        let (t, rest) = (&s[..e], &s[e + 1..]);
        s = rest;
        if t.starts_with(['/', '?', '!']) { continue; }
        let t = t.trim_end_matches('/');
        let n = t.find(char::is_whitespace).unwrap_or(t.len());
        let (mut at, mut a) = (HashMap::new(), &t[n..]);
        while let Some((k, r)) = a.split_once('=') {
            let r = r.trim_start();
            let Some(c) = r.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
            let Some((v, r)) = r[1..].split_once(c) else { break };
            at.insert(k.trim().to_string(), plain(v));
            a = r;
        }
        out.push(Tag { name: t[..n].into(), at, text: plain(&rest[..rest.find('<').unwrap_or(rest.len())]) });
    }
    out
}
fn read(p: &Path) -> Option<String> { let b = fs::read(p).ok()?; let o = enc::read(&b, None); (!o.hex).then(|| o.buf.all()) }

/// Where Notepad++ keeps its things, if it was ever used here. A test home has only what the test gives it.
pub fn place() -> Option<PathBuf> {
    let p = match std::env::var_os("ZAKKI_NPP") { Some(p) => PathBuf::from(p), None if std::env::var_os("ZAKKI_HOME").is_some() => return None, None => PathBuf::from(std::env::var_os("APPDATA")?).join("Notepad++") };
    p.join("session.xml").is_file().then_some(p)
}
pub struct Open { pub path: Option<PathBuf>, pub name: String, /** Text that was never saved to the file. */ pub text: Option<String>, pub top: usize }
pub struct Found { pub tabs: Vec<Open>, pub recent: Vec<PathBuf>, pub langs: Vec<PathBuf> }
pub fn look(dir: &Path) -> Found {
    let mut tabs: Vec<Open> = vec![];
    for t in read(&dir.join("session.xml")).map_or(vec![], |s| tags(&s)).iter().filter(|t| t.name == "File") {
        let Some(n) = t.at.get("filename").filter(|n| !n.is_empty()) else { continue };
        let p = PathBuf::from(n);
        let text = t.at.get("backupFilePath").filter(|b| !b.is_empty()).and_then(|b| { let b = Path::new(b); read(b).or_else(|| read(&dir.join("backup").join(b.file_name()?))) });
        // A tab without a file is called "new 1" and lives only in its backup.
        let path = p.is_absolute().then_some(p);
        // A file on a drive that is away is not looked for: that can take a minute.
        if text.is_none() && !path.as_ref().is_some_and(|p| !n.starts_with("\\\\") && p.is_file()) || text.as_ref().is_some_and(|t| path.is_none() && t.trim().is_empty()) { continue; }
        if path.is_some() && tabs.iter().any(|o| o.path == path) { continue; }
        tabs.push(Open { name: path.as_ref().and_then(|p| p.file_name()).map_or(n.clone(), |f| f.to_string_lossy().into_owned()), path, text, top: t.at.get("firstVisibleLine").and_then(|l| l.parse().ok()).unwrap_or(0) });
    }
    let recent = read(&dir.join("config.xml")).map_or(vec![], |s| tags(&s)).iter().skip_while(|t| t.name != "History").skip(1).take_while(|t| t.name == "File").filter_map(|t| t.at.get("filename").map(PathBuf::from)).collect();
    let langs = [dir.join("userDefineLang.xml")].into_iter().chain(fs::read_dir(dir.join("userDefineLangs")).into_iter().flatten().flatten().map(|f| f.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) && read(p).is_some_and(|t| !languages(&t).is_empty())).collect();
    Found { tabs, recent, langs }
}

/// The languages in one of Notepad++'s language files.
pub fn languages(xml: &str) -> Vec<lang::Own> {
    let mut v: Vec<lang::Own> = vec![];
    for t in tags(xml) {
        let get = |k: &str| t.at.get(k).cloned().unwrap_or_default();
        if t.name == "UserLang" { let name = get("name").trim().to_string(); if !name.is_empty() { v.push(lang::Own { name, ext: get("ext").split_whitespace().map(|e| e.trim_start_matches('.').to_lowercase()).collect::<Vec<_>>().join(" "), ..Default::default() }); } continue; }
        let Some(l) = v.last_mut() else { continue };
        if t.name == "Global" { l.nocase = get("caseIgnored") == "yes"; }
        if t.name != "Keywords" { continue; }
        // Marks are numbered: 00 starts a comment to the end of the line, 03 and 04 are around a longer one.
        let marks = || t.text.split_whitespace().filter_map(|w| Some((w.get(..2)?.parse::<usize>().ok()?, w.get(2..)?.to_string()))).filter(|w| !w.1.is_empty() && w.1 != "((" && w.1 != "))");
        match get("name").as_str() {
            "Comments" => { let mut open = vec![]; for (k, w) in marks() { match k { 0 => l.line.push(w), 3 => open.push(w), 4 if !open.is_empty() => l.block.push((open.remove(0), w)), _ => {} } } }
            "Delimiters" => { let m: HashMap<usize, String> = marks().collect(); for k in 0..8 { if let (Some(a), Some(b)) = (m.get(&(k * 3)), m.get(&(k * 3 + 2))) { l.quotes.push((a.clone(), b.clone(), m.contains_key(&(k * 3 + 1)))); } } }
            n => if let Some(k) = n.strip_prefix("Keywords").and_then(|k| k.parse::<usize>().ok()).filter(|k| (1..=8).contains(k)) { l.words.extend(t.text.split_whitespace().map(|w| (w.trim_matches(['"', '\'']).to_string(), k))); },
        }
    }
    v
}
pub const TEMPLATE: &str = r#"<NotepadPlus>
    <!-- A language of your own. Save this file and it is ready. Notepad++ can read it too. -->
    <!-- ext: the file endings it is for, with a space between them. -->
    <UserLang name="NAME" ext="NAME2" udlVersion="2.1">
        <Settings>
            <!-- caseIgnored="yes": upper and lower case are the same. -->
            <Global caseIgnored="no" />
        </Settings>
        <KeywordLists>
            <!-- 00 starts a comment to the end of the line. 03 and 04 go around a longer one. -->
            <Keywords name="Comments">00# 03/* 04*/</Keywords>
            <!-- In threes: how a text starts, what makes its end not count, how it ends. -->
            <Keywords name="Delimiters">00" 01\ 02" 03' 04\ 05'</Keywords>
            <!-- Up to eight lists of words, each in a colour of its own. -->
            <Keywords name="Keywords1">if else while return</Keywords>
            <Keywords name="Keywords2">number text list</Keywords>
            <Keywords name="Keywords3">print read</Keywords>
        </KeywordLists>
    </UserLang>
</NotepadPlus>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_notepad_plus_plus_wrote() {
        let d = std::env::temp_dir().join(format!("zakki npp {}", std::process::id()));
        fs::create_dir_all(d.join("backup")).unwrap();
        fs::write(d.join("a.txt"), "on disk").unwrap();
        fs::write(d.join("backup").join("new 1@x"), "never saved, 日本").unwrap();
        let a = d.join("a.txt");
        fs::write(d.join("session.xml"), format!("<?xml version=\"1.0\"?><NotepadPlus><Session activeView=\"0\"><mainView activeIndex=\"0\"><File firstVisibleLine=\"3\" lang=\"XML\" filename=\"{0}\" backupFilePath=\"\" /><File filename=\"new 1\" backupFilePath=\"C:\\gone\\new 1@x\" /><File filename=\"C:\\gone &amp; lost.txt\" backupFilePath=\"\" /></mainView><subView><File filename=\"{0}\" /></subView></Session></NotepadPlus>", a.display())).unwrap();
        fs::write(d.join("config.xml"), "<NotepadPlus><GUIConfigs><GUIConfig name=\"a>b\">x</GUIConfig></GUIConfigs><History nbMaxFile=\"10\"><File filename=\"C:\\x &amp; y.txt\" /></History></NotepadPlus>").unwrap();
        let f = look(&d);
        assert_eq!(f.tabs.iter().map(|t| (t.name.as_str(), t.path.is_some(), t.text.as_deref(), t.top)).collect::<Vec<_>>(), [("a.txt", true, None, 3), ("new 1", false, Some("never saved, 日本"), 0)]);
        assert_eq!(f.recent, [PathBuf::from("C:\\x & y.txt")]);
        let l = languages(TEMPLATE);
        assert_eq!((l.len(), &l[0].line[..], &l[0].block[..], l[0].quotes.len(), l[0].words.len()), (1, &["#".to_string()][..], &[("/*".to_string(), "*/".to_string())][..], 2, 9));
        let _ = fs::remove_dir_all(&d);
    }
}
