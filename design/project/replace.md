# Replacing Task Manager

Saihai can stand in for Task Manager so that every way of opening it opens Saihai instead. This page is the behaviour the UI promises.

## What the person sees

- **In the installer:** the switch “Replace Task Manager”. Off on a first install while Saihai is unsigned, because an antivirus may block it; an update keeps it as it was.
- **In Settings:** the `Toggle` “Replace Task Manager”, with the line “Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. Asks for administrator once.”
- Turning it on or off raises one Windows administrator prompt. Standard mode needs no other; some Deep details and other users' processes do (see Modes).
- Turning it off, or uninstalling, puts Task Manager back exactly as it was.

## Rules

- **Install to Program Files, never to a user-writable folder.** Windows starts whatever file is registered in Task Manager's place, so only an administrator may be able to change that file.
- **Obey only Task Manager's arguments in its place.** Windows can give that start administrator rights without asking, so nothing a caller adds may reach Saihai's own commands.
- **Always reversible, in one click, from inside Saihai.** The uninstaller reverses it too, before it removes anything else.
- **Never lock anyone out.** If Saihai crashes or has no window after five seconds, the original Task Manager opens. If Saihai is open but frozen, the next Ctrl+Shift+Esc opens the original. If its file is missing or damaged, a task that looks every five minutes gives the place back, using only Windows' own programs. An antivirus can take the file away at any moment. Settings also has a button that opens the original.
- **Prove it before saying it is on.** Turning it on checks that Windows really opens Saihai and that the way back works, and undoes everything if either fails.
- **The original restarts itself to get administrator rights,** and that start comes back to Saihai. Saihai leaves itself a note that counts once, for ten seconds, and hands over.
- **A second Ctrl+Shift+Esc brings the existing window forward;** it never opens a second one.
- **Open where it was left:** same page, same mode, same size and position, on the monitor it was on if that monitor is still there.
- **“Always on top” matches Task Manager's setting** and is off by default.
- **Say plainly what is happening.** No silent takeover, no re-enabling itself after an update, no nagging if the person turns it off.
