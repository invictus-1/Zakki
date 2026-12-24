//! Every command, in one table: what it is called, and its keys in Zakki and in the Notepad++ preset.
use std::{collections::{HashMap, HashSet}, sync::{LazyLock, Mutex}};

pub struct Cmd { pub id: &'static str, pub title: &'static str, pub key: &'static str, pub npp: &'static str }
const fn c(id: &'static str, title: &'static str, key: &'static str) -> Cmd { Cmd { id, title, key, npp: key } }
const fn n(id: &'static str, title: &'static str, key: &'static str, npp: &'static str) -> Cmd { Cmd { id, title, key, npp } }

pub static CMDS: &[Cmd] = &[
    c("new", "New note", "Ctrl+N"), c("open", "Open a file", "Ctrl+O"), c("open-folder", "Open a folder", "Ctrl+Shift+O"), c("go", "Go to a note or file", "Alt+P").alt("Ctrl+Alt+P"), c("commands", "Every command", "Ctrl+Shift+P").alt("Ctrl+Alt+Shift+P"),
    c("save", "Save", "Ctrl+S"), n("save-as", "Save as", "Ctrl+Shift+S", "Ctrl+Alt+S"), n("save-all", "Save every tab", "Ctrl+Alt+S", "Ctrl+Shift+S"), c("close", "Close this tab", "Ctrl+W"), c("close-others", "Close the other tabs", ""), c("close-right", "Close the tabs to the right", ""), c("close-saved", "Close every saved tab", ""), c("reopen", "Bring back the last closed tab", "Ctrl+Shift+T"),
    c("pin", "Pin or unpin this tab", ""), c("reload", "Load the file again", ""), c("reveal", "Show the file in Explorer", ""), c("copy-path", "Copy the file's path", ""), c("copy-name", "Copy the file's name", ""), c("delete-file", "Move the file to the Recycle Bin", ""), c("timeline", "Earlier versions of this file", "Alt+Shift+Z"), c("lost", "Deleted notes", ""), c("drafts", "Recovered drafts", ""), c("past-clear", "Delete all earlier versions", ""), c("print", "Print", "Ctrl+P"),
    c("tab-last", "Last used tab", "Ctrl+Tab"), c("tab-next", "Next tab", "Ctrl+PageDown"), c("tab-prev", "Previous tab", "Ctrl+PageUp"),
    c("today", "Today's note", "Ctrl+Alt+T"), c("inbox", "Open the inbox", ""), c("links", "Notes that link here", ""),
    c("tasks", "Every open task", "Alt+Shift+T"), c("clear-finished", "Clear finished in this note", ""), c("restore-finished", "Restore finished in this note", ""), c("calendar", "Calendar", "Alt+Shift+C"), c("tags", "Browse by tag", "Alt+Shift+G"), c("template", "New note from a template", "Ctrl+Shift+N"), c("template-keep", "Keep this note as a template", ""), c("templates-folder", "Show the folder of your templates", ""), c("rename", "Rename", "Alt+F2"), c("table", "Make a table, or line this one up", ""),
    c("stick", "Sticky note on the desktop", "Alt+S"), c("lock", "Lock this note with a password", ""), c("unlock", "Type the password of this note", ""), c("lock-now", "Close the locked notes now", ""), c("lock-off", "Take the password off this note", ""),

    c("undo", "Undo", "Ctrl+Z"), n("redo", "Redo", "Ctrl+Y", "Ctrl+Y"), c("cut", "Cut", "Ctrl+X"), c("copy", "Copy", "Ctrl+C"), c("paste", "Paste", "Ctrl+V"), c("paste-exact", "Paste exactly as copied", "Ctrl+Shift+V"), c("paste-old", "Paste something copied earlier", "Ctrl+Alt+V"), c("all", "Select everything", "Ctrl+A"),
    c("duplicate", "Duplicate the line", "Ctrl+D"), c("cut-line", "Cut the line", "Ctrl+L"), c("delete-line", "Delete the line", "Ctrl+Shift+L"), n("copy-line", "Copy the line", "", "Ctrl+Shift+X"), c("join", "Join lines", "Ctrl+J"), n("split", "Split long lines at 80 letters", "", "Ctrl+I"), c("line-up", "Move the line up", "Ctrl+Shift+Up"), c("line-down", "Move the line down", "Ctrl+Shift+Down"), c("swap-line", "Swap with the line above", "Ctrl+T"), c("line-above", "New line above", "Ctrl+Alt+Enter"), c("line-below", "New line below", "Ctrl+Alt+Shift+Enter"),
    c("comment", "Comment on or off", "Ctrl+Q"), c("indent", "Indent", ""), c("unindent", "Indent less", ""), c("same-next", "Select the next same word too", "Alt+D"), c("same-all", "Select every same word", "Alt+Shift+D"), c("caret-up", "Another caret above", "Ctrl+Alt+Up"), c("caret-down", "Another caret below", "Ctrl+Alt+Down"), n("bracket", "Go to the matching bracket", "Ctrl+M", "Ctrl+B"), c("overtype", "Overtype on or off", ""),
    c("upper", "UPPER CASE", "Ctrl+Shift+U"), c("lower", "lower case", "Ctrl+U"), c("title", "Title Case", ""), c("sentence", "Sentence case", ""), c("swap", "Swap upper and lower case", ""),
    c("sort", "Sort lines, A to Z", ""), c("sort-down", "Sort lines, Z to A", ""), c("sort-number", "Sort lines by number", ""), c("sort-length", "Sort lines by length", ""), c("reverse", "Turn the lines around", ""), c("dedupe", "Remove duplicate lines", ""), c("no-empty", "Remove empty lines", ""), c("trim", "Remove spaces at line ends", ""), c("trim-both", "Remove spaces at both ends of lines", ""), c("tabs-to-spaces", "Tabs to spaces", ""), c("spaces-to-tabs", "Spaces to tabs", ""),
    c("number", "Number the lines", ""), c("hidden", "Remove invisible characters", ""), c("format", "Format JSON, XML, HTML or CSS", "Alt+Shift+F"), c("json-path", "Copy the path to this value (JSON)", ""), c("sheet", "Line up the columns of a CSV file", ""), c("sheet-sort", "Sort a CSV file by this column", ""), c("sheet-sort-down", "Sort a CSV file by this column, backwards", ""),
    c("bold", "Bold", "Ctrl+B"), c("italic", "Italic", "Ctrl+I"), c("underline", "Underline", "Ctrl+U"), c("strike", "Cross out", "Ctrl+Shift+X"), c("mono", "Code in a line", "Ctrl+E"), c("link-web", "Make a link", "Ctrl+K"), c("highlight", "Highlight", "Alt+H"), c("mark-menu", "Highlight in a colour", ""), c("task", "Task on or off", "Alt+T"), c("list", "List on or off", "Alt+L"), c("heading", "Heading: big, middle, small, none", "Alt+G"), c("remind-when", "Remind me at a time I type", ""), c("remind", "Remind me of this line", "Alt+R"), c("text-more", "More for text", ""), n("date", "Insert the time and date", "F5", ""), c("day", "Insert the date", ""),
    c("base64", "To Base64", ""), c("unbase64", "From Base64", ""), c("url", "To URL encoding", ""), c("unurl", "From URL encoding", ""), c("md5", "MD5 of the text", ""), c("sha1", "SHA-1 of the text", ""), c("sha256", "SHA-256 of the text", ""),

    c("find", "Find", "Ctrl+F"), c("replace", "Replace", "Ctrl+H"), c("next", "Next match", "F3"), c("prev", "Previous match", "Shift+F3"), c("next-this", "Next match of this word", "Ctrl+F3"), c("everywhere", "Find everywhere", "Ctrl+Shift+F"), c("line", "Go to line", "Ctrl+G"), c("symbol", "Go to a heading or function", "Ctrl+Alt+O"),
    c("match-mark", "Bookmark every line with a match", ""), c("match-copy", "Copy every line with a match", ""), c("match-cut", "Remove every line with a match", ""), c("match-keep", "Keep only lines with a match", ""), c("match-all", "Select every match", "Alt+Enter"), c("regex", "Try out a search pattern", ""),
    c("sift-errors", "Show only lines with errors", ""), c("sift-warn", "Show only errors and warnings", ""), c("sift-match", "Show only lines with a match", ""), c("sift-off", "Show every line again", ""),
    c("bookmark", "Bookmark on or off", "Ctrl+F2"), c("bookmark-next", "Next bookmark", "F2"), c("bookmark-prev", "Previous bookmark", "Shift+F2"), c("bookmark-clear", "Remove every bookmark", ""),

    c("side", "Sidebar on or off", "Ctrl+Alt+B"), c("bar", "Bar with bold, lists and more", ""), c("as-note", "Show this text file like a note", ""), c("styled", "Show bold words and lists in this text file", ""), c("notes", "Show the notes", ""), c("folder", "Show the folder", ""), c("outline", "Show the outline", ""), c("wrap", "Word wrap on or off", "Alt+Z"), c("numbers", "Line numbers on or off", ""), c("map", "Document map on or off", ""), c("marks", "Show spaces and line endings", ""), c("bigger", "Zoom in", "Ctrl+="), c("smaller", "Zoom out", "Ctrl+-"), c("normal", "Zoom back to 100%", "Ctrl+0"),
    c("fold", "Fold or unfold here", "Ctrl+Alt+F"), c("fold-all", "Fold everything", "Alt+0"), c("unfold-all", "Unfold everything", "Alt+Shift+0"), c("top", "Always on top", ""), c("focus", "Focus mode", "Shift+F11"), c("full", "Full screen", "F11"), c("follow", "Follow the end of the file as it grows", ""),
    c("split-right", "Split side by side, or stop", "Ctrl+\\"), c("split-down", "Split top and bottom, or stop", "Ctrl+Shift+\\"), c("split-go", "Go to the other half", "F8"), c("split-move", "Move this tab to the other half", "Ctrl+F8"), c("split-both", "Scroll both halves together", ""),
    c("compare", "Compare with another text", "Ctrl+Alt+C"), c("compare-saved", "Compare with the saved file", "Ctrl+Alt+D"), c("compare-clip", "Compare with what was copied", ""), c("compare-git", "Compare with the last commit (Git)", ""), c("compare-folders", "Compare two folders", ""), c("compare-off", "Stop comparing", ""), c("diff-next", "Next difference", "Alt+PageDown"), c("diff-prev", "Previous difference", "Alt+PageUp"), c("diff-take", "Copy the difference to the other half", ""), c("diff-spaces", "Ignore or count spaces", ""),
    c("words", "Finish the word", "Ctrl+Space"), c("snippet", "Insert a snippet", ""), c("snippets", "Edit your snippets", ""), c("hex", "Show as numbers (hex), or as text", ""), c("own-lang", "Make a language of your own", ""), c("add-lang", "Add a language file from Notepad++", ""), c("langs-folder", "Show the folder of your languages", ""), c("npp", "Bring over the tabs of Notepad++", ""),
    n("run", "Run a command on this file", "Shift+F5", "F5"), c("run-again", "Run it again", "Ctrl+F5"), c("run-stop", "Stop the program", ""), c("error-next", "Next place the program named", "F4"), c("error-prev", "Last place the program named", "Shift+F4"), c("macro-save", "Keep the macro under a name", ""), c("macros", "Play a macro that is kept", "Ctrl+Alt+M"), c("macro-delete", "Delete a macro that is kept", ""),
    c("ro", "Read-only on or off", ""), c("hide", "Hide the selected lines", ""), c("column", "Fill a column with text or numbers", "Alt+C"), c("chars", "Insert a special character", ""), c("hint", "Show what this function expects", "Ctrl+Shift+Space"), c("spell", "Check the spelling in notes", ""), c("hex-add", "Insert a byte (hex)", ""), c("hex-cut", "Remove bytes (hex)", ""),
    n("paint1", "Colour this word red", "Alt+1", ""), n("paint2", "Colour this word orange", "Alt+2", ""), n("paint3", "Colour this word green", "Alt+3", ""), n("paint4", "Colour this word blue", "Alt+4", ""), n("paint5", "Colour this word purple", "Alt+5", ""), c("paint-off", "Take the colours off every word", ""), c("copy-rich", "Copy with its colours", ""), c("export", "Save a copy with its colours", ""),
    c("tab-color", "Give this tab a colour", ""), c("tab-list", "Show the list of tabs", ""), c("tabs-side", "Tabs at the side, or on top", ""), c("set-keep", "Keep these tabs as a set", ""), c("sets", "Open a set of tabs", ""), c("sets-only", "Open a set instead of these tabs", ""), c("set-drop", "Delete a set of tabs", ""), c("add-folder", "Add a folder beside this one", ""), c("drop-folder", "Take a folder off the list", ""), c("npp-macros", "Bring over the macros of Notepad++", ""),
    c("theme", "Change the theme", ""), c("speak", "Change the language of Zakki", ""), c("my-theme", "Make or change your own theme", ""), c("middle", "Keep the line you write in the middle", ""), c("sum", "Work out the sum", ""), c("notes-place", "Keep your notes in another folder", ""), c("backup", "Back up your notes", ""), c("backup-weekly", "Back up your notes every week, or stop that", ""), c("backup-show", "Show the backups of your notes", ""), c("backup-place", "Choose where backups go", ""), c("lang", "Change the language", ""), c("enc", "Change the encoding", ""), c("enc-open", "Read the file again in another encoding", ""), c("eol", "Change the line endings", ""), c("tabs", "Change the indent", ""),
    n("record", "Record a macro, or stop", "Ctrl+Shift+R", "Ctrl+Shift+R"), c("play", "Play the macro", "Ctrl+Alt+R"), c("play-end", "Play the macro to the end of the file", ""),
    c("quick", "Quick note", "Ctrl+Alt+N"), c("settings", "Settings", "Ctrl+,"), c("keys", "Change the keys", ""), c("update", "Check for updates", ""), c("problems", "Problems that Zakki wrote down", ""), c("licence", "Licence and thanks", ""), c("notepad", "Open text files with Zakki", ""), c("quit", "Close Zakki", "Alt+F4"),
];
impl Cmd { const fn alt(mut self, npp: &'static str) -> Cmd { self.npp = npp; self } }
/// Fixed by Windows or by habit. They are not in the list of keys.
const ALSO: &[(&str, &str)] = &[("Ctrl+Shift+Z", "redo"), ("Alt+Backspace", "undo"), ("Ctrl+/", "comment"), ("Ctrl+Insert", "copy"), ("Shift+Insert", "paste"), ("Shift+Delete", "cut"), ("Ctrl+F4", "close"), ("Ctrl+Shift+Tab", "tab-prev")];

/// Their keys count only in notes. There they go before others: Ctrl+U underlines in a note, and makes small letters in code.
pub const NOTES: &[&str] = &["bold", "italic", "underline", "strike", "mono", "link-web", "highlight"];
/// What they were before 1.7.
const BEFORE: &[(&str, &str)] = &[("Alt+B", "bold"), ("Alt+I", "italic")];
pub fn note_keys(own: &[(String, String)], npp: bool) -> HashMap<String, &'static str> {
    let all = keymap(own, npp);
    let mut m: HashMap<String, &'static str> = BEFORE.iter().filter(|b| !all.contains_key(b.0)).map(|(k, c)| (k.to_string(), *c)).collect();
    // A key the person gave to something else stays with that.
    for id in NOTES { let k = key_of(by(id).unwrap(), own, npp); if !k.is_empty() && !own.iter().any(|o| o.1 == k && !NOTES.contains(&o.0.as_str())) { m.insert(k.into(), id); } }
    m
}

/// Macros that are kept can have keys too. Their ids are made while Zakki runs.
pub fn own(id: &str) -> Option<&'static str> {
    static S: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Default::default);
    if !id.starts_with("macro:") { return by(id).map(|c| c.id); }
    let mut s = S.lock().unwrap();
    if let Some(i) = s.get(id) { return Some(i); }
    let i: &'static str = Box::leak(id.to_string().into_boxed_str());
    s.insert(i);
    Some(i)
}
pub fn title(id: &str) -> String { id.strip_prefix("macro:").map_or_else(|| by(id).map_or("", |c| crate::words::tr(c.title)).into(), |n| fill!("Play “{n}”", n = n)) }
pub fn by(id: &str) -> Option<&'static Cmd> { CMDS.iter().find(|c| c.id == id) }
/// The keys of a command now: the person's own, the preset's, or Zakki's.
pub fn key_of<'a>(c: &Cmd, own: &'a [(String, String)], npp: bool) -> &'a str where { own.iter().find(|k| k.0 == c.id).map_or(if npp { c.npp } else { c.key }, |k| &k.1) }
pub fn keymap(own: &[(String, String)], npp: bool) -> HashMap<String, &'static str> {
    let mut m: HashMap<String, &'static str> = ALSO.iter().map(|(k, c)| (k.to_string(), *c)).collect();
    for c in CMDS.iter().filter(|c| !NOTES.contains(&c.id)) { let k = key_of(c, own, npp); if !k.is_empty() { m.insert(k.into(), c.id); } }
    // A key the person chose wins over one that was there.
    for (id, k) in own.iter().filter(|o| !NOTES.contains(&o.0.as_str())) { if let (Some(c), false) = (self::own(id), k.is_empty()) { m.insert(k.clone(), c); } }
    m
}
/// A key press in words, such as "Ctrl+Shift+P".
pub fn chord(k: u32, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    let name = match k {
        0x30..=0x39 | 0x41..=0x5a => char::from_u32(k)?.to_string(),
        0x60..=0x69 => (k - 0x60).to_string(),
        0x70..=0x87 => format!("F{}", k - 0x6f),
        8 => "Backspace".into(), 9 => "Tab".into(), 13 => "Enter".into(), 32 => "Space".into(), 33 => "PageUp".into(), 34 => "PageDown".into(), 35 => "End".into(), 36 => "Home".into(), 37 => "Left".into(), 38 => "Up".into(), 39 => "Right".into(), 40 => "Down".into(), 45 => "Insert".into(), 46 => "Delete".into(),
        0xbb | 0x6b => "=".into(), 0xbd | 0x6d => "-".into(), 0xbc => ",".into(), 0xbe => ".".into(),
        // These sit elsewhere on other keyboards, so go by the letter they type.
        0xba | 0xbf..=0xe2 => { let c = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(k, 2) } & 0xffff; char::from_u32(c).filter(|c| !c.is_control())?.to_string() }
        _ => return None,
    };
    Some(format!("{}{}{}{name}", if ctrl { "Ctrl+" } else { "" }, if alt { "Alt+" } else { "" }, if shift { "Shift+" } else { "" }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_two_commands_share_a_key() {
        for (npp, notes) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut seen = HashMap::new();
            for c in CMDS.iter().filter(|c| NOTES.contains(&c.id) == notes) { let k = key_of(c, &[], npp); if !k.is_empty() { if let Some(o) = seen.insert(k, c.id) { panic!("{k}: {o} and {}", c.id); } } }
        }
        let mut ids: Vec<_> = CMDS.iter().map(|c| c.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
        for npp in [false, true] { let m = note_keys(&[], npp); assert_eq!([m["Ctrl+B"], m["Ctrl+I"], m["Ctrl+U"], m["Ctrl+K"], m["Alt+B"]], ["bold", "italic", "underline", "link-web", "bold"]); let m = keymap(&[], npp); assert_eq!((m["Ctrl+P"], m["Ctrl+U"]), ("print", "lower")); }
        let own = [("side".into(), "Ctrl+B".into()), ("italic".into(), "F9".into())];
        let m = note_keys(&own, false);
        assert_eq!((m.get("Ctrl+B"), m.get("F9"), m.get("Ctrl+I"), keymap(&own, false)["Ctrl+B"]), (None, Some(&"italic"), None, "side"));
        assert_eq!(chord(0x50, true, true, false).unwrap(), "Ctrl+Shift+P");
        assert_eq!(keymap(&[("save".into(), "F9".into())], false)["F9"], "save");
        assert_eq!((keymap(&[("macro:a b".into(), "F9".into())], false)["F9"], title("macro:a b").as_str()), ("macro:a b", "Play “a b”"));
    }
}
