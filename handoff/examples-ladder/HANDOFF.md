# Examples ladder: handoff

Branch: claude/project-thread-q924ss. PR: 2662 (even: even lead, Main A). Code sha for evidence: aa634357.

State: ventilation unit and water treatment plant are built from specs under `examples/`, registered in
`crates/novo-examples/src/{spec,registry}.rs` and the app (actions, gallery, start preview, workflow commands
`file.example_ventilation` / `file.example_water`, Dutch aliases, presentation rows, IA doc). Goldens, walk-through
`walkthroughs/start-stop.json`, QA scenarios 26240 and 26241, baseline rows written.

Regenerate: `python3 scripts/examples/gen_feeder_plant.py <preset>` writes `examples/<preset>/` including the
walk-through; then `kopercad-cli example update-golden <id>` and, if gates improved, `example baseline --update`.
The spec files are the product; the script only saves typing.

Traps:
- Tags: Q10 / Q0 / G1 belong to the supply block, so feeder numbers start at 11.
- The supply block draws cable `-W0`; do not list it under `[[cable]]`, only as `[[cable_part]]`.
- Contact pin numbers follow creation order per device (K contacts 13/14 then 23/24; one emergency stop per page with
  contacts 11, 21, 31).
- The verify command uses the embedded spec: rebuild `kopercad-cli` after regenerating.
- Scale limit: more than ~200 wires in one enclosure fails (OverfullDuct), see ROADMAP.md.

## State 2026-12-10: site tier built
Process site (#2729 merged): preset `process-site`, 8 then 9 sections via `main_sections` in `gen_feeder_plant.py`, `Spec.cur` gives the section's tags/strips/pages. Opening it blocks the UI ~55-70 s (heat sweeps; own thread owns the freeze); QA scenario 26243 sets `@env KOPERCAD_QA_READ_TIMEOUT_S=300`.
Star-delta rung (PR 2772): `feeders.star_delta_power/_control/_devices` (tags Q{n}, K{n} mains, K{n}1 star, K{n}2 delta, K{n}3 timer), kind "stardelta" in a group (`SD11`), one power page and one control page (own bay emergency stop) per starter; walkthrough `walkthroughs/star-delta.json`. Section +CAB9 of the process site holds three 11 kW compressors (51 motors, 45 sheets). Guard scenario 26250.
Next rungs (own PRs from main): PLC and I/O section, safety relay chain. Do not edit the Site cabinet example (inter-section wiring thread owns it).
Traps: a command label change moves command-table snapshot, IA doc (UPDATE_IA_MAP=1) and golden-outputs hash; `cargo test -p novo-app` takes two filters never (one name only); scorecard tests take ~6 min; disk fills, use CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0.

## State 2026-12-11: PLC rung
Star-delta merged (#2772). PLC and I/O (own PR): section +CAB10 of the process site via `feeders.plc_section` (CPU A1, DI16 A2 pump running feedback from the third contact of each drive contactor in other sections, DI8 A3 field switches on strip X1, DQ8 A4 valves and lamps, AI4 A5 transmitters), `Spec.plc_card/channel` in specgen, golden `io.csv`, G-plc done (36 channels, no missing or duplicate address). Label now "ten sections, 51 motors, PLC". Next: safety relay chain (cog `safety-relay-2ch` from examples/crane-simulation, area supplies +24V.S1..S4).

Safety relays (own PR): section +CAB11 via `feeders.safety_area`, area supply as interruption `AREAn.24V` (not a feed: feeds with a potential are sources in the sim), walkthrough `safety-chain.json`. Next rungs on the process site are owned by this thread; the Site cabinet example is not (inter-section wiring thread).

Ladder status 2026-12-18: star-delta, PLC and I/O, and safety relays are all merged. Open on the process site: the 4 PLC supply wires that no terminal strip carries (budget 4 in `example_cabinet_clean`; numbers only go down); a Learn lesson for the safety chain; the Python generator is out of date against the Rust one. Traps: after a merge of main only the golden files (`summary.txt`, `wires.csv`) conflict, take main's and run `kopercad-cli example update-golden process-site`; the golden check script needs `GOLDEN_ALLOW_CHANGE=1` when an output changes on purpose; /home/user/kopercad/target can grow to 46 GB, delete it when the disk is full.
