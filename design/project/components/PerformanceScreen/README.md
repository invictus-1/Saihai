The Performance page: a card per device on the left, its graph and figures on the right.

Composed via `Saihai.App` with `page="performance"`. Deep mode adds the kernel-time line, and opens the same right-hand panel as on Processes with the rest: per-processor tiles, memory modules, drives, addresses or GPU engines.

- One headline figure in `num-xl`, top right of the graph.
- The page itself does not move when Deep opens. Rows in the panel keep their order; never sort them by load.
- A graph's second line uses `graph-ink` without an area, and its key sits on `graph-bg`.
- Graph, cards and figures update together on the same tick.
