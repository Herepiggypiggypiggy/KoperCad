mod addons;
mod addons_look;
#[cfg(test)]
mod addons_look_tests;
mod addons_widgets;
mod app_menu;
#[cfg(test)]
mod app_menu_tests;
mod appearance;
mod assembly;
mod assistant;
#[cfg(test)]
mod assistant_tests;
mod autopilot;
#[cfg(test)]
mod autopilot_tests;
mod background_panel;
mod bench;
mod bench_packet;
#[cfg(test)]
mod bench_packet_tests;
mod build_mode;
#[cfg(test)]
mod build_mode_tests;
mod cabinet;
mod cabinet_arrange;
mod cabinet_bar;
mod cabinet_door;
mod cabinet_flags;
mod cabinet_group;
mod cabinet_inspector;
mod cabinet_maker_plate;
mod cabinet_menu;
mod cabinet_openings;
mod cabinet_overflow;
mod cabinet_panel;
mod cabinet_rail_ends;
mod cabinet_rails;
#[allow(dead_code)] // called from cabinet_show once the duct drawing PR is in
mod cabinet_routes;
mod cabinet_rules;
mod cabinet_rules_panel;
mod cabinet_surface_move;
mod cabinet_surface_size;
mod cabinet_surfaces;
mod cable_controls;
mod cable_cores;
#[cfg(test)]
mod cable_cores_tests;
#[cfg(test)]
mod cable_proposals_fixture_tests;
mod calc_busbar;
mod calculations;
mod calculations_busbar;
mod calculations_mechanical;
#[cfg(test)]
mod calculations_tests;
mod centre;
mod change_report;
mod changes;
mod checks;
mod clipboard;
mod commissioning;
mod commissioning_cabinet;
#[cfg(test)]
mod commissioning_cabinet_tests;
mod commissioning_flags;
#[cfg(test)]
mod commissioning_flags_tests;
mod commissioning_photos;
mod commissioning_redlines;
mod commissioning_signature;
#[cfg(test)]
mod commissioning_signature_tests;
mod commissioning_test;
mod commissioning_viewer;
#[cfg(test)]
mod commissioning_viewer_tests;
mod compare;
mod controller_card;
mod controller_import;
mod controller_live;
#[cfg(test)]
mod controller_live_tests;
mod controller_machine;
#[cfg(test)]
mod controller_machine_tests;
mod controller_pad;
#[cfg(test)]
mod controller_pad_tests;
mod controller_widgets;
mod count_words;
mod crane_model_load;
mod crane_model_state;
mod crane_model_ui;
mod crane_setup;
mod custom_device;
#[cfg(test)]
mod custom_device_tests;
mod defects_card;
#[cfg(test)]
mod defects_card_tests;
mod describe_recipes;
mod designer;
mod device_renumber;
mod device_table;
mod diagnostics;
mod dialog_ui;
mod dock;
mod drawers;
mod drill_cue;
mod drive_run;
mod duplicate;
mod dxf;
mod electrical;
mod electrical_plant;
mod emc;
mod emc_adapter;
mod emc_demo;
mod emc_plate;
mod emc_record;
mod emc_schematic;
mod emc_stub;
#[cfg(test)]
mod emc_tests;
mod emc_view;
mod empty_export;
mod enclosure_pick;
mod eplan_export;
mod eplan_import;
mod eplan_parts;
mod error_words;
mod example;
mod example_blocks;
mod example_conveyor;
mod example_crane;
mod example_crane_sim;
mod example_door;
mod example_filling;
#[cfg(test)]
mod example_gallery;
mod example_kit;
mod example_mcc;
mod example_plc;
mod example_pump;
mod faults;
mod flag_rows;
mod flags;
mod flags_edit;
mod flags_inline;
mod flags_jobs;
mod flags_shell;
mod flags_wiring;
mod handover;
mod heat;
mod heat_3d;
#[cfg(test)]
mod heat_3d_tests;
mod heat_arrows;
mod heat_carry;
mod heat_cloud;
mod heat_compare;
#[cfg(test)]
mod heat_compare_tests;
mod heat_cooling;
#[cfg(test)]
mod heat_duct_slice_tests;
mod heat_export;
mod heat_flow;
#[cfg(test)]
mod heat_flow_tests;
mod heat_inside_fans;
mod heat_layout;
#[cfg(test)]
mod heat_layout_tests;
mod heat_legend;
mod heat_live;
#[cfg(test)]
mod heat_live_tests;
mod heat_modes;
#[cfg(test)]
mod heat_modes_tests;
mod heat_numbers;
mod heat_openings;
mod heat_openings_store;
mod heat_preview_air;
#[cfg(test)]
mod heat_preview_tests;
mod heat_probe;
mod heat_progress;
#[cfg(test)]
mod heat_progress_tests;
mod heat_run;
#[cfg(test)]
mod heat_run_tests;
mod heat_saved;
mod heat_settings;
mod heat_shell;
mod heat_spots;
mod heat_status;
#[cfg(test)]
mod heat_status_tests;
mod heat_surfaces;
mod heat_sweep;
#[cfg(test)]
mod heat_sweep_tests;
#[cfg(test)]
mod heat_tests_enclosure_lines;
mod heat_time;
#[cfg(test)]
mod heat_time_tests;
mod heat_verdict;
mod heat_whatif;
#[cfg(test)]
mod heat_whatif_tests;
mod heat_wires;
#[cfg(test)]
mod heat_wires_tests;
mod hoist_3d;
mod hoist_run;
mod icon_gallery;
mod input_devices;
#[cfg(windows)]
mod input_gilrs;
mod inspector;
mod interop;
mod kitting;
mod languages;
#[cfg(test)]
mod languages_tests;
mod layout_presets;
mod learn;
mod learn_demo;
mod learn_labels;
mod learn_solve;
mod learn_suite;
mod learn_ui;
mod link;
mod live;
mod live_anim;
mod live_flow;
#[cfg(test)]
mod live_hold_tests;
mod machine;
#[cfg(test)]
mod machine_tests;
mod macro_actions;
#[cfg(test)]
mod macro_actions_tests;
mod macro_browser;
#[cfg(test)]
mod macro_browser_tests;
#[cfg(test)]
mod macro_company_tests;
mod macro_editor;
#[cfg(test)]
mod macro_editor_tests;
mod macro_mounting;
mod macro_thumb;
mod manual;
mod menu_bar;
mod model_labels;
mod motion;
mod motor_freq;
mod net_trace;
mod numbering;
mod onboarding;
mod outline;
mod outline_items;
mod outline_tree;
mod pages;
mod panel;
mod panel_dock;
#[cfg(test)]
mod panel_windows_tests;
mod part_picker;
mod parts;
mod parts_bulk;
mod parts_bundle;
mod parts_cad;
mod parts_flags;
#[cfg(test)]
mod parts_flags_tests;
mod parts_health;
mod parts_identity;
mod parts_import;
mod parts_pass;
mod parts_pins;
#[cfg(test)]
mod parts_pins_tests;
mod parts_quality;
mod parts_suppliers;
mod parts_table;
mod pdf;
mod pdf_3d;
mod pdf_options;
mod pin_offer;
mod place_list;
mod plate_export;
mod plc;
mod plc_card;
mod plc_link;
mod plc_list;
#[cfg(test)]
mod plc_list_tests;
mod plc_run;
mod plc_style;
mod potentials;
mod preferences;
mod preferences_3d;
mod print_preview;
mod probe;
#[cfg(test)]
mod problem_census_terminals;
mod project_rules;
mod project_settings;
mod protection;
mod rail;
mod rail_3d;
mod rail_cabinet;
mod rail_reports;
mod rail_schematic;
mod reports;
mod reports_queries;
mod reports_view;
mod review_notes;
mod revisions;
mod safety;
mod safety_calc;
mod safety_functions;
mod safety_report;
mod scene_dump;
mod selection_sheet;
#[cfg(test)]
mod selection_sheet_tests;
mod sheet_import;
mod sheets;
mod shortcuts_sheet;
mod sim_chip;
#[cfg(test)]
mod sim_chip_tests;
mod sim_flags;
#[cfg(test)]
mod sim_flags_tests;
mod simulate;
mod single_line_view;
#[cfg(test)]
mod single_line_view_tests;
mod sizing;
mod standards;
mod standards_report;
#[cfg(test)]
mod standards_report_tests;
mod start_screen;
mod status_bar;
#[cfg(test)]
mod strip_grouping_tests;
mod supply_feeds;
mod symbol_folder;
mod symbol_preview;
mod template_crane;
mod template_crane_window;
mod template_plants;
mod template_plants_window;
mod terminal_edit;
mod terminals;
#[cfg(test)]
mod test_wait;
mod tidy;
mod tips;
mod title_revisions;
mod top_bar;
#[cfg(test)]
mod top_bar_tests;
mod userkeymap;
mod variants;
mod view3d;
mod view3d_align;
mod view3d_build_order;
mod view3d_controls;
mod view3d_drag_gaps;
mod view3d_duct_fill;
mod view3d_duplicate;
mod view3d_flags;
#[cfg(test)]
mod view3d_flags_tests;
mod view3d_ground;
mod view3d_heat;
mod view3d_heat_labels;
mod view3d_hints;
mod view3d_measure;
mod view3d_models;
mod view3d_move;
#[cfg(test)]
mod view3d_move_tests;
mod view3d_nudge;
mod view3d_options;
mod view3d_pins;
#[cfg(test)]
mod view3d_pins_tests;
mod view3d_place;
mod view3d_prefs;
mod view3d_rail;
#[cfg(test)]
mod view3d_rail_tests;
mod view3d_run_checks;
mod view3d_runs;
#[cfg(test)]
mod view3d_runs_tests;
mod view3d_stats;
mod view3d_surface_devices;
#[cfg(test)]
mod view3d_surface_devices_tests;
mod view3d_surfaces;
#[cfg(test)]
mod view3d_tests;
#[cfg(test)]
mod test_support;
mod view3d_tip;
mod view3d_vents;
#[cfg(test)]
mod view3d_vents_tests;
mod view3d_views;
mod view3d_wire_it;
#[cfg(test)]
mod view3d_wire_it_tests;
mod view3d_wires;
mod whats_new;
mod wheel;
mod winch_scenarios;
mod window_help;
mod wire_it_export;
mod wire_panel;
#[cfg(test)]
mod wire_panel_tests;
mod wire_production;
mod workbench;
mod workpack;
mod workshop;
mod workspace;
mod xref;

#[cfg(test)]
mod addons_tests;
#[cfg(test)]
mod addons_trust_tests;
#[cfg(test)]
mod assembly_pack_tests;
#[cfg(test)]
mod assembly_tests;
#[cfg(test)]
mod bench_tests;
#[cfg(test)]
mod cabinet_arrange_tests;
#[cfg(test)]
mod cabinet_flags_tests;
#[cfg(test)]
mod cabinet_group_tests;
#[cfg(test)]
mod cabinet_overflow_tests;
#[cfg(test)]
mod cabinet_place_fix_tests;
#[cfg(test)]
mod cabinet_rails_tests;
#[cfg(test)]
mod cabinet_routes_tests;
#[cfg(test)]
mod cabinet_rules_tests;
#[cfg(test)]
mod cabinet_surface_edit_tests;
#[cfg(test)]
mod cabinet_surface_move_tests;
#[cfg(test)]
mod cabinet_surface_plan_tests;
#[cfg(test)]
mod cabinet_surface_size_tests;
#[cfg(test)]
mod cabinet_surfaces_tests;
#[cfg(test)]
mod cabinet_tests;
#[cfg(test)]
mod cabinet_undo_names_tests;
#[cfg(test)]
mod census_safety_tests;
#[cfg(test)]
mod centre_tests;
#[cfg(test)]
mod changes_tests;
#[cfg(test)]
mod checks_background_tests;
#[cfg(test)]
mod clipboard_tests;
#[cfg(test)]
mod commissioning_photos_tests;
#[cfg(test)]
mod commissioning_tests;
#[cfg(test)]
mod commissioning_walk_tests;
#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod context_menu_tests;
#[cfg(test)]
mod devices_drawer_tests;
#[cfg(test)]
mod eplan_ui_tests;
#[cfg(test)]
mod error_words_tests;
#[cfg(test)]
mod example_crane_sim_tests;
#[cfg(test)]
mod example_gallery_tests;
#[cfg(test)]
mod example_new_tests;
#[cfg(test)]
mod example_tests;
#[cfg(test)]
mod faults_tests;
#[cfg(test)]
mod first_view_tests;
#[cfg(test)]
mod flags_edit_tests;
#[cfg(test)]
mod flags_jobs_tests;
#[cfg(test)]
mod flags_shell_tests;
#[cfg(test)]
mod flags_tests;
#[cfg(test)]
mod flags_wiring_tests;
#[cfg(test)]
mod gate1_tests;
#[cfg(test)]
mod greyed_commands_tests;
#[cfg(test)]
mod handover_tests;
#[cfg(test)]
mod icon_gallery_tests;
#[cfg(test)]
mod kitting_tests;
#[cfg(test)]
mod learn_nav_tests;
#[cfg(test)]
mod learn_replay;
#[cfg(test)]
mod learn_tests;
#[cfg(test)]
mod lesson_claims_bench_tests;
#[cfg(test)]
mod lesson_claims_tests;
#[cfg(test)]
mod lesson_verify_cables;
#[cfg(test)]
mod lesson_verify_outputs;
#[cfg(test)]
mod lesson_verify_terminals;
#[cfg(test)]
mod numbering_tests;
#[cfg(test)]
mod onboarding_tests;
#[cfg(test)]
mod open_clean_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod page_commands_tests;
#[cfg(test)]
mod pages_scale_tests;
#[cfg(test)]
mod parts_table_tests;
#[cfg(test)]
mod pdf_3d_tests;
#[cfg(test)]
mod pdf_options_tests;
#[cfg(test)]
mod print_preview_tests;
#[cfg(test)]
mod problem_census_wiring_tests;
#[cfg(test)]
mod protection_tests;
#[cfg(test)]
mod rail_reports_tests;
#[cfg(test)]
mod rail_tests;
#[cfg(test)]
mod rail_workspaces_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod recover_tests;
#[cfg(test)]
mod reopen_fit_tests;
#[cfg(test)]
mod reopen_state_tests;
#[cfg(test)]
mod review_notes_tests;
#[cfg(test)]
mod route_all_tests;
#[cfg(test)]
mod route_through_ducts_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod shortcuts_sheet_tests;
#[cfg(test)]
mod small_window_tests;
#[cfg(test)]
mod template_crane_tests;
#[cfg(test)]
mod template_plants_tests;
#[cfg(test)]
mod tips_tests;
#[cfg(test)]
mod ui_gaps_tests;
#[cfg(test)]
mod variants_tests;
#[cfg(test)]
mod whats_new_tests;
#[cfg(test)]
mod wire_set_tests;
#[cfg(test)]
mod wiring_fix_tests;
#[cfg(test)]
mod workpack_tests;
#[cfg(test)]
mod workshop_tests;
#[cfg(test)]
mod xref_table_tests;
