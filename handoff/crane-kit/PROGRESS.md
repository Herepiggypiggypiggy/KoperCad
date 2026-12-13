2026-12-10 12:20 UTC design doc written, draft PR opened

## 2026-12-11 (K1 reader lane)
- K1a #2774 (novo-examples external.rs loader), K1b #2787 (Ctrl+K rows), K1c #2806 (Start centre cards), K1d #2807 (Simulate > Cogs > Add from add-ons) merged. Fixtures: qa/fixtures/addons/src/kit-example, kit-cogs; scenarios 27800/27800b, 27810/27810b.
- K6 packaging exists (addons/crane-kit, scripts/build-crane-kit-addon.sh, scripts/gates/crane-kit.sh).
- K8: the phase monitor relay and 2-channel safety relay cogs are copied into addons/crane-kit/pack/data/cogs (core keeps its own copies until K10 deletes them; the copy is deliberate so the kit works before that). Test: crates/novo-tests/tests/crane_kit_cogs.rs.
- Traps: state.rs forces the full selective gate; background qa-gate dies when the turn ends, run chunks in the foreground (timeout under 600 s) and merge results.json with prefixed finding ids; the mount lags (rewrite evidence files, copy into head/); the cloud disk fills (delete target/debug/incremental).

## 2026-12-11 (K1 to K9)
- K1a to K1d (#2774, #2787, #2806, #2807): add-on examples (loader, Ctrl+K, Start centre cards) and add-on cogs (Simulate > Cogs > Add from add-ons). K6 packaging was already on main. K7 parts (#2814), K8 cogs (#2810).
- K9: `crane-cabinet` and `crane-simulation` are copied with goldens and walkthroughs into `addons/crane-kit/pack/data/examples/<id>/` (test `crates/novo-tests/tests/crane_kit_examples.rs` keeps them equal to the core copies until K10, and builds them through the add-on reader). `template-crane` is code-built and stays in core until the configurator (K11) replaces it. While the kit and core both carry them, the example appears twice (core entry and the kit's entry under "Crane kit"); K10 removes the core copies and the command ids `file.example_crane*`.
- Not done yet: gate runner over the kit example root (novo-examples gates run `examples/` only), so the kit examples have no scorecard row until K10 moves the golden/scorecard wiring.
- Traps: `cargo fmt --all --check` before pushing (scripts/fmt.sh alone missed an import order); kit-only diffs select no QA scenario (`addons/*` none in qa/gates/selective.map); qa-gate chunks in the foreground (a background run dies when the turn ends).

## 2026-12-11 (K10a)
- Gate runner: `ExampleSpec` has a boxed builder (`BuildFn`) and an optional own folder (`dir`, `ExampleSpec::folder`) for goldens, walkthroughs, cabinet notes and README; `novo_examples::external_registry(repo)` lists the examples of `addons/*/pack/data/examples/*` as specs, leaving out ids the program's own registry still has. Nothing changes on the scorecard until K10b removes the crane examples from the program; then the two kit examples take over their rows. The docs gate counts an add-on example's card as its Start centre entry.
- K10b: core stops embedding and registering `crane-cabinet`/`crane-simulation` (spec.rs include_str!, registry.rs, gallery/crane*.rs, actions/centres/commands `file.example_crane*`, command snapshot, start_preview, tests and scenarios 762, 26103, lessons registry, examples/baseline.txt). Full gate, Main A and Main B. K10c: template-crane after K11.

## K10b (core stops carrying the crane examples)
- The program no longer embeds `crane-cabinet` and `crane-simulation`: spec folders, builders, registry rows, Start centre rows and the commands `file.example_crane` / `file.example_crane_sim` are gone. Users find the examples through the crane kit add-on (Start centre / File > Templates and examples cards and Ctrl+K "Open example: ...").
- The scorecard, gates and cross-example tests read them from `addons/*/pack/data/examples` through `novo_examples::all_examples(repo)`; baseline rows are unchanged.
- QA: new step `install_addon FILE`; fixture `qa/fixtures/addons/crane-kit-0.1.0.kcaddon` (scripts/gates/crane-kit.sh fails when it is stale: rebuild with scripts/build-crane-kit-addon.sh and copy). 17 scenarios install it first.
- Known: 1809/1809b are red on main as well (same five findings).
- K10c (`template-crane`) waits for K11 (configurator).

## K11 (crane configurator A, first slice)
- Engine: `novo_drive::sizing::crane_config` (`size_crane`, `CraneInputs`, `Assumptions`, `CraneSizing::report`) chains rope pull and selection, hoist power and holding brake, trolley and bridge travel sizing, rail wheel loads and the duty group. Every line is tagged exact or estimate and `TableStatus::Unverified` while the class tables and coefficients are unchecked (EN 13001, EN 15011, ISO 4301 not yet supplied). Seven hand-calculation tests.
- Generator `generate.crane_configured` (generators.rs, app `addons/content.rs` `run_generator`, `example/mod.rs` `new_crane_configured`): builds the crane template for the chosen drives and a second hoist, writes `crane3d.span_m`, `crane3d.runway_m`, `crane.config.capacity_kg`, `crane.config.group` and `crane.config.report` as project properties and opens a "Crane sizing" window.
- Kit: `data/wizards/configure-crane.wizard.toml` (15 fields, 4 sections) and the card `data/templates/crane-configurator.template.toml` ("Overhead crane (configurator)"). Scenario 27830/27830b. Fixture crane-kit-0.1.0.kcaddon rebuilt.
- Wizard windows now scroll and a number field no longer stretches to the rest of the form (it did when the form had several numbers).
- Not yet (K11 follow-ups, K12): the sizing is not yet used to pick parts or cable sizes, the hoist/travel drive generators ignore the sized motor power, anti-collision and load-display options, control (radio/pendant) choice, a window that reopens the report later (K12 duty class and motor check B will read `crane.config.*`), `template-crane` leaving core (K10c) once the configurator covers what the old template window does (options window `template/crane_window.rs`: hoist units and drive kinds are covered).

## K10c (crane template leaves core) MERGED #2825
- `file.new_crane`, the New crane project window and the `template-crane` row/example folder are gone; the generators stay in core and the kit wizard calls them (it now asks for Hoist units 1 to 4). Guard scenario 27840/b.

## K12 (duty class and motor check B)
- Engine: `novo_drive::sizing::duty_check` (`check_duty`, `DutyInputs`, `DutyAssumptions`, `DutyCheck::report`): duty groups from the tables (unverified), starts per hour, and the hoist motor's winding rise over a repeating four-run lift cycle (up and down loaded, up and down empty, average stroke half the lifting height) with the existing two-node `MotorThermal`, until the temperature repeats. Losses split into a fixed share and a share with the square of the load. Model, labelled so; six tests incl. a hand calculation of the motor load.
- Generator `generate.crane_duty_check` (`opens_project: false`: report only), kit wizard `check-crane-duty` and template "Crane check: Duty class and motor check" (new optional template field `verb`; the Ctrl+K row then reads "<verb>: <name>" and no project is left). "Use the open crane project" reads `crane.config.*` (the configurator now keeps every answer and the sized hoist motor); off, typed answers. The report opens in a window titled "Crane duty check" and, for a project, is kept as `crane.duty.report`.
- Scenario 27850/b. Not yet: brake heat per stop and a check of the travel motors; contactor starts limit is a plain number (240 per hour); thermal limits are generic until real motor data.

## K13 (crane safety function set and set coverage)
- Kit file addons/crane-kit/pack/data/safety/crane.safety-set.toml: 11 functions (emergency stop, hoist upper and lower ultimate limit, overload, slack rope, travel end limit, buffer contact, brake monitoring, hoist safe torque off, anti-collision, radio loss) with starting risk graph values, stop category, reset and three blocks each. Starting values to confirm, not a risk assessment.
- Core: novo-checks safety_set::coverage compares any add-on set with the project's functions (not added, parts not bound to a device, level not met/unrated); shown as "Set coverage" lines in Check > Safety functions, only for sets with at least one function added.
- Scenario 27860/27860b (fails on main). Not done: deeper wiring checks (channel separation, feedback contacts, reset bypass) stay with the safety circuits lane.

## K14b (jib crane example: hoist and slewing)
- Kit folder addons/crane-kit/pack/data/examples/jib-crane/ (spec, goldens, walkthrough radio-drive.json with 26 checks, README), generated from crane-simulation by addons/crane-kit/tools/gen_jib_crane.py (crab, second travel, its radio block, relays, limits, cable and 3D axes removed; the bridge drive becomes the slew drive, a two-motion radio profile generic-radio-2x2 is embedded). Six pages, 39 devices, 197 wires, auto entries (4/4), gates G-build/checks/wiring/parts/heat/sim/golden/outputs/docs done, G-cabinet partial (plate fill 16 %, under the 20 % rule: same as the sibling crane examples; the fan-pair box comes from the heat sweep).
- Slew machine data are the `trav_*` properties read as an equivalent linear axis on the slew ring pitch circle (radius 1.0 m, 50 t equivalent mass, gear 150, limits plus/minus 4.5 m): an estimate, labelled so in the README. The 3D crane picture shows the hoist only (no slew picture yet). Slew brake and slip ring are not drawn.
- Scenario 27872/b (open from Ctrl+K with the kit; fails on main). Fixture qa/fixtures/addons/crane-kit-0.1.0.kcaddon rebuilt (scripts/build-crane-kit-addon.sh).
- Not done (needs files outside the kit, so left to the coordinator): crane_kit_examples.rs IDS, examples/baseline.txt row, a live-run QA scenario (radio, hoist, slew) with pixel clicks.
