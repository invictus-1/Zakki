//! Screen readers. Windows asks a window to describe itself (UI Automation); this answers from a
//! picture of the window in words, made only when someone asks. Until then nothing here runs, and
//! Windows' library for it is not even loaded.
//!
//! Questions arrive on threads of Windows' own, so they read a shared copy. Whatever they want done
//! goes to the window as a message, and does exactly what a click would.
#![allow(non_upper_case_globals)] // Windows' own names, in patterns
use crate::{gfx::R, read::{self, Page, Unit}};
use std::{
    collections::HashMap,
    ffi::c_void,
    hash::{Hash, Hasher},
    ops::Range,
    ptr::null_mut,
    sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Arc, Mutex, OnceLock},
};
use windows_core::IUnknownImpl;
use windows::{
    core::{implement, Error, IUnknown, Interface, Ref, Result, BOOL, BSTR, HRESULT, PCWSTR},
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        System::{Com::SAFEARRAY, Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4, VT_R8, VT_UNKNOWN}},
        UI::Accessibility::*,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_APP},
};

/// What to do is in wparam, and to what in lparam.
pub const WM_ACCESS: u32 = WM_APP + 5;
/// Describe yourself.
pub const LOOK: usize = 0;
/// A click.
pub const PRESS: usize = 1;
/// A row's other half: fold it, or turn its switch.
pub const MORE: usize = 2;
/// Put the keyboard there.
pub const FOCUS: usize = 3;
/// Scroll it into sight.
pub const SHOW: usize = 4;
/// Take the text from `text()`.
pub const WRITE: usize = 5;
/// Answer a question about the page, see `asked()`.
pub const PAGE: usize = 6;

/// What only the window knows about its page.
#[derive(Debug, Clone)]
pub enum Ask { Row(usize), Point(i32, i32), Boxes(Range<usize>), Seen, Show(usize), /** Put the caret there, or select it: what a reader does while it reads on. */ Select(Range<usize>) }
#[derive(Debug, Clone, PartialEq)]
pub enum Said { Text(Range<usize>), Boxes(Vec<R>) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { Window, Dialog, Button, Switch, Edit, List, Row, Menu, Item, Tabs, Tab, Text, Heading, Bar, Panel, Head, Column, /** Choices of which one holds. */ Group, Choice }

#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    pub role: Role,
    pub name: String,
    pub help: String,
    pub value: Option<String>,
    /// In the window. Nothing means: scrolled out of sight.
    pub r: R,
    pub on: Option<bool>,
    pub chosen: Option<bool>,
    pub open: Option<bool>,
    pub dead: bool,
    pub press: bool,
    pub key: &'static str,
    /// A field for a password: no reader says what is typed.
    pub secret: bool,
    /// Which one of how many, and how deep.
    pub place: (i32, i32, i32),
    /** The number of the group it is a choice of. */ pub of: Option<u64>,
    /** The words of the page, for reading them bit by bit. */ pub page: Option<Arc<Page>>,
    pub up: usize,
    pub kids: Vec<usize>,
}
impl Node {
    pub fn new(id: u64, role: Role, name: impl Into<String>, r: R) -> Node {
        Node { id, role, name: name.into(), help: String::new(), value: None, r, on: None, chosen: None, open: None, dead: false, press: false, key: "", secret: false, place: (0, 0, 0), of: None, page: None, up: 0, kids: vec![] }
    }
}
pub fn id(of: impl Hash) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); of.hash(&mut h); h.finish().max(2) }

/// The window in words. The first node is the window itself.
#[derive(Debug)]
pub struct Tree { pub nodes: Vec<Node>, pub focus: usize, /** Said aloud when it changes, unless `quiet`. */ pub news: String, pub quiet: bool, /** Bars above the page: said once, when one comes. */ pub bars: Vec<(u64, String)>, by: HashMap<u64, usize> }
impl Tree {
    pub fn new(name: &str, r: R) -> Tree { Tree { nodes: vec![Node::new(1, Role::Window, name, r)], focus: 0, news: String::new(), quiet: false, bars: vec![], by: HashMap::from([(1, 0)]) } }
    pub fn add(&mut self, up: usize, mut n: Node) -> usize {
        let i = self.nodes.len();
        // Two alike, such as lines of text: each still needs a number of its own.
        while self.by.contains_key(&n.id) { n.id = id((n.id, 7)); }
        self.by.insert(n.id, i);
        n.up = up;
        self.nodes.push(n);
        self.nodes[up].kids.push(i);
        i
    }
    /// The place of a node by its number.
    pub fn at(&self, id: u64) -> Option<usize> { self.by.get(&id).copied() }
    pub fn text(&mut self, up: usize, role: Role, s: impl Into<String>, r: R) {
        let s = s.into();
        if s.is_empty() { return; }
        let n = Node::new(id((self.nodes[up].id, self.nodes[up].kids.len())), role, s, r);
        self.add(up, n);
    }
}

static TREE: Mutex<Option<Arc<Tree>>> = Mutex::new(None);
static TEXT: Mutex<String> = Mutex::new(String::new());
/// One question at a time, with its number: an answer that comes too late is for nobody.
static ONE: Mutex<isize> = Mutex::new(0);
static ASKED: Mutex<Option<(isize, u64, Ask)>> = Mutex::new(None);
static SAID: Mutex<Option<(isize, Said)>> = Mutex::new(None);
static STALE: AtomicBool = AtomicBool::new(true);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn window() -> HWND { WINDOW.load(SeqCst) as HWND }
pub fn text() -> String { std::mem::take(&mut *TEXT.lock().unwrap_or_else(|e| e.into_inner())) }
fn put(t: Tree) -> (Option<Arc<Tree>>, Arc<Tree>) { let t = Arc::new(t); (TREE.lock().unwrap_or_else(|e| e.into_inner()).replace(t.clone()), t) }
fn send(what: usize, id: u64) -> bool { let mut out = 0; unsafe { SendMessageTimeoutW(window(), WM_ACCESS, what, id as LPARAM, SMTO_ABORTIFHUNG, 500, &mut out) != 0 } }
/// The window's side of a question: which page it is about, and what is asked.
pub fn asked(n: isize) -> Option<(u64, Ask)> { ASKED.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|a| a.0 == n).map(|a| (a.1, a.2)) }
pub fn answered(n: isize, s: Option<Said>) { *SAID.lock().unwrap_or_else(|e| e.into_inner()) = s.map(|s| (n, s)); }
fn question(doc: u64, a: Ask) -> Option<Said> {
    let mut n = ONE.lock().unwrap_or_else(|e| e.into_inner());
    *n += 1;
    *SAID.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((*n, doc, a));
    if !send(PAGE, *n as u64) { return None; }
    SAID.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|s| s.0 == *n).map(|s| s.1)
}
/// The newest description. The window makes a new one only if it has been drawn since the last.
fn tree() -> Arc<Tree> {
    let none = TREE.lock().unwrap_or_else(|e| e.into_inner()).is_none();
    if (STALE.swap(false, SeqCst) || none) && !send(LOOK, 0) { STALE.store(true, SeqCst); }
    TREE.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| Arc::new(Tree::new("", R::default())))
}

// ---- the window's side ----

/// Windows' library, by hand: linking it would load it every time Zakki opens.
struct Lib {
    give: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT,
    host: unsafe extern "system" fn(HWND, *mut *mut c_void) -> i32,
    listening: unsafe extern "system" fn() -> i32,
    event: unsafe extern "system" fn(*mut c_void, i32) -> i32,
    changed: unsafe extern "system" fn(*mut c_void, i32, *const VARIANT, *const VARIANT) -> i32,
    layout: unsafe extern "system" fn(*mut c_void, i32, *mut i32, i32) -> i32,
    /** Windows' own sign for "not known here". */ unknown: unsafe extern "system" fn(*mut *mut c_void) -> i32,
    notify: unsafe extern "system" fn(*mut c_void, i32, i32, *const c_void, *const c_void) -> i32,
}
static LIB: OnceLock<Option<Lib>> = OnceLock::new();
fn lib() -> Option<&'static Lib> {
    LIB.get_or_init(|| unsafe {
        let m = LoadLibraryExW(windows_sys::w!("UIAutomationCore.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if m.is_null() { return None; }
        macro_rules! get { ($n:literal) => { std::mem::transmute(GetProcAddress(m, $n.as_ptr() as *const u8)?) } }
        Some(Lib { give: get!(c"UiaReturnRawElementProvider"), host: get!(c"UiaHostProviderFromHwnd"), listening: get!(c"UiaClientsAreListening"), event: get!(c"UiaRaiseAutomationEvent"), changed: get!(c"UiaRaiseAutomationPropertyChangedEvent"), layout: get!(c"UiaRaiseStructureChangedEvent"), unknown: get!(c"UiaGetReservedNotSupportedValue"), notify: get!(c"UiaRaiseNotificationEvent") })
    }).as_ref()
}

/// Answers WM_GETOBJECT, if it is for this.
pub unsafe fn ask(h: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if lp as i32 != UiaRootObjectId { return None; }
    let l = lib()?;
    // Without it Windows gives a screen reader nothing.
    crate::os::com();
    WINDOW.store(h as isize, SeqCst);
    let e: IRawElementProviderSimple = El(1).into();
    Some((l.give)(h, wp, lp, e.as_raw()))
}
/// The window is going away.
pub unsafe fn close(h: HWND) { if WINDOW.swap(0, SeqCst) != 0 { if let Some(l) = lib() { (l.give)(h, 0, 0, null_mut()); } } }
/// A new description, because a thread asked for one.
pub fn looked(t: Option<Tree>) { match t { Some(t) => { put(t); } None => STALE.store(true, SeqCst) } }
/// Whether a screen reader is there.
pub fn listening() -> bool { WINDOW.load(SeqCst) != 0 && lib().is_some_and(|l| unsafe { (l.listening)() != 0 }) }
/// After each drawing. If a screen reader is listening, tells it what is different.
/// `t` is only called then, and must not hold on to anything the window needs to answer questions.
pub unsafe fn drawn(t: impl FnOnce() -> Option<Tree>) {
    if WINDOW.load(SeqCst) == 0 { return; }
    STALE.store(true, SeqCst);
    let Some(l) = lib() else { return };
    // Nobody listens any more: nothing of the page stays here either.
    if (l.listening)() == 0 { *TREE.lock().unwrap_or_else(|e| e.into_inner()) = None; return; }
    let Some(t) = t() else { return };
    let (old, new) = put(t);
    STALE.store(false, SeqCst);
    let raise = |id: u64, f: &dyn Fn(*mut c_void)| { let e: IRawElementProviderSimple = El(id).into(); f(e.as_raw()); };
    let Some(old) = old else { return };
    let (a, b) = (&old.nodes[old.focus], &new.nodes[new.focus]);
    // The page, or what lies over it, is another.
    let shape = |t: &Tree| t.nodes[0].kids.iter().map(|k| t.nodes[*k].id).collect::<Vec<_>>();
    if shape(&old) != shape(&new) { raise(1, &|e| { (l.layout)(e, StructureChangeType_ChildrenInvalidated.0, null_mut(), 0); }); }
    if a.id != b.id {
        if GetForegroundWindow() == window() { raise(b.id, &|e| { (l.event)(e, UIA_AutomationFocusChangedEventId.0); }); }
        if b.chosen == Some(true) { raise(b.id, &|e| { (l.event)(e, UIA_SelectionItem_ElementSelectedEventId.0); }); }
    } else {
        let state = |on: Option<bool>| VARIANT::from(on.map_or(0, |o| o as i32));
        // The same field asks for something else now, such as the password once more.
        if b.role == Role::Edit && b.page.is_none() && a.name != b.name { raise(b.id, &|e| { (l.changed)(e, UIA_NamePropertyId.0, &VARIANT::from(a.name.as_str()), &VARIANT::from(b.name.as_str())); }); }
        if a.on != b.on { raise(b.id, &|e| { (l.changed)(e, UIA_ToggleToggleStatePropertyId.0, &state(a.on), &state(b.on)); }); }
        if a.open != b.open { raise(b.id, &|e| { (l.changed)(e, UIA_ExpandCollapseExpandCollapseStatePropertyId.0, &state(a.open), &state(b.open)); }); }
    }
    // The caret went somewhere, or the words are others: the screen reader looks, and reads what it wants.
    let page = |t: &Tree| t.nodes.iter().find_map(|n| n.page.as_ref().map(|p| (n.id, p.doc, p.rev, p.at)));
    if let (Some(a), Some(b)) = (page(&old), page(&new)) {
        if (a.1, a.2) != (b.1, b.2) { raise(b.0, &|e| { (l.event)(e, UIA_Text_TextChangedEventId.0); }); }
        if (a.1, a.3) != (b.1, b.3) { raise(b.0, &|e| { (l.event)(e, UIA_Text_TextSelectionChangedEventId.0); }); }
    }
    let mut say: Vec<(&str, NotificationProcessing)> = new.bars.iter().filter(|b| !old.bars.iter().any(|o| o.0 == b.0)).map(|b| (b.1.as_str(), NotificationProcessing_All)).collect();
    if old.news != new.news && !new.news.is_empty() && !new.quiet { say.push((new.news.as_str(), NotificationProcessing_MostRecent)); }
    for (say, how) in say {
        let (say, what) = (BSTR::from(say), BSTR::from("zakki"));
        raise(1, &|e| { (l.notify)(e, NotificationKind_Other.0, how.0, *(&say as *const BSTR as *const *const c_void), *(&what as *const BSTR as *const *const c_void)); });
    }
}
/// The window came to the front or left it: say where the keyboard is.
pub unsafe fn front() {
    if WINDOW.load(SeqCst) == 0 { return; }
    let Some(l) = lib() else { return };
    if (l.listening)() == 0 { return; }
    let t = tree();
    let e: IRawElementProviderSimple = El(t.nodes[t.focus].id).into();
    (l.event)(e.as_raw(), UIA_AutomationFocusChangedEventId.0);
}

// ---- the answers ----

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, IToggleProvider, IValueProvider, ISelectionProvider, ISelectionItemProvider, IExpandCollapseProvider, IScrollItemProvider, ITextProvider2)]
struct El(u64);

fn gone() -> Error { Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)) }
fn none<T>() -> Result<T> { Err(Error::empty()) }
fn array(n: &[i32]) -> Result<*mut SAFEARRAY> {
    unsafe {
        let a = SafeArrayCreateVector(VT_I4, 0, n.len() as u32);
        if a.is_null() { return Err(E_FAIL.into()); }
        for (i, v) in n.iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const i32 as *const c_void)?; }
        Ok(a)
    }
}
impl El {
    fn find(&self) -> Result<(Arc<Tree>, usize)> { let t = tree(); let i = *t.by.get(&self.0).ok_or_else(gone)?; Ok((t, i)) }
    fn with<T>(&self, f: impl FnOnce(&Node) -> T) -> Result<T> { let (t, i) = self.find()?; Ok(f(&t.nodes[i])) }
    fn tell(&self, what: usize) -> Result<()> {
        if self.with(|n| n.dead)? { return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTENABLED as i32))); }
        send(what, self.0);
        Ok(())
    }
}
impl IRawElementProviderSimple_Impl for El_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider) }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> {
        let has = self.with(|n| match p {
            UIA_InvokePatternId => n.press && n.on.is_none() && n.chosen.is_none(),
            UIA_TogglePatternId => n.on.is_some(),
            UIA_ValuePatternId => n.value.is_some(),
            UIA_SelectionPatternId => matches!(n.role, Role::List | Role::Tabs | Role::Group),
            UIA_SelectionItemPatternId => n.chosen.is_some(),
            UIA_ExpandCollapsePatternId => n.open.is_some(),
            UIA_ScrollItemPatternId => n.role == Role::Row,
            UIA_TextPatternId | UIA_TextPattern2Id => n.page.is_some(),
            _ => false,
        })?;
        if has { Ok(self.to_interface()) } else { none() }
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let (t, i) = self.find()?;
        let n = &t.nodes[i];
        Ok(match p {
            UIA_ControlTypePropertyId => match n.role {
                Role::Window | Role::Panel => if i == 0 { UIA_WindowControlTypeId } else { UIA_GroupControlTypeId }, Role::Dialog => UIA_WindowControlTypeId, Role::Button => UIA_ButtonControlTypeId, Role::Switch => UIA_CheckBoxControlTypeId, Role::Edit => UIA_EditControlTypeId,
                Role::List => UIA_ListControlTypeId, Role::Row => UIA_ListItemControlTypeId, Role::Menu => UIA_MenuControlTypeId, Role::Item => UIA_MenuItemControlTypeId, Role::Tabs => UIA_TabControlTypeId, Role::Tab => UIA_TabItemControlTypeId,
                Role::Text | Role::Heading => UIA_TextControlTypeId, Role::Bar => UIA_ToolBarControlTypeId, Role::Head => UIA_HeaderControlTypeId, Role::Column => UIA_HeaderItemControlTypeId,
                Role::Group => UIA_GroupControlTypeId, Role::Choice => UIA_RadioButtonControlTypeId,
            }.0.into(),
            UIA_NamePropertyId => n.name.as_str().into(),
            UIA_HelpTextPropertyId if !n.help.is_empty() => n.help.as_str().into(),
            UIA_AcceleratorKeyPropertyId if !n.key.is_empty() => n.key.into(),
            UIA_AutomationIdPropertyId => format!("{:x}", n.id).as_str().into(),
            UIA_IsEnabledPropertyId => (!n.dead).into(),
            UIA_IsKeyboardFocusablePropertyId => (n.press || n.chosen.is_some() || n.on.is_some() || n.value.is_some() || i == t.focus).into(),
            UIA_HasKeyboardFocusPropertyId => (i == t.focus && unsafe { GetForegroundWindow() } == window()).into(),
            UIA_IsOffscreenPropertyId => (n.r.w <= 0 || n.r.h <= 0).into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            UIA_IsPasswordPropertyId => n.secret.into(),
            // Without it a screen reader takes it for another program's, and says each typed letter twice.
            UIA_ProcessIdPropertyId => (std::process::id() as i32).into(),
            UIA_IsDialogPropertyId => (n.role == Role::Dialog).into(),
            UIA_HeadingLevelPropertyId if n.role == Role::Heading => HeadingLevel2.0.into(),
            UIA_PositionInSetPropertyId if n.place.0 > 0 => n.place.0.into(),
            UIA_SizeOfSetPropertyId if n.place.1 > 0 => n.place.1.into(),
            UIA_LevelPropertyId if n.place.2 > 0 => n.place.2.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let (1, Some(l)) = (self.0, lib()) else { return none() };
        unsafe {
            let mut p = null_mut();
            let e = (l.host)(window(), &mut p);
            if e < 0 || p.is_null() { return Err(E_FAIL.into()); }
            Ok(IRawElementProviderSimple::from_raw(p))
        }
    }
}
impl IRawElementProviderFragment_Impl for El_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let (t, i) = self.find()?;
        let (n, up) = (&t.nodes[i], &t.nodes[t.nodes[i].up]);
        let beside = |by: isize| { if i == 0 { return None; } let at = up.kids.iter().position(|k| *k == i)?; up.kids.get(at.checked_add_signed(by)?).copied() };
        let to = match d {
            NavigateDirection_Parent if i > 0 => Some(n.up),
            NavigateDirection_FirstChild => n.kids.first().copied(),
            NavigateDirection_LastChild => n.kids.last().copied(),
            NavigateDirection_NextSibling => beside(1),
            NavigateDirection_PreviousSibling => beside(-1),
            _ => None,
        };
        to.map_or_else(none, |k| Ok(El(t.nodes[k].id).into()))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { if self.0 == 1 { return none(); } array(&[UiaAppendRuntimeId as i32, (self.0 >> 32) as i32, self.0 as i32]) }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let r = self.with(|n| n.r)?;
        if r.w <= 0 || r.h <= 0 || self.0 == 1 { return Ok(UiaRect::default()); }
        let mut p = POINT { x: r.x, y: r.y };
        unsafe { ClientToScreen(window(), &mut p); }
        Ok(UiaRect { left: p.x as f64, top: p.y as f64, width: r.w as f64, height: r.h as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { none() }
    fn SetFocus(&self) -> Result<()> { self.tell(FOCUS) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(El(1).into()) }
}
impl IRawElementProviderFragmentRoot_Impl for El_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let t = tree();
        let mut p = POINT { x: x as i32, y: y as i32 };
        unsafe { ScreenToClient(window(), &mut p); }
        // Children come after their parents, so the last is the innermost. Lines in the side panel all claim its whole area.
        let at = t.nodes.iter().rposition(|n| n.r.has(p.x, p.y) && !matches!(n.role, Role::Text | Role::Heading | Role::Group)).unwrap_or(0);
        Ok(El(t.nodes[at].id).into())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { let t = tree(); if t.focus == 0 { none() } else { Ok(El(t.nodes[t.focus].id).into()) } }
}
impl IInvokeProvider_Impl for El_Impl {
    // Posted, not sent: what it starts may take a while, such as Windows asking for an administrator.
    fn Invoke(&self) -> Result<()> { if self.with(|n| n.dead)? { return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTENABLED as i32))); } unsafe { PostMessageW(window(), WM_ACCESS, PRESS, self.0 as LPARAM); } Ok(()) }
}
impl IToggleProvider_Impl for El_Impl {
    fn Toggle(&self) -> Result<()> { let row = self.with(|n| n.role == Role::Row)?; self.tell(if row { MORE } else { PRESS }) }
    fn ToggleState(&self) -> Result<ToggleState> { self.with(|n| if n.on == Some(true) { ToggleState_On } else { ToggleState_Off }) }
}
impl IValueProvider_Impl for El_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> { *TEXT.lock().unwrap_or_else(|e| e.into_inner()) = if v.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { v.as_wide() }) }; self.tell(WRITE) }
    fn Value(&self) -> Result<BSTR> { self.with(|n| BSTR::from(n.value.as_deref().unwrap_or(""))) }
    fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) }
}
impl ISelectionProvider_Impl for El_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let (t, i) = self.find()?;
        let on: Vec<u64> = t.nodes[i].kids.iter().map(|k| &t.nodes[*k]).filter(|n| n.chosen == Some(true)).map(|n| n.id).collect();
        unsafe {
            let a = SafeArrayCreateVector(VT_UNKNOWN, 0, on.len() as u32);
            if a.is_null() { return Err(E_FAIL.into()); }
            for (i, id) in on.into_iter().enumerate() { let e: IRawElementProviderSimple = El(id).into(); SafeArrayPutElement(a, &(i as i32), e.as_raw())?; }
            Ok(a)
        }
    }
    fn CanSelectMultiple(&self) -> Result<BOOL> { Ok(false.into()) }
    fn IsSelectionRequired(&self) -> Result<BOOL> { Ok(false.into()) }
}
impl ISelectionItemProvider_Impl for El_Impl {
    fn Select(&self) -> Result<()> { self.tell(PRESS) }
    fn AddToSelection(&self) -> Result<()> { self.tell(PRESS) }
    fn RemoveFromSelection(&self) -> Result<()> { Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))) }
    fn IsSelected(&self) -> Result<BOOL> { self.with(|n| (n.chosen == Some(true)).into()) }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> { let (t, i) = self.find()?; Ok(El(t.nodes[t.nodes[i].up].id).into()) }
}
impl IExpandCollapseProvider_Impl for El_Impl {
    fn Expand(&self) -> Result<()> { if self.with(|n| n.open)? == Some(false) { self.tell(MORE)?; } Ok(()) }
    fn Collapse(&self) -> Result<()> { if self.with(|n| n.open)? == Some(true) { self.tell(MORE)?; } Ok(()) }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> { self.with(|n| if n.open == Some(true) { ExpandCollapseState_Expanded } else { ExpandCollapseState_Collapsed }) }
}
impl IScrollItemProvider_Impl for El_Impl { fn ScrollIntoView(&self) -> Result<()> { self.tell(SHOW) } }

// ---- the words of the page ----

fn refused<T>() -> Result<T> { Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))) }
fn ranges(v: Vec<ITextRangeProvider>) -> Result<*mut SAFEARRAY> {
    unsafe {
        let a = SafeArrayCreateVector(VT_UNKNOWN, 0, v.len() as u32);
        if a.is_null() { return Err(E_FAIL.into()); }
        for (i, r) in v.into_iter().enumerate() { SafeArrayPutElement(a, &(i as i32), r.as_raw())?; }
        Ok(a)
    }
}
impl El {
    fn page(&self) -> Result<Arc<Page>> { self.with(|n| n.page.clone())?.ok_or_else(gone) }
    fn span(&self, p: &Page, r: Range<usize>) -> ITextRangeProvider { Span { el: self.0, doc: p.doc, at: Mutex::new(p.fit(r)) }.into() }
}
impl ITextProvider_Impl for El_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> { let p = self.page()?; let (a, h) = p.at; ranges(vec![self.span(&p, a.min(h)..a.max(h))]) }
    fn GetVisibleRanges(&self) -> Result<*mut SAFEARRAY> { let p = self.page()?; ranges(match question(p.doc, Ask::Seen) { Some(Said::Text(r)) => vec![self.span(&p, r)], _ => vec![] }) }
    fn RangeFromChild(&self, _: Ref<IRawElementProviderSimple>) -> Result<ITextRangeProvider> { Err(E_INVALIDARG.into()) }
    fn RangeFromPoint(&self, at: &UiaPoint) -> Result<ITextRangeProvider> {
        let p = self.page()?;
        let mut q = POINT { x: at.x as i32, y: at.y as i32 };
        unsafe { ScreenToClient(window(), &mut q); }
        match question(p.doc, Ask::Point(q.x, q.y)) { Some(Said::Text(r)) => Ok(self.span(&p, r)), _ => refused() }
    }
    fn DocumentRange(&self) -> Result<ITextRangeProvider> { let p = self.page()?; Ok(self.span(&p, 0..p.len())) }
    fn SupportedTextSelection(&self) -> Result<SupportedTextSelection> { Ok(SupportedTextSelection_Single) }
}
impl ITextProvider2_Impl for El_Impl {
    fn RangeFromAnnotation(&self, _: Ref<IRawElementProviderSimple>) -> Result<ITextRangeProvider> { Err(E_INVALIDARG.into()) }
    fn GetCaretRange(&self, active: *mut BOOL) -> Result<ITextRangeProvider> {
        let (t, i) = self.find()?;
        if !active.is_null() { unsafe { *active = (i == t.focus && GetForegroundWindow() == window()).into(); } }
        let p = t.nodes[i].page.clone().ok_or_else(gone)?;
        Ok(self.span(&p, p.at.1..p.at.1))
    }
}

/// A stretch of the page's text. It can be read and moved about, and never changes the text.
#[implement(ITextRangeProvider)]
struct Span { el: u64, doc: u64, at: Mutex<Range<usize>> }
impl Span {
    /// The page as it is now, and the stretch inside it. Another page, or one that is locked now, says nothing.
    fn now(&self) -> Result<(Arc<Page>, Range<usize>)> { let p = El(self.el).page()?; if p.doc != self.doc { return Err(gone()); } let r = p.fit(self.range()); Ok((p, r)) }
    fn range(&self) -> Range<usize> { self.at.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    fn put(&self, r: Range<usize>) { *self.at.lock().unwrap_or_else(|e| e.into_inner()) = r; }
    fn row(&self, p: usize) -> Option<Range<usize>> { match question(self.doc, Ask::Row(p))? { Said::Text(r) => Some(r), _ => None } }
}
fn unit(u: TextUnit) -> Unit { match u { TextUnit_Character => Unit::Letter, TextUnit_Format | TextUnit_Word => Unit::Word, TextUnit_Line => Unit::Row, TextUnit_Paragraph => Unit::Line, _ => Unit::All } }
fn other(r: &Ref<ITextRangeProvider>, doc: u64) -> Result<Range<usize>> { let o = r.ok()?.cast_object_ref::<Span>()?; if o.doc == doc { Ok(o.range()) } else { Err(E_INVALIDARG.into()) } }
fn edge(r: &Range<usize>, e: TextPatternRangeEndpoint) -> usize { if e == TextPatternRangeEndpoint_End { r.end } else { r.start } }
impl ITextRangeProvider_Impl for Span_Impl {
    fn Clone(&self) -> Result<ITextRangeProvider> { Ok(Span { el: self.el, doc: self.doc, at: Mutex::new(self.range()) }.into()) }
    fn Compare(&self, o: Ref<ITextRangeProvider>) -> Result<BOOL> { Ok(other(&o, self.doc).is_ok_and(|o| o == self.range()).into()) }
    fn CompareEndpoints(&self, e: TextPatternRangeEndpoint, o: Ref<ITextRangeProvider>, f: TextPatternRangeEndpoint) -> Result<i32> { Ok(edge(&self.range(), e).cmp(&edge(&other(&o, self.doc)?, f)) as i32) }
    fn ExpandToEnclosingUnit(&self, u: TextUnit) -> Result<()> { let (p, r) = self.now()?; self.put(p.whole(unit(u), r.start, &|p| self.row(p))); Ok(()) }
    fn FindAttribute(&self, _: UIA_TEXTATTRIBUTE_ID, _: &VARIANT, _: BOOL) -> Result<ITextRangeProvider> { none() }
    fn FindText(&self, s: &BSTR, back: BOOL, any_case: BOOL) -> Result<ITextRangeProvider> {
        let (p, r) = self.now()?;
        match p.find(r, &s.to_string(), back.as_bool(), any_case.as_bool()) { Some(r) => Ok(El(self.el).span(&p, r)), None => none() }
    }
    fn GetAttributeValue(&self, a: UIA_TEXTATTRIBUTE_ID) -> Result<VARIANT> {
        let (p, _) = self.now()?;
        if a == UIA_IsReadOnlyAttributeId { return Ok(p.ro.into()); }
        let l = lib().ok_or_else(gone)?;
        unsafe {
            let mut u = null_mut();
            if (l.unknown)(&mut u) < 0 || u.is_null() { return Err(E_FAIL.into()); }
            let u = std::mem::ManuallyDrop::new(Some(IUnknown::from_raw(u)));
            Ok(VARIANT { Anonymous: VARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 { vt: VT_UNKNOWN, Anonymous: VARIANT_0_0_0 { punkVal: u }, ..Default::default() }) } })
        }
    }
    fn GetBoundingRectangles(&self) -> Result<*mut SAFEARRAY> {
        let (_, r) = self.now()?;
        let v = match question(self.doc, Ask::Boxes(r)) { Some(Said::Boxes(v)) => v, _ => vec![] };
        let mut by = POINT { x: 0, y: 0 };
        unsafe {
            ClientToScreen(window(), &mut by);
            let v = read::flat(&v, (by.x, by.y));
            let a = SafeArrayCreateVector(VT_R8, 0, v.len() as u32);
            if a.is_null() { return Err(E_FAIL.into()); }
            for (i, v) in v.iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const f64 as *const c_void)?; }
            Ok(a)
        }
    }
    fn GetEnclosingElement(&self) -> Result<IRawElementProviderSimple> { Ok(El(self.el).into()) }
    fn GetText(&self, most: i32) -> Result<BSTR> { let (p, r) = self.now()?; Ok(BSTR::from(p.text(r, most))) }
    fn Move(&self, u: TextUnit, n: i32) -> Result<i32> { let (p, r) = self.now()?; let (r, n) = p.moved(unit(u), r, n, &|p| self.row(p)); self.put(r); Ok(n) }
    fn MoveEndpointByUnit(&self, e: TextPatternRangeEndpoint, u: TextUnit, n: i32) -> Result<i32> { let (p, r) = self.now()?; let (r, n) = p.end_moved(unit(u), r, e == TextPatternRangeEndpoint_End, n, &|p| self.row(p)); self.put(r); Ok(n) }
    fn MoveEndpointByRange(&self, e: TextPatternRangeEndpoint, o: Ref<ITextRangeProvider>, f: TextPatternRangeEndpoint) -> Result<()> { let p = edge(&other(&o, self.doc)?, f); self.put(read::put_end(self.range(), e == TextPatternRangeEndpoint_End, p)); Ok(()) }
    /// Reading on takes the caret along, so that it is there when the reading stops.
    fn Select(&self) -> Result<()> { let (_, r) = self.now()?; if question(self.doc, Ask::Select(r)).is_some() { Ok(()) } else { refused() } }
    fn AddToSelection(&self) -> Result<()> { refused() }
    fn RemoveFromSelection(&self) -> Result<()> { refused() }
    fn ScrollIntoView(&self, _: BOOL) -> Result<()> { let (_, r) = self.now()?; question(self.doc, Ask::Show(r.start)); Ok(()) }
    fn GetChildren(&self) -> Result<*mut SAFEARRAY> { ranges(vec![]) }
}

/// Everything says which program it belongs to: else a screen reader says each typed letter twice.
#[cfg(test)]
#[test]
fn it_says_whose_window_it_is() {
    let e: IRawElementProviderSimple = El(1).into();
    assert_eq!(i32::try_from(&unsafe { e.GetPropertyValue(UIA_ProcessIdPropertyId) }.unwrap()).unwrap(), std::process::id() as i32);
}
