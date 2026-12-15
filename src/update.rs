//! Looks for a newer Zakki on GitHub and fetches its setup. Windows' own curl does the talking, so there is no network code here.
//! A setup only runs if it matches GitHub's SHA-256 and is signed with Zakki's own key.
use crate::{os, problem_list::Problem, problems::Detail, trouble::note};
use std::{io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::Security::Cryptography::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "invictus-1/Zakki";
pub const PAGE: &str = "https://github.com/invictus-1/Zakki/releases";
const SETUP: &str = "Zakki-Setup.exe";
/// The open half of the key that signs releases.
const KEY: &[u8] = include_bytes!("../assets/update.pub");
/// Far more than a setup ever needs.
const MOST: u64 = 100 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Release { pub version: String, sha256: String, pub size: u64, pub news: Vec<String>, pub page: String }
impl Release { fn url(&self) -> String { format!("https://github.com/{REPO}/releases/download/v{}/{SETUP}", self.version) } }
pub enum News { Newest, Out(Release), /** In percent. */ Part(u32), Ready(PathBuf), Failed(String) }

fn number(v: &str) -> Option<(u32, u32, u32)> { let mut n = v.trim_start_matches('v').split('.').map(|p| p.parse().ok()); let v = (n.next()??, n.next()??, n.next()??); n.next().is_none().then_some(v) }

/// A local server that plays GitHub, for trying updates out. Never in a real build.
fn stand_in() -> Option<String> { std::env::var("ZAKKI_UPDATE_FROM").ok().filter(|_| cfg!(debug_assertions)) }
fn mine() -> String { std::env::var("ZAKKI_FAKE_VERSION").ok().filter(|_| cfg!(debug_assertions)).unwrap_or(VERSION.into()) }
fn curl(url: &str, seconds: u32) -> Command {
    let mut c = Command::new(os::windows("System32\\curl.exe"));
    let (url, way) = match stand_in() { Some(base) => (format!("{base}/{}", url.trim_start_matches("https://").split_once('/').map_or("", |p| p.1)), "=http"), None => (url.into(), "=https") };
    // -q first: no settings from a .curlrc. Redirects may not leave HTTPS either.
    c.args(["-q", "-sSL", "--proto", way, "--proto-redir", way, "--max-redirs", "5", "--connect-timeout", "10", "--max-time", &seconds.to_string(), "-A", "Zakki", &url]);
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c
}

/// Asks GitHub, on a thread of its own.
pub fn look(tell: impl Fn(News) + Send + 'static) {
    std::thread::spawn(move || {
        // Test builds stay off the network unless told where to look.
        if cfg!(debug_assertions) && stand_in().is_none() { return tell(News::Failed("This is a test build, so it does not look".into())); }
        tell(match latest() { Ok(Some(r)) if number(&r.version) > number(&mine()) => News::Out(r), Ok(_) => News::Newest, Err(e) => News::Failed(e.into()) });
    });
}
fn latest() -> Result<Option<Release>, &'static str> {
    let out = curl(&format!("https://api.github.com/repos/{REPO}/releases/latest"), 20).args(["--max-filesize", "4000000", "-w", "\n%{http_code}"]).output().map_err(|e| { note(Problem::Reach, &e); "Could not reach GitHub" })?;
    if !out.status.success() { if !offline(out.status.code()) { note(Problem::Reach, Detail::None); } return Err("Could not reach GitHub"); }
    let text = String::from_utf8_lossy(&out.stdout);
    match text.rsplit_once('\n') {
        // A release without a setup is still being made.
        Some((body, "200")) => Ok(parse(body)),
        // Nothing is published yet.
        Some((_, "404")) => Ok(None),
        Some((_, n @ ("403" | "429"))) => { note(Problem::Limit, web(n)); Err("GitHub is busy. Try again in an hour.") }
        n => { note(Problem::Reach, n.map_or(Detail::None, |n| web(n.1))); Err("GitHub did not answer properly") }
    }
}
/// What curl says when there was no connection: a server that wasn't found or didn't answer. That is an ordinary day for
/// a laptop, and Zakki looks by itself, so the problem log leaves it out. Who asks by hand reads it right there.
fn offline(curl: Option<i32>) -> bool { matches!(curl, Some(5 | 6 | 7 | 28)) }
fn web(code: &str) -> Detail { code.trim().parse().map_or(Detail::None, Detail::Http) }
/// Why a file didn't come, from how curl ended and the last answer from the web.
fn missed(curl: Option<i32>, answer: &str) {
    if !offline(curl) { let (p, d) = why(curl, answer); note(p, d); }
}
fn why(curl: Option<i32>, answer: &str) -> (Problem, Detail) {
    match (curl, answer.trim()) {
        (Some(22), "403" | "429") => (Problem::Limit, web(answer)),
        (Some(22), _) => (Problem::Reach, web(answer)),
        // It could not write, or there was more than a setup can be.
        (Some(23), _) => (Problem::Disk, Detail::None),
        (Some(63), _) => (Problem::Refused, Detail::None),
        _ => (Problem::Cut, Detail::None),
    }
}
/// A text value from GitHub's JSON. Quotes inside a text always have a backslash, so release notes can never look like a name.
fn value(json: &str, name: &str) -> Option<String> {
    let s = json.split_once(&format!("\"{name}\":"))?.1.trim_start().strip_prefix('"')?;
    let (mut out, mut it) = (String::new(), s.chars());
    loop {
        match it.next()? {
            '"' => return Some(out),
            '\\' => match it.next()? { 'n' => out.push('\n'), 'r' => {} 't' => out.push(' '), 'u' => { let h: String = it.by_ref().take(4).collect(); out.push(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).unwrap_or(' ')); } c => out.push(c) },
            c => out.push(c),
        }
    }
}
fn parse(json: &str) -> Option<Release> {
    let (a, b, c) = number(value(json, "tag_name")?.strip_prefix('v')?)?;
    let mut r = Release { version: format!("{a}.{b}.{c}"), sha256: String::new(), size: 0, news: vec![], page: String::new() };
    r.page = format!("{PAGE}/tag/v{}", r.version);
    // The address is ours, not GitHub's. A file's size and SHA-256 come shortly before it.
    let at = json.find(&format!("\"{}\"", r.url()))?;
    let before = &json[..at];
    let before = &before[..before.rfind("\"browser_download_url\"")?];
    let before = &before[before.rfind("\"browser_download_url\"").unwrap_or(0)..];
    r.sha256 = value(&before[before.rfind("\"digest\":")?..], "digest")?.strip_prefix("sha256:")?.to_lowercase();
    r.size = before[before.rfind("\"size\":")? + 7..].trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    if r.sha256.len() != 64 || r.size == 0 || r.size > MOST { return None; }
    // What is new: the release notes' list.
    r.news = value(json, "body").unwrap_or_default().lines().filter_map(|l| l.trim().strip_prefix("- ").or(l.trim().strip_prefix("* "))).map(|l| crate::md::plain(l).chars().take(160).collect()).filter(|l: &String| !l.is_empty()).take(8).collect();
    Some(r)
}

/// The version inside a setup. Its signature covers this, but not what GitHub calls the release: an old setup must not come back as a new one.
fn inside(f: &Path) -> Option<(u32, u32, u32)> { version_in(&std::fs::read(f).ok()?) }
fn version_in(b: &[u8]) -> Option<(u32, u32, u32)> {
    let n = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let i = memchr::memmem::rfind(b, &[0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0])?;
    let (hi, lo) = (n(i + 8)?, n(i + 12)?);
    Some((hi >> 16, hi & 0xffff, lo >> 16))
}
fn right(f: &Path, v: &str) -> bool { stand_in().is_some() || inside(f).is_some() && inside(f) == number(v) }
fn folder() -> PathBuf { os::home().join("update") }
/// Downloads the setup and checks it, on a thread of its own.
pub fn get(r: Release, tell: impl Fn(News) + Send + 'static) {
    std::thread::spawn(move || {
        let dir = folder();
        let file = dir.join(format!("Zakki-Setup-{}.exe", r.version));
        // Fetched the last time, and still good.
        if std::fs::read(&file).is_ok_and(|b| os::hex(&os::sha256(&b)) == r.sha256) && genuine(&file) && right(&file, &r.version) { return tell(News::Ready(file)); }
        let _ = std::fs::remove_dir_all(&dir);
        let go = || -> Result<(), &'static str> {
            let lost = |e: std::io::Error| { note(Problem::Reach, &e); "Could not reach GitHub" };
            std::fs::create_dir_all(&dir).map_err(|e| { note(Problem::Disk, &e); "The update could not be saved" })?;
            let mut c = curl(&r.url(), 900).args(["-f", "-w", "%{http_code}", "--max-filesize", &MOST.to_string(), "-o"]).arg(&file).stdout(Stdio::piped()).spawn().map_err(lost)?;
            let mut shown = 0;
            let done = loop {
                if let Some(s) = c.try_wait().map_err(lost)? { break s; }
                let p = (std::fs::metadata(&file).map_or(0, |m| m.len()) * 100 / r.size).min(99) as u32;
                if p != shown { shown = p; tell(News::Part(p)); }
                std::thread::sleep(Duration::from_millis(60));
            };
            let sig = curl(&format!("{}.sig", r.url()), 60).args(["-f", "-w", "%{http_code}", "--max-filesize", "4096", "-o"]).arg(sig_of(&file)).output();
            let stopped = "The download stopped";
            if !done.success() { let mut s = String::new(); let _ = c.stdout.take().map(|o| o.take(16).read_to_string(&mut s)); missed(done.code(), &s); return Err(stopped); }
            match sig { Ok(o) if o.status.success() => {} Ok(o) => { missed(o.status.code(), &String::from_utf8_lossy(&o.stdout)); return Err(stopped); } Err(e) => { lost(e); return Err(stopped); } }
            let refused = |say| { note(Problem::Refused, Detail::None); Err(say) };
            let damaged = "The download was damaged, so it was deleted";
            // An antivirus may have taken it away.
            let b = std::fs::read(&file).map_err(|e| { note(Problem::Disk, &e); damaged })?;
            if os::hex(&os::sha256(&b)) != r.sha256 { return refused(damaged); }
            if !genuine(&file) { return refused("The update is not signed by Zakki, so it was deleted"); }
            if !right(&file, &r.version) { return refused("The update is not the version it says, so it was deleted"); }
            Ok(())
        };
        match go() { Ok(()) => { tell(News::Part(100)); tell(News::Ready(file)); } Err(e) => { let _ = std::fs::remove_dir_all(&dir); tell(News::Failed(e.into())); } }
    });
}
/// Starts the setup, which waits for Zakki to close. `again` opens it afterwards.
pub fn go(setup: &Path, again: bool) -> bool {
    // An antivirus may have taken it away, or keep it shut. What is checked is what was read through a handle that lets
    // nobody write, rename or delete the file, and that stays open until the setup has started: so it is what starts.
    use std::os::windows::fs::OpenOptionsExt;
    let r = std::fs::OpenOptions::new().read(true).share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ).open(setup).and_then(|mut f| {
        let mut b = vec![];
        f.read_to_end(&mut b)?;
        let r = if genuine_in(setup, &b) && (stand_in().is_some() || version_in(&b) > number(VERSION)) { os::launch(setup, if again { "--update" } else { "--update --silent" }).map(|_| true) } else { Ok(false) };
        drop(f);
        r
    });
    match r { Ok(true) => return true, Ok(false) => note(Problem::Refused, Detail::None), Err(e) => note(Problem::SetupStart, &e) }
    false
}
/// A setup that brought this version, or an older one, is done with.
pub fn tidy() { for f in std::fs::read_dir(folder()).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().into_owned(); if n.strip_prefix("Zakki-Setup-").and_then(|v| number(v.strip_suffix(".sig").unwrap_or(v).strip_suffix(".exe")?)) <= number(VERSION) { let _ = std::fs::remove_file(f.path()); } } let _ = std::fs::remove_dir(folder()); }

// ---- the signature: ECDSA P-256 by Windows itself ----

fn sig_of(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_os_string(); s.push(".sig"); s.into() }
pub fn genuine(setup: &Path) -> bool { std::fs::read(setup).is_ok_and(|b| genuine_in(setup, &b)) }
/// The same, for what was read already.
fn genuine_in(setup: &Path, b: &[u8]) -> bool {
    let own = std::env::var_os("ZAKKI_UPDATE_KEY").filter(|_| cfg!(debug_assertions)).and_then(|p| std::fs::read(p).ok());
    std::fs::read(sig_of(setup)).is_ok_and(|s| verify(own.as_deref().unwrap_or(KEY), b, &s))
}
fn verify(key: &[u8], data: &[u8], sig: &[u8]) -> bool {
    if key.len() != 72 || sig.len() != 64 { return false; }
    let h = os::sha256(data);
    unsafe {
        let mut k = null_mut();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), BCRYPT_ECCPUBLIC_BLOB, &mut k, key.as_ptr(), key.len() as u32, 0) != 0 { return false; }
        let ok = BCryptVerifySignature(k, null(), h.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        BCryptDestroyKey(k);
        ok
    }
}
fn new_key() -> Option<(Vec<u8>, Vec<u8>)> {
    unsafe {
        let mut k = null_mut();
        if BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut k, 256, 0) != 0 || BCryptFinalizeKeyPair(k, 0) != 0 { return None; }
        let out = |kind| { let (mut b, mut n) = (vec![0u8; 200], 0); (BCryptExportKey(k, null_mut(), kind, b.as_mut_ptr(), 200, &mut n, 0) == 0).then(|| { b.truncate(n as usize); b }) };
        let r = out(BCRYPT_ECCPRIVATE_BLOB).zip(out(BCRYPT_ECCPUBLIC_BLOB));
        BCryptDestroyKey(k);
        r
    }
}
fn sign(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let h = os::sha256(data);
    unsafe {
        let mut k = null_mut();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), BCRYPT_ECCPRIVATE_BLOB, &mut k, key.as_ptr(), key.len() as u32, 0) != 0 { return None; }
        let (mut s, mut n) = (vec![0u8; 64], 0);
        let ok = BCryptSignHash(k, null(), h.as_ptr(), 32, s.as_mut_ptr(), 64, &mut n, 0) == 0 && n == 64;
        BCryptDestroyKey(k);
        ok.then_some(s)
    }
}
/// For making releases. The secret half stays in the maker's own folder: `--new-key`, `--sign <setup>`.
pub fn from_args(a: &[String]) -> Option<i32> {
    if !cfg!(debug_assertions) { return None; }
    let secret = PathBuf::from(std::env::var_os("USERPROFILE")?).join(".zakki-release").join("update.key");
    match a.get(1)?.as_str() {
        "--new-key" => { if secret.exists() { return Some(2); } let (s, p) = new_key()?; std::fs::create_dir_all(secret.parent()?).ok()?; Some((std::fs::write(&secret, s).is_err() || std::fs::write(a.get(2)?, p).is_err()) as i32) }
        "--sign" => { let f = Path::new(a.get(2)?); let s = sign(&std::fs::read(&secret).ok()?, &std::fs::read(f).ok()?)?; std::fs::write(sig_of(f), s).ok()?; Some(!(genuine(f) && right(f, VERSION)) as i32) }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Not a test by itself: `what_fails_is_noted` starts it, with a stand-in for GitHub.
    #[test]
    #[ignore]
    fn another_zakki() {
        if std::env::var_os("ZAKKI_TEST_HOME").is_none() { return; }
        crate::trouble::start(true);
        let dir = os::home();
        if std::env::var("ZAKKI_TEST_AS").unwrap() == "offline" { assert!(latest().is_err()); assert!(crate::trouble::page().list.is_empty()); return os::did_it(); }
        assert_eq!([latest().err(), latest().err(), latest().err()], [Some("GitHub did not answer properly"), Some("GitHub is busy. Try again in an hour."), Some("Could not reach GitHub")]);
        assert_eq!(latest(), Ok(None));
        let fetch = || {
            let (s, r) = std::sync::mpsc::channel();
            get(Release { version: "9.9.9".into(), sha256: "0".repeat(64), size: 3, news: vec![], page: String::new() }, move |n| { let _ = s.send(n); });
            r.iter().find_map(|n| if let News::Failed(e) = n { Some(e) } else { assert!(matches!(n, News::Part(_))); None }).unwrap()
        };
        assert_eq!([fetch(), fetch(), fetch()], ["The download stopped", "The download stopped", "The download was damaged, so it was deleted"]);
        std::fs::write(folder(), "").unwrap();
        assert_eq!(fetch(), "The update could not be saved");
        assert!(!go(&dir.join("diary.exe"), true));
        let mut v: Vec<_> = crate::trouble::page().list.into_iter().map(|p| (p.code, p.detail)).collect();
        v.sort();
        let want = [(30, ""), (30, "web answer 404"), (30, "web answer 500"), (31, "web answer 403"), (32, ""), (33, "Windows error 183"), (34, ""), (35, "Windows error 2")];
        assert_eq!(v, want.map(|w| (w.0, w.1.to_string())));
        os::did_it();
    }
    #[test]
    fn what_fails_is_noted() {
        use std::io::Write;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            // One for each time that curl asks. An empty one hangs up, and a file comes with its signature.
            let say = |code: &str, n: usize, body: &str| format!("HTTP/1.1 {code} x\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{body}");
            let all = [say("500", 5, "diary"), say("403", 0, ""), String::new(), say("404", 0, ""), say("404", 0, ""), say("404", 0, ""), say("200", 300, "abc"), say("200", 1, "s"), say("200", 3, "abc"), say("200", 1, "s")];
            for a in all { let (mut s, _) = l.accept().unwrap(); let mut b = [0; 4096]; let _ = s.read(&mut b); let _ = s.write_all(a.as_bytes()); }
        });
        os::again("update::tests::another_zakki", "github", &[("ZAKKI_UPDATE_FROM", &at)]);
        os::again("update::tests::another_zakki", "offline", &[("ZAKKI_UPDATE_FROM", "http://127.0.0.1:1")]);
        assert_eq!([why(Some(23), "200").0, why(Some(63), "200").0, why(Some(22), "429").0, why(None, "").0], [Problem::Disk, Problem::Refused, Problem::Limit, Problem::Cut]);
    }
    #[test]
    fn reads_a_release() {
        let h = "a".repeat(64);
        let j = format!(r#"{{"tag_name": "v1.2.0", "assets": [{{"size": 5, "digest": "sha256:{0}", "browser_download_url": "https://github.com/{REPO}/releases/download/v1.2.0/other.zip"}}, {{"size": 300, "digest": "sha256:{h}", "browser_download_url": "https://github.com/{REPO}/releases/download/v1.2.0/Zakki-Setup.exe"}}], "body": "Hi\r\n- **Faster** \"search\"\r\n* Two\r\n"}}"#, "b".repeat(64));
        let r = parse(&j).unwrap();
        assert_eq!((r.version.as_str(), r.size, r.sha256, r.news), ("1.2.0", 300, h, vec!["Faster \"search\"".to_string(), "Two".into()]));
        assert!(parse(&j.replace("v1.2.0\",", "v1.2\",")).is_none() && parse(&j.replace("Zakki-Setup", "Other")).is_none());
        assert!(number("1.10.0") > number("1.9.9") && number("1.2.3.4").is_none());
    }
    /// What `go` holds open while the setup starts: the setup can still start, and nothing can change or swap it.
    #[test]
    fn a_held_setup_still_starts_and_cannot_change() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("zakki held {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Zakki-Setup-9.9.9.exe");
        std::fs::copy(os::windows("System32\\cmd.exe"), &exe).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ).open(&exe).unwrap();
        assert!(std::fs::OpenOptions::new().write(true).open(&exe).is_err(), "written over");
        assert!(std::fs::rename(&exe, dir.join("other.exe")).is_err() && std::fs::remove_file(&exe).is_err(), "swapped");
        assert!(std::fs::rename(&dir, dir.with_extension("moved")).is_err(), "its folder swapped");
        assert_eq!(os::run_out(&exe, "/c exit 7", 10_000), Some(7), "it starts");
        drop(held);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn only_a_genuine_setup_passes() {
        let (s, p) = new_key().unwrap();
        let g = sign(&s, b"setup").unwrap();
        assert!(verify(&p, b"setup", &g) && !verify(&p, b"setuq", &g) && !verify(&new_key().unwrap().1, b"setup", &g) && !verify(&[], b"setup", &g) && !verify(&p, b"setup", &g[..60]));
    }
}
