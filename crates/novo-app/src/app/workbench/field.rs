//! The command field: showing it, typing into it, what it searches.

use eframe::egui;
use novo_core::Document;

use novo_workflow::palette::{AddonEntry, LessonEntry, MacroEntry, Mode, Sources, Target};

use crate::app::{Level, NovoApp};
use crate::command_field::CommandField;

impl NovoApp {
    /// Shows the command field when open and runs its pick.
    pub(in crate::app) fn command_field(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if let Some(target) = self.wb.pending_pick.take() {
            self.run_target(ctx, target);
        }
        // The search box is gone with the field, but egui keeps the keyboard
        // for it: Escape would not reach the window the command opened.
        let flag = egui::Id::new("command_field_was_open");
        let is_open = self.wb.field.is_open();
        let was_open = ctx.data_mut(|d| d.get_temp::<bool>(flag)).unwrap_or(false);
        if was_open && !is_open {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        // A menu left open would sit beside the field and take its Enter (B7-143).
        if is_open && !was_open {
            egui::Popup::close_all(ctx);
        }
        ctx.data_mut(|d| d.insert_temp(flag, is_open));
        if !is_open {
            return;
        }
        self.wb.field.ask_enabled = self.settings.ai.enabled;
        self.wb.field.relabel = novo_workflow::commands::get("help.next_lesson")
            .map(|info| vec![("help.next_lesson", self.command_label(info))])
            .unwrap_or_default();
        let picked = self.with_field(|field, sources| field.show(ctx, canvas, sources));
        // A pick closes the field: let go of its keyboard now, before the command runs, so a
        // command that puts the cursor somewhere (Rename) keeps it (PW-C-031).
        if picked.is_some() && !self.wb.field.is_open() {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            ctx.data_mut(|d| d.insert_temp(flag, false));
        }
        if let Some(rect) = self.wb.field.rect() {
            self.anchor("palette.field", rect, "Command field");
        }
        if let Some(question) = self.wb.field.asked.take() {
            self.ask_claude(ctx, question);
        }
        if let Some(why) = self.wb.field.refused.take() {
            self.message(Level::Info, why);
        }
        if let Some(name) = self.wb.field.make_device.take() {
            self.learn_command("device.create");
            self.open_custom_device(Some(&name));
        }
        if let Some(target) = picked {
            if may_open_file_window(&target) {
                self.wb.pending_pick = Some(target);
                ctx.request_repaint();
            } else {
                self.run_target(ctx, target);
            }
        }
    }

    /// `grid`: shows or hides the grid, or `grid 2.5` sets the spacing in mm
    /// for drawing and snapping; the status bar shows what is set.
    pub(crate) fn grid_command(&mut self, argument: Option<&str>) {
        let arg = argument.map(str::trim).unwrap_or_default();
        let Some(view) = self.canvas.schematic() else {
            return;
        };
        let wanted = match arg {
            "" => None,
            "on" => Some(true),
            "off" => Some(false),
            number => match number.trim_end_matches("mm").trim().parse::<f32>() {
                Ok(mm) if (0.5..=50.0).contains(&mm) => {
                    view.canvas.grid.spacing = mm;
                    view.editor.grid = f64::from(mm);
                    view.canvas.grid.visible = true;
                    view.canvas.snap.grid = true;
                    let text = format!("Grid {mm} mm");
                    self.message(Level::Info, text);
                    return;
                }
                _ => {
                    self.message(
                        Level::Info,
                        "Grid: type on, off or a spacing from 0.5 to 50 mm",
                    );
                    return;
                }
            },
        };
        let on = wanted.unwrap_or(!view.canvas.grid.visible);
        view.canvas.grid.visible = on;
        view.canvas.snap.grid = on;
        let text = if on {
            "Grid and snap on"
        } else {
            "Grid and snap off"
        };
        self.message(Level::Info, text);
    }

    /// Opens the command field, types `query` and presses Enter, as a user
    /// would; a step row (`no `) only completes the text. Returns whether a
    /// row ran. For scripts and tests that drive the whole window.
    pub fn type_command(&mut self, ctx: &egui::Context, mode: Mode, query: &str) -> bool {
        self.wb.field.open(mode, None);
        self.wb.field.type_text(query);
        let picked = self.with_field(|field, sources| field.enter(sources));
        match picked {
            Some(target) => {
                self.run_target(ctx, target);
                true
            }
            None => false,
        }
    }

    /// Runs `f` with the command field and what it searches.
    pub(in crate::app) fn with_field<R>(
        &mut self,
        f: impl FnOnce(&mut CommandField, &Sources<'_>) -> R,
    ) -> R {
        let mut field = std::mem::take(&mut self.wb.field);
        // Commands run from keys, menus and rails are recents too.
        field
            .palette
            .sync_recent_commands(self.settings.recent_actions.iter().map(String::as_str));
        let lessons = self.learn.palette_entries();
        let macros = self.wb.macro_windows.place.palette_entries();
        let addons = self.wb.addons.palette_entries();
        let result = {
            let sources = sources(self, &lessons, &macros, &addons);
            f(&mut field, &sources)
        };
        self.wb.field = field;
        result
    }

    // ------------------------------------------------------------------
    // Changes made outside the canvas
}

/// Whether running the pick can put a file window of the system on the screen,
/// which blocks the program before it has painted the field as closed.
fn may_open_file_window(target: &Target) -> bool {
    let id = match target {
        Target::Command(id) | Target::Run { command: id, .. } => id,
        _ => return false,
    };
    id.starts_with("file.") || id.starts_with("export.")
}

/// What the command field searches, from the app's parts.
pub(in crate::app) fn sources<'a>(
    app: &'a NovoApp,
    lessons: &'a [LessonEntry],
    macros: &'a [MacroEntry],
    addons: &'a [AddonEntry],
) -> Sources<'a> {
    Sources {
        lessons,
        macros,
        addons,
        project: app.backend.document().map(Document::project),
        library: app.library(),
        keymap: &app.wb.keymap,
        context: app.command_context(),
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;
    use eframe::egui;
    use novo_workflow::palette::Mode;

    /// B7-143: a menu left open beside the command field took its Enter.
    #[test]
    fn opening_the_field_closes_an_open_menu_and_only_then() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let menu = egui::Id::new("some menu");
        let mut seen = Vec::new();
        d.app.wb.field.open(Mode::All, None);
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::Popup::open_id(ui.ctx(), menu);
                let canvas = ui.ctx().content_rect();
                d.app.command_field(ui.ctx(), canvas);
                seen.push(egui::Popup::is_id_open(ui.ctx(), menu));
            });
            out.textures_delta.clear();
        }
        // Closed by the opening; a menu opened while the field stands is left alone.
        assert_eq!(seen, [false, true]);
    }
}
