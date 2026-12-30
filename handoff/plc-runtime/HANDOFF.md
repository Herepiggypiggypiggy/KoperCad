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
Scenario fixes in progress on branch claude/plc-bundle-all (committed below): main's PLC window now has collapsible sections and a short dock at 1366, so scenarios must close "Live potentials" (`click_text "Close"`) before using the PLC pane. Done: 3327 (passes both sizes), 3320/3324/3329 now pass; still failing at 1366: 3328 (Profile lines, "runs (" not on screen), 3323 (needs Live potentials Recorder button, so Close cannot be used; scroll/expand differently). Then: run 3319-3334 at both sizes (cmd: `target/debug/kopercad-cli qa run <files> --out /tmp/q`), push, `scripts/qa-evidence-build.sh 4769`, un-draft, ask Main B (odd), close 4057/4060/4073 with a link comment, tell the queue thread (told: 4057/4060 are folded into 4769).
