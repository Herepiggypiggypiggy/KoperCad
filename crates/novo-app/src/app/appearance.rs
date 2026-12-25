//! Theme and density: the person's choice reaches egui and the canvases.

use eframe::egui;

use super::Level;
use super::NovoApp;

/// The interface sizes a person can choose, in percent.
pub(crate) const UI_SCALES: [u32; 4] = [100, 125, 150, 200];

/// The size one step from `now` (`step` above 0 larger, below 0 smaller, 0
/// back to 100 percent), staying within [`UI_SCALES`].
pub(crate) fn next_scale(now: u32, step: i32) -> u32 {
    if step == 0 {
        return UI_SCALES[0];
    }
    let at = UI_SCALES.iter().position(|&s| s == now).unwrap_or(0);
    UI_SCALES[at
        .saturating_add_signed(step as isize)
        .min(UI_SCALES.len() - 1)]
}

impl NovoApp {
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
        assert_eq!(next_scale(100, -1), 100);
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
}
