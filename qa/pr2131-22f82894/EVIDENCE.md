# PR 2131 evidence

Source at git 22f82894ad6fa676f93468ce2e41a046fd57887f (HEAD.txt). Baseline: clean main f705d73.
- Scenario 61: baseline probe (`baseline-main-f705d73/report-61-probe-fails-at-Cancel.md`) fails at `click_text Cancel` at 1366x768; on this head the full scenario (release build, `report-61.md`) passes at 1366x768 and 1920x1080, pictures in `shots/`.
- Sweep 90 at 1366x768: baseline 93 of 378 not found (`baseline-main-f705d73/report-sweep-90-93-not-found.md`; they start at command 279 when windows left open keep the keyboard); this head `report-sweep-90.md`: 346 ran, 32 unavailable, 0 not found, 0 crashed, 16 S4 overlap notes.
- 1905-big-lists with the files written by `scripts/qa-generate.sh`: passes (`report-1905.md`).
The reports say "source at git" the base commit for the baselines and for the runs built before the final commit: the harness change (`crates/novo-cli/src/qa.rs`) was only reformatted by `cargo fmt` after the sweep run, the 61 and 1905 runs used the release build of the same sources. No results.json or logs committed.
