//! Tidy page: the `draw.tidy_page` command. A window with what to tidy, the page drawn before and
//! after with the moved parts outlined, and what gets better in numbers; Tidy page applies it as
//! one undo step. The work is `novo_editor::tidy_page`.
//!
//! Where the user finds it: Draw > Arrange > Tidy page..., or Ctrl+K "tidy page".

use eframe::egui;
use novo_core::{Document, PageId, Project};
use novo_editor::tidy_page::{self, Options, Score, TidyPlan};

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// The Tidy page window while it is open.
pub(crate) struct TidyPage {
    page: PageId,
    pub(super) options: Options,
    /// The plan for `(revision, options)` with the project as it would be.
    pub(super) shown: Option<(u64, Options, TidyPlan, Project)>,
    /// 0 before, 1 after.
    side: usize,
    drawn: Option<usize>,
    pub(super) picture: PagePicture,
}

/// What gets better, one line each.
fn gains(before: &Score, after: &Score) -> Vec<String> {
    [
        ("Corners in wires", before.corners, after.corners),
        ("Wires that cross", before.crossings, after.crossings),
        ("Parts almost in line", before.crooked, after.crooked),
        ("Slanted stretches", before.slanted, after.slanted),
        ("Circuits too close together", before.tight, after.tight),
    ]
    .into_iter()
    .filter(|(_, b, a)| b != a)
    .map(|(what, b, a)| format!("{what}: {b} \u{2192} {a}"))
    .collect()
}

/// What moves, in words.
fn moves(plan: &TidyPlan) -> String {
    let parts = match plan.symbols.len() {
        0 => "No part moves".to_owned(),
        1 => "1 part moves".to_owned(),
        n => format!("{n} parts move"),
    };
    match plan.wires.len() {
        0 => parts,
        1 => format!("{parts}, 1 wire gets a new route"),
        n => format!("{parts}, {n} wires get a new route"),
    }
}

impl NovoApp {
    pub(super) fn open_tidy_page(&mut self) {
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open the page to tidy first");
            return;
        };
        self.wb.engineering.tidy_page = Some(TidyPage {
            page,
            options: Options::default(),
            shown: None,
            side: 1,
            drawn: None,
            picture: PagePicture::new(),
        });
    }

    pub(super) fn apply_tidy_page(&mut self, plan: &TidyPlan) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Tidy page", |tx| tidy_page::apply(tx, plan)) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, format!("Page tidied: {}", moves(plan)));
            }
            Err(e) => self.refuse(Level::Error, format!("Tidy page: {e}")),
        }
    }

    pub(super) fn tidy_page_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.tidy_page.take() else {
            return;
        };
        // The window follows the page on screen.
        if let Some(page) = self.current_page
            && page != win.page
        {
            win.page = page;
            win.shown = None;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some(name) = project.page(win.page).map(|p| p.name.clone()) else {
            return;
        };
        let refit = win.shown.is_none();
        if win
            .shown
            .as_ref()
            .is_none_or(|(r, o, ..)| *r != project.revision() || *o != win.options)
        {
            let plan = tidy_page::plan(project, self.editor_catalog(), win.page, win.options);
            let mut after = Document::new(project.clone());
            // A plan for a page that may not change is still worth a look; applying says why not.
            let _ = after.transact("Tidy page", |tx| tidy_page::apply(tx, &plan));
            win.shown = Some((
                project.revision(),
                win.options,
                plan,
                after.project().clone(),
            ));
            win.drawn = None;
        }
        let Some((_, _, plan, after)) = &win.shown else {
            return;
        };
        if win.drawn != Some(win.side) {
            let state = if win.side == 0 { project } else { after };
            win.picture.set(
                scene_of(state, win.page, self.library()).into_scene(),
                refit,
            );
            win.picture.mark(plan.changed(), "moved or routed again");
            win.drawn = Some(win.side);
        }
        let mut open = true;
        let mut apply = false;
        super::panel::dialog(ctx, "Tidy page", [760.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Lines up parts that almost line up, gives circuits side by side the same \
space and takes corners out of wires. Connections, tags and numbers stay as they are, and a wire \
you routed by hand keeps its corners unless one of its ends moves. Nothing changes until you press \
Tidy page.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut win.options.straighten, "Line up parts")
                        .on_hover_text("Parts on one wire that are up to 6 mm out of line");
                    ui.checkbox(&mut win.options.space, "Even space between circuits");
                    ui.checkbox(&mut win.options.reroute, "Straighter wires");
                    let mut grid = win.options.grid > 0.0;
                    if ui.checkbox(&mut grid, "Parts on the grid").changed() {
                        win.options.grid = if grid { Options::default().grid } else { 0.0 };
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(format!("Page {name}"));
                    novo_theme::widgets::segmented(ui, &mut win.side, &["Now", "Tidied"]);
                    if plan.is_empty() {
                        ui.weak(
                            "Nothing to tidy: this page is as good as this command can make it",
                        );
                    } else {
                        ui.weak(moves(plan));
                    }
                });
                let better = gains(&plan.before, &plan.after);
                if !better.is_empty() {
                    ui.weak(better.join("  \u{b7}  "));
                }
                ui.add_space(4.0);
                let height = (ui.available_height() - 44.0).max(260.0);
                win.picture.show(ui, height);
                ui.add_space(6.0);
                apply = ui
                    .add_enabled_ui(!plan.is_empty(), |ui| {
                        novo_theme::widgets::primary_button(ui, "Tidy page")
                    })
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if apply {
            if let Some((_, _, plan, _)) = win.shown.take() {
                self.apply_tidy_page(&plan);
            }
            return;
        }
        if open {
            self.wb.engineering.tidy_page = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_window_shows_the_plan_and_applies_it_as_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        // Two contactor coils that stand too close, off the grid of each other.
        let first = d.place("coil", 80.0, 48.0);
        let second = d.place("coil", 92.0, 48.0);
        d.frame();
        assert!(crate::app::workbench::app_runs("draw.tidy_page"));
        d.app.run_command(&ctx, "draw.tidy_page", None);
        d.frame();
        d.frame();
        let x = |d: &Drive, s| {
            let doc = d.app.backend.document().unwrap();
            doc.project().symbol(s).unwrap().placement.origin.x
        };
        let was = (x(&d, first), x(&d, second));
        let win = d.app.wb.engineering.tidy_page.as_ref().unwrap();
        let plan = win.shown.as_ref().unwrap().2.clone();
        assert_eq!((plan.before.tight, plan.after.tight), (1, 0), "{plan:?}");
        assert!(win.picture.marked() > 0);
        assert_eq!((x(&d, first), x(&d, second)), was, "only looked at so far");
        d.app.apply_tidy_page(&plan);
        assert!(x(&d, second) - x(&d, first) > was.1 - was.0);
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!((x(&d, first), x(&d, second)), was);
    }
}
