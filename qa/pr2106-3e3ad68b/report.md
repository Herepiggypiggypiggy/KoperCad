# PR 2106 evidence (source at git 3e3ad68b6f20f2d0a3168fd1dcc9883fc64c3266)

Code head 3e3ad68b (the later commit adds only scenario 187002 and its fixture). Program built from this code.
Scenario 187002 (new, qa/fixtures/parts/awg-terminals.csv) and 21 (existing table import) at 1366x768 and 1920x1080: 3 runs each size, 0 failed, 0 findings, check_layout in each.
Pictures: /mnt/project-files/qa/pr2106-3e3ad68b/ (Columns tab with "AWG converted", Rows tab, popover "14.5 is not an AWG size (4/0 to 40); left unknown").
Baseline: on main the column unit awg is a mapping problem ("the unit awg does not fit"), so no rows are read and 187002 cannot pass; I did not build main to show it, this is from the code.
Tests: novo-parts all pass, clippy -D warnings clean on novo-parts and novo-app.
