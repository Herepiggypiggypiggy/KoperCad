# Factory builder D3: conveyor and packaging machine modules

Scope: the machine modules of the Conveyor and packaging kit: belt, zero-pressure roller conveyor, oil filler, labeller, case packer, palletiser.

Done
- Kit package skeleton `addons/conveyor-kit/` (API 3, `machine-module` contributions written by `scripts/build-site-kit-addon.sh`).
- Six modules and tests `crates/novo-site/tests/kit_conveyor.rs` (+ shared `kit_common`).
- Product chain filler -> labeller -> case packer -> palletiser connects Direct; belt into filler needs a buffer; palletiser pick point matches a crane lift zone.

Next, in order
1. Cross-kit test (pump station delivery into the oil filler through the reducer) after D2 merges.
2. Maker rows for the estimates (plan section 9: Siemens V20, SEW and NORD gear motors, Interroll, Sick, Omron).
3. More modules: merge/sort, diverter, incline, accumulating roller as a separate item kind, packaging cell with PLC variant.
4. `generate.conveyor_line`, `generate.packaging_cell` when the configurators exist.
