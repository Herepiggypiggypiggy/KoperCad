# Factory builder D2: process and pumping machine modules

Scope: the machine modules (`*.module.toml`) of the Process and pumping kit, so a site can place a pump station, booster, tank, treatment skid or air handling unit and connect it by the matcher (`novo_site::matcher`).

Done
- Kit package skeleton `addons/process-pumping/` (API 3, `[[contribute]] kind = "machine-module"` written by `scripts/build-site-kit-addon.sh`).
- Five modules: pump-station.duplex, pump-station.booster, tank.process, water-treatment.unit, ventilation.unit.
- Tests `crates/novo-site/tests/kit_process_pumping.rs` (+ shared `kit_common`).

Next, in order
1. Replace estimates with maker data sheet values (parts thread, with a source link each).
2. Cross-kit tests (pump delivery into the oil filler) once D3 is merged: lives in a site test, not in either kit.
3. Wire `generate.pump_station`, `generate.water_treatment`, `generate.ventilation_unit` (names reserved in the descriptors) when the configurators exist.
4. Stand-in ids `core.motor-load`, `core.tank` are named in `[sim]`; S4 owns them. Solver ids `plant.hydraulics`, `plant.air` belong to the process solver threads.

Open questions
- The schema has no process or air-handling domain, so all five use `pump-station`.
