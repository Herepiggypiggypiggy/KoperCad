# PR 2142 evidence, source at git 2b86a08c (app code equals code head f3e2a8af8332e33f0f2e0d2bc968e982af5aa80e)

HEAD.txt holds the code head f3e2a8af. The binary was rebuilt for this run (the build script was forced to re-run) and reports "source at git 2b86a08ce4": that is the evidence commit on top of f3e2a8af, which changes only files under qa/. The app code is therefore the code of f3e2a8af. The earlier report cited a stale binary (f9652f894e) and is removed.

Scenario 2054 run three times, each at 1366x768 and 1920x1080 with check_layout, on this head: 6 of 6 passed (report-2054-run1.md .. run3.md; all say "source at git 2b86a08ce4").

The shell material is only on screen while the Heat view and its Vents and fans panel are shown, so the expects for "Aluminium" and "typed by you" also prove Heat is on after the reopen at both sizes.

Baseline on main 0fb03f92: 2054 fails at 1366x768 (Heat off after reopen) and passes at 1920x1080 (earlier run, kept in the PR discussion).
