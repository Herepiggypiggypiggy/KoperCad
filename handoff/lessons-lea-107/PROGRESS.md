# LEA-107 progress

2026-12-16: split agreed with the safety lane (coordinator relay 09:17Z). Wrote both lessons, lint and quality --strict clean, walks 28270 and 28272 pass at 1366x768 and 1920x1080, baseline updated. PR follows once the test run is green.

## 2026-12-17
- Built-in safety relay model merged (PR 2990, crates/novo-sim/src/cog/builtin/, tests in crates/novo-sim/tests/safety_relay.rs, guard walk 29100).
- lea107-two-channels now runs live: predictions first, then live, reset on release, e-stop, no restart, never-bridge, done (11 steps). Walk 28272 is generated (e-stop steps manual); 28273 is the hand-edited copy that clicks the e-stop badge by coordinates (494,234 at 1366x768; 881,314 at 1920x1080), because no QA command toggles a pole badge size-independently (hold_device does not toggle a latching pole).
- Trap: the `lesson_qa` currency test compares the generated walk with the file; hand edits belong in a separate scenario.
- Trap: a background gate dies on session restarts; run it in chunks in the foreground.
- Open: fold both lessons into the safety lane's path safety-fundamentals and drop lea-107-more once its example estop-machine lands.
