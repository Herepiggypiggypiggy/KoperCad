# Handoff: example cabinet gate
Code: `crates/novo-examples/src/gates/cabinet.rs` (replaces the basic G-cabinet cell in `measure.rs`; `cabinet::cell(project, cab)` is what the runner calls, `run` returns the full `Report`). Tests: `crates/novo-examples/tests/cabinet_gate.rs`.
Rule (stated in `Rules`): fill 35-60 % of usable plate, spare >= 20 % after gaps and ducts, plate within 30 % of the smallest standard enclosure `sizing::recommend` picks, rails <= 35 % unused, entries via `novo_routing::route_project`, steady heat (estimate).
Cell: `missing` only for physical faults (overlaps, outside plate/enclosure, too deep, rail too short); every other fail or warn is `partial`, so the baseline ratchet holds. Unplaced devices are a failing finding but stay `partial` because the EMC example has three (=A1+CAB-K1, -A1, -A2): the EMC thread should fix that, then move `unplaced` into HARD.
Today all examples show fill-low/oversized/rail-long (until PR 2592 right-sizes them) and no-entries (until E2-E4).
Not done: moving the checks onto `novo_layout::fit::report` (PR 2592 is still draft; the checks here use the same engines directly).
