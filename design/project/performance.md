# Performance

Being light is the product. These are budgets the design is drawn to fit; a screen that cannot meet them is redesigned, not excused.

## Budgets

| Measure | Budget |
|---|---|
| Key press to a complete first frame, cold | 150 ms |
| Key press to first frame when already running | 50 ms |
| CPU at rest, Standard, 1 s updates, 300 processes | under 1% of one core |
| CPU at rest, Deep with the inspector open | under 1.5% of one core |
| CPU when minimized | 0 (collection stops) |
| Memory, Standard | 25 MB |
| Memory, Deep | 60 MB |
| Installed size | 5 MB |
| Longest frame while scrolling 2,000 rows | 8 ms |

Windows' own process query sets the floor for CPU at rest: it walks every thread on the PC. On a PC with 570 processes and 13,500 threads it takes 10 ms of each update, and the rest of Saihai takes about 4.

## What the design does to meet them

- **No GPU.** Starting a graphics device took about 200 ms in tests; drawing the window in memory and copying it takes about 2. So a theme may use flat colour, lines and text, and nothing that needs a shader.
- **Paint first, take focus second.** Focus loads the text input service, which takes about 40 ms.
- **First paint needs no data it does not have.** The window draws its chrome and the last known column layout at once, then fills rows from the first sample. No splash, no skeletons.
- **Fixed heights everywhere** (`row-h`, `header-h`, the chrome sizes), so every list draws only the rows on screen and nothing reflows when a number changes.
- **Collect only what is on screen.** A hidden column, a closed tree, a tab that is not showing and a page that is not open cost nothing. Deep collects nothing until it is on. The one exception is the Performance graphs' last minute, kept on its own thread for under 2 ms of each update, so the page opens with its graphs filled.
- **One clock.** Table, graphs, cards and status bar update on the same tick (0.5, 1, 2 or 5 s; default 1 s). Nothing has a timer of its own.
- **No continuous animation,** so an idle window draws nothing between ticks.
- **One typeface pair and one icon set,** drawn by the app; no web view, no image assets at run time.
- **Themes are tables of colours,** switched by swapping the table. A theme never adds layers, blurs or images.
- **No background service and no resident process are required.** The tray meter is optional and off by default.

## The status bar promise

The right end of the status bar always shows Saihai's own CPU and memory. Do not hide it, round it down or exclude any of Saihai's work from it.
