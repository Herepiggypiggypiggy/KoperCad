# PR 2126 evidence

Code: git 9b3901d1 (`HEAD.txt`). Baseline: clean main 1cf65825, same scenario files (21260 to 21264).
`branch/`: every run passes (one S4 control-overlap note at 960x640). `main-baseline/`: fails the guards (no "Empty rail ... not used" line, an extra Rail 96, Trim at point and Cut to length off screen at 960x640, no opening hover tip).
The 960x640 run is an extra size for the docked Rails window. check_layout runs in the scenarios.

The 5 mm snap has no scenario. The grid only pushes a device too close when the neighbour's edge sits 8 to 9.9 mm short of a grid point, and every part in these fixtures has whole-number sizes on a 5 mm grid, so no drop in the app triggers it. It is covered by `the_grid_snap_never_makes_a_too_close_warning_of_its_own` in crates/novo-layout/tests/plate.rs.
