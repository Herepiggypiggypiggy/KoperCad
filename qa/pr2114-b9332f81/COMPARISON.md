# PR #2114 evidence, source at git b9332f81cde4d263c277bf7cde4cce1023976d7f

Head set (report.md, shots-head/): 9 runs at 1366x768 and 1920x1080, 0 failed, check_layout inside every scenario.
Clean main baseline: f705d73213 (report-main-f705d732.md), same 9 runs, 2 failed.

Difference: only 20913-preferences-scroll-and-help fails on main (the Status bar and
"Buttons in Commissioning and Build mode" rows do not exist there, at both sizes). That is the guard scenario.
All other 8 runs pass on both. No regressions.

Pictures: shots-head/20913-*-05-preferences-new-controls.png (Status bar and Large buttons rows),
the header "?" with open help paragraph (the help popup scrolls, max 60% of window height),
Overlap and Hidden rows whole at 1366x768. Opening Preferences does not mark the project changed
(expect_not "Unsaved changes").
