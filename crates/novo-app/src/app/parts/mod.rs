//! The Parts window: browse the part catalog (the starter set, the user's
//! own parts and everything imported), filter by maker, and read a part's
//! dimensions, power loss, clearances and connection data. Each row says
//! whether the part is in the local library or can be imported.
//!
//! The window is a thin view over `novo-parts`: rows come from
//! [`browser_rows`], the library and its source records from
//! [`LocalLibrary`]. Design: `docs/PARTS-LIBRARY-DESIGN.md` (section 3a).

pub(in crate::app) mod bulk;
pub(in crate::app) mod bundle;
pub(in crate::app) mod cad;
pub(in crate::app) mod flags;
pub(in crate::app) mod health;
pub(in crate::app) mod identity;
pub(in crate::app) mod import;
pub(in crate::app) mod pass;
pub(in crate::app) mod pins;
mod practice;
pub(in crate::app) mod quality;
pub(in crate::app) mod suppliers;
pub(in crate::app) mod table;

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::Value;
use novo_interop::part3d::cache::MeshCache;
use novo_interop::part3d::service::{GeometryJob, GeometryService, GeometryState, TIME_LIMIT};
use novo_interop::part3d::{Fallback, MeshOrigin, Quality};
use novo_parts::{
    CadLinks, Catalog, CatalogPart, ConnectionKind, DataSource, DropDecision, FileKind, ImportFlow,
    Lifecycle, LocalLibrary, PartKey, RowAction, Side, SourceRecord, SourceTable, browser_rows,
    decide_drop, default_downloads_dir, default_inbox, default_library_root, display_value,
    is_internal_key, maker_guide, makers_with_files, property_label, user_catalog_path,
};

use novo_theme::table::{
    ROW_HEIGHT, RowState, TableAlign, TableCell, TableColumn, column_widths, table_header,
    table_row,
};
use novo_theme::{Palette, widgets};

use crate::app::parts::cad::{CadAction, CadPanel, Dropped, cad_ui, classify, identity_of};
use crate::app::parts::import::{Checked, Import, Phase};
use crate::app::revisions::today;
use crate::app::{Level, NovoApp};

/// Below this width the detail pane goes under the table instead of beside it.
const NARROW_WIDTH: f32 = 560.0;
/// The detail pane is a share of the window, kept between these widths.
const DETAIL_MIN: f32 = 280.0;
const DETAIL_MAX: f32 = 420.0;

/// The heights of the docked Parts window's table (with a part picked, without) and of the detail
/// below it: shares of the window height (240, 420 and 300 points at 768), never less than a
/// readable number of text lines, so a larger interface size or font keeps whole rows.
fn docked_heights(ui: &egui::Ui) -> ((f32, f32), f32) {
    let screen = ui.ctx().content_rect().height();
    let line = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    (
        (
            (screen * 0.31).max(line * 10.0),
            (screen * 0.55).max(line * 18.0),
        ),
        (screen * 0.39).max(line * 13.0),
    )
}

/// The window's first size: the old 820 x 520 on a small screen, more on a
/// large one so the table is not squeezed (a person can still resize it).
/// Which way the Parts window scrolls as a whole: never sideways; up and down only
/// when it is docked (floating, the list and the detail pane scroll on their own).
fn window_scroll(docked: bool) -> [bool; 2] {
    [false, docked]
}

/// A click on a row asks the detail to come to the top; it does so only while that row is
/// still the picked one (a later pick or a cleared pick drops the request).
fn detail_jump_due(jump_to: &Option<PartKey>, selected: &Option<PartKey>) -> bool {
    jump_to.is_some() && jump_to == selected
}

fn window_size(ctx: &egui::Context) -> [f32; 2] {
    let screen = ctx.content_rect().size();
    [
        (screen.x * 0.68).clamp(820.0, 1240.0),
        (screen.y * 0.78).clamp(520.0, 860.0),
    ]
}

/// State of the open Parts window.
pub(crate) struct PartsWindow {
    query: String,
    /// Only parts of this maker; `None` shows all.
    maker: Option<String>,
    selected: Option<PartKey>,
    /// Scroll the selected row into view on the next frame (set when the
    /// arrow keys move the selection).
    reveal: bool,
    /// The part a click just picked: docked, its detail is scrolled into view once it shows.
    /// Arrow keys in the search box change the pick without this, so they never move the pane.
    jump_to: Option<PartKey>,
    catalog: Catalog,
    library: Option<LocalLibrary>,
    sources: SourceTable,
    /// The import in progress or just finished, shown in the status strip.
    import: Option<Import>,
    /// The folder the Downloads watch looks in.
    downloads: Option<PathBuf>,
    /// The in-app supplier browser: list, session and landing folder.
    suppliers: crate::app::parts::suppliers::Suppliers,
    /// The user's catalog file, where read data is saved.
    catalog_path: Option<PathBuf>,
    /// The part whose Remove from library awaits a second click.
    confirm_remove: Option<PartKey>,
    focus_search: bool,
    /// Frames the search box was asked to take focus.
    focus_tries: u8,
    /// The search box had the keyboard last frame: egui drops focus on
    /// Escape before the window looks, so this is what tells it that Escape
    /// belongs to the search.
    search_had_focus: bool,
    /// Triangles of catalogue actions that failed, shown beside More.
    job_flags: Vec<novo_flags::Flag>,
    /// The ones the person dismissed since the last frame.
    job_dismissed: Vec<novo_flags::FlagId>,
    /// Whether a device is selected on the drawing, so "Use for selected
    /// device" has something to act on. Set every frame.
    pub(in crate::app) device_selected: bool,
    /// The "Find a part" lesson is running: its practice file is offered.
    practice: bool,
    /// Builds the 3D models of imported STEP files in the background;
    /// created on the first frame, when the repaint handle is known.
    geometry: Option<GeometryService>,
    /// The Quality tab (completeness of the catalog).
    quality: crate::app::parts::quality::QualityTab,
    /// The Connection points block of the part detail.
    pins: crate::app::parts::pins::PinsState,
    health: crate::app::parts::health::HealthState,
    /// The New part form, while open.
    new_part: Option<NewPartForm>,
    /// The maker guide (what to download, where to save), while open.
    guide: bool,
    /// The installed ETIM release as one line (`None` until the menu first
    /// asks; `Some(None)` when there is none).
    etim_line: Option<Option<String>>,
    /// An ETIM release being installed on a worker thread (a release can be
    /// hundreds of megabytes): its answer when it is done.
    etim_job: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Add CAD files: matching of downloaded files to parts, while open.
    cad: Option<CadPanel>,
    /// Export and import of a library bundle.
    bundles: crate::app::parts::bundle::BundleUi,
    /// Files dropped or picked that are still being read in the background.
    waiting: Vec<Waiting>,
    /// Repaints the window when a background read finishes; set on the first
    /// frame.
    wake: Option<egui::Context>,
    /// The list rows worked out for the last (search, maker, catalog,
    /// library): redone only when one of them changes, not on every frame.
    rows_cache: std::sync::Mutex<Option<RowsCache>>,
}

/// What the list rows were worked out from, and the rows.
struct RowsCache {
    query: String,
    maker: Option<String>,
    revision: u64,
    len: usize,
    library: Option<(PathBuf, Option<(u64, std::time::SystemTime)>)>,
    rows: std::sync::Arc<Vec<(PartKey, RowAction)>>,
}

/// The fields of the New part form.
#[derive(Default)]
struct NewPartForm {
    maker: String,
    order_number: String,
    type_number: String,
    description: String,
    /// Letter codes, comma separated (`K, Q`).
    letter_codes: String,
    width: String,
    height: String,
    depth: String,
    /// Power loss at rated load, W (feeds the heat estimate).
    loss: String,
    voltage: String,
    current: String,
    error: Option<String>,
}

impl NewPartForm {
    /// The part the form describes, or what is missing.
    fn build(&self) -> Result<CatalogPart, String> {
        let (maker, order) = (self.maker.trim(), self.order_number.trim());
        if maker.is_empty() || order.is_empty() {
            return Err("Maker and order number are required".into());
        }
        let mut part = CatalogPart::new(maker, order);
        part.type_number = self.type_number.trim().to_owned();
        part.description = self.description.trim().to_owned();
        part.letter_codes = self
            .letter_codes
            .split([',', ';', ' '])
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_uppercase)
            .collect();
        let size = |text: &str, name: &str| -> Result<Option<f64>, String> {
            let t = text.trim().replace(',', ".");
            if t.is_empty() {
                return Ok(None);
            }
            match t.parse::<f64>() {
                Ok(v) if v > 0.0 && v.is_finite() => Ok(Some(v)),
                _ => Err(format!("{name} must be a positive number in mm")),
            }
        };
        let dims = (
            size(&self.width, "Width")?,
            size(&self.height, "Height")?,
            size(&self.depth, "Depth")?,
        );
        match dims {
            (None, None, None) => {}
            (Some(width_mm), Some(height_mm), Some(depth_mm)) => {
                part.dimensions = Some(novo_parts::Dimensions {
                    width_mm,
                    height_mm,
                    depth_mm,
                });
                part.dimensions_source = novo_parts::DataSource::Typed;
            }
            _ => return Err("Give width, height and depth together, or none".into()),
        }
        // What the person types is stated as typed, never as the maker's.
        for (text, name, key, zero_ok) in [
            (&self.loss, "Power loss", "power_loss_w", true),
            (&self.voltage, "Voltage", "rated_voltage_v", false),
            (&self.current, "Current", "rated_current_a", false),
        ] {
            let t = text.trim().replace(',', ".");
            if t.is_empty() {
                continue;
            }
            match t.parse::<f64>() {
                Ok(v) if v.is_finite() && (v > 0.0 || (zero_ok && v == 0.0)) => {
                    part.data.insert(key.to_owned(), novo_core::Value::Float(v));
                    part.sources
                        .insert(key.to_owned(), novo_parts::DataSource::Typed);
                }
                _ => return Err(format!("{name} must be a positive number")),
            }
        }
        part.check()?;
        Ok(part)
    }
}

impl PartsWindow {
    pub(crate) fn new(
        catalog: Catalog,
        library: Option<LocalLibrary>,
        sources: SourceTable,
    ) -> Self {
        PartsWindow {
            query: String::new(),
            maker: None,
            selected: None,
            reveal: false,
            jump_to: None,
            catalog,
            library,
            sources,
            import: None,
            downloads: default_downloads_dir(),
            suppliers: crate::app::parts::suppliers::Suppliers::load(),
            catalog_path: user_catalog_path(),
            confirm_remove: None,
            focus_search: true,
            focus_tries: 0,
            search_had_focus: false,
            job_flags: Vec::new(),
            job_dismissed: Vec::new(),
            device_selected: false,
            practice: false,
            geometry: None,
            quality: Default::default(),
            pins: Default::default(),
            health: Default::default(),
            new_part: None,
            guide: false,
            etim_line: None,
            etim_job: None,
            cad: None,
            bundles: Default::default(),
            waiting: Vec::new(),
            wake: None,
            rows_cache: Default::default(),
        }
    }

    /// Swaps in a catalog read again from disk, keeping the selection when
    /// the part is still there.
    pub(in crate::app) fn set_catalog(&mut self, catalog: Catalog) {
        self.catalog = catalog;
        if self
            .selected
            .as_ref()
            .is_some_and(|k| self.catalog.get(k).is_none())
        {
            self.selected = None;
        }
    }

    #[cfg(test)]
    pub(in crate::app) fn set_catalog_path_for_test(&mut self, path: PathBuf) {
        self.catalog_path = Some(path);
    }

    /// Saves a hand-made part into the user's catalog and the open list.
    pub(in crate::app) fn add_user_part(&mut self, part: CatalogPart) -> Result<(), String> {
        let path = self
            .catalog_path
            .clone()
            .ok_or("No profile folder is known, so there is nowhere to save the part")?;
        const TAKEN: &str = "This maker and order number is already in the catalog (select it in the list to edit it)";
        if self.catalog.get(&part.key()).is_some() {
            return Err(TAKEN.into());
        }
        let mut user = if path.exists() {
            Catalog::load(&path).map_err(|e| e.to_string())?
        } else {
            Catalog::new()
        };
        if user.get(&part.key()).is_some() {
            return Err(TAKEN.into());
        }
        user.upsert(part.clone());
        user.save(&path).map_err(|e| e.to_string())?;
        let key = part.key();
        self.catalog.upsert(part);
        self.selected = Some(key);
        Ok(())
    }

    /// The part a dropped or picked file belongs to: the one being
    /// imported, else the selected one.
    pub(in crate::app) fn target(&self) -> Option<CatalogPart> {
        let key = self
            .import
            .as_ref()
            .map(|i| i.key.clone())
            .or_else(|| self.selected.clone())?;
        self.catalog.get(&key).cloned()
    }

    /// Opens a maker's page. A page that belongs to a known supplier (or a
    /// part of a known supplier's maker) opens in the in-app browser, whose
    /// downloads land in Parts without a trip through Explorer; anything
    /// else, and any computer without the web view runtime, uses the normal
    /// browser and the Downloads watch.
    fn open_page(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        maker: Option<&str>,
        order: Option<&str>,
    ) {
        let supplier = self
            .suppliers
            .for_url(url)
            .or_else(|| maker.and_then(|m| self.suppliers.for_maker(m)))
            .map(|s| s.id.clone());
        match supplier {
            Some(id) => self.open_supplier(ctx, &id, order),
            None => ctx.open_url(egui::OpenUrl::new_tab(url.to_owned())),
        }
    }

    fn open_supplier(&mut self, ctx: &egui::Context, id: &str, order: Option<&str>) {
        use crate::app::parts::suppliers::{Opened, Source};
        let opened = self
            .suppliers
            .open(id, order, self.downloads.as_deref(), Source::Window);
        if let Some(Opened::SystemBrowser(url)) = opened {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    /// Every frame: hands what the supplier browser downloaded to the same
    /// pipeline as a file dropped on the window.
    fn pump_suppliers(&mut self, ctx: &egui::Context, now: f64) {
        let pumped = self.suppliers.pump(now);
        if let Some(url) = pumped.open_in_system_browser {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if !pumped.landed.is_empty() {
            self.wait_for(Waiting::Dropped(pumped.landed));
        }
        if self.suppliers.open_name().is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    fn start_import(&mut self, key: &PartKey) {
        let (Some(part), Some(library)) = (self.catalog.get(key), self.library.as_ref()) else {
            return;
        };
        self.import = Some(Import::start(
            part,
            library,
            &self.sources,
            self.downloads.as_deref(),
            &today(),
        ));
    }

    /// Imports a file for the target part. The file is stored and read on a
    /// worker thread (a big ZIP or EDZ must not freeze the window); the
    /// window collects the result in [`PartsWindow::collect_import`].
    fn import_file(&mut self, path: &Path, flow: ImportFlow) {
        self.import_file_checked(path, flow, Checked::default());
    }

    /// [`PartsWindow::import_file`] for a file the matcher looked at: what it
    /// found is said first in the result.
    fn import_file_checked(&mut self, path: &Path, flow: ImportFlow, checked: Checked) {
        let Some(part) = self.target() else {
            return;
        };
        if self.import.as_ref().is_none_or(|i| i.key != part.key()) {
            self.start_import(&part.key());
        }
        let Some(library) = self.library.clone() else {
            if let Some(i) = self.import.as_mut() {
                i.phase = Phase::Failed("there is no profile folder to keep the library in".into());
            }
            return;
        };
        let wake = self.wake.clone();
        let (sources, catalog_path, today) =
            (self.sources.clone(), self.catalog_path.clone(), today());
        if let Some(i) = self.import.as_mut() {
            i.begin_read(
                part,
                path,
                flow,
                library,
                sources,
                catalog_path,
                today,
                checked,
                move || {
                    if let Some(ctx) = &wake {
                        ctx.request_repaint();
                    }
                },
            );
        }
    }

    /// Makes `key` the selected part. A wait for a download belongs to the
    /// part it was started for; picking another part ends it, so a file
    /// dropped next is never filed under the old part.
    fn select(&mut self, key: PartKey) {
        if self
            .import
            .as_ref()
            .is_some_and(|i| i.key != key && matches!(i.phase, Phase::Waiting | Phase::Confirm(_)))
        {
            self.import = None;
        }
        self.selected = Some(key);
    }

    /// One frame of the import: collects a finished read, ends a wait or
    /// read that ran too long, and takes in a file the Downloads watch found.
    fn pump_import(&mut self, now: f64) {
        self.collect_import(now);
        self.judge_downloads();
        if let Some(found) = self.import.as_mut().and_then(|i| i.poll(now)) {
            if found.names_the_part {
                self.import_file(&found.path, ImportFlow::Downloads);
            } else if let Some(i) = self.import.as_mut() {
                i.phase = Phase::Confirm(found.path);
            }
        }
    }

    /// Downloads whose names do not mention the part are read; one whose own
    /// names say it is for the part is imported at once, the others are
    /// listed with the reason.
    fn judge_downloads(&mut self) {
        let Some(part) = self.target() else {
            return;
        };
        let links = self
            .library
            .as_ref()
            .map_or_else(CadLinks::default, |l| CadLinks::load(l.root()));
        let found = match self.import.as_mut() {
            Some(i) if i.phase == Phase::Waiting => {
                // Read in the background; a file not read yet is judged on a
                // later frame.
                crate::app::parts::identity::prefetch(&i.unjudged(), self.wake.clone());
                i.judge_passed_over(&part, &self.catalog, &links)
            }
            _ => None,
        };
        if let Some((path, checked)) = found {
            self.import_file_checked(&path, ImportFlow::Downloads, checked);
        }
    }

    /// A file dropped or picked for the target part. The matcher reads it
    /// first: a file that belongs is imported with its reasons, a file that
    /// says nothing is imported and said to be unchecked, and a file that
    /// looks like another part's opens Add CAD files instead, with the
    /// reasons and a better home ticked.
    fn drop_on_target(&mut self, path: &Path) {
        let Some(part) = self.target() else {
            return;
        };
        if !matches!(classify(path), Dropped::Cad) {
            self.import_file(path, ImportFlow::Manual);
            return;
        }
        let links = self
            .library
            .as_ref()
            .map_or_else(CadLinks::default, |l| CadLinks::load(l.root()));
        match decide_drop(&identity_of(path), &part, &self.catalog, &links) {
            DropDecision::Import { notes } => {
                self.import_file_checked(path, ImportFlow::Manual, Checked { notes, link: true });
            }
            DropDecision::ImportUnchecked { why } => {
                self.import_file_checked(
                    path,
                    ImportFlow::Manual,
                    Checked {
                        notes: vec![why],
                        link: false,
                    },
                );
            }
            DropDecision::Ask { reasons, better } => {
                self.cad = Some(CadPanel::for_doubt(
                    path,
                    &part,
                    reasons,
                    better,
                    &self.catalog,
                    self.library.as_ref().map(LocalLibrary::root),
                    ImportFlow::Manual,
                ));
            }
        }
    }

    /// Starts reading dropped or picked files in the background; the window
    /// goes on painting and handles them once they are read.
    fn wait_for(&mut self, files: Waiting) {
        crate::app::parts::identity::prefetch(files.paths(), self.wake.clone());
        // A second drop while the first is read joins it (or follows it when it
        // is a different kind), so no file is lost.
        match (self.waiting.last_mut(), files) {
            (Some(Waiting::Dropped(have)), Waiting::Dropped(more))
            | (Some(Waiting::AddCad(have)), Waiting::AddCad(more)) => have.extend(more),
            (_, files) => self.waiting.push(files),
        }
        if let Some(ctx) = &self.wake {
            ctx.request_repaint();
        }
    }

    /// The files waiting to be read, once every one has been.
    fn take_read(&mut self) -> Option<Waiting> {
        // Asked again every frame so the files stay wanted, without a call to
        // the disk per file; the disk is looked at once the worker is idle.
        for files in &self.waiting {
            crate::app::parts::identity::keep_asking(files.paths(), self.wake.clone());
        }
        if crate::app::parts::identity::still_reading() {
            return None;
        }
        let first = self.waiting.first()?.paths();
        if !crate::app::parts::identity::ready(first) {
            // A file that changed or was forgotten is read again.
            crate::app::parts::identity::prefetch(first, self.wake.clone());
            return None;
        }
        Some(self.waiting.remove(0))
    }

    /// Installs the ETIM release at `path` on a worker thread; the window
    /// goes on painting and [`PartsWindow::poll_etim`] picks the answer up.
    fn start_etim_install(&mut self, path: PathBuf, dir: Option<PathBuf>) -> Result<(), String> {
        self.start_etim_with(path, dir, |job| {
            std::thread::Builder::new()
                .name("etim-install".into())
                .spawn(job)
                .map(drop)
        })
    }

    /// [`Self::start_etim_install`] with the way a thread is started given,
    /// so a machine that cannot start one can be tried.
    fn start_etim_with(
        &mut self,
        path: PathBuf,
        dir: Option<PathBuf>,
        spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
    ) -> Result<(), String> {
        if self.etim_job.is_some() {
            return Ok(());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        let job = move || {
            slow_for_qa();
            let done = std::panic::catch_unwind(|| install_etim(&path, dir.as_deref()))
                .unwrap_or_else(|_| Err("ETIM release: the file could not be read".into()));
            let _ = tx.send(done);
            if let Some(ctx) = wake {
                ctx.request_repaint();
            }
        };
        match spawn(Box::new(job)) {
            Ok(()) => {
                self.etim_job = Some(rx);
                Ok(())
            }
            Err(e) => Err(format!(
                "ETIM release: the install could not be started ({e}). Close other programs and try again."
            )),
        }
    }

    /// The answer of a finished ETIM install, once.
    fn poll_etim(&mut self) -> Option<Result<String, String>> {
        use std::sync::mpsc::TryRecvError;
        let answer = match self.etim_job.as_ref()?.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err("ETIM release: the install stopped unexpectedly".into())
            }
        };
        self.etim_job = None;
        if let Ok(line) = &answer {
            self.etim_line = Some(Some(line.clone()));
        }
        Some(answer)
    }

    /// Opens Add CAD files for these files.
    fn add_cad_files(&mut self, paths: &[PathBuf]) {
        self.cad = Some(CadPanel::new(
            paths,
            &self.catalog,
            self.library.as_ref().map(LocalLibrary::root),
            ImportFlow::Manual,
        ));
    }

    /// Moves the import's clocks on and merges what a finished read added
    /// into the open catalog. Called every frame.
    fn collect_import(&mut self, now: f64) {
        if let Some(done) = self.import.as_mut().and_then(|i| i.tick(now)) {
            for p in done.changed {
                self.catalog.upsert_import(p);
            }
        }
        if let Some(panel) = self.cad.as_mut() {
            for p in panel.poll() {
                self.catalog.upsert(p);
            }
        }
        let added = self.bundles.poll();
        if !added.is_empty() {
            for p in &added {
                self.catalog.upsert(p.clone());
            }
            if let Some(path) = self.catalog_path.as_deref()
                && let Err(e) = crate::app::parts::import::save_parts_to_user_catalog(path, &added)
            {
                self.bundles
                    .note(format!("The parts could not be saved to your catalog: {e}"));
            }
        }
    }

    /// Asks for a STEP file and stores it for the selected part.
    fn choose_model(&mut self) {
        if let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Choose the 3D model (STEP)")
            .add_filter("STEP model", &["stp", "step"])
            .pick_file()
        {
            self.import_file(&path, ImportFlow::Manual);
        }
    }

    /// The model state of a part with a stored STEP file; asks the service
    /// to build it the first time. `None` when the part has no STEP file.
    fn model_state(&self, part: &CatalogPart, records: &[SourceRecord]) -> Option<GeometryState> {
        let record = records
            .iter()
            .find(|r| FileKind::of_file_name(&r.file_name) == FileKind::Step)?;
        let (service, library) = (self.geometry.as_ref()?, self.library.as_ref()?);
        let key = service.request(model_job(part, record, library));
        Some(service.geometry(key))
    }

    /// Writes the detected terminal positions of `key` into the part and the
    /// user's catalog file.
    fn save_pins(&mut self, key: &PartKey) {
        let Some(mut part) = self.catalog.get(key).cloned() else {
            return;
        };
        let Some(detection) = self.pins.detection(key).cloned() else {
            return;
        };
        let written =
            crate::app::parts::pins::apply(&mut part, &detection, self.pins.with_estimates);
        let saved = match (written, self.catalog_path.as_ref()) {
            (0, _) => Err("Nothing to save: no terminal was measured".to_owned()),
            (_, None) => Err("No profile folder is known, so there is nowhere to save".to_owned()),
            (_, Some(path)) => crate::app::parts::pins::save_to_user_catalog(path, &part),
        };
        self.pins.note = Some(match saved {
            Ok(()) => {
                self.catalog.upsert(part);
                format!("Saved {written} terminal positions to your catalog.")
            }
            Err(e) => e,
        });
    }

    /// Writes hand-typed terminal positions of `key` into the part and the
    /// user's catalog file.
    fn save_typed_pins(&mut self, key: &PartKey, edits: &[(String, [f64; 3])]) {
        let Some(mut part) = self.catalog.get(key).cloned() else {
            return;
        };
        let written = crate::app::parts::pins::apply_typed(&mut part, edits);
        let saved = match (written, self.catalog_path.as_ref()) {
            (0, _) => Err("Nothing to save: no valid position was typed".to_owned()),
            (_, None) => Err("No profile folder is known, so there is nowhere to save".to_owned()),
            (_, Some(path)) => crate::app::parts::pins::save_to_user_catalog(path, &part),
        };
        self.pins.note = Some(match saved {
            Ok(()) => {
                self.catalog.upsert(part);
                format!("Saved {written} typed terminal positions to your catalog.")
            }
            Err(e) => e,
        });
    }

    /// The makers in the catalog, sorted, each once.
    pub(crate) fn makers(&self) -> Vec<String> {
        let mut makers: Vec<String> = Vec::new();
        for part in self.catalog.parts() {
            if !makers
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&part.manufacturer))
            {
                makers.push(part.manufacturer.clone());
            }
        }
        makers.sort_by_key(|m| m.to_lowercase());
        makers
    }

    /// The rows the search text and maker filter leave, as keys with their
    /// button.
    #[cfg(test)]
    pub(crate) fn rows(&self) -> Vec<(PartKey, RowAction)> {
        self.rows_shared().as_ref().clone()
    }

    /// [`rows`](Self::rows) without a copy, kept until the search, the maker,
    /// the catalog or the library's records change. Walking thousands of
    /// parts every frame made the window lag.
    fn rows_shared(&self) -> std::sync::Arc<Vec<(PartKey, RowAction)>> {
        let library = self
            .library
            .as_ref()
            .map(|l| (l.root().to_path_buf(), l.stamp()));
        let mut slot = self.rows_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = slot.as_ref()
            && c.query == self.query
            && c.maker == self.maker
            && c.revision == self.catalog.revision()
            && c.len == self.catalog.len()
            && c.library == library
        {
            return c.rows.clone();
        }
        let none = LocalLibrary::at(std::path::PathBuf::new());
        let lib = self.library.as_ref().unwrap_or(&none);
        let rows: std::sync::Arc<Vec<_>> =
            browser_rows(&self.catalog, lib, &self.sources, &self.query)
                .into_iter()
                .filter(|r| {
                    self.maker
                        .as_ref()
                        .is_none_or(|m| m.eq_ignore_ascii_case(&r.part.manufacturer))
                })
                .map(|r| (r.part.key(), r.action))
                .collect::<Vec<_>>()
                .into();
        *slot = Some(RowsCache {
            query: self.query.clone(),
            maker: self.maker.clone(),
            revision: self.catalog.revision(),
            len: self.catalog.len(),
            library,
            rows: rows.clone(),
        });
        rows
    }

    /// Whether the part's files are in the library. A missing library
    /// (no profile folder) means nothing is.
    fn in_library(&self, key: &PartKey) -> bool {
        self.library.as_ref().is_some_and(|l| l.has(key))
    }

    fn records(&self, key: &PartKey) -> Vec<SourceRecord> {
        self.library
            .as_ref()
            .and_then(|l| l.records_for(key).ok())
            .unwrap_or_default()
    }
}

/// One titled block of the part detail.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DetailSection {
    pub title: &'static str,
    /// (label, value with unit)
    pub rows: Vec<(String, String)>,
}

const DIMENSIONS: &str = "Dimensions";
const POWER_LOSS: &str = "Power loss";
const CLEARANCES: &str = "Clearances";
const CONNECTIONS: &str = "Connections";
const TECHNICAL: &str = "Technical data";
const CLASSIFICATION: &str = "Classification";
const ORDER_DATA: &str = "Order data";
const TERMINALS: &str = "Terminals";
const LET_THROUGH: &str = "Let-through";
const SOURCE: &str = "Source";

/// What a value's source tag says, or nothing when the source is unknown
/// (an unknown source is not labelled; a known one always is).
fn source_label(source: DataSource) -> Option<&'static str> {
    match source {
        DataSource::MakerDatasheet => Some("maker datasheet"),
        DataSource::Typed => Some("typed"),
        DataSource::Estimated => Some("estimated"),
        DataSource::Unknown => None,
    }
}

/// Which block a data key belongs to: by words in the key, so the keys the
/// power loss and clearance work adds (`power_loss_w`, `clearance_side_mm`,
/// ...) land in their block without this list knowing each one.
fn section_of(key: &str) -> &'static str {
    let k = key.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| k.contains(w));
    if has(&["power_loss", "dissipation", "heat_loss"]) {
        POWER_LOSS
    } else if has(&["clearance", "mounting_distance", "spacing"]) {
        CLEARANCES
    } else if has(&[
        "wire",
        "conductor",
        "torque",
        "strip",
        "connection",
        "terminal",
        "screw",
        "push_in",
    ]) {
        CONNECTIONS
    } else if has(&["width", "height", "depth", "length", "diameter"]) {
        DIMENSIONS
    } else {
        TECHNICAL
    }
}

fn with_unit(value: String, unit: Option<&str>) -> String {
    match unit {
        Some(u) if !value.is_empty() => format!("{value} {u}"),
        _ => value,
    }
}

fn mm(v: f64) -> String {
    format!("{v}")
}

/// The detail of a part, grouped: dimensions first, then power loss,
/// clearances, connection data and the rest. Empty blocks are left out.
pub(crate) fn detail_sections(part: &CatalogPart) -> Vec<DetailSection> {
    let mut blocks: Vec<DetailSection> = [
        DIMENSIONS,
        POWER_LOSS,
        CLEARANCES,
        CONNECTIONS,
        TECHNICAL,
        CLASSIFICATION,
        ORDER_DATA,
        TERMINALS,
        LET_THROUGH,
        SOURCE,
    ]
    .into_iter()
    .map(|title| DetailSection {
        title,
        rows: Vec::new(),
    })
    .collect();
    if let Some(d) = part.dimensions {
        blocks[0].rows.push((
            "Width \u{d7} height \u{d7} depth".into(),
            format!(
                "{} \u{d7} {} \u{d7} {} mm  ({})",
                mm(d.width_mm),
                mm(d.height_mm),
                mm(d.depth_mm),
                source_label(part.dimensions_source).unwrap_or("not confirmed")
            ),
        ));
    }
    for (key, value) in &part.data {
        if is_internal_key(key) || key == "letter_codes" {
            continue;
        }
        let (label, unit) = property_label(key);
        let mut text = match value {
            Value::Text(t) if t.is_empty() => continue,
            other => with_unit(display_value(other), unit),
        };
        if let Some(label) = source_label(part.source_of(key)) {
            text = format!("{text}  ({label})");
        }
        let title = section_of(key);
        let block = blocks
            .iter_mut()
            .find(|b| b.title == title)
            .expect("every title has a block");
        block.rows.push((label, text));
    }
    push_v2_rows(part, &mut blocks);
    blocks.retain(|b| !b.rows.is_empty());
    blocks
}

/// The schema v2 blocks: classification, order data, terminals, the
/// let-through table and where the part came from. Nothing is filled in for
/// fields the part does not have.
fn push_v2_rows(part: &CatalogPart, blocks: &mut [DetailSection]) {
    let mut add = |title: &str, label: &str, value: String| {
        blocks
            .iter_mut()
            .find(|b| b.title == title)
            .expect("every title has a block")
            .rows
            .push((label.to_owned(), value));
    };
    if let Some(code) = &part.class.etim {
        add(CLASSIFICATION, "ETIM class", code.clone());
    }
    if let Some(code) = &part.class.eclass {
        add(CLASSIFICATION, "ECLASS", code.clone());
    }
    if !part.function.is_empty() {
        add(CLASSIFICATION, "Function", part.function.clone());
    }
    let lifecycle = match part.lifecycle {
        Lifecycle::Active => Some("active"),
        Lifecycle::PhasingOut => Some("phasing out"),
        Lifecycle::Discontinued => Some("discontinued"),
        Lifecycle::Unknown => None,
    };
    if let Some(text) = lifecycle {
        add(CLASSIFICATION, "Lifecycle", text.into());
    }
    if let Some(r) = &part.replaced_by {
        add(
            CLASSIFICATION,
            "Replaced by",
            format!("{} {}", r.manufacturer, r.order_number),
        );
    }
    if !part.alternatives.is_empty() {
        let list: Vec<String> = part
            .alternatives
            .iter()
            .map(|r| format!("{} {}", r.manufacturer, r.order_number))
            .collect();
        add(CLASSIFICATION, "Alternatives", list.join(", "));
    }
    if let Some(price) = &part.price {
        let per = match price.per_label() {
            l if l.is_empty() => String::new(),
            l => format!(" {l}"),
        };
        let date = if price.date.is_empty() {
            String::new()
        } else {
            format!(" ({})", price.date)
        };
        add(
            ORDER_DATA,
            "List price",
            format!("{:.2} {}{per}{date}", price.amount, price.currency),
        );
    }
    for t in &part.terminals {
        let mut bits = Vec::new();
        if let Some((lo, hi)) = t.wire_mm2 {
            bits.push(format!("{lo}\u{2013}{hi} mm\u{b2}"));
        }
        if let Some(label) = connection_label(t.kind) {
            bits.push(label.to_owned());
        }
        if let Some(label) = side_label(t.side) {
            bits.push(label.to_owned());
        }
        if let Some([x, y, z]) = t.position_mm {
            bits.push(format!("at {x}, {y}, {z} mm"));
        }
        add(TERMINALS, &format!("Terminal {}", t.name), bits.join(", "));
    }
    for p in &part.let_through {
        add(
            LET_THROUGH,
            &format!("At {} kA", p.ik_ka),
            format!("{} A\u{b2}s, peak {} kA", p.i2t_a2s, p.ip_ka),
        );
    }
    if part.not_confirmed {
        add(
            SOURCE,
            "Values",
            "Not confirmed: no second reader has checked them".to_string(),
        );
    }
    if let Some(p) = &part.provenance {
        {
            add(SOURCE, "Origin", p.source.clone());
            if !p.file.is_empty() {
                add(SOURCE, "File", p.file.clone());
            }
            if !p.imported.is_empty() {
                add(SOURCE, "Imported", p.imported.clone());
            }
            if !p.licence_note.is_empty() {
                add(SOURCE, "Licence", p.licence_note.clone());
            }
        }
    }
}

fn connection_label(kind: ConnectionKind) -> Option<&'static str> {
    Some(match kind {
        ConnectionKind::Screw => "screw",
        ConnectionKind::PushIn => "push-in",
        ConnectionKind::Spring => "spring",
        ConnectionKind::Screwless => "screwless",
        ConnectionKind::Lug => "lug",
        ConnectionKind::Pin => "pin",
        ConnectionKind::Faston => "faston",
        ConnectionKind::SolderPin => "solder pin",
        ConnectionKind::Unknown => return None,
    })
}

fn side_label(side: Side) -> Option<&'static str> {
    Some(match side {
        Side::Top => "top",
        Side::Bottom => "bottom",
        Side::Left => "left",
        Side::Right => "right",
        Side::Front => "front",
        Side::Unknown => return None,
    })
}

/// What a click in the window asks for; run after drawing, so drawing only
/// reads.
enum PartsAction {
    /// Open the table import with its mapping step.
    ImportTable,
    /// Open the export form of Export library.
    ExportLibrary,
    /// Ask for a library bundle and open it.
    ImportLibrary,
    Select(PartKey),
    Import(PartKey),
    TracePartsCad(PartKey),
    OpenPage(String),
    /// Open a supplier's site in the in-app browser (or the normal browser).
    GetFromSupplier(String),
    ForgetSupplier(String),
    OpenLanding(String),
    StopSupplier,
    ChooseFile,
    PracticeFile(PartKey),
    ChooseModel,
    /// Scan the part's STEP model for connection points.
    DetectPins(PartKey),
    /// Check how well the part's STEP model reads.
    CheckModel(PartKey),
    /// Save the detected positions into the user's catalog.
    SavePins(PartKey),
    /// Save positions typed by hand into the user's catalog.
    SaveTypedPins(PartKey, Vec<(String, [f64; 3])>),
    ChooseFolder,
    StopImport,
    ConfirmFile(PathBuf),
    DeclineFile(PathBuf),
    AskRemove(PartKey),
    CancelRemove,
    Remove(PartKey),
    /// Give the selected devices this part.
    UseForSelection(PartKey),
    /// Pick catalog files (BMEcat, CSV, ZIP) and import them as a catalog.
    ImportCatalogFiles,
    /// Pick STEP, DXF, ZIP or EDZ files and match them to parts.
    AddCadFiles,
    /// Store the ticked files of Add CAD files.
    CadImport,
    CadClose,
    /// Import everything in the default inbox.
    ImportInbox,
    OpenInbox,
    OpenLibrary,
    /// Pick the ETIM release the user downloaded (a ZIP or CSV file, or a
    /// folder) and install it.
    InstallEtim {
        folder: bool,
    },
    NewPart,
    Close,
}

impl NovoApp {
    /// Opens the Parts window with the catalog and library as they are now.
    pub(in crate::app) fn open_parts_browser(&mut self) {
        if self.wb.parts_ui.window.is_some() {
            return;
        }
        let catalog = match Catalog::load_default() {
            Ok(c) => {
                self.parts_job_ok("catalog");
                c
            }
            Err(e) => {
                self.parts_job_failed(
                    "catalog",
                    novo_flags::Severity::Red,
                    "Parts catalog",
                    e.to_string(),
                );
                Catalog::starter()
            }
        };
        self.wb.parts_ui.window = Some(PartsWindow::new(
            catalog,
            LocalLibrary::open_default(),
            SourceTable::builtin(),
        ));
    }

    /// The command `parts.import_step`: with a part picked in the Parts
    /// window it asks for the file; otherwise it opens the window and says
    /// what to do.
    pub(in crate::app) fn import_part_model(&mut self) {
        self.open_parts_browser();
        match self.wb.parts_ui.window.as_mut() {
            Some(win) if win.selected.is_some() => win.choose_model(),
            _ => self.message(
                Level::Info,
                "Pick a part in the Parts window, then import its 3D model",
            ),
        }
    }

    /// The command `parts.browser` (Edit > Part tools): opens the Parts
    /// window, or closes it when it is open.
    pub(in crate::app) fn toggle_parts_browser(&mut self) {
        if self.wb.parts_ui.window.take().is_none() {
            self.open_parts_browser();
        }
    }

    pub(in crate::app) fn parts_window(&mut self, ctx: &egui::Context) {
        if self.wb.parts_ui.window.is_none() {
            return;
        }
        let device_selected = self.backend.document().is_some_and(|d| {
            !crate::app::part_picker::selected_devices(d.project(), &self.selection()).is_empty()
        });
        let job_flags = self.parts_job_flags();
        let lesson_practice = self.learn.running() == Some(practice::LESSON);
        let Some(win) = self.wb.parts_ui.window.as_mut() else {
            return;
        };
        win.device_selected = device_selected;
        win.practice = lesson_practice;
        win.job_flags = job_flags;
        // Escape clears a search first and only then closes the window.
        if win.search_had_focus
            && !win.query.is_empty()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            win.query.clear();
            win.focus_search = true;
        }
        let mut open = true;
        let mut actions = Vec::new();
        win.wake.get_or_insert_with(|| ctx.clone());
        win.geometry.get_or_insert_with(|| {
            let wake = ctx.clone();
            GeometryService::new(
                MeshCache::open_default(),
                Quality::Normal,
                TIME_LIMIT,
                move || wake.request_repaint(),
            )
        });
        let dragging = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let looked = (
            win.quality.shows_price_gap(),
            win.quality.has_duplicate_picked(),
        );
        let shown = crate::app::panel::dialog(ctx, "Parts", window_size(ctx))
            .open(crate::app::panel::esc(ctx, &mut open))
            // Floating, the list and the detail pane scroll on their own; an outer
            // scroll area would give them no height to fill. Docked, the heights are fixed
            // (see `docked_heights`) and the pane scrolls as a whole: without that the pane
            // under a lesson card cut the table and the detail with no way to reach them.
            .scroll(window_scroll(crate::app::panel::is_docked(ctx, "Parts")))
            .show(ctx, |ui| parts_ui(ui, win, dragging, &mut actions));
        let looks = (
            win.quality.shows_price_gap() && !looked.0,
            win.quality.has_duplicate_picked() && !looked.1,
        );
        let dismissed = std::mem::take(&mut win.job_dismissed);
        self.parts_job_dismiss(&dismissed);
        if looks.0 {
            self.learn_signal("parts_price_gap_shown");
        }
        if looks.1 {
            self.learn_signal("parts_duplicate_picked");
        }
        let Some(win) = self.wb.parts_ui.window.as_mut() else {
            return;
        };
        // A file dropped on the window, or one the watch found.
        let over = shown
            .as_ref()
            .zip(ctx.input(|i| i.pointer.latest_pos()))
            .is_some_and(|(r, pos)| r.response.rect.contains(pos));
        let dropped_now: Vec<PathBuf> = ctx.input(|i| {
            if !over {
                return Vec::new();
            }
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped_now.is_empty() {
            win.wait_for(Waiting::Dropped(dropped_now));
        }
        // Files are read on a worker thread first, so a batch of large STEP
        // files never stops the window; what was read is handled here.
        let (dropped, picked_cad) = match win.take_read() {
            Some(Waiting::Dropped(files)) => (files, Vec::new()),
            Some(Waiting::AddCad(files)) => (Vec::new(), files),
            None => (Vec::new(), Vec::new()),
        };
        if !picked_cad.is_empty() {
            win.add_cad_files(&picked_cad);
        }
        // A library bundle dropped on the window opens in the bundle dialog.
        let (bundle_files, dropped): (Vec<PathBuf>, Vec<PathBuf>) = dropped
            .into_iter()
            .partition(|p| matches!(classify(p), Dropped::Bundle));
        if let Some(path) = bundle_files.into_iter().next() {
            let env = crate::app::parts::bundle::Env {
                catalog: &win.catalog,
                library: win.library.as_ref(),
                wake: win.wake.as_ref(),
                today: today(),
            };
            win.bundles.open_path(path, &env);
        }
        let mut catalog_files = Vec::new();
        let mut table_file = None;
        let mut no_part_for = None;
        let kinds: Vec<(PathBuf, Dropped)> =
            dropped.iter().map(|p| (p.clone(), classify(p))).collect();
        let cad_files: Vec<PathBuf> = kinds
            .iter()
            .filter(|(_, k)| *k == Dropped::Cad)
            .map(|(p, _)| p.clone())
            .collect();
        if win.target().is_some() {
            // One file on a chosen part is checked against it; several
            // CAD files go to Add CAD files, which matches each one.
            if cad_files.len() > 1 || (cad_files.len() == 1 && dropped.len() > 1) {
                win.add_cad_files(&cad_files);
            } else if let Some(path) = dropped.first() {
                win.drop_on_target(path);
            }
        } else {
            // No part picked: CAD files are matched, a catalog file is
            // imported as a catalog.
            if !cad_files.is_empty() {
                win.add_cad_files(&cad_files);
            }
            for (path, kind) in &kinds {
                match kind {
                    Dropped::Table => table_file = Some(path.clone()),
                    Dropped::Catalog => catalog_files.push(path.clone()),
                    Dropped::Cad | Dropped::Bundle => {}
                    Dropped::Other => {
                        no_part_for = path.file_name().map(|n| n.to_string_lossy().into_owned());
                    }
                }
            }
        }
        let now = ctx.input(|i| i.time);
        win.pump_import(now);
        win.pump_suppliers(ctx, now);
        if win
            .import
            .as_ref()
            .is_some_and(|i| matches!(i.phase, Phase::Waiting | Phase::Reading))
            || win.cad.as_ref().is_some_and(CadPanel::busy)
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                crate::app::parts::import::POLL_SECONDS,
            ));
        }
        let mut close = !open;
        let mut error = None;
        let mut info = None;
        match win.poll_etim() {
            Some(Ok(line)) => {
                info = Some(format!("Installed {line}. Import the maker file again."));
            }
            Some(Err(e)) => error = Some(e),
            None => {}
        }
        let mut assign = None;
        let mut open_dir = None;
        let acted = !actions.is_empty();
        for action in actions {
            match action {
                PartsAction::ImportTable => {
                    if let Some(path) = crate::dialogs::FileDialog::new()
                        .set_title("Parts table (CSV or Excel)")
                        .add_filter("Parts table", &["csv", "tsv", "txt", "xlsx"])
                        .pick_file()
                    {
                        table_file = Some(path);
                    }
                }
                PartsAction::ExportLibrary => win.bundles.start_export(),
                PartsAction::ImportLibrary => {
                    let env = crate::app::parts::bundle::Env {
                        catalog: &win.catalog,
                        library: win.library.as_ref(),
                        wake: win.wake.as_ref(),
                        today: today(),
                    };
                    win.bundles.start_import(&env);
                }
                PartsAction::AddCadFiles => {
                    if let Some(files) = crate::dialogs::FileDialog::new()
                        .set_title("CAD files (STEP, DXF, ZIP, EDZ)")
                        .add_filter("CAD files", &["stp", "step", "p21", "dxf", "zip", "edz"])
                        .pick_files()
                    {
                        win.wait_for(Waiting::AddCad(files));
                    }
                }
                PartsAction::CadImport => {
                    if let (Some(library), Some(panel)) = (win.library.clone(), win.cad.as_mut()) {
                        let wake = win.wake.clone();
                        panel.start(
                            &win.catalog,
                            library,
                            win.sources.clone(),
                            win.catalog_path.clone(),
                            today(),
                            move || {
                                if let Some(ctx) = &wake {
                                    ctx.request_repaint();
                                }
                            },
                        );
                    }
                }
                PartsAction::CadClose => {
                    if win.cad.as_ref().is_some_and(|c| !c.busy()) {
                        win.cad = None;
                    }
                }
                PartsAction::ImportCatalogFiles => {
                    if let Some(files) = crate::dialogs::FileDialog::new()
                        .set_title("Catalog files (BMEcat, CSV, ZIP)")
                        .add_filter("Catalog files", &["xml", "bmecat", "csv", "zip"])
                        .pick_files()
                    {
                        catalog_files.extend(files);
                    }
                }
                PartsAction::ImportInbox => {
                    if let Some(inbox) = default_inbox() {
                        open_dir = Some((inbox, true));
                    }
                }
                PartsAction::OpenInbox => open_dir = default_inbox().map(|d| (d, false)),
                PartsAction::OpenLibrary => {
                    open_dir = default_library_root().map(|d| (d, false));
                }
                PartsAction::InstallEtim { folder } => {
                    let dialog = crate::dialogs::FileDialog::new().set_title(
                        "ETIM release (ZIP, CSV file or folder) from ETIM International",
                    );
                    let picked = if folder {
                        dialog.pick_folder()
                    } else {
                        dialog
                            .add_filter("ETIM release", &["zip", "csv", "txt"])
                            .pick_file()
                    };
                    if let Some(path) = picked
                        && let Err(e) =
                            win.start_etim_install(path, novo_parts::EtimModel::dir_for(None))
                    {
                        error = Some(e);
                    }
                }
                PartsAction::NewPart => win.new_part = Some(NewPartForm::default()),
                PartsAction::Select(key) => win.select(key),
                PartsAction::PracticeFile(key) => {
                    if let Err(e) = win.use_practice_file(&key) {
                        error = Some(e);
                    }
                }
                PartsAction::Import(key) => {
                    win.start_import(&key);
                    let order = win.catalog.get(&key).map(|p| p.order_number.clone());
                    let maker = win.catalog.get(&key).map(|p| p.manufacturer.clone());
                    if let Some(url) = win.import.as_ref().and_then(|i| i.page_url.clone()) {
                        win.open_page(ctx, &url, maker.as_deref(), order.as_deref());
                    }
                }
                PartsAction::TracePartsCad(key) => {
                    if let Some(part) = win.catalog.get(&key).cloned() {
                        win.import =
                            Some(Import::start_traceparts(&part, win.downloads.as_deref()));
                        if let Some(url) = win.import.as_ref().and_then(|i| i.page_url.clone()) {
                            win.open_page(ctx, &url, Some("TraceParts"), Some(&part.order_number));
                        }
                    }
                }
                PartsAction::OpenPage(url) => {
                    let maker = win
                        .import
                        .as_ref()
                        .and_then(|i| win.catalog.get(&i.key))
                        .map(|p| p.manufacturer.clone());
                    let order = win
                        .import
                        .as_ref()
                        .and_then(|i| win.catalog.get(&i.key))
                        .map(|p| p.order_number.clone());
                    win.open_page(ctx, &url, maker.as_deref(), order.as_deref());
                }
                PartsAction::GetFromSupplier(id) => {
                    let order = win.target().map(|p| p.order_number);
                    win.open_supplier(ctx, &id, order.as_deref());
                }
                PartsAction::ForgetSupplier(id) => {
                    if let Err(e) = win.suppliers.forget(&id) {
                        error = Some(e);
                    }
                }
                PartsAction::OpenLanding(id) => {
                    if let Some(dir) = win.suppliers.landing(&id) {
                        let _ = std::fs::create_dir_all(&dir);
                        if let Err(e) = crate::app::system_open::open_path(&dir) {
                            error = Some(format!("Could not open {}: {e}", dir.display()));
                        }
                    }
                }
                PartsAction::StopSupplier => win.suppliers.stop(),
                PartsAction::ChooseFile => {
                    if let Some(path) = crate::dialogs::FileDialog::new()
                        .set_title("Choose the downloaded file")
                        .pick_file()
                    {
                        win.wait_for(Waiting::Dropped(vec![path]));
                    }
                }
                PartsAction::ChooseModel => win.choose_model(),
                PartsAction::DetectPins(key) => {
                    let step = win
                        .records(&key)
                        .into_iter()
                        .find(|r| FileKind::of_file_name(&r.file_name) == FileKind::Step);
                    if let (Some(step), Some(lib), Some(part)) =
                        (step, win.library.as_ref(), win.catalog.get(&key).cloned())
                    {
                        let path = lib.path_of(&step);
                        win.pins.start(ctx, &part, path);
                    }
                }
                PartsAction::CheckModel(key) => {
                    let step = win
                        .records(&key)
                        .into_iter()
                        .find(|r| FileKind::of_file_name(&r.file_name) == FileKind::Step);
                    if let (Some(step), Some(lib)) = (step, win.library.as_ref()) {
                        let path = lib.path_of(&step);
                        win.health.start(ctx, key, path);
                    }
                }
                PartsAction::SavePins(key) => win.save_pins(&key),
                PartsAction::SaveTypedPins(key, edits) => win.save_typed_pins(&key, &edits),
                PartsAction::ChooseFolder => {
                    if let Some(dir) = crate::dialogs::FileDialog::new()
                        .set_title("Folder to watch for downloads")
                        .pick_folder()
                    {
                        win.downloads = Some(dir);
                        if let Some(key) = win.import.as_ref().map(|i| i.key.clone()) {
                            win.start_import(&key);
                        }
                    }
                }
                PartsAction::StopImport => win.import = None,
                PartsAction::ConfirmFile(path) => win.import_file(&path, ImportFlow::Downloads),
                PartsAction::DeclineFile(path) => {
                    if let Some(i) = win.import.as_mut() {
                        i.decline(path);
                    }
                }
                PartsAction::AskRemove(key) => win.confirm_remove = Some(key),
                PartsAction::CancelRemove => win.confirm_remove = None,
                PartsAction::Remove(key) => {
                    win.confirm_remove = None;
                    if let Some(Err(e)) = win.library.as_ref().map(|l| l.remove(&key)) {
                        error = Some(format!("Parts library: {e}"));
                    }
                }
                PartsAction::UseForSelection(key) => assign = win.catalog.get(&key).cloned(),
                PartsAction::Close => close = true,
            }
        }
        if let Some(text) = error {
            self.parts_job_failed(
                "window",
                novo_flags::Severity::Red,
                "Parts action failed",
                text,
            );
        } else if acted {
            self.parts_job_ok("window");
        }
        if let Some(text) = info {
            self.message(Level::Info, text);
        }
        if !catalog_files.is_empty() {
            self.import_catalog_files(&catalog_files);
        }
        if let Some(path) = table_file {
            self.import_parts_table_from(&path, None, novo_parts::saved_mappings_path());
        }
        if let Some(name) = no_part_for {
            self.message(
                Level::Info,
                format!(
                    "Pick a part first to import {name}, or drop a catalog file (BMEcat, CSV, ZIP)"
                ),
            );
        }
        match open_dir {
            Some((dir, true)) => {
                match crate::app::parts::bulk::prepare_and_import_inbox(self, &dir) {
                    Ok(_) => self.parts_job_ok("inbox"),
                    Err(e) => {
                        self.parts_job_failed("inbox", novo_flags::Severity::Red, "Parts inbox", e)
                    }
                }
            }
            Some((dir, false)) => match crate::app::parts::bulk::open_folder(&dir) {
                Ok(_) => self.parts_job_ok("folder"),
                Err(e) => self.parts_job_failed(
                    "folder",
                    novo_flags::Severity::Red,
                    "Folder not opened",
                    e,
                ),
            },
            None => {}
        }
        if let Some(part) = assign {
            self.use_part_for_selection(&part);
        }
        if close {
            self.wb.parts_ui.window = None;
        }
    }
}

/// Files dropped or picked that are read in the background before they are
/// handled.
enum Waiting {
    /// Dropped on the window, or chosen for the selected part.
    Dropped(Vec<PathBuf>),
    /// Chosen for Add CAD files.
    AddCad(Vec<PathBuf>),
}

impl Waiting {
    fn paths(&self) -> &[PathBuf] {
        match self {
            Waiting::Dropped(p) | Waiting::AddCad(p) => p,
        }
    }
}

/// Holds the ETIM install for `KOPERCAD_QA_SLOW_ETIM_MS` milliseconds (at
/// most a minute) so a QA scenario can photograph the window while it runs.
/// Unset, it does nothing.
fn slow_for_qa() {
    let ms = std::env::var("KOPERCAD_QA_SLOW_ETIM_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(0, |ms| ms.min(60_000));
    if ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// Installs the ETIM release at `path` into the user's profile; returns the
/// one-line summary, or the reason in words.
fn install_etim(path: &Path, dir: Option<&Path>) -> Result<String, String> {
    let dir =
        dir.ok_or("No profile folder is known, so there is nowhere to keep the ETIM release.")?;
    novo_parts::EtimModel::install(path, dir)
        .map(|m| m.summary())
        .map_err(|e| format!("ETIM release: {e}"))
}

/// The maker guide: per maker the page to use, whether it needs a login and
/// the inbox folder to save into (`novo_parts::maker_guide`).
fn guide_ui(ui: &mut egui::Ui, win: &mut PartsWindow) {
    ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.strong("Maker guide");
            crate::app::window_help::add(
                ui.ctx(),
                "KoperCAD never contacts a maker site: you download, it reads.",
            );
            if ui.button("Hide").clicked() {
                win.guide = false;
            }
        });
        if let Some(dir) = default_inbox() {
            ui.weak(format!("Inbox: {}", dir.display()));
        }
        egui::ScrollArea::vertical()
            .id_salt("maker_guide")
            .max_height(160.0)
            .show(ui, |ui| {
                let have = default_inbox()
                    .map(|dir| makers_with_files(&dir))
                    .unwrap_or_default();
                for line in maker_guide(&have) {
                    ui.label(line);
                }
            });
    });
}

/// The New part form: a hand-made part goes into the user's catalog.
fn new_part_ui(ui: &mut egui::Ui, win: &mut PartsWindow) {
    let Some(form) = win.new_part.as_mut() else {
        return;
    };
    let (mut create, mut cancel) = (false, false);
    ui.group(|ui| {
        ui.strong("New part");
        egui::Grid::new("new_part").num_columns(2).show(ui, |ui| {
            for (label, text, hint) in [
                ("Maker", &mut form.maker, "Phoenix Contact"),
                (
                    "Order number",
                    &mut form.order_number,
                    "required, unique per maker",
                ),
                ("Type", &mut form.type_number, ""),
                ("Description", &mut form.description, ""),
                (
                    "Letter codes",
                    &mut form.letter_codes,
                    "K, Q (what devices it fits)",
                ),
                ("Width (mm)", &mut form.width, ""),
                ("Height (mm)", &mut form.height, ""),
                ("Depth (mm)", &mut form.depth, ""),
                ("Power loss (W)", &mut form.loss, "heat at rated load"),
                ("Voltage (V)", &mut form.voltage, ""),
                ("Current (A)", &mut form.current, ""),
            ] {
                ui.label(label);
                ui.add(egui::TextEdit::singleline(text).hint_text(hint));
                ui.end_row();
            }
        });
        if let Some(e) = &form.error {
            crate::app::parts::flags::labelled(
                ui,
                novo_flags::Severity::Yellow,
                "Check the form",
                [e.clone()],
            );
        }
        ui.horizontal(|ui| {
            create = ui.button("Save to my catalog").clicked();
            cancel = ui.button("Cancel").clicked();
        });
    });
    if create {
        match form.build() {
            Ok(part) => match win.add_user_part(part) {
                Ok(()) => win.new_part = None,
                Err(e) => {
                    if let Some(f) = win.new_part.as_mut() {
                        f.error = Some(e);
                    }
                }
            },
            Err(e) => form.error = Some(e),
        }
    } else if cancel {
        win.new_part = None;
    }
}

fn parts_ui(
    ui: &mut egui::Ui,
    win: &mut PartsWindow,
    dragging: bool,
    actions: &mut Vec<PartsAction>,
) {
    if let Some(jump) = crate::app::parts::quality::tab(
        ui,
        &mut win.quality,
        &win.catalog,
        win.catalog_path
            .as_deref()
            .map(novo_parts::review_path_for)
            .as_deref(),
    ) {
        if let Some(key) = jump {
            (win.selected, win.query, win.maker) = (Some(key), String::new(), None);
        }
        return;
    }
    // Failed catalogue actions: their own row above the toolbar, so the
    // toolbar keeps its width in a narrow window.
    if !win.job_flags.is_empty() {
        ui.horizontal(|ui| {
            let dismissed = crate::app::parts::flags::job_strip(ui, &win.job_flags);
            win.job_dismissed.extend(dismissed);
        });
    }
    let mut search_focused = false;
    // Wraps: docked at the side the buttons drop to a second row instead of
    // overlapping each other.
    ui.horizontal_wrapped(|ui| {
        let search = ui.add(
            egui::TextEdit::singleline(&mut win.query)
                .hint_text("Search order number, type or description")
                .desired_width(280.0_f32.min(ui.available_width() * 0.7)),
        );
        if win.focus_search {
            // Asked for over several frames: the command palette that opened
            // this window gives up the keyboard a frame later.
            search.request_focus();
            win.focus_tries += 1;
            if (search.has_focus() && win.focus_tries >= 3) || win.focus_tries >= 12 {
                win.focus_search = false;
                win.focus_tries = 0;
            }
        }
        search_focused = search.has_focus();
        win.search_had_focus = search_focused;
        let makers: Vec<(Option<String>, String)> = std::iter::once((None, "All makers".to_owned()))
            .chain(win.makers().into_iter().map(|m| (Some(m.clone()), m)))
            .collect();
        novo_theme::kit::dropdown_of(ui, "parts_maker", &mut win.maker, &makers);
        {
            if widgets::ghost_button(ui, "New part\u{2026}")
                .on_hover_text("Add a part by hand to your own catalog.")
                .clicked()
            {
                actions.push(PartsAction::NewPart);
            }
            if ui
                .button("Import catalog files")
                .on_hover_text(
                    "Read BMEcat, CSV or ZIP catalog files from a maker or wholesaler into your catalog. You can also drop them on this window.",
                )
                .clicked()
            {
                actions.push(PartsAction::ImportCatalogFiles);
            }
            if ui
                .button("Add CAD files\u{2026}")
                .on_hover_text(
                    "Pick the STEP, DXF or ZIP files you downloaded, any number at once. KoperCAD reads each file, finds the parts it is for and shows why before it stores anything. You can also drop them on this window.",
                )
                .clicked()
            {
                actions.push(PartsAction::AddCadFiles);
            }
            if ui
                .button("Import table\u{2026}")
                .on_hover_text(
                    "Read a CSV or Excel parts table with any columns: you say what each column is, check the rows, then add them. You can also drop an .xlsx file on this window.",
                )
                .clicked()
            {
                actions.push(PartsAction::ImportTable);
            }
            ui.menu_button("More", |ui| {
                for (label, hint, action) in [
                    (
                        "Import inbox",
                        "Import every file in the inbox folder.",
                        PartsAction::ImportInbox,
                    ),
                    (
                        "Open inbox folder",
                        "The folder to save downloaded catalog files in, one folder per maker.",
                        PartsAction::OpenInbox,
                    ),
                    (
                        "Open library folder",
                        "Where the STEP files and source records of imported parts are kept.",
                        PartsAction::OpenLibrary,
                    ),
                ] {
                    if ui.button(label).on_hover_text(hint).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                }
                ui.separator();
                let line = win.etim_line.get_or_insert_with(|| {
                    novo_parts::EtimModel::dir_for(None)
                        .and_then(|d| novo_parts::EtimModel::load_installed(&d))
                        .map(|m| m.summary())
                });
                let installing = win.etim_job.is_some();
                ui.weak(match line {
                    _ if installing => "Installing the ETIM release\u{2026}",
                    Some(l) => l.as_str(),
                    None => "No ETIM release installed",
                });
                for (label, hint, folder) in [
                    (
                        "Install ETIM release (ZIP or CSV)\u{2026}",
                        "ETIM codes in maker files (EF000008, EU570448) are read with the ETIM release you downloaded from ETIM International. KoperCAD does not ship it. Pick its ZIP or a CSV file.",
                        false,
                    ),
                    (
                        "Install ETIM release (folder)\u{2026}",
                        "Pick the folder the ETIM release was unpacked to.",
                        true,
                    ),
                ] {
                    if ui
                        .add_enabled(!installing, egui::Button::new(label))
                        .on_hover_text(hint)
                        .clicked()
                    {
                        actions.push(PartsAction::InstallEtim { folder });
                        ui.close();
                    }
                }
                ui.separator();
                for (label, hint, action) in [
                    (
                        "Export library\u{2026}",
                        "Write your parts, and optionally their CAD files, into one file to move to another computer or to share.",
                        PartsAction::ExportLibrary,
                    ),
                    (
                        "Import library\u{2026}",
                        "Read a library file written by Export library. You can also drop it on this window.",
                        PartsAction::ImportLibrary,
                    ),
                ] {
                    if ui.button(label).on_hover_text(hint).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                }
                if ui
                    .button("Maker guide")
                    .on_hover_text("What to download from each maker and where to save it.")
                    .clicked()
                {
                    win.guide ^= true;
                    ui.close();
                }
            });
        }
    });
    suppliers_strip(ui, win, actions);
    if win.guide {
        guide_ui(ui, win);
    }
    if win.new_part.is_some() {
        new_part_ui(ui, win);
    }
    if win.bundles.visible() {
        let env = crate::app::parts::bundle::Env {
            catalog: &win.catalog,
            library: win.library.as_ref(),
            wake: win.wake.as_ref(),
            today: today(),
        };
        win.bundles.show(ui, &env);
    }
    if win.etim_job.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak("Installing the ETIM release\u{2026}");
            crate::app::window_help::add(
                ui.ctx(),
                "Import maker files when the ETIM release is installed.",
            );
        });
    }
    if let Some(text) =
        crate::app::parts::identity::reading_text().filter(|_| !win.waiting.is_empty())
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak(text);
        });
    }
    if let Some(panel) = win.cad.as_mut() {
        match cad_ui(ui, panel, &win.catalog, !win.waiting.is_empty()) {
            Some(CadAction::Import) => actions.push(PartsAction::CadImport),
            Some(CadAction::Close) => actions.push(PartsAction::CadClose),
            None => {}
        }
    }
    ui.add_space(4.0);
    let rows = win.rows_shared();
    let (up, down, esc) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if search_focused && (up || down) && !rows.is_empty() {
        let at = win
            .selected
            .as_ref()
            .and_then(|k| rows.iter().position(|(r, _)| r == k));
        let next = match (at, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(rows.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        actions.push(PartsAction::Select(rows[next].0.clone()));
        win.reveal = true;
    }
    if esc {
        // Esc clears a search first, then closes the window. It is left to
        // the other text fields (the New part form) while one has the
        // keyboard, but any other focus (a list row, a button, the maker
        // menu) does not keep the window open.
        let typing_elsewhere = ui.ctx().egui_wants_keyboard_input() && !search_focused;
        if search_focused && !win.query.is_empty() {
            win.query.clear();
        } else if !typing_elsewhere {
            actions.push(PartsAction::Close);
        }
    }
    if win.import.is_some() || dragging {
        if crate::app::panel::is_docked(ui.ctx(), "Parts") {
            // Docked, the pane scrolls as a whole: a bottom panel would be laid over the pane's
            // own contents (and the lesson card above it), so the status goes in the flow.
            ui.separator();
            let shown = ui.scope(|ui| status_ui(ui, win, dragging, actions));
            ui.separator();
            // A new status (the import started, finished or failed) is brought into view once:
            // the pane may be scrolled down to a part's detail while the status sits above it.
            let key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                dragging.hash(&mut h);
                if let Some(i) = win.import.as_ref() {
                    std::mem::discriminant(&i.phase).hash(&mut h);
                    i.label.hash(&mut h);
                }
                Some(h.finish())
            };
            if status_is_new(ui.ctx(), key) {
                ui.scroll_to_rect(shown.response.rect, Some(egui::Align::TOP));
            }
            // For the QA scene dump: is the status inside the part of the pane that is in view?
            let place = if ui.clip_rect().contains_rect(shown.response.rect) {
                "parts status inside pane"
            } else {
                "parts status outside pane"
            };
            ui.data_mut(|d| d.insert_temp(egui::Id::new("parts_status_place"), place.to_owned()));
        } else {
            egui::Panel::bottom("parts_status")
                .resizable(false)
                .show(ui, |ui| status_ui(ui, win, dragging, actions));
        }
    } else {
        // No status: the next one, even an identical one (a second drag), is new again.
        status_is_new(ui.ctx(), None);
    }
    if ui.available_width() < NARROW_WIDTH {
        // Docked at the side the table and a detail pane would not both fit: the detail goes
        // below the table, and only once a part is picked. The docked pane has no height of its
        // own to share out, so the heights follow the window and the text size.
        let width = ui.available_width();
        let (table_height, detail_height) = docked_heights(ui);
        let table_height = if win.selected.is_some() {
            table_height.0
        } else {
            table_height.1
        };
        ui.allocate_ui(egui::vec2(width, table_height), |ui| {
            list_ui(ui, win, &rows, actions);
        });
        if win.selected.is_some() {
            ui.separator();
            let detail = ui.allocate_ui(egui::vec2(width, detail_height), |ui| {
                detail_ui(ui, win, actions)
            });
            // A click on a part brings its detail to the top of the pane: under a lesson card the
            // pane is short and the detail sat below the table, out of view until scrolled to.
            if detail_jump_due(&win.jump_to, &win.selected) {
                ui.scroll_to_rect(detail.response.rect, Some(egui::Align::TOP));
                win.jump_to = None;
            }
        }
        return;
    }
    win.jump_to = None;
    let detail_width = (ui.available_width() * 0.38).clamp(DETAIL_MIN, DETAIL_MAX);
    egui::Panel::right("parts_detail")
        .default_size(detail_width)
        .size_range(DETAIL_MIN..=ui.available_width() * 0.7)
        .resizable(true)
        .show(ui, |ui| detail_ui(ui, win, actions));
    egui::CentralPanel::default().show(ui, |ui| list_ui(ui, win, &rows, actions));
}

/// The part table: maker, order number, description and whether the part is
/// in the library. A click selects the row; the detail pane shows it.
fn list_ui(
    ui: &mut egui::Ui,
    win: &mut PartsWindow,
    rows: &[(PartKey, RowAction)],
    actions: &mut Vec<PartsAction>,
) {
    if rows.is_empty() {
        ui.add_space(12.0);
        if win.query.trim().is_empty() && win.maker.is_none() {
            ui.weak("The catalog is empty");
            crate::app::window_help::add(
                ui.ctx(),
                "Press Import catalog files above, or use File > Import... > Import parts folder to load a whole folder of maker files.",
            );
        } else {
            ui.weak("No part matches");
        }
        return;
    }
    let columns = [
        ("Maker", TableAlign::Left),
        ("Order no.", TableAlign::Left),
        ("Description", TableAlign::Left),
        ("Library", TableAlign::Right),
    ]
    .map(|(header, align)| TableColumn {
        header: header.to_owned(),
        align,
    });
    let widths = column_widths(ui.available_width(), &[1.1, 1.5, 3.0, 1.5]);
    table_header(ui, &columns, &widths, None);
    let mut area = egui::ScrollArea::vertical()
        .id_salt("parts_rows")
        .auto_shrink([false, false]);
    if std::mem::take(&mut win.reveal)
        && let Some(at) = win
            .selected
            .as_ref()
            .and_then(|k| rows.iter().position(|(r, _)| r == k))
    {
        let step = ROW_HEIGHT + ui.spacing().item_spacing.y;
        area = area.vertical_scroll_offset((at as f32 - 3.0).max(0.0) * step);
    }
    area.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
        for (key, action) in &rows[range] {
            let Some(part) = win.catalog.get(key) else {
                continue;
            };
            let library = match action {
                RowAction::InLibrary => "In library",
                _ => "Not imported",
            };
            let trust = crate::app::parts::quality::trust_at(win.catalog_path.as_deref(), part);
            let description = match crate::app::parts::quality::trust_tag(&trust) {
                Some(tag) => format!("[{tag}] {}", part.description),
                None => part.description.clone(),
            };
            let cells = [
                TableCell {
                    text: &part.manufacturer,
                    numeric: false,
                },
                TableCell {
                    text: &part.order_number,
                    numeric: true,
                },
                TableCell {
                    text: &description,
                    numeric: false,
                },
                TableCell {
                    text: library,
                    numeric: false,
                },
            ];
            let state = if win.selected.as_ref() == Some(key) {
                RowState::Selected
            } else {
                RowState::Normal
            };
            let response = table_row(ui, &columns, &widths, &cells, state, ("part_row", key));
            if response.clicked() {
                win.jump_to = Some(key.clone());
                actions.push(PartsAction::Select(key.clone()));
            }
        }
    });
}

/// The "Get parts from supplier" menu: the suppliers as data, the choice to
/// use the normal browser, and removing a saved sign-in.
fn supplier_menu(ui: &mut egui::Ui, win: &mut PartsWindow, actions: &mut Vec<PartsAction>) {
    ui.menu_button("Get parts from supplier", |ui| {
        let list: Vec<(String, String, bool)> = win
            .suppliers
            .list()
            .iter()
            .map(|s| (s.id.clone(), s.name.clone(), s.needs_login))
            .collect();
        for (id, name, _) in &list {
            let notes = win
                .suppliers
                .list()
                .iter()
                .find(|s| &s.id == id)
                .map(|s| s.notes.clone())
                .unwrap_or_default();
            if ui.button(name).on_hover_text(notes).clicked() {
                actions.push(PartsAction::GetFromSupplier(id.clone()));
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button("Downloads folder", |ui| {
            for (id, name, _) in &list {
                if ui.button(name).clicked() {
                    actions.push(PartsAction::OpenLanding(id.clone()));
                    ui.close();
                }
            }
        });
        ui.menu_button("Forget sign-in", |ui| {
            for (id, name, _) in &list {
                if ui.button(name).clicked() {
                    actions.push(PartsAction::ForgetSupplier(id.clone()));
                    ui.close();
                }
            }
        });
        ui.checkbox(
            &mut win.suppliers.use_system_browser,
            "Use my normal browser",
        );
    });
}

const SUPPLIER_HELP: &str = "The supplier's site opens in its own window. You sign in and download as you would in any browser; KoperCAD does not type, click or read the page, and never sees or keeps your password. Each supplier has its own private sign-in folder (Forget sign-in removes it). What you download is kept in a private folder on this computer, only STEP, DXF, ZIP, EDZ and catalog files, and Parts reads each file before it takes it. If the built-in browser cannot start (it needs the Microsoft WebView2 runtime, part of current Windows), your normal browser opens and your Downloads folder is watched for 30 minutes instead: any STEP, DXF, ZIP, EDZ or catalog file of that supplier's kinds saved there in that time is offered to Parts, which still reads it before taking it. Suppliers are listed in suppliers.json in KoperCAD's browser folder.";

/// One line while a supplier's site is open: who, how many files were taken.
fn suppliers_strip(ui: &mut egui::Ui, win: &mut PartsWindow, actions: &mut Vec<PartsAction>) {
    let name = win.suppliers.open_name().map(str::to_owned);
    ui.horizontal(|ui| {
        supplier_menu(ui, win, actions);
        widgets::help_mark(ui, SUPPLIER_HELP);
        if let Some(name) = &name {
            ui.spinner();
            ui.label(format!(
                "{name} is open. Files taken: {}",
                win.suppliers.handed_over()
            ));
            if ui.button("Stop").clicked() {
                actions.push(PartsAction::StopSupplier);
            }
        }
    });
    if let Some(note) = &win.suppliers.note {
        crate::app::parts::flags::labelled(
            ui,
            novo_flags::Severity::Yellow,
            "Supplier browser",
            [note.clone()],
        );
    }
    if let Some(problem) = &win.suppliers.problem {
        crate::app::parts::flags::labelled(
            ui,
            novo_flags::Severity::Yellow,
            if problem.contains("entries skipped") {
                "suppliers.json: some entries skipped"
            } else {
                "suppliers.json not read"
            },
            problem.lines().map(str::to_owned).collect::<Vec<_>>(),
        );
    }
}

/// The strip under the list: what the import is waiting for, or its result.
/// Whether the status shown now differs from the one shown last frame (nothing counts as a
/// status of its own), so the pane scrolls to it once per appearance.
fn status_is_new(ctx: &egui::Context, key: Option<u64>) -> bool {
    let id = egui::Id::new("parts_status_seen");
    let new = ctx.data(|d| d.get_temp::<Option<u64>>(id)) != Some(key);
    if new {
        ctx.data_mut(|d| d.insert_temp(id, key));
    }
    new && key.is_some()
}

fn status_ui(ui: &mut egui::Ui, win: &PartsWindow, dragging: bool, actions: &mut Vec<PartsAction>) {
    if dragging {
        let who = win.target().map_or_else(
            || "Select a part first".to_owned(),
            |p| format!("Drop the file for {p}"),
        );
        ui.strong(who);
        return;
    }
    let Some(import) = win.import.as_ref() else {
        return;
    };
    match &import.phase {
        Phase::Waiting => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.strong(format!("Importing {}", import.label));
            });
            match (&win.downloads, import.watching()) {
                (Some(dir), true) => {
                    crate::app::window_help::add(
                        ui.ctx(),
                        format!(
                            "Save the file from the maker's page. It is picked up from {} by itself; \
you can also drop it on this window.",
                            dir.display()
                        ),
                    );
                    ui.label("Waiting for the download")
                }
                _ => {
                    crate::app::window_help::add(
                        ui.ctx(),
                        "Drop the downloaded file on this window, or choose it.",
                    );
                    ui.label("Drop the file here")
                }
            };
            let minutes = (crate::app::parts::import::WAIT_LIMIT_SECONDS / 60.0).round();
            ui.weak(format!(
                "Waiting for the download: {}",
                import.waited_text()
            ));
            crate::app::window_help::add(
                ui.ctx(),
                format!(
                    "If nothing arrives within {minutes} minutes the wait stops by itself; Stop ends it now."
                ),
            );
            if let Some(note) = &import.account {
                match note.split_once(". ") {
                    Some((head, rest)) => {
                        ui.label(format!("{head}."));
                        crate::app::window_help::add(ui.ctx(), rest);
                    }
                    None => {
                        ui.label(note);
                    }
                }
            }
            for (name, why) in import.left_alone() {
                crate::app::parts::flags::labelled(
                    ui,
                    novo_flags::Severity::Yellow,
                    &format!("Not taken: {name}"),
                    [format!("Arrived in Downloads but not taken: {name}. {why}")],
                );
            }
            let passed = import.passed_over();
            if !passed.is_empty() {
                crate::app::parts::flags::labelled(
                    ui,
                    novo_flags::Severity::Yellow,
                    &format!("Not taken: {}", passed.join(", ")),
                    [format!(
                        "Arrived in Downloads but not taken, because the name does not mention {}: \
{}. If one of them is the file, press Choose file\u{2026} and pick it.",
                        import.label,
                        passed.join(", ")
                    )],
                );
            }
            if let Some(w) = &import.order_warning {
                crate::app::parts::flags::labelled(
                    ui,
                    novo_flags::Severity::Yellow,
                    "Check the order",
                    [w.clone()],
                );
            }
            for (i, step) in import.steps.iter().enumerate() {
                crate::app::window_help::add(ui.ctx(), format!("{}. {step}", i + 1));
            }
            if import.page_url.is_some() && !import.page_verified {
                ui.weak("Page address not confirmed");
                crate::app::window_help::add(
                    ui.ctx(),
                    "If the page does not show the part, find it on the maker's site and drop the file here.",
                );
            }
            ui.horizontal(|ui| {
                if let Some(url) = &import.page_url
                    && ui.button("Open page again").clicked()
                {
                    actions.push(PartsAction::OpenPage(url.clone()));
                }
                if ui.button("Choose file\u{2026}").clicked() {
                    actions.push(PartsAction::ChooseFile);
                }
                if ui.button("Watch another folder\u{2026}").clicked() {
                    actions.push(PartsAction::ChooseFolder);
                }
                if ui.button("Stop").clicked() {
                    actions.push(PartsAction::StopImport);
                }
            });
        }
        Phase::Reading => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.strong(format!("Reading the file for {}", import.label));
            });
            crate::app::window_help::add(
                ui.ctx(),
                "This runs in the background; you can keep working.",
            );
            if ui.button("Stop").clicked() {
                actions.push(PartsAction::StopImport);
            }
        }
        Phase::Confirm(path) => {
            ui.strong(format!("Importing {}", import.label));
            ui.label(format!(
                "{} arrived in Downloads, but its name does not mention this part. Import it?",
                path.file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            ));
            ui.horizontal(|ui| {
                if ui.button("Import it").clicked() {
                    actions.push(PartsAction::ConfirmFile(path.clone()));
                }
                if ui.button("Not this one").clicked() {
                    actions.push(PartsAction::DeclineFile(path.clone()));
                }
            });
        }
        Phase::Done(summary) => {
            ui.colored_label(
                crate::theme::ui_palette().success,
                format!("Imported {} ({})", import.label, summary.file),
            );
            for line in &summary.lines {
                ui.label(line);
            }
            if ui.button("Done").clicked() {
                actions.push(PartsAction::StopImport);
            }
        }
        Phase::Failed(e) => {
            crate::app::parts::flags::labelled(
                ui,
                novo_flags::Severity::Red,
                &format!("Could not import {}", import.label),
                [e.to_string()],
            );
            ui.horizontal(|ui| {
                if ui.button("Try again").clicked() {
                    actions.push(PartsAction::Import(import.key.clone()));
                }
                if ui.button("Dismiss").clicked() {
                    actions.push(PartsAction::StopImport);
                }
            });
        }
    }
}

fn detail_ui(ui: &mut egui::Ui, win: &mut PartsWindow, actions: &mut Vec<PartsAction>) {
    let Some(part) = win
        .selected
        .as_ref()
        .and_then(|k| win.catalog.get(k))
        .cloned()
    else {
        ui.add_space(8.0);
        ui.weak("No part picked");
        crate::app::window_help::add(ui.ctx(), "Pick a part in the list to see its data.");
        return;
    };
    let part = &part;
    let p = Palette::of(ui);
    let key = part.key();
    let records = win.records(&key);
    let mut pins = std::mem::take(&mut win.pins);
    let mut health = std::mem::take(&mut win.health);
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("parts_detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(&part.order_number).heading()).wrap());
            ui.label(&part.manufacturer);
            if !part.description.is_empty() {
                ui.label(egui::RichText::new(&part.description).color(p.text_secondary));
            }
            crate::app::parts::quality::trust_badge(
                ui,
                &crate::app::parts::quality::trust_at(win.catalog_path.as_deref(), part),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                // The main action only when it can act: with no device
                // selected it is an ordinary button that says what to do.
                let use_it = if win.device_selected {
                    widgets::primary_button(ui, "Use for selected device").on_hover_text(
                        "Gives the devices selected on the drawing this part (one undo step)",
                    )
                } else {
                    ui.button("Use for selected device").on_hover_text(
                        "Select a device on the drawing first, then give it this part",
                    )
                };
                if use_it.clicked() {
                    actions.push(PartsAction::UseForSelection(key.clone()));
                }
                if !win.in_library(&key) && ui.button("Import").clicked() {
                    actions.push(PartsAction::Import(key.clone()));
                }
                if win.offers_practice_file(&key)
                    && ui
                        .button("Use practice file")
                        .on_hover_text(
                            "A plain box we made for this lesson, not maker data. Needs no account and no internet.",
                        )
                        .clicked()
                {
                    actions.push(PartsAction::PracticeFile(key.clone()));
                }
                if ui
                    .button("Get CAD from TraceParts")
                    .on_hover_text(
                        "Opens TraceParts for this part number in your browser. Press Download and choose STEP; KoperCAD picks the file up from Downloads, checks it is this part and stores it for the 3D view and drilling plans.",
                    )
                    .clicked()
                {
                    actions.push(PartsAction::TracePartsCad(key.clone()));
                }
            });
            for section in detail_sections(part) {
                widgets::collapsing_section(
                    ui,
                    ("parts_detail", section.title),
                    section.title,
                    &section.rows.len().to_string(),
                    section.title != "Technical data",
                    |ui| {
                        for (label, value) in &section.rows {
                            detail_row(ui, label, value);
                        }
                    },
                );
            }
            widgets::collapsing_section(ui, "parts_source", "Imported files", "", false, |ui| {
                if records.is_empty() {
                    if win.in_library(&key) {
                        ui.weak("In the library");
                    } else {
                        ui.weak("Not imported yet");
                        crate::app::window_help::add(
                            ui.ctx(),
                            "Import saves the maker's file on this computer.",
                        );
                    }
                }
                for r in &records {
                    ui.label(format!("{} ({} bytes)", r.file_name, r.bytes));
                    ui.weak(format!(
                        "imported {} \u{b7} sha256 {}",
                        r.imported,
                        &r.sha256[..12.min(r.sha256.len())]
                    ));
                    if let Some(url) = &r.url {
                        ui.hyperlink(url);
                    }
                    if let Some(url) = &r.terms_url {
                        ui.hyperlink_to("Terms", url);
                    }
                }
            });
            widgets::collapsing_section(ui, "parts_model", "3D model", "", true, |ui| {
                let status = model_status(win.model_state(part, &records).as_ref());
                match status.split_once(". ") {
                    Some((head, rest)) => {
                        ui.label(head);
                        crate::app::window_help::add(ui.ctx(), rest);
                    }
                    None => {
                        ui.label(status);
                    }
                }
                if ui.button("Import 3D model (STEP)...").clicked() {
                    actions.push(PartsAction::ChooseModel);
                }
            });
            let has_step = records
                .iter()
                .any(|r| FileKind::of_file_name(&r.file_name) == FileKind::Step);
            if crate::app::parts::health::block(ui, &mut health, &key, has_step) {
                actions.push(PartsAction::CheckModel(key.clone()));
            }
            match crate::app::parts::pins::block(ui, &mut pins, part, has_step) {
                Some(crate::app::parts::pins::PinsAction::Detect) => {
                    actions.push(PartsAction::DetectPins(key.clone()));
                }
                Some(crate::app::parts::pins::PinsAction::Save) => {
                    actions.push(PartsAction::SavePins(key.clone()));
                }
                Some(crate::app::parts::pins::PinsAction::SaveTyped(edits)) => {
                    actions.push(PartsAction::SaveTypedPins(key.clone(), edits));
                }
                None => {}
            }
            if !records.is_empty() {
                ui.add_space(8.0);
                if win.confirm_remove.as_ref() == Some(&key) {
                    ui.label("Delete the saved files?");
                    crate::app::window_help::add(ui.ctx(), "You can download them again from the maker.");
                    ui.horizontal(|ui| {
                        if widgets::danger_button(ui, "Remove").clicked() {
                            actions.push(PartsAction::Remove(key.clone()));
                        }
                        if ui.button("Cancel").clicked() {
                            actions.push(PartsAction::CancelRemove);
                        }
                    });
                } else if widgets::ghost_button(ui, "Remove from library").clicked() {
                    actions.push(PartsAction::AskRemove(key));
                }
            }
        });
    win.pins = pins;
    win.health = health;
}

/// One data row of the detail pane: the name on the left, the value after
/// it, wrapping instead of running past the pane.
fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    let p = Palette::of(ui);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(112.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(112.0);
                ui.add(egui::Label::new(egui::RichText::new(label).color(p.text_secondary)).wrap());
            },
        );
        ui.add(egui::Label::new(egui::RichText::new(value).color(p.text_primary)).wrap());
    });
}

fn model_job(part: &CatalogPart, record: &SourceRecord, library: &LocalLibrary) -> GeometryJob {
    GeometryJob {
        part_id: format!("{}|{}", part.manufacturer, part.order_number),
        content_id: record.sha256.clone(),
        step_path: library.path_of(record),
        size_mm: part
            .dimensions
            .map(|d| [d.width_mm, d.height_mm, d.depth_mm]),
    }
}

/// The status line of a part's 3D model.
pub(crate) fn model_status(state: Option<&GeometryState>) -> String {
    match state {
        None => "No 3D model. The part is drawn as a box from its catalog size.".into(),
        Some(GeometryState::None | GeometryState::Pending) => "Building the 3D model...".into(),
        Some(GeometryState::Failed(why)) => why.clone(),
        Some(GeometryState::Ready(geometry)) => match &geometry.origin {
            MeshOrigin::Step { .. } => format!(
                "3D model: STEP, {} triangles",
                geometry.detail().triangle_count()
            ),
            MeshOrigin::Box => {
                "No 3D model. The part is drawn as a box from its catalog size.".into()
            }
            MeshOrigin::Fallback(why) => fallback_text(why).to_owned(),
        },
    }
}

fn fallback_text(why: &Fallback) -> &'static str {
    match why {
        Fallback::NoModel => "No 3D model. The part is drawn as a box from its catalog size.",
        Fallback::Unreadable => {
            "KoperCAD cannot read this file as a STEP model. Import a different export from the maker."
        }
        Fallback::NoGeometry => {
            "The STEP file holds no solid shapes. Import a different export from the maker."
        }
        Fallback::TooComplex => {
            "The model is too detailed for a quick preview. Import a simpler export from the maker."
        }
        Fallback::TimedOut => "Reading the model took too long.",
        Fallback::Cancelled => "Building the model was cancelled.",
    }
}

#[cfg(test)]
mod flags_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod pins_tests;
#[cfg(test)]
mod table_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn the_detail_jumps_only_for_the_row_that_was_clicked() {
        let a = Some(super::PartKey::new("ABB", "A1"));
        let b = Some(super::PartKey::new("ABB", "B2"));
        assert!(super::detail_jump_due(&a, &a), "the clicked row is picked");
        assert!(
            !super::detail_jump_due(&a, &b),
            "another row was picked since"
        );
        assert!(!super::detail_jump_due(&a, &None), "the pick was cleared");
        assert!(!super::detail_jump_due(&None, &None), "nothing was clicked");
        assert!(!super::detail_jump_due(&None, &a), "a pick without a click");
    }

    #[test]
    fn the_window_scrolls_up_and_down_only_when_docked() {
        assert_eq!(super::window_scroll(false), [false, false]);
        assert_eq!(super::window_scroll(true), [false, true]);
    }

    #[test]
    fn status_scrolls_again_on_a_second_identical_status() {
        let ctx = egui::Context::default();
        assert!(super::status_is_new(&ctx, Some(7)), "first drag scrolls");
        assert!(
            !super::status_is_new(&ctx, Some(7)),
            "same frame state does not"
        );
        assert!(!super::status_is_new(&ctx, None));
        assert!(
            super::status_is_new(&ctx, Some(7)),
            "second drag scrolls again"
        );
    }

    use super::*;
    use novo_core::Properties;
    use novo_parts::Dimensions;

    fn part(data: &[(&str, Value)]) -> CatalogPart {
        let mut props = Properties::default();
        for (k, v) in data {
            props.insert((*k).into(), v.clone());
        }
        CatalogPart {
            manufacturer: "Acme".into(),
            order_number: "A-1".into(),
            dimensions: Some(Dimensions {
                width_mm: 45.0,
                height_mm: 80.0,
                depth_mm: 60.5,
            }),
            data: props,
            ..Default::default()
        }
    }

    #[test]
    fn detail_groups_dimensions_power_loss_clearances_and_connections() {
        let p = part(&[
            ("power_loss_w", Value::Float(3.5)),
            ("clearance_side_mm", Value::Float(10.0)),
            ("wire_max_mm2", Value::Float(4.0)),
            ("rated_current_a", Value::Int(9)),
            ("terminal.0.name", Value::Text("hidden".into())),
        ]);
        let titles: Vec<_> = detail_sections(&p).iter().map(|s| s.title).collect();
        assert_eq!(
            titles,
            [DIMENSIONS, POWER_LOSS, CLEARANCES, CONNECTIONS, TECHNICAL]
        );
        let all = detail_sections(&p);
        assert_eq!(
            all[0].rows[0].1,
            "45 \u{d7} 80 \u{d7} 60.5 mm  (not confirmed)"
        );
        assert_eq!(all[1].rows[0], ("Power loss".into(), "3.5 W".into()));
        assert!(
            all.iter().flat_map(|s| &s.rows).all(|r| r.1 != "hidden"),
            "internal keys stay out"
        );
    }

    #[test]
    fn detail_shows_schema_v2_fields_and_labels_known_sources_only() {
        use novo_parts::{
            Classification, LetThroughPoint, PartRef, PartTerminal, Price, Provenance,
        };
        let mut p = part(&[
            ("rated_current_a", Value::Int(16)),
            ("breaking_capacity_icu_ka", Value::Float(10.0)),
        ]);
        p.sources
            .insert("rated_current_a".into(), DataSource::MakerDatasheet);
        p.class = Classification {
            etim: Some("EC000042".into()),
            eclass: None,
        };
        p.lifecycle = Lifecycle::PhasingOut;
        p.replaced_by = Some(PartRef {
            manufacturer: "Acme".into(),
            order_number: "A-2".into(),
        });
        p.price = Some(Price {
            amount: 12.5,
            currency: "EUR".into(),
            per: 10,
            date: "2026-10-15".into(),
            unit: String::new(),
        });
        p.terminals = vec![PartTerminal {
            name: "1".into(),
            kind: ConnectionKind::PushIn,
            wire_mm2: Some((0.5, 4.0)),
            side: Side::Top,
            position_mm: None,
            ..Default::default()
        }];
        p.let_through = vec![LetThroughPoint {
            ik_ka: 6.0,
            i2t_a2s: 20000.0,
            ip_ka: 3.1,
        }];
        p.provenance = Some(Provenance {
            source: "import:bmecat".into(),
            file: "acme.xml".into(),
            ..Default::default()
        });
        let all = detail_sections(&p);
        let find = |title: &str, label: &str| -> String {
            all.iter()
                .find(|s| s.title == title)
                .and_then(|s| s.rows.iter().find(|r| r.0 == label))
                .unwrap_or_else(|| panic!("{title} / {label} missing"))
                .1
                .clone()
        };
        assert_eq!(
            find("Technical data", "Rated current"),
            "16 A  (maker datasheet)"
        );
        // No source recorded, so no label: unknown is not dressed up.
        assert!(!find("Technical data", "Breaking capacity icu").contains('('));
        assert_eq!(find("Classification", "ETIM class"), "EC000042");
        assert_eq!(find("Classification", "Lifecycle"), "phasing out");
        assert_eq!(find("Classification", "Replaced by"), "Acme A-2");
        assert_eq!(
            find("Order data", "List price"),
            "12.50 EUR per 10 (2026-10-15)"
        );
        assert_eq!(
            find("Terminals", "Terminal 1"),
            "0.5\u{2013}4 mm\u{b2}, push-in, top"
        );
        assert_eq!(
            find("Let-through", "At 6 kA"),
            "20000 A\u{b2}s, peak 3.1 kA"
        );
        assert_eq!(find("Source", "Origin"), "import:bmecat");
    }

    #[test]
    fn a_part_without_data_has_no_empty_blocks() {
        let mut p = part(&[]);
        p.dimensions = None;
        assert!(detail_sections(&p).is_empty());
    }

    #[test]
    fn the_maker_filter_and_search_narrow_the_rows() {
        let mut win = PartsWindow::new(Catalog::starter(), None, SourceTable::builtin());
        let all = win.rows().len();
        assert!(all > 0);
        let makers = win.makers();
        assert!(makers.len() > 1, "the starter set has several makers");
        win.maker = Some(makers[0].clone());
        let one = win.rows();
        assert!(!one.is_empty() && one.len() < all);
        assert!(one.iter().all(|(k, _)| {
            win.catalog
                .get(k)
                .is_some_and(|p| p.manufacturer == makers[0])
        }));
        win.query = "zzz-no-such-part".into();
        assert!(win.rows().is_empty());
    }

    #[test]
    fn rows_are_kept_until_the_search_the_catalog_or_the_library_changes() {
        let dir = tempfile::tempdir().unwrap();
        let lib = LocalLibrary::at(dir.path());
        let mut catalog = Catalog::new();
        for n in 0..5000 {
            catalog.upsert(CatalogPart::new("Acme", format!("BIG-{n:05}")));
        }
        let mut win = PartsWindow::new(catalog, Some(lib), SourceTable::builtin());
        let first = win.rows_shared();
        assert_eq!(first.len(), 5000);
        // Nothing changed: the same rows, not a new pass.
        assert!(std::sync::Arc::ptr_eq(&first, &win.rows_shared()));
        // A frame must stay cheap: the pass over 5000 parts is not repeated.
        let t = std::time::Instant::now();
        for _ in 0..200 {
            win.rows_shared();
        }
        assert!(t.elapsed().as_millis() < 100, "{:?}", t.elapsed());
        // A search, a new part and a stored file each give new rows.
        win.query = "BIG-00042".into();
        assert_eq!(win.rows_shared().len(), 1);
        win.query.clear();
        win.catalog.upsert(CatalogPart::new("Acme", "NEW-1"));
        assert_eq!(win.rows_shared().len(), 5001);
        let key = CatalogPart::new("Acme", "NEW-1").key();
        assert_ne!(
            win.rows_shared().iter().find(|(k, _)| *k == key).unwrap().1,
            RowAction::InLibrary
        );
        win.library
            .as_ref()
            .unwrap()
            .store(
                &novo_parts::NewSource {
                    manufacturer: "Acme",
                    order_number: "NEW-1",
                    file_name: "x.stp",
                    url: None,
                    flow: novo_parts::ImportFlow::Manual,
                    imported: "2026-10-28",
                    terms_url: None,
                },
                b"x",
            )
            .unwrap();
        assert_eq!(
            win.rows_shared().iter().find(|(k, _)| *k == key).unwrap().1,
            RowAction::InLibrary
        );
    }

    #[test]
    fn rows_say_in_library_once_a_file_is_stored() {
        let dir = tempfile::tempdir().unwrap();
        let lib = LocalLibrary::at(dir.path());
        let catalog = Catalog::starter();
        let first = catalog.parts()[0].clone();
        lib.store(
            &novo_parts::NewSource {
                manufacturer: &first.manufacturer,
                order_number: &first.order_number,
                file_name: "x.stp",
                url: None,
                flow: novo_parts::ImportFlow::Manual,
                imported: "2026-10-15",
                terms_url: None,
            },
            b"x",
        )
        .unwrap();
        let win = PartsWindow::new(catalog, Some(lib), SourceTable::builtin());
        let rows = win.rows();
        let row = rows.iter().find(|(k, _)| *k == first.key()).unwrap();
        assert_eq!(row.1, RowAction::InLibrary);
        assert!(rows.iter().any(|(_, a)| *a != RowAction::InLibrary));
    }

    #[test]
    fn a_dropped_file_imports_for_the_selected_part_and_the_row_turns_green() {
        let dir = tempfile::tempdir().unwrap();
        let mut win = PartsWindow::new(
            Catalog::starter(),
            Some(LocalLibrary::at(dir.path().join("lib"))),
            SourceTable::builtin(),
        );
        win.downloads = None;
        win.catalog_path = Some(dir.path().join("parts.json"));
        let key = win.catalog.parts()[0].key();
        let file = dir.path().join("part.stp");
        std::fs::write(
            &file,
            "ISO-10303-21;\nDATA;\n#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=CARTESIAN_POINT('',(10.,20.,30.));\nENDSEC;\nEND-ISO-10303-21;\n",
        )
        .unwrap();
        win.import_file(&file, ImportFlow::Manual);
        assert!(win.import.is_none(), "nothing selected: nothing happens");
        win.selected = Some(key.clone());
        win.import_file(&file, ImportFlow::Manual);
        let done = win
            .import
            .as_mut()
            .unwrap()
            .wait_read(std::time::Duration::from_secs(20));
        for p in done.into_iter().flat_map(|d| d.changed) {
            win.catalog.upsert(p);
        }
        let imp = win.import.as_ref().unwrap();
        assert!(matches!(imp.phase, Phase::Done(_)), "{:?}", imp.phase);
        let row = win.rows().into_iter().find(|(k, _)| *k == key).unwrap();
        assert_eq!(row.1, RowAction::InLibrary);
        assert_eq!(win.records(&key)[0].flow, ImportFlow::Manual);
    }

    #[test]
    fn model_status_says_what_is_drawn() {
        assert!(model_status(None).starts_with("No 3D model"));
        assert_eq!(
            model_status(Some(&GeometryState::Pending)),
            "Building the 3D model..."
        );
        let timed_out = novo_interop::part3d::fallback_box(None, Fallback::TimedOut);
        let state = GeometryState::Ready(std::sync::Arc::new(timed_out));
        assert!(model_status(Some(&state)).contains("too long"));
        let unreadable = novo_interop::part3d::fallback_box(None, Fallback::Unreadable);
        let state = GeometryState::Ready(std::sync::Arc::new(unreadable));
        assert!(model_status(Some(&state)).contains("Import a different export"));
        let boxed = GeometryState::Ready(std::sync::Arc::new(novo_interop::part3d::box_mesh([
            18.0, 90.0, 60.0,
        ])));
        assert!(model_status(Some(&boxed)).starts_with("No 3D model"));
    }

    /// Runs the window body for one frame in a window-sized panel and
    /// returns the actions it queued, the rectangle it used and the text it
    /// painted.
    fn frame(
        ctx: &egui::Context,
        win: &mut PartsWindow,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (Vec<PartsAction>, egui::Rect, String) {
        let mut actions = Vec::new();
        let mut used = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    parts_ui(ui, win, false, &mut actions);
                    used = ui.min_rect();
                });
            },
        );
        out.textures_delta.clear();
        let mut text = String::new();
        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                text.push_str(t.galley.text());
                text.push('\n');
            }
        }
        (actions, used, text)
    }

    /// A context with the app's fonts and style, as the real window has.
    fn themed() -> egui::Context {
        let ctx = egui::Context::default();
        novo_theme::apply(&ctx);
        ctx.set_fonts(novo_theme::fonts::definitions());
        ctx
    }

    fn click(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    /// The docked window's heights follow the window and the text size (240, 420 and 300 at 768).
    #[test]
    fn docked_heights_follow_the_window_height_and_the_text_size() {
        let heights = |screen: egui::Vec2, scale: f32| {
            let ctx = themed();
            let mut out = ((0.0, 0.0), 0.0);
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                    ..Default::default()
                };
                ctx.set_zoom_factor(scale);
                let mut full = ctx.run_ui(input, |ui| out = docked_heights(ui));
                full.textures_delta.clear();
            }
            out
        };
        let small = heights(egui::vec2(1366.0, 768.0), 1.0);
        assert!(
            (small.0.0 - 238.0).abs() < 4.0 && (small.0.1 - 422.0).abs() < 4.0,
            "{small:?}"
        );
        assert!((small.1 - 300.0).abs() < 4.0, "{small:?}");
        let tall = heights(egui::vec2(1920.0, 1080.0), 1.0);
        assert!(
            tall.0.0 > small.0.0 + 80.0 && tall.1 > small.1 + 100.0,
            "{tall:?}"
        );
    }

    /// The part rows of the list are packed one under the next: clicking
    /// down the list selects every row in order and leaves no gap (the old
    /// list floated its rows apart and a click often hit nothing).
    #[test]
    fn clicking_down_the_list_selects_each_row_in_order_without_gaps() {
        for size in [egui::vec2(820.0, 480.0), egui::vec2(1240.0, 700.0)] {
            let mut win = PartsWindow::new(Catalog::starter(), None, SourceTable::builtin());
            let ctx = themed();
            frame(&ctx, &mut win, size, Vec::new());
            frame(&ctx, &mut win, size, Vec::new());
            let rows = win.rows();
            let mut seen: Vec<PartKey> = Vec::new();
            // The list is the left part of the window: sweep a column in it.
            let x = 60.0;
            let mut y = 150.0;
            while y < size.y - 30.0 {
                frame(&ctx, &mut win, size, Vec::new());
                let (actions, ..) = frame(&ctx, &mut win, size, click(egui::pos2(x, y)));
                for a in actions {
                    if let PartsAction::Select(key) = a
                        && seen.last() != Some(&key)
                    {
                        seen.push(key);
                    }
                }
                y += 4.0;
            }
            assert!(seen.len() >= 8, "{size:?}: only {} rows hit", seen.len());
            let order: Vec<&PartKey> = rows.iter().map(|(k, _)| k).collect();
            // Consecutive rows, starting at the first row hit.
            let first = order.iter().position(|k| **k == seen[0]).unwrap();
            for (n, key) in seen.iter().enumerate() {
                assert_eq!(order.get(first + n), Some(&key), "{size:?}: row {n}");
            }
        }
    }

    /// Selecting a row shows its data in the detail pane, inside the window.
    #[test]
    fn a_selected_part_shows_its_data_inside_the_window() {
        let size = egui::vec2(820.0, 480.0);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut win = PartsWindow::new(Catalog::starter(), None, SourceTable::builtin());
        let ctx = themed();
        frame(&ctx, &mut win, size, Vec::new());
        let (_, _, before) = frame(&ctx, &mut win, size, Vec::new());
        assert!(before.contains("No part picked"), "{before}");
        // Pick the part on the last visible-or-not row and draw it.
        let key = win.rows()[2].0.clone();
        let part = win.catalog.get(&key).unwrap().clone();
        win.selected = Some(key);
        frame(&ctx, &mut win, size, Vec::new());
        let (_, used, text) = frame(&ctx, &mut win, size, Vec::new());
        assert!(screen.contains_rect(used), "{used:?} leaves {screen:?}");
        assert!(!text.contains("No part picked"));
        assert!(text.contains("Use for selected device"), "{text}");
        for section in detail_sections(&part) {
            assert!(
                text.to_uppercase().contains(&section.title.to_uppercase()),
                "section {} missing in {text}",
                section.title
            );
        }
    }
}
