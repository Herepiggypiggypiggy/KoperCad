//! The Run section of a simulation panel (readiness plan section 5.2): a
//! Segmented quality choice (Quick, Balanced, Thorough), one primary Run
//! button, an Auto switch, and while a run goes a progress bar with Cancel.
//! Every simulation that adopts the contract draws this one bar.

use egui::Ui;

use crate::kit::switch;
use crate::widgets;

/// How hard a run works. What each level means is the simulation's own
/// (a finer time step, a finer mesh, more samples); the words are shared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SimQuality {
    /// Fastest, a rough picture.
    Quick,
    /// The default.
    #[default]
    Balanced,
    /// Slowest, the finest result.
    Thorough,
}

impl SimQuality {
    /// The three, from rough to fine.
    pub const ALL: [SimQuality; 3] = [
        SimQuality::Quick,
        SimQuality::Balanced,
        SimQuality::Thorough,
    ];

    /// The word on the segment.
    pub const fn label(self) -> &'static str {
        match self {
            SimQuality::Quick => "Quick",
            SimQuality::Balanced => "Balanced",
            SimQuality::Thorough => "Thorough",
        }
    }

    fn index(self) -> usize {
        match self {
            SimQuality::Quick => 0,
            SimQuality::Balanced => 1,
            SimQuality::Thorough => 2,
        }
    }
}

/// What the run is doing, as the bar shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimRunState<'a> {
    /// Nothing runs: the Run button is offered.
    Idle,
    /// A run goes: `progress` is 0 to 1 and `caption` says what it is doing.
    Running { progress: f32, caption: &'a str },
    /// A run with no end of its own (a live co-simulation): the bar shows Stop and what it is
    /// doing, no progress.
    Continuous { caption: &'a str },
    /// Cancel was pressed and the run is stopping.
    Stopping,
}

/// What the user did on the bar this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimRunOut {
    /// Run was pressed.
    pub run: bool,
    /// Cancel was pressed.
    pub cancel: bool,
    /// The quality choice changed.
    pub quality_changed: bool,
    /// The Auto switch changed.
    pub auto_changed: bool,
}

/// Draws the Run section's content. `quality` and `auto` are `None` for a
/// simulation that has no such choice; the rest of the bar keeps its place. `run_label` is "Run"
/// for a run that ends, "Start" for a continuous one.
pub fn sim_run_bar(
    ui: &mut Ui,
    run_label: &str,
    quality: Option<&mut SimQuality>,
    auto: Option<&mut bool>,
    state: SimRunState<'_>,
) -> SimRunOut {
    let mut out = SimRunOut::default();
    let busy = !matches!(state, SimRunState::Idle);
    if let Some(q) = quality {
        let labels: Vec<&str> = SimQuality::ALL.iter().map(|q| q.label()).collect();
        let mut at = q.index();
        ui.add_enabled_ui(!busy, |ui| {
            if widgets::segmented(ui, &mut at, &labels) {
                *q = SimQuality::ALL[at];
                out.quality_changed = true;
            }
        });
    }
    ui.horizontal(|ui| {
        match state {
            SimRunState::Idle => {
                out.run = widgets::primary_button(ui, run_label).clicked();
            }
            SimRunState::Running { .. } => {
                out.cancel = ui.button("Cancel").clicked();
            }
            SimRunState::Continuous { caption } => {
                out.cancel = ui.button("Stop").clicked();
                ui.label(
                    egui::RichText::new(caption)
                        .small()
                        .color(crate::Palette::of(ui).text_secondary),
                );
            }
            SimRunState::Stopping => {
                ui.add_enabled(false, egui::Button::new("Stopping…"));
            }
        }
        if let Some(auto) = auto {
            out.auto_changed = switch(ui, auto, "Auto").changed();
        }
    });
    if let SimRunState::Running { progress, caption } = state {
        let detail = format!("{:.0} %", progress.clamp(0.0, 1.0) * 100.0);
        widgets::progress_bar(ui, caption, &detail, progress, 0.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ThemeChoice;

    #[test]
    fn the_quality_levels_are_three_in_order() {
        let names: Vec<_> = SimQuality::ALL.iter().map(|q| q.label()).collect();
        assert_eq!(names, ["Quick", "Balanced", "Thorough"]);
        assert_eq!(SimQuality::default(), SimQuality::Balanced);
    }

    #[test]
    fn the_bar_draws_in_every_state_and_theme() {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            for state in [
                SimRunState::Idle,
                SimRunState::Running {
                    progress: 0.4,
                    caption: "Solving",
                },
                SimRunState::Continuous { caption: "Live" },
                SimRunState::Stopping,
            ] {
                super::super::headless(theme, |ui| {
                    let mut q = SimQuality::Balanced;
                    let mut auto = true;
                    let out = sim_run_bar(ui, "Run", Some(&mut q), Some(&mut auto), state);
                    assert_eq!(out, SimRunOut::default());
                    let none = sim_run_bar(ui, "Start", None, None, state);
                    assert!(!none.run && !none.cancel);
                });
            }
        }
    }
}
