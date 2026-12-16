# Group B notes: ALU-305 fieldbus lessons (writer B)

Lessons (all in assets/lessons/, ids alu-305-*): io-list-spares (ready candidate), profinet-topology (draft), io-link (draft), remote-io (draft).
Gates run on the files: `lesson lint --warnings` (only cross-group `next` error: remote-io next = alu-305-ground-loop, group A's id; fix when A lands), `lesson quality <id> --strict` 0 findings for all four, scorecard grade 66 each (finished missing, claims missing until claims.toml lines are added, current missing while draft).
Walk scenarios generated: 4320 io-list-spares, 4321 profinet-topology, 4322 io-link, 4323 remote-io (qa/scenarios/). Not run (no GPU in this session).
Claims tests: crates/novo-app/src/app/lesson/claims_alu305b_tests.rs, mod line added to lesson/mod.rs (`#[cfg(test)] mod claims_alu305b_tests;`).

## What works today, per lesson
- alu-305-io-list-spares (base @example:plc-cabinet): report.io, page jump, place a push button, `to plc` uses a spare channel; predicts for spare share, NC stop wiring, PNP/NPN. Everything is real engine; flip to ready after replay (see PROGRESS below) and finished.json.
- alu-305-profinet-topology (base @example:emc, ring CPU P1-node P1, node P2-CPU P2 already wired): select node, five predict steps on the PI guideline numbers. Draft because the topology page and checks do not exist.
- alu-305-io-link (base plc-cabinet page 4): page jump, select -B1, six predicts with worked loop resistance. Draft: GAP step.
- alu-305-remote-io (base plc-cabinet, cable =PLC-W2 12 cores 25 m): cables drawer read, place remote_io node (alias rio), Add PLC card dialog with Station (manual, dialog fields are not scriptable), I/O list station section starts at byte 0. Draft: GAP step.

## GAP list for the coordinator (feature, lane, exact need)
1. Fieldbus topology page with checks (B1 to B3): topology page object with controller, switches, devices, port-to-port links, cable type + length per link; checks: copper link over 100 m, line depth against the PI table by update time and switch type (7/14/28/58 store-and-forward, 64/100 cut-through; 45 recommended), MRP ring needs exactly one manager and every node MRP-capable, device name unique and valid (a-z 0-9 hyphen, label rules, not port-xyz), network load bands (20/50 %), shield bonded at the cabinet entry.
2. IO-Link (B1 to B3): master and hub symbols, I/O list rows per port, checks: link 20 m AND loop resistance (6.0 ohm at 200 mA, 1.2 ohm at 1 A), class A/B port pin use, parameter server (data storage) flag per device.
3. Remote I/O (B1 to B3): `plc.to_plc` cannot choose the target card or station (takes the next free channel of any card); a "move section to station" edit; fail-safe / substitute value per remote output; cables-saved readout (cores and metres) from the cable list; Add PLC card with station through a command argument or scriptable dialog (today manual).
4. Scorecard: `finished` column should be n/a for lessons that only predict and read (W23, open for the scorecard owner).
5. QA generator: `page` jump steps are listed "not by real input" (palette typing of `page N`); harmless.

## Lines for the lead to merge
programmes.toml, course ALU-305: `path = "plc-analog-fieldbus"` (paths.toml, group A first, then B): lessons = [<A: alu-305-analog-loop, alu-305-analog-shield, alu-305-ground-loop>, "alu-305-io-list-spares", "alu-305-profinet-topology", "alu-305-io-link", "alu-305-remote-io"].
claims.toml [claims]:
alu-305-io-list-spares = ["crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_spares_lesson_quotes_the_spare_rows_of_the_plc_cabinet", "crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_spares_lesson_quotes_the_stop_signal_as_a_break_contact"]
alu-305-profinet-topology = ["crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_topology_lesson_quotes_the_line_depth_table_and_the_load_bands", "crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_topology_example_has_the_ring_the_lesson_describes"]
alu-305-io-link = ["crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_io_link_lesson_works_the_loop_resistance"]
alu-305-remote-io = ["crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::the_remote_io_lesson_quotes_the_machine_sensor_cable", "crates/novo-app/src/app/lesson/claims_alu305b_tests.rs::a_new_station_counts_its_own_bytes_from_zero"]
baseline.txt: run `kopercad-cli lesson baseline --update` once after all groups landed. quality-baseline.txt: no lines needed (all strict clean).
Cross-group ids used: remote-io `next = alu-305-ground-loop` (group A), io-list-spares `needs = plc-io` (exists).

## Open items / findings
- Replay and walks pending: see PROGRESS in this file's bottom section.

## Results (final, fork B)
- Replay from own solve: all four lessons replay (io-list-spares all Ticked; profinet/io-link Ticked or Reading; remote-io Ticked except add-station = Manual).
- io-list-spares: step 8 was split into list-open + list-again (the Inspector docked under the Learn card at 1366x768 pushed the predict buttons off screen). Real-input walk 4320 now passes at 1366x768 and 1920x1080 (screenshots viewed). Status `ready` (finished.json not generated).
- 4321–4323 stay `draft`: draft lessons are hidden from the palette, so the real-input walk cannot open them (click_device fails on "No project open"). Replay covers them.
- App change (lead must know): `crates/novo-app/src/app/learn/mod.rs` `open_lesson_project` got arms `"plc-cabinet" => open_plc_example()` and `"emc" => open_emc_example()`; before, `@example:<id>` only opened roller-door and add-on examples.
- Finding: the placed button gets tag `=PLC+CAB-S1`, which clashes with `=PLC+OP-S1` (W35 style).
- remote-io `next = alu-305-ground-loop` needs group A's lesson of that id to exist.
- Group C `alu-308-metering-ct/close-loop` fails the fresh-app replay.
