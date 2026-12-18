# Part numbers on the drawing: handoff

Branch claude/project-thread-oh1266, PR 3027 (kopercad).
Code: novo-core `Project::part_number_text`; novo-canvas model/labels.rs (`part_number_lines`, `SHOW_PART_KEY`), model/notes.rs (`place_part_labels`, two-line fallback), scene.rs (`part_slots`); novo-editor `hide_part_number` and `picked_part`; novo-app app/part_number.rs, Preferences row, Inspector switch, commands `part.numbers_*`.
QA: scenarios 3027, 3027b..h; scene dump tokens `parts_drawn` and `text_conflicts` (exact token ends in `end`).
Traps: wires are drawn after symbols, so part labels are placed again after the wires; the symbol's own labels sit between the tag and the part label (use `slot.labels`, not index 1); expect_scene is a substring match.
