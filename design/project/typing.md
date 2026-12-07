# Typing

Notepad and Notepad++ can both start replacing the text in front of the caret. The usual cause is **overtype mode**: one accidental press of the Insert key turns it on, and little or nothing on screen says so. Pasting odd characters can break a page as well. Zakki is designed so that neither can happen by accident.

## Overtype

- **The Insert key does nothing** until “Insert key turns on overtype” is switched on in Settings.
- With it on, the caret becomes a block and the status bar says Overtype. It always starts off in a new window.
- Ctrl+Insert and Shift+Insert still copy and paste.

## Paste

- A paste goes in at the caret. It replaces the selection if there is one, and **nothing else**.
- Plain text always. Formatting, fonts and colours from a web page never come along.
- Line endings change to the file's own, so a paste never leaves a mix.
- Broken control characters, such as NUL, are removed, and a `Notice` says how many.
- Invisible characters (zero-width spaces, direction marks) are **kept**, because emoji and some languages need them. They show as small marks, and the notice offers “Remove invisible”.
- One paste is one step of undo.
- Ctrl+Shift+V pastes exactly what is on the clipboard, with nothing removed. Clipboard history is in the palette.

## Text of every kind

- The caret moves by whole visible characters, so an emoji or an accented letter is never cut in half.
- Right-to-left text, Japanese input and emoji are tested in every release.
- A file is saved in the encoding it was opened in. If a new character does not fit that encoding, Zakki offers UTF-8 before saving.
- A file with bytes that are not text opens read-only in hex view, so it cannot be damaged.

## Never lost

- Every change is written to a recovery file within a second, apart from the file itself.
- Saving writes a new copy first and then swaps it in, so a crash cannot leave half a file.
- If another program changed the file, a notice offers to load it or compare. Zakki never reloads over unsaved work.

## Detecting code

- A new tab is a note. If what is pasted or typed clearly looks like code, it is coloured as that language, with “Keep as a note” beside it.
- A file's name decides first, its first line second, its contents last.
- Zakki never reformats by itself. Formatting is a command.
