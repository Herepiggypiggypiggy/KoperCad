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

## Next: site tier (very large)
Waits for multi-section cabinets (#2664, +CAB1..N) so one project can span several sections; keep it distinct from that PR's "Site cabinet" example. Plan: incoming + main breaker, busbars, transformers, ~60 feeders incl. star-delta/soft starters, PLC cards, safety, terminals, cable entries, cooling. Generator: `scripts/examples/gen_feeder_plant.py <preset>`; add a preset per tier and register everywhere the hall is (actions.rs, gallery, registry, spec.rs, workflow commands/centres/language, theme presentation, IA doc, baseline, scenario). Trap: golden files go stale when the planner changes: run `kopercad-cli example update-golden <id>` only for examples you own, and keep `golden-outputs.sh --check` at 14/14. Disk fills: delete target incremental dirs.
