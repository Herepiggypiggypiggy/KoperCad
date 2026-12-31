//! Drawing check: the `check.drawing` command. A window that lists what makes the drawing hard to
//! read, page by page: parts or texts over each other, wires through parts, slanted wires, parts
//! off the sheet or the grid, pages without a title. A click shows the place; the buttons of a
//! page run the command that repairs it. These are matters of looks: the Problems list has the
//! electrical ones. The work is `novo_editor::look_check` and `novo_canvas::text_audit`.
//!
//! Where the user finds it: Check > Drawing check, or Ctrl+K "drawing check".

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui;
use novo_canvas::text_audit;
use novo_core::{AnyId, PageId, Project};
use novo_editor::Catalog;
use novo_editor::look_check::{Finding, Look, Remedy, check_page};
use novo_symbols::Library;
use novo_theme::widgets;

use super::NovoApp;
use super::page_picture::scene_of;

/// The time a frame may spend on looking at pages.
const BUDGET: Duration = Duration::from_millis(25);

/// The Drawing check window while it is open.
pub(crate) struct DrawingCheck {
    whole: bool,
    /// The project's revision and the page (or the whole project) the list is for.
    seen: Option<(u64, Option<PageId>)>,
    left: VecDeque<PageId>,
    pub(super) findings: Vec<Finding>,
}

/// What there is to say about one page: the drawing and its texts.
fn look_at(
    project: &Project,
    catalog: &Catalog,
    library: Option<&Library>,
    page: PageId,
) -> Vec<Finding> {
    let mut out = check_page(project, catalog, page, novo_symbols::GRID);
    if project
        .page(page)
        .is_none_or(|p| matches!(p.kind, novo_core::PageKind::Generated { .. }))
    {
        return out;
    }
    let scene = scene_of(project, page, library);
    let audit = text_audit::audit(scene.scene());
    let words = |t: &str| t.replace('\n', " ");
    let mut add = |look, items: Vec<novo_canvas::ItemId>, text: String| {
        let mut ids: Vec<AnyId> = items.iter().filter_map(|i| scene.model_id(*i)).collect();
        ids.retain(|id| !matches!(id, AnyId::Page(_)));
        ids.dedup();
        out.push(Finding {
            page,
            look,
            ids,
            text,
        });
    };
    for c in &audit.text_on_text {
        let other = c.other.as_ref().map_or("", |o| &o.text);
        let text = format!("{} runs into {}", words(&c.label.text), words(other));
        add(Look::TextHidden, vec![c.label.item, c.other_item], text);
    }
    for (list, what) in [
        (&audit.text_on_ink, "a part"),
        (&audit.text_on_wire, "a wire"),
    ] {
        for c in list {
            let text = format!("{} runs into {what}", words(&c.label.text));
            add(Look::TextHidden, vec![c.label.item, c.other_item], text);
        }
    }
    for c in &audit.outside_sheet {
        let text = format!("{} is outside the sheet", words(&c.label.text));
        add(Look::TextOffSheet, vec![c.label.item], text);
    }
    out.sort_by_key(|f| f.look);
    out
}

/// The button for a remedy: its words and the command behind it.
fn button(remedy: Remedy) -> Option<(&'static str, &'static str)> {
    match remedy {
        Remedy::TidyPage => Some(("Tidy page...", "draw.tidy_page")),
        Remedy::TidyRoutes => Some(("Tidy routes", "draw.tidy")),
        Remedy::SnapToGrid => Some(("Snap to grid", "edit.snap_to_grid")),
        Remedy::TitlePage => Some(("Give a title", "page.rename")),
        Remedy::LocationFrame => Some(("Location frames...", "edit.location_frame")),
        Remedy::Replace => Some(("Find and replace...", "edit.find_replace")),
        Remedy::ByHand => None,
    }
}

impl NovoApp {
    pub(super) fn toggle_drawing_check(&mut self) {
        if self.wb.engineering.drawing_check.take().is_none() {
            self.wb.engineering.drawing_check = Some(DrawingCheck {
                whole: false,
                seen: None,
                left: VecDeque::new(),
                findings: Vec::new(),
            });
        }
    }

    pub(super) fn drawing_check_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.drawing_check.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let scope = if win.whole { None } else { self.current_page };
        let key = (project.revision(), scope);
        if win.seen != Some(key) {
            win.seen = Some(key);
            win.findings.clear();
            win.left = match (win.whole, scope) {
                (true, _) => project.pages_in_order().iter().map(|p| p.id).collect(),
                (false, page) => page.into_iter().collect(),
            };
        }
        let began = Instant::now();
        while began.elapsed() < BUDGET
            && let Some(page) = win.left.pop_front()
        {
            let found = look_at(project, self.editor_catalog(), self.library(), page);
            win.findings.extend(found);
        }
        if !win.left.is_empty() {
            ctx.request_repaint();
        }

        let mut open = true;
        let mut show: Option<(PageId, Vec<AnyId>)> = None;
        let mut run: Option<(PageId, &'static str)> = None;
        super::panel::dialog(ctx, "Drawing check", [440.0, 460.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Lists what makes the drawing hard to read. Click a line to see the place. The \
buttons under a page repair what can be repaired for you; the rest is moved by hand. The list \
follows the drawing while you work. Electrical faults are in Check > Problems.",
                );
                let mut whole = usize::from(win.whole);
                if widgets::segmented(ui, &mut whole, &["This page", "Whole project"]) {
                    win.whole = whole == 1;
                    win.seen = None;
                }
                ui.add_space(4.0);
                if !win.left.is_empty() {
                    ui.weak(format!("Looking, {} pages to go", win.left.len()));
                } else if win.findings.is_empty() {
                    ui.weak("Nothing found by this check. Part numbers and other automatic labels are not checked");
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for of_page in win.findings.chunk_by(|a, b| a.page == b.page) {
                            let page = of_page[0].page;
                            let Some(p) = project.page(page) else {
                                continue;
                            };
                            let mut heading = format!("Page {}", p.name);
                            if !p.title.is_empty() {
                                heading.push_str(&format!("  {}", p.title));
                            }
                            ui.push_id(page, |ui| {
                                ui.strong(format!("{heading}  ({})", of_page.len()));
                                ui.horizontal_wrapped(|ui| {
                                    let mut offered = Vec::new();
                                    for f in of_page {
                                        let Some((words, id)) = button(f.look.remedy()) else {
                                            continue;
                                        };
                                        if offered.contains(&id) {
                                            continue;
                                        }
                                        offered.push(id);
                                        if ui.button(words).clicked() {
                                            run = Some((page, id));
                                        }
                                    }
                                });
                                for group in of_page.chunk_by(|a, b| a.look == b.look) {
                                    ui.weak(group[0].look.title());
                                    for f in group {
                                        let row = egui::Button::selectable(false, &f.text);
                                        if ui.add(row.truncate()).clicked() {
                                            show = Some((page, f.ids.clone()));
                                        }
                                    }
                                }
                            });
                            ui.add_space(8.0);
                        }
                    });
            });
        if open {
            self.wb.engineering.drawing_check = Some(win);
        }
        if let Some((page, ids)) = show {
            self.show_page(page);
            if !ids.is_empty() {
                self.wb.jump.items = Some((page, ids));
            }
        }
        if let Some((page, id)) = run {
            self.show_page(page);
            // The buttons act on the page, not on what happens to be selected.
            if let Some(view) = self.canvas.schematic() {
                view.canvas.selection.clear();
            }
            self.run_command(ctx, id, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_editor::look_check::Look;

    #[test]
    fn the_list_follows_the_drawing() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let coil = d.place("coil", 80.0, 80.0);
        assert!(crate::app::workbench::app_runs("check.drawing"));
        d.app.run_command(&ctx, "check.drawing", None);
        d.frame();
        let off_grid = |d: &Drive| {
            let win = d.app.wb.engineering.drawing_check.as_ref().unwrap();
            win.findings.iter().any(|f| f.look == Look::OffGrid)
        };
        assert!(!off_grid(&d));
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("nudge", |tx| {
            tx.update::<novo_core::SymbolInstance>(coil, |s| s.placement.origin.x += 1.3)
        })
        .unwrap();
        d.frame();
        assert!(off_grid(&d));
        d.app.run_command(&ctx, "edit.snap_to_grid", None);
        d.frame();
        assert!(!off_grid(&d));
    }
}
