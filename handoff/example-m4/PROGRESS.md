# Progress: M4

- 2026-12-08 19:xx UTC: MCC exported to a spec; G-wiring done (3 overlaps fixed with junctions), 5 entries, walkthrough (17 checks), goldens, README, scenario 26172; G-cabinet and G-heat stay partial (fill 32 %, heat margin 2.3 K, 27 of 30 devices with a limit).
- 2026-12-08: starter catalogue: `max_ambient_c` (estimated) for 15 parts; goldens of roller door and pump station rewritten because the project JSON changed.
- 2026-12-08: EMC as a spec: all 11 devices have parts, G-parts done, G-sim done (pump starter walkthrough), goldens, README, scenario 26173; G-checks (2 warnings) and G-wiring (10 open pins) left as documented.
- 2026-12-08: templates: README, goldens and Start centre command ids; G-docs and G-golden done for all three.

## 2026-12-09 final
Head db6cd015, evidence qa/pr2624-db6cd015/ on the mount (head, main, guard-head, guard-main, compare PASS, golden.txt, scorecard). CI green. Superseded: qa/pr2624-5d954e01, qa/pr2624-f299575c await delete OK.

## 2026-12-09 follow-up PR 2654 (partial cells)
- MCC heat done (builder gives terminal strips a 100 C planning limit). EMC fully wired (remote I/O ring, RS-485 node, drive motor on X2, transmitter loop on X3), heat, parts done.
- Spec files describe PLC cards: `[device.plc]` (station, slot, start_i, start_q, channels), article `text_props = { "plc.channels" = "AI4" }`, symbol `channel = "AI 0"`, `signal`. EMC analog input is a real card, checks and G-plc done.
- Templates have their own gate cells (gates/measure.rs `template_*`): open pins only on library circuits, numbered wires, checks that find only those points, circuits solve. Template builders number new wires.
- EMC cabinet stays partial with `note` in examples/emc/cabinet.toml shown on the cell (600x1000, 14 % fill, 2.3 K margin).
- Still open: G-visual cells need a QA run given to the gate (`--evidence`), MCC/EMC cabinet fill, parts for templates are the project's choice.
