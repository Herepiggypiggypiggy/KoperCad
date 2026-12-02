# PR 2161 evidence, source at git dedb299081

Scenario-only change (code head dedb29908149366f38e538b26adfdc94e3e0686c, HEAD.txt). Scenarios at their sizes with check_layout on this head, all steps pass: 1120 (1366x768), 186718 (1366x768), 1866 heat probes at 1366x768 and 1920x1080. Baseline on main 1f45c43c: 1120, 186718 and both 1866 fail (baseline-main-*.md). The app code is the same as main, so no other scenario is affected.
Also checked on main with no change: 41-3d (6 runs), 44-3d, 86-device, 2006a pass; 135, 135b and the 111 scenarios (9 runs) pass.
