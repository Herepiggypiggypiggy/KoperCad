# PR 2136 evidence

source at git e5fe88bc655aa3017c8c84901956864c8dc96956 (HEAD.txt)

Sizes 1366x768 and 1920x1080, check_layout where the scenario has it. Linux, `scripts/qa.sh --only <n>`.

| Scenario | Runs | Result |
| --- | --- | --- |
| 2057 heat summary survives save and reopen (new) | 2 | 2 passed, 0 findings |
| 2055 verdict names the air limit | 2 | passed |
| 2054 shell settings survive reopen | 2 + 2 | passed on the rerun and on main; one 1366x768 run of the first sweep failed (Heat window not open after reopen, same state as the pre-existing toggle issue below), the rerun passed 2 of 2 |
| 14-open-saved-and-new-cabinet | 2 | passed |
| 2052 door fan | 2 | passed, 1 S4 overlap |

Pictures: the reopened 3D Heat window shows "Saved result", the verdict "Fine. Hottest =A1+CAB-F2 51 °C, 18 K under its air limit.", "Model estimate", one line per device and the air pocket line, with "Heat: not simulated" above and "Heat not run" in the status bar (no run in this session).

Baseline: 2057 fails on main's code (0652e11d9c9d48fd8fd7db6917f2839b11256ccd) at both sizes, 2 runs, 2 failed (`Saved result` not on screen).

Heat stays on across projects, so after a reopen the Heat window may already be open; scenario 2057 turns Heat on with the palette command (a click on Heat toggles it). Not changed here.
