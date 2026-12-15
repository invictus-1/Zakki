/* @ds-bundle: {"format":4,"namespace":"Zakki","components":[{"name":"Logo"},{"name":"Icon"},{"name":"Button"},{"name":"IconButton"},{"name":"Toggle"},{"name":"Segmented"},{"name":"Kbd"},{"name":"Editor"},{"name":"NotePage"},{"name":"DocMap"},{"name":"FindBar"},{"name":"Notice"},{"name":"TabStrip"},{"name":"Sidebar"},{"name":"Palette"},{"name":"StatusBar"},{"name":"Menu"},{"name":"Dialog"},{"name":"QuickNote"},{"name":"ThemePicker"},{"name":"Updates"},{"name":"UpdateOffer"},{"name":"Settings"},{"name":"Installer"},{"name":"App"}]} */
(function () {
  'use strict';
  const React = window.React, h = React.createElement;
  const { useState, useEffect, useLayoutEffect, useMemo, useRef } = React;
  const G = {"zatsu": "M10 21.4H38.4V23.8H10.8ZM9.6 55.7H36.6L41.4 49.1Q41.4 49.1 43 50.4Q44.5 51.7 46.5 53.4Q48.6 55.2 50.2 56.8Q49.9 58.2 47.8 58.2H10.3ZM33.9 62.7Q39.7 63.6 43 65.5Q46.4 67.3 47.7 69.5Q49.1 71.7 48.8 73.7Q48.6 75.8 47.2 77.1Q45.8 78.4 43.8 78.5Q41.7 78.7 39.5 76.9Q39.3 74.5 38.4 72Q37.4 69.5 36 67.2Q34.6 64.9 33.1 63.2ZM21.4 55.7H33.1V57.1Q29.9 65.8 23.6 72.6Q17.3 79.4 8.8 84.5L8 83.4Q11.3 79.8 13.9 75.2Q16.4 70.6 18.3 65.6Q20.2 60.6 21.4 55.7ZM19.2 9.8 32.4 10.8Q32.3 11.7 31.7 12.3Q31 12.9 29.6 13.1Q29.3 18.4 28.7 23.5Q28 28.6 26.1 33.1Q24.2 37.6 20.2 41.6Q16.2 45.6 9.1 48.8L8.2 47.6Q12.4 43.8 14.7 39.5Q17 35.2 18 30.4Q18.9 25.7 19.1 20.5Q19.2 15.4 19.2 9.8ZM24.3 43.5 37.4 44.7Q37.3 45.5 36.7 46.1Q36.1 46.6 34.5 46.9V87.7Q34.5 88.1 33.2 88.8Q31.9 89.4 30.1 89.9Q28.2 90.5 26.2 90.5H24.3ZM31.7 21.4H30.8L35.6 16.3L43.9 23.3Q43.6 23.6 42.9 24Q42.3 24.3 41.2 24.5V34.3Q41.2 35.3 41.9 35.3H42.3Q42.4 35.3 42.5 35.3Q42.6 35.3 42.8 35.3Q43.1 35.3 43.4 35.2Q43.8 35.1 44.1 34.8Q44.5 34.2 45.2 32.7Q45.9 31.2 46.7 29.3H47.6L47.9 34.9Q49.4 35.7 49.9 36.5Q50.3 37.3 50.3 38.4Q50.3 41 48 42.1Q45.6 43.2 41 43.2H38.2Q35.3 43.2 33.9 42.5Q32.5 41.7 32.1 40.1Q31.7 38.5 31.7 35.9ZM55.8 27.6H76.1L81.2 21Q81.2 21 82.7 22.2Q84.3 23.5 86.4 25.3Q88.6 27 90.2 28.6Q90 30 87.9 30H55.8ZM56.4 45.1H76.9L81.4 38.5Q81.4 38.5 82.8 39.8Q84.2 41.1 86.1 42.8Q87.9 44.6 89.4 46.2Q89 47.5 87.1 47.5H56.4ZM56.4 63.2H76.9L81.5 56.5Q81.5 56.5 82.9 57.8Q84.3 59.1 86.2 60.9Q88 62.6 89.5 64.2Q89.1 65.6 87.1 65.6H56.4ZM55.8 82.3H77.4L82.6 75.2Q82.6 75.2 83.6 76Q84.5 76.8 86 78Q87.5 79.3 89.1 80.7Q90.7 82.1 92 83.4Q91.7 84.8 89.7 84.8H55.8ZM66.3 27.6H76.5V83.9H66.3ZM60.6 27.6V87.4Q60.6 88 58.3 89.3Q56 90.5 52 90.5H50V37.8L56.7 25.6L61.8 27.6ZM54 9.5 68.4 12.9Q68.2 13.8 67.4 14.3Q66.6 14.8 65.1 14.9Q61.7 26.1 56.5 34.6Q51.3 43.2 44.2 48.9L43.1 48.2Q45.7 43.3 47.9 37Q50 30.7 51.6 23.7Q53.2 16.6 54 9.5ZM70.4 10.5 84.3 13.6Q84 14.5 83.2 15Q82.5 15.5 81 15.5Q78.6 18.5 74.9 22.3Q71.2 26.1 67.4 29.2H66.3Q67.2 26.5 68 23.2Q68.7 19.9 69.4 16.5Q70.1 13.2 70.4 10.5Z", "ki": "M12.8 14.4H30.4L35.3 8Q35.3 8 36.9 9.2Q38.4 10.4 40.5 12.2Q42.6 13.9 44.3 15.5Q44 16.9 41.9 16.9H13.5ZM12.5 37.4H30.8L35.6 31.2Q35.6 31.2 37.1 32.4Q38.6 33.6 40.6 35.3Q42.6 36.9 44.3 38.5Q43.9 39.9 41.9 39.9H13.2ZM12.5 49H30.8L35.6 42.9Q35.6 42.9 37.1 44Q38.6 45.2 40.6 46.9Q42.6 48.6 44.3 50.1Q43.9 51.5 41.9 51.5H13.2ZM8.2 25.7H35L40 19.3Q40 19.3 41.5 20.5Q43.1 21.8 45.2 23.5Q47.3 25.3 48.9 26.8Q48.7 28.3 46.5 28.3H8.9ZM12.8 60.1V55.9L23.5 60.1H36.4V62.6H23.3V88.7Q23.3 89.2 22 90Q20.6 90.8 18.6 91.4Q16.5 92 14.3 92H12.8ZM31.6 60.1H30.7L35.6 54.9L45.5 62.4Q45.1 62.9 44.3 63.4Q43.5 63.9 42.3 64.1V87.8Q42.3 88.1 40.8 88.9Q39.3 89.6 37.3 90.2Q35.3 90.8 33.5 90.8H31.6ZM18.4 82.3H36.5V84.8H18.4ZM48.1 15.1H80.8V17.6H48.9ZM75.1 15.1H74.3L79.4 9.4L90.1 17.6Q89.7 18.1 88.8 18.6Q87.9 19.2 86.5 19.4V47.7Q86.5 48 84.9 48.7Q83.3 49.4 81.2 50.1Q79 50.7 77.1 50.7H75.1ZM54.2 43.7H81V46.2H54.2ZM48.8 43.7V39.1V39L61.4 43.7H60.1V77.4Q60.1 78.6 60.8 79Q61.5 79.5 63.7 79.5H72.4Q74.6 79.5 76.5 79.5Q78.3 79.5 79.3 79.4Q80.3 79.3 80.9 79Q81.4 78.8 82 78.1Q82.8 76.8 84 73.6Q85.2 70.3 86.6 65.9H87.5L87.8 78.6Q90.2 79.5 91 80.5Q91.8 81.6 91.8 83.2Q91.8 85.6 90 87.1Q88.2 88.6 83.7 89.4Q79.2 90.1 71.1 90.1H61.4Q56.4 90.1 53.7 89.3Q50.9 88.4 49.8 86.3Q48.8 84.2 48.8 80.2Z", "tile": "M5.4 5.8H10.4L11.8 4Q11.8 4 12.3 4.3Q12.7 4.7 13.3 5.2Q13.9 5.7 14.4 6.1Q14.3 6.5 13.7 6.5H5.6ZM5.3 12.4H10.5L11.9 10.6Q11.9 10.6 12.3 11Q12.7 11.3 13.3 11.8Q13.9 12.3 14.4 12.7Q14.3 13.1 13.7 13.1H5.5ZM5.3 15.7H10.5L11.9 14Q11.9 14 12.3 14.3Q12.7 14.6 13.3 15.1Q13.9 15.6 14.4 16Q14.3 16.4 13.7 16.4H5.5ZM4.1 9.1H11.7L13.1 7.2Q13.1 7.2 13.6 7.6Q14 7.9 14.6 8.4Q15.2 8.9 15.7 9.4Q15.6 9.8 15 9.8H4.3ZM5.4 18.9V17.7L8.4 18.9H12.1V19.6H8.4V27.1Q8.4 27.2 8 27.4Q7.6 27.6 7 27.8Q6.4 28 5.8 28H5.4ZM10.8 18.9H10.5L11.9 17.4L14.7 19.6Q14.6 19.7 14.4 19.8Q14.2 20 13.8 20V26.8Q13.8 26.9 13.4 27.1Q13 27.3 12.4 27.5Q11.8 27.6 11.3 27.6H10.8ZM7 25.2H12.1V25.9H7ZM15.5 6H24.8V6.7H15.7ZM23.2 6H22.9L24.4 4.4L27.5 6.7Q27.3 6.9 27.1 7Q26.8 7.2 26.4 7.3V15.3Q26.4 15.4 26 15.6Q25.5 15.8 24.9 16Q24.3 16.2 23.7 16.2H23.2ZM17.2 14.2H24.9V14.9H17.2ZM15.7 14.2V12.9V12.8L19.2 14.2H18.9V23.8Q18.9 24.2 19.1 24.3Q19.3 24.4 19.9 24.4H22.4Q23 24.4 23.6 24.4Q24.1 24.4 24.4 24.4Q24.7 24.4 24.8 24.3Q25 24.2 25.1 24Q25.4 23.7 25.7 22.7Q26 21.8 26.4 20.5H26.7L26.8 24.2Q27.5 24.4 27.7 24.7Q27.9 25 27.9 25.5Q27.9 26.2 27.4 26.6Q26.9 27 25.6 27.2Q24.3 27.5 22 27.5H19.3Q17.8 27.5 17 27.2Q16.3 27 16 26.4Q15.7 25.8 15.7 24.6Z"};
  const cx = (...a) => a.filter(Boolean).join(' ');
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const plural = (n, w, many) => n.toLocaleString('en-US') + ' ' + (n === 1 ? w : many || w + 's');

  // ---------- icons: 24 grid, 1.75 stroke, round joins (the suite's set) ----------
  const ICONS = {
    note: 'M5 3h14v18H5zM9 8h6M9 12h6M9 16h3', code: 'M8 7l-5 5 5 5M16 7l5 5-5 5', text: 'M5 5h14M12 5v14', folder: 'M3 6h6l2 2h10v11H3z', outline: 'M4 6h2M10 6h10M7 12h2M13 12h7M7 18h2M13 18h7',
    search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4', close: 'M6 6l12 12M18 6 6 18', min: 'M5 12h14', max: 'M5 5h14v14H5z', plus: 'M12 5v14M5 12h14', more: 'M5 12h.01M12 12h.01M19 12h.01', menu: 'M4 7h16M4 12h16M4 17h16',
    sidebar: 'M3 5h18v14H3zM9 5v14', map: 'M3 5h18v14H3zM16 5v14', up: 'M6 15l6-6 6 6', down: 'M6 9l6 6 6-6', right: 'M9 6l6 6-6 6', check: 'M5 12.5l4.5 4.5L19 7', pin: 'M9 3h6l-1 6 3 3H7l3-3zM12 12v9',
    paste: 'M8 5H5v16h14V5h-3M8 3h8v4H8z', info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5v.5', warn: 'M12 3 2 20h20zM12 10v5M12 17.5v.5', settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4', update: 'M12 3v12M7 10l5 5 5-5M4 20h16', refresh: 'M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7',
    sort: 'M7 4v16M3 16l4 4 4-4M14 6h7M14 12h5M14 18h3', trim: 'M4 6h16M4 12h10M4 18h7M17 15l4 4M21 15l-4 4', braces: 'M9 4c-3 0-3 2-3 4s0 4-3 4c3 0 3 2 3 4s0 4 3 4M15 4c3 0 3 2 3 4s0 4 3 4c-3 0-3 2-3 4s0 4-3 4', palette: 'M12 3a9 9 0 0 0 0 18c1.7 0 2-1 2-2s-.5-2 1-2h2a4 4 0 0 0 4-4c0-5-4-8-9-8zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01',
    bookmark: 'M6 3h12v18l-6-5-6 5z', dedupe: 'M8 8h12v12H8zM4 16V4h12'
  };
  const Icon = (p) => h('svg', { className: cx('zk-icon', p.className), width: p.size || 16, height: p.size || 16, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', strokeWidth: p.name === 'more' ? 2.8 : 1.75, strokeLinecap: 'round', strokeLinejoin: 'round', role: p.label ? 'img' : undefined, 'aria-label': p.label, 'aria-hidden': p.label ? undefined : true }, h('path', { d: ICONS[p.name] || ICONS.info }));

  // The app icon, a pocket notebook, drawn from small.svg on a 64 grid. It keeps its own colours in every theme.
  const Notebook = () => [h('defs', { key: 'd' }, h('linearGradient', { id: 'zk-nb-b', x2: 0, y2: 1 }, h('stop', { stopColor: '#331a24' }), h('stop', { offset: 1, stopColor: '#190f1c' })), h('linearGradient', { id: 'zk-nb-g', x2: 0, y2: 1 }, h('stop', { stopColor: '#ffb087' }), h('stop', { offset: 1, stopColor: '#ff6153' }))),
    h('rect', { key: 'b', className: 'zk-nb-bg', width: 64, height: 64, rx: 14, fill: 'url(#zk-nb-b)' }), h('rect', { key: 'g', x: 12, y: 9, width: 40, height: 48, rx: 5, fill: 'url(#zk-nb-g)' }), h('rect', { key: 's', x: 18, y: 9, width: 3, height: 48, rx: 1, fill: '#aa3938' }),
    [16, 30, 44].map((y) => h('rect', { key: 'r' + y, x: 6, y, width: 14, height: 6, rx: 3, fill: '#fff3d9' })), h('path', { key: 'f', fill: '#fff3d9', d: 'M36 57L52 42V53Q52 57 48 57Z' }),
    h('path', { key: 'l', d: 'M26 23H44M26 32H37', fill: 'none', stroke: '#160f28', strokeWidth: 4, strokeLinecap: 'round', strokeLinejoin: 'round' })];
  const Tile = ({ size }) => h('svg', { className: 'zk-tile', width: size, height: size, viewBox: '0 0 64 64', 'aria-hidden': true }, Notebook());
  function Logo(p) {
    const v = p.variant || 'lockup', s = p.size || 28;
    return h('span', { className: cx('zk-logo', 'is-' + v), role: 'img', 'aria-label': 'Zakki' }, v !== 'kanji' && h(Tile, { size: s }), v !== 'tile' && h('span', { className: 'zk-logo-kanji', 'aria-hidden': true, style: { fontSize: v === 'kanji' ? s : s * 0.86 } }, '雑記'), v === 'lockup' && h('span', { className: 'zk-logo-name', 'aria-hidden': true, style: { fontSize: s * 0.56 } }, 'Zakki'));
  }

  // ---------- controls ----------
  const Kbd = (p) => h('kbd', { className: 'zk-kbd' }, p.children);
  const Button = (p) => h('button', { type: 'button', className: cx('zk-btn', 'is-' + (p.variant || 'secondary'), p.size === 'sm' && 'is-sm'), disabled: p.disabled, onClick: p.onClick }, p.icon && h(Icon, { name: p.icon }), h('span', null, p.children), p.kbd && h('span', { className: 'zk-btn-kbd' }, p.kbd));
  const IconButton = (p) => h('button', { type: 'button', className: cx('zk-ib', p.active && 'is-on', p.dot && 'has-dot'), 'aria-label': p.label, title: p.label, 'aria-pressed': p.active == null ? undefined : !!p.active, disabled: p.disabled, onClick: p.onClick }, p.text ? h('span', { className: 'zk-ib-text' }, p.text) : h(Icon, { name: p.icon, size: p.size || 16 }));
  const Toggle = (p) => h('div', { className: 'zk-set' }, h('span', { className: 'zk-set-text' }, h('span', { className: 'body' }, p.label), p.description && h('span', { className: 'caption zk-muted' }, p.description)),
    h('button', { type: 'button', role: 'switch', className: cx('zk-switch', p.checked && 'is-on'), 'aria-checked': !!p.checked, 'aria-label': p.label, disabled: p.disabled, onClick: () => p.onChange && p.onChange(!p.checked) }, h('span')));
  const Segmented = (p) => h('div', { className: 'zk-seg', role: 'radiogroup', 'aria-label': p.label }, p.options.map((o) => h('button', { key: o.value, type: 'button', role: 'radio', 'aria-checked': p.value === o.value, title: o.title, 'aria-label': o.title, className: cx(p.value === o.value && 'is-on'), onClick: () => p.onChange && p.onChange(o.value) }, o.icon && h(Icon, { name: o.icon }), o.label)));

  // ---------- languages: just enough to colour the previews; the app ships real grammars ----------
  const words = (s) => new RegExp('(?:' + s.split(' ').join('|') + ')\\b', 'y');
  const STR = [/"(?:\\.|[^"\\])*"?/y, 's'], CHR = [/'(?:\\.|[^'\\])*'?/y, 's'], NUM = [/\b(?:0x[\da-fA-F_]+|\d[\d_]*(?:\.\d+)?(?:[a-z]\w*)?)\b/y, 'n'], FN = [/[A-Za-z_]\w*!?(?=\()/y, 'f'], TYPE = [/[A-Z]\w*/y, 't'], PROP = [/(?<=\.)[a-z_]\w*/y, 'p'], ID = [/[A-Za-z_$]\w*/y, ''];
  const clike = (kw, extra) => ({ open: '/*', close: '*/', rules: [[/\/\/.*/y, 'c'], ...(extra || []), STR, CHR, NUM, [/(?:true|false|null|None|undefined)\b/y, 'n'], [words(kw), 'k'], FN, PROP, TYPE, ID] });
  const LANG = {
    text: { name: 'Plain text', rules: [] },
    rust: { name: 'Rust', ...clike('fn let mut pub use mod struct enum impl trait for in while loop if else match return const static self Self crate where as move ref async await dyn', [[/#!?\[.*?\]/y, 'r'], [/'[a-z]+\b(?!')/y, 'r']]) },
    js: { name: 'JavaScript', ...clike('const let var function return if else for of in while class extends new import export from default async await try catch throw typeof this switch case break', [[/`(?:\\.|[^`\\])*`?/y, 's']]) },
    csharp: { name: 'C#', ...clike('using namespace public private protected internal static readonly class struct interface void int string bool var new return if else foreach for in while get set async await override this', [[/#\w+.*/y, 'r']]) },
    css: { name: 'CSS', open: '/*', close: '*/', rules: [STR, [/@[\w-]+/y, 'r'], [/--?[\w-]+(?=\s*:)|[a-z-]+(?=\s*:\s)/y, 'p'], [/#[\da-fA-F]{3,8}\b|-?\d[\d.]*(?:px|rem|em|%|ms|s|fr)?/y, 'n'], [/[.#][\w-]+/y, 't'], [/[\w-]+(?=\()/y, 'f'], [/[\w-]+/y, '']] },
    html: { name: 'HTML', open: '<' + '!--', close: '-->', rules: [[/<!\w+[^>]*>/y, 'r'], [/<\/?[\w-]+/y, 't'], [/[\w-]+(?==)/y, 'p'], STR, [/&\w+;/y, 'n'], [/\/?>/y, 't'], [/[\w-]+/y, '']] },
    json: { name: 'JSON', rules: [[/"(?:\\.|[^"\\])*"(?=\s*:)/y, 'p'], STR, NUM, [/(?:true|false|null)\b/y, 'k']] },
    python: { name: 'Python', rules: [[/#.*/y, 'c'], [/@[\w.]+/y, 'r'], [/f?"(?:\\.|[^"\\])*"?/y, 's'], CHR, NUM, [/(?:True|False|None)\b/y, 'n'], [words('def class return if elif else for while in not and or is import from as with try except raise lambda yield pass self'), 'k'], FN, PROP, TYPE, ID] },
    sql: { name: 'SQL', open: '/*', close: '*/', rules: [[/--.*/y, 'c'], CHR, STR, NUM, [/(?:select|from|where|join|left|on|group|order|by|insert|into|values|update|set|delete|create|table|and|or|not|null|as|limit|desc|asc)\b/iy, 'k'], FN, ID] },
    ini: { name: 'Config', rules: [[/[;#].*/y, 'c'], [/^\[.*?\]/y, 't'], [/[\w.-]+(?=\s*=)/y, 'p'], STR, NUM, [/(?:true|false)\b/y, 'k'], [/[\w.-]+/y, '']] }
  };
  const CLS = { k: 'keyword', s: 'string', n: 'number', c: 'comment', f: 'function', t: 'type', p: 'property', r: 'preproc' };
  // Text to lines of [class, text] runs, line by line, carrying only "inside a block comment".
  function paint(text, id) {
    const L = LANG[id] || LANG.text; let inside = false;
    return text.split('\n').map((s) => {
      const out = []; let i = 0;
      const push = (c, t) => { const l = out[out.length - 1]; if (l && l[0] === c) l[1] += t; else out.push([c, t]); };
      while (i < s.length) {
        if (inside || (L.open && s.startsWith(L.open, i))) { const e = s.indexOf(L.close, i + (inside ? 0 : L.open.length)), end = e < 0 ? s.length : e + L.close.length; push('c', s.slice(i, end)); inside = e < 0; i = end; continue; }
        let hit = null;
        for (const [re, c] of L.rules) { re.lastIndex = i; const m = re.exec(s); if (m && m[0]) { hit = [c, m[0]]; break; } }
        if (!hit) hit = ['', s[i]];
        push(hit[0], hit[1]); i += hit[1].length;
      }
      return out;
    });
  }
  const runs = (line) => line.map(([c, t], i) => h('span', { key: i, className: c ? 's-' + CLS[c] : undefined }, t));
  // What is this text? It needs real evidence before it calls something code.
  function detect(text) {
    const t = text.trim(); if (!t) return 'note';
    if (/^[[{]/.test(t)) { try { JSON.parse(t); return 'json'; } catch (e) { /* not JSON */ } }
    const n = (...res) => res.reduce((a, r) => a + (t.match(r) || []).length, 0);
    const score = {
      rust: n(/\bfn \w+/g, /\blet mut\b/g, /\bimpl\b.*\{/g, /->\s*[\w&<]/g, /\w+!\(/g, /^use [\w:]+/gm), js: n(/\b(?:const|let|var) \w+ =/g, /=>/g, /\bfunction\b.*\(/g, /===/g, /console\.\w+/g, /^import .* from /gm),
      csharp: n(/^using [\w.]+;/gm, /\bnamespace\b/g, /\bpublic (?:static|class|void|async)\b/g, /Console\.\w+\(/g) * 2, python: n(/^\s*def \w+\(.*:\s*$/gm, /^\s*(?:if|for|while|with|class) .*:\s*$/gm, /^(?:import \w+|from \w+ import)/gm, /\bprint\(/g),
      html: n(/<\/\w+>/g, /<!doctype/gi, /<\w+ [\w-]+="/g), css: n(/^[.#:@]?[\w-]+[^{}\n;]*\{\s*$/gm, /^\s*[\w-]+:\s[^;\n]+;\s*$/gm), sql: n(/\bselect\b[\s\S]+?\bfrom\b[\s\S]+?(?:\bwhere\b|;)/gi, /\b(?:insert into|create table|order by|group by)\b/gi) * 2, ini: n(/^\[[\w. -]+\]\s*$/gm, /^[\w.-]+\s*=\s*\S+\s*$/gm)
    };
    const [id, s] = Object.entries(score).sort((a, b) => b[1] - a[1])[0];
    return s >= 2 ? id : 'note';
  }
  const kindOf = (lang) => lang === 'note' ? 'note' : lang === 'text' ? 'text' : 'code';
  const langName = (id) => id === 'note' ? 'Note' : (LANG[id] || LANG.text).name;

  // A paste only adds text at the caret or replaces the selection. Control characters that break text
  // controls are dropped and reported; invisible ones that may matter are kept and reported.
  const HIDDEN = /[\u200b\u2060\ufeff\u00ad\u202a-\u202e\u2066-\u2069]/g;
  function readPaste(raw) {
    let broken = 0;
    const text = raw.replace(/\r\n?|\u2028|\u2029/g, '\n').replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, () => { broken++; return ''; });
    return { text, broken, hidden: (text.match(HIDDEN) || []).length };
  }
  const pasteText = (r) => (r.broken ? 'Removed ' + plural(r.broken, 'broken character') + ' from the paste. ' : '') + (r.hidden ? 'The paste has ' + plural(r.hidden, 'invisible character') + '.' : '');

  // ---------- the editor ----------
  function Editor(p) {
    const own = useState(p.value || ''), value = p.onChange ? p.value || '' : own[0], set = p.onChange || own[1];
    const lang = p.lang || detect(value), lines = useMemo(() => paint(value, lang), [value, lang]), raw = value.split('\n');
    const [cur, setCur] = useState(p.line ? p.line - 1 : 0), ta = useRef(null);
    const where = () => { const t = ta.current; if (!t) return; const l = t.value.slice(0, t.selectionStart).split('\n'); setCur(l.length - 1); if (p.onCaret) p.onCaret({ line: l.length, col: l[l.length - 1].length + 1, selected: t.selectionEnd - t.selectionStart }); };
    const type = (t) => { if (!document.execCommand('insertText', false, t)) { const e = ta.current; e.setRangeText(t, e.selectionStart, e.selectionEnd, 'end'); set(e.value); } };
    const key = (e) => {
      if (e.nativeEvent.isComposing || e.ctrlKey || e.altKey) return;
      if (e.key === 'Tab' && !e.shiftKey) { e.preventDefault(); type('    '); }
      if (e.key === 'Enter') { const pad = /^\s*/.exec(raw[cur] || '')[0]; if (pad) { e.preventDefault(); type('\n' + pad); } }
    };
    const paste = (e) => { e.preventDefault(); const r = readPaste(e.clipboardData.getData('text/plain')); type(r.text); if (p.onPaste) p.onPaste(r); };
    const q = (p.find || '').toLowerCase(); let seen = -1;
    return h('div', { className: 'zk-ed code', style: { height: p.height } },
      h('div', { className: 'zk-gut', 'aria-hidden': true }, raw.map((_, i) => h('span', { key: i, className: cx(i === cur && 'is-cur', p.changed && p.changed.includes(i + 1) && 'is-changed', p.added && p.added.includes(i + 1) && 'is-added') }, p.bookmarks && p.bookmarks.includes(i + 1) && h(Icon, { name: 'bookmark', size: 12 }), i + 1))),
      h('div', { className: 'zk-sheet' },
        h('textarea', { ref: ta, className: 'code', value, wrap: 'off', spellCheck: false, readOnly: p.readOnly, 'aria-label': p.label || 'Editor', onChange: (e) => set(e.target.value), onSelect: where, onKeyDown: key, onPaste: paste }),
        h('div', { className: 'zk-paint', 'aria-hidden': true }, lines.map((l, i) => {
          const s = raw[i], low = s.toLowerCase(), pad = /^ */.exec(s)[0].length, boxes = [];
          if (q) for (let at = low.indexOf(q); at >= 0; at = low.indexOf(q, at + q.length)) { seen++; boxes.push(h('i', { key: at, className: cx('zk-match', seen === (p.at || 0) && 'is-now'), style: { left: at + 'ch', width: q.length + 'ch' } })); }
          (p.carets || []).forEach((c, k) => { if (c[0] === i + 1) boxes.push(h('i', { key: 'c' + k, className: 'zk-caret', style: { left: c[1] - 1 + 'ch' } })); });
          return h('div', { key: i, className: cx(i === cur && 'is-cur') }, pad >= 4 && h('i', { className: 'zk-guide', style: { width: pad + 'ch' } }), boxes, h('span', null, l.length ? runs(l) : '\u200b'));
        }))));
  }
  function DocMap(p) {
    const lines = useMemo(() => paint(p.value || '', p.lang || 'text'), [p.value, p.lang]);
    return h('div', { className: 'zk-map', style: { height: p.height }, role: 'img', 'aria-label': 'Document map' }, h('i', { style: { top: (p.top || 0) * 3, height: Math.min(p.visible || 20, lines.length) * 3 + 4 } }),
      h('svg', { width: 76, height: lines.length * 3, 'aria-hidden': true }, lines.map((l, y) => { let x = 0; return l.map(([c, t], i) => { const a = x; x += t.length; return t.trim() ? h('rect', { key: y + '-' + i, className: 'm-' + (CLS[c] || 'plain'), x: a, y: y * 3, width: t.trimEnd().length, height: 1.6 }) : null; }); })));
  }

  // ---------- notes: Markdown that stays plain text; only the line being edited shows its marks ----------
  const INLINE = /(\*\*[^*]+\*\*|\*[^*\s][^*]*\*|`[^`]+`|==[^=]+==|\[\[[^\]]+\]\]|https?:\/\/\S+|(?:^|(?<=\s))#[\p{L}][\p{L}\w/-]*)/u;
  function inline(s, open) {
    return s.split(INLINE).map((t, i) => {
      if (i % 2 === 0) return t;
      if (t.startsWith('**')) return h('strong', { key: i }, t.slice(2, -2));
      if (t[0] === '`') return h('code', { key: i, className: 'zk-incode' }, t.slice(1, -1));
      if (t.startsWith('==')) return h('mark', { key: i, className: 'zk-mark' }, t.slice(2, -2));
      if (t.startsWith('[[')) { const go = (e) => { e.preventDefault(); e.stopPropagation(); if (open) open(t.slice(2, -2)); }; return h('button', { key: i, type: 'button', className: 'zk-link', onMouseDown: (e) => e.stopPropagation(), onClick: go }, t.slice(2, -2)); }
      if (t[0] === '*') return h('em', { key: i }, t.slice(1, -1));
      return h('span', { key: i, className: t[0] === '#' ? 'zk-hashtag' : 'zk-url' }, t);
    });
  }
  function readNote(text) {
    let fence = null;
    return text.split('\n').map((s) => {
      const f = /^```(\w*)/.exec(s);
      if (f) { const was = fence; fence = fence == null ? ({ rs: 'rust', javascript: 'js', py: 'python' }[f[1]] || f[1] || 'text') : null; return { t: 'fence', s, end: was != null, lang: fence }; }
      if (fence != null) return { t: 'code', s, lang: fence };
      const m = /^(#{1,3}) (.*)/.exec(s); if (m) return { t: 'h' + m[1].length, s, body: m[2] };
      const k = /^(\s*)- \[( |x)\] (.*)/.exec(s); if (k) return { t: 'task', s, body: k[3], done: k[2] === 'x', pad: k[1].length };
      const b = /^(\s*)- (.*)/.exec(s); if (b) return { t: 'item', s, body: b[2], pad: b[1].length };
      const q = /^> (.*)/.exec(s); if (q) return { t: 'quote', s, body: q[1] };
      return { t: 'p', s, body: s };
    });
  }
  const STYLE = { h1: 'note-h1', h2: 'note-h2', h3: 'note-h3' };
  function NotePage(p) {
    const own = useState(p.value || ''), value = p.onChange ? p.value || '' : own[0], set = p.onChange || own[1];
    const [at, setAt] = useState(null), box = useRef(null), rows = useMemo(() => readNote(value), [value]);
    const i = at ? Math.min(at.i, rows.length - 1) : -1;
    useLayoutEffect(() => { const e = box.current; if (!e || !at) return; if (document.activeElement !== e) e.focus({ preventScroll: true }); e.setSelectionRange(at.pos, at.pos); }, [at]);
    useLayoutEffect(() => { const e = box.current; if (e) { e.style.height = 0; e.style.height = Math.max(28, e.scrollHeight) + 'px'; } });
    const put = (k, s) => { const l = value.split('\n'); l.splice(k, 1, ...s); set(l.join('\n')); };
    const change = (e) => {
      const v = e.target.value, parts = v.split('\n');
      if (parts.length === 1) { put(i, parts); return; }
      const before = v.slice(0, e.target.selectionStart).split('\n'), k = before.length - 1; let pos = before[k].length;
      const lead = /^\s*- (?:\[[ x]\] )?/.exec(parts[0]);
      if (lead && parts.length === 2 && k === 1 && pos === 0) {
        if (parts[0] === lead[0] && !parts[1]) { put(i, ['']); setAt({ i, pos: 0 }); return; } // Enter on an empty item ends the list
        const more = lead[0].replace('[x]', '[ ]'); parts[1] = more + parts[1]; pos = more.length;
      }
      put(i, parts); setAt({ i: i + k, pos });
    };
    const key = (e) => {
      if (e.nativeEvent.isComposing) return;
      const t = e.target, a = t.selectionStart, none = a === t.selectionEnd, L = value.split('\n');
      if (e.key === 'Backspace' && none && a === 0 && i > 0) { e.preventDefault(); const n = L[i - 1].length; L.splice(i - 1, 2, L[i - 1] + L[i]); set(L.join('\n')); setAt({ i: i - 1, pos: n }); }
      else if (e.key === 'Delete' && none && a === L[i].length && i < L.length - 1) { e.preventDefault(); L.splice(i, 2, L[i] + L[i + 1]); set(L.join('\n')); setAt({ i, pos: a }); }
      else if (e.key === 'ArrowUp' && i > 0 && !e.shiftKey) { e.preventDefault(); setAt({ i: i - 1, pos: Math.min(a, L[i - 1].length) }); }
      else if (e.key === 'ArrowDown' && i < L.length - 1 && !e.shiftKey) { e.preventDefault(); setAt({ i: i + 1, pos: Math.min(a, L[i + 1].length) }); }
      else if (e.key === 'Escape') t.blur();
    };
    const paste = (e) => { e.preventDefault(); const r = readPaste(e.clipboardData.getData('text/plain')), t = e.target; if (!document.execCommand('insertText', false, r.text)) { t.setRangeText(r.text, t.selectionStart, t.selectionEnd, 'end'); change({ target: t }); } if (p.onPaste) p.onPaste(r); };
    const end = () => setAt({ i: rows.length - 1, pos: rows[rows.length - 1].s.length });
    return h('div', { className: cx('zk-note', 'is-' + (p.paper || 'ruled')), style: { height: p.height } }, h('div', { className: 'zk-note-in note-body', role: 'group', 'aria-label': p.label || 'Note', tabIndex: at ? -1 : 0, onKeyDown: (e) => { if (e.key === 'Enter' && e.target === e.currentTarget) { e.preventDefault(); end(); } }, onMouseDown: (e) => { if (e.target === e.currentTarget) { e.preventDefault(); end(); } } },
      rows.map((r, k) => {
        if (k === i) return h('textarea', { key: 'edit', ref: box, rows: 1, className: cx('zk-raw', STYLE[r.t] || 'note-body', (r.t === 'code' || r.t === 'fence') && 'is-code'), value: r.s, spellCheck: false, 'aria-label': 'Line ' + (k + 1), onChange: change, onKeyDown: key, onPaste: paste, onBlur: () => setAt(null) });
        const a = { key: k, className: cx('zk-ln', 'is-' + r.t, STYLE[r.t], r.done && 'is-done', r.end && 'is-end'), style: r.pad ? { paddingLeft: r.pad * 8 } : undefined, onMouseDown: (e) => { if (e.button) return; e.preventDefault(); setAt({ i: k, pos: r.s.length }); } };
        if (r.t === 'fence') return h('div', a, r.end ? '\u200b' : langName(r.lang));
        if (r.t === 'code') return h('div', a, r.s ? runs(paint(r.s, r.lang)[0]) : '\u200b');
        if (r.t === 'task') return h('div', a, h('button', { type: 'button', role: 'checkbox', 'aria-checked': r.done, 'aria-label': r.body, className: 'zk-check', onMouseDown: (e) => { e.preventDefault(); e.stopPropagation(); }, onClick: () => put(k, [r.s.replace(/\[( |x)\]/, r.done ? '[ ]' : '[x]')]) }, r.done && h(Icon, { name: 'check', size: 12 })), h('span', null, inline(r.body, p.onOpen)));
        if (r.t === 'item') return h('div', a, h('span', { className: 'zk-bullet', 'aria-hidden': true }), h('span', null, inline(r.body, p.onOpen)));
        return h('div', a, r.body ? inline(r.body, p.onOpen) : at || value ? '\u200b' : h('span', { className: 'zk-faint' }, 'Write something down'));
      })));
  }

  // ---------- around the page ----------
  function FindBar(p) {
    const o = p.options || {}, flip = (k) => () => p.onOptions && p.onOptions({ ...o, [k]: !o[k] });
    return h('div', { className: 'zk-find', role: 'search' },
      h('div', { className: 'zk-find-row' }, h('label', { className: 'zk-field' }, h(Icon, { name: 'search', size: 14 }), h('input', { value: p.find || '', placeholder: 'Find', 'aria-label': 'Find', autoFocus: p.autoFocus, onChange: (e) => p.onFind && p.onFind(e.target.value), onKeyDown: (e) => { if (e.key === 'Enter' && p.onStep) p.onStep(e.shiftKey ? -1 : 1); } })),
        p.onOptions && [h(IconButton, { key: 1, text: 'Aa', label: 'Match case', active: !!o.case, onClick: flip('case') }), h(IconButton, { key: 2, text: '"ab"', label: 'Whole word', active: !!o.word, onClick: flip('word') }), h(IconButton, { key: 3, text: '.*', label: 'Regular expression', active: !!o.regex, onClick: flip('regex') })],
        h('span', { className: 'zk-count caption', 'aria-live': 'polite' }, !p.find ? '' : p.count ? (p.at || 0) + 1 + ' of ' + p.count : 'No matches'), h(IconButton, { icon: 'up', label: 'Previous (Shift+F3)', disabled: !p.count, onClick: () => p.onStep && p.onStep(-1) }), h(IconButton, { icon: 'down', label: 'Next (F3)', disabled: !p.count, onClick: () => p.onStep && p.onStep(1) }), h(IconButton, { icon: 'close', label: 'Close (Esc)', onClick: p.onClose })),
      p.replace != null && h('div', { className: 'zk-find-row' }, h('label', { className: 'zk-field' }, h(Icon, { name: 'right', size: 14 }), h('input', { value: p.replace, placeholder: 'Replace with', 'aria-label': 'Replace with', onChange: (e) => p.onReplace && p.onReplace(e.target.value) })), h(Button, { size: 'sm', disabled: !p.count, onClick: p.onReplaceAll }, p.count ? 'Replace ' + p.count : 'Replace all')),
      p.onScope && h(Segmented, { label: 'Search in', value: p.scope || 'file', onChange: p.onScope, options: [{ value: 'file', label: 'This file' }, { value: 'open', label: 'Open tabs' }, { value: 'notes', label: 'All notes' }, { value: 'folder', label: 'Folder' }] }));
  }
  const Notice = (p) => h('div', { className: cx('zk-notice', 'is-' + (p.tone || 'info')), role: 'status' }, h(Icon, { name: p.icon || (p.tone === 'warn' ? 'warn' : 'info') }), h('span', { className: 'body' }, p.children), (p.actions || []).map((a) => h(Button, { key: a.label, size: 'sm', variant: 'ghost', onClick: a.onClick }, a.label)), p.onClose && h(IconButton, { icon: 'close', label: 'Dismiss', size: 14, onClick: p.onClose }));

  const TabStrip = (p) => h('div', { className: 'zk-tabs' }, h('div', { className: 'zk-tabs-in', role: 'tablist', 'aria-label': 'Open files' }, p.tabs.map((t) => h('div', { key: t.id, role: 'presentation', className: cx('zk-tab', 'is-' + kindOf(t.lang), p.value === t.id && 'is-on', t.dirty && 'is-dirty') },
    h('button', { type: 'button', role: 'tab', 'aria-selected': p.value === t.id, title: t.path || t.name, onClick: () => p.onChange && p.onChange(t.id), onAuxClick: (e) => { if (e.button === 1 && p.onClose) p.onClose(t.id); } }, h(Icon, { name: kindOf(t.lang), size: 14 }), h('span', { className: 'zk-clip' }, t.name)),
    t.pinned ? h('span', { className: 'zk-tab-x' }, h(Icon, { name: 'pin', size: 12, label: 'Pinned' })) : h('button', { type: 'button', className: 'zk-tab-x', 'aria-label': 'Close ' + t.name + (t.dirty ? ', kept but not saved to its file' : ''), onClick: () => p.onClose && p.onClose(t.id) }, h(Icon, { name: 'close', size: 12 }))))),
    p.onNew && h(IconButton, { icon: 'plus', label: 'New note (Ctrl+N)', onClick: p.onNew }));

  function Sidebar(p) {
    const [own, setOwn] = useState(p.view || 'notes'), view = p.onView ? p.view : own, [q, setQ] = useState('');
    const notes = (p.notes || []).filter((n) => (n.title + ' ' + n.text).toLowerCase().includes(q.toLowerCase()));
    return h('aside', { className: 'zk-side', style: { height: p.height }, 'aria-label': 'Sidebar' },
      h('div', { className: 'zk-side-head' }, h(Segmented, { label: 'Sidebar shows', value: view, onChange: p.onView || setOwn, options: [{ value: 'notes', icon: 'note', title: 'Notes' }, { value: 'folder', icon: 'folder', title: 'Folder' }, { value: 'outline', icon: 'outline', title: 'Outline' }] })),
      view === 'notes' && h('label', { className: 'zk-field' }, h(Icon, { name: 'search', size: 14 }), h('input', { value: q, placeholder: 'Search notes', 'aria-label': 'Search notes', onChange: (e) => setQ(e.target.value) })),
      h('div', { className: 'zk-side-list' },
        view === 'notes' && (notes.length ? notes.map((n) => h('button', { key: n.id, type: 'button', className: cx('zk-nrow', p.selected === n.id && 'is-on'), 'aria-current': p.selected === n.id || undefined, onClick: () => p.onOpen && p.onOpen(n.id) }, h('span', { className: 'body-strong zk-clip' }, n.title), h('span', { className: 'caption zk-muted' }, n.pinned ? h(Icon, { name: 'pin', size: 12, label: 'Pinned' }) : n.when), h('span', { className: 'caption zk-muted zk-clip zk-wide' }, n.text))) : h('p', { className: 'caption zk-muted' }, 'No note contains “' + q + '”.')),
        view === 'folder' && (p.files || []).map((f, k) => h('button', { key: k, type: 'button', className: cx('zk-frow', f.id && p.selected === f.id && 'is-on'), style: { paddingLeft: 8 + (f.depth || 0) * 16 }, onClick: () => f.id && p.onOpen && p.onOpen(f.id) }, h(Icon, { name: f.dir ? 'folder' : kindOf(f.lang || 'text'), size: 14 }), h('span', { className: 'zk-clip' }, f.name))),
        view === 'outline' && ((p.outline || []).length ? p.outline.map((o, k) => h('button', { key: k, type: 'button', className: 'zk-frow', style: { paddingLeft: 8 + (o.depth || 0) * 14 }, onClick: () => p.onLine && p.onLine(o.line) }, h('span', { className: 'zk-clip' }, o.name), h('span', { className: 'caption zk-muted zk-end' }, o.line))) : h('p', { className: 'caption zk-muted' }, 'No headings or functions in this file.'))));
  }
  function outlineOf(text, lang) {
    const out = [], re = lang === 'note' ? /^(#{1,3}) (.*)/ : /^(\s*)(?:pub |export |async |public |static )*(?:fn|function|def|class|struct|enum|impl|trait|interface)\s+([\w<>]+)/;
    text.split('\n').forEach((s, i) => { const m = re.exec(s); if (m) out.push({ name: m[2], line: i + 1, depth: lang === 'note' ? m[1].length - 1 : Math.floor(m[1].length / 4) }); });
    return out;
  }

  function Palette(p) {
    const [q, setQ] = useState(p.query || ''), [i, setI] = useState(0), cmd = q[0] === '>', s = q.replace(/^>/, '').trim().toLowerCase();
    const list = p.items.filter((x) => (!cmd || x.kind === 'command') && (x.title + ' ' + (x.sub || '')).toLowerCase().includes(s)).slice(0, p.max || 8), n = clamp(i, 0, Math.max(0, list.length - 1));
    const key = (e) => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setI(clamp(n + (e.key === 'ArrowDown' ? 1 : -1), 0, list.length - 1)); } else if (e.key === 'Enter' && list[n]) { e.preventDefault(); if (p.onPick) p.onPick(list[n]); } };
    return h('div', { className: 'zk-pal', role: 'dialog', 'aria-label': 'Go to anything' }, h('input', { className: 'zk-pal-in', value: q, autoFocus: p.autoFocus, placeholder: 'Open a note or file, or type > for commands', 'aria-label': 'Go to anything', onChange: (e) => { setQ(e.target.value); setI(0); }, onKeyDown: key }),
      h('div', { role: 'listbox', 'aria-label': 'Results' }, list.map((x, k) => h('button', { key: x.id, type: 'button', role: 'option', tabIndex: -1, 'aria-selected': k === n, className: cx('zk-pal-row', k === n && 'is-on'), onMouseMove: () => { if (k !== n) setI(k); }, onClick: () => p.onPick && p.onPick(x) }, h(Icon, { name: x.icon || 'note' }), h('span', { className: 'zk-clip' }, x.title, x.sub && h('span', { className: 'caption zk-muted zk-sub' }, x.sub)), x.kbd && h(Kbd, null, x.kbd)))), !list.length && h('p', { className: 'body zk-muted' }, 'Nothing matches “' + s + '”.'));
  }
  function StatusBar(p) {
    const b = (text, label, act) => h('button', { type: 'button', title: label, 'aria-label': label + ': ' + text, onClick: act }, text), code = p.lang !== 'note';
    return h('div', { className: 'zk-status caption' }, h('div', null, b(langName(p.lang) + (p.detected ? ' (detected)' : ''), 'Change language', p.onLang), h('span', null, p.saved || 'Saved')),
      h('div', null, p.overtype && h('span', { className: 'zk-ovr' }, 'Overtype'), b(p.selected ? plural(p.selected, 'character') + ' selected' : code ? 'Ln ' + (p.line || 1) + ', Col ' + (p.col || 1) : plural(p.words || 0, 'word'), code ? 'Go to line' : 'Count'), code && b(p.indent || '4 spaces', 'Change indent'), code && b(p.eol || 'CRLF', 'Change line endings'), b(p.encoding || 'UTF-8', 'Change encoding'), b((p.zoom || 100) + '%', 'Reset zoom')));
  }
  const Menu = (p) => h('div', { className: 'zk-menu', role: 'menu', 'aria-label': p.label }, p.items.map((m, i) => m.sep ? h('hr', { key: i }) : m.head ? h('div', { key: i, className: 'caption zk-menu-head' }, m.head) : h('button', { key: i, type: 'button', role: m.checked == null ? 'menuitem' : 'menuitemcheckbox', 'aria-checked': m.checked, disabled: m.disabled, onClick: m.onClick }, m.checked || m.icon ? h(Icon, { name: m.checked ? 'check' : m.icon }) : h('span'), h('span', null, m.label), m.kbd && h('span', { className: 'code-small' }, m.kbd))));
  const Dialog = (p) => h('div', { className: cx('zk-scrim', p.inline && 'is-inline') }, h('div', { className: 'zk-dialog', role: 'alertdialog', 'aria-label': p.title }, h('h2', { className: 'title' }, p.title), h('div', { className: 'body zk-muted' }, p.children), h('div', { className: 'zk-acts' }, h(Button, { onClick: p.onCancel }, p.cancel || 'Cancel'), h(Button, { variant: p.danger ? 'danger' : 'primary', onClick: p.onConfirm }, p.confirm))));
  function QuickNote(p) {
    const [v, set] = useState(p.value || ''), [top, setTop] = useState(true);
    return h('div', { className: 'zk-quick' }, h('div', { className: 'zk-quick-top' }, h(Logo, { variant: 'kanji', size: 14 }), h('span', { className: 'caption zk-muted' }, 'Quick note'), h(IconButton, { icon: 'pin', label: 'Keep on top', active: top, size: 14, onClick: () => setTop(!top) }), h(IconButton, { icon: 'close', label: 'Close and keep (Esc)', size: 14, onClick: p.onClose })),
      h('textarea', { className: 'note-body', value: v, placeholder: 'Write something down', 'aria-label': 'Quick note', spellCheck: false, onChange: (e) => set(e.target.value) }), h('div', { className: 'zk-quick-foot caption zk-muted' }, h('span', null, v ? 'Saved to Inbox' : 'Goes to Inbox'), h('span', null, 'Esc closes and keeps it')));
  }

  const THEMES = [['sumi', 'Sumi', '墨', 'Blue-black ink'], ['genko', 'Genko', '原', 'Manuscript paper'], ['graphite', 'Graphite', '鉛', 'Quiet, like Windows'], ['contrast', 'High contrast', '明', 'Easiest to read'], ['matcha', 'Matcha', '茶', 'Dark tea green'], ['sakura', 'Sakura', '桜', 'Blossom in daylight'], ['netrunner', 'Netrunner', '電', 'Neon after midnight'], ['phosphor', 'Phosphor', '緑', 'A green terminal']].map(([id, name, kanji, line]) => ({ id, name, kanji, line }));
  const ThemePicker = (p) => h('div', { className: 'zk-themes', role: 'radiogroup', 'aria-label': 'Theme' }, THEMES.map((t) => h('button', { key: t.id, type: 'button', role: 'radio', 'aria-checked': p.value === t.id, 'data-theme': t.id, className: cx('zk-theme', p.value === t.id && 'is-on'), onClick: () => p.onChange && p.onChange(t.id) },
    h('span', { className: 'zk-theme-page' }, h('span', { className: 'note-h3' }, t.name), h('span', { className: 'zk-theme-kanji', 'aria-hidden': true }, t.kanji), h('span', { className: 'code-small' }, runs([['k', 'let '], ['', 'idea = '], ['s', '"tea"'], ['', ';']]))), h('span', { className: 'zk-theme-line caption zk-muted' }, t.line))));

  // ---------- updates ----------
  const NEWS = ['Column editing with Alt+drag', 'Faster search in all notes', 'Darker comments in Sakura'];
  // Progress as squares of manuscript paper, filled one by one.
  const Cells = (p) => { const n = p.count || 20, v = clamp(p.value || 0, 0, 1); return h('div', { className: 'zk-cells', role: 'progressbar', 'aria-label': p.label || 'Progress', 'aria-valuemin': 0, 'aria-valuemax': 100, 'aria-valuenow': Math.round(v * 100) }, Array.from({ length: n }, (_, i) => h('i', { key: i, className: cx(i < Math.round(v * n) && 'is-on') }))); };
  function Updates(p) {
    const [st, set] = useState(p.state || 'newest'), [pr, setPr] = useState(p.progress || 0), [auto, setAuto] = useState(true), [start, setStart] = useState(true);
    useEffect(() => {
      if (p.frozen) return undefined;
      if (st === 'checking') { const t = setTimeout(() => set('found'), 1100); return () => clearTimeout(t); }
      if (st === 'loading') { const t = setInterval(() => setPr((v) => Math.min(1, v + 0.05)), 70); return () => clearInterval(t); }
      return undefined;
    }, [st]);
    useEffect(() => { if (st === 'loading' && pr >= 1 && !p.frozen) set('ready'); }, [pr, st]);
    const T = { newest: ['Zakki 1.0.0 is the newest version', 'Last checked today at 09:12'], checking: ['Looking for a newer version', 'Asking GitHub'], found: ['Zakki 1.1.0 is out', 'This is 1.0.0. The download is 3 MB.'], loading: ['Getting Zakki 1.1.0', Math.round(pr * 100) + '% of 3 MB'], ready: ['Zakki 1.1.0 is ready', 'Every tab comes back after the restart, saved or not.'], failed: ['Could not reach GitHub', 'Zakki tries again the next time it starts.'] }[st];
    return h('section', { className: 'zk-upd', 'aria-label': 'Updates' },
      h('div', { className: 'zk-upd-card' }, h(Tile, { size: 40 }), h('div', { className: 'zk-set-text', 'aria-live': 'polite' }, h('span', { className: 'title' }, T[0]), h('span', { className: 'caption zk-muted' }, T[1])),
        st === 'found' ? h(Button, { variant: 'primary', icon: 'update', onClick: () => { setPr(0); set('loading'); } }, 'Update now') : st === 'ready' ? h(Button, { variant: 'primary', icon: 'refresh', onClick: p.onRestart }, 'Restart Zakki') : h(Button, { icon: 'refresh', disabled: st === 'checking' || st === 'loading', onClick: () => set('checking') }, 'Check for updates'),
        st === 'loading' && h(Cells, { value: pr, count: 28, label: 'Download' }), (st === 'found' || st === 'ready') && h('ul', { className: 'body' }, NEWS.map((n) => h('li', { key: n }, n)))),
      h(Toggle, { label: 'Check every time Zakki starts', description: 'After the window is open, so it never slows the start. While open, it looks twice a day.', checked: start, onChange: (v) => { setStart(v); if (!v) setAuto(false); } }),
      h(Toggle, { label: 'Install updates by itself', description: 'Downloads in the background and installs when Zakki closes.', checked: auto, disabled: !start, onChange: setAuto }));
  }
  const UpdateOffer = (p) => h('div', { className: 'zk-offer', role: 'dialog', 'aria-label': 'Update available' }, h(Tile, { size: 36 }), h('div', { className: 'zk-set-text' }, h('span', { className: 'title' }, 'Zakki ' + (p.version || '1.1.0') + ' is out'), h('span', { className: 'caption zk-muted' }, 'Later installs it when Zakki closes.')), h('ul', { className: 'body' }, (p.news || NEWS).map((n) => h('li', { key: n }, n))), h('div', { className: 'zk-acts' }, h(Button, { onClick: p.onLater }, 'Later'), h(Button, { variant: 'primary', icon: 'update', onClick: p.onUpdate }, 'Update now')));

  function Settings(p) {
    const [tab, setTab] = useState(p.tab || 'look'), [th, setTh] = useState('sumi'), [s, set] = useState({ paper: 'ruled', over: false, tidy: true, tabs: true, np: false, quick: true });
    const tg = (k, label, description) => h(Toggle, { key: k, label, description, checked: s[k], onChange: (v) => set({ ...s, [k]: v }) });
    return h('div', { className: 'zk-settings' }, h('nav', { 'aria-label': 'Settings' }, [['look', 'Appearance', 'palette'], ['typing', 'Typing', 'text'], ['windows', 'Windows', 'max'], ['updates', 'Updates', 'update']].map(([id, name, icon]) => h('button', { key: id, type: 'button', className: cx('zk-frow', tab === id && 'is-on'), 'aria-current': tab === id || undefined, onClick: () => setTab(id) }, h(Icon, { name: icon }), name))),
      h('div', { className: 'zk-settings-page' }, tab === 'look' && [h(ThemePicker, { key: 1, value: p.theme || th, onChange: p.onTheme || setTh }), h('div', { key: 2, className: 'zk-set' }, h('span', { className: 'body' }, 'Note paper'), h(Segmented, { label: 'Note paper', value: p.paper || s.paper, onChange: p.onPaper || ((v) => set({ ...s, paper: v })), options: [{ value: 'plain', label: 'Plain' }, { value: 'ruled', label: 'Ruled' }, { value: 'grid', label: 'Grid' }] }))],
        tab === 'typing' && [tg('over', 'Insert key turns on overtype', 'Off: typing always moves text along and never replaces it.'), tg('tidy', 'Remove broken characters when pasting', 'The kind that cannot be shown and upset other editors. A notice says how many.')],
        tab === 'windows' && [tg('np', 'Replace Notepad', 'Typing notepad, and apps that call for it, open Zakki. Asks for administrator once.'), tg('quick', 'Quick note with Ctrl+Alt+N', 'Opens a small note over any app.'), tg('tabs', 'Bring back every tab', 'Also the ones never saved to a file.')], tab === 'updates' && h(Updates, { state: p.updateState, onRestart: p.onRestart })));
  }

  // ---------- setup: a sheet of manuscript paper; the pencil writes 雑記 while files are copied ----------
  function Stage({ p, phase }) {
    const a = useRef(null), b = useRef(null), pen = useRef(null), done = phase === 'done';
    const one = clamp(p * 2, 0, 1), two = clamp(p * 2 - 1, 0, 1);
    useLayoutEffect(() => {
      let x = 200, y = 150;
      if (phase === 'work') { const second = p > 0.5, e = second ? b.current : a.current, q = e.getPointAtLength(e.getTotalLength() * (second ? two : one)); x = 82 + q.x; y = (second ? 168 : 48) + q.y; }
      pen.current.style.transform = 'translate(' + x + 'px,' + y + 'px)';
    }, [p, phase]);
    const small = [];
    [20, 46, 196, 222].forEach((x, c) => { for (let r = 0; r < 11; r++) small.push(h('rect', { key: c + '-' + r, className: cx('zk-sq', (3 - c) * 11 + r < Math.round(p * 44) && 'is-on', (c * 7 + r * 5) % 9 === 0 && 'is-blue'), x, y: 34 + r * 23, width: 20, height: 20, rx: 1, style: { animationDelay: (3 - c) * 60 + r * 24 + 'ms' } })); });
    return h('svg', { className: cx('zk-stage', 'is-' + phase), viewBox: '0 0 264 320', role: 'img', 'aria-label': '雑記, written on manuscript paper' },
      h('g', { className: 'zk-st-sheet' }, h('rect', { className: 'zk-st-paper', x: 10, y: 20, width: 244, height: 280, rx: 3 }), small,
        h('rect', { className: 'zk-st-cell', x: 78, y: 44, width: 108, height: 108 }), h('rect', { className: 'zk-st-cell', x: 78, y: 164, width: 108, height: 108 }), h('path', { className: 'zk-st-cross', d: 'M132 44v108M78 98h108M132 164v108M78 218h108' }),
        [[G.zatsu, a, 48, one], [G.ki, b, 168, two]].map(([d, ref, y, v], i) => h('g', { key: i, transform: 'translate(82 ' + y + ')' }, h('path', { className: 'zk-st-fill', d, style: { opacity: v >= 1 ? 1 : 0 } }), h('path', { ref, className: 'zk-st-line', d, pathLength: 1, style: { strokeDashoffset: 1 - v, opacity: v > 0 ? 1 : 0 } })))),
      done && h('g', { className: 'zk-st-seal' }, h('g', { transform: 'translate(188 246) scale(0.71875)' }, Notebook())), done && h('rect', { className: 'zk-st-ring', x: 188, y: 246, width: 46, height: 46, rx: 10 }),
      done && Array.from({ length: 12 }, (_, i) => h('circle', { key: i, className: 'zk-st-speck', cx: 211, cy: 269, r: 1.2 + (i % 3) * 0.8, style: { '--dx': Math.cos(i * 0.52) * (36 + (i % 4) * 11) + 'px', '--dy': Math.sin(i * 0.52) * (32 + (i % 3) * 13) + 'px' } })),
      h('g', { ref: pen, className: 'zk-st-pen' }, h('g', { className: 'zk-st-sway' }, h('g', { transform: 'rotate(38)' }, h('path', { className: 'p-red', d: 'M0 0l-2-6h4z' }), h('path', { className: 'p-wood', d: 'M-2-6l-3.5-11h11L2-6z' }), h('rect', { className: 'p-red', x: -5.5, y: -66, width: 11, height: 49 }), h('rect', { className: 'p-blue', x: -5.5, y: -100, width: 11, height: 34 }), h('path', { className: 'p-wood', d: 'M-5.5-100h11L2-111h-4z' }), h('path', { className: 'p-blue', d: 'M-2-111h4l-2-6z' })))));
  }
  const STEPS = { install: ['Copying Zakki', 'Adding it to the Start menu', 'Setting up file types', 'Putting the seal on it'], update: ['Keeping every tab', 'Copying the new version', 'Opening it again'], uninstall: ['Giving back file types', 'Removing shortcuts', 'Removing Zakki'] };
  function Installer(p) {
    const mode = p.mode || 'install', [step, setStep] = useState(p.step || (mode === 'update' ? 'work' : 'hello')), [v, setV] = useState(p.progress || 0), [o, setO] = useState({ desk: true, np: false });
    useEffect(() => {
      if (step !== 'work' || p.frozen) return undefined;
      const len = p.duration || (mode === 'install' ? 4200 : 2600), t0 = performance.now(); let raf = 0, wait = 0;
      const tick = (t) => { const x = clamp((t - t0) / len, 0, 1); setV(x); if (x < 1) raf = requestAnimationFrame(tick); else wait = setTimeout(() => setStep('done'), 260); };
      raf = requestAnimationFrame(tick); return () => { cancelAnimationFrame(raf); clearTimeout(wait); };
    }, [step]);
    const gone = mode === 'uninstall', steps = STEPS[mode], now = Math.min(steps.length - 1, Math.floor(v * steps.length)), f = step === 'hello' ? 0 : step === 'done' ? 1 : v;
    const title = { hello: gone ? 'Remove Zakki?' : '雑記 Zakki', work: { install: 'Installing', update: 'Updating to 1.1.0', uninstall: 'Removing' }[mode], done: { install: 'Ready to write', update: 'Zakki is up to date', uninstall: 'Zakki is removed' }[mode] }[step];
    const say = { hello: gone ? 'The notes in Documents\\Zakki stay where they are.' : 'One light editor for notes, text and code.', done: { install: 'Press Ctrl+Alt+N in any app to write something down.', update: 'Every tab is back where it was.', uninstall: 'The notes are still in Documents\\Zakki.' }[mode] }[step];
    return h('div', { className: 'zk-setup' }, h('div', { className: 'zk-setup-stage' }, h(Stage, { p: gone ? 1 - f : f, phase: gone && step !== 'work' ? 'bye' : step })),
      h('div', { className: 'zk-setup-side', key: step }, h('h2', { className: 'display' }, title), say && h('p', { className: 'body zk-muted' }, say),
        step === 'hello' && !gone && h('div', { className: 'zk-setup-opts' }, h(Toggle, { label: 'Desktop shortcut', checked: o.desk, onChange: (x) => setO({ ...o, desk: x }) }), h(Toggle, { label: 'Replace Notepad', description: 'Asks for administrator once. Can be undone in Settings.', checked: o.np, onChange: (x) => setO({ ...o, np: x }) })),
        step === 'work' && h('ol', { className: 'zk-setup-steps body' }, steps.map((s, i) => h('li', { key: s, className: cx(i < now && 'is-done', i === now && 'is-now') }, h('span', null, i < now && h(Icon, { name: 'check', size: 12 })), s))),
        step === 'work' ? h(Cells, { value: v, count: 24, label: title }) : h('div', { className: 'zk-acts' }, step === 'hello' && h(Button, { onClick: p.onClose }, 'Cancel'), step === 'hello' ? h(Button, { variant: gone ? 'danger' : 'primary', onClick: () => { setV(0); setStep('work'); } }, gone ? 'Remove' : 'Install') : h(Button, { variant: 'primary', onClick: p.onClose }, gone ? 'Close' : 'Open Zakki'))));
  }

  // ---------- the whole window, with invented files ----------
  const DOCS = {
    weekend: { name: 'Weekend', lang: 'note', text: '# Weekend\n\nRain on Saturday, so ==the desk gets sorted==. Walk to the river on Sunday if it clears.\n\n- [x] Order the keyboard switches\n- [ ] Ask Aya about the lamp\n- [ ] Back up the old laptop, see [[Laptop]]\n\n## Ideas\n\nA timer that only counts time spent *away* from the screen. #ideas\n\n```rust\nlet away = now - last_key;\nif away > 300 { pause(); }\n```\n' },
    main: { name: 'timer.rs', lang: 'rust', path: 'C:\\code\\away\\src\\timer.rs', text: 'use std::time::{Duration, Instant};\n\n/// Counts only the time spent away from the keys.\npub struct Timer {\n    last_key: Instant,\n    away: Duration,\n}\n\nimpl Timer {\n    pub fn new() -> Self {\n        Timer { last_key: Instant::now(), away: Duration::ZERO }\n    }\n\n    // Short pauses are thinking, not a break.\n    pub fn key(&mut self) {\n        let gap = self.last_key.elapsed();\n        if gap > Duration::from_secs(300) {\n            self.away += gap;\n            println!("away for {} min", gap.as_secs() / 60);\n        }\n        self.last_key = Instant::now();\n    }\n}\n' },
    laptop: { name: 'Laptop', lang: 'note', text: '# Laptop\n\n- [ ] Photos from 2019\n- [ ] Browser bookmarks\n- [x] Find the charger\n\nLinked from [[Weekend]].' },
    config: { name: 'settings.json', lang: 'json', path: 'C:\\code\\away\\settings.json', text: '{\n    "pause_after": 300,\n    "sound": "bell",\n    "show_tray": true\n}' }
  };
  function App(p) {
    const [docs, setDocs] = useState(DOCS), [open, setOpen] = useState(p.tabs || ['weekend', 'main', 'config']), [cur, setCur] = useState(p.open || 'weekend'), [side, setSide] = useState(p.sidebar !== false), [view, setView] = useState('notes'), [map, setMap] = useState(p.map !== false);
    const [pop, setPop] = useState(p.pop || null), [find, setFind] = useState(p.find || ''), [rep, setRep] = useState(''), [at, setAt] = useState(0), [caret, setCaret] = useState({ line: 1, col: 1 }), [note, setNote] = useState(null), [offer, setOffer] = useState(!!p.offer), [waiting, setWaiting] = useState(false), [theme, setTheme] = useState(p.theme), [paper, setPaper] = useState(p.paper || 'ruled'), fresh = useRef(1);
    const d = docs[cur], isNote = d.lang === 'note', hits = find && !isNote ? d.text.toLowerCase().split(find.toLowerCase()).length - 1 : 0;
    const patch = (id, x) => setDocs((all) => ({ ...all, [id]: { ...all[id], ...x } }));
    const write = (text, did) => {
      const g = d.auto && isNote && text.includes('\n') ? detect(text) : d.lang;
      patch(cur, { text, lang: g, detected: d.detected || g !== d.lang, dirty: !!d.path });
      if (g !== d.lang) setNote({ text: 'This looks like ' + langName(g) + ', so it is coloured as code.', actions: [{ label: 'Keep as a note', onClick: () => { patch(cur, { lang: 'note', auto: false, detected: false }); setNote(null); } }] });
      else if (did) setNote({ text: did, actions: [{ label: 'Undo', onClick: () => { patch(cur, d); setNote(null); } }] });
    };
    const go = (id) => { if (!docs[id]) return; if (!open.includes(id)) setOpen([...open, id]); setCur(id); setPop(null); setAt(0); setNote(null); };
    const add = () => { const id = 'new' + fresh.current, name = 'Note ' + fresh.current++; patch(id, { name, lang: 'note', text: '', auto: true }); setOpen([...open, id]); setCur(id); setPop(null); setNote(null); };
    const shut = (id) => { const l = open.filter((x) => x !== id); if (!l.length) return; setOpen(l); if (id === cur) setCur(l[0]); };
    const L = d.text.split('\n'), json = () => { try { write(JSON.stringify(JSON.parse(d.text), null, 4), 'JSON formatted.'); } catch (e) { setNote({ tone: 'warn', text: 'This is not valid JSON, so nothing was changed.' }); } };
    const CMDS = [['sort', 'Sort lines A to Z', 'sort', () => write([...L].sort((x, y) => x.localeCompare(y)).join('\n'), plural(L.length, 'line') + ' sorted.')], ['dedupe', 'Remove duplicate lines', 'dedupe', () => { const u = L.filter((s, i) => !s.trim() || L.indexOf(s) === i); write(u.join('\n'), plural(L.length - u.length, 'line') + ' removed.'); }], ['trim', 'Trim spaces at line ends', 'trim', () => write(L.map((s) => s.trimEnd()).join('\n'), 'Line ends trimmed.')], ['json', 'Format JSON', 'braces', json], ['new', 'New note', 'plus', add, 'Ctrl+N'], ['set', 'Settings', 'settings', () => setPop('settings'), 'Ctrl+,']].map(([id, title, icon, run, kbd]) => ({ id: '>' + id, title, icon, run, kbd, kind: 'command' }));
    const pick = (x) => { setPop(null); if (x.run) x.run(); else go(x.id); };
    const key = (e) => {
      const k = e.key.toLowerCase(), c = e.ctrlKey || e.metaKey, take = (f) => { e.preventDefault(); f(); };
      if (c && k === 'p') take(() => setPop(e.shiftKey ? 'commands' : 'palette')); else if (c && (k === 'f' || k === 'h')) take(() => setPop('find')); else if (c && k === 'b') take(() => setSide(!side)); else if (c && k === ',') take(() => setPop('settings'));
      else if (k === 'f3' && hits) take(() => setAt((at + (e.shiftKey ? -1 : 1) + hits) % hits)); else if (k === 'escape' && pop) { setPop(null); setFind(''); }
    };
    const pasted = (r) => { if (r.broken || r.hidden) setNote({ tone: 'warn', icon: 'paste', text: pasteText(r), actions: r.hidden ? [{ label: 'Remove invisible', onClick: () => { setDocs((x) => ({ ...x, [cur]: { ...x[cur], text: x[cur].text.replace(HIDDEN, '') } })); setNote(null); } }] : [] }); };
    const notes = Object.entries(docs).filter(([, x]) => x.lang === 'note').map(([id, x], i) => ({ id, title: x.name, text: x.text.replace(/^#.*\n+/, '').replace(/- \[[ x]\] |[=*`>#[\]]/g, '').split('\n')[0] || 'Empty', when: ['09:12', 'Friday'][i] || 'Now' }));
    const files = [{ name: 'away', dir: true }, { name: 'src', dir: true, depth: 1 }, { id: 'main', name: 'timer.rs', lang: 'rust', depth: 2 }, { id: 'config', name: 'settings.json', lang: 'json', depth: 1 }];
    return h('div', { className: 'zk-root zk-win', 'data-theme': theme, style: { height: p.height || 600 }, onKeyDown: key },
      h('header', { className: 'zk-top' }, h(Logo, { variant: 'kanji', size: 17 }), h(IconButton, { icon: 'sidebar', label: 'Sidebar (Ctrl+B)', active: side, onClick: () => setSide(!side) }), h(TabStrip, { tabs: open.map((id) => ({ id, ...docs[id] })), value: cur, onChange: go, onClose: shut, onNew: add }),
        h('div', { className: 'zk-top-end' }, h(IconButton, { icon: 'search', label: 'Go to anything (Ctrl+P)', onClick: () => setPop(pop === 'palette' ? null : 'palette') }), h(IconButton, { icon: 'menu', label: 'Menu', onClick: () => setPop(pop === 'menu' ? null : 'menu') }), h(IconButton, { icon: 'settings', label: waiting ? 'Settings, update ready' : 'Settings (Ctrl+,)', dot: waiting, onClick: () => setPop(pop === 'settings' ? null : 'settings') })), h('div', { className: 'zk-cap', 'aria-hidden': true }, ['min', 'max', 'close'].map((n) => h('span', { key: n }, h(Icon, { name: n, size: 14 }))))),
      h('div', { className: 'zk-body' }, side && h(Sidebar, { view, onView: setView, notes, files, outline: outlineOf(d.text, d.lang), selected: cur, onOpen: go }),
        h('main', { className: 'zk-main' }, note && h(Notice, { tone: note.tone, icon: note.icon, actions: note.actions, onClose: () => setNote(null) }, note.text),
          h('div', { className: 'zk-pane' }, isNote ? h(NotePage, { key: cur, value: d.text, paper, onChange: (t) => write(t), onPaste: pasted, onOpen: (t) => { const f = Object.entries(docs).find(([, x]) => x.name === t); if (f) go(f[0]); } }) : h(Editor, { key: cur, value: d.text, lang: d.lang, label: d.name, changed: cur === 'main' ? [16] : [], added: cur === 'main' ? [18, 19] : [], find, at, onChange: (t) => write(t), onCaret: setCaret, onPaste: pasted }), !isNote && map && h(DocMap, { value: d.text, lang: d.lang, visible: 22 })),
          pop === 'find' && h('div', { className: 'zk-findat' }, h(FindBar, { autoFocus: !p.pop, find, onFind: (v) => { setFind(v); setAt(0); }, replace: rep, onReplace: setRep, count: hits, at, onStep: (n) => hits && setAt((at + n + hits) % hits), onClose: () => { setPop(null); setFind(''); }, onReplaceAll: () => write(d.text.replace(new RegExp(find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi'), () => rep), plural(hits, 'match', 'matches') + ' replaced.') })))),
      h(StatusBar, { lang: d.lang, detected: d.detected, saved: d.dirty ? 'Kept, not saved to its file' : 'Saved', words: (d.text.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) || []).length, line: caret.line, col: caret.col, selected: isNote ? 0 : caret.selected }),
      (pop === 'palette' || pop === 'commands') && h('div', { className: 'zk-float' }, h(Palette, { key: pop, autoFocus: !p.pop, query: pop === 'commands' ? '>' : '', onPick: pick, items: [...Object.entries(docs).map(([id, x]) => ({ id, title: x.name, sub: x.path || 'Note', icon: kindOf(x.lang) })), ...CMDS] })),
      pop === 'menu' && h('div', { className: 'zk-drop' }, h(Menu, { label: 'Menu', items: [{ head: 'Lines' }, ...CMDS.slice(0, 4).map((c) => ({ label: c.title, icon: c.icon, onClick: () => pick(c) })), { sep: true }, { label: 'Find and replace', icon: 'search', kbd: 'Ctrl+F', onClick: () => setPop('find') }, { label: 'Document map', checked: map, onClick: () => { setMap(!map); setPop(null); } }, { label: 'All commands', icon: 'right', kbd: 'Ctrl+Shift+P', onClick: () => setPop('commands') }] })),
      pop === 'settings' && h('div', { className: 'zk-over' }, h('div', { className: 'zk-over-top' }, h('h2', { className: 'title' }, 'Settings'), h(IconButton, { icon: 'close', label: 'Close settings (Esc)', onClick: () => setPop(null) })), h(Settings, { tab: p.settings || (waiting ? 'updates' : 'look'), theme: theme || document.documentElement.getAttribute('data-theme') || 'sumi', onTheme: setTheme, paper, onPaper: setPaper, updateState: waiting ? 'found' : 'newest', onRestart: () => { setPop(null); setWaiting(false); } })),
      offer && h('div', { className: 'zk-corner' }, h(UpdateOffer, { onLater: () => { setOffer(false); setWaiting(true); }, onUpdate: () => { setOffer(false); setWaiting(true); setPop('settings'); } })));
  }

  window.Zakki = { Logo, Icon, Button, IconButton, Toggle, Segmented, Kbd, Editor, NotePage, DocMap, FindBar, Notice, TabStrip, Sidebar, Palette, StatusBar, Menu, Dialog, QuickNote, ThemePicker, Updates, UpdateOffer, Settings, Installer, App, Cells, icons: Object.keys(ICONS), themes: THEMES, demo: DOCS, detect, readPaste, outlineOf };
})();
