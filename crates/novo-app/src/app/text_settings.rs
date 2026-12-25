//! Text settings: the `draw.text_settings` command. The size, turn, alignment and colour of the
//! selected texts, and the words of one text with the fields it can show: a text on a page can
//! hold `{page.title}`, `{page}` or a property of the project, like a cell of the title block.
//! With no text selected the window sets how the next text looks.
//!
//! Where the user finds it: right-click a text > Text settings, or Ctrl+K "text settings".

use eframe::egui;
use novo_canvas::model::page_shape;
use novo_core::{AnyId, Rotation, Text, TextAnchor, TextContent, TextId, Value};
use novo_editor::TextLook;
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The sizes on offer, mm.
const SIZES: [f64; 8] = [1.8, 2.5, 3.5, 5.0, 7.0, 10.0, 14.0, 20.0];

const TURNS: [(&str, Rotation); 3] = [
    ("Level", Rotation::R0),
    ("Upward", Rotation::R270),
    ("Downward", Rotation::R90),
];

const SIDES: [(&str, [TextAnchor; 3]); 3] = [
    (
        "Left",
        [
            TextAnchor::TopLeft,
            TextAnchor::MiddleLeft,
            TextAnchor::BottomLeft,
        ],
    ),
    (
        "Middle",
        [
            TextAnchor::TopCenter,
            TextAnchor::MiddleCenter,
            TextAnchor::BottomCenter,
        ],
    ),
    (
        "Right",
        [
            TextAnchor::TopRight,
            TextAnchor::MiddleRight,
            TextAnchor::BottomRight,
        ],
    ),
];

/// The Text settings window while it is open.
#[derive(Default)]
pub(crate) struct TextSettings {
    /// The words being typed, with the text they belong to.
    words: Option<(TextId, String)>,
}

/// Which row (top, middle, bottom) and side an anchor is.
fn place_of(anchor: TextAnchor) -> (usize, usize) {
    SIDES
        .iter()
        .enumerate()
        .find_map(|(side, (_, rows))| {
            rows.iter()
                .position(|a| *a == anchor)
                .map(|row| (row, side))
        })
        .unwrap_or((2, 0))
}

/// Takes over from `new` only what differs from `old`, so texts of different sizes keep them
/// while all turn.
fn changed_part(old: &TextLook, new: &TextLook, of: &mut TextLook) {
    if new.height_mm != old.height_mm {
        of.height_mm = new.height_mm;
    }
    if new.rotation != old.rotation {
        of.rotation = new.rotation;
    }
    if new.anchor != old.anchor {
        let (row, _) = place_of(of.anchor);
        let (_, side) = place_of(new.anchor);
        of.anchor = SIDES[side].1[row];
    }
    if new.color != old.color {
        of.color = new.color;
    }
    if new.screen_only != old.screen_only {
        of.screen_only = new.screen_only;
    }
}

fn look_ui(ui: &mut egui::Ui, look: &mut TextLook) {
    ui.horizontal(|ui| {
        ui.label("Size");
        super::shapes::size_ui(ui, "text_size", &mut look.height_mm, &SIZES);
        super::shapes::color_ui(ui, "text_colour", &mut look.color);
    });
    ui.horizontal(|ui| {
        ui.label("Direction");
        for (name, turn) in TURNS {
            ui.selectable_value(&mut look.rotation, turn, name);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Align");
        let (row, side) = place_of(look.anchor);
        for (at, (name, rows)) in SIDES.iter().enumerate() {
            if ui.selectable_label(side == at, *name).clicked() {
                look.anchor = rows[row];
            }
        }
    });
    ui.checkbox(&mut look.screen_only, "On screen only")
        .on_hover_text("A note to yourself or a colleague: not printed, not in a PDF or a picture");
}

impl NovoApp {
    pub(super) fn open_text_settings(&mut self) {
        self.wb.engineering.text_settings = Some(TextSettings::default());
    }

    /// The selected texts, without the drawn shapes.
    fn selected_texts(&self) -> Vec<TextId> {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return Vec::new();
        };
        self.selection()
            .iter()
            .filter_map(|&id| match id {
                AnyId::Text(id) => Some(id),
                _ => None,
            })
            .filter(|&id| project.text(id).is_some_and(|t| page_shape(t).is_none()))
            .collect()
    }

    pub(super) fn change_text_look(&mut self, ids: &[TextId], old: &TextLook, new: &TextLook) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Change text", |tx| {
            for &id in ids {
                tx.update::<Text>(id, |t| {
                    let mut look = TextLook::of(t);
                    changed_part(old, new, &mut look);
                    look.put_on(t);
                })?;
            }
            Ok(())
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Change text: {e}")),
        }
    }

    pub(super) fn change_words(&mut self, id: TextId, words: String) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let content = TextContent::Literal { text: words };
        match doc.transact("Edit text", |tx| tx.set_text(id, Some(content), None)) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Edit text: {e}")),
        }
    }

    /// The fields a text can show, with what each is: the fixed ones, then the text properties of
    /// the page and the project.
    fn text_fields(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = super::title_block::FIELDS
            .iter()
            .filter(|(name, _)| *name != "logo")
            .map(|(name, what)| ((*name).to_owned(), (*what).to_owned()))
            .collect();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return out;
        };
        let page = self.current_page.and_then(|p| project.page(p));
        let bags = [
            (page.map(|p| &p.properties), "of this page"),
            (Some(&project.info().properties), "of the project"),
        ];
        for (bag, whose) in bags {
            for (key, value) in bag.into_iter().flatten() {
                // A setting such as the title block itself is long and no field.
                if let Value::Text(text) = value
                    && !text.is_empty()
                    && text.chars().count() <= 60
                    && !text.contains('\n')
                    && !key.contains('.')
                    && out.iter().all(|(name, _)| name != key)
                {
                    out.push((key.clone(), format!("{text} ({whose})")));
                }
            }
        }
        out
    }

    pub(super) fn text_settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.text_settings.take() else {
            return;
        };
        let ids = self.selected_texts();
        let fields = self.text_fields();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let first = ids.first().and_then(|&id| project.text(id));
        let old = match first {
            Some(text) => TextLook::of(text),
            None => self
                .canvas
                .schematic_ref()
                .map(|v| v.editor.text_look)
                .unwrap_or_default(),
        };
        let stored = match (first.map(|t| (&t.content, t.id)), ids.len()) {
            (Some((TextContent::Literal { text }, id)), 1) => Some((id, text.clone())),
            _ => None,
        };
        if win.words.as_ref().map(|w| w.0) != stored.as_ref().map(|s| s.0) {
            win.words = stored.clone();
        }
        let mut new = old;
        let mut open = true;
        let mut words = None;
        super::panel::dialog(ctx, "Text settings", [320.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "The size, direction, alignment and colour of the selected texts. A field \
between braces, such as {page.title}, shows what the project says there and follows it.",
                );
                match ids.len() {
                    0 => widgets::section_label(ui, "The next text you add"),
                    1 => widgets::section_label(ui, "Selected text"),
                    n => widgets::section_label(ui, &format!("{n} selected texts")),
                };
                look_ui(ui, &mut new);
                if let (Some((id, typed)), Some((_, stored))) = (&mut win.words, &stored) {
                    ui.add_space(4.0);
                    widgets::section_label(ui, "Words");
                    let field = ui.add(
                        egui::TextEdit::multiline(typed)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    let mut done = field.lost_focus();
                    ui.menu_button("Insert field", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for (name, what) in &fields {
                                    if ui.button(format!("{{{name}}}  {what}")).clicked() {
                                        if !typed.is_empty() && !typed.ends_with([' ', '\n']) {
                                            typed.push(' ');
                                        }
                                        typed.push_str(&format!("{{{name}}}"));
                                        done = true;
                                        ui.close();
                                    }
                                }
                            });
                    });
                    if done && typed.trim().is_empty() {
                        // A text without words cannot be seen; Delete is the way to remove it.
                        typed.clone_from(stored);
                    } else if done && typed.trim() != stored {
                        words = Some((*id, typed.trim().to_owned()));
                    }
                }
            });
        if new != old {
            if ids.is_empty() {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.text_look = new;
                }
            } else {
                self.change_text_look(&ids, &old, &new);
            }
        }
        if let Some((id, words)) = words {
            self.change_words(id, words);
        }
        if open {
            self.wb.engineering.text_settings = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::Point;

    #[test]
    fn a_text_gets_its_look_and_shows_the_fields_of_its_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("draw.text_settings"));
        d.app.run_command(&ctx, "draw.text_settings", None);
        d.frame();
        let page = d.app.current_page.unwrap();
        let doc = d.app.backend.document_mut().unwrap();
        let view = d.app.canvas.schematic().unwrap();
        // The next text takes the look that was set with nothing selected.
        view.editor.text_look.height_mm = 7.0;
        let id = view
            .editor
            .add_note(
                doc,
                page,
                Point::new(60.0, 60.0),
                "Sheet {page}: {page.title}",
            )
            .unwrap();
        let ((), changes) = doc
            .transact("Title", |tx| {
                tx.update::<novo_core::Page>(page, |p| p.title = "Pump".into())
            })
            .unwrap();
        d.app.changed_outside_canvas(&changes);
        d.frame();
        let label = |d: &Drive| {
            let scene = d.app.canvas.schematic_ref().unwrap().scene().unwrap();
            let item = scene.scene().get(novo_canvas::model::item_id(id)).unwrap();
            item.labels[0].clone()
        };
        assert_eq!(label(&d).text, "Sheet 1: Pump");
        assert_eq!(label(&d).height, 7.0);
        let text = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            TextLook::of(project.text(id).unwrap())
        };
        let old = text(&d);
        let mut new = old;
        new.color = Some([205, 50, 45]);
        new.rotation = Rotation::R270;
        d.app.change_text_look(&[id], &old, &new);
        d.app
            .change_words(id, "{page.title} {no.such.field}".into());
        d.frame();
        assert_eq!((text(&d).height_mm, text(&d).color), (7.0, new.color));
        // A name that nothing carries stays as typed.
        assert_eq!(label(&d).text, "Pump {no.such.field}");
        for _ in 0..2 {
            d.app.run(&ctx, Action::Undo);
        }
        assert_eq!(text(&d), old);
    }

    #[test]
    fn a_change_leaves_what_differs_between_the_texts_alone() {
        let old = TextLook::default();
        let mut new = old;
        new.anchor = TextAnchor::BottomRight;
        let mut other = TextLook {
            height_mm: 10.0,
            anchor: TextAnchor::TopLeft,
            ..old
        };
        changed_part(&old, &new, &mut other);
        assert_eq!(other.height_mm, 10.0);
        assert_eq!(other.anchor, TextAnchor::TopRight);
    }
}
