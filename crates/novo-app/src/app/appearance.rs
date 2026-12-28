//! Theme and density: the person's choice reaches egui and the canvases.

use eframe::egui;

use super::Level;
use super::NovoApp;

/// The interface sizes a person can choose, in percent.
pub(crate) const UI_SCALES: [u32; 5] = [90, 100, 125, 150, 200];

/// The size one step from `now` (`step` above 0 larger, below 0 smaller, 0
/// back to 100 percent), staying within [`UI_SCALES`].
pub(crate) fn next_scale(now: u32, step: i32) -> u32 {
    if step == 0 {
        return 100;
    }
    let at = UI_SCALES.iter().position(|&s| s == now).unwrap_or(1);
    UI_SCALES[at
        .saturating_add_signed(step as isize)
        .min(UI_SCALES.len() - 1)]
}

impl NovoApp {
    /// `view.theme_toggle`: from whatever shows now to the other one, so a
    /// "System" choice flips too.
    pub(super) fn toggle_theme(&mut self, ctx: &egui::Context) {
        let next = if ctx.theme() == egui::Theme::Dark {
            novo_theme::ThemeChoice::Light
        } else {
            novo_theme::ThemeChoice::Dark
        };
        self.settings.appearance_theme = next.id().into();
    }

    /// `view.reduce_motion`: the Preferences choice, flipped.
    pub(super) fn toggle_reduce_motion(&mut self) {
        self.settings.reduce_motion = !self.settings.reduce_motion;
        let state = if self.settings.reduce_motion {
            "on"
        } else {
            "off"
        };
        self.message(Level::Info, format!("Reduce motion is {state}"));
    }

    /// `view.density_next`: Compact, Standard, Touch and round again.
    pub(super) fn next_density(&mut self) {
        let all = novo_theme::Density::ALL;
        let now = self.settings.density_choice();
        let at = all.iter().position(|d| *d == now).unwrap_or(0);
        let next = all[(at + 1) % all.len()];
        self.settings.appearance_density = next.id().into();
        self.message(Level::Info, format!("Density: {}", next.label()));
    }

    /// `view.drawing_text_next`: Standard, Larger, Largest and round again.
    pub(super) fn next_drawing_text_size(&mut self) {
        let (next, name) = match self.settings.text_floor {
            11 => (13, "Largest"),
            13 => (0, "Standard"),
            _ => (11, "Larger"),
        };
        self.settings.text_floor = next;
        self.message(Level::Info, format!("Smallest drawing text: {name}"));
    }

    /// `view.high_contrast`: the Contrast choice of Preferences, flipped.
    pub(super) fn toggle_high_contrast(&mut self) {
        let on = !self.settings.high_contrast();
        self.settings.appearance_contrast = if on { "high" } else { "" }.into();
    }

    /// `view.interface_larger`, `_smaller` and `_reset`: the Interface size
    /// of Preferences. Saved with the other settings.
    pub(super) fn step_interface_size(&mut self, step: i32) {
        let now = (self.settings.ui_scale_factor() * 100.0).round() as u32;
        self.settings.ui_scale = next_scale(now, step);
        self.message(
            Level::Info,
            format!("Interface size {}%", self.settings.ui_scale),
        );
    }

    /// Applies the chosen theme and density when they changed, and restyles
    /// the canvases when the resolved theme (dark or light) differs from
    /// the one they were drawn with. Cheap when nothing changed.
    pub(super) fn sync_appearance(&mut self, ctx: &egui::Context) {
        let choice = (
            self.settings.theme_choice(),
            self.settings.density_choice(),
            self.settings.high_contrast(),
        );
        let mut restyle = false;
        if self.appearance_applied != Some(choice) {
            // The contrast first: the egui styles are built from it.
            restyle = novo_theme::set_high_contrast(choice.2);
            novo_theme::set_density_for(ctx, choice.1, choice.2);
            novo_theme::set_theme(ctx, choice.0);
            self.appearance_applied = Some(choice);
        }
        // Only when the setting changes, so a zoom key press stays in effect.
        let scale = self.settings.ui_scale_factor();
        let id = egui::Id::new("ui_scale_applied");
        let applied = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(1.0);
        if (applied - scale).abs() > f32::EPSILON {
            ctx.set_zoom_factor(scale);
            ctx.data_mut(|d| d.insert_temp(id, scale));
        }
        // Set every frame: a canvas made later (a split pane) takes it too.
        // A restyle puts egui's own delay back, so compare with the style.
        let delay = self.settings.tooltip_delay();
        if (ctx.global_style().interaction.tooltip_delay - delay).abs() > f32::EPSILON {
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
        }
        super::motion::publish_light(ctx, self.settings.light_animation);
        let floor = self.settings.text_floor_px();
        self.canvas.set_text_floor(floor);
        self.cabinet.set_text_floor(floor);
        self.split.set_text_floor(floor);
        self.sync_heat_colours(ctx);
        self.settle_dialogs_after_resize(ctx);
        if crate::theme::set_dark(ctx.theme() == egui::Theme::Dark) || restyle {
            self.canvas.restyle();
            self.cabinet.restyle();
            self.split.restyle();
        }
    }

    /// The heat colour map: the stored choice is applied once, and a choice
    /// made in the Heat panel is stored (the settings file is written with the
    /// rest of the settings).
    fn sync_heat_colours(&mut self, ctx: &egui::Context) {
        let id = egui::Id::new("heat_colours_applied");
        match ctx.data(|d| d.get_temp::<u8>(id)) {
            None => novo_theme::heat::set_map(novo_theme::heat::HeatMap::from_id(
                &self.settings.heat_colours,
            )),
            Some(_) => {
                let now = novo_theme::heat::map();
                if now != novo_theme::heat::HeatMap::from_id(&self.settings.heat_colours) {
                    self.settings.heat_colours = now.id().into();
                }
            }
        }
        ctx.data_mut(|d| d.insert_temp(id, 1u8));
    }

    /// A dialog is centred from the size it had last frame, and a modal's
    /// size includes its backdrop, which is the whole screen. When the screen
    /// shrinks (a smaller Interface size, a smaller window) the dialog keeps
    /// the old, larger size and sits partly off screen. Starting the areas
    /// afresh while a dialog is open, on the frame the size changed, centres
    /// it again.
    fn settle_dialogs_after_resize(&self, ctx: &egui::Context) {
        let size = ctx.content_rect().size();
        let id = egui::Id::new("screen_size_seen");
        let seen = ctx.data(|d| d.get_temp::<egui::Vec2>(id));
        ctx.data_mut(|d| d.insert_temp(id, size));
        if seen.is_some_and(|s| s != size) && ctx.memory(|m| m.top_modal_layer().is_some()) {
            ctx.memory_mut(|m| m.reset_areas());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_scale;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_size_steps_and_stops_at_both_ends() {
        assert_eq!(next_scale(100, 1), 125);
        assert_eq!(next_scale(200, 1), 200);
        assert_eq!(next_scale(100, -1), 90);
        assert_eq!(next_scale(90, -1), 90);
        assert_eq!(next_scale(90, 1), 100);
        assert_eq!(next_scale(150, -1), 125);
        assert_eq!(next_scale(150, 0), 100);
    }

    #[test]
    fn the_smallest_text_setting_reaches_the_cabinet_canvas() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.frame();
        assert_eq!(d.app.cabinet.view.min_text_px, 9.0);
        d.app.settings.text_floor = 13;
        d.frame();
        assert_eq!(d.app.cabinet.view.min_text_px, 13.0);
        d.app.settings.text_floor = 40;
        d.frame();
        assert_eq!(d.app.cabinet.view.min_text_px, 9.0);
    }

    #[test]
    fn the_commands_change_the_saved_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.wb.queued.push("view.interface_larger");
        for _ in 0..4 {
            d.frame();
        }
        assert_eq!(d.app.settings.ui_scale, 125);
        assert_eq!(d.ctx.zoom_factor(), 1.25);
        d.app.wb.queued.push("view.high_contrast");
        d.frame();
        d.frame();
        assert!(d.app.settings.high_contrast());
        d.app.wb.queued.push("view.interface_reset");
        d.app.wb.queued.push("view.high_contrast");
        d.frame();
        d.frame();
        assert_eq!(d.app.settings.ui_scale, 100);
        assert!(!d.app.settings.high_contrast());
    }

    #[test]
    fn the_tooltip_wait_survives_a_theme_change() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.settings.tooltip_wait = "slow".into();
        d.frame();
        d.app.settings.appearance_theme = "light".into();
        d.frame();
        d.frame();
        assert_eq!(d.ctx.global_style().interaction.tooltip_delay, 1.5);
        novo_theme::set_dark(true);
    }

    #[test]
    fn the_drawing_text_command_goes_round_the_three_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let mut floors = Vec::new();
        for _ in 0..3 {
            d.app.wb.queued.push("view.drawing_text_next");
            d.frame();
            d.frame();
            floors.push(d.app.cabinet.view.min_text_px);
        }
        assert_eq!(floors, [11.0, 13.0, 9.0]);
    }

    #[test]
    fn light_animation_halves_the_frame_rate() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.settings.light_animation = true;
        d.frame();
        assert_eq!(crate::app::motion::frame_spacing(&d.ctx).as_millis(), 66);
        d.app.settings.light_animation = false;
        d.frame();
        assert_eq!(crate::app::motion::frame_spacing(&d.ctx).as_millis(), 33);
    }

    #[test]
    fn theme_motion_and_density_change_from_the_command_field() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let run = |d: &mut Drive, id: &'static str| {
            d.app.wb.queued.push(id);
            d.frame();
            d.frame();
        };
        run(&mut d, "view.theme_toggle");
        assert_eq!(
            d.app.settings.theme_choice(),
            novo_theme::ThemeChoice::Light
        );
        run(&mut d, "view.theme_toggle");
        assert_eq!(d.app.settings.theme_choice(), novo_theme::ThemeChoice::Dark);
        run(&mut d, "view.reduce_motion");
        assert!(d.app.settings.reduce_motion);
        let mut seen = vec![d.app.settings.density_choice()];
        for _ in 0..3 {
            run(&mut d, "view.density_next");
            seen.push(d.app.settings.density_choice());
        }
        assert_eq!(seen[0], seen[3]);
        assert_ne!(seen[0], seen[1]);
        novo_theme::set_dark(true);
    }
}
