//! Sums in the text: after `12*4=` the answer is offered. It is only ever added behind the sum.

fn part(c: char) -> bool { c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' | '×' | '÷' | '−' | '·' | ' ' | '\u{a0}' | '\'') }
fn number(c: char) -> bool { c.is_ascii_digit() || matches!(c, '.' | ',' | '\'') }

/// The answer to the sum that the line ends with. The line has to end with `=`.
pub fn offered(line: &str) -> Option<String> {
    let before = line.trim_end_matches(' ').strip_suffix('=')?;
    let from = before.char_indices().rev().take_while(|c| part(c.1)).last()?.0;
    let mut s = before[from..].trim_start();
    // Only the end of something else: v1.2*3= or a-1*2=.
    if before[..before.len() - s.len()].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | ')' | ']' | '"' | '=' | '<' | '>' | '!' | '#' | '&' | '~' | '|')) { return None; }
    let head = &before[..before.len() - s.len()];
    // So long that its start is not here, or a sum that goes on from a word: "rent + 50 + 20=".
    if from == 0 && line.len() > 380 || !head.trim().is_empty() && (s.starts_with(['+', '*', '/', '×', '÷', '·', '^', '%']) || s.starts_with("- ") || s.starts_with("− ")) { return None; }
    // A list or a date is not a part of the sum: "- 3*4=", "1. 3*4=".
    if let Some(r) = s.strip_prefix("- ").or_else(|| s.strip_prefix("+ ")).or_else(|| s.strip_prefix("* ")).or_else(|| s.split_once(". ").filter(|r| r.0.chars().all(|c| c.is_ascii_digit())).map(|r| r.1)) { s = r; }
    let a = answer(s)?;
    // As much room behind the = as there is before it.
    Some(if before.ends_with(' ') && line.ends_with('=') { format!(" {a}") } else { a })
}
/// What a sum comes to, written the way its numbers are written.
pub fn answer(s: &str) -> Option<String> {
    let s = s.trim();
    if s.len() > 300 || !s.chars().all(part) { return None; }
    // 2026-12-07 and 12/07/2026 are dates.
    let d: Vec<&str> = s.split(['-', '/', '.']).collect();
    if d.len() == 3 && d.iter().all(|p| !p.is_empty() && p.len() <= 4 && p.chars().all(|c| c.is_ascii_digit())) && (d[0].len() == 4 || d[2].len() == 4) && d[1].len() <= 2 { return None; }
    let comma = comma(s)?;
    let mut p = Sum { v: s.chars().filter(|c| !matches!(c, ' ' | '\u{a0}')).collect(), i: 0, comma, done: 0, deep: 0 };
    // Two numbers with only a space between them are not one number.
    if s.split([' ', '\u{a0}']).filter(|w| !w.is_empty()).collect::<Vec<_>>().windows(2).any(|w| w[0].ends_with(number) && w[1].starts_with(number)) { return None; }
    let v = p.plus()?;
    if p.i < p.v.len() || p.done == 0 { return None; }
    let t = write(v)?;
    Some(if comma { t.replace('.', ",") } else { t })
}
/// Whether the comma is the point in these numbers. Nothing if they do not agree.
fn comma(s: &str) -> Option<bool> {
    let mut say = None;
    for n in s.split(|c| !number(c)).filter(|n| !n.is_empty()) {
        let (c, p) = (n.rfind(','), n.rfind('.'));
        let three = |i: usize, ch: char| { let mut g = n.split(ch); g.next().is_some_and(|f| (1..=3).contains(&f.len()) && f != "0") && g.all(|g| g.len() == 3) && i > 0 };
        let this = match (c, p) { (Some(c), Some(p)) => Some(c > p), (Some(c), None) if !three(c, ',') => Some(true), (None, Some(_)) => Some(false), _ => None };
        // 1.234,5 says for sure what 1.234 alone does not.
        match (say, this) { (Some(a), Some(b)) if a != b => return None, (None, Some(b)) => say = Some(b), _ => {} }
    }
    Some(say.unwrap_or(false))
}
/// At most ten places behind the point, and nothing that is too big to be exact.
fn write(v: f64) -> Option<String> {
    if !v.is_finite() || v.abs() >= 1e15 || v != 0.0 && v.abs() < 1e-9 { return None; }
    let whole = v.abs().max(1.0).log10().floor() as usize + 1;
    let t = format!("{v:.*}", 10.min(15 - whole.min(15)));
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    Some(if t == "-0" { "0".into() } else { t.into() })
}
struct Sum { v: Vec<char>, i: usize, comma: bool, done: usize, deep: usize }
impl Sum {
    fn next(&mut self, of: &str) -> Option<char> { let c = *self.v.get(self.i)?; if of.contains(c) { self.i += 1; Some(c) } else { None } }
    fn plus(&mut self) -> Option<f64> {
        let mut a = self.times()?.0;
        while let Some(c) = self.next("+-−") {
            let (b, share) = self.times()?;
            // 200 + 10% is 220, as on a calculator.
            let b = if share { a * b } else { b };
            a = if c == '+' { a + b } else { a - b };
            self.done += 1;
        }
        Some(a)
    }
    /// The number, and whether it is only a share such as 10%.
    fn times(&mut self) -> Option<(f64, bool)> {
        let (mut a, mut share) = self.sign()?;
        while let Some(c) = self.next("*/×÷·") { let b = self.sign()?.0; a = if matches!(c, '*' | '×' | '·') { a * b } else if b == 0.0 { return None } else { a / b }; share = false; self.done += 1; }
        Some((a, share))
    }
    fn sign(&mut self) -> Option<(f64, bool)> { match self.next("+-−") { Some(c) => { self.deep += 1; if self.deep > 60 { return None; } let v = self.sign()?; self.deep -= 1; Some((if c == '+' { v.0 } else { -v.0 }, v.1)) } None => self.power() } }
    fn power(&mut self) -> Option<(f64, bool)> {
        let mut a = self.one()?;
        if self.next("^").is_some() { self.deep += 1; if self.deep > 60 { return None; } a = a.powf(self.sign()?.0); self.deep -= 1; self.done += 1; return Some((a, false)); }
        if self.next("%").is_some() { return Some((a / 100.0, true)); }
        Some((a, false))
    }
    fn one(&mut self) -> Option<f64> {
        if self.next("(").is_some() { self.deep += 1; if self.deep > 60 { return None; } let v = self.plus()?; self.deep -= 1; self.next(")")?; return Some(v); }
        let from = self.i;
        while self.v.get(self.i).is_some_and(|c| number(*c)) { self.i += 1; }
        let s: String = self.v[from..self.i].iter().collect();
        let (point, between) = if self.comma { (',', '.') } else { ('.', ',') };
        let (whole, rest) = s.split_once(point).unwrap_or((&s, ""));
        if rest.contains([',', '.', '\'']) { return None; }
        // The marks between thousands have to stand where they belong.
        for m in [between, '\''] { if whole.contains(m) && !(whole.split(m).next().is_some_and(|f| (1..=3).contains(&f.len())) && whole.split(m).skip(1).all(|g| g.len() == 3)) { return None; } }
        let whole: String = whole.chars().filter(|c| c.is_ascii_digit()).collect();
        if whole.is_empty() && rest.is_empty() || whole.len() + rest.len() > 15 { return None; }
        format!("0{whole}.{rest}0").parse().ok()
    }
}

/// So that a test sees a crash in this file.
#[cfg(test)]
pub fn crash() { panic!("hunter2"); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works_out_sums() {
        for (s, a) in [("12*4", "48"), ("0.1+0.2", "0.3"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("10/4", "2.5"), ("10/3", "3.3333333333"), ("-3 - -4", "1"), ("2^10", "1024"), ("-2^2", "-4"), ("2^3^2", "512"), ("200+10%", "220"), ("80 - 25%", "60"), ("50*20%", "10"), ("12,5*2", "25"), ("12,5+1", "13,5"), ("1,200+1", "1201"), ("1.200,50 + 1", "1201,5"), ("1,200.50*2", "2401"), ("3 × 4 ÷ 2", "6"), ("19.99*3", "59.97"), ("1-1", "0"), ("1'000+1", "1001"), ("0,125*2", "0,25"), ("999999999999*10", "9999999999990")] { assert_eq!(answer(s).as_deref(), Some(a), "{s}"); }
        for s in ["12", "", "1/0", "2+", "*3", "(1+2", "1+2)", "2026-12-07", "07/12/2026", "7.12.2026", "1 2+3", "1,5+2.5", "1.2.3+4", "9^99", "1,23,4+1", "()", "%", "5%", "99999999999999999+1"] { assert_eq!(answer(s), None, "{s}"); }
        assert!(answer(&"(".repeat(299)).is_none() && answer(&"-".repeat(299)).is_none());
        for (s, a) in [("12*4=", Some("48")), ("12 * 4 =", Some(" 48")), ("12 * 4 = ", Some("48")), ("Tea: 3*2.50=", Some("7.5")), ("- 3*4=", Some("12")), ("1. 3*4=", Some("12")), ("two 日本 3+4=", Some("7")), ("price 12*4", None), ("x=", None), ("a1+2=", None), ("v1.2*3=", None), ("1+1==", None), ("=", None), ("2026-12-07=", None), ("$5*3=", Some("15"))] { assert_eq!(offered(s).as_deref(), a, "{s}"); }
    }
}
