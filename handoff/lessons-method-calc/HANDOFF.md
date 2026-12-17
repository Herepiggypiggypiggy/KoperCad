# Handoff: method and calculation lessons (2026-12-17)

Branch `claude/project-thread-nq1xhq` (repo kopercad), one lesson PR (lessons only plus one claims test file). Status: see PROGRESS.md for the PR number and head.

What is in it
- `assets/lessons/fault-half-split`, `calc-load-from-power`, `calc-long-run` (status `early`, Dutch twins, paths `fault-finding` and new `calc-from-power-to-cable`).
- Claims: `crates/novo-app/src/app/lesson/claims_calc_tests.rs` (two tests, listed in claims.toml). They pin every quoted number: 4.7 A and 11.7 A from motor_current, Iz 17.5 A, 0.7 % at 25 m, 5.6 % at 200 m, 2.50 mm2, 3.36 %, 10 A and 20 A failing Overload.
- QA walks 38200 (load), 38201 (long run), 38202 (half-split); 38200 is hand-edited (click_sheet 48 232 for the motor circle). Walked at 1366 and 1920, all passed.
- baseline.txt updated for the three lessons. The scorecard `finished` cell is `missing` for the two calc lessons (no finished.json yet): a follow-up if a reviewer wants it.

Resume
- Build: `CARGO_TARGET_DIR=/tmp/tgt cargo build -p novo-app -p novo-cli` (about 10 min cold). QA: `scripts/qa.sh run qa/scenarios/38202-lesson-fault-half-split.qa --out /tmp/x` needs apt openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0. Free disk first (rm /tmp/tgt/debug/incremental): the test and QA build fills the allowance.
- Answer key for numbers: `kopercad-cli calc file.json` and the Calculations window agree (pump station, 400 V, 10 kA).

Traps found writing these (also in memory `lessons-method-calc.md`)
- In the pump-station example Disconnection shows Unknown (no trip curve, no PE section stated), not Fail: do not teach that row there.
- The Calculations window names "Smallest passing section" at the bottom of a failing circuit: a ready answer key for a sizing lesson.
- With the live view on, a click on a device flips it (-F3 switched off): a fault lesson must not ask the learner to select a device. Name the device by a predict question.
- A planted `contact_stuck_open` shows in the Live card as "pressed" and in the symbol as an open contact: the device is guessable from the picture.
- click_device on the motor -M1 lands on a pin and starts a wire; click inside the circle (click_sheet).
- Typing into the Inspector and Wire panel has no real-input anchor: walks use "Do it for me" for those steps (README says so). I did not type them by hand.
- Terminals -X0/-X1 are not devices a click selects; the only blank descriptions in the motor starter example.
