雑記 Zakki is one light editor for notes, text and code on Windows. It replaces Notepad and Notepad++: open it to write something down, double-click a file to read it, paste code and see it coloured. *Zakki* means “miscellaneous notes”.

It is built on Japanese stationery. The page is manuscript paper (原稿用紙), with one square for each character. The two colours are the two ends of an editor's pencil, one red and one blue: **blue is for notes, red is for code and for the caret.**

Three promises come before any feature:

1. **Typing never eats text.** See Typing.
2. **Nothing typed is lost.** Every tab comes back, saved or not, so closing never asks.
3. **It is open before you look for it.** See Performance.

## Content

- **Plain words in sentence case.** “Sort lines A to Z”, “Keep as a note”. Keep Notepad++'s names where people know them: Document map, Bookmark, Column editing, Macro.
- **Buttons are verbs with the count.** “Replace 214”, never “OK”.
- **Say what happened, then offer the way back.** “This looks like Rust, so it is coloured as code.” with “Keep as a note”. Any guess or change Zakki makes on its own gets a `Notice` like this.
- **No “you” and no “we” in the interface.** Describe the file or the setting.
- **No emoji, no exclamation marks, no mascots, no tips of the day.**

## Colour

- Grounds step `bg` → `surface` → `surface-raised`; inputs go down to `surface-sunken`. The writing area is always `page`, and the current tab takes the same colour, so the two read as one sheet.
- Text is `ink`, `ink-muted` or `ink-faint`. Line numbers and placeholders are `ink-faint`.
- **`accent` is the red end.** Use it for the caret, the one primary button, a switch that is on and the current tab's top edge. As text it is `accent-ink`.
- **`second` is the blue end.** Use it for links, tags and note tabs. It is never a button fill.
- **The eight `syn-…` colours are for code only,** drawn on `page`. They hold 4.5:1 on `page`, `line-current`, `selection` and `match`, so code stays readable while selected or searched.
- `selection` and `match` sit behind text and never change its colour.
- `ok`, `warn` and `danger` always come with a word, an icon or a different shape.
- `rule` is paper and indent guides: always faint, never the edge of a control.

## Type

- Interface: `body` (13/18) in `font-sans`, `caption` for second lines and the status bar.
- Notes: `note-body` (16/28), with headings in `font-pencil` (Klee One, a pencil-written face). Every height on a note page is a multiple of `rule-h`, so words sit on the rules.
- Code: `code` (14/22) in `font-code`. Cascadia Code comes with Windows 11, so the app ships no code font. Ligatures are off.
- 雑記 is always `font-display` (Shippori Mincho B1), as in the rest of the suite. In the title bar it stands alone in `accent-ink`.
- Nothing is smaller than 11px.

## Space and shape

- Rows are `row-h`, notes in the list `note-row-h`, code lines `code-line`. Fixed heights let the app draw only what is on screen.
- Buttons, rows and tab tops use `radius-sm`; menus, the palette and the find bar `radius-md`; dialogs and the quick note `radius-lg`. Components read corners through `--zk-r`, `--zk-rm` and `--zk-rl`, because some themes are square or rounder.
- Regions separate by a ground step and a 1px `line`. Only things that float get `shadow-pop`.
- Focus is a 2px solid `focus` ring. The editor shows focus by its caret.

## Icons

- One set: the suite's own line icons in `Icon`, 24 grid, 1.75 stroke, round joins. 16px, or 14px in tabs.
- They take the colour of their text. Only tab icons are tinted.
- The app icon is a pocket notebook: coral cover, three rings, two lines of writing, on a dark plum tile. Use `zakki-app-icon.svg` (`small.svg` in the app at 32px and under); never redraw it in other colours.

## Layout

- One window: title bar with the tabs in it, optional sidebar, the page, the status bar. No toolbar and no ribbon.
- A single file opened from Explorer starts without the sidebar. Opening Zakki itself shows the notes.
- Commands live in three places: the palette has all of them, menus have the common ones, and keys have the frequent ones.
- Below 640px wide the sidebar and document map hide by themselves.

## Motion

- Hover and press 80 ms, switches 120 ms. The window, menus, the palette and tabs appear at once.
- The caret moves at once. No smooth caret, no typing effects.
- The update card rises in 260 ms. Setup is the one show; see `Installer`.
- Windows' reduced-motion setting turns all of it off.

## Files

- `tokens.json` is made by `design/tools/gen-tokens.mjs`, which fails if any text pair misses its contrast.
- `components/bundle.js` is built from `design/src/bundle.src.js` and gives `window.Zakki`. `Zakki.App` is a whole working window with invented files.
- The real app is native. These components are its specification, not its code.
