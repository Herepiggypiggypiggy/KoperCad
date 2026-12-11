# Crane kit K2: template, wizard and parts readers (host kinds)

Scope: the three add-on API 3 content kinds `template`, `wizard`, `parts` (plan `docs/design/crane-kit.md`, K2).

Done
- `novo-parts` `addon_rows.rs`: `.parts.toml` reader, a source on every value, rows join the catalogue below the user's own.
- `novo-addons` `kit_content/`: template and wizard readers, generator table (`generate.crane_project`, `generate.plant_project`), `Content::load`.
- App: templates in the Start centre and Ctrl+K, wizard window, generators run through the existing template builders.
- Fixture add-on `qa/fixtures/addons/src/kit-demo`, scenario 27350.

Next (other threads)
- K11 crane configurator: extends `generate.crane_project` with more parameters (additive) and adds its own wizard file.
- A generator that needs a table parameter (duty class load spectrum, K12): the `Rows` parameter kind and the `table` field are built and tested; no generator uses them yet.
- Wizard `engine` field (sandboxed wasm step) is reserved and refused.
