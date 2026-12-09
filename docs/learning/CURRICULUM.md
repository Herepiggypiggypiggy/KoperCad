# The KoperCAD curriculum: four programmes, named after metals

Status: proposal for Tadjiro, 2026-12-09. It groups the 16 tracks of `PIPELINE.md` (and the research plans in
`ADVANCED-PLANS.md`) into programmes with levels, prerequisites, entry and exit criteria and a capstone
each, and adds the courses the first plan lacked. Nothing here is built yet except the lessons that
exist today.

The aim is a university, not a help page: a learner who finishes **Koper** knows why the rules are the
rules, can judge a design they did not draw, and can say where the program's own numbers stop being
exact. Content is written in our own words from the engine and public method; no norm text is copied
and nothing here is a certification. "CMSE-level depth" is a depth target for the Machine Safety
courses, not a claim that a lesson prepares a person for the exam.

## 1. The ladder

| Programme | Level | Who it is for | Entry | Exit |
| --- | --- | --- | --- | --- |
| **Tin** | 1xx Foundations | Someone new to the program, or to schematics | none | Capstone plus self-check 1xx |
| **Aluminium** | 2xx Practitioner | Draws and builds real panels | Tin exit, or the placement self-check | Capstone plus self-check 2xx |
| **Gold** | 3xx Professional and specialist | Owns a machine's design end to end | Aluminium exit | Capstone plus self-check 3xx, one chosen specialism |
| **Koper** | 4xx Mastery | Senior engineers, reviewers, trainers | Gold exit | Thesis project judged by the engine and a design review |

Names: tin, aluminium and gold are conductive metals as asked; Koper is copper in Dutch, and the last
rung. (Open question: silver would be the better conductor and could sit between Aluminium and Gold if a
fifth rung is wanted; four is proposed.)

Course codes: `TIN-101`, `ALU-210`, `GLD-330`, `KOP-410`. A course is a learning path of 4 to 8 lessons
(about 1.5 to 3 hours). Prerequisites are advice shown as "Do first", never a lock, as today.

## 2. What the engine gives us and what it needs

Exists: lessons, learning paths (`paths.toml`), `needs`, challenge lessons with hints and an explanation
(`kind = "challenge"`), progress per user, replay and claims gates, the scorecard (this PR).
Needed, in one small lane first (the "programme layer"):

- `programmes.toml`: programme, level, courses (ordered path ids), entry and exit criteria text.
- A **capstone** is a lesson with `kind = "capstone"`: the learner builds or repairs a whole project and
  the engine grades it with the same checks the examples use (Check, safety functions, calculations,
  cabinet fit, heat). A capstone is passed when the listed gates are green.
- A **self-check** is a set of challenge lessons with no hints, planted faults and engine-graded
  checks, run locally (no network, no certificate; progress records "passed" only). Scoring is a plain
  list of gates met, so the learner can see why.
- A Programme page in the Learn window: ladder, progress per course, next course.
- Scorecard columns for programmes: every course has a capstone or an owner, every lesson Dutch.

## 3. The courses

Legend for the last column: **today** = can be written on the current engine; **builds** = waits on
the named lane (see `ADVANCED-PLANS.md`); **new** = no lesson exists. Existing lessons are rewritten on
spec-built examples as `PIPELINE.md` says.

### Tin: foundations (1xx), about 8 courses, 40 lessons, 8 hours

| Code | Course | Content | Source track | Status |
| --- | --- | --- | --- | --- |
| TIN-101 | First hour | Place, wire, potentials, tags, settings, the standard | L1 Start | rewrite |
| TIN-102 | Reading a drawing | Read an example, cross references, partners, the Command field | L1, L2 | rewrite |
| TIN-103 | A motor starter | Power and control circuit, seal-in, macros | L2 Circuits | rewrite |
| TIN-104 | Terminals and cables | Strips, screens, cables, wire numbers | L3 | rewrite |
| TIN-105 | Checks and issue | Design checks, generated pages, BOM, PDF, handover | L4 | rewrite |
| TIN-106 | Try it live | Live view, coils and contacts, predict the starter | L2 | rewrite |
| TIN-107 | Safety fundamentals | Hazard, safety function, e-stop, stop categories, why two channels | L11 (part) | today |
| TIN-108 | Fault finding basics | The three "won't" challenges, why is it lit or dead | Fault track | today |
| Capstone | Draw, check and issue a starter project from a blank page | | | today |

### Aluminium: practitioner (2xx), about 14 courses, 75 lessons, 16 hours

| Code | Course | Content | Source | Status |
| --- | --- | --- | --- | --- |
| ALU-201 | Elegant design I | Clean schematics, page structure, naming, tags, reuse and macros, what experienced engineers do differently | new | today |
| ALU-202 | Cabinet and panel building | Layout, rails, ducts, routing, cut lengths, labels, plate drawing, right-sizing | L5 | rewrite |
| ALU-203 | The workshop | Workshop pack, work cards, kitting, wire-it, bench output, drill plan | L5 | rewrite |
| ALU-204 | 3D and review | View, edit and build order in 3D, measure, section | L6 | rewrite |
| ALU-205 | PLC fundamentals | CPU and cards, channels, addresses, I/O list, naming, spare policy | L7 | rewrite+new |
| ALU-206 | PLC programming with the simulator | Ladder and structured text basics, run the program against the live circuit | L7, L14 | builds: PLC program simulation lane |
| ALU-207 | Machine safety I | Risk assessment, required level, stop categories, e-stop and guard circuits | L11 | today (risk graph) |
| ALU-208 | Power and protection I | Cable and drop calculations, short-circuit, protection curves, single line | L12 | today |
| ALU-209 | Heat I | Losses, steady heat, sizing, cooling advice | L8 | rewrite |
| ALU-210 | EMC I | Net classes, segregation, shield and bonding on the plate | L9 | rewrite |
| ALU-211 | Fault scenarios | Inject faults in the simulation, find them with live potentials, typical field faults | new Fault track | today |
| ALU-212 | Documentation craft | Revisions, change reports, review notes, report pages, handover set | L4 | rewrite+new |
| ALU-213 | Standards and numbering | Drawing standard, tags, wire numbering schemes, IEC 81346 | L1, L3 | rewrite |
| ALU-214 | Energy efficiency I | Standby, power factor, motor choice, drive vs bypass at part load | new | builds: energy estimate lane |
| Capstone | Design a small packaged machine (conveyor with a drive and an e-stop) to a handover pack | | | today |

### Gold: professional and specialist (3xx), about 24 courses, 110 lessons, 25 hours

Core (all learners take these), then one specialism of their choice before the capstone.

| Code | Course | Content | Source | Status |
| --- | --- | --- | --- | --- |
| GLD-301 | Machine safety II: calculation | PL route and SIL route on one function, B10d, DC, CCF, PFHd, estimate not certificate | L11 | today |
| GLD-302 | Machine safety III: devices and circuits | Guards, locking, light curtains, two-hand, enabling, mode selector, safety relay vs safety PLC, muting interface | L11 | builds: library batches A, E |
| GLD-303 | Drives and safe motion | STO, SS1, brake, stopping time, safe distance, hoist and winch | L13 | builds: G5, G7 |
| GLD-304 | Validation and documentation | Test plan per function, fault injection, safety function sheet, technical file | L11 | builds: F1, G8, G9, link B |
| GLD-305 | PLC analog and fieldbus | 4-20 mA, burden, shield, PROFINET lines and rings, IO-Link, remote I/O | L14 | builds: B1 to B3 |
| GLD-306 | PLC safety and structure | Safety PLC, I/O naming at scale, program structure, Cogs device models | L7, L14 | builds |
| GLD-307 | Power and protection II | Selectivity, coordination type 1 and 2, transformers, busbars, 61439 assembly | L12 | today |
| GLD-308 | Power quality and supply | Harmonics, power factor and detuning, earthing systems, RCD and drives, UPS, generator, metering | L12 | builds: research threads A, D, E, F |
| GLD-309 | Drives and motors | Drive, motor at frequency, braking resistors, shared DC bus, bypass | L13 | verify |
| GLD-310 | Heat II | Airflow, vents and fans, CFD, 61439 heat records | L8 | rewrite |
| GLD-311 | EMC deep dive | Cable classes, keep-clear zones, hot spots, EMC check findings, fix-it challenges | L9 | rewrite+new |
| GLD-312 | Commissioning and testing | Commissioning mode, punch list, wire test, insulation and continuity records, FAT and SAT sheets | L6 | rewrite+new |
| GLD-313 | Retrofit | Document an existing machine, import and compare, reuse parts, change with revisions, minimal-downtime cut-over | new | today (imports, compare) |
| GLD-314 | Cost-smart design | Part choice vs cost, copper and cabinet size, standardisation, variants to save engineering hours | new | builds: cost estimate lane |
| GLD-315 | Variants and automation | Options, spec-sheet generation, parametric macros, report designer, CLI and Python | L15 | today |
| GLD-316 | Interchange | EPLAN, DXF/DWG, AutomationML, STEP, parts import, add-ons, Ask Claude | L16 | today |
| GLD-317 | IEC and NFPA/UL for export | Symbols, wire colours, sizes in AWG, breaker and listing rules, 60204-1 vs NFPA 79, what changes in the drawing | new | builds: NFPA standards pack |
| GLD-318 | Hazardous areas | Zones, protection concepts, marking, what changes in wiring and parts (ATEX/IECEx), by method only | new | builds: zone fields in the model |
| GLD-319 | Documentation and standards II | Technical file, instructions for use, drawing standards, naming at project scale | new | today |
| GLD-320 | Panel building II | Assembly sequence, torque and ferrules, tests, labels, shipping | L5 | rewrite+new |
| GLD-321 | Energy efficiency II | Load profiles, drive savings, metering and monitoring | new | builds |
| GLD-322 | Elegant design II | Large projects: structure tree, function groups, locations, templates, reuse across a plant | new | today |
| GLD-323 | Fault scenarios II | Intermittent faults, welded contacts, wrong phase order, earth faults, nuisance trips; build a fault set | new | builds: F1 |
| Capstone | A machine line: safety, PLC, drive, power and cabinet co-designed to a handover pack and a validation record | | | builds |

### Koper: mastery (4xx), about 10 courses, 45 lessons, 12 hours plus the thesis

What separates a schooled engineer from an unusual one is judgement under constraints, not more
features. Koper courses use the engine to grade work, and every one ends in a review a person can read.

| Code | Course | Content |
| --- | --- | --- |
| KOP-401 | Design review | Review a flawed project. Planted defects of every kind (calculation, safety, naming, layout, heat, EMC, documentation); the learner files findings, the engine scores them against the planted list and reports the ones missed |
| KOP-402 | Fault forensics | From symptoms, logs and measurements back to the cause: build a fault tree, test each branch with the simulator, state what would change the conclusion |
| KOP-403 | Co-design | Safety, PLC and power designed together: where the safety function crosses the PLC, the drive and the supply; common cause across all three |
| KOP-404 | Whole-site design under constraints | A plant with a supply limit, space limit, cost cap and standards set; decompose into cabinets, locations and cables; defend the split |
| KOP-405 | Optimisation and trade-offs | Cost vs heat vs availability vs safety margin; Pareto thinking with the engine's numbers; knowing when a margin is the product |
| KOP-406 | Honest numbers | Which results are exact, which are estimates, what error to expect, how to validate a model against a known case, how to write the limits into the documentation |
| KOP-407 | Standards judgement | Reading a requirement for its intent, when a deviation is justified, how to record the rationale and the compensating measures |
| KOP-408 | Lifecycle and maintainability | Design for fault finding, spares, retrofit, obsolescence; documentation that survives the author |
| KOP-409 | Build your own tools | Cogs device models, custom parts, macros as products, add-ons, scripting a design generator and its gates |
| KOP-410 | Teach it | Write a lesson with the pipeline and pass its own gates; run a design review for a junior |
| Thesis | Koper thesis project | A real design brief chosen from a set: engine gates green, cost and heat budgets met, safety achieved vs required recorded, a written rationale of at most two pages, a design review passed |

## 4. The extra tracks, answered

Is there already a fault scenarios track? No. Today there are three challenge lessons (coil won't pull
in, motor won't hold, motor won't stop), `emc-fix-it`, and the simulation features for faults
(`sim.faults`, `sim.add_fault`, "Why is this lit or dead?") with no lesson. ALU-211 and GLD-323 and the
Fault finding basics in TIN-108 make it a track of its own, about 12 lessons.

Tadjiro's additions, and what else is worth considering:

| Idea | Where it sits |
| --- | --- |
| Commissioning and testing | GLD-312 |
| Retrofit | GLD-313 |
| Cost-smart design | GLD-314, KOP-405 |
| Hazardous areas | GLD-318 |
| IEC vs NFPA/UL for export | GLD-317 |
| EMC deep dive | GLD-311 |
| Documentation craft and standards | ALU-212, GLD-319 |
| Panel building and workshop | ALU-203, GLD-320 |
| Energy efficiency | ALU-214, GLD-321 |
| Maintenance and spares planning | KOP-408 |
| Quality, audit and traceability (records, signed-off revisions, supplier data) | GLD-319 or KOP-408 |
| Software for engineers (Python, CLI, bulk edit) | GLD-315, KOP-409 |

## 5. How it gets built

Same pipeline as the lessons: a spec-built base, replay gate, claims tests, scorecard, baseline ratchet, QA
evidence. Order:

1. Programme layer (one thread): `programmes.toml`, capstone and self-check kinds, the Programme page,
   scorecard columns. Needs the coordinator's OK for the engine change in `novo-learn` (no new crate).
2. Tin, rewritten first: it is the front door, and most of it is rewrites on spec-built bases.
3. Machine Safety (TIN-107, ALU-207, GLD-301 to 304) and PLC (ALU-205, 206, GLD-305, 306): the two
   largest programmes; lessons that "ship today" first, the rest as drafts that flip when the build
   lane merges.
4. Aluminium and Gold in parallel threads by area; Koper last, because its capstones grade with the
   gates the earlier courses introduce.
5. The Koper design reviews need planted-defect projects: built by a spec variant of each example
   (`defects.toml` next to the example spec) so a review is reproducible and graded.

Counts: about 300 lessons in all, of which 70 exist today and need a rewrite; the rest are new.
Each course is one thread-sized job; each programme gets an owner thread and a reviewer pairing as in
`PIPELINE.md`.
