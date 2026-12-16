# Palette, selection and lesson anchors: handoff

Branch claude/palette-selection-anchors (from main 5b17b1a). One PR with the items in ROADMAP.md.

Where the code is:
- Palette: crates/novo-workflow/src/palette.rs (`names`, `plain_words`, `STRONG_MATCH`), test palette_quality.rs.
- Shift-click: crates/novo-editor/src/view.rs (`selecting_more`), test in app/lesson/verify_terminals_tests.rs.
- Anchors: ids in learn/mod.rs ANCHORS and learn/labels.rs ANCHOR_LABELS, registered with `cabinet::bar::note_rect/note_ctx/note_rect_in`; frame.rs drains them at the end of every frame, so any window may use them.
- Waivers: crates/novo-checks/src/waiver.rs (`WaiverRecord`, `waive_with`), UI in app/checks.rs.
- Signals outline_rename_started / outline_renamed: app/outline/mod.rs.

Regenerate after adding anchors or signals: `UPDATE_ANCHORS_DOC=1 cargo test -p novo-app anchors_doc` and `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current`.

Traps: the QA gate runs when scene_dump or UI changes; after a cargo test build touch crates/novo-app/build.rs.
