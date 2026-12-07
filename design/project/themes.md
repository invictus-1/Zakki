# Themes

Eight themes share one token set. A theme changes colours, corners and the face of note headings. It never changes layout, sizes, wording or what a token means.

| Theme | Idea | Red end | Blue end | Headings | Corners |
|---|---|---|---|---|---|
| **Sumi** 墨 (dark default) | Blue-black ink at night | vermilion | sky | pencil | soft |
| **Genko** 原稿 (light default) | Green-ruled manuscript paper by a window | vermilion | Prussian blue | pencil | soft |
| **Graphite** 鉛 | Neutral, like part of Windows | teal | blue | sans | soft |
| **High contrast** 明 | Every text pair at 7:1, 2px edges | yellow | cyan | sans | soft |
| **Matcha** 抹茶 | Dark tea green and warm wood | leaf green | pale blue | pencil | soft |
| **Sakura** 桜 | Blossom in daylight | deep rose | blue | pencil | round |
| **Netrunner** 電 | Neon after midnight | signal yellow | cyan | Chakra Petch, capitals, glow | square |
| **Phosphor** 緑 | A green terminal, all in mono | green | aqua | VT323, glow | square |

Graphite, High contrast, Matcha, Sakura, Netrunner and Phosphor use Saihai's grounds, ink and accents, so a theme looks the same across the suite.

## Rules

- **Roles stay put.** `accent` is the caret and code even when it is yellow; `second` is notes and links.
- Read corners, heading face and glow from the `--zk-…` variables in `bundle.css`.
- Glow belongs to note headings only. Text in the editor never glows.
- At first run Zakki follows Windows: light gives Genko, dark gives Sumi, a contrast theme gives High contrast. After that the choice stays, unless “Go along with light and dark in Windows” is on.
- A person can make a theme of their own from 15 colours. `src/theme.rs` works out the others, so that words stay readable.
- A new theme must pass `design/tools/gen-tokens.mjs`.
