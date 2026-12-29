![Saihai, the Windows task manager](docs/banner.svg)

# 采配 Saihai

**Saihai is a fast, light task manager for Windows 11, made to replace the one that comes with Windows.**

[Installing](#installing) · [Building from source](#build)

> [!CAUTION]
> # ⚠️ NOT SIGNED YET: YOUR ANTIVIRUS MAY BLOCK SAIHAI
>
> **Saihai has no code signature yet,** so Windows may warn you when you open it, and an antivirus may block or remove it. This is most likely when you turn on "Replace Task Manager".
>
> **[Why this happens, and when an exception is needed](#why-your-antivirus-may-block-it)**
>
> Never turn your antivirus off for Saihai. If you are unsure, wait for a signed release.

![The process list: apps, background and Windows processes, with heavy use of CPU, memory, I/O and network highlighted](docs/processes.png)

**[Download Saihai](https://github.com/invictus-1/Saihai/releases/latest)** · free and open source · one 2 MB file

**Want the whole suite?** [Get Seikatsu](https://github.com/invictus-1/Seikatsu/releases/latest): one installer for every app, and it keeps them up to date.

## What it is for

You press Ctrl+Shift+Esc because something is wrong and you want an answer now. Windows' Task Manager can take a while to open, and it hides much of what Windows knows. Process Explorer shows nearly everything, but it is hard to read.

Saihai aims to fix both:

- **Fast.** On our test PC it is on screen in about 60 ms and uses about 16 MB of memory.
- **Simple.** See what is slowing your PC down, and end it.
- **Deep when you ask.** Ctrl+D shows the full story of any program, in plain words.
- **Yours.** Twelve themes, and you choose the columns.
- **In your language.** English, Deutsch, Español, Русский, 中文, 日本語 and 한국어.

A *saihai* (采配) is the baton a Japanese commander used to direct troops.

## Installing

1. Download `Saihai-Setup-<version>.exe` from the [latest release](https://github.com/invictus-1/Saihai/releases/latest) and open it.
2. Choose whether Saihai should replace Task Manager. This is off until you turn it on, and you can change it later in Settings.
3. Windows asks for an administrator once. That's it.

| | |
|---|---|
| ![Setup at work: the baton's four paper strips fill as each step is done](docs/setup.png) | ![Setup finished: Saihai's icon lands like a seal](docs/setup-ready.png) |

To update, run a newer setup. It keeps your choices. To remove Saihai, use Windows' Installed apps, and Task Manager gets its place back.

## Why your antivirus may block it

**There are two reasons:**

1. **Saihai is new and unsigned.** A signature tells Windows who made a program. Without one, and with few people using it yet, Windows and antivirus programs have little reason to trust it.
2. **Replacing Task Manager looks suspicious.** It changes which program Windows opens as Task Manager and adds a scheduled task. Saihai needs that to do its job, but malware does such things too, so your antivirus is right to be wary.

**Do you need an exception?** Only if your antivirus blocks Saihai and you still want to use it. An exception tells your antivirus to leave one program alone. If nothing is blocked, you need none.

**If you add one:**

- Only do it if you trust Saihai and got it from [this page's releases](https://github.com/invictus-1/Saihai/releases). Each release lists a SHA-256 code, and `Get-FileHash` with that file in PowerShell should show the same one. Seikatsu also checks its signature before running it.
- Add only this file, not a whole folder or drive: `C:\Program Files\Saihai\saihai.exe`
- Leave the rest of your antivirus on.
- It stays until you remove it. Remove it if you uninstall Saihai, or once a signed release runs without it.

In Bitdefender, the exception has to include Advanced Threat Defense. If it doesn't offer that, restart your PC and pick the file by browsing to it.

**If Ctrl+Shift+Esc does nothing,** your antivirus may have removed Saihai while it was replacing Task Manager. A safety check gives Task Manager its place back within about five minutes, ten if Saihai is there but broken. You can also [undo it by hand](#replacing-task-manager).

## What it does

### Shows what is slowing your PC down

Apps, background and Windows processes are grouped, and the cells that use the most light up. Type to filter, or click the box first, press Del to end a task. Saihai asks first before it ends part of Windows or more than one program at once.

Each group adds up what its programs use, and **Everything else** holds the rest: interrupts, programs that came and went within a second, and memory Windows uses or programs share. So the list always explains the totals at the top. To see the biggest user first, whichever group it is in, turn on **One list** in Settings or in the column menu.

The Network column shows what each program sends and receives, second by second. Your own programs need no administrator. For Windows' services and other people's programs Saihai shows a dash, unless it runs as one.

The **Spikes** button lists the programs that suddenly needed a lot of CPU, memory or disk in the last ten minutes, so you can still see what it was after it has calmed down. Saihai notes these only while its window is open.

![What just spiked: a list of programs, what they needed and when](docs/spikes.png)

### Says what is locking a file or folder

"The action can't be completed because the file is open in another program." Which one? Right-click the file or folder in Windows and choose **What's locking this?** On Windows 11 it is under *Show more options*.

Saihai lists every program in the way and what it is using, for a folder also anything inside it. Go to a program, or end them all from there. It always asks first, and never offers to end Windows' own in one go. Only an administrator can look into programs that run as one, so there is a button for that too. It works for files on your PC's own drives.

![What's locking this: three programs that use a folder, and what they use in it](docs/locks.png)

### Does Task Manager's other jobs

- **Run new task** starts a program, folder, document or website, with administrator rights only if you tick the box.
- **Efficiency mode** makes a program save power and let others go first.
- **Windows Explorer** restarts instead of leaving you without a taskbar.
- **Priority, processors and dump files** are in the row's menu. Processors are on the Details page. A dump file can hold passwords, so be careful who gets one.

### Shows the columns you want

Right-click a column title to choose columns, GPU and GPU memory among them. Drag an edge to resize a column, double-click it to fit, or drag a title to move the column. Every table works this way and remembers its layout. The same menu, or Settings, can show large amounts of memory in GB instead of MB, and the totals for CPU, memory and GPU memory as exact amounts instead of percentages.

On a PC with more than one graphics card, the same menu says which one the GPU and GPU memory columns are about, each for itself: one card, the busiest one, or the memory of all cards together. The figures of each program are then of that card too.

A graphics card that is full borrows from the PC's memory. GPU memory counts what is on the card, and the column Borrowed GPU memory says how much each program has beyond that.

![The process list with GPU columns and the column menu open](docs/columns.png)

### Goes deep when you ask

Ctrl+D turns on **Deep mode**. The list stays as it was, and a panel opens beside it. It tells you in plain words who started a program, who it runs as and who signed it, then lists its threads, modules, handles and connections, with how much it has sent and received.

![Deep mode: the process list with a panel about the selected program](docs/deep.png)

| Threads | Handles |
|---|---|
| ![What each thread of a program is doing](docs/threads.png) | ![The files, registry keys and pipes a program has open](docs/handles.png) |

### Watches your hardware

The Performance page shows the last minute of your CPU, memory, and every disk, network adapter and GPU.

![The Performance page showing the CPU](docs/performance.png)

A GPU's page also names the programs that hold the most of its memory, Windows' own included, so you can see what fills it. Windows sometimes can't say for sure who has it. If one program stands out, it is named with *(probably)* behind it.

Deep mode works here too. It adds each processor's load, memory modules, drive details, network addresses and GPU engines.

| CPU | GPU |
|---|---|
| ![The CPU with each processor's load](docs/performance-deep.png) | ![The GPU with its engines, temperature, fan and power](docs/gpu.png) |

Processors that come in two kinds, fast and efficient, have a colour each.

### Shows who is connected to what

The Connections page lists every program's connections and open ports. Filter by program, address or port, and end the program from there. Saihai looks nothing up online.

![The Connections page](docs/connections.png)

### Says what starts with Windows

The Startup apps page lists everything that starts when you sign in, who made it and how much memory it uses now. Each has a switch, and turning one off deletes nothing. Deep mode adds who signed it, the exact command and where it is set.

![The Startup apps page, with a switch for each app](docs/startup.png)

![Startup apps in Deep mode, with a panel about the chosen app](docs/startup-deep.png)

Windows only shows the impact on your last sign-in to an administrator. Settings can restart Saihai as one.

### Lists every process and service

The Details page shows each process on its own line, with up to 34 columns and a right-click menu for priority, file location and properties.

![The Details page](docs/details.png)

The Services page starts, stops and restarts Windows' services. Before it stops one, it tells you which others stop with it. Deep mode adds what a service is for and what it needs.

![The Services page in Deep mode, with a panel about the chosen service](docs/services-deep.png)

### Remembers what each app used

The App history page shows each app's CPU time, time in front of you and network use over the last day, week or month. Deep mode adds when that was, hour by hour or day by day.

![App history in Deep mode, with a panel about the chosen app](docs/history-deep.png)

All of it comes from records Windows already keeps about your account, so it goes back to before you had Saihai. Saihai stores none of it. Windows keeps CPU time and time in front for a week, so the month shows network use only.

### Shows who is signed in

The Users page gathers the processes by person, and can disconnect someone or sign them out. It always asks first.

![The Users page in Deep mode, with a panel about the chosen person](docs/users.png)

### Takes Task Manager's place, if you want

One switch makes Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. Windows' own Task Manager stays on your PC and opens if Saihai fails. [How that works](#replacing-task-manager).

![Settings, with the Replace Task Manager switch](docs/settings.png)

### Works without a mouse, and with a screen reader

Tab reaches every control, and the row menu has its own key. Saihai describes its window to Windows, so Narrator and other screen readers can read it and press its buttons. It fits small, upright and heavily scaled screens too, and Ctrl+Plus makes text and buttons up to twice as large if the screen has room.

Settings can also keep Saihai on top of other windows, or in the notification area when you close it, where it does nothing until you open it again.

Saihai remembers where you left the window, its size and whether it was maximized. If you quit it while minimized, it opens normally the next time. If the screen is gone, it uses your main screen. When Saihai replaces Task Manager, Ctrl+Shift+Esc always brings the window into view.

### Comes in twelve themes

Pick one from the status bar or with Ctrl+T.

| | |
|---|---|
| **Jin**<br>![Jin theme](docs/themes/jin.png) | **Washi**<br>![Washi theme](docs/themes/washi.png) |
| **Graphite**<br>![Graphite theme](docs/themes/graphite.png) | **High contrast**<br>![High contrast theme](docs/themes/contrast.png) |
| **Netrunner**<br>![Netrunner theme](docs/themes/netrunner.png) | **Synthwave**<br>![Synthwave theme](docs/themes/synthwave.png) |
| **Phosphor**<br>![Phosphor theme](docs/themes/phosphor.png) | **Beige box**<br>![Beige box theme](docs/themes/beige.png) |
| **Yoru**<br>![Yoru theme](docs/themes/yoru.png) | **Matcha**<br>![Matcha theme](docs/themes/matcha.png) |
| **Sakura**<br>![Sakura theme](docs/themes/sakura.png) | **Blueprint**<br>![Blueprint theme](docs/themes/blueprint.png) |

Each has its own picture in the title bar, except Graphite and High contrast, which are meant to be plain.

All screenshots show invented programs and hardware.

## How light it is

Measured on one fast desktop PC with a 4K screen and about 1,300 processes. Yours will differ.

| | |
|---|---|
| On screen after | about 60 ms |
| Ready for typing after | about 100 ms |
| CPU while open | about 2% of one core |
| Memory | about 16 MB, 19 MB in Deep mode, and 2 MB for the helper that reads network use |
| Program size | 2 MB, one file |

It is written in Rust and draws its own window, without a browser engine or the GPU. `saihai.exe --bench` measures it on your PC.

## Keys

The ones worth knowing: **type** to filter, **Del** to end a task, **Ctrl+D** for Deep mode, **Ctrl+T** for themes.

<details>
<summary>All keys</summary>

| Keys | Action |
|---|---|
| Ctrl+Tab, Ctrl+Shift+Tab | Next and previous page |
| Ctrl+, | Settings |
| Tab, Shift+Tab | Next and previous control. Enter or Space presses it, Esc goes back to the list |
| Type | Filter processes, startup apps, services, connections or app history. From Performance and Settings it goes to the process list |
| Esc | Clear the filter |
| Space | Pause or resume |
| Arrows, Page Up/Down, Home, End | Move; Right and Left open and close a row. On Performance, Up and Down pick a device |
| Enter or Space | On Startup apps: turn the chosen one on or off |
| Alt+N | Run new task |
| Del, Alt+E | End task. On Details and Connections, only that one process |
| Shift+Del | End the whole tree |
| Alt+V | Efficiency mode on or off |
| Menu key, Shift+F10 | The row's menu, with the column chooser |
| Shift+wheel | Scroll a wide table sideways |
| Ctrl+D | Deep mode |
| Ctrl+1 to Ctrl+5 | Inspector tabs. On App history, Ctrl+1 to Ctrl+3 pick day, week or month |
| Ctrl+H | What just spiked |
| Ctrl+T | Themes |
| Ctrl+Plus, Ctrl+Minus, Ctrl+0 | Larger, smaller or normal text and buttons |
| F5 | Refresh now |

</details>

## Replacing Task Manager

Turning the switch on asks for an administrator once. It copies Saihai to Program Files and sets the `Debugger` value for `taskmgr.exe` under Image File Execution Options, as Process Explorer does. It then checks that Windows opens Saihai and that the original can still be opened, and undoes everything if not. Turning it off removes the value.

On an administrator's account, Windows can give whatever stands in for Task Manager administrator rights without asking. Started that way, Saihai obeys nothing but Task Manager's own arguments, so other programs cannot use it to change your PC.

You always have a way back to the original:

- If Saihai crashes, or has no window after five seconds, Windows' Task Manager opens.
- If Saihai is open but frozen, the next Ctrl+Shift+Esc opens Windows' Task Manager.
- A scheduled task looks every five minutes. If Saihai's file is missing, it removes the value. If the file is there but Saihai fails its test, it waits for the next check, so a slow moment after starting or waking the PC doesn't count; failing again, the value goes. The task then removes itself. If Windows or an antivirus refuses the change, the check keeps trying every five minutes, and safety.log says so.
- Each time that happens, a line in `C:\Program Files\Saihai\safety.log` says when and why, and Saihai's Settings page shows it beside the switch.
- By hand, in a terminal opened as administrator:

```powershell
reg delete "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe" /v Debugger /f
```

## Part of the 生活 Suite

<a href="https://github.com/invictus-1/Seikatsu/releases/latest"><img src="https://raw.githubusercontent.com/invictus-1/Seikatsu/main/docs/banner.svg" width="100%" alt="Seikatsu: one home for the whole suite"></a>

Saihai is one of the apps in the 生活 Suite. [**Seikatsu**](https://github.com/invictus-1/Seikatsu/releases/latest) is the hub: pick the apps you want, install them together, and update them all from one window. [See the whole suite](https://github.com/invictus-1/Seikatsu).

## Build

Needs Rust and the Visual Studio C++ build tools.

```powershell
cargo build --release
```

Setup and Saihai are the same file, and `tools/build.ps1` makes it. Named `Saihai-Setup-<version>.exe`, or started with `--setup`, it opens the setup window.

- `saihai.exe --locking <path>` opens "What's locking this?", and `--settings` opens Settings.
- `--setup --quiet` and `--uninstall --quiet` show no window of their own. Windows still asks.
- `saihai.exe --bench [--deep] [--perf] [--gpu]` opens a window, prints how long that took, then measures drawing and idle cost. `--perf` measures the Performance page, `--gpu` the list with GPU columns.
- `saihai.exe --shot <folder> --demo` draws every view to PNG files with invented data. Without `--demo` it uses your real processes, so do not share those.

## Design

The design system is in [`design/`](design/project/README.md). The app's colours are generated from its `tokens.json` at build time.

## Licence

Saihai is free software under the [GPLv3](LICENSE) with [additional terms](ADDITIONAL-TERMS.md). Use it, change it and share it. If you share it, include the source code, keep the credits, and don't pass it off as your own.

**Saihai is free, and this page is its only home.** If you paid someone for it, the money didn't go to the people who made it.
