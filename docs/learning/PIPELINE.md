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
| finished | A lesson with three or more actions has a `finished` version to compare with (`n/a` for a fault-finding lesson, which plants its fault in the live view and leaves the drawing as it was) |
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

## 4b. Screen room for the Learn card (2026-12-15)

A running lesson's card (`lesson_card`) is pinned in the right pane stack (`panel_dock.rs`, `PINNED`): it keeps at least 300 points of height (60 % of a short slot), and the other docked cards give way first. Open panes shrink to a share of what is left; when even 120 points each does not fit (1366x768 with Inspector, Heat and Defects), they fold up to their header, from the top down. The fold is automatic and not remembered; clicking a header the rule folded opens it and folds the other unpinned panes. For authors: do not write steps that need a second docked card to be tall; a step that points at a button inside a docked card (Heat's Cooler layout) must reveal it (`reveal_when_pointed`), because the card may be a short scroll area at 1366x768. Guards: scenarios 616250 and 616250b (the QA scene dump says `pinned ok` or `pinned SHORT` on the `dock_right` line).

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

## Quality checks (what a literal learner meets)

Every gate above replays through commands, so none of them sees a ring in the wrong place, a text
that says click where the app needs a hold, or a step that ticks before the learner acted.
`kopercad-cli lesson quality [<id>] [--strict] [--update]` reads the lesson files and checks the
rules below; each finding starts with its rule in brackets. A test (`no_shipped_lesson_gains_a_quality_finding`)
fails when a lesson has a finding that `assets/lessons/quality-baseline.txt` does not list. Older
lessons keep their listed findings until rewritten; a new lesson has none allowed. Fix the lesson and
delete the line, never add one. `--strict` ignores the list.

| Rule | A lesson must | Fails when |
| --- | --- | --- |
| `[rings]` | draw one ring (the `point`, plus each `note` that has a spot) per part its `solve` places, within 4 mm of it, labelled with the kind of part placed there; the text may name only rings that exist (`ring 3`) and the part it puts at a ring (`**pb** at ring 2`) is the part the solve places | counts differ, a ring marks nothing, a label says Coil where a button goes, the text names ring 4 of 3 |
| `[hold]` | say hold when the step needs a held press (a push button badge, a held key); never say click the badge of a push button | `live_pole` or `live_coil` on an S device with no word hold, or a sentence "click the round badge" about a start or stop button |
| `[names]` | name only feeds its feed row draws (**L1**, **N**, **PE**) | the text says **N**, the row draws L1 and L2 |
| `[ticks]` | make a step that says look, read, find or browse tick on what was found, or be a reading step | `expect` is a bare command, click, open or signal on such a step |
| `[done]` | have a real `summary` and `summary_nl` (shown on the done card, 20+ characters, not a placeholder) and end on a reading step of 40+ characters (graded capstones and self-checks are exempt) | a summary of `?`, or the last step has an `expect` |

The static rules cannot see the running program. These need the app and are listed in the lesson
pipeline thread's follow-up work: tick honesty on entry (a step whose check already holds when it
opens), tags and feed names in the text against what the engine names after the solve, unique digits
in the part picker, no defect chip in a fault lesson, and walks that click the rings and never use
"Do it for me". When you ask a lesson writer for a fix, name the rule from this table.

## 7. Programmes

The tracks above are grouped into four programmes, Lead (1xx), Tin (2xx), Aluminium (3xx) and Koper
(4xx), with capstones and self-checks, in `CURRICULUM.md`. The rewrite and new-lesson threads work from
the course codes there. The programme layer (`programmes.toml`, capstone and self-check lesson kinds) is
one engine lane that comes first.

## 8. Completeness audit (2026-12-09)

Checked against what a complete course system needs. "Built" is on main or in PR 2665; the others are
follow-up PRs, listed in section 9 so each is one thread-sized job.

| Need | State | Evidence or gap |
| --- | --- | --- |
| Lesson format, lint, strict parsing | Built | `novo-learn` lint, `deny_unknown_fields` |
| Lessons on spec-built examples | Partial | 14 of 67 lessons use `@example`/`@blank`; 53 use a frozen `project.json` (scorecard column `base`) |
| Replay of every step on the live app | Built | `every_shipped_lesson_replays_*` in `novo-app`; click-only steps listed with a reason |
| Replay that fails when an example changes under a lesson | Built | the lesson replays on the rebuilt example; a failing step names the device, pin or page it uses that the example lacks, and `kopercad-cli lesson drift` checks every lesson without the app (P4, built) |
| Screenshots at both sizes per step | Built (P3) | `kopercad-cli lesson qa <id> --number <n>` generates the walk; five Start-here lessons walked at both sizes (4001 to 4005); steps real input cannot do yet are listed (docs/testing/qa-suite.md, "Lesson walks") |
| Claims tests for every quoted number | Partial | registered in `assets/lessons/claims.toml` for 19 lessons; scorecard column `claims` flags every lesson that quotes a number or app string without one (P2) |
| Dutch text | Partial | `dutch` column measured and ratcheted; most lessons are missing it |
| Scorecard, queue, baseline ratchet, retire, new | Built | PR 2665 |
| `lesson lint` and `lesson preview` from the CLI | Gap | lint needs the app's command and anchor registry; CLI cannot run it yet (P1) |
| Programmes, courses, prerequisites, progress per programme, completion badge | Gap | design in `CURRICULUM.md`; engine and Learn-window UI not built (P5) |
| Capstones graded by the engine | Gap | needs the `capstone` lesson kind and a grading list of gates (P5) |
| Engine-graded self-checks and quizzes (including multiple choice questions) | Partial | challenge lessons and `predict` steps exist; no unhinted self-check set, no score page (P5) |
| Fault injection in fault-finding lessons | Built (P6) | a step's `plant` puts a fault into the live circuit when it opens, the `fault` and `repair` solve ops do it on request, the `fault` check waits for it to be repaired; the `fault-finding` track has five lessons on the motor starter (three re-express the "won't" challenges) |
| Planted-defect projects for design reviews (Koper) | Partial | `examples/<id>/defects.toml` for motor-starter, pump-station, conveyor-line and ventilation-unit, `kopercad-cli example defects <id>` builds the flawed project and grades a findings file (P7). The in-app review screen (Learn window, Design review) is built, and a lesson step can check a review score (`review` check). The KOP-401 course text is not built |
| Glossary, `needs`, learning paths, learner progress saved locally | Built | exists |
| User-written lessons in `%APPDATA%` | Built | exists, no admin rights |
| CI gate and ratchet | Built | `the_lesson_scorecard_is_not_worse_than_the_baseline` |

## 9. Follow-up lanes (each its own PR and thread, started after PR 2665 merges)

| Lane | Scope |
| --- | --- |
| P1 Authoring in the CLI | `lesson lint` with the app's registry exported to a file, `lesson preview` (opens the lesson in the app), `lesson steps` listing |
| P2 Claims coverage | scorecard column `claims`: a lesson that quotes a number or app string with no claims test is flagged; the baseline ratchets it |
| P3 Visual capture | `lesson qa <id>` generates a QA scenario that walks every step by real input at both sizes, with a shot per step and `check_layout`; evidence on the mount |
| P4 Drift report (built) | when a lesson replay fails, say which device, page or command it named is gone and which example change did it |
| P5 Programme layer | `programmes.toml`, the `capstone` kind, unhinted self-check sets and scoring, the Programme page in the Learn window with progress and a completion badge per programme |
| P6 Fault lessons | a `fault` solve op and check using the simulator's fault injection; the fault-finding track |
| P7 Defect projects | `defects.toml` per example spec, the review grader, the Koper design-review courses |

### Common brief for every lane

Repository `Herepiggypiggypiggy/KoperCad`, branch from latest `main`, one PR. Read `CLAUDE.md`,
`handoff/README.md`, this file (sections 1 to 9), `docs/learning/CURRICULUM.md`,
`docs/design/learning-modules.md` and `assets/lessons/README.md`. The lesson engine is `crates/novo-learn`
(pure); the app side is `crates/novo-app/src/app/learn/`; the CLI is `crates/novo-cli/src/commands/lesson.rs`.
No new crate. Everything works without admin rights, offline. Keep your handoff folder
`handoff/<lane>/` (ROADMAP, HANDOFF, PROGRESS) current. Each PR says where a maintainer or learner finds
the feature, attaches `kopercad-cli lesson scorecard` before and after, runs `cargo test -p novo-learn`,
the `novo-app` learn tests and clippy with warnings denied, and puts QA evidence on the project mount only
(`qa/pr<N>-<sha8>/`, both screen sizes, `check_layout`). Never edit a replay, claims or ratchet test to
hide a stale lesson. Do not message people outside the project.

### Lane prompts

**P1 Authoring in the CLI.** Add `kopercad-cli lesson lint` (parse, `path_notes`, the full `novo_learn::lint`
with the app's command, anchor and signal registry), `lesson steps <id>` (one line per step: id, kind,
check, solve or manual reason) and `lesson preview <id>` (starts the app on the lesson). The registry lives
in `NovoApp::lint_registry` (`crates/novo-app/src/app/learn/mod.rs`); export it to a JSON file written by a
test or an app flag (`--dump-lesson-registry`) so the CLI needs no GPU stack, and document how it is
refreshed. Done when: lint on the repo lessons gives the same findings as the app's lint test, the three
commands have tests, and `assets/lessons/README.md` describes the authoring loop.

**P2 Claims coverage.** Add scorecard column `claims` to `novo-learn::scorecard`: a lesson whose English
text quotes a number with a unit or an app string (toast, legend, button) is `done` only if a claims test
names the lesson id (`crates/novo-app/src/app/lesson/claims*_tests.rs`, `heat.rs`,
`terminal_edit.rs`). Keep a plain registry file `assets/lessons/claims.toml` mapping lesson id to the test
that backs it; a test fails if an entry names a test that does not exist. Append the column at the end of
`COLUMNS` (the baseline reader tolerates it), run `lesson baseline --update`. Then write the missing claims
tests for the five lessons with the most quoted numbers. Done when the ratchet covers claims and the five
tests pass.

**P3 Visual capture per step.** Add `kopercad-cli lesson qa <id>` that writes a QA scenario
(`qa/scenarios/<number>-lesson-<id>.qa`, number unique, `@sizes` both) walking every step by real input:
click chip steps by text, never use "Do it for me" (it is Skip), a screenshot after each action step,
`check_layout` at the end. Learn the traps in `docs/design/lesson-plan.md` and the QA notes in
`qa/README.md` (card region eats clicks, a ticked step auto-advances so a following Next skips one). Generate and
run the scenarios for the five lessons of the Lead start track as proof. Done when a generated scenario
passes at 1366x768 and 1920x1080 and shows each step's result.

**P4 Drift report.** When a lesson replay fails (`replay.rs` in the app learn module), print why in plain
words: which device tag, pin, page, command or anchor the step names that is gone, and which example
(spec-built `@example:<id>`) changed. Add the same output to a new `kopercad-cli lesson drift <id>` that
rebuilds the base example and checks every `at`, `device` and `page` target of the lesson against it
without the app. Done when deleting a device from a test example makes `lesson drift` name the step and the
device, with a test.

**P5 Programme layer.** In `novo-learn`: `assets/lessons/programmes.toml` (programme Lead, Tin, Aluminium,
Koper; courses as ordered learning paths; entry and exit text; capstone lesson id), lesson kinds
`capstone` and `selfcheck`, progress per course and per programme, and a completion record
(local only). A capstone lists the gates that must be green (Check clean, safety functions met, cabinet
fit, heat inside limits, calculations passing) and the engine grades the open project against them; a
self-check is a set of challenge lessons without hints scored as a plain list of gates met. In `novo-app`:
a Programme page in the Learn window (ladder, per-course progress, next course, a completion badge), all
strings in `assets/lessons/ui.toml` with Dutch twins, and a Programme row in the Learn window's rail.
Design source: `docs/learning/CURRICULUM.md` sections 1 and 2. Needs the coordinator's OK for the engine
change before starting. Done when a test project with a stub capstone passes and fails the grading
correctly, the page shows both, and QA evidence shows the page at both sizes.

**P6 Fault lessons.** Add a solve op and a check for fault injection using the simulator's existing
faults (`sim.faults`, `sim.add_fault`; see `crates/novo-sim` and the app's simulate code): a lesson step can
inject a named fault (open wire, welded contact, stuck button, lost phase) and a check can wait for the
learner to find it (select the faulty device, or say which with a choice). Build the `fault-finding`
course skeleton (`assets/lessons/fault-*` lessons, base `@example:<id>`): five lessons, each with a
planted fault, three hints and an explanation, replacing nothing yet. Done when the replay gate runs a
fault lesson from its own solve and the three existing "won't" challenges are re-expressed as faults.

**P7 Defect projects.** Add `defects.toml` beside an example spec (`examples/<id>/`): a list of planted
defects, each with a kind (calculation, safety, naming, layout, heat, EMC, documentation), the edit that
plants it through the spec builder and the finding the learner should report. A review grader scores a
learner's findings list against it (found, missed, false). Build two defect projects (motor starter and
pump station, six defects each) and a `kopercad-cli example defects <id>` that builds the flawed project.
Design source: `docs/learning/CURRICULUM.md` KOP-401. Done when the goldens for the clean example do not
change and a test grades a sample findings list.

Course writing lanes (Lead, Tin, Aluminium, Koper) follow `CURRICULUM.md` and the track list in section 6.
