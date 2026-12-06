The performance graph: one or two series over time on a gridded well.

Provide `series`, a `label` for assistive tech, the `caption` (what is measured), `scale` (the top of the axis) and `span` (the time shown).

- Newest data is at the right edge. The graph scrolls one sample per update; it never eases between samples.
- A second series is `lineOnly` and `dashed` (kernel time under CPU, send under receive) so the two differ by more than colour.
- Corner labels sit on the well in `graph-ink`. Nothing else is written on a graph.
