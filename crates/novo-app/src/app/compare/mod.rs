//! The Compare window (DESIGN §7, "any two revisions can be picked"): what
//! changed between two states of the project, each a revision or now, as a
//! list grouped by kind of object with old and new values, and ("Show drawing") the two drawings
//! laid over each other or one side with its changes outlined. Read only; the comparison is
//! `novo_revisions::compare`, the overlay `novo_canvas::model::overlay`.

mod clouds;
mod print;

use eframe::egui;
use novo_canvas::marks::{Mark, MarkKind};
use novo_canvas::model::{OverlayColors, OverlayCount, item_id, overlay};
use novo_canvas::style::Color;
use novo_core::{AnyId, PageId, Project, RevisionId};
use novo_revisions::{
    ChangeKind, ChangeRow, Comparison, FieldChange, Group, RestoreScope, SheetChange, Side,
    group_of,
};
use novo_symbols::Library;

use super::changes::shown_on;
use super::page_picture::{PagePicture, scene_of};

use super::{Level, NovoApp};

/// The Compare window while it is open.
pub(crate) struct CompareWindow {
    from: Side,
    to: Side,
    /// The comparison for `(from, to)` at project revision `.0`, or why
    /// there is none.
    pub(super) shown: Option<(u64, Side, Side, Result<Comparison, String>)>,
    filter: String,
    /// Only this kind of object, or every kind.
    only: Option<Group>,
    /// Another copy of the project, picked from a file: its name and state.
    other: Option<(String, Project)>,
    /// The read-only drawing of one side, while "Show drawing" is on.
    drawing: Option<DrawView>,
}

impl CompareWindow {
    /// Turns the drawing pane on, showing the To side.
    #[cfg(test)]
    pub(super) fn show_drawing(&mut self) {
        self.drawing = Some(DrawView::new(Look::To));
    }

    /// Turns the drawing pane on with the two sides laid over each other.
    #[cfg(test)]
    pub(super) fn show_overlay(&mut self) {
        self.drawing = Some(DrawView::new(Look::Both));
    }

    /// How many objects the overlay shows in each state.
    #[cfg(test)]
    pub(super) fn overlay_count(&self) -> Option<OverlayCount> {
        self.drawing.as_ref().map(|d| d.count)
    }

    /// The marks on the drawing pane now (None while it is off).
    #[cfg(test)]
    pub(super) fn drawing_marks(&self) -> Option<&[Mark]> {
        self.drawing
            .as_ref()
            .map(|d| d.picture.canvas.marks.list.as_slice())
    }
}

/// How the drawing pane shows the two states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// The From side, with what was removed or changed outlined.
    From,
    /// The two laid over each other: what both have pale, the rest in the colour of its side.
    Both,
    /// The To side, with what was added or changed outlined.
    To,
}

const LOOKS: [Look; 3] = [Look::From, Look::Both, Look::To];

/// One side's project, kept while neither the side nor the project changes; `None` inside when
/// the revision has no stored drawing.
type State = Option<(u64, Side, Option<Project>)>;

/// A page of the compared states, drawn read only.
struct DrawView {
    look: Look,
    from: State,
    to: State,
    page: Option<PageId>,
    /// What is on the picture now.
    drawn: Option<(u64, Side, Side, Look, PageId)>,
    /// How many objects the overlay shows as removed and as added.
    count: OverlayCount,
    picture: PagePicture,
}

impl DrawView {
    fn new(look: Look) -> Self {
        DrawView {
            look,
            from: None,
            to: None,
            page: None,
            drawn: None,
            count: OverlayCount::default(),
            picture: PagePicture::new(),
        }
    }
}

/// Reads a side again when it or the project changed.
fn refresh(
    state: &mut State,
    project: &Project,
    side: Side,
    other: Option<&Project>,
    snapshot: impl FnOnce(RevisionId) -> Option<Project>,
) {
    let key = (project.revision(), side);
    if state.as_ref().is_none_or(|(r, s, _)| (*r, *s) != key) {
        let read = match side {
            Side::Now => Some(project.clone()),
            Side::Revision(id) => snapshot(id),
            Side::File => other.cloned(),
        };
        *state = Some((key.0, key.1, read));
    }
}

fn project_of(state: &State) -> Option<&Project> {
    state.as_ref().and_then(|(_, _, p)| p.as_ref())
}

/// The colours of the overlay: those of the change marks, solid.
fn overlay_colors() -> OverlayColors {
    let style = crate::theme::canvas_style();
    OverlayColors {
        same: crate::theme::model_style().wire.color.with_alpha(90),
        old: style.removed.with_alpha(255),
        new: style.added.with_alpha(255),
    }
}

/// The marks for `page` of the shown state: an outline on each added
/// object (To side), removed one (From side) and changed one (both).
fn marks_of(c: &Comparison, state: &Project, page: PageId, show_to: bool) -> Vec<Mark> {
    let mut marks = Vec::new();
    for row in &c.rows {
        let kind = match row.kind {
            ChangeKind::Added if show_to => MarkKind::Added,
            ChangeKind::Removed if !show_to => MarkKind::Removed,
            ChangeKind::Changed { .. } => MarkKind::Modified,
            _ => continue,
        };
        for id in shown_on(state, row.id, page) {
            let mut mark = Mark::on(kind, item_id(id));
            mark.text = format!("{}: {}", kind_word(&row.kind), row.label);
            marks.push(mark);
        }
    }
    marks
}

fn group_title(group: Group) -> &'static str {
    match group {
        Group::Page => "Pages",
        Group::Device => "Devices",
        Group::Terminal => "Terminals",
        Group::Cable => "Cables",
        Group::Wire => "Wires",
        Group::Text => "Texts",
        Group::Drawing => "Symbols and junctions",
        Group::Part => "Parts",
        Group::Project => "Project",
    }
}

fn kind_word(kind: &ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Added => "added",
        ChangeKind::Removed => "removed",
        ChangeKind::Changed { .. } => "changed",
    }
}

/// A property is called what the Inspector calls it, not by its key
/// (`properties.flc_a` is Full-load current, PC2-346).
pub(crate) fn name_fields(comparison: &mut Comparison) {
    let rows = comparison.rows.iter_mut().flat_map(|r| r.fields.iter_mut());
    for field in rows.chain(comparison.info.iter_mut()) {
        let Some(key) = field.name.strip_prefix("properties.") else {
            continue;
        };
        field.name = crate::app::inspector::DEVICE_INPUTS
            .iter()
            .find(|input| input.0 == key)
            .map_or_else(
                || novo_parts::property_label(key).0,
                |input| input.1.to_owned(),
            );
    }
}

/// One field as `name: old → new`, with the plain-words note after it.
pub(crate) fn field_line(f: &FieldChange) -> String {
    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "(none)".into());
    let values = format!("{}: {} → {}", f.name, show(&f.old), show(&f.new));
    match &f.note {
        Some(note) => format!("{values} ({note})"),
        None => values,
    }
}

/// Whether two projects come from one another. What is drawn keeps its number in a copy; numbers
/// alone say little, since every project counts from one, so the symbol and its page must match
/// too, for at least a third of the smaller drawing. A copy with nothing drawn is let through.
fn same_origin(a: &Project, b: &Project) -> bool {
    let (small, large) = if a.symbols().count() <= b.symbols().count() {
        (a, b)
    } else {
        (b, a)
    };
    let kept = small
        .symbols()
        .filter(|s| {
            large
                .symbol(s.id)
                .is_some_and(|o| o.symbol == s.symbol && o.page == s.page)
        })
        .count();
    kept * 3 >= small.symbols().count()
}

/// The text of a revision in the pickers: `B · 2026-10-16 · Second`.
fn revision_text(project: &Project, id: RevisionId) -> String {
    project.issued_revision(id).map_or_else(String::new, |r| {
        if r.description.is_empty() {
            format!("{} · {}", r.index, r.date)
        } else {
            format!("{} · {} · {}", r.index, r.date, r.description)
        }
    })
}

fn side_text(project: &Project, side: Side, other: Option<&str>) -> String {
    match side {
        Side::File => other.unwrap_or("Another copy").to_owned(),
        Side::Now => "Now".to_owned(),
        Side::Revision(id) => revision_text(project, id),
    }
}

/// The generated sheets to list: those whose name contains `filter`.
fn sheets_matching<'c>(c: &'c Comparison, filter: &str) -> Vec<&'c SheetChange> {
    let needle = filter.trim().to_lowercase();
    c.sheets
        .iter()
        .filter(|s| needle.is_empty() || s.name.to_lowercase().contains(&needle))
        .collect()
}

/// The rows to list: those whose label contains `filter`, grouped (stable,
/// so page order holds within a group).
fn grouped<'c>(c: &'c Comparison, filter: &str) -> Vec<(Group, Vec<&'c ChangeRow>)> {
    let needle = filter.trim().to_lowercase();
    let mut rows: Vec<&ChangeRow> = c
        .rows
        .iter()
        .filter(|r| needle.is_empty() || r.label.to_lowercase().contains(&needle))
        .collect();
    rows.sort_by_key(|r| group_of(r.id));
    let mut out: Vec<(Group, Vec<&ChangeRow>)> = Vec::new();
    for row in rows {
        let group = group_of(row.id);
        match out.last_mut() {
            Some((g, list)) if *g == group => list.push(row),
            _ => out.push((group, vec![row])),
        }
    }
    out
}

impl NovoApp {
    /// The `compare revisions` command: opens the window on `A B` (two
    /// revision indexes, or `now`), on `A` against now, or on the latest
    /// revision against now.
    pub(super) fn open_compare(&mut self, argument: Option<&str>) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let words: Vec<&str> = argument.unwrap_or("").split_whitespace().collect();
        let side = |word: &str| -> Result<Side, String> {
            if word.eq_ignore_ascii_case("now") {
                return Ok(Side::Now);
            }
            project
                .revision_by_index(word)
                .map(|r| Side::Revision(r.id))
                .ok_or_else(|| format!("There is no revision {word}"))
        };
        let picked = match words.as_slice() {
            // With no revision the window still opens: it is where the backups, the
            // revision history and another copy are reached from.
            [] => Ok(project
                .latest_revision()
                .map_or((Side::Now, Side::Now), |r| {
                    (Side::Revision(r.id), Side::Now)
                })),
            [from] => side(from).map(|f| (f, Side::Now)),
            [from, to, ..] => side(from).and_then(|f| side(to).map(|t| (f, t))),
        };
        match picked {
            Ok((from, to)) => self.show_compare(from, to),
            Err(text) => self.message(Level::Info, text),
        }
    }

    /// Opens the window on revision `from` against revision `to`, or against now.
    pub(super) fn open_compare_revisions(&mut self, from: RevisionId, to: Option<RevisionId>) {
        self.show_compare(Side::Revision(from), to.map_or(Side::Now, Side::Revision));
    }

    fn show_compare(&mut self, from: Side, to: Side) {
        self.wb.revisions.compare = Some(CompareWindow {
            from,
            to,
            shown: None,
            filter: String::new(),
            only: None,
            other: None,
            drawing: None,
        });
    }

    /// Asks for a second copy of the project and compares it with this one.
    pub(super) fn pick_compare_file(&mut self) {
        if let Some(path) = self.pick_project("Compare with another copy of this project") {
            self.compare_with_file(&path);
        }
    }

    /// Opens Compare with the file at `path` on the From side and this
    /// project on the To side. The file is only read.
    pub(super) fn compare_with_file(&mut self, path: &std::path::Path) {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.compare_with_copy(path, name);
    }

    /// [`Self::compare_with_file`] with the name the From side shows.
    pub(super) fn compare_with_copy(&mut self, path: &std::path::Path, name: String) {
        if self.backend.document().is_none() {
            return;
        }
        let other = match novo_storage::ProjectFile::read(path) {
            Ok(project) => project,
            Err(e) => {
                self.message(Level::Warning, format!("That file could not be read: {e}"));
                return;
            }
        };
        if self
            .backend
            .document()
            .is_some_and(|d| !same_origin(d.project(), &other))
        {
            self.message(
                Level::Warning,
                "That file is another project, not a copy of this one, so there is nothing \
                 to line up",
            );
            return;
        }
        self.wb.revisions.compare = Some(CompareWindow {
            from: Side::File,
            to: Side::Now,
            shown: None,
            filter: String::new(),
            only: None,
            other: Some((name, other)),
            drawing: None,
        });
    }

    /// Opens the window on the revision Changes mode compares with, against
    /// now (the Changes card's "Compare…" button).
    pub(super) fn open_compare_from_changes(&mut self) {
        let base = self
            .wb
            .changes_ui
            .mode
            .as_ref()
            .map(|m| m.base_index().to_owned());
        self.open_compare(base.as_deref());
    }

    pub(super) fn compare_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.revisions.compare.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let stale = win.shown.as_ref().is_none_or(|(rev, f, t, _)| {
            *rev != project.revision() || *f != win.from || *t != win.to
        });
        if stale {
            let mut result = if win.from == Side::File || win.to == Side::File {
                let load = |side: Side| match side {
                    Side::Now => Ok(project.clone()),
                    Side::File => win
                        .other
                        .as_ref()
                        .map(|(_, p)| p.clone())
                        .ok_or_else(|| "No other file has been picked".to_owned()),
                    Side::Revision(id) => self
                        .backend
                        .revision_snapshot(id)
                        .ok_or_else(|| "That revision has no kept copy".to_owned()),
                };
                load(win.from).and_then(|old| {
                    load(win.to)
                        .map(|new| novo_revisions::compare_states(&old, &new, win.from, win.to))
                })
            } else {
                novo_revisions::compare(
                    project,
                    |id| Ok::<_, String>(self.backend.revision_snapshot(id)),
                    win.from,
                    win.to,
                )
                .map_err(|e| e.to_string())
            }
            .map(|mut c| {
                name_fields(&mut c);
                c
            });
            // A cloud marks a change, it is none.
            if let Ok(found) = &mut result {
                let clouds = clouds::drawn(project);
                found.rows.retain(|r| !clouds.contains(&r.id));
            }
            win.shown = Some((project.revision(), win.from, win.to, result));
        }
        if let Some(d) = win.drawing.as_mut() {
            let other = win.other.as_ref().map(|(_, p)| p);
            for (state, side) in [(&mut d.from, win.from), (&mut d.to, win.to)] {
                refresh(state, project, side, other, |id| {
                    self.backend.revision_snapshot(id)
                });
            }
        }
        let library = self.library();
        // Newest first, then Now.
        let mut options: Vec<Side> = project.revisions().map(|r| Side::Revision(r.id)).collect();
        options.reverse();
        options.push(Side::Now);
        if win.other.is_some() {
            options.push(Side::File);
        }
        let other_name = win.other.as_ref().map(|(name, _)| name.clone());
        let mut pick_file = false;
        let mut open_history = false;
        let mut open_backups = false;
        let mut open = true;
        let mut jump: Option<PageId> = None;
        let mut restore: Option<(RevisionId, RestoreScope)> = None;
        let mut take_back: Option<(RevisionId, AnyId)> = None;
        let has_clouds = !clouds::drawn(project).is_empty();
        let mut by_revision = false;
        let mut to_pdf = false;
        let (mut clouds, mut no_clouds) = (None, false);
        super::panel::dialog(ctx, "Compare revisions", [520.0, 480.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Lists what changed between two states of the project: issued revisions, the project as it is now, or another copy of the file.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("From");
                    side_picker(ui, "compare_from", project, &options, &other_name, &mut win.from);
                    if novo_theme::widgets::icon_button(
                        ui,
                        novo_theme::icons::action::CROSS_REFERENCE,
                        "Swap the two sides",
                    )
                    .clicked()
                    {
                        std::mem::swap(&mut win.from, &mut win.to);
                    }
                    ui.label("To");
                    side_picker(ui, "compare_to", project, &options, &other_name, &mut win.to);
                    if ui
                        .button("Pages by revision...")
                        .on_hover_text("Which page changed in which revision, all of them at once")
                        .clicked()
                    {
                        by_revision = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    pick_file = ui
                        .button("Compare with another copy…")
                        .on_hover_text(
                            "Pick a second copy of this project, for example a backup or a \
                             colleague's file. It is only read",
                        )
                        .clicked();
                    open_history = ui
                        .button("Revision history…")
                        .on_hover_text("Who changed what, when and why")
                        .clicked();
                    open_backups = ui
                        .button("Backups…")
                        .on_hover_text("Open a copy of the project as an earlier save left it")
                        .clicked();
                });
                if project.latest_revision().is_none() && win.other.is_none() {
                    ui.weak("No revision yet: Issue revision first, then this lists what changed");
                }
                let mut drawing_on = win.drawing.is_some();
                if ui
                    .checkbox(&mut drawing_on, "Show drawing")
                    .on_hover_text("Lays the two drawings over each other, or shows one side with the changes outlined")
                    .changed()
                {
                    win.drawing = drawing_on.then(|| DrawView::new(Look::Both));
                }
                if drawing_on
                    && ui
                        .button("Changed pages as PDF")
                        .on_hover_text(
                            "Every page that differs, with both states over each other: grey is in \
                             both, red only in From, blue only in To. Written to the output folder",
                        )
                        .clicked()
                {
                    to_pdf = true;
                }
                for (label, side) in [("From", win.from), ("To", win.to)] {
                    if let Side::Revision(id) = side
                        && let Some(r) = project.issued_revision(id)
                        && !r.note().is_empty()
                    {
                        ui.weak(format!("{label} {}: {}", r.index, r.note()));
                    }
                }
                let target = match (win.from, win.to) {
                    (Side::Revision(id), _) | (_, Side::Revision(id)) => Some(id),
                    _ => None,
                };
                if let Some(id) = target {
                    let index = project
                        .issued_revision(id)
                        .map(|r| r.index.clone())
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        let page = self.current_page;
                        if ui
                            .add_enabled(
                                page.is_some(),
                                egui::Button::new(format!("Restore this page to {index}")),
                            )
                            .on_hover_text(
                                "Puts the page on screen back as issued, even when it is locked; \
                                 it is locked again if it was locked then. Asks first",
                            )
                            .clicked()
                            && let Some(page) = page
                        {
                            restore = Some((id, RestoreScope::Pages(vec![page])));
                        }
                        if ui
                            .button(format!("Restore the project to {index}"))
                            .on_hover_text(
                                "Puts every page and device back as issued; the revision list stays. Asks first",
                            )
                            .clicked()
                        {
                            restore = Some((id, RestoreScope::Project));
                        }
                    });
                }
                if let (Side::Revision(id), Side::Now) = (win.from, win.to)
                    && let Some((_, _, _, Ok(c))) = &win.shown
                {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!c.is_empty(), egui::Button::new("Draw clouds"))
                            .on_hover_text(
                                "A red cloud on the pages round everything that changed, in the \
                                 stead of earlier clouds. They print, and each can be moved or \
                                 deleted. One undo step",
                            )
                            .clicked()
                        {
                            clouds = Some(id);
                        }
                        if has_clouds && ui.button("Remove clouds").clicked() {
                            no_clouds = true;
                        }
                    });
                }
                ui.add_space(4.0);
                let Some((_, _, _, result)) = &win.shown else {
                    return;
                };
                if let Some(d) = win.drawing.as_mut() {
                    drawing_ui(
                        ui,
                        d,
                        library,
                        result.as_ref().ok(),
                        (project.revision(), win.from, win.to),
                    );
                    ui.separator();
                }
                match result {
                    Err(why) => {
                        novo_theme::widgets::banner(
                            ui,
                            novo_theme::widgets::Level::Warning,
                            why,
                            |_| {},
                        );
                    }
                    Ok(c) if c.is_empty() => {
                        ui.weak("No differences between these two states");
                    }
                    Ok(c) => {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut win.filter)
                                    .hint_text("Filter")
                                    .desired_width(160.0),
                            );
                            ui.weak(counts(c));
                        });
                        kinds_ui(ui, c, &mut win.only);
                        ui.separator();
                        // A change can be taken back from a revision to now.
                        let from = match (win.from, win.to) {
                            (Side::Revision(id), Side::Now) => Some(id),
                            _ => None,
                        };
                        egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                            let mut back = None;
                            rows_ui(
                                ui,
                                project,
                                c,
                                (&win.filter, win.only),
                                &mut jump,
                                from.map(|_| &mut back),
                            );
                            take_back = from.zip(back);
                        });
                    }
                }
            });
        if let Some(id) = clouds
            && let Some((_, _, _, Ok(c))) = &win.shown
            && let Some(old) = self.backend.revision_snapshot(id)
        {
            let places = clouds::places(c, &old, project, library);
            let index = project
                .issued_revision(id)
                .map_or(String::new(), |r| r.index.clone());
            self.draw_clouds(&index, &places);
        } else if no_clouds {
            self.remove_clouds();
        }
        if let Some(page) = jump
            && self
                .backend
                .document()
                .is_some_and(|d| d.project().page(page).is_some())
        {
            self.show_page(page);
        }
        if let Some((revision, id)) = take_back {
            self.take_back_change(revision, id);
        }
        if let Some((revision, scope)) = restore {
            self.ask_restore(revision, scope);
        }
        let print = to_pdf.then(|| self.compared_print(&win)).flatten();
        if let Some(print) = print {
            self.write_compared(print);
        }
        if by_revision {
            self.open_revision_matrix();
        }
        if open && !open_history && !open_backups {
            self.wb.revisions.compare = Some(win);
        }
        if open_history {
            self.open_revision_history();
        }
        if open_backups {
            self.open_backups();
        }
        if pick_file {
            self.pick_compare_file();
        }
    }
}

/// The pages of either side: those of the To side in order, then those that are gone.
fn pages_of(from: Option<&Project>, to: Option<&Project>) -> Vec<(PageId, String)> {
    let mut out: Vec<(PageId, String)> = Vec::new();
    for (state, gone) in [(to, false), (from, true)] {
        for p in state.map(Project::pages_in_order).unwrap_or_default() {
            if out.iter().all(|(id, _)| *id != p.id) {
                let note = if gone && to.is_some() {
                    " (removed)"
                } else {
                    ""
                };
                out.push((p.id, format!("Page {}{note}", p.name)));
            }
        }
    }
    out
}

/// A patch of `color` and what it stands for.
fn legend(ui: &mut egui::Ui, color: Color, text: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 2.0, crate::theme::on_screen(color));
    ui.weak(text);
}

/// The drawing pane: how to look and at which page, then the read-only canvas.
fn drawing_ui(
    ui: &mut egui::Ui,
    d: &mut DrawView,
    library: Option<&Library>,
    comparison: Option<&Comparison>,
    (rev, from, to): (u64, Side, Side),
) {
    ui.horizontal(|ui| {
        ui.label("Draw");
        let mut at = LOOKS.iter().position(|l| *l == d.look).unwrap_or(1);
        if novo_theme::widgets::segmented(ui, &mut at, &["From", "Both", "To"]) {
            d.look = LOOKS[at];
        }
        if d.look == Look::Both {
            let colors = overlay_colors();
            legend(ui, colors.old, &format!("only in From: {}", d.count.old));
            legend(ui, colors.new, &format!("only in To: {}", d.count.new));
        }
    });
    let (old, new) = (project_of(&d.from), project_of(&d.to));
    let missing = match d.look {
        Look::From => old.is_none(),
        Look::To => new.is_none(),
        Look::Both => old.is_none() || new.is_none(),
    };
    if missing {
        ui.weak("This revision has no stored drawing");
        return;
    }
    let choices = match d.look {
        Look::From => pages_of(old, None),
        Look::To => pages_of(None, new),
        Look::Both => pages_of(old, new),
    };
    if d.page
        .is_none_or(|p| choices.iter().all(|(id, _)| *id != p))
    {
        // The first page where something changed, else the first page.
        let changed =
            |page: PageId| comparison.is_some_and(|c| c.rows.iter().any(|r| r.page == Some(page)));
        d.page = choices
            .iter()
            .find(|(id, _)| changed(*id))
            .or(choices.first())
            .map(|(id, _)| *id);
    }
    let Some(mut page) = d.page else {
        ui.weak("No pages");
        return;
    };
    let before = page;
    novo_theme::kit::dropdown_of(ui, "compare_page", &mut page, &choices);
    d.page = Some(page);
    let key = (rev, from, to, d.look, page);
    if d.drawn != Some(key) {
        // Another way to look at the same page keeps the zoom, so the eye keeps its place.
        let refit = d.drawn.is_none() || before != page;
        let scene = |state: Option<&Project>| {
            state
                .filter(|p| p.page(page).is_some())
                .map(|p| scene_of(p, page, library).into_scene())
        };
        match d.look {
            Look::Both => {
                let (scene, count) =
                    overlay(scene(old).as_ref(), scene(new).as_ref(), &overlay_colors());
                d.count = count;
                d.picture.set(scene, refit);
            }
            Look::From | Look::To => {
                let show_to = d.look == Look::To;
                let state = if show_to { new } else { old };
                if let Some(scene) = scene(state) {
                    d.picture.set(scene, refit);
                }
                if let (Some(c), Some(state)) = (comparison, state) {
                    d.picture.canvas.marks.list = marks_of(c, state, page, show_to);
                }
            }
        }
        d.drawn = Some(key);
    }
    d.picture.show(ui, 340.0);
}

fn counts(c: &Comparison) -> String {
    let n = |f: fn(&ChangeKind) -> bool| c.rows.iter().filter(|r| f(&r.kind)).count();
    format!(
        "{} added · {} changed · {} removed",
        n(|k| matches!(k, ChangeKind::Added)),
        n(|k| matches!(k, ChangeKind::Changed { .. })),
        n(|k| matches!(k, ChangeKind::Removed)),
    )
}

fn side_picker(
    ui: &mut egui::Ui,
    id: &str,
    project: &Project,
    options: &[Side],
    other: &Option<String>,
    value: &mut Side,
) {
    let choices: Vec<(Side, String)> = options
        .iter()
        .map(|s| (*s, side_text(project, *s, other.as_deref())))
        .collect();
    novo_theme::kit::dropdown_of_sized(ui, id, value, &choices, 170.0);
}

/// The kinds that have a change, as a row of choices; choosing one hides the
/// others.
fn kinds_ui(ui: &mut egui::Ui, c: &Comparison, only: &mut Option<Group>) {
    let mut kinds: Vec<Group> = c.rows.iter().map(|r| group_of(r.id)).collect();
    kinds.sort();
    kinds.dedup();
    if only.is_some_and(|g| !kinds.contains(&g)) {
        *only = None;
    }
    if kinds.len() < 2 {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(only, None, "Everything");
        for kind in kinds {
            ui.selectable_value(only, Some(kind), group_title(kind));
        }
    });
}

fn rows_ui(
    ui: &mut egui::Ui,
    project: &Project,
    c: &Comparison,
    (filter, only): (&str, Option<Group>),
    jump: &mut Option<PageId>,
    mut take_back: Option<&mut Option<AnyId>>,
) {
    for (group, rows) in grouped(c, filter)
        .into_iter()
        .filter(|(g, _)| only.is_none_or(|only| *g == only))
    {
        ui.add_space(4.0);
        ui.strong(group_title(group));
        for row in rows {
            let page = row
                .page
                .and_then(|p| project.page(p))
                .map_or_else(String::new, |p| format!("  (page {})", p.name));
            let text = format!("{}  {}{page}", kind_word(&row.kind), row.label);
            ui.horizontal(|ui| {
                if ui.selectable_label(false, text).clicked() {
                    *jump = row.page;
                }
                if let Some(back) = take_back.as_deref_mut()
                    && ui
                        .small_button("Take back")
                        .on_hover_text(
                            "Puts this one object back as it was in that revision. Undo reverses it",
                        )
                        .clicked()
                {
                    *back = Some(row.id);
                }
            });
            for f in &row.fields {
                ui.weak(format!("      {}", field_line(f)));
            }
        }
    }
    if !c.info.is_empty() {
        ui.add_space(4.0);
        novo_theme::widgets::section_label(ui, "Project information");
        for f in &c.info {
            ui.weak(format!("      {}", field_line(f)));
        }
    }
    let sheets = sheets_matching(c, filter);
    if !sheets.is_empty() {
        ui.add_space(4.0);
        novo_theme::widgets::section_label(ui, "Generated sheets");
        for s in sheets {
            ui.weak(format!(
                "      {} ({})",
                s.name,
                novo_revisions::report_title(&s.report)
            ));
        }
    }
}

#[cfg(test)]
mod tests;
