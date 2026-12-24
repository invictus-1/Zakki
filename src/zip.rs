//! A backup of every note in one zip file, when the person asks or once a week. Any program can open it.
//! Nothing is packed smaller: notes are tiny, and pictures are packed already. Locked notes stay locked in it.
use crate::words::tr;
use crate::{app::*, day, find, os, problem_list::Problem, trouble};
use std::{fs, io, path::{Path, PathBuf}};

/// How many weekly ones are kept.
const KEEP: usize = 8;

fn crc(b: &[u8]) -> u32 {
    const T: [u32; 256] = { let mut t = [0; 256]; let mut n = 0; while n < 256 { let (mut c, mut k) = (n as u32, 0); while k < 8 { c = if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; k += 1; } t[n] = c; n += 1; } t };
    !b.iter().fold(!0u32, |c, x| T[((c ^ *x as u32) & 255) as usize] ^ (c >> 8))
}
/// Every file under a folder, with its name in the zip. Links to other places are not followed.
fn files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut v = vec![];
    find::files(root, "", &false.into(), |p| { let n = p.strip_prefix(root).map(|n| n.to_string_lossy().replace('\\', "/")).unwrap_or_default(); if !n.is_empty() && !n.ends_with("~zakki") { v.push((n, p)); } });
    v
}
/// Writes a zip. Gives how many files are in it, and how many could not be read.
pub fn pack(root: &Path, to: &Path) -> io::Result<(usize, usize)> {
    let v = files(root);
    if v.is_empty() { return Err(io::ErrorKind::NotFound.into()); }
    let mut done = (0, 0);
    os::write(to, true, |w| {
        let (mut at, mut list, mut bad) = (0u64, vec![], 0);
        let mut n = 0usize;
        for (name, p) in &v {
            let Ok(b) = fs::read(p) else { bad += 1; continue };
            // Beyond this a zip needs another form, which old programs cannot read.
            if n == 65_534 || name.len() > 60_000 || at + b.len() as u64 + (list.len() + name.len()) as u64 * 2 + 1000 > u32::MAX as u64 { return Err(io::ErrorKind::FileTooLarge.into()); }
            let (y, m, d, t) = fs::metadata(p).and_then(|m| m.modified()).map_or((1980, 1, 1, 0), |s| { let ago = s.elapsed().map_or(0, |e| e.as_secs() as i64 / 60); let t = day::now() - ago; let (y, m, d) = day::date(t.div_euclid(day::DAY)); (y.clamp(1980, 2107), m, d, t.rem_euclid(day::DAY)) });
            // Names in UTF-8, stored as it is, the time, the check and the sizes.
            let mut h = vec![];
            for x in [20u16, 1 << 11, 0, ((t / 60) << 11 | (t % 60) << 5) as u16, ((y - 1980) << 9 | m << 5 | d) as u16] { h.extend(x.to_le_bytes()); }
            for x in [crc(&b), b.len() as u32, b.len() as u32] { h.extend(x.to_le_bytes()); }
            for x in [name.len() as u16, 0] { h.extend(x.to_le_bytes()); }
            w.write_all(b"PK\x03\x04")?;
            w.write_all(&h)?;
            w.write_all(name.as_bytes())?;
            w.write_all(&b)?;
            list.extend(b"PK\x01\x02\x14\0");
            list.extend(&h);
            list.extend([0; 10]);
            list.extend((at as u32).to_le_bytes());
            list.extend(name.as_bytes());
            at += 30 + (name.len() + b.len()) as u64;
            n += 1;
        }
        if n == 0 { return Err(io::ErrorKind::PermissionDenied.into()); }
        w.write_all(&list)?;
        w.write_all(b"PK\x05\x06\0\0\0\0")?;
        for _ in 0..2 { w.write_all(&(n as u16).to_le_bytes())?; }
        for x in [list.len() as u32, at as u32] { w.write_all(&x.to_le_bytes())?; }
        w.write_all(&[0, 0])?;
        done = (n, bad);
        Ok(())
    })?;
    Ok(done)
}
fn name(n: i64) -> String { let (y, m, d) = day::date(n); format!("Zakki notes {y}-{m:02}-{d:02}") }
/// Whether Zakki made this one by itself. One that was asked for has the time in its name, and is never deleted.
fn weekly(n: &str) -> bool { n.len() == 26 && n.starts_with("Zakki notes ") && n.ends_with(".zip") && n[12..22].bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() }) }
fn thin(dir: &Path) {
    let mut v: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| n.is_ascii() && weekly(n)).collect();
    v.sort();
    for n in v.iter().rev().skip(KEEP) { let _ = fs::remove_file(dir.join(n)); }
}

impl App {
    pub fn backups(&self) -> PathBuf { self.set.backup_to.clone().unwrap_or_else(|| if cfg!(test) || std::env::var_os("ZAKKI_HOME").is_some() { os::home().join("backups") } else { os::documents().join("Zakki backups") }) }
    /// In the background. `own`: Zakki's own idea, once a week.
    pub fn back_up(&mut self, own: bool) {
        if own && (!self.set.backup || self.alone || self.quick || (0..7).contains(&(day::today() - self.set.backed))) { return; }
        if self.backing { return; }
        self.keep(false);
        let (dir, root) = (self.backups(), os::notes().to_path_buf());
        if crate::place::within(&dir, &root) { return self.say(tr("Choose a folder for backups that is not inside your notes")); }
        self.backing = true;
        if !own { self.say(tr("Backing up your notes")); }
        let (s, w) = (self.send.clone(), wake(self.window));
        std::thread::spawn(move || {
            let now = day::now();
            let to = dir.join(format!("{}{}.zip", name(now.div_euclid(day::DAY)), if own { String::new() } else { format!(" {:02}.{:02}", now.rem_euclid(day::DAY) / 60, now % 60) }));
            let r = fs::create_dir_all(&dir).and_then(|_| pack(&root, &to));
            if own && r.is_ok() { thin(&dir); }
            let _ = s.send(Msg::Backed(to, own, r));
            w();
        });
    }
    pub fn backed(&mut self, p: PathBuf, own: bool, r: io::Result<(usize, usize)>) {
        self.backing = false;
        if self.said.as_ref().is_some_and(|s| crate::words::is(&s.0, "Backing up your notes")) { self.said = None; }
        match r {
            Ok((n, bad)) => {
                self.set.backed = day::today();
                self.save_set();
                self.hush("backup", 0);
                let lost = if bad == 0 { String::new() } else { count!("{n} files could not be read and are not in it.", bad) };
                if own && bad == 0 { return; }
                let text = crate::words::sentences(&[&count!("{n} files from your notes are in “{name}”.", n, name = p.file_name().unwrap_or_default().to_string_lossy()), &lost]);
                if self.set.backup { self.tell("backup", 0, bad > 0, text, &[(tr("Show it"), "backup-show")]); } else { self.tell("backup", 0, bad > 0, text, &[(tr("Show it"), "backup-show"), (tr("Do this every week"), "backup-weekly")]); }
            }
            // A chosen folder that isn't there is on a drive that is away, not empty.
            Err(e) if e.kind() == io::ErrorKind::NotFound && !os::notes().is_dir() && os::notes() != os::first_notes() => { trouble::note(Problem::Backup, &e); self.tell("backup", 0, true, fill!("Your notes were not backed up: their folder can't be reached. Check that the drive with {path} is connected.", path = os::notes().display()), &[(tr("Choose another folder"), "notes-place")]) }
            Err(e) if e.kind() == io::ErrorKind::NotFound && !files(os::notes()).iter().any(|_| true) => if !own { self.say(tr("There are no notes to back up yet")); },
            Err(e) if e.kind() == io::ErrorKind::FileTooLarge => self.tell("backup", 0, true, tr("Your notes are too big for one zip file. Copy their folder instead."), &[(tr("Show the folder"), "notes-folder")]),
            Err(e) => { trouble::note(Problem::Backup, &e); self.tell("backup", 0, true, fill!("Your notes were not backed up: {why}.", why = why(&e)), &[(tr("Choose another folder"), "backup-place")]) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zip_holds_every_note() {
        assert_eq!(crc(b"123456789"), 0xCBF43926);
        let t = std::env::temp_dir().join(format!("zakki zip {}", std::process::id()));
        fs::create_dir_all(t.join("in/Pictures")).unwrap();
        fs::write(t.join("in/日本.md"), "# 日本\r\n").unwrap();
        fs::write(t.join("in/Pictures/a.png"), [0u8, 255, 1]).unwrap();
        fs::write(t.join("in/empty.md"), "").unwrap();
        let z = t.join("a.zip");
        assert_eq!(pack(&t.join("in"), &z).unwrap(), (3, 0));
        let b = fs::read(&z).unwrap();
        let n = b.len();
        let num = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((&b[n - 22..n - 18], num(n - 10) + num(n - 6)), (&b"PK\x05\x06"[..], n - 22));
        assert!(b.windows(19).any(|w| w == "Pictures/a.png\0\u{0}".as_bytes()) || b.windows(14).any(|w| w == b"Pictures/a.png"));
        assert!(pack(&t.join("none"), &z).is_err() && fs::read(&z).unwrap() == b);
        // Only its own old ones go, and never one that was asked for.
        for d in 10..22 { fs::write(t.join(format!("Zakki notes 2026-01-{d}.zip")), "x").unwrap(); }
        for n in ["Zakki notes 2026-01-01 09.00.zip", "Zakki notes 2026-01-xx.zip", "My notes 2026-01-01.zip"] { fs::write(t.join(n), "x").unwrap(); }
        thin(&t);
        let left = fs::read_dir(&t).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "zip")).count();
        assert_eq!((left, t.join("Zakki notes 2026-01-14.zip").exists(), t.join("Zakki notes 2026-01-13.zip").exists()), (KEEP + 4, true, false));
        let _ = fs::remove_dir_all(&t);
    }
}
