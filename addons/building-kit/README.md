# The building and installation kit add-on

An optional add-on (`building-kit-<version>.kcaddon`, add-on API 3), never bundled with the installer, the zip or
latest-build. Plan: `handoff/kits/building-kit-plan.md`. Today it ships the **machine modules** of the Factory builder
(lane D6): one `*.module.toml` per board type under `pack/data/modules/`. Other content (wizards, parts, examples,
lessons) is added by their own threads under `pack/data/`; nobody edits `pack/manifest.toml`, the build script
`scripts/build-building-kit-addon.sh` writes the `[[contribute]]` tables.

| Module id | What it is | Ports |
| --- | --- | --- |
| `building.board-1ph` | Distribution board, one phase | supply 230 V 25 A in; sockets 16 A and lighting 10 A out; trip contact; heat |
| `building.board-3ph` | Distribution board, three phases | supply 400 V 25 A in; 16 A three-phase feeder, sockets, lighting out; trip contact; heat |
| `building.subboard` | Garage, shed or workshop sub-board | feeder 400 V 16 A in (a distribution circuit); sockets and lighting out |
| `building.meter-cabinet` | Main switch and kWh meter | supply 400 V 63 A in, board feed out, Modbus TCP meter, trip contact |
| `building.lighting-power` | Lighting and sockets section of a hall or shop | 230 V 16 A in; switched lighting and sockets out; 24 V lighting command in, contactor feedback out |

Every figure is an estimate with a source line: typical planning values, or a NEN 1010:2020+C1:2024 reading from our own-words
summaries. Nothing is called exact, because the device data (IEC 60898-1, 61008, 61009) and NEN 3140 are not held.
The tests are `crates/novo-site/tests/building_kit.rs`.
