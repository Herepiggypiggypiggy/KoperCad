# PR 2089 evidence: the command line reads a crane like the app does

Source at git 939db201 (939db201ef3efd1428887c7066715d0e9342c86e). Clean main baseline: git 847f5458.

Where: `kopercad-cli parts step-parts <file.STEP>`; in the app Simulate > Hoist in 3D > Crane model… (same reader, no visible change).

- Scenario 9610-crane-model-picker at 1366x768 and 1920x1080 on this head: 2 runs, 0 failed, 0 findings, check_layout clean (pictures: own crane, back to generic).
- Same scenario on clean main: 2 runs, 0 failed, 0 findings. No regression.
- Real crane (private 81 MB vendor STEP, kept outside the repo, never copied here): CLI reads it in 11 s in a release build, 128 parts; before, it ended with "TooComplex" after 57 s (debug).
- Tests: novo-interop `a_crane_is_read_at_the_first_tolerance_that_fits_and_can_be_cancelled`, novo-app crane_model tests, novo-cli tests, clippy -D warnings.
