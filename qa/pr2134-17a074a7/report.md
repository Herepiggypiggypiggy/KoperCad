# PR 2134 evidence

source at git 17a074a7a7891f2e70122996dc1c08d4b70d845d (HEAD.txt)

Sizes 1366x768 and 1920x1080 (each scenario at its own sizes), check_layout where the scenario has it. Linux, `scripts/qa.sh --only <n>`. No screenshots committed: no UI change, regression sweep only.

| Scenario | Runs | Result |
| --- | --- | --- |
| 1120 / 1123 dock the Inspector | 2 | 1123 passed; 1120 failed (`Siemens` not on screen), also fails on main |
| 17 / 17b inspector sheet cover | 2 | passed |
| 18, 18b, 19, 19b contactor inputs (edit Inspector fields with Enter) | 15 | passed; the one failure in the `18-` match is 186718 parts-new-part-check, also fails on main |

Baseline: 1120 and 186718 fail the same way on clean main code (0652e11d9c9d48fd8fd7db6917f2839b11256ccd, inspector.rs from main): same expect text, 2 runs, 2 failed. No new failures from this PR.

Limit: no scenario showed a repeated refusal in the schematic Inspector, so the fix is evidenced by the unit test of the pass rule and the absence of regressions, not by a before/after picture.
