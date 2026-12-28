//! The PLC windows: renumber I/O, tag import, I/O list review, card form and overview.

/// The PLC windows: renumber I/O, tag import, I/O list review, card form and overview.
#[derive(Default)]
pub(crate) struct PlcWindows {
    /// The `renumber io` preview waiting for Enter or Esc, per station.
    pub(in crate::app) renumber: Option<Vec<novo_plc::commands::RenumberPlan>>,
    /// The PLC tag import preview (file name and plan), waiting for Enter or Esc.
    pub(in crate::app) import: Option<(String, novo_plc::link::ImportPlan)>,
    /// The I/O list review (file name, plan), waiting for Enter or Esc.
    pub(in crate::app) list: Option<crate::app::plc::list::ListImport>,
    /// The Add PLC card layout dialog.
    pub(in crate::app) card: Option<crate::app::plc::card::PlcCardForm>,
    /// Whether the PLC overview window is open.
    pub(in crate::app) overview: bool,
    /// The PLC workbench: preset, signals and preview, or the project's next steps.
    pub(in crate::app) workbench: crate::app::plc::workbench::Workbench,
}
