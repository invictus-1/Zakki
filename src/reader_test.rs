//! What screen readers are told: the settings with their headings, explanations and choices, and which button does what.
use crate::{access::{Node, Role, Tree}, app::*, shots, theme, words::{self, tr, Lang}};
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
