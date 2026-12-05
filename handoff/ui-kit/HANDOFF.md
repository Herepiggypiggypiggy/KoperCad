# UI kit: handoff

Branch `claude/project-thread-6dk8or` (both repos list it; work is in kopercad). PR: see PROGRESS.md for the number and head SHA.

State: components, gallery and lint are written and tested; the PR goes to the even/odd lead via the coordinator.

Resume:
```
export CARGO_TARGET_DIR=/home/user/kcad-target
cargo test -p novo-theme kit
cargo test -p novo-app --test ui_kit_lint -- --nocapture     # report
KOPERCAD_UI_LINT=baseline cargo test -p novo-app --test ui_kit_lint -- --nocapture   # new baseline numbers
cargo test -p novo-app ui_kit_gallery
```

Decisions:
- Kit lives in `novo-theme/src/kit/` (no new crate). Existing widgets stay in `widgets.rs`; the kit doc table points at both.
- NumberField puts the unit outside the editable text and outlines an out-of-range or model-rejected value; Esc reverts through egui's DragValue.
- Lint is warning mode by default. `ratchet` mode compares with `tests/ui_kit_lint_baseline.txt`. Deliberate violations: `// ui-lint: allow <rule>`.

Traps: dropdown needs ids that are `Hash + Debug`. Headless widget tests must clear `textures_delta` (see `kit::headless`).
