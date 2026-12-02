# PR #2124 evidence, source at git ee82bfb9f84cbe99ebb6d669c3e64ad0693288db

Head: 8 runs (new 20914 at 1366x768; Parts scenarios 186724, 1584, 1862, 186710 at 1366x768 and 1920x1080), 0 failed, check_layout in each.
The 2 findings are S4 "may overlap" in 186724 at 1920x1080 (window stacked on purpose; same scenario, not touched by this PR).
Clean main baseline f705d73213: scenario 20914 docked right shows 2 overlapping control pairs (finding F-001, picture shots-main/*-03-finding-1.png): New part, maker menu and More run into each other. On this head the docked toolbar wraps to a second row, no finding (shots-head/*-02-parts-docked-right.png).
Note: 20914 is 1366x768 only because the dock button position is size-specific.
