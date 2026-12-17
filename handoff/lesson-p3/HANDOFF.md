# Handoff: lesson lane P3

Branch `claude/project-thread-ozw5sm` (repo kopercad). PR 2687, head 2bfca47e (code), evidence on the mount qa/pr2687-2bfca47e.

What exists
- `kopercad-cli lesson qa <id> --number <n> [--dir assets/lessons] [--out qa/scenarios]` writes `<n>-lesson-<id>.qa`; prints `N of M steps by real input` and each gap.
- Mapping (lesson_qa.rs `op_lines`): command -> its key (Keymap::workflow) or Ctrl+K and the command label (punctuation keys go through the command field); place -> place key, symbol alias (`mcb`), Enter, `click_sheet x y`, Esc (a tool armed by the step before is not armed again); wire -> `drag_pin A B` with the select tool, or `click_pin`/`click_sheet` bends with the wire tool when it is armed or the op has bends; select -> `click_device`/`click_pin`; feed row -> `drag_sheet` with 8 mm pitch; predict -> `click_text` of the right option.
- A ticked step moves on by itself; `Next` only after a reading or paused step. A step whose how says `(Esc)` gets Esc twice and a `Close pane` click after its shot.
- Gaps use "Do it for me" (Skip), marked `NOT BY REAL INPUT`; `lesson qa` prints them (live badges, page jumps, Cabinet edits... see ROADMAP).

Commands
- Build: `CARGO_TARGET_DIR=/tmp/kc-target cargo build -p novo-app -p novo-cli` (first build about 10 min; touch crates/novo-app/build.rs after a merge before QA).
- Run: `scripts/qa.sh run qa/scenarios/400[1-5]-lesson-*.qa --out /mnt/project-files/qa/pr<N>-<sha8>` (about 6 min for all five at both sizes).
- Regenerate after a lesson edit: `kopercad-cli lesson qa <id> --number <n>`; `scripts/qa-index.sh`.

Traps
- Held keys work (`key_down` needs the test-user layer to pass `phase`; it does since the P3 follow-up). Opening the wheel needs a hold of 0.25 s on the wall clock: use `wait_s`, not `wait`.
- Scenario numbers 4000 to 4099 are reserved for walks; unique numbers are tested.
- INDEX.md conflicts after merges: run `scripts/qa-index.sh` again.
