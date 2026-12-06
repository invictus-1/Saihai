The process list: sortable columns, heat cells, groups and trees, in the same places in both modes.

Provide `rows` (each with `children` for its tree), `sort`/`onSort`, `selected`/`onSelect`, and `totals` to show each resource's overall percent above its column title. Set `grouped` for Apps / Background processes / Windows processes, add `deep` for PIDs and executable names, or use `deep` without `grouped` for the flat Details page. Give it a container with a fixed height; it scrolls itself.

- Standard columns: Name, Status, CPU, Memory, Disk, Network, GPU. Deep adds PID at the end of the Name column and the executable after the name; nothing else moves. The wide columns (Threads, Handles, User, Integrity, Verified signer, Command line) are on the Details page. People may add, remove and reorder columns in either mode; each mode remembers its own set.
- Rows are a fixed height (`row-h` in both modes, `row-h-compact` on Details) so 2,000 processes virtualize. Never wrap a cell.
- Numbers are right-aligned `num`. Name is the only column that grows.
- A sort never moves the selected row out from under the pointer: while the pointer is over the table, order is held and re-applied when it leaves.
- Keys: Up/Down move, Right/Left open and close a tree, Del ends the task, Shift+Del ends the tree.
- Deep mode flashes a row `flash-new` when its process starts and `flash-gone` (struck through) for one second before it leaves.
