# Evidence for PR #2149 (drag a junction dot)

Code head: 2bb11b2b3d4da56093405fca1696f908e1b347ea. Pictures: /mnt/project-files/qa/pr2149-2bb11b2b/ (not committed).

- Scenarios 21241 (1366x768) and 21242 (1920x1080): pass, report.md says "source at git 2bb11b2b". The dot moves from 88 mm to 96 mm and the branch follows.
- Guard: both fail on clean main 520049ed with only the scene dump's new junctions field applied (the dot stays at 88 mm).
- Tests: novo-editor drag test (move, wires attached, undo), novo-editor and novo-canvas suites, novo-app lib 2587 passed.
