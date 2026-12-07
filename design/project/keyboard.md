# Keyboard

Every Task Manager key keeps its meaning, so nobody relearns anything. Deep adds keys of its own; none of them reuses a Task Manager key.

## Opening

| Keys | Action |
|---|---|
| Ctrl+Shift+Esc | Open Saihai (when it replaces Task Manager) |
| Ctrl+Alt+Del → Task Manager | Open Saihai |
| Right-click the taskbar → Task Manager | Open Saihai |
| Win+X, T | Open Saihai |
| Win+R → `taskmgr` | Open Saihai |

## Everywhere

| Keys | Action |
|---|---|
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous page |
| Tab / Shift+Tab | Next / previous control; Enter or Space presses it, Esc goes back to the list |
| Type anything | Filter the list |
| Esc | Close a menu or dialog; otherwise clear the filter |
| Alt+N | Run new task |
| F5 | Refresh now |
| Space (filter empty) | Pause updates |
| Ctrl+D | Deep mode on / off |
| Ctrl+H | What just spiked |
| Ctrl+Plus / Ctrl+Minus / Ctrl+0 | Larger / smaller / normal text and buttons |
| Ctrl+, | Settings |

## In a table

| Keys | Action |
|---|---|
| Up / Down, Page Up / Page Down, Home / End | Move the selection |
| Right / Left | Open / close a tree row |
| Del, or Alt+E | End task |
| Shift+Del | End process tree |
| Alt+V | Efficiency mode on / off |
| Alt+Enter | Properties |
| Ctrl+C | Copy the row as text |
| Menu key, or Shift+F10 | Row menu |

## Deep only

| Keys | Action |
|---|---|
| Ctrl+1 … Ctrl+5 | Inspector tab: Overview, Threads, Modules, Handles, Network |
| Ctrl+Shift+F | Find a handle or DLL by name |
| Ctrl+M | Search the selected process name online |
| Ctrl+Shift+C | Copy the command line |

## Rules

- Every action in a menu or the command bar shows its key, in the menu's `kbd` slot or the button's hint.
- Tab order follows the window: filter, rail, command bar, table, inspector, status bar. Inside a table the arrows move, not Tab.
- A destructive key always meets a confirm dialog when it would end a tree, more than one program, or a part of Windows. Cancel has the focus, so Enter alone never ends anything.
- Nothing is reachable only by mouse. The row's menu (Menu key or Shift+F10) opens the column chooser. Resizing and reordering columns still need a mouse.
