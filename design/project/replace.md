# Replacing Task Manager

Saihai can stand in for Task Manager so that every way of opening it opens Saihai instead. This page is the behaviour the UI promises.

## What the person sees

- **In the installer:** one check box, “Replace Task Manager (Ctrl+Shift+Esc opens Saihai)”, on by default.
- **In Settings:** the `Toggle` “Replace Task Manager”, with the line “Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. Asks for administrator once.”
- Turning it on or off raises one Windows administrator prompt. Standard mode needs no other; some Deep details and other users' processes do (see Modes).
- Turning it off, or uninstalling, puts Task Manager back exactly as it was.

## Rules

- **Install to Program Files, never to a user-writable folder.** Windows starts whatever file is registered in Task Manager's place, so only an administrator may be able to change that file.
- **Always reversible, in one click, from inside Saihai.** The uninstaller reverses it too, before it removes anything else.
- **Never lock anyone out.** If Saihai cannot start, the original Task Manager must still open. Settings also keeps an “Open Windows Task Manager” button.
- **A second Ctrl+Shift+Esc brings the existing window forward;** it never opens a second one.
- **Open where it was left:** same page, same mode, same size and position, on the monitor it was on if that monitor is still there.
- **“Always on top” matches Task Manager's setting** and is off by default.
- **Say plainly what is happening.** No silent takeover, no re-enabling itself after an update, no nagging if the person turns it off.
