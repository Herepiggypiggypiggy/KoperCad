# PLC and controllers kit

Status: design (draft). Owner: PLC-kit thread. Related: [addons.md](addons.md), [crane-kit.md](crane-kit.md) (same package pattern and host kinds), [plc.md](plc.md), [plc-link.md](plc-link.md), `addons/controllers/`, the catalogue repo `kopercad-addons` (own thread).

## Decision

Tadjiro (2026-12-10): PLC and controllers become an optional **kit** add-on, grown from the existing `controllers` add-on. Add-ons are never bundled; they install on demand from the catalogue. Engines, checks and standards stay in core.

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
- First families, chosen for public documentation: Siemens S7-1200/1500 + ET 200SP, Beckhoff EL/EK terminals, WAGO 750, Phoenix Contact AXC/Axioline, Rockwell Micro800 and CompactLogix, Mitsubishi iQ-F, Omron NX. Order is a decision for Tadjiro; the default order is as listed.

## What the user sees

- **Simulate > PLC kit** (and Ctrl+K "PLC", "I/O wizard") while the kit is enabled: I/O wizard, Families, Examples.
- Add card (existing command) offers the vendor module rows as a list once a family is installed.
- A kit not installed leaves no trace. A project made with it opens without it; cards keep their `plc.*` keys, kit-only items show "needs PLC kit".

## Work split (threads)

0. **Host kinds** are the crane-kit thread's PRs (`parts`, `wizard`, `example`, `template`, `lesson-pack`, `cogs-library`). This lane starts on what needs no host change.
1. **Data schema and checks (core, small):** the module-row schema, `family.toml`, the data test that enforces sources. First PR of this lane.
2. **Family libraries**, one thread or PR per family (data only, own source notes).
3. **Package and CI:** `addons/plc-kit/`, pack job, catalogue publish.
4. **I/O wizard and `generate.plc_io`** in `novo-plc`, with known-case tests (counts, spares, power budget).
5. **Examples and templates** (reuse `plc-cabinet`; example gate and scorecard).
6. **Lessons** (PLC track: I/O planning, bus topology, analog loops, fault finding on I/O) through the lesson pipeline and its gate.
7. **Move**: remove nothing from core without a PR that keeps core lessons green.

## Open questions

- Family order and licensed datasheet access: needs Tadjiro (public datasheets only until then).
- Whether a family sits in its own package once the kit passes a size limit (decide at first measurement).
