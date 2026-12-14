# Test speed baseline (lane 6)

Measurement only; no test changed. Taken on main `c0fbaee` (2026-12-02) in a 4-core cloud container,
`cargo nextest run --workspace --exclude novo-cfd --no-fail-fast` with debug info off
(`CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`).

| Item | Value |
| --- | --- |
| Tests run / ignored | 8781 / 48 |
| Test build (cold, debug info off) | 4 min 18 s, target dir 12 GB |
| Test run (4 cores, wall) | 10 min 13 s |
| Test run (sum of test times) | 2450 s |
| CI `test (workspace)` nextest step (build and run, cached) | 1075 s on Linux, 2055 s on Windows (run 46887814754) |
| CI `test (cfd n/3)` | 568 to 666 s per shard |

Times of single tests are inflated because four tests ran at once. Use them for ranking, not as absolute values.

## Where the time goes

| crate | tests | test CPU s |
| --- | ---: | ---: |
| novo-app | 2635 | 1555 |
| novo-tests | 260 | 355 |
| novo-thermal | 253 | 329 |
| novo-workflow | 263 | 26 |
| novo-parts | 540 | 22 |
| novo-interop | 444 | 19 |
| novo-editor | 265 | 19 |
| novo-layout | 382 | 18 |
| novo-storage | 77 | 18 |
| novo-checks | 525 | 12 |
| novo-cli | 102 | 10 |
| novo-heatview | 83 | 10 |

`novo-app` is 63 percent of all test time. Most of it is egui tests that build a whole `NovoApp`, and several
files repeat one expensive solver run per test (for example `heat_whatif_tests.rs` calls `answered()`, which
runs the what-if solver, in about 15 tests of 15 to 20 s each).

## Slowest 50

| s | suite | test |
| ---: | --- | --- |
| 107.8 | novo-app | `app::learn_replay::every_shipped_lesson_replays_alone_on_a_fresh_app` |
| 85.6 | novo-tests::text_conflicts | `text_conflicts_do_not_grow` |
| 80.0 | novo-tests::text_conflicts | `the_committed_fixture_is_the_matrix` |
| 45.9 | novo-tests::hostile_inputs | `hostile_values_inside_a_valid_project_file_never_crash_an_output` |
| 39.8 | novo-thermal::validation_iec | `effective_surface_and_rise_equal_the_hand_calculation` |
| 33.5 | novo-tests::undo_across_save | `a_600_page_project_reaches_the_file_exactly_through_edits_undo_redo_and_saves` |
| 32.5 | novo-app | `app::heat_live_tests::moving_a_hot_device_changes_the_scenario_and_the_solved_field` |
| 25.2 | novo-thermal::fan_gain | `over_all_36_sweep_cases_the_2d_gain_is_not_biased_against_the_3d_one` |
| 24.1 | novo-tests::hostile_cabinets | `one_bad_value_in_a_sound_cabinet_never_panics_or_hangs` |
| 23.2 | novo-thermal::whatif | `a_hotter_day_and_a_lighter_duty_move_the_baseline_the_right_way` |
| 22.6 | novo-thermal::fan_gain | `a_fan_fix_wins_about_what_the_3d_solver_says_it_wins` |
| 20.4 | novo-app | `app::heat_whatif_tests::opening_another_project_closes_the_window_and_drops_the_answer` |
| 20.0 | novo-app | `app::lesson_verify_cables::plc_io_each_instruction_works_in_the_app` |
| 18.6 | novo-app | `app::heat_whatif_tests::a_fix_with_fans_carries_the_fan_note_and_one_without_does_not` |
| 18.6 | novo-app | `app::heat_whatif_tests::the_preview_boxes_are_in_the_plate_frame` |
| 18.3 | novo-app | `app::heat_whatif_tests::closing_drops_the_answer_and_stops_a_run` |
| 18.2 | novo-app | `app::heat_whatif_tests::the_run_ranks_fixes_and_previews_the_first_without_storing_it` |
| 18.1 | novo-thermal::fan_position | `the_2d_gain_follows_a_device_on_the_jet_line_and_overstates_one_beside_it` |
| 18.0 | novo-thermal::whatif | `moving_devices_along_rails_is_offered_first_and_cheapest` |
| 17.1 | novo-app | `app::heat_whatif_tests::a_combined_apply_with_a_missing_rail_says_only_the_openings_were_added` |
| 17.0 | novo-app | `app::heat_whatif_tests::the_table_text_carries_the_label_and_the_conditions` |
| 17.0 | novo-app | `app::heat_whatif_tests::the_window_names_the_model_the_table_and_the_conditions` |
| 16.8 | novo-app | `app::heat_whatif_tests::a_fan_fix_says_how_many_devices_stand_beside_its_stream_and_whether_the_hot_ones_do` |
| 16.2 | novo-app | `app::heat_whatif_tests::a_changed_cabinet_makes_the_answer_stale_and_blocks_apply` |
| 16.0 | novo-tests::data_safety | `a_process_killed_during_a_600_page_save_leaves_a_whole_project` |
| 14.7 | novo-layout::rules_v2 | `whatever_the_devices_a_plan_obeys_its_rules` |
| 13.0 | novo-thermal::whatif | `a_bigger_enclosure_is_tried_but_cannot_be_applied_by_the_program` |
| 11.5 | novo-thermal::outside | `resolved_scenario_is_stable_and_balanced` |
| 10.9 | novo-app | `app::parts::import_tests::the_lesson_flow_through_the_whole_app_imports_both_siemens_contactors` |
| 10.8 | novo-app | `app::example_gallery_tests::every_example_opens_from_its_command_with_generated_pages` |
| 10.4 | novo-app | `app::example_gallery_tests::every_example_has_a_heat_result_inside_the_device_limits` |
| 10.0 | novo-storage::storage | `a_file_open_elsewhere_is_not_replaced` |
| 10.0 | novo-app | `app::rail_tests::every_workspace_rail_keeps_its_foot_apart_from_the_scrolling_zones` |
| 9.7 | novo-app | `app::example_crane_sim_tests::the_radio_drives_the_bridge_and_the_crab_forward_and_back` |
| 9.3 | novo-tests::hostile_inputs | `every_output_runs_over_every_fixture_project` |
| 9.2 | novo-thermal | `placement::tests::a_device_too_tall_for_a_row_is_not_offered_that_row` |
| 9.1 | novo-thermal::fan_gain | `without_a_fan_nothing_changes_and_the_two_fan_positions_agree` |
| 8.7 | novo-tests::data_safety | `a_process_killed_during_the_first_600_page_save_leaves_nothing_or_all` |
| 8.5 | novo-thermal::whatif | `fixes_are_ranked_and_the_numbers_reproduce_by_hand` |
| 8.5 | novo-thermal::whatif | `without_rails_the_layout_fix_is_left_out_and_says_so` |
| 8.5 | novo-app | `app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1920` |
| 8.1 | novo-thermal | `placement::tests::a_hot_device_under_a_sensitive_one_moves_aside_and_the_margin_grows` |
| 8.0 | novo-app | `app::example_crane_sim_tests::the_upper_limit_drops_the_fast_step_and_the_slow_step_goes_on` |
| 7.8 | novo-app | `app::heat_duct_slice_tests::a_slice_past_the_duct_tops_is_not_pierced_and_one_through_them_shows_air` |
| 7.5 | novo-thermal::whatif | `a_real_run_names_the_devices_beside_the_stream_of_each_fan_fix_and_none_for_a_fix_without_fans` |
| 7.1 | novo-parts | `xlsx_guard::tests::cells_without_references_are_counted` |
| 7.0 | novo-app | `app::lesson_verify_cables::wire_numbers_each_instruction_works_in_the_app` |
| 6.9 | novo-app | `app::live_hold_tests::the_hold_stays_down_while_the_text_above_changes_1366` |
| 6.8 | novo-app | `app::learn_replay::every_shipped_lesson_replays_from_its_own_solve` |
| 6.8 | novo-thermal::outside | `dark_paint_in_the_sun_is_hotter_than_white` |

## Findings that drive the next lane 6 PRs (corrected after review of the first version)

1. Debug info: CI already sets `CARGO_PROFILE_DEV_DEBUG: line-tables-only` (`ci.yml` top-level `env`), so there is
   nothing to gain there. The default `debuginfo=2` only hurts local and cloud-session builds, where it filled a
   disk in one workspace build; run `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` locally.
2. Test binaries, counted on main `6c0d4355`: `ls crates/*/tests/*.rs` gives 451 integration test files, one binary
   each (`novo-tests` 50, `novo-interop` 32, `novo-reports` 29, `novo-parts` 26, `novo-layout` 26, `novo-checks` 25,
   all counts of top-level files only). The workspace test build (novo-cfd excluded) links 439 test executables, which
   include the unit-test binary of each crate. The first version of this page counted every `.rs` file under a
   `tests` folder, helpers included, and was wrong. Every binary is linked separately.
3. `nextest` runs each test in its own process, so a per-process cache (`OnceLock`) does not help across tests.
   `heat_whatif_tests.rs` has such a cache in `answered()`, but its roughly 15 tests each still run the 16 s
   solver (186 s of test time). Sharing that result needs a change to how the tests are run, not a cache: see the
   options in the next PR, with the test count kept identical.
4. `text_conflicts` (two tests, 166 s) and `learn_replay` (108 s) are single tests that dominate their binaries;
   nextest already runs them in parallel with the rest, so they set the floor of the wall time.
5. In `novo-app`, 2397 of 2618 tests take under a second (741 s together) and 40 tests over 5 s take 525 s.
   The slow 40 are the target; the median test is 0.09 s.

## Result of PR 3: optimise third-party crates in the dev profile

`[profile.dev.package."*"] opt-level = 2` in the root `Cargo.toml` (workspace crates stay unoptimised;
`novo-thermal` and `novo-cfd` were already at 3). Same container and command as the baseline, on main `5543059`
(main had moved: 8833 tests run against 8781, 48 ignored in both; the extra tests are other PRs').

| | Baseline | With the change |
| --- | ---: | ---: |
| Test run wall time | 613 s | 468 s |
| Sum of test times | 2450 s | 1866 s |
| `novo-app` sum of test times | 1552 s | 929 s |
| `learn_replay` (one test) | 108 s | 51 s |

Cold build including the third-party crates took about 6 minutes in this container (the baseline's 4 min 18 s
built fewer crates cold); CI restores the cache on main so only changed dependencies rebuild.

Executable count note: 451 files in `crates/*/tests` includes novo-cfd (54). Without it 397 integration files plus
40 unit-test binaries are 437 of the 439 executables built; two more come from targets declared outside `tests/`.

## Lane 6 PR 5: one binary for the small novo-tests files

Every integration test file is its own test binary and links the whole workspace again; the novo-tests ones are about
250 MB each in a debug build (50 binaries, 12 GB). 44 of them now live in `crates/novo-tests/tests/suite/` and build as
the one binary `suite` (same pattern as `tests/lessons/main.rs`). Run one file with
`cargo test -p novo-tests --test suite <file>::` (nextest: `-E 'binary(suite) & test(/^<file>::/)'`).

Kept as their own binaries, on purpose: `compat_v0_1` and `data_safety` (they start a child process of the test
binary by test name), `controllers_addon` (CI runs it by name), `addons_fixtures` and `gate1_scenario` (named in docs).

Proof: `cargo nextest list -p novo-tests` gives 260 tests before and after, and the mapping old `<file> <test>` to new
`suite <file>::<test>` is exact (no test added, removed or renamed). The `suite` binary also passes under plain
`cargo test` (all files as threads of one process, as the Windows job runs them): 173 passed, 4 ignored, as before.

Moved files:
   addons_signing_cli aml_import_checks bench_numbers branch_dots circuit_library_clean closed_winch_fixture 
   compat_edge compat_releases connection_points_fixture custom_device duct_overlap e2e_motor_starter 
   emc_field_fixture emc_fixture eplan_verify fixture_matches_library gate0_storage gate0_stress 
   gate1_motor_starter gate2_live_pages hand_calc_outputs heat_place_all hoist hoist_drive_fixture 
   hostile_cabinets hostile_files hostile_inputs issue_list_routes plc_io_list_clean radio_hoist_fixture 
   radio_machine_fixture robustness route_through_ducts scale_budget short_checks starter_macros_clean 
   text_baseline text_conflicts travel_fixture undo_across_save walkthrough_fault_injection 
   walkthrough_machine_defects walkthrough_winch wire_overlap xlsx_bounds

## Lane 6 PR 6: gate1_tests split by topic

`app/gate1_tests.rs` (3046 lines, 45 tests) is now `app/gate1_tests/`: `mod.rs` keeps the `Drive` harness and shared helpers
(`gate1_tests::Drive` is still the path the other test files import) and eight topic files hold the tests: `window_flow`,
`keys`, `selection`, `wiring`, `pages`, `revisions`, `settings_parts`, `plc`. Test ids gain the topic:
`app::gate1_tests::<test>` is now `app::gate1_tests::<topic>::<test>`. `cargo nextest list -p novo-app` is 2668 tests
before and after with an exact mapping.

## Lane 6 PR 7: cabinet tests split by topic

`app/cabinet/tests/cabinet.rs` (2701 lines, 65 tests of which 4 are ignored fixture writers) is now `app/cabinet/tests/cabinet/`:
`mod.rs` keeps the shared helpers (`add_cabinet`, `lesson_at`, `step_done` stay at `cabinet::tests::cabinet::`, so
group, commissioning and view3d tests are unchanged) and eight topic files hold the tests: `fixtures`, `lessons`,
`exports`, `place_all`, `table`, `inspector`, `workspace_heat`, `plate_edit`. Ids gain the topic segment.
`cargo nextest list -p novo-app` is 2678 before and after with an exact mapping.

## Lane 6 PR 8: view3d tests split by topic

`app/view3d/tests.rs` (1362 lines, 50 tests) is now `app/view3d/tests/`: `mod.rs` keeps the helpers (`scene`, `has`, `press`,
`frame_at`, ...) and six topic files hold the tests: `wires`, `door_layers`, `camera_view`, `selection_show`,
`keys_lessons`, `heat_sim_build`. The other view3d test files (`move_tests` 828 lines, `runs_tests` 802, and smaller) are already
one topic each and stay. Ids gain the topic segment; `cargo nextest list -p novo-app` is 2680 before and after, exact mapping.

Lane 6 status after this PR: the only test files over 2000 lines are gone; the next largest are `learn_replay` and the heat what-if
tests, which are slow rather than large (see the table above).

## Lane 6 PR 9: novo-core optimised in dev builds

`[profile.dev.package.novo-core] opt-level = 2`. Profiling the slowest tests showed they spend their time in the unoptimised data model
(the dependencies were already optimised by PR 3): `text_conflicts::the_committed_fixture_is_the_matrix` builds the matrix
project with thousands of edits and took 119 s alone; with novo-core at 2 it takes 17 s. Setting `novo-layout` to 3 did nothing
for the what-if tests (their time is in `novo-thermal`, already at 3), so those are not touched.

Full workspace nextest, same container, 8992 tests (main moved) all passed: wall 457 s (468 s before, with 159 fewer tests), sum of test
times 1819 s, `text_conflicts` 231 s to about 35 s. On the Windows runner these two tests were the longest of the whole job.

## Example tests (2026-12-14)

`novo-tests::route_through_ducts::example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices` alone (no
other test running, 4 cores, Linux, debug info off): 277 s. With `novo-routing`, `novo-layout`, `novo-wiring`,
`novo-editor` and `novo-examples` at `opt-level = 2` in `[profile.dev.package.*]`: 131 s. What is left is the
thermal sweeps and the heat-aware placement that every example build runs for its cabinet (`cooling_for`,
`heat::optimise`); each test builds every example again, and nextest runs each test in its own process, so
a shared cache between tests does not help in CI. Windows runs of the same tests took 5 to 14 minutes
(Windows PR check, 2026-12-14); the next step would be building each example once per test run or a
cheaper placement search for the examples.

### Cooling answers shared between test processes (2026-12-14)

Building the examples costs about 139 s on Linux, and two thirds of that is the cooling sweeps of
`gallery::cooling_for` (a pure function of the cabinet's heat scenario, already memoised inside one process).
Every test that builds all examples ran them again in its own process. With `KOPERCAD_EXAMPLE_CACHE` set
to a folder (CI sets it in `ci.yml` and `windows-pr.yml`), the answers are also written there as JSON and read
by the other test processes of the same test executable (size and modified time of the executable are in the
file name, so a changed solver never reads an old answer). `cabinet_gate::the_gate_runs_on_every_registered_example...`
on Linux: 193 s with an empty folder, 106 s with a full one. What is left is the heat-aware placement search
(`novo_layout::heat::optimise`) that every example build still runs.
Windows, after the dev-profile change and three PR shards (main run 49298805138, 2026-12-14, nextest times with several tests running at once):

| test | before (s) | after (s) |
| --- | ---: | ---: |
| `novo-tests::route_through_ducts::example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices` | 841 | 279 |
| `novo-examples::cabinet_gate::the_gate_runs_on_every_registered_example_and_passes_with_only_warnings` | 659 | 392 |
| `novo-tests::route_through_ducts::drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts` | 434 | 295 |
| `novo-app::gallery::every_example_opens_from_its_command_with_generated_pages` | 429 | 285 |

The three Windows test shards took 31 to 34 minutes each (before: the shards of the same runs were timing out at 60 minutes on large PRs). The slowest test now is `novo-examples::cabinet_gate` at 392 s.
