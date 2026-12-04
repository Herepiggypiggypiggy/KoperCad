//! The Gate 1 engines hosted in the Workbench: the command field and keys
//! (novo-workflow), cross references (novo-xref), the Terminals drawer and
//! terminal proposals (novo-terminals), the issue pill (novo-checks) and
//! PDF export (novo-pdf).
//!
//! Everything here reads the model through queries and changes it through
//! the backend's document, one undo step per gesture, and tells the canvas
//! and storage about every change ([`NovoApp::changed_outside_canvas`]).

use eframe::egui;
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
    /// The PLC windows: renumber I/O, tag import, I/O list review, card form and overview.
    pub(super) plc: PlcWindows,
    /// PDF export: the last export, sheet exports, workshop paper, options, print preview and folder.
    pub(super) exports: ExportState,
    /// The issue pill and problem list: results, the check job, row layout, flash and waiving.
    pub(super) issue_ui: IssueState,
    /// The pointer and the place wheel: wheel, held keys, Space pan, pointer in the world, hover and canvas area.
    pub(super) pointer: PointerState,
    /// The engineering windows: calculations, electrical, safety, numbering, device renumber, net trace, selection sheet.
    pub(super) engineering: EngineeringWindows,
    /// The fault, hoist, drive, winch and motor frequency windows and their runs.
    pub(super) sim_windows: SimWindows,
    /// The project windows: settings, information, rules, pin templates, the new crane and plant projects, languages.
    pub(super) project: ProjectWindows,
    /// The revision windows: Issue revision, Restore page, Handover and Compare revisions.
    pub(super) revisions: RevisionWindows,
    /// The macro windows: the browser, Save as macro, Place macro and the parameter editor.
    pub(super) macro_windows: MacroWindows,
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
    /// Commands the canvas asked for, run next frame by id.
    pub(super) queued: Vec<&'static str>,
    /// The enclosure and mark of the Build order step to print as one card.
    pub(super) workpack_step: Option<(novo_core::StructureId, String)>,
    /// What the last work cards print was made from, and the project revision
    /// it was made at. `workpack_stale` caches the comparison with the
    /// current cards, by project revision.
    pub(super) workpack_print: Option<super::workpack::PrintState>,
    pub(super) workpack_stale: Option<(u64, Option<String>)>,
    /// The Preferences window is open.
    pub(super) preferences: bool,
    /// Preferences is on its 3D view page.
    pub(super) preferences_3d: bool,
    /// The shortcut sheet (`?`).
    pub(super) shortcuts: super::shortcuts_sheet::ShortcutSheet,
    pub(super) icon_gallery: super::icon_gallery::IconGallery,
    pub(super) page_switcher: super::top_bar::PageSwitcher,
    pub(super) app_menu: super::app_menu::AppMenu,
    /// The Parts window (browser and one-click import), while open.
    pub(super) parts: Option<super::parts::PartsWindow>,
    /// The catalog the part pickers search (inspector, Cables drawer).
    pub(super) part_catalog: super::part_picker::PickerCatalog,
    /// The cable controls of the Cables drawer.
    pub(super) cable_edit: super::cable::controls::CableEdit,
    /// The Export or Import centre, while it is open.
    pub(super) centre: Option<super::centre::CentreWindow>,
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
    /// The problem triangles: one store for every flag, built from the problems.
    pub(super) flags: super::flags::FlagUi,
    /// The open project is a recovered copy that nobody has checked yet:
    /// the lines of what it holds and what was left out. Cleared by "I have
    /// checked every page", or when another project is opened.
    pub(super) recovered: Option<Vec<String>>,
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
            plc: Default::default(),
            exports: Default::default(),
            issue_ui: Default::default(),
            pointer: Default::default(),
            engineering: Default::default(),
            sim_windows: Default::default(),
            project: Default::default(),
            revisions: Default::default(),
            macro_windows: Default::default(),
            field: CommandField::default(),
            keymap: Keymap::workflow(),
            xref: LiveXref::default(),
            preview_art: None,
            reports: Default::default(),
            machine: Default::default(),
            queued: Vec::new(),
            workpack_step: None,
            workpack_print: None,
            workpack_stale: None,
            recovered: None,
            preferences: false,
            preferences_3d: false,
            shortcuts: Default::default(),
            icon_gallery: Default::default(),
            page_switcher: Default::default(),
            app_menu: Default::default(),
            parts: None,
            centre: None,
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
            rail_rect: None,
            rail_parts: None,
            outline_shown: None,
            inspector: Default::default(),
            wire_panel: Default::default(),
            marks: true,
            override_marks: true,
            ghost_left_out: true,
            clip: Default::default(),
            flags: super::flags::FlagUi::default(),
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
            eplan_guide: None,
            controller_wizard: None,
            addons: Default::default(),
            dwg_job: None,
        }
    }
}

mod accessors;
mod command_table;
mod engineering;
mod exports;
mod field;
mod frame;
mod issues;
mod key_commands;
mod macros;
mod plc;
mod pointer;
mod project;
mod revisions;
mod run_command;
mod sim_windows;
mod targets;

#[cfg(test)]
pub(super) use command_table::APP_COMMANDS;
pub(crate) use command_table::app_runs;
pub(crate) use engineering::EngineeringWindows;
pub(crate) use exports::ExportState;
pub(crate) use issues::IssueState;
pub(crate) use macros::MacroWindows;
pub(crate) use plc::PlcWindows;
pub(crate) use pointer::PointerState;
pub(crate) use project::ProjectWindows;
pub(crate) use revisions::RevisionWindows;
pub(crate) use sim_windows::SimWindows;
