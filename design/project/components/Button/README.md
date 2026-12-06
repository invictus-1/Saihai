A text button, with an optional icon and shortcut hint.

Provide the label as children, a `variant`, and `kbd` when the action has a key.

- `sm` (26px) in the command bar and panes, `md` (30px) in dialogs and Settings.
- One `primary` per view at most. `danger` only on the confirm button of a destructive dialog, never in the command bar.
- Labels are verbs in sentence case: “End task”, “Run new task”. No ellipsis unless a dialog follows.
