# PLC and controllers kit

Status: design (draft). Owner: PLC-kit thread. Related: [addons.md](addons.md), [crane-kit.md](crane-kit.md) (same package pattern and host kinds), [plc.md](plc.md), [plc-link.md](plc-link.md), `addons/controllers/`, the catalogue repo `kopercad-addons` (own thread).

## Decision

The owner (2026-12-10): PLC and controllers become an optional **kit** add-on, grown from the existing `controllers` add-on. Add-ons are never bundled; they install on demand from the catalogue. Engines, checks and standards stay in core.

## Where things are today

- `addons/controllers/` is the virtual radio only (wasm engine from `novo-controller`, Radio panel, generic 3x2 profile). It is not a PLC library.
- PLC support is core: `novo-plc` (cards, channels, addresses, I/O list, generators, CSV and tag link), `app/plc/*`, the `io` report, lessons `plc-panel` and `plc-io`, example `plc-cabinet`, PLC channel fault kinds in the simulation.
- There are no vendor module rows (CPUs, I/O cards, power supplies, bus couplers) in the parts catalogue yet.

## The split

**Stays in core** (every machine needs it): `novo-plc` engine (layouts, addresses, I/O list, generators, link formats), the PLC check rules, PLC symbols, channel faults in the simulation, the live view, the controller host, Cogs, safety. The core lessons `plc-panel` and `plc-io` stay as the basics (generic card, no vendor).

**Goes into the kit:**

| Part | Kit contribution kind (API 3, see crane-kit.md) |
| --- | --- |
| Vendor module libraries per family: CPU, DI, DQ, AI, AQ, special, power supply, bus coupler, remote I/O, HMI, safety PLC. Each row has channels (`DI16 DQ8`), voltage, current per channel and group, power, width, order number, datasheet source and a confidence tag | `parts` |
| Address-style and tag-export profiles per family (Siemens `%I0.0`, Rockwell tags, Codesys, Beckhoff, Mitsubishi, Omron) | `parts` rows plus a small profile table read by `novo-plc` |
| I/O wizard: pick family, enter signal counts and types, get cards, spares (default 20 %), power budget, groups, then the drawn I/O pages | `wizard`, calling a core generator `generate.plc_io` |
| PLC examples: small machine, conveyor with remote I/O, safety PLC cell, bus topology | `example` |
| Templates: PLC cabinet per family | `template` |
| PLC course lessons (a programme track beyond the core basics) | `lesson-pack` |
| Cogs for typical field devices (analog loop, 2-wire sensor, valve with feedback) | `cogs-library` |
| Cabinet-ready 3D and mounting data per module | inside `parts` |

The radio profiles stay in the `controllers` add-on; the PLC kit declares it as a dependency only if a lesson needs it.

## Package layout

One kit `plc-kit` (a single package keeps install simple), with families as data folders so a family can be added without code. Vendor families ship as separate optional data add-ons only if size demands it later.

```
addons/plc-kit/pack/manifest.toml
addons/plc-kit/pack/data/families/<family>/modules.parts.toml
addons/plc-kit/pack/data/families/<family>/family.toml     # address style, export profile, rack rules
addons/plc-kit/pack/data/wizard/io.wizard.toml
addons/plc-kit/pack/data/examples/<id>/
addons/plc-kit/pack/data/lessons/
addons/plc-kit/pack/data/cogs/
```

The existing `controllers-addon` CI job pattern builds, tests and keeps the package. Tests install the kit from the repo build (bundled-for-tests path from the crane-kit plan).

## Data rules (the high bar)

- Every module row carries `source` (datasheet title, edition, page), `confidence` (`datasheet`, `catalogue`, `estimate`) and a date. A row without a source is refused by the data test.
- Numbers that are estimates (heat loss, inrush) are tagged and shown as estimates in the UI.
- Only public datasheet facts. No vendor CAD files, logos or EPLAN part data (private). Never contact vendors.
- First families, chosen for public documentation: Siemens S7-1200/1500 + ET 200SP, Beckhoff EL/EK terminals, WAGO 750, Phoenix Contact AXC/Axioline, Rockwell Micro800 and CompactLogix, Mitsubishi iQ-F, Omron NX. Order is a decision for the owner; the default order is as listed.

## What the user sees

- **Simulate > PLC kit** (and Ctrl+K "PLC", "I/O wizard") while the kit is enabled: I/O wizard, Families, Examples.
- Add card (existing command) offers the vendor module rows as a list once a family is installed.
- A kit not installed leaves no trace. A project made with it opens without it; cards keep their `plc.*` keys, kit-only items show "needs PLC kit".

## Configurators

I/O wizard (`generate.plc_io`), 24 V power budget, bus topology, analog loop (scaling, wire break, accuracy budget, estimate), safety I/O module selection (PL/SIL stays in core), cabinet kit (module rows to rail, door HMI cutout, 3D shapes).

## Simulation (the kit's own, like the crane kit's 3D sim)

General engines stay in core; plant models, scenes and content live in the kit.

- **Virtual PLC runtime**: deterministic fixed-step scan (read inputs, run logic, write outputs), scan time and jitter, watchdog, run/stop/fault, retentive memory. Logic from Cogs rules or a sandboxed IEC 61131-3 interpreter (Structured Text first, then Ladder, FBD, IL). It interprets the standard subset; it is not vendor firmware, and unsupported vendor instructions are listed.
- **Scan-cycle view**: phases, scan time, task load, input-to-output latency timeline (estimate).
- **I/O forcing and watch**: force table with a visible marker and a handover check, watch table, trends, breakpoints, step by scan, record and replay.
- **Virtual plant** bound to the drawing by address: sensors, valves, motors, cylinders, tanks, analog processes (first-order lag plus dead time); field-side and PLC-side fault injection reusing the channel fault kinds.
- **3D scenes**: conveyor and sorting, bottling and packaging, tank and pump, door and gate, with product flow, jams and throughput. The conveyors and packaging kit reuses the runtime and plant engines.
- **Test bench**: scripted cases, regression runs, rung/step coverage, report into the handover pack.
- **Bus timing model**, **operator-panel mock** with alarms, **GRAFCET** pages and simulator, **PLCopen XML** exchange.

Host dependency added: a `simulation` contribution kind (engine wasm, plant models, scene data), to be added by the crane-kit host work since the crane sim needs it too.

## Work split (threads)

Full list with order and dependencies: project mount `handoff/kits/plc-kit-plan.md` (27 threads, T1 to T27). Summary of order: T1 module-row schema and data test, T2 family profiles; T3 package and CI; T4 one thread per vendor family; T5 I/O wizard; T6 power budget; T17 runtime, T18 interpreters, T19 scan/force panels, T20 plant engine, T21 product flow, T22 3D scenes, T23 test bench; T7 bus topology, T8 analog, T9 cabinet data, T10 Cogs, T11 examples, T12 templates, T13 lessons (three threads), T14 export helpers, T15 safety PLC, T16 QA, T24 to T27 bus timing, HMI and alarms, GRAFCET, PLCopen. Nothing starts before the owner answers the open questions.

## Open questions

- Family order and licensed datasheet access: needs the owner (public datasheets only until then).
- Language priority for the runtime (default Structured Text first) and whether PLCopen XML is enough or a vendor project import is needed (needs sample files).
- Whether a family sits in its own package once the kit passes a size limit (decide at first measurement).
