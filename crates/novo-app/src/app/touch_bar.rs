//! The touch bar: with View > Touch layout on, the edits a keyboard does
//! (Esc, Enter, R, X, Delete, Ctrl+Z) float over the drawing as large
//! buttons. A tablet has no keys and a finger no right button.

use eframe::egui;
use novo_editor::EditorKey;
use novo_theme::presentation;

use super::NovoApp;
use super::workspace::Workspace;

/// The smallest a button of the bar is, in points: a finger tip.
const TARGET: f32 = 44.0;

/// One button of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    Undo,
    Redo,
    Cancel,
    Deselect,
    Finish,
    Rotate,
    Mirror,
    Duplicate,
    Delete,
}

impl Button {
    /// The command the button runs; Finish is a key of the editor only.
    pub(super) fn command(self) -> Option<&'static str> {
        Some(match self {
            Button::Undo => "edit.undo",
            Button::Redo => "edit.redo",
            Button::Cancel | Button::Deselect => "edit.escape",
            Button::Rotate => "edit.rotate",
            Button::Mirror => "edit.mirror",
            Button::Duplicate => "edit.duplicate",
            Button::Delete => "edit.delete",
            Button::Finish => return None,
        })
    }

    fn label(self) -> &'static str {
        match self {
            Button::Cancel => "Cancel",
            Button::Deselect => "Deselect",
            Button::Finish => "Finish",
            other => other
                .command()
                .and_then(presentation::short_label)
                .unwrap_or_default(),
        }
    }
}

/// The buttons for what is in hand: undo and redo always, then what ends a
/// tool or acts on the selection.
pub(super) fn buttons(tool: bool, wiring: bool, selected: bool) -> Vec<Button> {
    let mut out = vec![Button::Undo, Button::Redo];
    if wiring {
        out.extend([Button::Finish, Button::Cancel]);
    } else if tool {
        // A symbol on the pointer turns before it is put down.
        out.extend([Button::Rotate, Button::Mirror, Button::Cancel]);
    } else if selected {
        out.extend([
            Button::Rotate,
            Button::Mirror,
            Button::Duplicate,
            Button::Delete,
            Button::Deselect,
        ]);
    }
    out
}

impl NovoApp {
    /// What the touch bar shows now; empty while it is hidden.
    pub(super) fn touch_bar_buttons(&self) -> Vec<Button> {
        if !self.settings.touch_layout()
            || !self.is_open()
            || self.workspace() != Workspace::Schematic
        {
            return Vec::new();
        }
        let selected = !self.selection().is_empty();
        let Some(view) = self.canvas.schematic_ref() else {
            return Vec::new();
        };
        buttons(
            view.editor.tool_active(),
            view.editor.line_in_progress(),
            selected,
        )
    }

    /// Draws the bar over the foot of the drawing and runs what is tapped.
    pub(super) fn touch_bar(&mut self, ctx: &egui::Context) {
        let buttons = self.touch_bar_buttons();
        // An unfocused pane of a split view shows no floating controls.
        if buttons.is_empty() || crate::app::panel::is_bare(ctx) {
            return;
        }
        let Some((_, canvas)) = self.wb.pointer.canvas_area else {
            return;
        };
        let reserve = self
            .canvas
            .schematic_ref()
            .map_or(0.0, |v| v.canvas.fit_reserve_bottom);
        let rows: Vec<(Button, Option<&'static str>)> = buttons
            .into_iter()
            .map(|b| {
                let why = b
                    .command()
                    .and_then(novo_workflow::commands::get)
                    .and_then(|info| self.command_unavailable(info));
                (b, why)
            })
            .collect();
        let mut tapped = None;
        egui::Area::new(egui::Id::new("touch_bar"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(egui::pos2(
                canvas.center().x,
                canvas.bottom() - reserve - 8.0,
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (button, why) in &rows {
                            let text = button.label();
                            let widget =
                                egui::Button::new(text).min_size(egui::vec2(TARGET, TARGET));
                            let response = ui.add_enabled(why.is_none(), widget);
                            #[cfg(test)]
                            ctx.data_mut(|d| {
                                d.insert_temp(egui::Id::new(("touch_bar", text)), response.rect);
                            });
                            if response.clicked() {
                                tapped = Some(*button);
                            }
                        }
                    });
                });
            });
        match tapped.map(|b| (b, b.command())) {
            Some((_, Some(id))) => self.run_command(ctx, id, None),
            Some((Button::Finish, None)) => self.editor_key(EditorKey::Finish),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn every_button_has_a_word_and_the_commands_are_real() {
        for tool in [false, true] {
            for wiring in [false, true] {
                for selected in [false, true] {
                    for b in buttons(tool, wiring, selected) {
                        assert!(!b.label().is_empty(), "{b:?}");
                        assert!(!b.label().contains("Next"), "{b:?}");
                        if let Some(id) = b.command() {
                            assert!(novo_workflow::commands::is_known(id), "{id}");
                        }
                    }
                }
            }
        }
        assert_eq!(buttons(false, false, false), [Button::Undo, Button::Redo]);
        assert!(buttons(true, true, false).contains(&Button::Finish));
        assert!(buttons(false, false, true).contains(&Button::Delete));
    }

    #[test]
    fn the_bar_shows_in_touch_layout_and_cancel_drops_the_tool() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        let size = egui::vec2(1366.0, 768.0);
        let frames = |d: &mut Drive, events: Vec<egui::Event>| {
            d.frame_sized(size, events);
            d.frame_sized(size, Vec::new());
        };
        frames(&mut d, Vec::new());
        assert!(d.app.touch_bar_buttons().is_empty());
        d.app.run_command(&ctx, "view.touch_layout", None);
        d.app.run_command(&ctx, "tool.connect", None);
        for _ in 0..3 {
            frames(&mut d, Vec::new());
        }
        assert!(d.app.touch_bar_buttons().contains(&Button::Cancel));
        let rect: egui::Rect = ctx
            .data(|data| data.get_temp(egui::Id::new(("touch_bar", "Cancel"))))
            .expect("Cancel is drawn");
        assert!(
            rect.width() >= TARGET && rect.height() >= TARGET,
            "{rect:?}"
        );
        let at = rect.center();
        let tap = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&mut d, vec![egui::Event::PointerMoved(at)]);
        frames(&mut d, vec![tap(true)]);
        frames(&mut d, vec![tap(false)]);
        let tool_active = d.app.canvas.schematic_ref().unwrap().editor.tool_active();
        assert!(!tool_active, "Cancel leaves the wire tool");
    }
}
