# 采配 Saihai

> [!CAUTION]
> # ⚠️ NOT SIGNED YET: YOUR ANTIVIRUS MAY BLOCK SAIHAI
>
> **Saihai has no code signature yet.** Windows may warn you when you open it, and an antivirus may block or remove it.
>
> **This is most likely when you turn on "Replace Task Manager".** That switch changes which program Windows opens as Task Manager and adds a scheduled task. Malware does such things too, so an antivirus is right to be wary. The switch is off until you turn it on, and Saihai works without it.
>
> **If Saihai is removed while the switch is on,** Ctrl+Shift+Esc may do nothing for about five minutes, until the safety check gives Task Manager its place back. [How to undo it by hand](#replacing-task-manager).
>
> Do not turn your antivirus off for Saihai. If you are unsure, read the code and build it yourself, or wait for a signed release.

A fast, light task manager for Windows 11, made to take the place of the built-in one.

**Early build.** The process list, the Performance page, Deep mode and the themes work. It can take Task Manager's place. There is no installer yet.

![The process list with the Deep inspector open, showing invented processes](docs/deep.png)

![The Performance page with the Deep panel open, showing an invented PC](docs/performance.png)

## What works now

- **The process list:** apps, background and Windows processes, grouped like Task Manager, with CPU, memory and I/O.
- **Performance:** CPU, memory, and every disk, network adapter and GPU, each with its last minute, figures and hardware facts.
- **Deep mode (Ctrl+D):** the same page, with a panel beside it. On Performance it adds each processor's load, memory modules, drives, addresses and GPU engines. On the process list it is an inspector. It says who started a process, who it runs as and who signed it, and lists its threads, modules, handles and connections.
- **Replacing Task Manager:** a switch in Settings makes Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. See below.
- **Eight themes,** from the status bar or Ctrl+T.

## Keys

| Keys | Action |
|---|---|
| Ctrl+Tab | Switch between Processes and Performance |
| Ctrl+, | Settings |
| Type | Filter the process list, from any page |
| Esc | Clear the filter |
| Space | Pause or resume |
| Arrows, Page Up/Down, Home, End | Move; Right and Left open and close a row. On Performance, Up and Down pick a device |
| Del | End task |
| Shift+Del | End the whole tree |
| Ctrl+D | Deep mode |
| Ctrl+1 to Ctrl+5 | Inspector tabs |
| Ctrl+T | Themes |
| F5 | Refresh now |

Ending part of Windows, or more than one program at once, asks first.

## Replacing Task Manager

Turning the switch on asks for an administrator once. It copies Saihai to Program Files and sets the `Debugger` value for `taskmgr.exe` under Image File Execution Options, as Process Explorer does. It then checks that Windows opens Saihai and that the original can still be opened, and undoes everything if not. Turning it off removes the value.

You always have a way back to the original:

- If Saihai crashes, or has no window after five seconds, Windows' Task Manager opens.
- If Saihai is open but frozen, the next Ctrl+Shift+Esc opens Windows' Task Manager.
- If Saihai's file is missing or damaged, a scheduled task that looks every five minutes removes the value.
- By hand, in a terminal opened as administrator:

```powershell
reg delete "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe" /v Debugger /f
```

## Build

Needs Rust and the Visual Studio C++ build tools.

```powershell
cargo build --release
```

- `saihai.exe --bench [--deep] [--perf]` opens a window, prints how long that took, then measures drawing and idle cost. `--perf` measures the Performance page.
- `saihai.exe --shot <folder> --demo` draws every view to PNG files with invented data. Without `--demo` it uses your real processes, so do not share those.

## Not done yet

- App history, Startup apps, Users, Details and Services pages
- Network and GPU use per process
- The installer
- Screen reader support: the window is drawn by the app and does not describe itself to Windows yet

## Design

The design system is in [`design/`](design/project/README.md). The app's colours are generated from its `tokens.json` at build time.

## Licence

MIT
