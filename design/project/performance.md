# Performance

These are targets the app is built to meet. They are goals, not measurements.

| Measure | Target |
|---|---|
| Double-click to a page that can be typed in | 100 ms |
| Quick note on screen after its keys | 50 ms |
| Key press to the letter on screen | under 10 ms |
| Memory with ten small tabs | 30 MB |
| A 1 GB log, opened and scrolling | 1 s |
| CPU with nothing happening | 0 |
| Installed size | 6 MB |

## How the design helps

- **Native Rust, no web view.** It follows Saihai and draws its own window without a graphics device. Text goes through Windows' own DirectWrite, for sharp letters, Japanese and emoji.
- **Fixed row and line heights,** so only what is on screen is drawn.
- **Colouring starts with the visible lines** and goes on in the background. Typing never waits for it.
- **Big files are read in pieces.** Over 200 MB, the document map and folding switch off and a notice says so.
- **Themes are tables of colours.** No images, blurs or layers.
- **Nothing runs at start that can wait:** the update check, the note index and the sidebar come after the first frame.
- **The quick note needs a small resident helper,** under 3 MB. Switch the quick note off and nothing stays running.
