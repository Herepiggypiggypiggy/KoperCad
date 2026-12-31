//! The loop signal injector of the PLC kit: set the current or voltage of a loop and read what the
//! input card and the program see. A window that stays open beside the drawing.

use eframe::egui;
use novo_examples::analog::{InjectLoop, Level};

use crate::app::NovoApp;
use crate::app::panel::{self, Panel, Side};

const PANEL: &str = "plc_loop_injector";

/// The loop being injected and the signal set on it.
pub(in crate::app) struct Injector {
    pub(in crate::app) tag: String,
    pub(in crate::app) loop_: InjectLoop,
    pub(in crate::app) signal: f64,
}

fn body(ui: &mut egui::Ui, state: &mut Injector) {
    let unit = state.loop_.signal_unit();
    let (low, high) = state.loop_.signal_range();
    ui.label(format!(
        "{}: {} to {} {}",
        state.tag, state.loop_.low, state.loop_.high, state.loop_.unit
    ));
    // in a row of its own, or the field takes all the panel's height
    ui.horizontal(|ui| {
        ui.add(
            novo_theme::kit::NumberField::new(&mut state.signal)
                .range(low..=high)
                .step(0.1)
                .unit(unit),
        );
    });
    ui.horizontal_wrapped(|ui| {
        for percent in [0.0, 25.0, 50.0, 75.0, 100.0] {
            if ui.button(format!("{percent:.0} %")).clicked() {
                state.signal = state.loop_.signal_at(percent);
            }
        }
        if ui.button("Broken wire").clicked() {
            state.signal = 0.0;
        }
    });
    let r = state.loop_.inject(state.signal);
    egui::Grid::new("injector_reading").show(ui, |ui| {
        ui.label("Signal");
        ui.label(format!("{:.2} {unit}", state.signal));
        ui.end_row();
        ui.label("Raw value");
        ui.label(r.counts.to_string());
        ui.end_row();
        ui.label("Program value");
        ui.label(match r.value {
            Some(v) => format!("{v:.3} {}", state.loop_.unit),
            None => "none (fault)".to_owned(),
        });
        ui.end_row();
        ui.label("State");
        let color = match r.level {
            Level::Ok => ui.visuals().text_color(),
            Level::Warn => ui.visuals().warn_fg_color,
            Level::Fail => ui.visuals().error_fg_color,
        };
        ui.colored_label(color, &r.state);
        ui.end_row();
    });
}

impl NovoApp {
    /// Draws the injector while it is open.
    pub(super) fn draw_injector(&mut self, ctx: &egui::Context) {
        let Some(state) = self.wb.addons.injector.as_mut() else {
            return;
        };
        if panel::take_closed(ctx, PANEL) {
            self.wb.addons.injector = None;
            return;
        }
        Panel::new(
            PANEL,
            "Loop injector",
            ctx.content_rect(),
            Side::BottomRight,
            360.0,
        )
        .closable()
        .scrolls()
        .show(ctx, |ui| body(ui, state));
    }
}
