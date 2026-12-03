# Lane 4D examples handoff

Scope: `crates/novo-app/src/app/example_pump.rs` and `example_plc.rs` `draw` functions only. Do not touch app.rs or app/state.rs (lane 4 is moving them).
Method: same as the merged crane (#2350) and filling (#2353) splits: a `Shared` struct of the potentials, pages and strips, one function per page, a `parts_and_cables` function, `let Shared { .. } = *s;` at the top of each.
G4 harness (not committed): a test `zz_hash` in crates/novo-app/src/app/ that builds each example into `Document::new(Project::new("t"))` and prints an FNV-1a hash of `project().to_json()`; register it with a temporary `#[cfg(test)] mod zz_hash;` in modules.rs. Baselines on main 0e252c9: pump 151777 bytes 10f0eb0d830dd84a, plc 176428 bytes c9a40f01ef823332.
Builds in this container take about 9 minutes cold; use CARGO_TARGET_DIR=/tmp/ct.
