# Live hold: handoff

Branch claude/project-thread-ay4ejk (kopercad). Files: crates/novo-app/src/app/live.rs (card block + latch), live_hold_tests.rs, qa/scenarios 2925*, 611*, 1790*.
Overlap with the simulate-fixes thread (PR #2091): only live.rs if that PR also touches the Live card.
Cause found headless: the story/hint text above Operate changes height, the button moves 21 px (test `the_button_does_not_move_while_it_is_held` fails on main). egui itself keeps the hold in headless runs, so the real-app release was not reproduced; the latch (`primary_down`) makes the hold independent of where the button or pointer is.
This cloud box had no GPU, so no screenshots/QA run: evidence must come from a session with a display.
Resume: CARGO_TARGET_DIR=... cargo test -p novo-app --lib live_hold
