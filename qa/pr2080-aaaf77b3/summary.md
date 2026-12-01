# PR 2080 evidence

Head aaaf77b3f5102c412415a09f9b16e8ce67379d5a (HEAD.txt), source at git aaaf77b3f5, 1366x768 and 1920x1080.

- `--only reports` sweep on this head: 36 of 36 pass, 1 S4 hint. Same sweep on clean main edc8d6dba5: 28 of 30 pass; the 2 failures are scenario 88 (stale wording after #2003, fixed here in the scenario only).
- 2175 run apart: 2 of 2 pass.
- Shots (small JPEG) in `shots/`: 2174 first/second example and saved name; 2175 command palette and the built-in hint with the name greyed; 2176 BOM, cable schedule, cable diagram with the full "Length (m)" header; 2177 name typed and kept after picking an example; 88.
- 2177 clicks the Name box at 475,161; the "name-typed" shot at both sizes shows the typed text in the right box.

## Finding F-001 (2175 at 1920x1080, S4, non-blocking)
"4 pair(s) of controls may overlap": the Report designer is a floating window and it stands over the top bar and the schematic behind it (dialogs stack on purpose); no control of the designer overlaps another one, see `shots/...2175...1920x1080-03-finding-1` in the run (the finding picture) and the kept `02-builtin-hint` shot. It is an S4 layout hint, not S1-S3, so it does not block. Clean main shows the same hint wherever the designer opens over the workspace; scenario 2175 itself cannot run on main (it expects this PR's command name and hint).
