# Handoff: lessons ALU-312 and ALU-320

Branch `claude/project-thread-meaoy3`, one PR from main. Status of all 11 lessons: `ready` (walked by real input, replay passes).
Aluminium lead: `cmsg_01TV2QyH4AYw9X2aTmgUsuhC3CwynuLYH7rjuD6giBrefr`. Pipeline owner (rules W1-W36): `...AWDDr8VLjPdxVx9VNvijP5`.

## Resume
- Build: `CARGO_TARGET_DIR=/home/user/ctarget cargo build -p novo-app -p novo-cli`. Lessons are embedded: after a lesson edit run `touch crates/novo-app/build.rs` first.
- Checks: `kopercad-cli lesson lint --warnings`, `lesson quality <id> --strict`, `lesson scorecard`, `lesson drift`, `cargo test -p novo-app --lib every_shipped_lesson`, `... the_lesson_registry_file_is_current`, `... anchors_doc_is_current`.
- Registry after new anchors: `kopercad --dump-lesson-registry /tmp/reg.json && cp /tmp/reg.json assets/lessons/registry.json`; anchors doc: `UPDATE_ANCHORS_DOC=1 cargo test -p novo-app --lib anchors_doc`.
- Walks: `scripts/qa.sh run qa/scenarios/4390-alu-312-walk.qa --size 1366x768 --out <fresh dir>`. QA numbers: 4390-4395 (312), 4400-4404 (320). Hand written, names without `-lesson-`.

## What the app got (found by the walks)
- `commissioning.who` now registers the click that opens the By menu (it did not, the open menu hid the button); the name box inside is `commissioning.who_name`.
- New anchors: `commissioning.punch_title`, `punch_add`, `sign_name`, `redline_change`, `redline_text`, `redline_add`, `commissioning.who_name`, `build.raise`; new signal `build_problem_raised`.

## Traps
- Draft lessons only show with "Show draft lessons" ticked in All lessons; walks start a lesson from the Aluminium chip list (`Start #n`). Rows below nine need `scroll 600 450 -600` first.
- Native dialogs: `answer_dialog <path>` before the click lets a walk really export and import field results and write the report. Replay cannot, so those steps carry `manual`.
- At 1366 the Assembly window opens over the docked Learn card when Commissioning is open; the records lesson tells the learner to drag it left. Two docked panes (Learn plus Bench output) squeeze the card so options clip; the walk scrolls the card. Both belong to the learn card pane stack lane.
- Predict options need no click on Next afterwards beyond the tick; steps with `pause` are for predict/expect only.

## Left out on purpose (standards rule: no norm value without a held copy)
- alu-312-records: no IEC 61439 routine or dielectric values, no clause text; the lesson tells the learner to check the app's table copy against their licensed edition.
- alu-312-wire-test: no insulation limits or test voltages; the values the app shows are read from the screen, not quoted.
- alu-320-terminals: no Annex A conductor ranges, no torque tables, no DIN 46228.
- alu-320-ferrules: no ferrule colour code.
Nothing is held back whole; these four are trimmed.
