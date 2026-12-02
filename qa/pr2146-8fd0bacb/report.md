# PR 2146 evidence, source at git 8fd0bacbe3

Code head 8fd0bacbe35d916f009162652538395ac146606e (HEAD.txt). Binary rebuilt for this run. Scenarios at 1366x768 and 1920x1080 with check_layout.

| Scenario | This head | Baseline main 01d2af6a |
| --- | --- | --- |
| 2058 switch heat on never hides (new guard) | pass at both sizes | fails at both sizes (no such command: a second run toggles Heat off) |
| 2054 shell settings survive reopen, now on the new command | 3 runs, 6 of 6 pass | passes since #2142 |
| 2057 heat summary survives save and reopen | pass at both sizes | passes |

Unit test show_heat_only_ever_switches_heat_on; novo-workflow, novo-theme and all 2584 novo-app lib tests pass (menu ceiling unchanged, the command is palette-only); clippy -D warnings clean.
Reports: report-*.md; pictures: *.jpg.
