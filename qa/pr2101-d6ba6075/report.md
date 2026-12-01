# PR 2101 QA report

Source at git d6ba6075 (full sha in HEAD.txt), sizes 1366x768 and 1920x1080. The commits after it only add evidence and scenario 2178's click path (no code).

Program: `/home/user/target/debug/kopercad`, built 1796136834 (unix time), source at git d6ba607502.
| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Reports > Labels: every table shows all its rows under one scroll bar (2179-labels-tables-all-rows) | Reports | 1366x768 | pass | - | 2 |
| Reports > Labels: every table shows all its rows under one scroll bar (2179-labels-tables-all-rows) | Reports | 1920x1080 | pass | - | 2 |

Program: `/home/user/target/debug/kopercad`, built 1796136834 (unix time), source at git d6ba607502.
| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Bench output: one question mark for the window, size and fill-in counts agree (2180-bench-output-one-help-mark) | Reports | 1366x768 | pass | - | 2 |
| Bench output: one question mark for the window, size and fill-in counts agree (2180-bench-output-one-help-mark) | Reports | 1920x1080 | pass | - | 2 |

Program: `/home/user/kopercad/target/debug/kopercad`, built 1796138171 (unix time), source at git d6ba607502.
| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Pages: a generated page can be deleted, one undo brings it back (2178-generated-page-can-be-deleted) | Reports | 1366x768 | pass | - | 4 |
| Pages: a generated page can be deleted, one undo brings it back (2178-generated-page-can-be-deleted) | Reports | 1920x1080 | pass | - | 4 |

