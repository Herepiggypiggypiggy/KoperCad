# Protective devices in Live: handoff (2026-12-16)

Branch `claude/project-thread-jesnv2` of kopercad, one PR (see PROGRESS.md for the head). Reviewer: odd PR number goes to Main B, even to Main A. Tell the KOP-402 thread when it lands.

## Where things are
- Engine: `crates/novo-checks/src/protection/live.rs` (module doc has the basis table: what rests on a held norm, physics or an estimate). Pure; inputs are `Flow` per device.
- Circuit reader: `live::flows(project, netlist, solution, poles, analysis, earth_paths, load_factor, bench)`. Line current per pole = sum of loads downstream through closed poles (not across neutral or earth bars); residual = phasor sum of leak currents V/(R + loop).
- Defects: `crates/novo-sim/src/inject.rs` (`EarthLeak`, `Overload`), `coupling.rs` (`Faults.earth_paths`, `load_factor`).
- App: `crates/novo-app/src/app/protect_live/mod.rs` (card, state), `live/mod.rs` (`protect_tick`, `protect_reset`, `solved_parts`). A trip injects `Defect::Tripped{device: tag}`; repairing it in the Defects card resets the device, and a hot relay refuses and re-injects.
- Earth loop: project property `plant.earth_loop_ohm`, else per `plant.earthing` (TN 0.5 ohm, TT 40 ohm, IT 2000 ohm, estimates, the card says so).
- Lessons: `FaultSpec` keys `ohms` and `percent`, check `tripped`, anchors `live.protection`, `.speed`, `.reset`, `.test`, `.cool`.
- Shared test plant: `novo_tests::protection_plant` (C16 breaker, contactor, 8 A class 10 relay, 4 kW motor; 30 mA RCD with a lamp).

## Traps
- New command `sim.protection` touched: workflow commands/sim.rs, menus.rs (two lists), language/view.rs (nl), command_table.rs, run_command.rs. A test tells you which list you forgot.
- New anchors need ANCHORS and ANCHOR_LABELS and `UPDATE_ANCHORS_DOC=1 cargo test -p novo-app anchors_doc`.
- `Defect` is serde-tagged: new variants are additive; walkthrough files from before still load.
- Relay and RCD times are labelled estimates in the card; do not present them as a type test.

QA: fixture `qa/fixtures/protection-plant.novo` is made by `cargo run -p novo-tests --example protection_plant_fixture -- qa/fixtures/protection-plant.novo` (switch-disconnector instead of a contactor so the motor runs, relay 6 A). Scenarios 4720 and 4721. The Defects kind list is long: type in its Search box ("overload") to pick the new kinds in a scenario.
