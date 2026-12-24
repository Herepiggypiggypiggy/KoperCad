//! The recorder's Trigger view: what to wait for, and whether to stop the
//! recording there or only mark it.

use eframe::egui;
use novo_core::SymbolId;
use novo_sim::recorder::{Condition, Edge, SignalKey, SignalKind, Trigger};
use novo_sim::timing::TimingDiagram;
use novo_theme::kit::NumberField;

use super::picker::signal_picker;
use super::{RecorderLive, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Kind {
    #[default]
    Change,
    Pulse,
    State,
    Current,
}

/// The settings of the Trigger view, kept while the window is closed.
pub(super) struct Form {
    kind: Kind,
    signal: Option<SignalKey>,
    edge: Edge,
    pulse_on: bool,
    longer: bool,
    seconds: f64,
    /// The signals of a combined state and whether each must be on.
    states: Vec<(Option<SignalKey>, bool)>,
    motor: Option<SymbolId>,
    above: bool,
    amps: f64,
    count: f64,
    after: f64,
    stop: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            kind: Kind::Change,
            signal: None,
            edge: Edge::Rise,
            pulse_on: true,
            longer: true,
            seconds: 1.0,
            states: vec![(None, true), (None, true)],
            motor: None,
            above: true,
            amps: 10.0,
            count: 1.0,
            after: 2.0,
            stop: true,
        }
    }
}

impl Form {
    /// The trigger the form describes, or what is still missing.
    fn trigger(&self) -> Result<Trigger, &'static str> {
        let signal = || self.signal.ok_or("Choose a signal.");
        let condition = match self.kind {
            Kind::Change => Condition::Edge {
                signal: signal()?,
                edge: self.edge,
            },
            Kind::Pulse => Condition::Pulse {
                signal: signal()?,
                on: self.pulse_on,
                longer: self.longer,
                seconds: self.seconds,
            },
            Kind::State => {
                let states: Vec<_> = self
                    .states
                    .iter()
                    .filter_map(|&(key, on)| key.map(|k| (k, on)))
                    .collect();
                if states.is_empty() {
                    return Err("Choose at least one signal.");
                }
                Condition::State(states)
            }
            Kind::Current => Condition::Current {
                motor: self.motor.ok_or("Choose a motor.")?,
                above: self.above,
                amps: self.amps,
            },
        };
        Ok(Trigger {
            condition,
            count: self.count.round().max(1.0) as u32,
            after: self.after,
            stop: self.stop,
        })
    }
}

/// A button that names the current choice and moves to the other one.
fn flip(ui: &mut egui::Ui, value: &mut bool, yes: &str, no: &str) {
    if ui
        .button(if *value { yes } else { no })
        .on_hover_text("Click to change")
        .clicked()
    {
        *value = !*value;
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    state: &mut RecorderLive,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
) {
    let form = &mut state.trigger;
    ui.horizontal(|ui| {
        ui.label("Wait for");
        for (kind, label) in [
            (Kind::Change, "A change"),
            (Kind::Pulse, "A pulse length"),
            (Kind::State, "A combination"),
            (Kind::Current, "A current level"),
        ] {
            ui.selectable_value(&mut form.kind, kind, label);
        }
    });
    match form.kind {
        Kind::Change => {
            ui.horizontal(|ui| {
                signal_picker(
                    ui,
                    "trigger_signal",
                    "choose a signal",
                    &mut form.signal,
                    diagram,
                    keys,
                );
                for (edge, label) in [
                    (Edge::Rise, "turns on"),
                    (Edge::Fall, "turns off"),
                    (Edge::Either, "changes"),
                ] {
                    ui.selectable_value(&mut form.edge, edge, label);
                }
            });
        }
        Kind::Pulse => {
            ui.horizontal(|ui| {
                signal_picker(
                    ui,
                    "trigger_signal",
                    "choose a signal",
                    &mut form.signal,
                    diagram,
                    keys,
                );
                ui.label("stays");
                flip(ui, &mut form.pulse_on, "on", "off");
                flip(ui, &mut form.longer, "longer than", "shorter than");
                ui.add(
                    NumberField::new(&mut form.seconds)
                        .step(0.1)
                        .unit("s")
                        .range(0.01..=600.0),
                );
            });
        }
        Kind::State => {
            let mut remove = None;
            let removable = form.states.len() > 1;
            for (i, (key, on)) in form.states.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(if i == 0 { "When" } else { "and" });
                    signal_picker(
                        ui,
                        &format!("trigger_state_{i}"),
                        "choose a signal",
                        key,
                        diagram,
                        keys,
                    );
                    ui.label("is");
                    flip(ui, on, "on", "off");
                    if removable && ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                form.states.remove(i);
            }
            if form.states.len() < 8 && ui.button("Add a signal").clicked() {
                form.states.push((None, true));
            }
        }
        Kind::Current => {
            ui.horizontal(|ui| {
                let motors: Vec<(SymbolId, &str)> = keys
                    .iter()
                    .zip(&diagram.channels)
                    .filter(|(k, _)| k.kind == SignalKind::Motor)
                    .map(|(k, c)| (k.symbol, c.name.as_str()))
                    .collect();
                let title = motors
                    .iter()
                    .find(|m| Some(m.0) == form.motor)
                    .map_or("choose a motor", |m| m.1);
                ui.menu_button(title, |ui| {
                    for &(id, name) in &motors {
                        if ui.button(name).clicked() {
                            form.motor = Some(id);
                            ui.close();
                        }
                    }
                });
                ui.label("current");
                flip(ui, &mut form.above, "rises above", "falls below");
                ui.add(
                    NumberField::new(&mut form.amps)
                        .step(1.0)
                        .unit("A")
                        .range(0.0..=10_000.0),
                );
            });
        }
    }
    ui.horizontal(|ui| {
        ui.label("Fire on every");
        ui.add(
            NumberField::new(&mut form.count)
                .step(1.0)
                .range(1.0..=1000.0),
        );
        ui.label("occurrence, then");
        flip(ui, &mut form.stop, "stop recording", "mark it and go on");
        if form.stop {
            ui.label("after");
            ui.add(
                NumberField::new(&mut form.after)
                    .step(0.5)
                    .unit("s")
                    .range(0.0..=60.0),
            );
        }
    });
    let built = form.trigger();
    ui.horizontal(|ui| {
        let armed = state.rec.trigger().is_some();
        match built {
            Ok(trigger) => {
                if ui.button("Arm").clicked() {
                    state.rec.set_trigger(Some(trigger));
                    state.rec.set_paused(false);
                    state.end = None;
                    state.view = View::Chart;
                }
            }
            Err(missing) => {
                ui.add_enabled(false, egui::Button::new("Arm"));
                ui.weak(missing);
            }
        }
        if armed && ui.button("Remove trigger").clicked() {
            state.rec.set_trigger(None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_says_what_is_missing_and_then_builds_the_trigger() {
        let mut form = Form::default();
        assert_eq!(form.trigger(), Err("Choose a signal."));
        let key = SignalKey {
            kind: SignalKind::Coil,
            symbol: SymbolId(4),
        };
        form.kind = Kind::State;
        assert!(form.trigger().is_err());
        form.states[1] = (Some(key), false);
        assert_eq!(
            form.trigger().expect("complete").condition,
            Condition::State(vec![(key, false)])
        );
        form.kind = Kind::Current;
        assert_eq!(form.trigger(), Err("Choose a motor."));
    }
}
