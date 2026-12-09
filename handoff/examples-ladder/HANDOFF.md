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
