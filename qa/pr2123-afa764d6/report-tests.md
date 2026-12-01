# Headless guard for PR 2123: live_hold_tests

Code source at git afa764d6 (the later commit 152c7299 only adds QA evidence files).
Command: `cargo test -p novo-app --lib live_hold`

## On clean main (origin/main bacb4084e7 with live_hold_tests.rs, its mod line and the test-only `hold_is_down` accessor added)

```
test app::live_hold_tests::the_button_does_not_move_while_it_is_held ... FAILED
test app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1366 ... ok
test app::live_hold_tests::the_hold_stays_down_when_the_pointer_drifts_off_1366 ... ok
test app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1920 ... ok
thread 'app::live_hold_tests::the_button_does_not_move_while_it_is_held' (12584) panicked at crates/novo-app/src/app/live_hold_tests.rs:157:5:
the button moved from y 290 to 269
test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 2584 filtered out; finished in 9.28s
error: test failed, to rerun pass `-p novo-app --lib`
```

The guard `the_button_does_not_move_while_it_is_held` fails on main: the Hold to press button slides 21 px up while held. The other three (400 held frames at 1366x768 and 1920x1080, pointer drifting 25 px off) pass on main in the headless run, because egui keeps the press by widget id; the real-window release was not reproduced headless, so those three only protect the latch.

## On the PR head (152c7299, code of afa764d6)

```
test app::live_hold_tests::the_button_does_not_move_while_it_is_held ... ok
test app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1366 ... ok
test app::live_hold_tests::the_hold_stays_down_when_the_pointer_drifts_off_1366 ... ok
test app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1920 ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 2572 filtered out; finished in 13.98s
```
