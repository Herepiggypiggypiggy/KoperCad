# Handoff: PLC runtime

Branch `claude/project-thread-1fb4rt`. PR: see PROGRESS.md.

State: T17 engine written and tested in `crates/novo-sim/src/program/controller.rs`, tests in `crates/novo-sim/tests/controller.rs`. No UI uses it yet (T19 is next).

Resume:
- `CARGO_TARGET_DIR=/home/user/target cargo test -p novo-sim --test controller`
- `cargo clippy -p novo-sim --all-targets -- -D warnings`, `scripts/fmt.sh`

Talk to: plant models thread (`...JAGKaNfmbPxmCUkgimqav7`, agreed `IoImage`/`IoValue` defined in novo-sim), PLC kit thread (`...44APUG1tMEzWSoWbaVA7zz`, owns kit files and `family.toml` T2 which will carry scan defaults per CPU).

Traps and decisions:
- Inputs given to `Controller::scan` persist: release a button explicitly.
- Timing is a model: statements times `ns_per_step` plus a fixed I/O cost. Never present it as measured; the UI must say estimate.
- Forces stay active in STOP (as on common CPUs); FAULT turns program outputs off, forced outputs stay.
- A hand edit through `runtime_mut` is not recorded, so a replay diverges there on purpose.
- `Bench` and the program window still use `Runtime` directly; moving them to `Controller` must keep the retry-after-fault behaviour the lesson tests rely on, or change the tests with a reason.


## Leftover test branches (2026-12-25)
Temporary branches from a push investigation, deleting is blocked from the cloud session; delete by hand later: claude/zz-test, claude/zz4, claude/zz5-1, claude/zz5-10, claude/zz5-11, claude/zz5-2, claude/zz5-3, claude/zz5-4, claude/zz5-5, claude/zz5-6, claude/zz5-7, claude/zz5-8, claude/zz5-9, claude/zz6-1032, claude/zz6-17000, claude/zz6-5127, claude/zz8

## 2026-12-30 pause
Bundle PR 4769 (branch claude/plc-bundle-all, head d69a4fb7, draft) = 4057+4060+4073 merged onto main 7bc523d2, two conflicts resolved. Clippy, 65 plc/census tests, novo-sim tests pass. Evidence build (scripts/qa-evidence-build.sh 4769) was stopped mid-run: scenario 3327 "Take snapshot" click failed at 1366 and 1920 (dock layout changed on main: scroll before click, see traps). Next: fix 3327 and any other failing 33xx scenarios, rebuild evidence, un-draft, ask Main B (PR ends in 9 -> odd: cmsg_...BjCYUVSaMY5zfGunmDy7GZ), then close 4057/4060/4073 with a link comment.

## 2026-12-30 10:10 second pause (PR 4769)

Next: after the strict reviewers pass the head of PR 4769 it merges; then close 4057, 4060 and 4073 only once the bundle is in main. Scenarios use `click_text "Close"` to close Live potentials at the start (the PLC window has collapsible sections and a short dock at 1366). `qa-evidence-build.sh` can stop on a tar "file changed" message: use `--repack`. Disk: `scripts/free-disk.sh`, and delete stale `target/debug/build/<crate>/<hash>` folders older than a few hours.

## Open points (2026-12-31, paused for session room)
- PR 4769 head pushed after the second reviewer round. NOT yet done: the value check (`mutate_fast.py 4769 <head>`, see coordination/review-gate), the evidence folder for this head, the pack request.
- Closing "Live potentials" stops the PLC scans: the circuit is only solved while the live view is on (`solved_base`). The PLC window now says so ("The scans stand still"). Decision pending: should scans run with the live view off?
- Recorder at 1366: the recorder lives in Live potentials, which does not fit above the PLC window. A user can close the PLC window first (scenario 3335 does). Scenarios 3323 (1920) and 3335 (1366) are a pair; 3328 stays at 1920 (it needs live scans and room).
- Setpoint field: typing a number was a fault in `hmi_ui.rs` (fixed, test `a_number_typed_into_the_setpoint_field_reaches_the_program`). Scenario 3324 does not type a limit yet: with Live potentials closed the write is never scanned; a scenario needs the live view on and enough room.
- 3312, 3313 (1366) and 3310a fail on plain main too: rows asked from the ledger thread.
