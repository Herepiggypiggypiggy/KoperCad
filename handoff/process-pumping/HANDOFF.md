# Process pumping kit: handoff (2026-12-25 07:05Z)

## Open pull requests, in merge order
3567 and 3574 are in main (3574 held both; 3567 closed). All branches below sit on main 709a69da.
1. 3603 claude/pumping-filter-lesson: lesson on the sand filter. In review (3/7 reviewer), evidence qa/pr3603-b4ca19f5.
2. 3658 claude/pumping-site, 3. 3659 claude/pumping-booster (Booster set, Pump curves windows)
4. 3840 claude/example-voltages, 5. 3841 claude/pumping-troubles, 6. 3842 claude/pumping-protection, 7. 3843 claude/alarm-list
8. 3865 claude/pumping-examples (cooling water, sewage, storm water), 9. 3877 claude/pumping-constant-pressure (replaces 3867)
10. 3868 claude/pumping-window-lessons, 11. 3869 claude/pumping-station-tests, 12. 3926 claude/pumping-dosing
13. 3942 claude/pumping-checks (check.process_plant), 14. 4029 claude/pumping-cogs (six cogs, two symbols)
15. 4039 claude/pumping-lessons-2 (constant pressure, dosing, station tests)
Side branch: 3866 claude/pumping-parts on 3869. Stays draft and out of review until the owner decides on the makers' terms.
2 to 15 are drafts. Take the next one out of draft when the one under it is merged: move it onto main, regenerate the lesson
registry, anchors, command snapshot and kit package of that branch, run its tests, build evidence.
- When PR 3551 (lesson card waits for Next) is in main: apply after-3551/next-after-every-tick.patch to walks 27986/b, 27988/b.

## Not run yet
- The full test set on the top of the stack; only the tests of each area, clippy and the walks named in each pull request.
- Walk 27989 at 1366 after its scroll fix.

## Where things are
- Generators: crates/novo-examples/src/lineup/{pump_station,ventilation,treatment}.rs on shared helpers field.rs.
- Sizing: crates/novo-examples/src/pumping/{air,treatment,...}.rs.
- App: crates/novo-app/src/app/addons/{pump_station,process_units}.rs (open_configured is shared), content.rs arms,
  site_builder/machine.rs arms.
- Process simulation: engines crates/novo-examples/src/pumping/{pit,air_unit}.rs, windows crates/novo-app/src/app/{pump_pit,
  air_unit}/, shared parts app/process_sim.rs; advance() is called in live/mod.rs and live/cabinet.rs. Devices are found by the
  properties process.pit/float/pump and process.air/air_watch/air_drive that the generators write.
- Kit example files are generated: UPDATE_KIT=1 cargo test -p novo-examples --test pump_station_examples, then
  `kopercad-cli example update-golden <id>`, then rebuild the package fixture with scripts/build-site-kit-addon.sh.

## Traps
- A module file's `version` must equal its `kit_version` (kit_process_pumping test).
- A new generator must start something in generator_starts.rs; plants with a sequence get a row in start_sequence.
- A new symbol function needs a row in novo-symbols/src/letter.rs (pinned table).
- Run scripts/qa-index.sh --check before pushing: scenario numbers must be unique (27994 clashed with conveyor).

- A lesson walk needs both sizes by hand: the replay test missed a page jump and a float outside the view.
- Tests must not use the profile: cog_folder() is a temporary folder per test since the lessons branch.

- A new window docks into the right strip and is too small there: use process_sim::window (floats beside the strip).
- A new command needs: menus.rs (ceiling and total), commands/sim.rs, language/view.rs, presentation.rs (label at most about 28
  characters), command_table.rs, run_command.rs, the snapshot, registry.json, information-architecture.md.
- Export CARGO_TARGET_DIR before qa.sh and the kit scripts, or a second target folder of 11 GB appears.

- Moving the stack: `git rebase --onto origin/main <old base> --update-refs` from the top branch; take the commit's side for
  registry.json, the kcaddon, command-table.txt, lesson-anchors.md and baseline.txt, then regenerate. A branch checked out in
  another worktree is not moved. GitHub closes a pull request whose head is contained in its base.
- `example baseline --update` takes about 35 minutes, the test program `gates` about 15.
- Structured Text in cogs: TIME_TO_REAL is refused; use DINT_TO_REAL(TIME_TO_DINT(x)).
- A new symbol wider than a matrix cell goes into WIDE_SYMBOLS (novo-tests text_stress.rs), else text conflicts grow.
- A lesson step that ticks on a button must not be followed by one that destroys what the button still computes.

## Next
Trends of several signals in one window with export; 3D view of a process; more examples (irrigation, heat pump circuit, clean
room air); pipe head, NPSH, water hammer and energy tools; blank process cabinet template; sensors and valves with data-sheet
values. Findings to fix: the voltage drop check takes a control breaker's rating as the current of 24 V wires; other shipped
examples state no mains voltage, so nothing trips there; the residual analyser contact -B4 of the dosing station gives an Info
"not placed on a mounting plate".
