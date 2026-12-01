# PR 2061 evidence

Head 973f22b7a3196ebf3bf6a6c2fcd46557984eb5c6, source at git 973f22b7a3 (HEAD.txt, report.md).
Both sizes: 1366x768 and 1920x1080.

| Run | Runs | Passed | Failed | Findings |
|---|---|---|---|---|
| `--only routes` on this head (includes 2172) | 8 | 8 | 0 | 0 |
| `--only large-template` on this head (2173) | 2 | 2 | 0 | 1 (S4) |
| `--only routes` on clean main 19f426c429 (no 2172) | 6 | 6 | 0 | 0 |

Scenario 2173 opens qa/fixtures/cabinet-huge-enclosure.novo (900 x 1300 mm plate, 32 pages), opens Print preview > Workshop pack, expects "pages at 1:1" and "Plate drawing: one A3 sheet at", then runs check_layout. Shots: workshop-large-template at both sizes. The one S4 finding at 1920x1080 is the dialog standing over the top bar (stacked on purpose); the note line "32 pages at 1:1. Plate drawing: one A3 sheet at 1:10." and its "?" are fully inside the dialog at both sizes. 2173 cannot pass on main (no note there), so it has no baseline run.
