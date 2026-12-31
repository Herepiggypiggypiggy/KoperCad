//! Generated pages and reports (WS-13): bill of materials, device list,
//! wire list, table of contents, and the framework other generated pages
//! (terminal diagrams, cable diagrams) plug into.
//!
//! Reports are live views of the model, never documents to "update": a
//! [`Report`] is a pure function from a [`Project`] to typed tables
//! ([`ReportOutput`]: sections of rows of [`Cell`]s), and [`LiveReports`]
//! keeps every report current by checking each edit's
//! [`ChangeSet`](novo_core::ChangeSet) against what the report reads.
//!
//! ```
//! use novo_core::Document;
//! use novo_reports::{LiveReports, PageSetup, layout_page, paginate};
//!
//! let mut doc = Document::default();
//! let mut reports = LiveReports::standard();
//! let (_, changes) = doc.transact("Add page", |tx| tx.add_page("1"))?;
//! reports.notify(doc.project(), &changes);
//! let toc = reports.get(doc.project(), "toc").expect("built in");
//! assert_eq!(toc.sections[0].text_rows()[0][0], "1");
//!
//! let setup = PageSetup::default();
//! let pages = paginate(toc, &setup);
//! let layout = layout_page(toc, &pages[0], &setup); // text boxes in mm
//! assert!(layout.texts.iter().any(|t| t.text == "Page"));
//! # Ok::<(), novo_core::ModelError>(())
//! ```
//!
//! # Pieces
//!
//! - **Model**: [`ReportOutput`] → [`Section`] (one table, each starting a
//!   new page) → [`Row`] (cells plus the model objects it describes) →
//!   [`Cell`] (`Text`, `Int`, `Number`, `Empty`; numbers stay numbers for
//!   Excel). [`Column`] carries the header, alignment and a relative width.
//! - **Reports**: [`TableOfContents`] (`toc`), [`BillOfMaterials`] (`bom`),
//!   [`DeviceList`] (`devices`), [`WireList`] (`wires`), [`CutList`] (`cutlist`), [`TerminalDiagram`]
//!   (`terminals`, from novo-terminals) and [`CableDiagram`] (`cables`, from
//!   novo-cables). Ids double as the `generator` of a
//!   [`PageKind::Generated`](novo_core::PageKind) page.
//! - **Generated pages**: a generated page record prints as one sheet named
//!   like the page (`20`), or as `20a`, `20b`, ... when its report needs
//!   more, skipping `i`, `l` and `o` ([`LiveReports::sheets_of_page`],
//!   [`LiveReports::layout_sheet`], [`sheet_names`]).
//! - **Which pages**: [`default_generated_pages`] proposes the generated
//!   pages a project should have (contents list as section `0`, the other
//!   reports in sections after the schematic pages), and
//!   [`add_generated_pages`] adds them in one transaction.
//! - **Live cache**: [`LiveReports`]. Call [`LiveReports::notify`] with every
//!   transaction's change set; [`LiveReports::get`] regenerates only stale
//!   reports. On the 10k-object stress project an edit plus regenerating and
//!   paging every report takes well under a second (`tests/live.rs`).
//! - **Paging**: [`paginate`] splits a report to the usable area of a
//!   [`PageSetup`] (header row repeated on every page), [`layout_page`]
//!   turns one page into [`TextBox`]es and [`Line`]s in mm.
//! - **Export**: [`xlsx_bytes`] / [`save_xlsx`] (one sheet per report) and
//!   [`to_csv`].
//!
//! # Plugging in a generated page
//!
//! Implement [`Report`] for the page type, returning one [`Section`] per
//! independent table (key and title = the strip's or cable's tag), name in
//! [`Report::dependencies`] every record kind it reads, and register it:
//! `reports.register(Box::new(MyReport))`. It is then paged, laid out,
//! exported to Excel and kept live like the built-in reports.
//! [`TerminalDiagram`] and [`CableDiagram`] are written this way over the
//! data WS-11 and WS-12 already compute (`novo_terminals::screen`,
//! `novo_cables::cable_screens`), so the drawers and the printed pages show
//! the same rows. Those two crates must never depend on `novo-reports`.
//!
//! # Drawing (WS-03 canvas, WS-09 PDF)
//!
//! This crate draws nothing. [`layout_page`] gives positioned text boxes
//! and table rules in mm on the sheet (origin top-left, y down, like
//! schematic pages); the renderer draws them inside its own page frame and
//! title block, clipping text to its box. Set [`PageSetup::margins`] and
//! [`PageSetup::title_block_mm`] to match that frame.

mod assembly;
pub mod autopilot;
pub(crate) mod bench;
pub mod board_docs;
mod bom;
mod busbar_supports;
mod checklist;
pub mod commissioning;
mod counts;
mod cutlist;
mod defaults;
mod design;
pub mod designer;
mod devices;
mod diagrams;
mod distribution;
mod export;
mod front;
pub mod handover;
mod hinge_loops;
pub mod i18n;
mod io;
pub mod issues;
pub mod kitting;
mod label_sheet;
mod labels;
mod layout_options;
mod lengths;
pub mod lineup_docs;
mod mounting;
pub mod pump_docs;
pub mod snapshot;
mod spare;
mod stock_bars;
pub use lengths::RunPath;
pub mod assembly_doc;
mod order;
pub mod packet;
mod page;
mod plc_hardware;
mod plugs;
pub mod query;
mod report;
pub mod risk;
pub mod safety;
pub mod safety_doc;
mod schedule;
mod sheets;
pub mod single_line;
mod strip_diagram;
mod table;
mod termination;
mod toc;
pub mod validation;
mod wire_defaults;
pub mod wire_rules;
mod wirecut;
mod wireit;
mod wires;

pub use assembly::{AssemblyChecklist, BOX as ASSEMBLY_BOX};
pub use bench::{
    BenchCut, CrimpProfile, FerruleCount, FerruleSize, FerruleStandard, FerruleTable, STANDARD_KEY,
    TICK_BOX, bench_jobs, ends_with_stated_processing, ends_without_ferrule, ferrule_counts,
    is_estimate, with_spares,
};
pub use bom::BillOfMaterials;
pub use busbar_supports::{BusbarSupports, SupportPlan, support_plan};
pub use checklist::{Checklist, PROPERTY as CHECKLIST_PROPERTY};
pub use counts::{WireSet, count_text, headline_count, wire_set_mismatch};
pub use cutlist::CutList;
pub use defaults::{
    GeneratedPageSpec, add_generated_pages, default_generated_pages, default_generated_pages_with,
    generated_page_spec,
};
pub use design::{DesignReport, PROPERTY as DESIGN_REPORT_PROPERTY};
pub use devices::DeviceList;
pub use diagrams::{CableDiagram, TerminalDiagram};
pub use distribution::TerminalDistribution;
pub use export::{CsvOptions, ExportError, save_xlsx, to_csv, xlsx_bytes};
pub use front::{FrontMatter, keys as front_keys};
pub use hinge_loops::{DoorWiring, bundle_diameter_mm};
pub use io::IoList;
pub use kitting::{KitPlan, KitSettings, Kitting};
pub use label_sheet::{
    LabelItem, LabelRun, LabelSettings, LabelStock, MIN_TEXT_MM,
    SETTINGS_KEY as LABEL_SETTINGS_KEY, SheetGrid, TapeStock, label_items, layout_labels,
    stock_presets,
};
pub use labels::{LABEL_LINES, LabelLayout, Labels, labels_csv};
pub use layout_options::{
    LayoutOption, apply_layout_option, layout_options, layout_options_then, present_layout,
};
pub use mounting::{MountingHardware, fixing_screws};
pub use order::{function_of, location_of, location_text, tag_cmp};
pub use page::{
    Line, Margins, PageLayout, PageSetup, ReportPage, RowBox, TextBox, layout_page, paginate,
};
pub use plc_hardware::PlcHardware;
pub use plugs::PlugList;
pub use report::{Dependencies, LiveReports, Report, Reports, set_output_hook};
pub use schedule::CableSchedule;
pub use sheets::{GeneratedSheet, SheetFingerprint, fingerprint, sheet_name, sheet_names};
pub use single_line::SingleLineDiagram;
pub use spare::SpareSpace;
pub use stock_bars::{StockBars, stock_of};
pub use strip_diagram::{
    sheet_count as strip_sheet_count, strip_diagram, strip_sheet, terminals_per_sheet,
};
pub use table::{Align, Cell, Column, ReportOutput, Row, Section};
pub use termination::{
    CrimpLine, SLEEVE_TEXT_KEY, TERMINATION_A_KEY, TERMINATION_B_KEY, Termination, TerminationKind,
    bare_ends, crimp_list, stated_sleeve, stated_termination,
};
pub use toc::{PanelContents, TableOfContents, document_kind};
pub use wire_defaults::{SIZES_MM2, UnsetWires, WireDefaults, apply_wire_defaults, unset_wires};
pub use wirecut::{
    CableRun, END_PROCESSING_KEY, FERRULE_KEY, JOB_COLUMNS, STRIP_LENGTH_KEY, StripBasis, WireCut,
    WireCutJob, WireEnd, cable_runs, duct_capacities_mm2, duct_names, end_basis_text,
    hookup_cut_mm, typical_strip_mm, wire_cut_csv, wire_cut_jobs, wire_cut_jobs_with,
};
pub use wireit::{
    DONE_KEY as WIREIT_DONE_KEY, DuctStep, Progress as WireItProgress, WireClass, WireItPlan,
    WireItStep, is_done as wire_it_done, on_main_circuit, orphaned as wire_it_orphaned,
    progress as wire_it_progress, set_done as wire_it_set_done, wire_class, wire_it_plan,
};
pub use wires::WireList;

use novo_core::Project;

/// The built-in reports, in the order they are listed and exported.
pub fn standard_reports() -> Vec<Box<dyn Report>> {
    vec![
        Box::new(TableOfContents),
        Box::new(BillOfMaterials),
        Box::new(DeviceList),
        Box::new(WireList),
        Box::new(CutList::default()),
        Box::new(WireCut),
        Box::new(TerminalDiagram),
        Box::new(TerminalDistribution),
        Box::new(CableDiagram),
        Box::new(IoList),
        Box::new(PlcHardware),
        Box::new(CableSchedule),
        Box::new(PlugList),
        Box::new(Labels),
        Box::new(SingleLineDiagram),
        Box::new(SpareSpace),
        Box::new(BusbarSupports),
        Box::new(DoorWiring),
        Box::new(StockBars),
        Box::new(MountingHardware),
        Box::new(FrontMatter),
        Box::new(DesignReport),
        Box::new(Checklist),
        Box::new(query::SavedQueries),
    ]
}

/// Generates every built-in report once, without a cache: for exports and
/// scripts.
pub fn generate_all(project: &Project) -> Vec<ReportOutput> {
    standard_reports()
        .iter()
        // "My reports" is left out of an export until the project has one.
        .filter(|report| {
            (report.id() != query::SavedQueries::ID || !query::Presets::of(project).list.is_empty())
                && (report.id() != DesignReport::ID || DesignReport::present(project))
                && (report.id() != Checklist::ID || Checklist::present(project))
        })
        // Likewise the PLC hardware list in a project without PLC cards.
        .filter(|report| report.id() != PlcHardware::ID || plc_hardware::has_hardware(project))
        .map(|report| report.generate(project))
        .collect()
}
