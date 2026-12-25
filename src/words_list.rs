//! Finds every text that goes through `words` and holds the translations against them. After a text was added or changed, the
//! tests here say which language misses it: put it in every `lang/*.json`, and its two English forms in `en.json` if it is counted.
use crate::words::Lang;
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

/// A quoted text at the start of `s`.
fn quoted(s: &str) -> Option<String> {
    let mut signs = s.strip_prefix('"')?.chars().peekable();
    let mut out = String::new();
    while let Some(c) = signs.next() {
        match c {
            '"' => return Some(out),
            '\\' => match signs.next()? {
                'n' => out.push('\n'), 't' => out.push('\t'),
                'u' => { let code: String = std::iter::from_fn(|| signs.next_if(|c| c.is_ascii_hexdigit() || "{}".contains(*c))).filter(|c| !"{}".contains(*c)).collect(); out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?); }
                other => out.push(other),
            },
            _ => out.push(c),
        }
    }
    None
}
/// The texts in `tr("…")` and the like, and whether they are counted.
fn calls(code: &str, mut found: impl FnMut(String, bool)) {
    for (name, counted) in [("tr(", false), ("key(", false), ("fill!(", false), ("count!(", true)] {
        for (at, _) in code.match_indices(name) {
            let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
            // Another function that only ends like it, or one that is explained.
            if code[..at].ends_with(|c: char| c.is_alphanumeric() || "_.".contains(c)) || line.trim_start().starts_with("//") || line.trim_end().ends_with("fn") { continue; }
            if let Some(t) = quoted(&code[at + name.len()..]) { found(t, counted); }
        }
    }
}
/// The source files without their tests.
fn sources() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "rs")).map(|f| (f.file_name().into_string().unwrap(), std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n"))).filter(|f| !matches!(f.0.as_str(), "words.rs" | "words_list.rs" | "words_room.rs" | "shots.rs" | "checks.rs" | "problems_test.rs")).collect();
    for f in &mut v { if let Some(n) = f.1.find("#[cfg(test)]\nmod tests") { f.1.truncate(n); } }
    v.sort();
    v
}
fn used() -> BTreeMap<String, bool> {
    let mut all = BTreeMap::new();
    for (_, code) in sources() { calls(&code, |t, counted| *all.entry(t).or_insert(false) |= counted); }
    // The names of the keys are in `words.rs` itself.
    let own = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/words.rs")).unwrap();
    calls(own.split("#[cfg(test)]\nmod tests").next().unwrap().split("pub fn keys(").nth(1).unwrap(), |t, _| { all.insert(t, false); });
    // These are lists of their own, translated where they are shown.
    for c in crate::cmds::CMDS { all.insert(c.title.into(), false); }
    for p in crate::problem_list::Problem::ALL { let (a, b, c) = p.words(); for t in [a, b, c] { all.insert(t.into(), false); } }
    for s in crate::more::CHARS.split('|') { all.insert(s.chars().skip(2).collect(), false); }
    all
}
fn table(l: Lang) -> Map<String, Value> { serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("lang/{}.json", l.tag()))).unwrap()).unwrap() }
/// `{n}` and the like, in order.
fn places(t: &str) -> Vec<&str> { let mut v: Vec<_> = t.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect(); v.sort_unstable(); v.dedup(); v }
/// What is wrong in one language's texts.
fn faults(l: Lang, table: &Map<String, Value>, used: &BTreeMap<String, bool>) -> Vec<String> {
    let mut wrong = vec![];
    for (key, value) in table {
        let mut say = |what: &str| wrong.push(format!("{}: {key:?} {what}", l.tag()));
        let Some(counted) = used.get(key) else { say("isn't used anywhere"); continue };
        let forms: Vec<&str> = match value {
            Value::String(s) if !counted => vec![s],
            Value::Array(a) if *counted && a.len() == l.forms() => a.iter().filter_map(Value::as_str).collect(),
            _ => { say(&if *counted { format!("needs {} forms", l.forms()) } else { "needs one text".into() }); continue; }
        };
        if forms.is_empty() || forms.iter().any(|f| f.trim().is_empty()) { say("is empty"); }
        for f in forms {
            let (want, mut has) = (places(key), places(f));
            // "One word" may leave out the number.
            if *counted && !has.contains(&"n") { has.push("n"); has.sort_unstable(); }
            if want != has { say(&format!("has other places in {f:?}")); }
            if f.contains("||") { say("still has the hint"); }
        }
    }
    wrong
}

#[test]
fn translations_fit_what_is_used() {
    let used = used();
    assert!(used.len() > 1000, "only {} texts found", used.len());
    let mut wrong: Vec<String> = Lang::ALL.iter().flat_map(|l| faults(*l, &table(*l), &used)).collect();
    let english = table(Lang::En);
    wrong.extend(used.iter().filter(|(k, c)| **c && !english.contains_key(*k)).map(|k| format!("en: {:?} has no forms", k.0)));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
#[test]
fn nothing_is_left_in_english() {
    let used = used();
    let left: Vec<_> = Lang::ALL.iter().filter(|l| **l != Lang::En).flat_map(|l| { let t = table(*l); used.keys().filter(|k| !t.contains_key(*k)).map(|k| format!("{}: {k:?}", l.tag())).collect::<Vec<_>>() }).collect();
    assert!(left.is_empty(), "{} left\n{}", left.len(), left.join("\n"));
}
/// What is said or put on a button goes through `words`.
#[test]
fn nothing_is_said_past_it() {
    let mut wrong = vec![];
    for (name, code) in sources() {
        for call in [".say(\"", ".say(format!(\"", "Some((\"", "(\"&", "title: \"", "Err(\""] {
            for (at, _) in code.match_indices(call) {
                let text = &code[at + call.len()..].split('"').next().unwrap();
                if text.contains(' ') && text.starts_with(|c: char| c.is_ascii_uppercase()) { wrong.push(format!("{name}: {text}")); }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
#[test]
fn faults_are_seen() {
    let used: BTreeMap<String, bool> = [("Save {file}", false), ("{n} pages", true), ("Open", false)].map(|(k, c)| (k.to_string(), c)).into();
    let count = |l, s: &str| faults(l, &serde_json::from_str(s).unwrap(), &used).len();
    assert_eq!(count(Lang::De, r#"{ "Open": "Öffnen", "Save {file}": "{file} speichern", "{n} pages": ["Eine Seite", "{n} Seiten"] }"#), 0);
    assert_eq!(count(Lang::De, r#"{ "Open": "", "Save {file}": "{name} speichern", "{n} pages": ["{n} Seiten"], "Gone": "Weg" }"#), 4);
    assert_eq!(count(Lang::Ru, r#"{ "{n} pages": ["{n} a", "{n} b", "{n} c"] }"#) + count(Lang::Ja, r#"{ "{n} pages": ["{n} a"] }"#), 0);
}
/// Not a test: writes every text to a file, for whoever translates.
#[test]
#[ignore = "writes the list of texts"]
fn write_the_list() { std::fs::write(std::env::var_os("ZAKKI_TEXTS").unwrap(), serde_json::to_string_pretty(&used()).unwrap()).unwrap(); }
