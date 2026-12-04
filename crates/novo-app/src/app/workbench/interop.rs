//! The import windows: AML, DXF report, DWG job, EPLAN import, parts and export, controller wizard, describe dialog.

/// The import windows: AML, DXF report, DWG job, EPLAN import, parts and export, controller wizard, describe dialog.
#[derive(Default)]
pub(crate) struct InteropWindows {
    /// An AutomationML import waiting for the person to confirm.
    pub(in crate::app) aml: Option<crate::app::interop::AmlImport>,
    /// What a DXF background import left out, until closed.
    pub(in crate::app) dxf: Option<crate::app::dxf::DxfReport>,
    /// A DWG being converted in the background.
    pub(in crate::app) dwg_job: Option<crate::app::interop::DwgJob>,
    /// An EPLAN (PXF) import waiting for the person to confirm.
    pub(in crate::app) eplan_import: Option<crate::app::eplan::import::EplanImport>,
    /// Parts read from an EPLAN parts export, waiting for Add.
    pub(in crate::app) eplan_parts: Option<crate::app::eplan::parts::EplanPartsImport>,
    /// A parts database being read on a worker thread.
    pub(in crate::app) eplan_parts_job: Option<crate::app::eplan::parts::EplanPartsJob>,
    /// The EPLAN export options being chosen.
    pub(in crate::app) eplan_export: Option<crate::app::eplan::export::EplanExport>,
    /// The options the last EPLAN export used, offered again next time.
    pub(in crate::app) eplan_export_last: Option<crate::app::eplan::export::EplanExport>,
    /// The "Get the EPLAN export script" guide, open after the files are
    /// written.
    pub(in crate::app) eplan_guide: Option<crate::app::interop::EplanGuide>,
    /// The controller profile import wizard, while open.
    pub(in crate::app) controller_wizard:
        Option<Box<crate::app::controller::import::ControllerWizard>>,
    /// The description recipe editor.
    pub(in crate::app) describe: Option<crate::app::describe_recipes::DescribeDialog>,
}
