# The building and installation kit add-on

An optional add-on (`building-kit-<version>.kcaddon`, add-on API 3), never bundled with the installer, the zip or
latest-build: people install it from the catalogue (File > Add-ons > Available). Plan:
`handoff/kits/building-kit-plan.md`, rule table `building-kit-rules-nen1010.md`.

## What it holds today (0.3.0)

| Where in the app | What |
| --- | --- |
| Ctrl+K, "Distribution board wizard" (also the template card) | Room and load list, supply and earthing answers in; a complete board out: main switch, the selective RCD of a TT supply, group RCDs, breakers or RCBOs, terminals, cables, phases, wiring pages, a sized cabinet and the generated report pages. Engine: `novo_examples::board` (`plan`, then `spec`), command `generate.board_from_room_list`. |
| Ctrl+K, "Board check" | Reads the answers the wizard kept (`board.config.*`): demand against the main fuse, phase balance, short circuit against the breaker rating, the 30 mA rules. Since 0.3.0 it also reads the drawing, on any open board: the program's disconnection time per circuit (supply Ze, cable lengths, breaker and RCD times) and its residual current rules. Ze and the earth electrode RA are planning values (wizard fields) until measured. Command `generate.board_check`. |
| Ctrl+K, "Board documents" | Writes one Excel workbook of the open board next to the project: circuit schedule, schedule per room, group devices and the user card for the board door. Read from the drawing, so it follows hand edits. Command `generate.board_documents`. |
| Ctrl+K, "Charging points" | Adds vehicle charging points to the open board in place (one undo step). The points share what the main fuse leaves after the other circuits (static load balancing); the message names the limit to set in each charger. The usual minimum charging current of 6 A is an estimate, no charging standard is held. Command `generate.board_charging_points`. |
| Ctrl+K, "Inspection report" | Writes the inspection report of the open board as one Excel workbook: your measured insulation, loop impedance and residual current trip per way next to the loop impedance the program calculated for the farthest point. Insulation and trip values are judged only against limits you enter; the standard's limits are not held. The measured values are kept in the project. Command `generate.board_inspection`. |
| Ctrl+K, "Add a circuit to the board" (0.3.0) | Adds circuit rows to the open board from the board wizard, which keeps its room list and answers in the project (`board.input.*`, `board.rows`); the board is planned again (groups, phases, cables, cabinet) and drawn as a new project that replaces the open board. A board with changes of your own since it was drawn is not touched: the wizard refuses and says so, so no work is lost. Command `generate.board_add_circuit`. |
| Start centre, add-on cards (File > Add-ons > Building kit) | `apartment-board` (one phase, group RCDs) and `house-board-ev` (three phases, mixed policy, heat pump and vehicle charger). Both are what the generator writes; a test (`crates/novo-examples/tests/board.rs`) fails when a folder differs, `BOARD_KIT_WRITE=1` rewrites them. |
| Factory builder | Five machine modules (`pack/data/modules`), one per board type. Since 0.3.0 the board generator runs on a site (`into_site`, default answers draw the apartment board). |

Content threads only add files under `pack/data/`; `scripts/build-building-kit-addon.sh` writes the `[[contribute]]`
tables (examples, templates, wizards, machine modules).

## Rules in the planner and where they come from

Verified means read in our own-words summaries of NEN 1010:2020+C1:2024 (`handoff/norms/nen-1010-*.md`, private).
Estimate means a planning value: the device standards (IEC 60898-1, 61008, 61009), NEN 3140 and the licensed ampacity tables are not held.

| Rule | Status |
| --- | --- |
| 30 mA device on sockets up to 32 A (411.3.3), on every lighting circuit of a dwelling (411.3.4), own device for a vehicle charger (722) | verified |
| IB <= In <= IZ (433.1), minimum 1.5 mm2 for lighting and fixed power (524), voltage drop of the whole installation at most 5 % (525) | verified; the 3 % given to a final circuit is a planning choice |
| TT: selective device ahead, RA at most 166 ohm with an RCD (411.5, Dutch addition) | verified |
| Cable current from the program's own table set (reference method B2, 30 degrees C, no grouping) | estimate (cells unverified until a licensed copy is loaded) |
| Wire inside the board from the breaker's rating (IEC 60204-1 table the Check already reads) | as the Check |
| Breaker let-through energy (`let_through_i2t`, A2s at 6 kA) | typical planning value from one maker's table (Hager, "B curve / C curve circuit breaker energy let-through values", 6000 A column; [source](https://download.hager.com/hagergroup.co.uk/files_download/Technical_Information/13%20Appendix_3.pdf), rows in `docs/parts/building-kit-let-through-sources.md`). Not read by us from the PDF (the download gave an error page here), so it counts as an estimate: replace it with the data sheet of the breaker you choose. The Calculations window words it "stated by the maker", which is the program's wording for any stated figure |
| Breaker classes, device types (A, F, B), group size of five, diversity 0.6, planning breaking capacity 6 kA | estimate |

Every shipped figure is an estimate with a source line; nothing is called exact.

## Build, check, publish

```
cargo build -p novo-cli
scripts/build-building-kit-addon.sh      # target/addons/building-kit-<version>.kcaddon (unsigned unless KOPERCAD_SIGN_* are set)
scripts/gates/building-kit.sh            # reproducible pack, fixture is current, installs into a throwaway store, never bundled
```

The QA fixture `qa/fixtures/addons/building-kit-<version>.kcaddon` is this package (the app tests install it): rebuild
and copy it when anything under `addons/building-kit` changes.

## Machine modules (Factory builder)

| Module id | What it is | Ports |
| --- | --- | --- |
| `building.board-1ph` | Distribution board, one phase | supply 230 V 25 A in; sockets 16 A and lighting 10 A out; trip contact; heat |
| `building.board-3ph` | Distribution board, three phases | supply 400 V 25 A in; 16 A three-phase feeder, sockets, lighting out; trip contact; heat |
| `building.subboard` | Garage, shed or workshop sub-board | feeder 400 V 16 A in (a distribution circuit); sockets and lighting out |
| `building.meter-cabinet` | Main switch and kWh meter | supply 400 V 63 A in, board feed out, Modbus TCP meter, trip contact |
| `building.lighting-power` | Lighting and sockets section of a hall or shop | 230 V 16 A in; switched lighting and sockets out; 24 V lighting command in, contactor feedback out |

The tests of the modules are `crates/novo-site/tests/building_kit.rs`.

Kinds `pv` (solar inverter, feed-in) and `battery` (battery inverter) are planned for the inverter's AC power; their current is not counted as demand. The residual current device type and the feed-in conditions depend on the inverter's data sheet and the network operator's rules, which are not held: the program says so in a note and plans no residual current device for them.

Kind `induction` (induction hob) gets its own protective device and goes on three phases above 7.4 kW. Heat pump and induction rows carry a note: the residual current device type and the curve for the starting current come from the maker's data sheet, which is not held.
