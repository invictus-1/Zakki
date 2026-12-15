//! Notes locked with a password. The file holds AES-256-GCM, with a key that PBKDF2 (SHA-256, 600,000 rounds) makes from the password.
//! Their text is never written anywhere else: not with the tabs, and not with the undo steps.
use crate::{app::*, doc::{Doc, Then, Why}, find, os, store, tools};
use std::{path::Path, ptr::{null, null_mut}, sync::Arc, time::Duration};
use windows_sys::Win32::Security::Cryptography::*;

const HEAD: &str = "Zakki locked note 1";
const ROUNDS: u64 = 600_000;
/// After this long without a key or a click, locked notes close by themselves.
const PATIENCE: Duration = Duration::from_secs(600);

pub struct Key { salt: [u8; 16], key: [u8; 32] }
impl Drop for Key { fn drop(&mut self) { for b in &mut self.key { unsafe { std::ptr::write_volatile(b, 0); } } } }

fn random(b: &mut [u8]) -> bool { unsafe { BCryptGenRandom(null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) == 0 } }
fn make(pass: &str, salt: [u8; 16]) -> Option<Key> {
    let mut k = Key { salt, key: [0; 32] };
    (unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, pass.as_ptr(), pass.len() as u32, salt.as_ptr(), 16, ROUNDS, k.key.as_mut_ptr(), 32, 0) } == 0).then_some(())?;
    k.key.iter().any(|b| *b != 0).then(|| std::mem::replace(&mut k, Key { salt, key: [0; 32] }))
}
pub fn new(pass: &str) -> Option<Key> { let mut s = [0; 16]; if random(&mut s) { make(pass, s) } else { None } }
/// Turns text into its locked form, or back. The tag proves that nothing was changed.
fn crypt(k: &Key, nonce: &[u8; 12], tag: &mut [u8; 16], from: &[u8], lock: bool) -> Option<Vec<u8>> {
    unsafe {
        let mut h = null_mut();
        if BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut h, null_mut(), 0, k.key.as_ptr(), 32, 0) != 0 { return None; }
        let mut i: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = std::mem::zeroed();
        (i.cbSize, i.dwInfoVersion) = (size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32, 1);
        (i.pbNonce, i.cbNonce, i.pbAuthData, i.cbAuthData, i.pbTag, i.cbTag) = (nonce.as_ptr() as *mut _, 12, HEAD.as_ptr() as *mut _, HEAD.len() as u32, tag.as_mut_ptr(), 16);
        // Room for one byte at least, so that an empty note has an address too.
        let (mut o, mut n) = (vec![0u8; from.len().max(1)], 0);
        let (src, info) = (if from.is_empty() { null() } else { from.as_ptr() }, &i as *const _ as *const _);
        let r = if lock { BCryptEncrypt(h, src, from.len() as u32, info, null_mut(), 0, o.as_mut_ptr(), from.len() as u32, &mut n, 0) } else { BCryptDecrypt(h, src, from.len() as u32, info, null_mut(), 0, o.as_mut_ptr(), from.len() as u32, &mut n, 0) };
        BCryptDestroyKey(h);
        o.truncate(n as usize);
        (r == 0 && o.len() == from.len()).then_some(o)
    }
}
/// What the file gets. Every time with a new nonce.
pub fn seal(k: &Key, text: &str) -> Option<Vec<u8>> {
    let (mut nonce, mut tag) = ([0; 12], [0; 16]);
    if !random(&mut nonce) { return None; }
    let c = crypt(k, &nonce, &mut tag, text.as_bytes(), true)?;
    let b: Vec<u8> = k.salt.iter().chain(&nonce).chain(&tag).chain(&c).copied().collect();
    Some(format!("{HEAD}\r\n{}\r\n", tools::base64(&b)).into_bytes())
}
fn parts(file: &[u8]) -> Option<([u8; 16], [u8; 12], [u8; 16], Vec<u8>)> {
    let b = tools::unbase64(std::str::from_utf8(file).ok()?.strip_prefix(HEAD)?.trim())?;
    Some((b.get(..16)?.try_into().ok()?, b.get(16..28)?.try_into().ok()?, b.get(28..44)?.try_into().ok()?, b[44..].to_vec()))
}
pub fn open_with(k: &Key, file: &[u8]) -> Option<String> { let (s, n, mut t, c) = parts(file)?; if s != k.salt { return None; } String::from_utf8(crypt(k, &n, &mut t, &c, false)?).ok() }
pub fn open(pass: &str, file: &[u8]) -> Option<(Key, String)> { let k = make(pass, parts(file)?.0)?; let t = open_with(&k, file)?; Some((k, t)) }

/// Said in the bar, and where the next try is typed.
pub const WRONG: &str = "That is not the password. Try again.";
impl App {
    /// The first time, the second time, or for a note that is locked already.
    pub fn password(&mut self, kind: Pal) {
        let p = std::mem::take(&mut self.fields[Focus::Pal as usize].s);
        self.fields[Focus::Pal as usize] = Field::default();
        match kind {
            Pal::Lock(false) => { self.pass = p; self.pal(Pal::Lock(true), ""); }
            Pal::Lock(true) => { let first = std::mem::take(&mut self.pass); if first == p { self.lock(&p); } else { self.pal(Pal::Lock(false), ""); self.say("The two passwords are not the same. Try again."); } }
            _ => self.unlock(&p),
        }
    }
    fn lock(&mut self, pass: &str) {
        let i = self.cur;
        // A new note has no desktop copy. Give it a name before checking.
        if self.doc().path.is_none() { self.keep_tab(i, true); }
        let Some(old) = self.doc().path.clone().filter(|p| store::in_notes(p) && self.doc().key.is_none() && !self.doc().shut) else { return self.say("Only notes can be locked") };
        let dirty = self.doc().dirty();
        if self.told("changed", self.doc().id) || self.doc().gone || self.doc().disk.is_none() || (dirty && self.doc().disk != store::disk(&old)) {
            return self.say("The note changed elsewhere. Resolve the changes before locking.");
        }
        let Some(_guard) = crate::stick::finish_before_lock(&old, dirty) else {
            return self.say("Not locked. Check the sticky note for unsaved changes and try again.");
        };
        if dirty {
            if self.doc().disk != store::disk(&old) || !self.write(i, &old) {
                return self.say("Not locked. The changes could not be saved safely.");
            }
        } else {
            self.load(i, None);
        }
        let d = &mut self.tabs[i].d;
        if d.locked || d.hex || d.shut || d.gone || d.dirty() || !store::open(&old, None).is_ok_and(|on_disk| !on_disk.hex && !on_disk.shut && on_disk.buf.all() == d.buf.all()) {
            return self.say("Not locked. Check the latest version of the note first.");
        }
        let stem = old.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let Some(to) = (1..999).map(|n| old.with_file_name(if n == 1 { format!("{stem}.zlock") } else { format!("{stem} {n}.zlock") })).find(|p| !p.exists()) else { return };
        let Some(k) = new(pass) else { return self.say("Windows could not make a key. The note is not locked.") };
        d.key = Some(Arc::new(k));
        // The old file only goes once the new one can be read again.
        let fine = store::save(d, &to).is_ok() && std::fs::read(&to).ok().and_then(|b| open(pass, &b)).is_some_and(|t| t.1 == d.buf.all());
        if !fine { d.key = None; let _ = std::fs::remove_file(&to); return self.say("The note could not be locked"); }
        (d.path, d.own_name, d.kept, d.was) = (Some(to), false, d.rev, None);
        d.paints.clear();
        let id = d.id;
        crate::stick::drop_it(&old);
        crate::past::forget(&old);
        let gone = std::fs::remove_file(&old).is_ok();
        store::forget(id);
        // Tabs of this note that were closed before have its text in their undo steps.
        self.closed.retain(|c| { let mine = store::unpack(&c.0).is_some_and(|(d, _)| d.path.as_ref().is_some_and(|p| find::same(p, &old))); if mine { store::forget(c.1); } !mine });
        self.set.recent.retain(|r| !find::same(r, &old));
        self.set.pins.retain(|r| !find::same(r, &old));
        self.set.save();
        self.notes.retain(|n| !find::same(&n.path, &old));
        self.remind(None);
        self.rename(i);
        self.guard();
        self.read_notes();
        self.after.push(After::Keep);
        let zips = std::fs::read_dir(self.backups()).is_ok_and(|mut d| d.next().is_some());
        if gone { self.tell("shut", id, false, format!("Locked. Without the password nobody can open this note, and Zakki cannot get it back for you. Its name and its pictures can still be seen.{}", if zips { " Backups made before now still have it without a password." } else { "" }), &[("Close it now", "lock-now")]); } else { self.tell("shut", id, true, format!("A locked copy was made, but the old file could not be deleted: {}", old.display()), &[]); }
    }
    fn unlock(&mut self, pass: &str) {
        let i = self.cur;
        let d = &self.tabs[i].d;
        if !d.shut { return; }
        let id = d.id;
        let Some(b) = d.path.as_ref().and_then(|p| std::fs::read(p).inspect_err(store::unread).ok()) else { return self.say("The file could not be read") };
        let Some((k, t)) = open(pass, &b) else { self.say(WRONG); return self.pal(Pal::Unlock, "") };
        self.said = None;
        self.fill_secret(i, Arc::new(k), &t);
        self.hush("shut", id);
        self.guard();
    }
    fn fill_secret(&mut self, i: usize, k: Arc<Key>, t: &str) {
        let d = &mut self.tabs[i].d;
        let (sels, top) = (d.sels.clone(), d.top);
        (d.shut, d.locked, d.part) = (false, false, false);
        d.buf = crate::buf::Buf::new(t);
        d.key = Some(k);
        (d.lang, d.auto, d.enc, d.disk) = (crate::lang::NOTE, false, crate::enc::UTF8, d.path.as_deref().and_then(store::disk));
        d.eol = if t.contains("\r\n") || !t.contains('\n') { crate::enc::Eol::Crlf } else { crate::enc::Eol::Lf };
        let n = d.buf.len();
        d.sels = sels.iter().map(|s| crate::doc::Sel::at(d.buf.floor(s.h.min(n)))).collect();
        d.top = top.min(d.buf.lines() - 1);
        d.rev += 1;
        d.set_saved();
        d.kept = d.rev;
    }
    /// Looks once a minute whether a locked note was left open.
    fn guard(&mut self) { self.used_at = std::time::Instant::now(); self.call(|h| crate::guard(h, true)); }
    /// True while there is something to watch over.
    pub fn watch(&mut self) -> bool { if self.used_at.elapsed() > PATIENCE { self.relock(); } self.tabs.iter().any(|t| t.d.key.is_some()) }
    /// Closes every locked note. What was written is saved first.
    pub fn relock(&mut self) {
        for i in 0..self.tabs.len() {
            if self.tabs[i].d.key.is_none() { continue; }
            self.keep_tab(i, false);
            let d = &self.tabs[i].d;
            let Some(p) = d.path.clone().filter(|_| !d.dirty()) else { self.say("A locked note could not be saved, so it stays open"); continue };
            let Ok(mut n) = store::open(&p, None) else { continue };
            (n.id, n.pinned, n.color, n.rev) = (d.id, d.pinned, d.color, d.rev + 1);
            n.kept = n.rev;
            self.tabs[i].d = n;
            let id = self.tabs[i].d.id;
            self.rename(i);
            self.told_shut(id);
        }
        if matches!(self.over, Over::Pal { .. }) { self.over = Over::None; self.focus = Focus::Page; }
        self.hint = None;
        self.words = None;
        self.outline = Default::default();
        self.every.hits.clear();
        self.forget();
    }
    pub fn told_shut(&mut self, id: u64) { self.tell("shut", id, false, "This note is locked.", &[("Type the password", "unlock")]); }
    /// Takes the password off for good. The note is an ordinary file again.
    pub fn lock_off(&mut self) {
        let i = self.cur;
        let d = &mut self.tabs[i].d;
        let (Some(old), Some(k)) = (d.path.clone(), d.key.take()) else { return };
        let to = store::note_path(&old.file_stem().unwrap_or_default().to_string_lossy(), None);
        if store::save(d, &to).is_err() { d.key = Some(k); return self.say("The lock could not be taken off"); }
        (d.path, d.kept) = (Some(to), d.rev);
        let id = d.id;
        let _ = std::fs::remove_file(&old);
        self.hush("shut", id);
        self.notes.retain(|n| !find::same(&n.path, &old));
        self.rename(i);
        self.read_notes();
        self.after.push(After::Keep);
        self.say("The password is off. This is an ordinary note again.");
    }
    /// A locked note that another program changed, such as one that syncs. True if that is what this tab is.
    pub fn load_secret(&mut self, i: usize) -> bool {
        let d = &mut self.tabs[i].d;
        let Some(p) = d.path.clone().filter(|p| store::secret(p)) else { return false };
        d.disk = store::disk(&p);
        let Some(k) = d.key.clone() else { return true };
        let Ok(b) = std::fs::read(&p).inspect_err(store::unread) else { self.say("This note can't be read right now. Your text here is as it was."); return true };
        match open_with(&k, &b) {
            Some(t) => { let n = d.buf.len(); if t != d.buf.all() { d.apply(vec![(0..n, t)], Then::Stay, Why::Other); } d.set_saved(); d.kept = d.rev; let id = d.id; self.hush("changed", id); }
            None => self.say("This note has another password now. Close it and open it again."),
        }
        true
    }
}
/// A locked note as a tab, before its password is known.
pub fn closed(d: &mut Doc, p: &Path) {
    (d.shut, d.locked, d.part, d.hex, d.auto) = (true, true, true, false, false);
    (d.lang, d.disk, d.key) = (crate::lang::NOTE, store::disk(p), None);
    d.buf = crate::buf::Buf::new("");
    d.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let _ = os::home();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_password_opens_it() {
        let k = new("pässword 日本").unwrap();
        for t in ["", "# Secret\r\n日本 👍"] {
            let (a, b) = (seal(&k, t).unwrap(), seal(&k, t).unwrap());
            assert!(a != b && !String::from_utf8_lossy(&a).contains("Secret"));
            assert_eq!(open("pässword 日本", &a).unwrap().1, t);
            assert!(open("passwort", &a).is_none());
            // A single changed byte is noticed.
            let mut x = parts(&a).unwrap();
            x.2[3] ^= 1;
            let c: Vec<u8> = x.0.iter().chain(&x.1).chain(&x.2).chain(&x.3).copied().collect();
            assert!(open_with(&k, format!("{HEAD}\r\n{}", tools::base64(&c)).as_bytes()).is_none());
        }
        assert!(open("x", b"").is_none() && open("x", b"Zakki locked note 1\r\nAAAA").is_none());
    }
}
