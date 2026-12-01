# Evidence for #2073, head 4a1aa386 (code unchanged since bd9e56e6)

HEAD.txt = 4a1aa386b6243ac22fe5caa8986ac4aa4ff7e819. `report.md` says "source at git 4a1aa386b6".
Run: `scripts/qa.sh --out ... <four scenario files>` at 1366x768 and 1920x1080, build from this exact head.

| Scenario | 1366x768 | 1920x1080 | Note |
|---|---|---|---|
| 2161-plate-export-hostile-name | pass | pass | plate PDF through `replaceable_path` |
| 46-export-files-example | pass | pass | page PDF, report PDF, DXF, xlsx, AML all written |
| 21-print-preview | pass | pass | only S4 overlap hints (docks stack on purpose), same shape at both sizes |
| 47-export-files-wiring-dxf-change-report | FAIL | FAIL | `door-cutouts changes A.pdf` is never written |
| 2188-plate-export-twice-replaces (earlier run, qa/pr2073-bd9e56e6) | pass | pass | |

Baseline for 47: clean main 039e75d99c (before #2073), same scenario, same two findings per size, same missing file
(`baseline-main/report.md`). So the red is not from this PR; it is a standing failure on main for whoever owns the change report export.
Not run: the full suite. PDF writers share `replaceable_path`/`first_free`; the only change there is that the number suffix keeps the file's own extension (`pdf` default), covered by the 2161, 46 and 21 runs above and the novo-app unit tests (2498 pass).

Pictures kept are only the finding and 2161 pictures (repo size). The exported files themselves are not committed.
