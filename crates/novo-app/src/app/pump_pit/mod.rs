//! Pump pit (`sim.pit`, Simulate > Pump pit: water level): the water of a pump station in the live
//! view. The pumps whose motors run in the drawing empty the pit, and the water lifts and drops the
//! float switches of the drawing, so the drawn control runs by itself (engine
//! `novo_examples::pumping::pit`).
//!
//! The project says what belongs to the pit: the property `process.pit` holds its sizes, a float
//! carries `process.float` and a pump motor `process.pump`. The pump station configurator writes them.

use std::collections::VecDeque;

use eframe::egui;
use novo_core::{Project, SymbolId, Value};
use novo_examples::pumping::pit::{FLOAT_KEY, Float, PIT_KEY, PUMP_KEY, Pit, PitSpec};
use novo_sim::{Direction, MotorRun};
use novo_theme::kit::{NumberField, SimRunState, SimSection, sim_run_bar, sim_section};
use novo_theme::tokens;

use super::live::LiveView;
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// Minutes of process time the trend shows.
const TREND_MIN: f64 = 30.0;
/// The trend keeps a point per this many seconds of process time.
const TREND_STEP_S: f64 = 5.0;
/// How much faster than the clock the water can run.
const FACTORS: [f64; 3] = [1.0, 10.0, 60.0];

/// The window at its first opening, in points.
const SIZE: [f32; 2] = [420.0, 540.0];

struct Pump {
    motor: SymbolId,
    tag: String,
    run: Option<MotorRun>,
}

struct FloatSwitch {
    float: Float,
    tag: String,
    /// Its contacts: symbol, group and whether the contact is closed with the float hanging down.
    contacts: Vec<(SymbolId, usize, bool)>,
}

/// The pit of the open project, bound to its devices.
struct Bound {
    revision: u64,
    pit: Pit,
    pumps: Vec<Pump>,
    floats: Vec<FloatSwitch>,
    /// (process seconds, level).
    trend: VecDeque<(f64, f64)>,
}

/// What the window remembers.
#[derive(Default)]
pub(crate) struct PumpPit {
    pub(super) open: bool,
    running: bool,
    /// Index into [`FACTORS`].
    factor: usize,
    bound: Option<Result<Bound, String>>,
}

fn text<'a>(
    properties: &'a std::collections::BTreeMap<String, Value>,
    key: &str,
) -> Option<&'a str> {
    match properties.get(key) {
        Some(Value::Text(t)) => Some(t.trim()),
        _ => None,
    }
}

/// Finds the pit, its pumps and its floats in the project.
fn bind(project: &Project) -> Result<Bound, String> {
    let Some(spec) = text(&project.info().properties, PIT_KEY) else {
        return Err(
            "This project has no pump pit. Make a pump station with float switches with the \
Process and pumping kit: it brings the pit along."
                .into(),
        );
    };
    let spec = PitSpec::parse(spec).map_err(|e| format!("The pit cannot be read: {e}"))?;
    let rest = novo_sim::rest_state(project);
    let (mut pumps, mut floats) = (Vec::new(), Vec::new());
    for device in project.devices() {
        let symbols = project.symbols_of_device(device.id);
        if text(&device.properties, PUMP_KEY).is_some()
            && let Some(motor) = symbols.iter().find(|s| novo_sim::is_motor(s))
        {
            pumps.push(Pump {
                motor: motor.id,
                tag: device.tag.to_string(),
                run: None,
            });
        }
        if let Some(float) = text(&device.properties, FLOAT_KEY).and_then(Float::parse) {
            floats.push(FloatSwitch {
                float,
                tag: device.tag.to_string(),
                contacts: symbols
                    .iter()
                    .flat_map(|s| {
                        (0..s.pass_through.len()).map(|g| (s.id, g, rest.is_closed(s.id, g)))
                    })
                    .collect(),
            });
        }
    }
    if pumps.is_empty() {
        return Err("No motor of this project pumps out of the pit.".into());
    }
    pumps.sort_by(|a, b| a.tag.cmp(&b.tag));
    floats.sort_by_key(|f| f.float);
    Ok(Bound {
        revision: project.revision(),
        pit: Pit::new(spec, pumps.len()),
        pumps,
        floats,
        trend: VecDeque::new(),
    })
}

impl PumpPit {
    /// Binds to the project when it changed. The water stays where it is while the pit and the
    /// number of pumps are the same.
    fn sync(&mut self, project: &Project) {
        let known = match &self.bound {
            Some(Ok(b)) => b.revision == project.revision(),
            Some(Err(_)) => false,
            None => false,
        };
        if known {
            return;
        }
        let mut new = bind(project);
        if let (Ok(new), Some(Ok(old))) = (&mut new, &mut self.bound)
            && new.pit.spec == old.pit.spec
            && new.pumps.len() == old.pumps.len()
        {
            std::mem::swap(&mut new.pit, &mut old.pit);
            std::mem::swap(&mut new.trend, &mut old.trend);
        }
        self.bound = Some(new);
    }

    fn restart(&mut self) {
        if let Some(Ok(b)) = &mut self.bound {
            let inflow = b.pit.inflow_m3h;
            b.pit = Pit::new(b.pit.spec.clone(), b.pumps.len());
            b.pit.inflow_m3h = inflow;
            b.trend.clear();
        }
    }
}

/// Lets the water run for one frame: the motors of the last solution pump, and the floats take the
/// position the new level gives them, for the next solution. True while it runs.
pub(super) fn advance(
    window: &mut PumpPit,
    live: &mut LiveView,
    project: &Project,
    frame_dt: f64,
) -> bool {
    if !(window.open && window.running && live.on) {
        return false;
    }
    window.sync(project);
    let factor = FACTORS[window.factor.min(FACTORS.len() - 1)];
    let Some(Ok(b)) = &mut window.bound else {
        return false;
    };
    let motors = live.motor_states(project);
    let mut speeds = Vec::with_capacity(b.pumps.len());
    for pump in &mut b.pumps {
        pump.run = motors.get(&pump.motor).copied();
        // A centrifugal pump that turns backwards lifts next to nothing: taken as nothing.
        speeds.push(match pump.run {
            Some(MotorRun::Running {
                direction: Direction::Forward,
                ..
            }) => 1.0,
            _ => 0.0,
        });
    }
    b.pit.step(frame_dt.clamp(0.0, 0.1) * factor, &speeds);
    for f in &b.floats {
        let up = b.pit.is_up(f.float);
        for (symbol, group, rest) in &f.contacts {
            live.poles.set(*symbol, *group, *rest != up);
        }
    }
    let now = b.pit.time_s;
    if b.trend.back().is_none_or(|(t, _)| now - t >= TREND_STEP_S) {
        b.trend.push_back((now, b.pit.level_m));
        while b
            .trend
            .front()
            .is_some_and(|(t, _)| *t < now - TREND_MIN * 60.0)
        {
            b.trend.pop_front();
        }
    }
    true
}

impl NovoApp {
    /// `sim.pit`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_pump_pit(&mut self) {
        let state = &mut self.wb.sim_windows.pump_pit;
        state.open ^= true;
        if !state.open {
            state.running = false;
            return;
        }
        if let Some(doc) = self.backend.document() {
            state.sync(doc.project());
        }
        state.running = matches!(state.bound, Some(Ok(_)));
        if state.running && !self.wb.live.on {
            self.toggle_live();
        }
    }

    pub(in crate::app) fn pump_pit_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.pump_pit.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let live_on = self.wb.live.on;
        let state = &mut self.wb.sim_windows.pump_pit;
        state.sync(doc.project());
        let mut open = true;
        let mut toggle = false;
        // Beside the live view's card: the drawing it runs stays in view next to it. On the layer
        // above the live marks, like the drive run.
        let width = super::panel::dialog_default_size(ctx, SIZE).map_or(SIZE[0], |s| s.x);
        let right = super::panel_dock::right_strip_left(ctx).unwrap_or(ctx.content_rect().max.x);
        super::panel::dialog(ctx, "Pump pit", SIZE)
            .default_pos([(right - width - 8.0).max(0.0), 60.0])
            .order(egui::Order::Foreground)
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "The pumps whose motors run in the live view empty the pit, and the water works \
the float switches of the drawing. The pump curve is a planning curve through the design point, the \
pit's shape is a planning value, and motors reach full speed at once: an estimate, not a measurement.",
                );
                let running = state.running && live_on;
                let factor = &mut state.factor;
                let bound = match state.bound.as_mut() {
                    Some(Ok(b)) => b,
                    Some(Err(why)) => {
                        ui.label(why.as_str());
                        return;
                    }
                    None => return,
                };
                picture(ui, bound);
                sim_section(ui, "pump_pit", SimSection::Run, true, |ui| {
                    let run = if running {
                        SimRunState::Continuous {
                            caption: "Water runs",
                        }
                    } else {
                        SimRunState::Idle
                    };
                    let out = sim_run_bar(ui, "Run", None, None, run);
                    toggle = out.run || out.cancel;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Inflow");
                        let most = most_inflow(bound);
                        ui.spacing_mut().slider_width = 120.0;
                        ui.add(
                            egui::Slider::new(&mut bound.pit.inflow_m3h, 0.0..=most)
                                .show_value(false),
                        );
                        ui.add(
                            NumberField::new(&mut bound.pit.inflow_m3h)
                                .range(0.0..=most)
                                .unit("m³/h"),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Time");
                        for (i, f) in FACTORS.iter().enumerate() {
                            if ui
                                .selectable_label(*factor == i, format!("{f:.0}×"))
                                .on_hover_text(
                                    "Speeds up the water only: relays and timers keep the clock",
                                )
                                .clicked()
                            {
                                *factor = i;
                            }
                        }
                    });
                });
                sim_section(ui, "pump_pit", SimSection::Result, true, |ui| {
                    results(ui, bound);
                });
            });
        if toggle {
            let start = !(state.running && live_on);
            if start && !state.running {
                state.restart();
            }
            state.running = start;
            if start && !live_on {
                self.toggle_live();
            }
        }
        if !open {
            self.wb.sim_windows.pump_pit.open = false;
            self.wb.sim_windows.pump_pit.running = false;
        }
        if self.wb.sim_windows.pump_pit.running && live_on {
            ctx.request_repaint_after(super::motion::FRAME);
        }
    }
}

/// The slider ends a third above what all pumps deliver by design, so the pit can overflow.
fn most_inflow(b: &Bound) -> f64 {
    let all = b.pit.spec.pump_flow_m3h * b.pumps.len() as f64 * 4.0 / 3.0;
    (all / 5.0).ceil() * 5.0
}

/// The short form of a tag (`-M11`), as the drawing prints it.
fn short(tag: &str) -> &str {
    tag.rfind('-').map_or(tag, |i| &tag[i..])
}

/// The state of a pump in a word.
fn state_word(pump: &Pump, dry: bool) -> &'static str {
    match pump.run {
        Some(MotorRun::Running {
            direction: Direction::Reverse,
            ..
        }) => "runs backwards",
        Some(MotorRun::Running { .. }) if dry => "runs dry",
        Some(MotorRun::Running { .. }) => "runs",
        Some(MotorRun::PhaseLoss) => "lost a phase",
        Some(MotorRun::Fault) => "fault",
        Some(MotorRun::Stopped) | None => "off",
    }
}

/// The pit in section with its water and floats, and the level over time beside it.
fn picture(ui: &mut egui::Ui, b: &Bound) {
    let size = egui::vec2(ui.available_width().max(260.0), 180.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pal = crate::theme::ui_palette();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let spec = &b.pit.spec;
    let area = rect.shrink2(egui::vec2(10.0, 14.0));
    let y = |level: f64| area.bottom() - (level / spec.height_m) as f32 * area.height();
    let tank = egui::Rect::from_min_max(
        area.min,
        egui::pos2(area.left() + area.width() * 0.34, area.bottom()),
    );
    let plot = egui::Rect::from_min_max(egui::pos2(tank.right() + 74.0, area.top()), area.max);
    let water = egui::Rect::from_min_max(egui::pos2(tank.left(), y(b.pit.level_m)), tank.max);
    p.rect_filled(water, 0.0, pal.info.gamma_multiply(0.45));
    p.line_segment(
        [water.left_top(), water.right_top()],
        egui::Stroke::new(2.0, pal.info),
    );
    let wall = egui::Stroke::new(2.0, pal.border_strong);
    p.line_segment([tank.left_top(), tank.left_bottom()], wall);
    p.line_segment([tank.left_bottom(), tank.right_bottom()], wall);
    p.line_segment([tank.right_bottom(), tank.right_top()], wall);
    for f in &b.floats {
        let at = y(spec.level_of(f.float));
        let up = b.pit.is_up(f.float);
        let ink = if up { pal.success } else { pal.text_secondary };
        p.line_segment(
            [egui::pos2(tank.right(), at), egui::pos2(plot.right(), at)],
            egui::Stroke::new(1.0, pal.border_subtle),
        );
        p.circle(
            egui::pos2(tank.right() - 9.0, at),
            4.0,
            if up { ink } else { pal.sunken },
            egui::Stroke::new(1.5, ink),
        );
        p.text(
            egui::pos2(tank.right() + 5.0, at),
            egui::Align2::LEFT_CENTER,
            format!("{} {}", short(&f.tag), f.float.key()),
            font.clone(),
            ink,
        );
    }
    let to = b.pit.time_s.max(TREND_MIN * 60.0);
    let from = to - TREND_MIN * 60.0;
    let line: Vec<egui::Pos2> = b
        .trend
        .iter()
        .copied()
        .chain([(b.pit.time_s, b.pit.level_m)])
        .filter(|(t, _)| *t >= from)
        .map(|(t, level)| {
            egui::pos2(
                plot.left() + ((t - from) / (to - from)) as f32 * plot.width(),
                y(level),
            )
        })
        .collect();
    p.add(egui::Shape::line(line, egui::Stroke::new(2.0, pal.info)));
    p.text(
        egui::pos2(tank.left() + 6.0, tank.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{:.2} m", b.pit.level_m),
        egui::FontId::proportional(tokens::FONT_BODY),
        pal.text_strong,
    );
    p.text(
        egui::pos2(plot.right(), rect.bottom() - 1.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
    response.on_hover_text(format!(
        "Water {:.2} m of {:.2} m, {:.2} m² of surface",
        b.pit.level_m, spec.height_m, spec.area_m2
    ));
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let pit = &b.pit;
    ui.label(format!(
        "Level {:.2} m · in {:.1} m³/h · out {:.1} m³/h · after {} min",
        pit.level_m,
        pit.inflow_m3h,
        pit.outflow_m3h(),
        (pit.time_s / 60.0).floor()
    ));
    if pit.overflow_m3 > 0.001 {
        ui.colored_label(
            pal.error,
            format!("The pit ran over: {:.2} m³ lost", pit.overflow_m3),
        );
    }
    egui::Grid::new("pump_pit_pumps")
        .striped(true)
        .num_columns(6)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in ["Pump", "", "m³/h", "Head m", "Starts/h", "kWh"] {
                ui.weak(head);
            }
            ui.end_row();
            for (i, pump) in b.pumps.iter().enumerate() {
                let run = &pit.pumps[i];
                let dry = run.speed > 0.0 && pit.level_m <= pit.spec.inlet_m;
                ui.label(short(&pump.tag)).on_hover_text(&pump.tag);
                let word = state_word(pump, dry);
                match word {
                    "runs" => ui.colored_label(pal.success, word),
                    "off" => ui.weak(word),
                    _ => ui.colored_label(pal.error, word),
                };
                ui.label(format!("{:.1}", run.flow_m3h));
                ui.label(if run.flow_m3h > 0.0 {
                    format!("{:.1}", pit.head_m)
                } else {
                    "0.0".into()
                });
                ui.label(pit.starts_last_hour(i).to_string())
                    .on_hover_text(format!(
                        "{} starts and {:.2} running hours since the water started",
                        run.starts.len(),
                        run.hours
                    ));
                ui.label(format!("{:.2}", run.shaft_kwh))
                    .on_hover_text("Energy at the pump shaft, without the losses of the motor");
                ui.end_row();
            }
        });
    ui.weak("Estimate: planning pump curve and pit shape");
}
