The inspector of Deep mode: everything about the selected process, in plain words, to the right of the list.

Provide `title` and `subtitle` (the executable and PID), the current `tab`, `onTab`, and the tab's content as children. `Saihai.detail(row, tab, parent)` draws each tab with invented data.

- It exists in Deep mode only and follows the selection. It is 392px wide, and the window widens to make room for it, so the list stays where it was.
- **Overview answers in sentences first:** who started it, who it runs as, who signed it. Then four figures, a one-minute graph, and the file.
- **Lists are two lines, never a grid of columns:** the name, then what it means in muted ink, with one figure at the right. Group them by what people look for (Busy / Idle, From the app / From Windows, Files / Registry keys) with a count in each heading.
- Say states in words: “Waiting for work”, not “Wait: WrQueue”. Leave out what has no name, and say how many were left out.
- Shorten a long path in the middle; its end says the most.
- Tabs load on demand: a tab that is not showing costs nothing. See the Performance section.
- A tab that needs rights Saihai lacks says so in one line with a “Restart as administrator” button, never an empty table.
