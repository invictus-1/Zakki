//! Drawing without a graphics device: a bitmap in memory, our own shapes, and letters that DirectWrite shapes and
//! rasterises one by one. They are kept and copied from then on, so a full window costs a few milliseconds.
//! Direct2D would do the same work at 30 ms a frame and 40 MB (measured), because without a device it emulates one.
use crate::words::key;
use crate::{path, theme, Theme};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, hash::{Hash, Hasher}, ops::Range, ptr::null_mut, rc::Rc};
use windows::{
    core::{implement, Interface, Ref, Result, BOOL, HSTRING, IUnknown},
    Win32::{Foundation::RECT, Graphics::DirectWrite::*},
};
use windows_sys::Win32::Graphics::Gdi as gdi;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct R { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl R {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> R { R { x, y, w, h } }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn right(&self) -> i32 { self.x + self.w }
    pub fn bottom(&self) -> i32 { self.y + self.h }
    pub fn inset(&self, d: i32) -> R { R::new(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d) }
    pub fn and(&self, o: R) -> R { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); let (w, h) = (self.right().min(o.right()) - x, self.bottom().min(o.bottom()) - y);
        // Nothing in common: no rows either, so that nobody looks for pixels past the end of the picture.
        if w <= 0 || h <= 0 { R::new(x, y, 0, 0) } else { R::new(x, y, w, h) } }
    /// Cuts a piece off one side, and leaves the rest.
    pub fn top(&mut self, h: i32) -> R { let r = R::new(self.x, self.y, self.w, h); self.y += h; self.h -= h; r }
    pub fn foot(&mut self, h: i32) -> R { self.h -= h; R::new(self.x, self.y + self.h, self.w, h) }
    pub fn lead(&mut self, w: i32) -> R { let r = R::new(self.x, self.y, w, self.h); self.x += w; self.w -= w; r }
    pub fn tail(&mut self, w: i32) -> R { self.w -= w; R::new(self.x + self.w, self.y, w, self.h) }
    pub fn mid(&self, w: i32, h: i32) -> R { R::new(self.x + (self.w - w) / 2, self.y + (self.h - h) / 2, w, h) }
}

/// The families in use. What each one is depends on the theme.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fam { Sans, Head, Code, Display, /** Always the plain interface font. */ Plain }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font { pub fam: Fam, pub px: f32, pub bold: bool, pub italic: bool }
const fn f(fam: Fam, px: f32, bold: bool) -> Font { Font { fam, px, bold, italic: false } }
pub const BODY: Font = f(Fam::Sans, 13.0, false);
pub const STRONG: Font = f(Fam::Sans, 13.0, true);
pub const CAPTION: Font = f(Fam::Sans, 12.0, false);
pub const CAP_STRONG: Font = f(Fam::Sans, 12.0, true);
pub const TITLE: Font = f(Fam::Sans, 15.0, true);
pub const FIELD: Font = f(Fam::Sans, 15.0, false);
pub const SMALL_CODE: Font = f(Fam::Code, 12.0, false);
pub const KEY: Font = f(Fam::Code, 11.0, false);

/// A change of look for part of a text.
#[derive(Clone, PartialEq)]
pub struct Look { pub at: Range<u32>, pub font: Font }

struct Run { face: usize, em: f32, g: Vec<(u16, f32, f32, u32)> }
/// Text with its letters placed. DirectWrite's own layout answers where things are, in any direction of writing.
pub struct Text { pub layout: IDWriteTextLayout, runs: Vec<Run>, pub w: f32, pub h: f32, pub rows: u32 }

struct Mask { x: i32, y: i32, w: i32, h: i32, /** Three shares for each pixel: red, green, blue. */ a: Vec<u8> }
enum Shape { Ink(Mask), /** Emoji: layers with colours of their own, or the text's. */ Layers(Vec<(Mask, Option<u32>)>), None }

pub struct Canvas {
    pub w: i32, pub h: i32, pub dc: gdi::HDC, bmp: gdi::HBITMAP, bits: *mut u32,
    pub scale: f32, pub theme: usize, th: &'static Theme, ch: &'static Char, pub clip: R, /** Where the next text gets extra room, and how much. Below 0 it goes before the letter. */ pub gaps: Vec<(u32, f32)>,
    icons: HashMap<(*const u8, i32), Rc<Vec<u8>>>,
    dw: IDWriteFactory5, own: IDWriteFontCollection, mono: HSTRING, sub: bool,
    faces: Vec<(IDWriteFontFace, bool)>, shapes: HashMap<(u32, u16, u32, u8), Rc<Shape>>, weight: usize,
    said: HashMap<u64, Rc<Text>>, curves: HashMap<u32, Rc<[[u8; 256]; 3]>>,
    _keep: IDWriteInMemoryFontFileLoader,
    /** Texts that had no room: what, how wide, and how much there was. */ #[cfg(test)] pub cut: Vec<(String, i32, i32)>,
}

pub fn blend(a: u32, b: u32, t: u32) -> u32 { // t 0..=255, share of a
    let u = 255 - t;
    let f = |s: u32| ((a >> s & 255) * t + (b >> s & 255) * u + 127) / 255;
    f(16) << 16 | f(8) << 8 | f(0)
}

// ---- how each theme is drawn ----

#[derive(Clone, Copy)]
pub struct Char { pub r: f32, pub rm: f32, pub rl: f32, pub edge: f32, pub head: &'static str, pub sans: &'static str, pub glow: Option<u32>, pub caps: bool, /** Down, blur, colour and strength (0 to 255). */ pub shadow: (f32, f32, u32, u32), pub scrim: (u32, u32), pub kanji: &'static str, pub line: &'static str }
const fn ch(r: [f32; 3], head: &'static str, shadow: (f32, f32, u32, u32), scrim: (u32, u32), kanji: &'static str, line: &'static str) -> Char { Char { r: r[0], rm: r[1], rl: r[2], edge: 1.0, head, sans: "Zakki Sans", glow: None, caps: false, shadow, scrim, kanji, line } }
pub static CHARS: &[Char] = &[
    ch([5.0, 8.0, 12.0], "Zakki Pencil", (14.0, 36.0, 0, 128), (0x06080c, 173), "墨", key("Blue-black ink")),
    ch([5.0, 8.0, 12.0], "Zakki Pencil", (10.0, 28.0, 0x18211c, 46), (0x18211c, 107), "原", key("Manuscript paper")),
    ch([5.0, 8.0, 12.0], "Zakki Sans", (12.0, 32.0, 0, 128), (0x050608, 178), "鉛", key("Quiet, like Windows")),
    Char { edge: 2.0, ..ch([5.0, 8.0, 12.0], "Zakki Sans", (0.0, 2.0, 0xffffff, 230), (0, 217), "明", key("Easiest to read")) },
    ch([5.0, 8.0, 12.0], "Zakki Pencil", (12.0, 32.0, 0, 128), (0x050804, 184), "茶", key("Dark tea green")),
    ch([8.0, 12.0, 18.0], "Zakki Pencil", (8.0, 24.0, 0x782846, 41), (0x33161f, 107), "桜", key("Blossom in daylight")),
    Char { glow: Some(0x2de2e6), caps: true, ..ch([0.0; 3], "Zakki Tech", (0.0, 20.0, 0x2de2e6, 60), (0x02060a, 199), "電", key("Neon after midnight")) },
    Char { glow: Some(0x4dff7a), sans: "", ..ch([0.0; 3], "Zakki Term", (0.0, 18.0, 0x4dff7a, 56), (0x000401, 204), "緑", key("A green terminal")) },
];

// ---- letters ----

/// Takes a layout's letters as DirectWrite hands them out.
#[implement(IDWriteTextRenderer)]
struct Take;
thread_local! { static TAKEN: RefCell<Vec<(IDWriteFontFace, f32, Vec<(u16, f32, f32, u32)>)>> = const { RefCell::new(vec![]) }; }
#[allow(clippy::not_unsafe_ptr_arg_deref)]
impl IDWriteTextRenderer_Impl for Take_Impl {
    fn DrawGlyphRun(&self, _: *const c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, about: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
        unsafe {
            let (r, d) = (&*run, &*about);
            let n = r.glyphCount as usize;
            let Some(face) = (*r.fontFace).clone() else { return Ok(()) };
            let (ids, adv) = (std::slice::from_raw_parts(r.glyphIndices, n), std::slice::from_raw_parts(r.glyphAdvances, n));
            // Which letter each glyph belongs to, for its colour.
            let mut pos = vec![d.textPosition; n];
            if !d.clusterMap.is_null() { for (i, g) in std::slice::from_raw_parts(d.clusterMap, d.stringLength as usize).iter().enumerate().rev() { if let Some(p) = pos.get_mut(*g as usize) { *p = d.textPosition + i as u32; } } }
            let rtl = r.bidiLevel % 2 == 1;
            let mut at = x;
            let g = (0..n).map(|i| {
                let o = if r.glyphOffsets.is_null() { DWRITE_GLYPH_OFFSET::default() } else { *r.glyphOffsets.add(i) };
                if rtl { at -= adv[i]; }
                let p = (ids[i], at + if rtl { -o.advanceOffset } else { o.advanceOffset }, y - o.ascenderOffset, pos[i]);
                if !rtl { at += adv[i]; }
                p
            }).collect();
            TAKEN.with(|t| t.borrow_mut().push((face, r.fontEmSize, g)));
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
    fn DrawStrikethrough(&self, _: *const c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
    fn DrawInlineObject(&self, _: *const c_void, _: f32, _: f32, _: Ref<IDWriteInlineObject>, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
}
impl IDWritePixelSnapping_Impl for Take_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> { Ok(true.into()) }
    fn GetCurrentTransform(&self, _: *const c_void, m: *mut DWRITE_MATRIX) -> Result<()> { unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() }; } Ok(()) }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> { Ok(1.0) }
}

static FONTS: &[&[u8]] = &[include_bytes!("../assets/fonts/sans.ttf"), include_bytes!("../assets/fonts/sans-bold.ttf"), include_bytes!("../assets/fonts/sans-italic.ttf"), include_bytes!("../assets/fonts/pencil.ttf"), include_bytes!("../assets/fonts/tech.ttf"), include_bytes!("../assets/fonts/term.ttf"), include_bytes!("../assets/fonts/display.ttf")];

/// Letters on a screen need more than a plain mix of two colours, or light text looks heavy and dark text thin.
/// This is the correction Windows itself uses, for a gamma of 1.8.
fn curve(c: u32) -> [[u8; 256]; 3] {
    let ch = |s: u32| (c >> s & 255) as f32 / 255.0;
    let light = ch(16) * 0.3 + ch(8) * 0.59 + ch(0) * 0.11;
    let k = 0.5 * (3.0 - 4.0 * light).clamp(0.0, 1.0) + 0.1;
    let mut out = [[0; 256]; 3];
    for (i, s) in [16, 8, 0].into_iter().enumerate() { for a in 0..256 {
        let x = a as f32 / 255.0;
        let x = x * (k + 1.0) / (x * k + 1.0);
        let f = ch(s);
        let y = x + x * (1.0 - x) * ((0.1476 * f - 0.8946) * x + (1.4714 * f - 0.3247));
        out[i][a] = (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    } }
    out
}

impl Canvas {
    pub fn new(scale: f32, theme: usize) -> Canvas {
        unsafe {
            let dc = gdi::CreateCompatibleDC(null_mut());
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).expect("DirectWrite");
            let load = dw.CreateInMemoryFontFileLoader().expect("font loader");
            let _ = dw.RegisterFontFileLoader(&load);
            let set = dw.CreateFontSetBuilder().expect("font set");
            for b in FONTS { if let Ok(f) = load.CreateInMemoryFontFileReference(&dw, b.as_ptr() as *const _, b.len() as u32, None) { let _ = set.AddFontFile(&f); } }
            let own = set.CreateFontSet().and_then(|s| dw.CreateFontCollectionFromFontSet(&s)).and_then(|c| c.cast()).expect("fonts");
            // Cascadia comes with Windows 11. Older Windows may only have Consolas.
            let mono = (|| { let mut c = None; dw.GetSystemFontCollection(false, &mut c, false).ok()?; let c: IDWriteFontCollection = c?.cast().ok()?; ["Cascadia Code", "Cascadia Mono", "Consolas"].into_iter().map(HSTRING::from).find(|n| { let (mut i, mut ok) = (0, BOOL(0)); c.FindFamilyName(n, &mut i, &mut ok).is_ok() && ok.as_bool() }) })().unwrap_or_else(|| HSTRING::from("Consolas"));
            let mut kind = 0u32;
            let mut on = 0u32;
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            SystemParametersInfoW(SPI_GETFONTSMOOTHING, 0, &mut on as *mut _ as *mut _, 0);
            SystemParametersInfoW(SPI_GETFONTSMOOTHINGTYPE, 0, &mut kind as *mut _ as *mut _, 0);
            Canvas { w: 0, h: 0, dc, bmp: null_mut(), bits: null_mut(), scale, theme, th: theme::of(theme).0, ch: theme::of(theme).1, clip: R::default(), gaps: vec![], icons: HashMap::new(), dw, own, mono, sub: on != 0 && kind == 2, faces: vec![], shapes: HashMap::new(), weight: 0, said: HashMap::new(), curves: HashMap::new(), _keep: load, #[cfg(test)] cut: vec![] }
        }
    }
    pub fn set_scale(&mut self, s: f32) { if s != self.scale { self.scale = s; self.forget(); } }
    pub fn set_theme(&mut self, t: usize) { let (th, ch) = theme::of(t); if !std::ptr::eq(th, self.th) || t != self.theme { (self.theme, self.th, self.ch) = (t, th, ch); self.forget(); } }
    /// The words are others now.
    pub fn reword(&mut self) { self.said.clear(); }
    fn forget(&mut self) { self.icons.clear(); self.said.clear(); self.shapes.clear(); self.curves.clear(); self.weight = 0; }
    pub fn th(&self) -> &'static Theme { self.th }
    pub fn ch(&self) -> &'static Char { self.ch }
    pub fn resize(&mut self, w: i32, h: i32) {
        if (w, h) == (self.w, self.h) || w <= 0 || h <= 0 { return; }
        unsafe {
            let mut bi: gdi::BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = gdi::BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let bmp = gdi::CreateDIBSection(self.dc, &bi, gdi::DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() { return; }
            gdi::SelectObject(self.dc, bmp);
            if !self.bmp.is_null() { gdi::DeleteObject(self.bmp); }
            self.bmp = bmp; self.bits = bits as *mut u32; self.w = w; self.h = h; self.clip = R::new(0, 0, w, h);
        }
    }
    pub fn px(&self, v: f32) -> i32 { (v * self.scale).round() as i32 }
    pub fn full(&self) -> R { R::new(0, 0, self.w, self.h) }
    /// Limits drawing to `r`; pass the returned rect to `unclip`.
    pub fn clip(&mut self, r: R) -> R { let old = self.clip; self.clip = old.and(r); old }
    pub fn unclip(&mut self, old: R) { self.clip = old; }
    pub fn pixels(&mut self) -> &mut [u32] { if self.bits.is_null() { return &mut []; } unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) } }

    // ---- shapes ----

    pub fn fill(&mut self, r: R, c: u32) { let (r, w) = (r.and(self.clip), self.w); let p = self.pixels(); if r.w > 0 { for y in r.y..r.bottom() { p[(y * w + r.x) as usize..(y * w + r.right()) as usize].fill(c); } } }
    pub fn tint(&mut self, r: R, c: u32, t: u32) { let (r, w) = (r.and(self.clip), self.w); let p = self.pixels(); for y in r.y..r.bottom() { for q in &mut p[(y * w + r.x) as usize..(y * w + r.right()) as usize] { *q = blend(c, *q, t); } } }
    /// What is at `r` now, for `veil` to fade back to.
    pub fn grab(&mut self, r: R) -> (R, Vec<u32>) { let (r, w) = (r.and(self.full()), self.w); let p = self.pixels(); (r, (r.y..r.bottom()).flat_map(|y| p[(y * w + r.x) as usize..(y * w + r.right()) as usize].iter().copied()).collect()) }
    /// Shows what was drawn since `grab` only this much, 0 to 255.
    pub fn veil(&mut self, (r, old): &(R, Vec<u32>), t: u32) { let w = self.w; let p = self.pixels(); for (i, o) in old.iter().enumerate() { let i = i as i32; let at = ((r.y + i / r.w) * w + r.x + i % r.w) as usize; p[at] = blend(p[at], *o, t); } }
    pub fn round(&mut self, r: R, rad: f32, c: u32) { self.rounded(r, rad, c, None) }
    pub fn boxed(&mut self, r: R, rad: f32, fill: u32, edge: u32, thick: f32) { let e = self.px(thick).max(1) as f32; self.rounded(r, rad, fill, Some((edge, e))) }
    fn rounded(&mut self, r: R, rad: f32, c: u32, edge: Option<(u32, f32)>) {
        let (v, w) = (r.and(self.clip), self.w);
        let rad = (rad * self.scale).min(r.w as f32 / 2.0).min(r.h as f32 / 2.0).max(0.0);
        let (cx, cy) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
        let (hx, hy) = (r.w as f32 / 2.0 - rad, r.h as f32 / 2.0 - rad);
        let band = rad.max(edge.map_or(0.0, |e| e.1)).ceil() as i32 + 1;
        let p = self.pixels();
        for y in v.y..v.bottom() {
            let mid = y >= r.y + band && y < r.bottom() - band;
            let mut x = v.x;
            while x < v.right() {
                // Straight inside: no corner and no edge to think about.
                if x >= r.x + band && x < r.right() - band && (mid || edge.is_none()) { let end = (r.right() - band).min(v.right()); p[(y * w + x) as usize..(y * w + end) as usize].fill(c); x = end; continue; }
                let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - hx, (y as f32 + 0.5 - cy).abs() - hy);
                let d = if rad > 0.0 { (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad } else { qx.max(qy) };
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { let i = (y * w + x) as usize; let col = edge.map_or(c, |(e, t)| blend(e, c, ((d + t + 0.5).clamp(0.0, 1.0) * 255.0) as u32)); p[i] = blend(col, p[i], (cov * 255.0) as u32); }
                x += 1;
            }
        }
    }
    /// Only the outline of a rounded box.
    pub fn ring(&mut self, r: R, rad: f32, c: u32, thick: f32) {
        let t = self.px(thick).max(1);
        let keep = self.grab(r);
        self.rounded(r, rad, c, None);
        let (inner, w) = (r.inset(t), self.w);
        let rad = (rad * self.scale - t as f32).max(0.0).min(inner.w as f32 / 2.0).min(inner.h as f32 / 2.0);
        let (cx, cy) = (inner.x as f32 + inner.w as f32 / 2.0, inner.y as f32 + inner.h as f32 / 2.0);
        let v = keep.0;
        let p = self.pixels();
        for y in v.y..v.bottom() { for x in v.x..v.right() {
            let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - inner.w as f32 / 2.0 + rad, (y as f32 + 0.5 - cy).abs() - inner.h as f32 / 2.0 + rad);
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 { let i = (y * w + x) as usize; p[i] = blend(keep.1[((y - v.y) * v.w + x - v.x) as usize], p[i], (cov * 255.0) as u32); }
        } }
    }
    /// What a floating box casts on the page: a shadow, or a glow in the neon themes.
    pub fn shadow(&mut self, r: R) {
        let (down, blur, c, t) = self.ch().shadow;
        let rad = self.ch().rm * self.scale;
        let (b, dy) = (blur * self.scale, self.px(down));
        let s = R::new(r.x, r.y + dy, r.w, r.h);
        let (v, w) = (s.inset(-(b as i32)).and(self.clip), self.w);
        let (cx, cy) = (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0);
        let (hx, hy) = (s.w as f32 / 2.0 - rad, s.h as f32 / 2.0 - rad);
        let p = self.pixels();
        for y in v.y..v.bottom() { for x in v.x..v.right() {
            if r.has(x, y) { continue; }
            let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - hx, (y as f32 + 0.5 - cy).abs() - hy);
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let k = (1.0 - (d + b * 0.4) / (b * 1.4)).clamp(0.0, 1.0);
            if k > 0.0 { let i = (y * w + x) as usize; p[i] = blend(c, p[i], (k * k * t as f32) as u32); }
        } }
    }
    pub fn mask(&mut self, m: &[u8], r: R, c: u32, t: u32) {
        let (v, w) = (r.and(self.clip), self.w);
        let p = self.pixels();
        for y in v.y..v.bottom() { for x in v.x..v.right() { let a = m[((y - r.y) * r.w + x - r.x) as usize] as u32 * t / 255; if a > 0 { let i = (y * w + x) as usize; p[i] = blend(c, p[i], a); } } }
    }
    pub fn icon(&mut self, d: &'static str, x: i32, y: i32, size: i32, c: u32) {
        let m = self.icons.entry((d.as_ptr(), size)).or_insert_with(|| Rc::new(path::icon(d, size))).clone();
        self.mask(&m, R::new(x, y, size, size), c, 255);
    }

    // ---- text ----

    fn family(&self, fam: Fam) -> (bool, HSTRING) { let c = self.ch(); let n = match fam { Fam::Sans => c.sans, Fam::Head => c.head, Fam::Code => "", Fam::Display => "Zakki Display", Fam::Plain => "Zakki Sans" }; if n.is_empty() { (false, self.mono.clone()) } else { (true, n.into()) } }
    /// The pencil and neon faces come in one weight, which counts as their bold.
    fn weight_of(&self, f: &Font) -> DWRITE_FONT_WEIGHT { DWRITE_FONT_WEIGHT(match f.fam { Fam::Display => 600, Fam::Head if self.ch().head == "Zakki Term" => 400, Fam::Head => 600, _ => if f.bold { 600 } else { 400 } }) }
    /// Places text. `width` is where it wraps, if it does; `line` how high each row is; `tab` how wide a tab is. Sizes in points.
    pub fn place(&mut self, s: &[u16], font: Font, looks: &[Look], width: Option<f32>, line: f32, tab: f32) -> Text { self.place_in("en-us", s, font, looks, width, line, tab) }
    /// The place says which letters Chinese and Japanese signs get, as they share their numbers.
    #[allow(clippy::too_many_arguments)]
    fn place_in(&mut self, tongue: &str, s: &[u16], font: Font, looks: &[Look], width: Option<f32>, line: f32, tab: f32) -> Text {
        unsafe {
            let k = self.scale;
            let (own, name) = self.family(font.fam);
            let fmt = self.dw.CreateTextFormat(&name, if own { Some(&self.own) } else { None }, self.weight_of(&font), if font.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL }, DWRITE_FONT_STRETCH_NORMAL, font.px * k, &HSTRING::from(tongue)).expect("text format");
            let _ = fmt.SetWordWrapping(if width.is_some() { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            // Every row is as high as the design says, with the letters' foot at the same place in it.
            let h = (line * k).round();
            let _ = fmt.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, h, (h / 2.0 + font.px * k * 0.36).round());
            if tab > 0.0 { let _ = fmt.SetIncrementalTabStop(tab * k); }
            let layout = self.dw.CreateTextLayout(s, &fmt, width.map_or(1e7, |w| (w * k).max(1.0)), 1e7).expect("text layout");
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: s.len() as u32 };
            if font.fam == Fam::Code || !own { if let Ok(t) = self.dw.CreateTypography() { for f in [DWRITE_FONT_FEATURE_TAG_STANDARD_LIGATURES, DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_ALTERNATES, DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_LIGATURES] { let _ = t.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: f, parameter: 0 }); } let _ = layout.SetTypography(&t, all); } }
            for l in looks {
                let r = DWRITE_TEXT_RANGE { startPosition: l.at.start, length: l.at.end.saturating_sub(l.at.start) };
                if l.font.fam != font.fam { let (own, n) = self.family(l.font.fam); let _ = layout.SetFontCollection(if own { Some(&self.own) } else { None }, r); let _ = layout.SetFontFamilyName(&n, r); }
                if l.font.px != font.px { let _ = layout.SetFontSize(l.font.px * k, r); }
                if l.font.bold != font.bold || l.font.fam != font.fam { let _ = layout.SetFontWeight(self.weight_of(&l.font), r); }
                if l.font.italic != font.italic { let _ = layout.SetFontStyle(if l.font.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL }, r); }
            }
            // Room behind a letter, for the columns of a table.
            if let Ok(l) = layout.cast::<IDWriteTextLayout1>() { for (p, w) in self.gaps.drain(..) { let _ = l.SetCharacterSpacing((-w).max(0.0), w.max(0.0), 0.0, DWRITE_TEXT_RANGE { startPosition: p, length: 1 }); } }
            TAKEN.with(|t| t.borrow_mut().clear());
            let take: IDWriteTextRenderer = Take.into();
            let _ = layout.Draw(None, &take, 0.0, 0.0);
            let mut runs = vec![];
            for (face, em, g) in TAKEN.with(|t| std::mem::take(&mut *t.borrow_mut())) {
                let i = self.faces.iter().position(|f| f.0 == face).unwrap_or_else(|| { let color = face.cast::<IDWriteFontFace2>().is_ok_and(|f| f.IsColorFont().as_bool()); self.faces.push((face, color)); self.faces.len() - 1 });
                runs.push(Run { face: i, em, g });
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            Text { layout, runs, w: m.widthIncludingTrailingWhitespace, h: m.height, rows: m.lineCount.max(1) }
        }
    }
    fn raster(&self, face: &IDWriteFontFace, id: u16, em: f32, sub: f32) -> Option<Mask> {
        unsafe {
            let (adv, off) = (0f32, DWRITE_GLYPH_OFFSET::default());
            let run = DWRITE_GLYPH_RUN { fontFace: std::mem::ManuallyDrop::new(Some(face.clone())), fontEmSize: em, glyphCount: 1, glyphIndices: &id, glyphAdvances: &adv, glyphOffsets: &off, isSideways: false.into(), bidiLevel: 0 };
            let a = (self.dw.cast::<IDWriteFactory>().ok()?).CreateGlyphRunAnalysis(&run, 1.0, None, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, sub, 0.0);
            drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
            let a = a.ok()?;
            let b: RECT = a.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1).ok()?;
            let (w, h) = (b.right - b.left, b.bottom - b.top);
            if w <= 0 || h <= 0 || w > 4000 || h > 4000 { return None; }
            let mut v = vec![0u8; (w * h * 3) as usize];
            a.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &b, &mut v).ok()?;
            Some(Mask { x: b.left, y: b.top, w, h, a: v })
        }
    }
    fn shape(&mut self, face: usize, id: u16, em: f32, sub: u8) -> Rc<Shape> {
        let key = (face as u32, id, em.to_bits(), sub);
        if let Some(s) = self.shapes.get(&key) { return s.clone(); }
        if self.weight > 6 << 20 { self.shapes.clear(); self.weight = 0; }
        let (f, color) = self.faces[face].clone();
        let gray = |mut m: Mask| { for p in m.a.chunks_exact_mut(3) { let v = ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8; p.fill(v); } m };
        let layers = color.then(|| unsafe {
            let (adv, off) = (0f32, DWRITE_GLYPH_OFFSET::default());
            let run = DWRITE_GLYPH_RUN { fontFace: std::mem::ManuallyDrop::new(Some(f.clone())), fontEmSize: em, glyphCount: 1, glyphIndices: &id, glyphAdvances: &adv, glyphOffsets: &off, isSideways: false.into(), bidiLevel: 0 };
            let e = (self.dw.cast::<IDWriteFactory2>().ok()?).TranslateColorGlyphRun(0.0, 0.0, &run, None, DWRITE_MEASURING_MODE_NATURAL, None, 0);
            drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
            let e = e.ok()?;
            let mut v = vec![];
            while e.MoveNext().ok()?.as_bool() {
                let r = &*e.GetCurrentRun().ok()?;
                let Some(face) = (*r.glyphRun.fontFace).clone() else { continue };
                let c = r.runColor;
                let col = (r.paletteIndex != 0xffff).then(|| { let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u32; b(c.a) << 24 | b(c.r) << 16 | b(c.g) << 8 | b(c.b) });
                for i in 0..r.glyphRun.glyphCount as usize { if let Some(m) = self.raster(&face, *r.glyphRun.glyphIndices.add(i), em, 0.0) { v.push((gray(m), col)); } }
            }
            (!v.is_empty()).then_some(v)
        }).flatten();
        let s = match layers {
            Some(v) => Shape::Layers(v),
            None => match self.raster(&f, id, em, sub as f32 / 4.0) { Some(m) => Shape::Ink(if self.sub { m } else { gray(m) }), None => Shape::None },
        };
        self.weight += 64 + match &s { Shape::Ink(m) => m.a.len(), Shape::Layers(v) => v.iter().map(|m| m.0.a.len()).sum(), _ => 0 };
        let s = Rc::new(s);
        self.shapes.insert(key, s.clone());
        s
    }
    fn curve(&mut self, c: u32) -> Rc<[[u8; 256]; 3]> { if self.curves.len() > 300 { self.curves.clear(); } self.curves.entry(c).or_insert_with(|| Rc::new(curve(c))).clone() }
    /// Draws placed text with its top left corner at `x`, `y`. `color` is asked for each letter's, by its place.
    pub fn draw(&mut self, t: &Text, x: f32, y: f32, color: impl Fn(u32) -> u32) {
        let (clip, w) = (self.clip, self.w);
        let mut last = (u32::MAX, self.curve(0));
        for r in &t.runs {
            for (id, gx, gy, pos) in &r.g {
                let (fx, fy) = (x + gx, (y + gy).round() as i32);
                let reach = (r.em * 2.0) as i32;
                if fx as i32 > clip.right() + reach || (fx as i32) < clip.x - reach * 2 || fy - reach > clip.bottom() || fy + reach < clip.y { continue; }
                let q = (fx * 4.0).round() as i32;
                let s = self.shape(r.face, *id, r.em, q.rem_euclid(4) as u8);
                let ox = q.div_euclid(4);
                let c = color(*pos);
                let put = |cv: &mut Canvas, m: &Mask, c: u32, k: &[[u8; 256]; 3], a: u32| {
                    let b = R::new(ox + m.x, fy + m.y, m.w, m.h);
                    let v = b.and(clip);
                    let p = cv.pixels();
                    let (cr, cg, cb) = (c >> 16 & 255, c >> 8 & 255, c & 255);
                    for yy in v.y..v.bottom() {
                        let mut i = ((yy - b.y) * b.w + v.x - b.x) as usize * 3;
                        for d in &mut p[(yy * w + v.x) as usize..(yy * w + v.right()) as usize] {
                            let s = &m.a[i..i + 3];
                            i += 3;
                            if s[0] | s[1] | s[2] == 0 { continue; }
                            let f = |s: u8, k: &[u8; 256], c: u32, o: u32| { let t = k[s as usize] as u32 * a / 255; (c * t + o * (255 - t) + 127) / 255 };
                            let o = *d;
                            *d = f(s[0], &k[0], cr, o >> 16 & 255) << 16 | f(s[1], &k[1], cg, o >> 8 & 255) << 8 | f(s[2], &k[2], cb, o & 255);
                        }
                    }
                };
                match &*s {
                    Shape::Ink(m) => { if last.0 != c { last = (c, self.curve(c)); } let k = last.1.clone(); put(self, m, c, &k, 255); }
                    Shape::Layers(v) => for (m, col) in v { let k = flat(); match col { Some(q) => put(self, m, q & 0xff_ffff, k, q >> 24), None => put(self, m, c, k, 255) } },
                    Shape::None => {}
                }
            }
        }
    }
    /// Text for the interface, placed once and then kept.
    fn say(&mut self, font: Font, s: &str, width: Option<f32>, line: f32) -> Rc<Text> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (font.fam, font.px.to_bits(), font.bold, font.italic, width.map(|w| w.to_bits()), line.to_bits(), s).hash(&mut h);
        let key = h.finish();
        if let Some(t) = self.said.get(&key) { return t.clone(); }
        if self.said.len() > 600 { self.said.clear(); }
        let u: Vec<u16> = s.encode_utf16().take(4000).collect();
        let t = Rc::new(self.place_in(crate::words::lang().locale(), &u, font, &[], width, line, 0.0));
        self.said.insert(key, t.clone());
        t
    }
    pub fn width(&mut self, font: Font, s: &str) -> i32 { self.say(font, s, None, font.px * 1.4).w.ceil() as i32 }
    /// One line, centred in height, cut with an ellipsis. Returns the width used.
    pub fn text(&mut self, font: Font, r: R, c: u32, s: &str) -> i32 {
        if s.is_empty() || r.w <= 0 { return 0; }
        let line = font.px * 1.4;
        let mut t = self.say(font, s, None, line);
        #[cfg(test)]
        if t.w.ceil() as i32 > r.w || r.x + t.w.ceil() as i32 > self.w { self.cut.push((s.into(), t.w.ceil() as i32, r.w.min(self.w - r.x))); }
        if t.w.ceil() as i32 > r.w {
            let room = r.w as f32 - self.say(font, "…", None, line).w;
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let n = unsafe { t.layout.HitTestPoint(room, 1.0, &mut trail, &mut inside, &mut m).map_or(0, |_| m.textPosition) } as usize;
            let mut u: Vec<u16> = s.encode_utf16().take(n).collect();
            if u.last().is_some_and(|c| (0xd800..0xdc00).contains(c)) { u.pop(); }
            t = self.say(font, &(String::from_utf16_lossy(&u).trim_end().to_string() + "…"), None, line);
        }
        let old = self.clip(r);
        let y = r.y as f32 + ((r.h as f32 - t.h) / 2.0).round();
        self.draw(&t, r.x as f32, y, |_| c);
        self.unclip(old);
        t.w.ceil() as i32
    }
    pub fn text_r(&mut self, font: Font, r: R, c: u32, s: &str) -> i32 { let w = self.width(font, s).min(r.w); self.text(font, R::new(r.right() - w, r.y, w, r.h), c, s) }
    pub fn text_c(&mut self, font: Font, r: R, c: u32, s: &str) { let w = self.width(font, s).min(r.w); self.text(font, R::new(r.x + (r.w - w) / 2, r.y, w + 1, r.h), c, s); }
    /// One line in the middle of `one`, the upper part of `r`. If that is too short, more lines in all of `r`.
    pub fn text_or_two(&mut self, font: Font, r: R, one: i32, c: u32, line: f32, s: &str) {
        if self.width(font, s) <= r.w { self.text(font, R::new(r.x, r.y, r.w, one), c, s); return; }
        let h = self.words_h(font, r.w, line, s);
        self.words(font, R::new(r.x, r.y + ((r.h - h) / 2).max(0), r.w, h), c, line, s);
    }
    /// Several lines, each `line` points high. Returns the height used.
    pub fn words(&mut self, font: Font, r: R, c: u32, line: f32, s: &str) -> i32 { let t = self.say(font, s, Some(r.w as f32 / self.scale), line); self.draw(&t, r.x as f32, r.y as f32, |_| c); t.h.round() as i32 }
    pub fn words_h(&mut self, font: Font, w: i32, line: f32, s: &str) -> i32 { let k = self.scale; self.say(font, s, Some(w as f32 / k), line).h.round() as i32 }

    /// Writes the canvas as a PNG (stored, not compressed) for self-tests.
    pub fn png(&mut self, path: &std::path::Path) {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut raw = Vec::with_capacity(h * (w * 3 + 1));
        for row in self.pixels().chunks(w) { raw.push(0); for p in row { raw.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]); } }
        let (mut a, mut b) = (1u32, 0u32);
        for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521; }
        let mut z = vec![0x78, 1];
        let n = raw.chunks(65535).count();
        for (i, c) in raw.chunks(65535).enumerate() { z.push((i + 1 == n) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(c); }
        z.extend((b << 16 | a).to_be_bytes());
        let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 })).collect();
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |t: &[u8], d: &[u8]| { out.extend((d.len() as u32).to_be_bytes()); let s = out.len(); out.extend(t); out.extend(d); let crc = !out[s..].iter().fold(!0u32, |c, x| table[((c ^ *x as u32) & 255) as usize] ^ (c >> 8)); out.extend(crc.to_be_bytes()); };
        let mut hd = Vec::new(); hd.extend((w as u32).to_be_bytes()); hd.extend((h as u32).to_be_bytes()); hd.extend([8, 2, 0, 0, 0]);
        chunk(b"IHDR", &hd); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
        let _ = std::fs::write(path, out);
    }
}
/// No correction, for emoji.
fn flat() -> &'static [[u8; 256]; 3] { static F: std::sync::OnceLock<[[u8; 256]; 3]> = std::sync::OnceLock::new(); F.get_or_init(|| { let l: [u8; 256] = std::array::from_fn(|i| i as u8); [l; 3] }) }

impl Text {
    /// Where a letter starts: left edge, top of its row, height of the row.
    pub fn at(&self, pos: u32) -> (f32, f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = self.layout.HitTestTextPosition(pos, false, &mut x, &mut y, &mut m); }
        (x, m.top, m.height)
    }
    /// The place nearest to a point.
    pub fn hit(&self, x: f32, y: f32) -> u32 {
        let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = self.layout.HitTestPoint(x, y, &mut trail, &mut inside, &mut m); }
        if !trail.as_bool() { return m.textPosition; }
        // Behind the last letter of a wrapped row is the start of the next one. A click there, or Up and Down, mean this row.
        let p = m.textPosition + m.length;
        if !inside.as_bool() && self.at(p).1 > m.top + m.height / 2.0 { m.textPosition } else { p }
    }
    /// The boxes that cover a stretch of text. Text in two directions can need several.
    pub fn boxes(&self, r: Range<u32>) -> Vec<(f32, f32, f32, f32)> {
        if r.end <= r.start { return vec![]; }
        unsafe {
            let mut n = 0;
            let mut v = vec![DWRITE_HIT_TEST_METRICS::default(); self.rows as usize + 8];
            if self.layout.HitTestTextRange(r.start, r.end - r.start, 0.0, 0.0, Some(&mut v), &mut n).is_err() { v.resize(n as usize, Default::default()); if self.layout.HitTestTextRange(r.start, r.end - r.start, 0.0, 0.0, Some(&mut v), &mut n).is_err() { return vec![]; } }
            v.truncate(n as usize);
            v.iter().map(|m| (m.left, m.top, m.width, m.height)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A picture to look at: shots/text.png.
    #[test]
    fn draws_text() {
        let mut c = Canvas::new(1.0, 0);
        c.resize(900, 420);
        let t = c.th();
        c.fill(c.full(), t.page);
        let u: Vec<u16> = "fn main() { let x = \"日本語 👍🏽 שלום\"; } // != => \u{e9}".encode_utf16().collect();
        let now = std::time::Instant::now();
        let p = c.place(&u, Font { fam: Fam::Code, px: 14.0, bold: false, italic: false }, &[Look { at: 36..50, font: Font { fam: Fam::Code, px: 14.0, bold: false, italic: true } }], None, 22.0, 32.0);
        println!("place {:?}", now.elapsed());
        for i in 0..6 { c.draw(&p, 20.0 + i as f32 * 0.25, 10.0 + i as f32 * 22.0, |i| if i < 2 { t.syn_keyword } else if i > 35 { t.syn_comment } else { t.ink }); }
        c.text(Font { fam: Fam::Head, px: 30.0, bold: true, italic: false }, R::new(20, 150, 600, 40), t.ink, "Things to try this weekend 日本");
        c.text(BODY, R::new(20, 200, 600, 20), t.ink, "Ask Aya about the keyboard switches before Friday. 設定 👩‍👩‍👧 ❤️");
        c.text(STRONG, R::new(20, 220, 200, 20), t.ink_muted, "This one is cut because it is too long");
        c.text(Font { fam: Fam::Display, px: 40.0, bold: true, italic: false }, R::new(500, 150, 300, 60), t.accent_ink, "雑記 Zakki");
        let b = R::new(20, 260, 300, 100);
        c.shadow(b);
        c.boxed(b, 8.0, t.surface_raised, t.line_strong, 1.0);
        c.words(BODY, R::new(34, 270, 270, 80), t.ink, 18.0, "Several words that wrap onto more than one line, as they do in a notice.");
        for (i, d) in [path::NOTE, path::CODE, path::SEARCH, path::SETTINGS, path::PALETTE, path::REPLACE, path::UPDATE, path::PIN, path::CHECK, path::KEYS].into_iter().enumerate() { c.icon(d, 350 + i as i32 * 30, 280, 16, t.ink); c.icon(d, 350 + i as i32 * 40, 320, 28, t.second); }
        c.ring(R::new(350, 360, 120, 30), 6.0, t.focus, 2.0);
        std::fs::create_dir_all("shots").unwrap();
        c.png(std::path::Path::new("shots/text.png"));
        let now = std::time::Instant::now();
        for i in 0..500 { c.draw(&p, 20.0, (i % 19) as f32 * 22.0, |_| t.ink); }
        println!("500 lines {:?}", now.elapsed());
        assert_eq!(p.hit(p.at(5).0 + 1.0, 5.0), 5);
    }
}
