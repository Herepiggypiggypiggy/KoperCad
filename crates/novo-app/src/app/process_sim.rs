//! What the process windows share (Pump pit, Air unit): a process that the motors of the live view
//! drive and whose level or temperature works the switches of the drawing.

use std::collections::{BTreeMap, VecDeque};

use eframe::egui;
use novo_core::{Device, Project, SymbolId, Value};
use novo_sim::{Direction, MotorRun, PoleState};

use super::live::LiveView;

/// How much faster than the clock the process can run.
pub(super) const FACTORS: [f64; 3] = [1.0, 10.0, 60.0];
/// Minutes of process time a trend shows.
pub(super) const TREND_MIN: f64 = 30.0;
/// A trend keeps a point per this many seconds of process time.
const TREND_STEP_S: f64 = 5.0;

/// A text property, trimmed.
pub(super) fn text<'a>(properties: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    match properties.get(key) {
        Some(Value::Text(t)) => Some(t.trim()),
        _ => None,
    }
}

/// The short form of a tag (`-M11`), as the drawing prints it.
pub(super) fn short(tag: &str) -> &str {
    tag.rfind('-').map_or(tag, |i| &tag[i..])
}

/// The contacts of a device that the process works.
pub(super) struct Sensor {
    pub tag: String,
    /// Symbol, group and whether the contact is closed at rest.
    contacts: Vec<(SymbolId, usize, bool)>,
}

impl Sensor {
    pub fn of(project: &Project, device: &Device, rest: &PoleState) -> Sensor {
        Sensor {
            tag: device.tag.to_string(),
            contacts: project
                .symbols_of_device(device.id)
                .iter()
                .flat_map(|s| (0..s.pass_through.len()).map(|g| (s.id, g, rest.is_closed(s.id, g))))
                .collect(),
        }
    }

    /// Puts its contacts in the position for "what it watches is the case".
    pub fn hold(&self, live: &mut LiveView, held: bool) {
        for (symbol, group, rest) in &self.contacts {
            live.poles.set(*symbol, *group, *rest != held);
        }
    }
}

/// Share of full speed of a motor's machine. A fan or centrifugal pump that turns backwards moves
/// next to nothing: taken as nothing.
pub(super) fn speed(run: Option<MotorRun>) -> f64 {
    match run {
        Some(MotorRun::Running {
            direction: Direction::Forward,
            ..
        }) => 1.0,
        _ => 0.0,
    }
}

/// The state of a motor in a word, and whether it is worth a warning.
pub(super) fn motor_word(run: Option<MotorRun>) -> (&'static str, bool) {
    match run {
        Some(MotorRun::Running {
            direction: Direction::Reverse,
            ..
        }) => ("runs backwards", true),
        Some(MotorRun::Running { .. }) => ("runs", false),
        Some(MotorRun::PhaseLoss) => ("lost a phase", true),
        Some(MotorRun::Fault) => ("fault", true),
        Some(MotorRun::Stopped) | None => ("off", false),
    }
}

/// A value over process time.
#[derive(Default)]
pub(super) struct Trend(VecDeque<(f64, f64)>);

impl Trend {
    pub fn push(&mut self, time_s: f64, value: f64) {
        if self
            .0
            .back()
            .is_none_or(|(t, _)| time_s - t >= TREND_STEP_S)
        {
            self.0.push_back((time_s, value));
            while self
                .0
                .front()
                .is_some_and(|(t, _)| *t < time_s - TREND_MIN * 60.0)
            {
                self.0.pop_front();
            }
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        self.0.iter().map(|(_, v)| *v)
    }

    /// The line up to `now` in `plot`, with `y` placing a value.
    pub fn line(&self, now: (f64, f64), plot: egui::Rect, y: impl Fn(f64) -> f32) -> egui::Shape {
        let to = now.0.max(TREND_MIN * 60.0);
        let from = to - TREND_MIN * 60.0;
        let points = self
            .0
            .iter()
            .copied()
            .chain([now])
            .filter(|(t, _)| *t >= from)
            .map(|(t, v)| {
                let x = plot.left() + ((t - from) / (to - from)) as f32 * plot.width();
                egui::pos2(x, y(v))
            })
            .collect();
        egui::Shape::line(
            points,
            egui::Stroke::new(2.0, crate::theme::ui_palette().info),
        )
    }
}

/// The row that picks how fast the process runs.
pub(super) fn factor_row(ui: &mut egui::Ui, what: &str, factor: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Time");
        for (i, f) in FACTORS.iter().enumerate() {
            if ui
                .selectable_label(*factor == i, format!("{f:.0}×"))
                .on_hover_text(format!(
                    "Speeds up the {what} only: relays and timers keep the clock"
                ))
                .clicked()
            {
                *factor = i;
            }
        }
    });
}

/// The window of a process: it opens beside the live view's card, so the drawing it runs stays in
/// view next to it, on the layer above the live marks (like the drive run).
pub(super) fn window<'a>(
    ctx: &egui::Context,
    title: &str,
    size: [f32; 2],
    open: &'a mut bool,
) -> super::panel::Dialog<'a> {
    let width = super::panel::dialog_default_size(ctx, size).map_or(size[0], |s| s.x);
    let right = super::panel_dock::right_strip_left(ctx).unwrap_or(ctx.content_rect().max.x);
    super::panel::dialog(ctx, title, size)
        .default_pos([(right - width - 8.0).max(0.0), 60.0])
        .order(egui::Order::Foreground)
        .open(super::panel::esc(ctx, open))
}
