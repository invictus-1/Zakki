//! Pictures of the real drawing in every theme, with invented text, for checking by eye: cargo test --release shots -- --ignored
use crate::{app::*, doc::{Doc, Sel}, lang, problem_list::Problem, problems::Shown, store::{Note, Set}, trouble::{Keeper, Page}, THEMES};
use std::{path::{Path, PathBuf}, time::{Duration, Instant, SystemTime}};

const NOTE: &str = "# Weekend\n\nRain on Saturday, so ==the desk gets sorted==. Walk to the river on Sunday if it clears.\n\n- [x] Order the keyboard switches\n- [ ] Ask Aya about the lamp\n- [ ] Back up the old laptop, see [[Laptop]]\n\n## Ideas\n\nA timer that only counts time spent *away from the screen*. #ideas\nMore at https://example.com and in **bold words**, ***or both***, ~~or gone~~. 日本語もきれいに。\n\n```rust\nlet away = now - last_key;\nif away > 300 { pause(); }\n```\n\n> Plain files, forever.\n\n1. Tea\n2. `code` inside a line\n";
const TRIP: &str = "# Kyoto in March\n\nFour days, two of them slow. #travel #travel/japan\n\n| Day | Where | Cost |\n| --- | --- | ---: |\n| Friday | Train, then ==the river== | 14,200 |\n| Saturday | 嵐山 and the bamboo | 3,100 |\n| Sunday | Nothing **at all** | 0 |\n\n- [ ] Book the night train @12 march 9:00\n- [ ] Ask Aya about the lamp\n\n![A map](PIC)\n\nBring the old camera.\n";
const CODE: &str = "use std::time::{Duration, Instant};\n\n/// Counts only the time spent away from the keys.\npub struct Timer {\n    last_key: Instant,\n    away: Duration,\n}\n\nimpl Timer {\n    pub fn new() -> Self {\n        Timer { last_key: Instant::now(), away: Duration::ZERO }\n    }\n\n    // Short pauses are thinking, not a break.\n    pub fn key(&mut self) {\n        let gap = self.last_key.elapsed();\n        if gap > Duration::from_secs(300) {\n            self.away += gap;\n            println!(\"away for {} min\", gap.as_secs() / 60);\n        }\n        self.last_key = Instant::now();\n    }\n}\n";
pub fn app(theme: usize, scale: f32) -> App {
    let mut a = App::new(scale, Set { theme, ..Set::default() });
    a.cv.resize((1100.0 * scale) as i32, (700.0 * scale) as i32);
    let mut add = |text: &str, name: &str, l: &str| { let mut d = Doc::new(text); (d.lang, d.auto) = (lang::by_id(l), false); if !name.is_empty() { d.path = Some(PathBuf::from(format!("C:\\code\\away\\src\\{name}"))); } d.set_saved(); a.add(d); };
    add("{\n    \"pause_after\": 300,\n    \"sound\": \"bell\"\n}", "settings.json", "json");
    add(CODE, "timer.rs", "rust");
    add(NOTE, "", "note");
    let ago = |h: u64| SystemTime::now() - Duration::from_secs(h * 3600);
    a.notes = [("Weekend", "Rain on Saturday, so the desk gets sorted", 0), ("Laptop", "Photos from 2019", 3), ("Inbox", "Lamp: warm white, E27", 26), ("Reading list", "The Pencil, by Petroski", 90)].map(|(t, l, h)| Note { path: format!("C:\\n\\{t}.md").into(), title: t.into(), line: l.into(), when: ago(h), scan: Default::default() }).to_vec();
    a.lit = true;
    a
}
/// A made-up list of problems. The report has the shape of the real one.
fn wrong(keeper: Keeper, some: bool) -> Page {
    let list: Vec<Shown> = [(Problem::Save, "2026-12-12 16:40", "Windows error 112", "store.rs 88", 3), (Problem::Reach, "2026-12-11 09:05", "", "update.rs 61", 1), (Problem::ClosedUnexpectedly, "2026-12-09 22:17", "", "main.rs 500", 1)].into_iter().filter(|_| some).map(|(p, when, detail, spot, times)| { let (place, what, fix) = p.words(); Shown { when: when.into(), version: "1.11.0".into(), place, what, fix, code: p as u16, detail: detail.into(), spot: spot.into(), times } }).collect();
    let mut report = String::from("Zakki 1.11.0, Windows 10.0.26200\n");
    for e in &list { report += &format!("\n{}  Zakki {}\n{}: {}\ncode {}, {}{}{}\n", e.when, e.version, e.place, e.what, e.code, if e.detail.is_empty() { String::new() } else { format!("{}, ", e.detail) }, e.spot, if e.times > 1 { format!(", {} times", e.times) } else { String::new() }); }
    Page { keeper, on: true, list, report }
}
/// The page of problems alone, in every state and in the smallest window.
#[test]
#[ignore]
fn problem_pages() {
    let dir = std::env::var_os("ZAKKI_SHOTS").map_or("shots".into(), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..THEMES.len() {
        for (n, w, h, scale, top, keeper, some, said) in [("list", 1100, 700, 1.0, 0, Keeper::Here, true, ""), ("report", 1100, 700, 1.0, 9999, Keeper::Here, true, "problems-said"), ("small", 420, 260, 1.0, 0, Keeper::Here, true, ""), ("small-end", 420, 260, 1.0, 9999, Keeper::Here, true, ""), ("stuck", 630, 450, 1.5, 120, Keeper::Here, true, "problems-clear"), ("none", 1100, 700, 1.0, 0, Keeper::Here, false, ""), ("another", 1100, 700, 1.0, 0, Keeper::Another, true, ""), ("administrator", 1100, 700, 1.0, 0, Keeper::Administrator, true, "")] {
            if i > 1 && n != "list" { continue; }
            let mut a = app(i, scale);
            a.cv.resize(w, h);
            a.run("problems");
            match said { "" => {} "problems-clear" => a.run(said), _ => a.say("Copied. Paste it wherever you ask for help.") }
            a.problems = Some(wrong(keeper, some));
            a.render();
            a.rolls[2].top = top;
            a.render();
            a.cv.png(&dir.join(format!("problems-{n}-{}.png", THEMES[i].id)));
        }
    }
}
#[test]
fn the_page_of_problems() {
    let mut a = app(0, 1.0);
    a.cv.resize(420, 260);
    a.active = true;
    a.run("problems");
    a.render();
    assert!(a.chapter == 5 && a.problems.as_ref().is_some_and(|p| p.keeper == Keeper::Nobody) && !a.hits.iter().any(|h| matches!(h.1, Act::Set(_) | Act::Do("problems-copy" | "problems-clear"))), "this test keeps no list");
    for k in [Keeper::Another, Keeper::Administrator] { a.problems = Some(wrong(k, true)); a.render(); assert!(!a.hits.iter().any(|h| matches!(h.1, Act::Set(_) | Act::Do("problems-copy" | "problems-clear")))); }
    // Once read, it is not read again for every picture. Tab reaches each control and brings it into sight, both ways.
    a.problems = Some(wrong(Keeper::Here, true));
    a.render();
    for back in [false, true] {
        for want in [Act::Set("problems"), Act::Do("problems-copy"), Act::Do("problems-clear")] {
            a.ring = None;
            let mut n = 0;
            while a.ring.as_ref() != Some(&want) { a.key(9, false, back, false); a.render(); n += 1; assert!(n < 30, "{want:?}"); }
            let (r, s) = (a.hits.iter().find(|h| h.1 == want).unwrap().0, a.rolls[2].r);
            assert!(r.h >= 30 && r.y >= s.y && r.bottom() <= s.bottom(), "{want:?} {r:?} in {s:?}");
        }
    }
    assert_eq!(a.problems.as_ref().map(|p| p.list.len()), Some(3));
    // Screen readers get every word, also what is scrolled away, and the report as it is copied.
    let t = a.describe().unwrap();
    let report = wrong(Keeper::Here, true).report;
    for e in &wrong(Keeper::Here, true).list { assert!(t.nodes.iter().any(|n| [e.place, e.what, e.fix, &e.when].iter().all(|s| n.name.contains(s)))); }
    assert!(t.nodes.iter().any(|n| n.name == report) && t.nodes.iter().any(|n| n.name == "Write down problems" && n.on == Some(true)));
    assert_eq!(t.nodes[t.focus].name, "Delete all");
    for _ in 0..30 { a.key(0x21, false, false, false); }
    assert_eq!(a.rolls[2].top, 0);
    a.key(0x22, false, false, false);
    assert!(a.rolls[2].top > 0);
    // What didn't work says so. Nobody keeps a list here, so nothing does.
    for x in [Act::Do("problems-clear"), Act::Set("problems")] { a.problems = Some(wrong(Keeper::Here, true)); a.said = None; a.act(x); assert!(a.problem_said().is_some_and(|s| !s.1 && s.0.contains("nothing has changed"))); a.render(); }
    // Read anew each time, and gone with the settings.
    a.problems = Some(wrong(Keeper::Here, true));
    a.run("settings");
    assert!(a.problems.is_none() && a.problem_said().is_none());
    a.render();
    assert!(a.problems.is_some());
    a.key(27, false, false, false);
    a.render();
    assert!(a.problems.is_none());
    // As many as there can be: every line of the report is there, and all of it can be scrolled to.
    let mut p = wrong(Keeper::Here, true);
    p.list = (0..200).map(|i| { let (place, what, fix) = Problem::ALL[i % Problem::ALL.len()].words(); Shown { when: format!("2026-12-{:02} 10:{:02}", i % 28 + 1, i % 60), version: "1.11.0".into(), place, what, fix, code: 1, detail: String::new(), spot: format!("main.rs {i}"), times: 2 } }).collect();
    p.report = p.list.iter().map(|e| format!("{}\n{}: {}\n", e.when, e.place, e.what)).collect();
    a.run("problems");
    a.problems = Some(p);
    let t = Instant::now();
    for _ in 0..10 { a.render(); }
    println!("200 problems: {:.1} ms a picture", t.elapsed().as_secs_f64() * 100.0);
    assert!(a.rolls[2].all > 200 * 100);
}
/// The buttons with a real list in a folder of its own, and a clipboard of its own, in another program: this PC's real one stays as it is.
#[test]
fn the_report_is_copied() {
    if std::env::var_os("ZAKKI_TEST_COPY").is_none() {
        let home = std::env::temp_dir().join(format!("zakki copy {}", std::process::id()));
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "shots::the_report_is_copied", "--nocapture"]).env("ZAKKI_TEST_COPY", "1").env("ZAKKI_TEST_HOME", &home).output().unwrap();
        let _ = std::fs::remove_dir_all(&home);
        let s = String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned();
        return assert!(o.status.success() && s.contains("copied as it is"), "{s}");
    }
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE};
    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowStationW(name: *const u16, flags: u32, access: u32, sa: *const std::ffi::c_void) -> isize;
        fn SetProcessWindowStation(h: isize) -> i32;
        fn CreateDesktopW(name: *const u16, device: *const u16, mode: *const u16, flags: u32, access: u32, sa: *const std::ffi::c_void) -> isize;
        fn SetThreadDesktop(h: isize) -> i32;
        fn GetUserObjectInformationW(h: isize, what: i32, to: *mut u16, size: u32, need: *mut u32) -> i32;
    }
    let h = unsafe {
        let s = CreateWindowStationW(null(), 0, 0x37f, null());
        assert!(s != 0 && SetProcessWindowStation(s) != 0, "a place with its own clipboard");
        // Tests that run at the same time share it, but never the person's own, which is "WinSta0".
        let mut name = [0u16; 100];
        assert!(GetUserObjectInformationW(s, 2, name.as_mut_ptr(), 200, null_mut()) != 0 && crate::os::text(&name).starts_with("Service-0x"), "{}", crate::os::text(&name));
        let d = CreateDesktopW(windows_sys::w!("test"), null(), null(), 0, 0x1ff, null());
        assert!(d != 0 && SetThreadDesktop(d) != 0);
        CreateWindowExW(0, windows_sys::w!("STATIC"), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null())
    };
    assert!(!h.is_null());
    let mut a = app(0, 1.0);
    a.run("problems");
    crate::trouble::start(true);
    crate::trouble::note(Problem::Save, crate::problems::Detail::System(112));
    a.render();
    let report = a.problems.as_ref().unwrap().report.clone();
    assert!(report.contains("Saving: ") && report.contains("Windows error 112"), "{report}");
    // No window to copy for: it didn't work, and says so.
    a.window = 1;
    a.run("problems-copy");
    assert!(a.problem_said().is_some_and(|s| !s.1));
    a.window = h as isize;
    a.run("problems-copy");
    assert!(a.problem_said().is_some_and(|s| s.1));
    assert_eq!(crate::os::clip_get(h).as_deref(), Some(report.as_str()));
    assert!(a.clips.is_empty());
    // "Delete all" leaves the keyboard on the switch, and the switch does what it says.
    a.ring = Some(Act::Do("problems-clear"));
    a.act(Act::Do("problems-clear"));
    a.render();
    assert!(a.problem_said().is_some_and(|s| s.1) && a.ring == Some(Act::Chapter(5)) && a.problems.as_ref().is_some_and(|p| p.on && p.list.is_empty()));
    for on in [false, true] { a.act(Act::Set("problems")); a.render(); assert!(a.problem_said().is_some_and(|s| s.1) && a.problems.as_ref().is_some_and(|p| p.on == on)); }
    crate::trouble::finish();
    println!("copied as it is");
}
/// A theme of one's own, beside the file it is written in.
#[test]
#[ignore]
fn mine() {
    let mut a = app(1, 1.0);
    let t = crate::theme::start(1).replace("fbfdfa", "fff4d6").replace("18211c", "2b2118").replace("c0381f", "b4450f").replace("e6ece6", "f0dfb4");
    crate::theme::wear(&t);
    let mut d = Doc::new(&t);
    (d.lang, d.auto, d.path) = (lang::by_id("ini"), false, Some("C:/x/my theme.ini".into()));
    d.set_saved();
    a.run("split-right");
    a.add(d);
    a.put_on(crate::theme::OWN);
    a.render();
    a.render();
    a.cv.png(Path::new("shots/mine.png"));
}
/// The main pages in one language: ZAKKI_LANG=de ZAKKI_SHOTS=folder cargo test speaking_pages -- --ignored
#[test]
#[ignore]
fn speaking_pages() {
    let dir = std::env::var_os("ZAKKI_SHOTS").map_or("shots".into(), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    for l in std::env::var("ZAKKI_LANG").unwrap_or("de,es,ru,zh,ja,ko".into()).split(',') {
        crate::words::set(crate::words::Lang::from_tag(l).unwrap());
        let mut a = app(1, 1.0);
        a.set.lang = crate::words::Lang::from_tag(l);
        let snap = |a: &mut App, n: &str| { a.render(); a.render(); a.cv.png(&dir.join(format!("zakki {l} {n}.png"))); };
        a.run("find");
        a.run("replace");
        a.fields[0].set("the");
        a.asked();
        snap(&mut a, "note and find");
        a.run("find-off");
        a.menu("Edit", 700, 38);
        snap(&mut a, "menu");
        a.act(Act::Away);
        a.over = Over::Settings;
        a.menu_line = Some(crate::setup::Line::There);
        for c in 0..5 { a.act(Act::Chapter(c)); snap(&mut a, &format!("settings {c}")); }
        a.act(Act::Chapter(0));
        a.rolls[2].top = 300;
        snap(&mut a, "settings 0 below");
        a.act(Act::Chapter(5));
        a.problems = Some(wrong(Keeper::Here, true));
        snap(&mut a, "problems");
        crate::scene::tests::speaking(&dir, l);
    }
}
#[test]
#[ignore]
fn shots() {
    let dir = Path::new("shots");
    std::fs::create_dir_all(dir).unwrap();
    for i in 0..THEMES.len() {
        let id = THEMES[i].id;
        let mut a = app(i, 1.0);
        let snap = |a: &mut App, n: &str| { a.render(); a.render(); a.cv.png(&dir.join(format!("{n}-{id}.png"))); };
        a.d().sels = vec![Sel::at(11)];
        snap(&mut a, "note");
        // A table, tags, a picture, and the two new lists.
        let day = crate::day::today();
        let (trip, scan) = (crate::notes::scan(TRIP), crate::notes::scan("- [ ] Back up the photos @2020-01-02 9:00\n- [ ] Sell the old mouse"));
        for (k, n) in a.notes.iter_mut().enumerate() { match k { 0 => { n.title = "Kyoto in March".into(); n.scan = trip.clone().into(); } 1 => n.scan = scan.clone().into(), 2 => n.title = crate::day::title(day - 1), _ => {} } }
        a.due = vec![crate::day::Due { at: crate::day::read("12 march 9:00", day * crate::day::DAY).unwrap().1, path: "C:\\n\\Weekend.md".into(), line: trip.due[0].clone() }, crate::day::Due { at: (day - 2) * crate::day::DAY + 540, path: "C:\\n\\Laptop.md".into(), line: scan.due[0].clone() }];
        let mut d = Doc::new(&TRIP.replace("PIC", &std::env::current_dir().unwrap().join("shots/pic.png").display().to_string()));
        (d.lang, d.auto) = (lang::NOTE, false);
        a.add(d);
        a.act(Act::Panel(4));
        a.render();
        crate::pic::read_now();
        snap(&mut a, "trip");
        a.act(Act::Panel(5));
        a.run("lock");
        a.fields[Focus::Pal as usize].set("secret");
        a.field_changed();
        snap(&mut a, "days");
        a.act(Act::Away);
        a.act(Act::Panel(0));
        a.drop_tab(a.cur);
        let mut q = App::new(1.5, Set { theme: i, ..Set::default() });
        (q.quick, q.stick) = (true, Some(crate::stick::Stick { file: "x".into(), path: "x".into(), rect: None, hue: 1 + i as u8 % 5, top: true }));
        q.cv.resize(420, 360);
        q.add(Doc::new("# Shopping\n\n- [x] Rice\n- [ ] Lamp: warm white, E27\n- [ ] Tea @tomorrow"));
        q.d().lang = lang::NOTE;
        snap(&mut q, "stick");
        a.show(1);
        a.d().sels = vec![Sel::at(500)];
        snap(&mut a, "code");
        // Two texts side by side, with every kind of difference.
        let mut d = Doc::new(&CODE.replace("300", "240").replace("    // Short pauses are thinking, not a break.\n", "").replace("self.away += gap;", "self.away += gap;\n            self.rests += 1;"));
        (d.lang, d.auto, d.path) = (lang::by_id("rust"), false, Some(PathBuf::from("C:\\code\\old\\timer.rs")));
        d.set_saved();
        a.add(d);
        a.show(1);
        let o = a.tabs.iter().position(|t| t.d.path.as_ref().is_some_and(|p| p.starts_with("C:/code/old"))).unwrap();
        a.compare_with(o);
        a.difference(true);
        snap(&mut a, "compare");
        a.compare_off();
        a.drop_tab(o);
        a.show(1);
        let end = CODE.find("away: Duration,").unwrap() + 15;
        a.d().sels = vec![Sel::at(end)];
        a.run("split-down");
        a.d().enter();
        for c in "las".chars() { a.typed(c); }
        snap(&mut a, "words");
        while a.d().undo(true) {}
        a.run("split-down");
        a.words = None;
        a.d().paints = vec![("gap".into(), 1), ("last_key".into(), 2), ("Duration".into(), 3), ("self".into(), 4), ("away".into(), 5)];
        a.d().color = 3;
        a.tabs[0].d.color = 1;
        a.run("tab-list");
        let end = CODE.find("away: Duration,").unwrap() + 15;
        a.d().sels = vec![Sel::at(end)];
        a.d().insert("\n    fn test(count: u32, gap: Duration) {}
    x: test(1, ", crate::doc::Why::Other);
        a.hint = None;
        a.hint(true);
        snap(&mut a, "paint");
        while a.d().undo(true) {}
        a.d().paints.clear();
        a.act(Act::Panel(0));
        // A table file, a log that is sifted, JSON as a tree, the output of a program, and a pattern.
        let text = |a: &mut App, t: &str, name: &str, l: &str| { let mut d = Doc::new(t); (d.lang, d.auto, d.path) = (lang::by_id(l), false, Some(PathBuf::from(format!("C:\\code\\away\\src\\{name}")))); d.set_saved(); a.add(d); };
        text(&mut a, "day,place,who,cost,remark\n2026-03-13,Train,Aya and me,14200,\"Night train, upper beds\"\n2026-03-14,嵐山,Aya,3100,\n2026-03-15,Nowhere,,0,Slept\n2026-03-16,Nishiki market,me,5480,\"Knives, tea\"\n2026-03-17,Home,Aya and me,14200,Rain\n", "trip.csv", "csv");
        a.d().sels = vec![Sel::at(60)];
        a.d().git = Some(vec![(1, 3, crate::doc::Mark::Changed), (4, 4, crate::doc::Mark::Gone), (5, 6, crate::doc::Mark::Added)]);
        snap(&mut a, "sheet");
        a.drop_tab(a.cur);
        let mut log = String::new();
        for k in 0..60 { log += &format!("2026-12-07 10:{k:02}:07,412 {}\n", match k % 12 { 3 => "WARN  pool: slow answer, 812 ms", 7 => "ERROR save: the disk is full\n    at Store.write (store.js:88)\n    at run (main.js:12)", 5 | 6 => "DEBUG cache: kept 14 pages", _ => "INFO  web: GET /notes 200" }); }
        text(&mut a, &log, "away.log", "log");
        snap(&mut a, "log");
        a.run("sift-warn");
        snap(&mut a, "sift");
        a.drop_tab(a.cur);
        text(&mut a, "{\n  \"name\": \"away\",\n  \"pause\": { \"after\": 300, \"sound\": \"bell\", \"days\": [\"Mon\", \"Tue\"] },\n  \"colours\": [\"#ff6655\", \"#2a9d8f\", \"#e9c46a80\"],\n  \"on\": true\n}\n", "away.json", "json");
        a.act(Act::Panel(2));
        a.d().sels = vec![Sel::at(40)];
        snap(&mut a, "tree");
        a.act(Act::Panel(0));
        a.drop_tab(a.cur);
        text(&mut a, ".timer {\n    color: #ff6655;\n    background: rgb(42 157 143 / 60%);\n    border: 1px solid hsl(43, 74%, 66%);\n    outline: #fff;\n}\nfoo", "away.css", "css");
        a.run("regex");
        a.fields[Focus::Pal as usize].set(r"#([0-9a-f]{3,8})\b|rgb\(.*?\)");
        a.field_changed();
        snap(&mut a, "regex");
        a.act(Act::Away);
        snap(&mut a, "css");
        a.drop_tab(a.cur);
        text(&mut a, &["Trip", "", &"Things to remember for the trip, in one long line that goes on below. ".repeat(5), "", "- call Aya", "- tickets: 2"].join(&String::from(10 as char)), "trip.txt", "text");
        a.d().sels = vec![Sel::new(7, 40)];
        snap(&mut a, "txt");
        a.drop_tab(a.cur);
        a.over = Over::Settings;
        a.act(Act::Chapter(3));
        snap(&mut a, "updates");
        a.act(Act::Away);
        if i == 0 { a.run("licence"); snap(&mut a, "licence"); a.drop_tab(a.cur); }
        if i > 1 { continue; }
        a.run("find");
        a.fields[0].set("gap");
        a.run("replace");
        a.fields[0].set("gap");
        a.asked();
        snap(&mut a, "find");
        a.run("find-off");
        a.run("commands");
        snap(&mut a, "palette");
        a.act(Act::Away);
        a.menu("main", 1100, 38);
        snap(&mut a, "menu");
        a.act(Act::Menu("Lines"));
        snap(&mut a, "menu2");
        a.over = Over::Settings;
        for c in 0..5 { a.act(Act::Chapter(c)); snap(&mut a, &format!("settings{c}")); }
        a.act(Act::Chapter(5));
        a.problems = Some(wrong(Keeper::Here, true));
        snap(&mut a, "problems");
        a.rolls[2].top = 9999;
        a.say("Copied. Paste it wherever you ask for help.");
        snap(&mut a, "problems-report");
        a.said = None;
        a.act(Act::Away);
        a.tell("x", 0, true, "Another program changed this file, and this tab has changes too.", &[("Load the file", "load"), ("Keep mine", "keep-mine")]);
        a.say("Saved");
        a.act(Act::Panel(2));
        snap(&mut a, "outline");
        let mut q = App::new(1.5, Set { theme: i, ..Set::default() });
        q.quick = true;
        q.cv.resize(540, 372);
        q.add(Doc::new("Lamp: warm white, E27\n\n- [ ] ask Aya"));
        snap(&mut q, "quick");
    }
    let mut a = app(0, 1.5);
    a.show(1);
    a.render();
    let t = Instant::now();
    for _ in 0..100 { a.render(); }
    println!("a full picture at 1650 x 1050: {:.2} ms", t.elapsed().as_secs_f64() * 10.0);
    let t = Instant::now();
    for _ in 0..100 { a.typed('x'); a.render(); }
    println!("a letter and its picture: {:.2} ms", t.elapsed().as_secs_f64() * 10.0);
    crate::scene::tests::shots(dir);
}
