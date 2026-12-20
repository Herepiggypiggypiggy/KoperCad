# Handoff: crane external devices (L3b)

State 2026-12-18: code and data done on branch claude/crane-ext-devices-l3b in kopercad.

Where things are
- Module set: addons/crane-kit/pack/data/modules/external-device.module-set.toml (pages feed, socket_box, grab_control; page repeat `per_unit,per_input:ext.count`, filed by `ext.{n}.on_unit.{unit}`).
- Answers per crane: crates/novo-addons/src/kit_content/crane_answers.rs (`crane_ext_values`).
- Wizard table: addons/crane-kit/pack/data/wizards/configure-crane-std.wizard.toml (field ext_rows) and the column list in kit_content/generators.rs; old kept rows load through `with_column_defaults` in wizard.rs.
- Sizing: crates/novo-drive/src/sizing/drive_design.rs `external_design`, `ExternalKind`; assembly in crates/novo-examples/src/crane_profile/assemble.rs (`design_external`, `annotate_external`); `{xpanel}` placeholder in pages.rs.
- Tests: crates/novo-examples/src/crane_profile/ext_device_tests.rs (gate matrix 25 cases, about 45 s debug), crane_std_wizard.rs, crane_answers.rs, drive_design.rs.
- Add-on fixture qa/fixtures/addons/crane-kit-0.1.0.kcaddon rebuilt with scripts/build-crane-kit-addon.sh (CRANE_KIT_CLI, CRANE_KIT_DIST); scripts/gates/crane-kit.sh passes.

Resume
- export CARGO_TARGET_DIR=/tmp/tgt; cargo test -p novo-examples --lib ext_device; cargo test -p novo-tests --test crane_std_wizard; cargo test -p novo-addons -p novo-drive --lib.
- Every kit PR conflicts on the .kcaddon: take main's, rebuild.

Traps
- A repeat list `a,b` only splits at `per_` pieces: write `per_unit,per_input:ext.count`.
- Conditions cannot hold `{unit}` on the right: use the flag key `ext.{n}.on_unit.{unit}`.
- Pooled boxes (cable reel) must use separate pins for the in and out side of a core, or the two wires overlap.
- Wizard table columns must equal the generator's `ext.rows` columns (generators.rs) in order and kind.
