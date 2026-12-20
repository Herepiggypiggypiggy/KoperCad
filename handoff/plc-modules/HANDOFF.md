# Handoff: PLC, bus and radio modules

- Modules: `addons/plc-kit/pack/data/modules/*.module.toml`, `addons/controllers/pack/data/generic-radio-3x2.module.toml`. The kit build script generates the `[[contribute]] kind = "machine-module"` rows; the controllers manifest has one by hand and is now API 3.
- Values: exact only where read from the maker data sheets (links in each file); everything else `estimate` with a reason. S7-1511 numbers were read from the 6ES7511-1AK02-0AB0 sheet (Conrad copy, 20.04.2022).
- Traps: `peak_current_a` is the sheet's max current for the CPU and switch (no inrush read); ET 200SP inrush 3.7 A is real. The radio safety port claims category 0 on purpose (no rating for a stand-in), so the matcher refuses it against a category 3 need. Validation warns `sim: no solver and no stand-in` until S4 stand-ins land; the test tolerates exactly that warning.
- No app UI yet: modules are read by `novo_addons::Capabilities` and used by the site configurator (S5/S6) when it lands.
