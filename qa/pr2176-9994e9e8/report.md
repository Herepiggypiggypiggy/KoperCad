# PR 2176 evidence

Code head 9994e9e8acdbebfe618b5418171ba843155142fa (HEAD.txt), source at git 9994e9e8ac; sizes 1366x768 and 1920x1080; check_layout in both runs.

- 2061-heat-converged-shows-balance (now via the Switch heat on command, try Cancel): pass at both sizes (report-2061-head.md), picture in shots/.
- No failing-on-main guard: the change is a doc-comment move and a scenario edit with no behaviour change. Regressions baselined on clean main e272ec86: 2061 passed there before this change too (merged in #2172).
- Legend line vs panel line: the Cabinet legend is painted only by `heat::paint_over` (single caller `cabinet.rs`), the panel line only by the 3D Heat panel, so they are never on screen together.
