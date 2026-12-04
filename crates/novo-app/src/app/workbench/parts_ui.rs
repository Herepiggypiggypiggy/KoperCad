//! The parts windows: browser, picker catalog, bulk assign, auto assign, parts pass, pin offers and the parts table.

/// The parts windows: browser, picker catalog, bulk assign, auto assign, parts pass, pin offers and the parts table.
#[derive(Default)]
pub(crate) struct PartsWindows {
    /// The Parts window (browser and one-click import), while open.
    pub(in crate::app) window: Option<crate::app::parts::PartsWindow>,
    /// The catalog the part pickers search (inspector, Cables drawer).
    pub(in crate::app) catalog: crate::app::part_picker::PickerCatalog,
    /// The result of a parts bulk import, until closed.
    pub(in crate::app) bulk: Option<crate::app::parts::bulk::BulkReport>,
    /// Part proposals waiting for Accept all or Cancel.
    pub(in crate::app) auto_assign: Option<crate::app::parts::bulk::AutoAssignPreview>,
    /// The Devices drawer filtered to devices without a part, while open.
    pub(in crate::app) pass: Option<crate::app::parts::pass::PartsPass>,
    /// The part last used per device class (`K`), for the parts pass.
    pub(in crate::app) last_by_class: std::collections::HashMap<String, novo_parts::PartKey>,
    /// A rename of part terminals offered after a part was assigned.
    pub(in crate::app) pin_offer: Option<crate::app::pin_offer::PinOffer>,
    /// The text of the company pin names file offered to a new project.
    pub(in crate::app) company_pin_offer: Option<String>,
    pub(in crate::app) table: Option<crate::app::parts::table::PartsTableImport>,
}
