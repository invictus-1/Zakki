//! What screen readers are told: the settings with their headings, explanations and choices, and which button does what.
use crate::{access::{Ask, Node, Role, Said, Tree}, app::*, doc::{Doc, Sel}, read::{Page, Rows, Unit}, shots, theme, words::{self, tr, Lang}};
use std::collections::HashMap;

fn settings(chapter: u8) -> App {
    let mut a = shots::app(0, 1.0);
    a.over = Over::Settings;
    a.act(Act::Chapter(chapter));
    a.render();
    a
}
fn told(a: &App) -> Tree { a.describe().unwrap() }
fn named<'a>(t: &'a Tree, s: &str) -> &'a Node { t.nodes.iter().find(|n| n.name == s).unwrap_or_else(|| panic!("nothing is called {s:?}: {:?}", t.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())) }

/// Two buttons called "Bigger" say nothing about what gets bigger.
#[test]
fn no_two_buttons_in_settings_are_called_alike() {
    for l in [Lang::En, Lang::De, Lang::Ja] {
        words::set(l);
        for c in 0..5 {
            let t = told(&settings(c));
            let mut n: HashMap<&str, usize> = HashMap::new();
            for b in t.nodes.iter().filter(|n| matches!(n.role, Role::Button | Role::Switch)) { *n.entry(&b.name).or_default() += 1; }
            let twice: Vec<_> = n.iter().filter(|n| *n.1 > 1 && *n.0 != tr("Back to the usual keys")).collect();
            assert!(twice.is_empty(), "{l:?}, page {c}: {twice:?}");
        }
    }
    words::set(Lang::En);
    let mut a = settings(0);
    let t = told(&a);
    let b = named(&t, "Size of code: Bigger");
    assert!(b.press && b.role == Role::Button);
    // It also says how big it is now, and that goes along.
    let was: f32 = b.help.parse().unwrap();
    a.act(Act::Size(false, 1));
    a.render();
    assert_eq!(named(&told(&a), "Size of code: Bigger").help.parse::<f32>().unwrap(), was + 1.0);
    named(&t, "Size of text in notes: Smaller");
    named(&t, "Language: Change");
    assert!(t.nodes.iter().any(|n| n.name.starts_with("Your own theme: ")));
    // What the mouse shows stays short.
    let r = named(&t, "Size of code: Bigger").r;
    a.hover = (r.x + 3, r.y + 3);
    a.render();
    assert!(!a.tips.iter().any(|t| t.1.contains(": ")), "{:?}", a.tips);
}
/// A page begins with its heading, and every explanation that is drawn is told.
#[test]
fn headings_and_explanations_are_told() {
    for (c, title) in ["Appearance", "Typing", "Windows", "Updates", "Keys", "Problems"].into_iter().enumerate() {
        let t = told(&settings(c as u8));
        let h: Vec<_> = t.nodes.iter().filter(|n| n.role == Role::Heading).map(|n| n.name.as_str()).collect();
        assert_eq!(h, [title]);
        assert!(t.nodes.iter().any(|n| n.role == Role::Text) || c == 1, "{title}");
    }
    let text = |c: u8, s: &str| { let t = told(&settings(c)); assert_eq!(named(&t, s).role, Role::Text, "{s}"); };
    text(0, "Your own theme");
    text(0, "A few colours in a text file. They change as you type.");
    text(0, "Note paper");
    text(2, "Windows lets only you choose this, in its own settings.");
    text(2, "Backup of your notes");
    text(3, "Not checked yet");
    text(4, "Click a command, then press its new keys. Backspace leaves it without any.");
    // The words come before their button.
    let t = told(&settings(2));
    let at = |s: &str| t.nodes.iter().position(|n| n.name == s).unwrap();
    assert!(at("Your notes") < at("Your notes: Move them"));
    // Scrolled out of sight, they say so.
    let mut a = settings(0);
    a.rolls[2].top = 0;
    a.render();
    let t = told(&a);
    let (first, last) = (named(&t, "Appearance").r, named(&t, "Size of code").r);
    assert!(first.h > 0 && last.h <= 0, "{first:?} {last:?}");
}
/// Themes, papers and sets of keys: choices of a group, of which one is chosen. Tabs are only the pages.
#[test]
fn choices_are_told_as_choices() {
    let group = |t: &Tree, name: &str| -> Vec<(String, bool, i32)> {
        let g = t.nodes.iter().position(|n| n.role == Role::Group && n.name == name).unwrap_or_else(|| panic!("no group {name}"));
        t.nodes[g].kids.iter().map(|k| { let n = &t.nodes[*k]; assert!(n.role == Role::Choice && n.press && n.up == g && n.place.1 == t.nodes[g].kids.len() as i32); (n.name.clone(), n.chosen.unwrap(), n.place.0) }).collect()
    };
    let mut a = settings(0);
    let t = told(&a);
    let v = group(&t, "Change the theme");
    assert_eq!(v.len(), theme::count());
    assert_eq!(v.iter().filter(|c| c.1).count(), 1);
    assert_eq!(v.iter().map(|c| c.2).collect::<Vec<_>>(), (1..=v.len() as i32).collect::<Vec<_>>());
    assert_eq!(t.nodes.iter().filter(|n| n.role == Role::Tab).count(), 6, "only the pages are tabs");
    a.act(Act::Paper(1));
    a.render();
    assert_eq!(group(&told(&a), "Note paper").iter().map(|c| c.1).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(group(&told(&settings(4)), "Keys like").len(), 2);
    // The Tab key still finds the chosen one's place in the tree.
    a.ring = Some(Act::Paper(1));
    let t = told(&a);
    assert_eq!(t.nodes[t.focus].name, "Ruled");
}
/// A switch that can't be used now is told, as one that can't be used.
#[test]
fn a_switch_that_cannot_be_used_is_told() {
    let mut a = settings(3);
    a.set.look = false;
    a.render();
    let t = told(&a);
    let n = named(&t, "Install updates by itself");
    assert!(n.dead && n.on == Some(false) && !a.hits.iter().any(|h| h.1 == Act::Set("by_itself")));
}

// ---- reading the page bit by bit ----

/// No window to ask: a row is a whole line.
const NO: Rows<'static> = &|_| None;
fn page(s: &str) -> Page { Page::new(&Doc::new(s)).unwrap() }
/// Every stretch that steps of this size make, from the start to the end.
fn all(p: &Page, u: Unit) -> Vec<String> {
    let mut r = p.whole(u, 0, NO);
    let mut v = vec![p.text(r.clone(), -1)];
    loop { let (q, n) = p.moved(u, r.clone(), 1, NO); if n == 0 { break; } r = q; v.push(p.text(r.clone(), -1)); }
    // Back the same way. Behind the last line ending the stretch is empty, so it is made whole after each step, as screen readers do.
    let mut w = vec![p.text(r.clone(), -1)];
    loop { let (q, n) = p.moved(u, r.clone(), -1, NO); if n == 0 { break; } r = p.whole(u, q.start, NO); w.push(p.text(r.clone(), -1)); }
    w.reverse();
    assert_eq!(v, w, "{u:?} forwards and backwards");
    v
}
#[test]
fn a_page_is_read_by_letter_word_and_line() {
    let p = page("Milk, e\u{301}clair 👩‍👩‍👧\r\n\r\n  - two\n");
    assert_eq!(all(&p, Unit::Letter), ["M", "i", "l", "k", ",", " ", "e\u{301}", "c", "l", "a", "i", "r", " ", "👩‍👩‍👧", "\r\n", "\r\n", " ", " ", "-", " ", "t", "w", "o", "\n", ""]);
    assert_eq!(all(&p, Unit::Word), ["Milk", ", ", "e\u{301}clair ", "👩‍👩‍👧", "\r\n", "\r\n", "  ", "- ", "two", "\n", ""]);
    assert_eq!(all(&p, Unit::Line), ["Milk, e\u{301}clair 👩‍👩‍👧\r\n", "\r\n", "  - two\n", ""]);
    assert_eq!(all(&p, Unit::Row), all(&p, Unit::Line));
    assert_eq!(all(&p, Unit::All).len(), 1);
    // Without a last line ending there is nothing behind the last letter.
    assert_eq!(all(&page("ab"), Unit::Letter), ["a", "b"]);
    assert_eq!(all(&page(""), Unit::Letter), [""]);
    // From the middle: the whole one around it, and its neighbours.
    let p = page("one two three\nfour");
    let at = |u, i| p.text(p.whole(u, i, NO), -1);
    assert_eq!((at(Unit::Word, 5), at(Unit::Word, 4), at(Unit::Word, 7), at(Unit::Letter, 13), at(Unit::Line, 15)), ("two ".into(), "two ".into(), "two ".into(), "\n".into(), "four".into()));
    assert_eq!(p.text(p.moved(Unit::Word, 5..6, 1, NO).0, -1), "three");
    // An empty stretch, such as the caret, stays one, and may stand at the very end.
    assert_eq!(p.moved(Unit::Letter, 0..0, 99, NO), (18..18, 18));
    assert_eq!(p.moved(Unit::Line, 18..18, -9, NO), (0..0, -2));
}
#[test]
fn one_end_of_a_stretch_moves_alone() {
    let p = page("one two three\nfour");
    assert_eq!(p.end_moved(Unit::Word, 0..0, true, 2, NO), (0..8, 2));
    assert_eq!(p.end_moved(Unit::Letter, 4..8, false, -2, NO), (2..8, -2));
    assert_eq!(p.end_moved(Unit::Line, 4..8, false, 1, NO), (14..14, 1));
    assert_eq!(p.end_moved(Unit::Word, 4..8, true, -2, NO), (0..0, -2));
    assert_eq!(p.end_moved(Unit::Line, 4..8, true, 9, NO), (4..18, 2));
    // Windows counts an emoji as two, and half of one is nothing.
    let p = page("a👍b");
    assert_eq!((p.text(0..6, 2), p.text(0..6, 3), p.text(0..6, 0), p.text(0..6, -1)), ("a".into(), "a👍".into(), String::new(), "a👍b".into()));
    // A stretch from before an edit never cuts a character, and never reaches past the end.
    assert_eq!((p.fit(2..99), p.fit(50..60)), (1..6, 6..6));
}
#[test]
fn words_are_found_on_the_page() {
    let p = page("Äpfel, äpfel und ÄPFEL");
    let f = |back, any| p.find(0..p.len(), "äpfel", back, any).map(|r| p.text(r.start..p.len(), -1));
    assert_eq!((f(false, false), f(true, false)), (Some("äpfel und ÄPFEL".into()), Some("äpfel und ÄPFEL".into())));
    assert_eq!((f(false, true), f(true, true)), (Some("Äpfel, äpfel und ÄPFEL".into()), Some("ÄPFEL".into())));
    assert_eq!((p.find(0..5, "und", false, true), p.find(0..5, "", false, true)), (None, None));
}
/// Rows are the ones on screen, and boxes lie where the words are drawn.
#[test]
fn rows_are_as_on_screen() {
    let mut a = shots::app(0, 1.0);
    a.set.wrap = true;
    for hebrew in [false, true] {
        let s = format!("{}\nend", if hebrew { "שלום עולם " } else { "some words " }.repeat(80));
        a.blank();
        a.d().insert(&s, crate::doc::Why::Other);
        a.render();
        let (doc, len) = (a.doc().id, a.doc().buf.len());
        let mut row = |p| match a.page_says(doc, Ask::Row(p)) { Some(Said::Text(r)) => r, x => panic!("{x:?}") };
        let (mut p, mut v) = (0, vec![]);
        while p < len { let r = row(p); assert!(r.start == p && r.end > p, "{r:?} at {p}"); for q in [r.start + 2, r.end - 1] { assert_eq!(row(q), r, "{q}"); } p = r.end; v.push(r); }
        assert!(v.len() > 3, "{v:?}");
        assert_eq!(v.last().unwrap().len(), 3);
        // The page steps along those rows, there and back.
        let t = told(&a);
        let pg = t.nodes[t.focus].page.clone().unwrap();
        let w = v.clone();
        let rows = move |p: usize| w.iter().find(|r| r.contains(&p)).cloned();
        assert_eq!(pg.moved(Unit::Row, v[0].clone(), 2, &rows), (v[2].clone(), 2));
        assert_eq!(pg.moved(Unit::Row, v[2].clone(), -2, &rows), (v[0].clone(), -2));
        // Each row has its own height, and a point in it leads back to it.
        let mut last = 0;
        for r in &v {
            let Some(Said::Boxes(b)) = a.page_says(doc, Ask::Boxes(r.clone())) else { panic!() };
            assert!(!b.is_empty() && b[0].y >= last && b.iter().all(|x| x.y == b[0].y), "{b:?}");
            last = b[0].bottom() - 2;
            let Some(Said::Text(q)) = a.page_says(doc, Ask::Point(b[0].x + b[0].w / 2, b[0].y + b[0].h / 2)) else { panic!() };
            assert!(r.contains(&q.start) || q.start == r.end, "{q:?} in {r:?}");
        }
        assert_eq!(a.page_says(doc, Ask::Seen), Some(Said::Text(0..len)));
    }
    // Another page than the one that was asked about says nothing.
    assert_eq!(a.page_says(1, Ask::Row(0)), None);
    // Looking further down moves neither the caret nor the text.
    a.blank();
    a.d().insert(&"line\n".repeat(500), crate::doc::Why::Other);
    a.d().sels = vec![Sel::at(0)];
    a.d().top = 0;
    a.render();
    let (doc, rev) = (a.doc().id, a.doc().rev);
    a.page_says(doc, Ask::Show(1000));
    a.render();
    assert!(a.doc().top > 100 && a.doc().main() == Sel::at(0) && a.doc().rev == rev);
}
/// A locked note says nothing while it is locked, not by any question.
#[test]
fn a_locked_note_gives_no_text() {
    let mut a = shots::app(0, 1.0);
    a.blank();
    a.d().insert("The secret place", crate::doc::Why::Other);
    a.render();
    let t = told(&a);
    let p = t.nodes[t.focus].page.clone().unwrap();
    assert_eq!((p.text(0..p.len(), -1), p.at), ("The secret place".into(), (16, 16)));
    assert_eq!(format!("{p:?}"), "a page", "never the words, a report could show them");
    assert!(t.quiet, "the screen reader reads the line by itself");
    let doc = a.doc().id;
    a.d().shut = true;
    assert!(told(&a).nodes.iter().all(|n| n.page.is_none()));
    for q in [Ask::Row(0), Ask::Point(300, 100), Ask::Boxes(0..5), Ask::Seen, Ask::Show(0)] { assert_eq!(a.page_says(doc, q), None); }
}
/// A reader that reads on takes the caret along. The text stays as it is.
#[test]
fn the_caret_goes_along_with_the_reading() {
    let mut a = shots::app(0, 1.0);
    a.blank();
    a.d().insert(&"line\n".repeat(500), crate::doc::Why::Other);
    a.render();
    let (doc, rev) = (a.doc().id, a.doc().rev);
    assert_eq!(a.page_says(doc, Ask::Select(1000..1000)), Some(Said::Text(1000..1000)));
    a.render();
    assert_eq!((a.doc().main(), a.doc().rev), (Sel::at(1000), rev));
    assert!(a.view.seen.iter().any(|s| s.start == 1000), "it is in sight");
    a.page_says(doc, Ask::Select(5..9_999_999));
    assert_eq!((a.doc().main().a, a.doc().main().h), (5, a.doc().buf.len()));
}
/// In the list of commands the keyboard is in the field, and the row that Enter takes is read. A password is never told.
#[test]
fn the_list_of_commands_and_passwords() {
    let mut a = shots::app(0, 1.0);
    a.pal(Pal::Go, ">");
    a.render();
    let t = told(&a);
    assert_eq!((t.nodes[t.focus].role, t.nodes[t.focus].secret), (Role::Edit, false));
    let first = t.news.clone();
    assert!(first.contains("1/") && !t.quiet, "{first}");
    a.key(0x28, false, false, false);
    a.render();
    assert!(told(&a).news.contains("2/"));
    for c in "sort".chars() { a.typed(c); }
    a.render();
    assert!(told(&a).news.to_lowercase().contains("sort"), "{}", told(&a).news);
    a.pal(Pal::Unlock, "");
    a.render();
    let t = told(&a);
    assert!(t.nodes[t.focus].secret && t.nodes[t.focus].name == "The password of this note", "{:?}", t.nodes[t.focus]);
    assert!(t.news.contains("Type the password"));
    for c in "fox7hill".chars() { a.typed(c); }
    a.render();
    assert!(!format!("{:?}", told(&a)).contains("fox"));
}
/// A bar above the page is read once, and a locked note says that it is locked.
#[test]
fn bars_and_locked_notes_are_told() {
    let mut a = shots::app(0, 1.0);
    a.blank();
    a.tell("gone", a.doc().id, true, "The file is gone", &[]);
    a.d().shut = true;
    a.render();
    let t = told(&a);
    assert_eq!(t.bars.iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), ["The file is gone"]);
    assert_eq!(t.nodes.iter().find(|n| n.id == crate::access::id(Act::Page)).unwrap().help, "Locked");
}
/// The settings open on the page they show.
#[test]
fn the_settings_open_on_their_page() {
    let mut a = shots::app(0, 1.0);
    a.over = Over::Settings;
    a.render();
    let t = told(&a);
    assert_eq!((t.nodes[t.focus].role, t.nodes[t.focus].name.as_str(), t.nodes[t.focus].chosen), (Role::Tab, "Appearance", Some(true)));
}
