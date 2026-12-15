# Motion

Saihai is a tool people open in a hurry, often because something is already slow. Motion confirms and never delays. The window appears complete; nothing fades in on open.

## Timings

| What | How long | Curve |
|---|---|---|
| Hover, press | 80 ms | linear |
| Switch thumb, Deep switch | 120 ms | `cubic-bezier(.2, .8, .2, 1)` |
| Heat cell changing step | 300 ms | linear |
| Meter fill, core tile | 400 ms | linear |
| Inspector opening | none: the window is simply wider | none |
| Row flash (Deep) | holds 1 s, fades 300 ms | linear |
| Menu, tooltip | appear at once; leave in 80 ms | linear |
| Installer lines | 260 ms each, 12px from the right, 45 ms apart | ease-out cubic |
| Installer finish | baton flourish 420 ms, the app icon lands in 260 ms, rings and sparks fade in about 1 s | ease-out cubic |

## Rules

- **Graphs step, they do not ease.** A new sample moves the trace one column. Easing between samples would draw data that was never measured.
- **Rows never slide.** When a sort changes the order, rows are redrawn in place. While the pointer is over the table the order is held, so a row never moves out from under a click.
- **Numbers change without animation.** No counting up, no flashing digits.
- **Nothing loops in Saihai itself.** Only the installer is a show: its grid, graph and sparks drift, and the baton sways while work runs. It draws at full rate only while something is happening.
- **Opening is not animated.** First paint is the finished window.
- **Reduced motion** (the Windows setting) removes every transition and all of the installer's movement; state changes still happen at once.
- **The fun themes add glow, not movement.** No scan-line scrolling, no flicker, no pulsing.
