The Saihai mark as files, for places that cannot run the `Logo` component.

- `saihai-mark-dark.svg`: for dark grounds. Stick `#f2ecdf` (Jin `ink`), tassel `#e6c15a` (Jin `accent`).
- `saihai-mark-light.svg`: for light grounds. Stick `#1f1b16` (Washi `ink`), tassel `#2f4a8a` (Washi `accent`).
- `saihai-icon.svg`: the app icon, the Live monitor: a gold screen with a live graph on a dark tile. `saihai-icon-small.svg` is the same for 24 px and below. `saihai.ico`, `docs/icon.png`, the setup window and the tray all show it; `design/tools/icon.py` packs `saihai.ico` from it.
- `saihai-app-icon.svg`: an early app icon from the mark. Not used anywhere.

Inside the app use the `Logo` component, which follows the theme. Keep clear space of one bar-width around the mark and never redraw the bar lengths.
