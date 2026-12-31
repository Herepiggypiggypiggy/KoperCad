//! The Measure tool of the Live view and the log pane of a lesson.
//!
//! Where the user finds it: Live view (Simulate > Live potentials, key Shift+L), the **Measure**
//! button beside **Why?** on the Live card. The Measure card opens with three readings: voltage,
//! resistance (with the continuity beep) and current (a clamp). Click a pin for the red probe and
//! another for the black one; the card shows what a meter would read, worked out from the same
//! solution the Live view draws (`novo_sim::measure`). Operate a push button or inject a defect and
//! the reading follows.
//!
//! A lesson reads the readings the learner took (`measured` checks, `measure` solve ops) and can hand
//! the learner a log (`[[log]]`, `show_log`) shown in the log pane (`log_pane`).

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{Endpoint, PinRef, Project, SymbolId};
use novo_learn::check::Taken;
use novo_sim::measure::{Quantity, Reading, take};
use novo_sim::{Faults, PoleState};

use super::NovoApp;

mod card;
mod log_pane;

/// How many readings the card remembers.
const KEEP: usize = 64;

/// The radius of a lead on its pin, in points.
pub(super) const LEAD: f32 = 7.0;

/// A probe lead on a pin.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Probe {
    pub(super) at: Endpoint,
    /// `tag:pin` as the Inspector shows it.
    pub(super) name: String,
}

/// What a reading was worked out for; the reading is taken again only when this changes.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    revision: u64,
    poles: PoleState,
    manual: PoleState,
    forced: BTreeSet<SymbolId>,
    defects: u64,
    quantity: Quantity,
    probes: [Option<Endpoint>; 2],
}

/// For how many frames after a lead is placed the card is kept in view: the Inspector docks a
/// frame or two after a click on a pin and would roll it up again.
pub(super) const OPEN_FRAMES: u8 = 6;

/// Everything the Live view keeps about measuring.
#[derive(Default)]
pub(crate) struct MeasureLive {
    /// The Measure card is open and a click on a pin places a probe.
    pub(super) on: bool,
    pub(super) quantity: Quantity,
    pub(super) probes: [Option<Probe>; 2],
    /// The reading now, when the probes it needs are placed.
    pub(super) reading: Option<Reading>,
    /// What a phase rotation meter shows at a turning three-phase motor under a lead.
    pub(super) rotation: Option<String>,
    /// The warning when a resistance lead stands on a live point.
    pub(super) live_warning: Option<String>,
    /// Readings taken since the lesson step opened, oldest first.
    taken: Vec<(Taken, String)>,
    /// The display shows the proving unit, not a pair of leads on the circuit.
    proving: bool,
    /// How many of `taken`, from the start, the person has had in front of them: a lesson
    /// counts only those, so a folded card does not tick a step (B7-625).
    seen: usize,
    key: Option<Key>,
    /// The card was just switched on: open it and fold the rest of its stack once it is docked.
    pub(super) open_pending: u8,
}

/// What a solved Live view gives the meter.
pub(super) struct Bench<'a> {
    /// The drawing with injected defects in it (a cut wire), for symbols and nets.
    pub(super) project: &'a Project,
    pub(super) revision: u64,
    pub(super) netlist: &'a novo_core::Netlist,
    pub(super) settled: &'a novo_sim::Settled,
    /// The poles set by hand (a held push button): what the isolated plant keeps.
    pub(super) manual: &'a PoleState,
    pub(super) faults: &'a Faults,
    pub(super) forced: &'a BTreeSet<SymbolId>,
    pub(super) defects: u64,
    /// The incoming supply is off.
    pub(super) supply_off: bool,
}

/// What a voltage proving unit puts out, volts.
pub(super) const PROVING_VOLTS: f64 = 230.0;

impl MeasureLive {
    /// How many probes the reading needs.
    pub(super) fn needs(&self) -> usize {
        if self.quantity.needs_two_pins() { 2 } else { 1 }
    }

    pub(super) fn ready(&self) -> bool {
        self.probes.iter().take(self.needs()).all(Option::is_some)
    }

    /// Back to nothing placed, and no history.
    pub(super) fn reset(&mut self) {
        self.on = false;
        self.probes = [None, None];
        self.reading = None;
        self.taken.clear();
        self.proving = false;
        self.seen = 0;
        self.key = None;
        self.open_pending = 0;
    }

    /// No reading while the leads are not both on the circuit.
    pub(super) fn idle(&mut self) {
        if !self.proving {
            self.reading = None;
        }
        self.rotation = None;
        self.live_warning = None;
    }

    pub(super) fn clear_probes(&mut self) {
        self.probes = [None, None];
        self.reading = None;
        self.proving = false;
        self.key = None;
    }

    pub(super) fn clear_taken(&mut self) {
        self.taken.clear();
        self.seen = 0;
    }

    pub(super) fn set_quantity(&mut self, quantity: Quantity) {
        if self.quantity != quantity {
            self.quantity = quantity;
            self.proving = false;
            // A clamp has one lead: keep the red one, drop the black.
            if !quantity.needs_two_pins() {
                self.probes[1] = None;
            }
            self.key = None;
        }
    }

    /// The leads that stand on a pin of `page`: which one (0 is red) and where, in mm.
    pub(super) fn leads(
        &self,
        project: &Project,
        page: novo_core::PageId,
    ) -> Vec<(usize, egui::Vec2)> {
        let place = |probe: &Probe| {
            let Endpoint::Pin { symbol, pin } = probe.at else {
                return None;
            };
            let symbol = project.symbol(symbol).filter(|s| s.page == page)?;
            let at = symbol.pin_position(pin)?;
            Some(egui::vec2(at.x as f32, at.y as f32))
        };
        self.probes
            .iter()
            .enumerate()
            .filter_map(|(i, probe)| Some((i, place(probe.as_ref()?)?)))
            .collect()
    }

    /// A click on a pin: the red probe first, then the black; a third click starts again.
    pub(super) fn pick(&mut self, project: &Project, at: Endpoint) {
        let Some(name) = endpoint_name(project, at) else {
            return;
        };
        let probe = Probe { at, name };
        if self.ready() {
            self.probes = [None, None];
        }
        let slot = usize::from(self.probes[0].is_some());
        self.probes[slot] = Some(probe);
        self.proving = false;
        self.key = None;
        // The reading is what the pin was clicked for: unfold a card that was rolled up.
        self.open_pending = OPEN_FRAMES;
    }

    /// Places the probes on the pins a lesson names and selects the reading.
    pub(super) fn place_named(
        &mut self,
        project: &Project,
        quantity: Quantity,
        names: &[String],
    ) -> Result<(), String> {
        let mut found = Vec::new();
        for text in names {
            let pin = novo_learn::check::pins_named(project, text)
                .into_iter()
                .next()
                .ok_or_else(|| format!("no pin `{text}` to put a probe on"))?;
            found.push(Endpoint::pin(pin.symbol, pin.pin));
        }
        self.quantity = quantity;
        self.probes = [None, None];
        self.proving = false;
        for (i, at) in found.into_iter().enumerate().take(2) {
            let name = endpoint_name(project, at).unwrap_or_default();
            self.probes[i] = Some(Probe { at, name });
        }
        self.on = true;
        self.key = None;
        // "Do it for me" asks for the reading as a click does.
        self.open_pending = OPEN_FRAMES;
        Ok(())
    }

    /// The readings taken, for a lesson's `measured` checks.
    pub(super) fn taken_facts(&self) -> Vec<Taken> {
        self.taken.iter().map(|(t, _)| t.clone()).collect()
    }

    /// The readings the card has shown, for a lesson's `measured` checks.
    pub(super) fn seen_facts(&self) -> Vec<Taken> {
        self.taken
            .iter()
            .take(self.seen)
            .map(|(t, _)| t.clone())
            .collect()
    }

    /// The card shows its readings now.
    pub(super) fn mark_seen(&mut self) {
        self.seen = self.taken.len();
    }

    /// The history lines for the card, newest first.
    pub(super) fn history(&self) -> impl Iterator<Item = &str> {
        self.taken.iter().rev().map(|(_, line)| line.as_str())
    }

    /// Works out the reading again when something it depends on changed, and records it.
    pub(super) fn refresh(&mut self, bench: &Bench<'_>) {
        // One lead on a motor is enough for the rotation, whatever the chosen quantity needs.
        self.rotation = self
            .probes
            .iter()
            .flatten()
            .find_map(|p| rotation_at(bench, p.at));
        self.live_warning = match self.quantity {
            Quantity::Resistance => live_warning(bench, &self.probes),
            _ => None,
        };
        if !self.ready() {
            self.reading = None;
            return;
        }
        let key = Key {
            revision: bench.revision,
            poles: bench.settled.poles.clone(),
            manual: bench.manual.clone(),
            forced: bench.forced.clone(),
            defects: bench.defects,
            quantity: self.quantity,
            probes: [
                self.probes[0].as_ref().map(|p| p.at),
                self.probes[1].as_ref().map(|p| p.at),
            ],
        };
        if self.key.as_ref() == Some(&key) && self.reading.is_some() {
            return;
        }
        let Some(a) = self.probes[0].clone() else {
            return;
        };
        let b = self.probes[1].clone().filter(|_| self.needs() == 2);
        let reading = take(
            bench.project,
            bench.netlist,
            bench.settled,
            bench.manual,
            bench.faults,
            bench.forced,
            self.quantity,
            a.at,
            b.as_ref().map(|p| p.at),
        );
        self.key = Some(key);
        let taken = Taken {
            kind: self.quantity.word().to_owned(),
            a: a.name.clone(),
            b: b.as_ref().map(|p| p.name.clone()),
            value: reading.value,
            open: reading.open,
            isolated: bench.supply_off,
        };
        let same = self.taken.last().is_some_and(|(t, _)| {
            t.kind == taken.kind
                && t.a == taken.a
                && t.b == taken.b
                && t.isolated == taken.isolated
                && {
                    // The same display: do not log a flicker.
                    self.reading
                        .as_ref()
                        .is_some_and(|r| r.text == reading.text)
                }
        });
        if !same {
            let line = match &b {
                Some(b) => format!("{}  {} to {}", reading.text, a.name, b.name),
                None => format!("{}  at {}", reading.text, a.name),
            };
            self.keep(taken, line);
        }
        self.reading = Some(reading);
    }

    /// Tests the meter on the proving unit: a known source, so that a later `0 V` can be
    /// trusted. The unit is a voltage source, so the meter goes to voltage and shows it. It is
    /// logged with the readings.
    pub(super) fn prove(&mut self, supply_off: bool) {
        self.set_quantity(Quantity::Voltage);
        self.clear_probes();
        self.proving = true;
        self.reading = Some(Reading {
            quantity: Quantity::Voltage,
            value: PROVING_VOLTS,
            text: format!("{PROVING_VOLTS:.0} V AC"),
            open: false,
            beep: false,
            note: "On the proving unit, not on the circuit.".to_owned(),
        });
        let taken = Taken {
            kind: "proving".to_owned(),
            a: String::new(),
            b: None,
            value: PROVING_VOLTS,
            open: false,
            isolated: supply_off,
        };
        self.keep(taken, format!("{PROVING_VOLTS:.1} V  on the proving unit"));
    }

    /// The supply came back: a place proved dead before is no longer proved.
    pub(super) fn mark_supply_on(&mut self) {
        let taken = Taken {
            kind: "supply_on".to_owned(),
            a: String::new(),
            b: None,
            value: 0.0,
            open: false,
            isolated: false,
        };
        self.keep(taken, "Supply switched on".to_owned());
    }

    fn keep(&mut self, taken: Taken, line: String) {
        self.taken.push((taken, line));
        if self.taken.len() > KEEP {
            self.taken.remove(0);
            self.seen = self.seen.saturating_sub(1);
        }
    }
}

/// What to say when an ohms lead stands on a live point: a meter must never be used there.
fn live_warning(bench: &Bench<'_>, probes: &[Option<Probe>; 2]) -> Option<String> {
    let live: Vec<&str> = probes
        .iter()
        .flatten()
        .filter(
            |probe| match bench.settled.solution.of(bench.netlist, probe.at) {
                novo_sim::Live::Dead => false,
                novo_sim::Live::Shorted(_) => true,
                novo_sim::Live::Carries(p) => bench.project.potential(*p).is_some_and(|p| {
                    matches!(
                        p.kind,
                        novo_core::PotentialKind::Line | novo_core::PotentialKind::DcPositive
                    )
                }),
            },
        )
        .map(|probe| probe.name.as_str())
        .collect();
    if live.is_empty() {
        return None;
    }
    let verb = if live.len() == 1 { "is" } else { "are" };
    Some(format!(
        "Danger: {} {verb} live. Never measure resistance on a live circuit: isolate the supply \
         and prove it dead first.",
        live.join(" and ")
    ))
}

/// The turning direction a phase rotation meter reads at the three-phase motor this pin is on.
fn rotation_at(bench: &Bench<'_>, at: Endpoint) -> Option<String> {
    let symbol = bench.project.symbol(at.as_pin()?.symbol)?;
    let kind = symbol.symbol.0.rsplit('/').next().unwrap_or("");
    if !kind.starts_with("motor_3ph") {
        return None;
    }
    let states = novo_sim::device_states(bench.project, bench.netlist, bench.settled);
    let way = match states.motors.get(&symbol.id)? {
        novo_sim::MotorRun::Running {
            direction: novo_sim::Direction::Forward,
            ..
        } => "clockwise (forward)",
        novo_sim::MotorRun::Running { .. } => "anticlockwise (reverse)",
        _ => return None,
    };
    let tag = bench.project.device(symbol.device()?)?.tag.to_string();
    Some(format!("Phase rotation at {tag}: {way}"))
}

/// `tag:pin` of an endpoint.
fn endpoint_name(project: &Project, at: Endpoint) -> Option<String> {
    let Endpoint::Pin { symbol, pin } = at else {
        return None;
    };
    project.pin_designation(PinRef::new(symbol, pin))
}

impl NovoApp {
    /// A click on a pin of the page in Live with the Measure tool on: the probe goes there.
    /// The probes are drawn on their pins (red first, black second).
    pub(super) fn live_measure_pick(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        to_screen: &dyn Fn(egui::Vec2) -> egui::Pos2,
        page: novo_core::PageId,
        badge_points: &[egui::Pos2],
    ) {
        if !self.wb.live.on || !self.wb.live.measure.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let mut picked = false;
        let pin_at = |symbol: &novo_core::SymbolInstance, pin: usize| {
            symbol
                .pin_position(pin as u16)
                .map(|p| to_screen(egui::vec2(p.x as f32, p.y as f32)))
        };
        if ctx.input(|i| i.pointer.primary_clicked())
            && let Some(pointer) = ctx.pointer_interact_pos()
            && canvas.contains(pointer)
            && ctx
                .layer_id_at(pointer)
                .is_none_or(|l| l.order == egui::Order::Background)
            && !badge_points.iter().any(|b| b.distance(pointer) <= 9.0)
        {
            let nearest = project
                .symbols()
                .filter(|s| s.page == page)
                .flat_map(|s| {
                    (0..s.pins.len()).filter_map(move |p| pin_at(s, p).map(|at| (s.id, p, at)))
                })
                .map(|(id, p, at)| (id, p, at.distance(pointer)))
                .filter(|(_, _, d)| *d <= 12.0)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((symbol, pin, _)) = nearest {
                self.wb
                    .live
                    .measure
                    .pick(project, Endpoint::pin(symbol, pin as u16));
                picked = true;
            }
        }
        // The probes on their pins.
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("measure_probes"),
        ));
        for (i, at) in self.wb.live.measure.leads(project, page) {
            let at = to_screen(at);
            let (fill, label) = if i == 0 {
                (novo_theme::data::PROBE_RED, "A")
            } else {
                (novo_theme::data::PROBE_BLACK, "B")
            };
            painter.circle(
                at,
                LEAD,
                fill,
                egui::Stroke::new(1.5, novo_theme::data::OVERLAY_WHITE),
            );
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(9.0),
                novo_theme::data::OVERLAY_WHITE,
            );
        }
        if picked {
            // The same click started a wire in the editor; the meter lead is all it was meant for.
            // Only cancelling the step left the wire tool in hand after a reading.
            if let Some(view) = self.canvas.schematic() {
                view.editor.leave_tool();
            }
            self.learn_event(novo_learn::Event::Clicked("live.measure.probe".to_owned()));
        }
    }

    /// `solve` op `measure`: places the probes and takes the reading, as the learner does.
    pub(in crate::app) fn solve_measure(
        &mut self,
        args: &novo_learn::lesson::MeasureArgs,
    ) -> Result<(), String> {
        if let Some(why) = args.problem() {
            return Err(why);
        }
        let quantity = Quantity::parse(&args.kind).ok_or("no such measurement")?;
        let names: Vec<String> = if quantity == Quantity::Current {
            args.at.iter().cloned().collect()
        } else {
            args.between.clone()
        };
        if !self.wb.live.on {
            self.toggle_live();
        }
        let project = self.solve_doc()?.project().clone();
        self.wb
            .live
            .measure
            .place_named(&project, quantity, &names)?;
        // The reading is worked out in the card's frame.
        self.wb.live.measure_update(&project);
        Ok(())
    }

    /// `solve` op `mark_log_row`: a click on a row of the open log.
    pub(in crate::app) fn solve_mark_log_row(
        &mut self,
        args: &novo_learn::lesson::MarkLogRowArgs,
    ) -> Result<(), String> {
        let run = self.learn.run.as_ref().ok_or("no lesson is open")?;
        let log = run
            .lesson()
            .logs
            .iter()
            .find(|l| l.id == args.log)
            .ok_or_else(|| format!("no log `{}`", args.log))?;
        if !log
            .rows
            .iter()
            .enumerate()
            .any(|(n, r)| r.key(n) == args.row)
        {
            return Err(format!("log `{}` has no row `{}`", args.log, args.row));
        }
        if self.learn.log_open.as_deref() != Some(args.log.as_str()) {
            return Err(format!("log `{}` is not open", args.log));
        }
        self.learn
            .log_marked
            .insert(format!("{}/{}", args.log, args.row));
        self.learn.log_row = Some(format!("{}/{}", args.log, args.row));
        Ok(())
    }
}

#[cfg(test)]
mod seen_tests {
    use super::*;

    #[test]
    fn a_reading_the_card_has_not_shown_is_not_a_lesson_fact() {
        let mut m = MeasureLive::default();
        let taken = Taken {
            kind: "voltage".into(),
            a: "-F1:1".into(),
            b: Some("-F1:5".into()),
            value: 400.0,
            open: false,
            isolated: false,
        };
        m.taken.push((taken, "400 V".into()));
        assert_eq!(m.taken_facts().len(), 1);
        assert!(m.seen_facts().is_empty(), "the card is folded");
        m.mark_seen();
        assert_eq!(m.seen_facts().len(), 1);
    }
}

#[cfg(test)]
mod card_tests {
    use crate::app::gate1_tests::Drive;
    use crate::app::panel_dock::{is_folded, set_folded};

    /// The starter example with the live view and the meter open.
    fn metering() -> (tempfile::TempDir, Drive) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::app::Action::OpenStarterExample);
        d.frame();
        d.app.toggle_live();
        d.app.wb.live.measure.on = true;
        settle(&mut d);
        (dir, d)
    }

    fn settle(d: &mut Drive) {
        for _ in 0..12 {
            d.frame_with(Vec::new());
        }
    }

    fn measure(d: &mut Drive) {
        let args = novo_learn::lesson::MeasureArgs {
            kind: "voltage".into(),
            between: vec!["-F1:1".into(), "-F1:3".into()],
            at: None,
        };
        d.app.solve_measure(&args).expect("a reading");
    }

    #[test]
    fn a_folded_card_opens_for_a_reading_and_only_then_counts_it() {
        let (_dir, mut d) = metering();
        let ctx = d.ctx.clone();
        set_folded(&ctx, "measure_card", true);
        settle(&mut d);
        measure(&mut d);
        assert!(
            d.app.wb.live.measure.seen_facts().is_empty(),
            "not yet shown"
        );
        settle(&mut d);
        assert!(!is_folded(&ctx, "measure_card"));
        assert_eq!(d.app.wb.live.measure.seen_facts().len(), 1);
    }

    #[test]
    fn an_open_card_leaves_the_other_panes_as_they_are() {
        let (_dir, mut d) = metering();
        let ctx = d.ctx.clone();
        assert!(!is_folded(&ctx, "live_card"));
        measure(&mut d);
        settle(&mut d);
        assert!(!is_folded(&ctx, "live_card"));
        assert_eq!(d.app.wb.live.measure.seen_facts().len(), 1);
    }
}
