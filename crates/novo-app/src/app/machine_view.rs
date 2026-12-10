//! The declared machines of the Machine view (`sim.hoist3d`, Simulate > Machine view): scenes
//! from plain data (`novo_view3d::machine`) whose joints follow travel axes of a Drive run or
//! sliders set by hand. The crane stays the default picture; see `hoist_3d.rs`.

use super::drive_run::DriveRun;
use eframe::egui;
use novo_view3d::camera::ViewPreset;
use novo_view3d::machine::{MachineScene, SignalSource};
use novo_view3d::palette::View3dTheme;
use novo_view3d::widget::{View3d, ViewOptions};
use novo_view3d::{Look, MeshLibrary};
use std::sync::Arc;

const VIEW_ID: u64 = 0x4801_5701;

/// What the Machine view remembers of the declared machines.
pub(crate) struct MachineState {
    scenes: Vec<MachineScene>,
    /// The scene shown; `None` shows the crane.
    pub(super) chosen: Option<usize>,
    /// Slider values per signal of the scene shown.
    values: Vec<f64>,
    /// The travel axis picked per signal.
    axes: Vec<Option<String>>,
    view: View3d,
    library: Arc<MeshLibrary>,
    needs_fit: bool,
}

impl Default for MachineState {
    fn default() -> Self {
        Self {
            scenes: novo_view3d::machine::built_in(),
            chosen: None,
            values: Vec::new(),
            axes: Vec::new(),
            view: View3d::new(VIEW_ID),
            library: Arc::new(MeshLibrary::new()),
            needs_fit: true,
        }
    }
}

impl MachineState {
    /// The titles of the declared machines.
    pub(super) fn titles(&self) -> Vec<String> {
        self.scenes.iter().map(|s| s.title.clone()).collect()
    }

    /// The machine shown, by position, or the crane.
    pub(super) fn choose(&mut self, which: Option<usize>) {
        let which = which.filter(|i| *i < self.scenes.len());
        if which == self.chosen {
            return;
        }
        self.chosen = which;
        self.needs_fit = true;
        let s = which.and_then(|i| self.scenes.get(i));
        self.values = s.map(MachineScene::start_values).unwrap_or_default();
        self.axes = vec![None; s.map_or(0, |s| s.signals.len())];
    }

    /// The signal values for this frame: the position of the axis picked for a travel signal
    /// (plus its start), else the slider.
    fn current(&self, scene: &MachineScene, drive: &DriveRun) -> Vec<f64> {
        scene
            .signals
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let driven = (s.source == SignalSource::Travel)
                    .then(|| self.axes.get(k).and_then(|a| a.as_deref()))
                    .flatten()
                    .and_then(|id| drive.travel_of(id));
                match driven {
                    Some((p, _)) => s.start + p,
                    None => self.values.get(k).copied().unwrap_or(s.start),
                }
            })
            .collect()
    }

    /// The window body for the machine shown. `axes` are the travel axes of the project.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        axes: &[String],
        drive: &DriveRun,
        dark: bool,
        reduced: bool,
    ) {
        let Some(scene) = self.chosen.and_then(|i| self.scenes.get(i)).cloned() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (k, s) in scene.signals.iter().enumerate() {
                let picked = s.source == SignalSource::Travel
                    && self.axes.get(k).is_some_and(Option::is_some);
                if s.source == SignalSource::Travel {
                    ui.label(format!("{} driven by", s.title()));
                    let slot = &mut self.axes[k];
                    egui::ComboBox::from_id_salt(("machine_axis", k))
                        .selected_text(slot.clone().unwrap_or_else(|| "by hand".into()))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(slot, None, "by hand");
                            for a in axes {
                                ui.selectable_value(slot, Some(a.clone()), a);
                            }
                        });
                }
                if !picked {
                    let unit = if s.unit.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", s.unit)
                    };
                    ui.label(s.title());
                    ui.add(
                        egui::DragValue::new(&mut self.values[k])
                            .range(s.min..=s.max)
                            .speed((s.max - s.min) / 400.0)
                            .suffix(unit),
                    );
                }
            }
            if ui.button("Fit").clicked() {
                self.needs_fit = true;
            }
            for (label, preset) in [
                ("Front", ViewPreset::Front),
                ("Side", ViewPreset::Right),
                ("Iso", ViewPreset::Iso),
            ] {
                if ui.button(label).clicked() {
                    let b = scene.build(&self.current(&scene, drive)).bounds();
                    let now = ui.input(|i| i.time);
                    self.view.go_to_bounds(preset, &b, now, reduced);
                }
            }
        });
        if axes.is_empty() {
            super::window_help::add(
                ui.ctx(),
                "No travel axis in this project: enter a moving mass under Travel drive in a \
                 motor's property sheet and run it in Simulate > Drive run, then pick it here. \
                 Until then the sliders move the machine.",
            );
        }
        let values = self.current(&scene, drive);
        let mut picture = scene.build(&values);
        // The revision follows the numbers so the view uploads a changed picture and only that.
        picture.revision = values
            .iter()
            .fold(1u64, |h, v| h.wrapping_mul(1_000_003) ^ v.to_bits());
        let now = ui.input(|i| i.time);
        if std::mem::take(&mut self.needs_fit) {
            self.view
                .go_to_bounds(ViewPreset::Iso, &picture.bounds(), now, reduced);
        }
        let theme = if dark {
            View3dTheme::Dark
        } else {
            View3dTheme::Light
        };
        let height = (ui.available_height() - 36.0).max(200.0);
        let (picture, library) = (Arc::new(picture), self.library.clone());
        ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
            self.view.show(
                ui,
                &picture,
                &library,
                &Look::for_theme(theme),
                ViewOptions {
                    reduced_motion: reduced,
                },
            );
        });
        ui.label(egui::RichText::new("Picture, not measurement").strong());
        let mut notes = String::from("Picture, not measurement:");
        for line in &scene.leaves_out {
            notes.push_str(&format!("\n\u{2022} {line}"));
        }
        super::window_help::add(ui.ctx(), notes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_machine_resets_its_values_and_back_to_the_crane() {
        let mut m = MachineState::default();
        assert_eq!(m.titles().len(), novo_view3d::machine::BUILT_IN.len());
        assert!(m.chosen.is_none());
        m.choose(Some(1));
        assert_eq!(m.chosen, Some(1));
        assert_eq!(m.values.len(), m.scenes[1].signals.len());
        assert_eq!(m.axes.len(), m.values.len());
        // A number past the list shows the crane.
        m.choose(Some(99));
        assert!(m.chosen.is_none());
        assert!(m.values.is_empty());
    }

    #[test]
    fn a_travel_signal_without_a_run_follows_its_slider() {
        let mut m = MachineState::default();
        m.choose(Some(0));
        m.values[0] = 2.5;
        m.axes[0] = Some("M1".into());
        let drive = DriveRun::default();
        let scene = m.scenes[0].clone();
        assert_eq!(m.current(&scene, &drive), vec![2.5]);
    }
}
