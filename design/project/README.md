采配 Saihai is a replacement for the Windows Task Manager: the same pages, the same keys, opened by the same Ctrl+Shift+Esc, built to be on screen before the keys are released. A saihai is the tasselled baton a commander signalled with; the app is where you take command of the machine.

It has two modes. **Standard** shows what Task Manager shows. **Deep** keeps that list exactly as it is and adds an inspector beside it: who started a process, who signed it, its threads, modules, handles and connections, in plain words. One switch moves between them (see Modes). Build every screen so it is complete in Standard and only *gains* in Deep.

## Content

- **Keep Task Manager's words.** Processes, Performance, App history, Startup apps, Users, Details, Services; Run new task, End task, Efficiency mode. People already know them. New features get plain names in the same register: Deep, Inspector, Find handle.
- **Sentence case everywhere.** Column titles and group labels are set in capitals by the `overline` style, not typed that way.
- **Buttons are verbs, statuses are states.** “End task”, “Create dump file”; “Suspended”, “Not responding”, “Verified”.
- **Say what will happen, with the count.** “End 4 processes”, never “OK”. “Unsaved work in rustc.exe (PID 15860) will be lost.”
- **No “you” and no “we” in the UI.** Describe the machine. Settings descriptions say what changes: “Ctrl+Shift+Esc opens Saihai. Asks for administrator once.”
- **When something is hidden from Saihai, say why in one line** and offer the fix: “Handles need administrator. Restart as administrator.” Never an empty table.
- **No emoji, no exclamation marks, no mascots.**

### Numbers

- Every figure in a table is `num`: monospace, tabular, right-aligned, so digits hold still between updates.
- CPU one decimal (`4.8`), memory in MB with one decimal up to 10 GB then GB (`1,482.3`, `12.4 GB`), disk `MB/s`, network `Mbps`, GPU whole percent. Thousands take a comma. PIDs, TIDs, handles and addresses are never grouped.
- A column states its unit once, in its header or its total. Cells carry no unit unless the row mixes units.
- A true zero is `0.0` in `ink-faint`. An unknown is a blank cell, never a dash or “N/A”.
- Paths, command lines, handle names and addresses are `code` and are never translated or re-cased.

## Colour

- Grounds step `bg` → `surface` → `surface-raised`; wells go down to `surface-sunken`. Panes separate by that step and a `line` hairline. Shadows (`shadow-pop`) belong to menus, tooltips and dialogs only.
- Text is `ink`, `ink-muted` or `ink-faint`. Nothing else is text except `accent-ink` (links, the sorted column), the three status inks and the four kind inks.
- **`accent` is spent once per view:** the Deep switch when on, or a primary button, plus the 3px marker of the current page and selected row. Selection ground is `accent-soft`.
- **The five resource colours (`cpu`, `mem`, `disk`, `net`, `gpu`) are drawn only on `graph-bg`:** graph lines and areas, sparklines, meter fills, core tiles, the tray icon. They are never text and never a ground. Label a resource with its word in `ink`.
- **Heat** (`heat-1` to `heat-4`) is the ground of a table cell and of nothing else. Thresholds: 5, 25, 50 and 80% of the column's scale. Text on steps 1 to 3 is `ink`; on `heat-4` it is `on-heat`.
- **Status** (`ok`, `warn`, `danger`) always arrives with a word or an icon. `ok` leans teal, so it never depends on telling red from green. `danger-fill` is for the confirm button of a destructive dialog and the close button on hover.
- The `flash-new` / `flash-gone` row grounds and the four `kind-…` tag inks belong to the Details page in Deep mode, and nowhere else.
- Every text colour holds 4.5:1 on the grounds its token note names, in all twelve themes (7:1 in High contrast); control edges, focus rings and series lines hold 3:1. `tools/gen-tokens.mjs` checks this on every build.

## Type

- Interface text is `font-sans` (IBM Plex Sans) at 13/18 (`body`). Use `body-strong` for app names in the Apps group, `caption` for second lines and tags, `overline` for column titles and group labels.
- Numbers are `font-mono` (IBM Plex Mono): `num` in cells, `num-strong` in totals, `num-l` under graphs, `num-xl` for the one headline figure of a performance page.
- `page-title` names the page in the command bar; `display` is for the wordmark, About and the installer. Each theme may swap the face of these two styles only (see Themes).
- The title bar carries 采配 alone, in `accent-ink`: no mark, no name beside it.
- The wordmark 采配 is always `font-display` (Shippori Mincho B1), whatever the theme.
- Never go below 11px, and only `overline`, key hints and status-bar figures go that low.

## Space and density

- Rows are a fixed height: `row-h` (28px) Regular, `row-h-compact` (22px) Compact, `row-h-cozy` (34px) Cozy. Processes is Regular in both modes; Details is Compact. Never wrap a cell; clip with an ellipsis and give the full value in the tooltip.
- Cell side padding is `space-2`. A tree level indents by `indent` (16px). Controls in the command bar sit `space-1` apart; panels pad `space-4`; pages pad `space-5`.
- Chrome is fixed: `titlebar-h`, `commandbar-h`, `statusbar-h`, `rail-w`. Content takes the rest. Nothing in the chrome changes size when the data changes.
- Mouse targets are at least `hit-min` (24px), 32px at Cozy.

## Shape

- Tags, heat cells and core tiles use `radius-xs`; buttons, inputs and rail items `radius-sm`; menus, tooltips and graph wells `radius-md`; dialogs `radius-lg`. Only switches are pills.
- Netrunner, Phosphor and Beige box are square: components read the radius through the theme, so never hard-code a corner.
- Controls have a 1px `line-strong` edge (2px in High contrast). Dividers are 1px `line`. A hairline never stands in for a control's edge.
- Focus is a 2px solid `focus` ring, 2px outside controls and inside rows. It is never removed.

## Icons

- One set: Saihai's own line icons in the `Icon` component (24 grid, 1.75 stroke, round caps and joins, no fills except `play`). `Saihai.icons` lists them.
- 16px in rows, buttons and menus, 18px in the rail, 12px inside tags and next to a signer.
- Icons take the colour of their text. A process's own icon (from its executable) is shown at 16px before its name; the letter tile in these previews stands in for it.
- No emoji and no glyph fonts. A missing icon is drawn on the same grid and added to the bundle.

## Layout

- One window: title bar (采配, filter, caption buttons), rail on the left, command bar, content, status bar. Default 948 × 640, minimum 688 × 360; Deep adds 392 to the width.
- The filter lives in the title bar and filters the current page as you type.
- The Deep switch is the last item of the command bar on every page.
- Below 860px wide the table drops GPU, then Network; the Name column never goes under 240px.
- The status bar always ends with Saihai's own CPU and memory. See Performance.

## Files

- `tokens.json` is generated by `tools/gen-tokens.mjs`; change palettes there, not in the JSON.
- `components/bundle.js` exposes `window.Saihai`; `components/bundle.css` holds the styles and each theme's character variables (`--sh-…`).
- `Saihai.App` is a whole window with invented data for mock-ups. The real app is native; these components are the specification it is drawn from, not its code.
