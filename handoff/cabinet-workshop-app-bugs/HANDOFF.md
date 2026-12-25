# Cabinet and workshop app bugs (re-walk 2 rows)

Rows: R2B31-1, R2B34-3, R2B39-1, R2B33-1, R2B36-1, R2B36-2, R2B37-7, R2B35-1, R2B33-5, R2B37-3, R2B39-2, R2B32-5.

Fixed with a test that fails on main: R2B33-1 (turn near the plate edge now moves the device back inside, one undo step),
R2B36-1/2 and R2B37-7 (Bench output opens floating, 760 px wide), R2B35-1 (files written together into one folder share
one toast), R2B33-5 and R2B37-3 (a file toast has an Open button for the file itself next to Open folder).

Already fine on main, guard tests added: R2B31-1, R2B34-3 (Reports list click ticks the command step), R2B39-1 (Bench output is in the Reports menu).

Not reproduced headless: R2B39-2 (Escape closes every Export control of the Reports workspace in a headless lesson run) and
R2B32-5 (fast typing into a drag value). Both need a real-window re-walk with timing; do not mark closed from tests alone.

## Night of 24 to 25 December: PR stack, in merge order

| PR | Branch (claude/project-thread-saldm9-…) | What | State |
|----|------------------------------------------|------|-------|
| 3580 | plant-lesson | Walk build 8 fixes from the two cabinet lessons | in review |
| 3608 | plate-walk | Mounting plate lesson: All panels button, plate fit | draft, on 3580 |
| 3630 | weight-sheet | Weight and lifting report | draft, on 3608 |
| 3640 | kit-progress | Kitting: tick off pick-list lines | draft, on 3630 |
| 3652 | entry-schedule | Cable entry schedule report | draft, on 3640 |
| 3661 | spare | Spare capacity report | draft, on 3652 |
| 3670 | build-progress | Build progress report | draft, on 3661 |
| 3679 | spare-parts | Recommended spare parts report | draft, on 3670 |
| 3718 | enclosure-sheet | Enclosure order sheet | draft, on 3679 |
| 3720 | manual-reports | Manual section for the new lists | draft |
| 3863 | packet-sheets | Bench packet includes cable entry schedule and weight sheet | draft |
| 3883 | circuit-torque | Stated tightening torque on the circuit sheets | draft |
| 3897 | spare-io | Free PLC channels in Spare capacity | draft |
| 3945 | workshop-dutch | Dutch words for the workshop lists | draft |
| 4031 | gland-order | Glands and holes to order, in the cable entry schedule | draft |

Independent, in review: 3692 (commissioning walk fixes, second even), 3708 (EMC walk fixes, Main A). Open LOW: Calculate goes from 88 to 104 objects without saying what it added.

Independent, waiting for review or merge: 3549 (one name for rails and ducts), 3565 (bench packet wording), 3572 (place rules in words; pictures added).

The workshop list mostly exists already: build order and wire-it (3D), wire production and bench cut list, label sheet, kitting, commissioning checks, drill plan for plate, door and named surfaces.

3630, 3652, 3661 and 3670 change the reports workbook (label golden-outputs-change; there is no committed baseline).
