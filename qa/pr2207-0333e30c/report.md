# PR 2207 evidence

Code head 0333e30c517ffdc8cd41369eb1af6c0c01c78c1d (HEAD.txt); both sizes with check_layout; slow scenario run with `scripts/qa.sh --slow --size <size> --only 2064-heat`.

- 2064-heat-balance-keeps-small-wire-heat: pass at 1366x768 (report-2064-1366-head.md, source at git 0333e30c51) and at 1920x1080 (report-2064-1920-head.md). Pictures of The balance ("Loss to carry out: 14 W (devices 14 W + wires in ducts 0.4 W)") in shots/.
- Guard: the same scenario FAILS on clean main 0b2b2bd at both sizes (`ducts 0.4 W` not on screen; baseline-main-0b2b2bd-2064.md, pictures shots/main-*).
- The unit test `small_wire_heat_keeps_its_fraction_in_the_balance` covers the formatting.
