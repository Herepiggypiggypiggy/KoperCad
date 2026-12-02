# PR 795 evidence

Source at git af2940a03d0a60c91c95d6720815b31f42da5c12 (HEAD.txt). The reports were produced by the program built from clean main 81cef43f9; this branch changes only qa/scenarios/795-interruption-tip-connects.qa, so the program is the same code.
Baseline: clean main 81cef43f9, `baseline-main-81cef43/`: the old scenario fails at the sizes named in the baseline reports (pictures included). With this change the scenario passes at 1366x768 and 1920x1080 (`report.md`, pictures in `shots/`, check_layout inside the scenario). The scenario itself is the guard and fails on main. No results.json or logs committed.
