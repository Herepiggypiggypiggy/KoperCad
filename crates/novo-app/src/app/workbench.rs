//! The Gate 1 engines hosted in the Workbench: the command field and keys
//! (novo-workflow), cross references (novo-xref), the Terminals drawer and
//! terminal proposals (novo-terminals), the issue pill (novo-checks) and
//! PDF export (novo-pdf).
//!
//! Everything here reads the model through queries and changes it through
//! the backend's document, one undo step per gesture, and tells the canvas
//! and storage about every change ([`NovoApp::changed_outside_canvas`]).

use eframe::egui;
use novo_workflow::keymap::Keymap;

use novo_xref::LiveXref;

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
    /// The page form, sheet import, variant options, generate and place list windows.
    pub(super) sheet_windows: SheetWindows,
    /// The import windows: AML, DXF report, DWG job, EPLAN import, parts and export, controller wizard, describe dialog.
    pub(super) interop: InteropWindows,
    /// The shell windows: preferences, shortcut sheet, icon gallery, page switcher, app menu and the Export or Import centre.
    pub(super) shell: ShellWindows,
    /// The changes view and whether it was closed.
    pub(super) changes_ui: ChangesState,
    /// How cross references showed before the Show button hid them.
    pub(super) references_before_hidden: Option<crate::settings::XrefView>,
    /// The modes that take over the window: bench, build, autopilot, commissioning and the designer.
    pub(super) modes: Modes,
    /// Jumping: the history, pending jumps and items, occurrences and the terminal proposals shown.
    pub(super) jump: Navigation,
    /// The parts windows: browser, picker catalog, bulk assign, auto assign, parts pass, pin offers and the parts table.
    pub(super) parts_ui: PartsWindows,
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
    /// A pick that may open a file window: it runs one frame later, when the
    /// closed command field is off the screen.
    pub(super) pending_pick: Option<novo_workflow::palette::Target>,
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
    /// The cable controls of the Cables drawer.
    pub(super) cable_edit: super::cable::controls::CableEdit,
    /// The person's symbol folder as last loaded into the catalog.
    pub(super) custom_symbols: super::symbol_folder::CustomSymbols,
    /// The custom device creator window.
    pub(super) custom_device: super::custom_device::CustomDeviceUi,
    /// The custom terminal configurator window.
    pub(super) terminal_config: super::terminal_configurator::TerminalConfigUi,
    pub(super) device_table: Option<super::device_table::DeviceTable>,
    pub(super) drawer: Option<Drawer>,
    /// The cable whose cores the Cables tab shows.
    pub(super) drawer_cable: Option<novo_core::CableId>,
    /// The drawer's height and the window height it was chosen at.
    pub(super) drawer_sizing: Option<(f32, f32)>,
    /// The strip editor of the Terminals tab.
    pub(super) terminal_edit: super::terminal_edit::TerminalEdit,
    /// The location typed in the Devices drawer's "Set location" field.
    pub(super) location_edit: String,
    /// Devices ticked in the Devices drawer (any page); "Set location" acts
    /// on these and on the drawing selection together.
    pub(super) devices_checked: std::collections::BTreeSet<u64>,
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
    pub(super) sim: super::sim::SimState,
    /// The Review notes panel and the project's notes.
    pub(super) notes: super::review_notes::NotesUi,
    /// The Floor plan panel is open.
    pub(super) floor_plan: bool,
    /// The circuit chosen in that panel; a drawn route goes on it.
    pub(super) floor_plan_circuit: Option<novo_core::DeviceId>,
    /// Two clicks on a plan's drawing, waiting for their real distance:
    /// the page and the clicks.
    pub(super) floor_plan_measure: Option<(
        novo_core::PageId,
        [novo_core::Point; 2],
        super::floor_plan::DrawingState,
    )>,
    /// Set scale after its first click: the drawing as it was then.
    pub(super) floor_plan_first: Option<(novo_core::PageId, super::floor_plan::DrawingState)>,
    /// The background drawing last handed to the canvas: page, project
    /// revision and the key it has.
    /// The DXF background panel, while open; inside, the values being
    /// edited before they are committed.
    pub(super) background_panel: Option<Option<super::background_panel::Placement>>,
    /// The Claude assistant window and its conversation.
    pub(super) assistant: super::assistant::State,
    pub(super) underlay_seen: Option<(novo_core::PageId, u64, Option<u64>)>,
    /// Installed add-ons, what they add to the tables, and the manager window.
    pub(super) addons: super::addons::AddonsState,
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
            sheet_windows: Default::default(),
            interop: Default::default(),
            shell: Default::default(),
            changes_ui: Default::default(),
            references_before_hidden: None,
            modes: Default::default(),
            jump: Default::default(),
            parts_ui: Default::default(),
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
            pending_pick: None,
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
            custom_symbols: Default::default(),
            custom_device: Default::default(),
            terminal_config: Default::default(),
            device_table: None,
            drawer: None,
            drawer_cable: None,
            drawer_sizing: None,
            terminal_edit: Default::default(),
            location_edit: String::new(),
            devices_checked: Default::default(),
            cable_edit: Default::default(),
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
            sim: super::sim::SimState::new(),
            background_panel: None,
            floor_plan: false,
            floor_plan_circuit: None,
            floor_plan_measure: None,
            floor_plan_first: None,
            assistant: super::assistant::State::new(),
            notes: Default::default(),
            underlay_seen: None,
            addons: Default::default(),
        }
    }
}

mod accessors;
mod changes_ui;
mod command_table;
mod engineering;
mod exports;
mod field;
mod frame;
mod interop;
mod issues;
mod key_commands;
mod macros;
mod modes;
mod navigation;
mod parts_ui;
mod plc;
mod pointer;
mod project;
mod revisions;
mod run_command;
mod sheets;
mod shell;
mod sim_windows;
mod targets;

pub(crate) use changes_ui::ChangesState;
#[cfg(test)]
pub(super) use command_table::APP_COMMANDS;
pub(crate) use command_table::app_runs;
pub(crate) use engineering::EngineeringWindows;
pub(crate) use exports::ExportState;
pub(crate) use interop::InteropWindows;
pub(crate) use issues::IssueState;
pub(crate) use macros::MacroWindows;
pub(crate) use modes::Modes;
pub(crate) use navigation::Navigation;
pub(crate) use parts_ui::PartsWindows;
pub(crate) use plc::PlcWindows;
pub(crate) use pointer::PointerState;
pub(crate) use project::ProjectWindows;
pub(crate) use revisions::RevisionWindows;
pub(crate) use sheets::SheetWindows;
pub(crate) use shell::ShellWindows;
pub(crate) use sim_windows::SimWindows;
