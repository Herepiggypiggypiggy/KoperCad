# T15 Performance and stability: roadmap
Scope: benchmark budgets in CI, background execution for heavy jobs, dirty-flag audit, automated soak test, local crash capture (exists in diag.rs).
Done (PR 1): budgets in CI (perf.yml), edit/undo budget 50 ms, soak test (short in tests, long nightly), dirty-flag audit test, docs/PERFORMANCE.md.
Next: move PDF export of all pages and all-cabinet 3D scene build to a worker with a pill; GUI soak on the Windows runner (frame budget with real GPU); per-frame UI budget in CI via QA scenario 40.
Open: real-GPU frame numbers on Windows hardware (the owner's list).
