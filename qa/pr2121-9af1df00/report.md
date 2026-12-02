# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 12 run(s): 12 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/ctarget/debug/kopercad`, built 1796155017 (unix time), source at git 9af1df0026.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Symbols are refused off the sheet and on the title block, with the reason (21211-symbols-stay-on-the-sheet) | Schematic | 1366x768 | pass | - | 2 |
| A second wire between two pins and a wire across one lamp are refused (21212-duplicate-and-shorting-wires-refused) | Schematic | 1366x768 | pass | - | 4 |
| Symbols are refused off the sheet and on the title block, with the reason, 1920 (21213-symbols-stay-on-the-sheet-1920) | Schematic | 1920x1080 | pass | - | 2 |
| 1920: a second wire between two pins and a wire across one lamp are refused (21214-duplicate-and-shorting-wires-refused-1920) | Schematic | 1920x1080 | pass | - | 4 |
| Place macro: typing goes into the search field, not the canvas shortcuts (21215-macro-search-takes-typing) | Schematic | 1366x768 | pass | - | 1 |
| Place macro: typing goes into the search field, not the canvas shortcuts (21215-macro-search-takes-typing) | Schematic | 1920x1080 | pass | - | 1 |
| Inspector: a duplicate tag is refused with the reason under the field (21216-inspector-tag-refusal-shows-reason) | Schematic | 1366x768 | pass | - | 1 |
| 1920 Inspector: a duplicate tag is refused with the reason under the field (21217-inspector-tag-refusal-shows-reason-1920) | Schematic | 1920x1080 | pass | - | 1 |
| Bridging terminals 4 and 6 over 5 is refused with the reason (21221-bridge-over-terminal-refused) | Terminals | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1366x768 | pass | - | 3 |
| Terminal-strips lesson bridges the neighbouring 0 V terminals 5 and 6 (21222-lesson-bridge-5-and-6) | Learn | 1920x1080 | pass | - | 3 |
| Bridging terminals 4 and 6 over 5 is refused with the reason, 1920 (21223-bridge-over-terminal-refused-1920) | Terminals | 1920x1080 | pass | - | 3 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.
