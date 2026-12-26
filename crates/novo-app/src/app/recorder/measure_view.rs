//! The recorder's Measure view: what every row did, the delay between two
//! signals, and the motor currents, over the span shown or between the two
//! cursors.

use eframe::egui;
use novo_sim::recorder::{Edge, SignalKey};
use novo_sim::recorder_measure::{Spread, analog_stats, delays, stats};
use novo_sim::timing::{TimingDiagram, format_time};

use super::RecorderLive;
use super::picker::signal_picker;

/// The two ends of a delay measurement.
pub(super) struct Delay {
    pub from: Option<SignalKey>,
    pub from_edge: Edge,
    pub to: Option<SignalKey>,
    pub to_edge: Edge,
}

impl Default for Delay {
    fn default() -> Self {
        Self {
            from: None,
            from_edge: Edge::Rise,
            to: None,
            to_edge: Edge::Rise,
        }
    }
}

/// The range measured and the words that say which it is. Nothing beyond what
/// has been recorded counts: the chart may show time that has not passed yet.
pub(super) fn range(state: &RecorderLive) -> ((f64, f64), &'static str) {
    let recorded = state.rec.now();
    match state.cursors {
        [Some(a), Some(b)] => (
            (a.min(b).min(recorded), a.max(b).min(recorded)),
            "between the cursors",
        ),
        _ => {
            let (from, to) = state.window();
            ((from, to.min(recorded).max(from)), "over the span shown")
        }
    }
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "–".to_owned())
}

fn frequency(hz: f64) -> String {
    format!("{} Hz", (hz * 1000.0).round() / 1000.0)
}

/// `8 s`, or `8 s (7.9 … 8.1 s, 3×)` for several.
fn spread_text(spread: Spread) -> String {
    if spread.count == 1 {
        format_time(spread.mean)
    } else {
        format!(
            "mean {}, {} to {}, {}×",
            format_time(spread.mean),
            format_time(spread.min),
            format_time(spread.max),
            spread.count
        )
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    state: &mut RecorderLive,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
) {
    let ((from, to), which) = range(state);
    ui.weak(format!(
        "From {} to {}, {which}. Put two cursors on the chart to measure one operation.",
        format_time(from),
        format_time(to)
    ));
    delay_row(ui, &mut state.delay, diagram, keys, (from, to));
    ui.separator();
    egui::Grid::new("recorder_measure")
        .striped(true)
        .num_columns(6)
        .spacing([16.0, 2.0])
        .show(ui, |ui| {
            for head in [
                "Signal",
                "Switched on",
                "Time on",
                "Duty",
                "Frequency",
                "Last pulse",
            ] {
                ui.strong(head);
            }
            ui.end_row();
            for c in &diagram.channels {
                let s = stats(c, from, to);
                ui.label(&c.name);
                ui.label(format!("{}×", s.rises));
                ui.label(if s.on_time > 0.0 {
                    format_time(s.on_time)
                } else {
                    "–".to_owned()
                });
                ui.label(format!("{:.0} %", s.duty * 100.0));
                ui.label(or_dash(s.frequency().map(frequency)));
                ui.label(or_dash(s.last_pulse.map(format_time)));
                ui.end_row();
            }
        });
    if diagram.analog.is_empty() {
        return;
    }
    ui.separator();
    egui::Grid::new("recorder_measure_analog")
        .striped(true)
        .num_columns(5)
        .spacing([16.0, 2.0])
        .show(ui, |ui| {
            for head in ["Trace", "Lowest", "Highest", "Mean", "RMS"] {
                ui.strong(head);
            }
            ui.end_row();
            for trace in &diagram.analog {
                ui.label(&trace.name);
                let s = analog_stats(trace, from, to);
                let unit = &trace.unit;
                for v in [
                    s.map(|s| s.min),
                    s.map(|s| s.max),
                    s.map(|s| s.mean),
                    s.map(|s| s.rms),
                ] {
                    ui.label(or_dash(v.map(|v| format!("{v:.2} {unit}"))));
                }
                ui.end_row();
            }
        });
}

fn edge_choice(ui: &mut egui::Ui, edge: &mut Edge) {
    let word = match edge {
        Edge::Rise => "turns on",
        Edge::Fall => "turns off",
        Edge::Either => "changes",
    };
    if ui.button(word).on_hover_text("Click to change").clicked() {
        *edge = match edge {
            Edge::Rise => Edge::Fall,
            Edge::Fall => Edge::Either,
            Edge::Either => Edge::Rise,
        };
    }
}

fn delay_row(
    ui: &mut egui::Ui,
    delay: &mut Delay,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
    (from, to): (f64, f64),
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Delay from");
        signal_picker(
            ui,
            "delay_from",
            "choose a signal",
            &mut delay.from,
            diagram,
            keys,
        );
        edge_choice(ui, &mut delay.from_edge);
        ui.label("until");
        signal_picker(
            ui,
            "delay_to",
            "choose a signal",
            &mut delay.to,
            diagram,
            keys,
        );
        edge_choice(ui, &mut delay.to_edge);
        let row = |key: Option<SignalKey>| {
            key.and_then(|k| keys.iter().position(|&x| x == k))
                .map(|i| &diagram.channels[i])
        };
        if let (Some(a), Some(b)) = (row(delay.from), row(delay.to)) {
            let found = delays(a, delay.from_edge, b, delay.to_edge, from, to);
            match Spread::of(found.iter().map(|d| d.1)) {
                Some(spread) => ui.strong(format!("Delay: {}", spread_text(spread))),
                None => ui.weak("No such pair of changes in this range"),
            };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursors_pick_the_range_and_nothing_unrecorded_is_measured() {
        let mut state = RecorderLive::default();
        assert_eq!(range(&state), ((0.0, 0.0), "over the span shown"));
        state.set_cursor(9.0);
        state.set_cursor(2.0);
        assert_eq!(range(&state), ((0.0, 0.0), "between the cursors"));
    }

    #[test]
    fn one_delay_is_a_time_and_several_are_summed_up() {
        let one = Spread::of([8.0]).expect("one");
        assert_eq!(spread_text(one), "8 s");
        let two = Spread::of([7.0, 9.0]).expect("two");
        assert_eq!(spread_text(two), "mean 8 s, 7 s to 9 s, 2×");
    }
}
