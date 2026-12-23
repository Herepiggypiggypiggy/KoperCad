# PLC analog loop wizard (PLC kit T8): handoff

Paused 2026-12-23 at the coordinator's request (session cap). Branch `claude/project-thread-qfi850`, no PR yet.

Done: `novo_examples::analog` (budget in `mod.rs`, drawn cabinet in `draw.rs`), tests
`cargo test -p novo-examples --test analog_loops` (12 pass, hand-calculated), three new symbols in both packs
(3-wire and 4-wire transmitter, signal isolator), letter table and EPLAN table rows;
`cargo test -p novo-symbols -p novo-interop` passes.

Next:
1. Generator `generate.plc_analog_loops` in `novo-addons/src/kit_content/generators.rs` (add own entry only).
2. `run_plc_analog_loops` in `novo-app/src/app/addons/content.rs`: open the built project, show `report()` in the
   sizing window titled "Analog loop budget", keep it as property `plc.analog.report`.
3. Wizard and template under `addons/plc-kit/pack/data/`, README line, test in `novo-tests`.
   Wizard words: card `generic` / `siemens_ai8_hf` (`AnalogCard::from_word`).
4. QA scenarios from number 28640 at 1366 and 1920, check_layout (drawing not yet looked at in the app).
5. Fixture rebuild only after PLC kit PRs 3284 and remote I/O have merged (agreed with the PLC kit thread).
   Do not touch `lineup.rs` beyond that, `lineup/*`, `spec.rs`, `build.rs`, plc-station wizard, scenarios 286xx below 28640.
6. clippy, workspace tests, PR.

Data: Siemens 6ES7531-7NF00-0AB0 input 25 + 42 ohm, 100 kohm, 0.1 %; Phoenix 2902014 > 19.5 V, 68 ohm + 0.7 V,
600 ohm, 0.05 % (links in `analog/mod.rs`). Everything else is marked estimate.
