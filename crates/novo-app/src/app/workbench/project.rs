//! The project windows: settings, information, rules, pin templates, the new crane and plant projects, languages.

/// The project windows: settings, information, rules, pin templates, the new crane and plant projects, languages.
#[derive(Default)]
pub(crate) struct ProjectWindows {
    /// The Project settings window (drawing standard) is open.
    pub(in crate::app) settings: bool,
    /// The Project information fields while the Project settings window is
    /// open: typed text, saved when a field loses focus.
    pub(in crate::app) info: Option<Vec<String>>,
    /// The Project rules window is open.
    pub(in crate::app) rules: bool,
    /// The company pin templates being edited in the Project rules window.
    pub(in crate::app) pin_templates_text: Option<String>,
    /// The New pump station / motor control centre window.
    pub(in crate::app) plant_new: Option<crate::app::template::plants::PlantOptions>,
    /// The Title block window, while it is open.
    pub(in crate::app) wire_texts: bool,
    /// The Drawing style window while it is open, with the sizes being set.
    pub(in crate::app) drawing_style: Option<novo_canvas::model::DrawingLook>,
    pub(in crate::app) clean_up: Option<crate::app::clean_up::CleanUp>,
    pub(in crate::app) page_table: Option<crate::app::page_table::PageTable>,
    pub(in crate::app) title_block: Option<crate::app::title_block::TitleBlockWindow>,
    /// The Languages window, while it is open.
    pub(in crate::app) languages: Option<crate::app::languages::LanguagesWindow>,
}
