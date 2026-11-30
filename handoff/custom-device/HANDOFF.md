# Custom device creator: handoff

Branch `claude/project-thread-f157gp`. Engine `crates/novo-parts/src/custom_device.rs` (14 tests).
Editor hook `Catalog::set_device_defaults` and `edit::apply_device_defaults` in `novo-editor`.
App `crates/novo-app/src/app/custom_device.rs` (window, save, remove), catalog sync in
`symbol_folder.rs` (`build_library` layers builtin, project, folder), search button in
`command_field.rs` (`make_device`), New part form in `parts.rs`. Tests: `custom_device_tests.rs`,
`crates/novo-tests/tests/custom_device.rs`. QA scenario `qa/scenarios/9820-custom-device.qa`.

Storage: the project holds `custom_device.<slug>` text properties in the project info (TOML spec); the
library folder (`Preferences > My symbol folder`, default `<data dir>/KoperCAD/symbols`) holds
`custom/<slug>.toml` (symbol) and `.kcdevice` (spec). The id is `custom/<slug>` in both. The project's
copy wins; placing a library device copies it into the project first (`ensure_custom_in_project`).

Resume: `cargo test -p novo-parts --lib custom_device`, `cargo test -p novo-app --lib custom_device`,
`cargo test -p novo-tests --test custom_device`.

Traps: tests must set `settings.symbol_folder` to a temp dir or they write to the real library folder;
a symbol id never changes after save (renaming keeps the slug); a pin name is at most 6 characters
(8 mm pitch); Bar shape allows top and bottom pins only.
