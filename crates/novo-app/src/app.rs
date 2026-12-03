//! The main window, laid out as the Workbench of docs/DESIGN.md §3: a thin
//! top bar, the page outline (pinned or a flyout), the canvas with its HUD,
//! toasts for messages, the dialogs and action dispatch. There is no menu
//! bar and no status bar.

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

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use crate::actions::Action;

/// Hover text of the bulk-edit exports (the data to edit, not the reports).
const HANDOVER_HINT: &str = "One folder for the customer: the drawing set, revisions, parts, wire, terminal and cable lists, the commissioning record, safety functions, an Excel workbook, and a contents page that says what is exact and what is an estimate.";
const WORKSHOP_HINT: &str = "One folder for the hand workshop: a bench packet (cover, build order, cut list, ferrules, a tick sheet per schematic page, terminal strip plans), a 1:1 drilling template of each mounting plate (tiled on A4 or A3, with cross hairs, hole sizes and a 100 mm check ruler), one card per door cut-out shape with the distances from the edges, a print-scale check page and the labels.";
const KITTING_HINT: &str = "What to take from the shelf for each build phase and what to buy: bars of DIN rail and duct packed into stock lengths with the saw cut (offcuts on hand used first, the leftovers named), wire reels per size and colour, ferrules, lugs, screws and label sheets with spares, and one shopping list that merges these with the bill of materials. Stock lengths, reels and packs are planning values you set.";
const WORKPACK_HINT: &str = "The build order as half-page work cards for the hand workshop: a tool list, a tick-off sheet, then one card per rail, duct and device (tools, hole positions from the nearest edges, a template at true size where it fits, the wires that end there) and the wires to cut in groups with tick boxes. Positions come from the cabinet layout. Needs a cabinet with a mounting plate.";
const SCALE_CHECK_HINT: &str = "One A4 page with a 100 mm square, a 250 mm ruler and a table from what you measure to the print scale that repairs it. Print it first on the printer you will use for the 1:1 templates. Printed accuracy depends on the printer.";
const BENCH_PACKET_HINT: &str = "One PDF to work from at the bench: a cover with page numbers and what is exact or estimated, the cabinet build order, cut list, ferrules, one tick sheet per schematic page (devices, wires, tests) and the terminal strip plans.";
const ASSEMBLY_HINT: &str = "The shop-floor print pack of every cabinet: build order (rails, ducts, devices, wires, labels), then prepare with the cut list, drill table, mount, wire, label and check, then the wire cutting list. Needs a cabinet with a mounting plate.";
const SHEETS_HINT: &str = "Devices, terminals, wires and cables to edit in Excel. Edit the file in Excel and bring it back with File > Import... > Import spreadsheet. The generated reports are under Export all reports to Excel.";
use novo_core::{Aspect, Command, DeviceTag, ModelError, Outcome, PageId, PageKind};
use pages::PageView;

use crate::backend::{BackendError, PageRow, ProjectBackend, page_rows_reusing};
use crate::canvas::{CanvasView, OpenPage};
use crate::settings::Settings;
use crate::{APP_NAME, PROJECT_EXTENSION, PROJECT_EXTENSIONS};
pub(crate) use input_devices::control_fake as control_pad;
use novo_theme::widgets::primary_button;
pub(crate) use revisions::index_rule;
use workbench::Workbench;
pub(crate) use workbench::app_runs;

/// What the outline lists (docs/DESIGN.md §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutlineMode {
    Pages,
    Issues,
    Changes,
    Commissioning,
}

impl OutlineMode {
    fn label(self) -> &'static str {
        match self {
            OutlineMode::Pages => "Pages",
            OutlineMode::Issues => "Issues",
            OutlineMode::Changes => "Changes",
            OutlineMode::Commissioning => "Commissioning",
        }
    }

    fn icon(self) -> &'static str {
        use novo_theme::icons::{canvas, panel};
        match self {
            OutlineMode::Pages => panel::PAGES,
            OutlineMode::Issues => panel::ISSUES,
            OutlineMode::Changes => panel::CHANGES,
            OutlineMode::Commissioning => canvas::COMMISSIONING,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub level: Level,
    pub text: String,
    /// When it was raised; info toasts fade after [`TOAST_INFO`].
    pub at: Instant,
    /// Clicked away, or expired.
    pub dismissed: bool,
    /// How often the same text was raised while it was still up.
    pub count: u32,
    /// A file this message is about (an export): its toast offers to open
    /// the folder and stays up longer than a plain info message.
    pub file: Option<PathBuf>,
    /// A button the toast offers, if any.
    pub action: Option<MessageAction>,
}

/// What a toast's button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAction {
    /// Opens the Devices drawer on the devices without a part.
    ChooseParts,
}

impl Message {
    /// How long its toast stays up.
    fn expiry(&self) -> Option<Duration> {
        Some(match (self.level, &self.file) {
            (Level::Info, None) if self.action.is_none() => TOAST_INFO,
            (Level::Info, None) => TOAST_FILE,
            (Level::Info, Some(_)) => TOAST_FILE,
            (Level::Warning, _) => TOAST_WARNING,
            (Level::Error, _) => TOAST_ERROR,
        })
    }
}

/// How long an info toast stays up.
const TOAST_INFO: Duration = Duration::from_secs(5);
/// How long the toast for a written file stays up.
const TOAST_FILE: Duration = Duration::from_secs(12);
/// How long a warning stays up; it is still in the log afterwards.
const TOAST_WARNING: Duration = Duration::from_secs(15);
/// How long an error stays up unless clicked away.
const TOAST_ERROR: Duration = Duration::from_secs(30);
/// An error raised within this time of the one before replaces it on screen.
const REFUSAL_BURST: Duration = Duration::from_secs(10);
/// Most toasts shown at once; older ones wait in [`NovoApp::messages`].
const MAX_TOASTS: usize = 3;
/// Height of the top bar.
const TOP_BAR: f32 = 58.0;
/// Width of the outline, pinned or as a flyout.
const OUTLINE_WIDTH: f32 = 248.0;
/// The narrowest and widest the navigator column can be dragged to.
const OUTLINE_MIN_WIDTH: f32 = 200.0;
const OUTLINE_MAX_WIDTH: f32 = 520.0;
/// Windows at least this wide pin the outline unless the user chose.
const PIN_OUTLINE_FROM: f32 = 1700.0;

/// An action that replaces or closes the open project. With unsaved changes
/// it waits for the answer to "Save changes?" first ([`NovoApp::leave_then`]).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Leaving {
    New,
    Open,
    OpenReadOnly,
    Recover,
    /// Open read-only, the file already chosen.
    OpenReadOnlyPath(PathBuf),
    /// Recover a damaged file, already chosen.
    RecoverPath(PathBuf),
    OpenPath(PathBuf),
    Example,
    EmcExample,
    MccExample,
    CraneExample,
    CraneSimExample,
    PlcExample,
    PumpExample,
    DoorExample,
    ConveyorExample,
    FillingExample,
    CraneTemplate,
    PumpTemplate,
    MccTemplate,
    Practice,
    /// Open this lesson's sample project and start the lesson.
    Lesson(String),
    Close,
    Quit,
}

pub struct NovoApp {
    backend: Box<dyn ProjectBackend>,
    canvas: Box<dyn CanvasView>,
    settings: Settings,
    project_path: Option<PathBuf>,
    /// Set while a file is being opened: opening never adds pages to it.
    opening_file: bool,
    current_page: Option<PageId>,
    /// The hosted engines: command field, keys, cross references,
    /// terminals, problems and export.
    wb: Workbench,
    messages: Vec<Message>,
    show_about: bool,
    /// About > Check for updates: the running check or its answer.
    update_check: UpdateCheck,
    /// The crash report the last run left behind, until answered.
    crash_report: Option<PathBuf>,
    /// Lines of the user's keymap file that were skipped, with the reason.
    keymap_notes: Vec<String>,
    /// The What's new list is open (app/whats_new.rs).
    show_whats_new: bool,
    /// Help > About the numbers is open (app/model_labels.rs).
    show_numbers: bool,
    standards_open: bool,
    /// The EMC check window (app/emc.rs).
    emc: emc::EmcState,
    window_title: String,
    /// Opened on the first frame, so errors show in the window.
    open_on_start: Option<PathBuf>,
    /// The first frame has run its start-up work.
    started: bool,
    /// The theme and density last applied to the egui context.
    appearance_applied: Option<(novo_theme::ThemeChoice, novo_theme::Density, bool)>,
    /// When to give the backend its next chance to autosave.
    next_tick: Instant,
    /// The last autosave failed; reported once until it works again.
    autosave_failing: bool,
    /// What the person was doing when "Save changes?" came up, to be done
    /// once they answer.
    leaving: Option<Leaving>,
    /// The window may close: the question was answered or nothing is unsaved.
    quitting: bool,
    /// Focus mode (Ctrl+Shift+F) hides everything that is not pinned.
    focus_mode: bool,
    /// What the canvas area shows (docs/design/workspaces.md). The Cabinet
    /// is Ctrl+2.
    workspace: workspace::Workspace,
    /// The named layout on screen and the one the schematic opens in
    /// (Draw or Review), and the window size class the layouts are kept
    /// for (`layout_presets`).
    slot: layout_presets::Slot,
    schematic_slot: layout_presets::Slot,
    size_class: Option<layout_presets::SizeClass>,
    /// Where the floating panels are now, by panel id (`panel::places`).
    panel_places: std::collections::BTreeMap<String, [i32; 2]>,
    /// Panel positions of a layout just put back, handed over next frame.
    panel_pending: Option<std::collections::BTreeMap<String, [i32; 2]>>,
    cabinet: cabinet::CabinetState,
    reports_view: reports_view::ReportsView,
    single_line_view: single_line_view::SingleLineView,
    view3d: view3d::View3dMode,
    /// The "Size the enclosure" panel and the Enclosures list.
    sizing: sizing::SizingState,
    protection: protection::ProtectionState,
    /// The outline flyout is showing over the canvas.
    outline_open: bool,
    /// What the outline lists.
    outline_mode: OutlineMode,
    /// The breadcrumb's page link this frame. A click on it toggles the
    /// flyout, so the flyout must not count it as a click elsewhere.
    breadcrumb_link: Option<egui::Response>,
    /// The top bar's outline button this frame (only shown while the outline
    /// is a flyout). A click on it toggles the flyout, like the breadcrumb.
    outline_toggle: Option<egui::Response>,
    /// Text in the outline's page filter.
    page_filter: String,
    /// Whether the outline files pages by page group or by panel.
    page_view: PageView,
    /// The outline's tree: folds, selection, name boxes and its windows.
    ol: outline::OutlineState,
    /// Window width last frame, which decides whether the outline pins.
    window_width: f32,
    window_height: f32,
    /// The window is under `layout_presets::SHORT_BELOW` points high.
    window_short: bool,
    /// Free room between the top bar's left and right groups last frame;
    /// below zero they overlap. Read by the width test.
    top_bar_gap: f32,
    /// Width the right side of the top bar took last frame.
    top_bar_right: f32,
    /// Width the menu names took last frame (`menu_bar`).
    menu_bar_width: f32,
    /// Lessons: the catalog, the running lesson and the person's progress.
    learn: learn::LearnState,
}

/// Most messages remembered; older ones are forgotten.
const MESSAGE_HISTORY: usize = 200;
/// How long to wait before retrying a failed autosave.
const AUTOSAVE_RETRY: Duration = Duration::from_secs(30);

impl NovoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Box<dyn ProjectBackend>,
        canvas: Box<dyn CanvasView>,
    ) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, Settings::STORAGE_KEY))
            .unwrap_or_default();
        let pack = crate::font_pack::load();
        // PDFs set a line Inter lacks (CJK) in the same pack fonts.
        novo_pdf::set_fallback_fonts(pack.iter().map(|f| f.bytes.clone()).collect());
        novo_theme::apply_with_fonts(
            &cc.egui_ctx,
            settings.theme_choice(),
            settings.density_choice(),
            &pack,
        );
        let mut app = Self::with_settings(backend, canvas, settings);
        app.load_user_keymap();
        app.init_addons();
        app.learn_init_paths();
        app.crash_report = crate::diag::take_pending_crash();
        if std::env::var_os("KOPERCAD_FORCE_PANIC").is_some() {
            // Diagnostics check: the report must appear in the log folder.
            panic!("forced panic (KOPERCAD_FORCE_PANIC is set)");
        }
        app
    }

    pub fn with_settings(
        backend: Box<dyn ProjectBackend>,
        canvas: Box<dyn CanvasView>,
        settings: Settings,
    ) -> Self {
        // Every report output, whether it is listed, exported, paged for the
        // PDF or drawn as a generated page, names the option its rows need.
        novo_reports::set_output_hook(
            machine::with_option_column,
            machine::OPTION_REPORTS,
            machine::option_column_reads(),
        );
        let wb = Workbench::with_recent(&settings.recent_actions);
        let mut backend = backend;
        backend.set_autosave_interval(settings.autosave_interval());
        let mut app = Self {
            backend,
            canvas,
            settings,
            project_path: None,
            opening_file: false,
            current_page: None,
            wb,
            messages: Vec::new(),
            show_about: false,
            update_check: UpdateCheck::Idle,
            crash_report: None,
            keymap_notes: Vec::new(),
            show_whats_new: false,
            show_numbers: false,
            standards_open: false,
            emc: emc::EmcState::default(),
            window_title: String::new(),
            open_on_start: None,
            started: false,
            appearance_applied: None,
            next_tick: Instant::now(),
            autosave_failing: false,
            leaving: None,
            quitting: false,
            focus_mode: false,
            workspace: workspace::Workspace::Schematic,
            slot: layout_presets::Slot::Draw,
            schematic_slot: layout_presets::Slot::Draw,
            size_class: None,
            panel_places: Default::default(),
            panel_pending: None,
            cabinet: cabinet::CabinetState::new(),
            reports_view: Default::default(),
            single_line_view: Default::default(),
            view3d: Default::default(),
            sizing: sizing::SizingState::new(),
            protection: protection::ProtectionState::new(),
            outline_open: false,
            outline_mode: OutlineMode::Pages,
            breadcrumb_link: None,
            outline_toggle: None,
            page_filter: String::new(),
            page_view: PageView::Function,
            ol: outline::OutlineState::new(),
            window_width: 0.0,
            window_height: 0.0,
            window_short: false,
            top_bar_gap: 0.0,
            top_bar_right: 0.0,
            menu_bar_width: 380.0,
            learn: learn::LearnState::new(),
        };
        app.restore_layout_at_start();
        app
    }

    /// Opens `path` when the window first appears.
    pub fn open_on_start(&mut self, path: PathBuf) {
        self.open_on_start = Some(path);
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    fn is_open(&self) -> bool {
        self.backend.document().is_some()
    }

    fn is_dirty(&self) -> bool {
        self.backend.is_dirty()
    }

    /// The project's name; a named file still called "Untitled" inside
    /// (saved before naming set the name) shows its file name.
    fn project_name(&self) -> Option<String> {
        self.backend.document().map(|d| {
            let name = &d.project().info().name;
            if !is_default_name(name) {
                return name.clone();
            }
            self.project_path
                .as_deref()
                .and_then(file_stem)
                .unwrap_or_else(|| "Untitled".to_owned())
        })
    }

    #[cfg(test)]
    fn pages(&self) -> Vec<(PageId, String)> {
        self.backend
            .document()
            .map(crate::backend::page_labels)
            .unwrap_or_default()
    }

    /// The project panel's rows: each page, and each sheet of a generated
    /// page, from the live reports.
    fn page_rows(&mut self) -> Vec<PageRow> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        let pages = project.pages().count();
        let key = (project.revision(), pages, self.machine_generation());
        // Worked out once per change of the project. In a big project the
        // contents page is rebuilt only once the edits pause: until then its
        // rows stay as they were, so an edit or a delete does not wait for it.
        let settled = |c: &outline::RowsCache| {
            c.stale_since
                .is_none_or(|t| t.elapsed() >= outline::ROWS_SETTLE)
        };
        if let Some(c) = &self.ol.rows_cache
            && c.key == key
            && !settled(c)
        {
            return c.rows.clone();
        }
        if let Some(c) = &self.ol.rows_cache
            && c.key == key
            && c.stale_since.is_none()
        {
            return c.rows.clone();
        }
        let previous = self.ol.rows_cache.take();
        let reuse =
            pages > outline::BIG_PROJECT_PAGES && previous.as_ref().is_some_and(|c| c.key != key);
        let (rows, kept) = page_rows_reusing(
            project,
            self.wb.reports.live(project),
            previous
                .as_ref()
                .filter(|_| reuse)
                .map(|c| c.rows.as_slice()),
        );
        if previous
            .as_ref()
            .is_some_and(|c| c.stale_since.is_some() && c.key == key)
        {
            // The settled rebuild: the Pages list takes the new labels.
            self.ol.rows_epoch += 1;
        }
        let out = rows.clone();
        self.ol.rows_cache = Some(outline::RowsCache {
            key,
            rows,
            stale_since: kept.then(Instant::now),
        });
        out
    }

    /// Keeps the shown page valid after undo, redo or a reload removed it.
    /// Without one, shows the first drawing page rather than the contents.
    fn fix_current_page(&mut self) {
        let pages: Vec<(PageId, bool)> = self
            .backend
            .document()
            .map(|doc| {
                doc.project()
                    .pages_in_order()
                    .into_iter()
                    .map(|p| (p.id, matches!(p.kind, PageKind::Generated { .. })))
                    .collect()
            })
            .unwrap_or_default();
        if !pages.iter().any(|(id, _)| Some(*id) == self.current_page) {
            self.current_page = pages
                .iter()
                .find(|(_, generated)| !generated)
                .or(pages.first())
                .map(|(id, _)| *id);
        }
    }

    fn undo_redo(&mut self, redo: bool) {
        // A turn of a maker model is a step of its own, in order with the
        // project's steps.
        let depth = self.backend.document().map_or(0, |d| d.undo_depth());
        self.view3d.models.observe(depth);
        if self.view3d.models.turn_waits(redo, depth) {
            let said = self.view3d.models.undo_turn(redo);
            if !said.is_empty() {
                self.message(Level::Info, said);
            }
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = if redo { doc.redo() } else { doc.undo() };
        let moved_to = doc.undo_depth();
        match result {
            Ok(Some(changes)) => {
                self.view3d.models.history_moved(moved_to);
                self.canvas.document_changed(doc, &changes);
                self.backend.record(&changes);
                self.reports_heard(&changes);
                self.message(Level::Info, if redo { "Redone" } else { "Undone" });
                self.retire_parts_card();
                // The undo has said what happened: the "No errors or warnings
                // left" line of the check that follows must not replace it.
                self.wb.last_issue_total = None;
            }
            Ok(None) => {}
            Err(e) => {
                let what = if redo { "redo" } else { "undo" };
                self.message(Level::Error, format!("Could not {what}: {e}"));
            }
        }
        self.fix_current_page();
    }

    pub fn is_enabled(&self, action: Action) -> bool {
        let open = self.is_open();
        let doc = self.backend.document();
        match action {
            Action::SaveProject => open && !self.backend.is_read_only(),
            Action::SaveProjectAs
            | Action::CloseProject
            | Action::ZoomToFit
            | Action::SizeEnclosure
            | Action::StandardsCheck
            | Action::EmcCheck
            | Action::EnclosureList
            | Action::Protection => open,
            Action::MotorStart => open,
            Action::ShowCabinet => self
                .workspace_unavailable(workspace::Workspace::Cabinet)
                .is_none(),
            Action::Undo => {
                !self.commissioning_locks_edits()
                    && !self.backend.is_read_only()
                    && doc.is_some_and(|d| {
                        d.can_undo() || self.view3d.models.turn_waits(false, d.undo_depth())
                    })
            }
            Action::Redo => {
                !self.commissioning_locks_edits()
                    && !self.backend.is_read_only()
                    && doc.is_some_and(|d| {
                        d.can_redo() || self.view3d.models.turn_waits(true, d.undo_depth())
                    })
            }
            _ => true,
        }
    }

    /// Runs an action as if the user had picked it.
    pub fn run(&mut self, ctx: &egui::Context, action: Action) {
        if !self.is_enabled(action) {
            // A key that does nothing says why.
            if self.is_open() && self.backend.is_read_only() && action == Action::SaveProject {
                self.message(
                    Level::Info,
                    "This project is open read-only. Use File > Save as to keep an editable copy.",
                );
            }
            return;
        }
        self.learn_command(action.id());
        if action != Action::CommandPalette {
            self.settings.remember_action(action.id());
        } else {
            self.tour_tick("commands");
        }
        match action {
            Action::NewProject => self.leave_then(ctx, Leaving::New),
            Action::OpenProject => self.leave_then(ctx, Leaving::Open),
            Action::OpenReadOnly => self.leave_then(ctx, Leaving::OpenReadOnly),
            Action::RecoverProject => self.leave_then(ctx, Leaving::Recover),
            // Every "open example" entry point shows the same window.
            Action::OpenExample => self.open_centre(novo_workflow::centres::Centre::Start),
            Action::OpenStarterExample => self.leave_then(ctx, Leaving::Example),
            Action::OpenEmcExample => self.leave_then(ctx, Leaving::EmcExample),
            Action::OpenMccExample => self.leave_then(ctx, Leaving::MccExample),
            Action::OpenCraneExample => self.leave_then(ctx, Leaving::CraneExample),
            Action::OpenCraneSimExample => self.leave_then(ctx, Leaving::CraneSimExample),
            Action::OpenPlcExample => self.leave_then(ctx, Leaving::PlcExample),
            Action::OpenPumpExample => self.leave_then(ctx, Leaving::PumpExample),
            Action::OpenDoorExample => self.leave_then(ctx, Leaving::DoorExample),
            Action::OpenConveyorExample => self.leave_then(ctx, Leaving::ConveyorExample),
            Action::OpenFillingExample => self.leave_then(ctx, Leaving::FillingExample),
            Action::NewCraneProject => self.leave_then(ctx, Leaving::CraneTemplate),
            Action::NewPumpProject => self.leave_then(ctx, Leaving::PumpTemplate),
            Action::NewMccProject => self.leave_then(ctx, Leaving::MccTemplate),
            Action::TryFastKeys => self.leave_then(ctx, Leaving::Practice),
            Action::ShowWalkthrough => self.show_walkthrough(),
            Action::Learn => self.learn_run_command("help.learn", None),
            Action::SaveProject => {
                self.save();
            }
            Action::SaveProjectAs => {
                self.save_as();
            }
            Action::CloseProject => self.leave_then(ctx, Leaving::Close),
            Action::Quit => self.leave_then(ctx, Leaving::Quit),
            Action::Undo => self.undo_redo(false),
            Action::Redo => self.undo_redo(true),
            Action::ZoomToFit if self.workspace() == workspace::Workspace::View3d => {
                self.view3d.pending = Some(view3d::Pending::Fit);
            }
            Action::ZoomToFit => self.canvas.zoom_to_fit(),
            Action::ShowSchematic => self.switch_workspace(workspace::Workspace::Schematic),
            Action::ShowCabinet => {
                // Asking for the Cabinet again from its table face (Ctrl+2,
                // the Cabinet tab) goes back to the plate drawing.
                if self.workspace() == workspace::Workspace::Cabinet {
                    self.cabinet.table = false;
                }
                self.switch_workspace(workspace::Workspace::Cabinet);
            }
            Action::SizeEnclosure => {
                self.switch_workspace(workspace::Workspace::Cabinet);
                self.sizing.panel_open = true;
            }
            Action::EnclosureList => {
                self.switch_workspace(workspace::Workspace::Cabinet);
                self.sizing.editor_open = true;
            }
            Action::StandardsCheck => self.standards_open = true,
            Action::EmcCheck => self.emc.open = true,
            Action::Protection => self.protection.open = true,
            Action::MotorStart => self.open_motor_start(),
            Action::PinOutline => {
                let pinned = !self.outline_pinned();
                self.settings.outline_pinned = Some(pinned);
                self.outline_open = false;
            }
            Action::FocusMode => {
                self.focus_mode ^= true;
                self.outline_open = false;
            }
            Action::FullScreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            Action::CommandPalette => self.wb.field.open(novo_workflow::palette::Mode::All, None),
            Action::About => self.show_about = true,
        }
    }

    fn message(&mut self, level: Level, text: impl Into<String>) {
        self.raise(level, text.into(), None);
    }

    /// Takes the "Not placed: ..." notices of an earlier Place all off the
    /// screen: a new result says what is placed now, and the old line would
    /// stand next to it saying the opposite. They stay in the log.
    pub(super) fn dismiss_not_placed(&mut self) {
        for m in &mut self.messages {
            if m.text.starts_with("Not placed") {
                m.dismissed = true;
            }
        }
    }

    /// Takes every toast off the screen (they stay in the log). A dialog that
    /// opens calls this so an old error does not sit over it.
    pub(super) fn dismiss_toasts(&mut self) {
        for m in &mut self.messages {
            m.dismissed = true;
        }
    }

    /// Reports a file that was written: the toast names it and offers to
    /// open its folder.
    pub(super) fn message_file(&mut self, text: impl Into<String>, file: &Path) {
        self.raise(Level::Info, text.into(), Some(file.to_owned()));
    }

    /// Puts a message in the log only (no toast): a failed job shows as a flag.
    /// Returns the plain words it logged. Never touches another message.
    fn log_only(&mut self, level: Level, text: String) -> String {
        match level {
            Level::Info => log::info!("{text}"),
            Level::Warning => log::warn!("{text}"),
            Level::Error => log::error!("{text}"),
        }
        let text = error_words::plain(&text);
        self.messages.push(Message {
            level,
            text: text.clone(),
            at: Instant::now(),
            dismissed: true,
            count: 1,
            file: None,
            action: None,
        });
        if self.messages.len() > MESSAGE_HISTORY {
            let excess = self.messages.len() - MESSAGE_HISTORY;
            self.messages.drain(..excess);
        }
        text
    }

    /// An info toast with a button.
    pub(super) fn raise_action(&mut self, text: String, action: MessageAction) {
        self.raise_with(Level::Info, text, None, Some(action));
    }

    fn raise(&mut self, level: Level, text: String, file: Option<PathBuf>) {
        self.raise_with(level, text, file, None);
    }

    fn raise_with(
        &mut self,
        level: Level,
        text: String,
        file: Option<PathBuf>,
        action: Option<MessageAction>,
    ) {
        match level {
            Level::Info => log::info!("{text}"),
            Level::Warning => log::warn!("{text}"),
            Level::Error => log::error!("{text}"),
        }
        // The log keeps the raw error; the person gets plain words.
        let text = error_words::plain(&text);
        // The same message again (a failing export tried twice) renews the
        // one on screen instead of stacking a copy.
        if let Some(same) = self
            .messages
            .iter_mut()
            .rev()
            .find(|m| {
                !m.dismissed
                    && m.level == level
                    && m.text == text
                    && m.file == file
                    && m.action == action
            })
            .filter(|m| m.expiry().is_none_or(|e| m.at.elapsed() < e))
        {
            same.count += 1;
            same.at = Instant::now();
            return;
        }
        // Refusals in a row (three rejected files) show the newest one, not
        // a stack of red boxes; the older ones stay in the log.
        if level == Level::Error && file.is_none() && action.is_none() {
            for m in &mut self.messages {
                if m.level == Level::Error
                    && m.file.is_none()
                    && m.action.is_none()
                    && m.at.elapsed() < REFUSAL_BURST
                {
                    m.dismissed = true;
                }
            }
        }
        self.messages.push(Message {
            level,
            text,
            at: Instant::now(),
            dismissed: false,
            count: 1,
            file,
            action,
        });
        if self.messages.len() > MESSAGE_HISTORY {
            let excess = self.messages.len() - MESSAGE_HISTORY;
            self.messages.drain(..excess);
        }
    }

    // ------------------------------------------------------------------
    // Project lifecycle

    /// Does `next`, after asking "Save changes?" when it would drop unsaved
    /// work. A file the action needs is chosen first, so cancelling the file
    /// dialog never costs the open project its changes.
    fn leave_then(&mut self, ctx: &egui::Context, next: Leaving) {
        let next = match next {
            Leaving::Open => match self.pick_project("Open project") {
                Some(path) => Leaving::OpenPath(path),
                None => return,
            },
            Leaving::OpenReadOnly => match self.pick_project("Open project read-only") {
                Some(path) => Leaving::OpenReadOnlyPath(path),
                None => return,
            },
            Leaving::Recover => {
                match self.pick_project("Recover a damaged project: pick the damaged file") {
                    Some(path) => Leaving::RecoverPath(path),
                    None => return,
                }
            }
            other => other,
        };
        if self.leave_later(next.clone()) {
            return;
        }
        self.do_leave(ctx, next);
    }

    /// Whether `next` has to wait for "Save changes?": true when it would
    /// drop unsaved work, in which case it is remembered and done after the
    /// answer. False: go ahead now.
    fn leave_later(&mut self, next: Leaving) -> bool {
        if self.is_open() && self.is_dirty() {
            self.leaving = Some(next);
            true
        } else {
            false
        }
    }

    fn pick_project(&self, title: &str) -> Option<PathBuf> {
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title(title)
            .add_filter("KoperCAD project", &PROJECT_EXTENSIONS);
        if let Some(dir) = projects_dir().filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_file()
    }

    fn do_leave(&mut self, ctx: &egui::Context, next: Leaving) {
        match next {
            Leaving::New => self.new_project(),
            // Resolved to a path by `leave_then`.
            Leaving::Open | Leaving::OpenReadOnly | Leaving::Recover => {}
            Leaving::OpenReadOnlyPath(path) => self.open_path_as(&path, true),
            Leaving::RecoverPath(path) => self.recover_path(&path),
            Leaving::OpenPath(path) => self.open_path(&path),
            Leaving::Example => self.open_example(),
            Leaving::EmcExample => self.open_emc_example(),
            Leaving::MccExample => self.open_mcc_example(),
            Leaving::CraneExample => self.open_crane_example(),
            Leaving::CraneSimExample => self.open_crane_sim_example(),
            Leaving::PlcExample => self.open_plc_example(),
            Leaving::PumpExample => self.open_pump_example(),
            Leaving::DoorExample => self.open_door_example(),
            Leaving::ConveyorExample => self.open_conveyor_example(),
            Leaving::FillingExample => self.open_filling_example(),
            Leaving::CraneTemplate => self.open_crane_options(),
            Leaving::PumpTemplate => self.open_plant_options(template_plants::Plant::PumpStation),
            Leaving::MccTemplate => self.open_plant_options(template_plants::Plant::ControlCentre),
            Leaving::Practice => self.start_practice(),
            Leaving::Lesson(id) => self.start_lesson_now(&id),
            Leaving::Close => self.close_project(),
            Leaving::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// "Save changes?": asked before an action that would drop unsaved
    /// work. Save writes the file, then goes on; Don't save drops the
    /// changes (the recovery copy too), then goes on; Cancel stays.
    fn save_changes_dialog(&mut self, ctx: &egui::Context) {
        if self.leaving.is_none() {
            return;
        }
        let name = self.project_name().unwrap_or_else(|| "Untitled".into());
        let mut answer = None;
        panel::modal(ctx, "save_changes", "Save changes?", [400.0, 0.0], |ui| {
            ui.label(format!("\"{name}\" has changes that are not saved."));
            if self.project_path.is_some() {
                ui.label("The file on disk stays as it is until you save.");
            } else {
                ui.label("Nothing is saved yet.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Save").clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Don't save").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(None);
                }
            });
        });
        // No implicit answer on a backdrop click; Escape cancels.
        if answer.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(None);
        }
        if let Some(answer) = answer {
            self.answer_save_changes(ctx, answer);
        }
    }

    /// `Some(true)`: save, then go on. `Some(false)`: don't save, go on.
    /// `None`: cancel.
    fn answer_save_changes(&mut self, ctx: &egui::Context, answer: Option<bool>) {
        let Some(next) = self.leaving.take() else {
            return;
        };
        match answer {
            Some(true) => {
                // Not saved (a cancelled dialog or a failure): stay put.
                if self.save() {
                    self.do_leave(ctx, next);
                }
            }
            Some(false) => {
                self.backend.discard_unsaved();
                self.do_leave(ctx, next);
            }
            None => {}
        }
    }

    fn new_project(&mut self) {
        match self.backend.new_project("Untitled") {
            Ok(()) => {
                self.project_path = None;
                self.current_page = None;
                self.document_replaced();
                self.fix_current_page();
                self.offer_company_pin_names();
            }
            Err(e) => self.message(Level::Error, format!("Could not create a project: {e}")),
        }
    }

    fn open_path(&mut self, path: &Path) {
        self.open_path_as(path, false);
    }

    /// Back to the page and zoom a project was left at.
    fn restore_saved_view(&mut self, path: &Path) {
        let Some(saved) = self.settings.saved_view(path).cloned() else {
            return;
        };
        let page = self
            .backend
            .document()
            .and_then(|d| d.project().pages_in_order().get(saved.page).map(|p| p.id));
        if let Some(page) = page {
            self.current_page = Some(page);
        }
        self.canvas.restore_view(saved.view);
    }

    /// Notes where the open project is, for the next time it opens.
    fn remember_view(&mut self) {
        let (Some(path), Some(page), Some(view)) = (
            self.project_path.clone(),
            self.current_page,
            self.canvas.view_state(),
        ) else {
            return;
        };
        if !self.is_open() || self.workspace() != workspace::Workspace::Schematic {
            return;
        }
        let Some(index) = self.backend.document().and_then(|d| {
            d.project()
                .pages_in_order()
                .iter()
                .position(|p| p.id == page)
        }) else {
            return;
        };
        if !view.iter().all(|v| v.is_finite()) {
            return;
        }
        self.settings.remember_view(crate::settings::SavedView {
            path,
            page: index,
            view,
        });
    }

    /// Opens `path`; with `read_only` the project can be looked at but not
    /// changed or written (File > Open read-only).
    fn open_path_as(&mut self, path: &Path, read_only: bool) {
        let opened = if read_only {
            self.backend.open_read_only(path)
        } else {
            self.backend.open(path)
        };
        match opened {
            Ok(report) => {
                self.current_page = None;
                self.opening_file = true;
                self.document_replaced();
                self.opening_file = false;
                self.fix_current_page();
                if self.backend.is_untitled() {
                    self.project_path = None;
                } else {
                    self.project_path = Some(path.to_owned());
                    if !read_only {
                        self.settings.remember_recent(path);
                    }
                    self.restore_saved_view(path);
                    let how = if read_only { " read-only" } else { "" };
                    let legacy = path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case(novo_storage::LEGACY_PROJECT_EXTENSION)
                    });
                    let note = if legacy {
                        ". Older file format: Save As keeps a .kopercad copy"
                    } else {
                        ""
                    };
                    self.message(Level::Info, format!("Opened {}{how}{note}", path.display()));
                }
                if let Some(aside) = report.set_aside {
                    self.message(
                        Level::Warning,
                        format!(
                            "The unsaved work from the last session could not be read. It was kept as {}.",
                            aside.display()
                        ),
                    );
                }
            }
            // A write-protected file or folder opens for looking instead of
            // failing: the title and status bar say read-only and Save as
            // keeps changes in a copy.
            Err(BackendError::Storage(novo_storage::StorageError::ReadOnly(_))) if !read_only => {
                self.open_path_as(path, true);
                // Only when it really opened: a failed retry has already
                // said why, and must not be followed by a claim that it did.
                if self.project_path.as_deref() == Some(path) {
                    self.message(
                        Level::Warning,
                        format!(
                            "{} is write-protected, so it was opened read-only. Use Save as to keep changes in a copy.",
                            path.display()
                        ),
                    );
                }
            }
            // A damaged file is never edited in place. What can be read is
            // written to a recovered copy beside it, and the copy opens.
            Err(BackendError::Storage(novo_storage::StorageError::Corrupt { .. }))
                if !read_only =>
            {
                self.open_salvaged(path);
            }
            Err(e) => {
                if is_not_found(&e) {
                    self.settings.forget_recent(path);
                }
                self.message(Level::Error, describe_error("open", path, &e));
            }
        }
    }

    /// The Recover command: a file that reads fine opens as itself (nothing is
    /// written, nothing is called damaged); only a file that fails as corrupt
    /// goes to salvage. Other failures (not found, locked) report as in Open.
    fn recover_path(&mut self, path: &Path) {
        match novo_storage::ProjectFile::read(path) {
            Err(novo_storage::StorageError::Corrupt { .. }) => self.open_salvaged(path),
            Err(_) => self.open_path(path),
            Ok(_) => {
                self.open_path(path);
                if self.project_path.as_deref() == Some(path) {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    self.message(
                        Level::Info,
                        format!(
                            "{name} is not damaged, so it was opened as it is. No copy was written."
                        ),
                    );
                }
            }
        }
    }

    /// Opens the damaged project at `path` as a recovered copy, and says
    /// plainly what was and was not read back. The damaged file is only read.
    fn open_salvaged(&mut self, path: &Path) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match novo_storage::salvage(path) {
            Ok(salvaged) if salvaged.recovered > 0 => {
                let copy = salvaged.copy.clone();
                self.open_path_as(&copy, false);
                if self.project_path.as_deref() == Some(copy.as_path()) {
                    // Until the person says they checked it, no green
                    // "No issues": the checks only see what survived.
                    self.wb.recovered = Some(salvaged.report_lines());
                    self.raise(
                        Level::Warning,
                        format!(
                            "{name} is damaged. {}. In the copy: {}. This is a recovered copy, written beside the original as {}; {name} itself was not changed. Check every page. Ctrl+K, \"Recover a damaged project\" does the same for any file.",
                            salvaged.summary(),
                            salvaged.kept_text(),
                            copy.file_name().map_or_else(
                                || copy.display().to_string(),
                                |n| n.to_string_lossy().into_owned()
                            )
                        ),
                        Some(copy),
                    );
                }
            }
            Ok(salvaged) => {
                let _ = std::fs::remove_file(&salvaged.copy);
                self.message(
                    Level::Error,
                    format!("{name} is damaged and nothing could be read back from it. The file was not changed."),
                );
            }
            Err(e) => self.message(
                Level::Error,
                format!(
                    "{name} is damaged and could not be recovered: {e}. The file was not changed."
                ),
            ),
        }
    }

    /// Offers back an unsaved new project from a session that crashed.
    /// Returns true when it opened one.
    fn restore_untitled(&mut self) -> bool {
        match self.backend.restore_untitled() {
            Ok(true) => {
                self.project_path = None;
                self.current_page = None;
                self.document_replaced();
                self.fix_current_page();
                true
            }
            Ok(false) => false,
            Err(e) => {
                self.message(
                    Level::Warning,
                    format!("Could not check for unsaved work from the last session: {e}"),
                );
                false
            }
        }
    }

    /// Start-up: the file named on the command line, else unsaved work a
    /// crash left behind, else the last project, where it was left. There
    /// is no start screen.
    fn start(&mut self) {
        if let Some(path) = self.open_on_start.take() {
            // Unsaved new projects from a crash go to the Unsaved list.
            self.backend.shelve_untitled();
            self.open_path(&path);
        } else if !self.restore_untitled()
            && let Some(last) = self.settings.last_open.clone()
            && last.is_file()
        {
            self.open_path(&last);
        }
        self.restore_workspace_at_start();
    }

    /// Runs a model command on the open project the way the editor does:
    /// the canvas updates and the change reaches storage. For scripts and
    /// tests that drive the whole window. `None` when no project is open.
    pub fn execute(&mut self, command: Command) -> Option<Result<Outcome, ModelError>> {
        let doc = self.backend.document_mut()?;
        let outcome = match doc.execute(command) {
            Ok(outcome) => outcome,
            Err(e) => return Some(Err(e)),
        };
        self.canvas.document_changed(doc, &outcome.changes);
        self.backend.record(&outcome.changes);
        self.reports_heard(&outcome.changes);
        self.fix_current_page();
        Some(Ok(outcome))
    }

    /// The open project, if any.
    pub fn document(&self) -> Option<&novo_core::Document> {
        self.backend.document()
    }

    /// The page on the canvas.
    pub fn current_page(&self) -> Option<PageId> {
        self.current_page
    }

    /// A different project was opened, created or closed: nothing cached
    /// for the old one carries over.
    fn document_replaced(&mut self) {
        // A failed job belongs to the project it failed in: Retry must not run
        // for another one.
        self.forget_jobs();
        self.raise_keymap_flag();
        self.drop_commissioning_flags();
        self.learn_project_changed();
        self.canvas.document_replaced();
        self.wb.reports = Default::default();
        // Row counts are keyed by revision, which two projects can share.
        self.reports_view.forget_counts();
        // The openings of the Heat panel belong to the project's enclosure.
        self.cabinet.heat.settings.load(Vec::new(), None);
        self.cabinet.heat.settings.stored = None;
        // A what-if answer is for the cabinet it was run on: its Apply would move
        // the devices of another file, and a run in flight would land there.
        self.cabinet.heat.whatif.close();
        // The same for the vent and fan sweep: its answer is for the old cabinet.
        self.cabinet.heat.advice.close();
        // And for the heat result itself: it would be drawn over the new plate.
        self.cabinet.heat.forget_results();
        // What the new project's file kept of its last heat result.
        self.load_heat_summary();
        // The live view, an open drawer and a preview belong to the project
        // they were opened on; a lesson (or any project) starts clean.
        self.wb.live = Default::default();
        // The build order belongs to the cabinet it was opened on.
        self.view3d.controls.assembly = None;
        self.view3d.controls.wire_it = None;
        self.view3d.wire_it = Default::default();
        // Turns of maker models belong to the project they were made in.
        self.view3d.models.forget_turns();
        // Classes cached for the old project (keyed by a revision two projects
        // can share) and a focused class do not carry over; the overlay's on/off does.
        self.wb.emc_sch.forget();
        // The last work cards print is of the old project (an unsaved one has no
        // file to tell it apart): a new project starts with none.
        self.wb.workpack_print = None;
        self.wb.workpack_stale = None;
        // A new project is not a fix: the issue count starts over.
        self.wb.last_issue_total = None;
        self.wb.problems = None;
        self.wb.drawer = None;
        self.wb.renumber = None;
        self.wb.recovered = None;
        self.wb.field.close();
        self.wb.commissioning = None;
        // The notes belong to the project they are kept in.
        self.wb.notes = Default::default();
        self.wb.sheet = 0;
        // Build mode takes the whole canvas and the output windows show the old
        // project's numbers: none may sit over the new project (or a lesson card).
        self.wb.build = None;
        self.wb.bench = None;
        self.wb.autopilot = None;
        self.wb.handover_ask = None;
        self.wb.print_preview = None;
        self.wb.calculations = None;
        self.wb.electrical = None;
        self.wb.safety = None;
        self.protection.open = false;
        self.standards_open = false;
        self.emc = emc::EmcState::default();
        self.cabinet.result = None;
        // Ticked devices are ids of the old project: a new one starts with none.
        self.wb.devices_checked.clear();
        // Opening a file shows it as it was saved: pages the file lacks are
        // not added behind the person's back (that made a just-saved project
        // open as "Unsaved changes" with more pages than it was saved with).
        // New projects and the other starts still get them.
        if !self.opening_file {
            self.add_generated_pages();
        }
        // A workspace the new project cannot show (nothing open, or 3D without a
        // plate) is not left on screen, greyed: the schematic is.
        if self.workspace_unavailable(self.workspace()).is_some() {
            self.switch_workspace(workspace::Workspace::Schematic);
        }
    }

    fn close_project(&mut self) {
        if let Err(e) = self.backend.close() {
            self.message(
                Level::Error,
                format!(
                    "Could not close the project: {e}. Your work is also kept in its recovery file."
                ),
            );
            return;
        }
        self.project_path = None;
        self.current_page = None;
        self.document_replaced();
    }

    /// Gives the backend its chance to autosave, and wakes the app up in
    /// time for the next one even when nothing else repaints.
    fn tick(&mut self, ctx: &egui::Context) {
        self.keep_heat_summary();
        let now = Instant::now();
        if let Some(depth) = self.backend.document().map(|d| d.undo_depth()) {
            self.view3d.models.observe(depth);
        }
        if let Some(since) = self.ol.rows_cache.as_ref().and_then(|c| c.stale_since) {
            // Edits paused: bring the contents rows up to date.
            match outline::ROWS_SETTLE.checked_sub(since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => {
                    let _ = self.page_rows();
                    ctx.request_repaint();
                }
            }
        }
        if now < self.next_tick {
            ctx.request_repaint_after(self.next_tick - now);
            return;
        }
        let wait = match self.backend.tick() {
            Ok(next) => {
                if self.autosave_failing {
                    self.autosave_failing = false;
                    self.message(Level::Info, "Saving works again");
                }
                next
            }
            Err(e) => {
                if !self.autosave_failing {
                    self.autosave_failing = true;
                    self.message(
                        Level::Warning,
                        format!("Could not keep a recovery copy of your changes: {e}"),
                    );
                }
                Some(AUTOSAVE_RETRY)
            }
        };
        if let Some(wait) = wait {
            self.next_tick = now + wait;
            ctx.request_repaint_after(wait);
        }
    }

    /// Saves to the current file, asking for one if there is none.
    /// Returns true when the project ended up saved.
    fn save(&mut self) -> bool {
        if self.backend.is_read_only() {
            self.message(
                Level::Info,
                "This project is open read-only, so it is not saved. Use File > Save as to keep an editable copy.",
            );
            return false;
        }
        match self.project_path.clone() {
            Some(path) => self.save_to(&path),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) -> bool {
        let name = self.project_name().unwrap_or_else(|| "Untitled".into());
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Save project")
            .add_filter("KoperCAD project", &[PROJECT_EXTENSION])
            .set_file_name(project_file_name(&name));
        // A project's first save goes to Documents\KoperCAD (DESIGN.md §3,
        // §6); later "Save as" starts next to the current file.
        let folder = match &self.project_path {
            Some(path) => path.parent().map(Path::to_owned),
            None => projects_dir().filter(|dir| std::fs::create_dir_all(dir).is_ok()),
        };
        if let Some(folder) = folder {
            dialog = dialog.set_directory(folder);
        }
        match dialog.save_file() {
            Some(path) => self.name_and_save(&path),
            None => false,
        }
    }

    /// Naming a project sets its name and its file together (DESIGN.md §3):
    /// a project still called "Untitled", or named after its old file,
    /// takes the new file's name, then is saved there.
    fn name_and_save(&mut self, path: &Path) -> bool {
        let old_stem = self.project_path.as_deref().and_then(file_stem);
        if let (Some(stem), Some(doc)) = (file_stem(path), self.backend.document_mut()) {
            let current = doc.project().info().name.clone();
            if current != stem && (is_default_name(&current) || old_stem.as_ref() == Some(&current))
            {
                match doc.transact(format!("Name project {stem}"), |tx| {
                    tx.set_info(|info| info.name = stem.clone())
                }) {
                    Ok(((), changes)) => self.changed_outside_canvas(&changes),
                    Err(e) => self.message(Level::Error, format!("Could not name it: {e}")),
                }
            }
        }
        self.save_to(path)
    }

    fn save_to(&mut self, path: &Path) -> bool {
        match self.backend.save(path) {
            Ok(()) => {
                self.project_path = Some(path.to_owned());
                self.settings.remember_recent(path);
                // An earlier failed save is answered by this one.
                for m in &mut self.messages {
                    if m.level == Level::Error && m.text.starts_with("Could not save") {
                        m.dismissed = true;
                    }
                }
                self.message(Level::Info, format!("Saved {}", path.display()));
                true
            }
            Err(e) => {
                self.message(Level::Error, describe_error("save", path, &e));
                false
            }
        }
    }

    // ------------------------------------------------------------------
    // Frame

    /// Lays out one frame of the whole window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.started {
            self.started = true;
            self.start();
        }
        tips::publish_keys(&ctx, &self.wb.keymap);
        self.sync_appearance(&ctx);
        self.fix_current_page();
        self.tick(&ctx);
        self.settings.last_open = self.backend.file();
        self.remember_view();
        self.update_title(&ctx);

        let mut picked: Vec<Action> = Vec::new();
        self.escape_popups(&ctx);
        self.space_pan(&ctx);
        self.space_released(&ctx);
        self.track_pointer(&ctx);
        if !self.modal_open() {
            self.outline_keys(&ctx);
        }
        if !self.modal_open() {
            self.clipboard_events(&ctx);
        }
        let mut commands = if self.modal_open() {
            // The place key pressed again over its own wheel swaps it for
            // the part search; every other key waits for the wheel.
            if self.wheel_place_press(&ctx) {
                vec!["tool.place"]
            } else {
                Vec::new()
            }
        } else {
            self.key_commands(&ctx)
        };
        // The editor reads Delete only while the pointer is on the drawing; with
        // it on a tab or a panel the key would be dropped without a word.
        if self.workspace() == workspace::Workspace::Schematic
            && !self.modal_open()
            && self.wb.pointer_world.is_none()
            && !ctx.text_edit_focused()
            && self.wb.field.focus().is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
            && !self.selection().is_empty()
        {
            self.message(
                Level::Info,
                "Delete acts on the drawing: move the pointer over the page, or use Edit > Delete",
            );
        }
        // Shift+D swings the 3D door; elsewhere it is not a command.
        let in_3d = self.workspace() == workspace::Workspace::View3d;
        commands.retain(|id| {
            in_3d
                || !matches!(
                    *id,
                    "view.3d_door" | "view.3d_hide" | "view.3d_isolate" | "view.3d_show_all"
                )
        });
        if self.workspace() != workspace::Workspace::Schematic {
            // The schematic's keys must not edit the hidden page: rotate
            // and delete go to the Cabinet, the rest keep only the view,
            // file and undo actions.
            let cabinet = matches!(
                self.workspace(),
                workspace::Workspace::Cabinet | workspace::Workspace::View3d
            );
            for id in &commands {
                if cabinet
                    && matches!(
                        *id,
                        "edit.rotate"
                            | "edit.delete"
                            | "edit.select_all"
                            | "terminal.strip_up"
                            | "terminal.strip_down"
                    )
                {
                    self.cabinet.keys.push((*id).to_owned());
                } else if cabinet && *id == "edit.mirror" {
                    self.message(
                        Level::Info,
                        "Mirror does not apply on the plate: a device only turns a quarter (R).",
                    );
                }
            }
            commands.retain(|id| {
                Action::from_id(id).is_some()
                    || *id == "view.cabinet_table"
                    || matches!(
                        *id,
                        "view.terminals_drawer" | "view.cables_drawer" | "view.devices_drawer"
                    )
                    || *id == "cabinet.place-all"
                    || id.starts_with("cabinet.arrange_")
                    || *id == "cabinet.rails"
                    || *id == "cabinet.door"
                    || *id == "cabinet.surface"
                    || *id == "view.command_field_here"
                    || matches!(*id, "help.manual" | "help.context")
                    || *id == "view.3d"
                    || *id == "view.commissioning"
                    || id.starts_with("layout.")
                    || *id == "view.3d_door"
                    || id.starts_with("view.3d_align")
                    || id.starts_with("view.3d_spread")
                    || *id == "view.3d_wire_runs"
                    || *id == "view.emc"
                    || *id == "view.emc_nets"
                    || *id == "view.3d_duplicate"
                    || (*id == "edit.duplicate" && in_3d)
                    || *id == "view.3d_position"
                    || *id == "view.3d_place"
                    || *id == "view.3d_stats"
                    || *id == "view.3d_measure"
                    || *id == "view.3d_section"
                    || *id == "view.3d_hints"
                    || matches!(*id, "view.3d_hide" | "view.3d_isolate" | "view.3d_show_all")
                    || id.starts_with("heat.")
            });
        }

        self.window_width = ctx.content_rect().width();
        self.window_height = ctx.content_rect().height();
        self.sync_panels(&ctx);
        if panel_dock::take_changed(&ctx) {
            // The canvas got another size. The drawing stays where it is (the canvas keeps
            // its top-left fixed); a view that is still the opening fit follows the new size
            // by itself (`settle_fit`), so no fit is asked for here.
            // The 3D view refits too (it frames the cabinet in its own rectangle): the whole
            // cabinet, not the selection (a pick opens the Position panel, which docks).
            self.view3d.pending = Some(view3d::Pending::FitScene);
        }
        panel::splitters_reset(&ctx);
        self.follow_window(self.window_width, self.window_height);
        let pinned = self.outline_pinned() && !self.focus_mode;
        if pinned {
            self.outline_open = false;
        }

        self.breadcrumb_link = None;
        self.outline_toggle = None;
        egui::Panel::top("top_bar")
            .exact_size(TOP_BAR)
            .show(ui, |ui| self.top_bar(ui, &mut picked));
        self.status_bar(ui);
        let reports = self.workspace() == workspace::Workspace::Reports && self.is_open();
        // Pages docked as a pane of a strip is drawn below, with the strips; not
        // at the Commissioning tablet view, whose wide touch column stays a column.
        let pages_docked = pinned
            && self.is_open()
            && !reports
            && !self.commissioning_tablet()
            && panel_dock::pages_docked(&ctx).is_some();
        // The tool rail: the leftmost panel of the Schematic, Cabinet, 3D,
        // Reports and Commissioning workspaces.
        let rail_workspace = self.workspace();
        if !self.focus_mode
            && self.is_open()
            && matches!(
                rail_workspace,
                workspace::Workspace::Schematic
                    | workspace::Workspace::Cabinet
                    | workspace::Workspace::View3d
                    | workspace::Workspace::Reports
                    | workspace::Workspace::Commissioning
            )
        {
            match rail_workspace {
                workspace::Workspace::Schematic => self.schematic_rail_show(ui),
                workspace::Workspace::Cabinet => self.cabinet_rail_show(ui),
                workspace::Workspace::Reports => self.reports_rail_show(ui),
                workspace::Workspace::Commissioning => self.commissioning_rail_show(ui),
                _ => self.view3d_rail_show(ui),
            }
        } else {
            self.wb.rail_rect = None;
            // Dialogs open beside the rail only while there is one.
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_rail_right"), 0.0_f32));
            rail::close_flyout(&ctx);
        }
        let reports_docked = reports && panel_dock::reports_docked(&ctx).is_some();
        if reports_docked {
            // A pane of a strip, drawn below with the strips.
        } else if reports {
            let right = panel_dock::navigator_right(&ctx);
            let panel = if right {
                egui::Panel::right("reports_list_right")
            } else {
                egui::Panel::left("reports_list")
            };
            panel
                .default_size(OUTLINE_WIDTH)
                .size_range(OUTLINE_MIN_WIDTH..=OUTLINE_MAX_WIDTH)
                .resizable(true)
                .show(ui, |ui| self.reports_list(ui));
        } else if pinned && self.is_open() && !pages_docked {
            // The edge is dragged to the width the person wants; the Commissioning
            // tablet view keeps its wide touch column.
            // (The tablet column has an id of its own, so the width the person
            // dragged the desktop column to is not carried into it or back.)
            let tablet = self.commissioning_tablet();
            let panel = if tablet {
                egui::Panel::left("outline_tablet")
                    .exact_size(self.outline_width())
                    .resizable(false)
            } else {
                let base = if panel_dock::navigator_right(&ctx) {
                    egui::Panel::right("outline_right")
                } else {
                    egui::Panel::left("outline")
                };
                base.default_size(OUTLINE_WIDTH)
                    .size_range(OUTLINE_MIN_WIDTH..=OUTLINE_MAX_WIDTH)
                    .resizable(true)
            };
            let shown = panel.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.outline(ui, &mut picked)
            });
            if !tablet {
                self.wb.outline_shown = Some(shown.response.rect.width().round());
            }
        }
        self.sync_commissioning_workspace();
        self.drawer(ui);
        // Panels the person docked at an edge of the canvas take their strip here, so
        // the canvas is what is left.
        // Command windows dock at the right edge when they open (the unit
        // tests of single windows look at floating ones and leave this off).
        #[cfg(not(test))]
        panel_dock::set_dialogs_dock_by_default(ui.ctx(), true);
        panel_dock::spacers(ui);
        if pages_docked && let Some(slot) = panel_dock::pages_docked(&ctx) {
            let shown = panel_dock::show_docked(
                &ctx,
                egui::Id::new("pages_pane"),
                panel_dock::PAGES,
                self.outline_mode.label(),
                slot,
                panel_dock::PaneOptions {
                    closable: false,
                    float_tip: "Back to the Pages column",
                    scrolls: false,
                },
                |ui| self.outline(ui, &mut picked),
            );
            if let Some(shown) = shown {
                self.wb.outline_shown = Some(shown.response.rect.width().round());
            }
        }
        if reports_docked && let Some(slot) = panel_dock::reports_docked(&ctx) {
            panel_dock::show_docked(
                &ctx,
                egui::Id::new("reports_pane"),
                panel_dock::REPORTS,
                "Reports",
                slot,
                panel_dock::PaneOptions {
                    closable: false,
                    float_tip: "Back to the Reports column",
                    scrolls: true,
                },
                |ui| self.reports_list(ui),
            );
        }
        // The canvases paint their own ground; the Reports tables and the
        // Cabinet toolbar sit on the theme's surfaces, not on the bare window.
        let pal = novo_theme::Palette::of_ctx(&ctx);
        let ground = if reports {
            Some(pal.sunken)
        } else if self.is_open() && self.workspace() == workspace::Workspace::Cabinet {
            Some(pal.panel)
        } else {
            None
        };
        let central = match ground {
            Some(fill) => egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(fill)),
            None => egui::CentralPanel::no_frame(),
        };
        let canvas_rect = central
            .show(ui, |ui| {
                if self.is_open() && self.workspace() == workspace::Workspace::Cabinet {
                    self.cabinet_show(ui);
                } else if self.is_open() && self.workspace() == workspace::Workspace::View3d {
                    self.view3d_show(ui);
                    for a in cabinet_bar::take_noted(ui.ctx()) {
                        self.anchor_clicked(a.id, a.rect, a.label, a.clicked);
                    }
                } else if reports {
                    self.reports_central(ui);
                } else if self.is_open() {
                    self.update_marks();
                    self.update_sheet();
                    self.update_underlay();
                    let open = self
                        .current_page
                        .and_then(|page| OpenPage::new(&mut *self.backend, page));
                    self.canvas.show(ui, open);
                    self.after_canvas();
                    self.after_canvas_frame();
                    self.flag_click();
                    self.wb.canvas_area = Some((ui.layer_id(), ui.min_rect()));
                    self.flag_corner(ui.ctx());
                } else {
                    self.start_screen(ui, &mut picked);
                }
            })
            .response
            .rect;

        self.expire_refusal(&ctx);
        self.flag_popover(&ctx);
        if !self.focus_mode && !pinned && !reports && self.is_open() {
            self.outline_flyout(&ctx, canvas_rect, &mut picked);
            self.wb.outline_asked = false;
        } else {
            self.wb.outline_asked = false;
            // No flyout this frame (pinned, Reports, focus mode): the width
            // stored by an earlier frame must not keep panels pushed aside.
            panel::reserve_left(&ctx, 0.0);
        }
        // A dialog opens beside the pinned Issues list, not over it.
        let issues_dock =
            pinned && !reports && self.is_open() && self.outline_mode == OutlineMode::Issues;
        panel::reserve_dock(
            &ctx,
            if issues_dock {
                self.outline_width() + 8.0
            } else {
                0.0
            },
        );
        if !self.focus_mode && self.workspace() == workspace::Workspace::Schematic {
            self.hud(&ctx, canvas_rect);
            self.sync_wiring_mode();
            self.sync_connect_mode();
            self.sync_menu_keys();
            self.sync_catalog();
            self.empty_sheet_ghost(&ctx, canvas_rect);
            self.inspector(&ctx, canvas_rect);
            self.live_view(&ctx, canvas_rect);
            self.emc_schematic(&ctx, canvas_rect);
            self.plc_window(&ctx);
            self.tour_watch(&ctx);
            self.walkthrough_card(&ctx, canvas_rect);
            self.changes_card(&ctx, canvas_rect);
            self.notes_panel(&ctx, canvas_rect);
        }
        self.learn_watch(&ctx);
        self.learn_step(&ctx);
        self.learn_overlay(&ctx, canvas_rect);
        self.build_mode(&ctx, canvas_rect);
        self.toasts(&ctx, canvas_rect);

        self.occurrences_popup(&ctx, canvas_rect);
        self.command_field(&ctx, canvas_rect);
        self.recovery_dialog(&ctx);
        self.save_changes_dialog(&ctx);
        self.crash_dialog(&ctx);
        self.about_dialog(&ctx);
        self.standards_window(&ctx);
        self.emc_window(&ctx);
        self.emc_whatif_sync(&ctx);
        self.learn_window(&ctx);
        self.motor_start_window(&ctx);
        self.renumber_dialog(&ctx);
        self.plc_card_dialog(&ctx);
        self.plc_overview_window(&ctx);
        self.eplan_parts_dialog(&ctx);
        self.parts_table_dialog(&ctx);
        self.eplan_export_dialog(&ctx);
        self.plc_import_dialog(&ctx);
        self.plc_list_dialog(&ctx);
        self.preferences_dialog(&ctx);
        self.shortcuts_window(&ctx);
        self.icon_gallery_window(&ctx);
        self.whats_new_window(&ctx);
        self.numbers_window(&ctx);
        self.background_panel(&ctx);
        self.assistant_window(&ctx);
        self.bench_window(&ctx);
        self.autopilot_window(&ctx);
        self.pdf_options_window(&ctx);
        self.print_preview_window(&ctx);
        self.designer_window(&ctx);
        self.parts_window(&ctx);
        self.parts_bulk_dialog(&ctx);
        self.dxf_report_dialog(&ctx);
        self.auto_assign_dialog(&ctx);
        self.pin_offer_dialog(&ctx);
        self.company_pin_offer_dialog(&ctx);
        self.describe_recipes_dialog(&ctx);
        self.project_settings_dialog(&ctx);
        self.crane_options_dialog(&ctx);
        self.centre_window(&ctx);
        self.plant_options_dialog(&ctx);
        self.project_rules_dialog(&ctx);
        self.device_renumber_dialog(&ctx);
        self.selection_sheet_window(&ctx);
        self.macro_browser_window(&ctx);
        self.macro_save_dialog(&ctx);
        self.macro_place_window(&ctx);
        self.macro_editor_window(&ctx);
        self.custom_device_window(&ctx);
        self.device_table_window(&ctx);
        self.options_window(&ctx);
        self.generate_window(&ctx);
        self.place_list_window(&ctx);
        self.issue_revision_dialog(&ctx);
        self.restore_ask_dialog(&ctx);
        self.handover_ask_dialog(&ctx);
        self.compare_window(&ctx);
        self.aml_import_dialog(&ctx);
        self.eplan_import_dialog(&ctx);
        self.eplan_guide_dialog(&ctx);
        self.controller_import_dialog(&ctx);
        self.addons_windows(&ctx);
        self.poll_dwg(&ctx);
        self.protection_window(&ctx);
        self.faults_window(&ctx);
        self.hoist_window(&ctx);
        self.hoist_3d_window(&ctx);
        self.crane_model_parts_window(&ctx);
        self.drive_run_window(&ctx);
        self.winch_scenarios_window(&ctx);
        self.motor_freq_window(&ctx);
        self.add_fault_window(&ctx);
        self.calculations_window(&ctx);
        self.electrical_window(&ctx);
        self.safety_window(&ctx);
        self.languages_window(&ctx);
        self.numbering_window(&ctx);
        self.number_prompt_window(&ctx);
        self.net_trace_window(&ctx);
        self.terminal_edit_windows(&ctx);
        self.page_form_dialog(&ctx);
        self.sheet_import_dialog(&ctx);
        self.outline_dialogs(&ctx);
        let asked = std::mem::take(&mut self.cabinet.heat.app_commands);
        self.wb.queued.extend(asked);
        for id in std::mem::take(&mut self.wb.queued) {
            self.run_command(&ctx, id, None);
        }
        if let Some(place) = self.wb.deferred_jump.take() {
            self.jump(place, true);
        }
        self.place_hold_tick(&ctx);
        self.place_wheel(&ctx);

        for action in picked {
            self.run(&ctx, action);
        }
        for command in commands {
            self.run_key_command(&ctx, command);
        }
        self.enforce_read_only();
        self.learn_end_frame();
    }

    /// A project opened read-only is never changed. Every edit path goes
    /// through the document, so whatever got through this frame (a canvas
    /// gesture, an outline rename, a menu command) is undone at once, and
    /// the user is told once how to get an editable copy. Nothing is
    /// recorded, so nothing reaches the file.
    fn enforce_read_only(&mut self) {
        if !self.backend.is_read_only() {
            return;
        }
        let mut undone = false;
        for _ in 0..10_000 {
            if !self.backend.document().is_some_and(|d| d.can_undo()) {
                break;
            }
            self.undo_redo(false);
            undone = true;
        }
        if undone {
            self.message(
                Level::Info,
                "This project is open read-only, so the change was taken back. Use File > Save as to keep an editable copy.",
            );
        }
    }

    /// Follows up on what the canvas did this frame: its edits reach the
    /// other views, and a page it asked for is opened.
    fn after_canvas(&mut self) {
        let changes = self.canvas.take_changes();

        if self.backend.is_read_only() {
            self.enforce_read_only();
        } else if !changes.is_empty() && self.commissioning_locks_edits() {
            // Commissioning mode checks the drawing against the machine; a
            // stray touch must not move a wire. One undo takes it back.
            self.undo_redo(false);
            self.message(
                Level::Info,
                "Commissioning is read-only. Close it (Ctrl+K, Commissioning) to edit.",
            );
        } else if !changes.is_empty() {
            self.reports_heard(&changes);
            self.mark_earthed_terminals(&changes);
            self.sync_plc_address_texts(&changes);
            self.fix_current_page();
        }
        if let Some(page) = self.canvas.take_page_request() {
            self.show_page(page);
        }
        self.after_paste_click();
        let asked = self.canvas.take_commands();
        self.wb.queued.extend(asked);
        self.follow_note_jump();
        if let Some(said) = self
            .canvas
            .schematic()
            .and_then(|v| v.editor.take_dropped_note())
        {
            self.message(Level::Info, said);
        }
        let cable = self
            .canvas
            .schematic()
            .and_then(|v| v.editor.take_cable_request());
        if let Some(wires) = cable {
            self.make_cable(&wires);
        }
    }

    /// A wire drawn to ground or a PE potential earths the terminals on
    /// its net (DESIGN.md §4, PE terminals). Runs only when a wire was
    /// added or reconnected, never on every edit, and joins the edit's undo
    /// step; a terminal toggled by hand is left alone.
    fn mark_earthed_terminals(&mut self, changes: &novo_core::ChangeSet) {
        if !changes
            .added
            .iter()
            .chain(&changes.modified)
            .any(|id| matches!(id, novo_core::AnyId::Wire(_)))
        {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let netlist = novo_core::Netlist::build(doc.project());
        if novo_terminals::earthed_terminals(doc.project(), &netlist).is_empty() {
            return;
        }
        if let Ok((_, extra)) = doc.amend_last("Mark PE terminals", novo_terminals::mark_earthed) {
            self.changed_outside_canvas(&extra);
        }
    }

    fn modal_open(&self) -> bool {
        self.wb.wheel.is_some() || self.modal_open_but_wheel()
    }

    fn modal_open_but_wheel(&self) -> bool {
        self.show_about
            || self.show_whats_new
            || self.show_numbers
            || self.wb.renumber.is_some()
            || self.wb.page_form.is_some()
            || self.wb.sheet_import.is_some()
            || self.wb.plc_list.is_some()
            || self.ol.dialog_open()
            || self.backend.recovery_offer().is_some()
            || self.leaving.is_some()
            || self.crash_report.is_some()
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.project_name() {
            Some(name) => {
                let ro = if self.backend.is_read_only() {
                    " (read-only)"
                } else {
                    ""
                };
                format!("{name}{ro}{} - {APP_NAME}", self.standard_suffix())
            }
            None => APP_NAME.to_owned(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    // ------------------------------------------------------------------
    // Workbench chrome

    /// Whether the outline takes space beside the canvas: the user's
    /// choice, otherwise only on wide windows.
    fn outline_pinned(&self) -> bool {
        if self.commissioning_pins_panel() {
            return true;
        }
        self.settings
            .outline_pinned
            .unwrap_or(self.window_width >= PIN_OUTLINE_FROM)
    }

    /// The outline's width: wider in the Commissioning workspace at a tablet
    /// window, where the touch targets need the room.
    fn outline_width(&self) -> f32 {
        if self.commissioning_tablet() {
            commissioning::TABLET_PANEL_WIDTH
        } else {
            // What the pinned column was dragged to, else the usual width.
            self.wb.outline_shown.unwrap_or(OUTLINE_WIDTH)
        }
    }

    /// Shows `page` on the canvas.
    fn show_page(&mut self, page: PageId) {
        if self.current_page != Some(page) {
            self.wb.sheet = 0;
        }
        self.current_page = Some(page);
        if self.wb.pending.is_some_and(|p| p.page != page) {
            self.wb.pending = None;
        }
        // A page is a schematic page: picking one leaves the Cabinet, the
        // Reports and the 3D view. Commissioning is the schematic page, so
        // a jump inside it stays there.
        if self.workspace() != workspace::Workspace::Commissioning {
            self.switch_workspace(workspace::Workspace::Schematic);
        }
    }

    /// Shows sheet `sheet` of a generated page (0 for any other page).
    pub(crate) fn show_sheet(&mut self, page: PageId, sheet: usize) {
        self.show_page(page);
        self.wb.sheet = sheet;
    }

    /// Autosave state for the top bar.
    fn saved_state(&self) -> &'static str {
        if !self.is_open() {
            ""
        } else if self.backend.is_read_only() {
            "Read-only"
        } else if self.project_path.is_none() {
            "Not saved yet"
        } else if self.is_dirty() {
            "Unsaved changes"
        } else if self.wb.recovered.is_some() {
            // Saved, yes, but the file is a rebuilt copy: not the same claim.
            "Saved (recovered copy)"
        } else {
            "Saved"
        }
    }

    /// Mark (project menu), Schematic | Cabinet, breadcrumb, then "Search
    /// or run" and the saved state on the right.
    fn top_bar(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        let fit = menu_bar::TopBarFit::at(self.bar_width());
        let focus = self.menu_key_pressed(ui.ctx());
        // The Help button asks for the menu at the Help area.
        let help_asked = match self.wb.app_menu.open_at.take() {
            Some(area) => {
                self.wb.app_menu.area = area;
                true
            }
            None => false,
        };
        ui.horizontal_centered(|ui| {
            // F10 opens the app menu; with the menu words in the bar it moves the
            // focus to them instead.
            if self.menu_names_shown() {
                self.mark(ui, false);
                self.menu_bar(ui, focus);
            } else {
                self.mark(ui, focus || help_asked);
            }
            ui.separator();
            // Undo and redo leave the dock for the bar; where the menu words need the
            // room (a window narrower than 1250) the dock keeps them.
            if self.bar_width() >= 1250.0 {
                self.undo_redo_buttons(ui, picked);
                ui.separator();
            }
            if let Some(workspace) = self.workspace_switcher(ui, fit.segment_names) {
                self.wb.queued.push(workspace.command());
            }
            ui.separator();
            self.outline_toggle_button(ui);
            // The breadcrumb gets what the right side left free last frame
            // and cuts its text to it, so a long page name or a row of
            // badges never pushes it under the Search button.
            let room =
                (ui.available_width() - self.top_bar_right - ui.spacing().item_spacing.x - 10.0)
                    .max(0.0);
            let breadcrumb =
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(room, ui.available_height()));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(breadcrumb)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    self.breadcrumb(ui, fit.name_chars);
                },
            );
            let left_end = ui.min_rect().right();

            let right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.status_bar_shown() {
                    ui.weak(self.saved_state());
                }
                self.issue_pill(ui);
                self.job_pill(ui);
                self.help_button(ui);
                if fit.whats_new_pill {
                    self.whats_new_pill(ui);
                }
                let shortcut = Action::CommandPalette
                    .shortcut()
                    .map(|s| ui.ctx().format_shortcut(&s))
                    .unwrap_or_default();
                let label = if fit.search.is_empty() && fit.whats_new_pill {
                    shortcut.clone()
                } else if fit.search.is_empty() {
                    // Too narrow for the key name: the magnifier, the key in
                    // the tooltip.
                    novo_theme::icons::action::FIND.to_owned()
                } else {
                    fit.search.to_owned()
                };
                let mut search =
                    egui::Button::new(label).min_size(egui::vec2(fit.search_width, 36.0));
                if !fit.search.is_empty() && fit.search_width > 0.0 {
                    search = search.shortcut_text(shortcut.clone());
                }
                let search = ui.add(search);
                let search = self.tip(
                    search,
                    "palette.button",
                    "Search or run",
                    "view.command_palette",
                );
                if search.clicked() {
                    picked.push(Action::CommandPalette);
                }
            });
            self.top_bar_gap = right.response.rect.left() - left_end;
            self.top_bar_right = right.response.rect.width();
        });
    }

    /// Whether the outline is a flyout this frame (the window is too narrow
    /// to pin it) that the top bar button opens.
    fn outline_flyout_available(&self) -> bool {
        self.is_open()
            && !self.focus_mode
            && !self.outline_pinned()
            && self.workspace() != workspace::Workspace::Reports
    }

    /// The button that opens the outline flyout: a named toggle in the top
    /// bar, left of the breadcrumb.
    fn outline_toggle_button(&mut self, ui: &mut egui::Ui) {
        if !self.outline_flyout_available() {
            return;
        }
        // Commissioning is the longest name and the panel names itself in
        // its header: the button is its icon, the name in the tooltip. So it
        // is on a window under 760 points (a 1366 screen at 200 %), where the
        // bar has no room for the word.
        let text = match self.outline_mode {
            OutlineMode::Commissioning => self.outline_mode.icon(),
            _ if self.bar_width() < menu_bar::ICON_ONLY_BELOW => self.outline_mode.icon(),
            mode => mode.label(),
        };
        let toggle = ui
            .add(egui::Button::selectable(self.outline_open, text))
            .on_hover_text(self.outline_mode.label());
        if toggle.clicked() {
            self.outline_open ^= true;
            // The keys stay with the drawing after the click.
            toggle.surrender_focus();
        }
        self.anchor_response("outline.toggle", &toggle, "Pages button");
        self.outline_toggle = Some(toggle);
    }

    /// project / page. A click on the page opens the outline.
    fn breadcrumb(&mut self, ui: &mut egui::Ui, name_chars: usize) {
        let Some(name) = self.project_name() else {
            ui.weak("No project open");
            return;
        };
        let shown = if name.chars().count() > name_chars {
            let cut: String = name.chars().take(name_chars.saturating_sub(1)).collect();
            format!("{cut}…")
        } else {
            name.clone()
        };
        ui.label(shown).on_hover_text(name);
        let page = self.current_page.and_then(|id| {
            let sheet = self.wb.sheet;
            let rows = self.page_rows();
            let mine = rows.iter().filter(|r| r.page == id);
            // The shown sheet, or the page's last when it has fewer now.
            mine.clone()
                .find(|r| r.sheet == sheet)
                .or_else(|| mine.clone().next_back())
                .cloned()
        });
        if let Some(PageRow { label, .. }) = page {
            ui.weak("/");
            let link = ui.add(egui::Button::new(egui::RichText::new(label).strong()).frame(false));
            if link.clicked() && !self.outline_pinned() {
                self.outline_open ^= true;
            }
            self.breadcrumb_link = Some(link);
            // Narrower than 1250 the menu words need the room; the page name still
            // opens the outline.
            if self.bar_width() >= 1250.0 {
                self.page_switcher_button(ui);
            }
        }
        // A background that hides the wiring must show it exists.
        let background = self
            .page_properties()
            .and_then(novo_interop::underlay::stored_name)
            .map(str::to_owned);
        if let Some(file) = background {
            let shown = self.background_shown();
            let text = if shown {
                format!("DXF background: {file}")
            } else {
                format!("DXF background hidden: {file}")
            };
            let tip = if shown {
                "Click to hide"
            } else {
                "Click to show"
            };
            if ui
                .add(egui::Button::new(egui::RichText::new(text).weak()).frame(false))
                .on_hover_text(tip)
                .clicked()
            {
                self.toggle_background();
            }
        }
    }

    /// The outline's content: mode tabs, then the pages or the issues.
    /// Picking a page or an issue closes the flyout.
    fn outline(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        // The current tab shows icon and name, the others only the icon (the
        // name is in the tooltip), so four tabs and the pin fit the 248 pt
        // column at every density.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for mode in [
                OutlineMode::Pages,
                OutlineMode::Issues,
                OutlineMode::Changes,
                OutlineMode::Commissioning,
            ] {
                let current = self.outline_mode == mode;
                let text = if current && mode == OutlineMode::Commissioning {
                    // The longest name: without its icon it still leaves room
                    // for the other three icons and the pin.
                    mode.label().to_owned()
                } else if current {
                    format!("{} {}", mode.icon(), mode.label())
                } else {
                    mode.icon().to_owned()
                };
                let font = egui::FontId::proportional(13.0);
                let color = if current {
                    crate::theme::ui_palette().text_primary
                } else {
                    crate::theme::ui_palette().text_secondary
                };
                let galley = ui.painter().layout_no_wrap(text, font, color);
                let size = egui::vec2((galley.size().x + 10.0).max(26.0), 26.0);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                let response = response.on_hover_text(mode.label());
                let color = if response.hovered() {
                    crate::theme::ui_palette().text_primary
                } else {
                    color
                };
                ui.painter().galley(
                    rect.center() - galley.size() / 2.0 - egui::vec2(0.0, 1.0),
                    galley,
                    color,
                );
                if current {
                    // Copper underline: the one mark of the open tab.
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 4.0, rect.bottom() - 2.0),
                            egui::pos2(rect.right() - 4.0, rect.bottom()),
                        ),
                        1,
                        crate::theme::ui_palette().accent,
                    );
                }
                if response.clicked() {
                    self.outline_mode = mode;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pinned = self.outline_pinned();
                let tip = if pinned {
                    "Unpin outline"
                } else {
                    "Pin outline"
                };
                if novo_theme::widgets::icon_toggle(ui, novo_theme::icons::action::PIN, pinned, tip)
                    .clicked()
                {
                    picked.push(Action::PinOutline);
                }
                if pinned && panel_dock::pages_docked(ui.ctx()).is_none() {
                    panel_dock::navigator_dock_button(ui, panel_dock::PAGES, "Pages");
                    panel_dock::navigator_side_button(ui);
                }
            });
        });
        ui.add_space(novo_theme::space::S);
        if self.outline_mode == OutlineMode::Issues {
            if self.issues_list(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_mode == OutlineMode::Commissioning {
            if self.commissioning_outline(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_mode != OutlineMode::Changes {
            self.wb.changes_closed = false;
        }
        if self.outline_mode == OutlineMode::Changes {
            if self.changes_outline(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_pages(ui) {
            self.outline_open = false;
        }
    }

    /// Adds the contents page of a panel, which lists the panel's pages and
    /// follows it when it is renamed.
    fn add_panel_contents(&mut self, panel: &DeviceTag) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        match pages::panel_contents_command(project, panel) {
            Ok(command) => {
                if let Some(Err(e)) = self.execute(command) {
                    self.message(
                        Level::Error,
                        format!("Could not add the contents page: {e}"),
                    );
                }
            }
            Err(e) => self.message(Level::Warning, e),
        }
    }

    /// Renames a page group or panel everywhere its name is used, as one
    /// undo step, and says what it touched.
    fn rename_level(&mut self, aspect: Aspect, from: &DeviceTag, text: &str) {
        let command = match pages::rename_level_command(aspect, from, text) {
            Ok(Some(command)) => command,
            Ok(None) => return,
            Err(e) => return self.message(Level::Warning, e),
        };
        let (used, merges) = self
            .backend
            .document()
            .map(|d| {
                let project = d.project();
                (
                    pages::level_users(project, aspect, from),
                    pages::merges_with_existing(project, aspect, from, text),
                )
            })
            .unwrap_or_default();
        let merged = match (merges, aspect) {
            (false, _) => "",
            (true, Aspect::Function) => " (merges with the existing page group)",
            (true, _) => " (merges with the existing panel)",
        };
        match self.execute(command) {
            Some(Ok(_)) => self.message(Level::Info, format!("Renamed {from}{merged}: {used}")),
            Some(Err(e)) => self.message(Level::Error, format!("Could not rename {from}: {e}")),
            None => {}
        }
    }

    /// Puts the pages of a group and panel in the given order, as one undo
    /// step.
    fn reorder_pages(&mut self, pages: Vec<PageId>) {
        if let Some(Err(e)) = self.execute(Command::ReorderPages { pages }) {
            self.message(Level::Error, format!("Could not reorder the pages: {e}"));
        }
    }

    /// Below the pinning width the outline floats over the canvas, opened
    /// from the "Pages" button in the top bar, so the drawing never moves and
    /// nothing sits on top of a workspace's toolbar.
    fn outline_flyout(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        picked: &mut Vec<Action>,
    ) {
        let Some(toggle) = self.outline_toggle.clone() else {
            panel::reserve_left(ctx, 0.0);
            return;
        };
        if !self.outline_open {
            panel::reserve_left(ctx, 0.0);
            return;
        }
        // A window of its own: the title bar drags it, the edges resize it,
        // and it stays where it was left (View > Reset panel layout). Until
        // it is moved it hangs from the canvas's left edge and the panels
        // that start there keep beside it.
        let height = (canvas.height() - 16.0).max(120.0);
        let area = panel::Panel::new(
            "outline_flyout",
            "Navigator",
            canvas,
            panel::Side::Left,
            OUTLINE_WIDTH,
        )
        .flyout()
        .own_scroll()
        .reach_bottom()
        .top(8.0)
        .height(height)
        .fixed_open()
        .show(ctx, |ui| self.outline(ui, picked));
        let Some(area) = area else {
            panel::reserve_left(ctx, 0.0);
            return;
        };
        let at_edge = !panel::is_moved(ctx, panel::id("outline_flyout"));
        panel::reserve_left(
            ctx,
            if at_edge {
                area.response.rect.right() - canvas.left() + 8.0
            } else {
                0.0
            },
        );
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // The "Pages" toggle and the breadcrumb's page link open and close
        // the flyout themselves; a click on either is not a click elsewhere.
        let opener = |r: &egui::Response| r.clicked() || r.hovered();
        // The issue pill opens it in Issues mode.
        let on_pill = ctx
            .pointer_interact_pos()
            .is_some_and(|p| self.wb.pill_rect.contains(p));
        // A menu opened from a row of the list (right-click) sits in a layer
        // of its own; choosing from it is not a click elsewhere.
        let on_popup = ctx.pointer_interact_pos().is_some_and(|p| {
            ctx.layer_id_at(p)
                .is_some_and(|l| l != area.response.layer_id && l.order >= egui::Order::Foreground)
        });
        let elsewhere = area.response.clicked_elsewhere()
            && !opener(&toggle)
            && !on_pill
            && !on_popup
            && !self.wb.outline_asked
            && !self.breadcrumb_link.as_ref().is_some_and(opener);
        if escape || elsewhere {
            self.outline_open = false;
        }
    }

    /// Cursor position and friends, faint, at the canvas's top right. On
    /// the drawing, the step hint is in the tool dock instead.
    fn hud(&self, ctx: &egui::Context, canvas: egui::Rect) {
        // The status bar carries these values when it is on.
        if self.status_bar_shown() {
            return;
        }
        let text = match self.canvas.schematic_ref() {
            Some(view) => view
                .editor
                .cursor()
                .map(|p| format!("X {:.1} mm  Y {:.1} mm", p.x, p.y)),
            None => self.canvas.status_text(),
        };
        let Some(text) = text else {
            return;
        };
        egui::Area::new(egui::Id::new("hud"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(canvas.right_top() + egui::vec2(-12.0, 10.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace().weak()).extend());
            });
    }

    /// The latest messages, bottom left over the canvas, above the tool dock
    /// where the two would meet. Info fades on its own; warnings and errors stay until clicked.
    fn toasts(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let now = Instant::now();
        let mut fade_in: Option<Duration> = None;
        let reduced = self.settings.reduce_motion;
        let mut easing = false;
        let shown: Vec<usize> = self
            .messages
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, m)| {
                if m.dismissed {
                    return false;
                }
                // The status bar shows plain info messages when it is on; a
                // written file always gets its toast, with the folder action.
                if m.level == Level::Info
                    && m.file.is_none()
                    && m.action.is_none()
                    && self.status_bar_shown()
                {
                    return false;
                }
                let life = m.expiry().unwrap_or(TOAST_INFO);
                let left = life.saturating_sub(now - m.at);
                if !left.is_zero() {
                    fade_in = Some(fade_in.map_or(left, |f| f.min(left)));
                }
                if !left.is_zero()
                    && !motion::toast_settled(now - m.at, m.expiry().map(|_| left), reduced)
                {
                    easing = true;
                }
                !left.is_zero()
            })
            .map(|(i, _)| i)
            .take(MAX_TOASTS)
            .collect();
        if let Some(wait) = fade_in {
            ctx.request_repaint_after(wait);
        }
        if easing {
            ctx.request_repaint();
        }
        if shown.is_empty() {
            return;
        }
        let mut dismiss = Vec::new();
        let mut open = None;
        let mut act = None;
        // Never wider than the canvas: a 683 point window has less room than
        // the usual 420.
        let width = 420.0_f32.min((canvas.width() - 24.0).max(160.0));
        let bottom = canvas.bottom() - 12.0;
        egui::Area::new(egui::Id::new("toasts"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(canvas.left() + 12.0, bottom))
            .show(ctx, |ui| {
                ui.set_max_width(width);
                for &i in shown.iter().rev() {
                    let m = &self.messages[i];
                    let color = match m.level {
                        Level::Info => ui.visuals().text_color(),
                        Level::Warning => ui.visuals().warn_fg_color,
                        Level::Error => ui.visuals().error_fg_color,
                    };
                    let alpha = motion::toast_alpha(
                        now - m.at,
                        m.expiry().map(|e| e.saturating_sub(now - m.at)),
                        reduced,
                    );
                    let frame = motion::toast_frame(ui.style(), alpha).show(ui, |ui| {
                        ui.set_opacity(alpha);
                        let shown_text = match &m.file {
                            Some(file) => elide_path(&m.text, file, 36),
                            None => m.text.clone(),
                        };
                        let text = if m.count > 1 {
                            format!("{shown_text} (x{})", m.count)
                        } else {
                            shown_text
                        };
                        ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
                        if let Some(file) = &m.file
                            && ui.button("Open folder").clicked()
                        {
                            open = file.parent().map(Path::to_owned);
                        }
                        if let Some(action) = m.action
                            && ui.button("Choose parts").clicked()
                        {
                            act = Some((i, action));
                        }
                    });
                    let response = frame.response.interact(egui::Sense::click());
                    // The frame sits over its button and takes the click: a toast
                    // with an action runs it, any other is dismissed.
                    if response.on_hover_text("Click to dismiss").clicked() {
                        match m.action {
                            Some(action) => act = Some((i, action)),
                            None => dismiss.push(i),
                        }
                    }
                }
            });
        for i in dismiss {
            self.messages[i].dismissed = true;
        }
        if let Some((i, action)) = act {
            self.messages[i].dismissed = true;
            match action {
                MessageAction::ChooseParts => self.start_parts_pass(),
            }
        }
        if let Some(dir) = open
            && let Err(e) = parts_bulk::open_folder(&dir)
        {
            self.message(Level::Error, format!("Could not open the folder: {e}"));
        }
    }

    // ------------------------------------------------------------------
    // Dialogs

    /// Asks whether to restore the unsaved work a crash left behind. The
    /// project as last saved stays shown until the user answers.
    fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(offer) = self.backend.recovery_offer() else {
            return;
        };
        let name = self.project_name().unwrap_or_default();
        let when = offer
            .autosaved_at
            .map(|t| format!(" from {}", ago(t)))
            .unwrap_or_default();
        let mut answer = None;
        panel::modal(
            ctx,
            "recovery",
            "Restore unsaved work?",
            [380.0, 0.0],
            |ui| {
                ui.label(format!(
                    "KoperCAD did not close cleanly last time. \"{name}\" has unsaved work{when}."
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Restore").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Discard").clicked() {
                        answer = Some(false);
                    }
                });
            },
        );
        // No implicit answer on Escape or a backdrop click: either choice
        // changes what is on disk, so it takes a deliberate click.
        if let Some(restore) = answer {
            self.resolve_recovery(restore);
        }
    }

    fn resolve_recovery(&mut self, restore: bool) {
        match self.backend.resolve_recovery(restore) {
            Ok(()) if restore => {
                self.document_replaced();
                self.fix_current_page();
                self.message(Level::Info, "Restored the unsaved work. Save to keep it.");
            }
            Ok(()) => {
                if !self.is_open() {
                    self.project_path = None;
                    self.current_page = None;
                    self.document_replaced();
                }
                self.message(Level::Info, "Discarded the unsaved work");
            }
            Err(e) => self.message(
                Level::Error,
                format!("Could not discard the unsaved work: {e}"),
            ),
        }
    }

    /// Moves a finished check from its thread into the dialog.
    fn poll_update_check(&mut self, ctx: &egui::Context) {
        if let UpdateCheck::Checking(rx) = &self.update_check {
            match rx.try_recv() {
                Ok(outcome) => self.update_check = UpdateCheck::Done(outcome),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update_check = UpdateCheck::Done(crate::update_check::Outcome::Failed(
                        "The check stopped unexpectedly".into(),
                    ));
                }
            }
        }
    }

    fn about_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open_log = false;
        let mut copy_info = false;
        let mut start_check = false;
        self.poll_update_check(ctx);
        let update_state = &self.update_check;
        let modal = panel::modal(ctx, "about", "About KoperCAD", [380.0, 0.0], |ui| {
            ui.vertical_centered(|ui| {
                novo_theme::brand::lockup(ui, 56.0);
                ui.add_space(novo_theme::space::L);
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.weak(format!("Model API v{}", novo_core::MODEL_VERSION));
                ui.weak(format!(
                    "Build {}, built {}",
                    crate::diag::BUILD_COMMIT,
                    crate::diag::BUILD_TIME
                ));
                if crate::is_portable() {
                    ui.weak(
                        "Portable: settings, logs and default-saved projects are in the data folder beside the program",
                    );
                }
                if crate::gpu::safe_graphics() {
                    ui.weak("Started with --safe-graphics (software renderer asked for)");
                }
                if let Some(gpu) = crate::diag::gpu() {
                    ui.weak(format!("Graphics: {gpu}"));
                }
                if let Some(avoided) = crate::startup::avoided_for_report() {
                    ui.weak(format!(
                        "Graphics adapters tried last (a start stopped while using them): {avoided}"
                    ));
                }
                ui.add_space(novo_theme::space::M);
                ui.label("Made by KoperVonk");
                ui.weak("Free software, MIT or Apache-2.0, at your choice");
                ui.weak("Works offline. Four things use the network, each only when you use it: Ask Claude, Send datasheet, Check for updates and the TraceParts lookup.");
                window_help::add(
                    ctx,
                    "Ask Claude: your question and the project data it needs go to Anthropic, with your own key.\n\nSend datasheet (in Ask Claude): the datasheet you pick goes to Anthropic.\n\nCheck for updates: asks GitHub for the release list, sends no project data.\n\nTraceParts lookup: needs your own TraceParts key; sends part numbers to api-gateway.traceparts.com.",
                );
                ui.add_space(novo_theme::space::M);
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.hyperlink_to("Release notes", ABOUT_RELEASES_URL);
                        ui.hyperlink_to("Third-party notices", ABOUT_NOTICES_URL);
                    });
                    cols[1].vertical_centered(|ui| {
                        ui.hyperlink_to("MIT licence", ABOUT_LICENCE_URL);
                        ui.hyperlink_to("Apache-2.0 licence", ABOUT_LICENCE_APACHE_URL);
                    });
                });
                ui.add_space(novo_theme::space::M);
                match update_state {
                    UpdateCheck::Checking(_) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Asking GitHub for the newest release");
                        });
                    }
                    other => {
                        start_check = ui
                            .button("Check for updates")
                            .on_hover_text(
                                "Asks GitHub for the release list, only when you press this. Looks for a newer stable version; release candidates are not checked. Nothing is downloaded or installed.",
                            )
                            .clicked();
                        match other {
                            UpdateCheck::Done(crate::update_check::Outcome::UpToDate) => {
                                ui.label("No newer stable version found");
                                ui.weak("Release candidates are not checked");
                            }
                            UpdateCheck::Done(crate::update_check::Outcome::Newer {
                                tag,
                                url,
                            }) => {
                                ui.label(format!("{tag} is available"));
                                ui.hyperlink_to("Open the download page", url);
                                ui.weak("Run the new installer over this copy; your projects stay as they are");
                            }
                            UpdateCheck::Done(crate::update_check::Outcome::Failed(why)) => {
                                ui.label(format!("Could not check: {why}"));
                            }
                            _ => {}
                        }
                    }
                }
                ui.add_space(novo_theme::space::M);
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        copy_info = ui
                            .button("Copy version info")
                            .on_hover_text(
                                "Version, build, system and graphics, to paste into a message",
                            )
                            .clicked();
                    });
                    cols[1].vertical_centered(|ui| {
                        open_log = ui.button("Open log folder").clicked();
                    });
                });
                ui.add_space(novo_theme::space::M);
                ui.button("Close").clicked()
            })
            .inner
        });
        if start_check {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::update_check::check());
            });
            self.update_check = UpdateCheck::Checking(rx);
        }
        if copy_info {
            self.copy_problem_report(ctx);
        }
        if open_log {
            self.open_log_folder();
        }
        if modal.inner || modal.should_close() {
            self.show_about = false;
        }
    }
}

/// The state of About > Check for updates.
enum UpdateCheck {
    Idle,
    Checking(std::sync::mpsc::Receiver<crate::update_check::Outcome>),
    Done(crate::update_check::Outcome),
}

const ABOUT_RELEASES_URL: &str = "https://github.com/Herepiggypiggypiggy/kopercad/releases";
const ABOUT_LICENCE_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/LICENSE-MIT";
const ABOUT_LICENCE_APACHE_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/LICENSE-APACHE";
const ABOUT_NOTICES_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/THIRD_PARTY_NOTICES.txt";

impl eframe::App for NovoApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::dialogs::remember_owner(&*frame);
        if crate::dialogs::take_native_dialog_ran() {
            let ctx = ui.ctx();
            ctx.request_repaint();
            for ms in [50, 150, 400] {
                ctx.request_repaint_after(std::time::Duration::from_millis(ms));
            }
        }
        crate::display::track(ui.ctx());
        self.wb.live.popup_at_start = egui::Popup::is_any_open(ui.ctx());
        // The window's close button asks like File > Quit does.
        let ctx = ui.ctx().clone();
        if !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
            && self.is_open()
            && self.is_dirty()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave_then(&ctx, Leaving::Quit);
        }
        motion::publish_reduce(ui.ctx(), self.settings.reduce_motion);
        self.show(ui);
        if crate::control::scene_wanted() {
            crate::control::publish_scene(self.scene_json());
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // The panels of the layout on screen are kept with the rest.
        self.store_layout();
        eframe::set_value(storage, Settings::STORAGE_KEY, &self.settings);
    }

    fn on_exit(&mut self) {
        // Only a process that died leaves a crash marker; a panic the program
        // survived (a failed solver run) is not offered as a crash.
        crate::diag::clear_pending_crash();
        // An answered close ("Don't save") deletes the recovery file; one
        // nobody answered (a shutdown) keeps it, so the next start offers
        // the work back.
        self.close_for_exit(&mut crate::dialogs::save_elsewhere_after_failure);
    }
}

impl NovoApp {
    /// Closes the project as the program exits. If the unsaved work cannot
    /// be kept in the recovery file (a full or vanished disk), the person is
    /// told and offered a Save as to somewhere else, until it is kept or
    /// they decline. `ask` shows the message and returns the file chosen.
    fn close_for_exit(&mut self, ask: &mut dyn FnMut(&str, &str) -> Option<PathBuf>) {
        let mut earlier: Option<String> = None;
        loop {
            let Err(e) = self.backend.close() else {
                return;
            };
            log::warn!("The project did not close cleanly: {e}");
            let name = self.project_name().unwrap_or_else(|| "Untitled".into());
            let reason = match &e {
                BackendError::NotWritten(inner) => inner.to_string(),
                other => other.to_string(),
            };
            let mut why = format!(
                "\"{name}\" has changes that are not saved, and KoperCAD could not keep them for the next start ({reason})."
            );
            if let Some(earlier) = &earlier {
                why = format!("{earlier}\n\n{why}");
            }
            let Some(path) = ask(&why, &project_file_name(&name)) else {
                return;
            };
            earlier = match self.backend.save(&path) {
                Ok(()) => None,
                Err(e) => {
                    log::warn!("Saving a copy to {} failed: {e}", path.display());
                    Some(format!("Saving to {} failed: {e}.", path.display()))
                }
            };
        }
    }
}

fn is_not_found(e: &BackendError) -> bool {
    matches!(
        e,
        BackendError::Storage(novo_storage::StorageError::Io(io))
            if io.kind() == std::io::ErrorKind::NotFound
    )
}

/// One line for the status bar. Storage errors already name the file and
/// say what is wrong in plain words.
fn describe_error(verb: &str, path: &Path, e: &BackendError) -> String {
    use novo_storage::StorageError as S;
    match e {
        BackendError::Storage(
            S::Locked(_)
            | S::NotAProject(_)
            | S::NewerFormat { .. }
            | S::UnknownRecord { .. }
            | S::ReadOnly(_)
            | S::Corrupt { .. },
        ) => format!("Could not {verb} the project: {e}"),
        // These already name the file the person chose, once.
        BackendError::Storage(S::CannotSave { .. } | S::ReservedName(_)) => {
            format!("Could not {verb}: {e}")
        }
        _ if is_not_found(e) => format!(
            "Could not {verb} {}: the file does not exist",
            path.display()
        ),
        _ => format!("Could not {verb} {}: {e}", path.display()),
    }
}

/// How many unsaved projects the start card lists before folding the rest.
const UNSAVED_SHOWN: usize = 4;

/// "3 minutes ago" style text for a past moment.
fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ago_text(secs)
}

fn ago_text(secs: u64) -> String {
    match secs {
        0..60 => "less than a minute ago".to_owned(),
        60..120 => "1 minute ago".to_owned(),
        120..3600 => format!("{} minutes ago", secs / 60),
        3600..7200 => "1 hour ago".to_owned(),
        7200..86400 => format!("{} hours ago", secs / 3600),
        86400..172800 => "1 day ago".to_owned(),
        _ => format!("{} days ago", secs / 86400),
    }
}

/// Where new projects are saved: `<Documents>\KoperCAD` (or the old
/// `NovoElectric` folder if that is where the projects already are). Documents comes
/// from the known-folder lookup, because company PCs often redirect it to
/// OneDrive; it is always inside the user's profile.
fn projects_dir() -> Option<PathBuf> {
    // A profile without a Documents folder (Linux without XDG dirs, a
    // stripped account) still gets a place for exports: the home folder.
    novo_storage::profile::document_dir()
        .or_else(dirs::home_dir)
        .map(|docs| crate::migrate::projects_dir_in(&docs))
}

/// `<name>.kopercad`, with the characters Windows forbids in file names replaced.
fn project_file_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = name.trim_end_matches(['.', ' ']);
    let name = if name.is_empty() { "Untitled" } else { name };
    format!("{name}.{PROJECT_EXTENSION}")
}

/// The name a project has before anyone names it.
fn is_default_name(name: &str) -> bool {
    name.trim().is_empty() || name == "Untitled"
}

/// A file's name without its extension.
fn file_stem(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn relative_times_use_the_singular_for_one() {
        use super::ago_text;
        assert_eq!(ago_text(90), "1 minute ago");
        assert_eq!(ago_text(3700), "1 hour ago");
        assert_eq!(ago_text(90_000), "1 day ago");
        assert_eq!(ago_text(7_300), "2 hours ago");
        assert_eq!(ago_text(200_000), "2 days ago");
    }

    use super::*;
    use crate::backend::{MemoryBackend, OpenReport, StorageBackend, new_document};
    use crate::canvas::PlaceholderCanvas;
    use novo_core::Document;

    /// Opens and saves "files" in memory; `new_project` leaves an unsaved
    /// edit so the unsaved-changes flow can be tested.
    #[derive(Default)]
    struct DirtyBackend {
        document: Option<Document>,
    }

    impl ProjectBackend for DirtyBackend {
        fn new_project(&mut self, name: &str) -> Result<(), BackendError> {
            let mut doc = new_document(name)?;
            doc.transact("Add page", |tx| tx.add_page("2"))?;
            self.document = Some(doc);
            Ok(())
        }
        fn open(&mut self, _path: &Path) -> Result<OpenReport, BackendError> {
            self.document = Some(new_document("Opened")?);
            Ok(OpenReport::default())
        }
        fn save(&mut self, _path: &Path) -> Result<(), BackendError> {
            if let Some(doc) = &mut self.document {
                doc.mark_saved();
            }
            Ok(())
        }
        fn close(&mut self) -> Result<(), BackendError> {
            self.document = None;
            Ok(())
        }
        fn document(&self) -> Option<&Document> {
            self.document.as_ref()
        }
        fn document_mut(&mut self) -> Option<&mut Document> {
            self.document.as_mut()
        }
    }

    /// A context with the app's theme and fonts, as `NovoApp::new` sets up.
    fn themed_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        novo_theme::apply(&ctx);
        ctx
    }

    fn app_with(backend: impl ProjectBackend + 'static) -> NovoApp {
        NovoApp::with_settings(
            Box::new(backend),
            Box::new(PlaceholderCanvas::default()),
            Settings::default(),
        )
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    fn frame(ctx: &egui::Context, app: &mut NovoApp, input: egui::RawInput) {
        let mut output = ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
    }

    #[test]
    fn the_default_choice_is_dark_and_standard() {
        let s = Settings::default();
        assert_eq!(s.theme_choice(), novo_theme::ThemeChoice::Dark);
        assert_eq!(s.density_choice(), novo_theme::Density::Standard);
    }

    #[test]
    fn a_saved_choice_is_read_back() {
        let s = Settings {
            appearance_theme: "light".into(),
            appearance_density: "compact".into(),
            ..Default::default()
        };
        assert_eq!(s.theme_choice(), novo_theme::ThemeChoice::Light);
        assert_eq!(s.density_choice(), novo_theme::Density::Compact);
    }

    #[test]
    fn the_chosen_density_reaches_the_controls() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.settings.appearance_density = "compact".into();
        frame(&ctx, &mut app, Default::default());
        assert_eq!(
            ctx.global_style().spacing.interact_size.y,
            novo_theme::Density::Compact.metrics().control_height
        );
    }

    #[test]
    fn the_chosen_contrast_reaches_the_egui_styles_and_back() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.settings.appearance_contrast = "high".into();
        frame(&ctx, &mut app, Default::default());
        let style = ctx.global_style();
        assert_eq!(
            style.visuals.panel_fill,
            novo_theme::Palette::HIGH_CONTRAST_DARK.panel
        );
        assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, 1.5);
        app.settings.appearance_contrast = String::new();
        frame(&ctx, &mut app, Default::default());
        let style = ctx.global_style();
        assert_eq!(style.visuals.panel_fill, novo_theme::tokens::BG_1);
        assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, 1.0);
    }

    #[test]
    fn the_interface_size_setting_scales_the_ui_once() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        frame(&ctx, &mut app, Default::default());
        assert_eq!(ctx.zoom_factor(), 1.0);
        app.settings.ui_scale = 150;
        // egui takes the new zoom at the end of the pass.
        frame(&ctx, &mut app, Default::default());
        frame(&ctx, &mut app, Default::default());
        assert_eq!(ctx.zoom_factor(), 1.5);
        // Anything else is 100%.
        app.settings.ui_scale = 137;
        frame(&ctx, &mut app, Default::default());
        frame(&ctx, &mut app, Default::default());
        assert_eq!(ctx.zoom_factor(), 1.0);
    }

    #[test]
    fn renders_with_and_without_a_project() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        frame(&ctx, &mut app, Default::default());
        app.run(&ctx, Action::NewProject);
        frame(&ctx, &mut app, Default::default());
        assert!(app.current_page.is_some());
    }

    #[test]
    fn ctrl_n_creates_a_project() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        frame(&ctx, &mut app, key(egui::Key::N, egui::Modifiers::COMMAND));
        assert!(app.is_open());
    }

    #[test]
    fn ctrl_k_opens_the_command_field() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        frame(&ctx, &mut app, key(egui::Key::K, egui::Modifiers::COMMAND));
        assert!(app.wb.field.is_open());
        frame(
            &ctx,
            &mut app,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!app.wb.field.is_open());
    }

    #[test]
    fn save_without_a_project_is_ignored() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::SaveProject);
        assert!(app.messages().is_empty());
    }

    #[test]
    fn project_file_names_are_safe_on_windows() {
        assert_eq!(project_file_name("Pump station"), "Pump station.kopercad");
        assert_eq!(project_file_name("A/B: C?"), "A_B_ C_.kopercad");
        assert_eq!(project_file_name(" . "), "Untitled.kopercad");
    }

    #[test]
    fn new_projects_are_saved_under_documents() {
        if let Some(dir) = projects_dir() {
            assert!(
                dir.ends_with(crate::DATA_DIR_NAME) || dir.ends_with(crate::LEGACY_DATA_DIR_NAME)
            );
            assert!(dir.parent().is_some_and(|p| p.is_absolute()));
        }
    }

    #[test]
    fn closing_a_changed_project_asks_and_cancel_keeps_it() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        assert!(app.is_dirty());
        app.run(&ctx, Action::CloseProject);
        assert!(app.is_open(), "the question comes first");
        assert!(app.modal_open());
        app.answer_save_changes(&ctx, None);
        assert!(app.is_open());
        assert!(app.is_dirty());
        assert!(!app.modal_open());

        app.run(&ctx, Action::CloseProject);
        app.answer_save_changes(&ctx, Some(false));
        assert!(!app.is_open());
        assert!(!app.modal_open());
    }

    #[test]
    fn quitting_asks_first_and_the_window_stays_open() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        app.run(&ctx, Action::Quit);
        assert!(app.modal_open());
        assert!(!app.quitting, "nothing closes before the answer");
        app.answer_save_changes(&ctx, Some(false));
        assert!(app.quitting);
        assert!(!app.is_dirty());

        // Nothing unsaved: no question.
        let mut clean = app_with(DirtyBackend::default());
        clean.run(&ctx, Action::Quit);
        assert!(!clean.modal_open());
        assert!(clean.quitting);
    }

    #[test]
    fn dont_save_and_save_both_replace_the_project() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        app.project_path = Some(PathBuf::from("plant.novo"));
        app.leave_then(&ctx, Leaving::OpenPath(PathBuf::from("other.novo")));
        assert!(app.modal_open());
        assert_eq!(app.project_path, Some(PathBuf::from("plant.novo")));
        app.answer_save_changes(&ctx, Some(true));
        assert_eq!(app.project_path, Some(PathBuf::from("other.novo")));
        assert!(!app.modal_open());
    }

    #[test]
    fn a_refused_save_names_the_chosen_file_once() {
        use novo_storage::StorageError as S;
        let path = Path::new("D:/plans/nofolder/x.kopercad");
        for (error, needle) in [
            (
                S::CannotSave {
                    path: path.to_owned(),
                    why: "the folder does not exist",
                },
                "the folder does not exist",
            ),
            (S::ReservedName(path.to_owned()), "reserves for devices"),
        ] {
            let text = describe_error("save", path, &BackendError::Storage(error));
            assert!(text.contains(needle), "{text}");
            assert_eq!(text.matches("x.kopercad").count(), 1, "{text}");
            assert!(!text.contains(".saving"), "{text}");
        }
    }

    #[test]
    fn a_failed_read_only_retry_is_not_followed_by_a_claim_that_it_opened() {
        // An empty file is no project: the retry fails too, and the only
        // message is the refusal itself.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.kopercad");
        std::fs::write(&path, b"").unwrap();
        let mut app = storage_app();
        app.open_path(&path);
        assert_eq!(app.project_path, None);
        assert!(
            app.messages
                .iter()
                .all(|m| !m.text.contains("opened read-only")),
            "{:?}",
            app.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
        );
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    }

    #[test]
    fn a_saved_files_bytes_are_unchanged_until_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let ctx = themed_ctx();
        let mut app = storage_app();
        app.run(&ctx, Action::NewProject);
        assert!(app.save_to(&path));
        let saved = std::fs::read(&path).unwrap();

        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        open.transact("Add page", |tx| tx.add_page("2")).unwrap();
        assert!(app.is_dirty());
        assert_eq!(app.saved_state(), "Unsaved changes");
        app.backend.set_autosave_interval(Duration::ZERO);
        for _ in 0..3 {
            app.backend.tick().unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), saved, "no write before Save");

        // Quit, answer "don't save": the file is still as saved.
        app.run(&ctx, Action::Quit);
        app.answer_save_changes(&ctx, Some(false));
        eframe::App::on_exit(&mut app);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        let mut reopened = storage_app();
        reopened.open_path(&path);
        assert_eq!(page_count(&reopened), 1);
        assert!(
            !reopened.modal_open(),
            "nothing to restore after Don't save"
        );
    }

    #[test]
    fn placeholder_open_reports_an_error() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.leave_then(&ctx, Leaving::OpenPath(PathBuf::from("x.novo")));
        assert_eq!(app.messages().last().map(|m| m.level), Some(Level::Error));
        assert!(!app.is_open());
    }

    #[test]
    fn startup_file_is_opened_on_first_frame() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.open_on_start(PathBuf::from("plant.novo"));
        frame(&ctx, &mut app, Default::default());
        assert!(app.is_open());
        assert_eq!(app.project_path, Some(PathBuf::from("plant.novo")));
        assert_eq!(
            app.settings().recent_projects,
            vec![PathBuf::from("plant.novo")]
        );
    }

    #[test]
    fn undo_keeps_the_shown_page_valid() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        let second = app.pages()[1].0;
        app.current_page = Some(second);
        assert!(app.is_enabled(Action::Undo));
        app.run(&ctx, Action::Undo);
        assert_eq!(app.pages().len(), 1);
        assert_ne!(app.current_page, Some(second));
        assert!(app.current_page.is_some());
        assert!(!app.is_dirty());
        assert!(app.is_enabled(Action::Redo));
    }

    #[test]
    fn saving_clears_the_dirty_flag() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        assert!(app.is_dirty());
        assert!(app.save_to(Path::new("plant.novo")));
        assert!(!app.is_dirty());
        frame(&ctx, &mut app, Default::default());
        assert_eq!(app.window_title, "plant - KoperCAD", "named after its file");
    }

    /// Which commands a single key press would run.
    fn fired_by(app: &NovoApp, key_: egui::Key, modifiers: egui::Modifiers) -> Vec<&'static str> {
        let ctx = themed_ctx();
        let mut fired = Vec::new();
        let mut output = ctx.run_ui(key(key_, modifiers), |ui| {
            fired = app.key_commands(ui.ctx());
        });
        output.textures_delta.clear();
        fired
    }

    #[test]
    fn bare_shortcuts_ignore_extra_modifiers() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        assert_eq!(
            fired_by(&app, egui::Key::Home, egui::Modifiers::NONE),
            vec!["view.fit"]
        );
        assert!(fired_by(&app, egui::Key::Home, egui::Modifiers::SHIFT).is_empty());
    }

    #[test]
    fn disabled_actions_leave_their_keys_alone() {
        let app = app_with(MemoryBackend::default());
        assert!(fired_by(&app, egui::Key::S, egui::Modifiers::COMMAND).is_empty());
    }

    #[test]
    fn ctrl_y_redoes() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        app.run(&ctx, Action::NewProject);
        app.run(&ctx, Action::Undo);
        assert_eq!(
            fired_by(&app, egui::Key::Y, egui::Modifiers::COMMAND),
            vec!["edit.redo"]
        );
        assert_eq!(
            fired_by(
                &app,
                egui::Key::Z,
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT
            ),
            vec!["edit.redo"]
        );
    }

    fn storage_app() -> NovoApp {
        app_with(StorageBackend::default())
    }

    fn page_count(app: &NovoApp) -> usize {
        app.pages().len()
    }

    #[test]
    fn edits_and_undo_reach_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let ctx = themed_ctx();

        let mut app = storage_app();
        app.run(&ctx, Action::NewProject);
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        open.transact("Add page", |tx| tx.add_page("2")).unwrap();
        open.transact("Add page", |tx| tx.add_page("3")).unwrap();
        assert!(app.is_dirty());
        assert!(app.save_to(&path));
        assert!(!app.is_dirty());

        app.run(&ctx, Action::Undo);
        assert!(app.is_dirty());
        assert!(app.save_to(&path));
        app.run(&ctx, Action::CloseProject);
        assert!(!app.is_open());

        let mut reopened = storage_app();
        reopened.open_path(&path);
        assert_eq!(page_count(&reopened), 2, "{:?}", reopened.messages());
    }

    #[test]
    fn an_old_novo_file_opens_and_save_as_offers_kopercad() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("plant.novo");
        let mut app = storage_app();
        app.run(&themed_ctx(), Action::NewProject);
        assert!(app.save_to(&old));
        app.run(&themed_ctx(), Action::CloseProject);

        let mut reopened = storage_app();
        reopened.open_path(&old);
        assert!(reopened.is_open(), "{:?}", reopened.messages());
        // Plain Save keeps the file it was opened from.
        assert!(reopened.save());
        assert_eq!(reopened.project_path.as_deref(), Some(old.as_path()));
        // The name Save As suggests, and the Open dialog's filter, use the new extension.
        assert_eq!(project_file_name("plant"), "plant.kopercad");
        assert_eq!(PROJECT_EXTENSIONS, ["kopercad", "novo"]);
        let copy = dir.path().join("plant.kopercad");
        assert!(reopened.name_and_save(&copy));
        assert_eq!(reopened.project_path.as_deref(), Some(copy.as_path()));
        assert!(old.exists() && copy.exists());
    }

    #[test]
    fn a_damaged_file_opens_as_a_recovered_copy_and_the_original_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut app = storage_app();
        app.run(&themed_ctx(), Action::NewProject);
        {
            let page = app.current_page.unwrap();
            let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
            for n in 2..=150 {
                open.transact("Add page", |tx| tx.add_page(n.to_string()))
                    .unwrap();
            }
        }
        assert!(app.save_to(&path));
        app.run(&themed_ctx(), Action::CloseProject);
        let bytes = std::fs::read(&path).unwrap();
        let cut = &bytes[..bytes.len() * 6 / 10];
        std::fs::write(&path, cut).unwrap();

        let mut reopened = storage_app();
        reopened.open_path(&path);
        let copy = dir.path().join("plant.recovered.novo");
        assert!(reopened.is_open(), "{:?}", reopened.messages());
        assert_eq!(reopened.project_path.as_deref(), Some(copy.as_path()));
        assert!(page_count(&reopened) > 1 && page_count(&reopened) < 150);
        let warning = reopened
            .messages()
            .iter()
            .find(|m| m.level == Level::Warning)
            .expect("a warning says what happened");
        assert!(warning.text.contains("damaged"), "{}", warning.text);
        assert!(warning.text.contains("was not changed"), "{}", warning.text);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            cut,
            "the original is untouched"
        );
    }

    #[test]
    fn a_file_cut_at_any_point_is_recovered_or_refused_in_words() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut app = storage_app();
        app.run(&themed_ctx(), Action::NewProject);
        {
            let page = app.current_page.unwrap();
            let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
            for n in 2..=60 {
                open.transact("Add page", |tx| tx.add_page(n.to_string()))
                    .unwrap();
            }
        }
        assert!(app.save_to(&path));
        app.run(&themed_ctx(), Action::CloseProject);
        let bytes = std::fs::read(&path).unwrap();
        for percent in [10, 25, 50, 75, 90] {
            let cut = &bytes[..bytes.len() * percent / 100];
            std::fs::write(&path, cut).unwrap();
            let mut reopened = storage_app();
            reopened.open_path(&path);
            let said = reopened
                .messages()
                .iter()
                .map(|m| m.text.clone())
                .collect::<Vec<_>>()
                .join(" | ");
            assert!(
                reopened.is_open() || !said.is_empty(),
                "{percent}%: neither opened nor explained"
            );
            if reopened.is_open() {
                assert!(said.contains("damaged"), "{percent}%: {said}");
            }
            assert_eq!(std::fs::read(&path).unwrap(), cut, "{percent}%: untouched");
        }
    }

    #[test]
    fn saving_into_a_missing_folder_or_over_a_directory_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = storage_app();
        app.run(&themed_ctx(), Action::NewProject);
        for target in [
            dir.path().join("no-such-folder").join("plant.kopercad"),
            dir.path().to_owned(),
        ] {
            let before = app.messages().len();
            assert!(!app.save_to(&target), "{}", target.display());
            let last = app.messages().last().expect("an error is shown");
            assert!(app.messages().len() > before);
            assert_eq!(last.level, Level::Error);
            assert!(!last.text.is_empty());
        }
        assert!(app.is_dirty() || app.is_open());
    }

    #[cfg(unix)]
    #[test]
    fn saving_into_a_read_only_folder_says_why() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        // A superuser ignores the mode: only meaningful when writing fails.
        if std::fs::write(locked.join("probe"), b"x").is_ok() {
            return;
        }
        let mut app = storage_app();
        app.run(&themed_ctx(), Action::NewProject);
        assert!(!app.save_to(&locked.join("plant.kopercad")));
        let last = app.messages().last().expect("an error is shown");
        assert_eq!(last.level, Level::Error);
        assert!(!locked.join("plant.kopercad").exists());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_recovery_write_that_fails_at_shutdown_is_shown_and_saves_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.kopercad");
        let copy = dir.path().join("rescued.kopercad");
        let ctx = themed_ctx();
        let mut backend = StorageBackend::default();
        backend.fail_writes = true;
        let mut app = app_with(backend);
        app.run(&ctx, Action::NewProject);
        assert!(app.save_to(&path));
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        open.transact("Add page", |tx| tx.add_page("2")).unwrap();
        assert!(app.is_dirty());

        let mut asked = Vec::new();
        let rescue = copy.clone();
        app.close_for_exit(&mut |why, name| {
            asked.push((why.to_owned(), name.to_owned()));
            Some(rescue.clone())
        });
        assert_eq!(asked.len(), 1, "the person is told once");
        assert!(asked[0].0.contains("plant"), "{}", asked[0].0);
        assert!(
            asked[0]
                .0
                .contains("could not keep them for the next start ("),
            "{}",
            asked[0].0
        );
        assert!(
            asked[0].0.contains("recovery file cannot be written"),
            "{}",
            asked[0].0
        );
        assert!(!asked[0].0.contains("stays open"), "{}", asked[0].0);
        assert!(copy.exists(), "the work was saved to the chosen file");
        assert!(!app.is_open() || !app.is_dirty());
    }

    #[test]
    fn a_failed_save_elsewhere_names_the_file_and_asks_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.kopercad");
        let bad = dir.path().join("no-such-folder").join("copy.kopercad");
        let good = dir.path().join("rescued.kopercad");
        let ctx = themed_ctx();
        let mut backend = StorageBackend::default();
        backend.fail_writes = true;
        let mut app = app_with(backend);
        app.run(&ctx, Action::NewProject);
        assert!(app.save_to(&path));
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        open.transact("Add page", |tx| tx.add_page("2")).unwrap();

        let mut questions = Vec::new();
        let mut answers = vec![good.clone(), bad.clone()];
        app.close_for_exit(&mut |why, _| {
            questions.push(why.to_owned());
            answers.pop()
        });
        assert_eq!(questions.len(), 2, "{questions:?}");
        assert!(
            questions[1].contains("Saving to") && questions[1].contains("copy.kopercad failed"),
            "{}",
            questions[1]
        );
        assert!(good.exists());
    }

    #[test]
    fn declining_the_save_elsewhere_still_lets_the_program_exit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.kopercad");
        let ctx = themed_ctx();
        let mut backend = StorageBackend::default();
        backend.fail_writes = true;
        let mut app = app_with(backend);
        app.run(&ctx, Action::NewProject);
        assert!(app.save_to(&path));
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        open.transact("Add page", |tx| tx.add_page("2")).unwrap();
        let mut asked = 0;
        app.close_for_exit(&mut |_, _| {
            asked += 1;
            None
        });
        assert_eq!(asked, 1);
    }

    #[test]
    fn a_crash_offers_the_unsaved_work_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        crate::backend::tests::crash_after_autosave(&path);
        let ctx = themed_ctx();

        let mut app = storage_app();
        app.open_path(&path);
        assert_eq!(page_count(&app), 2);
        assert!(app.modal_open(), "the recovery question blocks the window");
        frame(&ctx, &mut app, key(egui::Key::N, egui::Modifiers::COMMAND));
        assert_eq!(page_count(&app), 2, "shortcuts wait for the answer");

        app.resolve_recovery(true);
        assert!(!app.modal_open());
        assert_eq!(page_count(&app), 3);
        assert!(app.is_dirty(), "restored work still needs a save");
        frame(&ctx, &mut app, Default::default());
        assert_eq!(app.window_title, "Plant - KoperCAD");
    }

    #[test]
    fn an_unsaved_new_project_is_offered_back_after_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        crate::backend::tests::crash_untitled(dir.path());
        let ctx = themed_ctx();
        let mut app = app_with(StorageBackend::with_untitled_dir(dir.path()));
        frame(&ctx, &mut app, Default::default());
        assert!(app.is_open());
        assert!(app.modal_open());
        app.resolve_recovery(true);
        assert_eq!(page_count(&app), 2);
        assert_eq!(app.project_path, None);
        assert!(app.is_dirty());

        // Discarding instead leaves no project open.
        let dir = tempfile::tempdir().unwrap();
        crate::backend::tests::crash_untitled(dir.path());
        let mut app = app_with(StorageBackend::with_untitled_dir(dir.path()));
        frame(&ctx, &mut app, Default::default());
        app.resolve_recovery(false);
        assert!(!app.is_open());
    }

    #[test]
    fn opening_a_missing_recent_file_forgets_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gone.novo");
        let mut app = storage_app();
        app.settings.remember_recent(&path);
        app.open_path(&path);
        assert!(app.settings().recent_projects.is_empty());
        let last = app.messages().last().unwrap();
        assert_eq!(last.level, Level::Error);
        assert!(last.text.contains("does not exist"), "{}", last.text);
    }

    #[test]
    fn a_file_open_elsewhere_is_reported_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let ctx = themed_ctx();
        let mut first = storage_app();
        first.run(&ctx, Action::NewProject);
        assert!(first.save_to(&path));

        let mut second = storage_app();
        second.open_path(&path);
        assert!(!second.is_open());
        let text = &second.messages().last().unwrap().text;
        assert!(text.contains("already open"), "{text}");
    }

    fn sized(width: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 800.0),
            )),
            ..Default::default()
        }
    }

    #[test]
    fn naming_a_project_sets_its_name_and_its_file_together() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = themed_ctx();
        let mut app = app_with(crate::backend::StorageBackend::with_untitled_dir(
            dir.path().join("untitled"),
        ));
        app.run(&ctx, Action::NewProject);
        assert_eq!(app.project_name().as_deref(), Some("Untitled"));

        let plant = dir.path().join("Plant.novo");
        assert!(app.name_and_save(&plant));
        let name = |app: &NovoApp| {
            app.backend
                .document()
                .unwrap()
                .project()
                .info()
                .name
                .clone()
        };
        assert_eq!(name(&app), "Plant");
        assert_eq!(app.project_name().as_deref(), Some("Plant"));

        // Saved under another name, a project named after its file follows.
        let mill = dir.path().join("Mill.novo");
        assert!(app.name_and_save(&mill));
        assert_eq!(name(&app), "Mill");

        // A name the user chose is kept whatever the file is called.
        app.backend
            .document_mut()
            .unwrap()
            .transact("Rename", |tx| {
                tx.set_info(|i| i.name = "Water works".into())
            })
            .unwrap();
        assert!(app.name_and_save(&dir.path().join("copy.novo")));
        assert_eq!(name(&app), "Water works");

        // A file saved before naming set the name shows its file name.
        app.backend
            .document_mut()
            .unwrap()
            .transact("Reset", |tx| tx.set_info(|i| i.name = "Untitled".into()))
            .unwrap();
        assert_eq!(app.project_name().as_deref(), Some("copy"));
    }

    #[test]
    fn the_outline_pins_on_wide_windows_unless_chosen() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        frame(&ctx, &mut app, sized(1366.0));
        assert!(!app.outline_pinned());
        frame(&ctx, &mut app, sized(1920.0));
        assert!(app.outline_pinned());

        app.run(&ctx, Action::PinOutline);
        assert_eq!(app.settings().outline_pinned, Some(false));
        frame(&ctx, &mut app, sized(1920.0));
        assert!(!app.outline_pinned());
    }

    fn click_at(pos: egui::Pos2) -> egui::RawInput {
        let mut input = sized(1366.0);
        input.events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        input
    }

    #[test]
    fn the_breadcrumb_page_opens_the_flyout_and_a_canvas_click_closes_it() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        frame(&ctx, &mut app, sized(1366.0));
        assert!(!app.outline_pinned());
        let link = app.breadcrumb_link.as_ref().expect("page link").rect;

        frame(&ctx, &mut app, click_at(link.center()));
        assert!(app.outline_open, "the breadcrumb click opens the flyout");
        frame(&ctx, &mut app, sized(1366.0));
        assert!(app.outline_open, "and it stays open the next frame");

        // A click on the canvas, away from the flyout, closes it.
        frame(&ctx, &mut app, click_at(egui::pos2(1000.0, 500.0)));
        frame(&ctx, &mut app, sized(1366.0));
        assert!(!app.outline_open);
    }

    #[test]
    fn the_pages_button_is_in_the_top_bar_and_only_while_the_outline_is_a_flyout() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        frame(&ctx, &mut app, sized(1366.0));
        let button = app
            .outline_toggle
            .as_ref()
            .expect("the button is drawn")
            .rect;
        assert!(
            button.bottom() <= TOP_BAR,
            "it sits in the top bar, not over the canvas: {button:?}"
        );
        frame(&ctx, &mut app, click_at(button.center()));
        assert!(app.outline_open, "a click opens the flyout");

        // Wide enough to pin the outline: no button, no flyout.
        frame(&ctx, &mut app, sized(1920.0));
        assert!(app.outline_pinned());
        assert!(app.outline_toggle.is_none());
        assert!(!app.outline_open);
    }

    #[test]
    fn the_issue_pill_opens_the_outline_in_issues_mode() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        frame(&ctx, &mut app, sized(1366.0));
        assert!(!app.outline_pinned());
        let pill = app.wb.pill_rect;
        assert!(pill.is_positive(), "the pill is drawn");

        frame(&ctx, &mut app, click_at(pill.center()));
        frame(&ctx, &mut app, sized(1366.0));
        assert!(app.outline_open, "the pill opens the flyout");
        assert_eq!(app.outline_mode, OutlineMode::Issues);

        // A second click on the pill closes it again.
        frame(&ctx, &mut app, click_at(pill.center()));
        frame(&ctx, &mut app, sized(1366.0));
        assert!(!app.outline_open);

        // F8-style requests (check.problems) open it, never close it.
        app.show_issues(false);
        assert!(app.outline_open);
        app.show_issues(false);
        assert!(app.outline_open, "without toggle it stays open");
    }

    #[test]
    fn focus_mode_toggles_and_closes_the_flyout() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        app.outline_open = true;
        frame(
            &ctx,
            &mut app,
            key(
                egui::Key::F,
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            ),
        );
        assert!(app.focus_mode);
        assert!(!app.outline_open);
        app.run(&ctx, Action::FocusMode);
        assert!(!app.focus_mode);
    }

    #[test]
    fn live_potentials_toggle_from_the_command_and_survive_frames() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        assert!(!app.wb.live.on);
        app.run_command(&ctx, "sim.live", None);
        assert!(app.wb.live.on);
        frame(&ctx, &mut app, sized(1366.0));
        app.run_command(&ctx, "sim.live", None);
        assert!(!app.wb.live.on);
    }

    #[test]
    fn escape_steps_back_out_of_the_live_view_and_other_simulate_commands_leave_it() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        app.run_command(&ctx, "sim.live", None);
        frame(&ctx, &mut app, sized(1366.0));
        // Escape first drops the Why? click mode, then leaves Live.
        app.wb.live.why_mode = true;
        frame(
            &ctx,
            &mut app,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(app.wb.live.on && !app.wb.live.why_mode);
        frame(
            &ctx,
            &mut app,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!app.wb.live.on);
        // Another Simulate command does not leave Live switched on.
        app.run_command(&ctx, "sim.live", None);
        assert!(app.wb.live.on);
        app.run_command(&ctx, "simulate.motor-start", None);
        assert!(!app.wb.live.on);
        // Nor does a workspace change.
        app.run_command(&ctx, "sim.live", None);
        app.switch_workspace(crate::app::workspace::Workspace::Cabinet);
        assert!(!app.wb.live.on);
    }

    #[test]
    fn escape_closing_the_plc_window_leaves_live_on() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.run(&ctx, Action::NewProject);
        app.run_command(&ctx, "sim.plc_program", None);
        for _ in 0..3 {
            frame(&ctx, &mut app, sized(1366.0));
        }
        assert!(app.wb.live.on && app.wb.live.plc.window);
        frame(
            &ctx,
            &mut app,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!app.wb.live.plc.window, "Escape closes the window");
        assert!(app.wb.live.on, "and the live view stays");
        for _ in 0..3 {
            frame(&ctx, &mut app, sized(1366.0));
        }
        frame(
            &ctx,
            &mut app,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!app.wb.live.on, "the next Escape leaves Live");
    }

    #[test]
    fn cabinet_needs_an_open_project() {
        let app = app_with(MemoryBackend::default());
        assert!(!app.is_enabled(Action::ShowCabinet));
        assert!(app.is_enabled(Action::ShowSchematic));
    }

    #[test]
    fn info_toasts_fade_and_errors_stay_until_dismissed() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        app.message(Level::Info, "Saved");
        app.message(Level::Error, "Could not save");
        app.messages[0].at -= TOAST_INFO;
        app.messages[1].at -= TOAST_INFO;
        frame(&ctx, &mut app, Default::default());
        let open = ctx.memory(|m| m.areas().visible_layer_ids());
        assert!(open.iter().any(|l| l.id == egui::Id::new("toasts")));
        app.messages[1].dismissed = true;
        frame(&ctx, &mut app, Default::default());
        frame(&ctx, &mut app, Default::default());
        let open = ctx.memory(|m| m.areas().visible_layer_ids());
        assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
    }

    #[test]
    fn the_same_error_renews_one_toast_and_errors_expire() {
        let mut app = app_with(MemoryBackend::default());
        for _ in 0..4 {
            app.message(Level::Error, "Could not find the Documents folder");
        }
        assert_eq!(app.messages.len(), 1);
        assert_eq!(app.messages[0].count, 4);
        app.messages[0].at -= TOAST_ERROR;
        app.message(Level::Error, "Could not find the Documents folder");
        assert_eq!(app.messages.len(), 2, "an expired one is not renewed");
    }

    #[test]
    fn an_exported_file_gets_a_toast_with_the_folder_even_with_the_status_bar() {
        let ctx = themed_ctx();
        let mut app = app_with(MemoryBackend::default());
        assert!(app.status_bar_shown());
        app.message(Level::Info, "Plain info");
        frame(&ctx, &mut app, Default::default());
        let open = ctx.memory(|m| m.areas().visible_layer_ids());
        assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
        app.message_file("Exported /tmp/x/plan.pdf", Path::new("/tmp/x/plan.pdf"));
        frame(&ctx, &mut app, Default::default());
        let open = ctx.memory(|m| m.areas().visible_layer_ids());
        assert!(open.iter().any(|l| l.id == egui::Id::new("toasts")));
        app.messages.last_mut().unwrap().at -= TOAST_FILE;
        frame(&ctx, &mut app, Default::default());
        frame(&ctx, &mut app, Default::default());
        let open = ctx.memory(|m| m.areas().visible_layer_ids());
        assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
    }

    #[test]
    fn the_saved_state_follows_the_project() {
        let ctx = themed_ctx();
        let mut app = app_with(DirtyBackend::default());
        assert_eq!(app.saved_state(), "");
        app.run(&ctx, Action::NewProject);
        assert_eq!(app.saved_state(), "Not saved yet");
        assert!(app.save_to(Path::new("plant.novo")));
        assert_eq!(app.saved_state(), "Saved");
        app.run(&ctx, Action::Undo);
        assert_eq!(app.saved_state(), "Unsaved changes");
    }

    #[test]
    fn start_up_reopens_the_last_project() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let ctx = themed_ctx();
        let mut first = storage_app();
        first.run(&ctx, Action::NewProject);
        assert!(first.save_to(&path));
        first.run(&ctx, Action::CloseProject);

        let mut next = app_with(StorageBackend::default());
        next.settings.last_open = Some(path.clone());
        frame(&ctx, &mut next, Default::default());
        assert_eq!(next.project_path, Some(path));

        // A last project that is gone leaves the start panel, quietly.
        let mut gone = storage_app();
        gone.settings.remember_recent(&dir.path().join("gone.novo"));
        frame(&ctx, &mut gone, Default::default());
        assert!(!gone.is_open());
        assert!(gone.messages().is_empty());
    }

    #[test]
    fn commands_run_through_the_window_reach_storage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let ctx = themed_ctx();
        let mut app = storage_app();
        let add = || Command::AddPage {
            name: "2".into(),
            title: String::new(),
            kind: Default::default(),
            format: Default::default(),
            structure: Default::default(),
        };
        assert!(app.execute(add()).is_none());
        app.run(&ctx, Action::NewProject);
        assert!(app.save_to(&path));
        app.execute(add()).unwrap().unwrap();
        assert_eq!(page_count(&app), 2);
        assert!(app.save_to(&path));
        app.run(&ctx, Action::CloseProject);

        let mut reopened = storage_app();
        reopened.open_path(&path);
        assert_eq!(page_count(&reopened), 2);
    }
}

/// `text` with the full path of `file` cut to its last folder and file name
/// when it is longer than `keep` characters, so a toast about a written file
/// stays on a line or two. The whole path is still on the "Open folder"
/// button's folder.
fn elide_path(text: &str, file: &Path, keep: usize) -> String {
    let full = file.display().to_string();
    if full.chars().count() <= keep || !text.contains(&full) {
        return text.to_owned();
    }
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
    let folder = file
        .parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    let short = match (folder, name) {
        (Some(folder), Some(name)) => format!("…/{folder}/{name}"),
        (None, Some(name)) => format!("…/{name}"),
        _ => return text.to_owned(),
    };
    text.replace(&full, &short)
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn a_long_path_in_a_toast_is_cut_to_folder_and_name() {
        let file = Path::new("/home/someone/Documents/KoperCAD/Motor starter.pdf");
        let text = format!("Exported the drawing to {}", file.display());
        assert_eq!(
            elide_path(&text, file, 36),
            "Exported the drawing to …/KoperCAD/Motor starter.pdf"
        );
        // Short paths and texts without the path stay as they are.
        let short = Path::new("/tmp/a.pdf");
        assert_eq!(
            elide_path("Saved /tmp/a.pdf", short, 36),
            "Saved /tmp/a.pdf"
        );
        assert_eq!(elide_path("Saved", file, 36), "Saved");
    }
}
