mod across_coil;
mod addons;
mod air_unit;
mod another_contact;
mod app_menu;
mod appearance;
mod arrange;
mod assembly;
mod assembly_doc;
mod assistant;
mod autopilot;
mod background_panel;
mod backups;
mod bench;
mod build_mode;
mod cabinet;
mod cable;
mod calc_busbar;
mod calculations;
mod centre;
mod change_report;
mod changes;
mod checks;
mod circuit_order;
mod clean_up;
mod clipboard;
mod cogs;
mod commissioning;
mod compare;
mod controller;
mod copies;
mod copy_group;
mod count_words;
mod crane;
mod custom_device;
mod defects_card;
mod describe_recipes;
mod design_review;
mod designer;
mod device_renumber;
mod device_table;
mod diagnostics;
mod dialog_ui;
mod dock;
mod drawers;
mod drawing_check;
mod drawing_style;
mod drill_cue;
mod drive_run;
mod drop_file;
mod duplicate;
mod dxf;
mod electrical;
mod electrical_plant;
#[cfg(test)]
mod electrical_typed_tests;
mod emc;
mod empty_export;
mod enclosure_pick;
mod eplan;
mod error_words;
pub(crate) mod example;
#[cfg(test)]
mod export_message_tests;
mod faults;
mod field_anchors;
mod filter_plant;
mod find_replace;
mod flags;
mod flip_contact;
mod floor_plan;
pub(crate) mod frame_budget;
mod function_row;
mod handover;
mod heat;
mod hoist_3d;
mod hoist_run;
mod icon_gallery;
mod input_devices;
#[cfg(windows)]
mod input_gilrs;
mod insert_object;
mod insert_pages;
mod insert_picture;
mod inspector;
mod inspector_taps;
mod interlock;
mod interop;
mod kitting;
mod languages;
mod layout_presets;
mod learn;
mod line_step;
mod link;
mod link_wire;
mod links;
mod live;
mod location_frame;
mod machine;
mod macros;
mod make_room;
mod manual;
mod measure;
mod menu_bar;
mod model_labels;
mod motion;
mod motor_freq;
mod move_to_page;
mod net_trace;
#[cfg(test)]
mod nfpa_art_tests;
mod numbering;
mod onboarding;
mod outline;
mod outputs;
mod page_export;
mod page_picture;
mod page_table;
mod page_templates;
mod pages;
mod panel;
mod panel_dock;
#[cfg(test)]
mod panel_windows_tests;
mod parallel_contact;
mod part_number;
mod part_picker;
mod parts;
mod pdf;
#[cfg(test)]
mod pdf_background_tests;
mod pin_offer;
mod place_list;
mod plate_export;
mod plc;
mod potentials;
mod preferences;
mod preferences_3d;
mod print_preview;
mod probe;
mod process_sim;
mod project_rules;
mod project_settings;
pub(crate) use project_settings::NFPA_LABEL;
mod project_tree;
mod protect_live;
mod protection;
mod pump_pit;
mod rail;
mod recorder;
mod repeat_text;
mod reports;
mod review_notes;
mod revision_history;
mod revision_matrix;
mod revisions;
mod safety;
mod scene_dump;
mod select_like;
mod selection_sheet;
mod shapes;
mod sheet_import;
mod sheets;
mod shortcuts_sheet;
#[cfg(test)]
mod signals_page_tests;
mod sim;
mod single_line_view;
mod site_builder;
mod sizing;
mod snap_grid;
#[cfg(test)]
mod snap_grid_tests;
mod split;
mod standards;
mod start_screen;
mod status_bar;
#[cfg(test)]
mod strip_grouping_tests;
mod suite;
mod supply_each;
mod supply_feeds;
mod swap_connections;
mod swap_symbol;
mod symbol_folder;
mod symbol_preview;
mod system_open;
mod table_on_page;
mod take_out;
pub(crate) use system_open::records_only;
mod template;
mod terminal_configurator;
mod terminal_edit;
mod terminals;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod test_wait;
mod text_circuit;
mod text_settings;
mod tidy;
mod tidy_page;
mod timing_chart;
mod tips;
mod title_block;
mod title_revisions;
mod top_bar;
mod touch_bar;
mod ui_kit_gallery;
mod userkeymap;
mod variants;
mod view3d;
mod whats_new;
mod wheel;
mod winch_scenarios;
mod window2;
mod window_help;
mod wire;
mod wire_key;
mod wire_terminals;
mod wire_texts;
mod workbench;
mod workpack;
mod workshop;
mod workspace;
mod xref;

#[cfg(test)]
mod census;
#[cfg(test)]
mod census_safety_tests;
#[cfg(test)]
mod checks_background_tests;
mod chrome;
mod connect_list;
mod connect_row;
mod construct;
#[cfg(test)]
mod context_menu_tests;
#[cfg(test)]
mod devices_drawer_tests;
#[cfg(test)]
mod first_view_tests;
mod frame;
#[cfg(test)]
mod frame_budget_tests;
#[cfg(test)]
mod gate1_tests;
#[cfg(test)]
mod greyed_commands_tests;
#[cfg(test)]
mod lesson;
mod lifecycle;
mod messages;
#[cfg(test)]
mod open_clean_tests;
#[cfg(test)]
mod page_commands_tests;
#[cfg(test)]
mod pages_scale_tests;
#[cfg(test)]
mod panel_header_guard_tests;
#[cfg(test)]
mod potential_audit_tests;
#[cfg(test)]
mod print_preview_tests;
mod queries;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod recover_tests;
#[cfg(test)]
mod reopen_fit_tests;
#[cfg(test)]
mod reopen_state_tests;
#[cfg(test)]
mod route_all_tests;
#[cfg(test)]
mod route_through_ducts_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod small_window_tests;
mod state;
#[cfg(test)]
mod toast_open_folder_tests;
#[cfg(test)]
mod ui_gaps_tests;
#[cfg(test)]
mod wire_size_tests;
#[cfg(test)]
mod wiring_fix_tests;
