//! The engineering windows: calculations, electrical, safety, numbering, device renumber, net trace, selection sheet.

/// The engineering windows: calculations, electrical, safety, numbering, device renumber, net trace, selection sheet.
#[derive(Default)]
pub(crate) struct EngineeringWindows {
    /// The Calculations window, while it is open.
    pub(in crate::app) calculations: Option<crate::app::calculations::CalcWindow>,
    /// The Design review window (`help.design_review`), while it is open.
    pub(in crate::app) design_review: Option<crate::app::design_review::ReviewWindow>,
    /// Score of the last grading per defect project id, for lessons that check a review. Cleared
    /// when the findings change.
    pub(in crate::app) review_scores: std::collections::BTreeMap<String, u32>,
    /// The Electrical inputs window, while it is open.
    pub(in crate::app) electrical: Option<crate::app::electrical::ElectricalWindow>,
    /// The Safety functions window, while it is open.
    pub(in crate::app) safety: Option<crate::app::safety::SafetyWindow>,
    /// The Risk assessment window, while it is open.
    pub(in crate::app) risk: Option<crate::app::safety::risk::RiskWindow>,
    /// The Factory builder window (`sim.factory`), while it is open.
    pub(in crate::app) site_builder: Option<crate::app::site_builder::SiteBuilder>,
    /// The Assembly (IEC 61439) window, while it is open.
    pub(in crate::app) assembly_doc: Option<crate::app::assembly_doc::AssemblyDocWindow>,
    /// The Wire numbering window, while it is open.
    pub(in crate::app) numbering: Option<crate::app::numbering::NumberingWindow>,
    /// Text of the open "Set wire number" prompt.
    pub(in crate::app) number_prompt: Option<String>,
    /// The Renumber devices window, while it is open.
    pub(in crate::app) device_renumber: Option<crate::app::device_renumber::DeviceRenumber>,
    /// The Find and replace window, while it is open.
    pub(in crate::app) find_replace: Option<crate::app::find_replace::FindReplace>,
    /// The Frames and lines window, while it is open.
    pub(in crate::app) shapes: Option<crate::app::shapes::ShapesWindow>,
    /// The Text settings window, while it is open.
    pub(in crate::app) text_settings: Option<crate::app::text_settings::TextSettings>,
    /// The Insert pages window, while it is open.
    /// The Location frames window while it is open, with the place being typed.
    pub(in crate::app) location_frame: Option<String>,
    pub(in crate::app) page_templates: Option<crate::app::page_templates::PageTemplates>,
    pub(in crate::app) insert_pages: Option<crate::app::insert_pages::InsertPages>,
    /// The Drawing check window, while it is open.
    pub(in crate::app) drawing_check: Option<crate::app::drawing_check::DrawingCheck>,
    /// The Swap symbol window, while it is open.
    pub(in crate::app) swap_symbol: Option<crate::app::swap_symbol::SwapSymbol>,
    /// The Select the same window, while it is open.
    pub(in crate::app) select_like: Option<crate::app::select_like::SelectLike>,
    /// The Contact in parallel window, while it is open.
    pub(in crate::app) parallel: Option<crate::app::parallel_contact::ParallelContact>,
    /// The Supply at each device window, while it is open.
    pub(in crate::app) supply_each: Option<crate::app::supply_each::SupplyEach>,
    /// The Terminals in wires window is open.
    pub(in crate::app) wire_terminals: bool,
    /// The Copy a group of pages window, while it is open.
    pub(in crate::app) copy_group: Option<crate::app::copy_group::CopyGroup>,
    /// The Across the coil window is open.
    pub(in crate::app) across_coil: bool,
    /// The Connect in a row window is open.
    pub(in crate::app) connect_row: bool,
    /// The Another contact window is open.
    pub(in crate::app) another_contact: bool,
    /// What a click or a box on the drawing picks.
    pub(in crate::app) pick_only: novo_editor::view::pick_only::PickOnly,
    /// The Copies in a row window, while it is open.
    pub(in crate::app) copies: Option<crate::app::copies::CopiesWindow>,
    /// The Make room window, while it is open.
    pub(in crate::app) make_room: Option<crate::app::make_room::MakeRoomWindow>,
    /// The Colour wires by window, while it is open.
    pub(in crate::app) wire_key: bool,
    /// The Repeat on other pages window, while it is open.
    pub(in crate::app) repeat: Option<crate::app::repeat_text::RepeatWindow>,
    /// The "Insert on the page" window is open.
    pub(in crate::app) insert_object: bool,
    /// The Table on the page window, while it is open.
    pub(in crate::app) table: Option<crate::app::table_on_page::TableWindow>,
    /// The Line up window, while it is open.
    pub(in crate::app) arrange: Option<crate::app::arrange::ArrangeWindow>,
    /// The Tidy page window, while it is open.
    pub(in crate::app) tidy_page: Option<crate::app::tidy_page::TidyPage>,
    /// The Move to page window, while it is open.
    pub(in crate::app) move_to_page: Option<crate::app::move_to_page::MoveToPage>,
    /// The net trace window (`net.trace`), while it is open.
    pub(in crate::app) net_trace: Option<crate::app::net_trace::NetTrace>,
    /// The shared property sheet of the selection (window and inspector).
    pub(in crate::app) selection_sheet: crate::app::selection_sheet::SelectionSheet,
}
