//! The rename box (F2).

use super::*;

impl SchematicView {
    pub(super) fn rename_popup(&mut self, ctx: &egui::Context, document: &mut Document) {
        let Some(rename) = &mut self.rename else {
            return;
        };
        let (enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        let mut close = escape;
        let opened_now = rename.focus;
        let area = egui::Area::new(egui::Id::new("novo-editor-rename"))
            .order(egui::Order::Foreground)
            .fixed_pos(rename.anchor)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(220.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut rename.text).desired_width(f32::INFINITY),
                    );
                    if rename.focus {
                        edit.request_focus();
                        rename.focus = false;
                        // The old text is selected: typing replaces it instead
                        // of appending to it.
                        if let Some(mut state) = egui::TextEdit::load_state(ctx, edit.id) {
                            let all = egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(rename.text.chars().count()),
                            );
                            state.cursor.set_char_range(Some(all));
                            state.store(ctx, edit.id);
                        }
                    }
                    if edit.changed()
                        && let RenameTarget::Device(device) = rename.target
                    {
                        rename.error = self
                            .editor
                            .check_rename(document, device, &rename.text)
                            .err();
                    }
                    match &rename.error {
                        Some(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                            ui.weak("Esc cancels");
                        }
                        None => {
                            let feed = matches!(
                                rename.target,
                                RenameTarget::Label(s) if matches!(
                                    document.project().symbol(s).map(|s| &s.role),
                                    Some(novo_core::SymbolRole::PotentialFeed { .. })
                                )
                            );
                            ui.weak(if feed {
                                "Enter sets the feed's potential · Esc cancels"
                            } else if matches!(
                                rename.target,
                                RenameTarget::Note(_) | RenameTarget::NewNote(..)
                            ) {
                                "Enter sets the text · Esc cancels"
                            } else if rename.text.trim().is_empty() {
                                "Empty: Enter joins the device on its left · Esc cancels"
                            } else {
                                "Enter renames · Esc cancels"
                            });
                        }
                    }
                });
            });
        // A click anywhere else on the drawing closes the box, as for any popup.
        let clicked_outside = !opened_now
            && ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !area.response.rect.contains(p))
            });
        if clicked_outside {
            close = true;
        }
        if enter {
            let done = match rename.target {
                RenameTarget::Device(device) => self.editor.rename(document, device, &rename.text),
                RenameTarget::Label(symbol) => document
                    .transact("Rename", |tx| {
                        Ok(crate::edit::rename_label(tx, symbol, &rename.text))
                    })
                    .map_err(|e| e.to_string())
                    .and_then(|(r, _)| r),
                RenameTarget::NewNote(page, at) => {
                    self.editor.add_note(document, page, at, &rename.text);
                    Ok(())
                }
                RenameTarget::Note(text) => {
                    let words = rename.text.trim().to_owned();
                    let outline = document
                        .project()
                        .text(text)
                        .is_some_and(|t| novo_canvas::model::page_shape(t).is_some());
                    if words.is_empty() && !outline {
                        Err("A text cannot be empty; Delete removes it".to_owned())
                    } else {
                        document
                            .transact("Edit text", |tx| {
                                tx.set_text(text, Some(TextContent::Literal { text: words }), None)
                            })
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    }
                }
                RenameTarget::Wire(wire) => {
                    let number = rename.text.trim();
                    let number = (!number.is_empty()).then(|| number.to_string());
                    document
                        .execute(Command::SetWireNumber { wire, number })
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            };
            match done {
                Ok(()) => close = true,
                Err(e) => {
                    rename.error = Some(e);
                    // Enter took the focus out of the box: give it back so
                    // the text can be corrected without a click.
                    rename.focus = true;
                }
            }
        }
        if close {
            self.rename = None;
        }
    }
}
