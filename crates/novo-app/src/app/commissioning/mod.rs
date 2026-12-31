//! Commissioning mode (docs/design/commissioning.md): ticking off wires,
//! terminals and devices at the machine, and the punch list.
//!
//! The data is novo-commissioning's [`CommissioningStore`], kept in the
//! project file's `commissioning` document and written after every change.
//! It is not a model edit: it is not undone and does not dirty the drawing.
//! The panel is the outline's Commissioning tab, with buttons sized for a
//! finger. On the drawing, passed objects get the "added" outline and failed
//! ones the error mark.

pub(super) mod cabinet;
pub(super) mod flags;
mod photos;
mod redlines;
mod signature;
mod test;
mod viewer;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;
use novo_canvas::marks::{Mark, MarkKind};
use novo_canvas::model::item_id;
use novo_commissioning::{
    CheckKind, CheckRecord, CheckState, CommissioningStore, FieldPackage, Progress, PunchItem,
    PunchState, RedlineState, Scope, Severity, Signature, Target, TargetIndex, TargetInfo,
    WalkOrder, WalkScope, WireKind, WirePlan, WireStep, next_open, next_open_in_order,
    walk_order_in,
};
use novo_core::{PageId, Project, WireId};
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::CsvOptions;
use novo_theme::{Density, Palette, icons, space, widgets};
use novo_xref::Place;

use self::viewer::PhotoViewer;
use super::cabinet::bar::{note_ctx, note_rect_in};

use self::flags::{self as cflags, check_anchor, item_anchor, job};
use self::redlines::{RedlineAction, redlines_tab};
use self::signature::SignDraft;
use self::test::{TestAction, test_tab};
use super::changes::shown_on;
use super::pdf::{replaceable_path, write_replacing};
use super::revisions::iso_date;
use super::workspace::Workspace;
use super::{Level, NovoApp, OutlineMode, projects_dir};

/// What the folder-less export says (the triangle's popover).
pub(super) const NO_DOCUMENTS: &str = "The Documents folder was not found.";

/// How long the first touch of "Pass all open" waits for the second.
const ARM_SECONDS: f64 = 5.0;
/// Windows narrower than this (logical points) get the tablet layout in the
/// Commissioning workspace: the panel pinned and wider, large buttons on.
pub(super) const TABLET_MAX_WIDTH: f32 = 1200.0;
/// The panel's width in the tablet layout.
pub(super) const TABLET_PANEL_WIDTH: f32 = 380.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldAction {
    Export,
    Import,
    PunchPdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Checks,
    Punch,
    Redlines,
    /// The continuity and insulation test sheet.
    Test,
}

/// The rows of each page of the checks list, with their group.
type SortedPages = HashMap<PageId, Rc<Vec<(Group, TargetInfo)>>>;

/// What a kept walking order was built for: project revision, scope, order.
type WalkKey = (u64, WalkScope, WalkOrder);

/// Commissioning mode's data and panel state.
pub(crate) struct CommissioningMode {
    pub(super) store: CommissioningStore,
    /// Who the decisions are recorded for.
    pub(super) who: String,
    pub(super) tab: Tab,
    pub(super) selected: Option<Target>,
    /// The measured value and note for the next decision.
    value: String,
    pub(super) note: String,
    punch_title: String,
    punch_severity: Severity,
    show_closed: bool,
    pub(super) redline: self::redlines::RedlineDraft,
    /// The pages of the checks list that are unfolded.
    open_pages: HashSet<PageId>,
    /// The page the list last unfolded for, so a page change unfolds it once.
    unfolded_for: Option<PageId>,
    /// Bigger buttons and text for a tablet.
    pub(super) large: bool,
    /// "Pass all open" was touched once for this target at this time (egui
    /// seconds); a second touch within `ARM_SECONDS` does it.
    armed: Option<(Target, f64)>,
    /// The store changed and is not yet kept in the project file.
    pub(super) dirty: bool,
    /// A punch item whose "Add photo" was touched; the picker opens after the panel.
    pub(super) photo_for: Option<u64>,
    /// The signature pad, open under the item being verified.
    pub(super) signing: Option<SignDraft>,
    /// The pictures of the punch items, shown small and large.
    pub(super) viewer: PhotoViewer,
    /// The wire figures of the walk (ends, ferrules, length), kept until the
    /// project changes: computing them routes every wire.
    plan: Option<(u64, Rc<WirePlan>)>,
    /// Which machine copy the project given to the mode is
    /// (`NovoApp::machine_generation`, 0 for the working project): a copy has
    /// revision numbers of its own, so every cache below mixes it into its key.
    pub(super) generation: u64,
    /// The targets with a page index, kept until the project changes: the
    /// list asks for the progress of every page on every frame.
    index: Option<(u64, Rc<TargetIndex>)>,
    /// The walking order for the scope and order chosen, kept the same way.
    walk: Option<(WalkKey, Rc<Vec<TargetInfo>>)>,
    /// The targets of each page in list order (wires, cores, terminals,
    /// devices), kept until the project changes.
    sorted: Option<(u64, SortedPages)>,
    /// Measured heights of a page header and a group heading in the list,
    /// which the list needs to skip the lines out of view.
    line_heights: [f32; 2],
    /// What "Next open" and Space visit: everything, or the wires only.
    pub(super) scope: WalkScope,
    /// The order the wires are walked in.
    pub(super) order: WalkOrder,
    /// A Fail waiting for its reason: the note is open for typing.
    fail_pending: Option<(Target, CheckKind)>,
    /// A check was just recorded as failed (by Fail again or Enter), for the lesson.
    failed_now: bool,
    /// Put the cursor in the Note field on the next frame.
    focus_note: bool,
    /// A wire the walk moved to; the drawing selects it after the panel.
    pub(super) reveal_wire: Option<(PageId, WireId)>,
    /// A wire to show in the 3D view, asked for on the walk card.
    show_3d: Option<WireId>,
    /// The last big tick ended the walk; the panel says so.
    pub(super) finished: bool,
    /// What each big tick passed, so Back can take it back.
    walked: Vec<(Target, Vec<CheckKind>)>,
    /// The Wire test tab.
    pub(super) test: self::test::TestState,
    /// The triangles of the panel (punch items, failed checks, redlines, jobs).
    pub(super) panel_flags: self::flags::PanelFlags,
}

impl CommissioningMode {
    /// A Fail waits for its reason in the Note box.
    pub(super) fn reason_waits(&self) -> bool {
        self.fail_pending.is_some()
    }

    fn new(store: CommissioningStore, who: String) -> Self {
        CommissioningMode {
            store,
            // Empty until the person types it: the login name of the machine is not theirs to
            // put into an exported test sheet.
            who,
            tab: Tab::Checks,
            selected: None,
            value: String::new(),
            note: String::new(),
            punch_title: String::new(),
            punch_severity: Severity::Minor,
            show_closed: false,
            redline: Default::default(),
            open_pages: HashSet::new(),
            unfolded_for: None,
            large: false,
            armed: None,
            dirty: false,
            photo_for: None,
            signing: None,
            viewer: Default::default(),
            plan: None,
            generation: 0,
            index: None,
            walk: None,
            sorted: None,
            line_heights: [24.0, 18.0],
            scope: WalkScope::Wires,
            order: WalkOrder::Number,
            fail_pending: None,
            failed_now: false,
            focus_note: false,
            reveal_wire: None,
            show_3d: None,
            finished: false,
            walked: Vec::new(),
            test: Default::default(),
            panel_flags: Default::default(),
        }
    }

    /// What the caches of the mode are keyed on: the project's revision with
    /// the machine copy's generation mixed in (a copy has revision numbers of
    /// its own, so a bare revision can match across a switch of option).
    /// The generation sits above bit 40, so this assumes revisions stay
    /// below 2^40 (a revision is one per edit; that is a trillion edits).
    pub(super) fn cache_revision(&self, project: &Project) -> u64 {
        project.revision() ^ (self.generation << 40)
    }

    /// The walk's wire figures for the project as it is now.
    pub(super) fn plan(&mut self, project: &Project) -> Rc<WirePlan> {
        let revision = self.cache_revision(project);
        match &self.plan {
            Some((r, plan)) if *r == revision => Rc::clone(plan),
            _ => {
                let plan = Rc::new(WirePlan::of(project));
                self.plan = Some((revision, Rc::clone(&plan)));
                plan
            }
        }
    }

    /// The project's targets for the revision it is at.
    pub(super) fn index(&mut self, project: &Project) -> Rc<TargetIndex> {
        let revision = self.cache_revision(project);
        match &self.index {
            Some((r, index)) if *r == revision => Rc::clone(index),
            _ => {
                let index = Rc::new(TargetIndex::of(project));
                self.index = Some((revision, Rc::clone(&index)));
                index
            }
        }
    }

    /// The targets drawn on `page` in list order, each with its group.
    fn sorted_page(
        &mut self,
        revision: u64,
        index: &TargetIndex,
        plan: &WirePlan,
        page: PageId,
    ) -> Rc<Vec<(Group, TargetInfo)>> {
        if self.sorted.as_ref().is_none_or(|(r, _)| *r != revision) {
            self.sorted = Some((revision, HashMap::new()));
        }
        let map = &mut self.sorted.as_mut().expect("set above").1;
        if let Some(rows) = map.get(&page) {
            return Rc::clone(rows);
        }
        // Plain wires, then cable cores, each by number, then the terminals
        // and devices: a number drawn as both a wire and a core sits in two
        // groups instead of looking like a repeat.
        let mut rows: Vec<(Group, TargetInfo)> = index
            .on_page(page)
            .map(|i| (target_group(i.target, plan), i.clone()))
            .collect();
        rows.sort_by(|(ga, a), (gb, b)| {
            ga.cmp(gb).then_with(|| match (a.target, b.target) {
                (Target::Wire(_), Target::Wire(_)) => novo_core::natural_cmp(&a.label, &b.label),
                _ => std::cmp::Ordering::Equal,
            })
        });
        let rows = Rc::new(rows);
        map.insert(page, Rc::clone(&rows));
        rows
    }

    /// The walking order for the scope and order chosen.
    fn walk_order(&mut self, project: &Project) -> Rc<Vec<TargetInfo>> {
        let key: WalkKey = (self.cache_revision(project), self.scope, self.order);
        if let Some((k, order)) = &self.walk
            && *k == key
        {
            return Rc::clone(order);
        }
        let (index, plan) = (self.index(project), self.plan(project));
        let order = Rc::new(walk_order_in(
            project, &index, &plan, self.scope, self.order,
        ));
        self.walk = Some((key, Rc::clone(&order)));
        order
    }

    /// The next open target after `from` in the chosen walking order.
    fn next(
        &mut self,
        project: &Project,
        from: Option<Target>,
        current: Option<PageId>,
    ) -> Option<TargetInfo> {
        let order = self.walk_order(project);
        next_open_in_order(&order, &self.store, from, current)
    }

    /// Fail for a check: the first press opens the Note with the wire's ends
    /// in it so the reason can be typed, the second (or Enter) records it.
    /// A note typed beforehand records at once.
    fn fail(&mut self, target: Target, check: CheckKind, hint: &str) {
        if self.fail_pending == Some((target, check)) || !self.note.trim().is_empty() {
            self.fail_pending = None;
            self.decide(target, check, CheckState::Failed);
        } else {
            self.note = format!("{hint}: ");
            self.fail_pending = Some((target, check));
            self.focus_note = true;
        }
    }

    /// Moves the walk to `info`: selects it and asks the drawing to show it
    /// (a wire is selected there, so it is lit on its page).
    fn walk_to(
        &mut self,
        project: &Project,
        info: &TargetInfo,
        current: Option<PageId>,
        go: &mut Option<Place>,
    ) {
        self.selected = Some(info.target);
        *go = place_of(project, info, current);
        if let (Target::Wire(w), Some(place)) = (info.target, *go) {
            self.reveal_wire = Some((place.page, w));
        }
    }

    /// The big tick: passes every open check of the selected target and
    /// moves to the next open one. With nothing selected it starts the walk.
    /// Returns whether the walk is finished: everything in its scope is
    /// decided.
    pub(super) fn tick(
        &mut self,
        project: &Project,
        current: Option<PageId>,
        go: &mut Option<Place>,
    ) -> bool {
        let from = self.selected;
        if let Some(target) = from {
            let mut passed = Vec::new();
            for &check in target.checks() {
                if self.store.state(target, check) == CheckState::Pending {
                    self.decide(target, check, CheckState::Passed);
                    passed.push(check);
                }
            }
            if !passed.is_empty() {
                self.walked.push((target, passed));
            }
        }
        match self.next(project, from, current) {
            Some(info) => {
                self.walk_to(project, &info, current, go);
                false
            }
            None => {
                self.selected = None;
                true
            }
        }
    }

    /// Takes back the last big tick: its checks are pending again and the
    /// walk is on that target. Returns whether there was one.
    pub(super) fn back(
        &mut self,
        project: &Project,
        current: Option<PageId>,
        go: &mut Option<Place>,
    ) -> bool {
        let Some((target, checks)) = self.walked.pop() else {
            return false;
        };
        for check in checks {
            self.store.clear_check(target, check);
        }
        self.dirty = true;
        self.finished = false;
        if let Some(info) = self
            .index(project)
            .all()
            .iter()
            .find(|i| i.target == target)
        {
            self.walk_to(project, info, current, go);
        }
        true
    }

    /// Decides one check for the person set, with the value and note typed.
    pub(super) fn decide(&mut self, target: Target, check: CheckKind, state: CheckState) {
        self.armed = None;
        let record = CheckRecord {
            target,
            check,
            state,
            by: self.who.clone(),
            at: now(),
            value: std::mem::take(&mut self.value),
            note: std::mem::take(&mut self.note),
        };
        let failed = record.state == CheckState::Failed;
        if self.store.set_check(record).is_ok() {
            self.dirty = true;
            self.failed_now |= failed;
        }
    }
}

/// A stored time (`2026-10-16T09:00:00Z`) as the panel shows it. Anything
/// else is shown as it is.
fn shown_time(at: &str) -> String {
    match (
        at.get(..10),
        at.get(10..11),
        at.get(11..16),
        at.ends_with('Z'),
    ) {
        (Some(day), Some("T"), Some(clock), true) => format!("{day} {clock} UTC"),
        _ => at.to_owned(),
    }
}

/// Now as ISO 8601 text, UTC.
pub(super) fn now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let of_day = secs % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        iso_date((secs / 86_400) as i64),
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// The icon and colour of a check state: a copper-free traffic light that
/// always carries a shape, so it reads without colour.
fn state_icon(p: &Palette, state: CheckState) -> (&'static str, egui::Color32) {
    match state {
        CheckState::Pending => (icons::CIRCLE, p.text_tertiary),
        CheckState::Passed => (icons::CHECK_CIRCLE, p.success),
        CheckState::Failed => (icons::WARNING, p.error),
        CheckState::NotApplicable => (icons::MINUS_CIRCLE, p.text_tertiary),
    }
}

/// One state for all the checks of a target: failed beats pending beats passed.
fn target_state(store: &CommissioningStore, target: Target) -> CheckState {
    let states: Vec<CheckState> = target
        .checks()
        .iter()
        .map(|&c| store.state(target, c))
        .collect();
    if states.contains(&CheckState::Failed) {
        CheckState::Failed
    } else if states.contains(&CheckState::Pending) {
        CheckState::Pending
    } else {
        CheckState::Passed
    }
}

/// Touch density (the Large switch) for this panel only: the controls are
/// 36 pt high and the text a step larger. Without it the panel uses the
/// controls of the app's density, so a list row is one control high.
pub(super) fn touch_density(ui: &mut egui::Ui, large: bool) {
    if !large {
        return;
    }
    let m = Density::Touch.metrics();
    let style = ui.style_mut();
    style.spacing.interact_size.y = m.control_height;
    style.spacing.button_padding = egui::vec2(m.button_padding[0], m.button_padding[1]);
    if let Some(body) = style.text_styles.get_mut(&egui::TextStyle::Body) {
        body.size = m.font_body;
    }
    if let Some(button) = style.text_styles.get_mut(&egui::TextStyle::Button) {
        button.size = m.font_body;
    }
}

/// Passes every open check of the target in two touches: the first arms the
/// button with the count, the second does it; any other touch or a few
/// seconds disarm it. It sits under the checks, away from "Next open".
fn pass_all_open(ui: &mut egui::Ui, mode: &mut CommissioningMode, target: Target) {
    let open: Vec<CheckKind> = target
        .checks()
        .iter()
        .copied()
        .filter(|&c| mode.store.state(target, c) == CheckState::Pending)
        .collect();
    let now_s = ui.input(|i| i.time);
    if mode
        .armed
        .is_some_and(|(t, at)| t != target || open.is_empty() || now_s - at > ARM_SECONDS)
    {
        mode.armed = None;
    }
    if open.is_empty() {
        return;
    }
    ui.add_space(space::M);
    ui.horizontal(|ui| {
        if mode.armed.is_some() {
            if ui
                .button(format!("Pass {} open · Pass them", open.len()))
                .clicked()
            {
                for check in open {
                    mode.decide(target, check, CheckState::Passed);
                }
                mode.armed = None;
            } else if ui.button("Cancel").clicked() {
                mode.armed = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(ARM_SECONDS));
            }
        } else if ui.button(format!("Pass all {} open", open.len())).clicked() {
            mode.armed = Some((target, now_s));
        }
    });
}

/// A progress bar for one scope: "47 / 76 done" with the failures in red.
fn progress_bar(ui: &mut egui::Ui, title: &str, p: Progress) {
    let total = p.total.max(1) as f32;
    let mut detail = format!("{} / {}", p.done(), p.total);
    if p.failed > 0 {
        // Short enough for the 250 px panel beside the title.
        detail.push_str(&format!(" · {} fail", p.failed));
    }
    widgets::progress_bar(
        ui,
        title,
        &detail,
        p.done() as f32 / total,
        p.failed as f32 / total,
    );
}

/// Where a click on `info` takes the drawing: its page and, for a device or
/// terminal, a symbol that draws it there.
pub(super) fn place_of(
    project: &Project,
    info: &TargetInfo,
    current: Option<PageId>,
) -> Option<Place> {
    let page = current
        .filter(|p| info.pages.contains(p))
        .or_else(|| info.pages.first().copied())?;
    let symbols = match info.target {
        Target::Device(d) => project.symbols_of_device(d),
        Target::Terminal(t) => project.symbols_of_terminal(t),
        Target::Wire(_) => Vec::new(),
    };
    let symbol = symbols.iter().find(|s| s.page == page).map(|s| s.id);
    Some(Place { page, symbol })
}

impl NovoApp {
    /// The part being checked (a tag or wire number), for the breadcrumb.
    pub(in crate::app) fn commissioning_target_label(&mut self) -> Option<String> {
        let project = self.backend.document()?.project();
        let mode = self.wb.modes.commissioning.as_mut()?;
        let target = mode.selected?;
        let index = mode.index(project);
        index
            .all()
            .iter()
            .find(|i| i.target == target)
            .map(|i| i.label.clone())
    }

    /// The Commissioning workspace is showing, so its panel stays beside the
    /// drawing at any window width: the walk-through needs it all the time.
    pub(super) fn commissioning_pins_panel(&self) -> bool {
        self.is_open() && self.workspace() == Workspace::Commissioning
    }

    /// Commissioning on a window the size of a tablet.
    pub(super) fn commissioning_tablet(&self) -> bool {
        self.commissioning_pins_panel()
            && self.window_width > 0.0
            && self.window_width < TABLET_MAX_WIDTH
    }

    /// The `view.commissioning` command opens the Commissioning workspace:
    /// the mode is on, its panel in the outline's place. Leaving it drops the
    /// in-memory store, which is safe because every change is flushed to the
    /// project in the frame it is made.
    pub(super) fn enter_commissioning(&mut self) {
        self.load_commissioning();
        self.outline_mode = OutlineMode::Commissioning;
        if !self.outline_pinned() {
            self.outline_open = true;
        }
    }

    /// The Commissioning workspace is left: the mode is off.
    pub(super) fn leave_commissioning(&mut self) {
        self.drop_commissioning_flags();
        self.wb.modes.commissioning = None;
        if self.outline_mode == OutlineMode::Commissioning {
            self.outline_mode = OutlineMode::Pages;
        }
    }

    /// Commissioning mode is showing, so the drawing is not edited: a change
    /// the canvas makes is taken back (see `after_canvas`).
    pub(super) fn commissioning_locks_edits(&self) -> bool {
        self.workspace() == Workspace::Commissioning
            || (self.wb.modes.commissioning.is_some()
                && self.outline_mode == OutlineMode::Commissioning)
    }

    /// Each frame in the Commissioning workspace: its store is loaded (a
    /// project opened or created meanwhile dropped it) and its panel is the
    /// outline's tab. Picking another outline tab leaves the workspace for
    /// the schematic, keeping that tab.
    pub(super) fn sync_commissioning_workspace(&mut self) {
        if self.workspace() != Workspace::Commissioning || !self.is_open() {
            return;
        }
        if self.outline_mode != OutlineMode::Commissioning {
            let chosen = self.outline_mode;
            self.switch_workspace(Workspace::Schematic);
            self.outline_mode = chosen;
            return;
        }
        self.load_commissioning();
    }

    /// Reads the project's commissioning data when the mode has none yet.
    pub(super) fn load_commissioning(&mut self) {
        if self.wb.modes.commissioning.is_some() || self.backend.document().is_none() {
            return;
        }
        let store = match self.backend.commissioning_json() {
            None => CommissioningStore::new(),
            Some(json) => match CommissioningStore::from_json(&json) {
                Ok(store) => store,
                Err(e) => {
                    self.job_doubtful(
                        job::LOAD,
                        "Commissioning data not read",
                        vec![
                            "Starting empty. The stored text is kept in the project.".into(),
                            e.to_string(),
                        ],
                    );
                    CommissioningStore::new()
                }
            },
        };
        let who = self.settings.commissioning_name.clone();
        self.wb.modes.commissioning = Some(CommissioningMode::new(store, who));
    }

    /// The project's progress as the mode counts it now: only what the
    /// machine's option choice includes.
    #[cfg(test)]
    pub(super) fn commissioning_progress(&mut self) -> Option<novo_commissioning::Progress> {
        self.load_commissioning();
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let (Some(mode), Some(doc)) = (
            self.wb.modes.commissioning.as_mut(),
            self.backend.document(),
        ) else {
            return None;
        };
        let project: &Project = choice.as_deref().unwrap_or(doc.project());
        mode.generation = generation;
        Some(mode.index(project).progress(&mode.store, Scope::Project))
    }

    /// The marks of the mode for `page`: an outline on each passed object,
    /// the error mark on each failed one.
    pub(super) fn commissioning_marks(&mut self, page: PageId) -> Vec<Mark> {
        if self.outline_mode != OutlineMode::Commissioning {
            return Vec::new();
        }
        self.sync_commissioning_flags();
        // What the machine's option choice leaves out is not walked.
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let (Some(mode), Some(doc)) = (
            self.wb.modes.commissioning.as_mut(),
            self.backend.document(),
        ) else {
            return Vec::new();
        };
        let project: &Project = choice.as_deref().unwrap_or(doc.project());
        mode.generation = generation;
        let mut marks = Vec::new();
        let index = mode.index(project);
        for info in index.on_page(page) {
            // Failed checks and open punch items draw as flag triangles below.
            let (kind, what) = match target_state(&mode.store, info.target) {
                CheckState::Passed => (MarkKind::Added, "✔ Passed"),
                _ => continue,
            };
            for id in shown_on(project, info.target.any_id(), page) {
                marks
                    .push(Mark::on(kind, item_id(id)).with_text(format!("{}: {what}", info.label)));
            }
        }
        // Open redlines show where the machine differs from the drawing.
        for redline in mode
            .store
            .redlines()
            .filter(|r| r.state == RedlineState::Open)
        {
            let Some(info) = index.on_page(page).find(|i| i.target == redline.target) else {
                continue;
            };
            for id in shown_on(project, info.target.any_id(), page) {
                marks.push(
                    Mark::on(MarkKind::Modified, item_id(id))
                        .with_text(format!("Redline: {}", redline.summary())),
                );
            }
        }
        // The triangles: punch items, failed checks and redlines, on the object they are about.
        for flag in &mode.panel_flags.flags {
            if flag.source != novo_flags::Source::Commissioning {
                continue;
            }
            let hover = std::iter::once(flag.title.clone())
                .chain(flag.detail.0.iter().cloned())
                .collect::<Vec<_>>()
                .join(": ");
            // Wires are drawn by the general flag marks (`flag_marks`); a second mark would stack.
            for target in flag
                .anchors
                .iter()
                .filter_map(cflags::anchor_target)
                .filter(|t| !matches!(t, Target::Wire(_)))
            {
                if !index.on_page(page).any(|i| i.target == target) {
                    continue;
                }
                for id in shown_on(project, target.any_id(), page) {
                    marks.push(
                        Mark::on(super::flags::mark_kind(flag), item_id(id))
                            .with_text(hover.clone())
                            .with_key(flag.id.0),
                    );
                }
            }
        }
        marks
    }

    /// The Commissioning tab of the outline. Returns whether it should close.
    pub(super) fn commissioning_outline(&mut self, ui: &mut egui::Ui) -> bool {
        self.load_commissioning();
        self.sync_commissioning_flags();
        let current = self.current_page;
        let mut go: Option<Place> = None;
        let mut export: Option<ReportFileFormat> = None;
        let mut field: Option<FieldAction> = None;
        let mut redline_action: Option<RedlineAction> = None;
        let mut test_action: Option<TestAction> = None;
        let tablet = self.commissioning_tablet();
        let photos_dir = self.field_photos_dir();
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        {
            let (Some(mode), Some(doc)) = (
                self.wb.modes.commissioning.as_mut(),
                self.backend.document(),
            ) else {
                ui.weak("Open a project to commission it");
                return false;
            };
            let project: &Project = choice.as_deref().unwrap_or(doc.project());
            mode.generation = generation;
            mode.large = self.settings.touch_layout() || tablet;
            mode.viewer.dir = photos_dir;
            touch_density(ui, mode.large);
            let mut tab = match mode.tab {
                Tab::Checks => 0,
                Tab::Punch => 1,
                Tab::Redlines => 2,
                Tab::Test => 3,
            };
            let mut large = mode.large;
            ui.horizontal(|ui| {
                let (changed, rects) = widgets::tabs_with_rects(
                    ui,
                    &mut tab,
                    &["Checks", "Punch", "Redlines", "Test"],
                );
                if changed {
                    mode.tab = [Tab::Checks, Tab::Punch, Tab::Redlines, Tab::Test][tab];
                }
                for (i, key, label) in [
                    (1, "commissioning.punch", "Punch tab"),
                    (2, "commissioning.redlines", "Redlines tab"),
                    (3, "commissioning.test", "Test tab"),
                ] {
                    note_rect_in(ui, key, label, rects[i], changed && tab == i);
                }
            });
            // The menu sits on its own row: beside the tabs it took their
            // room and cut the third one off in the narrow side panel.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (report, action) = header_menu(ui, mode, &mut large, tablet);
                    export = report;
                    field = action;
                });
            });
            if mode.who != self.settings.commissioning_name {
                self.settings.commissioning_name.clone_from(&mode.who);
            }
            if large != mode.large {
                mode.large = large;
                self.settings.set_touch_layout(large);
            }
            ui.add_space(space::M);
            // The Test tab counts its own wires in words; the bars count every
            // check of wires, terminals and devices, a second total beside it.
            let bars = mode.tab != Tab::Test;
            if bars {
                progress_bar(
                    ui,
                    "Project",
                    mode.index(project).progress(&mode.store, Scope::Project),
                );
            }
            // On a tablet the walk card needs the height: one bar is enough.
            let walking_on_tablet = tablet && mode.selected.is_some() && mode.tab == Tab::Checks;
            if let Some(page) = current
                && !walking_on_tablet
                && bars
            {
                ui.add_space(space::S);
                progress_bar(
                    ui,
                    "This page",
                    mode.index(project).progress(&mode.store, Scope::Page(page)),
                );
            }
            ui.add_space(space::M);
            match mode.tab {
                Tab::Checks => checks_tab(ui, mode, project, current, &mut go),
                Tab::Punch => punch_tab(ui, mode, project, current, &mut go),
                Tab::Redlines => {
                    redline_action = redlines_tab(ui, mode, project, current, &mut go);
                }
                Tab::Test => test_action = test_tab(ui, mode, project),
            }
            if mode.dirty {
                mode.dirty = false;
                let json = mode.store.to_json();
                self.backend.set_commissioning_json(&json);
            }
        }
        for a in super::cabinet::bar::take_noted(ui.ctx()) {
            self.anchor(a.id, a.rect, a.label);
            if a.clicked {
                self.learn_event(novo_learn::Event::Clicked(a.id.to_owned()));
            }
        }
        if let Some(mode) = self.wb.modes.commissioning.as_mut() {
            viewer::window(ui.ctx(), &mut mode.viewer);
        }
        self.open_clicked_commissioning_flag();
        if let Some(place) = go {
            self.jump(place, true);
        }
        self.apply_walk_requests();
        if let Some(id) = self
            .wb
            .modes
            .commissioning
            .as_mut()
            .and_then(|m| m.photo_for.take())
        {
            self.add_punch_photos(id);
        }
        if let Some(format) = export {
            self.export_commissioning_report(format);
        }
        if test_action == Some(TestAction::WritePdf) {
            self.export_test_sheet();
        }
        match redline_action {
            Some(RedlineAction::Apply) => self.apply_redlines(false),
            Some(RedlineAction::ApplyAndIssue) => self.apply_redlines(true),
            None => {}
        }
        match field {
            Some(FieldAction::Export) => self.export_field_results(),
            Some(FieldAction::Import) => self.import_field_results(),
            Some(FieldAction::PunchPdf) => self.export_punch_list_pdf(),
            None => {}
        }
        false
    }

    /// Writes the field results (checks and punch items) to a `.kcfield`
    /// file the person picks, to carry to another machine.
    pub(super) fn export_field_results(&mut self) {
        let Some(name) = self.project_name() else {
            return;
        };
        self.load_commissioning();
        let (Some(mode), Some(doc)) = (
            self.wb.modes.commissioning.as_ref(),
            self.backend.document(),
        ) else {
            return;
        };
        let mut package = FieldPackage::new(&name, &mode.who, &now(), &mode.store, doc.project());
        self.pack_field_photos(&mut package);
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Export field results")
            .set_file_name(format!("{name} field results.kcfield"))
            .add_filter("KoperCAD field results", &["kcfield"]);
        if let Some(dir) = projects_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        self.write_field_results(&package, &path);
    }

    /// Writes `package` to `path` and says so.
    pub(in crate::app) fn write_field_results(&mut self, package: &FieldPackage, path: &Path) {
        let json = package.to_json();
        let size = if json.len() >= 5_000_000 {
            format!(" ({} MB with photos)", json.len() / 1_000_000)
        } else {
            String::new()
        };
        match write_replacing(path, json.as_bytes()) {
            Ok(()) => {
                self.job_ok(job::FIELD_EXPORT);
                self.message_file(format!("Exported {}{size}", file_name(path)), path);
            }
            Err(e) => self.job_error(job::FIELD_EXPORT, "Field results not exported", &e, true),
        }
    }

    /// Merges a `.kcfield` file into this project's commissioning data.
    pub(super) fn import_field_results(&mut self) {
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Import field results")
            .add_filter("KoperCAD field results", &["kcfield"]);
        if let Some(dir) = projects_dir() {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.import_field_results_from(&path);
        }
    }

    pub(super) fn import_field_results_from(&mut self, path: &Path) {
        self.load_commissioning();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                self.job_error(
                    job::FIELD_IMPORT,
                    "Field results not read",
                    &format!("{}: {e}", path.display()),
                    true,
                );
                // The triangle carries the detail; the bar says it in words.
                self.message(Level::Info, "Field results not read");
                return;
            }
        };
        let package = match FieldPackage::from_json(&text) {
            Ok(package) => package,
            Err(e) => {
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let (title, sentence) = field_import_failure(&e, &name);
                self.job_error(
                    job::FIELD_IMPORT,
                    title,
                    &format!("{}: {e}", path.display()),
                    true,
                );
                self.message(Level::Info, sentence);
                return;
            }
        };
        let (Some(mode), Some(doc)) = (
            self.wb.modes.commissioning.as_mut(),
            self.backend.document(),
        ) else {
            return;
        };
        let report = package.merge_into(&mut mode.store, doc.project());
        if report.changed() {
            mode.dirty = true;
        }
        self.unpack_field_photos(&package);
        self.job_ok(job::FIELD_IMPORT);
        self.learn_file(
            crate::app::learn::files::FileWork::Read,
            "commissioning.field_import",
        );
        let other_project = report.mismatched_targets > 0
            && !package.project.trim().is_empty()
            && self
                .backend
                .document()
                .is_some_and(|d| d.project().info().name != package.project);
        let text = if other_project {
            // Said first: the status bar cuts a long line off at the end.
            format!(
                "This file is from the project {}. Imported: {}",
                package.project,
                report.summary()
            )
        } else if package.exported_by.trim().is_empty() {
            format!("Imported field results: {}", report.summary())
        } else {
            format!(
                "Imported field results from {}: {}",
                package.exported_by,
                report.summary()
            )
        };
        self.message(Level::Info, text);
    }

    /// Does what the walk asked of the drawing and the views: selects the
    /// wire it moved to, or shows a wire in 3D.
    fn apply_walk_requests(&mut self) {
        let Some(mode) = self.wb.modes.commissioning.as_mut() else {
            return;
        };
        let reveal = mode.reveal_wire.take();
        let show_3d = mode.show_3d.take();
        let failed = std::mem::take(&mut mode.failed_now);
        if failed {
            self.learn_signal("commissioning_failed");
        }
        if let Some((page, wire)) = reveal {
            self.wb.jump.item = Some((page, novo_core::AnyId::Wire(wire)));
        }
        if let Some(wire) = show_3d {
            self.show_wire_in_3d(wire);
        }
    }

    /// Opens the 3D view with `wire` selected. The commissioning data is
    /// kept in the project in the frame it changes, so leaving is safe.
    pub(super) fn show_wire_in_3d(&mut self, wire: WireId) {
        if let Some(mode) = self.wb.modes.commissioning.as_mut()
            && mode.dirty
        {
            mode.dirty = false;
            let json = mode.store.to_json();
            self.backend.set_commissioning_json(&json);
        }
        self.switch_workspace(Workspace::View3d);
        if self.workspace() == Workspace::View3d {
            self.view3d.view.state.selection =
                std::collections::BTreeSet::from([novo_view3d::ItemId::new(
                    novo_view3d::ItemKind::Wire,
                    wire.raw(),
                )]);
        }
    }

    /// A tap of Space in the Commissioning workspace: the big tick, or the
    /// start of the walk when nothing is selected yet. Returns whether it
    /// was taken (otherwise Space opens the command field as everywhere).
    pub(super) fn commissioning_space(&mut self) -> bool {
        if !self.commissioning_pins_panel() {
            return false;
        }
        self.load_commissioning();
        let current = self.current_page;
        let mut go = None;
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let finished = {
            let (Some(mode), Some(doc)) = (
                self.wb.modes.commissioning.as_mut(),
                self.backend.document(),
            ) else {
                return false;
            };
            mode.generation = generation;
            let finished = mode.tick(choice.as_deref().unwrap_or(doc.project()), current, &mut go);
            mode.finished = finished;
            finished
        };
        if let Some(place) = go {
            self.jump(place, true);
        }
        self.apply_walk_requests();
        if finished {
            self.message(Level::Info, "Everything in the walk is decided");
        }
        true
    }

    /// The rail's "Next open": the walk moves to the next wire, terminal or
    /// device with an open check, the way the panel's button does. It decides
    /// nothing (the big tick is Space). Returns whether there was one.
    pub(super) fn commissioning_next_open(&mut self) -> bool {
        if !self.commissioning_pins_panel() {
            return false;
        }
        self.load_commissioning();
        let current = self.current_page;
        let mut go = None;
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let found = {
            let (Some(mode), Some(doc)) = (
                self.wb.modes.commissioning.as_mut(),
                self.backend.document(),
            ) else {
                return false;
            };
            mode.generation = generation;
            let project = choice.as_deref().unwrap_or(doc.project());
            match mode.next(project, mode.selected, current) {
                Some(info) => {
                    mode.walk_to(project, &info, current, &mut go);
                    true
                }
                None => {
                    mode.selected = None;
                    false
                }
            }
        };
        if let Some(place) = go {
            self.jump(place, true);
        }
        self.apply_walk_requests();
        if !found {
            self.message(Level::Info, "Everything in the walk is decided");
        }
        found
    }

    /// The `export.punch_list` command: the open punch items as a PDF.
    pub(super) fn export_punch_list_pdf(&mut self) {
        let Some(name) = self.project_name() else {
            return;
        };
        self.load_commissioning();
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "punch list",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.job_error(
                job::PUNCH_PDF,
                "Punch list not exported",
                NO_DOCUMENTS,
                false,
            );
            return;
        };
        let Some(mode) = self.wb.modes.commissioning.as_ref() else {
            return;
        };
        let choice = self.machine_variant();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let project: &Project = choice.as_deref().unwrap_or(project);
        let input = novo_commissioning::to_report_input(
            project,
            &mode.store,
            novo_reports::commissioning::default_sign_offs(&mode.who),
        );
        let report = novo_reports::commissioning::punch_list_report(&input);
        let options = ReportPdfOptions {
            title: format!(
                "{}, punch list",
                self.machine_title().unwrap_or_else(|| name.clone())
            ),
            footer_right: now().chars().take(10).collect(),
            language: self.report_translator(),
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(&report, ReportFileFormat::Pdf, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(&path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.job_ok(job::PUNCH_PDF);
                self.message_file(format!("Exported {}", file_name(&path)), &path);
                self.wb.exports.last = Some(path);
            }
            Err(e) => self.job_error(job::PUNCH_PDF, "Punch list not exported", &e, true),
        }
    }

    /// The `export.commissioning` command: the report as a PDF.
    pub(super) fn export_commissioning_pdf(&mut self) {
        self.export_commissioning_report(ReportFileFormat::Pdf);
    }

    /// Writes the commissioning report next to the project file (see
    /// [`report_path`]) and says where it went. Returns the path.
    pub(super) fn export_commissioning_report(
        &mut self,
        format: ReportFileFormat,
    ) -> Option<PathBuf> {
        let name = self.project_name()?;
        if self.refuse_empty_report("commissioning report") {
            return None;
        }
        let ext = match format {
            ReportFileFormat::Pdf => "pdf",
            ReportFileFormat::Csv(_) => "csv",
            ReportFileFormat::Xlsx => "xlsx",
        };
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path(file.as_deref(), projects_dir().as_deref(), &name, ext) else {
            self.job_error(job::REPORT, "Report not exported", NO_DOCUMENTS, false);
            return None;
        };
        self.write_commissioning_report(format, &path)
    }

    /// Writes the commissioning report to `path`.
    pub(super) fn write_commissioning_report(
        &mut self,
        format: ReportFileFormat,
        path: &Path,
    ) -> Option<PathBuf> {
        let name = self.project_name()?;
        self.load_commissioning();
        let mode = self.wb.modes.commissioning.as_ref()?;
        let choice = self.machine_variant();
        let project: &Project = match choice.as_deref() {
            Some(p) => p,
            None => self.backend.document()?.project(),
        };
        let input = novo_commissioning::to_report_input(
            project,
            &mode.store,
            novo_reports::commissioning::default_sign_offs(&mode.who),
        );
        let report = novo_reports::commissioning::commissioning_report(&input);
        let options = ReportPdfOptions {
            title: format!(
                "{}, commissioning",
                self.machine_title().unwrap_or_else(|| name.clone())
            ),
            footer_right: now().chars().take(10).collect(),
            language: self.report_translator(),
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(&report, format, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.job_ok(job::REPORT);
                self.message_file(format!("Exported {}", file_name(path)), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_error(job::REPORT, "Report not exported", &e, true);
                None
            }
        }
    }
}

/// Where the commissioning report goes: `<project> commissioning.<ext>`
/// beside the project file, or in the Documents folder for a project with no
/// file yet. A PDF KoperCAD wrote is replaced; anything else that is already
/// there stays and the report takes the next free `<name> 2.<ext>`.
pub(super) fn report_path(
    file: Option<&Path>,
    dir: Option<&Path>,
    name: &str,
    ext: &str,
) -> Option<PathBuf> {
    report_path_for("commissioning", file, dir, name, ext)
}

/// [`report_path`] for a report called `kind` (`<project> <kind>.<ext>`).
pub(super) fn report_path_for(
    kind: &str,
    file: Option<&Path>,
    dir: Option<&Path>,
    name: &str,
    ext: &str,
) -> Option<PathBuf> {
    let base = match file {
        Some(file) => {
            let stem = file.file_stem()?.to_string_lossy().into_owned();
            file.with_file_name(format!("{stem} {kind}.{ext}"))
        }
        None => {
            let stem = Path::new(&super::project_file_name(name))
                .with_extension("")
                .to_string_lossy()
                .into_owned();
            dir?.join(format!("{stem} {kind}.{ext}"))
        }
    };
    if ext == "pdf" {
        return Some(replaceable_path(&base));
    }
    let stem = base.file_stem()?.to_string_lossy().into_owned();
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            base.clone()
        } else {
            base.with_file_name(format!("{stem} {n}.{ext}"))
        };
        if !candidate.exists() {
            return Some(candidate);
        }
        n += 1;
    }
}

/// The one menu in the panel header: who is deciding, the report, and the
/// Large switch. The button shows the name, so the person sees who the next
/// decision is recorded for without opening it. Returns the report to write.
fn header_menu(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    large: &mut bool,
    tablet: bool,
) -> (Option<ReportFileFormat>, Option<FieldAction>) {
    let mut export = None;
    let mut field = None;
    let name = if mode.who.trim().is_empty() {
        "Your name".to_owned()
    } else {
        format!("By {}", mode.who.trim())
    };
    // Stays open while the name is typed: a plain click in the box used to close it.
    let button = egui::containers::menu::MenuButton::new(format!("{name}  {}", icons::DOTS_THREE))
        .config(
            egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        );
    let (response, inner) = button.ui(ui, |ui| {
        ui.set_width(220.0);
        widgets::section_label(ui, "By");
        let who = ui.add(egui::TextEdit::singleline(&mut mode.who).desired_width(f32::INFINITY));
        note_ctx(
            ui.ctx(),
            "commissioning.who_name",
            "Name box in the By menu",
            &who,
        );
        ui.add_space(space::S);
        widgets::section_label(ui, "Report");
        for (label, format) in [
            ("Write PDF report", ReportFileFormat::Pdf),
            (
                "Write CSV report",
                ReportFileFormat::Csv(CsvOptions::default()),
            ),
        ] {
            let item = widgets::menu_item(ui, Some(icons::FILE_TEXT), label, None, true)
                .on_hover_text("Write the commissioning report next to the project file (Documents\\KoperCAD until the project is saved)");
            if matches!(format, ReportFileFormat::Pdf) {
                note_ctx(
                    ui.ctx(),
                    "commissioning.report",
                    "Write PDF report item",
                    &item,
                );
            }
            if item.clicked() {
                export = Some(format);
                ui.close();
            }
        }
        let punch = widgets::menu_item(
            ui,
            Some(icons::FILE_TEXT),
            "Write punch list PDF",
            None,
            true,
        )
        .on_hover_text("Only the open punch items, to carry round the cabinet");
        if punch.clicked() {
            field = Some(FieldAction::PunchPdf);
            ui.close();
        }
        ui.add_space(space::S);
        widgets::section_label(ui, "Field results");
        for (label, action, hint, id, name) in [
            (
                "Export field results",
                FieldAction::Export,
                "Save your ticks and punch items as a file to carry to the desk (no cloud)",
                "commissioning.field_export",
                "Export field results item",
            ),
            (
                "Import field results",
                FieldAction::Import,
                "Merge a field results file into this project; newer decisions win",
                "commissioning.field_import",
                "Import field results item",
            ),
        ] {
            let item = widgets::menu_item(ui, Some(icons::FILE_TEXT), label, None, true)
                .on_hover_text(hint);
            note_ctx(ui.ctx(), id, name, &item);
            if item.clicked() {
                field = Some(action);
                ui.close();
            }
        }
        ui.add_space(space::S);
        // The tablet layout always has them on.
        ui.add_enabled(!tablet, egui::Checkbox::new(large, "Large buttons"))
            .on_hover_text("Bigger targets everywhere; the same as View > Touch layout.");
    });
    // The button is the anchor open or shut, so the click that opens the menu is seen (the name box
    // inside has its own anchor). The PDF item stands in until the menu is open.
    note_ctx(ui.ctx(), "commissioning.who", "By menu", &response);
    if inner.is_none() {
        note_ctx(
            ui.ctx(),
            "commissioning.report",
            "Write PDF report item",
            &response,
        );
        note_ctx(
            ui.ctx(),
            "commissioning.field_export",
            "Export field results item",
            &response,
        );
        note_ctx(
            ui.ctx(),
            "commissioning.field_import",
            "Import field results item",
            &response,
        );
    }
    (export, field)
}

fn checks_tab(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
    current: Option<PageId>,
    go: &mut Option<Place>,
) {
    if let Some((target, _)) = mode.fail_pending
        && Some(target) != mode.selected
    {
        // The walk moved on before the reason was given.
        mode.fail_pending = None;
        mode.note.clear();
    }
    let index = mode.index(project);
    let all = index.all();
    let pages = project.pages_in_order();
    let plan = mode.plan(project);
    let next = mode.next(project, mode.selected, current);
    ui.horizontal_wrapped(|ui| {
        let next_open_button = widgets::primary_button(ui, "Next open")
            .on_hover_text("Go to the next wire, terminal or device with an open check");
        note_ctx(
            ui.ctx(),
            "commissioning.next_open",
            "Next open button",
            &next_open_button,
        );
        if next_open_button.clicked() {
            match &next {
                Some(info) => mode.walk_to(project, info, current, go),
                None => mode.selected = None,
            }
        }
        let mut wires_only = mode.scope == WalkScope::Wires;
        if ui
            .checkbox(&mut wires_only, "Wires only")
            .on_hover_text("Walk the wires one by one; leave terminals and devices for later")
            .changed()
        {
            mode.scope = if wires_only {
                WalkScope::Wires
            } else {
                WalkScope::All
            };
        }
        let mut by_place = mode.order == WalkOrder::Place;
        if ui
            .checkbox(&mut by_place, "By place")
            .on_hover_text("Walk the wires by the device or strip they start on, the way the hand moves at the cabinet")
            .changed()
        {
            mode.order = if by_place {
                WalkOrder::Place
            } else {
                WalkOrder::Number
            };
        }
        if next.is_none() || mode.finished {
            let wires_done = mode.scope == WalkScope::Wires
                && next_open(project, &mode.store, None, None, WalkScope::All).is_some();
            ui.weak(if wires_done {
                "Wires done. Untick Wires only for terminals and devices"
            } else if all.is_empty() {
                "Nothing to check yet: draw wires, devices or terminals first"
            } else {
                "Everything is decided. Check the Punch list"
            });
        }
    });
    let p = Palette::of(ui);

    if let Some(info) = all.iter().find(|i| Some(i.target) == mode.selected) {
        ui.separator();
        let step = match info.target {
            Target::Wire(w) => plan.step(w),
            _ => None,
        };
        // The card keeps to part of the panel and scrolls inside itself, so
        // the list below always has room (on a tablet it filled the column).
        let card_height = (ui.available_height() - 70.0).max(200.0);
        // The note box and its hint open above the check rows and push them out of the card.
        let reveal_fail = mode.focus_note;
        egui::ScrollArea::vertical()
            .id_salt("walk_card")
            .max_height(card_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                walk_card(ui, mode, project, info, step);
                walk_buttons(ui, mode, project, info, current, go);
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut mode.value)
                            .hint_text("Value")
                            .desired_width(80.0),
                    );
                    let note = ui.add(
                        egui::TextEdit::singleline(&mut mode.note)
                            .hint_text("Note")
                            .desired_width(f32::INFINITY),
                    );
                    if std::mem::take(&mut mode.focus_note) {
                        note.request_focus();
                        // Cursor after the prefilled ends, ready to type the reason.
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), note.id) {
                            let end = egui::text::CCursor::new(mode.note.chars().count());
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(end)));
                            state.store(ui.ctx(), note.id);
                        }
                    }
                    if note.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && let Some((target, check)) = mode.fail_pending
                    {
                        mode.fail_pending = None;
                        mode.decide(target, check, CheckState::Failed);
                    }
                });
                if let Some((_, check)) = mode.fail_pending {
                    ui.weak(format!(
                        "Type why {} failed, then Enter or Fail again",
                        check.label().to_lowercase()
                    ));
                }
                let fail_hint = match step {
                    Some(s) if !s.from.is_empty() || !s.to.is_empty() => {
                        format!("{} to {}", s.from, s.to)
                    }
                    _ => info.label.clone(),
                };
                walk_keys(ui.ctx(), mode, project, info, &fail_hint, current, go);
                let first_check = info.target.checks().first().copied();
                for &check in info.target.checks() {
                    let first = Some(check) == first_check;
                    let state = mode.store.state(info.target, check);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        if state == CheckState::Failed
                            && mode.panel_flags.slot(ui, &check_anchor(info.target, check))
                        {
                        } else {
                            let (icon, color) = state_icon(p, state);
                            ui.label(egui::RichText::new(icon).color(color));
                        }
                        ui.label(check.label());
                        let pass = ui.button("Pass");
                        let fail = ui.button("Fail");
                        if reveal_fail && mode.fail_pending.is_some_and(|(_, c)| c == check) {
                            fail.scroll_to_me(None);
                        }
                        if first {
                            note_ctx(ui.ctx(), "commissioning.pass", "Pass button", &pass);
                            note_ctx(ui.ctx(), "commissioning.fail", "Fail button", &fail);
                        }
                        if pass.clicked() {
                            mode.decide(info.target, check, CheckState::Passed);
                        }
                        if fail.clicked() {
                            mode.fail(info.target, check, &fail_hint);
                        }
                        if ui.button("N/A").clicked() {
                            mode.decide(info.target, check, CheckState::NotApplicable);
                        }
                        if state != CheckState::Pending {
                            let reset = ui.button("Reset");
                            note_ctx(ui.ctx(), "commissioning.reset", "Reset button", &reset);
                            if reset.clicked() {
                                mode.store.clear_check(info.target, check);
                                mode.dirty = true;
                            }
                        }
                    });
                    // A failure raises a punch item by itself; say so and link to it.
                    if state == CheckState::Failed {
                        let item = mode
                            .store
                            .punch_items()
                            .find(|p| {
                                p.target == Some(info.target)
                                    && p.check == Some(check)
                                    && !p.state.is_closed()
                            })
                            .map(|p| (p.title.clone(), severity_label(p.severity)));
                        if let Some((title, severity)) = item {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(format!("Punch item raised: {title} ({severity})"));
                                if ui.small_button("Open punch list").clicked() {
                                    mode.tab = Tab::Punch;
                                }
                            });
                        }
                    }
                    if let Some(r) = mode.store.record(info.target, check) {
                        let detail = [r.value.as_str(), r.note.as_str()]
                            .iter()
                            .filter(|t| !t.is_empty())
                            .copied()
                            .collect::<Vec<_>>()
                            .join(" · ");
                        // Without a name the time and what was measured still belong to the tick.
                        let by = if r.by.is_empty() {
                            "No name"
                        } else {
                            r.by.as_str()
                        };
                        ui.weak(format!("{by}, {} {detail}", shown_time(&r.at)));
                    }
                }
                pass_all_open(ui, mode, info.target);
            });
        ui.separator();
    }

    if current != mode.unfolded_for {
        mode.unfolded_for = current;
        mode.open_pages.extend(current);
    }
    let revision = mode.cache_revision(project);
    // Only the rows in view are laid out: a page of thousands of targets
    // took tens of milliseconds a frame when every row was.
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show_viewport(ui, |ui, viewport| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let gap = ui.spacing().item_spacing.y;
            let margin = 200.0;
            let in_view = |y: f32, h: f32| {
                y + h >= viewport.top() - margin && y <= viewport.bottom() + margin
            };
            // Height of the lines skipped since the last one drawn.
            let mut y = 0.0_f32;
            let mut skipped = 0.0_f32;
            for page in &pages {
                if index.on_page(page.id).next().is_none() {
                    continue;
                }
                let open = mode.open_pages.contains(&page.id);
                let head_h = mode.line_heights[0];
                if in_view(y, head_h) {
                    flush_skipped(ui, &mut skipped, gap);
                    let top = ui.cursor().top();
                    let done = index.progress(&mode.store, Scope::Page(page.id));
                    let name = if page.title.is_empty() {
                        page.name.clone()
                    } else {
                        format!("{} · {}", page.name, page.title)
                    };
                    let head = widgets::row(ui, false, |ui| {
                        ui.label(
                            egui::RichText::new(if open {
                                icons::CARET_DOWN
                            } else {
                                icons::CARET_RIGHT
                            })
                            .color(p.text_tertiary),
                        );
                        // The count takes its room first; a long page name is
                        // cut short instead of running under it.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let color = if done.failed > 0 {
                                p.error
                            } else {
                                p.text_secondary
                            };
                            ui.label(
                                egui::RichText::new(format!("{}/{}", done.done(), done.total))
                                    .monospace()
                                    .color(color),
                            );
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    widgets::section_label(ui, &name);
                                },
                            );
                        });
                    });
                    mode.line_heights[0] = (ui.cursor().top() - top - gap).max(1.0);
                    if head.clicked() {
                        if open {
                            mode.open_pages.remove(&page.id);
                        } else {
                            mode.open_pages.insert(page.id);
                        }
                    }
                } else {
                    skipped += head_h + gap;
                }
                y += mode.line_heights[0] + gap;
                if !open {
                    continue;
                }
                let rows = mode.sorted_page(revision, &index, &plan, page.id);
                let mut group = None;
                for (kind, info) in rows.iter() {
                    if group != Some(*kind) {
                        group = Some(*kind);
                        let h = mode.line_heights[1];
                        if in_view(y, h) {
                            flush_skipped(ui, &mut skipped, gap);
                            let top = ui.cursor().top();
                            ui.horizontal(|ui| {
                                ui.add_space(space::XL);
                                ui.label(
                                    egui::RichText::new(kind.heading())
                                        .small()
                                        .color(p.text_tertiary),
                                );
                            });
                            mode.line_heights[1] = (ui.cursor().top() - top - gap).max(1.0);
                        } else {
                            skipped += h + gap;
                        }
                        y += mode.line_heights[1] + gap;
                    }
                    let step = match info.target {
                        Target::Wire(w) => plan.step(w),
                        _ => None,
                    };
                    let height = ui.spacing().interact_size.y + 2.0;
                    // On a tablet a wire row has a second line with its ends and
                    // is tall enough for a finger; at the desk it stays one
                    // line so the list shows as many wires as it can.
                    let two_lines = step.is_some() && mode.large;
                    let height = if two_lines { height + 24.0 } else { height };
                    if !in_view(y, height) {
                        skipped += height + gap;
                        y += height + gap;
                        continue;
                    }
                    flush_skipped(ui, &mut skipped, gap);
                    y += height + gap;
                    let state = target_state(&mode.store, info.target);
                    let decided = info
                        .target
                        .checks()
                        .iter()
                        .filter(|&&c| mode.store.state(info.target, c) != CheckState::Pending)
                        .count();
                    let row = widgets::row_of_height(
                        ui,
                        mode.selected == Some(info.target),
                        height,
                        |ui| {
                            ui.add_space(space::XL);
                            let first_failed =
                                info.target.checks().iter().find(|&&c| {
                                    mode.store.state(info.target, c) == CheckState::Failed
                                });
                            let drawn = state == CheckState::Failed
                                && first_failed.is_some_and(|&c| {
                                    mode.panel_flags.slot(ui, &check_anchor(info.target, c))
                                });
                            if !drawn {
                                let (icon, color) = state_icon(p, state);
                                ui.label(egui::RichText::new(icon).color(color));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{decided}/{}",
                                            info.target.checks().len()
                                        ))
                                        .monospace()
                                        .color(p.text_tertiary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| match step {
                                            Some(step) => wire_row_text(ui, p, step, two_lines),
                                            None => {
                                                ui.add(egui::Label::new(&info.label).truncate());
                                            }
                                        },
                                    );
                                },
                            );
                        },
                    );
                    if row.clicked() {
                        mode.walk_to(project, info, current, go);
                    }
                }
            }
            flush_skipped(ui, &mut skipped, gap);
        });
}

/// Fills the space of the lines the list did not draw.
fn flush_skipped(ui: &mut egui::Ui, skipped: &mut f32, gap: f32) {
    if *skipped > 0.0 {
        ui.add_space((*skipped - gap).max(0.0));
        *skipped = 0.0;
    }
}

/// The text of a wire's row: the number and what the wire is, and under it
/// where it goes.
fn wire_row_text(ui: &mut egui::Ui, p: &Palette, step: &WireStep, two_lines: bool) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            let number = if step.number.is_empty() {
                "no number"
            } else {
                &step.number
            };
            ui.add(egui::Label::new(egui::RichText::new(number).strong()).truncate());
            ui.label(
                egui::RichText::new(step.kind.short())
                    .small()
                    .color(p.text_tertiary),
            );
        });
        if !two_lines {
            return;
        }
        let ends = if step.from.is_empty() && step.to.is_empty() {
            "open ends".to_owned()
        } else {
            format!("{}  \u{2192}  {}", step.from, step.to)
        };
        ui.add(
            egui::Label::new(egui::RichText::new(ends).small().color(p.text_secondary)).truncate(),
        );
    });
}

/// The big card of the walk: what the selected target is and where it goes,
/// and the tick. A wire shows its number, what it is (wire or cable core),
/// both ends, the ferrule text, length, size and colour; a terminal or
/// device shows its tag. Space does the same as the big button.
fn walk_card(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
    info: &TargetInfo,
    step: Option<&WireStep>,
) {
    let p = Palette::of(ui);
    let order = mode.walk_order(project);
    if let Some(at) = order.iter().position(|i| i.target == info.target) {
        ui.label(
            egui::RichText::new(format!("{} of {} in walking order", at + 1, order.len()))
                .small()
                .color(p.text_tertiary),
        );
    }
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(if let Some(s) = step.filter(|s| !s.number.is_empty()) {
                s.number.clone()
            } else {
                info.label.clone()
            })
            .size(26.0)
            .strong()
            .color(p.text_strong),
        );
        if let Some(step) = step {
            let (text, color) = match &step.kind {
                WireKind::Plain => ("wire".to_owned(), p.text_secondary),
                WireKind::Core { .. } => (step.kind.short(), p.accent_hover),
            };
            ui.label(egui::RichText::new(text).color(color));
        } else {
            ui.label(egui::RichText::new(target_group_name(info.target)).color(p.text_secondary));
        }
    });
    if let Some(step) = step {
        let end =
            |ui: &mut egui::Ui, caption: &str, designation: &str, ferrule: &Option<String>| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(caption).small().color(p.text_tertiary));
                    let text = if designation.is_empty() {
                        "open end"
                    } else {
                        designation
                    };
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .size(17.0)
                                .monospace()
                                .color(p.text_primary),
                        )
                        .truncate(),
                    );
                    let (text, color) = match ferrule {
                        Some(f) => (format!("ferrule {f}"), p.text_secondary),
                        None => ("ferrule: not set".to_owned(), p.text_tertiary),
                    };
                    ui.label(egui::RichText::new(text).small().color(color));
                });
            };
        end(ui, "FROM", &step.from, &step.ferrule_from);
        end(ui, "TO  ", &step.to, &step.ferrule_to);
        let mut facts = Vec::new();
        if let Some(mm) = step.cut_mm {
            let tilde = if step.cut_estimated { "~" } else { "" };
            facts.push(format!("cut length {tilde}{mm:.0} mm"));
        }
        if let Some(s) = step.cross_section_mm2 {
            facts.push(format!("{s} mm\u{b2}"));
        }
        if !step.colour.is_empty() {
            facts.push(step.colour.clone());
        }
        if !facts.is_empty() {
            ui.label(egui::RichText::new(facts.join("  ·  ")).color(p.text_secondary));
        }
        let hint = step.same_number_hint();
        if !hint.is_empty() {
            super::window_help::mark(ui, &hint);
        }
    } else {
        let pages = info
            .pages
            .iter()
            .filter_map(|&pg| project.page(pg).map(|pg| pg.name.clone()))
            .collect::<Vec<_>>()
            .join(", ");
        if !pages.is_empty() {
            ui.label(egui::RichText::new(format!("Page {pages}")).color(p.text_secondary));
        }
    }
}

/// The big tick and the walk's Back, Skip and 3D. Compact unless Large buttons is on, so Pass
/// and Fail of each check below stay in view on a low screen.
fn walk_buttons(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
    info: &TargetInfo,
    current: Option<PageId>,
    go: &mut Option<Place>,
) {
    let p = Palette::of(ui);
    let (tick_height, step_height) = if mode.large {
        (52.0, 40.0)
    } else {
        (36.0, 24.0)
    };
    let open = info
        .target
        .checks()
        .iter()
        .filter(|&&c| mode.store.state(info.target, c) == CheckState::Pending)
        .count();
    ui.add_space(space::S);
    let label = if open == 0 {
        "All decided".to_owned()
    } else {
        let names: Vec<&str> = info
            .target
            .checks()
            .iter()
            .filter(|&&c| mode.store.state(info.target, c) == CheckState::Pending)
            .map(|c| c.label())
            .collect();
        format!("Pass {} (Space)", names.join(" + ").to_lowercase())
    };
    let tick = ui.add_enabled(
        open > 0,
        egui::Button::new(
            egui::RichText::new(label)
                .size(18.0)
                .strong()
                .color(p.on_accent),
        )
        .fill(p.accent)
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(ui.available_width(), tick_height)),
    );
    let vouch = info
        .target
        .checks()
        .iter()
        .filter(|&&c| mode.store.state(info.target, c) == CheckState::Pending)
        .map(|c| c.label())
        .collect::<Vec<_>>()
        .join(" and ");
    if tick
        .on_hover_text(format!(
            "Records {vouch} as passed by {} and goes to the next one\nF fail, N not applicable, Backspace back",
            if mode.who.trim().is_empty() {
                "you"
            } else {
                mode.who.trim()
            }
        ))
        .clicked()
    {
        let finished = mode.tick(project, current, go);
        mode.finished = finished;
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !mode.walked.is_empty(),
                egui::Button::new("Back").min_size(egui::vec2(0.0, step_height)),
            )
            .on_hover_text("Take back the last pass")
            .clicked()
        {
            mode.back(project, current, go);
        }
        if ui
            .add(egui::Button::new("Skip").min_size(egui::vec2(0.0, step_height)))
            .on_hover_text("Go to the next one without deciding this one")
            .clicked()
            && let Some(next) = mode.next(project, mode.selected, current)
        {
            mode.walk_to(project, &next, current, go);
        }
        if let Target::Wire(w) = info.target
            && ui
                .add(
                    egui::Button::new(format!("{} 3D", icons::canvas::VIEW_3D))
                        .min_size(egui::vec2(0.0, step_height)),
                )
                .on_hover_text("Show this wire in the 3D view")
                .clicked()
        {
            mode.show_3d = Some(w);
        }
    });
}

/// F fails, N marks not applicable (the first open check of the target in
/// the card) and Backspace takes back the last pass. Only while no text
/// field has the keyboard.
fn walk_keys(
    ctx: &egui::Context,
    mode: &mut CommissioningMode,
    project: &Project,
    info: &TargetInfo,
    fail_hint: &str,
    current: Option<PageId>,
    go: &mut Option<Place>,
) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    let open = info
        .target
        .checks()
        .iter()
        .copied()
        .find(|&c| mode.store.state(info.target, c) == CheckState::Pending);
    let (fail, na, back) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::F),
            i.consume_key(egui::Modifiers::NONE, egui::Key::N),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
        )
    });
    if let Some(check) = open {
        if fail {
            mode.fail(info.target, check, fail_hint);
        } else if na {
            mode.decide(info.target, check, CheckState::NotApplicable);
        }
    }
    if back {
        mode.back(project, current, go);
    }
}

/// The sub-heading a target sits under in the checks list, so a bare wire
/// number reads as a wire, and a core of a cable is not mistaken for a
/// repeat of the wire with the same number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Wires,
    CableCores,
    Terminals,
    Devices,
}

impl Group {
    fn heading(self) -> &'static str {
        match self {
            Group::Wires => "Wires",
            Group::CableCores => "Cable cores",
            Group::Terminals => "Terminals",
            Group::Devices => "Devices",
        }
    }
}

fn target_group(target: Target, plan: &WirePlan) -> Group {
    match target {
        Target::Wire(w) => match plan.step(w).map(|s| &s.kind) {
            Some(WireKind::Core { .. }) => Group::CableCores,
            _ => Group::Wires,
        },
        Target::Terminal(_) => Group::Terminals,
        Target::Device(_) => Group::Devices,
    }
}

fn target_group_name(target: Target) -> &'static str {
    match target {
        Target::Wire(_) => "wire",
        Target::Terminal(_) => "terminal",
        Target::Device(_) => "device",
    }
}

fn severity_label(s: Severity) -> &'static str {
    match s {
        Severity::Minor => "Minor",
        Severity::Major => "Major",
        Severity::Blocking => "Blocking",
    }
}

fn punch_tab(
    ui: &mut egui::Ui,
    mode: &mut CommissioningMode,
    project: &Project,
    current: Option<PageId>,
    go: &mut Option<Place>,
) {
    ui.horizontal(|ui| {
        let title = ui.add(
            egui::TextEdit::singleline(&mut mode.punch_title)
                .hint_text("New punch item")
                .desired_width(f32::INFINITY),
        );
        note_ctx(
            ui.ctx(),
            "commissioning.punch_title",
            "New punch item box",
            &title,
        );
    });
    ui.horizontal_wrapped(|ui| {
        let severities =
            [Severity::Minor, Severity::Major, Severity::Blocking].map(|s| (s, severity_label(s)));
        novo_theme::kit::dropdown_of_sized(
            ui,
            "punch_severity",
            &mut mode.punch_severity,
            &severities,
            110.0,
        );
        let can_add = !mode.punch_title.trim().is_empty();
        let add = ui.add_enabled(can_add, egui::Button::new("Add"));
        note_ctx(ui.ctx(), "commissioning.punch_add", "Add button", &add);
        if add.clicked() {
            mode.store.add_punch(PunchItem {
                id: 0,
                title: std::mem::take(&mut mode.punch_title).trim().to_owned(),
                note: String::new(),
                severity: mode.punch_severity,
                state: PunchState::Open,
                target: mode.selected,
                check: None,
                raised_by: mode.who.clone(),
                raised_at: now(),
                closed_by: None,
                closed_at: None,
                photos: Vec::new(),
                signature: None,
            });
            mode.dirty = true;
        }
        ui.checkbox(&mut mode.show_closed, "Show closed");
    });
    let index = mode.index(project);
    let all = index.all();
    let items: Vec<PunchItem> = mode
        .store
        .punch_items()
        .filter(|p| mode.show_closed || !p.state.is_closed())
        .cloned()
        .collect();
    if items.is_empty() {
        ui.weak("No open punch items");
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let p = Palette::of(ui);
            for item in &items {
                let info = item.target.and_then(|t| all.iter().find(|i| i.target == t));
                let anchor = item_anchor(item.id);
                let row = widgets::row(ui, false, |ui| {
                    // Blocking is red and Major yellow; a Minor item has no triangle.
                    if !mode.panel_flags.slot(ui, &anchor) {
                        ui.label(egui::RichText::new(icons::CIRCLE).color(p.text_tertiary));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:?}", item.state))
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let label = info.map_or(String::new(), |i| format!(" · {}", i.label));
                            ui.add(
                                egui::Label::new(format!(
                                    "{} · {}{label}",
                                    severity_label(item.severity),
                                    item.title
                                ))
                                .truncate(),
                            )
                        });
                    });
                })
                .on_hover_text(severity_label(item.severity));
                if row.clicked()
                    && let Some(info) = info
                {
                    mode.selected = Some(info.target);
                    *go = place_of(project, info, current);
                }
                // What the person typed: engineering reads it here. The row above cuts a long
                // title off, so it is written out with the text.
                if !item.note.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(&item.title).weak()).wrap());
                    ui.add(egui::Label::new(&item.note).wrap());
                }
                ui.horizontal_wrapped(|ui| {
                    let moves: &[(&str, PunchState)] = match item.state {
                        PunchState::Open => &[("Fixed", PunchState::Fixed)],
                        PunchState::Fixed => &[
                            ("Verified", PunchState::Verified),
                            ("Reopen", PunchState::Open),
                        ],
                        PunchState::Verified | PunchState::WontFix => {
                            &[("Reopen", PunchState::Open)]
                        }
                    };
                    for &(label, state) in moves {
                        let button = ui.button(label);
                        if label == "Fixed" || label == "Verified" {
                            note_ctx(
                                ui.ctx(),
                                "commissioning.resolve",
                                "Fixed or Verified button",
                                &button,
                            );
                        }
                        if button.clicked() && state == PunchState::Verified {
                            // Verifying is signed: the pad opens under the item.
                            mode.signing = Some(SignDraft::new(item.id, &mode.who));
                        } else if button.clicked()
                            && mode
                                .store
                                .set_punch_state(item.id, state, &mode.who, &now())
                                .is_ok()
                        {
                            mode.dirty = true;
                        }
                    }
                    if !item.state.is_closed()
                        && item.state != PunchState::Fixed
                        && ui.button("Won't fix").clicked()
                        && mode
                            .store
                            .set_punch_state(item.id, PunchState::WontFix, &mode.who, &now())
                            .is_ok()
                    {
                        mode.dirty = true;
                    }
                    let photo = ui.button("Add photo").on_hover_text(
                        "Attach pictures of the issue; they travel in the field results file",
                    );
                    note_ctx(ui.ctx(), "commissioning.photo", "Add photo button", &photo);
                    if photo.clicked() {
                        mode.photo_for = Some(item.id);
                    }
                });
                if mode.signing.as_ref().is_some_and(|d| d.item == item.id) {
                    signing_area(ui, mode, item.id);
                }
                if let Some(sig) = &item.signature {
                    ui.weak(format!("Signed by {} · {}", sig.name, shown_time(&sig.at)));
                    signature::preview(ui, sig);
                }
                if !item.photos.is_empty() {
                    viewer::strip(ui, &mut mode.viewer, &item.photos);
                }
                ui.add_space(space::S);
            }
        });
}

/// The pad, the name and the buttons that finish or drop a sign-off.
fn signing_area(ui: &mut egui::Ui, mode: &mut CommissioningMode, id: u64) {
    let Some(draft) = mode.signing.as_mut() else {
        return;
    };
    let name = ui.add(
        egui::TextEdit::singleline(&mut draft.name)
            .hint_text("Name of the person verifying")
            .desired_width(f32::INFINITY),
    );
    note_ctx(
        ui.ctx(),
        "commissioning.sign_name",
        "Name of the person verifying",
        &name,
    );
    signature::pad(ui, draft);
    let (mut sign, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        let can = !draft.name.trim().is_empty();
        let button = ui.add_enabled(can, egui::Button::new("Sign and verify"));
        note_ctx(
            ui.ctx(),
            "commissioning.sign",
            "Sign and verify button",
            &button,
        );
        sign = button.clicked();
        if ui
            .add_enabled(!draft.is_blank(), egui::Button::new("Clear"))
            .clicked()
        {
            draft.clear();
        }
        cancel = ui.button("Cancel").clicked();
    });
    if sign {
        let signed = Signature::from_strokes(&draft.name, &now(), draft.strokes());
        if mode.store.sign_off(id, signed).is_ok() {
            mode.dirty = true;
        }
        mode.signing = None;
    } else if cancel {
        mode.signing = None;
    }
}

/// What a field results file that did not import says, in words: the job's
/// title and the sentence for the status bar. A file from a newer version
/// is not called "not a field results file".
fn field_import_failure(e: &novo_commissioning::FieldError, name: &str) -> (&'static str, String) {
    use novo_commissioning::FieldError;
    match e {
        FieldError::NotAFieldFile => (
            "Not a field results file",
            format!("Not a field results file: {name}"),
        ),
        FieldError::TooNew(v) => (
            "Field results file is from a newer KoperCAD",
            format!("{name} is from a newer KoperCAD (version {v}). Update KoperCAD to import it."),
        ),
        FieldError::Unreadable(_) => (
            "Field results file is damaged",
            format!("{name} is damaged and was not imported."),
        ),
    }
}

#[cfg(test)]
mod field_import_failure_tests {
    use super::*;
    use novo_commissioning::FieldError;

    #[test]
    fn each_failure_says_what_is_wrong() {
        let (t, s) = field_import_failure(&FieldError::TooNew(99), "a.kcfield");
        assert!(t.contains("newer") && s.contains("version 99") && s.contains("Update"));
        let (_, s) = field_import_failure(&FieldError::Unreadable("x".into()), "a.kcfield");
        assert!(s.contains("damaged"));
        let (_, s) = field_import_failure(&FieldError::NotAFieldFile, "a.kcfield");
        assert!(s.starts_with("Not a field results file"));
    }
}

#[cfg(test)]
mod tests {
    mod cabinet;
    mod flags;
    mod general;
    mod photos;
    mod signature;
    mod viewer;
    mod walk;
}

/// The file's own name, for a message: the folder is a button away, and the full path carries
/// the account name.
pub(super) fn file_name(path: &std::path::Path) -> std::borrow::Cow<'_, str> {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
}
