//! The Gate 1 engines hosted in the Workbench: the command field and keys
//! (novo-workflow), cross references (novo-xref), the Terminals drawer and
//! terminal proposals (novo-terminals), the issue pill (novo-checks) and
//! PDF export (novo-pdf).
//!
//! Everything here reads the model through queries and changes it through
//! the backend's document, one undo step per gesture, and tells the canvas
//! and storage about every change ([`NovoApp::changed_outside_canvas`]).

use std::path::PathBuf;

use eframe::egui;
use novo_checks::Problem;
use novo_core::{AnyId, PageId};
use novo_workflow::keymap::Keymap;

use novo_xref::{LiveXref, Navigator, Place, Reference};

use crate::command_field::CommandField;

/// Drawer height as a share of the window (docs/DESIGN.md §3: at most 35%).
pub(super) const DRAWER_SHARE: f32 = 0.3;

/// The drawer's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawer {
    Terminals,
    Cables,
    Devices,
}

/// State of the hosted engines, owned by [`NovoApp`].
pub(crate) struct Workbench {
    pub(super) field: CommandField,
    pub(super) keymap: Keymap,
    pub(super) xref: LiveXref,
    /// The symbol library as canvas art, for the inspector's symbol
    /// previews; built once, when first needed.
    pub(super) preview_art: Option<novo_editor::art::LibraryArt>,
    /// The generated pages' reports, live.
    pub(super) reports: super::reports::Reports,
    /// The machine as the current choice of options (copy and its reports).
    pub(super) machine: super::machine::Machine,
    /// The place wheel, when open.
    pub(super) wheel: Option<super::wheel::Wheel>,
    /// A key that opens the wheel went down at this time (egui seconds),
    /// with the keys then held: a tap runs Place, a hold opens the wheel.
    pub(super) place_hold: Option<(f64, Vec<egui::Key>)>,
    /// The keys of a hold that opened the wheel, and since when all were up.
    pub(super) place_latch: Option<(Vec<egui::Key>, Option<f64>)>,
    /// Commands the canvas asked for, run next frame by id.
    pub(super) queued: Vec<&'static str>,
    /// The enclosure and mark of the Build order step to print as one card.
    pub(super) workpack_step: Option<(novo_core::StructureId, String)>,
    /// What the last work cards print was made from, and the project revision
    /// it was made at. `workpack_stale` caches the comparison with the
    /// current cards, by project revision.
    pub(super) workpack_print: Option<super::workpack::PrintState>,
    pub(super) workpack_stale: Option<(u64, Option<String>)>,
    /// The `renumber io` preview waiting for Enter or Esc, per station.
    pub(super) renumber: Option<Vec<novo_plc::commands::RenumberPlan>>,
    /// The PLC tag import preview (file name and plan), waiting for Enter or Esc.
    pub(super) plc_import: Option<(String, novo_plc::link::ImportPlan)>,
    /// The I/O list review (file name, plan), waiting for Enter or Esc.
    pub(super) plc_list: Option<super::plc::list::ListImport>,
    /// The Preferences window is open.
    pub(super) preferences: bool,
    /// Preferences is on its 3D view page.
    pub(super) preferences_3d: bool,
    /// The shortcut sheet (`?`).
    pub(super) shortcuts: super::shortcuts_sheet::ShortcutSheet,
    pub(super) icon_gallery: super::icon_gallery::IconGallery,
    pub(super) page_switcher: super::top_bar::PageSwitcher,
    pub(super) app_menu: super::app_menu::AppMenu,
    /// The macro browser window.
    pub(super) macros: super::macros::browser::MacroBrowser,
    /// The Parts window (browser and one-click import), while open.
    pub(super) parts: Option<super::parts::PartsWindow>,
    /// The catalog the part pickers search (inspector, Cables drawer).
    pub(super) part_catalog: super::part_picker::PickerCatalog,
    /// The cable controls of the Cables drawer.
    pub(super) cable_edit: super::cable::controls::CableEdit,
    /// The Save as macro window, while it is open.
    pub(super) macro_save: Option<super::macros::actions::SaveDraft>,
    /// The Place macro window.
    pub(super) macro_place: super::macros::actions::PlaceWindow,
    /// The Edit macro parameters window.
    pub(super) macro_editor: super::macros::editor::MacroEditor,
    /// The Project settings window (drawing standard) is open.
    pub(super) project_settings: bool,
    /// The Project information fields while the Project settings window is
    /// open: typed text, saved when a field loses focus.
    pub(super) project_info: Option<Vec<String>>,
    /// The Export or Import centre, while it is open.
    pub(super) centre: Option<super::centre::CentreWindow>,
    /// The New crane project window, with the choices so far.
    pub(super) crane_new: Option<super::template::crane::CraneOptions>,
    /// The New pump station / motor control centre window.
    pub(super) plant_new: Option<super::template::plants::PlantOptions>,
    /// The Issue revision window, while it is open.
    pub(super) issue: Option<super::revisions::IssueDraft>,
    pub(super) restore_ask: Option<super::revisions::RestoreAsk>,
    pub(super) handover_ask: Option<super::handover::HandoverAsk>,
    /// The question before writing ticked the review notes in.
    pub(super) handover_notes: bool,
    /// The Compare revisions window, while it is open.
    pub(super) compare: Option<super::compare::CompareWindow>,
    /// The Fault scenarios window, while it is open.
    pub(super) faults: Option<super::faults::FaultsWindow>,
    /// The Hoist run window and the run in it.
    pub(super) hoist: super::hoist_run::HoistRun,
    pub(super) drive_run: super::drive_run::DriveRun,
    /// The Winch scenarios window (`sim.winches`) and its last run.
    pub(super) winches: super::winch_scenarios::WinchScenarios,
    pub(super) motor_freq: super::motor_freq::MotorFreq,
    /// The Add fault window (`sim.add_fault`), while it is open.
    pub(super) add_fault: Option<super::faults::AddFault>,
    /// The Calculations window, while it is open.
    pub(super) calculations: Option<super::calculations::CalcWindow>,
    /// The Electrical inputs window, while it is open.
    pub(super) electrical: Option<super::electrical::ElectricalWindow>,
    /// The Safety functions window, while it is open.
    pub(super) safety: Option<super::safety::SafetyWindow>,
    pub(super) languages: Option<super::languages::LanguagesWindow>,
    /// The Renumber devices window, while it is open.
    pub(super) device_renumber: Option<super::device_renumber::DeviceRenumber>,
    /// The shared property sheet of the selection (window and inspector).
    pub(super) selection_sheet: super::selection_sheet::SelectionSheet,
    /// The Project rules window is open.
    pub(super) project_rules: bool,
    /// The company pin templates being edited in the Project rules window.
    pub(super) pin_templates_text: Option<String>,
    /// The Wire numbering window, while it is open.
    pub(super) numbering: Option<super::numbering::NumberingWindow>,
    /// Text of the open "Set wire number" prompt.
    pub(super) number_prompt: Option<String>,
    /// The net trace window (`net.trace`), while it is open.
    pub(super) net_trace: Option<super::net_trace::NetTrace>,
    /// The new pages, group and panel form, while open.
    pub(super) page_form: Option<super::pages::PageForm>,
    /// The spreadsheet import preview, while it is open.
    pub(super) sheet_import: Option<super::sheet_import::SheetImport>,
    /// Which sheet of a generated page the canvas shows (0 for the first).
    pub(super) sheet: usize,
    /// The Project options and variants window, while open.
    pub(super) options: Option<super::variants::OptionsWindow>,
    /// The Generate pages from a spec sheet window, while open.
    pub(super) generate: Option<super::variants::GenerateWindow>,
    /// The Place from a list window, while open.
    pub(super) place_list: Option<super::place_list::PlaceListWindow>,
    pub(super) nav: Navigator,
    /// Where to select and centre once the canvas shows its page.
    pub(super) pending: Option<Place>,
    /// A jump a double click on a cross reference asked for while the
    /// canvas was still showing the old page; made after it, so the new
    /// page selects its target (see `follow_note_jump`).
    pub(super) deferred_jump: Option<Place>,
    /// An item to select and centre once its page is shown (a row of the
    /// Changes list).
    pub(super) pending_item: Option<(PageId, AnyId)>,
    /// The person's symbol folder as last loaded into the catalog.
    pub(super) custom_symbols: super::symbol_folder::CustomSymbols,
    /// The custom device creator window.
    pub(super) custom_device: super::custom_device::CustomDeviceUi,
    pub(super) device_table: Option<super::device_table::DeviceTable>,
    /// Several items to select together on a page, once it is shown (a
    /// cable's core wires from the outline).
    pub(super) pending_items: Option<(PageId, Vec<AnyId>)>,
    /// What the pointer rests on in a list (an outline wire or cable row, an
    /// Inspector relation): lit on the drawing, when it is on the open page,
    /// until the next frame sets it again.
    pub(super) hover_preview: Vec<AnyId>,
    /// The drawing's layer and rect last frame: a focused widget there is
    /// the canvas, anywhere else a panel.
    pub(super) canvas_area: Option<(egui::LayerId, egui::Rect)>,
    /// Shift+G: every occurrence of the selection's device.
    pub(super) occurrences: Option<Vec<Reference>>,
    pub(super) drawer: Option<Drawer>,
    /// The cable whose cores the Cables tab shows.
    pub(super) drawer_cable: Option<novo_core::CableId>,
    /// The strip editor of the Terminals tab.
    pub(super) terminal_edit: super::terminal_edit::TerminalEdit,
    /// The location typed in the Devices drawer's "Set location" field.
    pub(super) location_edit: String,
    /// Devices ticked in the Devices drawer (any page); "Set location" acts
    /// on these and on the drawing selection together.
    pub(super) devices_checked: std::collections::BTreeSet<u64>,
    /// The terminal proposal Enter accepts, an index into this page's.
    pub(super) proposal: usize,
    /// The proposal the last accept only brought into view: the next accept
    /// takes it even if the view has not settled on it yet.
    pub(super) proposal_revealed: Option<usize>,
    /// Where the pointer was when Space went down, until it comes up.
    pub(super) space_down: Option<egui::Pos2>,
    /// The pointer on the drawing (mm), when it is over the canvas.
    pub(super) pointer_world: Option<novo_core::Point>,
    /// The page and place where the pointer was last over the drawing; kept
    /// after it leaves, for a circuit placed from a panel to land there.
    pub(super) last_pointer: Option<(novo_core::PageId, novo_core::Point)>,
    /// Where a Space-held pan last moved the drawing from, once the
    /// pointer has gone more than 4 px from `space_down`.
    pub(super) space_pan: Option<egui::Pos2>,
    /// Where the tool rail was drawn this frame (None: no rail).
    pub(super) rail_rect: Option<egui::Rect>,
    /// The rail's scrolling zones, its foot, and whether the zones scroll, as last drawn.
    pub(super) rail_parts: Option<(egui::Rect, egui::Rect, bool)>,
    /// The width the pinned navigator column has now (it is dragged wider
    /// or narrower), for the dialogs that open beside it.
    pub(super) outline_shown: Option<f32>,
    /// The inspector's fields while they are edited.
    pub(super) inspector: super::inspector::InspectorState,
    /// The wire panel's text fields while they are edited.
    pub(super) wire_panel: super::wire::panel::WirePanel,
    /// Shift+P: false hides the marks on the drawing (counters stay).
    pub(super) marks: bool,
    /// Shift+O: false hides the override diamonds (PE set by hand).
    pub(super) override_marks: bool,
    /// False shows what the machine options leave out as normal drawing
    /// instead of veiled (View > Layers).
    pub(super) ghost_left_out: bool,
    /// Copy, cut and paste.
    pub(super) clip: super::clipboard::ClipState,
    /// Design-check results for one project revision.
    pub(super) problems: Option<(u64, Vec<Problem>)>,
    /// The problem triangles: one store for every flag, built from the problems.
    pub(super) flags: super::flags::FlagUi,
    /// The design check running on a worker thread (big projects only).
    pub(super) check_job: Option<super::checks::CheckJob>,
    /// The revision whose background check died, and how many were started.
    pub(super) check_failed: Option<u64>,
    pub(super) check_started: u32,
    /// Errors plus warnings the last finished check found, to say once when
    /// the last one is fixed.
    pub(super) last_issue_total: Option<usize>,
    /// Where the issue pill was drawn, so its own click does not close
    /// the outline it opens.
    pub(super) pill_rect: egui::Rect,
    /// The outline was asked for (rail button, shortcut) in this frame: the
    /// same click is not a click "elsewhere" for the flyout that was open.
    pub(super) outline_asked: bool,
    /// Where the failed-jobs triangle was drawn last frame (lane T12).
    pub(super) job_pill_rect: egui::Rect,
    /// The open project is a recovered copy that nobody has checked yet:
    /// the lines of what it holds and what was left out. Cleared by "I have
    /// checked every page", or when another project is opened.
    pub(super) recovered: Option<Vec<String>>,
    /// The outline's Issues filter chips: errors, warnings, infos shown.
    pub(super) issue_filter: [bool; 3],
    /// Heights the Issues rows measured, by message, and the list width they
    /// were measured at: rows out of view take their height from here.
    pub(super) issue_row_heights: std::collections::HashMap<String, f32>,
    pub(super) issue_row_width: f32,
    /// F8 position in the problem list.
    pub(super) problem_at: Option<usize>,
    /// The problem row just chosen: its index in the list, when it was
    /// chosen, the project revision, and whether the list scrolled to it.
    pub(super) problem_flash: Option<(usize, std::time::Instant, u64, bool)>,
    /// A problem being waived (its index in the list) and the reason typed.
    pub(super) waiving: Option<(usize, String)>,
    /// The last PDF written, for tests and the toast.
    pub(super) last_export: Option<PathBuf>,
    /// Hash of each spreadsheet export this session wrote, by path: only a
    /// file still identical to what we wrote is replaced by the next export.
    pub(super) sheet_exports: std::collections::BTreeMap<PathBuf, u64>,
    /// The live potentials view (Shift+L).
    pub(super) live: super::live::LiveView,
    pub(super) emc_sch: super::emc::schematic::EmcSchematic,
    /// Electrical values for the live view and the motor start window.
    pub(super) sim: super::simulate::SimState,
    /// Changes mode, while it is on.
    pub(super) changes: Option<super::changes::ChangesMode>,
    /// The card's close was clicked while the outline shows Changes: the tab
    /// then waits for "Turn on" instead of switching the mode back on.
    pub(super) changes_closed: bool,
    /// Commissioning mode's data and panel state, once opened.
    pub(super) commissioning: Option<super::commissioning::CommissioningMode>,
    /// The Review notes panel and the project's notes.
    pub(super) notes: super::review_notes::NotesUi,
    /// The background drawing last handed to the canvas: page, project
    /// revision and the key it has.
    /// The DXF background panel, while open; inside, the values being
    /// edited before they are committed.
    pub(super) background_panel: Option<Option<super::background_panel::Placement>>,
    /// The Claude assistant window and its conversation.
    pub(super) assistant: super::assistant::State,
    /// The Bench output window (cut list, ferrules, labels), while open.
    pub(super) bench: Option<super::bench::BenchState>,
    /// Build mode (guided assembly and wiring), while open.
    pub(super) build: Option<super::build_mode::BuildState>,
    /// The Autopilot review list, while open.
    pub(super) autopilot: Option<super::autopilot::AutopilotState>,
    /// Paper of the workshop pack's drilling template.
    pub(super) workshop_paper: novo_layout::template::Paper,
    /// The PDF options dialog (File > Export print > Export PDF with options...), while open.
    pub(super) pdf_options: Option<super::pdf::options::PdfOptionsState>,
    /// The print preview and plot sets window (File > Export print > Print preview and plot sets...), while open.
    pub(super) print_preview: Option<Box<super::print_preview::PrintPreview>>,
    /// Test hook: the folder PDFs go to instead of `<Documents>\KoperCAD`.
    #[cfg(test)]
    pub(super) pdf_dir: Option<std::path::PathBuf>,
    /// The Report designer window, while open.
    pub(super) designer: Option<super::designer::DesignerState>,
    pub(super) underlay_seen: Option<(novo_core::PageId, u64, Option<u64>)>,
    /// An AutomationML import waiting for the person to confirm.
    pub(super) aml_import: Option<super::interop::AmlImport>,
    /// What a DXF background import left out, until closed.
    pub(super) dxf_report: Option<super::dxf::DxfReport>,
    /// The result of a parts bulk import, until closed.
    pub(super) parts_bulk: Option<super::parts::bulk::BulkReport>,
    /// Part proposals waiting for Accept all or Cancel.
    pub(super) auto_assign: Option<super::parts::bulk::AutoAssignPreview>,
    /// The Devices drawer filtered to devices without a part, while open.
    pub(super) parts_pass: Option<super::parts::pass::PartsPass>,
    /// The part last used per device class (`K`), for the parts pass.
    pub(super) last_part_by_class: std::collections::HashMap<String, novo_parts::PartKey>,
    /// A rename of part terminals offered after a part was assigned.
    pub(super) pin_offer: Option<super::pin_offer::PinOffer>,
    /// The text of the company pin names file offered to a new project.
    pub(super) company_pin_offer: Option<String>,
    /// The description recipe editor.
    pub(super) describe: Option<super::describe_recipes::DescribeDialog>,
    /// An EPLAN (PXF) import waiting for the person to confirm.
    pub(super) eplan_import: Option<super::eplan::import::EplanImport>,
    /// Parts read from an EPLAN parts export, waiting for Add.
    pub(super) eplan_parts: Option<super::eplan::parts::EplanPartsImport>,
    /// A parts database being read on a worker thread.
    pub(super) eplan_parts_job: Option<super::eplan::parts::EplanPartsJob>,
    pub(super) parts_table: Option<super::parts::table::PartsTableImport>,
    /// The EPLAN export options being chosen.
    pub(super) eplan_export: Option<super::eplan::export::EplanExport>,
    /// The options the last EPLAN export used, offered again next time.
    pub(super) eplan_export_last: Option<super::eplan::export::EplanExport>,
    /// The Add PLC card layout dialog.
    pub(super) plc_card: Option<super::plc::card::PlcCardForm>,
    /// Whether the PLC overview window is open.
    pub(super) plc_overview: bool,
    /// The "Get the EPLAN export script" guide, open after the files are
    /// written.
    pub(super) eplan_guide: Option<super::interop::EplanGuide>,
    /// The controller profile import wizard, while open.
    pub(super) controller_wizard: Option<Box<super::controller_import::ControllerWizard>>,
    /// Installed add-ons, what they add to the tables, and the manager window.
    pub(super) addons: super::addons::AddonsState,
    /// A DWG being converted in the background.
    pub(super) dwg_job: Option<super::interop::DwgJob>,
}

impl Workbench {
    /// The command field remembers the commands run in earlier sessions
    /// (newest first), so they lead its empty menu again.
    pub(super) fn with_recent(ids: &[String]) -> Self {
        let mut wb = Workbench::default();
        wb.field
            .palette
            .restore_recent_commands(ids.iter().map(String::as_str));
        wb
    }
}

impl Default for Workbench {
    fn default() -> Self {
        Workbench {
            field: CommandField::default(),
            keymap: Keymap::workflow(),
            xref: LiveXref::default(),
            preview_art: None,
            reports: Default::default(),
            machine: Default::default(),
            wheel: None,
            place_hold: None,
            place_latch: None,
            queued: Vec::new(),
            workpack_step: None,
            workpack_print: None,
            workpack_stale: None,
            renumber: None,
            recovered: None,
            plc_import: None,
            plc_list: None,
            preferences: false,
            preferences_3d: false,
            shortcuts: Default::default(),
            icon_gallery: Default::default(),
            page_switcher: Default::default(),
            app_menu: Default::default(),
            macros: Default::default(),
            parts: None,
            macro_save: None,
            macro_place: Default::default(),
            macro_editor: Default::default(),
            project_settings: false,
            project_info: None,
            centre: None,
            crane_new: None,
            plant_new: None,
            issue: None,
            restore_ask: None,
            handover_ask: None,
            handover_notes: false,
            compare: None,
            faults: None,
            hoist: Default::default(),
            drive_run: Default::default(),
            winches: Default::default(),
            motor_freq: Default::default(),
            add_fault: None,
            calculations: None,
            electrical: None,
            safety: None,
            languages: None,
            numbering: None,
            number_prompt: None,
            net_trace: None,
            device_renumber: None,
            selection_sheet: Default::default(),
            project_rules: false,
            pin_templates_text: None,
            page_form: None,
            sheet_import: None,
            sheet: 0,
            options: None,
            generate: None,
            place_list: None,
            nav: Navigator::default(),
            pending: None,
            deferred_jump: None,
            pending_item: None,
            custom_symbols: Default::default(),
            custom_device: Default::default(),
            device_table: None,
            pending_items: None,
            hover_preview: Vec::new(),
            canvas_area: None,
            occurrences: None,
            drawer: None,
            drawer_cable: None,
            terminal_edit: Default::default(),
            location_edit: String::new(),
            devices_checked: Default::default(),
            part_catalog: Default::default(),
            cable_edit: Default::default(),
            proposal: 0,
            proposal_revealed: None,
            space_down: None,
            pointer_world: None,
            last_pointer: None,
            space_pan: None,
            rail_rect: None,
            rail_parts: None,
            outline_shown: None,
            inspector: Default::default(),
            wire_panel: Default::default(),
            marks: true,
            override_marks: true,
            ghost_left_out: true,
            clip: Default::default(),
            problems: None,
            flags: super::flags::FlagUi::default(),
            check_job: None,
            check_failed: None,
            check_started: 0,
            last_issue_total: None,
            pill_rect: egui::Rect::NOTHING,
            outline_asked: false,
            job_pill_rect: egui::Rect::NOTHING,
            issue_filter: [true; 3],
            issue_row_heights: std::collections::HashMap::new(),
            issue_row_width: 0.0,
            problem_at: None,
            problem_flash: None,
            waiving: None,
            last_export: None,
            sheet_exports: Default::default(),
            live: Default::default(),
            emc_sch: Default::default(),
            sim: super::simulate::SimState::new(),
            changes: None,
            changes_closed: false,
            background_panel: None,
            assistant: super::assistant::State::new(),
            bench: None,
            build: None,
            autopilot: None,
            workshop_paper: novo_layout::template::Paper::A4,
            pdf_options: None,
            print_preview: None,
            #[cfg(test)]
            pdf_dir: None,
            designer: None,
            commissioning: None,
            notes: Default::default(),
            underlay_seen: None,
            aml_import: None,
            dxf_report: None,
            parts_bulk: None,
            auto_assign: None,
            parts_pass: None,
            last_part_by_class: Default::default(),
            pin_offer: None,
            company_pin_offer: None,
            describe: None,
            eplan_import: None,
            eplan_parts: None,
            eplan_parts_job: None,
            parts_table: None,
            eplan_export: None,
            eplan_export_last: None,
            plc_card: None,
            plc_overview: false,
            eplan_guide: None,
            controller_wizard: None,
            addons: Default::default(),
            dwg_job: None,
        }
    }
}

mod accessors;
mod command_table;
mod field;
mod frame;
mod key_commands;
mod run_command;
mod targets;

#[cfg(test)]
pub(super) use command_table::APP_COMMANDS;
pub(crate) use command_table::app_runs;
