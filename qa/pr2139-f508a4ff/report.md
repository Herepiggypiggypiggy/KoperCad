# PR 2139 evidence, source at git f508a4ffbe88e296443cf0d7212c0a3cfda8dfdf

Scenarios run at 1366x768 and 1920x1080 with check_layout, on this head and on clean main 0fb03f92.

| Scenario | This head | Main 0fb03f92 |
| --- | --- | --- |
| 50-3d-heat-scale (Scale menu, Hold this range, Auto) | pass at both sizes | pass at both sizes |
| 2055 heat margin names the air limit (Heat strip) | pass at both sizes | pass at both sizes |
| 2054 heat shell settings survive reopen | 1366x768 fails, 1920x1080 passes | identical: 1366x768 fails, 1920x1080 passes |

2054 at 1366x768 fails the same way on main (Heat window not open after reopen), so it is not this PR's; I own that flake and will fix it in a follow-up.

The typed-300 case is covered by the unit test held_range_tests only; the harness cannot type into the drag fields. Per-run reports: report-*.md. Pictures: the *.jpg files (Scale menu and held state).
