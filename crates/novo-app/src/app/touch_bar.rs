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

/// What the first touch says.
const TOUCH_HINT: &str = "Touch screen: View > Touch layout gives larger targets, \
and buttons for undo, cancel and delete.";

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
    Fit,
    /// A toggle: taps and boxes add to the selection.
    More,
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
            Button::Fit => "view.fit",
            Button::Finish | Button::More => return None,
        })
    }

    fn label(self) -> &'static str {
        match self {
            Button::Cancel => "Cancel",
            Button::Deselect => "Deselect",
            Button::Finish => "Finish",
            Button::Fit => "Fit",
            Button::More => "Select more",
            other => other
                .command()
                .and_then(presentation::short_label)
                .unwrap_or_default(),
        }
    }
}

/// The buttons for what is in hand: undo, redo and fit always, then what
/// ends a tool or acts on the selection.
pub(super) fn buttons(tool: bool, wiring: bool, selected: bool) -> Vec<Button> {
    let mut out = vec![Button::Undo, Button::Redo, Button::Fit];
    if wiring {
        out.extend([Button::Finish, Button::Cancel]);
    } else if tool {
        // A symbol on the pointer turns before it is put down.
        out.extend([Button::Rotate, Button::Mirror, Button::Cancel]);
    } else if selected {
        out.extend([
            Button::More,
            Button::Rotate,
            Button::Mirror,
            Button::Duplicate,
            Button::Delete,
            Button::Deselect,
        ]);
    } else {
        out.push(Button::More);
    }
    out
}

impl NovoApp {
    /// What the touch bar shows now; empty while it is hidden.
    pub(super) fn touch_bar_buttons(&self) -> Vec<Button> {
        if !self.settings.touch_layout() || !self.is_open() {
            return Vec::new();
        }
        match self.workspace() {
            Workspace::Schematic => {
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
            Workspace::Cabinet => {
                let mut out = vec![Button::Undo, Button::Redo, Button::Fit];
                // A plate has no mirror: a device only turns a quarter.
                out.push(Button::More);
                if !self.cabinet_selected().is_empty() {
                    out.extend([Button::Rotate, Button::Delete, Button::Deselect]);
                } else if self.cabinet.rails.selected.is_some() {
                    out.extend([Button::Delete, Button::Deselect]);
                }
                out
            }
            Workspace::View3d => vec![Button::Undo, Button::Redo, Button::Fit],
            _ => Vec::new(),
        }
    }

    /// Whether "Select more" is on for the view in front.
    pub(super) fn select_more(&self) -> bool {
        match self.workspace() {
            Workspace::Cabinet => self.cabinet.view.additive,
            _ => self
                .canvas
                .schematic_ref()
                .is_some_and(|v| v.canvas.additive),
        }
    }

    /// Switches it on for the view in front, or off everywhere.
    fn set_select_more(&mut self, on: bool) {
        let cabinet = self.workspace() == Workspace::Cabinet;
        self.cabinet.view.additive = on && cabinet;
        if let Some(view) = self.canvas.schematic() {
            view.canvas.additive = on && !cabinet;
        }
    }

    /// The first time a finger touches the screen while Touch layout is off,
    /// says where it is. Once per user.
    pub(super) fn touch_hint(&mut self, ctx: &egui::Context) {
        if self.settings.touch_hint_seen || !ctx.input(|i| i.any_touches()) {
            return;
        }
        self.settings.touch_hint_seen = true;
        if !self.settings.touch_layout() {
            self.message(super::Level::Info, TOUCH_HINT);
        }
    }

    /// Draws the bar over the foot of `area`, the view, and runs what is tapped.
    pub(super) fn touch_bar(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let buttons = self.touch_bar_buttons();
        if !self.settings.touch_layout() {
            // No bar to switch it off again with.
            self.set_select_more(false);
        }
        // An unfocused pane of a split view shows no floating controls.
        if buttons.is_empty() || crate::app::panel::is_bare(ctx) {
            return;
        }
        let reserve = match self.workspace() {
            Workspace::Schematic => self
                .canvas
                .schematic_ref()
                .map_or(0.0, |v| v.canvas.fit_reserve_bottom),
            _ => 0.0,
        };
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
        let more = self.select_more();
        let mut tapped = None;
        egui::Area::new(egui::Id::new("touch_bar"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(egui::pos2(area.center().x, area.bottom() - reserve - 8.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (button, why) in &rows {
                            let text = button.label();
                            let widget = egui::Button::new(text)
                                .selected(*button == Button::More && more)
                                .min_size(egui::vec2(TARGET, TARGET));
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
        let Some(button) = tapped else {
            return;
        };
        match button.command() {
            None if button == Button::More => self.set_select_more(!more),
            None => self.editor_key(EditorKey::Finish),
            // Esc's command acts on the drawing; the plate has its own selection.
            Some(_) if button == Button::Deselect && self.workspace() == Workspace::Cabinet => {
                self.cabinet.view.selection.clear();
                self.cabinet.rails.selected = None;
            }
            Some(id) => self.run_command(ctx, id, None),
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
        assert_eq!(
            buttons(false, false, false),
            [Button::Undo, Button::Redo, Button::Fit, Button::More]
        );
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

    #[test]
    fn the_cabinet_has_rotate_delete_and_deselect_for_a_picked_device() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        let size = egui::vec2(1366.0, 768.0);
        for _ in 0..6 {
            d.frame_sized(size, Vec::new());
        }
        d.app.run_command(&ctx, "view.touch_layout", None);
        d.app.run_command(&ctx, "view.cabinet", None);
        for _ in 0..4 {
            d.frame_sized(size, Vec::new());
        }
        assert_eq!(
            d.app.touch_bar_buttons(),
            [Button::Undo, Button::Redo, Button::Fit, Button::More]
        );
        d.app.set_select_more(true);
        assert!(d.app.cabinet.view.additive && d.app.select_more());
        d.app.run_command(&ctx, "view.touch_layout", None);
        d.frame_sized(size, Vec::new());
        assert!(!d.app.select_more(), "off with the bar");
        d.app.run_command(&ctx, "view.touch_layout", None);
        d.frame_sized(size, Vec::new());
        d.app.run_command(&ctx, "edit.select_all", None);
        for _ in 0..3 {
            d.frame_sized(size, Vec::new());
        }
        assert!(d.app.touch_bar_buttons().contains(&Button::Rotate));
        let at = ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("touch_bar", "Deselect"))))
            .expect("Deselect is drawn")
            .center();
        let tap = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        d.frame_sized(size, vec![egui::Event::PointerMoved(at)]);
        d.frame_sized(size, vec![tap(true)]);
        d.frame_sized(size, vec![tap(false)]);
        d.frame_sized(size, Vec::new());
        assert!(d.app.cabinet_selected().is_empty());
    }

    #[test]
    fn the_first_touch_points_at_touch_layout_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.frame();
        let size = egui::vec2(1366.0, 768.0);
        let hints = |d: &Drive| {
            d.app
                .messages
                .iter()
                .filter(|m| m.text == TOUCH_HINT)
                .count()
        };
        assert_eq!(hints(&d), 0);
        let touch = |phase| egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(1),
            phase,
            pos: egui::pos2(600.0, 400.0),
            force: None,
        };
        d.frame_sized(size, vec![touch(egui::TouchPhase::Start)]);
        d.frame_sized(size, vec![touch(egui::TouchPhase::End)]);
        d.frame_sized(size, vec![touch(egui::TouchPhase::Start)]);
        assert_eq!(hints(&d), 1);
        assert!(d.app.settings.touch_hint_seen);
    }
}
