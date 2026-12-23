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
