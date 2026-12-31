//! Factory builder (Simulate > Factory builder, `sim.factory`): the screen where machines are
//! placed on a site, their ports are linked and one project is generated from the result.
//!
//! Left, the machine types: the core stand-ins and every machine module of a running add-on
//! (never bundled; a kit that is not installed simply offers nothing). In the middle, the site
//! plan in millimetres: areas, machines with their ports on the edges, and typed links. On the
//! right, the selected machine, area or link and the live findings of the site. The matching
//! rules, the checks and the regeneration all live in `novo-site`; this module only draws and
//! asks. Generate writes the site into the project and makes one overview page and one page for
//! each machine through the site's ownership marks, so a second Generate changes only what
//! changed and never overwrites a hand edit. A machine's own schematics come from its kit's
//! generator; until then its page is a placeholder that says so.

mod autowire;
mod board_feed;
mod causes;
mod commissioning;
mod compare;
mod cost;
mod dossier;
mod drawing;
mod energy;
mod example;
mod faults;
mod feeders;
mod generate_job;
mod import;
mod io;
mod logic;
mod machine;
mod panels;
mod plc_pages;
mod replace;
mod report;
mod start;
mod template;
mod throughput;
mod view;
mod walk;
mod walkthrough;

use eframe::egui;
use novo_examples::lineup::MachinePanel;
use novo_site::model::regen::{Desired, Owner};
use novo_site::model::{AreaId, Finding, InstanceId, LinkId, PortRef, Severity, Site, store};
use novo_site::plan::PlanData;

use crate::app::{Level, NovoApp};
use logic::Entry;

/// What is selected on the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::app) enum Sel {
    #[default]
    None,
    Instance(InstanceId),
    Area(AreaId),
    Link(LinkId),
}

/// The Generate preview: what would be created, changed or removed.
#[derive(Debug, Clone)]
pub(in crate::app) struct Preview {
    pub counts: Vec<(String, usize)>,
    pub conflicts: Vec<String>,
    /// Motor feeders the switchboard drawings will have (0 when none are made).
    pub board_feeders: usize,
    /// The switchboard has a safety relay section.
    pub board_safety: bool,
    /// Signals the PLC cabinet drawings will have (0 when none are made).
    pub plc_signals: usize,
    /// What the open project already holds, when this is the first Generate into it.
    pub into: Option<String>,
    /// Drawings Generate will draw again because their answers changed.
    pub redrawn: Vec<String>,
    pub notes: Vec<String>,
}

pub(in crate::app) struct SiteBuilder {
    pub site: Site,
    pub plan: PlanData,
    pub palette: Vec<Entry>,
    pub palette_problems: Vec<String>,
    /// Machine type picked in the palette: the next click on the plan places one.
    pub armed: Option<usize>,
    pub sel: Sel,
    /// First port of a link being drawn.
    pub pending: Option<PortRef>,
    /// Plan pixels per millimetre and the millimetre at the top-left of the canvas.
    pub zoom: f32,
    pub origin: (f64, f64),
    pub fitted: bool,
    /// Two fingers touched the plan and some finger is still down.
    two_fingers: bool,
    /// Where the machine being dragged stood when the drag began.
    drag_from: Option<(novo_site::model::InstanceId, (f64, f64))>,
    pub dirty: bool,
    /// The workspace fills the window.
    pub full: bool,
    /// The project revision the window last compared its site with.
    seen: u64,
    pub findings: Vec<Finding>,
    pub notice: Option<String>,
    pub preview: Option<Preview>,
    /// The machines being drawn for a requested Generate.
    job: Option<generate_job::GenerateJob>,
    /// The step of the example walkthrough being read.
    pub tour: Option<usize>,
    pub ratings: novo_site::report::Ratings,
    /// The open 3D walk.
    pub walk: Option<walk::Walk>,
    /// The open "machine list" window.
    pub import: Option<import::ImportBox>,
    /// The failure the "What if" page shows.
    pub fault: Option<novo_site::report::faults::Fault>,
    /// Link kinds left off the plan.
    pub hidden: std::collections::BTreeSet<novo_site::model::LinkKind>,
    /// The open tab of the site report window.
    pub report: Option<report::Tab>,
    /// The step of the suite's step bar: Start, Design, Check or Deliver.
    pub step: usize,
    pub start: start::StartStep,
    /// Length of the shift the throughput tab runs, hours.
    pub shift_h: f64,
    /// The last throughput run and the site it was run on.
    pub throughput: Option<(Site, f64, novo_site::report::throughput::Throughput)>,
    /// The run of one working day that the energy tab counts with.
    pub day_run: Option<(Site, novo_site::report::throughput::Throughput)>,
}

impl SiteBuilder {
    pub(in crate::app) fn new(
        site: Site,
        plan: PlanData,
        set: Option<&novo_addons::AddonSet>,
    ) -> Self {
        let (palette, palette_problems) = logic::palette(set);
        let ratings = logic::ratings(set);
        // An empty site opens on the gallery; anything drawn opens on the plan.
        let step = usize::from(!(site.instances.is_empty() && site.areas.is_empty()));
        let mut win = Self {
            step,
            start: start::StartStep::default(),
            site,
            plan,
            palette,
            palette_problems,
            armed: None,
            sel: Sel::None,
            pending: None,
            zoom: 0.08,
            origin: (-1000.0, -1000.0),
            fitted: false,
            two_fingers: false,
            drag_from: None,
            dirty: false,
            full: false,
            seen: 0,
            findings: Vec::new(),
            notice: None,
            preview: None,
            job: None,
            tour: None,
            ratings,
            walk: None,
            import: None,
            fault: None,
            hidden: Default::default(),
            report: None,
            shift_h: 8.0,
            throughput: None,
            day_run: None,
        };
        win.refresh_findings();
        win
    }

    fn refresh_findings(&mut self) {
        self.findings = logic::all_findings(&self.site, &self.plan, &self.ratings);
        self.findings
            .extend(logic::missing_kit_findings(&self.site, &self.palette));
        self.findings
            .extend(board_feed::findings(&self.site, &self.plan));
        self.findings
            .sort_by(|a, b| b.severity.cmp(&a.severity).then(a.code.cmp(b.code)));
    }

    /// Call after any change of the site.
    pub(in crate::app) fn changed(&mut self) {
        self.dirty = true;
        self.preview = None;
        self.refresh_findings();
    }

    pub(in crate::app) fn errors(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count()
    }
}

/// The plant the Start screen card shows: the largest industry template, built once by the
/// same code a click on the template runs.
fn card_site() -> Option<&'static Site> {
    static SITE: std::sync::OnceLock<Option<Site>> = std::sync::OnceLock::new();
    SITE.get_or_init(|| {
        let (palette, _) = logic::palette(None);
        template::TEMPLATES
            .iter()
            .filter_map(|t| {
                let mut site = Site::new("Plant");
                template::apply(&mut site, t, &palette).ok()?;
                Some(site)
            })
            // The one whose plan fills the card best: several machines, not a long thin strip.
            .filter(|s| s.instances.len() >= 4)
            .min_by(|a, b| off_square(a).total_cmp(&off_square(b)))
    })
    .as_ref()
}

/// How far the plan of `site` is from the card's shape (width 1.4 times height).
fn off_square(site: &Site) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in site.instances.values().map(|i| i.footprint()) {
        (x0, y0) = (x0.min(r.x), y0.min(r.y));
        (x1, y1) = (x1.max(r.x + r.w), y1.max(r.y + r.h));
    }
    (((x1 - x0) / (y1 - y0).max(1.0)) / 1.4).ln().abs()
}

/// The rooms, machines and links of [`card_site`], drawn to fit `rect`.
pub(in crate::app) fn card_picture(painter: &egui::Painter, rect: egui::Rect) {
    let Some(site) = card_site() else {
        return;
    };
    let pal = crate::theme::ui_palette();
    let boxes = site
        .areas
        .values()
        .filter_map(|a| a.outline)
        .chain(site.instances.values().map(|i| i.footprint()));
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in boxes {
        (x0, y0) = (x0.min(r.x), y0.min(r.y));
        (x1, y1) = (x1.max(r.x + r.w), y1.max(r.y + r.h));
    }
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let scale = (f64::from(rect.width()) / (x1 - x0)).min(f64::from(rect.height()) / (y1 - y0));
    let off = egui::vec2(
        ((f64::from(rect.width()) - (x1 - x0) * scale) / 2.0) as f32,
        ((f64::from(rect.height()) - (y1 - y0) * scale) / 2.0) as f32,
    );
    let at = |x: f64, y: f64| {
        rect.min + off + egui::vec2(((x - x0) * scale) as f32, ((y - y0) * scale) as f32)
    };
    let shape = |r: novo_site::model::Rect| {
        egui::Rect::from_min_max(at(r.x, r.y), at(r.x + r.w, r.y + r.h))
    };
    for r in site.areas.values().filter_map(|a| a.outline) {
        painter.rect_stroke(
            shape(r),
            3.0,
            egui::Stroke::new(1.0, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
    }
    let centre = |id: &InstanceId| {
        site.instances
            .get(id)
            .map(|i| shape(i.footprint()).center())
    };
    for l in site.links.values() {
        if let (Some(a), Some(b)) = (centre(&l.from.instance), centre(&l.to.instance)) {
            let (colour, _, _) = view::link_style(l.kind);
            let bend = egui::pos2(b.x, a.y);
            painter.line_segment([a, bend], egui::Stroke::new(1.0, colour));
            painter.line_segment([bend, b], egui::Stroke::new(1.0, colour));
        }
    }
    for i in site.instances.values() {
        // A small machine still reads as a box on a card.
        let r = shape(i.footprint());
        let r = egui::Rect::from_center_size(r.center(), r.size().max(egui::vec2(18.0, 13.0)));
        painter.rect(
            r,
            3.0,
            pal.control,
            egui::Stroke::new(1.5, pal.text_primary),
            egui::StrokeKind::Inside,
        );
    }
}

#[derive(Default)]
struct Acts {
    generate_preview: bool,
    generate_apply: bool,
    add_area: bool,
    load_example: bool,
    load_line: bool,
    load_water: bool,
    load_template: Option<usize>,
}

impl NovoApp {
    /// `sim.factory`. The window stands on the schematic page only, so from another view it
    /// goes there first and opens (or keeps) the window; on the schematic page it toggles.
    pub(in crate::app) fn show_or_toggle_site_builder(&mut self) {
        use crate::app::workspace::Workspace;
        if self.is_open() && self.workspace() != Workspace::Schematic {
            self.switch_workspace(Workspace::Schematic);
            if self.wb.engineering.site_builder.is_some() {
                return;
            }
        }
        self.toggle_site_builder();
    }

    /// Opens the window, or closes it and keeps what was drawn.
    pub(in crate::app) fn toggle_site_builder(&mut self) {
        // The Start screen's card never closes the suite: an open window fills the screen.
        if self.wb.engineering.site_builder_full
            && let Some(win) = self.wb.engineering.site_builder.as_mut()
        {
            win.full = true;
            self.wb.engineering.site_builder_full = false;
            return;
        }
        match self.wb.engineering.site_builder.take() {
            Some(win) => {
                if win.dirty {
                    self.store_site(&win.site);
                }
            }
            None => {
                // From the Start screen with nothing open: the suite makes its own project.
                let full = std::mem::take(&mut self.wb.engineering.site_builder_full);
                let fresh = !self.is_open();
                if fresh {
                    self.new_project();
                }
                let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
                    return;
                };
                let site = match store::load(&project) {
                    Ok(Some(s)) => s,
                    Ok(None) => Site::new(&project.info().name),
                    Err(why) => {
                        self.message(Level::Error, why);
                        return;
                    }
                };
                let plan = novo_site::plan::store::load(&project)
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                let set = Some(&self.wb.addons.set);
                let mut win = SiteBuilder::new(site, plan, set);
                win.full = full || fresh;
                self.wb.engineering.site_builder = Some(win);
            }
        }
    }

    /// Takes the site from the project again when it was changed from outside the window (Undo,
    /// Redo, a script). A change the window has not written yet wins.
    fn follow_project(&mut self, win: &mut SiteBuilder) {
        // While machines are drawn the window keeps the site they are drawn from, so that
        // Generate sees a project that changed underneath and writes nothing.
        if win.job.is_some() {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if project.revision() == win.seen {
            return;
        }
        win.seen = project.revision();
        if win.dirty {
            return;
        }
        let site = match store::load(project) {
            Ok(Some(s)) => s,
            Ok(None) => Site::new(&project.info().name),
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        let plan = novo_site::plan::store::load(project)
            .ok()
            .flatten()
            .unwrap_or_default();
        if site != win.site || plan != win.plan {
            win.site = site;
            win.plan = plan;
            win.sel = Sel::None;
            win.pending = None;
            win.preview = None;
            win.refresh_findings();
        }
    }

    fn store_site(&mut self, site: &Site) -> bool {
        self.edit_project("Factory builder", |tx| store::save_in(tx, site))
    }

    fn store_plan(&mut self, plan: &PlanData) -> bool {
        self.edit_project("Factory builder", |tx| {
            novo_site::plan::store::save_in(tx, plan)
        })
    }

    pub(in crate::app) fn site_builder_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.site_builder.take() else {
            return;
        };
        // Escape first drops a link being drawn or a machine picked from the list; only the
        // next one closes the window.
        if (win.pending.is_some() || win.armed.is_some())
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            win.pending = None;
            win.armed = None;
            win.notice = None;
        }
        let mut open = true;
        let mut acts = Acts::default();
        self.follow_project(&mut win);
        // Before the window, so that Escape cancels the drawing and does not close the builder.
        self.site_generate_progress(ctx, &mut win);
        // Full: as large as the screen allows, under an id of its own so each keeps its place.
        let (size, id) = if win.full {
            ([4000.0, 999.0], "site_builder_full")
        } else {
            ([1040.0, 660.0], "site_builder_window")
        };
        super::panel::dialog(ctx, "Factory builder", size)
            .id(super::panel::keep_id(ctx, egui::Id::new(id)))
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Start with a preset or an empty site, then design, check and deliver; the steps at the top can be opened in any order. In Design, pick a machine on the left and click the plan to place it. Click one port and then another to link them; the link is refused with the reason when they do not fit. Generate writes the site into the project and makes one page per machine.",
                );
                view::body(ui, &mut win, &mut acts);
            });
        if acts.load_example || acts.load_line || acts.load_water {
            let load = if acts.load_water {
                example::water_bottling
            } else if acts.load_line {
                example::pumping_line
            } else {
                example::warehouse
            };
            match load(&mut win.site, &win.palette) {
                Ok(()) => {
                    win.plan = example::routes(&win.site);
                    self.store_plan(&win.plan);
                    win.fitted = false;
                    win.tour = Some(0);
                    win.changed();
                }
                Err(why) => win.notice = Some(why),
            }
        }
        if let Some(t) = acts.load_template.and_then(|i| template::TEMPLATES.get(i)) {
            match template::apply(&mut win.site, t, &win.palette) {
                Ok(()) => {
                    if !win.site.instances.is_empty() {
                        win.plan = example::routes(&win.site);
                        self.store_plan(&win.plan);
                    }
                    win.fitted = false;
                    win.changed();
                }
                Err(why) => win.notice = Some(why),
            }
        }
        if acts.add_area {
            let (x, y) = win.origin;
            match logic::add_area(&mut win.site, x + 1000.0, y + 1000.0) {
                Ok(id) => {
                    win.sel = Sel::Area(id);
                    win.changed();
                }
                Err(why) => win.notice = Some(why),
            }
        }
        if acts.generate_apply {
            self.site_generate(&mut win, true);
            // Shows the progress box in the next frame.
            ctx.request_repaint();
        }
        if acts.generate_preview {
            self.site_generate(&mut win, false);
        }
        if win.report.is_some()
            && let Some((name, text)) = report::window(ctx, &mut win)
        {
            win.notice = Some(self.save_site_file(&name, &text));
        }
        if let Some(mut walk) = win.walk.take() {
            let mut shown = true;
            super::panel::dialog(ctx, "3D walk", [900.0, 560.0])
                .id(egui::Id::new("site_walk_window"))
                .open(super::panel::esc(ctx, &mut shown))
                .show(ctx, |ui| walk::show(ui, &mut walk, &win.site, &win.plan));
            win.walk = shown.then_some(walk);
        }
        if let Some(mut form) = win.import.take() {
            let mut shown = true;
            super::panel::dialog(ctx, "Machine list", [640.0, 460.0])
                .id(egui::Id::new("site_import_window"))
                .open(super::panel::esc(ctx, &mut shown))
                .show(ctx, |ui| import::show(ui, &mut win, &mut form));
            win.import = shown.then_some(form);
        }
        // Write once nothing is being dragged or typed, and always on close.
        let idle = !ctx.input(|i| i.pointer.any_down()) && ctx.memory(|m| m.focused()).is_none();
        if win.dirty && (idle || !open) && self.store_site(&win.site) {
            win.dirty = false;
        }
        if open {
            self.wb.engineering.site_builder = Some(win);
        }
    }

    /// Preview or apply Generate. Applying first writes the site, because the regeneration
    /// engine reads the site from the project.
    fn site_generate(&mut self, win: &mut SiteBuilder, apply: bool) {
        use novo_site::model::regen::Action;
        if win.errors() > 0 && apply {
            win.notice =
                Some("Fix the errors first: the site cannot be generated with them".into());
            return;
        }
        logic::fill_answers(&mut win.site, &win.palette);
        if !self.store_site(&win.site) {
            return;
        }
        win.dirty = false;
        let Wanted {
            want,
            feeders,
            signals,
            panels,
            ..
        } = wanted(win);
        let scope = logic::scope(&win.site);
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        let redraws = redraws(&project, &win.site, &want);
        let plan = match store::plan(&project, &want, &scope) {
            Ok(p) => p,
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        let making = |key: &str| {
            redraws.has(Owner::Site, key)
                || plan
                    .entries
                    .iter()
                    .any(|e| e.key.0 == Owner::Site && e.key.1 == key && e.action == Action::Create)
        };
        if !apply {
            let first = store::load(&project)
                .ok()
                .flatten()
                .is_none_or(|s| s.ownership.is_empty());
            let into = (first && project.devices().count() > 0).then(|| {
                format!(
                    "This adds to the open project, which already has {} devices on {} pages. For a project of its own, use File > New first.",
                    project.devices().count(),
                    project.pages().count()
                )
            });
            win.preview = Some(Preview {
                board_feeders: if making(feeders::KEY) {
                    feeders.rows.len()
                } else {
                    0
                },
                board_safety: feeders.safety,
                plc_signals: if making(plc_pages::KEY) {
                    signals.groups.len()
                } else {
                    0
                },
                notes: [feeders.notes, signals.notes, redraws.kept].concat(),
                redrawn: redraws.drawn.into_iter().map(|(what, _)| what).collect(),
                into,
                counts: plan
                    .counts()
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect(),
                conflicts: plan
                    .conflicts()
                    .map(|e| format!("{}: changed by hand, kept unless you accept", e.key.1))
                    .collect(),
            });
            return;
        }
        let fed = board_feed::with_routed(&win.site, &win.plan);
        let work = logic::machine_work(&fed, &plan, &redraws.keys(), &panels);
        if !work.is_empty() && super::example::background_wanted() {
            match generate_job::GenerateJob::start(work) {
                Ok(job) => {
                    // The progress box takes the preview's place (one Cancel on screen).
                    win.preview = None;
                    win.job = Some(job);
                }
                Err(why) => win.notice = Some(why),
            }
            return;
        }
        match logic::draw(&work, |_, _| true) {
            Ok(built) => self.site_apply(win, built),
            Err(why) => win.notice = Some(why),
        }
    }

    /// Waits for the drawings: a box with the machine being drawn and Cancel. It is modal, so the
    /// site and the project stay as they were until the drawings are written.
    fn site_generate_progress(&mut self, ctx: &egui::Context, win: &mut SiteBuilder) {
        let Some(job) = &mut win.job else {
            return;
        };
        if let Some(built) = job.poll() {
            win.job = None;
            match built {
                Ok(built) => self.site_apply(win, built),
                Err(why) => win.notice = Some(format!("Nothing was generated. {why}")),
            }
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let (done, total) = (job.done, job.total);
        let text = format!(
            "Drawing {} ({} of {total}, {} s)",
            job.current,
            (done + 1).min(total),
            job.started.elapsed().as_secs()
        );
        let out = super::panel::modal(ctx, "site_generate_job", "Generating", [380.0, 0.0], |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text);
            });
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32));
            ui.button("Cancel").clicked()
        });
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if out.inner || escape {
            win.job = None;
            win.notice = Some("Cancelled: nothing was added to the project".into());
        }
    }

    /// Writes the drawn machines and the summary pages into the project, as one edit. The plan is
    /// made again here, from the project as it is now.
    fn site_apply(&mut self, win: &mut SiteBuilder, projects: logic::Built) {
        use novo_site::model::regen::{Accept, Action};
        let Wanted {
            want,
            pages,
            feeders,
            signals,
            ..
        } = wanted(win);
        let scope = logic::scope(&win.site);
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        // Another project may have been opened while the machines were drawn.
        if store::load(&project).ok().flatten().as_ref() != Some(&win.site) {
            win.notice = Some(
                "The project changed while the machines were drawn: nothing was generated".into(),
            );
            return;
        }
        let redraws = redraws(&project, &win.site, &want);
        let before = match store::plan(&project, &want, &scope) {
            Ok(p) => p,
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        let making = |key: &str| {
            redraws.has(Owner::Site, key)
                || before
                    .entries
                    .iter()
                    .any(|e| e.key.0 == Owner::Site && e.key.1 == key && e.action == Action::Create)
        };
        let mut cabinets = std::collections::BTreeMap::new();
        if making(feeders::KEY) {
            match feeders::build(&win.site, &feeders) {
                Ok(doc) => cabinets.insert(feeders::KEY, (doc, "SB")),
                Err(why) => {
                    win.notice = Some(format!("Switchboard: {why}"));
                    return;
                }
            };
        }
        if making(plc_pages::KEY) {
            match plc_pages::build(&win.site, &signals) {
                // The station's own plant tag is `=PLC`: it needs no function above it.
                Ok(doc) => cabinets.insert(plc_pages::KEY, (doc, "")),
                Err(why) => {
                    win.notice = Some(format!("PLC cabinet: {why}"));
                    return;
                }
            };
        }
        // Everything is drawn: forget the marks of the drawings being replaced, so the plan
        // creates them again.
        if !redraws.drawn.is_empty() {
            for key in redraws.keys() {
                win.site.ownership.remove(&key);
            }
            if !self.store_site(&win.site) {
                return;
            }
        }
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        let plan = match store::plan(&project, &want, &scope) {
            Ok(p) => p,
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        let accept = Accept::all(&plan);
        // The empty page a new project starts with would print as an empty sheet.
        let blank = lone_blank_page(&project);
        let mut generator = logic::PageGen {
            pages,
            projects,
            cabinets,
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match store::apply(doc, "Generate site", &plan, &want, &accept, &mut generator) {
            Ok(r) => {
                if let Some(page) = blank
                    && let Some(doc) = self.backend.document_mut()
                    && let Err(why) = doc.transact("Remove the empty page", |tx| tx.remove(page))
                {
                    self.message(Level::Warning, why.to_string());
                }
                let changes = novo_core::ChangeSet::default();
                self.changed_outside_canvas(&changes);
                win.preview = None;
                if let Some(Ok(Some(s))) = self.backend.document().map(|d| store::load(d.project()))
                {
                    win.site = s;
                }
                win.notice = Some(format!(
                    "Generated: {} created, {} updated, {} removed",
                    r.created, r.updated, r.removed
                ));
                self.message(Level::Info, win.notice.clone().unwrap_or_default());
            }
            Err(e) => win.notice = Some(e.to_string()),
        }
    }
}

/// What Generate wants in the project: the summary pages, and the drawings of the site as a
/// whole.
struct Wanted {
    want: Vec<Desired>,
    pages: std::collections::BTreeMap<String, logic::PageText>,
    feeders: feeders::Feeders,
    signals: plc_pages::Signals,
    /// The interface panels of the bought-in machines.
    panels: std::collections::BTreeMap<novo_site::model::InstanceId, MachinePanel>,
}

fn wanted(win: &SiteBuilder) -> Wanted {
    let (mut want, pages) = logic::desired(&board_feed::with_routed(&win.site, &win.plan));
    // The drawings of the site as a whole are redrawn when the fault current changes, too.
    let ka = win.site.supply.short_circuit_ka.value;
    let mut feeders = feeders::plan(&win.site, &win.ratings);
    let signals = plc_pages::plan(&win.site, &win.plan, &win.ratings);
    feeders.connect(&signals.groups);
    if !feeders.rows.is_empty() {
        want.push(Desired::new(
            Owner::Site,
            feeders::KEY,
            "machines",
            &format!("{}\n{ka}", feeders::hash_text(&feeders)),
        ));
    }
    if !signals.groups.is_empty() {
        want.push(Desired::new(
            Owner::Site,
            plc_pages::KEY,
            "machines",
            &format!("{}\n{ka}", plc_pages::hash_text(&signals)),
        ));
    }
    let panels = panels::plan(&win.site, &win.ratings);
    for (id, p) in &panels {
        want.push(Desired::new(
            Owner::Instance(*id),
            logic::PROJECT_KEY,
            "machines",
            &panels::hash_text(p),
        ));
    }
    Wanted {
        want,
        pages,
        feeders,
        signals,
        panels,
    }
}

/// Drawings whose answers changed: redrawn when the user has not worked on them, else kept.
#[derive(Default)]
struct Redraws {
    drawn: Vec<(String, (Owner, String))>,
    kept: Vec<String>,
}

impl Redraws {
    fn has(&self, owner: Owner, key: &str) -> bool {
        self.drawn.iter().any(|(_, (o, k))| *o == owner && k == key)
    }

    fn keys(&self) -> Vec<(Owner, String)> {
        self.drawn.iter().map(|(_, k)| k.clone()).collect()
    }
}

fn redraws(project: &novo_core::Project, site: &Site, want: &[Desired]) -> Redraws {
    let mut out = Redraws::default();
    let Ok(Some(stored)) = store::load(project) else {
        return out;
    };
    for d in want.iter().filter(|d| replace::drawing(&d.key)) {
        let key = (d.owner, d.key.clone());
        let changed = stored
            .ownership
            .get(&key)
            .is_some_and(|m| m.content_hash != d.content_hash);
        if !changed {
            continue;
        }
        let what = match d.owner {
            Owner::Instance(id) => site
                .instances
                .get(&id)
                .map_or_else(|| "A machine".to_owned(), |i| i.name.clone()),
            _ if d.key == feeders::KEY => "The switchboard".to_owned(),
            _ => "The PLC cabinet".to_owned(),
        };
        if replace::untouched(project, d.owner, &d.key).is_some() {
            out.drawn.push((what, key));
        } else {
            out.kept.push(format!(
                "{what}: its drawings were worked on by hand and are kept as they are"
            ));
        }
    }
    out
}

/// The page of a project that holds one page with nothing drawn on it.
fn lone_blank_page(project: &novo_core::Project) -> Option<novo_core::PageId> {
    let mut pages = project.pages();
    let (first, None) = (pages.next()?, pages.next()) else {
        return None;
    };
    (project.page_contents(first.id) == Default::default()).then_some(first.id)
}

#[cfg(test)]
mod tests;
