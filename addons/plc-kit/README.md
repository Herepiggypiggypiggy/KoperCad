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
- **Schneider module library** (kind `parts`, `data/parts/plc-schneider-*.parts.toml`): 98 Modicon parts, M241 and
  M262 controllers, TM3 expansion modules and bus couplers, TM4, TMS and TMC4. Values were read from the Schneider
  hardware guide each row links; heat and some supply currents the guides do not state are marked estimated.
  Family profiles `schneider-m241`, `schneider-m262` and `schneider-tm3`.
- **Beckhoff module library** (kind `parts`, `data/parts/plc-beckhoff-*.parts.toml`): 254 EtherCAT terminals,
  couplers and CX controllers, with values read from the Beckhoff documentation page each row links. Heat and the
  controllers' supply current are marked estimated. Family profile `beckhoff-ethercat`. **Not the whole Beckhoff range:**
  TwinSAFE safety terminals are missing, as are other terminal families not listed in the handoff.
- **WAGO 750/753 module library** (kind `parts`, `data/parts/plc-wago-*.parts.toml`): 286 modules, couplers and controllers from
  WAGO's data sheets (linked per row); heat is marked estimated. Family profile `wago-750`. **Not the whole
  WAGO range:** most controllers, several couplers and order variants are missing.
- **Phoenix Contact Axioline F library** (kind `parts`, `data/parts/plc-phoenix-axioline.parts.toml`): 15 modules and
  couplers from Phoenix Contact data sheets (linked per row, distributor copies). Family profile
  `phoenix-axioline-f`. **A small selection only.**
- **Allen-Bradley library** (`plc-rockwell-*.parts.toml`): Compact 5000 and 1769 Compact I/O modules from Rockwell
  Automation technical data publications (distributor copies). CompactLogix 5380 controllers and 1769 power supplies included. **Partial:** see the handoff for what is missing.
- **Mitsubishi and Omron libraries** (`plc-mitsubishi-iq-r`, `plc-omron-nx`): MELSEC iQ-R and NX-series digital
  modules, CPUs, power supplies, analog and safety units from the makers' documents. **Partial:** see the handoff for what is missing.
- **Reading the maker libraries:** `max_ambient_c` is the maker's limit for horizontal mounting; other mounting positions
  often allow less, so check the maker's document. A relay output's `channel_current_a` is the lower of the AC and 24 V DC
  ratings; the row's source note gives the other one.
  Width, height and depth carry no estimate mark in the app; each row's source note says where they come from.
  Schneider sizes are read from dimension drawings, and they and the WAGO heights and depths have had no independent check.
- **NX-series temperature, heater burnout and encoder units** (`plc-omron-nx-units`) and **iQ-R 8-channel analog
  modules** (`plc-mitsubishi-analog`) are read from the maker's data sheets and not yet checked by a second reader.
  Not included: NX-EC0212/EC0222 and the SSI and pulse output units, which have no I/O layout the card can use.
- **More rows, also not yet checked by a second reader:** NJ, NX5 and NX7 CPU units and NX communication units
  (`plc-omron-nj-nx`), POINT I/O digital modules, the 5069-AENTR adapter, 1756 digital modules and the iQ-R remote
  head, two network modules and seven simple motion modules. Sizes are missing where the document gives none.
- **Allen-Bradley, Mitsubishi and Omron rows** that no second reader has checked say "not confirmed" in their source note
  (`not_confirmed = true` in the row). The 1769 modules' 24 V bus draw and the 1769 power supplies' 24 V rail are recorded
  (`backplane_current_24v_a`, `backplane_supply_24v_a`) but no supply budget adds them up yet; add them by hand.
  Field-side (SA) supply of the Compact 5000 inputs is not recorded.
- **Allen-Bradley values** come from distributor-hosted copies of older publication revisions (1769-TD006G of March 2020,
  5069-TD001M of April 2022 and others); Rockwell's current revisions were not checked.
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
