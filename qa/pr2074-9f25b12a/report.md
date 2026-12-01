# PR 2074 evidence: crane model reading shows progress and Stop

Source at git 9f25b12a4c76a404637993141e89961b47e8ce1a (code head; this folder is added after it).
Clean main baseline: git 1c722a686f218956c74e15e6bf608ef563ea60bf.

Where the user finds it: Simulate > Hoist in 3D, model row next to "Crane model...". While a STEP file is read: bar, step line ("Part n of m", seconds) and Stop. Stop cancels the reading and clears the project's crane model path, so the window goes back to the generic crane (no model row text; the button reads "Crane model..." again). A bad file keeps the existing "<name> not read" line with its "?" explaining why.

Reading is slowed for the pictures only by the QA hook `@env KOPERCAD_STEP_PACE_MS=4000` (4 s after each part); normal use has no pause. The bar is a share of work (shapes 0-10 %, solids 10-70 %, simplify 70-100 %), no time estimate is shown.

## New scenarios (head)
- 2074-crane-model-reading-stop (1366x768), 2074b-crane-model-reading-stop-1920 (1920x1080): pass, check_layout clean, pictures in shots/ (reading, stopped).

## Existing crane-model and Hoist in 3D scenarios
Head: 16 runs, 16 passed, 0 blocking findings. Main: 14 runs, 14 passed. The only finding is the same S4 on both:
F-001 S4 9611-crane-model-motion-hook 1366x768 "2 pair(s) of controls may overlap" (identical on clean main, not from this PR).

Scenarios run on both: 9610, 9611, 9611b, 9612, 9612b, 9613, 1730, 1730b, 1750-hoist-3d-saved, 1760-hoist-3d-travel-limits, 9600 (each at its sizes).

## Unit tests
novo-interop progress_fraction_stays_inside_its_stage_band; novo-app the_stage_line_never_counts_above_the_total, stop_cancels_the_reading_and_goes_back_to_the_generic_crane, the_reading_status_carries_progress_text_that_never_overcounts.
