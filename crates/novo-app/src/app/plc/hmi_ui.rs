//! The operator panel and the alarm list of the PLC program window. The engine is
//! `novo_sim::program::alarms`; this file reads the script, drives the buttons and draws it.
//!
//! The script is the user's and stays between runs. The alarm list starts again with every Run, so
//! an old program's alarms never carry over. Buttons hold their input address while the pointer is
//! down, like a push button on a panel door.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use novo_sim::program::alarms::{AlarmClass, AlarmEngine, AlarmState, HmiConfig, PanelItem};
use novo_sim::program::{Controller, Signal};
use novo_theme::widgets;

/// A script for the Example program of the window (a motor with a seal-in).
pub(super) const EXAMPLE_PANEL: &str = "\
ALARM \"Motor is running\" WHEN run = TRUE CLASS info GROUP motor
ALARM \"Motor ran for 3 s\" WHEN run = TRUE DELAY 3 s CLASS warning GROUP motor LATCH
PANEL \"Motor\"
    BUTTON \"Start\" -> %IX0.0
    LAMP \"Run\" <- run
    LAMP \"Stop circuit healthy\" <- stop_ok
";

#[derive(Default)]
pub(super) struct HmiUi {
    script: String,
    /// The script as parsed, and the text it was parsed from.
    parsed: Option<(String, Result<HmiConfig, String>)>,
    engine: Option<AlarmEngine>,
    /// Buttons held this frame, and those the window holds on the CPU now.
    down: BTreeSet<String>,
    applied: BTreeSet<String>,
}

impl HmiUi {
    fn config(&mut self) -> &Result<HmiConfig, String> {
        if self.parsed.as_ref().is_none_or(|(t, _)| *t != self.script) {
            self.parsed = Some((self.script.clone(), HmiConfig::parse(&self.script)));
            self.engine = None;
        }
        &self.parsed.as_ref().expect("just set").1
    }

    /// A new program run: the alarm list starts again.
    pub(super) fn restart(&mut self) {
        self.engine = None;
        self.down.clear();
    }

    /// Once per frame, before the scan: holds the buttons that are down and lets go of the rest.
    pub(super) fn hold_buttons(&mut self, held: &mut BTreeMap<String, bool>) {
        for a in self.applied.difference(&self.down) {
            held.remove(a);
        }
        for a in &self.down {
            held.insert(a.clone(), true);
        }
        self.applied = std::mem::take(&mut self.down);
    }

    /// Once per frame, after the scan.
    pub(super) fn tick(&mut self, ctrl: &Controller) {
        if let Ok(cfg) = self.config().clone() {
            let engine = self
                .engine
                .get_or_insert_with(|| AlarmEngine::new(cfg.alarms.clone()));
            engine.update(ctrl);
        }
    }
}

fn class_color(class: AlarmClass) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match class {
        AlarmClass::Info => p.text_primary,
        AlarmClass::Warning => p.warning,
        AlarmClass::Alarm | AlarmClass::Trip => p.error,
    }
}

fn clock(us: i64) -> String {
    format!("{:.1} s", us as f64 / 1e6)
}

/// The "Operator panel and alarms" section.
pub(super) fn section(ui: &mut egui::Ui, st: &mut HmiUi, ctrl: Option<&Controller>) {
    let summary = match (&st.engine, ctrl) {
        (Some(e), Some(_)) if e.active() > 0 => format!("{} active", e.active()),
        _ => String::new(),
    };
    let attention = st.engine.as_ref().is_some_and(|e| e.unacknowledged() > 0);
    widgets::collapsing_section(
        ui,
        "plc_hmi",
        "Operator panel and alarms",
        &summary,
        attention,
        |ui| {
            ui.weak(
                "Declare alarms (class, delay, group, latch) and a panel of buttons, lamps and numbers. The alarm list works as on a real panel: acknowledge, first-out, reset. Times are the CPU's simulated clock.",
            );
            ui.horizontal(|ui| {
                if ui.button("Example panel").clicked() {
                    st.script = EXAMPLE_PANEL.to_owned();
                }
                if ui.button("Clear").clicked() {
                    st.script.clear();
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut st.script)
                    .code_editor()
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("ALARM \"Tank high\" WHEN level >= 90 DELAY 2 s\nPANEL \"Tank\"\n    LAMP \"Run\" <- motor"),
            );
            let cfg = match st.config().clone() {
                Ok(c) => c,
                Err(e) => {
                    ui.colored_label(crate::theme::ui_palette().error, e);
                    return;
                }
            };
            let Some(ctrl) = ctrl else {
                if !cfg.alarms.is_empty() || !cfg.panels.is_empty() {
                    ui.weak("Run the program to see the panel and the alarms.");
                }
                return;
            };
            for panel in &cfg.panels {
                panel_view(ui, panel, ctrl, &mut st.down);
            }
            if let Some(engine) = st.engine.as_mut() {
                alarm_list(ui, engine, ctrl.time_us());
            }
        },
    );
}

fn panel_view(
    ui: &mut egui::Ui,
    panel: &novo_sim::program::alarms::Panel,
    ctrl: &Controller,
    down: &mut BTreeSet<String>,
) {
    let p = crate::theme::ui_palette();
    ui.add_space(4.0);
    ui.strong(&panel.title);
    ui.horizontal_wrapped(|ui| {
        for item in &panel.items {
            match item {
                PanelItem::Button { label, address } => {
                    let r = ui.add(egui::Button::new(label).min_size(egui::vec2(64.0, 24.0)));
                    if r.is_pointer_button_down_on() || r.clicked() {
                        down.insert(address.clone());
                    }
                }
                PanelItem::Lamp { label, signal } => {
                    let on = ctrl.read(&Signal::parse(signal)).is_some_and(|v| v != 0.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    ui.painter().circle(
                        rect.center(),
                        6.0,
                        if on { p.success } else { p.raised },
                        egui::Stroke::new(1.0, p.border_strong),
                    );
                    ui.label(format!("{label}{}", if on { " (on)" } else { " (off)" }));
                    ui.add_space(8.0);
                }
                PanelItem::Numeric {
                    label,
                    signal,
                    unit,
                } => {
                    let v = ctrl.read(&Signal::parse(signal));
                    let text = v.map_or("—".to_owned(), |v| format!("{v:.1} {unit}"));
                    ui.label(format!("{label}: {}", text.trim_end()));
                    ui.add_space(8.0);
                }
            }
        }
    });
}

fn alarm_list(ui: &mut egui::Ui, engine: &mut AlarmEngine, now: i64) {
    let p = crate::theme::ui_palette();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.strong("Alarms");
        ui.weak(format!(
            "{} active, {} to acknowledge",
            engine.active(),
            engine.unacknowledged()
        ));
        if ui
            .add_enabled(
                engine.unacknowledged() > 0,
                egui::Button::new("Acknowledge all"),
            )
            .clicked()
        {
            engine.acknowledge_all(now);
        }
        if ui.button("Reset").clicked() {
            engine.reset(now);
        }
    });
    let list = engine.list();
    if list.is_empty() {
        ui.weak("No alarm is active.");
    }
    for i in list {
        let (Some(def), Some(st)) = (engine.defs().get(i).cloned(), engine.status(i).cloned())
        else {
            continue;
        };
        ui.horizontal(|ui| {
            let (word, strong) = match st.state {
                AlarmState::ActiveUnacked => ("unacknowledged", true),
                AlarmState::Active => ("acknowledged", false),
                AlarmState::ReturnedUnacked => ("returned to normal, not acknowledged", true),
                AlarmState::Normal => ("", false),
            };
            let mut text = egui::RichText::new(format!("{}  {}", def.class.label(), def.name))
                .color(class_color(def.class));
            if strong {
                text = text.strong();
            }
            ui.label(text);
            let raised = st
                .raised_us
                .map_or(String::new(), |t| format!(", since {}", clock(t)));
            ui.weak(format!("{word}{raised}"));
            if st.first_out {
                ui.colored_label(p.accent, "first-out");
            }
            if matches!(
                st.state,
                AlarmState::ActiveUnacked | AlarmState::ReturnedUnacked
            ) && ui.small_button("Ack").clicked()
            {
                engine.acknowledge(i, now);
            }
        });
    }
    let log: Vec<_> = engine.log().collect();
    if !log.is_empty() {
        egui::CollapsingHeader::new(format!("Diagnostics buffer ({})", log.len()))
            .id_salt("plc_hmi_log")
            .show(ui, |ui| {
                for e in log.iter().rev().take(20) {
                    ui.weak(format!("{}  {}", clock(e.time_us), e.text));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_sim::program::{IoImage, Program, ScanConfig};

    #[test]
    fn the_example_panel_parses_and_raises_the_alarm_on_the_example_program() {
        let program = Program::parse(super::super::run::EXAMPLE).unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut ui = HmiUi {
            script: EXAMPLE_PANEL.to_owned(),
            ..HmiUi::default()
        };
        let mut io = IoImage::new();
        io.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
        io.insert("%IX0.1".into(), novo_sim::program::IoValue::Bool(true));
        for _ in 0..5 {
            ctrl.scan(&io);
            ui.tick(&ctrl);
        }
        let e = ui.engine.as_ref().expect("the script parsed");
        assert_eq!(e.active(), 1, "the 3 s alarm has not come yet");
        assert_eq!(e.defs().len(), 2);
    }

    #[test]
    fn a_broken_script_gives_no_engine_and_a_message() {
        let mut ui = HmiUi {
            script: "ALARM nope".into(),
            ..HmiUi::default()
        };
        assert!(ui.config().is_err());
        assert!(ui.engine.is_none());
    }

    #[test]
    fn a_button_is_held_while_down_and_released_after() {
        let mut ui = HmiUi::default();
        let mut held = BTreeMap::new();
        ui.down.insert("%IX0.0".into());
        ui.hold_buttons(&mut held);
        assert_eq!(held.get("%IX0.0"), Some(&true));
        ui.hold_buttons(&mut held);
        assert!(held.is_empty());
    }
}
