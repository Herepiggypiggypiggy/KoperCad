//! The signal recorder: a time chart of the inputs, coils, contacts, lamps and
//! motors while the live view runs, like a small oscilloscope.
//!
//! Where the user finds it: the Recorder button on the Live potentials card, or
//! "Signal recorder" in the command field (command `sim.recorder`).
//!
//! The engine is [`novo_sim::recorder`]; this file is its window: record and
//! pause, the time span, which rows to show, two measuring cursors, the
//! trigger and the export.

mod measure_view;
mod picker;

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{PageId, Project, SymbolId};
use novo_sim::recorder::{Edge, Recorder, SignalKey, SignalKind, Trigger, to_csv};
use novo_sim::timing::{Level as Signal, TimingDiagram, format_time};

use super::NovoApp;
use super::panel_dock::Slot;
use super::timing_chart::{self, Marks};

/// The panel's name, also the key its place is remembered by.
const PANEL: &str = "signal_recorder";

/// The time spans the chart offers, seconds; `None` is everything kept.
const SPANS: [(Option<f64>, &str); 5] = [
    (Some(2.0), "2 s"),
    (Some(10.0), "10 s"),
    (Some(30.0), "30 s"),
    (Some(120.0), "2 min"),
    (None, "All"),
];

/// What the window shows under its toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum View {
    #[default]
    Chart,
    Measure,
}

/// What the recorder window remembers.
pub(super) struct RecorderLive {
    pub(super) open: bool,
    pub(super) rec: Recorder,
    pub(super) view: View,
    delay: measure_view::Delay,
    /// Seconds across the chart; `None` shows the whole recording.
    span: Option<f64>,
    /// The right edge of the chart while it is held still; `None` follows.
    end: Option<f64>,
    pub(super) cursors: [Option<f64>; 2],
    /// Only the signals drawn on the current page.
    this_page: bool,
    /// Only the signals that changed since the recording began.
    changed_only: bool,
    hidden: BTreeSet<SignalKind>,
    currents: bool,
    /// Levels, pressures and temperatures of the process windows that run.
    values: bool,
    filter: String,
    trigger_signal: Option<SignalKey>,
    trigger_edge: Edge,
    trigger_after: f64,
    /// The row names as last drawn, for the scene dump.
    pub(super) shown: Vec<String>,
}

impl Default for RecorderLive {
    fn default() -> Self {
        Self {
            open: false,
            rec: Recorder::new(),
            view: View::Chart,
            delay: measure_view::Delay::default(),
            span: Some(30.0),
            end: None,
            cursors: [None, None],
            this_page: false,
            changed_only: false,
            hidden: BTreeSet::new(),
            currents: true,
            values: true,
            filter: String::new(),
            trigger_signal: None,
            trigger_edge: Edge::Rise,
            trigger_after: 2.0,
            shown: Vec::new(),
        }
    }
}

impl RecorderLive {
    /// Forgets the recording and the cursors; the settings stay.
    pub(super) fn restart(&mut self) {
        self.rec.clear();
        self.rec.set_paused(false);
        self.cursors = [None, None];
        self.end = None;
        // A trigger or a delay names a symbol: it may not exist in another drawing.
        self.delay = measure_view::Delay::default();
        self.rec.set_trigger(None);
    }

    /// The time span to draw.
    fn window(&self) -> (f64, f64) {
        let start = self.rec.start();
        let now = self.rec.now();
        match self.span {
            None => (start, now.max(start + 1.0)),
            Some(span) => {
                let end = self
                    .end
                    .unwrap_or(now)
                    .clamp(start + span, now.max(start + span));
                (end - span, end)
            }
        }
    }

    /// A click on the chart: the first sets cursor A, the next cursor B, and a
    /// third starts over.
    fn set_cursor(&mut self, t: f64) {
        self.cursors = match self.cursors {
            [Some(a), None] => [Some(a), Some(t)],
            _ => [Some(t), None],
        };
    }

    /// The rows and traces the filters leave.
    fn diagram(&self, project: &Project, page: Option<PageId>) -> (TimingDiagram, Vec<SignalKey>) {
        let on_page =
            |symbol: SymbolId| !self.this_page || project.symbol(symbol).map(|s| s.page) == page;
        let needle = self.filter.trim().to_lowercase();
        let named = |name: &str| needle.is_empty() || name.to_lowercase().contains(&needle);
        let (mut diagram, keys) = self.rec.diagram(
            |s| {
                !self.hidden.contains(&s.key.kind)
                    && (!self.changed_only || s.changed())
                    && on_page(s.key.symbol)
                    && named(&s.channel.name)
            },
            |motor| {
                self.currents
                    && on_page(motor)
                    && self.rec.current(motor).is_some_and(|t| {
                        named(&t.name) && (!self.changed_only || t.max().unwrap_or(0.0) > 0.0)
                    })
            },
        );
        if self.values {
            self.rec.add_values(&mut diagram, |t| named(&t.name));
        }
        (diagram, keys)
    }

    /// The line under the toolbar.
    fn status(&self) -> String {
        let at = format_time(self.rec.now());
        match (self.rec.paused(), self.rec.fired(), self.rec.trigger()) {
            (true, Some(fired), Some(_)) => {
                format!(
                    "Stopped by the trigger at {} ({at} recorded)",
                    format_time(fired)
                )
            }
            (true, _, _) => format!("Paused at {at}"),
            (false, _, Some(_)) => format!("Recording {at}, trigger armed"),
            (false, _, None) => format!("Recording {at}"),
        }
    }

    /// The measurement between the cursors.
    fn measured(&self) -> Option<String> {
        match self.cursors {
            [Some(a), Some(b)] => Some(format!(
                "A {}   B {}   B − A {}",
                format_time(a),
                format_time(b),
                format_time((b - a).abs())
            )),
            [Some(a), None] => Some(format!("A {}   (click again to set B)", format_time(a))),
            _ => None,
        }
    }
}

/// What the window asks of the app.
#[derive(Default)]
struct Out {
    select: Option<SymbolId>,
    export: Option<&'static str>,
}

impl NovoApp {
    /// `sim.recorder` and the Recorder button of the Live card.
    pub(super) fn toggle_recorder(&mut self, ctx: &egui::Context) {
        if !self.wb.live.on {
            self.toggle_live();
            self.wb.live.recorder.open = true;
        } else {
            self.wb.live.recorder.open ^= true;
        }
        if self.wb.live.recorder.open {
            self.dock_recorder(ctx);
        }
    }

    /// Opens at the bottom, under the drawing, unless the user put it elsewhere.
    fn dock_recorder(&self, ctx: &egui::Context) {
        if super::panel_dock::slot_of(ctx, PANEL).is_none()
            && !super::panel_dock::was_floated(ctx, PANEL)
        {
            super::panel_dock::set(ctx, PANEL, Some(Slot::Bottom));
        }
    }

    /// The recorder window, drawn while the live view is on.
    pub(super) fn recorder_window(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if !self.wb.live.recorder.open {
            return;
        }
        if super::panel::take_closed(ctx, PANEL) {
            self.wb.live.recorder.open = false;
            return;
        }
        // The time axis runs while nothing happens, as on an oscilloscope.
        if !self.wb.live.recorder.rec.paused() {
            ctx.request_repaint();
        }
        if super::panel_dock::slot_of(ctx, PANEL) == Some(Slot::Bottom)
            && !super::panel_dock::is_folded(ctx, PANEL)
        {
            // A chart needs more than a strip: a few rows and the toolbar.
            super::panel_dock::grow_bottom(ctx, ctx.content_rect().height() * 0.4);
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let page = self.current_page;
        let state = &mut self.wb.live.recorder;
        let mut out = Out::default();
        super::panel::Panel::new(
            PANEL,
            "Signal recorder",
            canvas,
            super::panel::Side::BottomLeft,
            (canvas.width() * 0.7).clamp(420.0, 900.0),
        )
        .height(280.0)
        .closable()
        .dockable()
        .scrolls()
        .show(ctx, |ui| body(ui, state, project, page, &mut out));
        if let Some(symbol) = out.select {
            self.live_select(symbol);
        }
        if let Some(format) = out.export {
            self.export_recording(format);
        }
    }

    fn export_recording(&mut self, format: &'static str) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let state = &self.wb.live.recorder;
        let (diagram, _) = state.diagram(doc.project(), self.current_page);
        let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Export the recording")
            .set_file_name(format!("Signals.{format}"))
            .add_filter(format.to_uppercase(), &[format])
            .save_file()
        else {
            return;
        };
        let text = match format {
            "svg" => diagram.to_svg(1200.0, Some(state.window())),
            "vcd" => diagram.to_vcd(),
            _ => to_csv(&diagram),
        };
        match super::pdf::write_replacing(&path, text.as_bytes()) {
            Ok(()) => self.message_file(format!("Exported {}", path.display()), &path),
            Err(e) => self.refuse(super::Level::Error, format!("Could not export: {e}")),
        }
    }
}

fn body(
    ui: &mut egui::Ui,
    state: &mut RecorderLive,
    project: &Project,
    page: Option<PageId>,
    out: &mut Out,
) {
    let (diagram, keys) = state.diagram(project, page);
    toolbar(ui, state, &diagram, &keys, out);
    state.shown = diagram.channels.iter().map(|c| c.name.clone()).collect();
    if state.rec.signals().is_empty() {
        ui.weak("Nothing to record: the drawing has no contacts, coils, lamps or motors.");
        return;
    }
    if diagram.channels.is_empty() && diagram.analog.is_empty() {
        ui.weak("No row matches: change the filter or the Rows menu.");
        return;
    }
    if state.view == View::Measure {
        measure_view::show(ui, state, &diagram, &keys);
        return;
    }
    let breaks = state.rec.breaks().to_vec();
    let marks = Marks {
        cursors: state.cursors,
        breaks: &breaks,
        trigger: state.rec.fired(),
    };
    let label_w = (ui.available_width() * 0.2).clamp(110.0, 190.0);
    let chart = timing_chart::draw(
        ui,
        &diagram,
        Some(state.window()),
        label_w,
        &marks,
        egui::Sense::click_and_drag(),
    );
    let pointer = chart.response.hover_pos();
    let row_at = |p: egui::Pos2| chart.rows.iter().position(|r| r.contains(p));
    if chart.response.clicked()
        && let Some(p) = chart.response.interact_pointer_pos()
    {
        if p.x < chart.plot_left {
            out.select = row_at(p).map(|i| keys[i].symbol);
        } else {
            state.set_cursor(chart.time_at(p.x));
        }
    }
    if chart.response.secondary_clicked() {
        state.cursors = [None, None];
    }
    // A drag moves back and forth through the recording.
    let dragged = chart.response.drag_delta().x;
    if let Some(span) = state.span
        && dragged != 0.0
    {
        let shift = f64::from(dragged / chart.plot_w) * span;
        let end = (chart.window.1 - shift).max(state.rec.start() + span);
        // Dragged back to the present: follow it again.
        state.end = (end < state.rec.now()).then_some(end);
    }
    // Ctrl and the wheel (or a pinch) zoom the time axis.
    let zoom = ui.input(|i| f64::from(i.zoom_delta()));
    if pointer.is_some() && (zoom - 1.0).abs() > 1e-3 {
        let now = chart.window.1 - chart.window.0;
        state.span = Some((now / zoom).clamp(0.2, novo_sim::recorder::KEEP_SECONDS));
    }
    if let Some(p) = pointer
        && let Some(i) = row_at(p)
    {
        let t = chart.time_at(p.x);
        let text = if p.x < chart.plot_left {
            format!(
                "{}: click to select it on the drawing",
                diagram.channels[i].name
            )
        } else {
            state_at(&diagram, i, t)
        };
        chart.response.on_hover_text_at_pointer(text);
    }
}

/// What row `i` was doing at `t`, and how long that stretch lasted.
fn state_at(diagram: &TimingDiagram, i: usize, t: f64) -> String {
    let channel = &diagram.channels[i];
    let stretch = channel
        .segments(diagram.duration)
        .into_iter()
        .find(|&(a, b, _)| t >= a && t < b);
    let (from, to, level) = stretch.unwrap_or((0.0, diagram.duration, channel.level_at(t)));
    let word = match (channel.group.as_str(), level) {
        ("Coils", Signal::Low) => "not energized",
        ("Coils", _) => "energized",
        ("Lamps", Signal::Low) => "dark",
        ("Lamps", _) => "lit",
        ("Motors", Signal::Low) => "stopped",
        ("Motors", Signal::High) => "running",
        ("Motors", Signal::Alarm) => "faulted",
        (_, Signal::Low) => "open",
        _ => "closed",
    };
    format!(
        "{}: {word} at {}\nfor {} (from {} to {})",
        channel.name,
        format_time(t),
        format_time(to - from),
        format_time(from),
        format_time(to)
    )
}

fn toolbar(
    ui: &mut egui::Ui,
    state: &mut RecorderLive,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
    out: &mut Out,
) {
    ui.horizontal_wrapped(|ui| {
        let paused = state.rec.paused();
        if ui
            .button(if paused { "Resume" } else { "Pause" })
            .clicked()
        {
            state.rec.set_paused(!paused);
            if paused {
                state.end = None;
            }
        }
        if ui.button("Clear").clicked() {
            state.rec.clear();
            state.rec.set_paused(false);
            state.cursors = [None, None];
            state.end = None;
        }
        ui.separator();
        ui.selectable_value(&mut state.view, View::Chart, "Chart");
        ui.selectable_value(&mut state.view, View::Measure, "Measure");
        ui.separator();
        for (span, label) in SPANS {
            if ui.selectable_label(state.span == span, label).clicked() {
                state.span = span;
            }
        }
        if state.end.is_some() && ui.button("Follow").clicked() {
            state.end = None;
        }
        ui.separator();
        // Ticking a box keeps the menu open: several are usually set at once.
        egui::containers::menu::MenuButton::new("Rows")
            .config(staying_open())
            .ui(ui, |ui| {
            for kind in SignalKind::ALL {
                let mut on = !state.hidden.contains(&kind);
                if ui.checkbox(&mut on, kind.heading()).changed() {
                    if on {
                        state.hidden.remove(&kind);
                    } else {
                        state.hidden.insert(kind);
                    }
                }
            }
            ui.checkbox(&mut state.currents, "Motor current");
            ui.checkbox(&mut state.values, "Process values");
            ui.separator();
            ui.checkbox(&mut state.changed_only, "Only rows that changed");
            ui.checkbox(&mut state.this_page, "Only this page");
        });
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .hint_text("Filter by tag")
                .desired_width(90.0),
        );
        trigger_menu(ui, state, diagram, keys);
        ui.menu_button("Export", |ui| {
            for (format, label) in [
                ("csv", "Table (CSV)…"),
                ("svg", "Drawing (SVG)…"),
                ("vcd", "Waveform (VCD)…"),
            ] {
                if ui.button(label).clicked() {
                    out.export = Some(format);
                    ui.close();
                }
            }
        });
        ui.menu_button("?", |ui| {
            ui.set_max_width(280.0);
            ui.label("Click the chart to set cursor A, click again for B. Right-click removes them.");
            ui.label("Drag to look back. Ctrl and the wheel zooms. Click a row's name to select it on the drawing.");
            ui.label("A running process window (pump pit, booster set and so on) adds its level, pressure or temperature.");
            ui.label("Changes are stamped to one screen frame and contacts switch at once: no bounce or operate time is modelled. Motor current is the modelled running current, without the starting surge.");
        });
        ui.separator();
        ui.weak(state.status());
    });
    // The measurement has its own line, so its numbers stay together.
    if let Some(measured) = state.measured() {
        ui.horizontal(|ui| {
            ui.label(measured);
            if ui.small_button("Clear cursors").clicked() {
                state.cursors = [None, None];
            }
        });
    }
}

fn staying_open() -> egui::containers::menu::MenuConfig {
    egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
}

fn trigger_menu(
    ui: &mut egui::Ui,
    state: &mut RecorderLive,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
) {
    let armed = state.rec.trigger().is_some();
    let title = if armed { "Trigger: on" } else { "Trigger" };
    egui::containers::menu::MenuButton::new(title)
        .config(staying_open())
        .ui(ui, |ui| {
            ui.label("Stop the recording shortly after a change.");
            // A list in the menu itself: a dropdown's own popup would close it.
            egui::ScrollArea::vertical()
                .id_salt("recorder_trigger")
                .max_height(160.0)
                .show(ui, |ui| {
                    for (i, &key) in keys.iter().enumerate() {
                        let c = &diagram.channels[i];
                        let name = format!("{} ({})", c.name, c.group);
                        ui.selectable_value(&mut state.trigger_signal, Some(key), name);
                    }
                });
            ui.horizontal(|ui| {
                for (edge, label) in [
                    (Edge::Rise, "Turns on"),
                    (Edge::Fall, "Turns off"),
                    (Edge::Either, "Either"),
                ] {
                    ui.selectable_value(&mut state.trigger_edge, edge, label);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Stop after");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut state.trigger_after)
                        .step(0.5)
                        .unit("s")
                        .range(0.0..=60.0),
                );
            });
            ui.horizontal(|ui| {
                if let Some(signal) = state.trigger_signal
                    && ui.button("Arm").clicked()
                {
                    state.rec.set_trigger(Some(Trigger {
                        signal,
                        edge: state.trigger_edge,
                        after: state.trigger_after,
                    }));
                    state.rec.set_paused(false);
                    state.end = None;
                    ui.close();
                }
                if armed && ui.button("Remove").clicked() {
                    state.rec.set_trigger(None);
                    ui.close();
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_clicks_measure_and_a_third_starts_over() {
        let mut state = RecorderLive::default();
        assert_eq!(state.measured(), None);
        state.set_cursor(1.5);
        state.set_cursor(9.5);
        assert!(state.measured().expect("both").contains("B − A 8 s"));
        state.set_cursor(2.0);
        assert_eq!(state.cursors, [Some(2.0), None]);
    }

    #[test]
    fn the_window_follows_the_present_and_shows_a_full_span_from_the_start() {
        let state = RecorderLive::default();
        assert_eq!(state.window(), (0.0, 30.0));
    }
}
