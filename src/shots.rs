//! Pictures of the real drawing in every theme, with invented text, for checking by eye: cargo test --release shots -- --ignored
use crate::{app::*, doc::{Doc, Sel}, lang, store::{Note, Set}, THEMES};
use std::{path::{Path, PathBuf}, time::{Duration, Instant, SystemTime}};

const NOTE: &str = "# Weekend\n\nRain on Saturday, so ==the desk gets sorted==. Walk to the river on Sunday if it clears.\n\n- [x] Order the keyboard switches\n- [ ] Ask Aya about the lamp\n- [ ] Back up the old laptop, see [[Laptop]]\n\n## Ideas\n\nA timer that only counts time spent *away* from the screen. #ideas\nMore at https://example.com and in **bold words**. 日本語もきれいに。\n\n```rust\nlet away = now - last_key;\nif away > 300 { pause(); }\n```\n\n> Plain files, forever.\n\n1. Tea\n2. `code` inside a line\n";
const CODE: &str = "use std::time::{Duration, Instant};\n\n/// Counts only the time spent away from the keys.\npub struct Timer {\n    last_key: Instant,\n    away: Duration,\n}\n\nimpl Timer {\n    pub fn new() -> Self {\n        Timer { last_key: Instant::now(), away: Duration::ZERO }\n    }\n\n    // Short pauses are thinking, not a break.\n    pub fn key(&mut self) {\n        let gap = self.last_key.elapsed();\n        if gap > Duration::from_secs(300) {\n            self.away += gap;\n            println!(\"away for {} min\", gap.as_secs() / 60);\n        }\n        self.last_key = Instant::now();\n    }\n}\n";
pub fn app(theme: usize, scale: f32) -> App {
    let mut a = App::new(scale, Set { theme, ..Set::default() });
    a.cv.resize((1100.0 * scale) as i32, (700.0 * scale) as i32);
    let mut add = |text: &str, name: &str, l: &str| { let mut d = Doc::new(text); (d.lang, d.auto) = (lang::by_id(l), false); if !name.is_empty() { d.path = Some(PathBuf::from(format!("C:\\code\\away\\src\\{name}"))); } d.set_saved(); a.add(d); };
    add("{\n    \"pause_after\": 300,\n    \"sound\": \"bell\"\n}", "settings.json", "json");
    add(CODE, "timer.rs", "rust");
    add(NOTE, "", "note");
    let ago = |h: u64| SystemTime::now() - Duration::from_secs(h * 3600);
    a.notes = [("Weekend", "Rain on Saturday, so the desk gets sorted", 0), ("Laptop", "Photos from 2019", 3), ("Inbox", "Lamp: warm white, E27", 26), ("Reading list", "The Pencil, by Petroski", 90)].map(|(t, l, h)| Note { path: format!("C:\\n\\{t}.md").into(), title: t.into(), line: l.into(), when: ago(h) }).to_vec();
    a.lit = true;
    a
}
#[test]
#[ignore]
fn shots() {
    let dir = Path::new("shots");
    std::fs::create_dir_all(dir).unwrap();
    for i in 0..THEMES.len() {
        let id = THEMES[i].id;
        let mut a = app(i, 1.0);
        let mut snap = |a: &mut App, n: &str| { a.render(); a.render(); a.cv.png(&dir.join(format!("{n}-{id}.png"))); };
        a.d().sels = vec![Sel::at(11)];
        snap(&mut a, "note");
        a.show(1);
        a.d().sels = vec![Sel::at(500)];
        snap(&mut a, "code");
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
