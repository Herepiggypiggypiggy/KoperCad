//! Design checks in the app (novo-checks, WS-14): the issue pill, the
//! outline's Issues mode and F8 / Shift+F8.

use eframe::egui;
use novo_canvas::Mark;
use novo_checks::{Problem, Severity, Summary};
use novo_core::{AnyId, PageId, Project};
use novo_xref::Place;

use super::{Level, NovoApp, problem_groups, project_health};

/// The open problems: the design checks plus the house-rule wire breaks.
pub(super) fn open_problems(project: &Project) -> Vec<Problem> {
    novo_reports::issues::open(project)
}

/// How many of the open errors and warnings come from the standards the project selected.
pub(super) fn standards_findings(problems: &[Problem]) -> usize {
    problems
        .iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::Standard && p.severity != Severity::Info)
        .count()
}

/// The sentence that says the standards' findings are inside the count, or `None` without any.
pub(super) fn standards_note(n: usize, counted: usize) -> Option<String> {
    (n > 0).then(|| {
        format!(
            "{n} of the {counted} errors and warnings {} from the standards you selected. Untick a standard in Standards check to leave its findings out.",
            if n == 1 { "comes" } else { "come" }
        )
    })
}

/// Symbols plus wires above which the design check runs on a worker thread.
pub(super) const BACKGROUND_FROM: usize = 1500;

/// How far past the visible Issues list a row is still built, points.
const ISSUE_ROW_MARGIN: f32 = 120.0;
/// Lists up to this many rows are built whole, as they always were: only a
/// list longer than this builds just the rows on screen.
const ISSUE_CULL_FROM: usize = 300;
/// The height assumed for a row that has not been built yet, points.
const ISSUE_ROW_GUESS: f32 = 40.0;

/// A design check running for one project revision.
pub(super) struct CheckJob {
    pub(super) revision: u64,
    pub(super) rx: std::sync::mpsc::Receiver<Vec<Problem>>,
}

/// Why the pill says "Checks off" during a lesson that keeps the checks quiet.
pub(super) const CHECKS_OFF: &str =
    "This lesson keeps the design checks quiet, so nothing has been checked.";
/// The button that ends the quiet in the Issues list.
pub(super) const CHECKS_ON: &str = "Turn checks on";

impl NovoApp {
    /// Problems marked where they are (DESIGN.md §5, principle 7): a
    /// warning or error glyph on each drawn object of each problem on
    /// `page`, its message on hover. Infos are listed, not marked.
    pub(super) fn problem_marks(&mut self, page: PageId) -> Vec<Mark> {
        if self.learn.quiet_checks() {
            return Vec::new();
        }
        self.refresh_problems(true);
        // The triangles come from the flag store, which the same problems fill.
        self.flag_marks(page)
    }

    /// The problems the person is shown: none while a lesson about something
    /// else runs, because its sample project's own warnings are not theirs
    /// to fix. Exports and reports read [`Self::problems`] instead.
    pub(super) fn shown_problems(&mut self) -> &[Problem] {
        if self.learn.quiet_checks() {
            return &[];
        }
        self.refresh_problems(true);
        self.wb
            .issue_ui
            .problems
            .as_ref()
            .map_or(&[], |(_, p)| p.as_slice())
    }

    /// True while the shown problems belong to an older revision than the
    /// drawing, because a background run has not finished yet.
    pub(super) fn checks_pending(&self) -> bool {
        // A lesson that keeps the checks quiet never runs them, so nothing is
        // pending (the pill would otherwise say "Checking…" for the whole lesson).
        if self.learn.quiet_checks() {
            return false;
        }
        let Some(doc) = self.backend.document() else {
            return false;
        };
        self.wb
            .issue_ui
            .problems
            .as_ref()
            .is_none_or(|(r, _)| *r != doc.project().revision())
    }

    /// Brings `wb.issue_ui.problems` up to the current revision. Small projects check
    /// right here (a few milliseconds). On a big one the check (about a
    /// second at 600 pages) runs on a worker thread when `background` is set,
    /// and the last finished result stays in place until the new one lands,
    /// so an edit never freezes the window. Exports and reports pass
    /// `false`: they need the current answer and wait for it.
    fn refresh_problems(&mut self, background: bool) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let revision = project.revision();
        if let Some(job) = &self.wb.issue_ui.check_job {
            match job.rx.try_recv() {
                Ok(problems) => {
                    let done = job.revision;
                    self.wb.issue_ui.check_job = None;
                    if self
                        .wb
                        .issue_ui
                        .problems
                        .as_ref()
                        .is_none_or(|(r, _)| *r < done)
                    {
                        self.wb.issue_ui.problems = Some((done, problems));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // The worker died (a panic in a check): do not start it
                    // again for this revision every frame.
                    self.wb.issue_ui.check_failed = Some(job.revision);
                    self.wb.issue_ui.check_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self
            .wb
            .issue_ui
            .problems
            .as_ref()
            .is_some_and(|(r, _)| *r == revision)
        {
            return;
        }
        let big = project.symbols().count() + project.wires().count() > BACKGROUND_FROM;
        // A revision whose worker died is checked right here instead: the pill
        // must not pulse forever over old counts.
        let failed = self.wb.issue_ui.check_failed == Some(revision);
        if !(background && big) || failed {
            // A worker still running for an older revision is left to finish;
            // its answer is not used once a newer one is stored.
            self.wb.issue_ui.problems = Some((revision, open_problems(project)));
            return;
        }
        // One worker at a time. While it runs for an older revision nothing
        // else starts; its answer is stored when it lands, and the next frame
        // starts one run for the current revision. A burst of edits therefore
        // costs one run in flight, not one per edit.
        if self.wb.issue_ui.check_job.is_none() {
            let snapshot = project.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(open_problems(&snapshot));
            });
            self.wb.issue_ui.check_started += 1;
            self.wb.issue_ui.check_job = Some(CheckJob { revision, rx });
        }
    }

    /// The waived problems of the current revision. The open list asks every
    /// frame and finding them runs every check, which on a big project takes
    /// long enough to lose clicks, so they are kept per revision.
    pub(super) fn waived(&mut self) -> std::sync::Arc<Vec<novo_checks::Waived>> {
        let Some(doc) = self.backend.document() else {
            return Default::default();
        };
        let project = doc.project();
        // Nothing was ever waived: no need to run the checks to find out.
        if project.dismissals().next().is_none() {
            return Default::default();
        }
        let revision = project.revision();
        match &self.wb.issue_ui.waived {
            Some((r, waived)) if *r == revision => waived.clone(),
            _ => {
                let waived = std::sync::Arc::new(novo_reports::issues::waived(project));
                self.wb.issue_ui.waived = Some((revision, waived.clone()));
                waived
            }
        }
    }

    /// The design-check problems of the current revision.
    pub(super) fn problems(&mut self) -> &[Problem] {
        self.refresh_problems(false);
        self.wb
            .issue_ui
            .problems
            .as_ref()
            .map_or(&[], |(_, p)| p.as_slice())
    }

    /// The design checks' counts plus the Cabinet's own flags (Place rules,
    /// wiring openings): the one count the pill, the list and the Cabinet agree on.
    pub(super) fn counted_summary(&mut self) -> Summary {
        let mut summary = Summary::of(self.shown_problems());
        let (red, yellow) = self.layout_counts();
        summary.errors += red;
        summary.warnings += yellow;
        summary
    }

    /// The issue pill: the counts; a click opens the outline's Issues mode.
    pub(super) fn issue_pill(&mut self, ui: &mut egui::Ui) {
        if !self.is_open() {
            return;
        }
        self.sync_flags();
        let summary = self.counted_summary();
        let from_standards = standards_note(
            standards_findings(self.shown_problems()),
            summary.errors + summary.warnings,
        );
        let pending = self.checks_pending();
        if pending {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.say_when_issues_are_cleared(&summary, pending);
        let response = if pending && self.wb.issue_ui.problems.is_none() {
            // Nothing finished yet: "No issues" would be a claim not yet checked.
            ui.weak("Checking…")
        } else if self.wb.recovered.is_some() && summary.errors + summary.warnings == 0 {
            // A clean result on a copy that lost content proves nothing.
            novo_theme::widgets::recovered_pill(ui).on_hover_text(
                "This project was rebuilt from a damaged file. The checks only see what survived. Click for what it holds and what was left out.",
            )
        } else if self.learn.quiet_checks() && summary.errors + summary.warnings == 0 {
            // Nothing was checked, so "No issues" would be a claim (R2B37-6).
            ui.weak("Checks off").on_hover_text(CHECKS_OFF)
        } else {
            let response = novo_theme::widgets::issue_pill(ui, summary.errors, summary.warnings);
            if pending {
                // The counts are from before the last edit: a pulsing dot in
                // the gap before the pill says so without moving the breadcrumb.
                let t = ui.input(|i| i.time);
                let alpha = 0.55 + 0.45 * (t * 6.0).sin() as f32;
                let at = egui::pos2(response.rect.left() - 5.0, response.rect.center().y);
                ui.painter().circle_filled(
                    at,
                    2.5,
                    crate::theme::ui_palette()
                        .text_secondary
                        .gamma_multiply(alpha),
                );
                response.on_hover_text("Updating after your last edit; the counts may change")
            } else if let Some(note) = &from_standards {
                response.on_hover_text(note)
            } else if summary.errors + summary.warnings == 0 && summary.infos > 0 {
                let notes = if summary.infos == 1 { "note" } else { "notes" };
                response.on_hover_text(format!(
                    "The list also holds {} {notes}; none needs fixing",
                    summary.infos
                ))
            } else {
                response
            }
        };
        self.wb.issue_ui.pill_rect = response.rect;
        self.anchor_response("issue.pill", &response, "Issues");
        if response.clicked() {
            self.learn_command("check.problems");
            self.show_issues(true);
        }
        self.punch_pill(ui);
    }

    /// In the Commissioning workspace, the pill above counts design checks
    /// only: open punch items from the machine get their own count beside it,
    /// and a click opens the Punch tab.
    fn punch_pill(&mut self, ui: &mut egui::Ui) {
        if self.workspace() != super::workspace::Workspace::Commissioning {
            return;
        }
        let open = self
            .wb
            .modes
            .commissioning
            .as_ref()
            .map_or(0, |m| m.store.open_punch_count());
        if open == 0 {
            return;
        }
        let text = egui::RichText::new(format!("{open} punch open"))
            .small()
            .color(crate::theme::ui_palette().error);
        let response = ui
            .add(egui::Label::new(text).sense(egui::Sense::click()))
            .on_hover_text(
                "Open punch items found at the machine. The pill beside this counts design checks only.",
            );
        if response.clicked()
            && let Some(mode) = self.wb.modes.commissioning.as_mut()
        {
            mode.tab = super::commissioning::Tab::Punch;
        }
    }

    /// One quiet line when a finished check finds no error or warning where
    /// the one before found some. Nothing for a project just opened, a check
    /// still running, a recovered copy or a lesson that hides the checks.
    fn say_when_issues_are_cleared(&mut self, summary: &Summary, pending: bool) {
        if self.wb.issue_ui.problems.is_none() {
            self.wb.issue_ui.last_total = None;
            return;
        }
        if pending || self.wb.recovered.is_some() || self.learn.quiet_checks() {
            return;
        }
        let total = summary.errors + summary.warnings;
        if issues_cleared(self.wb.issue_ui.last_total, total) {
            self.message(Level::Info, "No errors or warnings left");
        }
        self.wb.issue_ui.last_total = Some(total);
    }

    /// The outline's Issues mode (DESIGN.md §3): filter chips with each
    /// severity's count, then the problems, errors first. A click goes to
    /// the problem; returns whether one was clicked.
    pub(super) fn issues_list(&mut self, ui: &mut egui::Ui) -> bool {
        let top = ui.cursor().min;
        let clicked = self.issues_list_rows(ui);
        let bottom = ui.min_rect().max;
        let rect = egui::Rect::from_min_max(
            top,
            egui::pos2(bottom.x.max(top.x + 1.0), bottom.y.max(top.y + 1.0)),
        );
        self.anchor("issues.list", rect, "Issues list");
        clicked
    }

    /// The note at the top of the Issues list on a recovered copy: what it
    /// holds, what was left out, and the button that says it was checked.
    fn recovered_note(&mut self, ui: &mut egui::Ui) {
        let Some(lines) = self.wb.recovered.clone() else {
            return;
        };
        let p = crate::theme::ui_palette();
        let mut checked = false;
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, p.warning))
            .inner_margin(egui::Margin::same(8))
            .corner_radius(4.0)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}  {}",
                        novo_theme::icons::status::WARNING,
                        novo_theme::widgets::RECOVERED_PILL
                    ))
                    .color(p.warning)
                    .strong(),
                );
                for line in &lines {
                    ui.label(line);
                }
                let button = ui.button("I have checked every page");
                self.learn_row("issues.list", "I have checked every page", button.rect);
                checked = button.clicked();
            });
        ui.add_space(6.0);
        if checked {
            self.wb.recovered = None;
        }
    }

    fn issues_list_rows(&mut self, ui: &mut egui::Ui) -> bool {
        self.recovered_note(ui);
        self.sync_flags();
        if self.learn.quiet_checks() {
            // No counts and no "No issues": nothing was looked at (CHW-221).
            ui.label(CHECKS_OFF);
            if ui.button(CHECKS_ON).clicked() {
                self.learn.checks_asked = true;
            }
            return false;
        }
        let mut summary = self.counted_summary();
        // Counting the plate's flags: the chips say what the Cabinet strip said (F30-4).
        if let Some(ids) = &self.wb.issue_ui.plate_only {
            let flags = self.wb.flags.store.list(false);
            let red = flags
                .iter()
                .filter(|f| ids.contains(&f.id) && f.severity == novo_flags::Severity::Red)
                .count();
            let yellow = flags.iter().filter(|f| ids.contains(&f.id)).count() - red;
            summary.errors = red;
            summary.warnings = yellow;
            summary.infos = 0;
        }
        let counts = [summary.errors, summary.warnings, summary.infos];
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["error", "warning", "info"].into_iter().enumerate() {
                let chip = chip_text(counts[i], name);
                let response = novo_theme::widgets::chip(ui, &chip, self.wb.issue_ui.filter[i]);
                self.learn_row("issues.list", &chip, response.rect);
                if response.clicked() {
                    self.wb.issue_ui.filter[i] ^= true;
                }
            }
        });
        if let Some(note) = standards_note(
            standards_findings(self.shown_problems()),
            summary.errors + summary.warnings,
        ) {
            super::window_help::mark(ui, &note);
        }
        let filter = self.wb.issue_ui.filter;
        if self.wb.issue_ui.plate_only.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Showing this plate's problems only.");
                if ui.small_button("Show all").clicked() {
                    self.wb.issue_ui.plate_only = None;
                }
            });
        }
        let plate_only = self.wb.issue_ui.plate_only.clone();
        let (all, mut grouped) = self.listed_problems();
        if plate_only.is_some() {
            grouped.clear();
        }
        let all = if plate_only.is_some() { 0 } else { all };
        // The Cabinet's own flags, in the same list: errors first.
        let layout_rows = self.listed_flags();
        if self.list_has_tools(all + self.cabinet_rows_behind_the_chips()) {
            self.problem_tools(ui);
        }
        if all >= problem_groups::TOOLS_FROM {
            self.health_section(ui);
        }
        let search = self.wb.issue_ui.search.clone();
        let this_page = self.wb.issue_ui.this_page;
        let headings: Vec<String> = grouped.iter().map(|r| r.0.clone()).collect();
        let problems: Vec<(usize, Problem)> = grouped.into_iter().map(|(_, i, p)| (i, p)).collect();
        if std::mem::take(&mut self.wb.issue_ui.copy_asked) {
            let text = self.problem_table();
            let n = text.lines().count().saturating_sub(1);
            ui.ctx().copy_text(text);
            self.wb.issue_ui.copied_at = Some(std::time::Instant::now());
            ui.ctx().request_repaint();
            let rows = if n == 1 { "row" } else { "rows" };
            self.message(
                Level::Info,
                format!("Copied {n} {rows} of the Problems list"),
            );
        }
        let mut go = None;
        let mut fix_now = None;
        let mut locate = None;
        self.waive_form(ui);
        let mut toggle = None;
        if problems.is_empty() && layout_rows.is_empty() {
            ui.weak(if all + self.cabinet_rows_behind_the_chips() > 0 {
                if this_page && search.is_empty() {
                    "None on this page."
                } else {
                    "None match the search."
                }
            } else if summary.errors + summary.warnings + summary.infos == 0 {
                "No issues"
            } else {
                "None shown. Turn a filter on."
            });
        }
        // Leave a line under the list for the key hint, and room for the Waived section when
        // there is one: the list's own empty space fills what it is given, so without this the
        // section (and its Restore buttons) sat below the panel's edge.
        let waived_room = match self.waived().len() {
            0 => 0.0,
            n => 34.0 + 96.0 * n as f32,
        };
        let list_height = (ui.available_height() - 24.0 - waived_room).max(60.0);
        // A bar that stays, so a row cut at the foot reads as "more below" (FW-64).
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // Thousands of rows: only the ones on screen are built. A row
                // keeps the height it measured the last time it was built
                // (rows of one text share it) and rows out of view are one
                // blank allocation of that height, so the scroll bar still
                // spans the whole list.
                let width = ui.available_width();
                if (self.wb.issue_ui.row_width - width).abs() > 0.5 {
                    self.wb.issue_ui.row_width = width;
                    self.wb.issue_ui.row_heights.clear();
                }
                let clip = ui.clip_rect();
                let gap = ui.spacing().item_spacing.y;
                let cull = problems.len() > ISSUE_CULL_FROM;
                let flashed = self.wb.issue_ui.flash.map(|f| f.0);
                let flash_at = flashed.and_then(|f| problems.iter().position(|(i, _)| *i == f));
                // F8 or "Show in list" went to a row of a folded group: open the group.
                if let Some(to) = self.wb.issue_ui.unfold.take()
                    && let Some(n) = problems.iter().position(|(i, _)| *i == to)
                    && !headings[n].is_empty()
                {
                    let key = format!("{}:{}", self.wb.issue_ui.group.label(), headings[n]);
                    self.wb.issue_ui.folded.remove(&key);
                }
                for (n, (i, p)) in problems.iter().enumerate() {
                    let heading = &headings[n];
                    if !heading.is_empty() {
                        let key = format!("{}:{heading}", self.wb.issue_ui.group.label());
                        if n == 0 || headings[n - 1] != *heading {
                            let count = headings.iter().filter(|h| *h == heading).count();
                            let folded = self.wb.issue_ui.folded.contains(&key);
                            let mark = if folded {
                                novo_theme::icons::CARET_RIGHT
                            } else {
                                novo_theme::icons::CARET_DOWN
                            };
                            let title = format!("{mark} {heading} ({count})");
                            if ui
                                .selectable_label(false, egui::RichText::new(title).strong())
                                .clicked()
                            {
                                if folded {
                                    self.wb.issue_ui.folded.remove(&key);
                                } else {
                                    self.wb.issue_ui.folded.insert(key.clone());
                                }
                            }
                        }
                        if self.wb.issue_ui.folded.contains(&key) {
                            continue;
                        }
                    }
                    let cached = self.wb.issue_ui.row_heights.get(&p.message).copied();
                    let y = ui.cursor().min.y;
                    let below = cull && y > clip.max.y + ISSUE_ROW_MARGIN;
                    if below && flash_at.is_none_or(|f| f < n) {
                        // Everything from here down is out of view: one block.
                        let folded = &self.wb.issue_ui.folded;
                        let heights = &self.wb.issue_ui.row_heights;
                        let by = self.wb.issue_ui.group.label();
                        let rest = problem_groups::rest_height(
                            &headings,
                            n,
                            |heading| folded.contains(&format!("{by}:{heading}")),
                            |m| {
                                heights
                                    .get(&problems[m].1.message)
                                    .copied()
                                    .unwrap_or(ISSUE_ROW_GUESS)
                                    + gap
                            },
                            ui.spacing().interact_size.y + gap,
                        );
                        ui.allocate_space(egui::vec2(width, (rest - gap).max(0.0)));
                        break;
                    }
                    if cull
                        && let Some(h) = cached
                        && y + h < clip.min.y - ISSUE_ROW_MARGIN
                        && flashed != Some(*i)
                    {
                        ui.allocate_space(egui::vec2(width, h));
                        continue;
                    }
                    let pal = crate::theme::ui_palette();
                    let triangle = p.severity != Severity::Info;
                    let (mark, color) = match p.severity {
                        Severity::Error | Severity::Warning => ("", pal.text_primary),
                        Severity::Info => (novo_theme::icons::status::INFO, pal.info),
                    };
                    let mut text = egui::text::LayoutJob::default();
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    if !mark.is_empty() {
                        text.append(
                            &format!("{mark}  "),
                            0.0,
                            egui::TextFormat::simple(font.clone(), color),
                        );
                    }
                    // The word as well as the shape and colour of the icon.
                    text.append(
                        &format!("{}: ", severity_word(p.severity)),
                        0.0,
                        egui::TextFormat::simple(font.clone(), pal.text_secondary),
                    );
                    text.append(
                        &p.message,
                        0.0,
                        egui::TextFormat::simple(font.clone(), ui.visuals().text_color()),
                    );
                    // A "not checked" line lists its devices under it.
                    if p.kind == novo_checks::ProblemKind::NotChecked
                        && let Some(devices) = p.detail.as_deref().and_then(|d| d.lines().next())
                    {
                        text.append(
                            &format!("\n{devices}"),
                            0.0,
                            egui::TextFormat::simple(font.clone(), pal.text_secondary),
                        );
                    }
                    // A finding of a selected standard says which one, so an
                    // IEC and an NFPA row for one wire do not read as twins.
                    if let Some(label) = standard_label(p) {
                        text.append(
                            &format!("  {label}"),
                            0.0,
                            egui::TextFormat::simple(font, pal.text_secondary),
                        );
                    }
                    // The triangle has its own column; the text, wrapped or
                    // not, starts after it.
                    let fix = self
                        .backend
                        .document()
                        .and_then(|d| novo_checks::quick_fix(d.project(), p));
                    let rested = self.repairs_rested();
                    if !rested {
                        // Nothing else repaints when the rest is over and the pointer is still.
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(600));
                    }
                    let outer = ui.horizontal_top(|ui| {
                        if triangle {
                            row_triangle(
                                ui,
                                p.severity == Severity::Error,
                                super::flags::is_unchecked(p.kind),
                            );
                        }
                        // A horizontal layout never wraps: give the label a
                        // top-down cell of the width left after the triangle,
                        // so a long message wraps there as it did before.
                        ui.vertical(|ui| {
                            let row = ui.selectable_label(false, text);
                            // One click, one undo step, for the problems with one answer.
                            let fixed = fix.as_ref().is_some_and(|fix| {
                                let button = ui.add_enabled(
                                    rested,
                                    egui::Button::new(fix.label.as_str()).small(),
                                );
                                match &fix.note {
                                    Some(note) => button.on_hover_text(note.as_str()),
                                    None => button,
                                }
                                .clicked()
                            });
                            (row, fixed)
                        })
                        .inner
                    });
                    let (row, fixed) = outer.inner;
                    if fixed {
                        fix_now = Some(*i);
                    }
                    self.wb
                        .issue_ui
                        .row_heights
                        .insert(p.message.clone(), outer.response.rect.height());
                    let row = match &p.detail {
                        Some(detail) => row.on_hover_text(detail),
                        None => row,
                    };
                    self.problem_flash(ui, *i, &row);
                    self.learn_row("issues.list", &p.message, row.rect);
                    if row.clicked() {
                        go = Some(*i);
                        self.learn_signal("finding_opened");
                    }
                    // ui-lint: allow button-stack-menu (conditional rows with learning marks and tooltips)
                    row.context_menu(|ui| {
                        let go_to = ui.button("Go to");
                        self.learn_row("issues.list", "Go to", go_to.rect);
                        if go_to.clicked() {
                            go = Some(*i);
                            ui.close();
                        }
                        if p.kind == novo_checks::ProblemKind::MissingPart
                            && ui.button("Assign parts…").clicked()
                        {
                            self.wb.queued.push("parts.auto_assign");
                            ui.close();
                        }
                        if let Some(fix) = self
                            .backend
                            .document()
                            .and_then(|d| novo_checks::quick_fix(d.project(), p))
                            && {
                                let button = ui.button(fix.label.as_str());
                                match &fix.note {
                                    Some(note) => button.on_hover_text(note.as_str()),
                                    None => button,
                                }
                                .clicked()
                            }
                        {
                            self.fix_problem(*i);
                            ui.close();
                        }
                        if is_small_block(p) {
                            let fix = ui.button(LARGER_BLOCKS);
                            self.learn_row("issues.list", LARGER_BLOCKS, fix.rect);
                            if fix.clicked() {
                                self.use_larger_blocks();
                                ui.close();
                            }
                        }
                        if p.kind == novo_checks::ProblemKind::PeBlock {
                            let fix = ui.button("Use the PE block 3044092");
                            self.learn_row("issues.list", "Use the PE block 3044092", fix.rect);
                            if fix.clicked() {
                                self.use_pe_block();
                                ui.close();
                            }
                        }
                        let waive = ui.button("Waive with a reason…");
                        self.learn_row("issues.list", "Waive with a reason…", waive.rect);
                        if waive.clicked() {
                            self.wb.issue_ui.waiving = Some((*i, String::new()));
                            self.wb.issue_ui.waive_focus = true;
                            ui.close();
                        }
                        if self.settings.ai.enabled {
                            let explain = ui.button("Explain with Claude").on_hover_text(format!(
                                "Sends this problem's text (tags and names as shown) to \
                                 Claude, with your own API key, whatever data scope you chose \
                                 (now: {}). Its reading appears in Ask Claude.",
                                self.settings.ai.consent.effective().label()
                            ));
                            if explain.clicked() {
                                self.wb.assistant.ask_later(explain_question(p));
                                ui.close();
                            }
                        }
                        let copy = ui.button("Copy message");
                        self.learn_row("issues.list", "Copy message", copy.rect);
                        if copy.clicked() {
                            ui.ctx().copy_text(p.message.clone());
                            ui.close();
                        }
                    });
                }
                for f in &layout_rows {
                    let text = flag_text(f);
                    let row = ui
                        .horizontal_top(|ui| {
                            row_triangle(ui, f.severity == novo_flags::Severity::Red, f.unchecked);
                            let width = ui.available_width();
                            ui.allocate_ui_with_layout(
                                egui::vec2(width, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| ui.selectable_label(false, text.clone()),
                            )
                            .inner
                        })
                        .inner;
                    self.learn_row("issues.list", &text, row.rect);
                    if row.clicked() {
                        locate = Some(f.clone());
                    }
                    row.context_menu(|ui| {
                        if ui.button("Go to").clicked() {
                            locate = Some(f.clone());
                            ui.close();
                        }
                        if ui.button("Copy message").clicked() {
                            ui.ctx().copy_text(text.clone());
                            ui.close();
                        }
                    });
                }
                // The empty space under the list has its own menu: the
                // filters and all messages at once.
                // A fixed strip: filling the whole height left a list of one or none as tall as the
                // panel and put "Waived (n)" far below it (walk RW-122).
                let rest = 32.0;
                let (_, space) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), rest),
                    egui::Sense::click(),
                );
                space.context_menu(|ui| {
                    for (i, name) in ["errors", "warnings", "infos"].into_iter().enumerate() {
                        let shown = filter[i];
                        if ui.selectable_label(shown, format!("Show {name}")).clicked() {
                            toggle = Some(i);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            !problems.is_empty() || !layout_rows.is_empty(),
                            egui::Button::new("Copy all shown"),
                        )
                        .clicked()
                    {
                        let mut all: Vec<String> =
                            problems.iter().map(|(_, p)| p.message.clone()).collect();
                        all.extend(layout_rows.iter().map(flag_text));
                        ui.ctx().copy_text(all.join("\n"));
                        ui.close();
                    }
                });
            });
        if let Some(i) = toggle {
            self.wb.issue_ui.filter[i] ^= true;
        }
        if let Some(i) = fix_now {
            self.fix_problem(i);
        }
        self.waived_list(ui);
        if let Some(hint) = problem_keys(&self.wb.keymap) {
            ui.weak(hint);
        }
        if let Some(i) = go {
            self.go_problem(i);
        }
        let located = locate.is_some();
        if let Some(f) = locate {
            self.locate_on_plate(&f);
        }
        go.is_some() || located
    }

    /// How complete the project is, folded above the list. A line that has problems behind it
    /// puts them in the search when clicked.
    fn health_section(&mut self, ui: &mut egui::Ui) {
        let waived = self.waived().len();
        let problems = self.shown_problems().to_vec();
        let cabinet = self.layout_counts();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let lines = project_health::health(project, &problems, waived, cabinet);
        let mut search = None;
        egui::CollapsingHeader::new("Project health")
            .id_salt("project_health")
            .show(ui, |ui| {
                for line in &lines {
                    match &line.search {
                        Some(words) => {
                            if ui.link(&line.text).on_hover_text("Show these").clicked() {
                                search = Some(words.clone());
                            }
                        }
                        None => {
                            ui.label(&line.text);
                        }
                    }
                }
            });
        if let Some(words) = search {
            self.show_these(words);
        }
    }

    /// Searches the list for what a Project health line counts.
    pub(super) fn show_these(&mut self, words: String) {
        // Nothing else may hide them: every severity, every page, the whole project.
        self.wb.issue_ui.filter = [true; 3];
        self.wb.issue_ui.this_page = false;
        self.wb.issue_ui.plate_only = None;
        self.wb.issue_ui.search = words;
    }

    /// The search field and the grouping of the Problems list.
    fn problem_tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.wb.issue_ui.search)
                    .id(egui::Id::new("problem_search"))
                    .hint_text("Search")
                    .desired_width((ui.available_width() - 130.0).max(90.0)),
            );
            self.anchor("issues.search", search.rect, "Search problems");
            self.problem_search_keys(ui, &search);
            let groups = problem_groups::GroupBy::ALL
                .map(|by| (by, format!("By {}", by.label().to_lowercase())));
            novo_theme::kit::dropdown_of_sized(
                ui,
                "issues_group",
                &mut self.wb.issue_ui.group,
                &groups,
                120.0,
            );
            ui.checkbox(&mut self.wb.issue_ui.this_page, "This page")
                .on_hover_text("Only the problems of the page on screen");
            let shown_for = std::time::Duration::from_secs(3);
            let just = self
                .wb
                .issue_ui
                .copied_at
                .is_some_and(|at| shown_for.checked_sub(at.elapsed()).is_some());
            if just {
                ui.ctx().request_repaint_after(shown_for);
            }
            let copy = ui
                .button(if just { "Copied" } else { "Copy list" })
                .on_hover_text("The rows as shown, with severity and page, for a sheet or a mail");
            if copy.clicked() {
                self.wb.issue_ui.copy_asked = true;
            }
        });
    }

    /// Enter in the search box goes to the first problem found, again for the
    /// next one.
    fn problem_search_keys(&mut self, ui: &egui::Ui, search: &egui::Response) {
        if search.changed() {
            self.wb.issue_ui.at = None;
        }
        if search.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !self.wb.issue_ui.search.trim().is_empty()
        {
            search.request_focus();
            self.learn_command("check.next_problem");
            self.step_problem(true);
        }
    }

    /// Whether the list shows its search and grouping: a long one does, and so does one
    /// that is already narrowed.
    fn list_has_tools(&self, rows: usize) -> bool {
        rows >= problem_groups::TOOLS_FROM
            || !self.wb.issue_ui.search.is_empty()
            || self.wb.issue_ui.this_page
    }

    /// The page "This page" narrows the list to, when it is ticked.
    fn this_page(&self) -> Option<PageId> {
        self.current_page().filter(|_| self.wb.issue_ui.this_page)
    }

    /// For each shown problem, whether it stands on `page`. Worked out once for a drawing
    /// and its results: on 600 pages it takes longer than a frame.
    fn stands_on(&mut self, page: PageId) -> &[bool] {
        let problems = self.shown_problems();
        let results = (problems.as_ptr() as usize, problems.len());
        let revision = self
            .backend
            .document()
            .map_or(0, |d| d.project().revision());
        let key = (revision, page, results.0, results.1);
        if self.wb.issue_ui.here.as_ref().is_none_or(|h| h.0 != key) {
            let problems = self.shown_problems().to_vec();
            let here = match self.backend.document().map(|d| d.project()) {
                Some(project) => problems
                    .iter()
                    .map(|p| problem_groups::on_page(project, p, Some(page)))
                    .collect(),
                None => Vec::new(),
            };
            self.wb.issue_ui.here = Some((key, here));
        }
        self.wb.issue_ui.here.as_ref().map_or(&[], |h| &h.1)
    }

    /// The problems as the list shows them (chips, search, This page, grouping and its
    /// order), each with its heading, and how many the chips let through. F8 walks these.
    pub(super) fn listed_problems(&mut self) -> (usize, Vec<(String, usize, Problem)>) {
        let filter = self.wb.issue_ui.filter;
        let mut rows = by_severity(self.shown_problems());
        rows.retain(|(_, p)| filter[severity_rank(p.severity)]);
        let all = rows.len();
        let search = self.wb.issue_ui.search.clone();
        rows.retain(|(_, p)| problem_groups::matches(p, &search));
        if let Some(page) = self.this_page() {
            let here = self.stands_on(page);
            rows.retain(|(i, _)| here.get(*i) == Some(&true));
        }
        // With no grouping box there are no groups.
        let grouped = self.list_has_tools(all + self.cabinet_rows_behind_the_chips());
        (all, self.group_problems(rows, grouped))
    }

    /// The Cabinet's flags the chips (or the Cabinet's own count) ask for.
    fn flags_behind_the_chips(&self) -> Vec<novo_flags::Flag> {
        let filter = self.wb.issue_ui.filter;
        let plate_only = self.wb.issue_ui.plate_only.as_ref();
        let mut flags: Vec<novo_flags::Flag> = self
            .wb
            .flags
            .store
            .list_where(false, |f| {
                (match plate_only {
                    Some(ids) => ids.contains(&f.id),
                    None => f.source == novo_flags::Source::Layout,
                }) && filter[usize::from(f.severity != novo_flags::Severity::Red)]
            })
            .into_iter()
            .cloned()
            .collect();
        flags.sort_by_key(|f| f.severity.rank());
        flags
    }

    fn cabinet_rows_behind_the_chips(&self) -> usize {
        self.flags_behind_the_chips().len()
    }

    /// The Cabinet's flags the list shows. A plate is on no drawing page, so This page
    /// hides them, except when the Cabinet's count asked for exactly them.
    pub(super) fn listed_flags(&self) -> Vec<novo_flags::Flag> {
        if self.wb.issue_ui.this_page && self.wb.issue_ui.plate_only.is_none() {
            return Vec::new();
        }
        let mut flags = self.flags_behind_the_chips();
        flags.retain(|f| {
            problem_groups::has_words(
                &format!("{} cabinet", flag_text(f)),
                &self.wb.issue_ui.search,
            )
        });
        flags
    }

    /// The rows shown, as the table "Copy list" puts on the clipboard.
    pub(super) fn problem_table(&mut self) -> String {
        let mut rows = self.listed_problems().1;
        if self.wb.issue_ui.plate_only.is_some() {
            rows.clear();
        }
        let flags: Vec<(&str, String)> = self
            .listed_flags()
            .iter()
            .map(|f| {
                let word = match f.severity {
                    novo_flags::Severity::Red => "Error",
                    novo_flags::Severity::Yellow => "Warning",
                };
                (word, flag_text(f))
            })
            .collect();
        let here = self.this_page();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return String::new();
        };
        let drawing = rows.iter().map(|(_, _, p)| {
            (
                severity_word(p.severity),
                p.message.as_str(),
                problem_groups::page_heading(project, here.or(p.page)),
            )
        });
        let cabinet = flags
            .iter()
            .map(|(word, text)| (*word, text.as_str(), "Cabinet".to_owned()));
        problem_groups::as_table(drawing.chain(cabinet))
    }

    /// The rows under their headings, per the chosen grouping.
    fn group_problems(
        &mut self,
        rows: Vec<(usize, Problem)>,
        grouped: bool,
    ) -> Vec<(String, usize, Problem)> {
        let by = if grouped {
            self.wb.issue_ui.group
        } else {
            problem_groups::GroupBy::Severity
        };
        // Under "This page" a problem of several pages is listed as this page's.
        let here = self.this_page();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return rows
                .into_iter()
                .map(|(i, p)| (String::new(), i, p))
                .collect();
        };
        let pages: Vec<PageId> = project.pages_in_order().iter().map(|p| p.id).collect();
        problem_groups::arrange(rows, by, &pages, |p| match by {
            problem_groups::GroupBy::Page => problem_groups::page_heading(project, here.or(p.page)),
            _ => p.kind.label().to_owned(),
        })
    }

    /// A soft highlight on the row of the problem just chosen (a click or
    /// F8), so the eye finds it in the list; it also scrolls into view. Off
    /// with Reduce motion: the row is only scrolled to.
    fn problem_flash(&mut self, ui: &egui::Ui, index: usize, row: &egui::Response) {
        let Some((at, chosen, revision, scrolled)) = self.wb.issue_ui.flash else {
            return;
        };
        if at != index {
            return;
        }
        let now_revision = self
            .backend
            .document()
            .map_or(0, |doc| doc.project().revision());
        // A choice nobody saw (F8 with the list closed) must not fire later.
        let Some(age) = flash_age(chosen.elapsed().as_secs_f64(), revision, now_revision) else {
            self.wb.issue_ui.flash = None;
            return;
        };
        if !scrolled {
            row.scroll_to_me(None);
            self.wb.issue_ui.flash = Some((at, chosen, revision, true));
        }
        if super::motion::clock(ui.ctx(), self.settings.reduce_motion).is_none() {
            return;
        }
        let hold = crate::control::hold_cues();
        let strength = super::motion::flash_strength(if hold { 0.05 } else { age });
        let pal = crate::theme::ui_palette();
        let alpha = (strength * super::motion::FLASH_PEAK_ALPHA) as u8;
        ui.painter().rect_filled(
            row.rect,
            ui.visuals().widgets.inactive.corner_radius,
            novo_theme::data::with_alpha(pal.info, alpha),
        );
        if !hold {
            ui.ctx()
                .request_repaint_after(super::motion::frame_spacing(ui.ctx()));
        }
    }

    /// The reason field of a problem being waived.
    fn waive_form(&mut self, ui: &mut egui::Ui) {
        let Some((index, mut reason)) = self.wb.issue_ui.waiving.take() else {
            return;
        };
        let Some(problem) = self.shown_problems().get(index).cloned() else {
            return;
        };
        ui.group(|ui| {
            ui.label(format!("Waive: {}", problem.message));
            let field = ui.add(
                egui::TextEdit::singleline(&mut reason)
                    .hint_text("Why this is acceptable")
                    .desired_width(f32::INFINITY),
            );
            self.anchor("issues.waive_reason", field.rect, "Reason");
            if std::mem::take(&mut self.wb.issue_ui.waive_focus) {
                field.request_focus();
            }
            if self.wb.issue_ui.waiver_date.is_empty() {
                self.wb.issue_ui.waiver_date = crate::app::revisions::today();
            }
            // One row each at a usable width: By and Date side by side shrank to a few
            // characters in a narrow pane ("2026-" cut off).
            let box_width = (ui.available_width() - 70.0).clamp(140.0, 360.0);
            egui::Grid::new("waive_who_when")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("By");
                    let by = ui.add(
                        egui::TextEdit::singleline(&mut self.wb.issue_ui.waiver_author)
                            .hint_text("Name or initials")
                            .desired_width(box_width),
                    );
                    let by_rect = by.rect;
                    // The last name is still there: a new one typed over it
                    // replaces it instead of running on after it.
                    if by.gained_focus()
                        && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), by.id)
                    {
                        let end = self.wb.issue_ui.waiver_author.chars().count();
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(end),
                            )));
                        state.store(ui.ctx(), by.id);
                    }
                    by.on_hover_text("Saved in the project file and printed in the report");
                    self.anchor("issues.waive_author", by_rect, "Waiver author");
                    ui.end_row();
                    ui.label("Date");
                    let date = ui.add(
                        egui::TextEdit::singleline(&mut self.wb.issue_ui.waiver_date)
                            .desired_width(box_width),
                    );
                    self.anchor("issues.waive_date", date.rect, "Waiver date");
                    ui.end_row();
                });
            ui.weak("The name is saved in the project file.");
            let measure = ui.add(
                egui::TextEdit::singleline(&mut self.wb.issue_ui.waiver_measure)
                    .hint_text("Compensating measure, if any")
                    .desired_width(f32::INFINITY),
            );
            self.anchor("issues.waive_measure", measure.rect, "Compensating measure");
            let mut keep = true;
            ui.horizontal(|ui| {
                let ready = !reason.trim().is_empty();
                let waive = ui.add_enabled(ready, egui::Button::new("Waive"));
                self.anchor("issues.waive", waive.rect, "Waive");
                if waive.clicked() {
                    keep = false;
                    let Some(doc) = self.backend.document_mut() else {
                        return;
                    };
                    let record = novo_checks::WaiverRecord {
                        reason: reason.clone(),
                        author: self.wb.issue_ui.waiver_author.clone(),
                        date: self.wb.issue_ui.waiver_date.clone(),
                        measure: self.wb.issue_ui.waiver_measure.clone(),
                    };
                    match doc.transact("Waive problem", |tx| {
                        novo_checks::waive_with(tx, &problem, &record).map(|_| ())
                    }) {
                        Ok(((), changes)) => {
                            self.changed_outside_canvas(&changes);
                            self.learn_signal("problem_waived");
                        }
                        Err(e) => {
                            self.message(Level::Error, format!("Could not waive the problem: {e}"))
                        }
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
            if !keep {
                self.wb.issue_ui.waiver_date.clear();
                self.wb.issue_ui.waiver_measure.clear();
            }
            if keep {
                self.wb.issue_ui.waiving = Some((index, std::mem::take(&mut reason)));
            }
        });
    }

    /// The waived problems with their reasons; Restore brings one back.
    fn waived_list(&mut self, ui: &mut egui::Ui) {
        let waived = self.waived();
        if waived.is_empty() {
            return;
        }
        let mut restore = None;
        let header = egui::CollapsingHeader::new(format!("Waived ({})", waived.len()));
        let shown = header.show(ui, |ui| {
            for w in waived.iter() {
                ui.label(&w.problem.message);
                let button = ui.small_button("Restore");
                self.anchor("issues.restore", button.rect, "Restore");
                if button.clicked() {
                    restore = Some(w.waiver);
                }
                // The reason wraps under the button: cut to one line it read "Quote still o..."
                // (walk RW-122); the whole record is also on hover.
                let detail = w.record.detail();
                let text = if detail.is_empty() {
                    format!("Reason: {}", w.reason)
                } else {
                    format!("Reason: {} ({detail})", w.reason)
                };
                ui.add(egui::Label::new(egui::RichText::new(&text).weak()).wrap())
                    .on_hover_text(text);
            }
        });
        self.learn_row(
            "issues.list",
            &format!("Waived ({})", waived.len()),
            shown.header_response.rect,
        );
        if let Some(id) = restore
            && let Some(doc) = self.backend.document_mut()
        {
            match doc.transact("Restore problem", |tx| tx.remove(id)) {
                Ok(((), changes)) => {
                    self.changed_outside_canvas(&changes);
                    self.learn_signal("waiver_restored");
                }
                Err(e) => self.message(Level::Error, format!("Could not restore: {e}")),
            }
        }
    }

    /// Shows the outline in Issues mode. With `toggle`, a second request
    /// while the unpinned flyout already shows the issues closes it.
    pub(super) fn show_issues(&mut self, toggle: bool) {
        self.wb.issue_ui.plate_only = None;
        let showing = self.outline_mode == super::OutlineMode::Issues;
        self.wb.issue_ui.outline_asked = true;
        self.outline_mode = super::OutlineMode::Issues;
        if !self.outline_pinned() {
            self.outline_open = !(toggle && showing && self.outline_open);
        }
    }

    /// Whether the last repair is long enough ago: the rows move up after one, and the second
    /// press of a double click would repair the row that arrives under the pointer.
    pub(super) fn repairs_rested(&self) -> bool {
        self.wb
            .issue_ui
            .repaired_at
            .is_none_or(|at| at.elapsed() >= std::time::Duration::from_millis(600))
    }

    /// Runs the one-click repair of problem `index` as one undo step.
    pub(super) fn fix_problem(&mut self, index: usize) {
        if !self.repairs_rested() {
            return;
        }
        let Some(problem) = self.shown_problems().get(index).cloned() else {
            return;
        };
        let Some(fix) = self
            .backend
            .document()
            .and_then(|d| novo_checks::quick_fix(d.project(), &problem))
        else {
            return;
        };
        match self.execute(fix.command) {
            Some(Ok(_)) => {
                self.wb.issue_ui.repaired_at = Some(std::time::Instant::now());
                self.message(
                    Level::Info,
                    format!("Repaired with \"{}\". Undo takes it back.", fix.label),
                );
            }
            Some(Err(e)) => self.message(
                Level::Error,
                format!("The repair \"{}\" failed: {e}", fix.label),
            ),
            None => {}
        }
    }

    /// "Use the PE block": every PE terminal ordered as the blue feed-through
    /// block gets the green-yellow one, as one undo step.
    pub(super) fn use_pe_block(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Use the PE terminal block", novo_checks::use_pe_block) {
            Ok((changed, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("{changed} PE terminals now order 3044092 (UT 2,5-PE)"),
                );
            }
            Err(e) => self.message(Level::Error, format!("Could not change the block: {e}")),
        }
    }

    /// "Use larger terminal blocks": every terminal with a block too small for
    /// its conductor or protective device gets one that holds it, as one undo
    /// step.
    pub(super) fn use_larger_blocks(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Use larger terminal blocks", novo_checks::use_larger_blocks) {
            Ok((0, _)) => self.message(
                Level::Error,
                "No block in the catalogue holds that: land the conductor on the device",
            ),
            Ok((changed, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("{changed} terminals now have a larger block: check the rail has room"),
                );
            }
            Err(e) => self.message(Level::Error, format!("Could not change the blocks: {e}")),
        }
    }

    /// "Convert to 3-pole" on a one-pole contact in a three-phase feed: the
    /// device's contacts become one 3-pole power contact symbol, tag and
    /// wires kept, as one undo step.
    pub(super) fn convert_power_contacts(&mut self, index: usize, overload: bool) {
        let Some(problem) = self.shown_problems().get(index).cloned() else {
            return;
        };
        let Some(library) = self.library() else {
            return;
        };
        let numbering = novo_editor::naming::Numbering::default();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let Some(first) = problem.at.iter().find_map(|id| match id {
            AnyId::Symbol(s) => project.symbol(*s),
            _ => None,
        }) else {
            return;
        };
        let (Some(device), page) = (first.device(), first.page) else {
            return;
        };
        let contacts = novo_editor::edit::pole_candidates(project, device, page);
        let id = if overload {
            novo_editor::edit::overload_relay_id(&first.symbol.0)
        } else {
            novo_editor::edit::power_contacts_id(&first.symbol.0)
        };
        let Some(target) = library.get(id).cloned() else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Convert to 3-pole contacts", |tx| {
            novo_editor::edit::to_poles(tx, &contacts, &target, numbering)
        }) {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    if overload {
                        "Converted to a 3-pole overload relay"
                    } else {
                        "Converted to a 3-pole power contact"
                    },
                );
            }
            Err(e) => self.message(Level::Error, format!("Could not convert: {e}")),
        }
    }

    /// Sends problem `index` to Ask Claude (when the assistant is on).
    pub(super) fn explain_problem(&mut self, index: usize) {
        if let Some(p) = self.shown_problems().get(index).cloned() {
            self.wb.assistant.ask_later(explain_question(&p));
        }
    }

    /// The row F8 goes to in a list of `n`, after the one it went to last.
    fn next_row(&mut self, n: usize, forward: bool) -> usize {
        let at = match (self.wb.issue_ui.at, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            // The list may have been narrowed since the last step.
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i % n + n - 1) % n,
        };
        self.wb.issue_ui.at = Some(at);
        at
    }

    pub(super) fn step_problem(&mut self, forward: bool) {
        self.reveal_problems();
        // Another list than the last step walked starts again.
        let ui = &self.wb.issue_ui;
        let page = self.current_page().filter(|_| ui.this_page);
        let walked = (
            ui.filter,
            ui.group,
            page,
            ui.search.clone(),
            ui.plate_only.clone(),
        );
        if self.wb.issue_ui.walked.as_ref() != Some(&walked) {
            self.wb.issue_ui.walked = Some(walked);
            self.wb.issue_ui.at = None;
        }
        // F8 walks what the list shows, in its order.
        let narrowed = self.wb.issue_ui.this_page
            || self.wb.issue_ui.plate_only.is_some()
            || !self.wb.issue_ui.search.trim().is_empty()
            || self.wb.issue_ui.filter != [true; 3];
        let order: Vec<usize> = self
            .listed_problems()
            .1
            .into_iter()
            .filter(|(_, _, p)| jumpable(p))
            .map(|(_, i, _)| i)
            .collect();
        // The drawing's rows, then the Cabinet's. Nothing of the drawing is shown with one
        // plate's problems.
        let drawing = if self.wb.issue_ui.plate_only.is_some() {
            0
        } else {
            order.len()
        };
        let flags = self.listed_flags();
        let n = drawing + flags.len();
        if n == 0 {
            // With the checks off nothing was looked at, so "No problems" would be a claim.
            self.message(
                Level::Info,
                if self.learn.quiet_checks() {
                    CHECKS_OFF
                } else if narrowed {
                    "No problem in what the Problems list shows"
                } else {
                    "No problems on the drawing"
                },
            );
            // Nothing to jump to: a lesson step that waits for the jump must not tick (F23-2).
            self.learn_command_failed(if forward {
                "check.next_problem"
            } else {
                "check.previous_problem"
            });
            return;
        }
        let at = self.next_row(n, forward);
        if at < drawing {
            self.go_problem(order[at]);
        } else {
            let flag = &flags[at - drawing];
            self.message(Level::Info, flag_text(flag));
            self.locate_on_plate(flag);
        }
    }

    /// Opens the Problems list at the row of problem `index` and flashes it,
    /// without moving the drawing (a marker's "Show in list").
    pub(super) fn show_in_problem_list(&mut self, index: usize) {
        self.reveal_problems();
        // A search, This page, a plate or a chip can hide the very row asked for.
        let listed = self.listed_problems().1.iter().any(|r| r.1 == index);
        if !listed || self.wb.issue_ui.plate_only.is_some() {
            let ui = &mut self.wb.issue_ui;
            ui.search.clear();
            ui.this_page = false;
            ui.plate_only = None;
            ui.filter = [true; 3];
        }
        self.learn_command("check.problems");
        self.show_issues(false);
        let revision = self
            .backend
            .document()
            .map_or(0, |doc| doc.project().revision());
        self.wb.issue_ui.flash = Some((index, std::time::Instant::now(), revision, false));
        self.wb.issue_ui.unfold = Some(index);
    }

    pub(super) fn go_problem(&mut self, index: usize) {
        if let Some(problem) = self.shown_problems().get(index).cloned() {
            self.go_to_problem(index, problem);
        }
    }

    /// Goes to `problem`, number `index` of the list.
    pub(super) fn go_to_problem(&mut self, index: usize, mut problem: Problem) {
        // Under "This page" the jump stays here, at the problem's object on this page.
        if let Some(here) = self.this_page()
            && problem.page != Some(here)
            && let Some(project) = self.backend.document().map(|d| d.project())
            && problem_groups::on_page(project, &problem, Some(here))
        {
            stand_on(project, &mut problem, here);
        }
        self.message(Level::Info, problem.message.clone());
        let revision = self
            .backend
            .document()
            .map_or(0, |doc| doc.project().revision());
        self.wb.issue_ui.flash = Some((index, std::time::Instant::now(), revision, false));
        self.wb.issue_ui.unfold = Some(index);
        let Some(page) = problem.page else {
            // A problem of a mounting plate has no page: go to the plate.
            if let Some(draft) = super::flags::draft(&problem) {
                let flag = novo_flags::Flag::from_draft(draft);
                if super::cabinet::flags::is_plate_flag(&flag) {
                    self.locate_on_plate(&flag);
                }
            }
            return;
        };
        // The first symbol drawn on that page: a contact may be there and the coil not.
        let symbol = self.backend.document().and_then(|d| {
            problem.at.iter().find_map(|id| match id {
                AnyId::Symbol(s) => d.project().symbol(*s).filter(|x| x.page == page),
                _ => None,
            })
        });
        let symbol = symbol.map(|s| s.id);
        // A strip's "terminals N have no part" lands on N, not on the strip's first terminal
        // (FW-63). The marks stay: a waiver is stored against them. Under "This page" it is
        // an N drawn here, or else the jump stays at the strip's symbol here.
        let narrowed = self.this_page();
        let project = self.backend.document().map(|d| d.project());
        let (page, symbol) = project
            .and_then(|project| {
                problem_groups::bare_terminals(project, &problem)
                    .find(|(p, _)| narrowed.is_none_or(|here| *p == here))
            })
            .map_or((page, symbol), |(page, s)| (page, Some(s)));
        // No symbol of it on the page: select its wire there.
        let wire = project
            .filter(|_| symbol.is_none())
            .and_then(|p| problem_groups::wire_on(p, &problem, page));
        self.jump(Place { page, symbol }, true);
        if let Some(wire) = wire {
            self.wb.jump.item = Some((page, wire));
        }
        self.wb.issue_ui.jumped = symbol.map(|s| (problem.message.clone(), s));
        // A problem that names several symbols (a tag used twice) selects
        // every one of them on the page it opened.
        let here: Vec<AnyId> = self
            .backend
            .document()
            .map(|doc| {
                problem
                    .at
                    .iter()
                    .filter(|id| match id {
                        AnyId::Symbol(s) => {
                            doc.project().symbol(*s).is_some_and(|x| x.page == page)
                        }
                        _ => false,
                    })
                    .copied()
                    .collect()
            })
            .unwrap_or_default();
        if here.len() > 1 {
            self.wb.jump.items = Some((page, here));
        }
    }
}

/// `problem` as it stands on `page`: its first object drawn there comes first.
pub(super) fn stand_on(project: &Project, problem: &mut Problem, page: PageId) {
    let here = problem.at.iter().find_map(|id| {
        let symbols = match *id {
            AnyId::Symbol(s) => project.symbol(s).into_iter().collect(),
            AnyId::Device(d) => project.symbols_of_device(d),
            AnyId::Terminal(t) => project.symbols_of_terminal(t),
            _ => Vec::new(),
        };
        symbols.into_iter().find(|s| s.page == page).map(|s| s.id)
    });
    if let Some(symbol) = here {
        problem.at.retain(|id| *id != AnyId::Symbol(symbol));
        problem.at.insert(0, AnyId::Symbol(symbol));
    }
    problem.page = Some(page);
}

/// F8 can go there: a page of the drawing, or a spot on a mounting plate.
fn jumpable(p: &Problem) -> bool {
    p.page.is_some()
        || super::flags::draft(p).is_some_and(|draft| {
            super::cabinet::flags::is_plate_flag(&novo_flags::Flag::from_draft(draft))
        })
}

/// The standard a design-check finding comes from (`IEC 60204-1`, `NFPA 79`,
/// `UL 508A`), for the Issues row; none for any other kind of problem.
pub(super) fn standard_label(p: &Problem) -> Option<&'static str> {
    if p.kind != novo_checks::ProblemKind::Standard {
        return None;
    }
    novo_checks::standards::rule(p.rule?).map(|r| r.set.short())
}

/// "1 warning", "0 warnings": the filter chip's text.
fn chip_text(count: usize, name: &str) -> String {
    format!("{count} {name}{}", if count == 1 { "" } else { "s" })
}

/// Seconds since a problem was chosen, or `None` once the choice is stale:
/// the highlight has run out or the project changed since, so the index may
/// now name another problem.
fn flash_age(elapsed: f64, chosen_revision: u64, revision: u64) -> Option<f64> {
    (chosen_revision == revision && elapsed < super::motion::FLASH_SECS).then_some(elapsed)
}

/// The problems with their indexes: errors first, then warnings, then infos, each in check
/// order. In check order F8 after adding a breaker stopped on an info about a cable instead
/// of the breaker's warning.
fn by_severity(problems: &[Problem]) -> Vec<(usize, Problem)> {
    let mut rows: Vec<(usize, Problem)> = problems.iter().cloned().enumerate().collect();
    rows.sort_by_key(|(_, p)| severity_rank(p.severity));
    rows
}

/// The warning triangle in front of a row, in a square of its own.
fn row_triangle(ui: &mut egui::Ui, red: bool, unchecked: bool) {
    let (slot, _) = ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::hover());
    let palette = novo_theme::Palette::of(ui);
    novo_theme::widgets::flag_triangle(ui.painter(), slot.center(), 15.0, red, unchecked, palette);
}

/// A Cabinet flag as its row says it.
fn flag_text(f: &novo_flags::Flag) -> String {
    format!("{}: {}", f.title, f.detail.0.join(" "))
}

fn severity_word(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Info => "Info",
    }
}

/// The filter slot and sort order of a severity.
/// The hint under the Problems list: the keys that step through problems, as
/// the keymap has them now; `None` when neither has a key.
fn problem_keys(keymap: &novo_workflow::keymap::Keymap) -> Option<String> {
    let parts: Vec<String> = [
        ("check.next_problem", "next"),
        ("check.previous_problem", "previous"),
    ]
    .iter()
    .filter_map(|(id, what)| Some(format!("{} {what}", keymap.shortcut_text(id)?)))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod problem_key_tests {
    #[test]
    fn the_hint_uses_the_keymap() {
        let keymap = novo_workflow::keymap::Keymap::workflow();
        assert_eq!(
            super::problem_keys(&keymap).as_deref(),
            Some("F8 next · Shift+F8 previous")
        );
    }
}

fn severity_rank(severity: Severity) -> usize {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

/// The question "Explain with Claude" sends for one design-check problem.
fn explain_question(p: &Problem) -> String {
    let rule = p
        .rule
        .map(|r| {
            if p.kind == novo_checks::ProblemKind::Emc {
                format!(" (EMC rule {r}, a design aid and not a test result)")
            } else {
                format!(" (standards rule {r})")
            }
        })
        .unwrap_or_default();
    format!(
        "KoperCAD's design check reports this {:?}{rule}: \"{}\"\n\nExplain in plain words why \
         it matters, how serious it really is, and what I would do about it. Look at the devices \
         it names if you are allowed to. This is your reading, not the program's verdict.",
        p.severity, p.message
    )
}

/// The label of the repair for a block that is too small.
pub(super) const LARGER_BLOCKS: &str = "Use larger terminal blocks";

/// Whether a row says a terminal block of the catalogue is too small for its
/// conductor or protective device.
pub(super) fn is_small_block(p: &novo_checks::Problem) -> bool {
    p.kind == novo_checks::ProblemKind::WireRange && p.message.contains("use a larger block")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_nobody_drew_goes_stale_with_time_and_with_edits() {
        assert_eq!(flash_age(0.2, 5, 5), Some(0.2));
        assert_eq!(flash_age(2.0, 5, 5), None, "too late");
        assert_eq!(flash_age(0.2, 5, 6), None, "the list changed");
    }
}

/// Whether the count of errors and warnings went from some to none.
fn issues_cleared(before: Option<usize>, now: usize) -> bool {
    before.is_some_and(|b| b > 0) && now == 0
}

#[cfg(test)]
mod jump_order_tests {
    use super::{by_severity, jumpable};
    use novo_checks::{Problem, ProblemKind, Severity};

    #[test]
    fn f8_goes_through_errors_then_warnings_then_infos_and_skips_what_is_not_drawn() {
        let problem = |severity, drawn: bool| {
            let mut p = Problem::new(ProblemKind::MissingPart, Vec::new(), String::new());
            p.severity = severity;
            p.page = drawn.then_some(novo_core::PageId(1));
            p
        };
        let problems = [
            problem(Severity::Info, true),
            problem(Severity::Warning, true),
            problem(Severity::Error, false),
            problem(Severity::Error, true),
            problem(Severity::Warning, true),
        ];
        let order: Vec<usize> = by_severity(&problems)
            .into_iter()
            .filter(|(_, p)| jumpable(p))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(order, [3, 1, 4, 0]);
    }
}

#[cfg(test)]
mod cleared_tests {
    use super::issues_cleared;

    #[test]
    fn only_a_drop_from_some_to_none_counts() {
        assert!(issues_cleared(Some(3), 0));
        assert!(!issues_cleared(Some(0), 0));
        assert!(!issues_cleared(None, 0));
        assert!(!issues_cleared(Some(3), 1));
        assert!(!issues_cleared(Some(0), 2));
    }
}

#[cfg(test)]
mod chip_tests {
    use super::chip_text;

    #[test]
    fn chips_are_pluralised() {
        assert_eq!(chip_text(0, "error"), "0 errors");
        assert_eq!(chip_text(1, "warning"), "1 warning");
        assert_eq!(chip_text(1, "info"), "1 info");
        assert_eq!(chip_text(14, "warning"), "14 warnings");
    }
}

#[cfg(test)]
mod standard_label_tests {
    use super::standard_label;
    use novo_checks::{Problem, ProblemKind};

    fn standard(rule: &'static str) -> Problem {
        let mut p = Problem::new(ProblemKind::Standard, vec![], "x".to_owned());
        p.rule = Some(rule);
        p
    }

    #[test]
    fn a_standards_row_names_its_standard() {
        assert_eq!(
            standard_label(&standard("iec60204.pe-colour")),
            Some("IEC 60204-1")
        );
        assert_eq!(
            standard_label(&standard("nfpa79.pe-colour")),
            Some("NFPA 79")
        );
        assert_eq!(
            standard_label(&standard("ul508a.sccr-adequate")),
            Some("UL 508A")
        );
        // Other kinds, and EMC rules, carry no label.
        let mut emc = Problem::new(ProblemKind::Emc, vec![], "x".to_owned());
        emc.rule = Some("EMC-01");
        assert_eq!(standard_label(&emc), None);
    }

    #[test]
    fn the_colour_hints_name_the_colours_each_standard_allows() {
        use novo_checks::standards::document::fix_hint;
        assert!(fix_hint("iec60204.neutral-colour").contains("blue"));
        assert!(fix_hint("nfpa79.neutral-colour").contains("white or grey"));
        assert!(fix_hint("nfpa79.pe-colour").contains("green or green-yellow"));
        assert!(fix_hint("iec60204.pe-colour").contains("green-yellow"));
    }
}

#[cfg(test)]
mod jump_tests {
    use super::{open_problems, problem_groups};
    use crate::app::gate1_tests::Drive;
    use novo_checks::ProblemKind;
    use novo_core::SymbolRole;

    /// FW-63: the example's "-X0 terminals N have no part" lands on N.
    #[test]
    fn a_strip_note_lands_on_the_terminal_without_a_part() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(dir.path());
        d.app.open_example();
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        let problem = open_problems(project)
            .into_iter()
            .find(|p| p.message.contains("terminals N have no part"))
            .expect("the example has the note");
        assert_eq!(problem.kind, ProblemKind::MissingPart);
        let (_, landed) = problem_groups::bare_terminals(project, &problem)
            .next()
            .unwrap();
        let SymbolRole::Terminal { terminals } = &project.symbol(landed).unwrap().role else {
            panic!("a terminal symbol")
        };
        assert_eq!(project.terminal(terminals[0]).unwrap().name, "N");
    }
}
