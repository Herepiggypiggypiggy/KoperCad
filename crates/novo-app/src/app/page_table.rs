//! Page table: the `page.table` command. Every page of the project as a row, to type numbers and
//! titles one after another, give many pages another paper size and number a run of pages again.
//! Nothing changes until Apply, which is one undo step. The work is `novo_workflow::page_table`.
//!
//! Where the user finds it: File > Project settings > Page table; the right-click menu of a page
//! in the Pages list; or Ctrl+K "page table".

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{PageId, PaperSize};
use novo_workflow::page_table::{self, Numbering, Row};

use super::{Level, NovoApp};

const SIZES: [(PaperSize, &str); 5] = [
    (PaperSize::A4, "A4"),
    (PaperSize::A3, "A3"),
    (PaperSize::A2, "A2"),
    (PaperSize::A1, "A1"),
    (PaperSize::A0, "A0"),
];

/// The Page table window while it is open.
pub(crate) struct PageTable {
    /// The project's revision the rows were taken from.
    taken: u64,
    pub(super) rows: Vec<Row>,
    pub(super) ticked: BTreeSet<PageId>,
    filter: String,
    how: Numbering,
}

fn shows(row: &Row, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || [&row.place, &row.name, &row.title]
            .iter()
            .any(|t| t.to_lowercase().contains(&filter))
}

/// A field for a whole number.
fn whole(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
) -> egui::Response {
    let mut typed = f64::from(*value);
    let field = novo_theme::kit::NumberField::new(&mut typed)
        .range(f64::from(*range.start())..=f64::from(*range.end()))
        .step(0.05)
        .decimals(0)
        .width(44.0);
    let response = ui.add(field);
    if response.changed() {
        *value = typed as u32;
    }
    response
}

impl NovoApp {
    pub(super) fn toggle_page_table(&mut self) {
        if self.wb.project.page_table.take().is_some() {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        self.wb.project.page_table = Some(PageTable {
            taken: project.revision(),
            rows: page_table::rows(project),
            ticked: BTreeSet::new(),
            filter: String::new(),
            how: Numbering::default(),
        });
    }

    /// Writes the table and returns whether it did.
    pub(super) fn apply_page_table(&mut self, win: &PageTable) -> bool {
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        match doc.transact("Page table", |tx| page_table::apply(tx, &win.rows)) {
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = match n {
                    1 => "1 page changed".to_owned(),
                    n => format!("{n} pages changed"),
                };
                self.message(Level::Info, text);
                true
            }
            Err(e) => {
                self.refuse(Level::Error, format!("Page table: {e}"));
                false
            }
        }
    }

    pub(super) fn page_table_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.project.page_table.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if win.taken != project.revision() {
            // Something else changed the project. What was typed here stays, on the pages that
            // are still there; new pages come in.
            let typed: Vec<Row> = std::mem::take(&mut win.rows);
            win.rows = page_table::rows(project);
            for row in &mut win.rows {
                let own = typed.iter().find(|r| r.page == row.page);
                if let Some(own) = own.filter(|_| row.fixed.is_none()) {
                    row.name.clone_from(&own.name);
                    row.title.clone_from(&own.title);
                    row.format = own.format;
                }
            }
            win.taken = project.revision();
        }
        let problems = page_table::problems(&win.rows);
        let changed = page_table::changed(project, &win.rows).len();
        let mut open = true;
        let (mut apply, mut again, mut group) = (false, false, false);
        super::panel::dialog(ctx, "Page table", [760.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Type numbers and titles as in a list; Tab goes to the next field. Tick pages \
to number them again or to change their paper. Cross references follow a new page number. Nothing \
changes until you press Apply.",
                );
                self.page_table_tools(ui, &mut win);
                ui.separator();
                let height = (ui.available_height() - 46.0).max(200.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("page_table")
                            .num_columns(5)
                            .striped(true)
                            .show(ui, |ui| {
                                for head in ["", "Group", "Number", "Title", "Paper"] {
                                    ui.strong(head);
                                }
                                ui.end_row();
                                for row in &mut win.rows {
                                    if shows(row, &win.filter) {
                                        let wrong = problems.get(&row.page);
                                        row_ui(ui, row, &mut win.ticked, wrong);
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let ready = changed > 0 && problems.is_empty();
                    apply = ui
                        .add_enabled_ui(ready, |ui| {
                            novo_theme::widgets::primary_button(ui, "Apply")
                        })
                        .inner
                        .on_hover_text("One undo step")
                        .clicked();
                    again = ui
                        .add_enabled(changed > 0, egui::Button::new("Start again"))
                        .on_hover_text("Forgets what was typed here")
                        .clicked();
                    group = ui
                        .button("Copy a group…")
                        .on_hover_text(
                            "The pages of a function or location once more, such as =A2 after =A1",
                        )
                        .clicked();
                    match problems.values().next() {
                        Some(why) => ui.colored_label(ui.visuals().warn_fg_color, why),
                        None if changed == 1 => ui.weak("1 page will change"),
                        None => ui.weak(format!("{changed} pages will change")),
                    };
                });
            });
        if apply && self.apply_page_table(&win) {
            return;
        }
        if group {
            self.wb.queued.push("page.copy_group");
        }
        if again {
            self.toggle_page_table();
            return;
        }
        if open {
            self.wb.project.page_table = Some(win);
        }
    }

    /// The filter and what can be done with the ticked rows.
    fn page_table_tools(&self, ui: &mut egui::Ui, win: &mut PageTable) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut win.filter)
                    .hint_text("Filter")
                    .desired_width(180.0),
            );
            let free = |r: &&Row| r.fixed.is_none();
            let seen: Vec<PageId> = win
                .rows
                .iter()
                .filter(free)
                .filter(|r| shows(r, &win.filter))
                .map(|r| r.page)
                .collect();
            let all = !seen.is_empty() && seen.iter().all(|p| win.ticked.contains(p));
            if ui
                .button(if all { "Tick none" } else { "Tick all" })
                .clicked()
            {
                if all {
                    win.ticked.retain(|p| !seen.contains(p));
                } else {
                    win.ticked.extend(seen);
                }
            }
            ui.weak(format!("{} ticked", win.ticked.len()));
        });
        ui.horizontal_wrapped(|ui| {
            let some = !win.ticked.is_empty();
            let how = &mut win.how;
            ui.label("Number from");
            whole(ui, &mut how.first, 0..=9999);
            ui.label("in steps of");
            whole(ui, &mut how.step, 1..=100);
            ui.label("digits");
            let mut digits = how.digits as u32;
            whole(ui, &mut digits, 1..=4).on_hover_text("2 writes 01, 02, 03");
            how.digits = digits as usize;
            ui.label("before it");
            ui.add(
                egui::TextEdit::singleline(&mut how.before)
                    .hint_text("nothing")
                    .desired_width(60.0),
            );
            ui.checkbox(&mut how.per_place, "Each group from the start");
            let tick = "Tick the pages first";
            if ui
                .add_enabled(some, egui::Button::new("Number the ticked"))
                .on_disabled_hover_text(tick)
                .clicked()
            {
                page_table::number(&mut win.rows, &win.ticked, &win.how);
            }
            ui.add_enabled_ui(some, |ui| {
                ui.menu_button("Paper of the ticked", |ui| {
                    for (size, name) in SIZES {
                        if ui.button(name).clicked() {
                            for row in &mut win.rows {
                                if win.ticked.contains(&row.page) && row.fixed.is_none() {
                                    row.format.size = size;
                                }
                            }
                            ui.close();
                        }
                    }
                });
            })
            .response
            .on_disabled_hover_text(tick);
        });
    }
}

fn row_ui(ui: &mut egui::Ui, row: &mut Row, ticked: &mut BTreeSet<PageId>, wrong: Option<&String>) {
    let free = row.fixed.is_none();
    let mut on = ticked.contains(&row.page);
    if ui
        .add_enabled(free, egui::Checkbox::without_text(&mut on))
        .changed()
    {
        if on {
            ticked.insert(row.page);
        } else {
            ticked.remove(&row.page);
        }
    }
    ui.label(&row.place);
    let mut number = egui::TextEdit::singleline(&mut row.name)
        .desired_width(70.0)
        .min_size(egui::vec2(70.0, 0.0));
    if wrong.is_some() {
        number = number.text_color(ui.visuals().error_fg_color);
    }
    let number = ui.add_enabled(free, number);
    if let Some(why) = wrong {
        number.on_hover_text(why);
    }
    // A grid offers a field no more than its column had; the least size keeps it wide.
    let title = egui::TextEdit::singleline(&mut row.title)
        .desired_width(360.0)
        .min_size(egui::vec2(360.0, 0.0));
    let title = ui.add_enabled(free, title);
    if let Some(why) = &row.fixed {
        title.on_disabled_hover_text(format!("This page is {why}"));
    }
    ui.add_enabled_ui(free, |ui| {
        novo_theme::kit::dropdown_of_sized(
            ui,
            ("page_paper", row.page),
            &mut row.format.size,
            &SIZES,
            64.0,
        );
    });
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn titles_and_numbers_are_typed_in_the_table_and_applied_as_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(crate::app::workbench::app_runs("page.table"));
        d.app.run_command(&ctx, "page.table", None);
        d.frame();
        let mut win = d.app.wb.project.page_table.take().unwrap();
        let at = win.rows.iter().position(|r| r.fixed.is_none()).unwrap();
        let page = win.rows[at].page;
        win.rows[at].title = "Feeder".into();
        win.rows[at].name = "77".into();
        // An edit elsewhere keeps what was typed.
        d.app.wb.project.page_table = Some(win);
        d.app.run_command(&ctx, "page.new", None);
        d.frame();
        d.frame();
        let win = d.app.wb.project.page_table.take().unwrap();
        assert_eq!(win.rows.iter().find(|r| r.page == page).unwrap().name, "77");
        assert_eq!(win.rows.len(), d.doc().project().pages().count());
        assert!(d.app.apply_page_table(&win));
        let now = d.doc().project().page(page).unwrap().clone();
        assert_eq!((now.name.as_str(), now.title.as_str()), ("77", "Feeder"));
        d.app.run(&ctx, Action::Undo);
        assert_ne!(d.doc().project().page(page).unwrap().title, "Feeder");
    }
}
