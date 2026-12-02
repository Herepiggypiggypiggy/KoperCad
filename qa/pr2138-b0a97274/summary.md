# M-P evidence

Head code b0a97274 (HEAD.txt has the full sha), source at git b0a97274, 1366x768 and 1920x1080.

- Head sweeps (assembly, handover, commissioning, standards, safety, workshop, languages): all pass, except scenario 70 at 1920x1080 (`iec/safety/light_curtain_rx` not found), which fails the same way on clean main 5dbcade6 (not this PR). Assembly, languages and the empty-project scenario were re-run on the final head: 6 of 6 pass.
- New scenarios 2233 (Languages window: one "?", column fits) and 2234 (empty project: "Nothing to report") pass; both fail on clean main (2233: the sentence is on screen; 2234: no message).
- Unit tests: `a_cable_core_is_run_with_its_cable_and_never_cut`, the doubled "Left out" check in the handover test, `an_empty_project_writes_no_commissioning_safety_or_standards_file`. `cargo test -p novo-reports` 361 pass; `-p novo-app --lib` 2573 pass (the lesson tests need `touch crates/novo-app/build.rs` first, a stale embedded lesson set). Full workspace run is left to CI (runner disk).
- Where to find: File > Languages; Ctrl+K "Export assembly checklist"; Handover package contents; Commissioning, safety sheets and standards exports on a new empty project.
- Not in this PR: REP-336 first-use hint, Workshop pack toast naming skipped steps, Dutch "My reports" sheet name, CLI overwrite note (listed for later).
