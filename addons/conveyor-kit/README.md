# The Conveyor and packaging kit add-on (Factory builder lane D3)

An optional add-on (`conveyor-kit-<version>.kcaddon`, add-on API 3). It is **never** bundled with the installer,
the zip or latest-build: people install it from the catalogue (`Herepiggypiggypiggy/kopercad-addons`, File >
Add-ons > Available). Plan: `handoff/kits/conveyor-kit-plan.md`.

## What it holds today

Six machine modules under `pack/data/modules/` (descriptor schema 1, `docs/design/site-modules.md`).

| Module id | Domain | Machine | Main ports |
| --- | --- | --- | --- |
| `conveyor.belt` | conveyor | belt section, 1.1 kW gear motor | 400 V supply, infeed (any item), discharge (1 l bottle), pull-cord zone, discharge sensor |
| `conveyor.zero-pressure` | conveyor | 24 V roller zones, accumulation | 24 V DC supply, infeed, discharge, zone full, pull-cord zone |
| `packaging.filler-oil` | packaging | volumetric oil filler, 4 heads | 400 V supply, product inlet DN 40, bottles in and out, E-stop, guard door, Profinet slave |
| `packaging.labeller` | packaging | wrap-around labeller | 230 V supply, bottles in and out, E-stop |
| `packaging.case-packer` | packaging | 6 x 1 l case packer | 400 V supply, compressed air, bottles in, cases out, E-stop, guard door, Profinet slave |
| `packaging.palletiser` | packaging | layer palletiser | 400 V supply, cases in, full pallet out, crane pick point, crane-in-zone interlock, light curtain, E-stop |

Interlocks follow one rule on every product machine: `downstream_blocked` (input, from the next machine) and
`inlet_blocked` (output, to the machine before). The filler inlet takes the delivery of
`pump-station.duplex` of the Process and pumping kit through a DN 50 to DN 40 reducer.

## Honest limits

Every rating is `basis = "estimate"` with a `source` line saying it is a planning value **not read from a maker
data sheet**. The first hardware rows (Siemens V20, SEW and NORD gear motors, Interroll RollerDrive, Sick and
Omron sensors, see the plan, section 9) come with the parts file and replace these. Item kinds are fixed per
descriptor (a belt carries a 1 l bottle by default); the site sets the item per instance. Safety categories are a
design choice of the module, not a certification. The `generate.*` names are the names the configurators will
expose.

## Add a module

Add `pack/data/modules/<module id>.module.toml`; `scripts/build-site-kit-addon.sh conveyor-kit` writes the
`[[contribute]]` table. `cargo test -p novo-site --test kit_conveyor` loads every file, runs the matcher
self-test, reads the header like the add-on host and holds the estimate rule.

## Build

```
scripts/build-site-kit-addon.sh conveyor-kit       # target/addons/conveyor-kit-0.1.0.kcaddon
kopercad-cli addons inspect target/addons/conveyor-kit-0.1.0.kcaddon
```
