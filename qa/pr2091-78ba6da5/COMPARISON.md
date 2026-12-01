# #2091 addendum, code sha 78ba6da5f94093677c837f1c96056a64fca60067 (main bacb408 + #2123 merged in)
Rerun of the 22 scenarios this PR touches, both sizes where they exist: 28 runs, 0 failed (summary.md). Includes 610 at both sizes, 1581, 9532, 8100-8106.
Ten red runs (1735d/e, 1738c/d, 1762/b, 1765b/d, 1790/b): they fail identically on clean main 1cf6582 (stale "Hook load (payload and block)" expectation); left to the follow-up PR and the held-button thread.
Golden fixture: novo-app motor_freq test the_golden_starter_table_respects_the_current_limit opens v0.1-motor-starter.novo and checks the 100 Hz row. novo-drive tests pass.
Earlier full Simulate-set comparison: qa/pr2091-c0858ec4/.
