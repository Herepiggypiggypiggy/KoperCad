# PR 2130 evidence

source at git d398ce5f11eadcdd8c14d8082d75fa3892e5caf1 (HEAD.txt)

Sizes 1366x768 and 1920x1080, check_layout in every scenario. Linux, `scripts/qa.sh --only <n>`.

| Scenario | Runs | Result |
| --- | --- | --- |
| 2055 verdict names the air limit (new; one file, both sizes) | 2 | 2 passed, 0 findings |
| 2041 / 2042 margin words in the Hot spots list and Heat-up (updated wording) | 2 | 2 passed, 0 findings |
| 232 vents just over (neighbour) | 2 | 2 passed, 1 S4 overlap (stacked windows) |

Pictures: 2055 shows the Heat verdict "under its air limit" at both sizes; 2041/2042 show the Hot spots row "A1  58 °C, 3.0 W, 4 K over its air limit" and the Heat-up frames. The pinned 3D labels in the 2055 pictures read "F2  .. °C · .. K under air limit" and do not reach a neighbour at 1366x768. "Model estimate" stays on the Heat panel.

Baseline: 2055 fails on base 1cf65825 (the parent of the code commit) at both sizes, 2 runs, 2 failed (`expect "under its air limit"`).

Ownership: `DeviceResult::air_limit_governs` is new in novo-thermal; the rule is "the air margin (rated max ambient minus the air around the device) against the surface margin (rated max surface minus the surface temperature), whichever is smaller" and is the same one `apply_margins` uses for the margin itself.
