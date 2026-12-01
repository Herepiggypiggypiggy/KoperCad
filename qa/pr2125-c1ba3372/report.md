# PR 2125 evidence

source at git c1ba3372793159aa28d9ab7bea3f4b1b0f4a4c6c (HEAD.txt)

Sizes 1366x768 (150) and 1920x1080 (150b), check_layout in both. Linux, `scripts/qa.sh --only 150`.

| Scenario | Result |
| --- | --- |
| 150-emc-field-plate | pass, 0 findings |
| 150b-emc-field-plate-1920 | pass, 0 findings |

Same run: 7 scenarios matching 150, 0 failed; the one finding is an S4 overlap in 150-plc-panel-lesson (windows stacking on purpose), not touched here.

On clean main (code before the scenario change) 150 failed at 1366x768: `Magnetic field of the drawn currents` and `a model` not on screen (2 S3 findings). The text is a "?" tooltip; the app is right.

No screenshots committed (scenario-only change).
