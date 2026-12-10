# Advanced feature map and learning tracks

Status: first map, 2026-12-09, from the command table (393 commands in `crates/novo-workflow/src/commands/*.rs`,
eleven groups), the menus, `docs/lessons/COVERAGE.md` and the shipped lessons. "Lesson mentions" counts
how often the command id appears in any `assets/lessons/*/lesson.toml`: 0 means no lesson names it,
not that no lesson teaches the idea (a lesson may use the Command field or a button). 271 of the 393
commands are named by no lesson. Plans for tracks L11 and up are fed by the research threads (functional
safety methods, safety circuit patterns, advanced power and drives, advanced control); their outlines are
merged into `PIPELINE.md` section 6 when they arrive.

"Advanced" here means a feature a person meets after the first hour: it needs a base skill (Start, Circuits)
and often a norm or a calculation behind it.

## Map

| Area | Feature (command or window) | Where found | Lesson mentions | Existing lesson | Proposed track |
| --- | --- | --- | --- | --- | --- |
| Safety | Safety functions (`check.safety`), PL/PFHd calculation aid, safety sheets export, safety I/O | Check menu, Export | 8 / 4 | safety-circuit, safety-functions | L11 Safety design |
| Safety | Emergency stop, guard door, two-hand, muting patterns; safety relay and safety PLC wiring | Circuit library, examples (crane, filling line) | 0 | none | L11 |
| Safety | Validation: test plan, fault exclusion, proof test, SIL claims | Safety functions window | 0 | none | L11 |
| Power | Calculations: cable rating, voltage drop, breaking capacity, short-circuit withstand, disconnection (`check.calculations`, `check.electrical_inputs`) | Check menu | 5 / 1 | none dedicated | L12 Power and protection |
| Power | Per-device short-circuit current (Ik), earth fault | Calculations, devices | 0 | none | L12 |
| Power | Protection: curves, selectivity, rating (`view.protection`) | View | 5 | protection-and-single-line | L12 |
| Power | Transformers: tap, vector group, inrush, regulation, supply impedance | Parts, Calculations | 0 | none | L12 |
| Power | Busbars: impedance, 3D, collisions, DXF, layout | Cabinet, 3D | 0 | none | L12 |
| Power | Assembly IEC 61439: records, heat, insulation, short-circuit rating (`check.assembly`) | Check menu | 0 | none | L12 |
| Power | Wire sizing, N/PE conductors, conductor rating checks | Calculations, Wires | 0 | none | L12 |
| Drives | Drive run, motor at variable frequency, brake, winches, hoist and Machine view (`sim.drive_run`, `sim.motor_curves`, `sim.hoist`, `sim.hoist3d`, `sim.winches`) | Simulate | 0 | crane-hoist | L13 Drives and motion |
| Drives | Motor start simulation (`simulate.motor-start`), star-delta, reversing, soft starter | Simulate, Circuits | 2 | star-delta-starter, reversing-starter | L13 |
| Control | Controller panel (virtual operator controller), PLC program simulation, defects and walk-throughs, Why is this lit or dead | Simulate | 0 | live-view, motor-wont-* | L14 Advanced control |
| Control | Cogs: custom device behaviour (`sim.cogs`), Create custom device (`device.create`) | Simulate, Draw | 0 | none (walkthroughs in progress) | L14 |
| Control | Fault scenarios and Add fault (`sim.faults`, `sim.add_fault`) | Simulate | 0 | none | L14 |
| Control | PLC: cards, channels, addresses, I/O import, tag exports (PLCopen, TIA, Studio 5000), address plan | Draw, Export | 0-1 | plc-io, plc-panel | L7 PLC and I/O (already a track) |
| Cabinet | Place all, Auto-reconfigure, autogroup by wiring or heat, even gaps, multi-section cabinets | Cabinet workspace | 0 | cabinet-layout | L5 Cabinet |
| Cabinet | Cable entries and glands (`cabinet.entries`), enclosures catalogue, size the enclosure | Cabinet | 0 / 3 | none | L3 and L5 |
| Heat | Heat, airflow, vents and fans, filter fan, contours, ParaView export | Cabinet, 3D and heat layout | 0-31 | heat-and-sizing, cooling-* | L8 Heat design (already a track) |
| EMC | EMC view, net classes, cable classes, keep-clear zones, EMC check | View, Check | 5 | emc-* | L9 EMC (already a track) |
| 3D | Measure, section plane, align, spread, move mode, build order, wire-it in 3D, saved views, door | 3D view | 0-10 | view-3d, editing-in-3d, build-order-3d | L6 3D (already a track) |
| Variants | Project options and variants, tie selection to option, ghost what options leave out, PDF of a variant | Project menu | 0 | none | L15 Variants and automation |
| Automation | Generate pages from a spec sheet, spec sheet export, parametric macros (`macro.edit`), place devices from a list, Report designer, My reports | Project, Edit, Check | 0 | blocks-and-macros, spreadsheets | L15 |
| Automation | `kopercad-cli`, Python bindings, scripts | CLI, `novoelectric` module | 0 | none | L15 |
| Documents | Revisions: issue, compare, lock/restore page, change report; review notes | Project, Check | 0-5 | revisions-and-compare | L4 Outputs (already a track) |
| Interchange | Import EPLAN (PXF), DXF/DWG backgrounds, AutomationML, crane configurator, parts import (folder, table, STEP, CAD export), export STEP, DXF | Import/Export centres | 0-4 | dxf-and-backgrounds, parts-library | L16 Interchange and add-ons |
| Assistance | Ask Claude (`ai.assistant`), Add-ons manager, controller profile import | Menus | 0 | none | L16 |
| Commissioning | Commissioning checks, punch list, wire test | View | 10 | commissioning, wire-test | L6 |

## Proposed advanced tracks

| Track | Teaches | Base example | First lessons (working titles) |
| --- | --- | --- | --- |
| L11 Safety design | Machine safety method (risk to safety function, PL/SIL, architecture categories, PFHd), standard patterns, validation, documents | filling line, crane, motor starter with e-stop | Risk and required level; Emergency stop and guard door; Safety relay vs safety PLC; Calculate the PL; Safety sheets and validation |
| L12 Power and protection | Short-circuit and cable calculations, selectivity, transformers, busbars, 61439 assembly | motor control centre, pump station | Size a cable and check the drop; Short-circuit at every device; Selectivity curves; Supply transformer; Busbars in the cabinet; Assembly record |
| L13 Drives and motion | Frequency drives, motor at variable frequency, brake, hoist and winch runs, motion in 3D | crane, crane simulation | Drive and motor; Motor curves; Holding brake; Hoist run; Machine view |
| L14 Advanced control | Controller panel, interlocks, sequences, PLC program simulation, Cogs custom devices, fault injection and why-dead tracing | crane simulation, conveyor line, filling line | Operate a controller; Interlocks and sequences; Cogs: model a device; Inject a fault; Why is it dead |
| L15 Variants and automation | Options and variants, spec sheet generation, parametric macros, report designer, CLI and Python | motor-control-centre, pump station template | Machine options; Generate pages from a sheet; Parametric macros; My reports; Script it |
| L16 Interchange and add-ons | Import and export, parts import, STEP, AutomationML, add-ons, Ask Claude | any | Bring in an EPLAN project; Parts from a table; Hand over STEP and DXF; Add-ons; Ask Claude to edit |

Boundaries: L7 PLC, L8 Heat, L9 EMC and L10 Machines stay as they are. L10 owns the Simulate basics
(live view, Cogs walkthrough, hoist) and L13 and L14 take the advanced material, so L10's author keeps
lessons short and links onward with `next`.

## Gaps this map shows

- No lesson at all for: calculations and short-circuit, transformers, busbars, 61439 assembly, variants
  and options, spec-sheet generation, Cogs custom devices as a topic of their own, cable entries,
  Ask Claude, add-ons, CLI and Python. These are new lessons, not rewrites.
- 271 of 393 commands appear in no lesson. The Command field and menus make them findable; the lessons
  need to name the ones a learner must know, with `{key:...}` markup, so a rebound key still reads right.
- Several features still have an `early` or missing teaching path because a UI control is not finished;
  the track thread records that as a GAP note in the lesson, as the existing early lessons do.
