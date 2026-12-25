//! Days and times, as the clock on the wall shows them, and the reminders that are written in notes: "@tomorrow 9:00".
//! A time is a number of minutes since 1970, without any time zone.
use crate::words::tr;
use crate::{notes::Scan, os};
use std::{fs, path::{Path, PathBuf}};
use windows_sys::Win32::{Foundation::SYSTEMTIME, Globalization::*, System::SystemInformation::GetLocalTime};

pub const DAY: i64 = 1440;

/// The number of a day, from year, month and day. Works for every year of this calendar.
pub fn number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of = y - era * 400;
    let day = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of * 365 + of / 4 - of / 100 + day - 719_468
}
pub fn date(n: i64) -> (i64, i64, i64) {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let d = z - era * 146_097;
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let k = d - (365 * y + y / 4 - y / 100);
    let m = (5 * k + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (y + era * 400 + (month <= 2) as i64, month, k - (153 * m + 2) / 5 + 1)
}
/// 0 for Monday.
pub fn weekday(n: i64) -> i64 { (n + 3).rem_euclid(7) }
pub fn length(y: i64, m: i64) -> i64 { if m == 12 { 31 } else { number(y, m + 1, 1) - number(y, m, 1) } }
pub fn now() -> i64 { let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() }; unsafe { GetLocalTime(&mut t); } number(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 60 + t.wMinute as i64 }
/// Now, to the nearest minute, so that "in 5 minutes" is never only four.
pub fn near() -> i64 { let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() }; unsafe { GetLocalTime(&mut t); } now() + (t.wSecond >= 30) as i64 }
pub fn today() -> i64 { now().div_euclid(DAY) }
/// A day in the language that Zakki speaks, by one of Windows' patterns.
pub fn said(n: i64, pattern: &str) -> String { written(n, pattern, crate::words::locale()) }
/// A day as it is written in notes, in the language of the person's dates. It never changes with Zakki's own.
pub fn words(n: i64, pattern: &str) -> String { written(n, pattern, None) }
fn written(n: i64, pattern: &str, place: Option<Vec<u16>>) -> String {
    let (y, m, d) = date(n);
    let t = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wDayOfWeek: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
    let (mut b, f, no) = ([0u16; 80], os::wide(pattern), std::ptr::null());
    unsafe { GetDateFormatEx(place.as_ref().map_or(no, |p| p.as_ptr()), 0, &t, f.as_ptr(), b.as_mut_ptr(), 80, no); }
    os::text(&b)
}
/// What the note of a day is called.
pub fn title(n: i64) -> String { words(n, "d MMMM yyyy") }
/// The day that a week starts with here, 0 for Monday.
pub fn first() -> i64 { let mut b = [0u16; 4]; unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_IFIRSTDAYOFWEEK, b.as_mut_ptr(), 4); } os::text(&b).parse().unwrap_or(0) }
pub fn clock(t: i64) -> String { let m = t.rem_euclid(DAY); format!("{}:{:02}", m / 60, m % 60) }
/// A time as people say it, seen from `now`.
pub fn say(t: i64, now: i64) -> String {
    let (d, n) = (t.div_euclid(DAY), now.div_euclid(DAY));
    let day = match d - n { 0 => tr("Today").into(), 1 => tr("Tomorrow").into(), -1 => tr("Yesterday").into(), 2..=6 => said(d, "dddd"), _ => said(d, if date(d).0 == date(n).0 { tr("d MMM||a date as Windows writes it: day and short month") } else { tr("d MMM yyyy||a date as Windows writes it: day, short month, year") }) };
    format!("{day} {}", clock(t))
}

// ---- reading a reminder ----

/// A time of day at the start of a text: 9:00, 18.30, 9am, 9:30 pm. Gives its length too.
fn hour(s: &str) -> Option<(usize, i64)> {
    let b = s.as_bytes();
    let n = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=2).contains(&n) { return None; }
    let mut h: i64 = s[..n].parse().ok()?;
    let (mut m, mut i) = (None, n);
    if matches!(b.get(n), Some(b':' | b'.')) && b.get(n + 1..n + 3).is_some_and(|x| x.iter().all(|c| c.is_ascii_digit())) { m = s[n + 1..n + 3].parse::<i64>().ok(); i = n + 3; }
    let rest = s[i..].to_lowercase();
    let gap = rest.len() - rest.trim_start_matches(' ').len();
    let half = ["am", "pm"].iter().position(|w| rest[gap..].starts_with(w) && !rest[gap + 2..].starts_with(char::is_alphanumeric));
    if let Some(p) = half.filter(|_| gap < 2 && (1..=12).contains(&h)) { h = h % 12 + 12 * p as i64; i += gap + 2; } else if m.is_none() { return None; }
    let m = m.unwrap_or(0);
    (h < 24 && m < 60 && !s[i..].starts_with(|c: char| c.is_alphanumeric())).then_some((i, h * 60 + m))
}
/// A date in words at the start of a text: 12 march, March 12, 12 mar 2027. Without a year, the next one.
fn named(s: &str, today: i64) -> Option<(usize, i64, bool)> {
    // The words, and where each ends.
    let (mut v, mut at) = (vec![], 0);
    for _ in 0..3 {
        let r = &s[at..];
        let gap = r.len() - r.trim_start_matches([' ', ',']).len();
        let w = r[gap..].split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        if w.is_empty() || gap > 2 || !v.is_empty() && gap == 0 { break; }
        at += gap + w.len();
        v.push((w.to_lowercase(), at));
    }
    const M: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    let month = |w: &str| M.iter().position(|m| *m == w || (3..=5).contains(&w.len()) && m.starts_with(w)).map(|i| i as i64 + 1);
    let day = |w: &str| ["st", "nd", "rd", "th"].iter().find_map(|e| w.strip_suffix(e)).unwrap_or(w).parse::<i64>().ok().filter(|d| (1..=31).contains(d));
    let (a, b) = (&v.first()?.0, &v.get(1)?.0);
    let (d, m) = day(a).zip(month(b)).or_else(|| day(b).zip(month(a)))?;
    // Not the hour of a time.
    let year = v.get(2).filter(|y| y.0.len() == 4).and_then(|y| Some((y.0.parse::<i64>().ok().filter(|n| (1900..2999).contains(n))?, y.1)));
    if v[1].0 == *b && s[v[1].1..].starts_with(':') { return None; }
    if let Some((y, n)) = year { return (d <= length(y, m)).then(|| (n, number(y, m, d), false)); }
    let y = (date(today).0..).take(9).find(|y| d <= length(*y, m) && number(*y, m, d) >= today)?;
    Some((v[1].1, number(y, m, d), true))
}
/// The day of the week that a word names, 0 for Monday.
fn day_named(w: &str) -> Option<i64> { ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"].iter().position(|d| *d == w || w.len() >= 3 && w.len() <= 5 && d.starts_with(w)).map(|i| i as i64) }
/// A time of day behind a date, with the gap before it.
fn behind(r: &str) -> Option<(usize, i64)> {
    let gap = r.len() - r.trim_start_matches([' ', ',']).len();
    let at = if r[gap..].starts_with("at ") { gap + 3 } else { gap };
    hour(&r[at..]).filter(|_| gap > 0 && gap < 3).map(|(n, t)| (at + n, t))
}
/// What comes again and again: on some days of the week, or of the month, at a minute of the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Again { week: u8, month: u32, at: i64 }
impl Again {
    /// "every monday and friday 9:00", "every weekday", "every 1st 18:30". Gives its length too.
    pub fn read(s: &str) -> Option<(usize, Again)> {
        if !s.get(..5)?.eq_ignore_ascii_case("every") { return None; }
        let (mut n, mut week, mut month) = (5, 0u8, 0u32);
        loop {
            let r = &s[n..];
            let first = week == 0 && month == 0;
            let Some(gap) = (if first { (r.starts_with(' ')).then_some(1) } else { [", and ", ", ", " and ", " & "].iter().find(|g| r.starts_with(**g)).map(|g| g.len()) }) else { break };
            let word = r[gap..].split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
            let w = word.to_lowercase();
            let (a, b) = match w.as_str() {
                "day" => (127, 0), "weekday" | "workday" => (31, 0), "weekend" => (96, 0),
                _ => match (day_named(w.strip_suffix('s').filter(|x| x.ends_with("day")).unwrap_or(&w)), ["st", "nd", "rd", "th"].iter().find_map(|e| w.strip_suffix(e)).and_then(|d| d.parse::<u32>().ok()).filter(|d| (1..=31).contains(d))) { (Some(d), _) => (1 << d, 0), (_, Some(d)) => (0, 1 << d), _ => break },
            };
            (week, month, n) = (week | a, month | b, n + gap + word.len());
        }
        if week == 0 && month == 0 { return None; }
        let t = behind(&s[n..]);
        Some((n + t.map_or(0, |t| t.0), Again { week, month, at: t.map_or(9 * 60, |t| t.1) }))
    }
    /// The 31st is the last day of a shorter month.
    fn on(&self, n: i64) -> bool { let (y, m, d) = date(n); let last = length(y, m); self.week >> weekday(n) & 1 == 1 || self.month >> d & 1 == 1 || d == last && self.month >> d > 1 && (d + 1..=31).any(|k| self.month >> k & 1 == 1) }
    /// The first time after this one.
    pub fn next(&self, t: i64) -> i64 { let d = t.div_euclid(DAY); (d..d + 64).find(|n| n * DAY + self.at > t && self.on(*n)).unwrap_or(d + 64) * DAY + self.at }
}
/// Whether the reminder in a line comes again.
pub fn again(line: &str) -> Option<Again> { let r = find(line)?; Again::read(&line[r.start + 1..]).map(|a| a.1) }
/// What stands behind an @: the length of it, when that is, and whether it depends on the day it was written.
pub fn read(s: &str, now: i64) -> Option<(usize, i64, bool)> {
    let today = now.div_euclid(DAY);
    if let Some((n, t)) = hour(s) { let t = today * DAY + t; return Some((n, if t < now { t + DAY } else { t }, true)); }
    if let Some((n, a)) = Again::read(s) { return Some((n, a.next(now), false)); }
    let word = s.split(|c: char| !(c.is_alphanumeric() || c == '-')).next().unwrap_or("");
    let w = word.to_lowercase();
    if w == "in" {
        let r = &s[2..];
        let gap = r.len() - r.trim_start_matches(' ').len();
        let k = r[gap..].bytes().take_while(|c| c.is_ascii_digit()).count();
        let n: i64 = r[gap..gap + k].parse().ok().filter(|n| *n < 10_000)?;
        let u = &r[gap + k..];
        let more = u.len() - u.trim_start_matches(' ').len();
        let unit = u[more..].split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
        let by = match unit.to_lowercase().as_str() { "m" | "min" | "mins" | "minute" | "minutes" => 1, "h" | "hour" | "hours" => 60, "day" | "days" => DAY, "week" | "weeks" => 7 * DAY, _ => return None };
        return Some((2 + gap + k + more + unit.len(), now + n * by, true));
    }
    let date = named(s, today);
    let mut p = w.split('-').map(|x| x.parse::<i64>().ok());
    let (day, loose, names) = if let Some((_, d, l)) = date { (d, l, false) } else { match (p.next().flatten(), p.next().flatten(), p.next().flatten(), w.as_str()) {
        (Some(y), Some(m), Some(d), _) if y > 1900 && y < 9999 && (1..=12).contains(&m) && d >= 1 && d <= length(y, m) => (number(y, m, d), false, false),
        (.., "today" | "tonight") => (today, true, false),
        (.., "tomorrow") => (today + 1, true, false),
        _ => { let i = day_named(&w)?; (today + (i - weekday(today)).rem_euclid(7), true, true) }
    } };
    let len = date.map_or(word.len(), |d| d.0);
    let (n, t) = match behind(&s[len..]) { Some((n, t)) => (len + n, t), None => (len, if w == "tonight" { 20 * 60 } else { 9 * 60 }) };
    let t = day * DAY + t;
    // "Monday", said on a Monday, is the next one once the time is over.
    Some((n, if names && t < now { t + 7 * DAY } else { t }, loose))
}
/// How long: 5, 25 min, 2h, 1h30, 1.5 hours, 3 days. A number alone means minutes.
fn long(s: &str) -> Option<i64> {
    let s = match s { "an hour" => "1h", "half an hour" => "30", _ => s };
    let (mut r, mut sum, mut last) = (s, 0.0, 0);
    while !r.is_empty() {
        let k = r.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count();
        let n: f64 = r[..k].parse().ok().filter(|n| *n < 100_000.0)?;
        r = r[k..].trim_start();
        let u = r.bytes().take_while(|c| c.is_ascii_alphabetic()).count();
        // 18.30 is a time of the day, not a number of minutes.
        let by = match &r[..u] { "" if r.is_empty() && n.fract() == 0.0 && !s.contains('.') && matches!(last, 0 | 60) => 1, "m" | "min" | "mins" | "minute" | "minutes" => 1, "h" | "hr" | "hrs" | "hour" | "hours" => 60, "d" | "day" | "days" => DAY, "w" | "week" | "weeks" => 7 * DAY, _ => return None };
        // From big to small: 1h 30m, and not the other way round.
        if last != 0 && by >= last { return None; }
        (sum, last) = (sum + n * by as f64, by);
        r = r[u..].trim_start();
        r = r.strip_prefix("and ").unwrap_or(r);
    }
    (sum >= 1.0 && sum < 5_000_000.0).then_some(sum.round() as i64)
}
/// A time that was typed into the box: how long from now, or when. Gives what to write if it comes again, and the time.
pub fn typed(q: &str, now: i64) -> Option<(Option<String>, i64)> {
    let q = q.trim().trim_start_matches('@').to_lowercase();
    let q = q.strip_prefix("at ").unwrap_or(&q).trim();
    if let Some(n) = long(q.strip_prefix("in ").unwrap_or(q).trim()) { return Some((None, now + n)); }
    let (_, at, _) = read(q, now).filter(|r| r.0 == q.len())?;
    Some((Again::read(q).map(|_| format!("@{q}")), at))
}
/// "Dentist 14:30" or "9am call": the words, and the minute of the day. Nine in the morning if none is named.
pub fn timed(q: &str) -> (String, i64) {
    let q = q.trim();
    for (i, _) in q.char_indices().filter(|(i, c)| c.is_ascii_digit() && (*i == 0 || q[..*i].ends_with(char::is_whitespace))) {
        if let Some((n, t)) = hour(&q[i..]) {
            let a = q[..i].trim_end();
            let a = a.strip_suffix(" at").or_else(|| a.strip_suffix(" @")).unwrap_or(if matches!(a, "at" | "@") { "" } else { a });
            return (format!("{} {}", a.trim_end_matches([',', ' ']), q[i + n..].trim_start_matches([',', ' '])).trim().into(), t);
        }
    }
    (q.into(), 9 * 60)
}
/// The reminder in a line of a note, if there is one: where it stands.
pub fn find(s: &str) -> Option<std::ops::Range<usize>> {
    s.match_indices('@').find_map(|(i, _)| (i == 0 || s[..i].ends_with(|c: char| c.is_whitespace() || c == '(')).then(|| read(&s[i + 1..], 0)).flatten().map(|r| i..i + 1 + r.0))
}

/// What is to be done, without the time.
pub fn without(s: &str) -> String { match cut(s) { Some(r) => crate::md::plain(&format!("{} {}", s[..r.start].trim_end(), s[r.end..].trim_start())).trim().into(), None => crate::md::plain(s) } }

// ---- the list that the helper goes by ----

#[derive(Clone, Debug, PartialEq)]
pub struct Due { pub at: i64, pub path: PathBuf, pub line: String }
fn file() -> PathBuf { os::home().join("reminders.txt") }
/// Those that were put off.
fn late() -> PathBuf { os::home().join("later.txt") }
/// What is open now. One that comes again has the time of its next.
pub fn load() -> Vec<Due> { let n = now(); let mut v = list(&file()); for d in &mut v { if let Some(a) = again(&d.line) { d.at = a.next(n); } } v.sort_by_key(|d| d.at); v }
/// Puts one off.
pub fn later(d: Due) { let mut v = list(&late()); v.retain(|o| o.path != d.path || o.line != d.line); v.push(d); put_list(&late(), &v); }
/// Nothing of this note may stay in what was put off, what rang, and what still rings.
pub fn forget(p: &Path) {
    for f in [late(), os::home().join("rang.txt"), crate::ring::file()] {
        let mut v = list(&f);
        let n = v.len();
        v.retain(|d| !crate::find::same(&d.path, p));
        if v.len() < n { put_list(&f, &v); }
    }
}
/// The note and the line of it, for a start of Zakki.
pub fn place(d: &Due) -> String { let line = fs::read_to_string(&d.path).ok().and_then(|t| t.lines().position(|l| l.contains(&d.line))).unwrap_or(0); format!("\"{}\" -n{}", d.path.display(), line + 1) }
pub fn put_list(p: &Path, v: &[Due]) { if v.is_empty() { let _ = fs::remove_file(p); return; } let t: String = v.iter().map(|d| format!("{}\t{}\t{}\n", d.at, d.path.display(), d.line)).collect(); if let Err(e) = os::write(p, true, |w| w.write_all(t.as_bytes())) { crate::trouble::note(crate::problem_list::Problem::Save, &e); } }
pub fn list(p: &Path) -> Vec<Due> { fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| { let mut f = l.splitn(3, '\t'); Some(Due { at: f.next()?.parse().ok()?, path: f.next()?.into(), line: f.next()?.into() }) }).collect() }
/// The reminders of one note. One that was there before keeps its time, so "tomorrow" stays the day that was meant.
pub fn settle(old: &[Due], path: &Path, lines: &[String], now: i64) -> Vec<Due> {
    let mine: Vec<&Due> = old.iter().filter(|d| d.path == path).collect();
    let phrase = |l: &str| find(l).map(|r| l[r].to_lowercase());
    let mut used = vec![false; mine.len()];
    let mut out: Vec<Option<Due>> = lines.iter().map(|l| { let k = (0..mine.len()).find(|k| !used[*k] && mine[*k].line == *l)?; used[k] = true; Some(mine[k].clone()) }).collect();
    for (o, l) in out.iter_mut().zip(lines) {
        if o.is_some() { continue; }
        let Some((_, at, loose)) = find(l).and_then(|r| read(&l[r.start + 1..], now)) else { continue };
        // Only other words of the line changed.
        let was = (0..mine.len()).find(|k| loose && !used[*k] && phrase(&mine[*k].line) == phrase(l));
        if let Some(k) = was { used[k] = true; }
        *o = Some(Due { at: was.map_or(at, |k| mine[k].at), path: path.into(), line: l.clone() });
    }
    out.into_iter().flatten().collect()
}
/// Writes the list if it is another, and tells the helper. With `all`, notes that are not named have none.
/// Gives the ones that are new.
pub fn put(notes: &[(&Path, &Scan)], all: bool) -> Vec<Due> {
    let (was, now) = (list(&file()), now());
    // The whole folder is away, such as on a drive that is not plugged in.
    if all && notes.is_empty() && !os::notes().exists() { return vec![]; }
    // A note with a new name keeps its reminders.
    let old: Vec<Due> = was.iter().cloned().map(|mut d| { if !d.path.exists() { // Its first line is its name, so both may be new at once. Then the words behind the @ say which one it is.
        let same = |l: &String| find(l).map(|r| l[r].to_lowercase()).is_some_and(|p| find(&d.line).map(|r| d.line[r].to_lowercase()) == Some(p));
        if let Some(n) = notes.iter().find(|n| n.1.due.contains(&d.line)).or_else(|| notes.iter().find(|n| !was.iter().any(|w| w.path == n.0) && n.1.due.iter().any(same))) { d.path = n.0.into(); } } d }).collect();
    let mut v: Vec<Due> = if all { vec![] } else { old.iter().filter(|d| !notes.iter().any(|n| n.0 == d.path)).cloned().collect() };
    for (p, s) in notes { if s.unread { if all { v.extend(old.iter().filter(|d| d.path == *p).cloned()); } continue; } if !s.due.is_empty() || !all { v.extend(settle(&old, p, &s.due, now)); } }
    v.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.path.cmp(&b.path)));
    if v == was { return vec![]; }
    let t: String = v.iter().map(|d| format!("{}\t{}\t{}\n", d.at, d.path.display(), d.line)).collect();
    if let Err(e) = os::write(&file(), true, |w| w.write_all(t.as_bytes())) { crate::trouble::note(crate::problem_list::Problem::Save, &e); }
    crate::quick::poke();
    v.into_iter().filter(|d| d.at >= now && !old.iter().any(|o| o.path == d.path && o.at == d.at)).collect()
}
/// Which of them come due after one time and up to another. What comes again rings once, however often it was missed, and never for a time before it was written.
fn ringing(v: Vec<Due>, last: i64, now: i64) -> Vec<Due> { v.into_iter().map(|d| match again(&d.line) { Some(a) => Due { at: a.next(last.max(d.at - 1)), ..d }, None => d }).filter(|d| d.at > last && d.at <= now).collect() }
fn still(d: &Due) -> bool { fs::read_to_string(&d.path).map_or(true, |t| t.lines().any(|l| plain_line(l) == d.line)) }
/// What has come due since the last look. The first look ever only notes the time.
pub fn due() -> Vec<Due> {
    let (f, now) = (os::home().join("reminded.txt"), now());
    let last = fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<i64>().ok());
    let mut v = match last { Some(l) => ringing(list(&file()), l, now), None => vec![] };
    // Those put off ring too, unless their line is gone or done by now.
    let (ring, wait): (Vec<Due>, Vec<Due>) = list(&late()).into_iter().partition(|d| d.at <= now);
    if !ring.is_empty() { put_list(&late(), &wait); v.extend(ring); }
    if last != Some(now) { let _ = os::write(&f, false, |w| w.write_all(now.to_string().as_bytes())); }
    // A line that was ticked off or taken out elsewhere does not ring. A note that cannot be read does, to be safe.
    v.retain(still);
    // When the clock goes back, what rang already stays quiet.
    let rang = os::home().join("rang.txt");
    let mut old = list(&rang);
    v.retain(|d| !old.contains(d));
    if !v.is_empty() { old.retain(|d| d.at > now - 3 * DAY); old.extend(v.iter().cloned()); put_list(&rang, &old); }
    v
}
/// What is still to come. One that has rung is gone from here at once, or stands at its next time.
pub fn coming(v: &[Due], now: i64) -> Vec<Due> { let mut v: Vec<Due> = v.iter().cloned().map(|d| match again(&d.line) { Some(a) => Due { at: a.next(now), ..d }, None => d }).filter(|d| d.at > now).collect(); v.sort_by_key(|d| d.at); v }
/// The line as the list of reminders has it.
pub fn plain_line(s: &str) -> String { s.trim().replace('\t', " ") }
/// What to cut from a line so that it no longer reminds: the time, its brackets, and the space before it.
pub fn cut(s: &str) -> Option<std::ops::Range<usize>> {
    let mut r = find(s)?;
    if s[..r.start].ends_with('(') && s[r.end..].starts_with(')') { r = r.start - 1..r.end + 1; }
    if s[..r.start].ends_with(' ') && (s[r.end..].trim_end_matches(['\r', '\n']).is_empty() || s[r.end..].starts_with(' ')) && !s[..r.start].trim().is_empty() { r.start -= 1; }
    Some(r)
}
pub fn next() -> Option<i64> { let n = now(); load().into_iter().map(|d| d.at).filter(|t| *t > n).chain(list(&late()).into_iter().map(|d| d.at.max(n + 1))).min() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_are_right() {
        assert_eq!((number(1970, 1, 1), number(2000, 3, 1), number(2026, 12, 7)), (0, 11_017, 20_794));
        for n in (-200_000..200_000).step_by(37) { let (y, m, d) = date(n); assert_eq!(number(y, m, d), n); }
        assert_eq!((weekday(number(2026, 12, 7)), length(2024, 2), length(2026, 2), length(2026, 12)), (0, 29, 28, 31));
        assert!(now() > number(2026, 1, 1) * DAY);
    }
    /// Windows writes a letter it doesn't know as it is, so a wrong pattern would stand in the calendar.
    #[test]
    fn dates_are_written_in_each_language() {
        let day = number(2026, 12, 7);
        for l in crate::words::Lang::ALL {
            crate::words::set(l);
            for (p, month) in [("MMMM yyyy||a date as Windows writes it: month and year", true), ("d MMM yyyy||a date as Windows writes it: day, short month, year", false), ("d MMM||a date as Windows writes it: day and short month", false)] {
                let s = said(day, tr(p)).to_lowercase();
                assert!(!["ll", "mm", "yy", "dd"].iter().any(|b| s.contains(b)) && (s.contains("12") || ["dec", "dez", "dic", "дек"].iter().any(|m| s.contains(m))), "{l:?} {s}");
                if month { assert!(s.contains("2026"), "{l:?} {s}"); }
            }
        }
        crate::words::set(crate::words::Lang::En);
    }
    #[test]
    fn what_rang_is_gone_from_the_list() {
        let t = number(2026, 12, 7) * DAY + 600;
        let d = |at, line: &str| Due { at, path: "a.md".into(), line: line.into() };
        let v = [d(t - 1, "past @9:59"), d(t, "now @10:00"), d(t, "daily @every day 10:00"), d(t + 1, "soon @10:01")];
        assert_eq!(coming(&v, t).iter().map(|d| (d.at - t, d.line.as_str())).collect::<Vec<_>>(), [(1, "soon @10:01"), (DAY, "daily @every day 10:00")]);
        assert_eq!(coming(&v, t - 1).len(), 3);
    }
    #[test]
    fn a_reminder_can_be_cut() {
        for (s, want) in [("- [ ] call Aya @tomorrow 9:00", "- [ ] call Aya"), ("- [ ] call Aya (@tomorrow 9:00)\r\n", "- [ ] call Aya\r\n"), ("call @10:30 Aya", "call Aya"), ("@friday tea", " tea"), ("日本 @every monday 9:00", "日本"), ("- @10:30", "-")] { let mut t = s.to_string(); t.replace_range(cut(s).unwrap(), ""); assert_eq!(t, want, "{s}"); assert!(find(&t).is_none()); }
        assert_eq!((without("- [ ] call Aya (@tomorrow 9:00)"), without("- [ ] call @10:30 Aya")), ("call Aya".into(), "call Aya".into()));
        assert_eq!(cut("me@home.com"), None);
    }
    #[test]
    fn reads_reminders() {
        let mon = number(2026, 12, 7) * DAY;
        let now = mon + 10 * 60;
        let f = |s: &'static str| read(s, now).map(|r| (&s[..r.0], r.1 - mon));
        for (s, what, at) in [("tomorrow 9:00 call", "tomorrow 9:00", DAY + 540), ("tomorrow", "tomorrow", DAY + 540), ("today 18.30!", "today 18.30", 1110), ("9:30", "9:30", DAY + 570), ("11:30,", "11:30", 690), ("5pm", "5pm", 1020), ("5:15 pm x", "5:15 pm", 1035), ("12am", "12am", DAY), ("monday 9:00", "monday 9:00", 7 * DAY + 540), ("Mon 11:00", "Mon 11:00", 660), ("fri at 8:00", "fri at 8:00", 4 * DAY + 480), ("in 20 min", "in 20 min", 620), ("in 2 hours x", "in 2 hours", 720), ("in 3 days", "in 3 days", 3 * DAY + 600), ("2026-12-24 8:05", "2026-12-24 8:05", 17 * DAY + 485), ("tomorrow 5 apples", "tomorrow", DAY + 540), ("tonight", "tonight", 1200), ("8 december 9:00 x", "8 december 9:00", DAY + 540), ("Dec 8th", "Dec 8th", DAY + 540), ("24 dec 2026, 8:05", "24 dec 2026, 8:05", 17 * DAY + 485), ("6 dec", "6 dec", 364 * DAY + 540), ("8 dec 5 apples", "8 dec", DAY + 540)] { assert_eq!(f(s), Some((what, at)), "{s}"); }
        for s in ["aya", "", "in", "in 5 apples", "in x", "25:00", "9", "2026-13-01", "2026-02-30", "example.com", "monkey", "todayish", "日本", "in 日", "12 apples", "31 feb", "may", "may 9:30", "12  "] { assert_eq!(f(s), None, "{s}"); }
        assert_eq!(find("- [ ] call Aya (@tomorrow 9:00)"), Some(16..30));
        assert_eq!(find("me@tomorrow.com and @aya"), None);
    }
    #[test]
    fn any_time_can_be_typed() {
        // A Monday, at ten.
        let mon = number(2026, 12, 7) * DAY;
        let now = mon + 600;
        for (q, n) in [("5", 5), ("1", 1), (" 25 min ", 25), ("in 5 minutes", 5), ("@in 10 min", 10), ("2h", 120), ("1h30", 90), ("1h 30m", 90), ("1 hour and 5 minutes", 65), ("1.5 hours", 90), ("half an hour", 30), ("An Hour", 60), ("3 days", 3 * DAY), ("90", 90)] { assert_eq!(typed(q, now), Some((None, now + n)), "{q}"); }
        for (q, t) in [("18:30", 1110), ("at 6pm", 1080), ("9:00", DAY + 540), ("tomorrow", DAY + 540), ("friday 14:15", 4 * DAY + 855), ("12 december", 5 * DAY + 540)] { assert_eq!(typed(q, now), Some((None, mon + t)), "{q}"); }
        assert_eq!(typed("Every Monday 9:00", now), Some((Some("@every monday 9:00".into()), mon + 7 * DAY + 540)));
        for q in ["", "0", "-5", ".", "5 5", "30m 1h", "5 cows", "25:00", "friday cake", "1e9", "99999999999999999999", "日本", "5日", "in", "every", "@", "..5.", "5 min min"] { assert_eq!(typed(q, now), None, "{q}"); }
    }
    #[test]
    fn some_come_again() {
        // A Monday, at ten.
        let mon = number(2026, 12, 7) * DAY;
        let now = mon + 600;
        for (s, what, at) in [("every day 9:00 x", "every day 9:00", DAY + 540), ("every day 11:30", "every day 11:30", 690), ("Every Monday", "Every Monday", 7 * DAY + 540), ("every mondays at 10:30,", "every mondays at 10:30", 630), ("every tue and fri 8:00", "every tue and fri 8:00", DAY + 480), ("every monday and buy milk", "every monday", 7 * DAY + 540), ("every weekday 7am", "every weekday 7am", DAY + 420), ("every weekend", "every weekend", 5 * DAY + 540), ("every 1st 18:30", "every 1st 18:30", 25 * DAY + 1110), ("every 31st", "every 31st", 24 * DAY + 540)] { assert_eq!(read(s, now).map(|r| (&s[..r.0], r.1 - mon)), Some((what, at)), "{s}"); }
        for s in ["everyone", "every", "every ", "every one", "every 5", "every 32nd", "every日", "ever", "every  day"] { assert_eq!(read(s, now).map(|r| r.0), None, "{s}"); }
        let a = Again::read("every 31st").unwrap().1;
        let feb = a.next(number(2027, 2, 1) * DAY);
        assert_eq!((date(feb / DAY), date(a.next(feb) / DAY)), ((2027, 2, 28), (2027, 3, 31)));
        // It rings each time, once after a holiday, and not for a time before it was written.
        let v = settle(&[], Path::new("C:\\n.md"), &["- [ ] water @every day 9:00".into()], now);
        assert_eq!((v[0].at - mon, without(&v[0].line).as_str()), (DAY + 540, "water"));
        let at = |last: i64, now: i64| ringing(v.clone(), last, now).iter().map(|d| d.at - mon).collect::<Vec<_>>();
        assert_eq!((at(mon - 9 * DAY, now), at(now, mon + DAY + 540), at(mon + DAY + 540, mon + DAY + 541), at(mon + DAY + 540, mon + 2 * DAY + 540), at(now, mon + 20 * DAY).len()), (vec![], vec![DAY + 540], vec![], vec![2 * DAY + 540], 1));
        assert_eq!(settle(&v, Path::new("C:\\n.md"), &["- [ ] water @every day 9:00".into()], now + 5 * DAY), v);
    }
    #[test]
    fn tomorrow_stays_the_day_that_was_meant() {
        let (p, a) = (Path::new("C:\\n.md"), number(2026, 12, 7) * DAY);
        let l = |s: &str| vec![s.to_string()];
        let v = settle(&[], p, &l("call @tomorrow 9:00"), a);
        assert_eq!(v[0].at, a + DAY + 540);
        // Read again two days later, also with other words around it.
        assert_eq!(settle(&v, p, &l("call @tomorrow 9:00"), a + 2 * DAY)[0].at, v[0].at);
        assert_eq!(settle(&v, p, &l("call Aya @tomorrow 9:00"), a + 2 * DAY)[0].at, v[0].at);
        // A second one, written later, is another day.
        let two = settle(&v, p, &["call @tomorrow 9:00".into(), "pay @tomorrow 9:00".into()], a + DAY);
        assert_eq!((two[0].at, two[1].at), (v[0].at, v[0].at + DAY));
        assert_eq!(settle(&v, p, &l("call @tomorrow 10:00"), a + DAY)[0].at, a + 2 * DAY + 600);
    }
}
