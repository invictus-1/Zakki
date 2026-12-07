// Builds components/bundle.js, every preview.html, README.md and index.d.ts, the local harness and the
// list of files to publish. node design/tools/build.mjs   (gen-tokens.mjs and glyphs.py come first)
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
const design = join(dirname(fileURLToPath(import.meta.url)), '..'), comps = join(design, 'project/components'), hx = join(design, '.harness');

const js = readFileSync(join(design, 'src/bundle.src.js'), 'utf8').replace('__GLYPHS__', readFileSync(join(hx, 'glyphs.json'), 'utf8').trim());
if (/<\/script|<!--/.test(js)) throw new Error('bundle.js holds markup that would break an inline script');
writeFileSync(join(comps, 'bundle.js'), js);

const CODE = 'Z.demo.main.text', box = (inner) => `return h('div',{className:'zk-frame',style:{display:'flex'}}, ${inner});`;
// name, group, height, demo, props, guide
const C = [
  ['Logo', 'Brand', 90, `return h('div',{className:'zk-row',style:{gap:32}}, h(Z.Logo,{size:40}), h(Z.Logo,{variant:'kanji',size:26}), h(Z.Logo,{variant:'tile',size:32}), h(Z.Logo,{variant:'tile',size:16}));`,
    `variant?: 'lockup' | 'kanji' | 'tile'; size?: number`,
    `The Zakki name and icon: 記, “to write down”, on a tile like a seal.

Provide \`variant\` and \`size\` in px.

- \`kanji\` at 17px in the title bar with nothing beside it, as in the other suite apps. \`tile\` for the taskbar and file icons. \`lockup\` on About.
- The tile is \`accent\` with \`on-accent\`; the app icon file is fixed in Sumi's colours.
- 雑記 is always \`font-display\`, whatever the theme.`],
  ['Icon', 'Brand', 190, `return h('div',{style:{display:'grid',gridTemplateColumns:'repeat(auto-fill,minmax(104px,1fr))',gap:10}}, Z.icons.map(function(n){return h('span',{key:n,className:'zk-row',style:{gap:6,flexWrap:'nowrap'}},h(Z.Icon,{name:n}),h('span',{className:'caption zk-muted'},n));}));`,
    `name: string; size?: number; label?: string`,
    `A line icon from the suite's own set: 24 grid, 1.75 stroke, round joins.

Provide \`name\` (listed in \`Zakki.icons\`), \`size\` (16, or 14 in tabs and 12 in small marks), and \`label\` when no word stands beside it.

- Icons take the colour of their text. Only tab icons are tinted: \`second\` for notes, \`accent-ink\` for code.
- No emoji and no second set. Draw a missing icon on the same grid.`],
  ['Button', 'Controls', 80, `return h('div',{className:'zk-row'}, h(Z.Button,{variant:'primary'},'Save'), h(Z.Button,{icon:'sort'},'Sort lines'), h(Z.Button,{variant:'ghost'},'Keep as a note'), h(Z.Button,{variant:'danger'},'Remove'), h(Z.Button,{size:'sm',kbd:'F3'},'Next'), h(Z.Button,{disabled:true},'Undo'));`,
    `variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; size?: 'sm' | 'md'; icon?: string; kbd?: string; disabled?: boolean; onClick?: () => void; children?: React.ReactNode`,
    `A text button.

Provide the label as children and a \`variant\`.

- One \`primary\` per view. \`danger\` only confirms something that cannot be undone. \`ghost\` is for notices.
- The label is the verb: “Replace 14”, “Restart Zakki”. Never “OK”.`],
  ['IconButton', 'Controls', 70, `var s=useState(true); return h('div',{className:'zk-row'}, h(Z.IconButton,{icon:'sidebar',label:'Sidebar (Ctrl+B)',active:s[0],onClick:function(){s[1](!s[0]);}}), h(Z.IconButton,{icon:'search',label:'Go to anything (Ctrl+P)'}), h(Z.IconButton,{text:'Aa',label:'Match case',active:false}), h(Z.IconButton,{icon:'settings',label:'Settings, update ready',dot:true}), h(Z.IconButton,{icon:'up',label:'Previous',disabled:true}));`,
    `icon?: string; text?: string; label: string; active?: boolean; dot?: boolean; size?: number; disabled?: boolean; onClick?: () => void`,
    `A 28px square button with an icon or two letters.

Provide \`icon\` or \`text\`, and \`label\`: it is the tooltip, with the key in brackets.

- \`active\` marks something switched on. \`dot\` is only for a waiting update on Settings.`],
  ['Toggle', 'Controls', 90, `var s=useState(false); return h('div',{style:{maxWidth:520}}, h(Z.Toggle,{label:'Insert key turns on overtype',description:'Off: typing always moves text along and never replaces it.',checked:s[0],onChange:s[1]}));`,
    `label: string; description?: string; checked: boolean; disabled?: boolean; onChange?: (on: boolean) => void`,
    `A setting that applies at once.

Provide \`label\`, \`checked\`, \`onChange\` and, if needed, one sentence of \`description\` that says what changes.

- Settings and setup only. In a menu, use a checked item.`],
  ['Segmented', 'Controls', 70, `var s=useState('ruled'); return h(Z.Segmented,{label:'Note paper',value:s[0],onChange:s[1],options:[{value:'plain',label:'Plain'},{value:'ruled',label:'Ruled'},{value:'grid',label:'Grid'}]});`,
    `label: string; value: string; options: { value: string; label?: string; icon?: string; title?: string }[]; onChange?: (value: string) => void`,
    `Two to four choices, one of them on.

Provide \`label\` for screen readers, \`options\`, \`value\` and \`onChange\`. An option with only an \`icon\` needs a \`title\`.`],
  ['Kbd', 'Controls', 60, `return h('div',{className:'zk-row'}, h(Z.Kbd,null,'Ctrl+P'), h(Z.Kbd,null,'Ctrl+Alt+N'), h(Z.Kbd,null,'F3'));`, `children: React.ReactNode`,
    `A key or key combination.

Provide the keys as text, joined with a plus and no spaces.`],
  ['Editor', 'Writing', 400, box(`h(Z.Editor,{value:${CODE},lang:'rust',height:360,line:16,changed:[16],added:[18,19],bookmarks:[9],find:'gap',at:1}), h(Z.DocMap,{value:${CODE},lang:'rust',visible:16})`),
    `value: string; lang?: string; height?: number; line?: number; find?: string; at?: number; changed?: number[]; added?: number[]; bookmarks?: number[]; carets?: [line: number, col: number][]; readOnly?: boolean; label?: string; onChange?: (text: string) => void; onCaret?: (at: { line: number; col: number; selected: number }) => void; onPaste?: (paste: Paste) => void`,
    `The page for code and plain text: line numbers, colours, indent guides and find matches.

Provide \`value\` and \`onChange\`; leave \`lang\` out to let it be detected. Try typing and pasting in the preview.

- Text is \`code\` on \`page\`. The caret is always \`accent\` and 2px wide.
- The gutter marks changed lines with a dotted \`warn\` edge and added lines with a solid \`ok\` edge, so colour is never the only difference.
- Every match gets \`match\`; the current one adds an \`accent-ink\` outline.
- Follow the Typing section. Nothing typed or pasted may ever replace text that is not selected.`],
  ['NotePage', 'Writing', 560, box(`h(Z.NotePage,{value:Z.demo.weekend.text,height:520})`),
    `value: string; paper?: 'plain' | 'ruled' | 'grid'; height?: number; label?: string; onChange?: (text: string) => void; onOpen?: (note: string) => void; onPaste?: (paste: Paste) => void`,
    `A note: plain Markdown that looks finished while it is written.

Provide \`value\`, \`onChange\`, \`onOpen\` for [[links]], and \`paper\`. Click a line in the preview to see its marks; tick a box; press Enter in a list.

- Only the line with the caret shows its Markdown. The file on disk is exactly the text typed.
- Every height is a multiple of \`rule-h\` (28px), so words sit on the rules. A new block type must keep to that.
- Headings use \`note-h1\` to \`note-h3\`. Text never runs wider than \`note-w\`.
- The preview edits one line at a time. The app selects and edits across lines like any editor.`],
  ['DocMap', 'Writing', 120, `return h('div',{style:{width:84}},h(Z.DocMap,{value:${CODE},lang:'rust',visible:14,height:90}));`, `value: string; lang?: string; top?: number; visible?: number; height?: number`,
    `The whole file at a glance, beside the editor.

Provide the same \`value\` and \`lang\` as the editor, with \`top\` and \`visible\` in lines.

- Off for notes. Dragging the framed part scrolls the page.`],
  ['QuickNote', 'Writing', 290, `return h(Z.QuickNote,{value:'Lamp: the one with the green shade, ask Aya'});`, `value?: string; onClose?: () => void`,
    `A small note that opens over any app with Ctrl+Alt+N.

Provide \`value\` and \`onClose\`.

- The caret is ready when it opens. Esc closes it and keeps the text in Inbox. There is no save button.
- It never asks for a name; the first line becomes one.`],
  ['FindBar', 'Finding', 150, `var f=useState('gap'),r=useState(''),o=useState({}),s=useState('file'),a=useState(1); return h(Z.FindBar,{find:f[0],onFind:f[1],replace:r[0],onReplace:r[1],options:o[0],onOptions:o[1],scope:s[0],onScope:s[1],count:f[0]?5:0,at:a[0],onStep:function(n){a[1]((a[0]+n+5)%5);}});`,
    `find: string; replace?: string; count: number; at?: number; options?: { case?: boolean; word?: boolean; regex?: boolean }; scope?: 'file' | 'open' | 'notes' | 'folder'; autoFocus?: boolean; onFind?: (text: string) => void; onReplace?: (text: string) => void; onOptions?: (options: object) => void; onScope?: (scope: string) => void; onStep?: (by: 1 | -1) => void; onReplaceAll?: () => void; onClose?: () => void`,
    `Find and replace, in this file or everywhere, in one place.

Provide \`find\`, \`count\` and the handlers. Leave out \`replace\`, \`onOptions\` or \`onScope\` to hide that part.

- It floats over the top right of the page and never moves the text.
- The replace button carries the count. Replacing in files that are not open asks first, with a Dialog.
- A wider scope lists its results in the sidebar.`],
  ['Palette', 'Finding', 250, `return h(Z.Palette,{items:[{id:1,title:'Weekend',sub:'Note',icon:'note'},{id:2,title:'timer.rs',sub:'C:\\\\code\\\\away\\\\src',icon:'code'},{id:3,title:'Sort lines A to Z',icon:'sort',kind:'command'},{id:4,title:'Format JSON',icon:'braces',kind:'command'},{id:5,title:'Settings',icon:'settings',kbd:'Ctrl+,',kind:'command'}]});`,
    `items: { id: string | number; title: string; sub?: string; icon?: string; kbd?: string; kind?: 'command' }[]; query?: string; max?: number; autoFocus?: boolean; onPick?: (item: object) => void`,
    `One box that opens any note, file or command.

Provide \`items\` and \`onPick\`. Ctrl+P opens it empty, Ctrl+Shift+P opens it with \`>\`, which lists commands only.

- Every command in Zakki is here, so nothing has to be hunted for in menus. Rows show their key, which teaches it.
- \`:42\` goes to a line, \`@\` to a heading or function, \`#\` to a tag.`],
  ['TabStrip', 'Window', 80, `var s=useState('b'); return h(Z.TabStrip,{value:s[0],onChange:s[1],onNew:function(){},tabs:[{id:'a',name:'Weekend',lang:'note',pinned:true},{id:'b',name:'timer.rs',lang:'rust',dirty:true},{id:'c',name:'settings.json',lang:'json'},{id:'d',name:'log.txt',lang:'text'}]});`,
    `tabs: { id: string; name: string; lang: string; path?: string; dirty?: boolean; pinned?: boolean }[]; value: string; onChange?: (id: string) => void; onClose?: (id: string) => void; onNew?: () => void`,
    `The open notes and files, in the title bar.

Provide \`tabs\`, \`value\` and the handlers.

- Notes are marked blue (\`second\`), code red (\`accent\`): the two ends of the pencil. Plain text has no colour.
- A dot means the file on disk is older than the tab. The text is kept either way, so closing never asks.`],
  ['Sidebar', 'Window', 330, `var s=useState('weekend'); return h('div',{className:'zk-frame',style:{width:232}},h(Z.Sidebar,{height:290,selected:s[0],onOpen:s[1],notes:[{id:'weekend',title:'Weekend',text:'Rain on Saturday, so the desk gets sorted.',pinned:true},{id:'laptop',title:'Laptop',text:'Photos from 2019',when:'Friday'},{id:'inbox',title:'Inbox',text:'Lamp: the one with the green shade',when:'2 Dec'}],files:[{name:'away',dir:true},{id:'m',name:'timer.rs',lang:'rust',depth:1}],outline:Z.outlineOf(${CODE},'rust')}));`,
    `view?: 'notes' | 'folder' | 'outline'; notes?: NoteItem[]; files?: FileItem[]; outline?: OutlineItem[]; selected?: string; height?: number; onView?: (view: string) => void; onOpen?: (id: string) => void; onLine?: (line: number) => void`,
    `Notes, the open folder, or the outline of the current file.

Provide the lists and \`onOpen\`. \`Zakki.outlineOf(text, lang)\` makes an outline for a preview.

- Ctrl+B hides it. Hidden is the default when Zakki opens a single file.
- Notes are newest first, pinned ones above.`],
  ['StatusBar', 'Window', 90, `return h('div',{className:'zk-stack',style:{gap:8}}, h(Z.StatusBar,{lang:'rust',detected:true,line:16,col:24}), h(Z.StatusBar,{lang:'note',words:64}));`,
    `lang: string; detected?: boolean; saved?: string; words?: number; line?: number; col?: number; selected?: number; indent?: string; eol?: string; encoding?: string; zoom?: number; overtype?: boolean; onLang?: () => void`,
    `What the file is and where the caret is.

Provide \`lang\` and the caret, or \`words\` for a note.

- Every item is a button that changes what it shows.
- Notes hide indent and line endings.
- \`overtype\` shows the word Overtype in \`warn\`. It can only appear if the setting was turned on.`],
  ['Menu', 'Window', 250, `return h(Z.Menu,{label:'Lines',items:[{head:'Lines'},{label:'Sort lines A to Z',icon:'sort'},{label:'Remove duplicate lines',icon:'dedupe'},{label:'Format JSON',icon:'braces',disabled:true},{sep:true},{label:'Document map',checked:true},{label:'Find and replace',icon:'search',kbd:'Ctrl+F'}]});`,
    `label: string; items: { label?: string; icon?: string; kbd?: string; checked?: boolean; disabled?: boolean; sep?: boolean; head?: string; onClick?: () => void }[]`,
    `A menu or right-click menu.

Provide \`label\` and \`items\`.

- At most ten rows. The Palette has the rest.`],
  ['Notice', 'Messages', 120, `return h('div',{className:'zk-frame'}, h(Z.Notice,{tone:'warn',icon:'paste',actions:[{label:'Remove invisible'}],onClose:function(){}},'Removed 2 broken characters from the paste. The paste has 3 invisible characters.'), h(Z.Notice,{actions:[{label:'Keep as a note'}],onClose:function(){}},'This looks like Rust, so it is coloured as code.'));`,
    `tone?: 'info' | 'warn'; icon?: string; actions?: { label: string; onClick?: () => void }[]; onClose?: () => void; children: React.ReactNode`,
    `A one-line message above the page that says what Zakki just did and offers the way back.

Provide the sentence as children and up to two \`actions\`.

- Use it whenever Zakki changes or guesses something. It never takes focus and never covers text.
- One at a time. It leaves when the tab changes.`],
  ['Dialog', 'Messages', 220, `return h(Z.Dialog,{inline:true,title:'Replace 214 matches in 12 files?',confirm:'Replace 214'},'“colour” becomes “color”. Ctrl+Z undoes all of it while Zakki is open.');`,
    `title: string; confirm: string; cancel?: string; danger?: boolean; inline?: boolean; onConfirm?: () => void; onCancel?: () => void; children?: React.ReactNode`,
    `A question that has to be answered first.

Provide a \`title\` that is the question, what will happen as children, and \`confirm\` as the verb with its count.

- Rare. Closing a tab or the window never opens one, because the text is kept.`],
  ['ThemePicker', 'Settings', 260, `var s=useState('sumi'); return h(Z.ThemePicker,{value:s[0],onChange:s[1]});`, `value: string; onChange?: (id: string) => void`,
    `The eight themes as small pages, each drawn in its own colours.

Provide \`value\` and \`onChange\`. The app changes the moment one is clicked.`],
  ['Updates', 'Settings', 300, `var k=useState(0); return h('div',{className:'zk-stack',style:{maxWidth:640}}, h(Z.Updates,{key:k[0],onRestart:function(){k[1](k[0]+1);}}));`,
    `state?: 'newest' | 'checking' | 'found' | 'loading' | 'ready' | 'failed'; progress?: number; frozen?: boolean; onRestart?: () => void`,
    `The Updates page of Settings.

Provide \`state\` and \`progress\` (0 to 1), with \`frozen\` in the real app; without it the preview plays an update. Press Check for updates.

- It always shows this version and when it last looked.
- Both switches are on at first. See the Updates section for how it behaves.`],
  ['UpdateOffer', 'Settings', 240, `return h(Z.UpdateOffer,{});`, `version?: string; news?: string[]; onUpdate?: () => void; onLater?: () => void`,
    `The card that rises in the corner after a start, when a newer version was found.

Provide \`version\`, up to three lines of \`news\`, \`onUpdate\` and \`onLater\`.

- Never before the first frame, never over the caret, never takes the keyboard.
- Later leaves a dot on Settings and does not ask again for that version that day.`],
  ['Settings', 'Settings', 400, `return h(Z.Settings,{});`, `tab?: 'look' | 'typing' | 'windows' | 'updates'; theme?: string; paper?: string; updateState?: string; onTheme?: (id: string) => void; onPaper?: (paper: string) => void; onRestart?: () => void`,
    `All settings, in four short pages.

Provide \`tab\` and, to make them live, \`onTheme\` and \`onPaper\`.

- Everything applies at once; there is no Save.
- Anything most people never touch belongs in the settings file, not here.`],
  ['Installer', 'Setup', 470, `var m=useState('install'),k=useState(0); return h('div',{className:'zk-stack'}, h(Z.Installer,{key:m[0]+k[0],mode:m[0],onClose:function(){k[1](k[0]+1);}}), h(Z.Segmented,{label:'Setup as',value:m[0],onChange:m[1],options:[{value:'install',label:'Install'},{value:'update',label:'Update'},{value:'uninstall',label:'Remove'}]}));`,
    `mode?: 'install' | 'update' | 'uninstall'; step?: 'hello' | 'work' | 'done'; progress?: number; duration?: number; frozen?: boolean; onClose?: () => void`,
    `The setup window: a two-ended pencil writes 雑記 on manuscript paper while Zakki installs.

Provide \`mode\`. Without \`frozen\` it plays by itself; the real setup passes \`step\` and \`progress\` (0 to 1) with \`frozen\`.

- Opening: the paper's squares arrive one by one and the pencil waits, swaying.
- Working: the pencil traces 雑, then 記, and the squares fill beside it, right to left as Japanese is written. Progress is real; if the copy takes less than 1.2 s, the writing still gets that long.
- Done: the pencil leaves, the red 記 seal lands, the sheet jolts and ink flies.
- Removing plays it backwards: the writing goes away.
- Reduced motion: no pencil, sway, seal drop or specks. The writing and squares still show progress.`],
  ['NoteScreen', 'Screens', 660, `return h(Z.App,{height:620});`, null,
    `Zakki as a notebook: the note list, a note on ruled paper, links and tasks.

This is \`Zakki.App\` with invented files, and it works. Make a new note with + and paste some code into it, press Ctrl+P, or change the theme in Settings.`],
  ['CodeScreen', 'Screens', 660, `return h(Z.App,{height:620,open:'main',sidebar:false,pop:'find',find:'gap'});`, null,
    `Zakki as a code editor: line numbers, colours, changed lines, find and replace, and the document map.

This is \`Zakki.App\` with a Rust file open and the sidebar hidden, which is how a single file opens from Explorer.`],
  ['StartScreen', 'Screens', 660, `return h(Z.App,{height:620,offer:true});`, null,
    `Zakki just after a start that found an update.

This is \`Zakki.App\` with \`offer\`. The page is ready to type in; the card waits in the corner.`],
];

const page = (n) => /Screen$/.test(n);
const body = (n, demo) => `<div id="root" class="zk-root zk-pad"></div>
<script>
(function () {
  var Z = window.Zakki, h = React.createElement, useState = React.useState;
  function Demo() { ${demo} }
  ReactDOM.createRoot(document.getElementById('root')).render(h(Demo));
})();
</script>`;
for (const [n, group, height, demo, , guide] of C) {
  mkdirSync(join(comps, n), { recursive: true });
  writeFileSync(join(comps, n, 'preview.html'), `<!-- @dsCard group="${group}" height=${height}${page(n) ? ' page width=1080' : ''} -->\n<!doctype html>\n<html lang="en">\n<head><meta charset="utf-8"><title>${n}</title></head>\n<body style="margin:0">\n${body(n, demo)}\n</body>\n</html>\n`);
  writeFileSync(join(comps, n, 'README.md'), guide + '\n');
}
writeFileSync(join(comps, 'index.d.ts'), `import type * as React from 'react';

export interface Paste { text: string; /** Control characters that were removed. */ broken: number; /** Invisible characters that were kept. */ hidden: number }
export interface NoteItem { id: string; title: string; text: string; when?: string; pinned?: boolean }
export interface FileItem { id?: string; name: string; lang?: string; dir?: boolean; depth?: number }
export interface OutlineItem { name: string; line: number; depth?: number }

${C.filter((c) => c[4]).map(([n, , , , props]) => `export interface ${n}Props { ${props} }\nexport declare function ${n}(props: ${n}Props): React.ReactElement;`).join('\n\n')}

export interface AppProps { open?: 'weekend' | 'main' | 'laptop' | 'config'; tabs?: string[]; sidebar?: boolean; map?: boolean; pop?: 'find' | 'palette' | 'commands' | 'menu' | 'settings'; find?: string; settings?: string; offer?: boolean; theme?: string; paper?: string; height?: number }
/** The whole window with invented files, for mock-ups. */
export declare function App(props: AppProps): React.ReactElement;
/** Progress as squares of manuscript paper. */
export declare function Cells(props: { value: number; count?: number; label?: string }): React.ReactElement;

export declare const icons: string[];
export declare const themes: { id: string; name: string; kanji: string; line: string }[];
export declare function detect(text: string): string;
export declare function readPaste(text: string): Paste;
export declare function outlineOf(text: string, lang: string): OutlineItem[];
`);

// The local harness: .harness/all.html?theme=x has every card, .harness/<name>.html has one.
const head = `<!doctype html><html lang="en" data-theme="sumi"><head><meta charset="utf-8"><link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="../project/components/bundle.css">
<script src="https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js"></script><script src="https://cdn.jsdelivr.net/npm/react-dom@18.3.1/umd/react-dom.production.min.js"></script><script src="../project/components/bundle.js"></script>
<script>var t=new URLSearchParams(location.search).get('theme');if(t)document.documentElement.setAttribute('data-theme',t);</script><style>html,body{margin:0;background:var(--bg)}h3{margin:0;padding:6px 16px;font:600 11px/16px system-ui;color:var(--ink-muted);border-top:1px dashed var(--line-strong)}</style></head><body>`;
for (const [n, , , demo] of C) writeFileSync(join(hx, n + '.html'), head + body(n, demo));
writeFileSync(join(hx, 'all.html'), head + C.filter((c) => !page(c[0])).map(([n, , , demo]) => `<h3>${n}</h3>` + body(n, demo).replaceAll('root"', `r-${n}"`).replace("'root'", `'r-${n}'`).replace('zk-root zk-pad', 'zk-root zk-pad')).join('\n'));
writeFileSync(join(hx, 'Cover.html'), head + readFileSync(join(comps, 'Cover/preview.html'), 'utf8'));
console.log(`${C.length} cards`);
