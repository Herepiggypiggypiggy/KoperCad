# Conveyor kit thread: progress

- 2026-12-23: read plan and kit review (KQ-03: kit held modules only). Built the line configurator: belt sizing engine with hand-calculation tests, generator for 1 to 12 belts (relay control, sequence start from the discharge end, end-of-belt sensors, emergency stop, DOL or drive per belt, incoming switch sized from the demand), wizard and template in the kit, kit gate, fixture, CI job, QA scenarios 27994 to 27997 at both sizes.
- 2026-12-24: conveyor safety function set (6 functions) and generate.conveyor_section (into_site true; belt and heavy-roller descriptors point at it). Tested: kit_conveyor, conveyor_kit_wizard, site_builder, add-on content and every-generator start tests, kit gate. Still open from the plan: sourced parts file (needs data sheets read), packaging line example, lessons, cogs, simulation bound to plant::flow, Dutch strings.
- 2026-12-24: three kit examples (conveyor-line-three-belts, conveyor-incline-feed, conveyor-long-line-six) written by the generator; test `the_kit_examples_are_what_the_generator_writes` keeps the folders equal (`CONVEYOR_KIT_WRITE=1` rewrites). They pass the example drawing and gate scorecard tests. Next: lessons (Machines track), cogs, simulation bound to plant::flow, parts file from data sheets, Dutch strings.

## Night stack (2026-12-24 to 25), merge order
1. PR 3520 examples (claude/conveyor-kit-examples)
2. claude/conveyor-sorting: sorting model, energy per day, zero-pressure accumulation, merging lanes, line plan report (wizard plan-conveyor-line, generator generate.conveyor_plan, Ctrl+K "Conveyor line plan"), stacked on 3520
3. claude/conveyor-transfer: lifts and turntables (motion profile, power, cycle, overhang check), added to the line plan report; stacked on claude/conveyor-sorting
4. claude/conveyor-safety-zones: safety zone plan (stop propagation, pull cords, run-on), wizard plan-conveyor-zones; stacked on claude/conveyor-transfer
5. claude/conveyor-overview: overview state model (cards, bottleneck, totals); screen wiring still to do; stacked on claude/conveyor-safety-zones
6. claude/conveyor-lessons: track conveyor-kit, lesson conveyor-safety-set-coverage (project @example:conveyor-line-three-belts); stacked on claude/conveyor-overview
7. claude/conveyor-cell: packaging cell plan (row rate, limiting machine, buffer belts), wizard plan-packaging-cell; stacked on claude/conveyor-lessons
## 2026-12-25 kit walk fixes (PW-B-044..049)
- Typed motor: used when it can carry the belt (needs `required_kw` or more), refused with the needed kW when too small; the refusal for a belt above the largest planning motor no longer offers a typed size (`belt::demand` + `belt::size`).
- Motor breaker trip contact (NC, per belt) now sits in each belt's contactor coil path, so a trip drops the contactor and the belts feeding it (test with the live simulation).
- Emergency stop, stop, start and run lamp are door devices (`field::pilots_on_the_door`).
- Wizard help says one emergency stop serves the line. Not done: PW-B-048 (12-belt plate 550x1700 at 20% used) belongs to the cabinet planner / tight cabinets thread.

## 2026-12-25 PW-B-123: a protection trip must need a new Start
- Cause: the generated circuit. The line run relay K10 sealed in on its own contact and never looked at the motor breakers, so a trip only dropped that belt's contactor and switching the breaker back on restarted the whole line. The simulation was right (trip signal and position contacts follow the breaker).
- Fix: relay K9 ("every motor protection breaker on", contacts 11-12 of all breakers in series, new page "Control: motor protection") has its make contact in the K10 start rung. A trip or switching a breaker off drops K9 and K10; switching it on again leaves the line stopped until Start. Test trips each breaker, switches it back on and expects every contactor to stay off.
- Other kits: the same pattern (a sealed run relay that ignores a breaker trip) is worth checking in the pump station and water treatment generators; not touched here.

## 2026-12-26 PW-B-135-conveyor: no restart by itself with a held or stuck Start
- The start rung let a held Start restart the line after an emergency stop reset, a breaker switched back on or the supply returning. Now relay K8 ("start release": emergency stop, stop, K9 healthy, then Start's break contact or K8's own make contact) must be in before the run relay K10 can start; K10's start rung is K8 make, then Start make or K10's own contact. Start is a 1 make + 1 break button (S2). Same circuit as the pump station's release relay (drawing thread). One K8 per line.
- Test: Start held through an emergency stop and through a trip, then reset: nothing restarts.

## 2026-12-30 pause (conveyor thread)
- 4746 and 4785 merged. 4803 (zone report names, PW-B-317) READY at 41fb9621, evidence qa/pr4803-41fb9621; do not push to it.
- 4793 (PW-B-278 incline drive, PW-A-058 two-channel e-stop) head 6f71a8eb, not READY: needs local CI row (my batch run with 4803 was stopped by the pause; rerun `short-ci.py 4793 6f71a8eb`), evidence folder for 6f71a8eb (scripts/qa-evidence-build.sh 4793), then heads to the queue thread (4793 odd, second odd paused: strict reviewers via queue).
- Branch claude/conveyor-cell-names (pushed, no PR, UNTESTED): cell report shows unnamed machines as "Machine N"; run `cargo test -p novo-examples --lib cell`, add a scenario line if wanted, open PR from main.
- Open: walker re-walk of PW-B-148; ledger rows PW-B-278/PW-A-058 to "fixed" when 4793 merges; PW-B-317 row is in FINDINGS-B.md (fix = 4803).
