//! The CPU part of the PLC program window: mode and restart, the scan-cycle view, the force table,
//! trends, breakpoints and record and replay. The engine is `novo_sim::program::Controller`; this
//! file only draws it and passes the clicks on.
//!
//! Every time shown here comes from a model (statements times a cost per statement plus a fixed
//! I/O cost), so each says "estimate". Inside the live view the period of a scan is the frame the
//! live clock gives, not a cycle the program asked for.

use eframe::egui;
use novo_flags::Severity;
use novo_sim::program::{
    Address, Bench, Condition, Fault, IoValue, Mode, Pause, Recording, Restart, Signal,
};
use novo_theme::widgets;

use crate::app::flags::inline::note_row;

/// What the CPU panels remember between frames.
#[derive(Default)]
pub(super) struct CpuUi {
    force_address: String,
    force_value: String,
    force_note: Option<String>,
    break_text: String,
    break_note: Option<String>,
    trend_text: String,
    /// The watch table: a filter, the variable picked for writing, the text typed for it and the
    /// answer of the last write.
    pub(super) watch_filter: String,
    pub(super) watch_pick: String,
    pub(super) watch_value: String,
    pub(super) watch_note: Option<String>,
    /// Put the cursor in the value field on the next frame (a name was just clicked).
    pub(super) watch_focus: bool,
    /// The variable the "Why?" answer is open for.
    pub(super) why_name: Option<String>,
    last_recording: Option<Recording>,
    /// Saved states of the program, newest last, with the controller time they were taken at.
    snapshots: Vec<novo_sim::program::Snapshot>,
    snapshot_note: Option<String>,
    replay_note: Option<String>,
}

impl CpuUi {
    /// A new program starts a new CPU: nothing of the old one carries over.
    pub(super) fn clear(&mut self) {
        *self = CpuUi::default();
    }
}

fn led(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

/// The forces that are still in the CPU, as handover findings. Empty when none.
pub(super) fn forces_note(ui: &mut egui::Ui, bench: &Bench) {
    let findings = bench.controller().handover_findings();
    if !findings.is_empty() {
        note_row(
            ui,
            Severity::Yellow,
            false,
            &format!("{} forced point(s) active", findings.len()),
            &findings,
        );
    }
}

/// The CPU strip: lamp, mode, restart and pause buttons.
pub(super) fn strip(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    let p = crate::theme::ui_palette();
    let mode = bench.controller().mode().clone();
    let paused = bench.controller().paused().cloned();
    let mut start = None;
    let mut stop = false;
    ui.horizontal_wrapped(|ui| {
        match &mode {
            Mode::Run => {
                led(ui, p.success);
                ui.strong("RUN");
            }
            Mode::Stop => {
                led(ui, p.text_tertiary);
                ui.strong("STOP");
            }
            Mode::Fault(_) => {
                led(ui, p.error);
                ui.strong("FAULT");
            }
        }
        match &mode {
            Mode::Run => {
                if ui
                    .button("CPU stop")
                    .on_hover_text(
                        "STOP: the program stops, its outputs go off, forced outputs stay",
                    )
                    .clicked()
                {
                    stop = true;
                }
            }
            Mode::Stop | Mode::Fault(_) => {
                if ui
                    .button("Warm start")
                    .on_hover_text(
                        "Variables declared RETAIN keep their values, the rest start again",
                    )
                    .clicked()
                {
                    start = Some(Restart::Warm);
                }
                if ui
                    .button("Cold start")
                    .on_hover_text("Every variable back to its initial value")
                    .clicked()
                {
                    start = Some(Restart::Cold);
                }
            }
        }
        if mode == Mode::Run {
            match &paused {
                None => {
                    if ui
                        .button("Pause")
                        .on_hover_text("Hold between scans, then step one scan at a time")
                        .clicked()
                    {
                        bench.controller_mut().pause();
                    }
                }
                Some(_) => {
                    if ui.button("Resume").clicked() {
                        bench.controller_mut().resume();
                    }
                    if ui.button("Step scan").clicked() {
                        bench.request_step();
                    }
                }
            }
        }
        if let Some(pause) = &paused {
            ui.weak(match pause {
                Pause::Requested => "paused".to_owned(),
                Pause::Stepped => "paused after a step".to_owned(),
                Pause::Breakpoint { label, .. } => format!("paused: {label}"),
            });
        }
    });
    if let Mode::Fault(fault) = &mode {
        let detail = match fault {
            Fault::Watchdog { .. } => {
                "The scan ran past the watchdog time. Look for a loop that does not end, or raise the watchdog under Scan cycle.".to_owned()
            }
            Fault::Program(e) => format!("Line {}: {}", e.line, e.message),
        };
        note_row(
            ui,
            Severity::Red,
            false,
            &format!("CPU in FAULT: {fault}"),
            &[detail, "Outputs are off until a start.".to_owned()],
        );
    }
    if stop {
        bench.controller_mut().stop();
        st.replay_note = None;
    }
    if let Some(how) = start {
        bench.controller_mut().start(how);
    }
}

/// The sections under the strip.
pub(super) fn sections(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi, text: &str) {
    let scans = bench.controller().stats().scans;
    widgets::collapsing_section(
        ui,
        "plc_scan",
        "Scan cycle",
        &format!("{scans} scans"),
        false,
        |ui| {
            scan_cycle(ui, bench, text);
        },
    );
    let forced = bench.controller().forces().len();
    widgets::collapsing_section(
        ui,
        "plc_force",
        "Force table",
        &if forced == 0 {
            String::new()
        } else {
            format!("{forced} forced")
        },
        forced > 0,
        |ui| force_table(ui, bench, st),
    );
    let channels = bench.controller().trend().channels.len();
    widgets::collapsing_section(
        ui,
        "plc_trend",
        "Trend",
        &format!("{channels} signals"),
        false,
        |ui| trend(ui, bench, st),
    );
    let breaks = bench.controller().breakpoints().len();
    widgets::collapsing_section(
        ui,
        "plc_break",
        "Breakpoints",
        &format!("{breaks}"),
        false,
        |ui| breakpoints(ui, bench, st),
    );
    widgets::collapsing_section(ui, "plc_record", "Record and replay", "", false, |ui| {
        record(ui, bench, st);
    });
}

fn ms(us: i64) -> String {
    if us >= 1_000 {
        format!("{:.2} ms", us as f64 / 1e3)
    } else {
        format!("{us} µs")
    }
}

fn scan_cycle(ui: &mut egui::Ui, bench: &mut Bench, text: &str) {
    let p = crate::theme::ui_palette();
    ui.weak("Times are a model, not a measurement: statements run times a cost per statement, plus a fixed cost for the I/O image (estimate).");
    if let Some(r) = bench.last_report().cloned() {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(480.0), 16.0),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, 2.0, p.sunken);
        if r.period_us > 0 {
            let scale = rect.width() / r.period_us.max(r.exec_us) as f32;
            let mut x = rect.left();
            for (len, color) in [
                (r.read_us, p.info),
                (r.logic_us, p.accent),
                (r.write_us, p.warning),
            ] {
                let w = (len as f32 * scale).max(if len > 0 { 1.0 } else { 0.0 });
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(x, rect.top()),
                        egui::vec2(w, rect.height()),
                    ),
                    0.0,
                    color,
                );
                x += w;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(p.info, format!("read {}", ms(r.read_us)));
            ui.colored_label(
                p.accent,
                format!("logic {} ({} statements)", ms(r.logic_us), r.steps),
            );
            ui.colored_label(p.warning, format!("write {}", ms(r.write_us)));
        });
        ui.label(format!(
            "Scan {} of a {} period: {:.1} % load (estimate){}",
            ms(r.exec_us),
            ms(r.period_us),
            r.load() * 100.0,
            if r.overrun { ", overrun" } else { "" }
        ));
    }
    let stats = bench.controller().stats().clone();
    if let Some(min) = stats.min_exec_us {
        ui.weak(format!(
            "Fastest {} · slowest {} · {} overruns",
            ms(min),
            ms(stats.max_exec_us),
            stats.overruns
        ));
    }
    ui.weak("The live clock sets the period of each scan here; a cyclic task is used by plant co-simulation.");
    let mut config = bench.controller().config().clone();
    let before = config.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label("Watchdog");
        let mut w = config.watchdog_us as f64 / 1e3;
        if ui.add(field(&mut w, 1.0..=5000.0, "ms", 0)).changed() {
            config.watchdog_us = (w * 1e3) as i64;
        }
        ui.label("Cost per statement");
        let mut ns = config.ns_per_step as f64;
        if ui.add(field(&mut ns, 1.0..=1_000_000.0, "ns", 0)).changed() {
            config.ns_per_step = ns as _;
        }
        ui.label("I/O image");
        let mut io = config.io_us as f64;
        if ui.add(field(&mut io, 0.0..=100_000.0, "µs", 0)).changed() {
            config.io_us = io as _;
        }
    });
    if config != before {
        bench.controller_mut().set_config(config);
    }
    hot_lines(ui, bench, text);
    let reactions: Vec<_> = bench.controller().reactions().cloned().collect();
    if !reactions.is_empty() {
        ui.add_space(4.0);
        widgets::section_label(ui, "Input to output (estimate)");
        egui::Grid::new("plc_reactions")
            .striped(true)
            .show(ui, |ui| {
                for r in reactions.iter().rev().take(6) {
                    ui.monospace(&r.input);
                    ui.label("→");
                    ui.monospace(&r.output);
                    ui.label(format!("{} to {}", ms(r.best_us), ms(r.worst_us)));
                    ui.end_row();
                }
            });
        ui.weak("Includes the input filter. The input changed somewhere between two scans, so the time is a range.");
    }
}

fn force_table(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    let p = crate::theme::ui_palette();
    ui.weak("A forced input ignores the field, a forced output ignores the program. Forces stay in STOP and are listed as a finding for the handover.");
    let forces = bench.controller().forces();
    let mut release = None;
    egui::Grid::new("plc_forces").striped(true).show(ui, |ui| {
        for f in &forces {
            ui.colored_label(p.warning, "FORCED");
            ui.monospace(f.address.to_string());
            ui.monospace(match f.value {
                IoValue::Bool(b) => if b { "TRUE" } else { "FALSE" }.to_owned(),
                v => v.as_int().to_string(),
            });
            if ui.button("Release").clicked() {
                release = Some(f.address);
            }
            ui.end_row();
        }
    });
    if let Some(a) = release {
        bench.controller_mut().unforce(&a.to_string());
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut st.force_address)
                .hint_text("%IX0.0")
                .desired_width(80.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut st.force_value)
                .hint_text("TRUE")
                .desired_width(60.0),
        );
        if ui.button("Force").clicked() {
            st.force_note = apply_force(bench, &st.force_address, &st.force_value);
        }
        if !forces.is_empty() && ui.button("Release all").clicked() {
            bench.controller_mut().unforce_all();
        }
    });
    if let Some(n) = &st.force_note {
        ui.colored_label(p.error, n);
    }
}

fn apply_force(bench: &mut Bench, address: &str, value: &str) -> Option<String> {
    let Some(a) = Address::parse(address) else {
        return Some(format!(
            "`{}` is not an address (for example %IX0.0 or %QW4)",
            address.trim()
        ));
    };
    let v = match value.trim().to_ascii_uppercase().as_str() {
        "" | "TRUE" | "1" if a.is_bit() => IoValue::Bool(true),
        "FALSE" | "0" if a.is_bit() => IoValue::Bool(false),
        other if !a.is_bit() => match other.parse::<i64>() {
            Ok(i) => IoValue::Int(i),
            Err(_) => return Some(format!("`{}` is not a whole number", value.trim())),
        },
        _ => return Some(format!("`{}` is not TRUE or FALSE", value.trim())),
    };
    if bench.controller_mut().force(address, v) {
        None
    } else {
        Some("Only inputs and outputs can be forced, not memory".into())
    }
}

fn trend(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    let p = crate::theme::ui_palette();
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut st.trend_text)
                .hint_text("variable, t1.Q or %QX0.0")
                .desired_width(170.0),
        );
        if ui.button("Add").clicked() && !st.trend_text.trim().is_empty() {
            bench.controller_mut().trend_add(&st.trend_text);
            st.trend_text.clear();
        }
        if ui.button("Clear").clicked() {
            bench.controller_mut().trend_mut().clear();
        }
        if !bench.controller().trend().channels.is_empty() && ui.button("Copy CSV").clicked() {
            ui.ctx().copy_text(bench.controller().trend().to_csv());
        }
        let mut remove_all = false;
        if !bench.controller().trend().channels.is_empty() && ui.button("Remove all").clicked() {
            remove_all = true;
        }
        if remove_all {
            let t = bench.controller_mut().trend_mut();
            t.channels.clear();
            t.clear();
        }
    });
    let controller = bench.controller();
    let t = controller.trend();
    if t.channels.is_empty() {
        ui.weak("Add a variable, a block parameter or an address to record it on every scan.");
        return;
    }
    let colors = [p.accent, p.success, p.warning, p.error, p.info];
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(520.0), 120.0),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, 2.0, p.sunken);
    for i in 0..t.channels.len() {
        let series = t.series(i);
        let color = colors[i % colors.len()];
        let (lo, hi) = series
            .iter()
            .map(|s| s.1)
            .filter(|v| v.is_finite())
            .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let (t0, t1) = (
            series.first().map_or(0.0, |s| s.0),
            series.last().map_or(1.0, |s| s.0),
        );
        let span = (hi - lo).max(1e-9);
        let width = (t1 - t0).max(1e-9);
        let points: Vec<egui::Pos2> = series
            .iter()
            .filter(|s| s.1.is_finite())
            .map(|(time, v)| {
                egui::pos2(
                    rect.left() + ((time - t0) / width) as f32 * rect.width(),
                    rect.bottom() - 6.0 - ((v - lo) / span) as f32 * (rect.height() - 12.0),
                )
            })
            .collect();
        if points.len() >= 2 {
            ui.painter()
                .add(egui::Shape::line(points, egui::Stroke::new(1.5, color)));
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (i, channel) in t.channels.iter().enumerate() {
            let now = controller.read(channel).unwrap_or(f64::NAN);
            ui.colored_label(
                colors[i % colors.len()],
                format!("{} = {now}", channel.label()),
            );
        }
    });
    ui.weak(format!(
        "{} samples, each signal scaled to its own range",
        t.samples().count()
    ));
}

fn breakpoints(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    let p = crate::theme::ui_palette();
    ui.weak("Stops after the scan in which the condition turns true, for example run = TRUE or count >= 5. Then step scan by scan.");
    let list: Vec<_> = bench
        .controller()
        .breakpoints()
        .iter()
        .map(|b| (b.id, b.condition.label()))
        .collect();
    let mut remove = None;
    for (id, label) in &list {
        ui.horizontal(|ui| {
            ui.monospace(label);
            if ui.small_button("Remove").clicked() {
                remove = Some(*id);
            }
        });
    }
    if let Some(id) = remove {
        bench.controller_mut().remove_breakpoint(id);
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut st.break_text)
                .hint_text("run = TRUE")
                .desired_width(170.0),
        );
        if ui.button("Add").clicked() {
            match Condition::parse(&st.break_text) {
                Ok(c) => {
                    if let Signal::Variable(name) = &c.signal
                        && bench.runtime().number(name).is_none()
                    {
                        st.break_note = Some(format!("`{name}` is not a variable of this program"));
                    } else {
                        bench.controller_mut().add_breakpoint(c);
                        st.break_text.clear();
                        st.break_note = None;
                    }
                }
                Err(e) => st.break_note = Some(e),
            }
        }
    });
    if let Some(n) = &st.break_note {
        ui.colored_label(p.error, n);
    }
}

fn record(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    ui.weak("Records every scan, start, stop and force from now on. Replay runs it again from the recorded start and checks every scan ends in the same state.");
    ui.horizontal(|ui| {
        if !bench.controller().is_recording() {
            if ui.button("Record").clicked() {
                bench.controller_mut().start_recording();
                st.replay_note = None;
            }
        } else if ui.button("Stop recording").clicked() {
            st.last_recording = bench.controller_mut().stop_recording();
        }
        if bench.controller().is_recording() {
            ui.weak("recording");
        }
        if let Some(rec) = &st.last_recording
            && ui.button("Replay").clicked()
        {
            let replay = rec.replay();
            st.replay_note = Some(match replay.divergence {
                None => format!(
                    "Replayed {} scans: every scan ended in the recorded state",
                    replay.scans
                ),
                Some(d) => format!("Replay differs at event {}", d.event),
            });
        }
    });
    if let Some(n) = &st.replay_note {
        ui.label(n);
    }
    snapshots(ui, bench, st);
}

/// Saved states: take one, go back to it later (up to five are kept).
fn snapshots(ui: &mut egui::Ui, bench: &mut Bench, st: &mut CpuUi) {
    ui.add_space(4.0);
    ui.weak("A snapshot keeps every variable, timer and block as they are now. Going back to it does not touch forces, the trend or the CPU mode, and a program changed since is refused.");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Take snapshot").clicked() {
            if st.snapshots.len() >= 5 {
                st.snapshots.remove(0);
            }
            st.snapshots.push(bench.controller().snapshot_state());
            st.snapshot_note = None;
        }
        if !st.snapshots.is_empty() && ui.button("Delete all").clicked() {
            st.snapshots.clear();
        }
    });
    let mut restore = None;
    for (i, snap) in st.snapshots.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Snapshot {} at {:.2} s, scan {}",
                i + 1,
                snap.time_us() as f64 / 1e6,
                snap.scans()
            ));
            if ui.small_button("Go back to it").clicked() {
                restore = Some(i);
            }
        });
    }
    if let Some(i) = restore {
        st.snapshot_note = Some(if bench.controller_mut().restore_state(&st.snapshots[i]) {
            format!("Back at snapshot {}", i + 1)
        } else {
            "The program has changed since this snapshot, it cannot be restored".to_owned()
        });
    }
    if let Some(n) = &st.snapshot_note {
        ui.label(n);
    }
}

/// Which lines of the program run most often: where the statements of a scan go.
fn hot_lines(ui: &mut egui::Ui, bench: &mut Bench, text: &str) {
    ui.add_space(4.0);
    let mut on = bench.runtime().profiling();
    if ui
        .checkbox(&mut on, "Profile lines (count how often each line runs)")
        .changed()
    {
        if on {
            bench.controller_mut().runtime_mut().record_profile();
        } else {
            bench.controller_mut().runtime_mut().stop_profile();
        }
    }
    if !on {
        return;
    }
    let top = bench.runtime().profile_top(6);
    if top.is_empty() {
        ui.weak("Counting; nothing has run yet.");
        return;
    }
    let total: u64 = top.iter().map(|t| t.1).sum();
    let lines: Vec<&str> = text.lines().collect();
    for (line, hits) in top {
        let src = lines
            .get(line as usize - 1)
            .map_or("", |l| l.trim())
            .chars()
            .take(48)
            .collect::<String>();
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("line {line:>3}"));
            ui.label(format!(
                "{hits} runs ({:.0} % of the listed)",
                hits as f64 * 100.0 / total.max(1) as f64
            ));
            ui.weak(src);
        });
    }
    ui.weak("Counts since the box was ticked. Each statement costs the same in the model, so a line that runs often is where the scan time goes (estimate).");
}

/// A whole-number field with its unit outside the text (the UI kit's number field).
fn field<'a>(
    value: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &'a str,
    decimals: usize,
) -> novo_theme::kit::NumberField<'a> {
    novo_theme::kit::NumberField::new(value)
        .range(range)
        .unit(unit)
        .decimals(decimals)
}
