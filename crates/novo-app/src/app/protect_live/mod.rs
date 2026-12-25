//! The Protection card of the live view: overload relays, breakers, fuses and residual current
//! devices acting in time (engine: `novo_checks::protection::live`).
//!
//! Where the user finds it: Simulate > Protective devices (command `sim.protection`), or the
//! Protection chip in the live view's status strip while a device has tripped. The card lists
//! every protective device of the drawing with the current through it, how hot its element is
//! and whether it has tripped, and holds the Reset and Test buttons. A device that trips opens
//! its poles in the live circuit (it shows up in Defects as "Tripped -F2" until it is reset), so
//! the rest of the plant sees the trip.
//!
//! Time runs at the speed picked on the card: a relay needs minutes to trip on a 20 % overload,
//! so the card can run the protection clock 10, 60 or 600 times faster than the wall clock.
//! This is a rehearsal of what the drawn devices would do, not a test of real devices: the card
//! lists what each value rests on, and what was assumed because the drawing does not say.

use std::collections::BTreeMap;

use eframe::egui;
use novo_checks::protection::live::{Bench, Flow, Guard, GuardKind, Spread, Trip, earth_loop_ohm};
use novo_core::{DeviceId, Project};
use novo_sim::inject::Defect;

use super::{Level, NovoApp};

#[cfg(test)]
mod tests;

/// How much faster than the wall clock the protection clock can run.
pub(super) const SPEEDS: [f64; 4] = [1.0, 10.0, 60.0, 600.0];
/// The tolerance band choices.
pub(super) const BANDS: [(&str, Spread); 3] = [
    ("Fast edge", Spread::FAST),
    ("Typical", Spread::TYPICAL),
    ("Slow edge", Spread::SLOW),
];
/// Longest wall-clock step the bench takes at once, seconds.
const MAX_STEP: f64 = 0.25;

/// What the live view remembers about protective devices.
pub(crate) struct ProtectLive {
    pub(super) open: bool,
    pub(super) bench: Bench,
    /// The project revision the bench was read from.
    revision: Option<u64>,
    pub(super) speed: usize,
    pub(super) band: usize,
    /// Wall-clock seconds not yet given to the bench (it steps at most every 50 ms).
    pending_s: f64,
    /// The flows of the last step, for the card.
    pub(super) flows: BTreeMap<DeviceId, Flow>,
    /// Why the last reset was refused.
    pub(super) refused: Option<String>,
    /// What the earth loop rests on, for the card.
    pub(super) loop_note: String,
    /// The last few trips, newest first.
    pub(super) log: Vec<String>,
}

impl Default for ProtectLive {
    fn default() -> Self {
        ProtectLive {
            open: false,
            bench: Bench::default(),
            revision: None,
            speed: 0,
            band: 1,
            pending_s: 0.0,
            flows: BTreeMap::new(),
            refused: None,
            loop_note: String::new(),
            log: Vec::new(),
        }
    }
}

impl ProtectLive {
    pub(super) fn spread(&self) -> Spread {
        BANDS[self.band.min(BANDS.len() - 1)].1
    }

    pub(super) fn speed_factor(&self) -> f64 {
        SPEEDS[self.speed.min(SPEEDS.len() - 1)]
    }

    /// Reads the drawing again when it changed, keeping what each device had built up.
    pub(super) fn sync(&mut self, project: &Project, netlist: &novo_core::Netlist) {
        if self.revision == Some(project.revision()) {
            return;
        }
        let mut fresh = Bench::read(project, netlist);
        fresh.keep_state_of(&self.bench);
        self.bench = fresh;
        self.revision = Some(project.revision());
        let rest = earth_loop_ohm(project).1;
        self.loop_note = if self.bench.loops.is_empty() {
            rest
        } else {
            format!(
                "earth faults use each circuit's calculated loop; a circuit without data uses: {rest}"
            )
        };
    }

    /// Forgets everything: the live view was left.
    pub(super) fn leave(&mut self) {
        self.bench = Bench::default();
        self.revision = None;
        self.flows.clear();
        self.pending_s = 0.0;
        self.refused = None;
        self.log.clear();
    }

    /// Takes the `dt` seconds of a frame (the caller limits a frame that took long); the seconds to run the bench for now, or none while
    /// the step is still too small.
    pub(super) fn take(&mut self, dt: f64) -> Option<f64> {
        self.pending_s += dt.max(0.0);
        if self.pending_s < 0.05 {
            return None;
        }
        let s = self.pending_s * self.speed_factor();
        self.pending_s = 0.0;
        Some(s)
    }

    /// Whether anything is going on that wants frames: a current through a device, or a
    /// strip that is still cooling.
    pub(super) fn busy(&self) -> bool {
        self.bench.guards.iter().any(|g| {
            self.flows
                .get(&g.id)
                .is_some_and(|f| f.line_a > 1e-6 || f.residual_ac_a > 1e-9)
                || g.heat().is_some_and(|h| h > 0.002)
        })
    }
}

/// A defect that stands for a tripped device.
pub(super) fn trip_defect(tag: &str) -> Defect {
    Defect::Tripped {
        device: tag.to_owned(),
    }
}

/// `4 min 12 s`, `7.2 s`, `0.04 s`.
pub(super) fn seconds(s: f64) -> String {
    if s >= 3600.0 {
        format!(
            "{:.0} h {:.0} min",
            (s / 3600.0).floor(),
            (s % 3600.0) / 60.0
        )
    } else if s >= 60.0 {
        format!("{:.0} min {:.0} s", (s / 60.0).floor(), s % 60.0)
    } else if s >= 1.0 {
        format!("{s:.1} s")
    } else {
        format!("{:.0} ms", s * 1000.0)
    }
}

/// What a guard is rated, in the words printed on it.
pub(super) fn rating_text(g: &Guard) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(r) = g.relay() {
        parts.push(format!(
            "{:.1} A, class {}",
            r.setting_a(),
            r.class().label()
        ));
    } else if let Some(a) = g.rated_a {
        parts.push(format!("{a:.0} A"));
    }
    if let Some(rcd) = &g.rcd {
        parts.push(format!(
            "{:.0} mA type {}{}",
            rcd.idn_a * 1000.0,
            rcd.kind.label(),
            if rcd.selective { " S" } else { "" }
        ));
    }
    parts.join(", ")
}

pub(super) fn trip_text(t: &Trip) -> String {
    let what = match t.cause {
        novo_checks::protection::live::Cause::Residual
        | novo_checks::protection::live::Cause::Test => {
            format!("{:.0} mA residual", t.current_a * 1000.0)
        }
        _ => format!("{:.1} A", t.current_a),
    };
    format!("{} at {} ({what})", t.cause.label(), seconds(t.at_s))
}

#[derive(Debug)]
enum Action {
    Close,
    Reset(DeviceId),
    Test(DeviceId, bool),
    Cool,
    Speed(usize),
    Band(usize),
}

impl NovoApp {
    /// Simulate > Protective devices: the live view on, the card open or closed.
    pub(super) fn toggle_protection_panel(&mut self) {
        if !self.wb.live.on {
            self.toggle_live();
        }
        self.wb.live.protect.open ^= true;
    }

    /// Runs the protective devices for this frame and draws the card over the live view.
    pub(super) fn protect_card(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if !self.wb.live.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let frame = self.wb.sim_windows.process.take_frame();
        let dt = frame.unwrap_or_else(|| f64::from(ctx.input(|i| i.stable_dt)).min(MAX_STEP));
        let notices = match self.wb.live.solved_parts() {
            Some((netlist, poles)) => {
                let analysis = self.wb.sim.analysis(project, &netlist, &poles).clone();
                self.wb.live.protect_tick(project, &analysis, dt)
            }
            None => Vec::new(),
        };
        if self.wb.live.protect.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let mut actions = Vec::new();
        let mut rects: Vec<(&'static str, egui::Rect, &'static str, bool)> = Vec::new();
        let mut card_rect = None;
        if self.wb.live.protect.open {
            let offset = if self.wb.live.ctl.open { 360.0 } else { 10.0 };
            let protect = &self.wb.live.protect;
            card_rect = super::panel::Panel::new(
                "protect_card",
                "Protective devices",
                canvas,
                super::panel::Side::Right,
                330.0,
            )
            .top(offset)
            .fixed_open()
            .fit()
            .dockable()
            .scrolls()
            .show(ctx, |ui| {
                draw_card(ui, protect, &mut actions, &mut rects);
            })
            .map(|c| c.response.rect);
        }
        if let Some(rect) = card_rect {
            self.anchor("live.protection", rect, "Protective devices card");
        }
        for (id, rect, label, clicked) in rects {
            self.anchor_clicked(id, rect, label, clicked);
        }
        for action in actions {
            let live = &mut self.wb.live;
            match action {
                Action::Close => live.protect.open = false,
                Action::Reset(id) => {
                    if let Some(doc) = self.backend.document() {
                        live.protect_reset(doc.project(), id);
                    }
                }
                Action::Test(id, down) => {
                    live.protect.bench.press_test(id, down);
                }
                Action::Cool => {
                    live.protect.bench.cool_down();
                    live.protect.refused = None;
                }
                Action::Speed(i) => live.protect.speed = i,
                Action::Band(i) => live.protect.band = i,
            }
        }
        for text in notices {
            self.message(Level::Warning, &text);
        }
    }
}

fn draw_card(
    ui: &mut egui::Ui,
    p: &ProtectLive,
    actions: &mut Vec<Action>,
    rects: &mut Vec<(&'static str, egui::Rect, &'static str, bool)>,
) {
    ui.horizontal(|ui| {
        if ui.small_button("✕ Close").clicked() {
            actions.push(Action::Close);
        }
    });
    // Its own line: beside Close it ran off a narrow pane.
    ui.weak("Rehearsal of how the drawn devices act");
    ui.horizontal(|ui| {
        ui.label("Time");
        for (i, f) in SPEEDS.iter().enumerate() {
            let r = ui.selectable_label(p.speed == i, format!("x{f:.0}"));
            if i == 0 {
                rects.push((
                    "live.protection.speed",
                    r.rect,
                    "Protection time speed",
                    r.clicked(),
                ));
            }
            if r.clicked() {
                actions.push(Action::Speed(i));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Tolerance");
        for (i, (name, _)) in BANDS.iter().enumerate() {
            if ui.selectable_label(p.band == i, *name).clicked() {
                actions.push(Action::Band(i));
            }
        }
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "A device trips anywhere inside its tolerance band: the fast edge asks whether \
                 anything trips that must not, the slow edge whether the cable is still protected.",
            )
            .weak()
            .small(),
        )
        .wrap(),
    );
    ui.separator();
    if p.bench.guards.is_empty() {
        ui.weak("This drawing has no breaker, fuse, overload relay or residual current device with a rating.");
    }
    for g in &p.bench.guards {
        guard_row(ui, p, g, actions, rects);
    }
    ui.separator();
    ui.horizontal(|ui| {
        let r = ui.button("Let everything cool down");
        rects.push((
            "live.protection.cool",
            r.rect,
            "Let everything cool down button",
            r.clicked(),
        ));
        if r.clicked() {
            actions.push(Action::Cool);
        }
        ui.weak(format!("run {}", seconds(p.bench.clock_s)));
    });
    if let Some(why) = &p.refused {
        ui.colored_label(ui.visuals().warn_fg_color, why);
    }
    if !p.log.is_empty() {
        ui.label(egui::RichText::new("Trips").strong());
        for line in &p.log {
            ui.add(egui::Label::new(line).wrap());
        }
    }
    if !p.bench.not_modelled.is_empty() {
        let list: Vec<String> = p
            .bench
            .not_modelled
            .iter()
            .map(|(t, why)| format!("{t} ({why})"))
            .collect();
        ui.add(egui::Label::new(format!("Not modelled: {}", list.join(", "))).wrap());
    }
    ui.collapsing("What this rests on", |ui| {
        let lines = [
            "Breaker bands: IEC 60898-1 Table 7 (1.13, 1.45 and 2.55 times In, the magnetic ranges).",
            "Overload relay: first-order bimetal calibrated to the class time at 7.2 times the setting; cooling 2.5 times slower than heating and reset below 75 % heat are estimates; the 1.05 to 1.5 times band of IEC 60947-4-1 is not checked (norm not held).",
            "Residual current device: trips between 50 % and 100 % of its rated current; break times 0.3 s, 0.15 s and 0.04 s at 1, 2 and 5 times (selective type 0.5, 0.2, 0.15 s, at least 0.13 s) are typical data-sheet values, estimates (IEC 61008-1 and 61009-1 not held). Direct residual current is seen by type B only.",
            "Earth leak: voltage over the leak resistance plus the earth loop. 30 mA as additional protection: NEN 1010 415.1.",
        ];
        for l in lines {
            ui.add(egui::Label::new(egui::RichText::new(l).small()).wrap());
        }
        ui.add(egui::Label::new(egui::RichText::new(&p.loop_note).small()).wrap());
        for g in &p.bench.guards {
            for a in &g.assumed {
                ui.add(
                    egui::Label::new(egui::RichText::new(format!("{}: {a}", g.tag)).small()).wrap(),
                );
            }
        }
    });
}

fn guard_row(
    ui: &mut egui::Ui,
    p: &ProtectLive,
    g: &Guard,
    actions: &mut Vec<Action>,
    rects: &mut Vec<(&'static str, egui::Rect, &'static str, bool)>,
) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&g.tag).strong());
            ui.weak(g.kind.label());
            ui.weak(rating_text(g));
        });
        let flow = p.flows.get(&g.id).copied().unwrap_or_default();
        let mut line = format!("{:.2} A through it", flow.line_a.abs());
        if g.rcd.is_some() {
            let (seen, idn) = g.residual_a().unwrap_or((0.0, 0.03));
            line.push_str(&format!(
                ", residual {:.1} mA (trips from {:.0} to {:.0} mA)",
                seen * 1000.0,
                idn * 500.0,
                idn * 1000.0
            ));
        }
        ui.add(egui::Label::new(line).wrap());
        if let Some(h) = g.heat() {
            ui.add(
                egui::ProgressBar::new(h.min(1.0) as f32)
                    .desired_height(10.0)
                    .text(format!("heat {:.0} %", h * 100.0)),
            );
        }
        // The buttons sit above the status line so they stay put when the device trips and the
        // status text changes length (a hold on Test must not slide under Reset).
        let has_test = g.rcd.is_some() && g.kind != GuardKind::OverloadRelay;
        if has_test || g.tripped.is_some() {
            ui.horizontal(|ui| {
                if has_test {
                    let r = ui.button("Test (hold)");
                    rects.push((
                        "live.protection.test",
                        r.rect,
                        "Test (hold) button",
                        r.clicked(),
                    ));
                    let down = r.is_pointer_button_down_on();
                    if down != g.test_down {
                        actions.push(Action::Test(g.id, down));
                    }
                }
                if g.tripped.is_some() {
                    let r = ui.button("Reset");
                    rects.push(("live.protection.reset", r.rect, "Reset button", r.clicked()));
                    if r.clicked() {
                        actions.push(Action::Reset(g.id));
                    }
                }
            });
        }
        match &g.tripped {
            Some(t) => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("Tripped: {}", trip_text(t)))
                            .color(ui.visuals().error_fg_color),
                    )
                    .wrap(),
                );
            }
            None => {
                ui.weak("Closed");
            }
        }
    });
}
