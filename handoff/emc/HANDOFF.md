# EMC lead: handoff

State 2026-10-22: plan written in `docs/EMC.md`, plan PR from main on branch `claude/project-thread-1nk995`.
Siblings (rule engine, visualisation) not started yet; the lead asks the coordinator to start them and to register `novo-emc`.
Resume: read `docs/EMC.md`, this folder, then `coordination/threads.md` for session ids.
Traps: clause numbers are unverified; no licensed text; labels Level 0-4 must match the method; use `ui_palette()`; no stacked PRs; route PRs by parity (even Lead A, odd Lead B).

2026-12-10: speed on big projects. Profile with `cargo test -p novo-app --lib profile_emc_frames -- --ignored --nocapture` (prints PERF lines for hall, site, filling). Traps: `novo_emc::field::sources` rebuilds tables per call (use `sources_in` in loops); a badge or list row per finding does not scale, cap or virtualise; scenarios that toggled Hot spots or Exposure map off/on assumed the old defaults.
