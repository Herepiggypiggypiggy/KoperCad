//! Learning modules, the application side (docs/design/learning-modules.md).
//!
//! `novo-learn` decides what a lesson is and when a step has ticked; this
//! file feeds it what the person does (events), how things are now (facts)
//! and the screen positions of controls (anchors), and keeps the run, the
//! progress file and the catalog. The card, the pointer and the Learn
//! window are drawn in `ui.rs`.
//!
//! Nothing here edits a lesson file or the person's drawing: a lesson opens
//! its own sample project as an untitled project and only reads it.

mod celebrate;
pub(in crate::app) mod demo;
pub(in crate::app) mod gates;
pub(in crate::app) mod hand;
#[cfg(test)]
mod label_text_tests;
pub(in crate::app) mod labels;
pub(in crate::app) mod solve;
pub(in crate::app) mod suite;
pub(in crate::app) mod ui;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;
use novo_core::{AnyId, PageId, PinRef, Project};
use novo_editor::Tool;
use novo_editor::tool::WiringMode;
use novo_learn::lesson::SolveOp;
use novo_learn::{
    Catalog, Entry, Event, Facts, Files, Lang, Phase, Progress, ProjectRef, Registry, Run,
    Severity, UiStrings, lint,
};
use novo_workflow::commands::COMMANDS;

use crate::app::Leaving;
use crate::app::workspace::Workspace;
use crate::app::{Level, NovoApp};

include!(concat!(env!("OUT_DIR"), "/lessons_embedded.rs"));

/// Where a person's own lessons go, under the KoperCAD data folder.
pub(crate) const USER_LESSONS_DIR: &str = "lessons";
/// The progress file, under the KoperCAD config folder.
pub(crate) const PROGRESS_FILE: &str = "learn.json";
/// A folder of lessons to load on top of the built-in ones (authoring).
pub(crate) const LESSONS_ENV: &str = "KOPERCAD_LESSONS";

/// Signals the shell raises for things that do not pass through a command.
pub(crate) const SIGNALS: &[&str] = &[
    "addon_installed",
    "autopilot_applied",
    "bench_ferrules",
    "bench_kitting",
    "bench_labels",
    "build_problem_raised",
    "build_step_done",
    "cabinet_device_picked",
    "cabinet_dropped",
    "cabinet_moved_far",
    "cabinet_plan_accepted",
    "cabinet_removed",
    "cabinet_rotated",
    "cabinet_spacing_warned",
    "cabinet_table_closed",
    "cabinet_unplaced",
    "cable_picked",
    "cog_assigned",
    "cog_imported",
    "cogs_examples_added",
    "commissioning_failed",
    "device_rename_started",
    "dol_starter_placed",
    "finding_opened",
    "labels_exported_csv",
    "live_button_let_go",
    "live_reset",
    "live_why_asked",
    "macro_placed",
    "macro_saved",
    "note_added",
    "occurrence_picked",
    "option_tied",
    "outline_rename_started",
    "outline_renamed",
    "page_kind_switched",
    "parts_duplicate_picked",
    "parts_price_gap_shown",
    "place_opened",
    "plc_program_run",
    "plc_program_typed",
    "problem_waived",
    "proposal_accept",
    "proposal_next",
    "renumber_project_shown",
    "report_language_picked",
    "report_saved",
    "report_saved_grouped",
    "safety_wear_50",
    "standards_chosen",
    "supply_current_set",
    "template_column_removed",
    "template_duplicated",
    "template_exported",
    "template_saved_in_project",
    "terminals_bridged",
    "waiver_restored",
    "walkthrough_recording",
    "walkthrough_saved",
    "walkthroughs_all_run",
    "wheel_closed",
    "wheel_opened",
    "where_shown",
    "wire_cut_exported",
    "wire_number_refused",
    "wire_numbering_by_page_all",
    "wire_numbering_by_page_this",
    "wire_numbering_closed",
    "wire_numbering_scheme_open",
    "wire_numbers_applied",
    "wire_numbers_preview",
    "wire_numbers_project",
    "wire_rule_restored",
];

/// Every control a lesson may point at. A control joins this list when its
/// owner calls `NovoApp::anchor` for it; `docs/design/lesson-anchors.md` is
/// generated from it. A lesson naming an id that is not here shows as
/// "Coming soon" instead of breaking.
pub(crate) const ANCHORS: &[&str] = &[
    "assembly.design.temperature",
    "assembly.heat.keep",
    "assistant.window",
    "autopilot.accept_all",
    "autopilot.window",
    "bench.tab.cut",
    "bench.tab.ferrules",
    "bench.tab.kitting",
    "bench.tab.labels",
    "bench.window",
    "build.done",
    "build.problem",
    "build.raise",
    "build.screen",
    "build_order.next",
    "build_order.previous",
    "build_order.print_step",
    "build_order.show_all",
    "build_order.work_cards",
    "cabinet.accept",
    "cabinet.canvas",
    "cabinet.cutlist",
    "cabinet.door",
    "cabinet.door.apply",
    "cabinet.door.depth",
    "cabinet.emc",
    "cabinet.entries_panel",
    "cabinet.heat",
    "cabinet.inspector",
    "cabinet.more",
    "cabinet.place_all",
    "cabinet.placement",
    "cabinet.placement.open",
    "cabinet.plate",
    "cabinet.plate.open",
    "cabinet.plate_apply",
    "cabinet.plate_check",
    "cabinet.plate_drawing",
    "cabinet.plate_height",
    "cabinet.plate_width",
    "cabinet.problems",
    "cabinet.rails",
    "cabinet.rails.row",
    "cabinet.routes",
    "cabinet.routes_panel",
    "cabinet.rules",
    "cabinet.sizing",
    "cabinet.surface",
    "cabinet.table",
    "cabinet.unplaced",
    "cabinet.wire_rules",
    "cable.add_shield",
    "cable.list",
    "cable.shields",
    "calc.tab.assembly_heat",
    "calc.tab.busbar_heat",
    "calc.tab.busbar_impedance",
    "calc.tab.circuits",
    "calc.tab.energy",
    "calc.tab.mechanical",
    "calc.tab.power_quality",
    "calc.tab.sccr",
    "calc.tab.starters",
    "cogs.add_examples",
    "cogs.allow",
    "cogs.import",
    "cogs.list",
    "commissioning.fail",
    "commissioning.field_export",
    "commissioning.field_import",
    "commissioning.next_open",
    "commissioning.pass",
    "commissioning.photo",
    "commissioning.photo_view",
    "commissioning.punch",
    "commissioning.punch_add",
    "commissioning.punch_title",
    "commissioning.redline_add",
    "commissioning.redline_apply",
    "commissioning.redline_change",
    "commissioning.redline_text",
    "commissioning.redlines",
    "commissioning.report",
    "commissioning.reset",
    "commissioning.resolve",
    "commissioning.sign",
    "commissioning.sign_name",
    "commissioning.test",
    "commissioning.test_mohm",
    "commissioning.test_ohm",
    "commissioning.test_open",
    "commissioning.test_pdf",
    "commissioning.test_record",
    "commissioning.who",
    "commissioning.who_name",
    "defects.device",
    "defects.guess",
    "defects.inject",
    "defects.kind",
    "defects.pin",
    "defects.pin_device",
    "defects.repair",
    "defects.repair_device",
    "defects.supply",
    "defects.touches",
    "defects.wire",
    "dock.cable",
    "dock.connect",
    "dock.corners",
    "dock.hint",
    "dock.lines",
    "dock.live",
    "dock.place",
    "dock.proposals",
    "dock.redo",
    "dock.select",
    "dock.undo",
    "drawer.cables",
    "drawer.cables.accept",
    "drawer.cables.tab",
    "drawer.devices",
    "drawer.devices.tab",
    "drawer.terminals",
    "drawer.terminals.accept",
    "drawer.terminals.tab",
    "electrical.building_function",
    "electrical.control_method",
    "electrical.earth_electrode_ohm",
    "electrical.earthing",
    "electrical.it_first_fault_ma",
    "electrical.zone",
    "emc.check.apply",
    "emc.check.preview",
    "emc.check.show_plate",
    "emc.check.switch",
    "emc.hotspot.worst",
    "emc.nets.apply",
    "emc.nets.close",
    "emc.nets.motor",
    "emc.nets.preview",
    "emc.nets.set_control",
    "emc.plate.bonding",
    "emc.plate.classes",
    "emc.plate.exposure",
    "emc.plate.hotspots",
    "emc.plate.keepclear",
    "emc.plate.shields",
    "emc.whatif.after",
    "emc.whatif.apply",
    "emc.whatif.before",
    "filter_plant.dirty",
    "filter_plant.lamp",
    "filter_plant.time",
    "handover.anyway",
    "handover.fix",
    "heat.advice.add",
    "heat.chips",
    "heat.cooler_layout",
    "heat.cooling_advice",
    "heat.cooling_whatif",
    "heat.layout.apply",
    "heat.legend",
    "heat.selection.add",
    "heat.simulate",
    "heat.whatif.apply",
    "heat.whatif.go",
    "help.button",
    "inspector.add_property",
    "inspector.description",
    "inspector.efficiency_pct",
    "inspector.ex_marking",
    "inspector.load_profile",
    "inspector.part",
    "inspector.part_change",
    "inspector.power_factor",
    "inspector.rated_current",
    "inspector.standby_w",
    "inspector.start_method",
    "inspector.zone",
    "issue.pill",
    "issues.list",
    "issues.restore",
    "issues.waive",
    "issues.waive_author",
    "issues.waive_date",
    "issues.waive_measure",
    "issues.waive_reason",
    "job.pill",
    "kitting.export",
    "kitting.shopping",
    "kitting.stock",
    "languages.other",
    "live.card",
    "live.coil",
    "live.controller",
    "live.controller.gamepad",
    "live.current_paths",
    "live.measure",
    "live.measure.card",
    "live.measure.current",
    "live.measure.resistance",
    "live.measure.voltage",
    "live.output",
    "live.pole",
    "live.protection",
    "live.protection.cool",
    "live.protection.reset",
    "live.protection.speed",
    "live.protection.test",
    "live.reset",
    "log.pane",
    "macro.place",
    "macro.place_button",
    "macro.save_confirm",
    "macros.editor_list",
    "macros.export",
    "macros.place_search",
    "macros.window",
    "menu.project",
    "numbering.apply",
    "numbering.scheme",
    "numbering.window",
    "occurrences.row",
    "options.tie_first",
    "outline.filter",
    "outline.new",
    "outline.pages",
    "outline.rows",
    "outline.toggle",
    "page.switcher",
    "pages.form",
    "palette.button",
    "palette.field",
    "parts.duplicate_first",
    "parts.quality_chips",
    "parts.quality_price",
    "parts.tab_duplicates",
    "parts.tab_parts",
    "parts.tab_quality",
    "parts.tab_review",
    "plc.example",
    "plc.mixing",
    "plc.run",
    "plc.sequence",
    "plc.text",
    "protection.supply",
    "protection.tab.curves",
    "protection.tab.map",
    "protection.tab.rating",
    "protection.tab.selectivity",
    "renumber.devices_apply",
    "renumber.devices_window",
    "review.add",
    "review.copy",
    "review.grade",
    "review.open",
    "review.subject",
    "review.use_selection",
    "rules.page_kind",
    "safety.achieved",
    "safety.actuator.category.1",
    "safety.actuator.category.2",
    "safety.actuator.category.3",
    "safety.actuator.category.4",
    "safety.actuator.category.b",
    "safety.actuator.ccf",
    "safety.actuator.dc",
    "safety.actuator.value",
    "safety.avoidance.p1",
    "safety.avoidance.p2",
    "safety.copy",
    "safety.doc_pack",
    "safety.duty.cycle",
    "safety.export_validation",
    "safety.exposure.f1",
    "safety.exposure.f2",
    "safety.from_drawing",
    "safety.latching",
    "safety.limited_by",
    "safety.logic.category.1",
    "safety.logic.category.2",
    "safety.logic.category.3",
    "safety.logic.category.4",
    "safety.logic.category.b",
    "safety.logic.ccf",
    "safety.logic.dc",
    "safety.logic.value",
    "safety.new_function",
    "safety.record_by",
    "safety.record_measured",
    "safety.record_note",
    "safety.reset.auto",
    "safety.reset.manual",
    "safety.restart_on_reset",
    "safety.result",
    "safety.result.fail",
    "safety.result.na",
    "safety.result.pass",
    "safety.route.pl",
    "safety.route.sil",
    "safety.run_pretests",
    "safety.sensor.category.1",
    "safety.sensor.category.2",
    "safety.sensor.category.3",
    "safety.sensor.category.4",
    "safety.sensor.category.b",
    "safety.sensor.ccf",
    "safety.sensor.dc",
    "safety.sensor.value",
    "safety.severity.s1",
    "safety.severity.s2",
    "safety.stop.category",
    "safety.stop.category.c0",
    "safety.stop.category.c1",
    "safety.stop.category.c2",
    "safety.stop.category.none",
    "safety.stop.estop",
    "safety.stop.function",
    "safety.stop.other",
    "safety.stop.protective",
    "safety.stop.result",
    "safety.tab.distance",
    "safety.tab.functions",
    "safety.test.drive",
    "safety.test.fault",
    "safety.test.fault_weld",
    "safety.test.reset",
    "safety.test.response",
    "safety.test.trigger",
    "safety.validation_plan",
    "safety.wear",
    "settings.standard.nfpa",
    "settings.standard.switch",
    "sizing.ambient_max",
    "sizing.ducts",
    "sizing.enclosures",
    "sizing.free_space",
    "sizing.inside_max",
    "standards.assumptions",
    "standards.calculations",
    "standards.iec60204",
    "standards.inputs",
    "standards.limit_reason",
    "standards.limit_value",
    "standards.limits",
    "standards.nfpa79",
    "standards.save_pdf",
    "standards.ul508a",
    "start.learn",
    "status.page_locked",
    "switcher.cabinet",
    "switcher.commissioning",
    "switcher.learn",
    "switcher.reports",
    "switcher.schematic",
    "switcher.view3d",
    "terminal.renumber_apply",
    "terminal.renumber_window",
    "variants.name",
    "variants.save",
    "view3d.heat",
    "whats_new.pill",
    "wire.length",
    "wire.load",
    "wire.section",
    "wire_it.next",
    "wire_it.next_open",
    "wire_it.previous",
    "wire_it.print",
    "wire_it.run",
    "wire_it.show_all",
    "workspace.view3d",
];

/// A frame the replay gate draws between two editor calls.
#[cfg(test)]
pub(in crate::app) type Settle = std::rc::Rc<dyn Fn(&mut NovoApp)>;

/// How long a ticked step stays on a card that a question covers, before the
/// lesson moves on by itself: long enough to see the tick.
const COVERED_ADVANCE: Duration = Duration::from_millis(1500);
/// How long after "Do it for me" a tick still counts as its own doing.
const DO_IT_TICK: Duration = Duration::from_millis(1500);

/// What the shell keeps about learning.
pub(crate) struct LearnState {
    /// Where the lesson card was drawn last: a click on it keeps the floating Navigator open.
    pub(in crate::app) card_rect: egui::Rect,
    /// The step the floating Navigator was last closed for.
    flyout_cleared: Option<String>,
    /// The name the open lesson gave its project: saving under a file name replaces it.
    pub(in crate::app) project_name: Option<String>,
    /// The device rename box was open last frame (the signal fires when it opens).
    rename_open: bool,
    where_open: bool,
    /// The command being run right now: a refusal during it takes its tick back.
    pub(in crate::app) running: Option<String>,
    /// Commands and buttons waiting for their file.
    pub(in crate::app) gate: files::FileGate,
    files: Files,
    /// Lesson packs of running add-ons (add-on kind `lesson-pack`), merged at every reload.
    packs: Vec<novo_learn::Pack>,
    /// What each pack added, for the Learn window.
    pub(in crate::app) pack_reports: Vec<novo_learn::PackReport>,
    pub(in crate::app) catalog: Catalog,
    /// Problems found while reading the lesson folders.
    pub(in crate::app) notes: Vec<String>,
    pub(in crate::app) ui: UiStrings,
    pub(in crate::app) lang: Lang,
    progress: Progress,
    progress_path: Option<PathBuf>,
    /// Where certificates go instead of beside the projects (tests).
    pub(in crate::app) certificate_dir: Option<PathBuf>,
    /// What the last certificate press came to, shown on the progress page.
    pub(in crate::app) certificate_line: Option<String>,
    user_dir: Option<PathBuf>,
    /// The lesson being done, and the id of its entry.
    pub(in crate::app) run: Option<Run>,
    /// The card was closed with its cross; the run waits for Continue.
    pub(in crate::app) hidden: bool,
    /// The person turned the checks on in a lesson that keeps them quiet.
    pub(in crate::app) checks_asked: bool,
    /// The Learn window is open.
    pub(in crate::app) window: bool,
    /// The Learn space shows the All lessons page.
    pub(in crate::app) all_lessons: bool,
    /// The All lessons page: the level (Lead, Tin, Aluminium, Koper) it is narrowed to.
    pub(in crate::app) all_level: Option<&'static str>,
    /// The course picked on the level page (index in its programme).
    pub(in crate::app) space_sel: Option<usize>,
    /// The lesson picked on the course page.
    pub(in crate::app) space_lesson: Option<String>,
    /// What the Learn space asked for this frame: a lesson to start (and
    /// whether it is a resume), Reload, Reset progress.
    pub(in crate::app) space_pending: (Option<(String, bool)>, bool, bool),
    /// Where the page body of the Learn space was drawn this frame: left and right edge of the
    /// block and of the area it sits in (window points). The scene dump turns it into a
    /// `centred` flag, so a QA scenario can prove the page does not hug one side.
    pub(in crate::app) space_block: Option<[f32; 4]>,
    pub(in crate::app) filter: String,
    /// The Learn window lists only this track (Help > Learning paths).
    pub(in crate::app) only_track: Option<String>,
    /// The Learn window lists only this learning path, in its order.
    pub(in crate::app) only_path: Option<String>,
    /// The suite lists only lessons of this level.
    pub(in crate::app) level: Option<novo_learn::lesson::Level>,
    /// The window has been drawn since it opened (the search takes the keyboard on the first frame).
    pub(in crate::app) window_drawn: bool,
    pub(in crate::app) show_drafts: bool,
    pub(in crate::app) confirm_restart: bool,
    /// The panel that checks off the lesson just finished.
    cheer: Option<celebrate::Cheer>,
    /// The step whose hints are being shown and how many are open.
    pub(in crate::app) hints_for: String,
    pub(in crate::app) hints_shown: usize,
    /// The step whose pointer ring a challenge learner asked for (Show me).
    pub(in crate::app) point_asked: Option<(String, String)>,
    /// "Do it for me" did a step of this run.
    pub(in crate::app) helped: bool,
    /// The answer given to a prediction step: lesson, step, option index.
    pub(in crate::app) predicted: Option<(String, String, usize)>,
    /// The first answer given to each prediction step of this run, by lesson and step: a
    /// second answer never counts as a right first one.
    first_answers: BTreeMap<(String, String), usize>,
    /// The review page is open in the Learn space.
    pub(in crate::app) review_open: bool,
    /// The progress page is open.
    pub(in crate::app) progress_open: bool,
    /// The review question answered and still on screen: lesson, step and the option chosen.
    pub(in crate::app) review_answer: Option<(String, String, usize)>,
    /// Lesson id and how many of its steps have had their `plant` faults put in; set so a
    /// repaired fault is not planted again on the next frame.
    pub(in crate::app) planted: Option<(String, usize)>,
    /// Faults of a lesson are in the plant.
    pub(in crate::app) planted_any: bool,
    /// Whether a defect was in the plant at the last look: when the last one is repaired during
    /// a lesson the poles go back to rest, so a latched coil does not carry on (B5-38, B5-44).
    faults_were_active: bool,
    /// Another project took the lesson's unrepaired faults away. No step ticks until the
    /// lesson's own drawing is back and they are planted again: an empty plant is no repair.
    faults_dropped: bool,
    /// A lesson was continued from a kept drawing: the live view and the faults the learner
    /// made are not part of a drawing, so the earlier steps put them back (PC2-182).
    restore_live: bool,
    /// The id of the lesson log the log pane shows (`show_log` of a step, or the learner's
    /// own reopening), and the rows marked in it as `log/row`.
    pub(in crate::app) log_open: Option<String>,
    pub(in crate::app) log_marked: BTreeSet<String>,
    /// The row last clicked in the log pane, for the highlight.
    pub(in crate::app) log_row: Option<String>,
    /// The step (lesson id, index) the readings and marks belong to: they start empty on each
    /// step, like the events a check latches.
    log_step: Option<(String, usize)>,
    /// Set by the replay gate: draws one frame, so a page shown by a solve
    /// op has its canvas before the op goes on (a person's next frame).
    #[cfg(test)]
    pub(in crate::app) settle: Option<Settle>,
    /// The Reset progress button was pressed and waits for a second click.
    pub(in crate::app) confirm_reset: bool,

    /// The learner's own drawing (and where it is saved) while the finished
    /// version is open, so the card can lead back to it.
    pub(in crate::app) my_work: Option<(Project, Option<std::path::PathBuf>)>,
    /// Lessons whose lint has errors, so they are not offered yet.
    coming: Option<BTreeSet<String>>,
    /// Controls registered so far this frame, and last frame.
    pub(in crate::app) anchors: BTreeMap<String, egui::Rect>,
    /// Where anchored controls lie that are scrolled out of their pane: no ring there.
    pub(in crate::app) scrolled_away: Vec<egui::Rect>,
    seen: BTreeMap<String, egui::Rect>,
    /// Rows of lists and entries of their menus, by list anchor and text,
    /// registered this frame and last frame (`list_row` in a `solve`).
    rows: BTreeMap<(String, String), egui::Rect>,
    rows_seen: BTreeMap<(String, String), egui::Rect>,
    /// The visible name of a control, for `{ui:...}` in step text.
    pub(in crate::app) labels: BTreeMap<String, String>,
    /// The step whose target was last revealed: lesson and step id.
    revealed: Option<(String, String)>,
    /// The open step points at the Generated pages of the Project rules, which scroll: the
    /// pane brings them into view once.
    pub(in crate::app) rules_reveal: bool,
    /// The wire a new number was last refused on in the open step.
    pub(in crate::app) refused_wire: Option<novo_core::WireId>,
    /// The parameters of the macro last saved in this lesson, each `name=default`.
    pub(in crate::app) macro_parameters: std::collections::BTreeSet<String>,
    /// The (step, control) the pointer last scrolled into view.
    scrolled_to: Option<(String, String)>,
    /// The widget to scroll into view at the start of the next frame.
    pub(in crate::app) scroll_next: Option<egui::Id>,
    /// The last jump of the drawing, kept while the panes around it may still be opening.
    jump: Option<Jump>,
    ticked_at: Option<Instant>,
    /// The step whose tick `ticked_at` times: it belongs to that step only and means nothing
    /// once another step is open.
    ticked_index: usize,
    /// The replay harness runs every lesson in one app and keeps the old question.
    pub(in crate::app) keep_save_prompt: bool,
    /// The frame a pointer press last started over the card, the step the card showed when it
    /// was last drawn, and the frame that step first showed: a click whose press began before
    /// the step changed belongs to the old step's button and must not press the new one's,
    /// which sits on the same spot (Next, then "Do it for me").
    pub(in crate::app) card_press: Option<u64>,
    /// The lesson and step "Do it for me" could not do: its card says so and offers Skip step.
    pub(in crate::app) stuck_on: Option<(String, String)>,
    /// When "Do it for me" was last pressed and has not yet seen its tick.
    pressed_do_it: Option<Instant>,
    /// "Do it for me" at work with the pointer.
    hand: Option<hand::Hand>,
    /// Where it still has the button down, when it was taken away mid-press.
    hand_release: Option<egui::Pos2>,
    pub(in crate::app) card_step: Option<(String, String)>,
    pub(in crate::app) card_step_frame: u64,
    /// When the card's step last changed (the grace for Do it for me / Skip).
    pub(in crate::app) card_step_at: std::time::Instant,
    /// The box the cursor was in before the pointer was last pressed.
    pub(in crate::app) typing_in: Option<egui::Id>,
    /// When the card last moved on by itself (behind a window or menu): a Next pressed just
    /// then was aimed at the step that went away and is ignored (B5-12).
    pub(in crate::app) auto_advanced_at: Option<Instant>,
    /// A box to give the cursor back to in the next frame.
    pub(in crate::app) refocus: Option<egui::Id>,
    /// The pointer pulses harder until this moment (Show me how).
    pub(in crate::app) flash_until: Option<Instant>,
    /// The "Show me how" demonstration that is playing, and the how-to line
    /// it is on.
    pub(in crate::app) demo: Option<crate::app::learn::demo::DemoRun>,
    pub(in crate::app) demo_caption: Option<usize>,
    /// Where the card was last drawn, where the demonstration's pointer
    /// starts.
    pub(in crate::app) card_pos: Option<egui::Pos2>,
    /// A lesson is opening its own project; `document_replaced` must not
    /// end the run.
    pub(in crate::app) opening: bool,
    /// Another file is open while the lesson runs: the card stays, the file is the person's own.
    pub(in crate::app) away: bool,
    /// The lesson being started picks up a saved copy of its drawing.
    resuming: bool,
    /// Lesson and project revision of the drawing last saved for resuming.
    kept: Option<(String, u64)>,
    /// Tests only: the test driver presses Next this long after a tick, for a step that
    /// [`auto_advances`](novo_learn::Step::auto_advances). The product never does: after a tick
    /// the card waits for Next (B5-68).
    #[cfg(test)]
    pub(in crate::app) advance_after: Duration,
    /// The gates of the open graded lesson, measured at this project
    /// revision: lesson id, revision, gate to met.
    gates: Option<(String, u64, BTreeMap<String, bool>)>,
    /// The EMC findings per rule of the open project, measured again only when the project
    /// changed (an `emc` check of the open lesson reads them): lesson, revision, counts.
    emc: Option<(String, u64, BTreeMap<String, usize>)>,
    /// The programme the Programme page shows.
    pub(in crate::app) programme: Option<String>,
}

impl LearnState {
    pub(crate) fn new() -> Self {
        let mut state = LearnState {
            project_name: None,
            flyout_cleared: None,
            cheer: None,
            card_rect: egui::Rect::NOTHING,
            rename_open: false,
            where_open: false,
            running: None,
            gate: files::FileGate::default(),
            files: Files::new(),
            packs: Vec::new(),
            pack_reports: Vec::new(),
            catalog: Catalog::default(),
            notes: Vec::new(),
            ui: UiStrings::default(),
            lang: Lang::En,
            progress: Progress::default(),
            progress_path: None,
            certificate_dir: None,
            certificate_line: None,
            user_dir: None,
            run: None,
            hidden: false,
            checks_asked: false,
            window: false,
            all_lessons: false,
            all_level: None,
            space_sel: None,
            space_lesson: None,
            space_pending: (None, false, false),
            space_block: None,
            filter: String::new(),
            only_track: None,
            only_path: None,
            level: None,
            window_drawn: false,
            show_drafts: false,
            confirm_restart: false,
            hints_for: String::new(),
            hints_shown: 0,
            point_asked: None,
            helped: false,
            predicted: None,
            first_answers: BTreeMap::new(),
            review_open: false,
            progress_open: false,
            review_answer: None,
            planted: None,
            planted_any: false,
            faults_were_active: false,
            faults_dropped: false,
            restore_live: false,
            log_open: None,
            log_marked: BTreeSet::new(),
            log_row: None,
            log_step: None,
            #[cfg(test)]
            settle: None,
            confirm_reset: false,

            my_work: None,
            coming: None,
            anchors: BTreeMap::new(),
            scrolled_away: Vec::new(),
            rows: BTreeMap::new(),
            rows_seen: BTreeMap::new(),
            seen: BTreeMap::new(),
            labels: BTreeMap::new(),
            revealed: None,
            rules_reveal: false,
            refused_wire: None,
            macro_parameters: Default::default(),
            scrolled_to: None,
            scroll_next: None,
            jump: None,
            ticked_at: None,
            ticked_index: 0,
            keep_save_prompt: false,
            card_press: None,
            stuck_on: None,
            pressed_do_it: None,
            hand: None,
            hand_release: None,
            card_step: None,
            card_step_frame: 0,
            card_step_at: std::time::Instant::now(),
            typing_in: None,
            refocus: None,
            auto_advanced_at: None,
            flash_until: None,
            demo: None,
            demo_caption: None,
            card_pos: None,
            opening: false,
            away: false,
            resuming: false,
            kept: None,
            #[cfg(test)]
            advance_after: Duration::MAX,
            gates: None,
            emc: None,
            programme: None,
        };
        state.reload();
        state
    }

    /// Reads the built-in lessons and, when there are any, the person's own
    /// and the authoring folder. A folder that cannot be read is a note in
    /// the Learn window, never a failure.
    pub(crate) fn reload(&mut self) {
        let mut files = Files::new();
        for (key, text) in EMBEDDED_LESSONS {
            files.insert((*key).to_owned(), (*text).to_owned());
        }
        let mut notes = Vec::new();
        // Lessons of add-ons come after the built-in ones and never replace them; the person's
        // own folders below still win.
        let (reports, pack_notes) = novo_learn::pack::merge(&mut files, &self.packs);
        self.pack_reports = reports;
        notes.extend(pack_notes);
        // A debug build run from its checkout says so when its embedded lessons are stale.
        #[cfg(debug_assertions)]
        if let Some(Err(e)) = embed_check::embedded_vs_source() {
            eprintln!("KoperCAD: {e}");
            notes.push(e);
        }
        let env = std::env::var_os(LESSONS_ENV).map(PathBuf::from);
        for dir in [self.user_dir.clone(), env].into_iter().flatten() {
            if dir.is_dir() {
                add_folder(&mut files, &mut notes, &dir);
            }
        }
        self.ui = match files.get("ui.toml").map(|t| UiStrings::parse(t)) {
            Some(Ok(ui)) => ui,
            Some(Err(e)) => {
                notes.push(format!("ui.toml: {e}"));
                UiStrings::default()
            }
            None => UiStrings::default(),
        };
        self.catalog = Catalog::from_files(&files);
        self.files = files;
        self.notes = notes;
        self.coming = None;
    }

    /// Takes the lesson packs of the running add-ons; the lessons are read again when they
    /// changed (an add-on installed, turned on or off, or removed).
    pub(crate) fn set_packs(&mut self, packs: Vec<novo_learn::Pack>) {
        if packs != self.packs {
            self.packs = packs;
            self.reload();
        }
    }

    /// When the open step was ticked, for a step the card once moved on from by itself
    /// ([`auto_advances`](novo_learn::Step::auto_advances)); `None` otherwise.
    pub(crate) fn tick_since(&self) -> Option<Instant> {
        let run = self.run.as_ref()?;
        let fresh = run.phase() == Phase::Ticked && self.ticked_index == run.index();
        let auto = run.step().is_some_and(|s| s.auto_advances());
        self.ticked_at.filter(|_| fresh && auto)
    }

    /// Replaces the lessons with these files, for the tests.
    #[cfg(test)]
    pub(crate) fn use_files(&mut self, files: Files) {
        self.catalog = Catalog::from_files(&files);
        self.files = files;
        self.coming = None;
    }

    #[cfg(test)]
    pub(crate) fn use_progress_file(&mut self, path: PathBuf) {
        self.progress = Progress::load(&path);
        self.progress_path = Some(path);
    }

    pub(crate) fn set_paths(&mut self, progress: Option<PathBuf>, user_dir: Option<PathBuf>) {
        self.progress = progress.as_deref().map(Progress::load).unwrap_or_default();
        self.progress_path = progress;
        self.user_dir = user_dir;
        self.reload();
    }

    /// The words of the lesson screens.
    pub(in crate::app) fn say(&self, key: &str) -> String {
        self.ui.get(key, self.lang).to_owned()
    }

    pub(in crate::app) fn say_with(&self, key: &str, args: &[(&str, &str)]) -> String {
        self.ui.format(key, self.lang, args)
    }

    pub(in crate::app) fn progress(&self) -> &Progress {
        &self.progress
    }

    pub(in crate::app) fn set_certificate_name(&mut self, name: &str) {
        name.clone_into(&mut self.progress.certificate_name);
        self.save();
    }

    #[cfg(test)]
    pub(in crate::app) fn miss_for_test(&mut self, lesson: &str, step: &str, due: &str) {
        self.progress.miss(lesson, step, due);
    }

    /// Marks a lesson completed, as the last step's Next does.
    #[cfg(test)]
    pub(in crate::app) fn complete_for_test(&mut self, lesson: &str) {
        self.skip_through_for_test(lesson);
        // As if every step was done, not skipped.
        if let Some(done) = self.progress.lessons.get_mut(lesson) {
            done.skipped.clear();
            done.unskipped = Some(true);
        }
    }

    /// Skips through every step of a lesson.
    #[cfg(test)]
    pub(in crate::app) fn skip_through_for_test(&mut self, lesson: &str) {
        let lesson = self.catalog.get(lesson).expect("lesson").lesson.clone();
        let mut run = self.progress.run_for(lesson);
        while run.skip() {}
        self.progress.record(&run, &today());
    }

    /// An answer given on the review page.
    pub(in crate::app) fn review(
        &mut self,
        lesson: &str,
        step: &str,
        right: bool,
        after: impl Fn(u32) -> String,
    ) {
        self.progress.reviewed(lesson, step, right, after);
        self.save();
    }

    pub(in crate::app) fn reset_progress(&mut self) {
        self.confirm_reset = false;
        self.progress.reset_all();
        if let Some(dir) = self
            .drawing_path("x")
            .and_then(|p| p.parent().map(Path::to_owned))
        {
            let _ = std::fs::remove_dir_all(dir);
        }
        self.kept = None;
        self.save();
    }

    pub(in crate::app) fn is_coming_soon(&mut self, id: &str) -> bool {
        if self.coming.is_none() {
            self.coming = Some(self.lint_errors());
        }
        self.coming.as_ref().is_some_and(|c| c.contains(id))
    }

    /// What this build offers a lesson: its commands, anchors and signals.
    pub(crate) fn lint_registry(&self) -> Registry {
        build_registry()
    }

    /// What the lint says about the lessons against this build's commands,
    /// anchors and signals.
    pub(crate) fn lint_report(&self) -> novo_learn::Report {
        let registry = self.lint_registry();
        let example = example_project();
        lint(&self.catalog, &self.files, &registry, example.as_ref())
    }

    /// Lessons with a lint error, which are listed as coming soon. An early
    /// access lesson only warns: it starts, and a pointer whose control this
    /// build does not have yet is left out.
    fn lint_errors(&self) -> BTreeSet<String> {
        self.lint_report()
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .map(|f| f.lesson.clone())
            .collect()
    }

    fn save(&self) {
        if let Some(path) = &self.progress_path
            && let Err(e) = self.progress.save(path)
        {
            log::warn!("could not save lesson progress: {e}");
        }
    }

    /// The engine gates of an open capstone or self-check, measured again
    /// only when the project changed (the heat estimate is not cheap). Only
    /// the learner's own drawing is measured: while another project is on
    /// screen (`own` false) the last measurement of theirs stands (CHW-16).
    fn gates_for(&mut self, project: &Project, own: bool) -> BTreeMap<String, bool> {
        let Some(run) = self.run.as_ref().filter(|r| r.lesson().kind.is_graded()) else {
            return BTreeMap::new();
        };
        let (id, wanted) = (run.lesson().id.clone(), run.lesson().grade.clone());
        let revision = project.revision();
        if let Some((cached, rev, gates)) = &self.gates
            && *cached == id
            && (*rev == revision || !own)
        {
            return gates.clone();
        }
        if !own {
            return BTreeMap::new();
        }
        let gates = gates::measure(project, &wanted);
        self.gates = Some((id, revision, gates.clone()));
        gates
    }

    /// The number of findings per EMC rule of the open project, for a lesson with an `emc` check;
    /// `None` for any other lesson. Measured again only when the project changed.
    fn emc_for(&mut self, project: &Project) -> Option<BTreeMap<String, usize>> {
        let run = self.run.as_ref().filter(|r| r.lesson().needs_emc())?;
        let id = run.lesson().id.clone();
        let revision = project.revision();
        if let Some((cached, rev, counts)) = &self.emc
            && *cached == id
            && *rev == revision
        {
            return Some(counts.clone());
        }
        let mut counts = BTreeMap::new();
        for f in &novo_emc::project::analyse_project(project).findings {
            *counts.entry(f.rule.to_owned()).or_insert(0) += 1;
        }
        self.emc = Some((id, revision, counts.clone()));
        Some(counts)
    }

    /// Records where the run is, and saves.
    fn record(&mut self) {
        if let Some(run) = &self.run {
            self.progress.record(run, &today());
            let lesson = run.lesson();
            if lesson.kind.is_graded()
                && let Some((id, _, gates)) = &self.gates
                && *id == lesson.id
            {
                let facts = Facts {
                    gates: gates.clone(),
                    ..Facts::default()
                };
                let grade = novo_learn::grade(lesson, &facts);
                self.progress
                    .record_grade(&lesson.id, grade.record(&today()));
            }
            self.progress.award(&self.catalog, &today());
            self.save();
        }
    }

    /// Where the drawing of an unfinished lesson is kept, beside the progress file.
    fn drawing_path(&self, id: &str) -> Option<PathBuf> {
        Some(
            self.progress_path
                .as_ref()?
                .parent()?
                .join("lesson-drawings")
                .join(format!("{id}.json")),
        )
    }

    fn forget_drawing(&mut self, id: &str) {
        if let Some(path) = self.drawing_path(id) {
            let _ = std::fs::remove_file(path);
        }
        self.kept = None;
    }

    pub(in crate::app) fn file(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    /// The lesson Help and the Learn window offer: the one on the card,
    /// else the next one the person can do.
    pub(in crate::app) fn offered(&self) -> Option<Entry> {
        let running = self.running().and_then(|id| self.catalog.get(id));
        running
            .or_else(|| self.catalog.next_lesson(&self.progress, self.show_drafts))
            .cloned()
    }

    /// The level (Lead, Tin, Aluminium, Koper) the person is working on: the first one that
    /// still has a next lesson, with that lesson.
    pub(in crate::app) fn level_current(&self) -> Option<(&'static str, Entry)> {
        for m in novo_theme::metals::METALS.iter() {
            let Some(programme) = self.catalog.programme(m.id) else {
                continue;
            };
            let standing =
                self.catalog
                    .programme_standing(&self.progress, programme, self.show_drafts);
            if let Some(next) = standing.next
                && let Some(e) = self.catalog.get(next.lesson_id())
            {
                return Some((m.id, e.clone()));
            }
        }
        None
    }

    /// What Continue offers in the Learn space: the lesson on the card, else the next lesson of
    /// the level being worked on, else [`Self::offered`].
    pub(in crate::app) fn level_offer(&self) -> Option<Entry> {
        // A finished card is still the running lesson, and there is nothing of it to continue.
        let under_way = self
            .run
            .as_ref()
            .is_some_and(|r| r.phase() != novo_learn::Phase::Finished);
        if under_way && let Some(e) = self.running().and_then(|id| self.catalog.get(id)) {
            return Some(e.clone());
        }
        // The lesson left part way, before the next one of any level (walk batch 51).
        if let Some(e) = self
            .progress
            .last
            .as_deref()
            .and_then(|id| self.catalog.get(id))
            && self.progress.part_way(&e.lesson)
        {
            return Some(e.clone());
        }
        self.level_current()
            .map(|(_, e)| e)
            .or_else(|| self.offered())
    }

    /// Whether the offered lesson was begun: on the card, or left part way.
    pub(in crate::app) fn offer_begun(&self, entry: &Entry) -> bool {
        self.running() == Some(entry.lesson.id.as_str()) || self.progress.part_way(&entry.lesson)
    }

    /// The word on a Continue button: it names the lesson it resumes, so that a press next to
    /// a list of lessons cannot be read as another row's (walk build 8).
    pub(in crate::app) fn continue_word(&self, lesson: &novo_learn::Lesson) -> String {
        self.say_with("continue_named", &[("lesson", lesson.title(self.lang))])
    }

    /// The word on the Learn button for the offered lesson.
    pub(in crate::app) fn offer_word(&self, entry: &Entry) -> String {
        self.say(if self.offer_begun(entry) {
            "continue"
        } else {
            "start"
        })
    }

    /// The line that names the offered lesson, above the levels.
    pub(in crate::app) fn offer_line(&self, entry: &Entry) -> String {
        let key = if self.offer_begun(entry) {
            "offer_begun"
        } else {
            "offer_next"
        };
        self.say_with(key, &[("title", entry.lesson.title(self.lang))])
    }

    /// The lessons the command field searches: title, and the summary, the
    /// topics in both languages, the lesson id and the course it belongs to
    /// (`kop404`, `LEA-101`) as the words a person may type.
    pub(in crate::app) fn palette_entries(&self) -> Vec<novo_workflow::palette::LessonEntry> {
        self.catalog
            .visible(self.show_drafts)
            .map(|e| {
                let l = &e.lesson;
                let courses: Vec<String> = l
                    .paths
                    .iter()
                    .flat_map(|p| [p.id.clone(), p.id.replace('-', "")])
                    .collect();
                let words = [
                    l.id.as_str(),
                    &courses.join(" "),
                    l.summary(Lang::En),
                    l.summary(Lang::Nl),
                    l.title(Lang::Nl),
                    &l.topics.join(" "),
                ]
                .join(" ")
                .to_lowercase();
                novo_workflow::palette::LessonEntry {
                    id: l.id.clone(),
                    title: l.title(self.lang).to_owned(),
                    detail: l.summary(self.lang).to_owned(),
                    words,
                }
            })
            .collect()
    }

    /// The "Lesson: <title>" chip a panel shows for a topic it knows: the
    /// lesson id and the label. `None` when no lesson carries the topic, or a
    /// lesson is running: the chip would offer to leave it (FW-59).
    pub(in crate::app) fn chip(&self, topic: &str) -> Option<(String, String)> {
        if self.running().is_some() {
            return None;
        }
        let entry = self
            .catalog
            .visible(self.show_drafts)
            .find(|e| e.lesson.topics.iter().any(|t| t == topic))?;
        let l = &entry.lesson;
        Some((
            l.id.clone(),
            self.say_with("lesson_chip", &[("title", l.title(self.lang))]),
        ))
    }

    /// The id of the lesson being done.
    pub(in crate::app) fn running(&self) -> Option<&str> {
        self.run.as_ref().map(|r| r.lesson().id.as_str())
    }

    /// A lesson that is not about the design checks is on show, on the project it opened.
    /// Closing its card, opening another project, or asking for the checks turns them back on:
    /// a lesson's setting never reaches anything else (CHW-221).
    pub(crate) fn quiet_checks(&self) -> bool {
        self.card_on()
            && !self.away
            && !self.checks_asked
            && self.run.as_ref().is_some_and(|r| !r.lesson().show_problems)
    }

    /// Whether a card should be on show.
    pub(crate) fn card_on(&self) -> bool {
        self.run.is_some() && !self.hidden
    }
}

/// Adds the lessons in `dir` to `files`. Lessons the program ships cannot be
/// replaced, and tracks, glossary and words stay the program's own.
fn add_folder(files: &mut Files, notes: &mut Vec<String>, dir: &Path) {
    let shipped: BTreeSet<String> = files
        .keys()
        .filter_map(|k| k.split_once('/').map(|(d, _)| d.to_owned()))
        .collect();
    match novo_learn::catalog::read_dir(dir) {
        Ok((found, skipped)) => {
            notes.extend(skipped);
            for (key, text) in found {
                match key.split_once('/') {
                    None if matches!(
                        key.as_str(),
                        "tracks.toml"
                            | "glossary.toml"
                            | "paths.toml"
                            | "programmes.toml"
                            | "ui.toml"
                    ) => {}
                    None => notes.push(format!("{key}: ignored, lessons live in folders")),
                    Some((folder, _)) if shipped.contains(folder) => {
                        notes.push(format!(
                            "{key}: ignored, KoperCAD ships a lesson `{folder}`"
                        ));
                    }
                    Some(_) => {
                        files.insert(key, text);
                    }
                }
            }
        }
        Err(e) => notes.push(format!("{}: {e}", dir.display())),
    }
}

/// What this build offers a lesson: its commands, anchors and signals. The
/// CLI reads the same lists from `assets/lessons/registry.json`.
pub fn build_registry() -> Registry {
    Registry {
        commands: COMMANDS.iter().map(|c| c.id.to_owned()).collect(),
        anchors: ANCHORS
            .iter()
            .map(|a| (*a).to_owned())
            .chain(
                crate::app::learn::labels::menu_anchors()
                    .iter()
                    .map(|m| m.id.clone()),
            )
            .collect(),
        signals: SIGNALS.iter().map(|s| (*s).to_owned()).collect(),
    }
}

/// The built-in motor starter as a project, for the lint.
fn example_project() -> Option<Project> {
    let mut doc = crate::backend::new_document("Example").ok()?;
    crate::app::example::build_example(&mut doc).ok()?;
    Some(doc.into_project())
}

/// Today as `YYYY-MM-DD` (UTC), for the progress file.
pub(in crate::app) fn today() -> String {
    date_in(0)
}

/// The date `days` from today.
pub(in crate::app) fn date_in(days: u32) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date((secs / 86_400) as i64 + i64::from(days))
}

/// The date `days` after 1970-01-01, proleptic Gregorian.
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// `%APPDATA%\KoperCAD\learn.json`.
pub(crate) fn progress_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::config_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(PROGRESS_FILE),
    )
}

/// `%APPDATA%\KoperCAD\lessons`.
pub(crate) fn user_lessons_dir() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(USER_LESSONS_DIR),
    )
}

impl NovoApp {
    /// Points learning at the person's folders. Called once by `new`; tests
    /// leave it out, so they never touch the real progress file.
    pub(in crate::app) fn learn_init_paths(&mut self) {
        self.learn.set_paths(progress_path(), user_lessons_dir());
    }

    /// Whether a lesson card is on, so the fast-keys card stays away.
    pub(in crate::app) fn learn_active(&self) -> bool {
        self.learn.card_on()
    }

    // ------------------------------------------------------------------
    // What the person does

    /// Something the person did, for the running lesson.
    pub(in crate::app) fn learn_event(&mut self, event: Event) {
        let Some(event) = self.learn.gate.report(event) else {
            return;
        };
        if let Some(run) = self.learn.run.as_mut() {
            run.event(event);
        }
    }

    /// File work was done: the steps that waited for it hear their command or button now.
    pub(in crate::app) fn learn_file(&mut self, work: files::FileWork, which: &'static str) {
        let ready = self.learn.gate.did(work, which);
        if let Some(run) = self.learn.run.as_mut() {
            for event in ready {
                run.event(event);
            }
        }
    }

    /// A Cabinet bar button that does what a command does reports the command too: a lesson step
    /// that waits for the command ticks from the button as from the command field.
    pub(in crate::app) fn learn_bar_button(&mut self, anchor: &str) {
        let command = match anchor {
            // The command only opens the panel; the button also closes it.
            "cabinet.sizing" if self.sizing.panel_open => "cabinet.size-enclosure",
            "cabinet.heat" => "heat.toggle",
            "cabinet.emc" => "cabinet.emc",
            "cabinet.rails" => "cabinet.rails",
            _ => return,
        };
        self.learn_command(command);
    }

    /// A command ran, from a key, the palette, the wheel or a menu.
    pub(in crate::app) fn learn_command(&mut self, id: &str) {
        self.learn_event(Event::Command(id.to_owned()));
    }

    /// A command that was reported by `learn_command` could not do its job (it said so in the
    /// status bar). A step that waits for the command must not tick on it.
    pub(in crate::app) fn learn_command_failed(&mut self, id: &str) {
        self.learn.gate.failed(id);
        if let Some(run) = self.learn.run.as_mut() {
            run.retract(&Event::Command(id.to_owned()));
        }
    }

    /// The running command said it could not do its job (a refusal): a step that waits for it
    /// must not tick on it.
    pub(in crate::app) fn learn_refused_running(&mut self) {
        if let Some(id) = self.learn.running.clone() {
            self.learn_command_failed(&id);
        }
    }

    /// Raises a signal for something that does not pass through a command.
    pub(in crate::app) fn learn_signal(&mut self, name: &str) {
        debug_assert!(SIGNALS.contains(&name), "unknown signal `{name}`");
        self.learn_event(Event::Signal(name.to_owned()));
    }

    /// Registers a control's place on screen this frame, so a lesson can
    /// point at it. `label` is the name `{ui:id}` shows in step text.
    pub(in crate::app) fn anchor(&mut self, id: &str, rect: egui::Rect, label: &str) {
        debug_assert!(
            ANCHORS.contains(&id)
                || crate::app::learn::labels::menu_anchors()
                    .iter()
                    .any(|m| m.id == id),
            "unregistered anchor `{id}`"
        );
        self.learn.anchors.insert(id.to_owned(), rect);
        if !self.learn.labels.contains_key(id) {
            self.learn.labels.insert(id.to_owned(), label.to_owned());
        }
    }

    /// A row of the list `list`, or an entry of a menu that belongs to it,
    /// by its text: what a `list_row` in a `solve` clicks.
    pub(in crate::app) fn learn_row(&mut self, list: &str, text: &str, rect: egui::Rect) {
        self.learn
            .rows
            .insert((list.to_owned(), text.to_owned()), rect);
    }

    /// Where the control `id` was drawn.
    #[cfg(test)]
    pub(in crate::app) fn learn_anchor_rect(&self, id: &str) -> egui::Rect {
        self.learn
            .seen
            .get(id)
            .or_else(|| self.learn.anchors.get(id))
            .copied()
            .expect("anchor")
    }

    /// Where a row or menu entry of `list` whose text holds `text` is drawn.
    #[cfg(test)]
    pub(in crate::app) fn learn_row_rect(&self, list: &str, text: &str) -> Option<egui::Rect> {
        let find = |rows: &BTreeMap<(String, String), egui::Rect>| {
            rows.iter()
                .find(|((l, t), _)| l == list && t.contains(text))
                .map(|(_, r)| *r)
        };
        find(&self.learn.rows).or_else(|| find(&self.learn.rows_seen))
    }

    /// Where the rows of the lists a lesson picks from are drawn now, as window points (the middle
    /// of each), for `click_row` of the QA harness: `[list, text, x, y]`.
    pub(in crate::app) fn learn_rows_json(&self) -> Vec<serde_json::Value> {
        self.learn
            .rows_seen
            .iter()
            .chain(self.learn.rows.iter())
            .map(|((l, t), r)| serde_json::json!([l, t, r.center().x, r.center().y]))
            .collect()
    }

    /// The rows of `list` drawn lately, for a failure message.
    #[cfg(test)]
    pub(in crate::app) fn learn_rows_drawn(&self, list: &str) -> String {
        let mut names: Vec<&str> = self
            .learn
            .rows
            .keys()
            .chain(self.learn.rows_seen.keys())
            .filter(|(l, _)| l == list)
            .map(|(_, t)| t.as_str())
            .collect();
        names.dedup();
        if names.is_empty() {
            "none".into()
        } else {
            names.join(", ")
        }
    }

    /// [`Self::anchor`] for a widget: its rect, plus a click event.
    pub(in crate::app) fn anchor_response(
        &mut self,
        id: &str,
        response: &egui::Response,
        label: &str,
    ) {
        self.anchor(id, response.rect, label);
        if response.clicked() {
            self.learn_event(Event::Clicked(id.to_owned()));
        }
    }

    /// [`anchor`](Self::anchor) for a control drawn where the response is not
    /// at hand: whether it was clicked this frame is given.
    pub(in crate::app) fn anchor_clicked(
        &mut self,
        id: &str,
        rect: egui::Rect,
        label: &str,
        clicked: bool,
    ) {
        self.anchor(id, rect, label);
        if clicked {
            self.learn_event(Event::Clicked(id.to_owned()));
        }
    }

    /// A click on a rail row counts as a click on the control of the same
    /// name that a lesson may point at (the row replaced the toolbar button).
    pub(in crate::app) fn learn_rail_click(&mut self, id: &str) {
        if ANCHORS.contains(&id) {
            self.learn_event(Event::Clicked(id.to_owned()));
        }
    }

    /// The tool in hand and the keys that take a proposal.
    pub(in crate::app) fn learn_watch(&mut self, ctx: &egui::Context) {
        if self.learn.run.is_none() {
            return;
        }
        let Some(view) = self.canvas.schematic_ref() else {
            return;
        };
        let renaming = view.renaming_device();
        if renaming && !self.learn.rename_open {
            self.learn_signal("device_rename_started");
        }
        self.learn.rename_open = renaming;
        let lit = self
            .canvas
            .schematic_ref()
            .is_some_and(|v| v.showing_where());
        if lit && !self.learn.where_open {
            self.learn_signal("where_shown");
        }
        self.learn.where_open = lit;
        let Some(view) = self.canvas.schematic_ref() else {
            return;
        };
        let proposals = !view.editor.proposals().is_empty() || self.terminal_proposals_have_keys();
        if !proposals {
            return;
        }
        let (next, accept) = ctx.input(|i| {
            (
                !i.modifiers.any() && i.key_pressed(egui::Key::Tab),
                !i.modifiers.any() && i.key_pressed(egui::Key::Enter),
            )
        });
        if next {
            self.learn_signal("proposal_next");
        }
        if accept {
            self.learn_signal("proposal_accept");
        }
    }

    /// How things are now.
    pub(in crate::app) fn learn_facts(&mut self) -> Facts {
        let mut facts = Facts {
            tool: "select".to_owned(),
            wiring_mode: match self.settings.wiring_mode() {
                WiringMode::Corners => "corners",
                WiringMode::Lines => "lines",
            }
            .to_owned(),
            live: self.wb.live.on,
            zoom: 1.0,
            predicted: self.learn_predicted().is_some(),
            predicted_right: self.learn_predicted().is_some_and(|choice| {
                let step = self.learn.run.as_ref().and_then(|r| r.step());
                step.and_then(|s| s.predict.as_ref())
                    .is_some_and(|p| p.answer == choice)
            }),
            ..Facts::default()
        };
        facts.refused_wire = self.learn.refused_wire;
        // In the Reports workspace the page on screen is the one written from the shown report,
        // not the drawing page that was open before: "open the wire list" is done by either way in.
        let report = (self.workspace() == crate::app::workspace::Workspace::Reports)
            .then(|| self.report_selected())
            .flatten();
        let Some(doc) = self.backend.document() else {
            return facts;
        };
        let project = doc.project();
        let shown = report
            .and_then(|id| {
                project.pages().find(|p| {
                    matches!(&p.kind, novo_core::PageKind::Generated { generator } if *generator == id)
                })
            })
            .or_else(|| self.current_page.and_then(|p| project.page(p)));
        if let Some(page) = shown {
            facts.page = Some(page.name.clone());
            facts.page_title = Some(page.title.clone());
        }
        if let Some(view) = self.canvas.schematic_ref() {
            facts.tool = match view.editor.tool() {
                Tool::Place(_) => "place",
                Tool::Wire(_) => "wire",
                Tool::Cable(_) => "cable",
                Tool::Select | Tool::Move(_) | Tool::Paste(_) | Tool::Text => "select",
            }
            .to_owned();
            facts.selection = view
                .selection()
                .into_iter()
                .filter_map(|id| match id {
                    AnyId::Symbol(symbol) => symbol_tag(project, symbol),
                    _ => None,
                })
                .collect();
            facts.picked_wires = view
                .selection()
                .into_iter()
                .filter_map(|id| match id {
                    AnyId::Wire(w) => Some(w),
                    _ => None,
                })
                .chain(view.picked_wire_part())
                .collect();
            facts.zoom = f64::from(view.canvas.viewport.zoom) / self.learn_fit_zoom(view).max(1e-6);
        }
        // In the Cabinet and the 3D view the selection is the one on the
        // plate, so a plate-only device (no symbol on a page) can be picked
        // in a lesson and a stale schematic selection does not mask it.
        let plate: Vec<String> = self
            .cabinet
            .view
            .selection
            .ids()
            .iter()
            .filter_map(|i| novo_canvas::cabinet::box_of(*i))
            .filter_map(|id| project.get::<novo_core::Device>(novo_core::DeviceId::from(id)))
            .map(|d| d.tag.to_string())
            .collect();
        if matches!(self.workspace(), Workspace::Cabinet | Workspace::View3d) {
            facts.selection = plate;
        }
        if self.workspace() == Workspace::Cabinet && self.cabinet.emc.on {
            facts.showing.insert("cabinet.emc".into());
            let layers = &self.cabinet.emc.layers;
            for (on, id) in [
                (layers.halos, "emc.plate.keepclear"),
                (layers.spots, "emc.plate.hotspots"),
                (layers.shields, "emc.plate.shields"),
            ] {
                if on {
                    facts.showing.insert(id.into());
                }
            }
        }
        if self.workspace() == Workspace::Cabinet
            && self.learn_drawn("cabinet.placement.open").is_some()
        {
            facts.showing.insert("cabinet.placement".into());
        }
        if self.workspace() == Workspace::Cabinet
            && self.learn_drawn("cabinet.plate.open").is_some()
        {
            facts.showing.insert("cabinet.plate".into());
        }
        if self.wb.engineering.safety.is_some() {
            facts.showing.insert("safety.window".into());
        }
        facts.enclosure_depth = self.learn_enclosure_depth(project);
        facts.faults = self.wb.live.defects.fault_names();
        facts.fault_count = self.wb.live.defects.count();
        facts.readings = self.wb.live.measure.seen_facts();
        facts.log_open = self.learn.log_open.clone();
        facts.log_marked = self.learn.log_marked.clone();
        facts.tripped = self.wb.live.protect.bench.tripped_tags();
        facts.macro_parameters = self.learn.macro_parameters.clone();
        let own = self.learn_on_own_project();
        facts.gates = self.learn.gates_for(project, own);
        if let Some(counts) = self.learn.emc_for(project) {
            facts.emc = counts;
            facts.emc_measured = true;
        }
        facts.openings = self.learn_openings(project);
        facts.reviews = self.wb.engineering.review_scores.clone();
        facts.safety_ratings = safety_rating_facts(project);
        if facts.live {
            let (coils, pins, closed) = self.wb.live.learn_facts(project);
            facts.live_coils = coils;
            facts.live_cogs = self.wb.live.cogs.running_tags(project);
            facts.live_pins = pins;
            facts.live_closed = closed;
        }
        facts
    }

    /// The inside depth of the stored enclosure of the first cabinet that has
    /// one: what the Inside and door lessons read (`enclosure_depth`).
    fn learn_enclosure_depth(&self, project: &Project) -> Option<f64> {
        project
            .structures()
            .filter(|s| s.enclosure)
            .find_map(|s| novo_layout::model::load(project, s.id))
            .and_then(|layout| layout.enclosure.map(|e| e.depth))
    }

    /// How many vents and fans the cabinet shown has stored in its Vents and fans list: what an
    /// `openings` check reads.
    fn learn_openings(&self, project: &Project) -> Option<usize> {
        let id = crate::app::view3d::enclosure(project, self.cabinet.location.as_ref())?;
        let stored = crate::app::heat::openings_store::stored_text(project, id);
        Some(crate::app::heat::openings_store::parse(&stored).0.len())
    }

    /// The zoom that fits the page, so `zoom_at_least` reads 1.0 at fit.
    fn learn_fit_zoom(&self, view: &novo_editor::view::SchematicView) -> f64 {
        let Some(scene) = view.scene() else {
            return 1.0;
        };
        let bounds = scene.scene().bounds();
        let size = view.canvas.viewport.size;
        if bounds.is_empty() || size.x <= 0.0 || size.y <= 0.0 {
            return 1.0;
        }
        let extent = bounds.size().max(novo_canvas::Vec2::splat(1e-3));
        let avail = (size - novo_canvas::Vec2::splat(48.0)).max(novo_canvas::Vec2::ONE);
        f64::from((avail / extent).min_element())
    }

    // ------------------------------------------------------------------
    // The run

    /// Once per frame, late: looks at the drawing, ticks and advances the
    /// step, and reveals its target.
    pub(in crate::app) fn learn_step(&mut self, ctx: &egui::Context) {
        for event in self.learn.gate.end_frame(crate::dialogs::take_cancelled()) {
            if let Some(run) = self.learn.run.as_mut() {
                run.event(event);
            }
        }
        if self.learn.run.is_none() {
            return;
        }
        if !self.is_open() {
            self.learn_end();
            return;
        }
        if !self.learn.away {
            self.learn_plant();
        }
        self.learn_step_entered();
        self.hand_step(ctx);
        // The step "Do it for me" did ticked a frame after the press: move on, as it does
        // when the tick comes at once. A later tick, by hand, waits for Next as any does.
        if self
            .learn
            .pressed_do_it
            .is_some_and(|at| at.elapsed() < DO_IT_TICK)
            && self.learn_here() == self.learn.stuck_on
            && self
                .learn
                .run
                .as_ref()
                .is_some_and(|r| r.phase() == Phase::Ticked)
        {
            self.learn_move(Move::Next);
        }
        let facts = self.learn_facts();
        let Some(mut run) = self.learn.run.take() else {
            return;
        };
        let mut changed = false;
        let was_finished = run.phase() == Phase::Finished;
        if let Some(doc) = self.backend.document()
            && !self.learn.faults_dropped
            && run.update(doc.project(), &facts).is_some()
        {
            self.learn.ticked_at = Some(Instant::now());
            self.learn.ticked_index = run.index();
            if self.learn.pressed_do_it.is_some() {
                ctx.request_repaint();
            }
            ctx.request_repaint_after(COVERED_ADVANCE);
            #[cfg(test)]
            ctx.request_repaint_after(self.learn.advance_after);
            changed = true;
        }
        match run.phase() {
            Phase::Active => self.learn.ticked_at = None,
            Phase::Ticked => {
                // The person presses Next, except where they cannot: a question
                // the program asks covers the card, and a press beside it only
                // closes the question the next step wants answered.
                // An open menu counts too: a press on Next would close it, and the next
                // step may be about an entry in it.
                let covered =
                    ctx.memory(|m| m.top_modal_layer().is_some()) || egui::Popup::is_any_open(ctx);
                #[cfg(test)]
                let wait = Some(match covered {
                    true => self.learn.advance_after.min(COVERED_ADVANCE),
                    false => self.learn.advance_after,
                });
                #[cfg(not(test))]
                let wait = covered.then_some(COVERED_ADVANCE);
                let auto = run.step().is_some_and(|s| s.auto_advances());
                let due = self.learn.ticked_index == run.index()
                    && wait.is_some_and(|wait| {
                        self.learn.ticked_at.is_some_and(|at| at.elapsed() >= wait)
                    });
                if auto && due && run.advance() {
                    self.learn.ticked_at = None;
                    self.learn.auto_advanced_at = Some(Instant::now());
                    changed = true;
                } else if covered && auto {
                    ctx.request_repaint_after(COVERED_ADVANCE / 4);
                }
            }
            _ => {}
        }
        let just_finished = !was_finished && run.phase() == Phase::Finished;
        if just_finished {
            self.learn_leave_tool();
        }
        self.learn.run = Some(run);
        if just_finished {
            self.learn_cheer();
        }
        if changed {
            self.learn.record();
        }
        self.learn_keep_drawing();
        // Not while the mouse is held: a step that ticks during a push of a button must not
        // move the drawing under the person's hand (walk finding RW-93). It moves on release.
        // Nor while Shift or Ctrl is held for the next click (B7-65).
        if !ctx.input(|i| i.pointer.any_down() || i.modifiers.shift || i.modifiers.command) {
            self.learn_reveal();
        }
    }

    /// When a step opens: the readings taken and the log rows marked so far no longer count
    /// (a step's check sees only what the learner does while it is open, as for clicks), and
    /// the step's `show_log` opens the log pane and `close_drawer` closes the drawer.
    fn learn_step_entered(&mut self) {
        let Some((id, index, show, close_drawer)) = self.learn.run.as_ref().map(|r| {
            let lesson = r.lesson();
            let index = r.index().min(lesson.steps.len().saturating_sub(1));
            (
                lesson.id.clone(),
                index,
                lesson.steps.get(index).and_then(|s| s.show_log.clone()),
                lesson.steps.get(index).is_some_and(|s| s.close_drawer),
            )
        }) else {
            return;
        };
        let now = (id, index);
        if self.learn.log_step.as_ref() == Some(&now) {
            return;
        }
        self.learn.log_step = Some(now);
        self.wb.live.measure.clear_taken();
        // A step that asks for a reading asks for it to be taken now: leads left on from an
        // earlier step would tick it before the learner did anything (B7-624, 633).
        if self.learn.run.as_ref().is_some_and(|r| {
            r.step()
                .and_then(|s| s.expect.as_ref())
                .is_some_and(novo_learn::Check::has_measured)
        }) {
            self.wb.live.measure.clear_probes();
        }
        self.learn.log_marked.clear();
        self.learn.log_row = None;
        if show.is_some() {
            self.learn.log_open = show;
        }
        if close_drawer {
            self.wb.drawer = None;
        }
    }

    /// Whether the open lesson step is ticked by selecting a device.
    pub(in crate::app) fn learn_asks_to_select(&self) -> bool {
        self.learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .is_some_and(|s| {
                s.expect
                    .as_ref()
                    .is_some_and(novo_learn::Check::asks_to_select)
            })
    }

    /// The live view, fault and repair moves of the steps before `index`, in order. The
    /// switching on of the live view is the first of them when any step did it.
    fn learn_live_history(&self, index: usize) -> Vec<SolveOp> {
        let Some(run) = &self.learn.run else {
            return Vec::new();
        };
        run.lesson()
            .steps
            .iter()
            .take(index)
            .flat_map(|s| s.solve.iter())
            .filter(|op| match op {
                SolveOp::Command(c) => c.command == "sim.live",
                SolveOp::Fault(_) | SolveOp::Repair(_) => true,
                _ => false,
            })
            .cloned()
            .collect()
    }

    /// Puts the `plant` faults of the steps that opened into the live circuit, in order,
    /// once each: a fault the learner repaired stays repaired, and a step skipped before a
    /// frame saw it still plants.
    fn learn_plant(&mut self) {
        let Some((id, index, faults)) = self.learn.run.as_ref().map(|r| {
            let lesson = r.lesson();
            let index = r.index().min(lesson.steps.len().saturating_sub(1));
            let from = match &self.learn.planted {
                Some((planted, n)) if *planted == lesson.id => *n,
                _ => 0,
            };
            let faults: Vec<_> = lesson.steps[from.min(index + 1)..=index]
                .iter()
                .flat_map(|s| s.plant.iter().cloned())
                .collect();
            let mess: Vec<_> = lesson.steps[from.min(index + 1)..=index]
                .iter()
                .flat_map(|s| s.untidy.iter().cloned())
                .collect();
            (lesson.id.clone(), index, (faults, mess))
        }) else {
            return;
        };
        let (faults, mess) = faults;
        // What the steps done before the break did to the plant rather than the drawing.
        let restore = if std::mem::take(&mut self.learn.restore_live) {
            self.learn_live_history(index)
        } else {
            Vec::new()
        };
        if !restore.is_empty() && !self.wb.live.on {
            self.toggle_live();
        }
        self.learn.planted = Some((id, index + 1));
        for spec in &mess {
            if let Err(why) = self.learn_untidy(spec) {
                self.message(Level::Info, format!("Lesson mess: {why}"));
            }
        }
        for fault in &faults {
            let planted = match self.document().map(|d| d.project().clone()) {
                Some(project) => self.wb.live.defects.plant(&project, fault),
                None => Err("no project is open".to_string()),
            };
            match planted {
                Ok(()) => self.learn.planted_any = true,
                Err(why) => self.message(Level::Warning, format!("Lesson fault: {why}")),
            }
        }
        for op in &restore {
            match op {
                SolveOp::Fault(f) => {
                    if let Some(project) = self.document().map(|d| d.project().clone())
                        && self.wb.live.defects.plant(&project, &f.fault).is_ok()
                    {
                        self.learn.planted_any = true;
                    }
                }
                SolveOp::Repair(r) => {
                    self.wb.live.defects.repair_named(&r.repair);
                }
                _ => {}
            }
        }
        // The last defect repaired: the circuit it sat in comes to rest, so a verify step sees
        // only a new start, and a stop where its text asks for one (B5-38, B5-44, F16-1). What
        // does not depend on the repaired device keeps running.
        let active = self.wb.live.defects.active();
        if self.learn.faults_were_active
            && !active
            && let Some(doc) = self.backend.document()
        {
            let repaired = self.wb.live.defects.take_repaired();
            let project = doc.project();
            // What the steps from here on wait to see pull in: the learner has to start that.
            let mut proof = Vec::new();
            if let Some(r) = &self.learn.run {
                for step in r.lesson().steps.iter().skip(r.index()) {
                    if let Some(check) = &step.expect {
                        check.coils_wanted_on(&mut proof);
                    }
                }
            }
            if !self.wb.live.rest_circuit_of(project, &repaired, &proof) {
                self.wb.live.reset_poles(project);
                self.wb.live.invalidate();
            }
        }
        self.learn.faults_were_active = active;
    }

    /// Nudges the symbols of one device on the shown page off the grid: what a step's `untidy`
    /// asks for, so the tidy and snap tools of the lesson have work to do.
    fn learn_untidy(&mut self, spec: &novo_learn::lesson::UntidySpec) -> Result<(), String> {
        let page = self.current_page.ok_or("no page is shown")?;
        let project = self.document().ok_or("no project is open")?.project();
        let moves: Vec<_> = project
            .symbols()
            .filter(|s| s.page == page)
            .filter(|s| {
                novo_editor::edit::device_of(project, novo_core::AnyId::Symbol(s.id))
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| novo_learn::check::tag_matches(&d.tag, &spec.device))
            })
            .map(|s| (s.id, s.placement))
            .collect();
        if moves.is_empty() {
            return Err(format!("no symbol of {} on the shown page", spec.device));
        }
        let doc = self.backend.document_mut().ok_or("no project is open")?;
        let (_, changes) = doc
            .transact("Lesson mess", |tx| {
                for (symbol, mut placement) in moves.iter().cloned() {
                    placement.origin.x += spec.dx;
                    placement.origin.y += spec.dy;
                    tx.execute(novo_core::Command::MoveSymbol { symbol, placement })?;
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        self.changed_outside_canvas(&changes);
        Ok(())
    }

    /// The option chosen for the open step's prediction question.
    pub(in crate::app) fn learn_predicted(&self) -> Option<usize> {
        let run = self.learn.run.as_ref()?;
        let step = run.step()?;
        self.learn
            .predicted
            .as_ref()
            .filter(|(lesson, id, _)| *lesson == run.lesson().id && *id == step.id)
            .map(|(_, _, choice)| *choice)
    }

    /// Whether the open lesson step is `step` of `lesson`.
    pub(in crate::app) fn learn_step_is(&self, lesson: &str, step: &str) -> bool {
        self.learn.run.as_ref().is_some_and(|run| {
            run.lesson().id == lesson && run.step().is_some_and(|s| s.id == step)
        })
    }

    /// The first answer this run gave to the open step's prediction question.
    pub(in crate::app) fn learn_first_answer(&self) -> Option<usize> {
        let run = self.learn.run.as_ref()?;
        let key = (run.lesson().id.clone(), run.step()?.id.clone());
        self.learn.first_answers.get(&key).copied()
    }

    /// The card's answer to a prediction question.
    pub(in crate::app) fn learn_predict(&mut self, choice: usize) -> Result<(), String> {
        let run = self.learn.run.as_ref().ok_or("no lesson is open")?;
        let step = run.step().ok_or("no step is open")?;
        let predict = step.predict.as_ref().ok_or("this step asks no question")?;
        if choice >= predict.options.len() {
            return Err("there is no such option".into());
        }
        let key = (run.lesson().id.clone(), step.id.clone());
        let right = choice == predict.answer;
        let first = !self.learn.first_answers.contains_key(&key);
        self.learn
            .first_answers
            .entry(key.clone())
            .or_insert(choice);
        self.learn.predicted = Some((key.0.clone(), key.1.clone(), choice));
        if first {
            if right {
                self.learn.progress.forget_missed(&key.0, &key.1);
            } else {
                let due = date_in(novo_learn::REVIEW_DAYS[0]);
                self.learn.progress.miss(&key.0, &key.1, &due);
            }
            self.learn.save();
        }
        Ok(())
    }

    /// A challenge keeps its pointer ring back until the learner has opened
    /// every hint or asked to be shown, so the ring does not give the answer.
    pub(in crate::app) fn learn_point_hidden(&self) -> bool {
        let Some(run) = self.learn.run.as_ref() else {
            return false;
        };
        let Some(step) = run.step() else {
            return false;
        };
        let total = step.hints(self.learn.lang).len();
        if run.lesson().kind != novo_learn::Kind::Challenge || total == 0 {
            return false;
        }
        let key = (run.lesson().id.clone(), step.id.clone());
        if self.learn.point_asked.as_ref() == Some(&key) {
            return false;
        }
        let opened = if self.learn.hints_for == step.id {
            self.learn.hints_shown
        } else {
            0
        };
        opened < total
    }

    /// When a step opens, brings its canvas target into view and switches
    /// to its page (a target says `view = "keep"` to stay put).
    fn learn_reveal(&mut self) {
        let Some(run) = self.learn.run.as_ref() else {
            return;
        };
        let Some(step) = run.step() else {
            return;
        };
        let key = (run.lesson().id.clone(), step.id.clone());
        if self.learn.revealed.as_ref() == Some(&key) {
            self.learn_jump_again();
            return;
        }
        self.learn.revealed = Some(key);
        self.learn.refused_wire = None;
        self.learn.jump = None;
        self.wb.emc_sch.reveal = None;
        self.cabinet.emc.reveal = None;
        self.emc.reveal = None;
        self.wb.live.plc.reveal = None;
        self.learn.flash_until = Some(Instant::now() + Duration::from_millis(1500));
        let Some(target) = step.point.clone() else {
            return;
        };
        let step_target = target.clone();
        self.learn.rules_reveal = step_target
            .ui
            .as_ref()
            .is_some_and(|ui| ui.ids().contains(&"rules.page_kind"));
        // The heat panel scrolls: a button the step points at comes into view. Set before the
        // hidden-target return: the button often only appears after a run, and the reveal
        // waits for it.
        self.cabinet.heat.reveal = step_target.ui.as_ref().and_then(|ui| {
            let ids = ui.ids();
            [
                "heat.simulate",
                "heat.cooling_advice",
                "heat.cooling_whatif",
                "heat.cooler_layout",
            ]
            .into_iter()
            .find(|id| ids.contains(id))
        });
        // The Safety window scrolls: a validation control the step points at comes into view.
        if let Some(win) = self.wb.engineering.safety.as_mut() {
            let target = step_target.ui.as_ref().and_then(|ui| {
                let ids = ui.ids();
                crate::app::safety::REVEALED
                    .into_iter()
                    .find(|id| ids.contains(id))
            });
            // Scroll once per step, not on every frame: the person's own scrolling stays.
            let state = &mut win.bound.validation;
            if state.revealed_for != target {
                state.revealed_for = target;
                state.reveal = target;
            }
        }
        if self.learn_point_hidden() {
            return;
        }
        // The PLC program window scrolls: the button the step points at comes into view.
        self.wb.live.plc.reveal = target
            .ui
            .as_ref()
            .and_then(|ui| ui.ids().into_iter().find(|id| id.starts_with("plc.")))
            .map(str::to_owned);
        // The door form sits below the plate fields: scroll to what the step
        // points at, so the ring is not drawn around a clipped control.
        if let Some(ui) = &target.ui {
            let ids = ui.ids();
            // The assembly record's items are on its Design tab.
            if (ids.contains(&"assembly.design.temperature") || ids.contains(&"assembly.heat.keep"))
                && let Some(w) = self.wb.engineering.assembly_doc.as_mut()
            {
                w.show_design_tab();
            }
            // The Plant drop-downs sit below the supply fields of the Electrical inputs window.
            if let Some(win) = self.wb.engineering.electrical.as_mut() {
                win.reveal = [
                    "electrical.control_method",
                    "electrical.earthing",
                    "electrical.zone",
                    "electrical.earth_electrode_ohm",
                    "electrical.it_first_fault_ma",
                ]
                .into_iter()
                .find(|id| ids.contains(id));
            }
            if ids.contains(&"cabinet.door.apply") {
                self.cabinet.door.reveal = Some("cabinet.door.apply");
            } else if ids.contains(&"cabinet.door") {
                self.cabinet.door.reveal = Some("cabinet.door");
            }
        }
        // The what-if list is short at 1366x768: its Apply button scrolls into view.
        self.cabinet.heat.whatif.reveal_apply(
            target
                .ui
                .as_ref()
                .is_some_and(|ui| ui.ids().contains(&"heat.whatif.apply")),
        );
        // The EMC panel is short beside the lesson card: its Apply button and
        // class chips scroll into view.
        self.cabinet.emc.reveal = target.ui.as_ref().and_then(|ui| {
            let ids = ui.ids();
            [
                "emc.plate.bonding",
                "emc.plate.shields",
                "emc.hotspot.worst",
                "emc.whatif.before",
                "emc.whatif.after",
                "emc.whatif.apply",
            ]
            .into_iter()
            .find(|id| ids.contains(id))
        });
        self.wb.emc_sch.reveal = target.ui.as_ref().and_then(|ui| {
            let ids = ui.ids();
            [
                "emc.nets.preview",
                "emc.nets.apply",
                "emc.nets.set_control",
                "emc.nets.close",
            ]
            .into_iter()
            .find(|id| ids.contains(id))
        });
        self.emc.reveal = target.ui.as_ref().and_then(|ui| {
            let ids = ui.ids();
            ["emc.check.preview", "emc.check.switch"]
                .into_iter()
                .find(|id| ids.contains(id))
        });
        if target.view == novo_learn::lesson::View::Keep {
            return;
        }
        let Some(spot) = self.learn_canvas_spot(&target) else {
            return;
        };
        if self.current_page != Some(spot.page) {
            self.show_page(spot.page);
        }
        let drop = self.learn_drop_area(spot.page);
        let Some(view) = self.canvas.schematic() else {
            return;
        };
        let mut bounds = novo_canvas::Aabb::new(
            novo_canvas::vec2(spot.min.0 as f32, spot.min.1 as f32),
            novo_canvas::vec2(spot.max.0 as f32, spot.max.1 as f32),
        );
        // A whole device is brought into view by its middle, as a point: the ring is bigger,
        // but the view keeps what stands around it.
        if target
            .at
            .as_ref()
            .is_some_and(|at| at.device.is_some() && at.pin.is_none())
        {
            bounds = novo_canvas::Aabb::new(bounds.center(), bounds.center());
        }
        // Where the step's part is to be dropped stays in view too, ring and all (B7-210):
        // it can lie well off the thing the step points at.
        if let Some(drop) = drop {
            bounds = bounds.union(&drop);
        }
        self.learn.jump = Some(Jump {
            page: spot.page,
            bounds,
            size: view.canvas.viewport.size,
            until: Instant::now() + JUMP_SETTLES,
        });
        show_jump(view, &bounds);
    }

    /// The places on `page` where the step's demonstration drops a part, with room for the
    /// ring drawn round each.
    fn learn_drop_area(&self, page: PageId) -> Option<novo_canvas::Aabb> {
        let step = self.learn.run.as_ref()?.step()?;
        let project = self.backend.document()?.project();
        let page = project.pages().find(|p| p.id == page)?;
        let demo = novo_learn::demo::Demo::for_step(step);
        demo.ops()
            .iter()
            .filter_map(|op| match op {
                novo_learn::demo::DemoOp::Ghost(g)
                    if g.ghost.page == page.name || g.ghost.page == page.title =>
                {
                    let at = novo_canvas::vec2(g.ghost.x as f32, g.ghost.y as f32);
                    let room = novo_canvas::Vec2::splat(RING_ROOM_MM);
                    Some(novo_canvas::Aabb::new(at - room, at + room))
                }
                _ => None,
            })
            .reduce(|a, b| a.union(&b))
    }

    /// The panes open a frame or more after the step: the jump was measured on a canvas as wide
    /// as the window, and what it centred ended up under a pane or past the edge (F8-3). While
    /// the canvas is still changing size, show the same spot again.
    fn learn_jump_again(&mut self) {
        let Some(jump) = self.learn.jump else {
            return;
        };
        if Instant::now() > jump.until {
            self.learn.jump = None;
            return;
        }
        if self.current_page != Some(jump.page) {
            return;
        }
        let Some(view) = self.canvas.schematic() else {
            return;
        };
        let size = view.canvas.viewport.size;
        if size == jump.size {
            return;
        }
        self.learn.jump = Some(Jump { size, ..jump });
        show_jump(view, &jump.bounds);
    }

    /// Where a canvas target is on its page, in millimetres.
    /// What the step's rings point at on the page shown, in page units:
    /// only what the learner can see ringed, never the answer of a step.
    pub(in crate::app) fn learn_pointed_area(&self) -> novo_canvas::Aabb {
        let mut area = novo_canvas::Aabb::EMPTY;
        let Some(run) = self.learn.run.as_ref() else {
            return area;
        };
        let Some(step) = run.step() else {
            return area;
        };
        if run.phase() == novo_learn::Phase::Ticked {
            return area;
        }
        let point = step.point.as_ref().filter(|_| !self.learn_point_hidden());
        for target in point.into_iter().chain(step.note.iter().map(|n| &n.target)) {
            if target.ui.is_some() {
                continue;
            }
            let Some(spot) = self.learn_canvas_spot(target) else {
                continue;
            };
            if self.current_page == Some(spot.page) {
                area = area.union(&novo_canvas::Aabb::new(
                    novo_canvas::vec2(spot.min.0 as f32, spot.min.1 as f32),
                    novo_canvas::vec2(spot.max.0 as f32, spot.max.1 as f32),
                ));
            }
        }
        area
    }

    pub(in crate::app) fn learn_canvas_spot(&self, target: &novo_learn::Target) -> Option<Spot> {
        let project = self.backend.document()?.project();
        let page_named = |name: &str| -> Option<PageId> {
            project
                .pages()
                .find(|p| p.name == name || p.title == name)
                .map(|p| p.id)
        };
        if let Some(area) = &target.area {
            let page = page_named(&area.page)?;
            return Some(Spot {
                page,
                min: (area.x, area.y),
                max: (area.x + area.w, area.y + area.h),
            });
        }
        let at = target.at.as_ref()?;
        if let Some([a, b]) = &at.wire {
            let from = novo_learn::check::pins_named(project, a)
                .into_iter()
                .next()?;
            let to = novo_learn::check::pins_named(project, b)
                .into_iter()
                .next()?;
            let (page, p) = pin_spot(project, from)?;
            let (_, q) = pin_spot(project, to)?;
            return Some(Spot {
                page,
                min: (p.0.min(q.0), p.1.min(q.1)),
                max: (p.0.max(q.0), p.1.max(q.1)),
            });
        }
        if let Some(name) = &at.feed {
            return feed_spot(project, name, self.current_page);
        }
        if at.device.is_none()
            && let Some(pin) = &at.pin
        {
            let found = novo_learn::check::pins_named(project, pin);
            let (page, p) = pin_spot(project, *found.first()?)?;
            return Some(Spot::point(page, p));
        }
        if let Some(device) = &at.device {
            if let Some(pin) = &at.pin {
                let found = novo_learn::check::pins_named(project, &format!("{device}:{pin}"));
                let (page, p) = pin_spot(project, *found.first()?)?;
                return Some(Spot::point(page, p));
            }
            // A device drawn on several pages (a switch and its second contact) is shown on the page
            // the learner is on when it is there: the step before may just have sent them to it.
            let mut drawn: Vec<_> = project
                .symbols()
                .filter(|s| {
                    symbol_tag(project, s.id)
                        .and_then(|t| novo_core::DeviceTag::parse(&t).ok())
                        .is_some_and(|tag| novo_learn::check::tag_matches(&tag, device))
                })
                .collect();
            drawn.sort_by_key(|s| Some(s.page) != self.current_page);
            let symbol = drawn.first()?;
            // The drawn part, so the ring goes round all of it (M2-10). A click on the
            // spot lands in its middle: the origin is the first pin, and a click on a
            // pin starts a wire instead of selecting the part.
            let library = self
                .canvas
                .schematic_ref()
                .map(|v| v.editor.catalog.library());
            if let Some(def) = library.and_then(|l| l.get(&symbol.symbol.0)) {
                let (lo, hi) = novo_editor::row::bounds_on_page(def, &symbol.placement);
                return Some(Spot {
                    page: symbol.page,
                    min: (lo.x, lo.y),
                    max: (hi.x, hi.y),
                });
            }
            let o = symbol.placement.origin;
            return Some(Spot::point(symbol.page, (o.x, o.y)));
        }
        let page = match &at.page {
            Some(name) => page_named(name)?,
            None => self.current_page?,
        };
        Some(Spot::point(page, (at.x?, at.y?)))
    }

    // ------------------------------------------------------------------
    // Starting, moving and ending

    /// Opens a lesson's sample project and starts the lesson at its first
    /// step.
    pub(in crate::app) fn start_lesson(&mut self, id: &str) {
        // The sample project replaces the open one: ask about unsaved
        // changes first, except while the finished version is open: that drawing is the
        // lesson's example, and the learner's own is kept for "Back to my work".
        if self.learn.my_work.is_some() || !self.leave_later(Leaving::Lesson(id.to_owned())) {
            self.start_lesson_now(id);
        }
    }

    /// Keeps a copy of the lesson's drawing, so Continue after a restart has the learner's own
    /// work back. A finished lesson needs none.
    fn learn_keep_drawing(&mut self) {
        if !self.learn_on_own_project() {
            return;
        }
        let (Some(run), Some(document)) = (&self.learn.run, self.backend.document()) else {
            return;
        };
        let id = run.lesson().id.clone();
        if run.phase() == Phase::Finished {
            self.learn.forget_drawing(&id);
            return;
        }
        let revision = document.project().revision();
        if self.learn.kept.as_ref() == Some(&(id.clone(), revision)) {
            return;
        }
        let Some(path) = self.learn.drawing_path(&id) else {
            return;
        };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, document.project().to_json()));
        match written {
            Ok(()) => self.learn.kept = Some((id, revision)),
            Err(e) => log::warn!("could not keep the lesson drawing: {e}"),
        }
    }

    /// The saved drawing of a lesson that is part way, to open in place of its sample.
    fn learn_saved_drawing(&self, lesson: &novo_learn::Lesson) -> Option<Project> {
        if !self.learn.progress.part_way(lesson) {
            return None;
        }
        let text = std::fs::read_to_string(self.learn.drawing_path(&lesson.id)?).ok()?;
        Project::from_json(&text).ok()
    }

    /// The open project is the sample a lesson opened and has no file: changing lesson or
    /// restarting replaces it without a "Save changes?" question, as nothing in it is the
    /// learner's own work.
    pub(in crate::app) fn in_lesson_sandbox(&self) -> bool {
        self.learn.run.is_some() && self.project_path.is_none() && !self.learn.away
    }

    pub(in crate::app) fn start_lesson_now(&mut self, id: &str) {
        self.learn.stuck_on = None;
        self.learn.macro_parameters.clear();
        let Some(entry) = self.learn.catalog.get(id).cloned() else {
            self.job_flag(
                "learn.open",
                true,
                "Lesson not found",
                format!("There is no lesson `{id}`."),
                None,
            );
            return;
        };
        // Opening a lesson replaces the open project (after the question
        // about unsaved changes); the notice below says where to find it.
        let left = self.left_behind();
        // Messages about the work before are not about this lesson (B6-13).
        self.dismiss_toasts();
        // An example still building for something else is dropped: this lesson's project replaces it.
        self.example_job = None;
        // A lesson starts with heat off, so that no panel opens and no run starts by itself
        // (B7-78). Elsewhere the choice stays with the person.
        self.cabinet.heat.on = false;
        // The findings of the plant before are not about this one (PC2-287). A lesson that
        // wants the review opens it again.
        self.wb.engineering.design_review = None;
        self.learn.opening = true;
        let saved = self.learn_saved_drawing(&entry.lesson);
        self.learn.resuming = saved.is_some();
        let opened = match saved {
            Some(project) => self.open_saved_drawing(project),
            None => self.open_lesson_project(&entry),
        };
        self.learn.opening = false;
        if let Err(why) = opened {
            self.job_flag(
                "learn.open",
                true,
                "Lesson did not open",
                format!("Could not open lesson {}: {why}", entry.lesson.title),
                None,
            );
            return;
        }
        self.job_ok("learn.open");
        // An example builds on a worker in the real app: the lesson starts when it lands.
        // The live view and PLC of the drawing being left stop now, so they do not run beside
        // the build (walk B7-267: 50 s with them on, under 10 s without).
        if self.example_job.is_some() {
            self.wb.live = Default::default();
            self.wb.plc = Default::default();
        }
        if let Some(job) = self.example_job.as_mut() {
            job.lesson = Some((id.to_owned(), left));
            return;
        }
        self.finish_lesson_start(id, left);
    }

    /// Closes every window group, so a lesson starts clean: the learner's own project is replaced
    /// by the lesson's, and what was open belonged to it.
    pub(in crate::app) fn reset_workspace_for_lesson(&mut self) {
        self.wb.sheet_windows = Default::default();
        let recipes = self.take_edited_recipes();
        self.wb.interop = Default::default();
        self.wb.interop.describe = recipes;
        self.wb.shell = Default::default();
        self.wb.changes_ui = Default::default();
        self.wb.parts_ui = Default::default();
        self.wb.plc = Default::default();
        self.wb.sim_windows = Default::default();
        self.wb.project = Default::default();
        self.wb.revisions = Default::default();
        // The macro windows keep their libraries (the person's own and the company folder).
        self.wb.macro_windows.browser.open = false;
        self.wb.macro_windows.save = None;
        self.wb.macro_windows.place.open = false;
        self.wb.macro_windows.editor.open = false;
        self.wb.emc_sch = Default::default();
        self.wb.live = Default::default();
        self.wb.device_table = None;
        self.wb.floor_plan = false;
        // Ask Claude and its settings, the Enclosures editor, the Size tab and the other side
        // tabs of the Cabinet, the Hot spots view and layers (R2CC-7).
        self.wb.assistant.open = false;
        self.wb.assistant.close_settings();
        self.sizing.editor_open = false;
        super::cabinet::side_tabs::set(&mut self.cabinet, &mut self.sizing, None);
        self.cabinet.emc = Default::default();
        self.view3d.emc = Default::default();
        self.wb.inspector = Default::default();
    }

    /// The second half of starting a lesson, once its project is open.
    pub(in crate::app) fn finish_lesson_start(&mut self, id: &str, left: Option<String>) {
        let Some(entry) = self.learn.catalog.get(id).cloned() else {
            return;
        };
        if let Some(name) = &entry.lesson.page
            && let Some(page) = self.backend.document().and_then(|d| {
                d.project()
                    .pages()
                    .find(|p| p.name == *name || p.title == *name)
                    .map(|p| p.id)
            })
        {
            self.show_page(page);
        }
        // Keys work on the drawing as soon as the lesson opens, without a click on it.
        if let Some(view) = self.canvas.schematic() {
            view.grab_keys();
        }
        // A lesson starts with the page list, not the Problems list left over from
        // the Review layout or an earlier session (SO-44, SO-46, SO-51): a lesson
        // that needs the Problems list opens it itself.
        if self.slot == super::layout_presets::Slot::Review {
            self.open_slot(super::layout_presets::Slot::Draw);
        }
        if self.outline_mode == super::OutlineMode::Issues {
            self.outline_mode = super::OutlineMode::Pages;
        }
        // What the lesson before left on screen does not carry over (walk RW-74, RW-101): a
        // drawer that was open closes, and a lesson that names no page starts on the schematic,
        // not in the Reports, Cabinet or 3D workspace the learner last visited (R2B34-8,
        // R2B35-5, R2B39-7).
        self.wb.drawer = None;
        self.reset_motor_curves();
        // Nor do the numbering and renumber windows (B5-29, B5-79).
        self.wb.engineering.numbering = None;
        self.wb.engineering.number_prompt = None;
        self.wb.engineering.device_renumber = None;
        self.wb.terminal_edit.window = None;
        // One rule: a lesson starts with a clean workspace (B5-29, B7-27, R2CC-7, build 8).
        // Every window group, the compare marks and the view overlays the lesson before (or the
        // learner's own work) left open are closed; the lesson opens what it needs itself. A new
        // window state goes in one of these groups and is covered; the test
        // `a_lesson_starts_with_every_window_group_closed` lists them.
        self.reset_workspace_for_lesson();
        if self.workspace() != Workspace::Schematic {
            self.switch_workspace(Workspace::Schematic);
        }
        // A lesson begins with nothing picked and no rules panel left open by the lesson before
        // (F31-1): a step such as "Click -K1" or "Click Rules" must not tick from a leftover.
        self.cabinet.view.selection.clear();
        self.cabinet.plate_card = false;
        self.cabinet.rules.editor_open = false;
        self.learn.flyout_cleared = None;
        self.learn.project_name = self.project_name();
        // Neither do the Rails and ducts and Routes windows (R2B30-7, R2B31-7, R2B33-8).
        self.cabinet.rails.open = false;
        self.cabinet.rails.selected = None;
        self.cabinet.routes = false;
        // Nor do the live view and the PLC overview of the lesson before (B7-262).
        if self.wb.live.on {
            self.toggle_live();
        }
        self.wb.plc.overview = false;
        let resuming = std::mem::take(&mut self.learn.resuming);
        // Lessons were written against the drawing without the planning values the shipped
        // examples now carry, and a Calculations gate must start open: the learner supplies the
        // numbers (walk row AC-12). A resumed drawing is the learner's own, numbers and all.
        if !resuming && let Some(doc) = self.backend.document_mut() {
            let _ = novo_examples::calc_inputs::strip(doc);
            doc.mark_saved();
            doc.clear_history();
        }
        self.learn.run = Some(if resuming {
            self.learn.progress.run_for(entry.lesson.clone())
        } else {
            Run::new(entry.lesson.clone())
        });
        self.learn.away = false;
        self.learn.checks_asked = false;
        self.learn.gates = None;
        self.learn.faults_dropped = false;
        self.learn.restore_live = resuming;
        self.learn.kept = None;
        self.show_lesson_page();
        // The drawing kept for "Back to my work" belonged to the lesson before.
        self.learn.my_work = None;
        self.learn_mark_project();
        self.learn.planted = None;
        self.learn.log_step = None;
        self.learn.log_open = None;
        self.learn.log_marked.clear();
        self.wb.live.measure.reset();
        if std::mem::take(&mut self.learn.planted_any) {
            self.wb.live.defects.repair_all();
        }
        self.learn.point_asked = None;
        self.learn.helped = false;
        self.learn.predicted = None;
        self.learn.first_answers.clear();
        self.learn.hints_for.clear();
        self.learn.hints_shown = 0;
        self.learn.hidden = false;
        self.learn.window = false;
        self.learn.filter.clear();
        // A search typed in the lesson before would hide what this one asks for (RW-98).
        self.page_filter.clear();
        self.wb.macro_windows.browser.query.clear();
        // Nor do the macro windows: docked, they squeeze the Learn card (B7-91).
        self.wb.macro_windows.browser.open = false;
        self.wb.macro_windows.place.open = false;
        self.wb.macro_windows.place.ghost = None;
        self.wb.macro_windows.editor.open = false;
        self.wb.macro_windows.save = None;
        self.learn.confirm_restart = false;
        self.learn.revealed = None;
        #[cfg(test)]
        {
            self.learn.ticked_at = None;
        }
        self.learn.record();
        self.settings.onboarding.dismissed = true;
        if let Some(left) = left {
            self.message(Level::Info, format!("Opened the lesson. {left}"));
        }
        if resuming {
            // Said after the other notice, so it is the one on top: a drawing that is not the
            // fresh example must not be a surprise (build 8 walk).
            let note = self.learn.say("lesson_resumed");
            self.message(Level::Info, note);
        }
    }

    /// Shows the page a lesson starts on, once its project is open.
    pub(in crate::app) fn show_lesson_page(&mut self) {
        let Some(name) = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.lesson().page.clone())
        else {
            return;
        };
        if let Some(page) = self.backend.document().and_then(|d| {
            d.project()
                .pages()
                .find(|p| p.name == name || p.title == name)
                .map(|p| p.id)
        }) {
            self.show_page(page);
        }
    }

    /// What became of the open project when something else replaces it: a
    /// sentence for the notice, or `None` when there was nothing to keep.
    fn left_behind(&self) -> Option<String> {
        self.backend.document()?;
        if self.project_path.is_some() {
            let name = self.project_name()?;
            Some(format!(
                "\u{201c}{name}\u{201d} is saved: File > Open > Recent."
            ))
        } else if self.backend.is_dirty() {
            Some("Your unsaved project is kept: start screen, UNSAVED.".to_owned())
        } else {
            None
        }
    }

    /// The card's Continue: the card back on a lesson still under way.
    pub(in crate::app) fn continue_lesson(&mut self) {
        self.learn.hidden = false;
        self.learn.window = false;
    }

    /// Opens a lesson's kept drawing as the lesson's sample was opened: untitled and clean.
    fn open_saved_drawing(&mut self, project: Project) -> Result<(), String> {
        self.backend
            .new_project_from(project)
            .map_err(|e| e.to_string())?;
        self.project_path = None;
        self.current_page = None;
        self.document_replaced();
        self.fix_current_page();
        if let Some(doc) = self.backend.document_mut() {
            doc.mark_saved();
        }
        Ok(())
    }

    fn open_lesson_project(&mut self, entry: &Entry) -> Result<(), String> {
        let lesson = &entry.lesson;
        let title = self.learn.say_with(
            "lesson_project",
            &[("title", lesson.title(self.learn.lang))],
        );
        match &entry.project {
            None => return Err("its sample project is missing".to_owned()),
            Some(ProjectRef::Example) => {
                self.open_example();
                return Ok(());
            }
            Some(ProjectRef::Gallery(id)) => {
                match id.as_str() {
                    "roller-door" => self.open_door_example(),
                    "roller-door-terminals" => {
                        self.open_door_example();
                        let mut project = self
                            .backend
                            .document()
                            .ok_or("the roller door did not open")?
                            .project()
                            .clone();
                        novo_examples::terminal_sample::add_to(&mut project)
                            .map_err(|e| e.to_string())?;
                        self.backend
                            .new_project_from(project)
                            .map_err(|e| e.to_string())?;
                        self.document_replaced();
                        self.fix_current_page();
                        if let Some(document) = self.backend.document_mut() {
                            document.mark_saved();
                        }
                    }
                    // The other shipped examples, by their registry ids
                    // (`kopercad-cli example list`): the capstones and the
                    // machine courses start from the larger machines.
                    "motor-starter-live" => self.open_live_demo_example(),
                    "hoist-basic" => self.open_hoist_basic_example(),
                    "estop-machine" => self.open_estop_machine_example(),
                    "conveyor-line" => self.open_conveyor_example(),
                    "bottle-filling-line" => self.open_filling_example(),
                    "ventilation-unit" => self.open_ventilation_example(),
                    "water-treatment-plant" => self.open_water_example(),
                    "production-hall-mcc" => self.open_hall_example(),
                    "motor-control-centre" => self.open_mcc_example(),
                    "pump-station" => self.open_pump_example(),
                    "plc-cabinet" => self.open_plc_example(),
                    "emc" => self.open_emc_example(),
                    "site-plant" => self.open_site_example(),
                    "process-site" => self.open_process_site_example(),
                    "motor-starter" => self.open_example(),
                    novo_examples::gallery::TIGHT_DOOR_ID => self.open_tight_door_example(),
                    "template-pump-station" => {
                        self.new_plant_project(crate::app::template::plants::PlantOptions::new(
                            crate::app::template::plants::Plant::PumpStation,
                        ));
                        // A lesson's sample is not the learner's work: no unsaved question
                        // when the next lesson opens.
                        if let Some(document) = self.backend.document_mut() {
                            document.mark_saved();
                        }
                    }
                    "template-motor-control-centre" => {
                        self.new_plant_project(crate::app::template::plants::PlantOptions::new(
                            crate::app::template::plants::Plant::ControlCentre,
                        ));
                        // A lesson's sample is not the learner's work: no unsaved question
                        // when the next lesson opens.
                        if let Some(document) = self.backend.document_mut() {
                            document.mark_saved();
                        }
                    }
                    // An example an installed add-on carries (the crane kit's lessons start from
                    // its crane examples).
                    other => {
                        let found = self
                            .wb
                            .addons
                            .examples
                            .iter()
                            .find(|e| e.id == other)
                            .map(|e| e.addon.clone());
                        match found {
                            Some(addon) => self.open_addon_example(&addon, other),
                            None => return Err(format!("no shipped example `{other}`")),
                        }
                    }
                }
                return Ok(());
            }
            Some(ProjectRef::Blank) => self
                .backend
                .new_project(&title)
                .map_err(|e| e.to_string())?,
            Some(ProjectRef::File(path)) => {
                let text = self
                    .learn
                    .file(path)
                    .ok_or_else(|| format!("{path} is missing"))?;
                let mut project = Project::from_json(text).map_err(|e| format!("{path}: {e}"))?;
                project
                    .transact("Lesson", |tx| tx.set_info(|info| info.name = title.clone()))
                    .map_err(|e| e.to_string())?;
                self.backend
                    .new_project_from(project)
                    .map_err(|e| e.to_string())?;
            }
        }
        self.project_path = None;
        self.current_page = None;
        self.document_replaced();
        self.fix_current_page();
        if let Some(doc) = self.backend.document_mut() {
            doc.mark_saved();
        }
        Ok(())
    }

    /// A different project was opened: the lesson and its card stay (a lesson may ask to open a
    /// file, read-only say), and the drawing kept for resuming is no longer touched. Closing the
    /// project ends the lesson in `learn_step`.
    pub(in crate::app) fn learn_project_changed(&mut self) {
        // Another drawing of the lesson (saved earlier, say) is measured afresh.
        if self.learn_on_own_project() {
            self.learn.gates = None;
        }
        if !self.learn.opening && self.learn.run.is_some() {
            self.learn.away = true;
            self.learn.my_work = None;
            // A lesson's faults never reach the other project.
            self.learn.faults_dropped |= self.wb.live.defects.any_masked();
            self.wb.live.measure.reset();
            if std::mem::take(&mut self.learn.planted_any) {
                self.wb.live.defects.repair_all();
            }
        }
    }

    /// Whether the project on screen is the learner's own drawing of the running lesson: not the
    /// finished version, not a review project, not an example or another file. The drawing
    /// says so itself ([`Self::learn_mark_project`]), so it still does when saved and reopened.
    pub(in crate::app) fn learn_on_own_project(&self) -> bool {
        let (None, Some(run), Some(document)) = (
            &self.learn.my_work,
            &self.learn.run,
            self.backend.document(),
        ) else {
            return false;
        };
        document
            .project()
            .info()
            .addon_data
            .get(LESSON_MARK, "id")
            .is_some_and(|block| block.text == run.lesson().id)
    }

    /// Writes into the drawing on screen that it is the running lesson's, without an undo step
    /// or an unsaved change.
    pub(in crate::app) fn learn_mark_project(&mut self) {
        let Some(id) = self.learn.run.as_ref().map(|r| r.lesson().id.clone()) else {
            return;
        };
        if self.learn_on_own_project() {
            return;
        }
        let Some(document) = self.backend.document_mut() else {
            return;
        };
        let was_saved = !document.is_dirty();
        let block = novo_core::AddonBlock {
            format: 1,
            text: id,
        };
        if let Err(e) =
            document.transact("Lesson", |tx| tx.set_addon_block(LESSON_MARK, "id", block))
        {
            log::warn!("could not mark the lesson drawing: {e}");
            return;
        }
        if was_saved {
            document.mark_saved();
            document.clear_history();
        }
    }

    /// While set, opening a project does not end the running lesson: the
    /// Design review window opens its flawed project in the middle of a
    /// lesson (KOP-401), as a lesson's own project open does.
    pub(in crate::app) fn learn_keep_through_open(&mut self, on: bool) {
        self.learn.opening = on;
    }

    fn learn_end(&mut self) {
        if self.learn.run.is_some() {
            self.learn.record();
            // What the lesson's work said (a refusal) is over with it (B6-13).
            self.dismiss_toasts();
        }
        self.learn.run = None;
        self.learn.planted = None;
        self.learn.log_step = None;
        self.learn.log_open = None;
        self.learn.log_marked.clear();
        self.wb.live.measure.reset();
        if std::mem::take(&mut self.learn.planted_any) {
            self.wb.live.defects.repair_all();
        }
        self.learn.hidden = false;
        self.learn.checks_asked = false;
        self.learn.confirm_restart = false;
        self.learn.my_work = None;
        self.learn.revealed = None;
        #[cfg(test)]
        {
            self.learn.ticked_at = None;
        }
        self.learn.hints_for.clear();
        self.learn.hints_shown = 0;
        self.learn.point_asked = None;
        self.learn.helped = false;
        self.learn.predicted = None;
        self.learn.first_answers.clear();
    }

    /// Keeps the learner's note on the open step, in the progress file.
    pub(in crate::app) fn learn_set_note(&mut self, text: &str) {
        let Some(run) = self.learn.run.as_ref() else {
            return;
        };
        let Some(step) = run.step() else {
            return;
        };
        let (lesson, step) = (run.lesson().id.clone(), step.id.clone());
        self.learn.progress.set_note(&lesson, &step, text);
        self.learn.save();
    }

    /// The card's Hint: opens the next hint of the open step.
    pub(in crate::app) fn learn_open_hint(&mut self) {
        let Some(step) = self.learn.run.as_ref().and_then(|r| r.step()) else {
            return;
        };
        let (id, total) = (step.id.clone(), step.hints(self.learn.lang).len());
        if self.learn.hints_for != id {
            self.learn.hints_for = id;
            self.learn.hints_shown = 0;
        }
        self.learn.hints_shown = (self.learn.hints_shown + 1).min(total);
    }

    /// "Do it for me" did something: the card says so, and the run does not count for a
    /// certificate.
    fn learn_mark_helped(&mut self) {
        self.learn.helped = true;
        if let Some(run) = self.learn.run.as_mut() {
            run.mark_helped();
        }
    }

    /// The card's Skip: does the step for the learner when its `solve` is
    /// something the editor can carry out, so the steps after it still find
    /// their parts, then moves on. A step that cannot be done for them is
    /// skipped as before.
    pub(in crate::app) fn learn_skip(&mut self, ctx: &egui::Context) {
        if self.learn.hand.is_some() {
            return;
        }
        let here = self.learn_here();
        // The card offered "Skip step" (no solve, a manual step, or one it could not do).
        let ops = if here.is_some() && self.learn.stuck_on == here {
            Vec::new()
        } else {
            self.learn
                .run
                .as_ref()
                .and_then(|r| r.step())
                .filter(|s| s.manual.is_none())
                .map(|s| s.solve.clone())
                .unwrap_or_default()
        };
        if let Some(hand) = here.clone().and_then(|h| hand::Hand::for_step(&ops, h)) {
            self.learn.hand = Some(hand);
            self.learn.stuck_on = here;
            self.learn_mark_helped();
            ctx.request_repaint();
            return;
        }
        let mut applied = false;
        for op in &ops {
            // Escape only closes whatever is open for the next click; the edits here need no click.
            if matches!(op, novo_learn::lesson::SolveOp::Key(k) if k.key == "Escape" && k.hold.is_none())
            {
                continue;
            }
            match self.solve_op(ctx, op) {
                Some(Ok(())) => {
                    applied = true;
                    // The next op may select or delete what this one made: the drawn
                    // scene hears of it now, not on the next frame.
                    self.with_editor(|_, _| ());
                }
                Some(Err(why)) => {
                    let said = if applied {
                        "Did part of this step"
                    } else {
                        "Could not do this step"
                    };
                    self.job_flag("learn.skip", false, said, &why, None);
                    break;
                }
                None => break,
            }
        }
        if applied {
            self.learn_mark_helped();
            self.learn_step(ctx);
        }
        // The step may have ticked and moved on already: never press on into the next one.
        if self.learn_here() != here {
            return;
        }
        let ticked = self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.phase() == Phase::Ticked);
        if ticked {
            self.learn_move(Move::Next);
        } else if ops.is_empty()
            || self
                .learn
                .run
                .as_ref()
                .and_then(|r| r.step())
                .is_none_or(|s| s.expect.is_none())
        {
            self.learn_move(Move::Skip);
        } else {
            // Never skip in silence: stay, and let the card say so. A check that needs a
            // frame to see the change still ticks, and then the card moves on.
            self.learn.stuck_on = here;
            self.learn.pressed_do_it = Some(Instant::now());
        }
    }

    /// Whether "Do it for me" is still at work with the pointer.
    #[cfg(test)]
    pub(in crate::app) fn learn_hand_busy(&self) -> bool {
        self.learn.hand.is_some()
    }

    /// The running lesson and its open step.
    pub(in crate::app) fn learn_here(&self) -> Option<(String, String)> {
        let run = self.learn.run.as_ref()?;
        Some((run.lesson().id.clone(), run.step()?.id.clone()))
    }

    /// A lesson is running on the drawing it opened itself and nobody saved
    /// to a file: the drawing is a scratch page, with nothing worth saving.
    pub(in crate::app) fn learn_on_scratch(&self) -> bool {
        self.learn.run.is_some() && self.project_path.is_none()
    }

    /// The Done card's way back to a skipped step: the run walks back to it.
    pub(in crate::app) fn learn_back_to(&mut self, index: usize) {
        let steps = self
            .learn
            .run
            .as_ref()
            .map_or(0, |r| r.index().saturating_sub(index));
        for _ in 0..steps {
            self.learn_move(Move::Back);
        }
    }

    /// For the lesson that ends a course: the line saying so, and the button that opens the
    /// next course of the same programme (B5-42).
    pub(in crate::app) fn learn_course_end(
        &self,
        id: &str,
    ) -> (Option<String>, Option<(String, String)>) {
        let learn = &self.learn;
        let drafts = learn.show_drafts;
        let path_of = |course: &novo_learn::Course| {
            let wanted = course.path.as_deref()?;
            learn.catalog.paths.iter().find(|p| p.id == wanted)
        };
        for programme in &learn.catalog.programmes {
            for (i, course) in programme.courses.iter().enumerate() {
                let Some(path) = path_of(course) else {
                    continue;
                };
                let last = learn.catalog.path_lessons(path, drafts).last();
                if last.is_none_or(|e| e.lesson.id != id) {
                    continue;
                }
                // "Course finished" only when every lesson of it is done (B7-492).
                let sum = learn
                    .catalog
                    .course_summary(&learn.progress, course, drafts);
                if sum.done < sum.total {
                    return (None, None);
                }
                let done = learn.say_with("course_done", &[("title", course.title(learn.lang))]);
                let next = programme.courses[i + 1..].iter().find_map(|c| {
                    let first = learn.catalog.path_lessons(path_of(c)?, drafts).next()?;
                    let label = learn.say_with("next_course", &[("title", c.title(learn.lang))]);
                    Some((first.lesson.id.clone(), label))
                });
                return (Some(done), next);
            }
        }
        (None, None)
    }

    /// The lesson of its course to do after this one: the first not done that comes later in
    /// the first programme course holding the lesson (B7-502). `None` when nothing is left.
    pub(in crate::app) fn learn_next_in_course(&self, id: &str) -> Option<String> {
        let learn = &self.learn;
        let drafts = learn.show_drafts;
        let lessons = learn
            .catalog
            .programmes
            .iter()
            .flat_map(|p| p.courses.iter())
            .find_map(|course| {
                let wanted = course.path.as_deref()?;
                let path = learn.catalog.paths.iter().find(|p| p.id == wanted)?;
                let lessons: Vec<_> = learn.catalog.path_lessons(path, drafts).collect();
                lessons.iter().any(|e| e.lesson.id == id).then_some(lessons)
            })?;
        lessons
            .iter()
            .skip_while(|e| e.lesson.id != id)
            .skip(1)
            .find(|e| learn.progress.standing(&e.lesson) != novo_learn::Standing::Completed)
            .map(|e| e.lesson.id.clone())
    }

    /// Where a lesson's course is: the level and the course the learner last had selected, else
    /// the first holding it (a level's capstone or self-check has no course), else the course
    /// an add-on brings, which stands in no level.
    pub(in crate::app) fn learn_course_of(&self, id: &str) -> Option<CourseAt> {
        let learn = &self.learn;
        let holds = |course: &novo_learn::Course| {
            course
                .path
                .as_deref()
                .and_then(|wanted| learn.catalog.paths.iter().find(|p| p.id == wanted))
                .is_some_and(|path| {
                    learn
                        .catalog
                        .path_lessons(path, learn.show_drafts)
                        .any(|e| e.lesson.id == id)
                })
        };
        let mut first = None;
        for programme in &learn.catalog.programmes {
            for (i, course) in programme.courses.iter().enumerate() {
                if !holds(course) {
                    continue;
                }
                let found = CourseAt::Level(programme.id.clone(), Some(i));
                if learn.programme.as_deref() == Some(programme.id.as_str())
                    && learn.space_sel == Some(i)
                {
                    return Some(found);
                }
                first.get_or_insert(found);
            }
        }
        first
            .or_else(|| {
                learn
                    .catalog
                    .programmes
                    .iter()
                    .find(|p| p.capstone.iter().chain(&p.selfcheck).any(|l| l == id))
                    .map(|p| CourseAt::Level(p.id.clone(), None))
            })
            .or_else(|| {
                // Only a lesson that did not ship with the program: the shipped reading paths
                // outside the levels are not courses.
                let shipped = format!("{id}/lesson.toml");
                if EMBEDDED_LESSONS.iter().any(|(key, _)| *key == shipped) {
                    return None;
                }
                let path = learn.catalog.paths.iter().find(|path| {
                    learn
                        .catalog
                        .path_lessons(path, learn.show_drafts)
                        .any(|e| e.lesson.id == id)
                })?;
                Some(CourseAt::Path(path.id.clone()))
            })
    }

    /// The finished card's "Course overview": the level page with that course selected.
    pub(in crate::app) fn learn_overview(&mut self) {
        let Some(id) = self.learn.running().map(str::to_owned) else {
            return;
        };
        match self.learn_course_of(&id) {
            Some(CourseAt::Level(programme, course)) => {
                self.open_learn_level(&programme);
                self.learn.space_sel = course;
            }
            Some(CourseAt::Path(path)) => self.open_learn_path(&path),
            None => {}
        }
    }

    /// Back, Skip and Next, from the card or the commands.
    pub(in crate::app) fn learn_move(&mut self, how: Move) {
        let Some(run) = self.learn.run.as_mut() else {
            return;
        };
        let moved = match how {
            Move::Next => run.advance(),
            Move::Back => run.back(),
            Move::Skip => run.skip(),
        };
        if moved {
            self.learn.stuck_on = None;
            self.learn.pressed_do_it = None;
            #[cfg(test)]
            {
                self.learn.ticked_at = None;
            }
            if self
                .learn
                .run
                .as_ref()
                .is_some_and(|r| r.phase() == Phase::Finished)
            {
                self.learn_leave_tool();
                self.learn_cheer();
            }
            self.learn.record();
        }
    }

    /// The lesson is over: the wire (or place) tool its last steps left on must not stay on
    /// under the Done card.
    fn learn_leave_tool(&mut self) {
        if let Some(view) = self.canvas.schematic() {
            view.editor.leave_tool();
        }
    }

    /// "Open finished version": the lesson's finished drawing opens as a
    /// project of its own, as a lesson's sample project does. The lesson is
    /// done when it was on its last step. Returns whether it opened.
    pub(in crate::app) fn learn_open_finished(&mut self) -> bool {
        let Some(run) = self.learn.run.as_mut() else {
            return false;
        };
        let lesson = run.lesson().clone();
        let Some(path) = self
            .learn
            .catalog
            .get(&lesson.id)
            .and_then(|e| e.finished.clone())
        else {
            return false;
        };
        let last = run.index() + 1 >= run.progress().1;
        if last && run.can_advance() {
            run.advance();
            // The Done card is showing, so the lesson is done: record it (B7-494).
            self.learn.record();
        }
        let title = self.learn.say_with(
            "finished_project",
            &[("title", lesson.title(self.learn.lang))],
        );
        self.learn.project_name = Some(title.clone());
        // The learner's own drawing is kept so the card can lead back to it.
        let mine = self.learn.my_work.take().or_else(|| {
            self.backend
                .document()
                .map(|d| (d.project().clone(), self.project_path.clone()))
        });
        self.learn.opening = true;
        let opened = (|| -> Result<(), String> {
            let text = self
                .learn
                .file(&path)
                .ok_or_else(|| format!("{path} is missing"))?;
            let mut project = Project::from_json(text).map_err(|e| format!("{path}: {e}"))?;
            project
                .transact("Lesson", |tx| tx.set_info(|info| info.name = title.clone()))
                .map_err(|e| e.to_string())?;
            self.backend
                .new_project_from(project)
                .map_err(|e| e.to_string())?;
            self.project_path = None;
            self.current_page = None;
            self.document_replaced();
            self.fix_current_page();
            if let Some(doc) = self.backend.document_mut() {
                doc.mark_saved();
            }
            Ok(())
        })();
        self.learn.opening = false;
        if let Err(why) = opened {
            self.job_flag(
                "learn.finished",
                true,
                "Finished version not opened",
                format!("Could not open the finished version: {why}"),
                None,
            );
            self.learn.my_work = mine;
            return false;
        }
        // The lesson stays open (its card says how to get back); only the
        // drawing on the page changes.
        self.learn.my_work = mine;
        true
    }

    /// The card's Back to my work: the learner's own drawing returns.
    pub(in crate::app) fn learn_back_to_my_work(&mut self) -> bool {
        let Some((project, path)) = self.learn.my_work.take() else {
            return false;
        };
        // The lesson stays open while the drawing is swapped.
        self.learn.opening = true;
        let replaced = self.backend.new_project_from(project);
        if replaced.is_ok() {
            self.project_path = path;
            self.current_page = None;
            self.document_replaced();
            self.fix_current_page();
        }
        self.learn.opening = false;
        if let Err(why) = replaced {
            self.message(
                Level::Warning,
                format!("Could not return to your drawing: {why}"),
            );
            return false;
        }
        true
    }

    /// The card's Restart lesson button. An unfinished lesson asks first (the question is drawn
    /// under the step); a finished card has no such question and nothing to lose, so it restarts
    /// at once (the button used to set the flag and do nothing).
    pub(in crate::app) fn learn_restart_pressed(&mut self) {
        let finished = self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.phase() == novo_learn::Phase::Finished);
        if finished {
            self.learn_restart();
        } else {
            self.learn.confirm_restart = true;
        }
    }

    /// Restart lesson: a fresh copy of the sample project and no progress.
    pub(in crate::app) fn learn_restart(&mut self) {
        let Some(id) = self.learn.running().map(str::to_owned) else {
            return;
        };
        self.learn.progress.reset(&id);
        self.learn.forget_drawing(&id);
        self.start_lesson(&id);
    }

    /// The pointer flashes again.
    pub(in crate::app) fn learn_show_me(&mut self) {
        // Being shown where it is, in a challenge, means it was not found.
        if self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.lesson().kind == novo_learn::Kind::Challenge)
        {
            self.learn.helped = true;
        }
        self.learn.point_asked = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step().map(|s| (r.lesson().id.clone(), s.id.clone())));
        self.learn.flash_until = Some(Instant::now() + Duration::from_millis(2500));
        self.learn.revealed = None;
        self.learn_start_demo();
    }

    /// A lesson picked in the command field: resume it when it is the one
    /// on the card, else start it.
    pub(in crate::app) fn learn_run_command_lesson(&mut self, id: &str) {
        if self.learn.running() == Some(id) {
            self.continue_lesson();
        } else {
            self.start_lesson(id);
        }
    }

    /// `help.learn`, with or without a word to look for, and the
    /// `learn.*` commands.
    pub(in crate::app) fn learn_run_command(&mut self, id: &str, argument: Option<&str>) {
        let needs_lesson = matches!(
            id,
            "learn.next" | "learn.back" | "learn.restart" | "learn.close"
        );
        if needs_lesson && self.learn.run.is_none() {
            self.message(Level::Info, "No lesson is open. Start one from Learn.");
            return;
        }
        // My progress and Review would stay on top of what is asked for.
        if id == "help.learn" {
            self.learn.review_open = false;
            self.learn.progress_open = false;
        }
        match id {
            "help.learn" => match argument.map(str::trim).filter(|a| !a.is_empty()) {
                Some(words) => match self.learn_best_match(words) {
                    Some(lesson) => self.start_lesson(&lesson),
                    None => {
                        self.learn.filter = words.to_owned();
                        self.learn.window = true;
                    }
                },
                None => {
                    self.learn.window = !self.learn.window;
                    self.learn.only_track = None;
                    self.learn.only_path = None;
                }
            },
            "help.next_lesson" => match self.learn.offered() {
                Some(entry) if self.learn.running() == Some(entry.lesson.id.as_str()) => {
                    self.continue_lesson();
                }
                Some(entry) => self.start_lesson(&entry.lesson.id),
                None => self.learn.window = true,
            },
            "learn.next" => self.learn_move(Move::Next),
            "learn.back" => self.learn_move(Move::Back),
            "learn.restart" => {
                if self.learn.run.is_some() {
                    self.learn_restart_pressed();
                }
            }
            "learn.close" => self.learn.hidden = self.learn.run.is_some(),
            _ => {}
        }
    }

    /// The lesson that best matches some words, among the ones on offer.
    fn learn_best_match(&mut self, words: &str) -> Option<String> {
        let wanted: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let show_drafts = self.learn.show_drafts;
        let mut best: Option<(usize, String)> = None;
        let ids: Vec<(String, String)> = self
            .learn
            .catalog
            .visible(show_drafts)
            .map(|e| {
                let l = &e.lesson;
                let hay = format!("{} {} {} {}", l.id, l.title, l.summary, l.topics.join(" "))
                    .to_lowercase();
                (l.id.clone(), hay)
            })
            .collect();
        for (id, hay) in ids {
            let score = wanted.iter().filter(|w| hay.contains(w.as_str())).count();
            if score == wanted.len() && best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((score, id));
            }
        }
        best.map(|(_, id)| id)
            .filter(|id| !self.learn.is_coming_soon(id))
    }

    /// The last thing in a frame: this frame's controls become the ones the
    /// next frame knows, and a control that has just appeared is an
    /// `opened` event.
    pub(in crate::app) fn learn_end_frame(&mut self) {
        let learn = &mut self.learn;
        if let Some(run) = learn.run.as_mut() {
            for id in learn.anchors.keys() {
                if !learn.seen.contains_key(id) {
                    run.event(Event::Opened(id.clone()));
                }
            }
        }
        learn.seen = std::mem::take(&mut learn.anchors);
        learn.rows_seen = std::mem::take(&mut learn.rows);
    }

    /// The person's key for a command; a command with no key reads as its
    /// name in the command palette, never as a blank.
    pub(in crate::app) fn learn_key_text(&self, command: &str) -> String {
        self.wb.keymap.shortcut_text(command).unwrap_or_else(|| {
            let label = COMMANDS
                .iter()
                .find(|c| c.id == command)
                .map_or(command, |c| c.label);
            self.learn.say_with("no_key", &[("label", label)])
        })
    }

    /// Where `id` is drawn itself, with no fallback to the control that
    /// opens it.
    pub(in crate::app) fn learn_drawn(&self, id: &str) -> Option<egui::Rect> {
        self.learn
            .anchors
            .get(id)
            .or_else(|| self.learn.seen.get(id))
            .copied()
    }

    /// The anchor ids of every control drawn in this or the last frame.
    pub(in crate::app) fn learn_anchor_ids(&self) -> Vec<String> {
        self.learn
            .anchors
            .keys()
            .chain(self.learn.seen.keys())
            .cloned()
            .collect()
    }

    /// Where a control was last drawn.
    pub(in crate::app) fn learn_anchor(&self, id: &str) -> Option<egui::Rect> {
        // A control that is folded away or inside a closed menu is pointed
        // at through the one that opens it.
        let mut id = id.to_owned();
        // Longest chain: an export format, the Export centre's row, its menu, the menu button.
        for _ in 0..4 {
            if let Some(rect) = self.learn_drawn(&id) {
                return Some(rect);
            }
            id = crate::app::learn::labels::anchor_fallback(&id)?;
        }
        None
    }
}

/// How the card moves through the steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Move {
    Next,
    Back,
    Skip,
}

/// The course a lesson leads back to when it is finished.
pub(in crate::app) enum CourseAt {
    /// A level page, with one of its courses selected.
    Level(String, Option<usize>),
    /// The page of a course that stands in no level.
    Path(String),
}

/// The block of a project's add-on data that says which lesson the drawing belongs to.
pub(in crate::app) const LESSON_MARK: &str = "kopercad.lesson";

/// Millimetres kept around a drop point for the ring drawn there.
const RING_ROOM_MM: f32 = 8.0;

/// How long after a step opens its jump follows the canvas when panes open around it.
const JUMP_SETTLES: Duration = Duration::from_millis(1500);

/// A jump of the drawing to the step's target.
#[derive(Clone, Copy)]
struct Jump {
    page: PageId,
    bounds: novo_canvas::Aabb,
    /// The canvas size the view was measured on.
    size: novo_canvas::Vec2,
    until: Instant,
}

/// Brings `bounds` into view and keeps the view on the sheet.
fn show_jump(view: &mut novo_editor::view::SchematicView, bounds: &novo_canvas::Aabb) {
    let (margin, readable) = (view.canvas.reveal_margin, view.canvas.reveal_zoom);
    view.canvas.viewport.reveal(bounds, margin, readable);
    // A step near the sheet's edge centres on empty paper: keep the view inside the sheet,
    // so no black band shows beside it.
    if let Some(sheet) = view.scene().map(|s| s.scene().bounds()) {
        view.canvas.keep_in_sheet(&sheet);
    }
}

/// A place on a page, in millimetres: a point has `min == max`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub page: PageId,
    pub min: (f64, f64),
    pub max: (f64, f64),
}

impl Spot {
    fn point(page: PageId, p: (f64, f64)) -> Spot {
        Spot {
            page,
            min: p,
            max: p,
        }
    }
}

/// The tag of the device a symbol belongs to.
fn symbol_tag(project: &Project, symbol: novo_core::SymbolId) -> Option<String> {
    let designation = project.pin_designation(PinRef::new(symbol, 0))?;
    designation.rsplit_once(':').map(|(tag, _)| tag.to_owned())
}

/// Where the feed of a potential is: the triangle and its stub, on the
/// current page when it has one there.
fn feed_spot(project: &Project, name: &str, current: Option<PageId>) -> Option<Spot> {
    let mut found: Option<&novo_core::SymbolInstance> = None;
    for symbol in project.symbols() {
        let novo_core::SymbolRole::PotentialFeed { potential } = &symbol.role else {
            continue;
        };
        if project.potential(*potential).is_none_or(|p| p.name != name) {
            continue;
        }
        if found.is_none() || Some(symbol.page) == current {
            found = Some(symbol);
            if Some(symbol.page) == current {
                break;
            }
        }
    }
    let symbol = found?;
    let o = symbol.placement.origin;
    Some(Spot {
        page: symbol.page,
        min: (o.x - 3.0, o.y - 1.0),
        max: (o.x + 3.0, o.y + 9.0),
    })
}

/// Where a pin is on its page.
fn pin_spot(project: &Project, pin: PinRef) -> Option<(PageId, (f64, f64))> {
    let symbol = project.symbol(pin.symbol)?;
    let at = symbol.pin_position(pin.pin)?;
    Some((symbol.page, (at.x, at.y)))
}

#[cfg(test)]
mod capstone_tests;
pub(in crate::app) mod files;
pub(super) mod focus;

#[cfg(test)]
mod button_report_tests;
#[cfg(test)]
mod clean_start_tests;
#[cfg(any(debug_assertions, test))]
mod embed_check;
#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod framework_tests;
#[cfg(test)]
mod jump_tests;
#[cfg(test)]
mod nav_tests;
#[cfg(test)]
mod project_field_tests;
#[cfg(test)]
pub(in crate::app) mod replay;
#[cfg(test)]
mod search_steps;
#[cfg(test)]
mod step_check_tests;

/// The computed rating of every stored safety function, for `safety` checks
/// (`achieved_pl`, `required_pl`, `achieved_sil`, `required_sil`, `met`).
fn safety_rating_facts(project: &Project) -> Vec<novo_learn::SafetyRatingFact> {
    novo_checks::safety::functions(project)
        .iter()
        .map(|f| {
            let r = novo_checks::safety::rate(project, f);
            let letter = |pl: novo_safety::PerformanceLevel| match pl {
                novo_safety::PerformanceLevel::None => "none",
                pl => pl.label(),
            };
            novo_learn::SafetyRatingFact {
                name: f.name.clone(),
                achieved_pl: r.total.as_ref().map_or("none", |t| letter(t.pl)).to_owned(),
                required_pl: letter(r.required).to_owned(),
                achieved_sil: r.sil_total.as_ref().map_or(0, |t| t.sil.number()),
                required_sil: r.required_sil.number(),
                met: r.met(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(20_000), "2024-10-04");
        assert_eq!(civil_date(11_016), "2000-02-29");
    }
}
