# The PLC kit add-on (packaging, D5)

An optional add-on (`plc-kit-<version>.kcaddon`, add-on API 3). It is **never** bundled with the installer, the
zip or latest-build: people install it from the catalogue. Plan: `handoff/kits/plc-kit-plan.md`.

Today it carries machine modules only (kind `machine-module`, file `*.module.toml`, schema in
`docs/design/site-modules.md`). Content threads add files under `pack/data/` and never edit `pack/manifest.toml`:
`scripts/build-plc-kit-addon.sh` writes one `[[contribute]]` table per file it finds.

| Module | Maker part | Role on a site |
| --- | --- | --- |
| `plc.siemens-s7-1511-1-pn` | 6ES7511-1AK02-0AB0 | PROFINET controller, 24 V in |
| `bus.siemens-et200sp-im155-6-pn-st` | 6ES7155-6AU01-0BN0 | remote I/O head, chains the line |
| `bus.siemens-scalance-xc208` | 6GK5208-0BA00-2AC2 | switch, eight ports |

Every port says `basis = "exact"` (read from the named maker data sheet) or `"estimate"` with its reason. Build:
`scripts/build-plc-kit-addon.sh`. Check: `cargo test -p novo-tests --test site_modules` (loads every module of every
kit, validates, runs the matcher self-test and the pairings above). The generic radio module lives in the
controllers add-on (`addons/controllers/pack/data/generic-radio-3x2.module.toml`).
