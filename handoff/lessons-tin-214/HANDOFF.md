# TIN-214 handoff

Branch `claude/project-thread-0mpne7` (kopercad). One PR: engine + tab + five lessons. Read PROGRESS.md for the PR number and head SHA.

Where things are
- Engine `crates/novo-checks/src/energy.rs`; tests `crates/novo-checks/tests/energy.rs`; lesson claims `crates/novo-examples/tests/tin_214_claims.rs` (also writes `finished.json` with `WRITE_LESSON_FINISHED=1`).
- Tab `crates/novo-app/src/app/calculations/energy.rs`; Inspector rows in `app/inspector.rs` (`DEVICE_INPUTS`); `novo-sim` reads `efficiency_pct` besides `efficiency`.
- Lessons `assets/lessons/tin-214-*/`, path `tin-214` in `paths.toml`, course entry in `programmes.toml`, claims in `claims.toml`.
- Lessons are generated from a script I kept out of the repo; edit the TOML by hand from now on.

How to resume
- `touch crates/novo-app/build.rs` after any lesson edit (lessons are embedded), then rebuild.
- `kopercad-cli lesson qa <id> --number 2975x` regenerates the walks; the typed Inspector steps are not by real input in the generator, the committed walks click the row and type (see PROGRESS).
- Gate: `kopercad-cli lesson lint`, `lesson quality <id> --strict`, `lesson scorecard`, `cargo test -p novo-app --lib every_shipped_lesson`, `cargo test -p novo-examples --test tin_214_claims`.

Traps
- A range of the disk: `cargo build -p novo-app --tests` builds every integration test (50 GB); build only what you test.
- The Energy tab shows a motor's profile percent as the flow for the throttle comparison; a profile of 100 percent at full flow is where the drive saves nothing.
- The standby rows count over `8760 - longest profile` hours unless `energy.idle_hours` is stored.
- Price per kWh and hours stopped are project keys edited in the tab; lessons do not tick on them (no project-field check yet).
- The pump-station example had one interruption name (LVL) on three points, which the shipped-project check flags once a lesson ships the example. Fixed with a junction and a second name LVL2 on page 3 (examples/pump-station), goldens regenerated.
- Walks: committed walks use 1366 coordinates; the 1920 variants differ (page tree dock, Inspector lower) and live only in the evidence folder. Clicking a device with click_device starts the wire tool, so walks use coordinates; the first device click after a page change may need a second click.
- Rule W38: every walk ends with expect on the Done step title (done).
