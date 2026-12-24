//! Printing, through Windows' own box and printer drivers. Black on white, with the name and page number on top.
use crate::words::tr;
use crate::{os, with};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::*, UI::Controls::Dialogs::*};

pub fn print(h: HWND, text: &str, name: &str, tab: usize, code: bool) {
    unsafe {
        let mut p: PRINTDLGW = std::mem::zeroed();
        (p.lStructSize, p.hwndOwner, p.Flags, p.nCopies) = (size_of::<PRINTDLGW>() as u32, h, PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE, 1);
        if PrintDlgW(&mut p) == 0 { return; }
        for m in [p.hDevMode, p.hDevNames] { if !m.is_null() { GlobalFree(m); } }
        let ok = pages(p.hDC, text, name, tab, code);
        DeleteDC(p.hDC);
        with(h, |a| a.say(if ok { tr("Sent to the printer") } else { tr("The printer did not take it") }));
    }
}
unsafe fn pages(dc: HDC, text: &str, name: &str, tab: usize, code: bool) -> bool {
    let cap = |i: u32| GetDeviceCaps(dc, i as i32);
    let dpi = cap(LOGPIXELSY);
    // 2 cm from the edge of the paper, less what the printer leaves free anyway.
    let edge = |dpi: i32, off: i32| (dpi * 4 / 5 - off).max(0);
    let (left, top) = (edge(cap(LOGPIXELSX), cap(PHYSICALOFFSETX)), edge(dpi, cap(PHYSICALOFFSETY)));
    let (wide, high) = (cap(HORZRES) - 2 * left, cap(VERTRES) - 2 * top);
    let font = |pt: i32, face: &str| CreateFontW(-pt * dpi / 720, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, 0, 0, os::wide(face).as_ptr());
    let (body, small) = (font(if code { 90 } else { 110 }, if code { "Consolas" } else { "Segoe UI" }), font(85, "Segoe UI"));
    let old = SelectObject(dc, body);
    let mut m: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut m);
    let line = m.tmHeight * 12 / 10;
    let title = os::wide(name);
    let mut job: DOCINFOW = std::mem::zeroed();
    (job.cbSize, job.lpszDocName) = (size_of::<DOCINFOW>() as i32, title.as_ptr());
    if StartDocW(dc, &job) <= 0 || wide <= 0 || high < line * 4 { DeleteObject(body); DeleteObject(small); return false; }
    let (mut page, mut y, mut ok) = (0, high, true);
    'all: for l in text.lines() {
        let mut s = String::new();
        for c in l.chars() { if c == '\t' { let n = tab - s.chars().count() % tab; s.extend(std::iter::repeat_n(' ', n)); } else { s.push(c); } }
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut at = 0;
        loop {
            if y + line > high {
                if page > 0 { ok &= EndPage(dc) > 0; }
                if !ok || StartPage(dc) <= 0 { ok = false; break 'all; }
                page += 1;
                SelectObject(dc, small);
                let n: Vec<u16> = page.to_string().encode_utf16().collect();
                let mut z: SIZE = std::mem::zeroed();
                GetTextExtentPoint32W(dc, n.as_ptr(), n.len() as i32, &mut z);
                TextOutW(dc, left, top, title.as_ptr(), title.len() as i32 - 1);
                TextOutW(dc, left + wide - z.cx, top, n.as_ptr(), n.len() as i32);
                SelectObject(dc, body);
                y = line * 2;
            }
            let (mut fit, mut z) = (0, std::mem::zeroed());
            GetTextExtentExPointW(dc, u[at..].as_ptr(), (u.len() - at).min(4000) as i32, wide, &mut fit, null_mut(), &mut z);
            let mut n = (fit.max(1) as usize).min(u.len() - at);
            // Break between words if there is a place for it, and never inside an emoji.
            if at + n < u.len() { if let Some(b) = u[at..at + n].iter().rposition(|c| *c == 32).filter(|b| *b > n / 3) { n = b + 1; } else if n > 1 && (0xdc00..0xe000).contains(&u[at + n]) { n -= 1; } }
            if n > 0 { ExtTextOutW(dc, left, top + y, 0, null(), u[at..].as_ptr(), n as u32, null()); }
            y += line;
            at += n;
            if at >= u.len() { break; }
        }
    }
    if ok { if page > 0 { ok = EndPage(dc) > 0; } ok &= EndDoc(dc) > 0; } else { AbortDoc(dc); }
    SelectObject(dc, old);
    DeleteObject(body);
    DeleteObject(small);
    ok
}
