# Wire sizing: handoff

Branch `claude/project-thread-xycl5b`, repo kopercad. Engine: `crates/novo-checks/src/wire_size.rs` (tests there and `crates/novo-checks/tests/wire_size.rs`). Wire list: `crates/novo-reports/src/wires.rs` (`sizing_cells`). 3D: `crates/novo-scene3d/src/build/model.rs` (`wires_with`). App test: `crates/novo-app/src/app/wire_size_tests.rs`.

How it works: `single_line` gives each run its load current and protective device; the sizer expands the run to all phase wires between the same two symbols (earth and neutral left out), reads method, insulation, ambient and grouping from wire, else project (`machine.installation_method`, `machine.ambient_c`), else marks them assumed; grouping may come from `grouping_from_ducts`. Result is "(estimate)" when anything is assumed or the load is not stated.

Resume: `CARGO_TARGET_DIR=... cargo test -p novo-checks wire_size`, `cargo test -p novo-reports`, `cargo test -p novo-app --lib wire_size`.

Traps: the single-line diagram follows one conductor per run, so siblings are found by symbol pair. Wire list tests pin the column list (wire_lengths.rs, workshop.rs, i18n test). Sizing runs `single_line` on every wire-list build.
