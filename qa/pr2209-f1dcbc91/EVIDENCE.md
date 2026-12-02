# PR 2209 evidence

Source at git f1dcbc91d9a141053bbac6e83e41ac7f22783cf7 (HEAD.txt). The report says "source at git ad13d1323" (the parent) because the program was built from the working tree before the commit; the only difference is the commit itself. Baseline: clean main ad13d1323, `baseline-main-ad13d13/`: 192 fails at 1366x768 and 1920x1080 at `click_text "Add as Me"`, pictures show the empty box with Add as Me greyed.
On this head 190, 191, 192 and 193 (all review-notes scenarios) pass at both sizes (`report.md`, pictures in `shots/`). Scenario 192 is the guard scenario and fails on main. No results.json or logs committed.
