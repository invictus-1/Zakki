![Zakki · A notebook for notes, text and code](docs/banner.svg)

# 雑記 Zakki

Write notes, edit text and read code in one small Windows app. A *zakki* (雑記) is a notebook for whatever comes to mind.

[Install Zakki](#installing) · [Build with Rust](#building)

> [!CAUTION]
> **Zakki has no Windows code signature yet,** so Windows may warn you when you open it, and an antivirus may object. Never turn your antivirus off for Zakki. If you are unsure, wait for a signed release.
>
> **If you turned on "Replace Notepad" in 1.6.0 or older,** install the newest version, then choose "Give it back" in Settings, under Windows. Antivirus programs object to the Windows setting it used, so Zakki no longer has it.

**One light editor for notes, text and code on Windows, made to replace both Notepad and Notepad++.**

![A note with a heading, a highlight, tasks, links and a piece of code](docs/note.png)

**[Download Zakki](https://github.com/invictus-1/Zakki/releases/latest)** · free and open source · one file, about 5 MB

**Want the whole suite?** [Get Seikatsu](https://github.com/invictus-1/Seikatsu/releases/latest): one installer for every app, and it keeps them up to date.

## What it does

- **Typing never eats your text.** The Insert key can't switch on overtype unless you allow it, and pasting removes the broken characters that upset other editors, and says so.
- **Notes that keep themselves.** Plain Markdown files in `Documents\Zakki`, or a folder you choose, saved as you type. Tasks, links, tags, tables and pictures, and a quick note over any app with Ctrl+Alt+N.
- **Code in colour.** About 90 languages, recognised by themselves, with folding, a document map and an outline.
- **The tools you know.** Several carets, macros, bookmarks, sorting and cleaning lines, find and replace with regular expressions in whole folders, encodings and line endings. Choose Zakki's keys or Notepad++'s.
- **Your tabs come back.** Every tab returns after a restart, saved or not, with its undo steps. Alt+Shift+Z shows earlier versions of a file, and deleted notes can be brought back for 90 days.
- **Recovered drafts.** If a draft loses its tab, open **Notes → Recovered drafts**. Pick a title to edit a copy, or move the draft into a locked note from there. If the copy could not be kept separately, look for a “Found again” tab.
- **Light.** On our test PC it is on screen in about 70 ms once it has run before, uses about 30 MB with ten tabs, and opens a 1 GB log in about 0.2 seconds.
- **In your language.** English, Deutsch, Español, Русский, 中文, 日本語 and 한국어, like Windows, or the one you choose in Settings.

For notes:

- **Sticky notes.** Alt+S puts a note on the desktop, where it stays on top. It comes back after a restart. When locking a note, Zakki saves and closes its sticky first. If both windows have unsaved edits, resolve them before locking.
- **Pictures.** Paste a screenshot into a note, or drop a picture on it.
- **Tasks.** Alt+T makes a task. Alt+Shift+T lists open tasks from all your notes. **Clear finished** moves checked tasks from the current note into a folded section at the end. Recurring tasks and tasks with indented lines beneath them stay in place. **Restore** brings back the last batch, still checked. If you edited the note in the meantime, look for the tasks where the archive was. Ctrl+Z undoes either action.
- **Reminders.** Write `@tomorrow 9:00` or `@friday` in a note, and a small card reminds you, even when Zakki is closed. `@every monday 9:00` comes back each week. Or press Alt+R and type `5` for five minutes from now. “10 min”, “1 hour” and “Tomorrow” put a reminder off. This needs Zakki to be installed.
- **Calendar.** Alt+Shift+C shows the month. Click a day to open its note, or right-click it to add a note, a task or a reminder.
- **Peek at a link.** Rest the mouse on a link to see the first lines of that note, or where a web address really goes. Zakki warns you when a link names one site and opens another. Peeking opens and downloads nothing, and locked notes stay hidden.
- **Move and fold.** Drag the dots beside a line to move it, with everything under it. The arrow beside a heading folds its part away.
- **Five highlight colours** that stay readable in every theme.
- **Backup.** One click puts all your notes in a zip file, or Zakki does it every week. Weekly backups are off until you turn them on.
- **Templates.** Ctrl+Shift+N starts a meeting, a shopping list, a journal, or a template of your own.
- **Tables.** Columns line themselves up. Tab goes to the next cell, Enter makes a new row.
- **Names and tags.** When a note gets a new name, the links to it follow. Click a tag to see its notes.
- **A warning before a password lands in a note.** Notes are plain files, so Zakki asks first. Paste again to put it in.
- **Locked notes.** A password encrypts a note's text with AES-256. Its name and pictures stay readable, and a forgotten password cannot be recovered.

![A note with a table, tags and a picture, beside the list of open tasks](docs/tasks.png)

Small comforts:

- **Sums.** Type `12*4=` in a note and press Tab for the answer.
- **A small bar.** Bold, lists, tasks, reminders and more, one click away above notes and text files.
- **Text files open like notes.** A `.txt` file has no line numbers, and long lines go on below. If it holds code, Zakki notices and shows it as code. One click changes it for that file, and Settings for all of them.
- **Bold in text files too.** Format a `.txt` file and it stays plain text: other programs show the marks, Zakki shows the bold words.
- **It asks first.** Closing a tab or Zakki with unsaved changes asks whether to save.
- **The keys you know.** Ctrl+B, Ctrl+I and Ctrl+U for bold, italic and underline in notes, and Ctrl+K for a link.
- **Coloured bold and italic.** In notes, bold, italic, code and crossed-out words each have a colour that fits the theme.
- **Your own theme.** A few colours in a text file, and the window changes as you type. Zakki can also go along with Windows' light and dark.
- **Typewriter mode.** The line you write stays in the middle of the window.
- **Notes on your phone.** Settings moves your notes to a folder that OneDrive or Syncthing looks after. If two devices change the same note, Zakki shows both versions.

![A theme of one's own, written in a small file](docs/mine.png)

For code and files:

- **Errors you can click.** When a program you run names a file and a line, click it to go there. F4 goes to the next one.
- **Snippets.** Type a short word such as `def` and press Tab for the whole block. Add your own with “My snippets”.
- **Tables.** CSV files line up in columns, and can be sorted by one. The file itself only changes when you sort or type.
- **JSON as a tree.** The outline shows JSON as a tree to fold, and can copy the path to a value.
- **Logs.** Errors and warnings stand out. Show only those, or only the lines with a word.
- **Colours.** A small swatch stands beside codes such as `#ff6655`.
- **Git.** The margin marks what changed since the last commit, and you can compare with it. Zakki only reads the repository, and needs Git to be installed.
- **Compare two folders.** See which files differ, and click one to see how.
- **Try a regular expression.** It shows what matches as you type, and explains each part in plain words.

![A log showing only its errors and warnings](docs/log.png)

Also from Notepad++:

- **Split view.** `Ctrl+\` puts two tabs side by side, `Ctrl+Shift+\` one above the other. F8 goes to the other half.
- **Compare.** Ctrl+Alt+C compares two texts, Ctrl+Alt+D the text with its saved file. A difference can be copied to the other half.
- **Finish the word.** Tab takes the word that is offered. It only adds the missing letters.
- **Run.** Shift+F5 runs the file or a command and shows what it says.
- **Bytes.** Files that are not text are shown as hex. Up to 4 MB, they can be typed over, added and removed.
- **Macros and languages.** Macros can be kept under a name and get a key, and Notepad++'s macros can come along. Languages of your own use the same files as Notepad++.
- **Help while you type.** Brackets and quotes close themselves, and a hint shows what a function expects. Both can be turned off.
- **Spelling.** Notes are checked with Windows' own dictionaries, on your PC. Right-click a word for suggestions.
- **Colours that stay.** Alt+1 to Alt+5 mark a word everywhere in the file. Tabs can have a colour too, and can be listed at the side.
- **Columns.** Alt+C puts numbers, letters or dates down a column.
- **Sets of tabs.** Keep the tabs you have open under a name, and open them again later.
- **Coloured code for Word or email.** Copy it with its colours, or save it as a web page.
- **Moving over.** Zakki can bring over Notepad++'s open tabs, with their unsaved text. It changes nothing there.

Notepad++ plugins cannot run in Zakki.

![Two versions of a file side by side, with the differences marked](docs/compare.png)

![Coloured words, coloured tabs, the list of tabs and a hint about a function](docs/paint.png)

![Rust code in colour, with line numbers and a document map](docs/code.png)

## Eight themes, and your own

![Zakki in all eight themes](docs/themes.png)

## Installing

Download `Zakki-Setup.exe` from the [latest release](https://github.com/invictus-1/Zakki/releases/latest) and open it. It needs no administrator. To open text files with Zakki, tick that in setup. Windows then shows its own page, where you choose Zakki for `.txt` and any other types. The button is also in Settings, under Windows.

| | |
|---|---|
| ![Setup at work: a pencil writes 雑記 on manuscript paper](docs/setup.png) | ![Setup finished: the notebook icon lands like a seal](docs/setup-ready.png) |

To remove Zakki, use Windows' Installed apps. Your notes stay.

## Updates and privacy

Zakki looks for a new version when it starts and twice a day while it is open, and installs it when you close it. Both can be turned off in Settings. An update only runs if it matches GitHub's SHA-256 and is signed with Zakki's own key.

Earlier versions of your files are kept only on your PC, in `%LOCALAPPDATA%` under `Zakki`. Locked notes and files meant for keys, such as `.env` and `.pem`, are left out. Settings turns this off, and “Delete all earlier versions” in the command list removes them.

Recovered drafts stay in the `recovered` folder under Zakki’s local settings. Clearing earlier versions leaves them there. They are plain text. Locking an edited copy later does not lock a separate recovery file. “Move into a locked note”, above a copy you just opened, does: Zakki makes the locked note, checks that it opens, and then deletes the readable draft for good.

When something goes wrong, Zakki writes down what, when and in which part of it: fixed sentences and numbers only, never the name of a file or note, or anything you type or search for. The list stays on your PC, and entries older than 30 days are removed. Settings, under Problems, shows all of it, copies it for when you ask for help, empties it, or turns it off.

Looking for updates is all Zakki does on the network. Nothing about you, your PC or your files is sent. If you choose a shared or synced folder, its users or sync service may also have access.

## Part of the 生活 Suite

<a href="https://github.com/invictus-1/Seikatsu/releases/latest"><img src="https://raw.githubusercontent.com/invictus-1/Seikatsu/main/docs/banner.svg" width="100%" alt="Seikatsu: one home for the whole suite"></a>

Zakki is one of the apps in the 生活 Suite. [**Seikatsu**](https://github.com/invictus-1/Seikatsu/releases/latest) is the hub: pick the apps you want, install them together, and update them all from one window. [See the whole suite](https://github.com/invictus-1/Seikatsu).

## For other programs

`zakki.exe --find-notes "some words"` prints the notes with these words as JSON. `zakki.exe --search "some words"` opens Zakki with that search.

## Building

Use Rust with the MSVC tools and run `cargo build --release`. In Git Bash, `tools/release.sh` builds the setup and prints its SHA-256 hash. The maintainer signs it separately before publishing.

## Licence

Zakki is free software under the [GPLv3](LICENSE) with [additional terms](ADDITIONAL-TERMS.md): use it, change it and share it, but keep the credits, share your source, and don't pass it off as yours. Parts made by others keep their own licences, listed in [THIRD_PARTY.md](THIRD_PARTY.md). If you paid someone for Zakki, the money didn't go to the people who made it: the official copy is here.
