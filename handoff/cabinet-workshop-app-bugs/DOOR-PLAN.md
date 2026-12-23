# R2B33-7: operator devices go on the door (plan, 2026-12-23)

Aim (coordinator): push buttons, lamps, selectors and emergency stops go on the door by default,
wired through the door loom. No door: they stay unplaced with a clear reason.

## Why they sit on a rail today
- Place all already sends S/H/P to the door (`novo-layout/surface_rules.rs`, `autoplan::surface_split`),
  but only when the cabinet has an inside size with a door (`Surfaces::from_enclosure`).
- With no inside size, `surface_split` keeps them on the plate with a warning.
- The shipped examples force them onto the plate (`novo-examples/src/gallery/mod.rs`: `add_cabinet`
  for -S0/-S1, and `plan_cabinet_with` for every S/H/P), because "a button on the door needs a wiring
  opening". That opening exists now: `add_door_passage` in `novo-examples/src/build.rs` (PR 2867).
- The lesson projects (`assets/lessons/*/project.json`, `finished.json`, made by
  `novo-app/examples/panel_lessons.rs` and siblings) have no inside size, so they hit the warning path.

## Order of work (three small PRs)
1. Examples: drop the two plate overrides, call `add_door_passage` after planning.
   Changes: motor starter and every gallery example with S/H/P; their undrawn-wire table
   (`example_cabinet_clean.rs`), text conflict baselines, golden outputs, example scorecard,
   3D scene tests, the v0.1 golden only if it is regenerated (release goldens stay as they are).
2. Lessons: give the sample cabinet an inside size and door, regenerate project/finished files,
   reword. Changes at least: cabinet-layout ("Eight devices end up on five rails", unplaced counter),
   rails-and-ducts ("eight devices in rows on five rails"), wire-routing ("devices sit on five rails"),
   cut-lengths and work-cards (wire and step counts), plus their claims tests and QA scenarios.
3. App rule: with no door, Place all leaves S/H/P unplaced and says why (`surface_split` stops
   putting them in `plate`). Comes last so no lesson or example depends on the old fallback.
   A device whose own "Mounted" setting says plate still goes on the plate.

## To confirm by running (not yet done)
Exact list of examples and goldens that change; whether routing is clean with door devices in
every example; whether emergency stops and selectors all carry an S code.

## State at the end of 2026-12-23 (step 1 in progress, not reviewable yet)
Branch `claude/project-thread-saldm9-door-examples`. Done: pilots on the door in all gallery examples,
door passage placed beside a duct and included while sizing, a device dragged off must go back,
the cabinet gate compares with a size the builder could take (routes clean and put-back),
goldens rewritten. `cabinet_gate` and `put_back` pass.

Open before a pull request:
- production-hall-mcc now has two ducts at 100 % and 104 % of their fill limit (new warnings).
- bottle-filling-line now warns about door swing room; motor-starter needs 142 mm more (was 42).
- Scorecard (`--test gates`) not re-run since the goldens changed; `examples/baseline.txt` untouched.
- `novo-tests` suite, 3D scene tests, QA scenarios and full local CI not run.

## State 2026-12-23 late: door examples
Branch `claude/project-thread-saldm9-door-examples` (head 31576eb), pushed, no PR. No overfull duct,
no door collision, door swing warnings as on main, goldens rewritten, novo-tests/layout/cli pass.
Open: `hoist-basic` and `water-treatment-plant` are "partial" (fill 19 % and 19.9 %, under 20 %).
Decision (coordinator): no loosened check, no raised baseline; make a smaller box wire (planner work).
The Place all fix is its own PR 3346.

Findings for the planner work:
- PR 3342 (way round in the router) does not let either smaller box wire.
- The smaller boxes fail only because the plan has no side duct: `rules.rs` `plan_with_trunk` drops
  the trunk when the narrower rows lose a device, and `plan_region` then returns that unroutable plan.
- water-treatment-plant 600 x 1000: with the trunk, device 221 (140 x 232 mm) does not fit, but some
  planner variants do place everything with a trunk. Find out which, and keep separation.
- A first try (try shared rows when the trunk was dropped) changed nothing; not committed.
- hoist-basic 300 x 400: by hand calculation the rows plus side duct need about 340 mm of 330 mm,
  so it is probably impossible under the current clearances. If so, its box cannot shrink, and it
  stays at 19 % unless the examples or the check change. That needs a decision.
- Still to do after that: scorecard, QA scenarios at both sizes, door before/after picture, heat and
  separation figures, then lessons (step 2) and the no-door rule (step 3).

## Handover to "Fix wires crossing devices in tight cabinets" (2026-12-23 22:10Z)
Planner work and the rest of the door work are yours. PR 3346 stays with the old thread; this
branch already has the same autoplan change, so merging main after 3346 should be clean.

Last test results, all at 31576eb, before PR 3342 was tried:
- `cargo test -p novo-tests -p novo-layout -p novo-cli`: all passed.
- `cargo test -p novo-examples`: everything passed (cabinet_gate and put_back included) except the
  scorecard test (`--test gates`): `hoist-basic` and `water-treatment-plant` G-cabinet done to partial,
  and crane G-golden missing. The crane goldens were updated afterwards and the scorecard not re-run.
- Not run: QA scenarios, app tests, 3D tests, clippy on the whole workspace, crane kit fixture rebuild
  (`scripts/build-crane-kit-addon.sh`; probably needed because crane goldens changed).
- Before figures (current boxes): heat margin hoist 10.7 K, water 8.7 K; heat rise 14.3 K and 6.9 K.

Code notes: the gate's oversize check in `gates/cabinet.rs` was changed (a smaller box counts only if
it also wires), which reviewers should be told about. I changed `qa` scenario 410 (18 to 15 build
steps) only in PR 3314, not here. `rules-join-experiment.rs.patch` beside this file is the planner
try that changed nothing.
