# Building kit handoff

Read first: `addons/building-kit/README.md` (what ships, where each rule comes from).

## Where things are
- Planner and drawing: `crates/novo-examples/src/board.rs` (types, `plan`), `board/rules.rs` (classes, ratings, cable, phases, RCD groups), `board/draw.rs` (spec files), `board/check.rs` (kept answers and report), `board::presets` (the two examples).
- Generators: `crates/novo-addons/src/kit_content/generators.rs` (`generate.board_from_room_list`, `generate.board_check`). App side: `crates/novo-app/src/app/addons/content.rs` (`run_board_*`), `app/example/mod.rs` (`new_board`).
- Kit files: `addons/building-kit/pack/data/{wizards,templates,examples,modules}`; build `scripts/build-building-kit-addon.sh`; gate `scripts/gates/building-kit.sh`; fixture `qa/fixtures/addons/building-kit-0.3.0.kcaddon`.
- Tests: `crates/novo-examples/tests/board.rs` (hand-calculated cases, builds, straight wires, example folders equal the generator), `crates/novo-tests/tests/building_kit_wizard.rs`, `crates/novo-app/src/app/addons/tests/content.rs` (board tests at the end).

## Traps
- Any change under `addons/building-kit` needs the fixture rebuilt (`BUILDING_KIT_CLI=... BUILDING_KIT_DIST=/tmp/d scripts/build-building-kit-addon.sh && cp /tmp/d/building-kit-*.kcaddon qa/fixtures/addons/`), then the gate.
- Example folders are generated: change the planner, run `BOARD_KIT_WRITE=1 cargo test -p novo-examples --test board`, rebuild the fixture.
- The program's undersized-wire check reads the IEC 60204-1 cabinet table for every wire of a net, terminals and cable cores included. So the cable is never thinner than `internal_mm2(In)`: 20 A gets 4 mm2, not 2.5 (`rules::circuit`).
- Cabinet router: a three-phase board with a charger and a heat pump on the smallest fitting enclosure (400 x 600) gets five "wire through device" warnings from the router; with 40 % spare room (600 x 600) it is clean. The house preset uses `spare_share = 0.4`. Finding for the cabinet lane: the router should find a way or the sizing should grow the plate.
- Wires after the main switch and after each group RCD define derived potentials (`L.0`, `L.1` ... or `L1.2` for three phases) with the wire's `potential` field and a junction; circuit sheets hang from feeds of those names.
- Wizard help text over 320 characters makes the kit silently not load.
- `kopercad-cli example build` never writes over an existing file: delete the output first.

## Honest limits (also in the PR)
- Cable currents come from the program's table set (method B2), all cells unverified. Breaker classes, RCD types, group size, diversity are planning values.
- Not built: disconnection time and loop impedance per circuit (core C2), RCD selectivity and leakage sum (core C1), installation plan page (C5), bonding records, inspection record.

## Planning values (2026-12-24, done)
Both boards now carry `let_through_i2t` on every breaker article (`rules::let_through_i2t`, one maker table at 6 kA, an estimate: sources and rows in `docs/parts/building-kit-let-through-sources.md`). PR 3341 made the protective conductor check use it: the Calculations window passes every row on both boards (test `the_calculations_pass_on_both_example_boards`), the PE is not thickened. Caveats: not read by us from the original PDF; the program words it "stated by the maker" for any stated figure. Open: read the table from the original or use a maker part data sheet, a second maker, values above 63 A (none on these boards).

## 0.3.0 (2026-12-24)
- Boards carry what the earth-fault study reads: `circuit_length_m` on each breaker, project properties `supply.ze_ohm`, `plant.earthing`, `plant.earth_electrode_ohm` (TT), `building.function`. Ze 0.35 ohm and RA 30 ohm are wizard fields and planning values. Test `the_earth_fault_study_passes_on_the_boards` (TN presets). TT is left out until KQ-11 (the study does not see a group RCD through the potential feeds) is fixed by the earth faults thread; add the TT case then.
- Board check reads the drawing (`board::check::drawing_report`), on any open board.
- Circuit wizard `generate.board_add_circuit`: the wizard keeps `board.input.*` and `board.rows` (`board::kept`), the new project is the kept list plus the added rows.
- Into-site: `generate.board_from_room_list` has `into_site: true` and an arm in `site_builder/machine.rs` (default answers draw the apartment preset).
- Fixture is `qa/fixtures/addons/building-kit-0.3.0.kcaddon`. Open: QA scenario for the circuit wizard, more examples (meter cabinet, sub-board, shed, office, shop), parts library with maker rows, lessons, TT case after KQ-11, the 3D/simulation items of the plan.
