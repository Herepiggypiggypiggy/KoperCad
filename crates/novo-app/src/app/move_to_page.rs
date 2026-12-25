//! Move to page: the `edit.move_to_page` command. A window that asks for the page and shows what
//! goes along and what it looks like there; Move does it as one undo step and opens the page.
//! Wires that are cut continue through interruption points with the same name, so nothing is
//! disconnected. The work is `novo_editor::relocate`.
//!
//! Where the user finds it: Draw > Arrange > Move to page..., right-click a selection > Move to
//! page..., or Ctrl+K "move to page".

use eframe::egui;
use novo_core::{AnyId, Document, Page, PageId, PageKind, Project};
use novo_editor::relocate::{self, Circuit, Moved};

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// Where to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Page(PageId),
    /// A new page right after the one it is on.
    New,
}

/// What goes along with the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Take {
    /// Everything that is wired to it on its page.
    Circuit,
    Selected,
    /// Everything from its left edge to the end of the page.
    Onward,
}

const TAKES: [(Take, &str, &str); 3] = [
    (
        Take::Circuit,
        "The whole circuit",
        "Everything on this page that is wired to the selection",
    ),
    (
        Take::Selected,
        "Only the selection",
        "Just what is selected",
    ),
    (
        Take::Onward,
        "From here on",
        "The selection and everything right of its left edge: splits a page that is full",
    ),
];

/// What the move comes to, tried on a copy.
type Tried = Result<(Moved, PageId, Project), String>;

/// The Move to page window while it is open.
pub(crate) struct MoveToPage {
    seeds: Vec<AnyId>,
    pub(super) take: Take,
    pub(super) target: Target,
    /// The outcome for `(revision, take, target)`.
    pub(super) shown: Option<(u64, Take, Target, Circuit, Tried)>,
    pub(super) picture: PagePicture,
}

/// Moves `circuit` in `doc`; the page it ended up on.
fn carry_out(
    doc: &mut Document,
    catalog: &novo_editor::Catalog,
    circuit: &Circuit,
    target: Target,
) -> novo_core::Result<((Moved, PageId), novo_core::ChangeSet)> {
    doc.transact("Move to page", |tx| {
        let page = match target {
            Target::Page(page) => page,
            Target::New => {
                let from = circuit.page.and_then(|p| tx.project().page(p)).cloned();
                let (structure, title) = from
                    .as_ref()
                    .map(|p| (p.structure.clone(), p.title.clone()))
                    .unwrap_or_default();
                super::outline::tree::add_page(tx, &structure, &title, circuit.page)?
            }
        };
        Ok((relocate::relocate(tx, catalog, circuit, page)?, page))
    })
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The pages a circuit can go to, in order. A generated page is written again from the project, so
/// nothing is drawn on it.
fn drawn_pages(project: &Project) -> Vec<&Page> {
    let mut pages = project.pages_in_order();
    pages.retain(|p| !matches!(p.kind, PageKind::Generated { .. }));
    pages
}

/// What goes along and what is cut.
fn summary(circuit: &Circuit) -> String {
    let parts = plural(circuit.symbols().count(), "symbol moves", "symbols move");
    match circuit.crossings.len() {
        0 => format!("{parts}. No wire is cut"),
        n => format!(
            "{parts}. {}",
            plural(
                n,
                "wire is cut and goes on through a pair of interruption points",
                "wires are cut and go on through pairs of interruption points"
            )
        ),
    }
}

impl NovoApp {
    /// Opens the window for the selection. `argument` names the page, or `new`.
    pub(super) fn open_move_to_page(&mut self, argument: Option<&str>) {
        let seeds = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let circuit = relocate::gather(project, &seeds, true);
        let Some(from) = circuit.page.filter(|_| !circuit.is_empty()) else {
            self.message(
                Level::Info,
                "Select a part of the circuit to move, then Move to page",
            );
            return;
        };
        let pages = drawn_pages(project);
        let named = argument.map(str::trim).and_then(|name| {
            pages
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(name) && p.id != from)
        });
        let at = pages.iter().position(|p| p.id == from).unwrap_or(0);
        let next = pages.get(at + 1).filter(|p| p.id != from);
        let target = match (named, argument) {
            (Some(p), _) => Target::Page(p.id),
            (None, Some(_)) => Target::New,
            (None, None) => next.map_or(Target::New, |p| Target::Page(p.id)),
        };
        self.wb.engineering.move_to_page = Some(MoveToPage {
            seeds,
            take: Take::Circuit,
            target,
            shown: None,
            picture: PagePicture::new(),
        });
    }

    pub(super) fn apply_move_to_page(&mut self, circuit: &Circuit, target: Target) {
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match carry_out(doc, catalog, circuit, target) {
            Ok(((moved, page), changes)) => {
                self.changed_outside_canvas(&changes);
                let name = self
                    .backend
                    .document()
                    .and_then(|d| d.project().page(page))
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                let links = if moved.links.is_empty() {
                    String::new()
                } else {
                    format!(", linked by {}", moved.links.join(", "))
                };
                self.show_page(page);
                self.wb.jump.items = Some((page, moved.items));
                self.message(Level::Info, format!("Moved to page {name}{links}"));
            }
            Err(e) => self.refuse(Level::Error, e.to_string()),
        }
    }

    pub(super) fn move_to_page_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.move_to_page.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let key = (project.revision(), win.take, win.target);
        if win
            .shown
            .as_ref()
            .is_none_or(|(r, w, t, ..)| (*r, *w, *t) != key)
        {
            let circuit = match win.take {
                Take::Circuit => relocate::gather(project, &win.seeds, true),
                Take::Selected => relocate::gather(project, &win.seeds, false),
                Take::Onward => {
                    let items = relocate::onward(project, self.editor_catalog(), &win.seeds);
                    relocate::gather(project, &items, false)
                }
            };
            let mut copy = Document::new(project.clone());
            let tried = carry_out(&mut copy, self.editor_catalog(), &circuit, win.target)
                .map(|((moved, page), _)| (moved, page, copy.project().clone()))
                .map_err(|e| e.to_string());
            if let Ok((moved, page, state)) = &tried {
                let scene = scene_of(state, *page, self.library()).into_scene();
                win.picture.set(scene, true);
                win.picture.mark(moved.items.iter().copied(), "moved here");
            }
            win.shown = Some((key.0, key.1, key.2, circuit, tried));
        }
        let Some((_, _, _, circuit, tried)) = &win.shown else {
            return;
        };
        let mut choices: Vec<(Target, String)> = drawn_pages(project)
            .into_iter()
            .filter(|p| Some(p.id) != circuit.page)
            .map(|p| {
                let title = if p.title.is_empty() {
                    String::new()
                } else {
                    format!(" \u{b7} {}", p.title)
                };
                (Target::Page(p.id), format!("Page {}{title}", p.name))
            })
            .collect();
        choices.push((Target::New, "A new page".to_owned()));
        let mut open = true;
        let mut apply = false;
        super::panel::dialog(ctx, "Move to page", [680.0, 540.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Moves the selected circuit to a free place on another page. Tags and wire \
numbers stay, and cross references follow. A wire that would be cut goes on through two \
interruption points with the same name, one on each page.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("To");
                    novo_theme::kit::dropdown_of_sized(
                        ui,
                        "move_to_page_target",
                        &mut win.target,
                        &choices,
                        240.0,
                    );
                    for (take, name, hint) in TAKES {
                        ui.selectable_value(&mut win.take, take, name)
                            .on_hover_text(hint);
                    }
                });
                ui.add_space(4.0);
                match tried {
                    Ok(_) => {
                        ui.weak(summary(circuit));
                        ui.add_space(4.0);
                        let height = (ui.available_height() - 44.0).max(260.0);
                        win.picture.show(ui, height);
                    }
                    Err(why) => {
                        novo_theme::widgets::banner(
                            ui,
                            novo_theme::widgets::Level::Warning,
                            why,
                            |_| {},
                        );
                    }
                }
                ui.add_space(6.0);
                apply = ui
                    .add_enabled_ui(tried.is_ok(), |ui| {
                        novo_theme::widgets::primary_button(ui, "Move")
                    })
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if apply {
            let circuit = circuit.clone();
            self.apply_move_to_page(&circuit, win.target);
            return;
        }
        if open {
            self.wb.engineering.move_to_page = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Target;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::{Page, PageKind};

    #[test]
    fn a_full_page_is_split_at_the_selected_device() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let stays = d.place("coil", 60.0, 48.0);
        let here = d.place("coil", 120.0, 48.0);
        let after = d.place("coil", 180.0, 60.0);
        d.frame();
        d.app.canvas.schematic().unwrap().select_ids(&[here.into()]);
        d.app.run_command(&ctx, "edit.move_to_page", None);
        d.app.wb.engineering.move_to_page.as_mut().unwrap().take = super::Take::Onward;
        d.frame();
        let win = d.app.wb.engineering.move_to_page.as_ref().unwrap();
        let (_, _, _, circuit, tried) = win.shown.as_ref().unwrap();
        assert!(tried.is_ok());
        let moved: Vec<_> = circuit.symbols().collect();
        assert!(moved.contains(&here) && moved.contains(&after));
        assert!(!moved.contains(&stays));
    }

    #[test]
    fn a_selected_device_moves_to_a_new_page_and_is_selected_there() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let coil = d.place("coil", 80.0, 48.0);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.move_to_page"));
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        d.app.run_command(&ctx, "edit.move_to_page", None);
        d.frame();
        d.frame();
        let win = d.app.wb.engineering.move_to_page.as_ref().unwrap();
        assert_eq!(win.target, Target::New, "there is no other page yet");
        let (_, _, _, circuit, tried) = win.shown.as_ref().unwrap();
        assert!(tried.is_ok());
        assert!(win.picture.marked() > 0);
        let circuit = circuit.clone();
        let page = |d: &Drive| {
            let doc = d.app.backend.document().unwrap();
            doc.project().symbol(coil).unwrap().page
        };
        let was = page(&d);
        d.app.apply_move_to_page(&circuit, Target::New);
        d.frame();
        d.frame();
        assert_ne!(page(&d), was);
        assert_eq!(d.app.current_page, Some(page(&d)));
        assert!(d.app.selection().contains(&coil.into()));
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(page(&d), was, "one step back");
        // A generated page after it is no place for a circuit.
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("a report", |tx| {
            let report = tx.add_page("9")?;
            tx.update::<Page>(report, |p| {
                p.kind = PageKind::Generated {
                    generator: "bom".into(),
                }
            })
        })
        .unwrap();
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        d.app.run_command(&ctx, "edit.move_to_page", None);
        let win = d.app.wb.engineering.move_to_page.as_ref().unwrap();
        assert_eq!(win.target, Target::New);
    }
}
