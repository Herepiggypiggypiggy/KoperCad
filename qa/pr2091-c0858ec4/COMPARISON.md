# Simulate-area set, head c0858ec vs clean main 4ceb238
Head: 239 runs, 18 failed. Main rerun of the 8 head-failing scenarios (10 runs): 6 failed.

Fail on both (not regressions): 610 (x2), 611 (x2), 637, 70-safety@1920.
Head only, fixed in the scenario files (stale, not hidden): 1581@1366 (scroll position, now steady), 9532@1366 (status bar now says the import failed; scenario checks the flag is gone).
Known and left to the follow-up PR: 1735d/e, 1738c/d, 1762/b, 1765b/d (need a text click, wasm add-on). 1790/b and 611 coordinates belong to the held-button thread.
The 100 Hz rule is covered by unit tests (novo-drive induction_vf, novo-app motor_freq); not re-run on the golden fixture in the app.
