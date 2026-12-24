# PLC kit handoff

- Generator: `crates/novo-examples/src/lineup/station.rs`; app entry `run_plc_station`; wizard and card in `addons/plc-kit/pack/data/`.
- A kit data change needs the fixture rebuilt: `scripts/build-plc-kit-addon.sh`, copy to `qa/fixtures/addons/`.
- The wizard table turns into stacked rows with four columns, which moves the paste box (scenarios 28610/28612 click y=240).
- Remote node: `[[section]] standalone = true` in the cabinet spec keeps it off the bolted lineup.
- Open: the sister builder thread wants `into_site` for `generate.plc_station` (site params and named ports).
