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
    pub findings: Vec<Finding>,
    pub notice: Option<String>,
    pub preview: Option<Preview>,
    /// Frames left before a requested Generate runs.
    pub working: u8,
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
        let findings = logic::findings(&site, &plan);
        // An empty site opens on the gallery; anything drawn opens on the plan.
        let step = usize::from(!(site.instances.is_empty() && site.areas.is_empty()));
        Self {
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
            findings,
            notice: None,
            preview: None,
            working: 0,
            tour: None,
            ratings: logic::ratings(set),
            walk: None,
            import: None,
            fault: None,
            hidden: Default::default(),
            report: None,
            shift_h: 8.0,
            throughput: None,
            day_run: None,
        }
    }

    /// Call after any change of the site.
    pub(in crate::app) fn changed(&mut self) {
        self.dirty = true;
        self.preview = None;
        self.findings = logic::findings(&self.site, &self.plan);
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
    /// `sim.factory`: opens the window, or closes it and keeps what was drawn.
    pub(in crate::app) fn toggle_site_builder(&mut self) {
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
        let mut open = true;
        let mut acts = Acts::default();
        // Full: as large as the screen allows, under an id of its own so each keeps its place.
        let (size, id) = if win.full {
            ([4000.0, 999.0], "site_builder_full")
        } else {
            ([1040.0, 660.0], "site_builder_window")
        };
        if win.full {
            super::panel::keep_below_bar(ctx);
        }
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
        // Generating blocks the window, so the word "Generating" is painted first.
        if win.working > 0 {
            win.working -= 1;
            ctx.request_repaint();
            if win.working == 0 {
                self.site_generate(&mut win, true);
            }
        } else if acts.generate_apply {
            win.working = 2;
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
        use novo_site::model::regen::{Accept, Action};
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
        let (mut want, pages) = logic::desired(&win.site);
        let feeders = feeders::plan(&win.site, &win.ratings);
        if !feeders.rows.is_empty() {
            want.push(Desired::new(
                Owner::Site,
                feeders::KEY,
                "machines",
                &feeders::hash_text(&feeders),
            ));
        }
        let signals = plc_pages::plan(&win.site, &win.plan, &win.ratings);
        if !signals.groups.is_empty() {
            want.push(Desired::new(
                Owner::Site,
                plc_pages::KEY,
                "machines",
                &plc_pages::hash_text(&signals),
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
        let scope = logic::scope(&win.site);
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        // Drawings whose answers changed are redrawn when the user has not worked on them.
        let (mut redrawn, mut kept) = (Vec::new(), Vec::new());
        if let Ok(Some(stored)) = store::load(&project) {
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
                    Owner::Instance(id) => win
                        .site
                        .instances
                        .get(&id)
                        .map_or_else(|| "A machine".to_owned(), |i| i.name.clone()),
                    _ if d.key == feeders::KEY => "The switchboard".to_owned(),
                    _ => "The PLC cabinet".to_owned(),
                };
                if replace::untouched(&project, d.owner, &d.key).is_some() {
                    redrawn.push((what, key));
                } else {
                    kept.push(format!(
                        "{what}: its drawings were worked on by hand and are kept as they are"
                    ));
                }
            }
        }
        if apply && !redrawn.is_empty() {
            for (_, key) in &redrawn {
                win.site.ownership.remove(key);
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
        let making = |key: &str| {
            plan.entries
                .iter()
                .any(|e| e.key.0 == Owner::Site && e.key.1 == key && e.action == Action::Create)
        };
        // A drawing being redrawn is made again, though its mark is still there in a preview.
        let again = |key: &str| {
            redrawn
                .iter()
                .any(|(_, k)| k.0 == Owner::Site && k.1 == key)
        };
        let (making_board, making_plc) = (
            making(feeders::KEY) || again(feeders::KEY),
            making(plc_pages::KEY) || again(plc_pages::KEY),
        );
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
                into,
                board_feeders: if making_board { feeders.rows.len() } else { 0 },
                board_safety: feeders.safety,
                plc_signals: if making_plc { signals.groups.len() } else { 0 },
                notes: [feeders.notes.clone(), signals.notes.clone(), kept].concat(),
                redrawn: redrawn.into_iter().map(|(what, _)| what).collect(),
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
        let accept = Accept::all(&plan);
        let projects = match logic::build_projects(&win.site, &plan, &panels) {
            Ok(p) => p,
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        let mut cabinets = std::collections::BTreeMap::new();
        if making_board {
            match feeders::build(&win.site, &feeders) {
                Ok(doc) => cabinets.insert(feeders::KEY, (doc, "SB")),
                Err(why) => {
                    win.notice = Some(format!("Switchboard: {why}"));
                    return;
                }
            };
        }
        if making_plc {
            match plc_pages::build(&win.site, &signals) {
                Ok(doc) => cabinets.insert(plc_pages::KEY, (doc, "PLC")),
                Err(why) => {
                    win.notice = Some(format!("PLC cabinet: {why}"));
                    return;
                }
            };
        }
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
