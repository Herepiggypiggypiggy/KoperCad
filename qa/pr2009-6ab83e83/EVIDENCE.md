# PR 2009 evidence (head 6ab83e83): custom enclosures, plate fit, move to a new cabinet

Code head `6ab83e8330ff9fed9713282c8417ae7458e81acc` (HEAD.txt). Both reports say "source at git 6ab83e8330", debug build, Linux, Xvfb. Pictures are not committed (public repo); they are in `shots.tar` beside the copy on the project mount if that write was kept (the mount hit its file limit).

## New scenarios (report.md): 6 of 6 pass at 1366x768 and 1920x1080, 0 findings
- 2009a Enclosures window: Add type (stainless, outdoor polyester) shows IP, material, Wall and plate fields, nothing cut at the right edge, check_layout clean.
- 2009c New cabinet window lists "Stainless 1 · IP66".
- 2009b Place all on 40 devices that fit no plate: the preview says "Move 28 to a new cabinet" (the same 28 that do not fit), no "Apply plate"; after Cancel the banner offers it; Move gives "Moved 28 devices to the new cabinet CP1_2"; one undo puts them back (40 unplaced).
The earlier head ee7a94a3 failed 2009b on the label (button said 40); this head fixes it.

## Regressions
- Existing scenarios with "cabinet" in the file name (64 files, 69 runs) at 1366x768 only, on the head: 66 pass, 3 fail (`regressions-head-cabinet-report.md`): `55-cable-cross-cabinet`, `56-cable-cross-cabinet-1920`, `636-heat-empty-cabinet-shows-no-numbers`.
- The same three on clean main 503cec4 (`regressions-main-3-failing-report.md`): all three fail there too. No regression from this PR.
- Not run: 1920x1080 of the other Cabinet scenarios, the roughly 270 scenarios that only mention cabinet in a title or area, and a clean-main baseline of all 64 (only the three failing ones were run on main).

Tests: hostile_inputs passes with the new fixture; clippy clean; novo-layout and the Cabinet, sizing and census app tests pass.
