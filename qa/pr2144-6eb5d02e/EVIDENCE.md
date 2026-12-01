# Evidence for PR #2144 (lesson step stays open after a refused bridge)

Code head: 6eb5d02e357fd99ea559f8d6eb8769ae54ed603e. Pictures: /mnt/project-files/qa/pr2144-6eb5d02e/ (not committed).

- Scenarios 21221-21225 (6 runs, both sizes): all pass, report.md says "source at git 6eb5d02e".
- Guard: 21224 and 21225 fail on clean main 61e2d2db (the lesson card moves on to "Switch a terminal to PE by hand" after the refusal) and pass here.
- Tests: novo-app, novo-canvas, novo-learn lib tests pass (2584 + 227 + 74). New: headless lesson walk checks the refused bridge leaves the step Active; novo-canvas test for an old project with a jumper over a skipped terminal still drawing one bar.
