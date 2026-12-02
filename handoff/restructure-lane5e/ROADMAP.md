# Restructure lane 5e: split oversize leaf-crate files

Scope: pure moves, no behaviour change, public paths unchanged (`pub use`), identical test counts. One file per PR, no stacked PRs. Not touched: novo-canvas model.rs (5a), novo-workflow commands (5b), novo-editor (5c), novo-cli (5d), novo-app (lane 4).

Order (skip a crate while an open PR touches it):
1. novo-pdf/workpack.rs (2,345) - done, PR open
2. novo-view3d/widget.rs (2,287) - done, PR open
3. novo-view3d/render/mod.rs (2,154)
4. novo-checks/single_line.rs (2,169)
5. novo-checks/standards/shared.rs (1,903)
6. novo-cfd/flow/solver.rs (1,900) - after #2228
7. novo-parts/cadmatch.rs, dataportal.rs - after #2226, #2227
8. novo-reports/tests/reports.rs, novo-terminals/tests/terminals.rs, novo-core/tests/model.rs (test-only)
