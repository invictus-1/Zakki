//! What once went wrong and must not again: crashes, lost text, and things a stranger's file could do.
use crate::{app::*, code, doc::{Doc, Sel, Then, Why}, enc, lang::{self, LANGS}, notes, os, rich, shots, store};
use std::{fs, path::{Path, PathBuf}};

fn dir(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("zakki {name} {}", std::process::id())); fs::create_dir_all(&d).unwrap(); d }
fn add(a: &mut App, text: &str, l: usize) { let mut d = Doc::new(text); (d.lang, d.auto) = (l, false); a.add(d); }
fn id(d: &Doc) -> &'static str { LANGS[d.lang].id }

#[test]
fn long_lines_of_other_letters() {
    let mut a = shots::app(0, 1.0);
    for l in [lang::NOTE, lang::TEXT, lang::by_id("json"), lang::by_id("log"), lang::by_id("rust")] {
        add(&mut a, &format!("{}\nbelow\nand below", "あ".repeat(9000)), l);
        for p in [1002, 4002, 20_001, 26_997] { a.d().sels = vec![Sel::at(p)]; a.reveal(true); a.render(); a.d().back(false); a.d().enter(); a.render(); a.d().undo(true); a.d().undo(true); }
        a.copy_rich();
        a.d().sels = vec![Sel::at(a.doc().buf.len())];
        a.reveal(true);
        a.render();
        assert!(a.doc().buf.all().contains("and below"));
    }
}
#[test]
fn boxes_past_the_edge() {
    for wide in [300, 700, 1180] {
        let mut a = shots::app(1, 1.0);
        a.cv.resize(wide, 431);
        add(&mut a, &format!("({}word)\n", "word other ".repeat(340)).repeat(60), lang::by_id("sql"));
        for calm in [true, false] { a.calm = calm; for off in 0..24 { a.d().off = off as f32; a.d().sels = vec![Sel::new(1, 5)]; a.render(); a.d().sels = vec![Sel::at(1)]; a.render(); } }
    }
}
/// The place at the end of a wrapped row belongs to that row.
#[test]
fn up_and_down_in_a_paragraph() {
    let mut a = shots::app(0, 1.0);
    add(&mut a, &format!("first\n{}\nlast", "some words that go on ".repeat(30)), lang::NOTE);
    a.render();
    let (o, i) = (a.opts(), a.cur);
    let end = a.view.row_edge(&mut a.cv, &mut a.tabs[i].d, 10, true, &o);
    let mut s = Sel::at(end);
    let mut seen = vec![end];
    for _ in 0..3 { s = a.view.vertical(&mut a.cv, &mut a.tabs[i].d, s, 1, &o); seen.push(s.h); }
    assert!(seen.windows(2).all(|w| (50..140).contains(&(w[1] as i64 - w[0] as i64))), "one row each time: {seen:?}");
    for k in (0..3).rev() { s = a.view.vertical(&mut a.cv, &mut a.tabs[i].d, s, -1, &o); assert!((s.h as i64 - seen[k] as i64).abs() < 12, "{} {seen:?}", s.h); }
}
#[test]
fn text_files_look_like_notes() {
    let t = dir("txt");
    let f = |n: &str, s: &str| { let p = t.join(n); fs::write(&p, s).unwrap(); p };
    let long = "Things to remember for the trip, written as one long line that has to go on below because nobody wants to scroll sideways to read it. ";
    let note = f("trip.txt", &format!("Trip\n\n{}\n\n- call Aya\n- tickets: 2\n\n# this stays as it is, and so do **these**\n\n{long}", long.repeat(3)));
    let rust = f("old code.txt", "use std::fs;\n\nfn main() {\n    let mut n = 0;\n    n += 1;\n    println!(\"{n}\");\n}\n");
    let table = f("prices.txt", "Name      Price     Left\nTea       3         12\nRice      4         9\nMilk      1         0\n");
    let mut a = shots::app(0, 1.0);
    a.set.numbers = true;
    let look = |a: &mut App| { a.render(); a.render(); (a.doc().soft, a.view.gutter.w > 0) };
    a.open(&note);
    assert_eq!((look(&mut a), id(a.doc())), ((true, false), "text"));
    let w = a.view.area.w as f32;
    assert!(a.view.widest() < w && a.view.seen.len() > 5, "long lines go on below");
    let _ = fs::create_dir_all("shots");
    a.cv.png(Path::new("shots/txt-note.png"));
    // Typing and saving leave an ordinary text file, with every sign as it was.
    let was = fs::read_to_string(&note).unwrap();
    a.d().sels = vec![Sel::at(0)];
    a.write_in("My ");
    assert!(a.save(a.cur));
    assert_eq!(fs::read_to_string(&note).unwrap(), format!("My {was}"));
    a.open(&table);
    assert_eq!((look(&mut a), a.doc().txt), ((true, false), lang::Txt::Even));
    a.cv.png(Path::new("shots/txt-table.png"));
    a.open(&rust);
    assert_eq!((look(&mut a), id(a.doc()), a.told("txt", a.doc().id)), ((false, true), "rust", true));
    a.cv.png(Path::new("shots/txt-code.png"));
    // One file can be changed, and that is remembered.
    a.run("as-note");
    assert_eq!((look(&mut a), id(a.doc())), ((true, false), "text"));
    assert!(!a.doc().dirty());
    let s = crate::store::Set::read(&a.set.text());
    let mut b = App::new(1.0, s);
    b.cv.resize(1100, 700);
    b.open(&rust);
    assert_eq!((look(&mut b), id(b.doc())), ((true, false), "text"));
    b.run("as-note");
    assert_eq!((look(&mut b), id(b.doc())), ((false, true), "rust"));
    b.open(&note);
    look(&mut b);
    b.run("as-note");
    assert_eq!((look(&mut b), id(b.doc())), ((false, true), "text"));
    // Off: as it was before.
    let mut c = App::new(1.0, store::Set { soft: false, ..Default::default() });
    c.cv.resize(1100, 700);
    for p in [&note, &rust] { c.open(p); assert_eq!((look(&mut c), id(c.doc())), ((false, true), "text")); }
    // Other plain files, and text that is compared, keep their numbers.
    let mut d = App::new(1.0, Default::default());
    d.cv.resize(1100, 700);
    d.open(&f("strange.xyz", "some words\nand some more"));
    assert_eq!(look(&mut d), (false, true));
    d.open(&note);
    d.run("compare-saved");
    d.render();
    assert!(d.compare.is_none() || d.view.gutter.w > 0);
    fs::remove_dir_all(t).unwrap();
}
#[test]
fn saving_never_takes_the_wrong_file() {
    let t = dir("save");
    let p = t.join("a.txt");
    fs::write(&p, "one\n").unwrap();
    let mut a = App::new(1.0, Default::default());
    a.open(&p);
    // Nothing was typed here, so a newer file wins.
    fs::write(&p, "newer, and longer\n").unwrap();
    assert!(!a.save(a.cur));
    assert_eq!((fs::read_to_string(&p).unwrap().as_str(), a.doc().buf.all().as_str()), ("newer, and longer\n", "newer, and longer\n"));
    // Typed here as well: it asks.
    a.d().insert("mine ", Why::Type);
    fs::write(&p, "newer again, really\n").unwrap();
    assert!(!a.save(a.cur) && a.told("changed", a.doc().id));
    assert_eq!(fs::read_to_string(&p).unwrap(), "newer again, really\n");
    // Save as fails because of a letter: the button must not write to the old file.
    let q = t.join("b.txt");
    fs::write(&q, b"caf\xe9\r\n").unwrap();
    a.open(&q);
    a.d().insert("日本", Why::Type);
    let i = a.cur;
    a.save_to(i, t.join("c.txt"));
    assert_eq!(a.doc().path.as_deref(), Some(q.as_path()));
    let buttons: Vec<&str> = a.notices.iter().filter(|n| n.key == "save").flat_map(|n| n.buttons.iter().map(|b| b.1)).collect();
    assert_eq!(buttons, ["save-as-utf8"]);
    assert_eq!(fs::read(&q).unwrap(), b"caf\xe9\r\n");
    // To numbers while the file cannot be read: the text stays text.
    let r = t.join("gone.txt");
    fs::write(&r, "still here").unwrap();
    a.open(&r);
    fs::remove_file(&r).unwrap();
    a.run("hex");
    assert!(!a.doc().hex && !a.doc().locked && a.doc().buf.all() == "still here");
    fs::remove_dir_all(t).unwrap();
}
#[test]
fn a_big_file_with_two_names() {
    let t = dir("big");
    let (p, q) = (t.join("a.log"), t.join("b.log"));
    let text = "0123456789 some line of a log\r\n".repeat(2_300_000);
    fs::write(&p, &text).unwrap();
    fs::hard_link(&p, &q).unwrap();
    let mut d = store::open(&p, None).unwrap();
    assert!(d.buf.is_paged());
    for k in 0..2 { d.sels = vec![Sel::at(40_000_000)]; d.insert("new", Why::Type); assert!(store::save(&mut d, &p).is_ok(), "{k}"); }
    let now = fs::read_to_string(&q).unwrap();
    assert!(now.len() == text.len() + 6 && now[..40_000_000] == text[..40_000_000] && now[40_000_006..] == text[40_000_000..] && &now[40_000_000..40_000_006] == "newnew");
    // Another program changes it: what is here is no longer the truth, so it is not written.
    d.insert("x", Why::Type);
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(&p, text.replace('4', "5")).unwrap();
    assert!(store::save(&mut d, &p).is_err());
    assert!(fs::read_to_string(&p).unwrap().starts_with("0123556789"));
    drop(d);
    fs::remove_dir_all(t).unwrap();
}
#[test]
fn undo_in_files_keeps_what_came_later() {
    let t = dir("undo");
    let v: Vec<PathBuf> = ["a.txt", "b.txt", "c.txt"].iter().map(|n| { let p = t.join(n); fs::write(&p, "cat\n").unwrap(); p }).collect();
    let mut a = App::new(1.0, Default::default());
    for p in &v { fs::write(p, "dog\n").unwrap(); }
    a.every.undo = v.iter().map(|p| undoable(p.clone(), b"cat\n".to_vec())).collect();
    fs::write(&v[1], "dog, and more since\n").unwrap();
    a.open(&v[2]);
    a.d().insert("typed ", Why::Type);
    a.run("undo-files");
    assert_eq!(v.iter().map(|p| fs::read_to_string(p).unwrap()).collect::<Vec<_>>(), ["cat\n", "dog, and more since\n", "dog\n"]);
    assert_eq!(a.doc().buf.all(), "typed dog\n");
    fs::remove_dir_all(t).unwrap();
}
#[test]
fn bytes_come_back_as_they_were() {
    for b in [&b"\xff\xfe\x00\xd8\x41\x00"[..], b"\xff\xfea\0b", b"\xfe\xff\0a\xdc\0", b"\xef\xbb\xbfcaf\xe9 and more\r\n", b"\xef\xbb\xbfa\0\xff"] {
        let o = enc::read(b, None);
        let out: Vec<u8> = if o.hex { o.buf.all().lines().flat_map(enc::hex_bytes).collect() } else { o.enc.encode(&o.buf.all()).unwrap() };
        assert_eq!(out, b, "{b:x?}");
    }
    let old = enc::read(b"caf\xe9", None).enc;
    assert!(enc::outgrew(old, "café".as_bytes()) && !enc::outgrew(old, b"caf\xe9") && !enc::outgrew(old, b"cafe") && !enc::outgrew(enc::UTF8, "é".as_bytes()));
    let mut d = Doc::new("a\r\nb\r\nc");
    d.eol = enc::Eol::Crlf;
    d.set_eol(enc::Eol::Cr);
    d.undo(true);
    assert_eq!((d.eol, d.buf.all().as_str()), (enc::Eol::Crlf, "a\r\nb\r\nc"));
    assert_ne!(enc::eol_of(&format!("a\r{}\r\nb\r\n", "x".repeat(2 << 20))), enc::Eol::Cr);
}
#[test]
fn notes_stay_where_they_are() {
    let mut a = App::new(1.0, Default::default());
    // A how-to with commands in it is still a note, and so is a sentence that starts with "Select".
    for s in ["How to update\n\nFirst the list, then the rest.\nsudo apt update\nsudo apt upgrade\nIt takes a while.\nThen restart it.\n", "Select photos from the trip\nand print them\n", "Create table for the party\n"] {
        a.blank();
        a.write_in(&s[..s.len() - 1]);
        a.d().enter();
        a.keep(false);
        let p = a.doc().path.clone().unwrap();
        a.detect();
        assert!(a.doc().is_note() && p.exists(), "{s}");
    }
    let p = os::notes().join("Work").join("Plan.md");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    assert_eq!(store::note_path("New name", Some(&p)), p.with_file_name("New name.md"));
    let s = notes::scan("```one line``` of code\n- [ ] call Aya @tomorrow");
    assert_eq!((s.tasks.len(), s.due.len()), (1, 1));
}
#[test]
fn nothing_of_a_stranger_runs_or_calls_home() {
    let t = dir("far");
    fs::write(t.join("a.rs"), "").unwrap();
    for s in [".///evil/share/a.rs:1", r".\\\evil\share\a.rs:1", "//evil/share/a.rs:1", r"\\evil\share\a.rs:1", "././//evil/a.rs:1"] { assert!(code::place(s, &t).is_none_or(|p| !p.1.to_string_lossy().replace('/', "\\").starts_with("\\\\")), "{s}"); }
    assert!(code::place("./a.rs:1", &t).is_some());
    let h = rich::note_html("![x](\\\\evil\\a.png)\n\n![y](http://evil/a.png)\n\n![z](//evil/a.png)\n\n![mine](pictures/a.png)\n\n![mine](C:\\a\\b.png)");
    assert!(!h.contains("evil") && h.matches("<img").count() == 2, "{h}");
    assert!(os::windows("explorer.exe").is_file() && os::windows("System32\\cmd.exe").is_file());
    // A locked note's words are not in the name of its tab.
    let mut d = Doc::new("my secret line\n");
    (d.lang, d.path, d.key) = (lang::NOTE, Some(os::notes().join("Diary.zlock")), crate::lock::new("x").map(std::sync::Arc::new));
    assert_eq!(App::name(&d), "Diary");
    fs::remove_dir_all(t).unwrap();
}
#[test]
fn tools_keep_values() {
    use crate::{sums::offered, tools};
    let x = tools::markup("<a><sep> </sep><name> b </name><c>\n  </c></a>", 2, false).unwrap();
    assert!(x.contains("<sep> </sep>") && x.contains("<name> b </name>") && x.contains("<c></c>"), "{x}");
    assert_eq!(tools::lines("sort-number", &["img-10", "img-9", "-3", "1,200", "40"], 4).unwrap(), ["-3", "img-9", "img-10", "40", "1,200"]);
    assert_eq!((tools::letters("sentence", "see example.com. then go").unwrap().as_str(), tools::letters("title", "cafe\u{301}s here").unwrap().as_str()), ("See example.com. Then go", "Cafe\u{301}s Here"));
    assert_eq!(code::sorted("n;v\r\n\"a\nb\";1.234,56\r\nc;999,00\r\n", b';', 1, false).0, "n;v\r\nc;999,00\r\n\"a\nb\";1.234,56\r\n");
    assert_eq!((offered("rent + 50 + 20 ="), offered("total - 5 + 3="), offered("- 3*4="), offered("cost 3*4="), offered(&format!("{}1=", "1+".repeat(220)))), (None, None, Some("12".into()), Some("12".into()), None));
    let mut d = Doc::new("x");
    d.apply(vec![(0..1, "y".into())], Then::End, Why::Other);
    assert_eq!(d.buf.all(), "y");
    assert_eq!(crate::day::typed("18.30", 600).map(|t| t.1), Some(18 * 60 + 30));
}
/// Holds a file so that nobody else can read it, as a virus scanner or a sync program does for a moment.
fn held(p: &Path) -> fs::File { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap() }
/// A tab from the last session, as the list of tabs brings it back.
fn asleep(d: &Doc, own: bool) -> Tab { let (d, own) = store::unpack(&store::pack(d, own)).unwrap(); Tab { d, asleep: Some(own) } }
fn quiet() -> store::Set { store::Set { look: false, git: false, spell: false, ..Default::default() } }

/// The file of a tab was away when the tab was first looked at, and is back now, just as it was.
#[test]
fn a_file_that_comes_back_is_not_emptied() {
    let t = dir("away");
    let p = t.join("plans.txt");
    fs::write(&p, "all of the plans").unwrap();
    let mut a = App::new(1.0, quiet());
    a.tabs.push(asleep(&store::open(&p, None).unwrap(), false));
    let i = a.tabs.len() - 1;
    fs::rename(&p, t.join("away.txt")).unwrap();
    a.show(i);
    assert!(a.told("gone", a.doc().id) && a.doc().buf.len() == 0);
    fs::rename(t.join("away.txt"), &p).unwrap();
    // Something was typed before anybody looked again: it asks, and the file stays.
    a.d().insert("x", Why::Type);
    assert!(!a.save(i) && a.told("changed", a.doc().id));
    assert_eq!(fs::read_to_string(&p).unwrap(), "all of the plans");
    a.d().undo(true);
    a.d().set_saved();
    // Nothing was typed: the text is there again.
    a.check(i);
    assert_eq!((a.doc().buf.all().as_str(), a.doc().gone), ("all of the plans", false));
    fs::remove_dir_all(t).unwrap();
}
/// "Can't be read" is never "isn't there": neither for a file, nor for the text kept for a tab.
#[test]
fn a_text_that_cannot_be_read_now_waits() {
    let t = dir("held");
    let p = t.join("plans.txt");
    fs::write(&p, "as it was saved").unwrap();
    let mut a = App::new(1.0, quiet());
    let mut d = store::open(&p, None).unwrap();
    d.insert("written and not saved, ", Why::Type);
    let (mine, id) = (d.buf.all(), d.id);
    assert!(store::keep(&d));
    a.tabs.push(asleep(&d, true));
    let i = a.tabs.len() - 1;
    let kept = os::home().join(format!("tabs/{id}.txt"));
    let lock = held(&kept);
    a.show(i);
    // It neither shows the file as if nothing had been written, nor takes anything typed, nor writes anything.
    assert!(a.told("unread", id) && a.doc().buf.len() == 0 && a.tabs[i].asleep == Some(true));
    a.d().insert("x", Why::Type);
    assert!(a.doc().buf.len() == 0 && !a.save(i));
    a.load(i, None);
    a.keep(true);
    assert!(a.listed().lines().any(|l| l.starts_with(&format!("tab\t{id}\t")) && store::unpack(&l[4..]).unwrap().1));
    drop(lock);
    a.run("wake");
    assert_eq!((a.doc().buf.all(), a.doc().dirty(), a.told("unread", id)), (mine.clone(), true, false));
    assert_eq!((fs::read_to_string(&p).unwrap().as_str(), fs::read_to_string(&kept).unwrap()), ("as it was saved", mine));
    // The same for the file of a tab.
    let q = t.join("held.txt");
    fs::write(&q, "in the file").unwrap();
    a.tabs.push(asleep(&store::open(&q, None).unwrap(), false));
    let k = a.tabs.len() - 1;
    let lock = held(&q);
    a.show(k);
    let id = a.doc().id;
    assert!(a.told("unread", id) && !a.told("gone", id) && !a.doc().gone);
    drop(lock);
    a.check(k);
    assert_eq!(a.doc().buf.all(), "in the file");
    fs::remove_dir_all(t).unwrap();
}
/// Of the closed tabs only some can come back. One whose text is in no file is never among those that go without a trace.
#[test]
fn closing_many_tabs_loses_no_text() {
    let t = dir("many");
    let mut a = App::new(1.0, quiet());
    let mut texts = vec![];
    for i in 0..33 { add(&mut a, &format!("Kitsune number {i}"), lang::TEXT); let id = a.doc().id; a.keep(false); texts.push((id, a.doc().buf.all())); }
    a.close_now(texts[0].0);
    // Thirty files that were closed later go first.
    for i in 0..31 { let p = t.join(format!("{i}.txt")); fs::write(&p, "in a file").unwrap(); a.open(&p); a.close_now(a.doc().id); }
    assert!(a.closed.iter().any(|c| c.1 == texts[0].0) && a.closed.len() == 30);
    for (id, _) in &texts[1..] { a.close_now(*id); }
    assert_eq!(a.closed.len(), 30);
    let drafts: Vec<String> = store::drafts().iter().filter_map(|d| store::draft_text(&d.1)).collect();
    let mut moved = 0;
    for (id, text) in &texts { if a.closed.iter().any(|c| c.1 == *id) { assert!(store::has_text(*id)); } else { assert!(drafts.contains(text), "{text} is lost"); moved += 1; } }
    assert_eq!(moved, 3);
    fs::remove_dir_all(t).unwrap();
}
/// Two tabs with one number would share one text. Many are made at once when Notepad++'s tabs come over.
#[test]
fn every_tab_has_a_number_of_its_own() {
    let v: std::collections::HashSet<u64> = (0..1000).map(|_| crate::doc::fresh_id()).collect();
    assert_eq!(v.len(), 1000);
}
/// The note changed elsewhere, and the text of this tab couldn't be kept either: it is tried again.
#[test]
fn a_text_that_was_not_kept_does_not_count_as_kept() {
    let p = os::notes().join(format!("Both {}.md", std::process::id()));
    fs::create_dir_all(os::notes()).unwrap();
    fs::write(&p, "# Both").unwrap();
    let mut a = App::new(1.0, quiet());
    a.open(&p);
    a.d().insert("mine ", Why::Type);
    fs::write(&p, "# Both, changed elsewhere").unwrap();
    // A folder in its place, so that nothing can be written there.
    let kept = os::home().join(format!("tabs/{}.txt", a.doc().id));
    fs::create_dir_all(&kept).unwrap();
    a.keep(false);
    assert!(a.doc().kept != a.doc().rev);
    fs::remove_dir(&kept).unwrap();
    a.keep(false);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "mine # Both");
}
