//! Title block: the `project.title_block` command. A window to pick a template for the title
//! block of the drawn pages, change its rows and cells, and fill in what stands in it, with the
//! page drawn beside it. The template is kept in the project; a file carries it to the next one.
//!
//! Where the user finds it: File > Project settings > Title block, or Ctrl+K "title block".

use eframe::egui;
use novo_canvas::{Aabb, Vec2};
use novo_core::{Document, PageId, Project, Value};
use novo_symbols::title_block::{LOGO_KEY, TITLE_BLOCK_KEY, TitleBlock, TitleCell, TitleRow};
use novo_theme::widgets;

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// The extension of a template file.
const EXTENSION: &str = "titleblock.toml";

/// What a cell can show, with what it is. A text on a page can show the same, but for the logo.
pub(super) const FIELDS: &[(&str, &str)] = &[
    ("project.name", "the name of the project"),
    ("project.description", "its description"),
    ("page.name", "the page number"),
    ("page.title", "the page title"),
    ("page.structure", "the function and location of the page"),
    ("page", "which sheet this is, counted from 1"),
    ("pages", "how many sheets there are"),
    ("revision", "the revision of the page with its date"),
    ("logo", "the logo, alone in its cell"),
];

/// The Title block window while it is open.
pub(crate) struct TitleBlockWindow {
    /// The template being edited; `None` is the standard block.
    pub(super) draft: Option<TitleBlock>,
    /// Why the last file or the stored template could not be used.
    error: Option<String>,
    picture: PagePicture,
    /// The part of the page the picture was last turned to.
    area: Option<Aabb>,
    drawn: Option<(u64, Option<PageId>, Option<TitleBlock>)>,
}

/// What a project keeps, or why it cannot be read.
fn stored(project: &Project) -> Result<Option<TitleBlock>, String> {
    match project.info().properties.get(TITLE_BLOCK_KEY) {
        Some(Value::Text(t)) => TitleBlock::parse(t).map(Some),
        _ => Ok(None),
    }
}

/// The fields of `block` that are filled in by hand: project properties.
fn own_fields(block: &TitleBlock) -> Vec<String> {
    block
        .fields()
        .into_iter()
        .filter(|f| !f.is_empty() && FIELDS.iter().all(|(known, _)| known != f))
        .collect()
}

/// `order_number` as `Order number`.
fn field_name(key: &str) -> String {
    let words = key.replace(['_', '.'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The rows and cells of the draft. A button acts on one cell at a time.
fn cells_ui(ui: &mut egui::Ui, block: &mut TitleBlock) {
    let mut remove: Option<(usize, usize)> = None;
    let mut add_cell: Option<usize> = None;
    let mut across = block.width_mm == 0.0;
    ui.horizontal(|ui| {
        if ui.checkbox(&mut across, "Across the whole sheet").changed() {
            block.width_mm = if across { 0.0 } else { 180.0 };
        }
        if !across {
            ui.add(
                novo_theme::kit::NumberField::new(&mut block.width_mm)
                    .range(60.0..=600.0)
                    .step(1.0)
                    .unit("mm wide")
                    .width(120.0),
            );
        }
    });
    for (r, row) in block.rows.iter_mut().enumerate() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.strong(format!("Row {}", r + 1));
            ui.add(
                novo_theme::kit::NumberField::new(&mut row.height_mm)
                    .range(4.0..=40.0)
                    .unit("mm high")
                    .width(120.0),
            );
            if widgets::ghost_button(ui, "Add cell").clicked() {
                add_cell = Some(r);
            }
        });
        for (c, cell) in row.cells.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut cell.caption)
                        .id_salt(("title_caption", r, c))
                        .hint_text("caption")
                        .desired_width(90.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut cell.text)
                        .id_salt(("title_text", r, c))
                        .hint_text("text or {field}")
                        .desired_width(150.0),
                );
                ui.add(
                    novo_theme::kit::NumberField::new(&mut cell.share)
                        .range(0.1..=20.0)
                        .step(0.05)
                        .width(44.0),
                )
                .on_hover_text("Width, compared with the other cells of the row");
                ui.checkbox(&mut cell.bold, "Bold");
                if widgets::icon_button(ui, novo_theme::icons::action::DELETE, "Remove this cell")
                    .clicked()
                {
                    remove = Some((r, c));
                }
            });
        }
    }
    if let Some(r) = add_cell {
        block.rows[r].cells.push(TitleCell::new("", "", 1.0));
    }
    if let Some((r, c)) = remove {
        block.rows[r].cells.remove(c);
        if block.rows[r].cells.is_empty() {
            block.rows.remove(r);
        }
    }
    ui.add_space(4.0);
    if widgets::ghost_button(ui, "Add row").clicked() {
        block
            .rows
            .push(TitleRow::new(9.0, vec![TitleCell::new("", "", 1.0)]));
    }
}

/// Where the title block stands on `page`, with some of the sheet round it, mm.
fn block_area(page: &novo_core::Page, block: Option<&TitleBlock>) -> Aabb {
    let (w, h) = page.format.size_mm();
    let margin = f64::from(novo_canvas::model::FRAME_MARGIN);
    let (wide, high) = block.map_or(novo_canvas::model::STANDARD_TITLE_BLOCK, |b| {
        b.size(w - 2.0 * margin)
    });
    let round = 12.0;
    Aabb::new(
        Vec2::new(
            (w - margin - wide - round) as f32,
            (h - margin - high - round) as f32,
        ),
        Vec2::new(w as f32, h as f32),
    )
}

impl NovoApp {
    pub(super) fn toggle_title_block(&mut self) {
        if self.wb.project.title_block.take().is_some() {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let (draft, error) = match stored(project) {
            Ok(block) => (block, None),
            Err(why) => (
                None,
                Some(format!("The stored title block is not used: {why}")),
            ),
        };
        self.wb.project.title_block = Some(TitleBlockWindow {
            draft,
            error,
            picture: PagePicture::new(),
            area: None,
            drawn: None,
        });
    }

    /// Keeps `block` in the project, or goes back to the standard one.
    pub(super) fn set_title_block(&mut self, block: Option<&TitleBlock>) {
        let value = block.map(|b| Value::Text(b.to_text()));
        if self.edit_project("Title block", |tx| {
            novo_checks::standards::set_info_property(tx, TITLE_BLOCK_KEY, value)
        }) {
            let text = match block {
                Some(b) => format!("Title block: {}", b.name),
                None => "Title block: standard".to_owned(),
            };
            self.message(Level::Info, text);
        }
    }

    /// Keeps the picture at `path` in the project as its logo.
    pub(super) fn set_logo_from(&mut self, path: &std::path::Path) -> Result<(), String> {
        let file = std::fs::read(path).map_err(|e| e.to_string())?;
        let logo = super::insert_picture::prepare(&file)?;
        self.edit_project("Logo", |tx| {
            novo_checks::standards::set_info_property(tx, LOGO_KEY, Some(Value::Text(logo.data)))
        });
        Ok(())
    }

    pub(super) fn title_block_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.project.title_block.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let problem = win.draft.as_ref().and_then(TitleBlock::problem);
        let key = (project.revision(), self.current_page, win.draft.clone());
        if problem.is_none()
            && win.drawn.as_ref() != Some(&key)
            && let Some(page) = self.current_page
        {
            let mut copy = Document::new(project.clone());
            let value = win.draft.as_ref().map(|b| Value::Text(b.to_text()));
            let _ = copy.transact("Title block", |tx| {
                novo_checks::standards::set_info_property(tx, TITLE_BLOCK_KEY, value)
            });
            let scene = scene_of(copy.project(), page, self.library()).into_scene();
            win.picture.set(scene, false);
            if let Some(area) = project
                .page(page)
                .map(|p| block_area(p, win.draft.as_ref()))
                && win.area != Some(area)
            {
                win.area = Some(area);
                win.picture.focus(area);
            }
            win.drawn = Some(key);
        }
        let changed = stored(project).ok().flatten() != win.draft;
        let mut values: Vec<(String, String)> = win
            .draft
            .as_ref()
            .map(own_fields)
            .unwrap_or_else(|| vec!["drawn_by".into(), "checked_by".into()])
            .into_iter()
            .map(|key| {
                let value = match project.info().properties.get(&key) {
                    Some(Value::Text(t)) => t.clone(),
                    Some(Value::Int(i)) => i.to_string(),
                    _ => String::new(),
                };
                (key, value)
            })
            .collect();
        let has_logo = project.info().properties.contains_key(LOGO_KEY);
        let (mut pick_logo, mut drop_logo) = (false, false);
        let mut set_value: Option<(String, String)> = None;
        let mut open = true;
        let mut apply = false;
        let (mut save, mut load) = (false, false);
        super::panel::dialog(ctx, "Title block", [900.0, 620.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "What stands in the bottom right corner of every drawn page, on screen and in \
the PDF. A cell shows a text; a name between braces, such as {page.title}, is filled in for each \
page. Symbols keep off the block, whatever its size.",
                );
                widgets::section_label(ui, "Template");
                ui.horizontal_wrapped(|ui| {
                    let now = win.draft.as_ref().map(|b| b.name.clone());
                    if widgets::chip(ui, "Standard", now.is_none()).clicked() {
                        win.draft = None;
                        win.error = None;
                    }
                    for block in TitleBlock::builtin() {
                        let on = now.as_ref() == Some(&block.name);
                        if widgets::chip(ui, &block.name, on).clicked() && !on {
                            win.draft = Some(block);
                            win.error = None;
                        }
                    }
                });
                if let Some(why) = problem.as_ref().or(win.error.as_ref()) {
                    super::flags::shell::inline_flag(ui, true, false, "Title block", why);
                }
                ui.add_space(4.0);
                win.picture
                    .show(ui, (ui.available_height() * 0.45).max(200.0));
                ui.add_space(4.0);
                let height = (ui.available_height() - 44.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        // Side by side where there is room, or the rows stand far below.
                        let columns = if ui.available_width() >= 840.0 { 2 } else { 1 };
                        ui.columns(columns, |columns| {
                            let ui = &mut columns[0];
                            widgets::section_label(ui, "Filled in for the project");
                            egui::Grid::new("title_values")
                                .num_columns(2)
                                .show(ui, |ui| {
                                    for (key, value) in &mut values {
                                        ui.label(field_name(key));
                                        let id = egui::Id::new(("title_value", key.as_str()));
                                        let before = value.clone();
                                        let typed = ui
                                            .ctx()
                                            .data(|d| d.get_temp::<String>(id))
                                            .unwrap_or_else(|| before.clone());
                                        let mut text = typed;
                                        let response = ui.add(
                                            egui::TextEdit::singleline(&mut text)
                                                .id(id)
                                                .desired_width(240.0),
                                        );
                                        if response.lost_focus() {
                                            ui.ctx().data_mut(|d| d.remove::<String>(id));
                                            if text != before {
                                                set_value =
                                                    Some((key.clone(), text.trim().to_owned()));
                                            }
                                        } else if response.has_focus() {
                                            ui.ctx().data_mut(|d| d.insert_temp(id, text));
                                        }
                                        ui.end_row();
                                    }
                                });
                            if let Some(block) = win.draft.as_mut() {
                                ui.add_space(6.0);
                                widgets::section_label(ui, "Logo");
                                ui.horizontal(|ui| {
                                    let words = if has_logo {
                                        "Other logo..."
                                    } else {
                                        "Choose logo..."
                                    };
                                    pick_logo = widgets::ghost_button(ui, words)
                                        .on_hover_text("A PNG or JPEG file, kept in the project")
                                        .clicked();
                                    if has_logo {
                                        drop_logo =
                                            widgets::ghost_button(ui, "Remove logo").clicked();
                                        if !block.has_logo()
                                            && widgets::ghost_button(ui, "Add a cell for it")
                                                .clicked()
                                        {
                                            block.add_logo();
                                        }
                                    }
                                });
                            }
                            if let (Some(block), Some(ui)) =
                                (win.draft.as_mut(), columns.last_mut())
                            {
                                widgets::section_label(ui, "Rows and cells");
                                cells_ui(ui, block);
                                ui.add_space(6.0);
                                widgets::section_label(ui, "Fields");
                                for (name, what) in FIELDS {
                                    ui.weak(format!("{{{name}}}  {what}"));
                                }
                                ui.weak(
                                    "Any other name, such as {inspector}, is a line to fill in",
                                );
                            }
                        });
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled_ui(changed && problem.is_none(), |ui| {
                            widgets::primary_button(ui, "Use this title block")
                        })
                        .inner
                        .on_hover_text("On every drawn page of this project, one undo step")
                        .clicked();
                    save = ui
                        .add_enabled_ui(win.draft.is_some() && problem.is_none(), |ui| {
                            widgets::ghost_button(ui, "Save as file...")
                        })
                        .inner
                        .clicked();
                    load = widgets::ghost_button(ui, "Load from file...").clicked();
                });
            });
        if let Some((key, value)) = set_value {
            let value = (!value.is_empty()).then_some(Value::Text(value));
            self.edit_project("Title block field", |tx| {
                novo_checks::standards::set_info_property(tx, &key, value)
            });
        }
        if pick_logo
            && let Some(path) = crate::dialogs::FileDialog::new()
                .set_title("Logo")
                .add_filter("Pictures", &["png", "jpg", "jpeg"])
                .pick_file()
        {
            match self.set_logo_from(&path) {
                Ok(()) => {
                    win.error = None;
                    if let Some(block) = win.draft.as_mut() {
                        block.add_logo();
                    }
                }
                Err(why) => win.error = Some(format!("{}: {why}", path.display())),
            }
        }
        if drop_logo {
            self.edit_project("Remove logo", |tx| {
                novo_checks::standards::set_info_property(tx, LOGO_KEY, None)
            });
        }
        if apply {
            self.set_title_block(win.draft.as_ref());
        }
        if save
            && let Some(block) = &win.draft
            && let Some(path) = crate::dialogs::FileDialog::new()
                .set_title("Save title block")
                .set_file_name(format!("{}.{EXTENSION}", block.name))
                .save_file()
        {
            win.error = super::pdf::write_replacing(&path, block.to_text().as_bytes())
                .err()
                .map(|e| format!("Could not write {}: {e}", path.display()));
            if win.error.is_none() {
                self.message(Level::Info, format!("Wrote {}", path.display()));
            }
        }
        if load
            && let Some(path) = crate::dialogs::FileDialog::new()
                .set_title("Load title block")
                .add_filter("Title block", &["toml"])
                .pick_file()
        {
            let read = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| TitleBlock::parse(&t));
            match read {
                Ok(block) => {
                    win.draft = Some(block);
                    win.error = None;
                }
                Err(why) => win.error = Some(format!("{}: {why}", path.display())),
            }
        }
        if open {
            self.wb.project.title_block = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_picked_template_is_kept_in_the_project_and_undone_in_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("project.title_block"));
        d.app.run_command(&ctx, "project.title_block", None);
        d.frame();
        let block = TitleBlock::builtin()[0].clone();
        d.app.wb.project.title_block.as_mut().unwrap().draft = Some(block.clone());
        d.frame();
        d.frame();
        let kept = |d: &Drive| stored(d.app.backend.document().unwrap().project()).unwrap();
        assert_eq!(kept(&d), None, "only looked at so far");
        d.app.set_title_block(Some(&block));
        assert_eq!(kept(&d), Some(block));
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(kept(&d), None);
    }

    #[test]
    fn a_logo_is_kept_in_the_project_and_a_wrong_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let path = dir.path().join("logo.png");
        image::RgbaImage::new(40, 20).save(&path).unwrap();
        d.app.set_logo_from(&path).unwrap();
        let kept = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            project.info().properties.contains_key(LOGO_KEY)
        };
        assert!(kept(&d));
        std::fs::write(&path, "no picture").unwrap();
        assert!(d.app.set_logo_from(&path).is_err());
        assert!(kept(&d), "the logo that was there stays");
    }

    #[test]
    fn the_fields_to_fill_in_are_the_ones_the_program_does_not_know() {
        let block = &TitleBlock::builtin()[0];
        assert_eq!(
            own_fields(block),
            [
                "company",
                "customer",
                "order_number",
                "drawing_number",
                "drawn_by",
                "checked_by"
            ]
        );
        assert_eq!(field_name("order_number"), "Order number");
    }
}
