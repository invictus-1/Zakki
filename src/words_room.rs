//! Whether every language has the room it needs: the real drawing of every page, with a list of the texts that were cut.
use crate::{app::*, doc::{Doc, Sel}, lang, problem_list::Problem, problems::Shown, shots, store::Set, trouble::{Keeper, Page}, update::Release, words::{self, Lang}};
use std::{collections::BTreeSet, path::PathBuf};

/// Goes through what a person can open, and hands over each picture with its name.
fn pages(theme: usize, (w, h): (i32, i32), mut each: impl FnMut(&str, &mut App)) {
    let mut a = shots::app(theme, 1.0);
    a.cv.resize(w, h);
    let mut each = |n: &str, a: &mut App| { a.render(); a.render(); each(n, a); };
    each("note", &mut a);
    for p in 0..6 { a.act(Act::Panel(p)); each(&format!("panel {p}"), &mut a); }
    a.act(Act::Panel(0));
    a.d().sels = vec![Sel::new(5, 30)];
    each("selected", &mut a);
    a.show(1);
    a.d().sels = vec![Sel::at(500)];
    each("code", &mut a);
    a.d().over = true;
    a.recording = true;
    each("status", &mut a);
    a.d().over = false;
    a.recording = false;
    for m in MENUS.into_iter().chain(["main", "tab", "sheet", "text-more", "stick", "page", "note"]) { a.menu(m, 300, 40); each(&format!("menu {m}"), &mut a); }
    a.act(Act::Away);
    a.show(2);
    for m in ["note", "text-more"] { a.menu(m, 300, 40); each(&format!("menu {m} in a note"), &mut a); }
    a.act(Act::Away);
    a.over = Over::Settings;
    a.notepad = true;
    a.menu_line = Some(crate::setup::Line::Hidden);
    a.problems = Some(problems());
    for c in 0..6 {
        a.act(Act::Chapter(c));
        a.rolls[2].top = 0;
        each(&format!("settings {c}"), &mut a);
        for _ in 0..12 { if a.rolls[2].top + a.rolls[2].r.h >= a.rolls[2].all { break; } a.rolls[2].top += a.rolls[2].r.h - 60; each(&format!("settings {c} further down"), &mut a); }
    }
    a.act(Act::Chapter(3));
    a.release = Some(Release::made_up());
    for u in [Up::Looking, Up::Newest, Up::Out, Up::Getting(40), Up::Ready(PathBuf::new())] { a.up = u; each("updates", &mut a); }
    a.act(Act::Away);
    (a.up, a.offer) = (Up::Out, true);
    each("offer", &mut a);
    (a.up, a.offer) = (Up::Idle, false);
    a.show(1);
    a.run("find");
    a.run("replace");
    for q in ["gap", "nothing like it", "e"] { a.fields[0].set(q); a.asked(); each("find", &mut a); }
    a.run("find-off");
    for c in ["everywhere", "regex", "commands", "theme", "speak", "lang", "enc", "eol", "tabs", "compare", "templates", "chars", "tab-color", "sets", "timeline"] { if crate::cmds::by(c).is_none() { continue; } a.run(c); each(c, &mut a); a.act(Act::Away); a.every.on = false; }
    a.every.on = false;
    a.show(0);
    for n in [&[0][..], &[0, 1]] { let ids: Vec<u64> = n.iter().map(|i| a.tabs[*i].d.id).collect(); a.over = Over::Ask { ids: ids.clone(), lost: ids, quit: n.len() > 1 }; each("ask", &mut a); }
    a.over = Over::None;
    for sticky in [false, true] {
        let mut q = App::new(1.5, Set { theme, ..Set::default() });
        q.quick = true;
        if sticky { q.stick = Some(crate::stick::Stick { file: "x".into(), path: "x".into(), rect: None, hue: 1, top: true }); }
        q.cv.resize(540, 372);
        let mut d = Doc::new("Lamp: warm white, E27\n\n- [ ] ask Aya");
        d.lang = lang::NOTE;
        q.add(d);
        each(if sticky { "sticky note" } else { "quick note" }, &mut q);
    }
}
fn problems() -> Page {
    let list: Vec<Shown> = [(Problem::Save, "Windows error 112", 3), (Problem::ClosedUnexpectedly, "", 1)].into_iter().map(|(p, detail, times)| { let (place, what, fix) = p.words(); Shown { when: "2026-12-12 16:40".into(), version: "1.0.0".into(), place, what, fix, code: p as u16, detail: detail.into(), spot: "store.rs 88".into(), times } }).collect();
    Page { keeper: Keeper::Here, on: true, list, report: "Zakki".into() }
}
/// What was cut on any page: the page, the text, how wide it is and how much room there was.
fn cut(l: Lang, theme: usize, size: (i32, i32)) -> Vec<(String, String, i32, i32)> {
    words::set(l);
    let mut v = vec![];
    pages(theme, size, |n, a| for (s, need, room) in a.cv.cut.drain(..) { if !v.iter().any(|x: &(String, String, i32, i32)| x.0 == n && x.1 == s) { v.push((n.to_string(), s, need, room)); } });
    words::set(Lang::En);
    v
}
/// Names of files and what stands in them are cut in English too. Only what a language makes too long counts.
#[test]
fn every_language_has_room() {
    // The widest letters and the usual ones, also in a window that is not large.
    let all: Vec<String> = [(0, (1100, 700)), (7, (1100, 700)), (0, (800, 560))].into_iter().flat_map(|(theme, size)| {
        let english: BTreeSet<String> = cut(Lang::En, theme, size).into_iter().map(|c| c.1).collect();
        let one = |l: Lang| cut(l, theme, size).into_iter().filter(|c| !english.contains(&c.1)).map(|(page, s, need, room)| format!("{} theme {theme} at {}, {page}: {s:?} needs {need}, has {room}", l.tag(), size.0)).collect::<Vec<_>>();
        std::thread::scope(|t| { let v: Vec<_> = Lang::ALL.into_iter().skip(1).chain([Lang::Long]).map(|l| t.spawn(move || one(l))).collect(); v.into_iter().flat_map(|h| h.join().unwrap()).collect::<Vec<_>>() })
    }).collect();
    if let Some(f) = std::env::var_os("ZAKKI_ROOM") { std::fs::write(f, all.join("\n")).unwrap(); }
    assert!(all.is_empty(), "{} texts are cut\n{}", all.len(), all.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}
/// The pages draw in each language, with its own words and nothing of the English left on them.
#[test]
fn the_window_draws_in_each_language() {
    for l in Lang::ALL {
        words::set(l);
        let mut a = shots::app(0, 1.0);
        a.over = Over::Settings;
        a.act(Act::Chapter(2));
        a.render();
        let names = |a: &App| -> Vec<String> { a.describe().unwrap().nodes.iter().map(|n| n.name.clone()).collect() };
        let v = names(&a);
        assert!(v.iter().any(|n| n == words::tr("Bring back every tab")) && v.iter().any(|n| n == words::tr("Settings")), "{l:?} {v:?}");
        assert!(l == Lang::En || !v.iter().any(|n| n == "Bring back every tab" || n == "Settings"), "{l:?} {v:?}");
        a.act(Act::Away);
        a.menu("File", 300, 40);
        a.render();
        let v = names(&a);
        assert!(["File", "Save", "New note"].iter().filter(|s| v.iter().any(|n| n == *s)).count() == if l == Lang::En { 3 } else { 0 }, "{l:?} {v:?}");
    }
    words::set(Lang::En);
}
/// The choice is kept, and one that Zakki doesn't know is the same as none.
#[test]
fn the_language_is_kept() {
    for l in Lang::ALL.into_iter().map(Some).chain([None]) { assert_eq!(Set::read(&Set { lang: l, ..Set::default() }.text()).lang, l); }
    for s in ["lang=xx\n", "lang=\n", "lang=pt-BR\n", "lang=\u{fffd}\u{1}\n", ""] { assert_eq!(Set::read(s).lang, None, "{s:?}"); }
}
