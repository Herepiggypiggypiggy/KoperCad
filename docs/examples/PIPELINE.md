# Example pipeline

Design for building, checking and maintaining KoperCAD's shipped examples. Status: design (this
document); nothing here is built yet except the gates marked "exists today".

An example is the product's showcase. A new one must be a recipe, and an old one must never rot when
a feature changes. Today the nine gallery examples, the motor starter and the three templates are
about 6,800 lines of hand-written Rust builders (`crates/novo-app/src/app/example/*.rs`,
`app/template/*`, `crates/novo-examples`). They share a drawing `Kit`, but each decides its own
cabinet, parts, wiring and checks, and only some features (heat, cable entries, Cogs, numbering,
norms checks) reach each one.

## 1. Inventory: what an example consists of

Every example is described by the same twelve component groups. The scorecard (section 5) reports
each as `done`, `partial`, `missing` or `n/a (reason)`, so no example silently lacks a layer.

| # | Group | What it holds | Source of truth in the model |
| --- | --- | --- | --- |
| 1 | Structure | Plant `=`, locations `+`, function groups, project tree filing, project info (name, description, supply voltage, short-circuit kA) | `Structure`, `ProjectInfo` |
| 2 | Pages | Drawn pages, order, titles, page kinds, generated pages (contents, terminal plan, cable schedule, PLC, safety) | `Page`, `PageKind` |
| 3 | Symbols and devices | IEC 60617 symbols by library key, device tags (IEC 81346), multi-symbol devices, cross references, contact images | `SymbolInstance`, `Device` |
| 4 | Wiring | Wires by pin name, potentials and net names (L1/L2/L3, N, PE, 24V, 0V), junctions, wire numbering scheme, wire sizes, auto-route default, no overlaps | `Wire`, `Potential`, `novo-wiring`, `novo-numbering` |
| 5 | Terminals and cables | Terminal strips, same-name join, cable proposals at location borders, cores, shields, cable entries (E1-E4) | `Terminal`, `Cable`, `novo-terminals`, `novo-cables` |
| 6 | PLC and I/O | CPU and cards, channels drawn with `to plc`, addresses, I/O list, field signals | `novo-plc` |
| 7 | Parts | Real catalogue articles (maker, order number, ratings, size, mass, heat loss, drill basis), no gaps in BOM, no placeholder prices | `Part`, `novo-parts` |
| 8 | Cabinet | Enclosure (right-sized from the parts), mounting plate, rails, ducts, device placement, clearances, drilling, door and cut-outs, fill ratio, cable entries and glands | `novo-layout`, `MountingPlate` |
| 9 | Heat and airflow | Per-device losses, steady thermal result inside device limits, vents and fan, CFD preview where useful | `novo-thermal`, `novo-cfd`, `novo-heatview` |
| 10 | Simulation | Live circuit run, machine and drive models, Cogs for custom devices, controller bindings, fault injection | `novo-sim`, `novo-drive`, `novo-machine`, `novo-controller`, Cogs |
| 11 | Norms and checks | Design checks (zero errors and warnings), IEC 60204-1 rules, 61439 assembly records, safety function (62061 / 13849), EMC rules, conductor rating | `novo-checks`, `novo-emc`, `novo-safety` |
| 12 | Outputs and teaching | Handover set (PDF, Excel, workshop sheets), report pages, QA screenshots, lessons that reuse the example's data, README/gallery card | `novo-reports`, `novo-pdf`, `novo-learn` |

## 2. The spec: one source of truth per example

Hand-edited JSON project files are not used. Each example is a **spec** that a script turns into the
project, reproducibly, through the same editor commands a user's clicks use (the `Kit` already does
this; the spec makes the inputs data instead of code).

```
examples/<id>/
  example.toml        identity, structure, supply, pages order, gates and tolerances
  devices.toml        device tag, symbol key, part key, page, position, group
  wiring.toml         wires as (device.pin -> device.pin) with potential/net names
  plc.toml            cards, channels (address, tag, field device)       [if any]
  cabinet.toml        enclosure intent (size is computed, not typed), rails, ducts, entries
  sim.toml            bindings, machine/Cogs models, scenarios           [if any]
  README.md          what it shows, who it is for, where to find it, honest limits
  golden/            hashes and small text goldens (BOM, wire list, I/O list, check result)
```

Rules:

- **Recipe, not coordinates.** Devices are placed by a column/row grid per page with the page layout
  helper; absolute millimetres only where the drawing needs it. Wiring uses pin names, never ids.
- **Sizes are derived.** The enclosure is chosen from the placed parts (device fill 20-60 % of the
  usable plate, at least 20 % spare), not typed. The band follows the fit engine (`novo_layout::fit`):
  it reserves 20 % for ducts plus 20 % free space on top of the device gaps, so a right-sized plate
  has its devices at about a quarter to a half of it. The right-sizing thread owns that algorithm;
  the pipeline calls it and gates on the result.
- **Parts are real.** Every device names a catalogue key. A part without maker data fails the
  `parts` gate unless the spec marks it `generic = true` with a reason.
- **Illustrative stays labelled.** Supply values and ratings the spec invents are marked as
  illustrative in the project description, as the motor starter does today.
- **Schema version** in `example.toml`; a migration note is required when it changes.
- **No customer material.** Examples are built from generic public knowledge (existing rule).

The generic builder lives next to the `Kit` in `novo-app` (it needs the editor). The spec types and
their validation (unknown keys, missing parts, duplicate tags) are pure and belong in
`novo-examples`, which today depends on `novo-core` only. Open question for the coordinator: whether
that needs a new crate or may extend `novo-examples` with `serde` and `toml`.

## 3. Quality gates

One gate runner builds each example from its spec and fails the build on any item. Existing tests
cover part of this (`app/example/tests/gallery.rs`: opens clean, pages/terminals/cables counts,
no overlapping ducts, heat inside limits, BOM without gaps, drilling output); the pipeline makes
the list complete, per example, and reports it.

| Gate | Pass condition |
| --- | --- |
| G-build | Spec builds deterministically; two builds give identical project JSON |
| G-checks | Zero errors and zero warnings in Check; Standards check without findings the spec has not explained |
| G-wiring | No wire overlaps, no unconnected pins that are not declared spare, wire numbers unique, every net named |
| G-parts | Every device has a catalogue part; BOM has no gaps; ratings pass the parts rating checks |
| G-cabinet | No device or duct overlaps; clearances kept; device fill inside the 20-60 % band (warning below it: stock sizes come in steps); plate is the smallest standard size in which `fit::candidates` places every device (this check fails); entries and glands exist for every cable |
| G-heat | Steady result inside each device's limit; spare margin reported; vents/fan present when needed |
| G-sim | Where the spec has `sim.toml`: scenarios run, reach the stated end state and keep the stated invariants |
| G-plc | I/O list complete and unique addresses; every card channel used or spare |
| G-golden | BOM, wire list, I/O list, terminal plan, check result match `golden/`; `--update` only in a PR meant to change them |
| G-outputs | Handover set exports without error; PDF page count and bookmarks as in `golden/` |
| G-visual | QA scenario screenshots at 1366x768 and 1920x1080 for each page group, cabinet, 3D and heat; `check_layout` clean; evidence on the mount at `qa/pr<N>-<sha8>/` |
| G-docs | `README.md` present, says where the user finds it; gallery card and Start centre entry exist |

CLI (built, PR 2585): `kopercad-cli example list | build <id> | verify <id> | inventory <id> |
scorecard | update-golden <id> | scenario <id> --number N | baseline [--update]`. `scorecard` prints
the section 1 table per example and is what a PR attaches.

**Baseline ratchet.** `examples/baseline.txt` records the status of every gate and component group
of every example. The test `the_scorecard_is_not_worse_than_the_baseline` in `novo-examples` (run by
the normal CI test job) fails a change that makes any cell worse; a change that improves cells passes,
and should run `kopercad-cli example baseline --update` so the better state is kept. A new example
is not checked until it is in the baseline.

## 4. The recipe for a new example

1. `kopercad-cli example new <id>` writes the skeleton under `examples/<id>/` with the files above.
2. Fill `example.toml` and `devices.toml`; run `build` and open it in the app.
3. Add `wiring.toml`; run `verify` until G-wiring and G-checks pass.
4. Add parts, `cabinet.toml` and heat; fix what G-cabinet and G-heat report.
5. Optional: PLC, simulation, lessons.
6. `update-golden`, add QA scenarios, add the gallery entry and Start centre card, write the README.
7. PR names where the user finds it in the app.

## 5. Scorecard and modernisation order

Step 0 of execution is a measured scorecard of the current examples (builder runs once, counts per
component group, runs every gate in report mode). Nothing is modernised before it exists, so each
PR can show which cells it turned green.

Examples in scope: motor starter, crane cabinet, crane simulation, motor control centre, PLC
cabinet, pump station, roller door, conveyor line, bottle filling line, EMC example, and the three
templates (crane, pump station, motor control centre). Lessons that use an example's data are
re-checked by their claims tests after each example changes.

Known gaps to expect (to be confirmed by the scorecard, not assumed): cable entries and glands,
Cogs and Simulate coverage beyond the crane, heat result per example, norms records (61439
assembly), wire sizing and numbering scheme, real parts instead of generic ones, oversized or
overlapping cabinets (the right-sizing thread is fixing the latter now).

## 6. Execution split

| Thread | Scope | Depends on |
| --- | --- | --- |
| P1 Spec and builder | Spec types, validation, generic builder on the `Kit`, `example new/build`, port the roller door as proof | this design, coordinator OK on crate question |
| P2 Gates and scorecard | Gate runner, `example verify/inventory/scorecard`, goldens, QA scenario template, CI hook | P1 skeleton (can start on today's builders) |
| P3 Cabinet | Consumes the right-sizing thread's algorithm as gate G-cabinet and as the builder's enclosure choice | right-sizing thread |
| M1 Small examples | Motor starter, roller door, pump station | P1, P2 |
| M2 Machines | Crane cabinet, crane simulation (Cogs, hoist, fault injection), crane template | P1, P2 |
| M3 Plants | Conveyor, filling line, PLC cabinet (I/O, field wiring) | P1, P2 |
| M4 Distribution and EMC | Motor control centre, EMC example, pump/MCC templates | P1, P2 |
| M5 Lessons and docs | Lessons re-pointed to spec-built examples, README per example, gallery cards | M1-M4 |

P1 and P2 run in parallel; M1-M4 run in parallel after P1 lands; each M thread ends with its own
evidence on the mount and a scorecard diff.
