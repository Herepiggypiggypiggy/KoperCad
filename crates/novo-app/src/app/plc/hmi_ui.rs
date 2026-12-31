//! The operator panel and the alarm list of the PLC program window. The engine is
//! `novo_sim::program::alarms`; this file reads the script, drives the buttons and draws it.
//!
//! The script is the user's and stays between runs. The alarm list starts again with every Run, so
//! an old program's alarms never carry over. Buttons hold their input address while the pointer is
//! down, like a push button on a panel door.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use novo_sim::program::alarms::{AlarmClass, AlarmEngine, AlarmState, HmiConfig, PanelItem};
use novo_sim::program::{Controller, Signal, Value};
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

/// A panel for the Language example (the tank filler): a switch for the start button, a typed
/// limit and a bar for the level.
pub(super) const EXAMPLE_PANEL_TANK: &str = "\
ALARM \"Tank full\" WHEN mode = 2 CLASS warning GROUP tank
PANEL \"Tank\"
    SWITCH \"Start\" -> %IX0.0
    SETPOINT \"Limit\" -> tank.limit RANGE 10..100 UNIT \"l\"
    BAR \"Level\" <- tank.level RANGE 0..100 UNIT \"l\"
    LAMP \"Valve\" <- valve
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
    /// Switches that are on (they hold their address like a held button, until switched off).
    toggled: BTreeSet<String>,
    /// What the operator typed into each setpoint, by target variable, and the writes waiting for
    /// the next scan.
    /// The number shown, and whether the operator is typing in the field right now.
    edits: BTreeMap<String, (f64, bool)>,
    pending: Vec<(String, f64)>,
    /// Where the first setpoint field was drawn this frame (a lesson or scenario clicks it).
    pub(super) setpoint_at: Option<egui::Rect>,
}

impl HmiUi {
    fn config(&mut self) -> &Result<HmiConfig, String> {
        if self.parsed.as_ref().is_none_or(|(t, _)| *t != self.script) {
            self.parsed = Some((self.script.clone(), HmiConfig::parse(&self.script)));
            self.engine = None;
            // A switch that was on belongs to the old panel: with the panel changed or cleared
            // there is no control left to release it.
            self.toggled.clear();
            self.edits.clear();
        }
        &self.parsed.as_ref().expect("just set").1
    }

    /// The variables the panel writes (its set points), for the program check.
    pub(super) fn written_variables(&mut self) -> Vec<String> {
        let Ok(cfg) = self.config().clone() else {
            return Vec::new();
        };
        cfg.panels
            .iter()
            .flat_map(|p| p.items.iter())
            .filter_map(|i| match i {
                PanelItem::Setpoint { target, .. } => Some(target.clone()),
                _ => None,
            })
            .collect()
    }

    /// A new program run: the alarm list starts again.
    pub(super) fn restart(&mut self) {
        self.engine = None;
        self.down.clear();
        self.toggled.clear();
        self.edits.clear();
        self.pending.clear();
    }

    /// Once per frame, before the scan: writes the setpoints the operator changed.
    pub(super) fn apply_setpoints(&mut self, ctrl: &mut Controller) {
        for (name, v) in self.pending.drain(..) {
            ctrl.runtime_mut().set(&name, Value::Real(v));
        }
    }

    /// Once per frame, before the scan: holds the buttons that are down and lets go of the rest.
    pub(super) fn hold_buttons(&mut self, held: &mut BTreeMap<String, bool>) {
        let want: BTreeSet<String> = self.down.union(&self.toggled).cloned().collect();
        for a in self.applied.difference(&want) {
            held.remove(a);
        }
        for a in &want {
            held.insert(a.clone(), true);
        }
        self.applied = want;
        self.down.clear();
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

/// Typed setpoint values and whether the field is being edited.
type Edits = BTreeMap<String, (f64, bool)>;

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
    st.setpoint_at = None;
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
                "Declare alarms (class, delay, group, latch) and a panel of buttons, switches, lamps, numbers, bars and typed setpoints. The alarm list works as on a real panel: acknowledge, first-out, reset. Times are the CPU's simulated clock.",
            );
            ui.horizontal(|ui| {
                if ui.button("Example panel").clicked() {
                    st.script = EXAMPLE_PANEL.to_owned();
                }
                if ui.button("Tank panel").clicked() {
                    st.script = EXAMPLE_PANEL_TANK.to_owned();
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
                    .hint_text("ALARM \"Tank high\" WHEN level >= 90 DELAY 2 s\nPANEL \"Tank\"\n    LAMP \"Run\" <- motor\n    SWITCH \"Auto\" -> %IX0.2\n    SETPOINT \"Target\" -> target RANGE 0..100\n    BAR \"Level\" <- level RANGE 0..100"),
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
                panel_view(
                    ui,
                    panel,
                    ctrl,
                    (&mut st.down, &mut st.toggled),
                    (&mut st.edits, &mut st.pending, &mut st.setpoint_at),
                );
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
    (down, toggled): (&mut BTreeSet<String>, &mut BTreeSet<String>),
    (edits, pending, setpoint_at): (&mut Edits, &mut Vec<(String, f64)>, &mut Option<egui::Rect>),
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
                PanelItem::Switch { label, address } => {
                    let mut on = toggled.contains(address);
                    if ui.checkbox(&mut on, label).changed() {
                        if on {
                            toggled.insert(address.clone());
                        } else {
                            toggled.remove(address);
                        }
                    }
                    ui.add_space(8.0);
                }
                PanelItem::Setpoint {
                    label,
                    target,
                    lo,
                    hi,
                    unit,
                } => {
                    // The field shows what the program holds now (a watch-table write, a snapshot
                    // or the program itself may have changed it) until the operator starts typing.
                    let live = ctrl.read(&Signal::parse(target)).unwrap_or(*lo);
                    let entry = edits.entry(target.clone()).or_insert((live, false));
                    if !entry.1 {
                        entry.0 = live;
                    }
                    ui.label(label);
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut entry.0)
                            .unit(unit)
                            .range(*lo..=*hi)
                            .width(70.0),
                    );
                    let first = setpoint_at.is_none();
                    if first {
                        *setpoint_at = Some(r.rect);
                    }
                    if novo_theme::kit::number_committed(ui, &r) {
                        pending.push((target.clone(), entry.0));
                        entry.1 = false;
                    } else if r.changed() || r.dragged() {
                        // Typing marks the field as being edited until it is committed. The
                        // response here is the frame's, which never has the focus: asking it
                        // reset the digits to the live value on every frame, so a typed number
                        // could not be entered.
                        entry.1 = true;
                    }
                    ui.add_space(8.0);
                }
                PanelItem::Bar {
                    label,
                    signal,
                    lo,
                    hi,
                    unit,
                } => {
                    let v = ctrl.read(&Signal::parse(signal));
                    let frac = v.map_or(0.0, |v| ((v - lo) / (hi - lo)).clamp(0.0, 1.0));
                    let text = v.map_or("—".to_owned(), |v| format!("{v:.1} {unit}"));
                    ui.label(label);
                    ui.add(
                        egui::ProgressBar::new(frac as f32)
                            .desired_width(110.0)
                            .text(text.trim_end().to_owned()),
                    );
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
                if ui.small_button("Copy history").clicked() {
                    let text: String = log
                        .iter()
                        .map(|e| format!("{}\t{}\n", clock(e.time_us), e.text))
                        .collect();
                    ui.ctx().copy_text(text);
                }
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
    fn the_tank_panel_fits_the_language_example() {
        let program = Program::parse(super::super::run::EXAMPLE_LANGUAGE).unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut ui = HmiUi {
            script: EXAMPLE_PANEL_TANK.to_owned(),
            ..HmiUi::default()
        };
        let parsed = ui.config().clone();
        assert!(parsed.is_ok(), "{parsed:?}");
        let cfg = ui.config().clone().unwrap();
        assert_eq!(cfg.panels[0].items.len(), 4);
        // The limit written by the setpoint is the one the program fills up to.
        ui.pending.push(("tank.limit".into(), 20.0));
        ui.apply_setpoints(&mut ctrl);
        let mut io = IoImage::new();
        io.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
        for _ in 0..8 {
            ctrl.scan(&io);
            ui.tick(&ctrl);
        }
        assert_eq!(ctrl.read(&Signal::parse("tank.level")), Some(20.0));
        assert_eq!(
            ui.engine.as_ref().unwrap().active(),
            1,
            "Tank full is raised"
        );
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

    #[test]
    fn a_switch_holds_its_address_until_switched_off() {
        let mut ui = HmiUi::default();
        let mut held = BTreeMap::new();
        ui.toggled.insert("%IX0.2".into());
        ui.hold_buttons(&mut held);
        ui.hold_buttons(&mut held);
        assert_eq!(held.get("%IX0.2"), Some(&true), "stays on across frames");
        ui.toggled.clear();
        ui.hold_buttons(&mut held);
        assert!(held.is_empty());
    }

    #[test]
    fn a_switch_that_was_on_is_released_when_the_panel_text_changes() {
        let mut ui = HmiUi {
            script: "PANEL \"P\"\n    SWITCH \"Start\" -> %IX0.0\n".into(),
            ..HmiUi::default()
        };
        let _ = ui.config();
        ui.toggled.insert("%IX0.0".into());
        let mut held = BTreeMap::new();
        ui.hold_buttons(&mut held);
        assert_eq!(held.get("%IX0.0"), Some(&true));
        ui.script.clear();
        let _ = ui.config();
        ui.hold_buttons(&mut held);
        assert!(
            held.is_empty(),
            "no control is left to release it, so it is released"
        );
    }

    #[test]
    fn a_setpoint_is_written_to_the_variable_once() {
        let program =
            Program::parse("PROGRAM P\nVAR target : REAL; seen : REAL; END_VAR\nseen := target * 2.0;\nEND_PROGRAM")
                .unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut ui = HmiUi::default();
        ui.pending.push(("target".into(), 21.0));
        ui.apply_setpoints(&mut ctrl);
        assert!(ui.pending.is_empty());
        ctrl.scan(&IoImage::new());
        assert_eq!(ctrl.read(&Signal::parse("seen")), Some(42.0));
        // The program owns the variable afterwards: nothing is written again.
        ui.apply_setpoints(&mut ctrl);
        ctrl.scan(&IoImage::new());
        assert_eq!(ctrl.read(&Signal::parse("seen")), Some(42.0));
    }

    #[test]
    fn a_setpoint_reaches_a_member_of_a_structure() {
        let program = Program::parse(
            "TYPE Tank : STRUCT level : INT; limit : INT := 50; END_STRUCT END_TYPE\nPROGRAM P\nVAR tank : Tank; END_VAR\ntank.level := tank.level;\nEND_PROGRAM",
        )
        .unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut ui = HmiUi::default();
        ui.pending.push(("tank.limit".into(), 20.0));
        ui.apply_setpoints(&mut ctrl);
        ctrl.scan(&IoImage::new());
        assert_eq!(ctrl.read(&Signal::parse("tank.limit")), Some(20.0));
    }

    /// One frame of the panel section with the given input events.
    fn frame(
        ctx: &egui::Context,
        ui_state: &mut HmiUi,
        ctrl: &mut Controller,
        t: f64,
        events: Vec<egui::Event>,
    ) {
        let raw = egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            let id = ui.make_persistent_id("plc_hmi");
            let mut open = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                true,
            );
            open.set_open(true);
            open.store(ui.ctx());
            section(ui, ui_state, Some(&*ctrl));
        });
        out.textures_delta.clear();
        ui_state.apply_setpoints(ctrl);
        ctrl.scan(&IoImage::new());
    }

    #[test]
    fn a_number_typed_into_the_setpoint_field_reaches_the_program() {
        let program = Program::parse(super::super::run::EXAMPLE_LANGUAGE).unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut ui = HmiUi {
            script: EXAMPLE_PANEL_TANK.to_owned(),
            ..HmiUi::default()
        };
        let ctx = egui::Context::default();
        ctx.set_fonts(novo_theme::fonts::definitions());
        let mut t = 0.0;
        for _ in 0..3 {
            frame(&ctx, &mut ui, &mut ctrl, t, vec![]);
            t += 0.05;
        }
        let at = ui
            .setpoint_at
            .expect("the setpoint field is drawn")
            .center();
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut ui,
            &mut ctrl,
            t,
            vec![egui::Event::PointerMoved(at)],
        );
        t += 0.05;
        frame(&ctx, &mut ui, &mut ctrl, t, vec![click(true)]);
        t += 0.05;
        frame(&ctx, &mut ui, &mut ctrl, t, vec![click(false)]);
        t += 0.05;
        frame(
            &ctx,
            &mut ui,
            &mut ctrl,
            t,
            vec![egui::Event::Text("20".into())],
        );
        t += 0.05;
        for _ in 0..3 {
            frame(&ctx, &mut ui, &mut ctrl, t, vec![]);
            t += 0.05;
        }
        frame(
            &ctx,
            &mut ui,
            &mut ctrl,
            t,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        for _ in 0..3 {
            t += 0.05;
            frame(&ctx, &mut ui, &mut ctrl, t, vec![]);
        }
        assert_eq!(ctrl.read(&Signal::parse("tank.limit")), Some(20.0));
    }
}
