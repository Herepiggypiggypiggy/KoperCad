//! Table on the page: the `draw.table` command. A window with the cells of a table, typed or pasted
//! from a spreadsheet, and one click on the drawing that places it. With a table selected the same
//! window changes that one. A table is a free text with its cells as words
//! (`novo_symbols::page_table`), so it moves, copies and prints like any text.
//!
//! Where the user finds it: Draw > Arrange > Table on the page..., a double click on a drawn table,
//! or Ctrl+K "table".

use eframe::egui;
use novo_canvas::model::page_shape;
use novo_core::{AnyId, Text, TextContent, TextId, Value};
use novo_symbols::page_shape::{PageShape, SHAPE_KEY, ShapeKind, WIDTHS_MM};
use novo_symbols::page_table::Cells;
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The text heights on offer, in mm.
const SIZES: [f64; 5] = [1.8, 2.0, 2.5, 3.5, 5.0];
/// The width of a cell in the window, in points.
const CELL: f32 = 104.0;

/// What a table is: its cells, how it looks and the height of its texts.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Table {
    pub(super) cells: Cells,
    pub(super) look: PageShape,
    pub(super) height_mm: f64,
}

/// The window while it is open.
pub(crate) struct TableWindow {
    pub(super) table: Table,
    /// The table on the page that is being changed, and how it was read last.
    target: Option<(TextId, Table)>,
    /// The cell that has the keys.
    cell: Option<(usize, usize)>,
}

impl TableWindow {
    fn new() -> Self {
        let mut look = PageShape::new(ShapeKind::Table, [0.0, 0.0]);
        look.header = true;
        TableWindow {
            table: Table {
                cells: Cells::blank(4, 3),
                look,
                height_mm: Text::DEFAULT_HEIGHT_MM,
            },
            target: None,
            cell: None,
        }
    }
}

fn read(text: &Text) -> Option<Table> {
    let look = page_shape(text).filter(|s| s.kind == ShapeKind::Table)?;
    let TextContent::Literal { text: words } = &text.content else {
        return None;
    };
    Some(Table {
        cells: Cells::parse(words),
        look,
        height_mm: text.height_mm,
    })
}

/// A block of cells on its way in from the clipboard; what is only words is left to the field.
fn take_block(ctx: &egui::Context) -> Option<Cells> {
    ctx.input_mut(|i| {
        let at = i.events.iter().position(
            |e| matches!(e, egui::Event::Paste(t) if t.trim_end().contains(['\t', '\n'])),
        )?;
        match i.events.remove(at) {
            egui::Event::Paste(text) => Some(Cells::parse(&text)),
            _ => None,
        }
    })
}

/// The look of the whole table; whether something was changed.
fn look_ui(ui: &mut egui::Ui, table: &mut Table) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Text");
        changed |= super::shapes::size_ui(ui, "table_text", &mut table.height_mm, &SIZES);
        ui.label("Lines");
        changed |=
            super::shapes::size_ui(ui, "table_lines", &mut table.look.width_mm, &WIDTHS_MM);
        changed |= super::shapes::color_ui(ui, "table_colour", &mut table.look.color);
        changed |= ui
            .checkbox(&mut table.look.header, "First row is a header")
            .changed();
    });
    changed
}

/// The buttons that add and take away rows and columns; whether one was pressed. They work at the
/// cell with the keys, or at the end.
fn size_ui(ui: &mut egui::Ui, cells: &mut Cells, cell: Option<(usize, usize)>) -> bool {
    use novo_symbols::page_table::{MOST_COLUMNS, MOST_ROWS};
    let (rows, columns) = (cells.rows.len(), cells.columns());
    let (r, c) = cell.map_or((rows - 1, columns - 1), |(r, c)| {
        (r.min(rows - 1), c.min(columns - 1))
    });
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        let mut button = |name: &str, hint: &str, on: bool| {
            ui.add_enabled(on, egui::Button::new(name))
                .on_hover_text(hint)
                .clicked()
        };
        if button("Add row", "Below the cell you are in", rows < MOST_ROWS) {
            cells.rows.insert(r + 1, vec![String::new(); columns]);
            done = true;
        }
        if button(
            "Add column",
            "To the right of the cell you are in",
            columns < MOST_COLUMNS,
        ) {
            cells
                .rows
                .iter_mut()
                .for_each(|l| l.insert(c + 1, String::new()));
            done = true;
        }
        if button("Remove row", "The row of the cell you are in", rows > 1) {
            cells.rows.remove(r);
            done = true;
        }
        if button(
            "Remove column",
            "The column of the cell you are in",
            columns > 1,
        ) {
            cells.rows.iter_mut().for_each(|l| {
                l.remove(c);
            });
            done = true;
        }
    });
    done
}

impl NovoApp {
    pub(super) fn open_table(&mut self) {
        if self.wb.engineering.table.is_none() {
            self.wb.engineering.table = Some(TableWindow::new());
        }
    }

    /// Opens the window on `cells`, ready to be placed.
    pub(super) fn open_table_with(&mut self, cells: Cells) {
        if let Some(view) = self.canvas.schematic() {
            view.canvas.selection.clear();
        }
        let mut win = TableWindow::new();
        win.table.cells = cells;
        self.wb.engineering.table = Some(win);
    }

    /// The one selected table.
    fn selected_table(&self) -> Option<(TextId, Table)> {
        let selection = self.selection();
        let [AnyId::Text(id)] = selection.as_slice() else {
            return None;
        };
        let text = self.backend.document()?.project().text(*id)?;
        Some((*id, read(text)?))
    }

    pub(super) fn change_table(&mut self, id: TextId, table: &Table) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Change table", |tx| {
            tx.update::<Text>(id, |t| {
                t.content = TextContent::Literal {
                    text: table.cells.to_text(),
                };
                t.height_mm = table.height_mm;
                let look = Value::Text(table.look.to_text());
                t.properties.insert(SHAPE_KEY.into(), look);
            })
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Change table: {e}")),
        }
    }

    pub(super) fn table_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.table.take() else {
            return;
        };
        if self.backend.document().is_none() {
            return;
        }
        // Another table was selected, or this one was changed by undo: read it again. What is
        // typed in a cell is written when the cell is left.
        let selected = self.selected_table();
        if win.target != selected {
            match &selected {
                Some((_, table)) => win.table = table.clone(),
                // Deselected: the cells stay for a next one, like a form that was filled in.
                None => win.cell = None,
            }
            win.target.clone_from(&selected);
        }
        let mut changed = false;
        if let Some((r, c)) = win.cell
            && let Some(block) = take_block(ctx)
        {
            win.table.cells.paste(r, c, &block);
            changed = true;
        }
        let placing = (self.canvas.schematic_ref())
            .and_then(|v| v.editor.drawing_shape())
            .is_some_and(|s| s.table.is_some());
        let mut open = true;
        let mut place = false;
        super::panel::dialog(ctx, "Table on the page", [380.0, 340.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Type in the cells, or copy cells in a spreadsheet and paste them in the first \
one. Place on the page, then click where the top left corner goes. The columns are as wide as \
their words, and a column of numbers is set to the right. Fields such as {page} are filled in. \
Select a table on the drawing to change it here.",
                );
                changed |= look_ui(ui, &mut win.table);
                changed |= size_ui(ui, &mut win.table.cells, win.cell);
                ui.add_space(4.0);
                let height = (ui.available_height() - 40.0).max(120.0);
                let mut cell = None;
                egui::ScrollArea::both()
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Grid::new("table_cells")
                            .spacing([2.0, 2.0])
                            .show(ui, |ui| {
                                for (r, row) in win.table.cells.rows.iter_mut().enumerate() {
                                    for (c, words) in row.iter_mut().enumerate() {
                                        let edit = egui::TextEdit::singleline(words)
                                            .id_salt(("table_cell", r, c))
                                            .desired_width(CELL)
                                            .min_size(egui::vec2(CELL, 0.0));
                                        let field = ui.add(edit);
                                        if field.has_focus() {
                                            cell = Some((r, c));
                                        }
                                        changed |= field.lost_focus();
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if cell.is_some() {
                    win.cell = cell;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if selected.is_some() {
                        ui.weak("Changes go to the selected table");
                    } else {
                        let blank = win.table.cells.is_blank();
                        let button = ui
                            .add_enabled_ui(!blank, |ui| {
                                widgets::primary_button(ui, "Place on the page")
                            })
                            .inner
                            .on_hover_text("Then click where the top left corner goes")
                            .on_disabled_hover_text("Fill in a cell first");
                        place = button.clicked();
                        if placing {
                            ui.weak("Click where the top left corner goes");
                        }
                    }
                });
            });
        if place && let Some(view) = self.canvas.schematic() {
            view.canvas.selection.clear();
            let words = win.table.cells.to_text();
            view.editor
                .begin_table(win.table.look.clone(), words, win.table.height_mm);
        }
        if changed
            && let Some((id, before)) = &win.target
            && win.table != *before
        {
            self.change_table(*id, &win.table);
            // Read back as it is kept, so the next frame does not take it for another one.
            win.target = self.selected_table();
        }
        if open {
            self.wb.engineering.table = Some(win);
        } else if placing && let Some(view) = self.canvas.schematic() {
            view.editor.leave_tool();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::Point;
    use novo_symbols::page_table::Cells;

    #[test]
    fn a_pasted_table_is_placed_with_one_click_and_changed_as_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("draw.table"));
        d.app.run_command(&ctx, "draw.table", None);
        d.frame();
        let win = d.app.wb.engineering.table.as_mut().unwrap();
        win.table.cells = Cells::parse("Motor\tkW\n-M1\t5.5\n-M2\t11");
        let table = win.table.clone();
        let view = d.app.canvas.schematic().unwrap();
        view.editor
            .begin_table(table.look.clone(), table.cells.to_text(), table.height_mm);
        d.click(Point::new(80.0, 80.0));
        d.frame();
        let texts = |d: &Drive| -> Vec<novo_core::Text> {
            let project = d.app.backend.document().unwrap().project();
            project.texts().cloned().collect()
        };
        let made = texts(&d);
        assert_eq!(made.len(), 1);
        assert_eq!(super::read(&made[0]).unwrap(), table);
        // Six cells, the outline, two lines between the rows and one between the columns.
        let scene = d.app.canvas.schematic_ref().unwrap().scene().unwrap();
        let item = novo_canvas::model::item_id(made[0].id);
        let item = scene.scene().get(item).unwrap();
        assert_eq!((item.primitives.len(), item.labels.len()), (4, 6));

        let id = made[0].id;
        d.app.canvas.schematic().unwrap().select_ids(&[id.into()]);
        d.frame();
        let win = d.app.wb.engineering.table.as_ref().unwrap();
        assert_eq!(win.target.as_ref().map(|t| t.0), Some(id));
        let mut more = table.clone();
        more.cells.paste(3, 0, &Cells::parse("-M3\t15"));
        d.app.change_table(id, &more);
        d.frame();
        let win = d.app.wb.engineering.table.as_ref().unwrap();
        assert_eq!(win.table.cells.rows.len(), 4);
        d.app.run(&ctx, Action::Undo);
        d.frame();
        let win = d.app.wb.engineering.table.as_ref().unwrap();
        assert_eq!(win.table, table, "undo shows in the window too");
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert!(texts(&d).is_empty());
    }
}
