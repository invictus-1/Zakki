//! Notes locked with a password. The file holds AES-256-GCM, with a key that PBKDF2 (SHA-256, 600,000 rounds) makes from the password.
//! Their text is never written anywhere else: not with the tabs, and not with the undo steps.
use crate::words::{key, sentences, tr};
use crate::{app::*, doc::{Doc, Then, Why}, find, os, store, tools};
use std::{path::Path, ptr::{null, null_mut}, sync::Arc, time::Duration};
use windows_sys::Win32::Security::Cryptography::*;

const HEAD: &str = "Zakki locked note 1";
const ROUNDS: u64 = 600_000;
/// After this long without a key or a click, locked notes close by themselves.
const PATIENCE: Duration = Duration::from_secs(600);
/// So often a locked file is tried, not quite a second apart, before its words go into a second one.
const TRIES: u8 = 3;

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

/// What a locked file holds now. A key that doesn't open it is an error, never an empty note.
pub fn now(p: &Path, k: &Key) -> std::io::Result<String> {
    let mut r = std::fs::read(p);
    // Another program may have it for a moment.
    for _ in 0..8 { if !matches!(&r, Err(e) if e.kind() != std::io::ErrorKind::NotFound) { break; } std::thread::sleep(Duration::from_millis(40)); r = std::fs::read(p); }
    open_with(k, &r?).ok_or_else(|| std::io::ErrorKind::InvalidData.into())
}
/// Where a second locked note goes when the folder of the first can't be reached. A tab with one always comes back.
pub fn apart() -> std::path::PathBuf { os::home().join("locked") }
/// A name for a locked note that nothing has yet.
fn free(dir: &Path, stem: &str, from: u32) -> std::path::PathBuf { (from..).map(|n| dir.join(if n == 1 { format!("{stem}.zlock") } else { format!("{stem} {n}.zlock") })).find(|p| !p.exists()).unwrap() }
/// Said in the bar, and where the next try is typed.
pub const WRONG: &str = key("That is not the password. Try again.");
const DRAFT_UNREAD: &str = key("This draft can't be read right now. It is still in Recovered drafts.");
const DRAFT_CHANGED: &str = key("You changed this copy. Undo the changes first, or lock it as a note.");
/// Said before the password is typed.
pub const MOVING: [&str; 2] = [key("First Zakki makes the locked note and checks that it opens."), key("Then it deletes the readable draft for good, not into the Recycle Bin.")];
const DAMAGED: &str = key("This file is damaged, so no password opens it. A backup or a copy on another device may still have the note.");
impl App {
    /// A locked note is about to go, and what was written in it can't go into its own file: that has something else now, or
    /// can't be written. It becomes a second locked note with the same password, beside the first one or, where that can't
    /// be, in Zakki's own folder. Never a readable text. False if even that failed.
    pub fn second(&mut self, i: usize) -> bool {
        let d = &mut self.tabs[i].d;
        let (Some(p), true) = (d.path.clone(), d.key.is_some() && d.dirty()) else { return true };
        if !d.gone && d.disk.is_some() && store::disk(&p) == d.disk && store::save(d, &p).is_ok() { d.kept = d.rev; return true; }
        if d.buf.len() == 0 { return true; }
        let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let own = apart();
        for dir in [p.parent().unwrap_or(&own), &own] {
            if dir == own { let _ = std::fs::create_dir_all(dir); }
            let to = free(dir, &stem, 2);
            if store::save(d, &to).is_err() { continue; }
            let (id, k) = (d.id, d.key.clone().unwrap());
            if now(&to, &k).ok().as_ref() != Some(&d.buf.all()) { d.set_dirty(); continue; }
            (d.path, d.kept, d.own_name) = (Some(to), d.rev, false);
            for k in ["changed", "gone", "save"] { self.hush(k, id); }
            self.rename(i);
            let n = self.tabs[i].d.name.clone();
            self.say(fill!("What you wrote could not go into “{stem}”. It is in “{n}” now, locked with the same password.", stem = stem, n = n));
            self.read_notes();
            self.after.push(After::Keep);
            return true;
        }
        false
    }
    /// Keeps what was typed in a locked note. Its words are never in a recovery file: where its own file can't take them, they
    /// go into a second locked note at once, so that a crash doesn't take them along.
    pub fn keep_locked(&mut self, i: usize) {
        let d = &mut self.tabs[i].d;
        let Some(p) = d.path.clone() else { return };
        if !d.dirty() { d.kept = d.rev; return; }
        let (id, empty, disk) = (d.id, d.buf.len() == 0, store::disk(&p));
        // It was only away for a moment, as while it syncs.
        if d.gone && disk.is_some() && disk == d.disk { d.gone = false; self.hush("gone", id); }
        let d = &mut self.tabs[i].d;
        let changed = d.disk.is_some() && disk.is_some() && disk != d.disk;
        if d.gone || changed {
            if self.both(i) { return; }
            // With nothing in it there is nothing to lose. Anything else is tried again.
            if empty { let d = &mut self.tabs[i].d; d.kept = d.rev; }
            if changed && !self.told("changed", id) { self.changed(id); }
            return;
        }
        // Another program may only have it for a moment, so it is tried again before there is a second one.
        if self.write(i, &p) { self.tabs[i].d.missed = 0; return; }
        let d = &mut self.tabs[i].d;
        d.missed += 1;
        if d.missed < TRIES { self.after.push(After::Keep); return; }
        d.missed = 0;
        self.both(i);
    }
    /// The file of a locked note has something else now, is gone, or can't be written. What was written here becomes a second locked note now, not only when the
    /// tab closes. The tab goes on in that one, so more typing makes no more of them. False if this is no such note, or it failed.
    pub fn both(&mut self, i: usize) -> bool {
        let d = &self.tabs[i].d;
        if d.key.is_none() || !d.dirty() || d.buf.len() == 0 { return false; }
        let (id, was, gone, now) = (d.id, d.path.clone(), d.gone, d.path.as_deref().and_then(store::disk));
        let same = now.is_none() || now == d.disk;
        if !self.second(i) { return false; }
        if self.tabs[i].d.path != was {
            self.said = None;
            let n = self.tabs[i].d.name.clone();
            let text = if gone { fill!("The file of this note was moved or deleted. What you wrote here is in “{n}” now, locked with the same password.", n = n) } else if same { fill!("The file of this note can't be written right now. What you wrote here is in “{n}” now, locked with the same password.", n = n) } else { fill!("This note was changed elsewhere too. What you wrote here is in “{n}” now, locked with the same password.", n = n) };
            self.tell("second", id, true, text, &[]);
        }
        true
    }
    /// The person wants a recovered draft in a locked note. What will happen is said beside the field for the password.
    pub fn move_draft(&mut self, id: u64) {
        let (Some(p), Some(i)) = (self.drafts.get(&id).cloned(), self.find(id)) else { return self.say(tr("Open the draft from Recovered drafts first")) };
        let Some(t) = store::draft_text(&p) else { return self.say(tr(DRAFT_UNREAD)) };
        if self.tabs[i].d.buf.all() != t { return self.say(tr(DRAFT_CHANGED)); }
        self.show(i);
        self.hiding = Some(id);
        self.pal(Pal::Lock(false), "");
    }
    /// Makes the locked note, reads it back from the disk, and only then deletes the readable draft. `wrote` is for tests.
    fn lock_draft(&mut self, id: u64, pass: &str, dir: &Path, wrote: impl FnOnce(&Path)) {
        let (Some(p), Some(i)) = (self.drafts.get(&id).cloned(), self.find(id)) else { return };
        let Some(text) = store::draft_text(&p) else { return self.say(tr(DRAFT_UNREAD)) };
        if self.tabs[i].d.buf.all() != text { return self.say(tr(DRAFT_CHANGED)); }
        let _ = std::fs::create_dir_all(dir);
        let to = free(dir, &store::draft_file(&text), 1);
        let made = new(pass).and_then(|k| seal(&k, &text)).is_some_and(|b| os::write(&to, true, |w| w.write_all(&b)).is_ok());
        if made { wrote(&to); }
        let k = std::fs::read(&to).ok().and_then(|b| open(pass, &b)).filter(|t| made && t.1 == text).map(|t| t.0);
        let Some(k) = k else { if made { let _ = std::fs::remove_file(&to); } return self.say(tr("The locked note could not be made. Your draft is as it was.")) };
        // From here on the text is safe. Every readable copy that is only this text goes: the draft, the text it was made from, and the copies in tabs.
        let gone = std::fs::remove_file(&p).is_ok() || !p.exists();
        let same = |id: u64| store::kept_text(id).is_ok_and(|t| t == text);
        let mut ids: Vec<u64> = store::draft_id_of(&p).into_iter().filter(|n| self.find(*n).is_none() && same(*n)).collect();
        for t in &self.tabs { if t.d.path.is_none() && t.d.key.is_none() && !t.d.brief && if t.asleep.is_some() { same(t.d.id) } else { t.d.buf.all() == text } { ids.push(t.d.id); } }
        ids.extend(self.closed.iter().filter(|c| store::unpack(&c.0).is_some_and(|d| d.0.path.is_none()) && same(c.1)).map(|c| c.1));
        // The note first, so that the window is never empty.
        let opened = self.open(&to);
        if opened { let i = self.cur; self.fill_secret(i, Arc::new(k), &text); self.over = Over::None; self.focus = Focus::Page; let id = self.doc().id; self.hush("shut", id); self.rename(i); self.guard(); }
        for n in &ids { if let Some(i) = self.find(*n) { self.drop_tab(i); } self.closed.retain(|c| c.1 != *n); self.drafts.remove(n); store::forget(*n); }
        let left = ids.iter().any(|n| store::has_text(*n));
        let mine = store::draft_id_of(&p);
        let more = store::drafts().into_iter().filter(|d| d.1 != p && (store::draft_id_of(&d.1) == mine || store::draft_text(&d.1).is_some_and(|t| t == text))).count();
        let more = match more { 0 => String::new(), n => count!("{n} other versions of it are still in Recovered drafts, and can be read.", n) };
        let id = self.doc().id;
        self.read_notes();
        self.after.push(After::Keep);
        if !gone { self.tell("draft", id, true, sentences(&[&fill!("The locked note is made, but the readable draft could not be deleted: {path}", path = p.display()), &more]), &[]); }
        else if left { self.tell("draft", id, true, sentences(&[&fill!("The locked note is made, but a readable copy could not be deleted. It is in {path}", path = os::home().join("tabs").display()), &more]), &[]); }
        else { self.tell("draft", id, !more.is_empty(), sentences(&[tr("Moved. The readable draft is deleted. Without the password nobody can open this note, and Zakki cannot get it back for you. Its name can still be seen."), &more]), &[]); }
    }
    /// The first time, the second time, or for a note that is locked already.
    pub fn password(&mut self, kind: Pal) {
        let p = std::mem::take(&mut self.fields[Focus::Pal as usize].s);
        self.fields[Focus::Pal as usize] = Field::default();
        // The copy of the draft is not on top any more.
        if kind != Pal::Unlock && self.hiding.take_if(|id| self.tabs[self.cur].d.id != *id).is_some() { self.pass.clear(); return; }
        match kind {
            Pal::Lock(false) => { self.pass = p; self.pal(Pal::Lock(true), ""); }
            Pal::Lock(true) => { let first = std::mem::take(&mut self.pass); if first == p { if let Some(id) = self.hiding.take() { self.lock_draft(id, &p, os::notes(), |_| {}); } else { self.lock(&p); } } else { self.pal(Pal::Lock(false), ""); self.say(tr("The two passwords are not the same. Try again.")); } }
            _ => self.unlock(&p),
        }
    }
    fn lock(&mut self, pass: &str) {
        let i = self.cur;
        // A new note has no desktop copy. Give it a name before checking.
        if self.doc().path.is_none() { self.keep_tab(i, true); }
        let Some(old) = self.doc().path.clone().filter(|p| store::in_notes(p) && self.doc().key.is_none() && !self.doc().shut) else { return self.say(tr("Only notes can be locked")) };
        let dirty = self.doc().dirty();
        if self.told("changed", self.doc().id) || self.doc().gone || self.doc().disk.is_none() || (dirty && self.doc().disk != store::disk(&old)) {
            return self.say(tr("The note changed elsewhere. Resolve the changes before locking."));
        }
        let Some(_guard) = crate::stick::finish_before_lock(&old, dirty) else {
            return self.say(tr("Not locked. Check the sticky note for unsaved changes and try again."));
        };
        if dirty {
            if self.doc().disk != store::disk(&old) || !self.write(i, &old) {
                return self.say(tr("Not locked. The changes could not be saved safely."));
            }
        } else {
            self.load(i, None);
        }
        let d = &mut self.tabs[i].d;
        if d.locked || d.hex || d.shut || d.gone || d.dirty() || !store::open(&old, None).is_ok_and(|on_disk| !on_disk.hex && !on_disk.shut && on_disk.buf.all() == d.buf.all()) {
            return self.say(tr("Not locked. Check the latest version of the note first."));
        }
        let stem = old.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let Some(to) = (1..999).map(|n| old.with_file_name(if n == 1 { format!("{stem}.zlock") } else { format!("{stem} {n}.zlock") })).find(|p| !p.exists()) else { return };
        let Some(k) = new(pass) else { return self.say(tr("Windows could not make a key. The note is not locked.")) };
        d.key = Some(Arc::new(k));
        // The old file only goes once the new one can be read again.
        let fine = store::save(d, &to).is_ok() && std::fs::read(&to).ok().and_then(|b| open(pass, &b)).is_some_and(|t| t.1 == d.buf.all());
        if !fine { d.key = None; let _ = std::fs::remove_file(&to); return self.say(tr("The note could not be locked")); }
        (d.path, d.own_name, d.kept, d.was) = (Some(to), false, d.rev, None);
        d.paints.clear();
        let id = d.id;
        crate::stick::drop_it(&old);
        crate::past::forget(&old);
        // Reminders that were put off, or rang already, hold a line of the note. A locked note has none.
        crate::day::forget(&old);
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
        if gone { self.tell("shut", id, false, sentences(&[tr("Locked. Without the password nobody can open this note, and Zakki cannot get it back for you. Its name and its pictures can still be seen."), if zips { tr("Backups made before now still have it without a password.") } else { "" }]), &[(tr("Close it now"), "lock-now")]); } else { self.tell("shut", id, true, fill!("A locked copy was made, but the old file could not be deleted: {path}", path = old.display()), &[]); }
    }
    fn unlock(&mut self, pass: &str) {
        let i = self.cur;
        let d = &self.tabs[i].d;
        if !d.shut { return; }
        let id = d.id;
        let disk = d.path.as_deref().and_then(store::disk);
        let Some(b) = d.path.as_ref().and_then(|p| std::fs::read(p).inspect_err(store::unread).ok()) else { return self.say(tr("The file could not be read")) };
        if parts(&b).is_none() { return self.say(tr(DAMAGED)); }
        let Some((k, t)) = open(pass, &b) else { self.say(tr(WRONG)); return self.pal(Pal::Unlock, "") };
        self.said = None;
        self.fill_secret(i, Arc::new(k), &t);
        // As it was before it was read, so that a change in between is seen.
        self.tabs[i].d.disk = disk;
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
            self.second(i);
            let d = &self.tabs[i].d;
            let Some(p) = d.path.clone().filter(|_| !d.dirty()) else { self.say(tr("A locked note could not be saved, so it stays open")); continue };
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
    pub fn told_shut(&mut self, id: u64) { self.tell("shut", id, false, tr("This note is locked."), &[(tr("Type the password"), "unlock")]); }
    /// Takes the password off for good. The note is an ordinary file again.
    pub fn lock_off(&mut self) {
        let i = self.cur;
        let d = &mut self.tabs[i].d;
        let (Some(old), Some(k)) = (d.path.clone(), d.key.clone()) else { return };
        // The locked file goes at the end. So what is in it now has to be what this tab knows.
        let was = d.disk;
        if d.gone || was.is_none() || store::disk(&old) != was { self.check(i); return self.say(tr("The note changed elsewhere, so the password stays on. Look at the change first.")); }
        if now(&old, &k).is_err() { return self.say(tr("The locked file can't be read right now, so the password stays on. Try again.")); }
        let dirty = d.dirty();
        d.key = None;
        let to = store::note_path(&old.file_stem().unwrap_or_default().to_string_lossy(), None);
        let made = store::save(d, &to).is_ok();
        // Read back from the disk, and only then is the locked one not needed any more.
        if !made || !store::open(&to, None).is_ok_and(|n| !n.hex && !n.part && n.buf.all() == d.buf.all()) || store::disk(&old) != was {
            if made { let _ = std::fs::remove_file(&to); }
            (d.key, d.disk) = (Some(k), was);
            if dirty { d.set_dirty(); }
            return self.say(tr("The lock could not be taken off"));
        }
        (d.path, d.kept) = (Some(to), d.rev);
        let id = d.id;
        let gone = std::fs::remove_file(&old).is_ok();
        self.hush("shut", id);
        self.notes.retain(|n| !find::same(&n.path, &old));
        self.rename(i);
        self.read_notes();
        self.after.push(After::Keep);
        if gone { self.say(tr("The password is off. This is an ordinary note again.")); } else { self.tell("shut", id, true, fill!("The password is off, but the locked file could not be deleted: {path}", path = old.display()), &[]); }
    }
    /// A locked note that another program changed, such as one that syncs. True if that is what this tab is.
    pub fn load_secret(&mut self, i: usize) -> bool {
        let d = &mut self.tabs[i].d;
        let Some(p) = d.path.clone().filter(|p| store::secret(p)) else { return false };
        // An open note only takes the new date over with the new text. Until then the file counts as changed, and is left alone.
        let disk = store::disk(&p);
        let Some(k) = d.key.clone() else { d.disk = disk; return true };
        let Ok(b) = std::fs::read(&p).inspect_err(store::unread) else { self.say(tr("This note can't be read right now. Your text here is as it was.")); return true };
        match open_with(&k, &b) {
            Some(t) => { let n = d.buf.len(); if t != d.buf.all() { d.apply(vec![(0..n, t)], Then::Stay, Why::Other); } (d.disk, d.gone) = (disk, false); d.set_saved(); d.kept = d.rev; let id = d.id; self.hush("changed", id); }
            None => self.say(tr("This note has another password now. Close it and open it again.")),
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

    /// A window with one locked note, which is open.
    fn locked(name: &str, pass: &str, text: &str) -> (App, std::path::PathBuf) {
        std::fs::create_dir_all(os::notes()).unwrap();
        let p = os::notes().join(format!("{name} {}.zlock", std::process::id()));
        std::fs::write(&p, seal(&new(pass).unwrap(), text).unwrap()).unwrap();
        let mut a = App::new(1.0, store::Set { look: false, git: false, spell: false, ..Default::default() });
        assert!(a.open(&p));
        a.unlock(pass);
        assert!(a.doc().key.is_some() && a.doc().buf.all() == text);
        (a, p)
    }
    fn says(p: &Path, pass: &str) -> Option<String> { open(pass, &std::fs::read(p).unwrap()).map(|t| t.1) }
    fn held(p: &Path) -> std::fs::File { use std::os::windows::fs::OpenOptionsExt; std::fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap() }
    /// None of these words may be readable in any file of the notes or of Zakki's own folder.
    fn nowhere(word: &str) {
        fn look(d: &Path, w: &str) { for f in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = f.path(); if p.is_dir() { look(&p, w); } else { assert!(!std::fs::read(&p).is_ok_and(|b| String::from_utf8_lossy(&b).contains(w)), "{} has it", p.display()); } } }
        look(os::home(), word);
    }

    /// A recovered draft with these words, and its copy opened in a tab.
    fn draft(id: u64, text: &str) -> (App, std::path::PathBuf, u64) {
        let mut d = Doc::new(text);
        d.id = id;
        assert!(store::keep(&d) && store::protect_draft(id).is_ok());
        let p = store::drafts().into_iter().map(|d| d.1).find(|p| store::draft_text(p).is_some_and(|t| t == text)).unwrap();
        let mut a = App::new(1.0, store::Set { look: false, git: false, spell: false, ..Default::default() });
        a.blank();
        a.open_draft(&p);
        a.keep(false);
        let id = a.doc().id;
        assert!(store::has_text(id) && a.told("draft", id));
        (a, p, id)
    }
    fn type_in(a: &mut App, pass: &str) { let Over::Pal { kind, .. } = &a.over else { panic!("no field") }; let k = *kind; a.fields[Focus::Pal as usize].set(pass); a.password(k); }
    #[test]
    fn a_draft_moves_into_a_locked_note() {
        let (mut a, p, id) = draft(910_001, "The river\n\nAkatsuki at the bridge");
        // A second copy of it that was closed.
        a.open_draft(&p);
        let second = a.doc().id;
        a.keep(false);
        a.close_now(second);
        assert!(store::has_text(second));
        a.show(a.find(id).unwrap());
        a.run("draft-lock");
        // What happens is said before the password is typed.
        let Over::Pal { rows, .. } = &a.over else { panic!("no field") };
        assert!(MOVING.iter().all(|m| rows.iter().any(|r| r.title == *m)));
        type_in(&mut a, "one");
        type_in(&mut a, "one");
        let to = a.doc().path.clone().unwrap();
        assert!(to.file_stem().unwrap().to_string_lossy().starts_with("The river") && a.doc().key.is_some() && !a.doc().dirty());
        assert_eq!(says(&to, "one").unwrap(), "The river\n\nAkatsuki at the bridge");
        assert!(!p.exists() && a.find(id).is_none() && a.hiding.is_none());
        assert!(!store::has_text(id) && !store::has_text(second) && !store::has_text(910_001));
        a.keep(true);
        nowhere("Akatsuki at the bridge");
        assert!(a.notices.iter().any(|n| n.key == "draft" && n.text.starts_with("Moved.")));
    }
    #[test]
    fn a_draft_stays_when_anything_goes_wrong() {
        let text = "The lantern\n\nHotaru by the water";
        let (mut a, p, id) = draft(910_002, text);
        let fine = |a: &App| assert!(store::draft_text(&p).unwrap() == text && a.find(id).is_some() && store::has_text(id));
        // The locked file can't be written.
        let blocked = os::home().join("blocked by a file");
        std::fs::write(&blocked, "").unwrap();
        a.lock_draft(id, "one", &blocked, |_| {});
        fine(&a);
        // It isn't on the disk as it was written.
        let dir = os::home().join("read back");
        a.lock_draft(id, "one", &dir, |p| std::fs::write(p, seal(&new("one").unwrap(), "The lantern").unwrap()).unwrap());
        fine(&a);
        a.lock_draft(id, "one", &dir, |p| std::fs::write(p, "cut").unwrap());
        fine(&a);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        // The copy was changed: neither the draft nor the changes go.
        a.d().insert("More. ", Why::Other);
        a.run("draft-lock");
        assert!(a.hiding.is_none() && !matches!(a.over, Over::Pal { .. }));
        a.lock_draft(id, "one", &dir, |_| {});
        fine(&a);
        assert!(a.doc().buf.all().starts_with("More. "));
    }
    /// The locked note is there, but another program holds the draft: that is said, with the place.
    #[test]
    fn a_draft_that_cannot_be_deleted_is_named() {
        use std::os::windows::fs::OpenOptionsExt;
        let (mut a, p, id) = draft(910_003, "The well\n\nfirst words");
        let (_, newer, _) = draft(910_003, "The well\n\nfirst words and more");
        let lock = std::fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
        a.lock_draft(id, "one", &os::home().join("held draft"), |_| {});
        drop(lock);
        let n = a.notices.iter().find(|n| n.key == "draft").unwrap();
        assert!(n.warn && n.text.contains(&p.display().to_string()) && n.text.contains("Another version of it is still in Recovered drafts"), "{}", n.text);
        assert!(p.exists() && newer.exists() && a.doc().key.is_some());
    }
    /// A reminder that was put off held a line of the note, in the open, and rang after the note was locked.
    #[test]
    fn a_locked_note_leaves_no_reminders() {
        std::fs::create_dir_all(os::notes()).unwrap();
        let p = os::notes().join(format!("Reminders {}.md", std::process::id()));
        std::fs::write(&p, "# Plans\n\n- [ ] ask Shiranui @2020-01-02 9:00\n").unwrap();
        let other = crate::day::Due { at: 1, path: os::notes().join("another.md"), line: "- [ ] water the plants @9:00".into() };
        let mine = crate::day::Due { at: 1, path: p.clone(), line: "- [ ] ask Shiranui @2020-01-02 9:00".into() };
        let files = ["later.txt", "rang.txt", "ringing.txt"].map(|f| os::home().join(f));
        for f in &files { crate::day::put_list(f, &[mine.clone(), other.clone()]); }
        let mut a = App::new(1.0, store::Set { look: false, git: false, spell: false, ..Default::default() });
        a.open(&p);
        a.lock("one");
        assert!(a.doc().key.is_some() && !p.exists());
        for f in &files { let v = crate::day::list(f); assert!(v.iter().any(|d| d.path == other.path) && !v.iter().any(|d| d.path == p), "{}", f.display()); }
        nowhere("Shiranui");
        for f in &files { crate::day::put_list(f, &[]); }
    }
    /// Another device gave the note another password. This one's text never goes over it, and is not lost either.
    #[test]
    fn a_note_with_another_password_is_not_written_over() {
        let (mut a, p) = locked("Two passwords", "one", "Tea at six");
        let i = a.cur;
        std::fs::write(&p, seal(&new("two").unwrap(), "Written on the other device").unwrap()).unwrap();
        a.check(i);
        a.d().insert("Kasumi, typed here. ", Why::Other);
        a.keep(false);
        assert_eq!(says(&p, "two").unwrap(), "Written on the other device");
        // Not even when the person wants theirs in the file: it can't be read, so nobody knows what would be lost.
        a.run("keep-mine");
        a.keep(false);
        assert_eq!(says(&p, "two").unwrap(), "Written on the other device");
        // At the end it is a second locked note.
        a.keep(true);
        a.keep(true);
        assert_eq!(says(&p, "two").unwrap(), "Written on the other device");
        let second = a.doc().path.clone().unwrap();
        assert!(second != p && second == p.with_file_name(format!("Two passwords {} 2.zlock", std::process::id())) && !p.with_file_name(format!("Two passwords {} 3.zlock", std::process::id())).exists());
        assert_eq!(says(&second, "one").unwrap(), "Kasumi, typed here. Tea at six");
        nowhere("Kasumi, typed here");
    }
    /// Every locked note whose name starts like this one's.
    fn family(p: &Path) -> Vec<std::path::PathBuf> {
        let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
        let mut v: Vec<_> = std::fs::read_dir(p.parent().unwrap()).unwrap().flatten().map(|f| f.path()).filter(|f| f.file_name().unwrap().to_string_lossy().starts_with(&stem)).collect();
        v.sort();
        v
    }
    /// Changed here and elsewhere at once: what was typed is on the disk right then, locked, and not only when the tab closes.
    #[test]
    fn a_locked_note_changed_in_two_places_is_kept_twice_at_once() {
        // Noticed when it is kept, when the window looks at the file, and when the person saves.
        for (way, name) in ["Clash kept", "Clash looked at", "Clash saved"].into_iter().enumerate() {
            let (mut a, p) = locked(name, "one", "Tea at six");
            let (i, k) = (a.cur, a.doc().key.clone().unwrap());
            a.d().insert("Minazuki, typed here. ", Why::Type);
            std::fs::write(&p, seal(&k, "Newer, from the other device").unwrap()).unwrap();
            match way { 0 => a.keep(false), 1 => a.check(i), _ => assert!(!a.save(i)) }
            let second = p.with_file_name(format!("{name} {} 2.zlock", std::process::id()));
            assert_eq!(family(&p), [second.clone(), p.clone()], "{name}");
            assert_eq!(says(&second, "one").unwrap(), "Minazuki, typed here. Tea at six");
            assert_eq!(says(&p, "one").unwrap(), "Newer, from the other device");
            assert!(a.told("second", a.doc().id) && !a.told("changed", a.doc().id) && a.doc().path.as_ref() == Some(&second));
            // More typing goes into the same one.
            for _ in 0..5 { a.d().insert("More. ", Why::Type); a.keep(false); a.check(i); }
            assert_eq!(family(&p), [second.clone(), p.clone()], "{name}");
            assert_eq!(says(&second, "one").unwrap(), format!("Minazuki, typed here. {}Tea at six", "More. ".repeat(5)));
            assert_eq!(says(&p, "one").unwrap(), "Newer, from the other device");
            // After a crash the list of tabs has the second one.
            assert!(a.listed().contains(&*second.to_string_lossy()));
        }
        nowhere("Minazuki");
    }
    /// The file was deleted elsewhere: what is typed after or before that is on the disk right then, locked.
    #[test]
    fn a_locked_note_deleted_elsewhere_keeps_what_is_typed() {
        for (before, name) in [(true, "Deleted after typing"), (false, "Deleted before typing")] {
            let (mut a, p) = locked(name, "one", "Tea at six");
            let i = a.cur;
            if before { a.d().insert("Hazakura, typed here. ", Why::Type); }
            std::fs::remove_file(&p).unwrap();
            a.check(i);
            a.keep(false);
            if !before {
                // Nothing was typed, so a note that was deleted on purpose doesn't come back by itself.
                assert_eq!(family(&p), [] as [std::path::PathBuf; 0]);
                a.d().insert("Hazakura, typed here. ", Why::Type);
                a.keep(false);
            }
            let second = p.with_file_name(format!("{name} {} 2.zlock", std::process::id()));
            assert_eq!(family(&p), [second.clone()], "{name}");
            assert_eq!(says(&second, "one").unwrap(), "Hazakura, typed here. Tea at six");
            assert!(a.told("second", a.doc().id) && !a.told("gone", a.doc().id) && a.doc().path.as_ref() == Some(&second));
            for _ in 0..3 { a.d().insert("More. ", Why::Type); a.keep(false); a.check(i); }
            assert_eq!(family(&p), [second.clone()], "{name}");
            assert_eq!(says(&second, "one").unwrap(), "Hazakura, typed here. More. More. More. Tea at six");
            assert!(a.listed().contains(&*second.to_string_lossy()));
        }
        nowhere("Hazakura");
    }
    /// A program that syncs takes the file away and puts the same one back: that makes no second note.
    #[test]
    fn a_locked_note_away_for_a_moment_stays_one() {
        let (mut a, p) = locked("Blink", "one", "Tea at six");
        let (i, away) = (a.cur, p.with_extension("away"));
        std::fs::rename(&p, &away).unwrap();
        a.check(i);
        a.keep(false);
        std::fs::rename(&away, &p).unwrap();
        a.d().insert("Suzukaze. ", Why::Type);
        a.keep(false);
        assert_eq!(family(&p), [p.clone()]);
        assert_eq!(says(&p, "one").unwrap(), "Suzukaze. Tea at six");
        nowhere("Suzukaze");
    }
    /// Its own file can't be written: what was typed is on the disk after a few tries, locked, and not only when the tab closes.
    #[test]
    fn a_locked_note_that_cannot_be_written_is_kept_beside_it() {
        // Held by another program, only for reading, and outside of the notes.
        for (way, name) in ["No writing held", "No writing allowed", "No writing elsewhere"].into_iter().enumerate() {
            let (mut a, mut p) = locked(name, "one", "Tea at six");
            if way == 2 {
                let dir = os::home().join("elsewhere");
                std::fs::create_dir_all(&dir).unwrap();
                let to = dir.join(p.file_name().unwrap());
                std::fs::rename(&p, &to).unwrap();
                a.d().path = Some(to.clone());
                p = to;
                // Written like any other, as long as that works.
                a.d().insert("First. ", Why::Type);
                a.keep(false);
                assert_eq!(says(&p, "one").unwrap(), "First. Tea at six");
            }
            let was = says(&p, "one").unwrap();
            let read_only = |on: bool| { let mut r = std::fs::metadata(&p).unwrap().permissions(); r.set_readonly(on); std::fs::set_permissions(&p, r).unwrap(); };
            let lock = if way == 0 { Some(held(&p)) } else { read_only(true); None };
            a.d().insert("Asagiri, typed here. ", Why::Type);
            // Each try asks for the next one by itself.
            for n in 0..TRIES { a.after.clear(); a.keep(false); assert!(n + 1 == TRIES || a.after.iter().any(|x| matches!(x, After::Keep)) && a.doc().dirty(), "{name}"); }
            drop(lock);
            if way > 0 { read_only(false); }
            let second = p.with_file_name(format!("{name} {} 2.zlock", std::process::id()));
            assert_eq!(family(&p), [second.clone(), p.clone()], "{name}");
            assert_eq!(says(&second, "one").unwrap(), was.replace("Tea", "Asagiri, typed here. Tea"));
            assert_eq!(says(&p, "one").unwrap(), was);
            assert!(a.told("second", a.doc().id) && !a.told("save", a.doc().id) && !a.doc().dirty());
            assert!(a.listed().contains(&*second.to_string_lossy()));
        }
        nowhere("Asagiri");
    }
    /// Another program has the file for a moment: the next try gets it, and there is no second note.
    #[test]
    fn a_locked_note_held_for_a_moment_stays_one() {
        let (mut a, p) = locked("Moment", "one", "Tea at six");
        let lock = held(&p);
        a.d().insert("Yuunagi. ", Why::Type);
        a.keep(false);
        drop(lock);
        a.keep(false);
        assert_eq!(family(&p), [p.clone()]);
        assert_eq!(says(&p, "one").unwrap(), "Yuunagi. Tea at six");
        assert!(!a.told("save", a.doc().id));
    }
    /// The file changed and can't be read at this moment: the change is still seen later.
    #[test]
    fn a_locked_note_that_cannot_be_read_now_is_looked_at_again() {
        let (mut a, p) = locked("Held", "one", "Tea at six");
        let (i, k) = (a.cur, a.doc().key.clone().unwrap());
        std::fs::write(&p, seal(&k, "Newer, from the other device").unwrap()).unwrap();
        let lock = held(&p);
        a.check(i);
        a.keep(false);
        drop(lock);
        assert_eq!(says(&p, "one").unwrap(), "Newer, from the other device");
        a.check(i);
        assert_eq!(a.doc().buf.all(), "Newer, from the other device");
    }
    /// The last words of a locked note whose file can't be written when Zakki closes.
    #[test]
    fn a_locked_note_that_cannot_be_saved_gets_a_second_one() {
        let (mut a, p) = locked("Last words", "one", "Tea at six");
        a.d().insert("Yozora. ", Why::Other);
        let lock = held(&p);
        a.keep(true);
        drop(lock);
        assert_eq!(says(&p, "one").unwrap(), "Tea at six");
        assert_eq!(says(&a.doc().path.clone().unwrap(), "one").unwrap(), "Yozora. Tea at six");
        nowhere("Yozora");
    }
    /// The folder of the note can't be reached any more. The second one is in Zakki's own folder, and its tab always comes back.
    #[test]
    fn a_locked_note_without_its_folder_is_not_lost() {
        let (mut a, _) = locked("Away", "one", "Tea at six");
        a.d().insert("Tsubame. ", Why::Other);
        a.d().path = Some("Q:\\not there\\Away.zlock".into());
        a.keep(true);
        let p = a.doc().path.clone().unwrap();
        assert!(p.starts_with(apart()));
        assert_eq!(says(&p, "one").unwrap(), "Tsubame. Tea at six");
        let mut b = App::new(1.0, store::Set { look: false, git: false, spell: false, back: false, ..Default::default() });
        b.restore(&a.listed());
        assert!(b.has(&p).is_some());
        nowhere("Tsubame");
    }
    #[test]
    fn the_password_comes_off_only_when_nothing_is_lost() {
        // Changed on another device since: both stay.
        let (mut a, p) = locked("Off", "one", "Tea at six");
        let k = a.doc().key.clone().unwrap();
        std::fs::write(&p, seal(&k, "Newer, from the other device").unwrap()).unwrap();
        a.lock_off();
        assert_eq!(says(&p, "one").unwrap(), "Newer, from the other device");
        assert!(a.doc().key.is_some() && a.doc().path.as_ref() == Some(&p));
        a.check(a.cur);
        // It can't be read now.
        let lock = held(&p);
        a.lock_off();
        drop(lock);
        assert!(a.doc().key.is_some() && p.exists());
        a.lock_off();
        let to = a.doc().path.clone().unwrap();
        assert!(a.doc().key.is_none() && !p.exists());
        assert_eq!(std::fs::read_to_string(to).unwrap(), "Newer, from the other device");
    }
    #[test]
    fn a_damaged_note_does_not_blame_the_password() {
        let (_, p) = locked("Damaged", "one", "Tea at six");
        let b = std::fs::read(&p).unwrap();
        std::fs::write(&p, &b[..30]).unwrap();
        let mut a = App::new(1.0, store::Set { look: false, git: false, spell: false, ..Default::default() });
        a.open(&p);
        a.unlock("one");
        assert!(a.doc().shut && a.said.as_ref().is_some_and(|s| s.0.contains("damaged")));
    }
}
