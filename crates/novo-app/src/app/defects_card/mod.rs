//! The Defects card of the live view (lane F1, design `docs/design/fault-injection.md`).
//!
//! Where the user finds it: Simulate > Defects and walk-throughs (command `sim.defects`). The card breaks the drawn circuit on purpose:
//! a contact welds, a coil opens, a conductor breaks, a phase is lost, a pin touches earth. The
//! live view then solves the circuit with the defect in it, and the card lists how the plant now
//! differs from a healthy one under the same operator inputs. Walk-throughs are scripted
//! scenarios (operator inputs, defects, expected outcomes) that can be recorded from the live
//! view, saved in the project and replayed with a report. It rehearses wiring and logic; it is
//! not a safety function and not a compliance result, and the card says so.

use std::collections::BTreeSet;
use std::sync::Arc;

use eframe::egui;
use novo_core::{DeviceId, Netlist, Project, SymbolId, Value};
use novo_sim::inject::{
    Defect, DefectKind, DefectSet, Prepared, Target, devices_for, pins_of, potential_names,
    wire_numbers,
};
use novo_sim::walkthrough::{
    Action, Recorder, Report, Verdict, Walkthrough, differences_of, run_with_machinery,
};
use novo_sim::{Clock, PoleState, Settled, rest_state, settle_timed};

use super::flags::rows::{problem_row, triangle_slot};
use super::{Level, NovoApp};

mod intermittent;

/// The project property that holds the saved walk-throughs.
const CAVEAT: &str = "Not a safety function and not a compliance result: it shows what the \
                      drawn circuit does when one thing breaks, not how likely that is.";
pub(super) const PROPERTY: &str = "walkthroughs.project";

/// Everything the live view keeps about defects and walk-throughs.
#[derive(Default)]
pub(crate) struct DefectsLive {
    pub(super) open: bool,
    set: DefectSet,
    /// The defects that come and go.
    loose: intermittent::Intermittent,
    /// Counts every change of the defect set, so the live solution knows to solve again.
    generation: u64,
    prepared: Option<(u64, u64, Prepared)>,
    /// The healthy plant under the same inputs: where the faulted one is compared to.
    shadow_clock: Clock,
    shadow_held: BTreeSet<SymbolId>,
    differences: Vec<String>,
    /// Defects a fault-finding lesson planted: the card, the status strip and the list of
    /// differences do not name them until they are repaired.
    masked: Vec<Defect>,
    /// What the last repaired masked defect was, shown once it is gone.
    revealed: Vec<String>,
    /// The devices whose hidden faults were repaired, so that "n of m left" counts devices.
    repaired_devices: BTreeSet<String>,
    /// The device a learner names as the fault of a hidden defect, and the last wrong guess.
    guess: String,
    missed: Option<String>,
    /// Repaired since the lesson last looked, so it can let go of just their circuits.
    repaired: Vec<Defect>,
    /// The fault exercise opened from a file, while it is being solved.
    exercise: Option<exercise::Running>,
    /// Add form.
    kind: usize,
    target: String,
    second: String,
    /// Saved walk-throughs and what was last read from the project.
    walk: Vec<Walkthrough>,
    synced: Option<String>,
    dirty: bool,
    damaged: Option<String>,
    /// Why the walk-throughs could not be kept in the project; the card shows a triangle.
    save_failed: Option<String>,
    report: Option<Report>,
    /// The reports of the last "Run all", in list order.
    all_reports: Vec<Report>,
    /// Run was just pressed: the card scrolls to the report once.
    show_report: bool,
    rec: Option<Rec>,
    /// Frame time in seconds, for the recorder.
    now: f64,
    /// The room kept for the plant's defects and differences while the card is open, so the
    /// parts below them keep their place on Inject and Repair (R2B51-4).
    plant_height: f32,
    /// Where the Walk-throughs part was drawn.
    pub(super) walk_top: f32,
    recordings: u32,
    /// Names of the walk-throughs run since this card was made: a lesson step ticks when every
    /// kept one has been run.
    ran: std::collections::BTreeSet<String>,
}

/// A recording in progress.
struct Rec {
    recorder: Recorder,
    started: Option<f64>,
    last_poles: Option<PoleState>,
    /// A fault that comes and goes was injected: the walk-through has no step for that.
    loose: bool,
}

impl DefectsLive {
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// How many defects are injected, and the label of the first.
    pub(super) fn summary(&self) -> Option<(usize, String)> {
        let all = self.set.defects();
        all.first().map(|d| (all.len(), self.shown_label(d)))
    }

    /// [`Self::summary`] of what somebody injected: `own`, the states the plant's protective
    /// devices tripped into by themselves, are not counted.
    pub(super) fn summary_without(&self, own: &[Defect]) -> Option<(usize, String)> {
        let mut rest = self.set.defects().iter().filter(|d| !own.contains(d));
        let first = rest.next()?;
        Some((1 + rest.count(), self.shown_label(first)))
    }

    /// A defect's label, or a stand-in while a lesson keeps it hidden.
    fn shown_label(&self, d: &Defect) -> String {
        if self.is_masked(d) {
            "hidden fault".to_owned()
        } else {
            d.label()
        }
    }

    /// The devices with a hidden contact that does not close.
    pub(in crate::app) fn hidden_open_contacts(&self) -> Vec<&str> {
        self.set
            .defects()
            .iter()
            .filter(|d| self.is_masked(d))
            .filter_map(|d| match d {
                Defect::ContactStuckOpen { device, .. } => Some(device.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The devices of hidden defects that hold a contact where its coil would not put it.
    pub(in crate::app) fn hidden_contacts(&self) -> Vec<&str> {
        self.set
            .defects()
            .iter()
            .filter(|d| self.is_masked(d))
            .filter_map(|d| match d {
                Defect::ContactStuckOpen { device, .. } | Defect::ContactWelded { device, .. } => {
                    Some(device.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn is_masked(&self, d: &Defect) -> bool {
        self.masked.contains(d)
    }

    /// The hidden defects that sit on the device named by `text`: replacing it clears them all.
    fn hidden_all(&self, project: &Project, text: &str) -> Vec<Defect> {
        let id = novo_sim::inject::device_by_text(project, text).ok();
        let named = |x: &Defect| {
            as_spec(x).is_some_and(|f| {
                f.names()
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(text.trim()))
            })
        };
        self.set
            .defects()
            .iter()
            .filter(|x| {
                self.is_masked(x)
                    && (named(x)
                        || (id.is_some()
                            && x.sits_on_device()
                                .and_then(|t| novo_sim::inject::device_by_text(project, t).ok())
                                == id))
            })
            .cloned()
            .collect()
    }

    /// Faulty devices still hidden, and how many there were: three welded poles of one
    /// contactor are one thing to find and replace.
    fn hidden_counts(&self) -> (usize, usize) {
        let left: BTreeSet<String> = self.masked.iter().map(device_key).collect();
        let all = left.union(&self.repaired_devices).count();
        (left.len(), all)
    }

    /// The pins the person broke a conductor at, for the mark on the drawing. A lesson's
    /// hidden fault is left out: the mark would give it away.
    pub(in crate::app) fn visible_breaks(&self) -> Vec<&str> {
        self.set
            .defects()
            .iter()
            .filter(|d| !self.is_masked(d))
            .filter_map(|d| match d {
                Defect::ConductorOpen { at } => Some(at.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Whether a lesson keeps any present defect hidden. Nothing outside the Defects card may
    /// then say a plant is faulted (status chip, lesson title): that is the answer.
    pub(in crate::app) fn any_masked(&self) -> bool {
        self.set.defects().iter().any(|d| self.is_masked(d))
    }

    /// The defect set resolved against this drawing, when it is current.
    pub(super) fn prepared_for(&self, project: &Project) -> Option<&Prepared> {
        if self.set.is_empty() {
            return None;
        }
        match &self.prepared {
            Some((rev, generation, p))
                if *rev == project.revision() && *generation == self.generation =>
            {
                Some(p)
            }
            _ => None,
        }
    }

    /// The wires the defects cut in this drawing, once they are resolved against it.
    pub(super) fn broken(
        &self,
        project: &Project,
    ) -> std::collections::BTreeMap<novo_core::WireId, Option<novo_core::Endpoint>> {
        self.prepared_for(project)
            .map(|p| p.broken().clone())
            .unwrap_or_default()
    }

    /// How many defects are in the plant now: what a lesson's `faults_left` check counts.
    pub(super) fn count(&self) -> usize {
        self.set.defects().len()
    }

    /// The defect set resolved against this drawing (made when it is not yet), `None` when
    /// nothing is injected. For a PLC program that is scanning: it needs the faulted drawing
    /// and the faults, not a settled circuit.
    pub(super) fn prepare(&mut self, project: &Project) -> Option<&Prepared> {
        if self.set.is_empty() {
            return None;
        }
        let fresh = matches!(&self.prepared, Some((rev, generation, _))
            if *rev == project.revision() && *generation == self.generation);
        if !fresh {
            self.prepared = Some((
                project.revision(),
                self.generation,
                self.loose.now(&self.set).prepare(project),
            ));
        }
        self.prepared.as_ref().map(|(_, _, p)| p)
    }

    /// The names (device tags, pins, wire numbers, supplies) the injected defects sit on:
    /// what a lesson's `fault` check looks at.
    pub(super) fn fault_names(&self) -> BTreeSet<String> {
        self.set
            .defects()
            .iter()
            .filter_map(as_spec)
            .flat_map(|f| f.names())
            .collect()
    }

    /// Puts a lesson's fault into the plant (once; planting it again changes nothing).
    pub(super) fn plant(
        &mut self,
        project: &Project,
        spec: &novo_learn::lesson::FaultSpec,
    ) -> Result<(), String> {
        let defect = defect_for(project, spec)?;
        let before = self.set.defects().len();
        if !self.masked.contains(&defect) {
            self.masked.push(defect.clone());
        }
        self.set.inject(defect);
        // A bump when it was there already would only solve the circuit again for nothing.
        if self.set.defects().len() != before {
            self.bump();
        }
        Ok(())
    }

    /// Repairs every defect that sits on `name` (a tag, pin, wire number or supply), or all
    /// of them for `*`. Returns how many were repaired.
    pub(super) fn repair_named(&mut self, name: &str) -> usize {
        let hits: Vec<Defect> = self
            .set
            .defects()
            .iter()
            .filter(|d| {
                name == "*"
                    || as_spec(d)
                        .is_some_and(|f| f.names().iter().any(|n| n.eq_ignore_ascii_case(name)))
            })
            .cloned()
            .collect();
        for d in &hits {
            self.repair(d);
        }
        hits.len()
    }

    /// Whether any defect is injected.
    pub(super) fn active(&self) -> bool {
        !self.set.is_empty()
    }

    /// With nothing injected the live plant is the healthy one: the comparison plant
    /// takes over which coils are on and since when.
    pub(super) fn follow(&mut self, energized: &BTreeSet<SymbolId>, clock: &Clock) {
        if self.set.is_empty() {
            self.shadow_held = energized.clone();
            self.shadow_clock = clock.clone();
        }
    }

    /// The live plant starts from rest, so the comparison plant does too.
    pub(super) fn forget_healthy(&mut self) {
        self.shadow_held.clear();
        self.shadow_clock = Clock::new();
    }

    /// Time passes for the healthy comparison plant (timer contacts count in both).
    pub(super) fn advance(&mut self, dt: f64) {
        self.shadow_clock.advance(dt);
    }

    fn bump(&mut self) {
        self.generation += 1;
        self.prepared = None;
        // The healthy comparison plant keeps what it holds: a start button pressed
        // before the fault was injected stays sealed in there.
        self.differences.clear();
    }

    fn since_start(&self) -> f64 {
        self.rec
            .as_ref()
            .and_then(|r| r.started)
            .map_or(0.0, |t0| (self.now - t0).max(0.0))
    }

    /// Injects a defect; a recording notes it.
    pub(super) fn inject(&mut self, defect: Defect) {
        let t = self.since_start();
        if let Some(rec) = self.rec.as_mut() {
            rec.recorder.note(
                t,
                Action::Inject {
                    with: defect.clone(),
                },
            );
        }
        self.set.inject(defect);
        self.bump();
    }

    /// A protective device tripped by itself; a recording notes it as that, not as a defect
    /// the operator injected.
    pub(super) fn trip(&mut self, defect: Defect) {
        let t = self.since_start();
        if let Some(rec) = self.rec.as_mut() {
            rec.recorder.note(
                t,
                Action::Trip {
                    with: defect.clone(),
                },
            );
        }
        self.set.inject(defect);
        self.bump();
    }

    /// Whether this exact defect is in the plant.
    pub(super) fn has(&self, defect: &Defect) -> bool {
        self.set.defects().contains(defect)
    }

    /// Time passes for the defects that come and go; a change means a new solution.
    pub(super) fn tick_loose(&mut self, dt: f64) {
        if self.loose.tick(dt) {
            // Not `bump`: the healthy comparison plant and what the contactors hold go on.
            self.generation += 1;
            self.prepared = None;
        }
    }

    /// Injects a defect that comes and goes.
    pub(in crate::app) fn inject_loose(&mut self, defect: Defect) {
        self.loose.add(defect.clone());
        if let Some(rec) = self.rec.as_mut() {
            rec.loose = true;
        }
        self.inject(defect);
    }

    /// Something in the plant comes and goes, so the bench has to keep running.
    pub(super) fn flickering(&self) -> bool {
        self.loose.any()
    }

    /// Whether a trip of this device is in the plant, however its tag was written: a lesson
    /// plants `-Q1` on a device whose full tag is `=MCC+CAB-Q1`.
    pub(super) fn trips(&self, project: &novo_core::Project, device: novo_core::DeviceId) -> bool {
        self.set.defects().iter().any(|d| {
            matches!(d, Defect::Tripped { device: tag }
                if novo_sim::inject::device_by_text(project, tag).is_ok_and(|id| id == device))
        })
    }

    pub(super) fn repair(&mut self, defect: &Defect) {
        let t = self.since_start();
        if self.set.clear(defect) {
            self.repaired.push(defect.clone());
            self.loose.remove(defect);
            // The hints were about the fault just repaired, not the next one.
            if let Some(x) = self.exercise.as_mut() {
                x.shown = 0;
            }
            if self.masked.contains(defect) {
                self.revealed.push(defect.label());
                self.repaired_devices.insert(device_key(defect));
            }
            self.masked.retain(|d| d != defect);
            if let Some(rec) = self.rec.as_mut() {
                rec.recorder.note(
                    t,
                    Action::Repair {
                        with: defect.clone(),
                    },
                );
            }
            self.bump();
        }
    }

    /// The defects repaired one by one since this was last asked.
    pub(super) fn take_repaired(&mut self) -> Vec<Defect> {
        std::mem::take(&mut self.repaired)
    }

    /// What leaving the live view does: the user's own defects never linger. A lesson's hidden
    /// faults stay until the learner repairs them or the lesson ends (R2B72-5).
    pub(super) fn leave(&mut self) {
        if !self.any_masked() {
            self.repair_all();
            return;
        }
        let own: Vec<Defect> = self
            .set
            .defects()
            .iter()
            .filter(|d| !self.is_masked(d))
            .cloned()
            .collect();
        for defect in &own {
            self.repair(defect);
        }
    }

    /// Repairs everything.
    pub(super) fn repair_all(&mut self) {
        self.exercise = None;
        if !self.set.is_empty() {
            let t = self.since_start();
            if let Some(rec) = self.rec.as_mut() {
                rec.recorder.note(t, Action::RepairAll);
            }
            self.set.clear_all();
            self.repaired.clear();
            self.loose.clear();
            self.masked.clear();
            self.revealed.clear();
            self.repaired_devices.clear();
            self.bump();
        }
    }

    /// Solves the circuit with the defects in it; `None` when there are none (the caller
    /// solves the healthy plant). Also settles the healthy plant under the same inputs for the
    /// "what is different" list.
    pub(super) fn settle(
        &mut self,
        project: &Project,
        poles: &PoleState,
        forced: &BTreeSet<SymbolId>,
        held: &BTreeSet<SymbolId>,
        clock: &mut Clock,
    ) -> Option<(Arc<Netlist>, Settled)> {
        if self.set.is_empty() {
            return None;
        }
        let fresh = matches!(&self.prepared, Some((rev, generation, _))
            if *rev == project.revision() && *generation == self.generation);
        if !fresh {
            self.prepared = Some((
                project.revision(),
                self.generation,
                self.loose.now(&self.set).prepare(project),
            ));
        }
        let prepared = &self.prepared.as_ref()?.2;
        let faulted = prepared.settle(project, poles, forced, held, clock);
        let healthy_net = project.netlist();
        let healthy = settle_timed(
            project,
            &healthy_net,
            poles,
            forced,
            &self.shadow_held,
            &mut self.shadow_clock,
        );
        self.shadow_held = healthy.energized.clone();
        self.differences = differences_of(project, &healthy_net, &healthy, prepared, &faulted)
            .into_iter()
            .collect();
        Some((prepared.netlist().clone(), faulted))
    }

    fn problems(&self) -> &[String] {
        self.prepared
            .as_ref()
            .map_or(&[][..], |(_, _, p)| p.problems.as_slice())
    }

    /// Reads the saved walk-throughs from the project when its property changed.
    pub(super) fn sync(&mut self, project: &Project) {
        let text = stored(project);
        if self.synced.as_deref() == Some(text) {
            return;
        }
        self.synced = Some(text.to_owned());
        self.dirty = false;
        if text.trim().is_empty() {
            self.walk.clear();
            self.damaged = None;
            return;
        }
        match serde_json::from_str::<Vec<Walkthrough>>(text) {
            Ok(list) => {
                self.walk = list;
                self.damaged = None;
            }
            Err(e) => {
                self.walk.clear();
                self.damaged = Some(format!("The saved walk-throughs cannot be read: {e}"));
            }
        }
    }

    /// The property text to write, when the list changed and nothing damaged is kept.
    fn pending_write(&self) -> Option<String> {
        if !self.dirty || self.damaged.is_some() {
            return None;
        }
        Some(if self.walk.is_empty() {
            String::new()
        } else {
            serde_json::to_string_pretty(&self.walk).expect("walk-throughs serialize")
        })
    }

    fn start_recording(&mut self, poles: &PoleState) {
        self.rec = Some(Rec {
            recorder: Recorder::new(),
            started: None,
            last_poles: Some(poles.clone()),
            loose: false,
        });
    }

    /// Ends the recording and keeps it as a walk-through when it caught anything.
    fn stop_recording(&mut self) -> bool {
        let Some(rec) = self.rec.take() else {
            return false;
        };
        if rec.recorder.is_empty() {
            return false;
        }
        let tail = self.since_start_of(&rec);
        self.recordings += 1;
        let name = format!("Recording {}", self.recordings);
        let last = rec.recorder.len();
        let mut walk = rec.recorder.finish(&name, 0.5);
        walk.tail = (tail - walk.steps.last().map_or(0.0, |s| s.t)).clamp(0.5, 10.0);
        walk.description = format!(
            "Recorded from the live view: {last} steps. Add Expect steps to make it a check."
        );
        if rec.loose {
            walk.description
                .push_str(" A fault that comes and goes is replayed as a permanent one.");
        }
        self.walk.push(walk);
        self.dirty = true;
        true
    }

    fn since_start_of(&self, rec: &Rec) -> f64 {
        rec.started.map_or(0.0, |t0| (self.now - t0).max(0.0))
    }

    /// While recording: notes what the operator did since the last frame, from the change of
    /// the hand-set poles. The first thing noted starts the clock.
    fn observe(&mut self, project: &Project, poles: &PoleState) {
        let now = self.now;
        let Some(rec) = self.rec.as_mut() else {
            return;
        };
        let rest = rest_state(project);
        let before = rec.last_poles.clone().unwrap_or_else(|| poles.clone());
        let steps = operate_steps(project, &rest, &before, poles);
        if !steps.is_empty() {
            let t0 = *rec.started.get_or_insert(now);
            for step in steps {
                rec.recorder.note((now - t0).max(0.0), step);
            }
        }
        rec.last_poles = Some(poles.clone());
    }
}

/// The defect a lesson's fault stands for. `safety_test` takes the fault of one test of a
/// safety function's validation plan (Check > Safety functions), so a lesson injects exactly
/// what the validation pre-test injects and follows the plan when the plan changes.
fn defect_for(project: &Project, spec: &novo_learn::lesson::FaultSpec) -> Result<Defect, String> {
    if let Some(why) = spec.problem() {
        return Err(why);
    }
    if spec.defect == "safety_test" {
        let (name, test) = (
            spec.function.as_deref().unwrap_or_default(),
            spec.test.as_deref().unwrap_or_default(),
        );
        let function = novo_checks::safety::functions(project)
            .into_iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("no safety function `{name}` in this project"))?;
        let tests = novo_checks::validation::plan(project, &function);
        let found = tests.iter().find(|t| t.id == test).ok_or_else(|| {
            let ids: Vec<&str> = tests.iter().map(|t| t.id.as_str()).collect();
            format!("`{name}` has no test `{test}` (it has {})", ids.join(", "))
        })?;
        return found
            .defect
            .clone()
            .ok_or_else(|| format!("test `{test}` of `{name}` injects no fault"));
    }
    let mut object = serde_json::Map::new();
    object.insert("defect".into(), spec.defect.clone().into());
    for (key, value) in [
        ("device", &spec.device),
        ("pin", &spec.pin),
        ("at", &spec.at),
        ("number", &spec.number),
        ("potential", &spec.potential),
    ] {
        if let Some(v) = value {
            object.insert(key.into(), v.clone().into());
        }
    }
    object.insert("mirror".into(), spec.mirror.into());
    for (key, value) in [("ohms", spec.ohms), ("percent", spec.percent)] {
        if let Some(v) = value {
            object.insert(key.into(), v.into());
        }
    }
    serde_json::from_value(object.into()).map_err(|e| format!("fault `{}`: {e}", spec.defect))
}

/// A defect as the lesson format writes it.
fn as_spec(defect: &Defect) -> Option<novo_learn::lesson::FaultSpec> {
    let json = serde_json::to_value(defect).ok()?;
    let mut spec: std::collections::BTreeMap<String, serde_json::Value> =
        serde_json::from_value(json).ok()?;
    spec.retain(|_, v| !v.is_null());
    serde_json::from_value(serde_json::to_value(spec).ok()?).ok()
}

fn stored(project: &Project) -> &str {
    match project.info().properties.get(PROPERTY) {
        Some(Value::Text(t)) => t.as_str(),
        _ => "",
    }
}

/// What the operator did between two pole states, as walk-through steps: one step per device
/// whose contacts all moved the same way, else one per contact (named by a pin of its own).
pub(super) fn operate_steps(
    project: &Project,
    rest: &PoleState,
    before: &PoleState,
    now: &PoleState,
) -> Vec<Action> {
    let mut out = Vec::new();
    let devices: BTreeSet<DeviceId> = project
        .symbols()
        .filter(|s| !s.pass_through.is_empty())
        .filter_map(|s| s.device())
        .collect();
    for device in devices {
        let Some(tag) = project.device(device).map(|d| d.tag.to_string()) else {
            continue;
        };
        let symbols = project.symbols_of_device(device);
        let poles: Vec<(SymbolId, usize)> = symbols
            .iter()
            .flat_map(|s| (0..s.pass_through.len()).map(move |g| (s.id, g)))
            .collect();
        let operated = |state: &PoleState, (s, g): (SymbolId, usize)| {
            state.is_closed(s, g) != rest.is_closed(s, g)
        };
        let changed: Vec<(SymbolId, usize)> = poles
            .iter()
            .copied()
            .filter(|&p| operated(before, p) != operated(now, p))
            .collect();
        let Some(&first) = changed.first() else {
            continue;
        };
        let direction = operated(now, first);
        let same = changed.iter().all(|&p| operated(now, p) == direction);
        if same && changed.len() == poles.len() {
            out.push(Action::Operate {
                device: tag,
                pin: None,
                operated: direction,
            });
            continue;
        }
        for &(symbol, group) in &changed {
            let Some(sym) = project.symbol(symbol) else {
                continue;
            };
            // A pin that belongs to this contact alone names it.
            let own = sym.pass_through[group].iter().find_map(|&i| {
                let name = sym.pins.get(usize::from(i))?.name.clone();
                let shared = symbols.iter().any(|other| {
                    other.pass_through.iter().enumerate().any(|(g, pins)| {
                        (other.id, g) != (symbol, group)
                            && pins.iter().any(|&j| {
                                other
                                    .pins
                                    .get(usize::from(j))
                                    .is_some_and(|p| p.name == name)
                            })
                    })
                });
                (!shared && !name.is_empty()).then_some(name)
            });
            out.push(Action::Operate {
                device: tag.clone(),
                pin: own,
                operated: operated(now, (symbol, group)),
            });
        }
    }
    out
}

impl NovoApp {
    /// Simulate > Defects and walk-throughs: the live view on, the card open or closed.
    pub(super) fn toggle_defects_panel(&mut self) {
        if !self.wb.live.on {
            self.toggle_live();
        }
        self.wb.live.defects.open ^= true;
    }

    /// Ends the recording, as Stop and keep does; a lesson step waits for a kept one.
    fn keep_walkthrough(&mut self) {
        if self.wb.live.defects.stop_recording() {
            self.learn_signal("walkthrough_saved");
        } else {
            self.message(Level::Info, "Nothing was recorded");
        }
    }

    /// The Defects card and the banner, drawn over the live view.
    pub(super) fn defects_card(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if !self.wb.live.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let live = &mut self.wb.live;
        // Bench time: a recording made paused or at x4 replays with the same timing.
        live.defects.now = live.pace.stamp();
        live.defects.sync(project);
        if live.defects.rec.is_some() {
            let poles = live.poles.clone();
            live.defects.observe(project, &poles);
            ctx.request_repaint();
        }
        if !live.defects.open {
            live.defects.plant_height = 0.0;
            self.defects_save();
            return;
        }
        let mut actions = Vec::new();
        let mut anchors: Anchors = Vec::new();
        let offset = if live.ctl.open { 360.0 } else { 10.0 };
        let poles = live.poles.clone();
        let running = live.plc.is_running();
        let taken = live.measure.taken_facts().len();
        let defects = &mut live.defects;
        if !defects.set.is_empty()
            && let Some(x) = defects.exercise.as_mut()
        {
            x.readings = taken;
        }
        super::panel::Panel::new(
            "defects_card",
            "Defects and walk-throughs",
            canvas,
            super::panel::Side::Right,
            320.0,
        )
        .top(offset)
        .fixed_open()
        .fit()
        .dockable()
        .scrolls()
        .show(ctx, |ui| {
            draw_card(
                ui,
                defects,
                project,
                &poles,
                running,
                &mut actions,
                &mut anchors,
            );
        });
        for (id, rect, label) in anchors {
            self.anchor(id, rect, label);
        }
        for action in actions {
            match action {
                CardAction::Close => self.wb.live.defects.open = false,
                CardAction::Run(index) => {
                    if let Some(doc) = self.backend.document() {
                        let defects = &mut self.wb.live.defects;
                        if let Some(w) = defects.walk.get(index) {
                            defects.all_reports.clear();
                            defects.ran.insert(w.name.clone());
                            defects.report = Some(run_walkthrough(doc.project(), w));
                            defects.show_report = true;
                        }
                        if defects.walk.iter().all(|w| defects.ran.contains(&w.name)) {
                            self.learn_signal("walkthroughs_all_run");
                        }
                    }
                }
                CardAction::RunAll => {
                    if let Some(doc) = self.backend.document() {
                        let defects = &mut self.wb.live.defects;
                        defects.all_reports = defects
                            .walk
                            .iter()
                            .map(|w| run_walkthrough(doc.project(), w))
                            .collect();
                        defects.report = None;
                        // "Run all" runs each one: a lesson step waiting for the set ticks.
                        let names = defects.walk.iter().map(|w| w.name.clone());
                        defects.ran.extend(names.collect::<Vec<_>>());
                        if !defects.walk.is_empty() {
                            self.learn_signal("walkthroughs_all_run");
                        }
                    }
                }
                CardAction::SaveAllReports => self.walkthrough_save_all(),
                CardAction::Delete(index) => {
                    let defects = &mut self.wb.live.defects;
                    if index < defects.walk.len() {
                        defects.walk.remove(index);
                        defects.dirty = true;
                        defects.report = None;
                        defects.all_reports.clear();
                    }
                }
                CardAction::Record => {
                    self.wb.live.defects.all_reports.clear();
                    let poles = self.wb.live.poles.clone();
                    self.wb.live.defects.start_recording(&poles);
                    self.learn_signal("walkthrough_recording");
                }
                CardAction::Import => {
                    self.wb.live.defects.all_reports.clear();
                    self.walkthrough_import();
                }
                CardAction::SaveExercise => self.exercise_save(),
                CardAction::OpenExercise => self.exercise_open(),
                CardAction::SaveReport => self.walkthrough_save_report(),
                CardAction::Practice(level) => self.practice_start(level),
                CardAction::StopRecord => self.keep_walkthrough(),
            }
        }
        self.defects_save();
    }

    /// Saves the faults in the plant as an exercise file.
    fn exercise_save(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Fault exercise", &[exercise::EXTENSION])
            .set_file_name(format!("exercise.{}", exercise::EXTENSION))
            .save_file()
        else {
            return;
        };
        let name = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let Some(exercise) = self.wb.live.defects.as_exercise(&name, "") else {
            return;
        };
        match exercise::write(&path, &exercise) {
            Ok(()) => {
                self.job_ok("walkthrough.exercise");
                self.message(Level::Info, format!("Saved the exercise {name}"));
            }
            Err(e) => self.job_flag(
                "walkthrough.exercise",
                false,
                "Could not save the exercise",
                e,
                None,
            ),
        }
    }

    /// Plants a random fault of `level` in the open drawing, hidden.
    fn practice_start(&mut self, level: practice::Level) {
        let Some(project) = self.document().map(|d| d.project().clone()) else {
            return;
        };
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |t| t.as_nanos() as u64);
        let Some(exercise) = practice::pick(&project, level, seed) else {
            self.job_flag(
                "walkthrough.practice",
                false,
                "Could not start practice",
                "No fault of this level shows on this drawing",
                None,
            );
            return;
        };
        let faults = exercise.defects.len();
        match self.wb.live.defects.open_exercise(&project, exercise) {
            Ok(()) => {
                if let Some(x) = self.wb.live.defects.exercise.as_mut() {
                    x.practice = Some(faults);
                }
                self.wb.live.measure.clear_taken();
                self.job_ok("walkthrough.practice");
            }
            Err(why) => self.job_flag(
                "walkthrough.practice",
                false,
                "Could not start practice",
                why,
                None,
            ),
        }
    }

    /// Opens an exercise file and plants its faults, hidden.
    fn exercise_open(&mut self) {
        // A lesson's faults are not swapped for others under its feet.
        if self.wb.live.defects.any_masked() && self.learn.run.is_some() {
            self.job_flag(
                "walkthrough.exercise",
                false,
                "Could not open the exercise",
                "Finish or close the lesson first: its fault is in the plant",
                None,
            );
            return;
        }
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Fault exercise", &[exercise::EXTENSION])
            .pick_file()
        else {
            return;
        };
        let Some(project) = self.document().map(|d| d.project().clone()) else {
            return;
        };
        let opened =
            exercise::read(&path).and_then(|x| self.wb.live.defects.open_exercise(&project, x));
        match opened {
            Ok(()) => self.job_ok("walkthrough.exercise"),
            Err(e) => self.job_flag(
                "walkthrough.exercise",
                false,
                "Could not open the exercise",
                e,
                None,
            ),
        }
    }

    /// Writes the last walk-through's report to a Markdown file.
    fn walkthrough_save_report(&mut self) {
        let Some(report) = self.wb.live.defects.report.clone() else {
            return;
        };
        let name: String = report
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name(format!("{name} report.md"))
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, report.to_markdown()) {
            Ok(()) => {
                self.job_ok("walkthrough.report");
                self.message(Level::Info, format!("Saved the report of {}", report.name));
            }
            Err(e) => self.job_flag(
                "walkthrough.report",
                false,
                "Could not save the report",
                e.to_string(),
                None,
            ),
        }
    }

    /// Writes every report of the last "Run all" to one Markdown file, a summary first.
    fn walkthrough_save_all(&mut self) {
        let text = combined_report(&self.wb.live.defects.all_reports);
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name("walk-through reports.md")
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.job_ok("walkthrough.reports");
                self.message(Level::Info, "Saved the walk-through reports".to_owned());
            }
            Err(e) => self.job_flag(
                "walkthrough.reports",
                false,
                "Could not save the reports",
                e.to_string(),
                None,
            ),
        }
    }

    /// Reads a walk-through file and adds it to the list.
    fn walkthrough_import(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Walk-through", &["json"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.message(Level::Info, format!("Could not read the walk-through: {e}"));
                return;
            }
        };
        match Walkthrough::from_json(&text) {
            Ok(mut walk) => {
                let defects = &mut self.wb.live.defects;
                // A name already in the list is kept apart, not overwritten.
                let base = walk.name.clone();
                let mut n = 2;
                while defects.walk.iter().any(|w| w.name == walk.name) {
                    walk.name = format!("{base} ({n})");
                    n += 1;
                }
                let name = walk.name.clone();
                defects.walk.push(walk);
                defects.dirty = true;
                defects.report = None;
                self.message(Level::Info, format!("Imported walk-through {name}"));
            }
            Err(e) => self.message(
                Level::Info,
                format!("{} is not a walk-through: {e}", path.display()),
            ),
        }
    }

    /// Writes the walk-throughs to the project when the list changed: one undo step.
    pub(super) fn defects_save(&mut self) {
        let Some(text) = self.wb.live.defects.pending_write() else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Walk-throughs", |tx| {
            tx.set_info(|i| {
                if text.is_empty() {
                    i.properties.remove(PROPERTY);
                } else {
                    i.properties
                        .insert(PROPERTY.to_owned(), Value::Text(text.clone()));
                }
            })
        });
        match result {
            Ok(((), changes)) => {
                let defects = &mut self.wb.live.defects;
                defects.synced = Some(text);
                defects.dirty = false;
                defects.save_failed = None;
                self.changed_outside_canvas(&changes);
            }
            Err(e) => {
                let defects = &mut self.wb.live.defects;
                defects.dirty = false;
                log::error!("Walk-throughs could not be saved: {e}");
                defects.save_failed = Some(super::error_words::plain(&e.to_string()));
            }
        }
    }
}

enum CardAction {
    Close,
    Run(usize),
    Delete(usize),
    Record,
    StopRecord,
    Import,
    SaveExercise,
    OpenExercise,
    SaveReport,
    RunAll,
    SaveAllReports,
    Practice(practice::Level),
}

/// Controls of the card a lesson or a QA walk can point at: anchor id, where, and its name.
type Anchors = Vec<(&'static str, egui::Rect, &'static str)>;

fn draw_card(
    ui: &mut egui::Ui,
    d: &mut DefectsLive,
    project: &Project,
    poles: &PoleState,
    plc_running: bool,
    actions: &mut Vec<CardAction>,
    anchors: &mut Anchors,
) {
    ui.horizontal(|ui| {
        if ui.small_button("× Close").clicked() {
            actions.push(CardAction::Close);
        }
        ui.weak("Rehearsal of wiring and logic");
    });
    if plc_running && d.active() {
        problem_row(
            ui,
            false,
            "Defects are not applied while a PLC program runs.",
        );
    }
    ui.separator();
    add_form(ui, d, project, anchors);
    ui.separator();
    let plant_top = ui.cursor().top();
    active_list(ui, d, project, anchors);
    exercise_rows(ui, d, actions);
    ui.separator();
    ui.label(egui::RichText::new("Different from a healthy plant").strong());
    if !d.active() {
        ui.weak("Inject a defect, then operate the circuit.");
    } else if d.any_masked() {
        ui.weak(if d.exercise.is_some() {
            "Hidden while you look for the fault: it would give it away."
        } else {
            "Hidden while the fault lesson runs: it would give the fault away."
        });
    } else if d.differences.is_empty() {
        ui.weak(
            "Nothing differs yet. Operate the circuit: a defect often shows only when it is used.",
        );
    } else {
        for line in &d.differences {
            ui.add(egui::Label::new(line).wrap());
        }
    }
    let height = ui.cursor().top() - plant_top;
    if d.plant_height == 0.0 {
        // Room for what the first defect says, so the parts below do not move when it comes.
        d.plant_height = height + 3.0 * ui.text_style_height(&egui::TextStyle::Body);
    }
    d.plant_height = d.plant_height.max(height);
    ui.add_space(d.plant_height - height);
    ui.separator();
    walkthroughs(ui, d, poles, actions);
    // At the foot, so that a short docked card shows its controls first (walk row AL-11).
    ui.separator();
    ui.add(egui::Label::new(egui::RichText::new(CAVEAT).weak().small()).wrap());
}

fn add_form(ui: &mut egui::Ui, d: &mut DefectsLive, project: &Project, anchors: &mut Anchors) {
    ui.label(egui::RichText::new("Inject a defect").strong());
    let mut chosen = d.kind;
    let kinds: Vec<(usize, &str)> = DefectKind::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| (i, k.label()))
        .collect();
    let kind_box = ui.scope(|ui| {
        novo_theme::kit::dropdown_of_sized(ui, "defect_kind", &mut chosen, &kinds, 260.0);
    });
    anchors.push(("defects.kind", kind_box.response.rect, "Defect kind"));
    if chosen != d.kind {
        d.kind = chosen;
        d.target.clear();
        d.second.clear();
    }
    let kind = DefectKind::ALL[d.kind.min(DefectKind::ALL.len() - 1)];
    match kind.target() {
        Target::Contacts | Target::Coil => {
            let list = devices_for(project, kind.target());
            pick(
                ui,
                "defect_device",
                "Device",
                &list,
                &mut d.target,
                anchors,
                "defects.device",
            );
        }
        Target::Pin => pin_pick(ui, project, d, anchors),
        Target::Wire => {
            let list = wire_numbers(project);
            pick(
                ui,
                "defect_wire",
                "Wire number",
                &list,
                &mut d.target,
                anchors,
                "defects.wire",
            );
        }
        Target::Potential => {
            let list = potential_names(project);
            pick(
                ui,
                "defect_potential",
                "Supply",
                &list,
                &mut d.second,
                anchors,
                "defects.supply",
            );
        }
        Target::PinAndPotential => {
            pin_pick(ui, project, d, anchors);
            let list = potential_names(project);
            pick(
                ui,
                "defect_potential",
                "Touches",
                &list,
                &mut d.second,
                anchors,
                "defects.touches",
            );
        }
        Target::PinAndOhms => {
            pin_pick(ui, project, d, anchors);
            ui.horizontal(|ui| {
                ui.label("Leak resistance (ohm)");
                ui.add(egui::TextEdit::singleline(&mut d.second).desired_width(80.0));
            });
        }
        Target::Motor => {
            let list = devices_for(project, Target::Motor);
            pick(
                ui,
                "defect_motor",
                "Motor",
                &list,
                &mut d.target,
                anchors,
                "defects.device",
            );
        }
        Target::LoadAndPercent => {
            let list = devices_for(project, Target::LoadAndPercent);
            pick(
                ui,
                "defect_load",
                "Motor or load",
                &list,
                &mut d.target,
                anchors,
                "defects.device",
            );
            ui.horizontal(|ui| {
                ui.label("Percent of rated current");
                ui.add(egui::TextEdit::singleline(&mut d.second).desired_width(60.0));
            });
        }
    }
    let ready = match kind.target() {
        Target::Potential => !d.second.is_empty(),
        Target::PinAndPotential => d.target.contains(':') && !d.second.is_empty(),
        Target::PinAndOhms => d.target.contains(':'),
        Target::Pin => d.target.contains(':'),
        _ => !d.target.is_empty(),
    };
    ui.checkbox(&mut d.loose.next, intermittent::CHOICE)
        .on_hover_text(intermittent::CHOICE_HELP);
    let inject = ui
        .add_enabled(ready, egui::Button::new("Inject defect"))
        .on_hover_text(kind.build(&d.target, &d.second).meaning())
        .on_hover_text(CAVEAT);
    anchors.push(("defects.inject", inject.rect, "Inject defect"));
    if inject.clicked() {
        let defect = kind.build(&d.target, &d.second);
        if d.loose.next {
            d.inject_loose(defect);
        } else {
            d.inject(defect);
        }
    }
}

fn pick(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    list: &[String],
    value: &mut String,
    anchors: &mut Anchors,
    anchor: &'static str,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut names: Vec<&str> = vec!["choose..."];
        names.extend(list.iter().map(String::as_str));
        let mut at = list.iter().position(|i| i == value).map_or(0, |i| i + 1);
        let (response, changed) = novo_theme::kit::dropdown_sized(ui, id, &mut at, &names, 200.0);
        anchors.push((anchor, response.rect, "Defect target"));
        if changed {
            *value = at
                .checked_sub(1)
                .and_then(|i| list.get(i))
                .cloned()
                .unwrap_or_default();
        }
    });
}

/// Device then pin: the target is stored as `tag:pin`.
fn pin_pick(ui: &mut egui::Ui, project: &Project, d: &mut DefectsLive, anchors: &mut Anchors) {
    let (mut device, mut pin) = match d.target.split_once(':') {
        Some((t, p)) => (t.to_owned(), p.to_owned()),
        None => (d.target.clone(), String::new()),
    };
    let devices = devices_for(project, Target::Pin);
    let before = device.clone();
    pick(
        ui,
        "defect_pin_device",
        "Device",
        &devices,
        &mut device,
        anchors,
        "defects.pin_device",
    );
    if device != before {
        pin.clear();
    }
    let pins = pins_of(project, &device);
    pick(
        ui,
        "defect_pin",
        "Pin",
        &pins,
        &mut pin,
        anchors,
        "defects.pin",
    );
    d.target = if pin.is_empty() {
        device
    } else {
        format!("{device}:{pin}")
    };
}

/// The device a defect sits on, or the defect itself when it sits on none.
fn device_key(d: &Defect) -> String {
    d.sits_on_device()
        .map_or_else(|| d.label(), |t| t.to_ascii_lowercase())
}

/// What the card says after "Repair this device" found nothing on what was typed.
fn missed_line(typed: &str) -> String {
    match typed.trim() {
        "" => "Type the tag of the device first, as the drawing writes it.".to_owned(),
        tag => format!("No hidden fault sits on {tag}. Look again at what the circuit does."),
    }
}

/// What a lesson's faults turned out to be, once each is repaired.
fn repaired_rows(ui: &mut egui::Ui, d: &DefectsLive) {
    for was in &d.revealed {
        ui.add(egui::Label::new(format!("Repaired: {was}")).wrap());
    }
}

/// The button on a row of "In the plant now": its name and hover text.
fn button_of(defect: &Defect) -> (&'static str, &'static str) {
    match defect {
        Defect::Tripped { .. } => ("Reset", "Reset this protective device"),
        _ => ("Repair", "Take this defect out again"),
    }
}

fn active_list(ui: &mut egui::Ui, d: &mut DefectsLive, project: &Project, anchors: &mut Anchors) {
    ui.label(egui::RichText::new("In the plant now").strong());
    if let Some(x) = d.exercise.as_mut() {
        ui.add(egui::Label::new(egui::RichText::new(format!("Exercise: {}", x.name))).wrap());
        if !x.brief.is_empty() {
            ui.add(egui::Label::new(&x.brief).wrap());
        }
        if d.set.is_empty() {
            ui.label(x.solved_line());
            if let Some(faults) = x.practice {
                ui.label(format!(
                    "Readings taken: {}. Score: {} of 100.",
                    x.readings,
                    practice::score(faults, x.wrong, x.readings)
                ));
            }
        } else {
            ui.weak("Name what is wrong: a device, a pin, a wire number or a supply.");
            if let Some(defect) = d.set.defects().first() {
                for which in 1..=x.shown {
                    ui.add(egui::Label::new(exercise::hint(project, defect, which)).wrap());
                }
                // A scored practice fault gives no hints: the score is for finding it.
                if x.practice.is_none() && x.shown < 2 && ui.small_button("Hint").clicked() {
                    x.shown += 1;
                    x.hints += 1;
                }
            }
        }
    }
    if d.set.is_empty() {
        ui.weak("No defects: the plant is as drawn.");
        repaired_rows(ui, d);
        return;
    }
    let mut repair = None;
    let mut repair_hidden = Vec::new();
    if d.any_masked() {
        // A fault a lesson planted is repaired by naming the device it sits on: a self-check must
        // not be cleared by pressing Repair on rows nobody read.
        // Typed, not picked: a list of every device would be a list to guess from.
        let typed = ui
            .horizontal(|ui| {
                ui.label("Faulty device");
                let field = ui.add(
                    egui::TextEdit::singleline(&mut d.guess)
                        .hint_text("tag as drawn")
                        .desired_width(170.0),
                );
                // Clicking into it selects the old answer, so typing replaces it (B5-39).
                if field.gained_focus()
                    && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field.id)
                {
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(d.guess.chars().count()),
                        )));
                    state.store(ui.ctx(), field.id);
                }
                field
            })
            .inner;
        anchors.push(("defects.guess", typed.rect, "Faulty device"));
        let repair_device = ui
            .small_button("Repair this device")
            .on_hover_text("Replaces the device you chose: every hidden fault on it goes");
        if crate::app::panel_dock::first_pass_of_step_in(ui.ctx(), "defects_card") {
            ui.scroll_to_rect(
                typed.rect.union(repair_device.rect),
                Some(egui::Align::BOTTOM),
            );
        }
        anchors.push((
            "defects.repair_device",
            repair_device.rect,
            "Repair this device",
        ));
        if repair_device.clicked() {
            repair_hidden = d.hidden_all(project, &d.guess);
            if repair_hidden.is_empty() {
                d.missed = Some(d.guess.clone());
                if let Some(x) = d.exercise.as_mut() {
                    x.wrong += 1;
                }
            } else {
                d.missed = None;
                d.guess.clear();
            }
        }
        if let Some(m) = &d.missed {
            let answer = ui.add(egui::Label::new(missed_line(m)).wrap());
            // The answer to a press is scrolled into view, or the press seems to do
            // nothing when the card is short (PC2-49).
            if repair_device.clicked() {
                ui.scroll_to_rect(answer.rect, Some(egui::Align::BOTTOM));
            }
        }
    }
    // One line for the hidden ones, with the count: identical rows said nothing (RW-40).
    let (left, all) = d.hidden_counts();
    if left > 0 {
        ui.add(
            egui::Label::new(format!(
                "Hidden fault: {left} of {all} left, named once repaired"
            ))
            .wrap(),
        );
    }
    for defect in d.set.defects() {
        if d.is_masked(defect) {
            continue;
        }
        ui.horizontal(|ui| {
            // A tripped protective device is not something somebody broke: it is reset.
            let (name, what) = button_of(defect);
            let button = ui.small_button(name).on_hover_text(what);
            if !anchors.iter().any(|a| a.0 == "defects.repair") {
                anchors.push(("defects.repair", button.rect, name));
            }
            if button.clicked() {
                repair = Some(defect.clone());
            }
            let label = if d.loose.has(defect) {
                format!("{} (comes and goes)", defect.label())
            } else {
                defect.label()
            };
            ui.add(egui::Label::new(label).wrap())
                .on_hover_text(defect.meaning());
        });
    }
    repaired_rows(ui, d);
    if !d.any_masked() {
        for p in d.problems() {
            problem_row(ui, false, p);
        }
    }
    let mut all = false;
    if !d.any_masked()
        && d.set.defects().len() > 1
        && ui.small_button("Repair everything").clicked()
    {
        all = true;
    }
    for defect in repair.into_iter().chain(repair_hidden) {
        d.repair(&defect);
    }
    if all {
        d.repair_all();
    }
}

fn exercise_rows(ui: &mut egui::Ui, d: &DefectsLive, actions: &mut Vec<CardAction>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Exercise").strong());
        if ui
            .add_enabled(
                !d.set.is_empty() && !d.any_masked(),
                egui::Button::new("Save…").small(),
            )
            .on_hover_text("Save the faults now in the plant to a file for someone to find")
            .on_disabled_hover_text("Inject the faults first")
            .clicked()
        {
            actions.push(CardAction::SaveExercise);
        }
        if ui
            .small_button("Open…")
            .on_hover_text("Open a fault exercise: its faults go into the plant, hidden")
            .clicked()
        {
            actions.push(CardAction::OpenExercise);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Practice").strong());
        // A lesson's own hidden fault is not to be swapped for a random one.
        let free = !d.any_masked() || d.exercise.is_some();
        for level in practice::Level::ALL {
            if ui
                .add_enabled(free, egui::Button::new(level.label()).small())
                .on_hover_text(format!("{}, hidden and scored", level.hint()))
                .clicked()
            {
                actions.push(CardAction::Practice(level));
            }
        }
    });
}

fn walkthroughs(
    ui: &mut egui::Ui,
    d: &mut DefectsLive,
    _poles: &PoleState,
    actions: &mut Vec<CardAction>,
) {
    d.walk_top = ui.cursor().top();
    ui.label(egui::RichText::new("Walk-throughs").strong());
    if let Some(why) = d.damaged.clone() {
        problem_row(ui, true, format!("{why} The stored text is kept."));
    }
    if let Some(why) = d.save_failed.clone() {
        problem_row(ui, true, format!("Walk-throughs not saved: {why}"));
    }
    if d.rec.is_some() {
        let steps = d.rec.as_ref().map_or(0, |r| r.recorder.len());
        ui.label(egui::RichText::new(format!("● Recording: {steps} steps")).strong());
        if ui.button("■ Stop and keep").clicked() {
            actions.push(CardAction::StopRecord);
        }
    } else if ui
        .button("● Record")
        .on_hover_text("Records your operator moves and defects as a walk-through")
        .clicked()
    {
        actions.push(CardAction::Record);
    }
    if d.rec.is_none()
        && ui
            .button("Import…")
            .on_hover_text("Reads a walk-through file (.json) and adds it to the list")
            .clicked()
    {
        actions.push(CardAction::Import);
    }
    if d.walk.is_empty() {
        ui.weak("None saved");
    }
    if d.walk.len() > 1
        && ui
            .button("▶ Run all")
            .on_hover_text("Runs every walk-through in the list, for one commissioning report")
            .clicked()
    {
        actions.push(CardAction::RunAll);
    }
    for (index, walk) in d.walk.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button("▶ Run").clicked() {
                actions.push(CardAction::Run(index));
            }
            if ui.small_button("Delete").clicked() {
                actions.push(CardAction::Delete(index));
            }
            ui.add(egui::Label::new(&walk.name).wrap())
                .on_hover_text(&walk.description);
        });
    }
    if !d.all_reports.is_empty() {
        ui.separator();
        let failed = d.all_reports.iter().filter(|r| !r.ok()).count();
        ui.strong(summary_line(&d.all_reports));
        for report in d.all_reports.iter().filter(|r| !r.ok()) {
            problem_row(
                ui,
                true,
                format!("{}: {} failed", report.name, report.failed),
            );
        }
        if failed == 0 && !d.all_reports.iter().any(unchecked) {
            ui.weak("Every walk-through ran without a failed check.");
        }
        if ui.small_button("Save all reports…").clicked() {
            actions.push(CardAction::SaveAllReports);
        }
    }
    if let Some(report) = d.report.clone() {
        ui.separator();
        let top = ui.cursor().min;
        report_view(ui, &report, actions);
        // A report just asked for comes into view: it lies below the fold (R2B54-3).
        if std::mem::take(&mut d.show_report) {
            ui.scroll_to_rect(
                egui::Rect::from_min_size(top, egui::vec2(ui.available_width(), 80.0)),
                Some(egui::Align::Min),
            );
        }
    }
}

/// Whether a walk-through ran clean but checked nothing, so it neither passed nor failed.
fn unchecked(report: &Report) -> bool {
    report.ok() && report.passed + report.failed == 0
}

/// "3 walk-throughs: 2 passed, 1 with failures".
fn summary_line(reports: &[Report]) -> String {
    let failed = reports.iter().filter(|r| !r.ok()).count();
    let empty = reports.iter().filter(|r| unchecked(r)).count();
    let mut line = format!(
        "{} walk-throughs: {} passed, {failed} with failures",
        reports.len(),
        reports.len() - failed - empty
    );
    if empty > 0 {
        line.push_str(&format!(", {empty} with nothing to check"));
    }
    line
}

fn combined_report(reports: &[Report]) -> String {
    let mut out = format!(
        "# Commissioning walk-throughs\n\n{}\n\n",
        summary_line(reports)
    );
    out.push_str("| Walk-through | Checks passed | Failed | Result |\n| --- | --- | --- | --- |\n");
    for r in reports {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            r.name.replace('|', "/"),
            r.passed,
            r.failed,
            if unchecked(r) {
                "no checks"
            } else if r.ok() {
                "pass"
            } else {
                "FAIL"
            }
        ));
    }
    for r in reports {
        out.push('\n');
        out.push_str(&r.to_markdown());
    }
    out
}

fn report_view(ui: &mut egui::Ui, report: &Report, actions: &mut Vec<CardAction>) {
    let palette = crate::theme::ui_palette();
    let verdict = format!(
        "{}: {} passed, {} failed",
        report.name, report.passed, report.failed
    );
    let color = if !report.ok() {
        palette.error
    } else if report.passed == 0 {
        // Nothing was checked: neither a pass nor a fail.
        ui.visuals().weak_text_color()
    } else {
        palette.success
    };
    let verdict = if report.passed + report.failed == 0 {
        format!("{}: replayed, nothing to pass or fail", report.name)
    } else {
        verdict
    };
    ui.horizontal(|ui| {
        if !report.ok() {
            triangle_slot(ui, true, false, "Error: a walk-through step failed");
        }
        ui.label(egui::RichText::new(verdict).strong().color(color));
    });
    for p in &report.problems {
        problem_row(ui, false, format!("Not applied: {p}"));
    }
    for step in &report.steps {
        let line = format!("{:.1} s  {}", step.t, step.label);
        match step.verdict {
            Verdict::Fail => {
                problem_row(ui, true, format!("{line}: {}", step.detail));
            }
            Verdict::Pass => {
                ui.add(egui::Label::new(format!("✓ {line}")).wrap());
            }
            Verdict::Done => {
                ui.add(egui::Label::new(egui::RichText::new(line).weak()).wrap());
            }
        }
        for a in &step.appeared {
            ui.add(egui::Label::new(egui::RichText::new(format!("    → {a}")).small()).wrap());
        }
        for g in &step.gone {
            ui.add(
                egui::Label::new(egui::RichText::new(format!("    ← no longer: {g}")).small())
                    .wrap(),
            );
        }
    }
    ui.horizontal(|ui| {
        if ui.small_button("Copy report").clicked() {
            ui.ctx().copy_text(report.to_markdown());
        }
        if ui
            .small_button("Save report…")
            .on_hover_text("Save the report as a text file for the job's records")
            .clicked()
        {
            actions.push(CardAction::SaveReport);
        }
    });
}

/// Plays a walk-through with everything the project can run besides its circuit: hoists,
/// closed-loop winches and winch pairs. Steps that put a defect on a hoist or ask where a hook
/// is or what a winch's drive did then have something to act on.
pub(super) fn run_walkthrough(project: &novo_core::Project, w: &Walkthrough) -> Report {
    use novo_machine::cl_pair_loop::ClPairLoop;
    use novo_machine::cl_winch_loop::ClWinchLoop;
    use novo_machine::cosim::StepConfig;
    use novo_machine::hoist_loop::HoistLoop;
    use novo_sim::machine::Machinery;
    let (has_hoists, has_winches, has_pairs) = (
        !super::hoist_run::hoists_of(project).0.is_empty(),
        !super::drive_run::closed_winches_of(project).0.is_empty(),
        !super::drive_run::closed_pairs_of(project).0.is_empty(),
    );
    let cogs = super::cogs::walkthrough_cogs(project);
    if !(has_hoists || has_winches || has_pairs) {
        return run_with_machinery(
            project,
            w,
            &Machinery {
                cogs: Some(&cogs),
                ..Machinery::default()
            },
        );
    }
    let make_hoists = || {
        let mut lp = HoistLoop::new(StepConfig::default()).expect("the default step is valid");
        lp.hoists = super::hoist_run::hoists_of(project).0;
        lp
    };
    let make_winches = || {
        let mut cw = ClWinchLoop::new(StepConfig::default()).expect("the default step is valid");
        cw.modules = super::drive_run::closed_winches_of(project).0;
        cw
    };
    let make_pairs = || {
        let mut cp = ClPairLoop::new(StepConfig::default()).expect("the default step is valid");
        cp.modules = super::drive_run::closed_pairs_of(project).0;
        cp
    };
    run_with_machinery(
        project,
        w,
        &Machinery {
            hoists: has_hoists.then_some(&make_hoists),
            winches: has_winches.then_some(&make_winches),
            pairs: has_pairs.then_some(&make_pairs),
            cogs: Some(&cogs),
        },
    )
}

mod exercise;
mod practice;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod missed_line_tests {
    use super::missed_line;

    #[test]
    fn the_solve_still_counts_hints_after_the_repair() {
        let mut d = super::DefectsLive::default();
        let coil = novo_sim::inject::Defect::CoilOpen {
            device: "-K1".into(),
        };
        d.inject(coil.clone());
        let mut x = super::exercise::Running::default();
        (x.hints, x.shown) = (2, 2);
        d.exercise = Some(x);
        d.repair(&coil);
        let x = d.exercise.as_mut().unwrap();
        assert_eq!(x.shown, 0);
        assert!(x.solved_line().contains("and 2 hints"));
    }

    #[test]
    fn a_recording_says_that_a_loose_fault_replays_as_permanent() {
        let mut d = super::DefectsLive::default();
        d.start_recording(&novo_sim::PoleState::all_open());
        d.inject_loose(novo_sim::inject::Defect::CoilOpen {
            device: "-K1".into(),
        });
        assert!(d.stop_recording());
        assert!(d.walk[0].description.contains("permanent"));
    }

    #[test]
    fn repair_with_nothing_typed_asks_for_the_tag() {
        assert_eq!(
            missed_line("  "),
            "Type the tag of the device first, as the drawing writes it."
        );
        assert!(missed_line(" -K1 ").starts_with("No hidden fault sits on -K1."));
    }
}

#[cfg(test)]
mod run_all_tests {
    use super::*;

    fn report(name: &str, failed: usize) -> Report {
        Report {
            name: name.to_owned(),
            steps: Vec::new(),
            passed: 1,
            failed,
            problems: Vec::new(),
            duration: 1.0,
            end_differences: Vec::new(),
        }
    }

    #[test]
    fn the_combined_report_opens_with_a_summary_and_holds_every_report() {
        let text = combined_report(&[report("Start and stop", 0), report("E-stop", 2)]);
        assert!(text.contains("2 walk-throughs: 1 passed, 1 with failures"));
        assert!(text.contains("| E-stop | 1 | 2 | FAIL |"));
        assert!(text.contains("# Walk-through: Start and stop"));
    }

    #[test]
    fn a_walk_without_checks_neither_passed_nor_failed() {
        let empty = Report {
            passed: 0,
            ..report("Recording 1", 0)
        };
        let text = combined_report(&[report("Start", 0), empty]);
        assert!(
            text.contains("2 walk-throughs: 1 passed, 0 with failures, 1 with nothing to check"),
            "{text}"
        );
        assert!(
            text.contains("| Recording 1 | 0 | 0 | no checks |"),
            "{text}"
        );
    }
}
