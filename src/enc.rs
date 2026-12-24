//! Files to text and back, without losing a byte; and what a paste may bring in.
use crate::words::{key, tr};
use crate::buf::{newlines, Buf, Pager};
use encoding_rs::*;
use std::{fs::File, io, path::Path};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Eol { Crlf, Lf, Cr }
impl Eol {
    /// What goes in the text. Old Mac files (a lone CR) are turned into LF while open.
    pub fn str(self) -> &'static str { if self == Eol::Crlf { "\r\n" } else { "\n" } }
    pub fn name(self) -> &'static str { match self { Eol::Crlf => "CRLF", Eol::Lf => "LF", Eol::Cr => "CR" } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Enc { pub e: &'static Encoding, pub bom: bool }
pub const UTF8: Enc = Enc { e: UTF_8, bom: false };
/// Offered in the status bar.
pub static ENCODINGS: &[(&str, Enc)] = &[
    ("UTF-8", UTF8), ("UTF-8 with BOM", Enc { e: UTF_8, bom: true }), ("UTF-16 LE", Enc { e: UTF_16LE, bom: true }), ("UTF-16 BE", Enc { e: UTF_16BE, bom: true }),
    (key("Western (Windows-1252)"), Enc { e: WINDOWS_1252, bom: false }), (key("Japanese (Shift JIS)"), Enc { e: SHIFT_JIS, bom: false }), (key("Japanese (EUC-JP)"), Enc { e: EUC_JP, bom: false }), (key("Japanese (ISO-2022-JP)"), Enc { e: ISO_2022_JP, bom: false }),
    (key("Chinese (GB18030)"), Enc { e: GB18030, bom: false }), (key("Chinese (Big5)"), Enc { e: BIG5, bom: false }), (key("Korean (EUC-KR)"), Enc { e: EUC_KR, bom: false }), (key("Central European (Windows-1250)"), Enc { e: WINDOWS_1250, bom: false }), (key("Cyrillic (Windows-1251)"), Enc { e: WINDOWS_1251, bom: false }), (key("Cyrillic (KOI8-R)"), Enc { e: KOI8_R, bom: false }),
    (key("Greek (Windows-1253)"), Enc { e: WINDOWS_1253, bom: false }), (key("Turkish (Windows-1254)"), Enc { e: WINDOWS_1254, bom: false }), (key("Hebrew (Windows-1255)"), Enc { e: WINDOWS_1255, bom: false }), (key("Arabic (Windows-1256)"), Enc { e: WINDOWS_1256, bom: false }), (key("Baltic (Windows-1257)"), Enc { e: WINDOWS_1257, bom: false }), (key("Vietnamese (Windows-1258)"), Enc { e: WINDOWS_1258, bom: false }), (key("Thai (Windows-874)"), Enc { e: WINDOWS_874, bom: false }),
];
impl Enc {
    pub fn name(self) -> &'static str { ENCODINGS.iter().find(|e| e.1 == self).map_or(self.e.name(), |e| e.0.split_once('(').map_or(e.0, |p| p.1.trim_end_matches(')'))) }
    pub fn by_name(s: &str) -> Enc { let (s, bom) = s.strip_suffix("+bom").map_or((s, false), |s| (s, true)); Enc { e: Encoding::for_label(s.as_bytes()).unwrap_or(UTF_8), bom } }
    pub fn key(self) -> String { format!("{}{}", self.e.name(), if self.bom { "+bom" } else { "" }) }
    fn mark(self) -> &'static [u8] { match (self.bom, self.e.name()) { (false, _) => b"", (_, "UTF-8") => b"\xef\xbb\xbf", (_, "UTF-16LE") => b"\xff\xfe", (_, "UTF-16BE") => b"\xfe\xff", _ => b"" } }
    /// The bytes for a file, or the first character this encoding has no place for.
    pub fn encode(self, s: &str) -> Result<Vec<u8>, char> {
        let mut out = self.mark().to_vec();
        if self.e == UTF_16LE { out.extend(s.encode_utf16().flat_map(|u| u.to_le_bytes())); return Ok(out); }
        if self.e == UTF_16BE { out.extend(s.encode_utf16().flat_map(|u| u.to_be_bytes())); return Ok(out); }
        let (b, _, bad) = self.e.encode(s);
        if bad { return Err(s.chars().find(|c| self.e.encode(c.encode_utf8(&mut [0; 4])).2).unwrap_or('?')); }
        out.extend_from_slice(&b);
        Ok(out)
    }
}

/// The encoding of some bytes, or none if they are not text. `whole`: these are all there are.
pub fn guess(b: &[u8], whole: bool) -> Option<Enc> {
    if b.starts_with(b"\xef\xbb\xbf") { return Some(Enc { e: UTF_8, bom: true }); }
    if b.starts_with(b"\xff\xfe") { return Some(Enc { e: UTF_16LE, bom: true }); }
    if b.starts_with(b"\xfe\xff") { return Some(Enc { e: UTF_16BE, bom: true }); }
    let head = &b[..b.len().min(64 << 10)];
    let zeros = |odd: usize| head.iter().skip(odd).step_by(2).filter(|c| **c == 0).count();
    let (even, odd, half) = (zeros(0), zeros(1), head.len() / 2);
    if even + odd > 0 {
        // English in UTF-16 has a zero in nearly every second place, and none in the others.
        if half >= 2 && even == 0 && odd * 10 > half * 6 { return Some(Enc { e: UTF_16LE, bom: false }); }
        if half >= 2 && odd == 0 && even * 10 > half * 6 { return Some(Enc { e: UTF_16BE, bom: false }); }
        return None;
    }
    match std::str::from_utf8(b) {
        Ok(_) => return Some(UTF8),
        Err(e) if !whole && e.error_len().is_none() => return Some(UTF8),
        _ => {}
    }
    if head.iter().filter(|c| **c < 32 && !matches!(**c, 9 | 10 | 12 | 13 | 27)).count() * 20 > head.len() { return None; }
    // Japanese without a mark: no errors, and kana in it.
    for e in [SHIFT_JIS, EUC_JP] {
        let (s, bad) = e.decode_without_bom_handling(b);
        let far = s.chars().filter(|c| !c.is_ascii()).count();
        if !bad && s.chars().filter(|c| ('\u{3041}'..='\u{30ff}').contains(c)).count() * 4 > far { return Some(Enc { e, bom: false }); }
    }
    Some(Enc { e: local(), bom: false })
}
/// The encoding this PC used before UTF-8.
fn local() -> &'static Encoding {
    match unsafe { windows_sys::Win32::Globalization::GetACP() } { 932 => SHIFT_JIS, 936 => GB18030, 949 => EUC_KR, 950 => BIG5, 874 => WINDOWS_874, 1250 => WINDOWS_1250, 1251 => WINDOWS_1251, 1253 => WINDOWS_1253, 1254 => WINDOWS_1254, 1255 => WINDOWS_1255, 1256 => WINDOWS_1256, 1257 => WINDOWS_1257, 1258 => WINDOWS_1258, _ => WINDOWS_1252 }
}

pub struct Opened { pub buf: Buf, pub enc: Enc, pub eol: Eol, /** Not text, or asked for: shown as numbers. */ pub hex: bool, /** Some bytes did not fit the encoding that was asked for, or not all are here. Writing it back would lose them. */ pub lossy: bool }

/// Files above this are read in pieces.
pub const BIG: u64 = 64 << 20;

pub fn share(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).share_mode(7).open(path) // others may read, write and delete it
}
pub fn open(path: &Path, force: Option<Enc>) -> io::Result<Opened> {
    use std::io::Read;
    let mut f = share(path)?;
    let size = f.metadata()?.len();
    if size > BIG { return big(f, size, force); }
    let mut b = Vec::with_capacity(size as usize + 1);
    f.read_to_end(&mut b)?;
    Ok(read(&b, force))
}
/// Any file as numbers. They can be typed over, unless it is too big to show all of it.
pub fn open_hex(path: &Path) -> io::Result<Opened> {
    use std::io::Read;
    let f = share(path)?;
    let size = f.metadata()?.len();
    let mut b = vec![];
    f.take(if size > HEX { 1 << 20 } else { HEX + 1 }).read_to_end(&mut b)?;
    Ok(hex(&b, size.max(b.len() as u64)))
}
pub fn read(b: &[u8], force: Option<Enc>) -> Opened {
    let Some(enc) = force.or_else(|| guess(b, true)) else { return hex(b, b.len() as u64) };
    let all = b;
    let b = b.strip_prefix(enc.mark()).unwrap_or(b);
    let (s, bad) = enc.e.decode_without_bom_handling(b);
    // A file that cannot be written back as it was must not be changed.
    if bad && force.is_none() { return if enc.e == WINDOWS_1252 || all.contains(&0) { hex(all, all.len() as u64) } else { read(all, Some(Enc { e: WINDOWS_1252, bom: false })) }; }
    let eol = eol_of(&s);
    Opened { buf: if eol == Eol::Cr { Buf::new(&s.replace('\r', "\n")) } else { Buf::new(&s) }, enc, eol, hex: false, lossy: bad }
}
/// Whether bytes that were in this encoding once clearly are in another one now.
pub fn outgrew(e: Enc, b: &[u8]) -> bool { !b.starts_with(e.mark()) || e.e != UTF_8 && (b.starts_with(b"\xef\xbb\xbf") || !b.is_ascii() && std::str::from_utf8(b).is_ok()) }
pub fn eol_of(s: &str) -> Eol {
    let all = s;
    let s = &s[..crate::buf::floor(s, 1 << 20)];
    let n = newlines(s.as_bytes());
    if n == 0 { return if s.contains('\r') && !all.contains('\n') { Eol::Cr } else { Eol::Crlf }; }
    if s.matches("\r\n").count() * 2 > n { Eol::Crlf } else { Eol::Lf }
}
/// A file up to this size can be changed as numbers.
pub const HEX: u64 = 4 << 20;
/// One row: where it is, sixteen bytes as numbers, and the same bytes as letters.
pub fn hex_row(at: usize, r: &[u8]) -> String {
    const D: &[u8] = b"0123456789abcdef";
    let mut s = format!("{at:08x}  ");
    for k in 0..16 { match r.get(k) { Some(c) => { s.push(D[(c >> 4) as usize] as char); s.push(D[(c & 15) as usize] as char); } None => s.push_str("  ") } s.push(' '); if k == 7 { s.push(' '); } }
    s.push(' ');
    s.extend(r.iter().map(|c| if (32..127).contains(c) { *c as char } else { '.' }));
    s
}
/// Where the first of a byte's two digits is in its row. The letters start at 60.
pub fn hex_col(k: usize) -> usize { 10 + k * 3 + (k > 7) as usize }
/// The bytes of a row again.
pub fn hex_bytes(row: &str) -> Vec<u8> { (0..16).map_while(|k| row.get(hex_col(k)..hex_col(k) + 2).and_then(|d| u8::from_str_radix(d, 16).ok())).collect() }
fn hex(b: &[u8], size: u64) -> Opened {
    let part = size > HEX || size > b.len() as u64;
    let mut s = String::with_capacity(b.len() * 5);
    for (i, r) in b.chunks(16).take(if part { 1 << 16 } else { usize::MAX }).enumerate() { s.push_str(&hex_row(i * 16, r)); s.push('\n'); }
    if part { s.push_str(tr("The rest is not shown.\n")); }
    Opened { buf: Buf::new(&s), enc: UTF8, eol: Eol::Lf, hex: true, lossy: part }
}
/// A huge file: several threads find the lines in it, and its text stays on disk.
fn big(f: File, size: u64, force: Option<Enc>) -> io::Result<Opened> {
    const PAGE: usize = 64 << 10;
    let p = Pager::new(f, UTF_8);
    let mut head = vec![0; 4 << 20];
    let n = p.read(0, &mut head)?;
    head.truncate(n);
    let Some(mut enc) = force.or_else(|| guess(&head, false)) else { return Ok(hex(&head, size)) };
    let wide = enc.e == UTF_16LE || enc.e == UTF_16BE;
    let skip = if head.starts_with(enc.mark()) { enc.mark().len() as u64 } else { 0 };
    let eol = match eol_of(&String::from_utf8_lossy(&head)) { Eol::Lf => Eol::Lf, _ => Eol::Crlf };
    drop(head);
    loop {
        // Pages start at every 64 KB, moved on to where a character (or in old Asian encodings, a line) starts.
        let cut = |b: &[u8], at: usize| -> usize {
            let t = &b[at.min(b.len())..];
            t.len().min(if wide { matches!(t, [a, b, ..] if (0xdc..0xe0).contains(if enc.e == UTF_16LE { b } else { a })) as usize * 2 }
                else if enc.e == UTF_8 { t.iter().take(3).take_while(|c| **c & 0xc0 == 0x80).count() }
                else if enc.e.is_single_byte() { 0 }
                else { t.iter().take(PAGE).position(|c| *c == 10).map_or(0, |i| i + 1) })
        };
        let q = Pager::new(p.copy()?, enc.e);
        let count = (size - skip).div_ceil(PAGE as u64);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) as u64;
        let share = count.div_ceil(threads);
        type Page = (u64, u32, usize, usize);
        // Bytes that do not fit the encoding: writing the text back would lose them.
        let odd = std::sync::atomic::AtomicBool::new(false);
        let work = |from: u64| -> io::Result<Option<Vec<Page>>> {
            const AT_ONCE: u64 = 32;
            let (to, mut b, mut out) = ((from + share).min(count), vec![0u8; (AT_ONCE as usize + 1) * PAGE], vec![]);
            for first in (from..to).step_by(AT_ONCE as usize) {
                let at = skip + first * PAGE as u64;
                let n = q.read(at, &mut b)?;
                let data = &b[..n];
                for k in 0..AT_ONCE.min(to - first) as usize {
                    let s = if first + k as u64 == 0 { 0 } else { k * PAGE + cut(data, k * PAGE) };
                    let e = ((k + 1) * PAGE + cut(data, (k + 1) * PAGE)).min(n);
                    if s >= e { continue; }
                    let raw = &data[s..e];
                    let (len, nl) = if enc.e == UTF_8 { if std::str::from_utf8(raw).is_err() { return Ok(None); } (raw.len(), newlines(raw)) } else { let (s, bad) = enc.e.decode_without_bom_handling(raw); if bad { odd.store(true, std::sync::atomic::Ordering::Relaxed); } (s.len(), newlines(s.as_bytes())) };
                    out.push((at + s as u64, raw.len() as u32, len, nl));
                }
            }
            Ok(Some(out))
        };
        let work = &work;
        let parts: Vec<_> = std::thread::scope(|s| { let t: Vec<_> = (0..threads).map(|k| k * share).filter(|a| *a < count).map(|a| s.spawn(move || work(a))).collect(); t.into_iter().map(|t| t.join().unwrap_or(Ok(None))).collect() });
        let (mut pages, mut ok) = (vec![], true);
        for p in parts { match p? { Some(p) => pages.extend(p), None => ok = false } }
        // Not UTF-8 after all.
        if !ok { if enc.e != UTF_8 { return Err(io::ErrorKind::InvalidData.into()); } enc = Enc { e: local(), bom: false }; if !enc.e.is_single_byte() { enc.e = WINDOWS_1252; } continue; }
        let lossy = odd.into_inner();
        return Ok(Opened { buf: Buf::paged(q, pages), enc, eol, hex: false, lossy });
    }
}

// ---- paste ----

/// Characters that take no room but may matter: zero-width spaces, direction marks and the like.
pub fn hidden(c: char) -> bool { matches!(c, '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}') }
/// Control characters that upset programs and cannot be shown.
pub fn broken(c: char) -> bool { matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\x7f') }

#[derive(Debug, PartialEq)]
pub struct Paste { pub text: String, pub broken: usize, pub hidden: usize }
pub fn paste(raw: &str, eol: Eol, tidy: bool) -> Paste {
    let mut p = Paste { text: String::with_capacity(raw.len()), broken: 0, hidden: 0 };
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\r' => { if it.peek() == Some(&'\n') { it.next(); } p.text.push_str(eol.str()); }
            '\n' | '\u{2028}' | '\u{2029}' | '\u{85}' => p.text.push_str(eol.str()),
            c if tidy && broken(c) => p.broken += 1,
            c => { p.hidden += hidden(c) as usize; p.text.push(c); }
        }
    }
    p
}
/// Any line endings to this file's.
pub fn with_eol(s: &str, eol: Eol) -> String { let s = s.replace("\r\n", "\n"); if eol == Eol::Crlf { s.replace('\n', "\r\n") } else { s } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_file_comes_back_byte_for_byte() {
        let sjis = SHIFT_JIS.encode("これはテストです。\r\nカタカナ").0.into_owned();
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("hé 日本\r\n👍".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
        let bare: Vec<u8> = "plain english text\r\n".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let all: Vec<u8> = (1..=255u8).filter(|c| *c >= 32 || *c == 9).collect();
        for (b, name) in [(b"caf\xe9 \x80 \x81".to_vec(), "windows-1252"), (sjis, "Shift_JIS"), (wide, "UTF-16LE"), (bare, "UTF-16LE"), (b"\xef\xbb\xbfok\n".to_vec(), "UTF-8"), ("日本 👍\n".as_bytes().to_vec(), "UTF-8"), (all, "windows-1252"), (vec![], "UTF-8")] {
            let o = read(&b, None);
            assert!(!o.hex);
            assert_eq!(o.enc.e.name(), name);
            assert_eq!(o.enc.encode(&o.buf.all()).unwrap(), b);
        }
        assert!(read(b"MZ\x90\0\x03\0\0\0\x04", None).hex, "a program is not text");
        assert_eq!(Enc { e: WINDOWS_1252, bom: false }.encode("ok 日"), Err('日'));
        let mac = read(b"one\rtwo\r", None);
        assert_eq!((mac.eol, mac.buf.lines()), (Eol::Cr, 3));
    }
    #[test]
    fn numbers_come_back_as_the_same_bytes() {
        for n in [0, 1, 7, 8, 9, 15, 16, 17, 300] {
            let b: Vec<u8> = (0..n).map(|i| (i * 37) as u8).collect();
            let o = hex(&b, n as u64);
            assert_eq!(o.buf.all().lines().flat_map(hex_bytes).collect::<Vec<_>>(), b);
            assert!(!o.lossy && o.buf.all().lines().all(|l| l.find("  ") == Some(8) && l.as_bytes()[59] == b' '));
        }
        // Text in the letters must not be taken for numbers.
        assert_eq!(hex_bytes(&hex_row(0, b"ab")), b"ab");
        assert!(read(b"a\xff", Some(UTF8)).lossy && !read(b"a\xff", None).lossy);
    }
    #[test]
    fn a_paste_is_only_text() {
        let p = paste("a\0b\r\nc\nd\re\u{200b}\x1b[0m\tend\u{2028}x", Eol::Crlf, true);
        assert_eq!(p, Paste { text: "ab\r\nc\r\nd\r\ne\u{200b}[0m\tend\r\nx".into(), broken: 2, hidden: 1 });
        // Emoji and other writing need their joiners.
        let family = "👩‍👩‍👧 नमस्ते שלום";
        assert_eq!(paste(family, Eol::Lf, true), Paste { text: family.into(), broken: 0, hidden: 0 });
    }
    /// The same text, read whole and read in pieces, in three encodings.
    #[test]
    fn big_files_read_in_pieces() {
        let text = "a line of log, 日本 👍 é\r\n".repeat(60_000);
        for enc in [UTF8, Enc { e: UTF_16LE, bom: true }, Enc { e: SHIFT_JIS, bom: false }] {
            let t = if enc.e == SHIFT_JIS { text.replace(['👍', 'é'], "字") } else { text.clone() };
            let f = std::env::temp_dir().join(format!("zakki big {} {}", std::process::id(), enc.e.name()));
            std::fs::write(&f, enc.encode(&t).unwrap()).unwrap();
            let size = std::fs::metadata(&f).unwrap().len();
            let o = big(share(&f).unwrap(), size, Some(enc)).unwrap();
            assert_eq!((o.buf.len(), o.buf.lines()), (t.len(), 60_001));
            assert!(o.buf.all() == t);
            assert_eq!(o.buf.line(43_210), t.lines().next().unwrap());
            let mut b = o.buf.clone();
            b.replace(500_000..500_000, "x");
            b.replace(b.line_start(30_000)..b.line_start(50_000), "gone\n");
            assert_eq!(b.lines(), 40_002);
            drop((b, o));
            std::fs::remove_file(f).unwrap();
        }
        // Says UTF-8 for 4 MB, then is not.
        let f = std::env::temp_dir().join(format!("zakki turn {}", std::process::id()));
        let mut b = b"plain\n".repeat(1 << 20);
        b.extend(b"caf\xe9\n");
        std::fs::write(&f, &b).unwrap();
        let o = big(share(&f).unwrap(), b.len() as u64, None).unwrap();
        assert_eq!(o.buf.line((1 << 20) + 0), "café");
        drop(o);
        std::fs::remove_file(f).unwrap();
    }
}
