# 采配 Saihai

A fast, light task manager for Windows 11, made to take the place of the built-in one.

**Early build.** The process list, Deep mode and the themes work. It does not replace Task Manager yet, and there is no installer yet.

![The process list with the Deep inspector open, showing invented processes](docs/deep.png)

## What works now

- **The process list:** apps, background and Windows processes, grouped like Task Manager, with CPU, memory and I/O.
- **Deep mode (Ctrl+D):** the same list, with an inspector beside it. It says who started a process, who it runs as and who signed it, and lists its threads, modules, handles and connections.
- **Eight themes,** from the status bar or Ctrl+T.

## Keys

| Keys | Action |
|---|---|
| Type | Filter the list |
| Esc | Clear the filter |
| Space | Pause or resume |
| Arrows, Page Up/Down, Home, End | Move; Right and Left open and close a row |
| Del | End task |
| Shift+Del | End the whole tree |
| Ctrl+D | Deep mode |
| Ctrl+1 to Ctrl+5 | Inspector tabs |
| Ctrl+T | Themes |
| F5 | Refresh now |

Ending part of Windows, or more than one program at once, asks first.

## Build

Needs Rust and the Visual Studio C++ build tools.

```powershell
cargo build --release
```

- `saihai.exe --bench [--deep]` opens a window, prints how long that took, then measures scrolling and idle cost.
- `saihai.exe --shot <folder> --demo` draws every view to PNG files with invented data. Without `--demo` it uses your real processes, so do not share those.

## Not done yet

- Performance, App history, Startup apps, Users, Details and Services pages
- Network and GPU use per process
- Replacing Task Manager, and the installer
- Screen reader support: the window is drawn by the app and does not describe itself to Windows yet

## Design

The design system is in [`design/`](design/project/README.md). The app's colours are generated from its `tokens.json` at build time.

## Licence

MIT
