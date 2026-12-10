# Curriculum Lead: handoff

State: four lessons in assets/lessons/{first-parts,first-wires,first-supply,first-reading}, path `lea-101` ("Lead 101: First hour") in paths.toml. Old placing-parts, wiring-modes, potentials are retired (replaced_by the new ones). Claims tests: crates/novo-app/src/app/lesson/claims_lead_tests.rs (set WRITE_FINISHED to regenerate finished.json). QA walks: qa/scenarios/28100..28103. Evidence (mount only): /mnt/project-files/curriculum-lead/walkthrough-01/. Walkthrough page: https://claude.ai/artifact/LT9kp3FmNSHoCcDg5gXCs1

Traps:
- Embedded lessons beat KOPERCAD_LESSONS: `touch crates/novo-app/build.rs` after editing lessons.
- Use fresh `--out` dirs for QA runs (stale shots otherwise).
- Name controls with `{ui:id}`, never bold (ratchet test).
- Bases: only @blank, @example, @example:roller-door work.
- Open: first-reading has no finished.json; Inspector squeezes the Learn card at 1366x768.
