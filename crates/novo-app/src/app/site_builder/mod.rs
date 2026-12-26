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

mod cost;
mod energy;
mod example;
mod logic;
mod machine;
mod report;
mod start;
mod template;
mod throughput;
mod view;
mod walkthrough;

use eframe::egui;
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
    /// What the open project already holds, when this is the first Generate into it.
    pub into: Option<String>,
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
    /// The project revision the window last compared its site with.
    seen: u64,
    pub findings: Vec<Finding>,
    pub notice: Option<String>,
    pub preview: Option<Preview>,
    /// Frames left before a requested Generate runs.
    pub working: u8,
    /// The step of the example walkthrough being read.
    pub tour: Option<usize>,
    pub ratings: novo_site::report::Ratings,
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
            seen: 0,
            findings: Vec::new(),
            notice: None,
            preview: None,
            working: 0,
            tour: None,
            ratings,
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
        match self.wb.engineering.site_builder.take() {
            Some(win) => {
                if win.dirty {
                    self.store_site(&win.site);
                }
            }
            None if self.is_open() => {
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
                self.wb.engineering.site_builder = Some(SiteBuilder::new(site, plan, set));
            }
            None => {}
        }
    }

    /// Takes the site from the project again when it was changed from outside the window (Undo,
    /// Redo, a script). A change the window has not written yet wins.
    fn follow_project(&mut self, win: &mut SiteBuilder) {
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
        super::panel::dialog(ctx, "Factory builder", [1040.0, 660.0])
            .id(super::panel::keep_id(ctx, egui::Id::new("site_builder_window")))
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
            match template::apply(&mut win.site, t) {
                Ok(()) => {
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
        use novo_site::model::regen::Accept;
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
        let (want, pages) = logic::desired(&win.site);
        let scope = logic::scope(&win.site);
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
        let projects = match logic::build_projects(&win.site, &plan) {
            Ok(p) => p,
            Err(why) => {
                win.notice = Some(why);
                return;
            }
        };
        // The empty page a new project starts with would print as an empty sheet.
        let blank = lone_blank_page(&project);
        let mut generator = logic::PageGen { pages, projects };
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
