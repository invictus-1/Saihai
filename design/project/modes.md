# Modes: Standard and Deep

Saihai has one switch, `DeepSwitch`, at the right end of the command bar. Ctrl+D flips it. The window never reloads: the selection, the sort, the filter and the scroll position survive the flip.

**Standard is complete on its own.** Someone who never turns Deep on has a full Task Manager. **Deep only adds.** It never renames, moves or removes anything Standard has: the list keeps its groups, order, row height and columns, and the window widens to the right to fit the inspector.

**Deep is as easy to read as Standard.** Tools like this usually answer with a wall of columns, codes and row colours. Saihai answers one process at a time, in sentences first and lists second.

## What each mode shows

| Place | Standard | Deep adds |
|---|---|---|
| Processes | Apps / Background / Windows groups; Name, Status, CPU, Memory, Disk, Network, GPU; heat; totals | PID and the executable name. Everything else is in the inspector |
| Inspector | absent | Overview, Threads, Modules, Handles and Network for the selected process, to the right of the list |
| Performance | A card, graphs, figures and facts per device | The kernel-time line, and the right-hand panel: per-processor tiles, context switches and interrupts, memory modules, drives on a disk, addresses, GPU engines |
| Startup apps | Name, Made by, Running now (memory, with everything it started), Impact, and a switch. Rows stay put when switched | The right-hand panel: signature, what it runs, its command, and where it is set (registry key, folder or app package) |
| Services | Name, PID, Description, Status, Group | Start type, binary path, dependencies |
| Details | The flat list | Threads, Handles, User, Integrity, Verified signer, Command line; kind tags; compact rows; start and exit flashes |
| Row menu | Task Manager's items | Suspend, Restart, Create dump file, Check signature, Copy command line |
| Command bar | Run new task, End task, Efficiency mode, Pause | Find window's process, Find handle or DLL |
| Tooltip | Name, full command line, hosted services | the same |
| Status bar | Processes, CPU, Memory | Commit, Threads, Handles |
| Density | Regular | Regular (Details is compact) |

## Rules

- **Remember the mode per window, and open the way it was left.** “Start in Deep mode” in Settings overrides that.
- **Each mode keeps its own column set and widths.** Changing columns in Deep never disturbs Standard.
- **Deep costs nothing while it is off.** Nothing Deep-only is collected until the switch is on, and inside Deep a tab collects only while it is showing.
- **Deep does not need administrator, but says what it would gain.** Without it, other users' processes show what Windows allows and the rest is blank with one explaining line. The title bar shows the Administrator tag when elevated.
- **Colour in Deep still needs words.** Kind tags read SYS, SVC, APPX, .NET; a flash is paired with the row appearing or being struck through.
- **Never gate a Standard feature behind Deep,** and never show a Deep-only control disabled in Standard. In Standard it is simply not there.
