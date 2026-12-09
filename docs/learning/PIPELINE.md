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

## 6. Rewrite order

`kopercad-cli lesson queue` lists lessons worst first. Tracks for the rewrite (one thread each,
like M1-M5 for examples):

| Track | Lessons | Base example |
| --- | --- | --- |
| L1 Start | placing-parts, wiring-modes, potentials, time-savers, drawing-standard, your-project-file, wire-it, tags-and-pages | `@blank`, motor-starter |
| L2 Circuits | motor-starter, cross-references, live-view, blocks-and-macros, star-delta-starter, reversing-starter, safety-circuit, predict-the-starter, the three "won't" fault lessons | motor-starter, roller-door |
| L3 Terminals, cables, PLC | terminal-strips, terminals-in-depth, connection-screens, interruption-points, cables-and-shields, wire-numbers, plc-io, plc-panel | pump-station, plc-cabinet |
| L4 Outputs | design-checks, standards-check, generated-pages, wire-list-and-bom, revisions-and-compare, pdf-export, spreadsheets, handover-package, dxf-and-backgrounds | motor-starter, pump-station |
| L5 Cabinet | cabinet-layout, rails-and-ducts, wire-routing, cut-lengths, panel-labels, panel-plate-drawing, enclosure-door-and-depth, heat-and-sizing, cooling-*, cooler-layout, workshop-pack, work-cards, kitting | right-sized spec examples |
| L6 3D, EMC, machines | view-3d, editing-in-3d, build-order-3d, simulate-3d, emc-*, crane-hoist, conveyor-line, commissioning, wire-test, safety-functions | crane, conveyor-line, motor-control-centre |

Each track thread: rewrite on a spec base, retire the old lesson, raise the grade, bring Dutch to
done. Open question for the onboarding thread: its welcome path should list lesson ids from here,
not copy text.
