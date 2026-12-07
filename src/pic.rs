//! Pictures in notes: from the clipboard into a file, and from a file onto the page. Reading one never holds up the typing.
use crate::{app::{wake, Msg}, day, gfx::{Canvas, R}, os};
use std::{cell::RefCell, collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::SystemTime};
use windows::Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED}};
use windows_core::HSTRING;
use windows_sys::Win32::Foundation::HWND;

/// A picture as it goes onto the page: each dot with its own strength in the top byte.
pub struct Pic { pub w: i32, pub h: i32, pub dots: Vec<u32> }
pub type Want = (PathBuf, i32);
#[derive(Default)]
struct Known { sizes: HashMap<PathBuf, (Option<SystemTime>, Option<(u32, u32)>)>, pics: HashMap<Want, Option<Arc<Pic>>>, want: HashSet<Want> }
thread_local! { static KNOWN: RefCell<Known> = RefCell::default(); }

const ENDS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"];
pub fn is_picture(p: &Path) -> bool { p.extension().is_some_and(|e| ENDS.iter().any(|x| e.eq_ignore_ascii_case(x))) }
/// The file that a note means. Never one on another computer, which a note from a stranger could use to find out who reads it.
pub fn file(target: &str, dir: &Path) -> Option<PathBuf> {
    let t = target.trim().trim_start_matches('<').trim_end_matches('>');
    let t = t.strip_prefix("file:///").unwrap_or(t).replace("%20", " ").replace('/', "\\");
    if t.is_empty() || t.starts_with("\\") || t.contains("://") || t.contains(":\\\\") { return None; }
    let p = dir.join(&t);
    is_picture(&p).then_some(p)
}

fn factory() -> windows_core::Result<IWICImagingFactory> { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
fn frame(f: &IWICImagingFactory, p: &Path) -> windows_core::Result<IWICBitmapFrameDecode> { unsafe { f.CreateDecoderFromFilename(&HSTRING::from(p.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0) } }
fn measure(p: &Path) -> Option<(u32, u32)> { let (mut w, mut h) = (0, 0); unsafe { frame(&factory().ok()?, p).ok()?.GetSize(&mut w, &mut h).ok()?; } (w > 0 && h > 0 && w <= 30_000 && h <= 30_000).then_some((w, h)) }
fn read(p: &Path, w: i32) -> windows_core::Result<Pic> {
    unsafe {
        let f = factory()?;
        let src = frame(&f, p)?;
        let (mut a, mut b) = (0, 0);
        src.GetSize(&mut a, &mut b)?;
        let w = (w.max(1) as u32).min(a.max(1));
        let h = ((b as u64 * w as u64 / a.max(1) as u64) as u32).max(1);
        let s = f.CreateBitmapScaler()?;
        s.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut v = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut v)?;
        Ok(Pic { w: w as i32, h: h as i32, dots: v.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect() })
    }
}

/// How big a picture is, in its own dots. Only its first bytes are read, once.
pub fn size(p: &Path) -> Option<(u32, u32)> {
    let when = fs::metadata(p).ok().and_then(|m| m.modified().ok());
    KNOWN.with_borrow_mut(|k| {
        if let Some((w, s)) = k.sizes.get(p) { if *w == when { return *s; } }
        let s = when.and_then(|_| measure(p));
        k.sizes.insert(p.into(), (when, s));
        k.pics.retain(|w, _| w.0 != p);
        s
    })
}
/// The picture at this width, or nothing yet.
pub fn get(p: &Path, w: i32) -> Option<Arc<Pic>> { KNOWN.with_borrow_mut(|k| { let key = (p.to_path_buf(), w); match k.pics.get(&key) { Some(x) => x.clone(), None => { k.want.insert(key); None } } }) }
/// Sends off for what the last picture of the window did not have.
pub fn ask(send: &mpsc::Sender<Msg>, window: isize) {
    let v: Vec<Want> = KNOWN.with_borrow_mut(|k| {
        // Only so many stay in memory.
        if k.pics.values().flatten().map(|p| p.dots.len()).sum::<usize>() > 12 << 20 { k.pics.clear(); }
        for w in k.want.iter() { k.pics.insert(w.clone(), None); }
        k.want.drain().collect()
    });
    if v.is_empty() { return; }
    let (s, window) = (send.clone(), window);
    std::thread::spawn(move || for w in v { if let Ok(p) = read(&w.0, w.1) { let _ = s.send(Msg::Pic(w, Arc::new(p))); wake(window)(); } });
}
#[cfg(test)]
pub fn read_now() { let v: Vec<Want> = KNOWN.with_borrow_mut(|k| k.want.drain().collect()); for w in v { let p = read(&w.0, w.1).unwrap(); came(w, p.into()); } }
pub fn came(w: Want, p: Arc<Pic>) { KNOWN.with_borrow_mut(|k| { k.pics.insert(w, Some(p)); }); }
pub fn draw(cv: &mut Canvas, p: &Pic, x: i32, y: i32) {
    let r = R::new(x, y, p.w, p.h).and(cv.clip);
    let w = cv.w;
    let to = cv.pixels();
    for j in r.y..r.bottom() { for i in r.x..r.right() {
        let (s, q) = (p.dots[((j - y) * p.w + i - x) as usize], &mut to[(j * w + i) as usize]);
        let a = 255 - (s >> 24);
        *q = if a == 0 { s & 0xff_ffff } else { let m = |k: u32| ((s >> k & 255) + (*q >> k & 255) * a / 255).min(255) << k; m(0) | m(8) | m(16) };
    } }
}

// ---- new pictures ----

/// A free name in the notes' folder for pictures, by the time.
fn place(end: &str) -> PathBuf {
    let dir = os::notes().join("Pictures");
    let _ = fs::create_dir_all(&dir);
    let (n, t) = (day::now(), std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() % 60));
    let (y, m, d) = day::date(n.div_euclid(day::DAY));
    let name = format!("{y}-{m:02}-{d:02} {:02}.{:02}.{t:02}", n.rem_euclid(day::DAY) / 60, n.rem_euclid(60));
    (1..).map(|i| dir.join(if i == 1 { format!("{name}.{end}") } else { format!("{name} {i}.{end}") })).find(|p| !p.exists()).unwrap()
}
/// What another program copied as a picture, saved as a PNG.
pub fn paste(h: HWND) -> Option<PathBuf> {
    let (png, b) = os::clip_picture(h)?;
    let p = place("png");
    let ok = if png { fs::write(&p, &b).is_ok() && measure(&p).is_some() } else { from_bitmap(&b, &p).is_ok() };
    if !ok { let _ = fs::remove_file(&p); }
    ok.then_some(p)
}
fn from_bitmap(b: &[u8], to: &Path) -> windows_core::Result<()> {
    unsafe {
        let f = factory()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let src = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        let out = f.CreateStream()?;
        out.InitializeFromFilename(&HSTRING::from(to.as_os_str()), 0x4000_0000)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut fr = None;
        e.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
        let fr = fr.ok_or(windows_core::Error::empty())?;
        fr.Initialize(None)?;
        fr.SetSize(w, h)?;
        let mut k = GUID_WICPixelFormat24bppBGR;
        fr.SetPixelFormat(&mut k)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&src, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        fr.WriteSource(&c, std::ptr::null())?;
        fr.Commit()?;
        e.Commit()
    }
}
/// A picture file that was dropped on a note is copied beside the notes, unless it is there already.
pub fn take(p: &Path) -> Option<PathBuf> { if p.starts_with(os::notes()) { return Some(p.into()); } measure(p)?; let to = place(&p.extension()?.to_string_lossy().to_lowercase()); fs::copy(p, &to).ok()?; Some(to) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_go_there_and_back() {
        let d = std::env::temp_dir().join(format!("zakki pic {}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        // A bitmap of 2 by 1: red and blue.
        let mut b = b"BM".to_vec();
        b.extend([62u32, 0, 54, 40, 2, 1].iter().flat_map(|n| n.to_le_bytes()));
        b.extend([1, 0, 24, 0]);
        b.extend([0u32, 8, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        b.extend([0, 0, 255, 255, 0, 0, 0, 0]);
        let p = d.join("a b.png");
        // As the clipboard has it.
        assert_eq!(os::bitmap(&b[14..]).unwrap()[10..], b[10..]);
        // With masks, the way screenshots often come: one dot, green.
        let mut m: Vec<u8> = [40u32, 1, 1, 1 | 32 << 16, 3, 4, 0, 0, 0, 0, 0xff0000, 0xff00, 0xff, 0xff00].iter().flat_map(|n| n.to_le_bytes()).collect();
        from_bitmap(&os::bitmap(&m).unwrap(), &d.join("m.png")).unwrap();
        assert_eq!(read(&d.join("m.png"), 9).unwrap().dots, [0xff00_ff00]);
        m.truncate(20);
        assert!(os::bitmap(&m).is_none());
        from_bitmap(&b, &p).unwrap();
        assert_eq!(size(&p), Some((2, 1)));
        assert_eq!(read(&p, 500).unwrap().dots, [0xffff_0000, 0xff00_00ff]);
        assert_eq!(file("<a b.png>", &d), Some(p));
        for t in ["\\\\evil\\a.png", "//evil/a.png", "http://a.b/c.png", "a.exe", "", "file://evil/a.png"] { assert_eq!(file(t, &d), None, "{t}"); }
        fs::remove_dir_all(d).unwrap();
    }
}
