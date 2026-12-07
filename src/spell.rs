//! Spelling, with the checker that Windows has. A word is only wrong if no language of this PC knows it.
//! Words are looked up once, by a thread of its own, so typing never waits for it.
use crate::{app::{wake, Msg}, md, os};
use std::{cell::RefCell, collections::{HashMap, HashSet}, ops::Range, sync::{mpsc, OnceLock}, time::Duration};
use unicode_segmentation::UnicodeSegmentation;
use windows::Win32::{Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory}, System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IEnumString, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED}};
use windows_core::{HSTRING, PWSTR};

enum Job { Check(Vec<String>, mpsc::Sender<Msg>, isize), Suggest(String, mpsc::Sender<Vec<String>>), Learn(String) }
thread_local! { static KNOWN: RefCell<(HashMap<String, bool>, HashSet<String>)> = RefCell::default(); }

/// Whether a word is right. A new word is asked about, and counts as right until the answer comes.
pub fn right(w: &str) -> bool { KNOWN.with_borrow_mut(|(k, want)| match k.get(w) { Some(r) => *r, None => { if want.len() < 2000 { want.insert(w.into()); } true } }) }
/// Sends off the words that the last picture could not answer.
pub fn ask(send: &mpsc::Sender<Msg>, window: isize) {
    let v: Vec<String> = KNOWN.with_borrow_mut(|(k, want)| { if k.len() > 20_000 { k.clear(); } for w in want.iter() { k.insert(w.clone(), true); } want.drain().collect() });
    if !v.is_empty() { let _ = jobs().send(Job::Check(v, send.clone(), window)); }
}
pub fn learnt(v: Vec<(String, bool)>) { KNOWN.with_borrow_mut(|(k, _)| k.extend(v)); }
pub fn suggest(w: &str) -> Vec<String> { let (s, g) = mpsc::channel(); let _ = jobs().send(Job::Suggest(w.into(), s)); g.recv_timeout(Duration::from_millis(400)).unwrap_or_default() }
/// Puts a word in the dictionary of Windows, which other programs use too.
pub fn learn(w: &str) { KNOWN.with_borrow_mut(|(k, _)| { k.insert(w.into(), true); }); let _ = jobs().send(Job::Learn(w.into())); }

fn jobs() -> &'static mpsc::Sender<Job> {
    static S: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    S.get_or_init(|| { let (s, g) = mpsc::channel(); std::thread::spawn(move || work(g)); s })
}
fn work(get: mpsc::Receiver<Job>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let make = || -> windows_core::Result<Vec<ISpellChecker>> {
            let f: ISpellCheckerFactory = CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
            let mut v: Vec<ISpellChecker> = vec![];
            for l in os::languages() { let l = HSTRING::from(l); if f.IsSupported(&l).is_ok_and(|b| b.as_bool()) { v.extend(f.CreateSpellChecker(&l)); } }
            Ok(v)
        };
        let v = make().unwrap_or_default();
        let fine = |w: &str| v.is_empty() || v.iter().any(|c| c.Check(&HSTRING::from(w)).is_ok_and(|e| { let mut x = None; e.Next(&mut x).is_err() || x.is_none() }));
        for j in get {
            match j {
                Job::Check(w, s, h) => { let v: Vec<_> = w.into_iter().map(|w| { let r = fine(&w); (w, r) }).collect(); if v.iter().any(|w| !w.1) { let _ = s.send(Msg::Spelled(v)); wake(h)(); } }
                Job::Suggest(w, s) => { let mut o: Vec<String> = vec![]; for c in &v { if let Ok(e) = c.Suggest(&HSTRING::from(&w)) { o.extend(words(&e).into_iter().take(5)); } } o.dedup(); o.truncate(6); let _ = s.send(o); }
                Job::Learn(w) => if let Some(c) = v.first() { let _ = c.Add(&HSTRING::from(w)); },
            }
        }
    }
}
unsafe fn words(e: &IEnumString) -> Vec<String> {
    let mut v = vec![];
    loop {
        let (mut p, mut n) = ([PWSTR::null()], 0);
        let r = unsafe { e.Next(&mut p, Some(&mut n)) };
        if r.is_err() || n == 0 || p[0].is_null() || v.len() > 20 { return v; }
        unsafe { v.push(p[0].to_string().unwrap_or_default()); CoTaskMemFree(Some(p[0].0 as *const _)); }
    }
}
/// The words of a line of a note that people write to be read. Links, code, tags and names with digits are left out.
pub fn of(s: &str) -> Vec<Range<usize>> {
    let (k, n) = md::kind(s, 0);
    if matches!(k, md::Line::Rule | md::Line::Fence(_)) { return vec![]; }
    let skip: Vec<Range<usize>> = md::spans(s, n).iter().filter_map(|p| match p.style { md::Style::Code | md::Style::Link | md::Style::Tag => Some(p.a..p.d), md::Style::Url => Some(if p.d > p.c { p.c..p.d } else { p.a..p.d }), _ => None }).collect();
    s[n..].unicode_word_indices().map(|(i, w)| (n + i, w)).filter(|(i, w)| {
        let c = || w.chars();
        c().count() > 1 && c().count() < 40 && c().all(|c| c.is_alphabetic() && !matches!(c, '\u{e00}'..='\u{fff}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}') || matches!(c, '\'' | '’'))
            // All capitals, or capitals inside, are names.
            && !c().skip(1).any(|c| c.is_uppercase())
            && !s[..*i].ends_with(['@', '/', '\\', '.', '_', '-']) && !s[i + w.len()..].starts_with(['@', '/', '\\', '_']) && !skip.iter().any(|r| r.start < i + w.len() && *i < r.end)
    }).map(|(i, w)| i..i + w.len()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_words_are_checked() {
        let f = |s: &str| of(s).into_iter().map(|r| s[r].to_string()).collect::<Vec<_>>();
        assert_eq!(f("- [ ] Ask **Aya** about `teh` https://exmple.com [[Lptop]] #tga don't"), ["Ask", "Aya", "about", "don't"]);
        assert_eq!(f("# NASA iPhone x2 日本語 [wrd](http://a.bc) a.txt"), ["wrd"]);
    }
}
