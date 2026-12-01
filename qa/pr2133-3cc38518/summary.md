# PR 2133 evidence

Head code 3cc385187d (HEAD.txt has the full sha), source at git 3cc38518, 1366x768 and 1920x1080. Later commits only add this folder and a progress line.

- `--only reports` sweep on the head: 40 of 40 pass, 1 S4 hint. Export centre 4 of 4, drill plan 6 of 6 (19041a-c, repaired), "Export opens with no project" 2 of 2.
- New scenarios 2231 (Export report (PDF) asks which report) and 2232 (print preview from the BOM: "Sheet 10", "Paper 1 of 2") pass at both sizes. Both fail on clean main with the three source files reverted: 2231 2 of 2 failed, 2232 2 of 2 failed (main exported the Table of contents at once; the preview opened with all 11 sheets).
- 2232 S4 hint: the Print preview window floats over the Reports workspace on purpose.
- `cargo test -p novo-reports`: 361 pass; `cargo test -p novo-app --lib`: 2559 pass. Full workspace run is left to CI (runner disk).
- Where to find: Reports > Export > Print preview...; Ctrl+K "Export report (PDF)"; Excel export of Wire list and Table of contents.
