//! What Zakki asks of Windows: the clipboard, file boxes, folders, the registry, and writing a file safely.
use crate::{problem_list::Problem, problems::Detail, trouble};
use std::{ffi::c_void, fs, io, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::OnceLock};
use windows::Win32::{System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED}, UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, IShellLinkW, SHCreateItemFromParsingName, ShellLink, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOTESTFILECREATE, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, SIGDN_FILESYSPATH}};
use windows_core::{Interface, HSTRING, PCWSTR};
use windows_sys::{core::GUID, Win32::{Foundation::*, Security::{Cryptography::*, GetTokenInformation, TokenElevation, TOKEN_QUERY}, Storage::FileSystem::*, System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT, Registry::*, SystemInformation::GetSystemTimePreciseAsFileTime, Threading::*}, UI::{Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW}, Shell::*, WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST, SW_SHOWNORMAL}}}};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn wpath(p: &Path) -> Vec<u16> { use std::os::windows::ffi::OsStrExt; p.as_os_str().encode_wide().chain([0]).collect() }
pub fn text(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }

// ---- the clipboard ----

/// Another program may hold the clipboard for a moment, so ask more than once.
unsafe fn clip(h: HWND) -> bool { for i in 0..12 { if OpenClipboard(h) != 0 { return true; } std::thread::sleep(std::time::Duration::from_millis(5 * i)); } false }
pub fn clip_get(h: HWND) -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) == 0 || !clip(h) { return None; }
        let m = GetClipboardData(CF_UNICODETEXT as u32);
        let p = if m.is_null() { null_mut() } else { GlobalLock(m) as *const u16 as *mut u16 };
        let out = (!p.is_null()).then(|| {
            // Only as far as the memory goes, whether or not the text ends as it should.
            let u = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
            let s = String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]);
            GlobalUnlock(m);
            s
        });
        CloseClipboard();
        out
    }
}
/// Password managers mark what they copy, so that nothing keeps it.
pub fn clip_private() -> bool { unsafe { ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"].iter().any(|n| IsClipboardFormatAvailable(RegisterClipboardFormatW(wide(n).as_ptr())) != 0) } }
/// The clipboard leaves out the first bytes of a bitmap's file.
pub fn bitmap(b: &[u8]) -> Option<Vec<u8>> {
    let n = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let (head, bits, how, used) = (n(0)?, n(12)? >> 16, n(16)?, n(32)?);
    let colors = if bits <= 8 && used == 0 { 1 << bits } else { used };
    // The dots start behind the header, the masks of an old header, and the colours.
    let at = 14u32.checked_add(head)?.checked_add(if head == 40 && how == 3 { 12 } else { 0 })?.checked_add(colors.checked_mul(4)?)?;
    let mut f = b"BM".to_vec();
    for x in [b.len() as u32 + 14, 0, at] { f.extend(x.to_le_bytes()); }
    f.extend(b);
    Some(f)
}
/// A picture that was copied: as a PNG (true), or as a bitmap with its file header put back.
pub fn clip_picture(h: HWND) -> Option<(bool, Vec<u8>)> {
    unsafe {
        let png = RegisterClipboardFormatW(wide("PNG").as_ptr());
        let (p, dib) = (IsClipboardFormatAvailable(png) != 0, IsClipboardFormatAvailable(8) != 0);
        if !p && !dib || !clip(h) { return None; }
        let get = |f: u32| { let m = GetClipboardData(f); let p = if m.is_null() { null_mut() } else { GlobalLock(m) }; (!p.is_null()).then(|| { let v = std::slice::from_raw_parts(p as *const u8, GlobalSize(m)).to_vec(); GlobalUnlock(m); v }) };
        let out = (if p { get(png).filter(|b| b.starts_with(b"\x89PNG")).map(|b| (true, b)) } else { None }).or_else(|| bitmap(&get(8)?).map(|b| (false, b)));
        CloseClipboard();
        out
    }
}
/// Keeps what is on the clipboard out of Windows' clipboard history, and off the person's other devices.
unsafe fn unseen() { let m = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4); if !m.is_null() && SetClipboardData(RegisterClipboardFormatW(wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr()), m).is_null() { GlobalFree(m); } }
pub fn clip_set(h: HWND, s: &str, secret: bool) -> bool {
    unsafe {
        if !clip(h) { return false; }
        let u = wide(s);
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2);
        let mut ok = false;
        if !m.is_null() {
            let p = GlobalLock(m) as *mut u16;
            if !p.is_null() { std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len()); GlobalUnlock(m); ok = !SetClipboardData(CF_UNICODETEXT as u32, m).is_null(); }
            if !ok { GlobalFree(m); }
        }
        if secret { unseen(); }
        CloseClipboard();
        ok
    }
}

/// Text in several shapes at once: plain, as a web page, and as RTF.
pub fn clip_rich(h: HWND, s: &str, html: &[u8], rtf: Option<&str>, secret: bool) -> bool {
    unsafe {
        if !clip(h) { return false; }
        EmptyClipboard();
        let put = |kind: u32, b: &[u8]| {
            let m = GlobalAlloc(GMEM_MOVEABLE, b.len());
            if m.is_null() { return false; }
            let p = GlobalLock(m) as *mut u8;
            if p.is_null() { GlobalFree(m); return false; }
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            GlobalUnlock(m);
            let ok = !SetClipboardData(kind, m).is_null();
            if !ok { GlobalFree(m); }
            ok
        };
        let ok = put(CF_UNICODETEXT as u32, &wide(s).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>());
        put(RegisterClipboardFormatW(wide("HTML Format").as_ptr()), html);
        if let Some(r) = rtf { put(RegisterClipboardFormatW(wide("Rich Text Format").as_ptr()), format!("{r}\0").as_bytes()); }
        if secret { unseen(); }
        CloseClipboard();
        ok
    }
}

// ---- file boxes ----

pub enum Ask { Open, Folder, /** A folder, and what it is for. */ Named(&'static str), Save(String) }
pub fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } }
/// Windows' own box. Nothing chosen gives nothing.
pub fn ask(h: HWND, what: Ask, dir: Option<&Path>) -> Vec<PathBuf> {
    // For tests, which cannot click in Windows' box.
    #[cfg(debug_assertions)]
    if let Some(p) = std::env::var_os("ZAKKI_PICK") { return vec![p.into()]; }
    com();
    let path = |i: IShellItem| unsafe { let p = i.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_hstring(); CoTaskMemFree(Some(p.0 as *const c_void)); Some(PathBuf::from(s.to_os_string())) };
    let go = || -> windows_core::Result<Vec<PathBuf>> {
        unsafe {
            let d: IFileDialog = match &what { Ask::Save(_) => CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.cast()?, _ => CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.cast()? };
            let o = d.GetOptions()? | FOS_FORCEFILESYSTEM;
            d.SetOptions(match &what { Ask::Open => o | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST, Ask::Folder | Ask::Named(_) => o | FOS_PICKFOLDERS, Ask::Save(_) => o | FOS_OVERWRITEPROMPT | FOS_NOTESTFILECREATE })?;
            if let Some(f) = dir.and_then(|d| SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(d.as_os_str()), None).ok()) { d.SetFolder(&f)?; }
            if let Ask::Named(n) = &what { d.SetTitle(&HSTRING::from(*n))?; }
            if !matches!(what, Ask::Folder | Ask::Named(_)) {
                let spec = |n: PCWSTR, s: PCWSTR| COMDLG_FILTERSPEC { pszName: n, pszSpec: s };
                d.SetFileTypes(&[spec(windows_core::w!("All files"), windows_core::w!("*.*")), spec(windows_core::w!("Text files"), windows_core::w!("*.txt")), spec(windows_core::w!("Notes"), windows_core::w!("*.md"))])?;
            }
            if let Ask::Save(n) = &what {
                d.SetFileName(&HSTRING::from(n.as_str()))?;
                if n.ends_with(".txt") { d.SetFileTypeIndex(2)?; d.SetDefaultExtension(windows_core::w!("txt"))?; } else if n.ends_with(".md") { d.SetFileTypeIndex(3)?; d.SetDefaultExtension(windows_core::w!("md"))?; }
            }
            d.Show(Some(windows::Win32::Foundation::HWND(h)))?;
            if let (Ask::Open, Ok(m)) = (&what, d.cast::<IFileOpenDialog>()) { let v = m.GetResults()?; return Ok((0..v.GetCount()?).filter_map(|i| v.GetItemAt(i).ok().and_then(path)).collect()); }
            Ok(path(d.GetResult()?).into_iter().collect())
        }
    };
    go().unwrap_or_default()
}

// ---- folders, and Windows' shell ----

fn known(id: GUID) -> Option<PathBuf> { unsafe { let mut p = null_mut(); if SHGetKnownFolderPath(&id, 0, null_mut(), &mut p) < 0 { return None; } let mut n = 0; while *p.add(n) != 0 { n += 1; } let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); CoTaskMemFree(Some(p as *const c_void)); Some(PathBuf::from(s)) } }
pub fn documents() -> PathBuf { known(FOLDERID_Documents).unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Documents")) }
pub fn programs() -> Option<PathBuf> { known(FOLDERID_Programs) }
pub fn desktop() -> Option<PathBuf> { known(FOLDERID_Desktop) }
/// Where Zakki keeps its settings and the tabs. ZAKKI_HOME is for tests, so they never touch the real ones.
pub fn home() -> &'static Path {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| { let d = home_path(); let _ = fs::create_dir_all(&d); d })
}
/// The same folder, worked out only: nothing is made, so nothing is made through a link either.
pub fn home_path() -> PathBuf {
    // The tests of the parts never touch the person's own files.
    #[cfg(test)]
    return std::env::var_os("ZAKKI_TEST_HOME").map_or_else(|| std::env::temp_dir().join(format!("zakki home {}", std::process::id())), PathBuf::from);
    #[cfg(not(test))]
    std::env::var_os("ZAKKI_HOME").map(|p| std::path::absolute(&p).unwrap_or(p.into())).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| std::env::temp_dir().into_os_string())).join("Zakki"))
}
/// The folder of notes: plain files that any program can read.
pub fn notes() -> &'static Path {
    if let Some(p) = *NOTES.read().unwrap() { return p; }
    // Another program may hold the file for a moment. If it still can't be read, the first folder is used, and the window says so.
    let mut r = fs::read_to_string(home().join(WHERE));
    for _ in 0..8 { if !matches!(&r, Err(e) if e.kind() != io::ErrorKind::NotFound) { break; } std::thread::sleep(std::time::Duration::from_millis(40)); r = fs::read_to_string(home().join(WHERE)); }
    // Zeros, as a power cut can leave them, say nothing.
    if r.as_ref().is_ok_and(|t| t.contains('\0')) { r = Err(io::ErrorKind::InvalidData.into()); }
    if let Err(e) = &r { if e.kind() != io::ErrorKind::NotFound { trouble::note(Problem::SettingsRead, e); } }
    WHERE_UNREAD.store(matches!(&r, Err(e) if e.kind() != io::ErrorKind::NotFound), std::sync::atomic::Ordering::Relaxed);
    let p = r.ok().map(|t| PathBuf::from(t.trim())).filter(|p| p.is_absolute()).unwrap_or_else(first_notes);
    let p: &'static Path = Box::leak(p.into_boxed_path());
    *NOTES.write().unwrap() = Some(p);
    p
}
static NOTES: std::sync::RwLock<Option<&'static Path>> = std::sync::RwLock::new(None);
/// The file that says where the notes are couldn't be read, so they are looked for in the first folder.
static WHERE_UNREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn notes_unread() -> bool { WHERE_UNREAD.load(std::sync::atomic::Ordering::Relaxed) }
/// Holds the folder of notes, if the person chose one.
const WHERE: &str = "notes-folder.txt";
/// Where the notes are unless the person chose another folder.
pub fn first_notes() -> PathBuf { if cfg!(test) { return home().join("notes"); } std::env::var_os("ZAKKI_NOTES").map(|p| std::path::absolute(&p).unwrap_or(p.into())).unwrap_or_else(|| documents().join("Zakki")) }
pub fn set_notes(p: &Path) -> io::Result<()> { write(&home().join(WHERE), true, |w| w.write_all(p.to_string_lossy().as_bytes()))?; notes_again(); Ok(()) }
/// Another window may have moved them.
pub fn notes_again() { *NOTES.write().unwrap() = None; }
pub fn run(h: HWND, verb: &str, file: &str, args: &str) -> bool { com(); let a = wide(args); unsafe { ShellExecuteW(h, wide(verb).as_ptr(), wide(file).as_ptr(), if args.is_empty() { null() } else { a.as_ptr() }, null(), SW_SHOWNORMAL) as isize > 32 || { unopened(&io::Error::last_os_error()); false } } }
/// Notes that another program didn't open. Only a number that any of them could give: another one would tell whether it was a page, a picture or a program.
pub fn unopened(e: &io::Error) {
    let n = e.raw_os_error();
    if n != Some(ERROR_CANCELLED as i32) { trouble::note(Problem::Shell, if matches!(n.map_or(0, |n| n as u32), ERROR_ACCESS_DENIED | ERROR_NOT_ENOUGH_MEMORY | ERROR_VIRUS_INFECTED | ERROR_VIRUS_DELETED | ERROR_ACCESS_DISABLED_BY_POLICY | ERROR_COMMITMENT_LIMIT) { Detail::from(e) } else { Detail::None }); }
}
/// A program of Windows itself. A bare name would also be looked for where a stranger's file was opened.
pub fn windows(p: &str) -> PathBuf { let mut b = [0u16; 300]; let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(b.as_mut_ptr(), 300) }; (if n > 0 && n < 300 { PathBuf::from(text(&b)) } else { "C:\\Windows".into() }).join(p) }
/// Only what a browser or a mail program opens. A note could link to anything, even a program.
pub fn web(h: HWND, url: &str) -> bool { let u = url.to_lowercase(); let full = if u.starts_with("www.") { format!("https://{url}") } else { url.to_string() }; (u.starts_with("https://") || u.starts_with("http://") || u.starts_with("mailto:") || u.starts_with("www.")) && run(h, "open", &full, "") }
pub fn reveal(h: HWND, p: &Path) { run(h, "open", &windows("explorer.exe").to_string_lossy(), &if p.is_dir() { format!("\"{}\"", p.display()) } else { format!("/select,\"{}\"", p.display()) }); }
/// To the Recycle Bin, so it can come back. Notes by itself when that fails.
pub fn recycle(p: &Path) -> bool {
    let mut f = wpath(p);
    f.push(0);
    let mut o: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (o.wFunc, o.pFrom, o.fFlags) = (FO_DELETE, f.as_ptr(), (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16);
    let n = unsafe { SHFileOperationW(&mut o) };
    if n == 0 && o.fAnyOperationsAborted == 0 { return true; }
    // Somebody else may have deleted it already. Of the numbers, only these mean the same here as anywhere in Windows.
    if fs::symlink_metadata(p).is_ok() { trouble::note(Problem::Bin, if matches!(n as u32, ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) { Detail::System(n) } else { Detail::None }); }
    false
}
/// Makes a shortcut.
pub fn link(at: &Path, exe: &Path, about: &str) -> bool {
    com();
    let go = || -> windows_core::Result<()> { unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetDescription(&HSTRING::from(about))?;
        if let Some(d) = exe.parent() { l.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?; }
        l.cast::<windows::Win32::System::Com::IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    } };
    go().is_ok()
}
/// Waits for a program that Windows started, and gives its exit code. None if the person said no.
pub fn run_wait(h: HWND, verb: &str, file: &Path, args: &str) -> Option<u32> {
    com();
    let (v, f, a) = (wide(verb), wpath(file), wide(args));
    let mut i: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    (i.cbSize, i.fMask, i.hwnd, i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, h, v.as_ptr(), f.as_ptr(), a.as_ptr(), SW_SHOWNORMAL);
    unsafe {
        if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() { return None; }
        let mut c = 0;
        windows_sys::Win32::System::Threading::WaitForSingleObject(i.hProcess, 120_000);
        windows_sys::Win32::System::Threading::GetExitCodeProcess(i.hProcess, &mut c);
        CloseHandle(i.hProcess);
        Some(c)
    }
}

/// Starts a program with none of our open files, so nobody waits for it by mistake. Gives its process id.
pub fn launch(exe: &Path, args: &str) -> io::Result<u32> { match begin(exe, args, 0) { Some(p) => { unsafe { CloseHandle(p.0); } Ok(p.1) } None => Err(io::Error::last_os_error()) } }
/// Starts another Zakki.
pub fn start(exe: &Path, args: &str) -> Option<u32> { launch(exe, args).map_err(|e| trouble::note(Problem::Helper, &e)).ok() }
/// Runs a program unseen and gives its exit code. One that takes too long is ended.
pub fn run_out(exe: &Path, args: &str, ms: u32) -> Option<u32> { let (h, _) = begin(exe, args, CREATE_NO_WINDOW)?; unsafe { let done = WaitForSingleObject(h, ms) == 0; let mut c = 0; if done { GetExitCodeProcess(h, &mut c); } else { TerminateProcess(h, 1); } CloseHandle(h); done.then_some(c) } }
pub fn begin(exe: &Path, args: &str, flags: u32) -> Option<(HANDLE, u32)> {
    let mut cmd = wide(&format!("\"{}\" {args}", exe.display()));
    unsafe {
        let (mut s, mut p): (STARTUPINFOW, PROCESS_INFORMATION) = (std::mem::zeroed(), std::mem::zeroed());
        s.cb = size_of::<STARTUPINFOW>() as u32;
        if CreateProcessW(wpath(exe).as_ptr(), cmd.as_mut_ptr(), null(), null(), 0, flags, null(), null(), &s, &mut p) == 0 { return None; }
        CloseHandle(p.hThread);
        Some((p.hProcess, p.dwProcessId))
    }
}
pub fn alive(pid: u32) -> bool { unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if h.is_null() { return GetLastError() == ERROR_ACCESS_DENIED; } let a = WaitForSingleObject(h, 0) != 0; CloseHandle(h); a } }
/// Whether a window of Zakki with this process number is open. Windows gives the number of one that crashed to other programs.
pub fn alive_here(pid: u32) -> bool {
    if !alive(pid) { return false; }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        // One that can't be asked may be a Zakki.
        if h.is_null() { return true; }
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(h);
        let name = PathBuf::from(text(&b)).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        ok == 0 || name.starts_with("zakki") || std::env::current_exe().is_ok_and(|e| e.file_name().is_some_and(|e| e.to_string_lossy().to_lowercase() == name))
    }
}
/// Whether a process runs as administrator. One that cannot be asked counts as another kind than ours.
pub fn elevated(pid: Option<u32>) -> Option<bool> {
    unsafe {
        let h = match pid { Some(p) => OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p), None => GetCurrentProcess() };
        if h.is_null() { return None; }
        let (mut t, mut e, mut n) = (null_mut(), 0u32, 0);
        let ok = OpenProcessToken(h, TOKEN_QUERY, &mut t) != 0 && GetTokenInformation(t, TokenElevation, &mut e as *mut _ as *mut _, 4, &mut n) != 0;
        if !t.is_null() { CloseHandle(t); }
        if pid.is_some() { CloseHandle(h); }
        ok.then_some(e != 0)
    }
}
/// Milliseconds since this process began.
pub fn age() -> f64 { unsafe { let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; let (mut a, mut b, mut c, mut d, mut n) = (z, z, z, z, z); GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut c, &mut d); GetSystemTimePreciseAsFileTime(&mut n); let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (v(n) - v(a)) as f64 / 10_000.0 } }
/// The theme that suits how Windows looks now.
pub fn looks() -> &'static str {
    unsafe {
        let mut c: HIGHCONTRASTW = std::mem::zeroed();
        c.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        if SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, &mut c as *mut _ as *mut _, 0) != 0 && c.dwFlags & HCF_HIGHCONTRASTON != 0 { return "contrast"; }
    }
    if reg_get_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0) { "sumi" } else { "genko" }
}

/// The languages that the person set in Windows, the first one first.
pub fn languages() -> Vec<String> {
    let (mut b, mut n) = (vec![0u16; 2048], 4096);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide("Control Panel\\International\\User Profile").as_ptr(), wide("Languages").as_ptr(), RRF_RT_REG_MULTI_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut n) } == 0;
    let mut v: Vec<String> = if ok { b.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect() } else { vec![] };
    if v.is_empty() { let mut u = [0u16; 85]; unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(u.as_mut_ptr(), 85); } v = vec![text(&u), "en-US".into()]; }
    v
}

/// Shows a new window in front. Tests ask for one that leaves the keyboard where it is.
pub fn front(h: HWND, how: Option<i32>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOWNOACTIVATE};
    let quiet = std::env::var_os("ZAKKI_QUIET").is_some();
    unsafe { if let Some(n) = how { ShowWindow(h, if quiet { SW_SHOWNOACTIVATE } else { n }); } if !quiet { SetForegroundWindow(h); } }
}

// ---- the registry ----

pub fn reg_get_num(root: HKEY, key: &str, name: &str) -> Option<u32> { let (mut v, mut n) = (0u32, 4); (unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY, null_mut(), &mut v as *mut _ as *mut _, &mut n) } == 0).then_some(v) }

pub fn reg_get(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (mut b, mut n) = (vec![0u16; 2048], 4096);
    (unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND | RRF_SUBKEY_WOW6464KEY, null_mut(), b.as_mut_ptr() as *mut _, &mut n) } == 0).then(|| text(&b))
}
/// What is there already isn't written again.
pub fn reg_put(root: HKEY, key: &str, name: &str, v: &str) -> bool { if reg_get(root, key, name).as_deref() == Some(v) { return true; } let v = wide(v); unsafe { RegSetKeyValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr() as *const _, v.len() as u32 * 2) == 0 } }
pub fn reg_num(root: HKEY, key: &str, name: &str, v: u32) -> bool { unsafe { RegSetKeyValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), REG_DWORD, &v as *const _ as *const _, 4) == 0 } }
pub fn reg_cut(root: HKEY, key: &str, name: &str) -> bool { let e = unsafe { RegDeleteKeyValueW(root, wide(key).as_ptr(), wide(name).as_ptr()) }; e == 0 || e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND }
/// Whether there is an entry of this name, of whatever kind.
pub fn reg_has(root: HKEY, key: &str, name: &str) -> bool { unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_ANY | RRF_SUBKEY_WOW6464KEY, null_mut(), null_mut(), null_mut()) == 0 } }
pub fn reg_there(root: HKEY, key: &str) -> bool { unsafe { let mut k = null_mut(); let there = RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_READ, &mut k) == 0; if there { RegCloseKey(k); } there } }
/// Removes a key that holds nothing at all.
pub fn reg_tidy(root: HKEY, key: &str) { unsafe { let mut k = null_mut(); if RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_READ, &mut k) != 0 { return; } let (mut a, mut b) = (1, 1); let ok = RegQueryInfoKeyW(k, null_mut(), null_mut(), null(), &mut a, null_mut(), null_mut(), &mut b, null_mut(), null_mut(), null_mut(), null_mut()) == 0; RegCloseKey(k); if ok && a == 0 && b == 0 { RegDeleteKeyW(root, wide(key).as_ptr()); } } }
/// With everything in it, so only ever a key of our own.
pub fn reg_drop(root: HKEY, key: &str) { if !key.contains("Zakki") && !key.contains("zakki") { return; } unsafe { RegDeleteTreeW(root, wide(key).as_ptr()); } }

// ---- files ----

pub fn sha256(b: &[u8]) -> [u8; 32] { let mut o = [0; 32]; unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, b.as_ptr(), b.len() as u32, o.as_mut_ptr(), 32); } o }
pub fn hash(id: &str, b: &[u8]) -> String { let (a, n) = match id { "md5" => (BCRYPT_MD5_ALG_HANDLE, 16), "sha1" => (BCRYPT_SHA1_ALG_HANDLE, 20), _ => (BCRYPT_SHA256_ALG_HANDLE, 32) }; let mut o = vec![0; n]; unsafe { BCryptHash(a, null(), 0, b.as_ptr(), b.len() as u32, o.as_mut_ptr(), n as u32); } hex(&o) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }

/// A spare file of its own: the first of these names that nothing has yet. A failed write may have left the only
/// complete copy in a spare, so one left by an earlier Zakki, even one with the same process number, is never written
/// over, and it doesn't stop saving either.
fn fresh_spare(name: impl Fn(u32) -> PathBuf) -> io::Result<(PathBuf, fs::File)> {
    for k in 0..64 {
        let p = name(k);
        match fs::File::create_new(&p) { Ok(f) => return Ok((p, f)), Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[test]
fn an_old_spare_is_kept_and_saving_goes_on() {
    let dir = home().join("old spares");
    fs::create_dir_all(&dir).unwrap();
    // As a Zakki with this process number would have left it, beside a new note and an old one.
    for name in ["new.txt", "old.txt"] { fs::write(dir.join(format!("{name}.{}~zakki", std::process::id())), "the only copy").unwrap(); }
    fs::write(dir.join("old.txt"), "before").unwrap();
    for name in ["new.txt", "old.txt"] {
        write(&dir.join(name), true, |w| w.write_all(b"saved")).unwrap();
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "saved");
        assert_eq!(fs::read_to_string(dir.join(format!("{name}.{}~zakki", std::process::id()))).unwrap(), "the only copy");
    }
    // Nothing else is left beside them.
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    let (p, _) = fresh_spare(|k| dir.join(if k == 0 { "old.txt".into() } else { format!("old {k}.txt") })).unwrap();
    assert_eq!((p.file_name().unwrap().to_str().unwrap(), fs::read_to_string(dir.join("old.txt")).unwrap().as_str()), ("old 1.txt", "saved"));
    fs::remove_dir_all(&dir).unwrap();
}

/// Writes a whole new file beside the old one, then swaps them, so a crash can never leave half a file.
/// The old file's rights and dates stay. Where no new file may be made, it writes into the old one.
pub fn write(path: &Path, flush: bool, mut f: impl FnMut(&mut dyn io::Write) -> io::Result<()>) -> io::Result<()> {
    // A link stays a link: the file it points to is the one to write.
    let path = &if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) { fs::canonicalize(path)? } else { path.to_path_buf() };
    let put = |file: fs::File, f: &mut dyn FnMut(&mut dyn io::Write) -> io::Result<()>| -> io::Result<()> { let mut w = io::BufWriter::with_capacity(1 << 16, file); f(&mut w)?; let file = w.into_inner().map_err(|e| e.into_error())?; if flush { file.sync_all()?; } Ok(()) };
    let old = fs::metadata(path).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) { return Err(io::ErrorKind::PermissionDenied.into()); }
    // Into the same file: only once all of it is written down somewhere else. What is written may even come from that file.
    let into = |f: &mut dyn FnMut(&mut dyn io::Write) -> io::Result<()>| -> io::Result<()> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let mut to = fs::OpenOptions::new().write(true).open(path)?;
        let (spare, reserved) = fresh_spare(|_| home().join(format!("write-{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))))?;
        if let Err(e) = put(reserved, f) { let _ = fs::remove_file(&spare); return Err(e); }
        // If this goes wrong, the spare file stays: it has everything.
        let mut from = fs::File::open(&spare)?;
        to.set_len(0)?;
        io::copy(&mut from, &mut to)?;
        if flush { to.sync_all()?; }
        drop(from);
        let _ = fs::remove_file(&spare);
        Ok(())
    };
    if old.is_some() && names(path) > 1 { return into(&mut f); }
    let spare = |k: u32| { let mut t = path.file_name().unwrap_or_default().to_os_string(); t.push(if k == 0 { format!(".{}~zakki", std::process::id()) } else { format!(".{}-{k}~zakki", std::process::id()) }); path.with_file_name(t) };
    let (tmp, file) = match fresh_spare(spare) { Ok(f) => f, Err(e) if old.is_some() => return match fs::OpenOptions::new().write(true).open(path) { Ok(_) => into(&mut f), Err(_) => Err(e) }, Err(e) => return Err(e) };
    let done = put(file, &mut f).and_then(|_| {
        if old.is_none() { return fs::rename(&tmp, path); }
        let (a, b) = (wpath(path), wpath(&tmp));
        for i in 0..8 {
            if unsafe { ReplaceFileW(a.as_ptr(), b.as_ptr(), null(), REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS, null(), null()) } != 0 { return Ok(()); }
            // A virus scanner may be looking at it.
            std::thread::sleep(std::time::Duration::from_millis(4 << i.min(4)));
        }
        fs::rename(&tmp, path)
    });
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done
}
/// How many names a file has. With more than one, swapping would split them.
fn names(p: &Path) -> u32 { use std::os::windows::io::AsRawHandle; let Ok(f) = crate::enc::share(p) else { return 1 }; unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); if GetFileInformationByHandle(f.as_raw_handle() as HANDLE, &mut i) == 0 { 1 } else { i.nNumberOfLinks } } }

/// Runs one of the ignored tests as a Zakki of its own, as each has one problem log. It calls `did_it` at its end.
#[cfg(test)]
pub fn again(test: &str, what: &str, env: &[(&str, &str)]) {
    let home = std::env::temp_dir().join(format!("zakki again {what} {}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", test, "--nocapture", "--ignored"]).env("ZAKKI_TEST_HOME", &home).env("ZAKKI_TEST_AS", what).envs(env.iter().copied()).output().unwrap();
    assert!(o.status.success() && home.join("did").exists(), "{}", String::from_utf8_lossy(&[o.stdout, o.stderr].concat()));
    fs::remove_dir_all(&home).unwrap();
}
#[cfg(test)]
pub fn did_it() {
    trouble::finish();
    let t = fs::read_to_string(home().join("Problems/problems.txt")).unwrap_or_default().to_lowercase();
    assert!(["diary", "127.0", "http", "zakki again", "9.9.9", "sticks"].iter().all(|w| !t.contains(w)), "{t}");
    fs::write(home().join("did"), "").unwrap();
}

/// So that a test sees a crash in this file.
#[cfg(test)]
pub fn crash() { panic!("hunter2"); }

#[cfg(test)]
mod tests {
    use super::*;
    /// Not a test by itself: `what_fails_is_noted` starts it.
    #[test]
    #[ignore]
    fn another_zakki() {
        use crate::{app::App, stick::Stick, store};
        use std::os::windows::fs::OpenOptionsExt;
        if std::env::var_os("ZAKKI_TEST_HOME").is_none() { return; }
        trouble::start(true);
        let d = home();
        let nowhere = d.join("diary.exe");
        let new = || { let v: Vec<_> = trouble::page().list.into_iter().map(|p| (p.code, p.detail)).collect(); assert!(trouble::clear()); v };
        // What is ordinary, or the fault of a link in a text.
        assert!(!recycle(&nowhere) && !web(null_mut(), "file:///C:/diary.exe"));
        unopened(&io::Error::from_raw_os_error(ERROR_CANCELLED as i32));
        assert_eq!(new(), []);
        assert!(start(&nowhere, "").is_none());
        assert_eq!(new(), [(42, "Windows error 2".to_string())]);
        // Three ways to open something, and nothing tells which it was.
        assert!(!run(null_mut(), "open", &nowhere.to_string_lossy(), ""));
        assert_eq!(new(), [(40, String::new())]);
        unopened(&std::process::Command::new(windows("System32\\cmd.exe")).current_dir(d.join("diary")).spawn().unwrap_err());
        assert_eq!(new(), [(40, String::new())]);
        fs::write(&nowhere, "").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&nowhere).unwrap();
        assert!(!recycle(&nowhere) && nowhere.exists());
        drop(held);
        assert!(matches!(&new()[..], [(18, _)]));
        // A file where a folder should be.
        fs::write(d.join("sticks"), "").unwrap();
        Stick { file: d.join("sticks/diary.txt"), path: "diary".into(), rect: None, hue: 2, top: true }.save();
        assert!(matches!(&new()[..], [(10, n)] if !n.is_empty()));
        let mut a = App::new(1.0, store::Set::default());
        a.backed("diary.zip".into(), false, Err(io::Error::from_raw_os_error(112)));
        assert_eq!(new(), [(15, "Windows error 112".to_string())]);
        a.backed("diary.zip".into(), false, Err(io::ErrorKind::FileTooLarge.into()));
        a.backed("diary.zip".into(), false, Err(io::ErrorKind::NotFound.into()));
        assert_eq!(new(), []);
        a.notes_moved(d.join("diary"), Default::default(), Some(io::Error::from_raw_os_error(5)));
        assert_eq!(new(), [(16, "Windows error 5".to_string())]);
        did_it();
    }
    #[test]
    fn what_fails_is_noted() { again("os::tests::another_zakki", "windows", &[]); }
    #[test]
    fn writes_safely() {
        let d = std::env::temp_dir().join(format!("zakki write {}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("日 a.txt");
        for s in ["one", "two"] { write(&p, true, |w| w.write_all(s.as_bytes())).unwrap(); assert_eq!(fs::read_to_string(&p).unwrap(), s); }
        // A failure in the middle leaves the old file whole, and no other file behind.
        assert!(write(&p, false, |w| { w.write_all(b"half")?; Err(io::ErrorKind::Other.into()) }).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "two");
        // While another program reads it.
        let held = crate::enc::share(&p).unwrap();
        write(&p, false, |w| w.write_all(b"three")).unwrap();
        drop(held);
        assert_eq!(fs::read_to_string(&p).unwrap(), "three");
        // A file with two names keeps both.
        fs::hard_link(&p, d.join("b.txt")).unwrap();
        write(&p, false, |w| w.write_all(b"four")).unwrap();
        assert_eq!(fs::read_to_string(d.join("b.txt")).unwrap(), "four");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        assert!(link(&d.join("a.lnk"), &p, "x") && d.join("a.lnk").exists());
        fs::remove_dir_all(d).unwrap();
        assert_eq!(hex(&sha256(b"abc"))[..8], *"ba7816bf");
    }
}
