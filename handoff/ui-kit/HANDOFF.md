# UI kit: handoff

Merged: PR 2477 (2026-12-05). Follow-up work goes in new PRs from main.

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

## Migration procedure (rounds 1 to 9)
- Kit helpers: `NumberField`, `integer_field(_sized)`, `count_field`, `number_committed(ui,&response)` (commit on release), `dropdown`, `dropdown_sized`, `dropdown_of(_sized)` (any Clone value, any label type), `widgets::segmented` for 2 to 4 choices, `novo_theme::data` for named colours.
- Lists that select nothing (action lists) or have disabled entries keep ComboBox with `// ui-lint: allow raw-combo-box (reason)`.
- A kit field is wider and splits number and unit: QA scenarios that click by place or by "400 A" text need new coordinates. Lists of 8+ items have a search box: type and press Enter.
- Baseline: on a conflict take main's file, run `KOPERCAD_UI_LINT=baseline cargo test -p novo-app --test ui_kit_lint -- --nocapture | grep -E "^[a-z-]+=[0-9]+"`, write it, check with `KOPERCAD_UI_LINT=ratchet`.
- Next: T8 owns heat, cabinet, view3d sliders, radios and colours; M3 flips the lint to error after that.
