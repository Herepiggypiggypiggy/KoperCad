//! Preferences remembered between sessions.

use novo_editor::tool::{ConnectMode, WiringMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Times a hint is followed before it stops showing.
pub const HINT_LIMIT: u32 = 3;
const MAX_RECENT: usize = 10;
const MAX_RECENT_ACTIONS: usize = 20;
const MAX_SAVED_VIEWS: usize = 20;

/// Where a project was left: the page (by position) and the view on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
    pub path: PathBuf,
    pub page: usize,
    /// World x, world y, zoom.
    pub view: [f32; 3],
}

/// Whether the tool dock shows a word beside each icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockLabels {
    /// When the canvas is wide enough (the default).
    Auto,
    Always,
    Never,
}

/// The menu words in the top bar until a person chooses: hidden, the app
/// menu behind the mark is the one menu (docs/design/visual-redesign.md
/// section 13, readiness plan T3). A choice in Preferences wins. The QA
/// suite's `@env KOPERCAD_MENU_NAMES=1` shows them for the scenarios that
/// click a menu word.
pub const MENU_NAMES_DEFAULT: bool = false;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether the outline takes space beside the canvas. `None` pins it
    /// on wide windows only (docs/DESIGN.md §3).
    pub outline_pinned: Option<bool>,
    /// The project open when the app last ran, reopened on start.
    pub last_open: Option<PathBuf>,
    /// Where the latest projects were left, newest first.
    pub saved_views: Vec<SavedView>,
    /// Most recently used project files, newest first.
    pub recent_projects: Vec<PathBuf>,
    /// Ids of recently run actions, newest first; the palette lists them first.
    pub recent_actions: Vec<String>,
    /// How the wire tool takes clicks, `"corners"` or `"lines"`: the
    /// person's preference, not the project's (docs/design/wiring-modes.md).
    pub wiring_mode: String,
    /// What a drop does about facing free pins, `"draw"`, `"ask"` or
    /// `"never"` (docs/DESIGN.md §2): a per-user preference.
    pub connect_mode: String,
    /// The initials a revision is issued under (docs/DESIGN.md §7),
    /// asked once and remembered.
    pub initials: String,
    /// Whether moving a symbol leaves its wires behind as open ends by
    /// default (Shift does the other one): a per-user preference. Off, the
    /// default, a moved symbol takes its wires along. (An earlier build
    /// stored the opposite choice as `move_carries`, defaulting to leaving
    /// them; that key is ignored so nobody keeps a default they never chose.)
    pub move_leaves_wires: bool,
    /// Whether a symbol in hand shows NO lines to what it stands in line with (they show by
    /// default).
    pub hide_align_guides: bool,
    /// Whether the live view skips its animations: states switch at once
    /// and a running motor shows an arrow instead of spinning.
    pub reduce_motion: bool,
    /// Whether the eight menu words sit in the top bar beside the mark.
    /// `None` takes [`MENU_NAMES_DEFAULT`]; a choice made in Preferences is
    /// kept whatever the default becomes.
    pub menu_names: Option<bool>,
    /// How tightly the contact table under a coil is drawn, `"full"` or
    /// `"compact"` (empty: full): a per-user preference.
    pub xref_density: String,
    /// Whether the contact table under a coil leaves out the contacts the
    /// device has but the drawing does not use (shown dim by default).
    pub xref_hide_spare: bool,
    /// Whether a part assigned to a device is NOT written on the drawing by
    /// default (a per-user choice; empty settings write it). Each device can
    /// still turn its part number on or off in the Inspector.
    pub part_numbers_off: bool,
    /// Whether device symbols leave out their pin numbers (13/14, A1/A2)
    /// on screen; they are drawn by default.
    pub hide_pin_numbers: bool,
    /// Whether cross references (contact tables, contact locations) are
    /// drawn `"full"` (empty), `"faded"` or `"hidden"` on screen: a
    /// per-user choice that never changes the printed drawing.
    pub xref_view: String,
    /// How strongly faded cross references are faded: `"light"`, `"medium"`
    /// (empty) or `"strong"`.
    pub xref_fade: String,
    /// The colour theme, `"dark"` (empty), `"light"` or `"system"`.
    pub appearance_theme: String,
    /// The interface density, `"standard"` (empty), `"compact"` or `"touch"`.
    pub appearance_density: String,
    /// `"high"` for the high contrast palettes; empty (the default) is the
    /// standard contrast.
    pub appearance_contrast: String,
    /// Words beside the dock icons: `""` (auto: when the canvas has room),
    /// `"always"` or `"never"` (icons only, names stay in the tooltips).
    pub dock_labels: String,
    /// The Schematic tools sit on the left edge (the rail) instead of the
    /// bottom edge (the tool bar, the default).
    pub tools_left: bool,
    /// Whether the tool rail shows icon, name and key (the button at its foot).
    pub rail_expanded: bool,
    /// The interface size in percent: 90, 100 (empty or 0), 125, 150 or 200,
    /// on top of the system's own scaling.
    pub ui_scale: u32,
    /// The smallest text on the drawing, in screen points: 11 or 13; empty
    /// or 0 is the standard 9.
    pub text_floor: u32,
    /// Draw moving things (fans, live flow, the 3D spin) half as often.
    pub light_animation: bool,
    /// How long the pointer rests before a tooltip opens: `"quick"`,
    /// `"slow"` or empty (the standard half second).
    pub tooltip_wait: String,
    /// The optional Claude assistant (off until the person turns it on).
    pub ai: novo_ai::config::AiSettings,
    /// Whether the status bar is switched off (docs/design/workspaces.md §7).
    pub hide_status_bar: bool,
    /// The one-time pointer to Touch layout has been shown.
    pub touch_hint_seen: bool,
    /// The workspace shown when the app last ran (`Workspace::id`),
    /// reopened with the project when it is available again
    /// (docs/design/workspaces.md §4.1).
    pub last_workspace: String,
    /// Each workspace's panels as the person left them, by `Workspace::id`.
    /// A workspace with no entry has its default layout.
    ///
    /// Keys are `"<slot>/<size class>"` (`layout_presets`): a layout is kept
    /// per preset and per window size. A plain workspace id is the layout
    /// written before sizes existed and is the fallback.
    pub workspaces: BTreeMap<String, WorkspaceLayout>,
    /// The layout preset last on screen (`layout_presets::Slot::id`).
    pub last_slot: String,
    /// The split view as it was left; empty for one view (app/split).
    pub split_view: String,
    /// How far the fast-keys walk-through is (docs/ONBOARDING-DESIGN.md §2).
    pub onboarding: Onboarding,
    /// The DWG converter program the person chose (`dwg2dxf` or the ODA File
    /// Converter), tried before the ones KoperCAD finds itself.
    pub dwg_converter: Option<PathBuf>,
    /// A shared macro folder (a company library on a network drive): the
    /// macro browser lists it beside the person's own macros and offers
    /// newer revisions of macros a project was built from.
    pub company_macros: Option<PathBuf>,
    /// The name commissioning decisions are recorded under, as the person typed
    /// it. Empty until they do: the login name is never filled in for them.
    pub commissioning_name: String,
    /// The start of the name a new page group gets (`G` makes `=G1`) in a
    /// project with no group to continue. Empty: the default.
    pub group_prefix: String,
    /// The same for a new cabinet (`A` makes `+A1`). Empty: the default.
    pub cabinet_prefix: String,
    /// How often each one-time hint was followed, by hint id
    /// (`app/tips/mod.rs`, docs/design/discoverability.md layer 4). A hint
    /// stops showing once followed [`HINT_LIMIT`] times; Help > Show hints
    /// again clears the counters.
    pub hints_seen: BTreeMap<String, u32>,
    /// The id of the newest What's new entry the person has opened the
    /// list over (`assets/whats-new.md`); empty on a first run.
    pub whats_new_seen: String,
    /// Camera positions saved in the 3D view, per user, not in the project.
    pub camera_views: Vec<CameraBookmark>,
    /// A swipe in wheel lines pans the 3D view instead of zooming (Windows
    /// touchpads); the 3D toolbar's Layers > Trackpad pans.
    pub trackpad_pans: bool,
    /// What the person last chose in File > Export drawings > Export PDF with options...
    /// (`app/pdf_options.rs`): a per-user preference, kept in the settings
    /// file under the user's profile.
    pub pdf_choice: PdfChoice,
    /// Paper, scale, margins and page numbers last chosen in the print
    /// preview (`app/print_preview.rs`), per user.
    pub print_choice: PrintChoice,
    /// Saved plot sets (`app/print_preview.rs`), by project: the tag of the
    /// project file's path (`pdf::owner_tag`), so two projects keep their
    /// own sets. Per user, not in the project file.
    pub plot_sets: BTreeMap<String, Vec<PlotSetChoice>>,
    /// What the program wrote for each project and the output folder the
    /// person chose (`app/outputs.rs`, the Export centre), by the same
    /// project tag as `plot_sets`. Per user, not in the project file.
    pub outputs: BTreeMap<String, novo_workflow::outputs::OutputLog>,
    /// A folder of the person's own symbols (`*.toml`, ids relative to the
    /// folder), offered beside the built-in pack. Per user, not in the
    /// project.
    pub symbol_folder: Option<PathBuf>,
    /// Seconds between the writes that keep the open project and its
    /// recovery file current. 0: the default (`DEFAULT_AUTOSAVE_SECONDS`).
    pub autosave_seconds: u32,
    /// What the 3D view starts with (Preferences > 3D view).
    pub view3d: View3dPrefs,
    /// The colours of the heat and airflow scales (`novo_theme::heat::HeatMap`
    /// id; empty: the default, no violet). Chosen in the Heat panel, Display,
    /// Colours: a per-user choice, never in the project.
    pub heat_colours: String,
}

/// The autosave interval when the person has not chosen one.
pub const DEFAULT_AUTOSAVE_SECONDS: u32 = 10;
/// The intervals Preferences offers, in seconds.
pub const AUTOSAVE_CHOICES: [u32; 5] = [10, 30, 60, 120, 300];

/// The 3D view's preferences (Preferences > 3D view): per user, never in the
/// project. Empty and zero values are the defaults, so a settings file from
/// an older build loads unchanged.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View3dPrefs {
    /// Render quality, `""` (full), `"balanced"` or `"fast"`: sets the
    /// shadows, the metal finish and the occlusion the view starts with and
    /// whenever the choice changes. The frame governor still steps a slow
    /// GPU down by itself.
    pub quality: String,
    /// Edges drawn over the faces: off keeps the shapes clean.
    pub hide_edges: bool,
    /// Tag labels over the picture: off hides them.
    pub hide_labels: bool,
    /// Perspective lens, `"narrow"`, `"normal"` (empty) or `"wide"`.
    pub lens: String,
    /// The view the 3D workspace opens with, `"iso"` (empty), `"front"`,
    /// `"right"`, `"left"`, `"top"`.
    pub start_view: String,
    /// The unit measured lengths are written in, `"mm"` (empty), `"cm"` or
    /// `"in"`. The project, the files and the typed boxes stay in mm.
    pub unit: String,
    /// What is on when the app starts, by option command id: a missing id
    /// takes the view's own default.
    pub start_layers: BTreeMap<String, bool>,
}

/// The lenses Preferences offers: id, label and vertical field of view in degrees.
pub const LENSES: [(&str, &str, f32); 5] = [
    ("tele", "Telephoto", 12.0),
    ("narrow", "Narrow", 20.0),
    ("normal", "Normal", 35.0),
    ("wide", "Wide", 50.0),
    ("ultrawide", "Ultra wide", 75.0),
];

/// The first views Preferences offers: id and label.
pub const START_VIEWS: [(&str, &str); 5] = [
    ("iso", "Isometric"),
    ("front", "Front"),
    ("right", "Right"),
    ("left", "Left"),
    ("top", "Top"),
];

impl View3dPrefs {
    /// The vertical field of view of the lens, radians.
    pub fn fov_y(&self) -> f32 {
        let id = if self.lens.is_empty() {
            "normal"
        } else {
            &self.lens
        };
        LENSES
            .iter()
            .find(|(i, _, _)| *i == id)
            .map_or(35.0, |(_, _, deg)| *deg)
            .to_radians()
    }

    /// The lens id, empty taken as normal.
    pub fn lens_id(&self) -> &str {
        LENSES
            .iter()
            .find(|(i, _, _)| *i == self.lens)
            .map_or("normal", |(i, _, _)| *i)
    }

    /// The first view id, an unknown one taken as isometric.
    pub fn start_view_id(&self) -> &str {
        START_VIEWS
            .iter()
            .find(|(i, _)| *i == self.start_view)
            .map_or("iso", |(i, _)| *i)
    }

    /// The quality id, an unknown one taken as full.
    pub fn quality_id(&self) -> &str {
        match self.quality.as_str() {
            "balanced" => "balanced",
            "fast" => "fast",
            _ => "full",
        }
    }
}

/// A saved 3D camera: where it looks from, in the view's own units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraBookmark {
    pub name: String,
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y: f32,
    pub orthographic: bool,
}

/// The choices of the PDF options dialog. [`PdfChoice::default`] is what the
/// one-click Export PDF commands always write, whatever was chosen here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfChoice {
    /// `"all"`, `"current"`, `"ranges"`, `"changed"` (since the latest revision), or `"function"`
    /// and `"location"` for a PDF of each.
    pub scope: String,
    /// Page numbers for `scope == "ranges"`: `1-3, 5, 7-` (1 is the first
    /// page in the project's order).
    pub ranges: String,
    /// One bookmark per page.
    pub bookmarks: bool,
    /// Clickable links between a device's parts and interruption points.
    pub links: bool,
    /// Cross reference text next to symbols.
    pub xref_notes: bool,
    /// The title block's revision row.
    pub title_revisions: bool,
    /// A dot on the bookmark of pages changed since the latest revision.
    pub changed_marks: bool,
    /// The design checks as report pages after the drawing.
    pub checks_appendix: bool,
    /// The open review notes as numbered bubbles on the pages, and a list of
    /// them after the drawing.
    pub review_notes: bool,
    /// A rendered picture of the cabinet on a page after the drawing.
    pub cabinet_picture: bool,
    /// The view of that picture: `workspace`, `iso`, `front`, `back`, `left`,
    /// `right` or `top`.
    pub picture_view: String,
    /// A second picture with the door open as far as it goes.
    pub picture_door: bool,
    /// A further picture with the devices coloured by the heat result.
    pub picture_heat: bool,
    /// `"black"` (print style) or `"colour"`.
    pub look: String,
    /// The document title; empty uses the project name.
    pub title: String,
    /// The language of the texts in the drawing: empty as on screen, `"typed"`, or a language of
    /// the project's table with `"+typed"` behind it to keep the typed text beside it.
    pub language: String,
    /// The word across every page. Never remembered: a stamp belongs to one export.
    #[serde(skip)]
    pub stamp: String,
}

impl Default for PdfChoice {
    fn default() -> Self {
        Self {
            scope: "all".into(),
            ranges: String::new(),
            bookmarks: true,
            links: true,
            xref_notes: true,
            title_revisions: true,
            changed_marks: true,
            checks_appendix: true,
            review_notes: false,
            cabinet_picture: false,
            picture_view: "workspace".into(),
            picture_door: false,
            picture_heat: false,
            look: "black".into(),
            title: String::new(),
            language: String::new(),
            stamp: String::new(),
        }
    }
}

/// How the print preview places sheets on paper (`novo_pdf::PrintSetup`).
/// Whole numbers only, so settings compare exactly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintChoice {
    /// `PrintPaper::key`: `"sheet"`, `"a4"`, `"a3"`, ...
    pub paper: String,
    /// `Orientation::key`: `"auto"`, `"landscape"` or `"portrait"`.
    pub orientation: String,
    /// Fit the sheet to the paper; otherwise print at `percent`.
    pub fit: bool,
    /// The fixed scale in percent (100 is true size).
    pub percent: u32,
    /// Empty paper on every side, in millimetres.
    pub margin_mm: u32,
    pub centre: bool,
    /// `Page n of N` and the sheet name under every sheet.
    pub page_numbers: bool,
    /// Sheets that share a paper: 1, 2 or 4.
    pub per_paper: u32,
}

impl Default for PrintChoice {
    fn default() -> Self {
        Self {
            paper: "a4".into(),
            orientation: "auto".into(),
            fit: true,
            percent: 100,
            margin_mm: 8,
            centre: true,
            page_numbers: true,
            per_paper: 1,
        }
    }
}

/// A saved set of pages with the way to print them: one PDF.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotSetChoice {
    pub name: String,
    /// The page names in the set, in the project's order. Names, not ids:
    /// a set survives a project reopened from a copy.
    pub pages: Vec<String>,
    pub print: PrintChoice,
    /// `"black"` or `"colour"`, as in the PDF options.
    pub look: String,
    /// The design checks page at the end.
    pub checks: bool,
    /// The 3D picture of the cabinet page, after the drawing.
    pub picture: bool,
}

impl Default for PlotSetChoice {
    fn default() -> Self {
        Self {
            name: String::new(),
            pages: Vec::new(),
            print: PrintChoice::default(),
            look: "black".into(),
            checks: false,
            picture: false,
        }
    }
}

/// The walk-through's progress, per user: kept so closing the app mid-way
/// resumes, and so a skipped walk-through never comes back by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Onboarding {
    /// Step ids the person has done, in the order they did them.
    pub ticked: Vec<String>,
    /// Skipped, or all steps done and closed: never shown by itself again.
    pub dismissed: bool,
    /// The walk-through has been opened at least once, so the start panel
    /// stops pointing at it.
    pub started: bool,
}

impl Onboarding {
    pub fn is_ticked(&self, step: &str) -> bool {
        self.ticked.iter().any(|t| t == step)
    }

    /// Ticks a step; true when it was not ticked before.
    pub fn tick(&mut self, step: &str) -> bool {
        if self.is_ticked(step) {
            return false;
        }
        self.ticked.push(step.to_owned());
        true
    }

    /// Starts over, shown again (the command's reset).
    pub fn restart(&mut self) {
        self.ticked.clear();
        self.dismissed = false;
        self.started = true;
    }
}

/// What one workspace remembers about its panels: a snapshot taken when the
/// person leaves it and put back when they return. Per user, not per
/// project, because it describes their screen. Strings keep an old settings
/// file readable when a panel is renamed or removed; an unknown one means
/// the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceLayout {
    /// Whether the outline takes space beside the canvas; `None` follows
    /// the window width.
    pub outline_pinned: Option<bool>,
    /// `"pages"`, `"issues"` or `"changes"`.
    pub outline_mode: String,
    /// `"terminals"`, `"cables"` or `"devices"`; `None` is closed.
    pub drawer: Option<String>,
    /// Whether the inspector stays docked with nothing selected; `None`
    /// leaves it as it is.
    pub inspector_pinned: Option<bool>,
    /// The floating panels the person moved in this layout, by panel id,
    /// with their top left corner in points. A panel not named sits at its
    /// own side of the canvas.
    pub panels: BTreeMap<String, [i32; 2]>,
}

impl Settings {
    /// Whether the menu words are in the top bar (see [`MENU_NAMES_DEFAULT`]).
    pub fn show_menu_names(&self) -> bool {
        self.menu_names.unwrap_or_else(|| {
            std::env::var_os("KOPERCAD_MENU_NAMES").is_some_and(|v| v == "1") || MENU_NAMES_DEFAULT
        })
    }

    /// The theme the person chose; dark by default.
    pub fn theme_choice(&self) -> novo_theme::ThemeChoice {
        novo_theme::ThemeChoice::from_id(&self.appearance_theme)
    }

    /// The interface scale as a factor: 0.9, 1.0, 1.25, 1.5 or 2.0.
    pub fn ui_scale_factor(&self) -> f32 {
        match self.ui_scale {
            90 => 0.9,
            125 => 1.25,
            150 => 1.5,
            200 => 2.0,
            _ => 1.0,
        }
    }

    /// The seconds the pointer rests before a tooltip opens.
    pub fn tooltip_delay(&self) -> f32 {
        match self.tooltip_wait.as_str() {
            "quick" => 0.15,
            "slow" => 1.5,
            _ => 0.5,
        }
    }

    /// The smallest text on the drawing in screen points: smaller labels are
    /// enlarged to it, or hidden by priority when there is no room.
    pub fn text_floor_px(&self) -> f32 {
        match self.text_floor {
            11 => 11.0,
            13 => 13.0,
            _ => novo_canvas::declutter::MIN_TEXT_PX,
        }
    }

    /// Whether the person chose high contrast.
    pub fn high_contrast(&self) -> bool {
        self.appearance_contrast == "high"
    }

    /// View > Touch layout: the Touch density, one setting that the large
    /// buttons of Commissioning and Build mode read too.
    pub fn touch_layout(&self) -> bool {
        self.density_choice() == novo_theme::Density::Touch
    }

    /// Switches Touch layout. Off goes back to Standard; a Compact choice
    /// is left alone when it is already off.
    pub fn set_touch_layout(&mut self, on: bool) {
        if on {
            self.appearance_density = novo_theme::Density::Touch.id().into();
        } else if self.touch_layout() {
            self.appearance_density.clear();
        }
    }

    /// The density the person chose; standard by default.
    pub fn density_choice(&self) -> novo_theme::Density {
        novo_theme::Density::from_id(&self.appearance_density)
    }

    /// How cross references are shown on screen.
    pub fn xref_view(&self) -> XrefView {
        XrefView::from_id(&self.xref_view)
    }

    /// The opacity (0 to 255) of a faded cross reference.
    pub fn xref_fade_alpha(&self) -> u8 {
        XrefFade::from_id(&self.xref_fade).alpha()
    }

    /// The density of the coil contact table.
    pub fn xref_density(&self) -> novo_canvas::model::NoteDensity {
        novo_canvas::model::NoteDensity::from_id(&self.xref_density)
    }

    /// The autosave interval: a chosen one inside the offered range, else
    /// the default.
    pub fn autosave_interval(&self) -> std::time::Duration {
        let s = match self.autosave_seconds {
            0 => DEFAULT_AUTOSAVE_SECONDS,
            s => s.clamp(
                AUTOSAVE_CHOICES[0],
                AUTOSAVE_CHOICES[AUTOSAVE_CHOICES.len() - 1],
            ),
        };
        std::time::Duration::from_secs(u64::from(s))
    }

    /// The dock-label choice; auto unless the person chose otherwise.
    pub fn dock_labels(&self) -> DockLabels {
        match self.dock_labels.as_str() {
            "always" => DockLabels::Always,
            "never" => DockLabels::Never,
            _ => DockLabels::Auto,
        }
    }

    pub fn set_dock_labels(&mut self, labels: DockLabels) {
        self.dock_labels = match labels {
            DockLabels::Auto => "",
            DockLabels::Always => "always",
            DockLabels::Never => "never",
        }
        .to_owned();
    }

    pub const STORAGE_KEY: &str = "novo_settings";

    /// The wiring mode; Corners unless the person chose Lines.
    pub fn wiring_mode(&self) -> WiringMode {
        match self.wiring_mode.as_str() {
            "lines" => WiringMode::Lines,
            _ => WiringMode::Corners,
        }
    }

    pub fn set_wiring_mode(&mut self, mode: WiringMode) {
        self.wiring_mode = match mode {
            WiringMode::Corners => "corners",
            WiringMode::Lines => "lines",
        }
        .to_owned();
    }

    /// The auto-connection mode; Ask unless the person chose otherwise.
    pub fn connect_mode(&self) -> ConnectMode {
        match self.connect_mode.as_str() {
            "ask" => ConnectMode::Ask,
            "never" => ConnectMode::Never,
            "draw" => ConnectMode::Draw,
            _ => ConnectMode::Ask,
        }
    }

    pub fn set_connect_mode(&mut self, mode: ConnectMode) {
        self.connect_mode = match mode {
            ConnectMode::Draw => "draw",
            ConnectMode::Ask => "ask",
            ConnectMode::Never => "never",
        }
        .to_owned();
    }

    pub fn remember_recent(&mut self, path: &Path) {
        self.recent_projects.retain(|p| p != path);
        self.recent_projects.insert(0, path.to_owned());
        self.recent_projects.truncate(MAX_RECENT);
    }

    /// Keeps where `path` was left. A view that is already the newest one
    /// changes in place.
    pub fn remember_view(&mut self, saved: SavedView) {
        if self.saved_views.first() == Some(&saved) {
            return;
        }
        self.saved_views.retain(|v| v.path != saved.path);
        self.saved_views.insert(0, saved);
        self.saved_views.truncate(MAX_SAVED_VIEWS);
    }

    pub fn saved_view(&self, path: &Path) -> Option<&SavedView> {
        self.saved_views.iter().find(|v| v.path == path)
    }

    pub fn remember_action(&mut self, id: &str) {
        self.recent_actions.retain(|a| a != id);
        self.recent_actions.insert(0, id.to_owned());
        self.recent_actions.truncate(MAX_RECENT_ACTIONS);
    }

    pub fn forget_recent(&mut self, path: &Path) {
        self.recent_projects.retain(|p| p != path);
    }
}

/// How cross references are shown on screen (View > Layers > Cross
/// references). The PDF always prints them in full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XrefView {
    #[default]
    Full,
    /// Full, except where one overlaps a wire, a symbol or text it cannot
    /// move away from: there it is faded.
    Overlap,
    /// Low opacity, so they stay out of the way of lines, parts and text;
    /// the ones of the selected or hovered coil or contact stay full.
    Faded,
    Hidden,
}

impl XrefView {
    pub const ALL: [XrefView; 4] = [
        XrefView::Full,
        XrefView::Overlap,
        XrefView::Faded,
        XrefView::Hidden,
    ];

    pub fn id(self) -> &'static str {
        match self {
            XrefView::Full => "full",
            XrefView::Overlap => "overlap",
            XrefView::Faded => "faded",
            XrefView::Hidden => "hidden",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "overlap" => XrefView::Overlap,
            "faded" => XrefView::Faded,
            "hidden" => XrefView::Hidden,
            _ => XrefView::Full,
        }
    }

    /// Full, then faded where they overlap, then faded, then hidden, then
    /// full again.
    pub fn next(self) -> Self {
        match self {
            XrefView::Full => XrefView::Overlap,
            XrefView::Overlap => XrefView::Faded,
            XrefView::Faded => XrefView::Hidden,
            XrefView::Hidden => XrefView::Full,
        }
    }
}

/// How strongly a faded cross reference is faded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum XrefFade {
    /// About half the opacity: still easy to read.
    Light,
    /// About a quarter.
    #[default]
    Medium,
    /// About an eighth: only a trace.
    Strong,
}

impl XrefFade {
    pub fn id(self) -> &'static str {
        match self {
            XrefFade::Light => "light",
            XrefFade::Medium => "medium",
            XrefFade::Strong => "strong",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "light" => XrefFade::Light,
            "strong" => XrefFade::Strong,
            _ => XrefFade::Medium,
        }
    }

    /// Opacity, 0 to 255.
    pub fn alpha(self) -> u8 {
        match self {
            XrefFade::Light => 130,
            XrefFade::Medium => 70,
            XrefFade::Strong => 36,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_is_newest_first_without_duplicates() {
        let mut s = Settings::default();
        s.remember_recent(Path::new("a.novo"));
        s.remember_recent(Path::new("b.novo"));
        s.remember_recent(Path::new("a.novo"));
        assert_eq!(
            s.recent_projects,
            vec![PathBuf::from("a.novo"), PathBuf::from("b.novo")]
        );
    }

    #[test]
    fn the_autosave_interval_defaults_and_stays_in_the_offered_range() {
        use std::time::Duration;
        let mut s = Settings::default();
        assert_eq!(s.autosave_interval(), Duration::from_secs(10));
        s.autosave_seconds = 60;
        assert_eq!(s.autosave_interval(), Duration::from_secs(60));
        s.autosave_seconds = 1;
        assert_eq!(s.autosave_interval(), Duration::from_secs(10));
        s.autosave_seconds = 86_400;
        assert_eq!(s.autosave_interval(), Duration::from_secs(300));
        let old: Settings = ron::from_str("(recent_actions: [\"view.fit\"])").unwrap();
        assert_eq!(old.autosave_seconds, 0);
    }

    #[test]
    fn settings_from_older_versions_still_load() {
        // Older settings had a theme choice and panel toggles; both are gone.
        // Panel toggles went with the Workbench (docs/DESIGN.md §3).
        let old = r#"(theme: Light, show_messages_panel: true, recent_actions: ["view.fit"])"#;
        let s: Settings = ron::from_str(old).unwrap();
        assert_eq!(s.recent_actions, vec!["view.fit"]);
        assert_eq!(s.outline_pinned, None);
    }

    #[test]
    fn the_trackpad_choice_is_off_in_old_settings_and_survives_a_round_trip() {
        let old: Settings = ron::from_str("(recent_actions: [\"view.fit\"])").unwrap();
        assert!(!old.trackpad_pans);
        let on = Settings {
            trackpad_pans: true,
            ..Settings::default()
        };
        let back: Settings = ron::from_str(&ron::to_string(&on).unwrap()).unwrap();
        assert!(back.trackpad_pans);
    }

    #[test]
    fn the_heat_colour_choice_survives_a_restart() {
        use novo_theme::heat::HeatMap;
        // Old settings have no choice: the default map (no violet).
        let old: Settings = ron::from_str("(recent_actions: [\"view.fit\"])").unwrap();
        assert_eq!(HeatMap::from_id(&old.heat_colours), HeatMap::Cividis);
        // Every map written as the panel stores it (`HeatMap::id`) reads back as itself.
        for map in HeatMap::ALL {
            let saved = Settings {
                heat_colours: map.id().into(),
                ..Settings::default()
            };
            let back: Settings = ron::from_str(&ron::to_string(&saved).unwrap()).unwrap();
            assert_eq!(back.heat_colours, map.id());
            assert_eq!(HeatMap::from_id(&back.heat_colours), map);
        }
    }

    #[test]
    fn workspace_layouts_round_trip() {
        let mut s = Settings {
            last_workspace: "cabinet".into(),
            ..Settings::default()
        };
        s.workspaces.insert(
            "schematic".into(),
            WorkspaceLayout {
                outline_pinned: Some(true),
                outline_mode: "issues".into(),
                drawer: Some("cables".into()),
                inspector_pinned: Some(true),
                panels: BTreeMap::from([("inspector".to_owned(), [900, 80])]),
            },
        );
        let text = ron::to_string(&s).unwrap();
        let back: Settings = ron::from_str(&text).unwrap();
        assert_eq!(back, s);
        // Settings written before workspaces existed still load.
        let old: Settings = ron::from_str("(recent_actions: [\"view.fit\"])").unwrap();
        assert!(old.workspaces.is_empty());
        assert_eq!(old.last_workspace, "");
    }

    #[test]
    fn recent_actions_move_to_the_front() {
        let mut s = Settings::default();
        s.remember_action("file.save");
        s.remember_action("view.fit");
        s.remember_action("file.save");
        assert_eq!(s.recent_actions, vec!["file.save", "view.fit"]);
    }

    #[test]
    fn recent_is_capped() {
        let mut s = Settings::default();
        for i in 0..20 {
            s.remember_recent(Path::new(&format!("{i}.novo")));
        }
        assert_eq!(s.recent_projects.len(), MAX_RECENT);
        assert_eq!(s.recent_projects[0], PathBuf::from("19.novo"));
    }
}
