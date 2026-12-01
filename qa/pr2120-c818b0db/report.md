# PR 2120 evidence

source at git c818b0dbe4a705f30f0e0faf5938107030a5dcaa (HEAD.txt)

Sizes 1366x768 and 1920x1080, check_layout in 2053 and 2053b. `scripts/qa.sh --only <n>`, Linux.

| Scenario | Runs | Result |
| --- | --- | --- |
| 2053 / 2053b refusal shows once, then a good value, another value, and the first text again (new guard) | 2 | 2 passed, 0 findings |
| 2049 inspector heat fields | 4 | 4 passed, 0 findings |
| 2051 estimate flag | 2 | 2 passed, 0 findings |

2049 and 2051 were run on code identical to this head (8edeb5a1; c818b0db only adds scenario lines).

Guard on main: the same scenarios against the base f705d732 (origin/main when the branch was cut, `cabinet_panel.rs` as on that base): 2 runs, 2 failed (`expect_not "(x2)"`), 5 findings, at both sizes. A probe printed the edit sent on frames 175 and 176 after one Enter before the fix.

Retyping: after 0.6, 0.7, 0.6 in Load factor the field reads 0.6 at both sizes (shot typed-again), so the reset on focus/typing lets the same text be sent again.

Screenshots: 2053 and 2053b as small JPEGs.
