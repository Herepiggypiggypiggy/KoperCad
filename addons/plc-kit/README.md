# The PLC kit add-on (packaging, D5)

An optional add-on (`plc-kit-<version>.kcaddon`, add-on API 3). It is **never** bundled with the installer, the
zip or latest-build: people install it from the catalogue. Plan: `handoff/kits/plc-kit-plan.md`.

Today it carries:

- **PLC I/O wizard** (kind `wizard` + `template`): Simulate > PLC kit is not there yet; open it with Ctrl+K "PLC I/O wizard".
  You list signal groups (contact closes or opens, valve, relay, lamp, 4-20 mA input, analog output) and the card
  sizes; it draws a complete cabinet (400 V incomer, 24 V supply sized from the estimated load, protected branches,
  CPU, cards cut from the signals plus a spare share, every channel wired to its field device, sized cabinet).
  Generator `generate.plc_station` (`novo_examples::lineup::PlcStation`); planning values, no maker modules chosen.
- **Analog loop wizard** (kind `wizard` + `template`): Ctrl+K "Analog loop wizard". A table of 4-20 mA and
  0-10 V loops (2, 3 or 4-wire, with or without an isolator) is drawn to the analog input card with terminals,
  screened cables and screens, and a report gives loop resistance, burden, the voltage left at the transmitter,
  the longest cable, accuracy and scaling. Generator `generate.plc_analog_loops` (`novo_examples::analog`).
  Card figures: planning estimate, or Siemens AI 8xU/I HF from its data sheet; isolator: estimate, or Phoenix
  Contact MINI MCR-2-RPSS-I-I from its data sheet. Resistance thermometers (Pt100, Pt1000 on 2, 3 or 4 wires) and thermocouples
  (J, K, N, T) are drawn straight to the card, with lead error, cold junction and cable length; card figures from the
  Siemens AI 8xU/I/RTD/TC ST manual or a planning estimate, sensor tolerance an estimate. No PLC program.
- **Siemens module library** (kind `parts`, `data/parts/*.parts.toml`): 222 Siemens parts in three files (S7-1200
  including G2, S7-1500 with ET 200MP, ET 200SP): CPUs, I/O, fail-safe and technology modules, communication modules,
  power supplies, interface modules, BaseUnits, front connectors, rails and memory cards. Every technical value was
  read from the Siemens data sheet each row links; a value a sheet does not state is left out. Parts the sheet marks
  as spare part are listed as phasing out. In the app: **Draw > PLC > Add PLC card**, the **Module** list (type to
  search), and the parts catalogue with its other parts. Schema in `docs/parts/plc-modules.md`, checked by
  `cargo test -p novo-tests --test plc_kit_parts`.
  Not in the library yet: HMI panels, SIPLUS variants, the S7-1200 G2 modules other than the CPUs and six signal
  modules and boards, drilling data and STEP models.
- **Family profiles** (kind `plc-family`): `siemens-s7-1200` and `siemens-s7-1500`, limits read from the data sheets.
- **Machine modules** (kind `machine-module`, file `*.module.toml`, schema in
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
