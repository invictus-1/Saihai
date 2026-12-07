# Themes

Twelve themes share one token set. A theme changes colour, corners, the title face and a little glow or texture. It never changes layout, density, wording or which token means what.

## Six to work in

| Theme | Idea | Accent | Title face | Corners |
|---|---|---|---|---|
| **Jin** (default) | 陣, the command post at night: lacquer black, paper-white ink, tassel gold | gold | `font-display` | soft |
| **Washi** | Daylight on paper, indigo ink | indigo | `font-display` | soft |
| **Graphite** | Neutral and quiet, for people who want it to look like part of Windows | teal | `font-sans` | soft |
| **High contrast** | Black ground, white ink, every text pair at 7:1, 2px edges, selection outlined | yellow | `font-sans` | soft |
| **Yoru** | 夜, deep indigo night with moonlight on it | pale blue | `font-sans` | soft |
| **Matcha** | 抹茶, dark tea green and warm wood | green | `font-sans` | soft |

## Six for fun

| Theme | Idea | Accent | Title face | Corners | Extra |
|---|---|---|---|---|---|
| **Netrunner** | A deck in the dark: cyan traces, signal yellow | yellow | `font-tech`, capitals | square | glow on lines and the active marker; faint ruled wells |
| **Synthwave** | Sunset grid: violet night, hot pink | pink | `font-retro` | round | glow; heavier area fill |
| **Phosphor** | A green terminal: everything is mono | green | `font-term`, capitals | square | scan lines in wells; glow |
| **Beige box** | A 1996 desktop: beige panels, navy title bar, black graph wells with bright traces | navy | `font-sans` | square | bevelled buttons; hard offset shadow |
| **Sakura** | Blossom in daylight: pale pink paper, deep rose ink | rose | `font-sans` | soft | blossoms |
| **Blueprint** | White lines on drafting blue | white | `font-sans` | square | squared paper in wells |

## Rules

- **Read the theme through tokens and the `--sh-…` character variables** in `bundle.css` (`--sh-corner`, `--sh-title`, `--sh-glow`, `--sh-well`, `--sh-bevel`, `--sh-line-w`, `--sh-area`). Never test for a theme by name in a component, except the two overrides already in `bundle.css` (Beige box's title bar, High contrast's selection).
- **Roles do not move.** `cpu` is the CPU in every theme even when its hue changes; `danger` is always destructive; `accent` is always the one brand fill.
- **Resource colours stay on `graph-bg`.** That is what lets Beige box keep a black graph well on a beige window.
- **Glow and texture are decoration.** They sit on lines, markers and wells, never behind or on text, and they vanish in High contrast.
- **One picture a theme, in the empty part of the title bar** (`src/ui/dress.rs`). It fades out before the search box and the window buttons, and nothing moves in it. Graphite and High contrast have none; Beige box has its navy bar instead.
- **Only `page-title` and `display` swap face.** Table text stays `font-sans` and `font-mono` in every theme except Phosphor, where the interface is `font-mono` throughout.
- **A new theme must pass `tools/gen-tokens.mjs`** with no failing pair before it ships. Add it after the existing twelve; the working four stay first in the picker.
- **Follow Windows at first run:** light mode picks Washi, dark picks Jin, a Windows contrast theme picks High contrast. After that the choice is the person's.
