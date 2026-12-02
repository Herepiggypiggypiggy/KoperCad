# PR 11 evidence

Source at git f7573e2befa80af672c6a7bc09c0a50c8ed2e2f3 (HEAD.txt). The reports were produced by the program built from clean main 81cef43f9; this branch changes only qa/scenarios/11-journey-workshop-output.qa, so the program is the same code.
Baseline: clean main 81cef43f9, `baseline-main-81cef43/`: the old scenario fails at the sizes named in the baseline reports (pictures included). With this change the scenario passes at 1366x768 and 1920x1080 (`report.md`, pictures in `shots/`, check_layout inside the scenario). The scenario itself is the guard and fails on main. No results.json or logs committed.
