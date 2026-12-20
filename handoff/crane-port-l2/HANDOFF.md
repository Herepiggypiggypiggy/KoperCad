# Handoff, lane L2 (sizing and maker tables)

State: see PROGRESS.md. Code: `crates/novo-drive/src/sizing/drive_design.rs` (rows carry `source`, items carry `source`),
`crates/novo-examples/src/crane_profile/tables.rs` (parts rows to catalogue rows, with tests that are hand calculations),
data `addons/crane-kit/pack/data/parts/crane-tables.parts.toml`, sources `docs/parts/crane-tables-sources.md`.
Rules: a deciding value must be `maker_datasheet` or `typed`; `estimated` rows are skipped and reported. Never copy a table
from the original configurator or its archive (customer data in aggregate): read maker documents instead and cite them.
After any change to kit data rebuild the fixture: `scripts/build-crane-kit-addon.sh`, copy to `qa/fixtures/addons/`, run `scripts/gates/crane-kit.sh`.
Privacy: both screeners clear the provenance list before any push.
