# T15 Performance and stability: handoff (2026-12-07)
PR 1 (#2528, budgets in CI, soak, dirty audit) merged. PR 2: PDF export of big projects on a worker thread (branch claude/project-thread-r1bxec, head in PROGRESS.md).
PR 2 changes: crates/novo-app/src/app/pdf/mod.rs (export_pdf_command, poll_pdf_export, finish_pdf_export, PdfJob), workbench/exports.rs (pdf_job), lifecycle.rs tick polls, run_command.rs "export.pdf", checks.rs BACKGROUND_FROM pub(super), pdf_background_tests.rs.
Resume: `cargo test -p novo-app --lib pdf_background`; `scripts/scale-bench.sh --size large --budget`; soak per docs/PERFORMANCE.md.
Traps: pdf_export lesson tests (`verify_outputs_tests::pdf_export_*`, "lesson pdf-export did not start") fail locally on clean main too and pass in CI: not this change.
Next: 3D scene build per revision off the window thread; options dialog and print preview PDF paths; GUI soak and real-GPU frame budget on the Windows runner.
