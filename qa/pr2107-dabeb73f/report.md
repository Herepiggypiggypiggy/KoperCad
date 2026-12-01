# PR 2107 evidence

source at git dabeb73fa5bb2d6bfc9c990212240be6bb1a644b (HEAD.txt)

Sizes: 1366x768 and 1920x1080 (check_layout in every scenario). Linux, `scripts/qa.sh --only <n>`.

| Scenario | Runs | Result |
| --- | --- | --- |
| 2052 / 2052b door fan, no exit (new guard) | 2 | 2 passed, 1 S4 |
| 1814 vents air in = air out | 2 | 2 passed, 1 S4 |
| 111- (3D vents hover and neighbours matching the number) | 8 | 8 passed, 0 findings |
| 110- (3D vents cooling and neighbours) | 9 | 9 passed, 5 S4 |
| 1815 vents no-run wording and neighbours | 6 | 6 passed, 0 findings |
| 2045 | 1 | passed |
| 2046 | 1 | passed |

0 failed, 0 blocking. The only findings are S4 "controls may overlap" (docks stacking on purpose) in scenarios 110, 1814 and 2052; no scenario failed, so there was nothing to baseline against clean main.

Guard: 2052 runs the starter example with Auto, adds "Filter fan, low on the door" and expects no "diverged". Without the fix the run ended with the divergence/no-result state; the engine regression test `fan_sealed.rs` and the unit tests `stalled_fan_tests` fail on main.

Known and not fixed here: a Cancel click lost under heavy load (seen in 1 of 5 traced runs); the user-cancel hold only covers the automatic restart.

Screenshots: 2052 and 1814 only, as small JPEGs.
