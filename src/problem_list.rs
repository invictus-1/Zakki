//! What can go wrong in Zakki: a number that never changes, where it was, what happened, what to try.
//! These words are all the problem log ever says (see `problems.rs`).
//!
//! What someone writes, reads or looks for is their own business. Nothing in here says that a file was a note, locked,
//! code of some kind or anything else, and what only one of them can cause is noted as if it could have been any.

pub const APP: &str = "Zakki";

/// Zakki's own source files, the only names an entry may give as its place. A test compares them with the folders in
/// `SOURCES`. Those in `TELLING` never get that far.
pub const FILES: &[&str] = &[
    "access.rs", "app.rs", "bar.rs", "buf.rs", "checks.rs", "cmds.rs", "code.rs", "day.rs", "diff.rs", "doc.rs", "draw.rs", "dress.rs",
    "enc.rs", "exec.rs", "find.rs", "gfx.rs", "git.rs", "glyphs.rs", "grip.rs", "input.rs", "lang.rs", "lock.rs", "main.rs", "mark.rs", "md.rs",
    "more.rs", "notes.rs", "npp.rs", "os.rs", "pane.rs", "past.rs", "path.rs", "peek.rs", "pic.rs", "place.rs", "print.rs",
    "problem_list.rs", "problems.rs", "problems_test.rs", "quick.rs", "read.rs", "reader_test.rs", "rich.rs", "ring.rs", "run.rs", "scene.rs", "setup.rs", "shots.rs",
    "snip.rs", "spell.rs", "stick.rs", "store.rs", "sums.rs", "theme.rs", "tools.rs", "tree.rs", "trouble.rs", "update.rs", "view.rs",
    "word.rs", "words.rs", "words_list.rs", "words_room.rs", "zip.rs",
];
#[cfg(test)]
pub const SOURCES: &[&str] = &["src"];

/// Source files whose name or line says what someone has or does: a locked note, code, a picture, a reminder, a search.
/// A crash in one is noted without its place.
pub const TELLING: &[&str] = &[
    "bar.rs", "code.rs", "day.rs", "diff.rs", "draw.rs", "dress.rs", "enc.rs", "exec.rs", "find.rs", "git.rs", "lang.rs", "lock.rs", "md.rs", "more.rs",
    "notes.rs", "npp.rs", "past.rs", "peek.rs", "pic.rs", "print.rs", "quick.rs", "rich.rs", "ring.rs", "run.rs", "snip.rs", "spell.rs", "stick.rs",
    "sums.rs", "tools.rs", "tree.rs", "word.rs",
];

crate::problems! {
    Crash = 1, "Inside Zakki", "Something failed that shouldn't have.", "If it keeps happening, copy the report and send it to whoever helps you with Zakki.";
    ClosedUnexpectedly = 2, "The last time Zakki was open", "It ended without closing. It crashed, or it was ended from outside, in Task Manager for example.", "If it keeps happening, look for other entries around the same time.";
    OtherCrash = 3, "Another window of Zakki", "Something failed that shouldn't have, then or some time before.", "If it keeps happening, copy the report and send it to whoever helps you with Zakki.";
    OtherSave = 4, "Another window of Zakki", "Something couldn't be saved, then or some time before.", "Check that the disk isn't full. An antivirus may also keep Zakki from writing.";
    Page = 5, "Zakki's window", "It couldn't be opened.", "Restart the PC.";

    Save = 10, "Saving", "Windows couldn't write a file. Text in a tab stayed there.", "Check that the disk isn't full, that the file isn't read-only, and that no other program has it open. An antivirus may also keep Zakki from writing.";
    Open = 11, "Opening a file", "Windows couldn't read it.", "Check that its drive is connected, and that no other program has it open.";
    Keep = 12, "Keeping your tabs", "What is in no file yet, or the list of open tabs, couldn't be written down.", "Save your text to a file, then check that the disk isn't full.";
    TabsDamaged = 13, "Starting", "The list of open tabs was missing, damaged, out of date or couldn't be read. Zakki looked for drafts without tabs.", "Check Recovered drafts in Notes and any tabs that came back.";
    Folder = 14, "The folder of your notes", "It couldn't be read.", "Check that its drive is connected. In Settings, under Windows, you can see where it is.";
    Backup = 15, "Backing up your notes", "The backup couldn't be made.", "Check that the folder for backups is there and the disk isn't full.";
    Move = 16, "Moving your notes to another folder", "It didn't work, so Zakki went on with the folder from before.", "Check that the disk isn't full, and that you may write to the new folder.";
    Past = 17, "Keeping earlier versions", "One couldn't be written down.", "Check that the disk isn't full.";
    Bin = 18, "The Recycle Bin", "Windows couldn't move a file there.", "It may be open in another program. Some drives have no Recycle Bin.";

    SettingsRead = 20, "Reading your settings", "They couldn't be read, so Zakki used its own.", "Close Zakki and open it again before you change anything in Settings.";
    SettingsSave = 21, "Saving your settings", "They couldn't be saved.", "Check that the disk isn't full.";

    Reach = 30, "Looking for updates", "GitHub couldn't be reached, or didn't answer properly.", "Check the internet connection, or try again later.";
    Limit = 31, "Looking for updates", "GitHub is limiting this PC for now.", "Try again in an hour.";
    Cut = 32, "Updating Zakki", "The download stopped before it was complete.", "Check the internet connection, then try again.";
    Disk = 33, "Updating Zakki", "The update couldn't be saved.", "Check that the disk isn't full.";
    Refused = 34, "Updating Zakki", "The download didn't pass a check, so it wasn't used.", "Try again later. If it stays, look on Zakki's GitHub page.";
    SetupStart = 35, "Updating Zakki", "The update couldn't be started.", "Try it again. An antivirus may have stopped it.";

    Shell = 40, "Opening another program or page", "Windows couldn't open it.", "Try again. If it stays, restart the PC.";
    Clipboard = 41, "Copying", "Windows' clipboard didn't work.", "Try again. Another program may have been using it.";
    Helper = 42, "Opening another window of Zakki", "It couldn't be started.", "An antivirus may have stopped it. If it stays, install Zakki again.";
}
