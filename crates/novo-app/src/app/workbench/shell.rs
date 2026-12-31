//! The shell windows: preferences, shortcut sheet, icon gallery, page switcher, app menu and the Export or Import centre.

/// The shell windows: preferences, shortcut sheet, icon gallery, page switcher, app menu and the Export or Import centre.
#[derive(Default)]
pub(crate) struct ShellWindows {
    /// The Preferences window is open.
    pub(in crate::app) preferences: bool,
    /// Preferences is on its 3D view page.
    pub(in crate::app) preferences_3d: bool,
    /// The Preferences section to scroll to, and for how many more frames.
    pub(in crate::app) preferences_find: Option<(String, u8)>,
    /// The shortcut sheet (`?`).
    pub(in crate::app) shortcuts: crate::app::shortcuts_sheet::ShortcutSheet,
    pub(in crate::app) icon_gallery: crate::app::icon_gallery::IconGallery,
    pub(in crate::app) ui_kit_gallery: crate::app::ui_kit_gallery::UiKitGallery,
    pub(in crate::app) frame_readout: crate::app::frame_budget::Readout,
    pub(in crate::app) page_switcher: crate::app::top_bar::PageSwitcher,
    pub(in crate::app) app_menu: crate::app::app_menu::AppMenu,
    /// The Export or Import centre, while it is open.
    pub(in crate::app) centre: Option<crate::app::centre::CentreWindow>,
}
