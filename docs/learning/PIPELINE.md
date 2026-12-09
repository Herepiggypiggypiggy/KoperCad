# Lesson pipeline

How KoperCAD's lessons are built, checked, graded and retired. It follows the example pipeline
(`docs/examples/PIPELINE.md`) and builds on the lesson engine (`docs/design/learning-modules.md`,
`novo-learn`) and the lesson plan (`docs/design/lesson-plan.md`). The onboarding thread owns the
welcome screen and help audit; this pipeline is the foundation its learning modules stand on.

## Why

Most of the 66 lessons start from a frozen `project.json` saved months ago. Their wiring, panels
and layouts are the ones of that day, so a lesson can teach a screen that no longer exists, and
nothing says so until a person gets lost. The engine already replays every lesson step in CI. What
was missing: a way to see which lessons are weak, a ratchet so they cannot get worse, a base that
is rebuilt rather than frozen, and a clean way to withdraw one.

## 1. What a good lesson is

| Column | A lesson is `done` when |
| --- | --- |
| base | It starts from a spec-built example (`@example:<id>`, rebuilt from `examples/<id>/`) or `@blank`, never a frozen `project.json` |
| shape | 5 to 12 steps, no step over 400 characters, minutes about 3 per step or less, the last step is a reading step that says what you can do now |
| teaching | Every action step has `how` lines plus a pointer, hints or a prediction |
| checks | Every action step has an `expect` (or a prediction) that ticks when the learner really did it |
| scripted | Every action step has a `solve`, or a `manual` reason, so the replay gate and "Show me how" can run it |
| finished | A lesson with three or more actions has a `finished` version to compare with |
| dutch | Title, summary, every step title, text and `how` line has a Dutch twin |
| current | `status = "ready"` (not early, draft or retired) |

`partial` means more than half of the rows qualify. `n/a` is for a lesson without actions.
The grade (0 to 100) is the share of applicable cells that are done, half credit for partial.

## 2. The pieces

| Piece | Where | State |
| --- | --- | --- |
| Lesson files | `assets/lessons/<id>/` | exists |
| Lint (format, commands, anchors, targets) | `novo-learn::lint`, run by `novo-app` | exists |
| Replay gate (each step solved on a fresh app) | `novo-app` `every_shipped_lesson_replays_*` | exists |
| Claims tests (numbers and strings a lesson quotes) | `novo-app` `lesson/claims_*` | exists |
| Scorecard and rewrite queue | `novo-learn::scorecard`, `kopercad-cli lesson scorecard / queue` | new |
| Baseline ratchet | `assets/lessons/baseline.txt`, test `the_lesson_scorecard_is_not_worse_than_the_baseline` | new |
| Skeleton | `kopercad-cli lesson new <id> --track T --example E` | new |
| Retire | `kopercad-cli lesson retire <id> --by <new> --reason "..."` | new |

No new crate: everything extends `novo-learn` and `novo-cli`.

## 3. Gates, per lesson

1. **Parse and lint**: unknown keys, bad commands or anchors, targets that do not exist (exists).
2. **Replay**: every step solved from its own `solve`, alone on a fresh app; a click-only step is
   listed with its reason (exists). A lesson whose base example changed fails here when a device,
   pin or page it names is gone: that is the "stale click" catch.
3. **Claims**: a number or string the text quotes must match engine output (exists; add one for
   every new quote).
4. **Scorecard ratchet**: no cell may get worse (new).
5. **Visual**: QA scenarios 200-209 walk lessons by real clicks at 1366x768 and 1920x1080
   (existing; "Do it for me" is Skip and does not click, so walks must click chip steps).
6. **Dutch**: `missing_nl` from lint is reported; the dutch column ratchets it.

## 4. Building a lesson on a spec-built example

1. Pick or build the example (`docs/examples/PIPELINE.md`); its recipe is the lesson's base.
2. `kopercad-cli lesson new <id> --track <track> --example <example-id>` writes a draft.
3. Write the steps: one action each, `how` lines with `{key:...}` and `{ui:...}` markup, a pointer,
   an `expect`, a `solve`. Fill the Dutch twins as you go.
4. Run `lesson scorecard`; fix `missing` and `partial` cells.
5. `lesson baseline --update`, `cargo test -p novo-learn`, `cargo test -p novo-app every_shipped_lesson`.
6. Add or extend a QA scenario in the 200-209 block; evidence from the exact head on the mount.
7. Flip `status` to `ready` in the PR that lands the feature the lesson teaches. The PR says where
   the learner finds it (Learn window, path, topic).

## 5. Retiring a lesson

`status = "retired"` hides the lesson from every list, search and path, and skips its replay;
the folder stays so saved progress still resolves. `replaced_by` names the new lesson (lint: it must
exist and not be retired); `retired_reason` is one line. Delete the folder one release later.
A rewrite PR retires the old lesson and lands the new one together, so the Learn window never
loses a topic.

## 6. Rewrite order and track prompts

`kopercad-cli lesson queue` lists lessons worst first. Sixteen tracks, one thread each, like M1-M5 for
examples. Every track thread: read this document, `docs/design/learning-modules.md`,
`assets/lessons/README.md` and `docs/examples/PIPELINE.md`; for each lesson in scope rebuild it on a
spec-built base (`project = "@example:<id>"` or `@blank`), drive its row to done in every column,
write Dutch twins, keep or extend the claims tests for any number or string it quotes, retire the
old lesson with `lesson retire <old> --by <new>` in the same PR when the rewrite gets a new id (or
rewrite in place when the topic and id stay), run `lesson baseline --update`, and attach QA
evidence (scenarios in the 200-209 block, both sizes, clicking chip steps for real). Each PR names
where the learner finds the lesson (Learn window, path, topic) and attaches the scorecard diff.
Never edit a replay or claims test to hide a stale lesson; fix the lesson. Do not touch the
welcome screen or help audit (onboarding thread owns them) and do not change other tracks'
lessons. If a lesson needs a feature the app lacks, mark it `early` with a GAP note and report it.

| Track | Lessons to rewrite (retire the old text) | Build on | Notes |
| --- | --- | --- | --- |
| L1 Start | placing-parts, wiring-modes, potentials, time-savers, drawing-standard, your-project-file, wire-it, tags-and-pages, autopilot-wires, build-mode | `@blank`, motor-starter | Current auto-wire default route, current Place tool and keymap; the first lesson must work in under 6 minutes from an empty page |
| L2 Circuits | motor-starter, cross-references, live-view, blocks-and-macros, star-delta-starter, reversing-starter, safety-circuit, predict-the-starter, coil-wont-pull-in, motor-wont-hold, motor-wont-stop | motor-starter, roller-door | Keep the three fault lessons as challenges; Cogs for custom devices where it fits |
| L3 Terminals and cables | terminal-strips, terminals-in-depth, connection-screens, interruption-points, cables-and-shields, wire-numbers | pump-station | Cable entries (E1-E4) and the numbering scheme belong in cables and wire numbers |
| L4 Outputs | design-checks, standards-check, generated-pages, wire-list-and-bom, revisions-and-compare, pdf-export, spreadsheets, handover-package, dxf-and-backgrounds, parts-library | motor-starter, pump-station | Output centre and current handover set; quote only numbers the claims tests back |
| L5 Cabinet | cabinet-layout, rails-and-ducts, wire-routing, cut-lengths, panel-labels, panel-plate-drawing, enclosure-door-and-depth, workshop-pack, work-cards, kitting | right-sized spec examples (`fit` engine) | Right-sized enclosures, Place all; replaces the frozen wire-routing project that six lessons borrow. Heat lessons are track L8 |
| L6 3D and commissioning | view-3d, editing-in-3d, build-order-3d, commissioning, wire-test, read-an-example | roller-door, pump-station | 3D worker, edit in 3D; keep read-an-example as the model for spec-based lessons |
| L7 PLC and I/O | plc-io, plc-panel, plus new: field signals to the I/O list, safety I/O and the PLC coil bug case | plc-cabinet, conveyor-line | Own track: cards, channels, addresses, `to plc`, I/O list gate; check that the PLC coil fix is taught right |
| L8 Heat design | heat-and-sizing, cooling-advice, cooling-what-if, cooler-layout, plus new: reading the Heat and airflow panel, fan and vents, per-example margins | right-sized spec examples, crane | Heat and airflow panel, cooling in the Heat panel, 61439 heat records; every number backed by `lesson_claims_tests` |
| L9 EMC | emc-net-classes, emc-on-the-plate, emc-fix-it, plus new: shield and bonding rules, EMC rule findings in Check | emc example, motor-control-centre | Rules EMC-01..20 built so far only; lesson text must match engine rules (a painted plate is a weak bond) |
| L10 Machines and simulation | crane-hoist, conveyor-line, safety-functions, simulate-3d, live-view companion, plus new: Cogs custom devices, drive and motor, fault injection | crane, conveyor-line | Simulate menu, Cogs, controller; coordinate with the Cogs walkthroughs |
| L11 Safety design | New. safety-circuit and safety-functions move here from L2 and L10 | filling line, crane, motor starter | Machine safety method: risk, required level, architecture, PFHd; e-stop and guard patterns; safety relay vs safety PLC; validation. Plan details come from the safety research threads (see `ADVANCED-MAP.md`) |
| L12 Power and protection | New. protection-and-single-line moves here | motor-control-centre, pump-station | Calculations, per-device Ik, selectivity, transformers, busbars, 61439 assembly, wire sizing |
| L13 Drives and motion | New. crane-hoist moves here from L10 | crane, crane simulation | Drive, motor at frequency, brake, hoist and winch runs; star-delta and reversing stay in L2 |
| L14 Advanced control | New | crane simulation, conveyor-line, filling line | Controller panel, interlocks, PLC program simulation, Cogs, fault injection, why-dead |
| L15 Variants and automation | New. blocks-and-macros and spreadsheets stay in L2 and L4 | motor-control-centre | Options and variants, spec sheet generation, parametric macros, report designer, CLI and Python |
| L16 Interchange and add-ons | New. parts-library and dxf-and-backgrounds stay in L4 | any | Import and export, parts import, STEP, AutomationML, add-ons, Ask Claude |

Tracks L11 to L16 are justified, command by command, in `ADVANCED-MAP.md`. The lesson-by-lesson plans for L11, L12 and L14, merged from the research notes with what ships on today's engine and what waits on which build lane, are in `ADVANCED-PLANS.md`; the track threads start from that file.

Open question for the onboarding thread: its welcome path should list lesson ids from here, not
copy lesson text.

## 7. Programmes

The tracks above are grouped into four programmes, Tin (1xx), Aluminium (2xx), Gold (3xx) and Koper
(4xx), with capstones and self-checks, in `CURRICULUM.md`. The rewrite and new-lesson threads work from
the course codes there. The programme layer (`programmes.toml`, capstone and self-check lesson kinds) is
one engine lane that comes first.
