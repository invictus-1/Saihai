A number in a table cell whose ground warms with load.

Provide `value` and `share` (the value as 0 to 100 of the column's scale); or set `level` yourself.

- Steps: under 5% no fill, then `heat-1` (5), `heat-2` (25), `heat-3` (50), `heat-4` (80 and up).
- Text is `ink` on steps 1 to 3 and `on-heat` on step 4. A zero is `ink-faint`.
- Heat can be turned off (`heat={false}`) in Settings; the numbers stay.
- Never use heat grounds outside table cells and column totals.
