// Writes design/project/tokens.json and .harness/tokens.css from the palettes below, then checks
// every text pair for contrast. Exits 1 if one fails. node design/tools/gen-tokens.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
const here = dirname(fileURLToPath(import.meta.url));

const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const toHex = (c) => '#' + c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
const mix = (a, b, w) => { const x = rgb(a), y = rgb(b); return toHex(x.map((v, i) => v * w + y[i] * (1 - w))); };
const lum = (h) => { const [r, g, b] = rgb(h).map((v) => v / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const ensure = (fg, grounds, min, toward) => { let c = fg; for (let i = 0; i < 60 && grounds.some((g) => ratio(c, g) < min); i++) c = mix(toward, c, 0.06); return c; };
const tint = (hue, ground, w, ink, min) => { let c = mix(hue, ground, w); for (let i = 0; i < 40 && ratio(ink, c) < min; i++) { w *= 0.9; c = mix(hue, ground, w); } return c; };
const on = (fill) => { const d = mix(fill, '#000000', 0.1); return ratio(d, fill) >= ratio('#ffffff', fill) ? d : '#ffffff'; };

// syn: keyword, string, number, comment, function, type, property, preprocessor
// Sumi and Genko are Zakki's own. The other six use Saihai's grounds, ink and accent, so a theme
// looks the same in every app of the suite.
const T = [
  { id: 'sumi', name: 'Sumi', dark: true, bg: '#101319', surface: '#151921', raised: '#202631', sunken: '#0b0d12', page: '#171b23', line: '#2a313e', ink: '#e8ebf2',
    accent: '#f0745a', second: '#8db4f5', focus: '#ffe3da', sel: '#5f8fe8', hi: '#e8bf6a',
    syn: ['#f28a72', '#9ccf8f', '#e8bf6a', '#8690a3', '#8db4f5', '#6fd0c8', '#d3b1ea', '#f0a3c0'],
    ok: '#6fd0c8', warn: '#e8bf6a', danger: '#ff8f86', dangerFill: '#cf3f38', scrim: 'rgba(6, 8, 12, 0.68)', shadow: '0 14px 36px rgba(0, 0, 0, 0.5)' },
  { id: 'genko', name: 'Genko', dark: false, bg: '#e6ece6', surface: '#eff3ee', raised: '#ffffff', sunken: '#dae2da', page: '#fbfdfa', line: '#c9d5ca', ink: '#18211c',
    accent: '#c0381f', second: '#24508c', focus: '#18211c', sel: '#5f94dc', hi: '#f2c230',
    syn: ['#b3361f', '#2c6e3f', '#8a5a00', '#66736b', '#24508c', '#0f6a70', '#6d3f96', '#a02f62'],
    ok: '#0f6a70', warn: '#805300', danger: '#ab2018', dangerFill: '#ab2018', scrim: 'rgba(24, 33, 28, 0.42)', shadow: '0 10px 28px rgba(24, 33, 28, 0.18)' },
  { id: 'graphite', name: 'Graphite', dark: true, bg: '#16181b', surface: '#1c1f23', raised: '#272b30', sunken: '#0f1113', page: '#1c1f23', line: '#30353b', ink: '#e9ecef',
    accent: '#57c7b8', second: '#8ab4f8', focus: '#ffffff', sel: '#5aa9ff', hi: '#f2c14e',
    syn: ['#8ab4f8', '#9bd6a0', '#f2c14e', '#8b939c', '#57c7b8', '#c3a6ff', '#d5dbe1', '#f0b77a'],
    ok: '#57c7b8', warn: '#f2c14e', danger: '#ff8e8e', dangerFill: '#c93c3c', scrim: 'rgba(5, 6, 8, 0.7)', shadow: '0 12px 32px rgba(0, 0, 0, 0.5)' },
  { id: 'contrast', name: 'High contrast', dark: true, aaa: true, bg: '#000000', surface: '#000000', raised: '#101010', sunken: '#000000', page: '#000000', line: '#8a8a8a', ink: '#ffffff',
    accent: '#ffe600', second: '#7df2ff', focus: '#00e5ff', sel: '#3d8bff', hi: '#ffe600',
    syn: ['#6cc7ff', '#7dff9a', '#ffb86b', '#c8c8c8', '#ffe600', '#7df2ff', '#d3b3ff', '#ff9ec4'],
    ok: '#7df2ff', warn: '#ffe600', danger: '#ffb3a8', dangerFill: '#ff7a66', scrim: 'rgba(0, 0, 0, 0.85)', shadow: '0 0 0 2px rgba(255, 255, 255, 0.9)' },
  { id: 'matcha', name: 'Matcha', dark: true, bg: '#10150e', surface: '#161d14', raised: '#212b1d', sunken: '#0a0e08', page: '#161d14', line: '#2c3828', ink: '#eef2e2',
    accent: '#b4d472', second: '#98c4e0', focus: '#f6ffdc', sel: '#74d0b0', hi: '#e8c860',
    syn: ['#b4d472', '#e0b878', '#f09c68', '#87967c', '#74d0b0', '#98c4e0', '#d0a8e8', '#f2a0a0'],
    ok: '#70d0b8', warn: '#e8c860', danger: '#ff9880', dangerFill: '#bd3f2a', scrim: 'rgba(5, 8, 4, 0.72)', shadow: '0 12px 32px rgba(0, 0, 0, 0.5)' },
  { id: 'sakura', name: 'Sakura', dark: false, bg: '#fbeaee', surface: '#fff6f7', raised: '#ffffff', sunken: '#f5dde3', page: '#fffafb', line: '#efcdd6', ink: '#33161f',
    accent: '#b02a5c', second: '#1c6496', focus: '#33161f', sel: '#f08cb0', hi: '#f6cf4a',
    syn: ['#b02a5c', '#2f6e42', '#a34f0a', '#80626c', '#1c6496', '#106c60', '#6c3ca8', '#84480c'],
    ok: '#106c60', warn: '#855400', danger: '#a81c24', dangerFill: '#a81c24', scrim: 'rgba(51, 22, 31, 0.42)', shadow: '0 8px 24px rgba(120, 40, 70, 0.16)' },
  { id: 'netrunner', name: 'Netrunner', dark: true, bg: '#070d14', surface: '#0b1520', raised: '#13212f', sunken: '#04080d', page: '#0b1520', line: '#1b3345', ink: '#dff6ff',
    accent: '#f7f36a', second: '#2de2e6', focus: '#ffffff', sel: '#ff5fa2', hi: '#f7f36a',
    syn: ['#ff5fa2', '#7dffb0', '#ff9a3c', '#5f8ca3', '#2de2e6', '#f7f36a', '#b79cff', '#ff7a8a'],
    ok: '#7dffd8', warn: '#f7f36a', danger: '#ff7a8a', dangerFill: '#ff3d5e', scrim: 'rgba(2, 6, 10, 0.78)', shadow: '0 0 0 1px rgba(45, 226, 230, 0.4), 0 0 20px rgba(45, 226, 230, 0.18)' },
  { id: 'phosphor', name: 'Phosphor', dark: true, bg: '#040a05', surface: '#07120a', raised: '#0d1f12', sunken: '#020503', page: '#07120a', line: '#184023', ink: '#b8ffc4',
    accent: '#4dff7a', second: '#5cffd6', focus: '#eaffea', sel: '#4dff7a', hi: '#ffc94d',
    syn: ['#4dff7a', '#d8ff5c', '#ffc94d', '#4f9a60', '#5cffd6', '#8fe8ff', '#b8ffc4', '#ff9a7a'],
    ok: '#5cffd6', warn: '#ffc94d', danger: '#ff9a7a', dangerFill: '#ff6a4d', scrim: 'rgba(0, 4, 1, 0.8)', shadow: '0 0 0 1px rgba(77, 255, 122, 0.45), 0 0 18px rgba(77, 255, 122, 0.16)' },
];

const SYN = ['syn-keyword', 'syn-string', 'syn-number', 'syn-comment', 'syn-function', 'syn-type', 'syn-property', 'syn-preproc'];
const eg = '`page`, `line-current`, `selection` and `match`';
const U = {
  bg: 'Window ground: title bar, tab strip and status bar.',
  surface: 'Sidebar and panels: one step off `bg`.',
  'surface-raised': 'Menus, the palette, dialogs, the find bar and hovered rows.',
  'surface-sunken': 'Input wells and switch tracks.',
  page: 'The paper: the ground of the editor and of notes. The active tab takes it too, so tab and page read as one sheet.',
  line: 'Hairlines between regions. Decorative: never the only edge of a control.',
  'line-strong': 'Edges of inputs, buttons and switches. 3:1 on `bg`, `surface`, `surface-raised` and `page`.',
  rule: 'Ruled and grid paper behind notes, and indent guides in code. Decorative, always faint.',
  ink: 'Text on every ground, including `selection`, `match`, `mark` and `accent-soft`.',
  'ink-muted': 'Second lines, inactive tabs and icons on `bg`, `surface`, `surface-raised`, `page` and `accent-soft`.',
  'ink-faint': 'Line numbers, placeholders, Markdown marks and disabled labels on `bg`, `surface`, `surface-raised`, `surface-sunken`, `page` and `line-current`.',
  accent: 'The red end of the pencil: the caret, the one primary button, a switch that is on, the marker of the current item. 3:1 on `bg`, `surface` and `page`.',
  'accent-ink': 'Accent as text on `bg`, `surface`, `surface-raised`, `page` and `accent-soft`: the icon of a code tab, a toggled option.',
  'accent-soft': 'Ground of the current row in a list, menu or palette.',
  'on-accent': 'Text and icons on `accent`.',
  second: 'The blue end of the pencil: links, [[note links]], #tags and the icon of a note tab, on `bg`, `surface`, `surface-raised`, `page` and `accent-soft`.',
  focus: 'Keyboard focus ring, 2px solid. 3:1 on `bg`, `surface`, `surface-raised` and `page`.',
  selection: 'Selected text. Text keeps its own colour on it.',
  'line-current': 'The line the caret is on.',
  match: 'Every find match. The current one adds a 2px `accent-ink` outline.',
  mark: 'Highlighter in notes, ==like this==. Text on it is `ink`.',
  'syn-keyword': `Keywords, on ${eg}.`, 'syn-string': `Strings and characters, on ${eg}.`, 'syn-number': `Numbers, true, false and null, on ${eg}.`,
  'syn-comment': `Comments, always italic as well, on ${eg}.`, 'syn-function': `Function names and calls, on ${eg}.`, 'syn-type': `Types, classes and HTML tag names, on ${eg}.`,
  'syn-property': `Properties, attributes and JSON keys, on ${eg}.`, 'syn-preproc': `Preprocessor lines, macros, decorators and at-rules, on ${eg}.`,
  ok: 'Saved, added lines. Text on `bg`, `surface`, `surface-raised` and `page`, always with a word or icon.',
  warn: 'Changed lines, odd characters, a file changed on disk. Same grounds, always with a word or icon.',
  danger: 'Errors, and destructive actions as text. Same grounds, always with a word or icon.',
  'danger-fill': 'The confirm button of a destructive dialog, and the window close button on hover.',
  'on-danger': 'Text on `danger-fill`.',
  scrim: 'Overlay behind dialogs.',
};

const build = (t) => {
  const min = t.aaa ? 7 : 4.5, far = t.dark ? '#ffffff' : '#000000', g4 = [t.bg, t.surface, t.raised, t.page], c = {};
  Object.assign(c, { bg: t.bg, surface: t.surface, 'surface-raised': t.raised, 'surface-sunken': t.sunken, page: t.page, line: t.line, ink: t.ink });
  c['accent-soft'] = tint(t.accent, t.surface, t.dark ? 0.2 : 0.14, t.ink, min);
  c['line-strong'] = ensure(mix(t.ink, t.surface, 0.36), g4, 3, t.ink);
  c.rule = mix(t.id === 'genko' ? '#5fa17c' : t.ink, t.page, t.aaa ? 0.3 : t.id === 'genko' ? 0.3 : 0.09);
  c['line-current'] = mix(t.ink, t.page, t.aaa ? 0.1 : 0.045);
  c.selection = tint(t.sel, t.page, t.dark ? 0.3 : 0.34, t.ink, min + 1.5);
  c.match = tint(t.hi, t.page, t.dark ? 0.24 : 0.42, t.ink, min + 1.5);
  c.mark = tint(t.hi, t.page, t.dark ? 0.34 : 0.6, t.ink, min);
  c['ink-muted'] = ensure(mix(t.ink, t.surface, 0.68), [...g4, c['accent-soft']], min, t.ink);
  c['ink-faint'] = ensure(mix(t.ink, t.surface, 0.48), [...g4, t.sunken, c['line-current']], min, t.ink);
  c.accent = t.accent;
  c['accent-ink'] = ensure(t.accent, [...g4, c['accent-soft']], min, far);
  c['on-accent'] = on(t.accent);
  c.second = ensure(t.second, [...g4, c['accent-soft']], min, far);
  c.focus = t.focus;
  SYN.forEach((k, i) => { c[k] = ensure(t.syn[i], [t.page, c['line-current'], c.selection, c.match], min, far); });
  for (const k of ['ok', 'warn', 'danger']) c[k] = ensure(t[k], g4, min, far);
  c['danger-fill'] = t.dangerFill; c['on-danger'] = on(t.dangerFill); c.scrim = t.scrim;
  return c;
};
const B = Object.fromEntries(T.map((t) => [t.id, build(t)]));

let fails = 0, pairs = 0;
for (const t of T) {
  const m = t.aaa ? 7 : 4.5, b = B[t.id], four = ['bg', 'surface', 'surface-raised', 'page'];
  const need = (f, gs, min) => gs.forEach((g) => { pairs++; const r = ratio(b[f], b[g]); if (r < min) { fails++; console.log(`FAIL ${t.id}: ${f} on ${g} = ${r.toFixed(2)} (< ${min})`); } });
  need('ink', [...four, 'surface-sunken', 'accent-soft', 'selection', 'match', 'mark', 'line-current'], m);
  for (const f of ['ink-muted', 'accent-ink', 'second']) need(f, [...four, 'accent-soft'], m);
  need('ink-faint', [...four, 'surface-sunken', 'line-current'], m);
  for (const f of SYN) need(f, ['page', 'line-current', 'selection', 'match'], m);
  for (const f of ['ok', 'warn', 'danger']) need(f, four, m);
  for (const f of ['line-strong', 'focus']) need(f, four, 3);
  need('accent', ['bg', 'surface', 'page'], 3); need('on-accent', ['accent'], m); need('on-danger', ['danger-fill'], t.aaa ? 7 : 4.5);
}
console.log(fails ? `${fails} of ${pairs} pairs fail` : `all ${pairs} pairs pass`);

const L = (o) => ({ tokens: Object.entries(o).map(([name, [value, usage]]) => ({ name, value, usage })) });
const tokens = {
  name: 'Zakki', version: 1,
  color: { note: 'Eight themes, one token set. Four to leave on all day (Sumi, Genko, Graphite, High contrast), four with more character (Matcha, Sakura, Netrunner, Phosphor).', themes: T.map(({ id, name }) => ({ id, name })), tokens: Object.keys(U).map((name) => ({ name, value: Object.fromEntries(T.map((t) => [t.id, B[t.id][name]])), usage: U[name] })) },
  type: { fonts: [], families: {
    sans: '"IBM Plex Sans", "Segoe UI Variable Text", "Segoe UI", "Yu Gothic UI", system-ui, sans-serif',
    code: '"Cascadia Code", "Cascadia Mono", "IBM Plex Mono", Consolas, monospace',
    pencil: '"Klee One", "UD Digi Kyokasho N-R", "IBM Plex Sans", "Segoe UI", sans-serif',
    display: '"Shippori Mincho B1", "Yu Mincho", serif',
    tech: '"Chakra Petch", "IBM Plex Sans", "Segoe UI", sans-serif', term: '"VT323", "Cascadia Mono", Consolas, monospace' },
  groups: [
    { name: 'Brand', family: 'display', styles: [
      { name: 'display', fontSize: '28px', lineHeight: '34px', fontWeight: 700, sample: '雑記 Zakki', usage: 'The wordmark, About and setup. Never in the editor.' } ] },
    { name: 'Notes', family: 'pencil', styles: [
      { name: 'note-h1', fontSize: '30px', lineHeight: '36px', fontWeight: 600, sample: 'Things to try this weekend', usage: 'A note’s # heading. With 20px above it, two rules tall.' },
      { name: 'note-h2', fontSize: '22px', lineHeight: '28px', fontWeight: 600, sample: 'Shopping', usage: 'A ## heading. With 28px above it, two rules tall.' },
      { name: 'note-h3', fontSize: '18px', lineHeight: '28px', fontWeight: 600, sample: 'For the desk', usage: 'A ### heading. One rule tall.' },
      { name: 'note-body', family: 'sans', fontSize: '16px', lineHeight: '28px', fontWeight: 400, sample: 'Ask Aya about the keyboard switches before Friday.', usage: 'Note text. Always 28px a line, so it sits on the ruled paper.' } ] },
    { name: 'Code', family: 'code', styles: [
      { name: 'code', fontSize: '14px', lineHeight: '22px', fontWeight: 400, sample: 'let total = lines.iter().sum();', usage: 'The editor in code and plain text files. Zoom scales size and line together.' },
      { name: 'code-small', fontSize: '12px', lineHeight: '18px', fontWeight: 400, sample: 'src/main.rs:42', usage: 'Paths, search results, key hints.' } ] },
    { name: 'Interface', family: 'sans', styles: [
      { name: 'title', fontSize: '15px', lineHeight: '20px', fontWeight: 600, sample: 'Replace in 12 files?', usage: 'Dialog and settings titles.' },
      { name: 'body', fontSize: '13px', lineHeight: '18px', fontWeight: 400, sample: 'Sort lines A to Z', usage: 'Default interface text: menus, tabs, settings.' },
      { name: 'body-strong', fontSize: '13px', lineHeight: '18px', fontWeight: 600, sample: 'Weekend', usage: 'Note titles in lists, the current choice.' },
      { name: 'caption', fontSize: '12px', lineHeight: '16px', fontWeight: 400, sample: 'Edited 5 minutes ago', usage: 'Second lines, hints and the status bar.' } ] } ] },
  spacing: L({ 'space-1': ['4px', 'Gap between an icon and its label.'], 'space-2': ['8px', 'Padding of rows and gaps in control groups.'], 'space-3': ['12px', 'Padding of buttons, the find bar and notices.'], 'space-4': ['16px', 'Padding of dialogs and panels.'], 'space-5': ['24px', 'Space between settings groups.'], 'space-6': ['32px', 'Side margin of a note page in a narrow window.'] }),
  radius: L({ 'radius-xs': ['2px', 'Find matches, tags and inline code.'], 'radius-sm': ['5px', 'Buttons, inputs, rows and tab tops.'], 'radius-md': ['8px', 'Menus, the palette, the find bar and notices.'], 'radius-lg': ['12px', 'Dialogs and the quick note.'], 'radius-pill': ['999px', 'Switches only.'] }),
  size: { note: 'Fixed sizes let the app draw only what is on screen.', ...L({ 'titlebar-h': ['40px', 'Title bar with the tabs in it.'], 'statusbar-h': ['24px', 'Status bar.'], 'row-h': ['28px', 'Menu and folder rows.'], 'note-row-h': ['52px', 'Two-line row in the note list.'], 'code-line': ['22px', 'One line of code.'], 'rule-h': ['28px', 'One line of a note and one rule of the paper.'], 'sidebar-w': ['232px', 'Sidebar; drag to resize, 180 to 420.'], 'map-w': ['84px', 'Document map.'], 'note-w': ['680px', 'Widest a line of note text gets.'], 'hit-min': ['24px', 'Smallest click target.'] }) },
  shadow: { tokens: [{ name: 'shadow-pop', value: Object.fromEntries(T.map((t) => [t.id, t.shadow])), usage: 'Menus, the palette, the find bar, dialogs and the quick note. Nothing else floats.' }] },
};
writeFileSync(join(here, '../project/tokens.json'), JSON.stringify(tokens, null, 2) + '\n');

let css = '';
T.forEach((t, i) => { css += `${i ? '' : ':root, '}[data-theme="${t.id}"] {\n${Object.keys(U).map((k) => `  --${k}: ${B[t.id][k]};`).join('\n')}\n  --shadow-pop: ${t.shadow};\n}\n`; });
css += ':root {\n' + ['spacing', 'radius', 'size'].flatMap((f) => tokens[f].tokens).map((k) => `  --${k.name}: ${k.value};\n`).join('') + Object.entries(tokens.type.families).map(([k, v]) => `  --font-${k}: ${v};\n`).join('') + '}\n';
for (const g of tokens.type.groups) for (const s of g.styles) css += `.${s.name} { font-family: var(--font-${s.family || g.family}); font-size: ${s.fontSize}; line-height: ${s.lineHeight}; font-weight: ${s.fontWeight}; }\n`;
mkdirSync(join(here, '../.harness'), { recursive: true });
writeFileSync(join(here, '../.harness/tokens.css'), css);
process.exitCode = fails ? 1 : 0;
