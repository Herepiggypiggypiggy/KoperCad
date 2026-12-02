# PR 2141 evidence, source at git e8cfdd39465bce332f4558089de074e445f42245

Scenarios at 1366x768 and 1920x1080 with check_layout on this head.

| Scenario | This head | Baseline |
| --- | --- | --- |
| 2057 heat summary survives save and reopen | pass at both sizes | passes on main 0fb03f92 (it merged in #2136) |
| 2054 heat shell settings survive reopen | 1366x768 fails, 1920x1080 passes | identical on main 0fb03f92 (known flake, owned in a follow-up) |

The empty-result case has no scenario: a finished run with no devices is not reachable from the starter example. It is covered by the unit test a_result_with_no_devices_clears_the_old_summary. Reports: report-*.md; pictures: *.jpg.
