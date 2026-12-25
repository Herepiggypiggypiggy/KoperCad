//! Draw frame or line: the `draw.shape` command. A small window with what to draw (frame, line,
//! arrow, ellipse, dimension) and how it looks; two clicks on the page draw it. With a drawn shape selected
//! the same window changes that one: its caption, size and look. A shape is a free text with an
//! outline (`novo_symbols::page_shape`), so it moves, copies and prints like any text.
//!
//! Where the user finds it: Draw > Arrange > Draw frame or line, or Ctrl+K "frame" (with `frame`,
//! `line`, `arrow` or `ellipse` it starts drawing at once).

use eframe::egui;
use novo_canvas::model::page_shape;
use novo_core::{AnyId, Project, Text, TextContent, TextId, Value};
use novo_symbols::dimension::Along;
use novo_symbols::page_shape::{LineStyle, PageShape, SHAPE_KEY, ShapeKind, WIDTHS_MM};
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The colours on offer; `None` is the ink of the drawing.
const COLORS: [(&str, Option<[u8; 3]>); 6] = [
    ("Ink", None),
    ("Grey", Some([128, 128, 128])),
    ("Red", Some([205, 50, 45])),
    ("Orange", Some([215, 125, 20])),
    ("Green", Some([40, 145, 80])),
    ("Blue", Some([45, 110, 205])),
];

/// The Frames and lines window while it is open.
pub(crate) struct ShapesWindow {
    /// How the next shape looks.
    pub(super) look: PageShape,
    /// The caption being typed, with the shape it belongs to.
    caption: Option<(TextId, String)>,
    /// The field for the words gets the keyboard.
    ask_words: bool,
}

fn words(project: &Project, id: TextId) -> String {
    match project.text(id).map(|t| &t.content) {
        Some(TextContent::Literal { text }) => text.clone(),
        _ => String::new(),
    }
}

/// The colour picker of what is drawn on a page; whether another one was picked.
pub(super) fn color_ui(ui: &mut egui::Ui, salt: &str, color: &mut Option<[u8; 3]>) -> bool {
    ui.label("Colour");
    colors_ui(ui, salt, color, "Ink")
}

/// The list of colours; `none` is the name of having no colour chosen.
fn colors_ui(ui: &mut egui::Ui, salt: &str, color: &mut Option<[u8; 3]>, none: &str) -> bool {
    let own = color.filter(|c| !COLORS.iter().any(|o| o.1 == Some(*c)));
    let choices: Vec<_> = COLORS
        .iter()
        .map(|&(name, c)| (c, if c.is_none() { none } else { name }))
        .chain(own.map(|c| (Some(c), "Own")))
        .collect();
    novo_theme::kit::dropdown_of_sized(ui, salt, color, &choices, 80.0)
}

/// A choice of sizes in mm; one that is not on the list stays on offer.
pub(super) fn size_ui(ui: &mut egui::Ui, salt: &str, mm: &mut f64, sizes: &[f64]) -> bool {
    let own = (!sizes.contains(mm)).then_some(*mm);
    let sizes = sizes.iter().copied().chain(own);
    let choices: Vec<_> = sizes.map(|s| (s, format!("{s} mm"))).collect();
    novo_theme::kit::dropdown_of_sized(ui, salt, mm, &choices, 80.0)
}

/// What a dimension measures, where its line stands and the scale of the drawing.
fn measure_ui(ui: &mut egui::Ui, shape: &mut PageShape) -> bool {
    let mut changed = false;
    let mut measure = shape.measure.unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Measure");
        let mut at = Along::ALL
            .iter()
            .position(|a| *a == measure.along)
            .unwrap_or(0);
        if widgets::segmented(ui, &mut at, &Along::ALL.map(Along::label)) {
            measure.along = Along::ALL[at];
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Line at");
        let field = ui
            .add(
                novo_theme::kit::NumberField::new(&mut measure.away_mm)
                    .range(-500.0..=500.0)
                    .decimals(1)
                    .width(56.0),
            )
            .on_hover_text("From what it measures. Below zero it stands on the other side");
        changed |= novo_theme::kit::number_committed(ui, &field);
        ui.weak("mm");
        ui.add_space(8.0);
        ui.label("Scale 1 :");
        let field = ui
            .add(
                novo_theme::kit::NumberField::new(&mut measure.scale)
                    .range(0.01..=10_000.0)
                    .decimals(2)
                    .width(64.0),
            )
            .on_hover_text("The scale of the drawing it is on: the number is the real size");
        changed |= novo_theme::kit::number_committed(ui, &field);
    });
    if changed {
        shape.measure = Some(measure);
    }
    changed
}

/// The controls for how a shape looks; whether one was changed.
fn look_ui(ui: &mut egui::Ui, shape: &mut PageShape) -> bool {
    let mut changed = false;
    if shape.kind == ShapeKind::Dimension {
        // A dimension is always drawn with whole lines.
        changed |= measure_ui(ui, shape);
        ui.horizontal(|ui| changed |= width_ui(ui, shape));
        return changed;
    }
    ui.horizontal(|ui| {
        ui.label("Line");
        let mut at = LineStyle::ALL.iter().position(|s| *s == shape.style);
        let mut style = at.take().unwrap_or(0);
        if widgets::segmented(ui, &mut style, &LineStyle::ALL.map(LineStyle::label)) {
            shape.style = LineStyle::ALL[style];
            changed = true;
        }
    });
    ui.horizontal(|ui| changed |= width_ui(ui, shape));
    if shape.kind.can_be_filled() {
        ui.horizontal(|ui| {
            ui.label("Inside")
                .on_hover_text("A light tint under the circuit, to show a zone");
            changed |= colors_ui(ui, "shape_fill", &mut shape.fill, "Empty");
        });
    }
    changed
}

/// The width and colour of the line.
fn width_ui(ui: &mut egui::Ui, shape: &mut PageShape) -> bool {
    ui.label("Width");
    let width = size_ui(ui, "shape_width", &mut shape.width_mm, &WIDTHS_MM);
    color_ui(ui, "shape_colour", &mut shape.color) || width
}

impl NovoApp {
    pub(super) fn open_shapes(&mut self, argument: Option<&str>) {
        let typed = argument.map(|a| a.trim().to_lowercase());
        let kind = ShapeKind::ALL
            .into_iter()
            .find(|k| typed.as_deref() == Some(k.label().to_lowercase().as_str()))
            .or((typed.as_deref() == Some("qr")).then_some(ShapeKind::Qr));
        let mut win = self.wb.engineering.shapes.take().unwrap_or(ShapesWindow {
            look: PageShape::new(ShapeKind::Frame, [0.0, 0.0]),
            caption: None,
            ask_words: false,
        });
        if let Some(kind) = kind {
            win.look.kind = kind;
        }
        // Asked for from the menu with a shape selected: that one is to be changed.
        if (kind.is_some() || self.selected_shape().is_none())
            && let Some(view) = self.canvas.schematic()
        {
            view.editor.begin_shape(win.look.clone());
        }
        self.wb.engineering.shapes = Some(win);
    }

    /// The one selected shape.
    fn selected_shape(&self) -> Option<(TextId, PageShape)> {
        let selection = self.selection();
        let [AnyId::Text(id)] = selection.as_slice() else {
            return None;
        };
        let project = self.backend.document()?.project();
        // A table has a window of its own.
        let shape = page_shape(project.text(*id)?).filter(|s| s.kind != ShapeKind::Table)?;
        Some((*id, shape))
    }

    pub(super) fn change_shape(&mut self, id: TextId, shape: &PageShape, caption: Option<String>) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Change shape", |tx| {
            tx.update::<Text>(id, |t| {
                t.properties
                    .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
                if let Some(text) = caption {
                    t.content = TextContent::Literal { text };
                }
            })
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Change shape: {e}")),
        }
    }

    pub(super) fn shapes_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.shapes.take() else {
            return;
        };
        if let Some(view) = self.canvas.schematic()
            && let Some(code) = view.editor.take_wants_words()
        {
            view.select_ids(&[code.into()]);
            win.ask_words = true;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let selected = self.selected_shape();
        // The caption typed so far belongs to one shape; another one starts with its own words.
        if win.caption.as_ref().map(|c| c.0) != selected.as_ref().map(|s| s.0) {
            win.caption = selected.as_ref().map(|(id, _)| (*id, words(project, *id)));
        }
        let drawing = self
            .canvas
            .schematic_ref()
            .and_then(|v| v.editor.drawing_shape())
            .map(|s| s.look.kind);
        let mut open = true;
        let mut begin = None;
        let mut look_changed = false;
        let mut change = None;
        super::panel::dialog(ctx, "Frames and lines", [300.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Draws a frame, line, arrow, ellipse, cloud, QR code or dimension on the page: two clicks for each, \
until Esc. They are drawing only and have no part in the circuit. Select one on the page to change \
its words, size or look here. The words of a QR code are what a phone reads from it, such as the \
address of a manual. A dimension shows the distance between its two points at the scale you give; \
words typed on it come after the number.",
                );
                ui.horizontal_wrapped(|ui| {
                    for kind in ShapeKind::ALL {
                        if ui
                            .selectable_label(drawing == Some(kind), kind.label())
                            .on_hover_text("Two clicks on the page")
                            .clicked()
                        {
                            begin = Some(kind);
                        }
                    }
                });
                ui.add_space(4.0);
                match &selected {
                    None => {
                        look_changed = look_ui(ui, &mut win.look);
                        ui.weak("For the next one you draw");
                    }
                    Some((id, shape)) => {
                        widgets::section_label(ui, "Selected");
                        let mut shape = shape.clone();
                        // Neither has a line of its own, and both keep their proportions.
                        let qr = shape.kind == ShapeKind::Qr;
                        let picture = qr || shape.kind == ShapeKind::Picture;
                        let mut changed = !picture && look_ui(ui, &mut shape);
                        ui.horizontal(|ui| {
                            let names = if shape.kind.encloses() {
                                ["Width", "Height"]
                            } else {
                                ["Across", "Down"]
                            };
                            for (name, i) in names.into_iter().zip(0..) {
                                ui.label(name);
                                let mut mm = shape.to[i];
                                let field = ui.add(
                                    novo_theme::kit::NumberField::new(&mut mm)
                                        .range(-2000.0..=2000.0)
                                        .decimals(1)
                                        .width(64.0),
                                );
                                if novo_theme::kit::number_committed(ui, &field) {
                                    let mut sized = shape.clone();
                                    sized.to[i] = mm;
                                    if picture {
                                        // The other side follows, or the picture gets out of shape.
                                        let [x, y] = shape.to;
                                        sized.to[1 - i] = shape.to[1 - i] * (mm / [x, y][i]).abs();
                                    }
                                    if mm != shape.to[i] && !sized.is_tiny() {
                                        shape = sized;
                                        changed = true;
                                    }
                                }
                            }
                            ui.weak("mm");
                        });
                        let mut caption = None;
                        if let Some((_, text)) = &mut win.caption {
                            ui.horizontal(|ui| {
                                ui.label("Words");
                                let field = ui.add(
                                    egui::TextEdit::singleline(text)
                                        .desired_width(200.0)
                                        .hint_text(if qr { "https://..." } else { "None" }),
                                );
                                if std::mem::take(&mut win.ask_words) {
                                    field.request_focus();
                                }
                                if field.lost_focus() && *text != words(project, *id) {
                                    caption = Some(text.trim().to_owned());
                                }
                            });
                        }
                        if changed || caption.is_some() {
                            change = Some((*id, shape, caption));
                        }
                    }
                }
            });
        if look_changed && let Some(view) = self.canvas.schematic() {
            view.editor.set_shape_look(win.look.clone());
        }
        if let Some(kind) = begin {
            win.look.kind = kind;
            if let Some(view) = self.canvas.schematic() {
                view.canvas.selection.clear();
                view.editor.begin_shape(win.look.clone());
            }
        }
        if let Some((id, shape, caption)) = change {
            self.change_shape(id, &shape, caption);
        }
        if open {
            self.wb.engineering.shapes = Some(win);
        } else if drawing.is_some()
            && let Some(view) = self.canvas.schematic()
        {
            view.editor.leave_tool();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_canvas::model::page_shape;
    use novo_core::Point;
    use novo_symbols::page_shape::{LineStyle, ShapeKind};

    #[test]
    fn two_clicks_draw_a_frame_that_can_be_changed_and_undone() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("draw.shape"));
        d.app.run_command(&ctx, "draw.shape", Some("frame"));
        d.frame();
        let page = d.app.current_page.unwrap();
        let click = |d: &mut Drive, x: f64, y: f64| {
            let doc = d.app.backend.document_mut().unwrap();
            let view = d.app.canvas.schematic().unwrap();
            view.editor.hover(doc, page, Point::new(x, y), 1.0);
            view.editor.click(doc, page, Point::new(x, y), 1.0);
        };
        click(&mut d, 40.0, 40.0);
        click(&mut d, 120.0, 100.0);
        d.frame();
        let shapes = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            project
                .texts()
                .filter_map(|t| Some((t.id, t.placement.offset, page_shape(t)?)))
                .collect::<Vec<_>>()
        };
        let all = shapes(&d);
        assert_eq!(all.len(), 1);
        let (id, at, mut shape) = all[0].clone();
        assert_eq!((at.x, at.y), (40.0, 40.0));
        assert_eq!((shape.kind, shape.to), (ShapeKind::Frame, [80.0, 60.0]));
        // The page draws it, words or not.
        let scene = d.app.canvas.schematic_ref().unwrap().scene().unwrap();
        let item = scene.scene().get(novo_canvas::model::item_id(id)).unwrap();
        assert_eq!((item.primitives.len(), item.labels.len()), (1, 0));
        shape.style = LineStyle::DashDot;
        d.app.change_shape(id, &shape, Some("Field".into()));
        d.frame();
        let scene = d.app.canvas.schematic_ref().unwrap().scene().unwrap();
        let item = scene.scene().get(novo_canvas::model::item_id(id)).unwrap();
        assert!(item.primitives.len() > 10);
        assert_eq!(item.labels[0].text, "Field");
        d.app.run(&ctx, Action::Undo);
        d.app.run(&ctx, Action::Undo);
        assert!(shapes(&d).is_empty());
    }

    #[test]
    fn a_drawn_code_is_selected_and_asks_for_its_words() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.run_command(&ctx, "draw.shape", Some("qr"));
        d.frame();
        let page = d.app.current_page.unwrap();
        for (x, y) in [(40.0, 40.0), (80.0, 90.0)] {
            let doc = d.app.backend.document_mut().unwrap();
            let view = d.app.canvas.schematic().unwrap();
            view.editor.hover(doc, page, Point::new(x, y), 1.0);
            view.editor.click(doc, page, Point::new(x, y), 1.0);
        }
        d.frame();
        let (_, shape) = d.app.selected_shape().expect("the code is selected");
        assert_eq!((shape.kind, shape.to), (ShapeKind::Qr, [52.0, 52.0]));
        let view = d.app.canvas.schematic_ref().unwrap();
        assert!(view.editor.drawing_shape().is_none(), "one at a time");
        d.frame();
        assert!(
            ctx.memory(|m| m.focused()).is_some(),
            "the words can be typed"
        );
    }
}
