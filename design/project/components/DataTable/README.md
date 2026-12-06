A flat table for everything that is not the process list: services, startup apps, threads, handles, modules, connections.

Provide `label`, `columns` (each with a `key`, a `title` and a CSS grid width `w`) and `rows`.

- Mark number columns `num`, paths and addresses `code`, state columns `tag` (the cell value is a Tag kind).
- Compact density by default, since these lists are long.
- It shares every rule of ProcessTable: fixed row height, no wrapping, right-aligned numbers.
