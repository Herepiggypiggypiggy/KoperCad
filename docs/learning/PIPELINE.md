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
| finished | A lesson with three or more actions has a `finished` version to compare with (`n/a` for a fault-finding lesson, which plants its fault in the live view and leaves the drawing as it was, and for a lesson that sets `drawing = false` because it reads, checks or writes documents and leaves the drawing unchanged) |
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
| Baseline ratchet | `assets/lessons/<id>/baseline.txt`, test `the_lesson_scorecard_is_not_worse_than_the_baseline` | new |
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

## 4a. Files a lesson owns (why lesson PRs do not conflict)

Everything a new or changed lesson needs lives **inside its own folder** `assets/lessons/<id>/`,
or in a new file whose name holds the lesson id. No lesson PR edits a list that another lesson PR
also edits, so any number of lesson PRs merge in any order, with no rebase for list conflicts
(`crates/novo-learn/tests/parallel_lessons.rs` runs a real `git merge` of two parallel lessons).

| What | Where, per lesson |
| --- | --- |
| Steps, track, order in the track | `<id>/lesson.toml` |
| Learning paths it is in | `paths = [{ id = "first-hour", order = 30 }]` in `<id>/lesson.toml`. A path lists its lessons by `order`, then id; use gaps of 10 and take a number nobody else uses. The path's own title and summary are `paths/<path-id>.toml` (a new path is a new file) |
| Programme it closes (capstone or self-check only) | `programme = "tin"` in `<id>/lesson.toml`, with `kind = "capstone"` or `"selfcheck"`; the programme lists them by lesson `order`, then id. Programme header: `programmes/<programme>.toml`; a course is `programmes/<programme>/<code>.toml` (a new course is a new file) |
| Tests that back the numbers and app strings it quotes | `<id>/claims.toml`: `tests = ["crates/.../claims_x_tests.rs::the_test"]` |
| Scorecard ratchet row | `<id>/baseline.txt`, written by `kopercad-cli lesson baseline --update`; it rewrites only the files that changed, so run it and commit only your lessons' files |
| Quality findings an older lesson may keep | `<id>/quality-allow.txt`, written by `lesson quality --update <id>`; a new lesson has none |
| Walk | `qa/scenarios/<number>-lesson-<id>.qa`, generated by `lesson qa <id> --number <n>`; the staleness test checks each file against its own lesson. Use a number from your lane's QA block |
| Claims test code | a new file `crates/novo-app/src/app/lesson/claims_<name>_tests.rs`; `build.rs` makes a module of every `*_tests.rs` in that folder, so `lesson/mod.rs` is never edited |

The shared files that remain: `tracks.toml` (a new track, rare), `glossary.toml` (append-only,
`merge=union`), and `ui.toml`, `registry.json` and `learn/labels.rs` (the app's own words, commands
and anchors: a feature PR changes them, a lesson PR does not). `learn/mod.rs` changes only when a
lesson needs a **new shipped example** opened from the app (a new `@example:<id>` arm); a lesson
that starts from an existing example, `@blank` or its own `project.json` edits none of them.
Two tests (`no_shared_list_names_lessons_one_by_one`,
`every_lesson_has_its_own_baseline_and_only_its_own_rows`) fail if the old shared lists come back.

### Rebasing an open lesson PR written before this change

Old lesson PRs edit `claims.toml`, `baseline.txt`, `quality-baseline.txt`, `paths.toml`,
`programmes.toml` and `lesson/mod.rs`, which are gone on main. One command moves your entries:

```
git fetch origin main
git merge origin/main                      # stops with conflicts on exactly those files
python3 scripts/migrate-lesson-lists.py    # run it from your branch; the script comes from main:
                                           #   git show origin/main:scripts/migrate-lesson-lists.py | python3 -
git commit
cargo test -p novo-learn && cargo test -p novo-app every_shipped_lesson
```

The script reads the old lists as your branch and the merge base had them and writes only what
your branch added or changed: `<id>/claims.toml`, `<id>/baseline.txt`, `paths = [...]` (and
`programme = "..."` for a capstone or self-check) in each `<id>/lesson.toml`, `paths/<id>.toml` for a
new path, `programmes/<programme>/<code>.toml` for a new or changed course. It then removes the old
lists and takes main's `lesson/mod.rs` (build.rs finds your `*_tests.rs` files). Path places are the
list index times ten plus one; adjust a number by hand if the order must differ. Quality allow-lists
are not carried over (a new lesson has none). By hand: `git rm` the old lists, take main's
`lesson/mod.rs`, then do what the table above says.

## 4. Building a lesson on a spec-built example

1. Pick or build the example (`docs/examples/PIPELINE.md`); its recipe is the lesson's base.
2. `kopercad-cli lesson new <id> --track <track> --example <example-id>` writes a draft.
3. Write the steps: one action each, `how` lines with `{key:...}` and `{ui:...}` markup, a pointer,
   an `expect`, a `solve`. Fill the Dutch twins as you go.
4. Run `lesson scorecard`; fix `missing` and `partial` cells.
5. `lesson baseline --update` (writes `<id>/baseline.txt`), `cargo test -p novo-learn`, `cargo test -p novo-app every_shipped_lesson`.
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
fails when a lesson has a finding that its own `assets/lessons/<id>/quality-allow.txt` does not list. Older
lessons keep their listed findings until rewritten; a new lesson has none allowed. Fix the lesson and
delete the line, never add one. `--strict` ignores the list.

| Rule | A lesson must | Fails when |
| --- | --- | --- |
| `[rings]` | draw one ring (the `point`, plus each `note` that has a spot) per part its `solve` places, within 4 mm of it, labelled with the kind of part placed there; the text may name only rings that exist (`ring 3`) and the part it puts at a ring (`**pb** at ring 2`) is the part the solve places | counts differ, a ring marks nothing, a label says Coil where a button goes, the text names ring 4 of 3 |
| `[hold]` | say hold when the step needs a held press (a push button badge, a held key); never say click the badge of a push button | `live_pole` or `live_coil` on a push button (the sample drawing says which devices are push buttons; a device not in it counts when its tag letter is S, never B, which is also the letter of sensors) with no word hold, or a sentence "click the round badge" about a start or stop button |
| `[names]` | name only feeds its feed row draws (**L1**, **N**, **PE**) | the text says **N**, the row draws L1 and L2 |
| `[ticks]` | make a step that says look, read, find or browse tick on what was found, or be a reading step | `expect` is a bare command, click, open or signal on such a step |
| `[done]` | have a real `summary` and `summary_nl` (shown on the done card, 20+ characters, not a placeholder) and end on a reading step of 40+ characters (graded capstones and self-checks are exempt) | a summary of `?`, or the last step has an `expect` |
| `[answer]` | make the right option of a question no longer than the other options (it may not be the longest of three or more), and in a lesson with three or more questions not always the same position (`[answer-order]`) | a learner who never read the lesson picks the longest option; every answer is option 1 |
| `[switch]` | tick a step that switches a layer chip on with `showing`, not `clicked` | the click that switches a chip off ticks the step too |
| `[find]` | tick the question that names the faulty device with `expect = { predicted_right = true }` | a wrong device ticks the step and the learner goes on to repair the wrong one |
| `[unticked]` (warning) | give a step whose instruction is an action an `expect` | Next is lit before the learner has done anything |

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
| Claims tests for every quoted number | Partial | registered in each lesson's own `claims.toml` for 19 lessons; scorecard column `claims` flags every lesson that quotes a number or app string without one (P2) |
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
`qa/README.md` (card region eats clicks, every step waits for Next, ticked or not). Generate and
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

## 10. Writer's rules from the literal walks (kept up to date; cite the rule number in every fix)

This section is the running list of what went wrong in real walks and the rule that prevents it. A walk
is a person (or the walk thread) following the lesson text literally with the real mouse and keys, never
"Do it for me". Every lesson fix names the rule it applies (for example "W7"). New findings from any
lesson thread are added here by the Lead lesson thread; ask it, do not edit in parallel.

### 10.1 Rules

| # | Rule | Why (first seen) |
| --- | --- | --- |
| W1 | One action per step. "Place A, B, C and D" is four steps, or one step per part with its own ring. | Lessons 1, 2, 3, 8 placed three or four parts in one step; one wrong ring blocked the whole step |
| W2 | At most three lines of text on the card, and the step text is at most 400 characters (the lint allows 500; the scorecard column `shape` wants 400). | Lesson 8 intro was 413; cards of 4 to 6 lines push the buttons off at 1366x768 |
| W3 | Rings and labels agree with the text. A step that names N parts shows N rings, numbered 1..N, labelled with the kind the text names. A `point` ring and a `note` are different things: say "the plain ring" for the one that has no number. | Lesson 2: three rings for four parts, ring 1 labelled "Push button" while the text said mcb |
| W4 | Say what the input really is. A push button reacts to a HELD press, not a click; a breaker badge toggles on a click. The text says "press and hold" for push buttons and says a quick click only selects. | Lessons 5 to 8 said "click the round badge"; the walk needed a hold |
| W5 | A tick is honest: `expect` is false when the step opens and true only when the learner has done the thing the text asks. A reading step uses `pause` (Next); it never ticks for opening a list or pressing a key. | Lesson 4 Shift+G ticked when the list opened; lesson 1 step 6 ticked on Q |
| W6 | The text matches what the engine does. A name, tag or number the text promises (feed "N", "L1 to L3") has a check that fails when the engine gives another one (`potential_kind`, claims test). Test the click spot the ring marks, not a spot that only works in the QA harness. | Lesson 8 said the feed lands as N; it landed as L2 when clicked away from the pin. Lesson 3 PE ring centre gave an ordinary feed |
| W7 | Geometry in the text must be possible. Check pin positions: a wire "dropping below" a pin needs room below it. | Lesson 2 Lines wire: lower pin and coil top pin were level, the wire ran through the coil body |
| W8 | Control names use `{ui:...}` and keys use `{key:...}`; never bold a control. Name the place correctly: the Shape chip is in the floating bar at the bottom of the sheet, not the status bar; the menus are under the KoperCAD button top left. | Plain-text gate; lessons 2 and 7 |
| W9 | Plain words. Explain a term once with `{tip:term}` or avoid it ("branch", "pole", "library", "symbol", "potential"). | Critical walk batches 1 and 2 |
| W10 | A fault lesson never spoils the fault: no status chip, card or text names it before the learner finds it (the chip says "FAULT IN THE PLANT", not "DEFECT INJECTED"). A test step must not give the result before the test. | Lesson 7, lesson 6 step 6 |
| W11 | Do not rely on digits or order of the picker: Recent reorders and a digit can appear on two cards. Use a name ("pb") or say to read the digit off the card each time. | Lesson 1 step 7 placed a thermal relay |
| W12 | One meaning per key. Esc means "put the part down" everywhere, not "stop placing" in one step and "put it down" in the next. | Lesson 1 |
| W13 | Every lesson has a one-line `summary` (the Done card shows it, never a blank "?") and a `next` that shows as a button on the Done card. | Lessons 2, 4 to 7 |
| W14 | Reading steps that carry `how` lines need a `manual` reason, an `expect` or a `pause`; action steps need a pointer, hints or a prediction. | Scorecard columns teaching, checks and scripted |
| W15 | Lessons that start from an example must work when the example builds on a worker thread (the real app does; the QA harness builds inline). Scenario 28108 sets `KOPERCAD_EXAMPLE_BACKGROUND=1`. | Lesson 4 lost its card in the real app only |
| W16 | After editing a lesson run `touch crates/novo-app/build.rs` and rebuild: the embedded copy beats `KOPERCAD_LESSONS`. Walk with fresh `--out` folders, at 1366x768 and 1920x1080. | Stale builds hid fixes |
| W17 | The sample project is clean: axis-aligned wires, no overlapping labels, the drawing fills the sheet at lesson zoom. Wrong geometry in an example is fixed in `novo-examples`, not worked around in text. | Starter example has diagonal holding-contact wires and a slanted PE core (open) |
| W18 | Course placement: a lesson sits in the course its content belongs to (`CURRICULUM.md` s3), and names its path in its own `lesson.toml` (`paths = [...]`, section 4a). | Lessons 5 to 8 are in LEA-101 but belong to LEA-106, LEA-108 and LEA-103 (open) |
| W19 | "Do it for me" and the replay must leave the same names the text quotes, also after a partial manual try (feeds L1 to L3, not L2 to L4 and a stray L1). | Lesson 3 walk |
| W20 | The card shows one action's worth of text: the step `text` is about three lines (about 200 characters), each `how` line one or two lines. Reading-only steps (intro, done) may be longer but stay under 400. | Walk batches 1 and 2 |
| W21 | A step that places several parts is split, one part per step, each with its own ring and a one-word label; a lesson that would pass 12 steps is split into two lessons or drops its intro (the first action step carries the recap). | Lessons 2, 3, 8 |
| W22 | A "looking" step (browse the library, open a list) is a reading step: `pause = true` and a `manual` reason, never an `expect` that holds when the panel opens. The scorecard column `checks` still counts it as partial until the scorecard treats `pause` plus `manual` as done (open for the scorecard owner). | Lesson 1 step 6, lesson 4 step 5 |
| W23 | A lesson that does not change the drawing (live, predict, read) has no `finished`; the scorecard shows `missing` until it learns an n/a for them (open for the scorecard owner). | Lessons 4 to 7 |
| W24 | Course placement: one path per CURRICULUM course code (`paths/<id>.toml`); each lesson names its place in it (`paths = [{ id, order }]`, after the lessons its `needs` come from); the course file `programmes/<programme>/<code>.toml` names the path. | Lessons 1 to 8 now in LEA-101, 102, 103, 106, 108 |
| W25 | A step names a ring by number only when the step draws that numbered ring (one numbered ring per step reads 1). Otherwise say "the ring" or name the part. Checked by `lesson quality` (`[rings]`). | first-wires place-second-button and place-coil said "Ring 2" and "Ring 3" |
| W26 | A step's text names a feed, tag or pin only if that step's `solve` draws it. The step that draws L1 does not mention N. Checked by `lesson quality` (`[names]`). | first-control supply said N while the solve drew L1 |
| W27 | A QA walk and a step ring on a starter part click or point by tag or pin (`point = { at = { device = "-F2" } }`, `drag_pin`), and an unnamed spot is measured from a part, never fixed sheet coordinates of the starter example. Fixed coordinates are fine on a `@blank` page the lesson draws itself. Check: move one starter part in a scratch build and rerun the walks. | PR 2883 moved the starter 24 mm and broke walks 28103-28105 and 28109 (lesson 9 used y=144) |
| W28 | A lesson build is requested only when every finding of the last walk (FINDINGS.md) is fixed in it, the shipped examples pass `example_drawings` (no slanted wire), and `lesson quality --strict` is clean. The request lists each finding with its fix commit and names the example commit it includes. | The e912005 build still had diagonal starter wires because the example fix was not merged into 2688 |
| W29 | Place a part or a feed before anything that draws over its pins. A contact table or a cross reference drawn under a coil sits on its lower pin, so a feed asked for after the contact lands unwired (named L2 instead of N). Put the coil's N feed right after the coil. | first-control: the N feed after the holding contact landed on the contact table |
| W30 | A step with `expect = coil_on` for a push button also requires the button to be let go (`not pole_closed`), so the step does not move on while the learner still holds it. | first-live moved on while S1 was held |
| W31 | Ring points are measured on the accepting spot, not the pin drawing: walk the lesson with real clicks on the ring centre and keep the ring and the note on the same coordinates (one ring per spot). | first-supply PE ring was 14 px under the spot that accepts PE |
| W32 | A hidden fault stays hidden everywhere: status chip, hover text and card titles say "Defects card", never "fault in the plant" or the fault name, while a lesson masks the plant. | the first-fault status chip read FAULT IN THE PLANT |
| W33 | An English line never ends in a lone key chip followed by a period: end with words ("press {key:edit.escape} to put it down."), so the period cannot wrap onto its own line. | first-parts showed a stray "." after the Esc chip |
| W34 | Words a beginner has not met are replaced or explained at first use: say "circuit", not "branch", "break contact" or "pole"; name a card button only when the step uses it. The first lesson says that a step gets a tick when done and that Next moves on; no step moves on by itself. | first-live branch, break contact, Details, Why? and Controller |
| W35 | When the Inspector or a card shows a longer name than the lesson (=A1+CAB-K1 against -K1), say once that the tag is the short part. | L4 and L7 text said -K1, the Inspector said =A1+CAB-K1 |
| W36 | Every button on every card state does something visible when pressed. A button that sets a flag (Restart lesson asks "are you sure?") must have the thing that reads the flag drawn in the same state; the finished card has no question, so Restart restarts at once. Check: scenario 28113 finishes a lesson and presses Restart lesson. | Restart lesson on the finished Lead capstone did nothing: the confirm question is only drawn on an unfinished card |
| W37 | Anything in a lesson that should come from a norm comes only from a norm we hold a readable copy of (project rule: norm content comes only from a norm we hold, otherwise it is left out). Lessons may still be written: where we do not hold the norm, that content is left out, never filled from other sources or from memory. A lesson that cites a standard, clause, table or limit names its source in its `HANDOFF.md`, and the source is a copy the project can read (summaries in `handoff/norms/`). Check: the writer lists every norm-derived statement with its source before asking for a build. | Limits, colours, marking letters, clause numbers, safety levels: use the held summary or omit |
| W38 | A walk is only evidence if it ends at the Done step: every walk scenario finishes with `expect "<title of the done step>"`, so a lesson whose last card is not reached fails the walk. A fault a lesson plants is hidden, so its Repair step names the device in the drop-down list of the Defects card and the repair button under it; at 1366 the card must be floated (hold the mouse button on its float icon) or the list is below the fold. A conductor, wire or phase fault sits on no device in that list: plant faults that sit on a device (coil_open, tripped, contact welded or stuck open). | first-fault and first-overload stood still at the Repair step while their walks reported pass |
| W39 | Dead before touch: a step that has the learner measure resistance or touch a conductor first proves dead **at the points measured next**, **all phases** (to each other and to a sound earth), against an earth that was itself shown good on the live circuit and that the lesson does not cut, with a meter checked on the proving unit before and after. Proving the supply elsewhere is not enough. The step's `expect` asks for it (`proved_dead`). | Fault lessons proved the supply dead and then measured at other points; one proved against the very earth it had cut |

### 10.2 Checks that should exist (status)

| Check | Catches | Status |
| --- | --- | --- |
| Ring/solve agreement lint (ring numbers 1..N, label kind equals the `solve` kind) | W3 | not built |
| Hold-versus-click wording lint (a held solve needs "hold" in the text) | W4 | not built |
| Real-pointer walk of ring clicks, never "Do it for me" | W3, W6 | scenarios 28102 to 28108 and 28170 to 28172 for Lead; generator not yet |
| Picker digit uniqueness test | W11 | not built |
| `expect` must be false on entry, for every step | W5 | lint covers the first step only |
| Done card needs `summary` | W13 | not built |
| Example geometry gate (axis-aligned wires, no overlapping labels, fill) | W17 | not built |
| Example opened on a worker thread keeps the lesson card | W15 | scenario 28108 |
| Spoiler check for fault lessons | W10 | scenario 26830 expects the new chip text |

### 10.3 How to use this section

Before writing: read W1 to W18 and the column table in section 1. While walking: note each finding as a
new rule or as a case of an existing one, and send it to the Lead lesson thread. After a fix: name the
rule (W-number) in the commit and in the PR text, and update the status column of 10.2.

### 10.4 Walk thread's R1 to R10 (09:12Z proposal) mapped to the rules

| Proposed | Rule here |
| --- | --- |
| R1 Rings | W3 and W21 (count, numbering, labels agree with the text and the `solve`) |
| R2 Pointer wording | W4 |
| R3 Geometry | W7 |
| R4 Names | W6 and W19 |
| R5 Honest ticks | W5 and W22 |
| R6 Picker digits | W11 (never a digit; use the name or click the card) |
| R7 Sample project | W17 |
| R8 Done card | W13 |
| R9 No spoilers | W10 |
| R10 Esc side effects | W12; the Esc-opens-the-Inspector side effect is an app finding (the Learn card must not move), sent to the app side |

Ask for a fix by citing the W-number; new findings get the next number.
