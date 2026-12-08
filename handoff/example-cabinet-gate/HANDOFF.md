# Handoff: example cabinet gate
Code: `crates/novo-app/src/app/example/gate/{mod,cabinet}.rs` (cfg(test) until a runner or CLI uses it), tests in `example/tests/cabinet_gate.rs`.
Rule (stated in `Rules`): fill 35-60 % of usable plate, spare >= 20 % after gaps and ducts, plate within 30 % of the smallest standard enclosure that `sizing::recommend` picks, rails <= 35 % unused.
Today all nine examples fail fill-low/oversized/rail-long (cabinets hard-coded too big); the gallery test only hard-asserts overlaps, unplaced, outside, heat-over and rail-short. Heat is an estimate.
Entries: reads `novo_routing::model::route_project` entry assignments; no named entries is a Warn.
