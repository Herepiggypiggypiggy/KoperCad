# Cabinet and workshop app bugs (re-walk 2 rows)

Rows: R2B31-1, R2B34-3, R2B39-1, R2B33-1, R2B36-1, R2B36-2, R2B37-7, R2B35-1, R2B33-5, R2B37-3, R2B39-2, R2B32-5.

Fixed with a test that fails on main: R2B33-1 (turn near the plate edge now moves the device back inside, one undo step),
R2B36-1/2 and R2B37-7 (Bench output opens floating, 760 px wide), R2B35-1 (files written together into one folder share
one toast), R2B33-5 and R2B37-3 (a file toast has an Open button for the file itself next to Open folder).

Already fine on main, guard tests added: R2B31-1, R2B34-3 (Reports list click ticks the command step), R2B39-1 (Bench output is in the Reports menu).

Not reproduced headless: R2B39-2 (Escape closes every Export control of the Reports workspace in a headless lesson run) and
R2B32-5 (fast typing into a drag value). Both need a real-window re-walk with timing; do not mark closed from tests alone.
