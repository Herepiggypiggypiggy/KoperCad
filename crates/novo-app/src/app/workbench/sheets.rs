//! The page form, sheet import, variant options, generate and place list windows.

/// The page form, sheet import, variant options, generate and place list windows.
#[derive(Default)]
pub(crate) struct SheetWindows {
    /// The new pages, group and panel form, while open.
    pub(in crate::app) page_form: Option<crate::app::pages::PageForm>,
    /// The spreadsheet import preview, while it is open.
    pub(in crate::app) import: Option<crate::app::sheet_import::SheetImport>,
    /// Which sheet of a generated page the canvas shows (0 for the first).
    pub(in crate::app) sheet: usize,
    /// The Project options and variants window, while open.
    pub(in crate::app) options: Option<crate::app::variants::OptionsWindow>,
    /// The Generate pages from a spec sheet window, while open.
    pub(in crate::app) generate: Option<crate::app::variants::GenerateWindow>,
    /// The novo_xref::Place from a list window, while open.
    pub(in crate::app) text_circuit: Option<crate::app::text_circuit::TextCircuitWindow>,
    pub(in crate::app) connect_list: Option<crate::app::connect_list::ConnectListWindow>,
    pub(in crate::app) place_list: Option<crate::app::place_list::PlaceListWindow>,
}
