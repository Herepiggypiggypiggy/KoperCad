# 3D worker handoff (2026-12-08)
Branch claude/project-thread-49oq5b, one PR (see PROGRESS.md). Code: crates/novo-app/src/app/view3d/scene_job.rs (Key, Request, build, SceneJob), the `if stale` block in view3d/mod.rs frame fn, tests in scene_job_tests.rs, QA scenario qa/scenarios/2541-*.
Design: `build` is the pure part both paths run (routing, wires, facts, fills, scene, surface devices, tints, build-order steps). Window-thread part on landing: models plan/apply, layers, hidden, assembly, refresh, library ensure/prune. Background only when the last build took over 25 ms (BACKGROUND_FROM_MS) so small cabinets and tests stay synchronous. A result with a stale Key is dropped; a panic falls back to a synchronous build.
Resume: `cargo test -p novo-app --lib view3d`; scenario needs target/scale600.novo (scripts/scale-bench.sh --size large --only generate --save-project target/scale600.novo).
Trap: while a job runs `mode.built` may be one revision behind; readers must tolerate it.
