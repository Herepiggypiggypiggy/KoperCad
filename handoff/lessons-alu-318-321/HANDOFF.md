# Handoff: lessons ALU-318 and ALU-321

Branch `claude/project-thread-cgu6zd` (kopercad), commit author KoperVonk. Files: `assets/lessons/alu-318-*`, `alu-321-*`, lines in `paths.toml`
(`alu-318`, `alu-321`), `programmes.toml` (`path =` on ALU-318 and ALU-321), `claims.toml`, `baseline.txt`, claims test
`crates/novo-examples/tests/alu_lessons_claims.rs`, this folder.

Resume: `cargo build -p novo-app -p novo-cli` (one shared CARGO_TARGET_DIR), `kopercad-cli lesson lint --warnings`, `lesson quality --strict`,
`lesson drift <id>`, `cargo test -p novo-examples --test alu_lessons_claims`, `cargo test -p novo-app --lib every_shipped_lesson` after
`touch crates/novo-app/build.rs`. QA walks: `kopercad-cli lesson qa <id> --number <n>` (numbers 4000 to 4099 are for lesson walks; this thread should use a free block, see PROGRESS).

What is written: see ROADMAP.md. What the app must build: SPEC.md (upgrade map at the end).
Traps: the example tags are long (=PMP+FLD-M1), the lessons say -M1 and the check line quotes the long tag; the Electrical inputs window has no anchors, so its steps are
`manual` reading steps; the example's own heat result says drive U1 is too hot (the example, not the lesson); "wrong zone" in the issue list is a cabinet layout word, not an explosion zone.
Do not push after the PR is READY; follow-ups go in a new PR from main.
