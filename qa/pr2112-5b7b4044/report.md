# PR 2112 evidence (source at git 5b7b404431f83e93b7e2eb609015239ade19d8cd)

Branch binary built from this code. Scenarios 187002 (updated) and 21 at 1366x768 and 1920x1080: 0 failed, 0 findings, check_layout in each. Pictures: /mnt/project-files/qa/pr2112-5b7b4044/ (Rows tab with the Conductor mm² column; popovers for 14.5 AWG and -3 AWG).

Baselines actually run (same scenario files, binaries built from each commit; note the harness line "source at git" in those two reports names the working copy, not the binary, so the commits are named here):
- main b5cdc0686 (#2106 merged): 187002 fails at 1366x768 and 1920x1080 ("Conductor mm²" and the converted values not on screen; the -3 AWG popover step fails). 21 passes. Report: baseline-main-b5cdc0686-1366.md (1920 run gave the same result; its output was removed to save disk).
- pre-#2106 main 03d56e200: 187002 fails at both sizes ("AWG to mm²" not on screen, no Conductor column, popover step fails); 21 passes. Report: baseline-pre2106-03d56e200-1366.md.
Tests: novo-parts all pass; clippy -D warnings clean on novo-parts and novo-app.
