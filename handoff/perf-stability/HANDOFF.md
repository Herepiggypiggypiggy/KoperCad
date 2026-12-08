# T15 Performance and stability: handoff (2026-12-07)
Merged: #2528 (budgets in CI, soak, dirty audit), #2535 (File > Export PDF of big projects on a worker). PR 3 (open): the same worker for the PDF options dialog button and the print preview save button, plus QA scenario 2540.
Code: crates/novo-app/src/app/pdf/mod.rs (pdf_in_background, start_pdf_export, export_*_in_background, poll_pdf_export), pdf/options.rs (pdf_choice_target), print_preview.rs (save_preview_pdf background flag), pdf_background_tests.rs, qa/scenarios/2540-*.
Resume: `cargo test -p novo-app --lib pdf_background`; scenario: `cargo run --release -p novo-tests --example dense_page -- target/dense5000.novo 5000` then `scripts/qa.sh --slow --only 2540 --out DIR`.
Traps: the PDF threshold is BACKGROUND_FROM (1,500 symbols+wires) so small projects stay synchronous and every export QA scenario is unchanged. Disk: delete /tmp/tgt/debug before the gate (58 GB once filled the cloud disk). pdf_export lesson tests fail locally on main, pass in CI.
Next: 3D scene build per revision (view3d/mod.rs, 45 ms at 600 pages) off the window thread; GUI soak and real-GPU frame budget on the Windows runner.

## Update 2026-12-07 23:10 UTC
#2548 (options dialog and print preview on a worker, scenario 2540) is READY, lead merges. Not pushing to it.
3D scene build per revision: view3d/mod.rs builds routing, wires, wire facts, duct fill, scene, models, surfaces inside the frame function and writes ~10 fields of `mode`. Moving it needs a design (snapshot project, build everything on a worker, swap the finished bundle in, keep the old scene on screen meanwhile), not a quick edit; it belongs to the 3D lane (restructure lane 4D owner). Cost today: 45 ms per cabinet at 600 pages, once per revision, routing extra only with the wires layer.
