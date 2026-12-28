# Performance and stability (T15)

What is measured, where the limits are, and how to run it. Ready-for-use items 4 and 5: a 500-page project opens in under 5 s, one edit takes under 50 ms, pan and zoom stay smooth, heat and 3D never freeze the window, 20 hours of mixed use without a crash, autosave recovery works.

## Engine budgets (nightly on main and on demand)
`scripts/scale-bench.sh --size large --budget` builds a 600-page project (2,676 devices, 8,500 wires) and fails when a step is over its budget (`BUDGETS` in `crates/novo-tests/examples/scale_bench.rs`). Workflow `.github/workflows/perf.yml`, job "speed budgets", nightly on main and by hand (not on pull requests; see `docs/testing/ci-tiers.md`). Limits are about four times the figure measured on the reference container, so a slower shared runner passes and a real regression (quadratic work, work per frame) fails.

Measured at 600 pages (release, one container): open file 101 ms (budget 3 s), one edit 0.7 ms and undo under 1 ms (budget 50 ms), autosave of one edit about 7 ms (250 ms), design checks 0.6 s (3 s), PDF of all pages 0.6 s (1.5 s). The edit figures are the model only; the frame cost of the UI is below.

## Frame budgets per view (slow laptops)
One UI pass (the program's layout and paint of a frame, without the graphics card or the wait for the screen) has a budget per view. The table is `BUDGETS` in `crates/novo-app/src/app/frame_budget.rs`:

| View | Budget |
| --- | --- |
| Schematic | 33 ms |
| Cabinet | 33 ms |
| 3D | 50 ms |
| Reports | 50 ms |
| Commissioning | 33 ms |
| Learn | 50 ms |

In the running program a pass over budget is written to the log (at most one line per view per 30 s) and counted in Help > Copy problem report. The first 10 frames of a run are not counted.

`app/frame_budget_tests.rs` draws every view of the shipped motor starter headlessly and fails when the median of 11 frames is over the budget times 4 (the test build is not optimised) or times 2 in a release test run. On the reference container each view measured under 5 ms, so the test only catches work that runs away; it says nothing about large projects or the graphics card.

The same file checks that an idle view stops drawing: after settling, each view of the example must ask for its next frame no sooner than 100 ms later (measured: seconds), so a laptop on battery is not kept busy. Views that move on purpose (the live view, a running simulation) are not part of it.

Preferences > Animations > Light draws moving things (fans, live flow, the 3D spin) 15 times a second instead of 30, for slow computers.

## Soak test
`crates/novo-tests/tests/soak.rs`. Random mixed work: moves, retags, undo, redo, autosave, save, and a crash with recovery about every 40 steps. Checks:
- the dirty flag never says clean while the project differs from the saved file;
- recovery after a crash returns the work whole;
- edit p99 under 50 ms (release);
- memory after the first third of the run grows by less than 64 MB.

The short version runs in `cargo test` (600 operations, about 4 s). The long version runs nightly for 10 minutes (perf.yml, job "soak test", report as an artifact) and by hand: `KOPERCAD_SOAK_SECS=3600 KOPERCAD_SOAK_FEEDERS=300 cargo test --release -p novo-tests --test soak -- --ignored --nocapture`. A 90 s run at 600 pages: 3,250 operations, 88 crash recoveries, no growth after warm-up (159 MB to 145 MB).

The soak drives the model, storage and autosave. It does not drive the window: the 20-hour GUI run needs the QA runner with a GPU and stays on the Windows run list.

## Dirty-flag audit
`crates/novo-core/tests/it/dirty_flag.rs`: 40 random histories (edit, amended step, undo, redo, save, history limit, cleared history). Result: `Document::is_dirty` is sound; it never hides a difference from the saved state. Note for anyone comparing project JSON: undo does not give back the id counter (`next_id`), so compare without it.

## Background execution
Already off the window thread: design checks (`app/checks.rs`), heat and CFD runs with cancel (`app/heat/*`, `novo-cfd` scheduler), parts import and health, interop imports, Ask Claude, drive and crane loads, busbar calc.
File > Export PDF (command `export.pdf`) now writes on a worker thread when the project has more than 1,500 symbols and wires (the same threshold as the design check); a toast says it started and another when the file is written. Small projects write on the spot as before, so the saved-file, replace and message rules did not change. The Export PDF with options dialog button and the print preview's save button do the same. The single-page export, the handover pack and the plot-set batch still write on the window thread. QA scenario 2540 (slow, needs `target/dense5000.novo` from the `dense_page` example) checks the person-visible outcome; `pdf_background_tests` checks that a worker was used.

Still on the window thread and measurable at 600 pages: the 3D scene of the cabinet shown (45 ms, built once per project revision; the "3d scenes (all cabinets)" benchmark row is a stress sum over 29 cabinets, 1.3 s, and no app path builds them all at once), report builds (up to 90 ms each), single-page PDF, handover pack and plot-set batch. The 3D scene build per revision is measured by the benchmark row "3d rebuild after an edit" (route the project plus one cabinet, 57 ms at 600 pages, budget 400 ms); moving it to a worker is designed in `handoff/perf-stability/3D-WORKER-DESIGN.md` for the 3D lane.

## Crash capture
Exists already in `novo-app/src/diag.rs`: rolling log, panic hook writing a crash report, report text for testers, all under `%LOCALAPPDATA%\KoperCAD\logs`, nothing sent, no admin rights.
