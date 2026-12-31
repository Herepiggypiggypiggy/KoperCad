//! The live potentials view (point 22, display side): Shift+L turns the
//! drawing into a bench where every switched pole can be closed or opened
//! and the wires show what they carry under that state, as solved by
//! novo-sim. Nothing here touches the model: the states live in the
//! workbench and the wires are lit in the canvas's own wire layer.
//!
//! Poles start as a plant at rest (break contacts closed, breakers on). A badge sits on every switched pole of
//! the page: hold a pushbutton to press it, click any other pole to close or open every pole of the device together,
//! Shift+click to drive that one pole apart (its badge then gets an amber ring). A wire carrying one potential is lit in that
//! potential's colour, wires nothing reaches are dimmed, and a net where two
//! potentials meet is drawn red.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use eframe::egui;
use novo_canvas::model::WireLook;
use novo_core::{
    DeviceId, Endpoint, NetId, Netlist, PageId, PinRef, Potential, PotentialId, PotentialKind,
    Project, SymbolId, SymbolRole, WireId,
};
use novo_sim::inject::Defect;
use novo_sim::{
    Clock, Live, PoleState, Settled, Solution, inputs_seen, is_coil, is_lamp, is_load, is_motor,
    is_plc_input, is_plc_output, loads_on, settle_timed,
};

use self::anim::{Anim, Frame};
use super::workspace::Workspace;
use super::{Level, NovoApp};

pub(in crate::app) mod anim;
pub(in crate::app) mod cabinet;
pub(in crate::app) mod flow;
mod order_card;
pub(in crate::app) mod pace;
mod plate;
mod soft_card;
mod supply_card;

/// Radius of a pole badge, in screen points.
const BADGE: f32 = 6.0;
/// How far left of a vertical pole its badge is painted.
const BADGE_LEAN: f32 = 3.0;
/// The room text keeps from the middle of a coil in the live view, in screen points: the ring
/// round it at the fit zoom of a laptop.
const COIL_CLEAR: f32 = 13.0;
/// How close the pointer must be to a wire to describe it, in screen points.
const HOVER_REACH: f32 = 5.0;
/// How far beyond a device's pins a click still asks about the device, in
/// screen points.
const WHY_REACH: f32 = 10.0;
/// Width of the glow on a lit wire, in screen points.
const LIT_WIDTH: f32 = 4.5;

/// A tripped device that would not come on, and the reason to show for it.
struct Refused {
    id: DeviceId,
    text: String,
}

/// What the live view remembers.
#[derive(Default)]
pub(crate) struct LiveView {
    pub(super) on: bool,
    /// What the last actions switched, in order.
    pub(in crate::app) order: order_card::SwitchHistory,
    /// Poles closed by hand. A contact whose device draws a coil follows the
    /// coil instead; a hand-set state only adds to it.
    pub(super) poles: PoleState,
    /// A pushbutton held down: the symbol and the poles as they were before.
    held: Option<(SymbolId, PoleState)>,
    /// While a button is held: the height the text above the Operate buttons had when the press
    /// began (or has grown to since). The block is kept at least this tall, so the button does not
    /// slide away under the pointer when the story line or the hint changes length. Zero when
    /// nothing is held, so the idle layout is the natural one.
    head_height: f32,
    /// The height of that block in the last frame.
    head_last: f32,
    /// Coils switched on by hand, whatever feeds them.
    pub(super) forced: BTreeSet<SymbolId>,
    /// The mouse button held on a coil: since when, and whether it has pushed it in yet.
    pushing: Option<(SymbolId, f64, bool)>,
    /// Seconds the bench has run, for timer contacts.
    clock: Clock,
    /// Paused, slow motion or real time.
    pub(super) pace: pace::Pace,
    /// Easing state of the device animation (lamps, motors, coils).
    anim: Anim,
    solved: Option<Solved>,
    /// The Operate list and the "buttons are on page ..." pointer, kept per
    /// project revision so a frame does not scan every page again.
    operate: OperateCache,
    /// Click mode of "Why?": the next click on a wire or device asks why it
    /// is lit or dead (Alt+click does the same without the mode).
    pub(super) why_mode: bool,
    /// The current-path dashes are switched off (they are on by default).
    hide_flow: bool,
    /// Soft starter ramps under way.
    ramps: soft_card::Ramps,
    /// The frame whose Escape was handled, so a repeated pass of one frame
    /// does not step back twice.
    escaped_in: Option<u64>,
    /// A menu or popup was open when this frame began. Escape that closes one
    /// during the frame must not also leave Live.
    pub(super) popup_at_start: bool,
    /// A drawing tool was active as the frame began.
    pub(super) tool_at_start: bool,
    /// A drawing tool was in hand at the last frame ([`NovoApp::live_one_tool`]).
    had_tool: bool,
    /// Taking the tool in hand closed the meter: its step hint says so.
    pub(super) tool_closed_meter: bool,
    /// What the explanation is about.
    why: Option<Target>,
    /// The PLC program window and the program running in it.
    pub(super) plc: super::plc::run::PlcRun,
    /// The virtual controllers (radio, pendant) that close the receiver's contacts.
    pub(super) ctl: super::controller::live::ControllerLive,
    /// The signal recorder (`sim.recorder`).
    pub(super) recorder: super::recorder::RecorderLive,
    /// Injected defects, walk-throughs and the recorder (lane F1).
    pub(super) defects: super::defects_card::DefectsLive,
    /// Devices that behave as a cog says (Simulate > Cogs).
    pub(super) cogs: super::cogs::CogsLive,
    /// The Measure tool: leads, the reading and the readings taken.
    pub(super) measure: super::measure::MeasureLive,
    /// Where the badges of the page are, in page millimetres: `(tag, kind, group, x, y)`. Only
    /// the scene dump reads it, so a QA walk can press a badge by the name of its device.
    pub(super) badge_dump: Vec<(String, &'static str, usize, f64, f64)>,
    /// Breakers, fuses, overload relays and residual current devices acting in time.
    pub(super) protect: super::protect_live::ProtectLive,
    /// Why the last "switch on" left a tripped device off; shown as a flag while it stays so.
    refused: Option<Refused>,
    /// The same state on the cabinet and 3D views.
    pub(super) cabinet: cabinet::CabinetLive,
}

/// A page and the name to show for it.
type PageName = Option<(PageId, String)>;

/// Revision, page, the hand's poles and the solved ones.
type ListKey = (u64, PageId, PoleState, PoleState);

/// What the Operate card shows, remembered against the revision and page it
/// was worked out for (the list also against the poles, since it shows state).
#[derive(Default)]
struct OperateCache {
    list: Option<(ListKey, std::rc::Rc<Vec<Operator>>)>,
    elsewhere: Option<(u64, PageId, PageName)>,
}

impl OperateCache {
    fn list(
        &mut self,
        project: &Project,
        page: PageId,
        hand: &PoleState,
        settled: &PoleState,
    ) -> std::rc::Rc<Vec<Operator>> {
        if let Some(((rev, p, h, ps), list)) = &self.list
            && *rev == project.revision()
            && *p == page
            && h == hand
            && ps == settled
        {
            return list.clone();
        }
        let rest = novo_sim::rest_state(project);
        let list = std::rc::Rc::new(operators_against(project, page, hand, settled, &rest));
        let key = (project.revision(), page, hand.clone(), settled.clone());
        self.list = Some((key, list.clone()));
        list
    }

    fn elsewhere(&mut self, project: &Project, page: PageId) -> PageName {
        if let Some((rev, p, found)) = &self.elsewhere
            && *rev == project.revision()
            && *p == page
        {
            return found.clone();
        }
        let found = operator_page(project, page);
        self.elsewhere = Some((project.revision(), page, found.clone()));
        found
    }
}

/// What "Why?" was asked about. A wire is named by its id and a device by its
/// symbol, since net numbers change whenever the netlist is rebuilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Wire(WireId),
    Symbol(SymbolId),
}

/// A solution for one project revision and one pole state.
pub(super) struct Solved {
    revision: u64,
    poles: PoleState,
    forced: BTreeSet<SymbolId>,
    pub(super) netlist: std::sync::Arc<Netlist>,
    pub(super) settled: Settled,
    /// Output channels a running PLC program has on.
    plc_on: BTreeSet<SymbolId>,
    /// The generation of the injected defects this was solved with.
    defects: u64,
    /// The solution already carries the outputs the cogs set.
    cogs: bool,
    /// Wires an injected defect cut: they are in the drawing and not in `netlist`.
    broken: BTreeMap<WireId, Option<Endpoint>>,
}

impl Solved {
    /// The net whose state a drawn wire shows: `None` is dead.
    pub(super) fn wire_net(&self, wire: &novo_core::Wire) -> Option<NetId> {
        novo_sim::inject::wire_net(&self.netlist, &self.settled.solution, &self.broken, wire)
    }
}

impl LiveView {
    /// What the last solve found energised, for the scene dump: `live coil on <tag>` for each
    /// coil, empty while Live is off or nothing has been solved.
    pub(super) fn energized_tags(&self, project: &Project) -> Vec<String> {
        let (true, Some(solved)) = (self.on, self.solved.as_ref()) else {
            return Vec::new();
        };
        solved
            .settled
            .energized
            .iter()
            .filter_map(|id| project.symbol(*id))
            .filter_map(|s| s.device())
            .filter_map(|d| project.device(d))
            .map(|d| format!("live coil on {}", d.tag))
            .collect()
    }

    /// How each motor runs in the last solution.
    pub(super) fn motor_states(
        &self,
        project: &Project,
    ) -> std::collections::BTreeMap<SymbolId, novo_sim::MotorRun> {
        self.solved
            .as_ref()
            .map(|s| novo_sim::device_states(project, &s.netlist, &s.settled).motors)
            .unwrap_or_default()
    }

    /// Whether two pins of a symbol carry different potentials in the last solution: a load
    /// between them has voltage.
    pub(super) fn is_fed(&self, symbol: SymbolId, a: u16, b: u16) -> bool {
        self.solved.as_ref().is_some_and(|s| {
            let at = |pin| {
                let live = s
                    .settled
                    .solution
                    .of(&s.netlist, Endpoint::pin(symbol, pin));
                live.potential()
            };
            matches!((at(a), at(b)), (Some(a), Some(b)) if a != b)
        })
    }

    /// The netlist and settled poles of the last solution, for the analog analysis.
    pub(super) fn solved_parts(&self) -> Option<(std::sync::Arc<Netlist>, PoleState)> {
        let s = self.solved.as_ref()?;
        Some((s.netlist.clone(), s.settled.poles.clone()))
    }

    /// Lets the protective devices run for `dt` wall-clock seconds on the last solution:
    /// currents through them, residual currents behind them, heat, trips. A tripped device
    /// becomes a `Tripped` defect, so the next solution has its poles open. Returns the
    /// notices to show (what tripped and why).
    pub(super) fn protect_tick(
        &mut self,
        project: &Project,
        analysis: &novo_sim::network::Analysis,
        dt: f64,
    ) -> Vec<String> {
        let Some(solved) = self.solved.as_ref() else {
            return Vec::new();
        };
        self.protect.sync(project, &solved.netlist);
        // A device whose Tripped defect was repaired by hand (the Defects card, a lesson) is
        // reset; a relay that is still hot refuses and trips again.
        let mut notices = Vec::new();
        let tripped: Vec<(DeviceId, String)> = self
            .protect
            .bench
            .guards
            .iter()
            .filter(|g| g.tripped.is_some())
            .map(|g| (g.id, g.tag.clone()))
            .collect();
        for (id, tag) in tripped {
            if self.defects.has(&super::protect_live::trip_defect(&tag)) {
                continue;
            }
            match self.protect.bench.reset(id) {
                Ok(()) => {}
                Err(why) => {
                    self.defects.trip(super::protect_live::trip_defect(&tag));
                    self.protect.refused = Some(format!("{tag}: {why}"));
                }
            }
        }
        let faults = self
            .defects
            .prepared_for(project)
            .map(|p| p.faults().clone())
            .unwrap_or_default();
        let Some(solved) = self.solved.as_ref() else {
            return notices;
        };
        let flows = novo_checks::protection::live::flows(
            project,
            &solved.netlist,
            &solved.settled.solution,
            &solved.settled.poles,
            analysis,
            &faults.earth_paths,
            &faults.load_factor,
            &self.protect.bench,
        );
        self.protect.flows = flows;
        for g in &mut self.protect.bench.guards {
            g.last = self.protect.flows.get(&g.id).copied().unwrap_or_default();
        }
        let Some(sim_dt) = self.protect.take(dt) else {
            return notices;
        };
        let spread = self.protect.spread();
        let step = self.protect.bench.step(&self.protect.flows, sim_dt, spread);
        for id in step.trips {
            let Some(g) = self.protect.bench.guard(id) else {
                continue;
            };
            let (tag, why) = (
                g.tag.clone(),
                g.tripped
                    .as_ref()
                    .map(super::protect_live::trip_text)
                    .unwrap_or_default(),
            );
            self.defects.trip(super::protect_live::trip_defect(&tag));
            self.protect.log.insert(0, format!("{tag}: {why}"));
            self.protect.log.truncate(6);
            self.protect.refused = None;
            // A lesson's hidden fault: that it tripped is evidence, why it tripped is the answer.
            notices.push(if self.defects.any_masked() {
                format!("{tag} tripped")
            } else {
                format!("{tag} tripped: {why}")
            });
        }
        notices
    }

    /// The protective device of `symbol`, when it has tripped.
    fn tripped_guard(&self, project: &Project, symbol: SymbolId) -> Option<DeviceId> {
        let id = project.symbol(symbol)?.device()?;
        self.protect.bench.guard(id)?.tripped.as_ref()?;
        Some(id)
    }

    /// Resets a tripped device by hand (the Reset button, a click on its pole).
    pub(super) fn protect_reset(&mut self, _project: &Project, id: DeviceId) {
        let Some(tag) = self.protect.bench.guard(id).map(|g| g.tag.clone()) else {
            return;
        };
        match self.protect.bench.reset(id) {
            Ok(()) => {
                self.defects.repair(&super::protect_live::trip_defect(&tag));
                self.protect.refused = None;
            }
            Err(why) => self.protect.refused = Some(format!("{tag}: {why}")),
        }
    }

    /// The solution for `project` under the current poles, solved again only
    /// when the drawing or the poles changed.
    pub(super) fn solved(&mut self, project: &Project, dt: f64) -> &Solved {
        self.solved_base(project, dt);
        self.apply_cogs(project, dt);
        self.solved.as_ref().expect("solved above")
    }

    /// Lets the devices that run a cog scan on the solution and puts their
    /// outputs (contact positions, driven terminals) back into it.
    fn apply_cogs(&mut self, project: &Project, dt: f64) {
        if !self.cogs.sync(project) {
            return;
        }
        let Some(solved) = self.solved.as_mut() else {
            return;
        };
        let netlist = solved.netlist.clone();
        let prepared = self.defects.prepared_for(project);
        let (base_project, faults) = match prepared {
            Some(p) => (p.project(project), p.faults().clone()),
            None => (project, novo_sim::Faults::default()),
        };
        let bench = self.cogs.bench_mut();
        if !solved.cogs {
            solved.settled = bench.resolve(
                base_project,
                &netlist,
                &solved.poles,
                &solved.forced,
                &solved.settled.energized,
                &mut self.clock,
                &faults,
            );
        }
        let settled = solved.settled.clone();
        solved.settled = bench.step_on(
            base_project,
            &netlist,
            settled,
            &solved.poles,
            &solved.forced,
            &mut self.clock,
            &faults,
            dt,
        );
        solved.cogs = true;
    }

    fn solved_base(&mut self, project: &Project, dt: f64) -> &Solved {
        // Controller signals first: they set poles the solution below is worked out from.
        self.ctl.drive(project, dt, &mut self.poles, &mut self.plc);
        // Devices with a model (a safety relay, a drive) keep the outputs they have while the
        // circuit is solved: left out, their contacts would read open for one solve, and every
        // contactor behind them would drop out and lose its seal-in.
        let models = self.cogs.sync(project);
        // Before the scan: with a program running it returns early.
        self.defects.tick_loose(dt);
        if self.plc.is_running() {
            // A program is scanning: every frame is a scan, and the circuit
            // is solved again with the outputs it just set.
            let previous = self.solved.take();
            // Injected defects reach the scan: a dead channel, a welded contact, a cut wire.
            // Nothing is copied but an `Arc`: the faulted drawing is borrowed from the set.
            let dt = dt.min(0.1);
            let outputs = |mut faults: novo_sim::Faults, cogs: &super::cogs::CogsLive| {
                if models {
                    let last = previous.as_ref().map(|s| (&*s.netlist, &s.settled));
                    cogs.overlay(&mut faults, last);
                }
                faults
            };
            let (netlist, scanned) = match self.defects.prepare(project) {
                Some(p) => {
                    let netlist = p.netlist().clone();
                    let faults = outputs(p.faults().clone(), &self.cogs);
                    let scanned = self.plc.step(
                        p.project(project),
                        &netlist,
                        &self.poles,
                        &self.forced,
                        dt,
                        &faults,
                    );
                    (netlist, scanned)
                }
                None => {
                    let faults = outputs(novo_sim::Faults::default(), &self.cogs);
                    let netlist = match previous {
                        Some(s)
                            if s.revision == project.revision()
                                && s.netlist.is_current(project) =>
                        {
                            s.netlist
                        }
                        _ => project.netlist(),
                    };
                    let scanned =
                        self.plc
                            .step(project, &netlist, &self.poles, &self.forced, dt, &faults);
                    (netlist, scanned)
                }
            };
            if let Some(settled) = scanned {
                self.solved = Some(Solved {
                    revision: project.revision(),
                    poles: self.poles.clone(),
                    forced: self.forced.clone(),
                    netlist,
                    settled,
                    plc_on: self.plc.outputs_on(),
                    defects: self.defects.generation(),
                    cogs: false,
                    broken: self.defects.broken(project),
                });
                return self.solved.as_ref().expect("set above");
            }
        }
        let defects_on = self.defects.active();
        let changed = self.solved.as_ref().is_none_or(|s| {
            s.revision != project.revision()
                || s.poles != self.poles
                || s.forced != self.forced
                || s.defects != self.defects.generation()
                // A cut wire gives the netlist of a copy of the drawing: the revision above
                // stands in for its currency.
                || !(defects_on || s.netlist.is_current(project))
        });
        let counting = self.solved.as_ref().is_some_and(|s| s.settled.timing);
        let before = self
            .solved
            .as_ref()
            .filter(|_| changed || counting)
            .map(|s| (s.settled.poles.clone(), s.settled.energized.clone()));
        let mut clock_before = None;
        if counting && !changed {
            // A timer is running: time passes and the contacts may follow.
            self.clock.advance(dt);
            self.defects.advance(dt);
            clock_before = Some(self.clock.clone());
            if let Some(s) = self.solved.as_mut() {
                s.settled = match self.defects.settle(
                    project,
                    &s.poles,
                    &s.forced,
                    &s.settled.energized,
                    &mut self.clock,
                ) {
                    Some((_, settled)) => settled,
                    None => settle_timed(
                        project,
                        &s.netlist,
                        &s.poles,
                        &s.forced,
                        &s.settled.energized,
                        &mut self.clock,
                    ),
                };
            }
        } else if changed {
            let mut netlist = project.netlist();
            // The coils that were on stay on while their own contacts feed
            // them, so a seal-in circuit holds after the button is released.
            // A plant that starts from rest does so for the comparison too.
            if self.solved.is_none() {
                self.defects.forget_healthy();
            }
            let held = self
                .solved
                .as_ref()
                .map(|s| s.settled.energized.clone())
                .unwrap_or_default();
            clock_before = Some(self.clock.clone());
            let settled = match self.defects.settle(
                project,
                &self.poles,
                &self.forced,
                &held,
                &mut self.clock,
            ) {
                // Injected defects: the circuit is solved with them in it (a cut wire gives
                // the netlist of the drawing without that wire).
                Some((faulted_net, settled)) => {
                    netlist = faulted_net;
                    settled
                }
                None => settle_timed(
                    project,
                    &netlist,
                    &self.poles,
                    &self.forced,
                    &held,
                    &mut self.clock,
                ),
            };
            self.solved = Some(Solved {
                revision: project.revision(),
                poles: self.poles.clone(),
                forced: self.forced.clone(),
                netlist,
                settled,
                plc_on: BTreeSet::new(),
                defects: self.defects.generation(),
                cogs: false,
                broken: self.defects.broken(project),
            });
        }
        if models && (changed || counting) {
            let held = before.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
            self.resolve_with_models(project, &held, clock_before.clone());
        }
        if let Some(s) = self.solved.as_ref() {
            self.defects.follow(&s.settled.energized, &self.clock);
        }
        if let (Some(before), Some(clock)) = (before, clock_before) {
            self.note_order(project, before, clock);
        }
        self.solved.as_ref().expect("solved above")
    }

    /// Solves the last solution again from the coils that held before it, with the outputs of
    /// the device models in force, and with the clock as it stood then.
    fn resolve_with_models(
        &mut self,
        project: &Project,
        held: &BTreeSet<SymbolId>,
        clock: Option<Clock>,
    ) {
        let Some(solved) = self.solved.as_mut() else {
            return;
        };
        if let Some(clock) = clock {
            self.clock = clock;
        }
        let prepared = self.defects.prepared_for(project);
        let (base_project, faults) = match prepared {
            Some(p) => (p.project(project), p.faults().clone()),
            None => (project, novo_sim::Faults::default()),
        };
        solved.settled = self.cogs.bench_mut().resolve(
            base_project,
            &solved.netlist,
            &solved.poles,
            &solved.forced,
            held,
            &mut self.clock,
            &faults,
        );
        solved.cogs = true;
    }

    /// Adds what just switched to the order list, when something did.
    fn note_order(
        &mut self,
        project: &Project,
        (poles, coils): (PoleState, BTreeSet<SymbolId>),
        mut clock: Clock,
    ) {
        let Some(solved) = self.solved.as_ref() else {
            return;
        };
        if solved.settled.poles == poles && solved.settled.energized == coils {
            return;
        }
        let cogs = &self.cogs;
        let replay =
            |project: &Project, netlist: &Netlist, faults: &novo_sim::Faults, clock: &mut Clock| {
                let mut faults = faults.clone();
                cogs.overlay(&mut faults, Some((netlist, &solved.settled)));
                novo_sim::order::switching_order(
                    project,
                    netlist,
                    &poles,
                    &coils,
                    &solved.poles,
                    &solved.forced,
                    clock,
                    &faults,
                )
            };
        // A planted fault is for the learner to find: no causes are named while one is in.
        let tell_why = !self.defects.any_masked();
        let steps = match self.defects.prepare(project) {
            Some(p) => replay(p.project(project), p.netlist(), p.faults(), &mut clock),
            None => replay(
                project,
                &solved.netlist,
                &novo_sim::Faults::default(),
                &mut clock,
            ),
        };
        self.order
            .push(project, self.pace.stamp(), &steps, &|step| {
                tell_why
                    .then(|| order_card::reason(project, &solved.netlist, &solved.settled, step))
                    .flatten()
            });
    }

    /// One step of the hoist run (`hoist_run`): the circuit settles over `dt` seconds and the
    /// derived motor and lamp states and the energized coils are returned.
    pub(super) fn settle_for_run(
        &mut self,
        project: &Project,
        dt: f64,
    ) -> (novo_sim::DeviceStates, BTreeSet<SymbolId>) {
        let solved = self.solved(project, dt);
        (
            novo_sim::device_states(project, &solved.netlist, &solved.settled),
            solved.settled.energized.clone(),
        )
    }

    /// The coil symbols that are energised in the frame's solution (no clock step).
    pub(super) fn energized_coils(&mut self, project: &Project) -> BTreeSet<SymbolId> {
        self.solved(project, 0.0).settled.energized.clone()
    }

    /// Forgets the last solution: the next frame solves again.
    pub(super) fn invalidate(&mut self) {
        self.solved = None;
    }

    /// The clock timer contacts count on: the program's while it runs.
    pub(super) fn timer_clock(&self) -> &Clock {
        self.plc.clock().unwrap_or(&self.clock)
    }

    /// What a lesson step can read off the live view: the devices whose coil
    /// is energized, the pins that carry a potential, and the devices with a
    /// pole closed (with the pins of each closed pole), all by tag and designation.
    pub(super) fn learn_facts(
        &mut self,
        project: &Project,
    ) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
        let tag_of = |symbol: SymbolId| {
            project
                .pin_designation(PinRef::new(symbol, 0))
                .and_then(|d| d.rsplit_once(':').map(|(tag, _)| tag.to_owned()))
        };
        let solved = self.solved(project, 0.0);
        let coils = solved
            .settled
            .energized
            .iter()
            .filter_map(|s| tag_of(*s))
            .collect();
        // The device's tag for any closed pole, and each closed pole's pins (`-S2:13`), so a
        // lesson can name one pole of a button that also has a break contact.
        // A start button's break contact is closed while nobody presses it: it does not make the
        // button read as closed by its tag, which means its make contact conducts.
        let start_buttons: BTreeSet<String> = project
            .symbols()
            .filter(|s| s.symbol.0.ends_with("/pushbutton_no"))
            .filter_map(|s| tag_of(s.id))
            .collect();
        let mut closed = BTreeSet::new();
        for symbol in project.symbols() {
            for (group, pins) in symbol.pass_through.iter().enumerate() {
                if !solved.settled.poles.is_closed(symbol.id, group) {
                    continue;
                }
                closed.extend(tag_of(symbol.id).filter(|tag| {
                    !(symbol.symbol.0 == "iec/contacts/nc" && start_buttons.contains(tag))
                }));
                closed.extend(
                    pins.iter()
                        .filter_map(|p| project.pin_designation(PinRef::new(symbol.id, *p))),
                );
            }
        }
        let mut pins = BTreeSet::new();
        for symbol in project.symbols() {
            for index in 0..symbol.pins.len() {
                let Ok(pin) = u16::try_from(index) else {
                    continue;
                };
                let live = solved.settled.solution.of(
                    &solved.netlist,
                    Endpoint::Pin {
                        symbol: symbol.id,
                        pin,
                    },
                );
                if !matches!(live, Live::Dead)
                    && let Some(d) = project.pin_designation(PinRef::new(symbol.id, pin))
                {
                    pins.insert(d);
                }
            }
        }
        (coils, pins, closed)
    }

    /// Takes the reading of the Measure tool again if the circuit, the poles, the defects or
    /// the leads changed since it was last worked out.
    pub(super) fn measure_update(&mut self, project: &Project) {
        if !self.measure.ready() {
            self.measure.idle();
            // One lead on a turning motor already shows the phase rotation.
            if self.measure.probes.iter().all(Option::is_none) {
                return;
            }
        }
        self.solved(project, 0.0);
        let Some(solved) = self.solved.as_ref() else {
            return;
        };
        let default = novo_sim::Faults::default();
        let prepared = self.defects.prepared_for(project);
        let (faulted, faults) = match prepared {
            Some(p) => (p.project(project), p.faults()),
            None => (project, &default),
        };
        self.measure.refresh(&super::measure::Bench {
            project: faulted,
            revision: project.revision(),
            netlist: &solved.netlist,
            settled: &solved.settled,
            manual: &self.poles,
            faults,
            forced: &solved.forced,
            defects: self.defects.generation(),
        });
    }

    /// Closes the pole if open and opens it if closed.
    pub(super) fn flip(&mut self, symbol: SymbolId, group: usize) {
        let closed = self.poles.is_closed(symbol, group);
        self.poles.set(symbol, group, !closed);
    }

    /// Works a device by hand: every pole of it (one device, poles joined by its mechanical link)
    /// goes away from rest, or back to rest when the clicked pole was away from it. So a make and
    /// a break contact on one switch change over together. After a per-pole override this puts the
    /// poles back in step.
    pub(super) fn flip_together(&mut self, project: &Project, symbol: SymbolId, group: usize) {
        let rest = novo_sim::rest_state(project);
        let worked = self.poles.is_closed(symbol, group) == rest.is_closed(symbol, group);
        for member in together(project, symbol) {
            for g in 0..project.symbol(member).map_or(0, |s| s.pass_through.len()) {
                self.poles
                    .set(member, g, rest.is_closed(member, g) != worked);
            }
        }
    }

    /// Switches the live view off and drops what it was asking.
    pub(super) fn leave(&mut self) {
        self.on = false;
        self.order.clear();
        self.defects.leave();
        self.protect.leave();
        self.why_mode = false;
        self.why = None;
        self.held = None;
        self.head_height = 0.0;
        self.ramps.clear();
    }

    /// Escape steps back one level: the Why? click mode, then its answer,
    /// then the live view itself.
    pub(super) fn escape(&mut self) {
        if self.why_mode {
            self.why_mode = false;
        } else if self.why.is_some() {
            self.why = None;
        } else {
            self.leave();
        }
    }

    /// After a repair: the circuits that depend on the repaired devices come to rest (their
    /// buttons, hand-switched coils and sealed-in contactors), the rest of the plant keeps
    /// running. A sealed-in line that would pull one of the `proof` coils in by itself rests too.
    /// False when that cannot be told, and the caller rests the whole plant.
    pub(super) fn rest_circuit_of(
        &mut self,
        project: &Project,
        repaired: &[Defect],
        proof: &[&str],
    ) -> bool {
        let devices: Option<Vec<&str>> = repaired.iter().map(Defect::sits_on_device).collect();
        let Some(devices) = devices.filter(|d| !d.is_empty()) else {
            return false;
        };
        if self.solved.is_none() {
            return false;
        }
        self.release(project);
        let Some(solved) = self.solved.as_mut() else {
            return false;
        };
        let Some(mut gone) = novo_sim::inject::resting_after_repair(
            project,
            &self.poles,
            &self.forced,
            &solved.settled.energized,
            &self.clock,
            &devices,
        ) else {
            return false;
        };
        let rest = novo_sim::rest_state(project);
        for name in &devices {
            let Ok(device) = novo_sim::inject::device_by_text(project, name) else {
                continue;
            };
            for symbol in project.symbols_of_device(device) {
                for group in 0..symbol.pass_through.len() {
                    self.poles
                        .set(symbol.id, group, rest.is_closed(symbol.id, group));
                }
            }
        }
        let left: BTreeSet<SymbolId> = solved
            .settled
            .energized
            .difference(&gone)
            .copied()
            .collect();
        let forced: BTreeSet<SymbolId> = self.forced.difference(&gone).copied().collect();
        let Some(sealed) = novo_sim::inject::resting_for_proof(
            project,
            &self.poles,
            &forced,
            &left,
            &self.clock,
            proof,
        ) else {
            return false;
        };
        gone.extend(sealed);
        solved.settled.energized.retain(|coil| !gone.contains(coil));
        self.forced.retain(|coil| !gone.contains(coil));
        self.pushing = None;
        // Solve again from what still holds, whether or not anything else changed.
        solved.defects = u64::MAX;
        true
    }

    /// Puts every pole in the state of a plant at rest.
    pub(super) fn reset_poles(&mut self, project: &Project) {
        self.poles = novo_sim::rest_state(project);
        self.held = None;
        // At rest no coil is in: the last solution would keep a sealed-in contactor pulled in,
        // and a coil switched by hand would stay on.
        self.forced.clear();
        self.pushing = None;
        self.solved = None;
        self.order.clear();
        self.ramps.clear();
    }

    /// What the card says about the last switch that would not come on.
    #[cfg(test)]
    pub(in crate::app) fn refused_text(&self) -> Option<&str> {
        self.refused.as_ref().map(|r| r.text.as_str())
    }

    /// Whether a push button is held down right now.
    #[cfg(test)]
    pub(super) fn hold_is_down(&self) -> bool {
        self.held.is_some()
    }

    /// A pushbutton goes down: its poles switch to the opposite of the
    /// pressed pole until [`release`](Self::release).
    pub(super) fn press(&mut self, project: &Project, symbol: SymbolId, group: usize) {
        if self.held.is_none() {
            self.held = Some((symbol, self.poles.clone()));
            self.flip_together(project, symbol, group);
        }
    }

    /// The pushbutton is away from rest without being held down: it was latched by Shift+click.
    pub(super) fn latched(&self, project: &Project, symbol: SymbolId) -> bool {
        if self.held.is_some() {
            return false;
        }
        let rest = novo_sim::rest_state(project);
        together(project, symbol).into_iter().any(|member| {
            (0..project.symbol(member).map_or(0, |s| s.pass_through.len()))
                .any(|g| self.poles.is_closed(member, g) != rest.is_closed(member, g))
        })
    }

    /// The pushbutton comes back up and its poles with it.
    pub(super) fn release(&mut self, project: &Project) {
        if let Some((symbol, before)) = self.held.take() {
            for member in together(project, symbol) {
                for group in 0..project.symbol(member).map_or(0, |s| s.pass_through.len()) {
                    self.poles
                        .set(member, group, before.is_closed(member, group));
                }
            }
        }
    }
}

/// A red problem triangle on every pin whose conductor was broken on the Defects card. The
/// wire stays coloured, because it is still live from its other end up to the break.
fn paint_breaks(
    ctx: &egui::Context,
    canvas: egui::Rect,
    to_screen: &impl Fn(egui::Vec2) -> egui::Pos2,
    project: &Project,
    page: PageId,
    breaks: &[&str],
) {
    if breaks.is_empty() {
        return;
    }
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("live_breaks"),
        ))
        .with_clip_rect(canvas);
    let palette = novo_theme::Palette::of_ctx(ctx);
    for at in break_points(project, page, breaks) {
        novo_theme::widgets::flag_triangle(&painter, to_screen(at), 18.0, true, false, palette);
    }
}

/// Where on `page` the pins named in `breaks` sit, in drawing coordinates.
pub(super) fn break_points(project: &Project, page: PageId, breaks: &[&str]) -> Vec<egui::Vec2> {
    breaks
        .iter()
        .filter_map(|at| novo_sim::inject::pin_endpoints(project, at).ok())
        .flatten()
        .filter(|end| match end {
            novo_core::Endpoint::Pin { symbol, .. } => {
                project.symbol(*symbol).is_some_and(|s| s.page == page)
            }
            _ => false,
        })
        .filter_map(|end| project.endpoint_position(end))
        .map(|p| egui::vec2(p.x as f32, p.y as f32))
        .collect()
}
/// Extra room between two rows of operating buttons.
const HOLD_ROW_GAP: f32 = 6.0;

/// One row per device to work by hand: a button to hold, or one to click.
fn operate_rows(
    ui: &mut egui::Ui,
    operators: &[Operator],
    tripped: &BTreeSet<SymbolId>,
    latched: &BTreeSet<SymbolId>,
    pressed: &mut Option<(SymbolId, usize)>,
    clicked: &mut Option<(SymbolId, usize, bool)>,
) {
    for (row, op) in operators.iter().enumerate() {
        // Two hold buttons right under each other are easy to mix up: a wrong one pressed
        // in a fault lesson reads as the fault.
        if row > 0 {
            ui.add_space(HOLD_ROW_GAP);
        }
        let response = ui
            .horizontal(|ui| {
                // The device name alone (-S1); the full tag is in the hover.
                let short = match op.label.rsplit_once('-') {
                    Some((_, name)) if !name.is_empty() => format!("-{name}"),
                    _ => op.label.clone(),
                };
                ui.label(short)
                    .on_hover_text(format!("{} · {} · {}", op.label, op.kind, op.state));
                // An explicit id: an id from the widget count shifts
                // when the lines above change, which drops a held press.
                let button = ui
                    .scope_builder(
                        egui::UiBuilder::new()
                            .id(egui::Id::new(("live_operate_button", op.symbol))),
                        |ui| {
                            // Click and drag: a plain click sense stops counting
                            // as pressed after egui's click delay (0.8 s), so a
                            // button held longer would spring back early.
                            ui.add(
                                egui::Button::new(if tripped.contains(&op.symbol) {
                                    "Reset and switch on"
                                } else {
                                    op.action
                                })
                                .selected(op.active)
                                .sense(egui::Sense::click_and_drag()),
                            )
                        },
                    )
                    .inner;
                if op.active {
                    ui.weak(if tripped.contains(&op.symbol) {
                        "tripped"
                    } else {
                        if latched.contains(&op.symbol) {
                            "latched"
                        } else {
                            op.state
                        }
                    });
                } else if !op.purpose.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(&op.purpose).weak()).truncate());
                }
                button
            })
            .inner;
        let tip = if op.momentary {
            "Hold the mouse button down; it springs back when you let go. Shift+click keeps it held"
        } else {
            "Click to switch; it stays until you click again"
        };
        let response = response.on_hover_text(tip);
        let shift = ui.input(|i| i.modifiers.shift);
        if op.momentary && shift {
            // Latched, every contact together, until it is Shift+clicked again.
            if response.clicked() {
                *clicked = Some((op.symbol, 0, true));
            }
        } else if op.momentary {
            // `clicked` too: a tap inside one frame is never seen held.
            if response.is_pointer_button_down_on() || response.clicked() {
                *pressed = Some((op.symbol, 0));
            }
        } else if response.clicked() {
            *clicked = Some((op.symbol, 0, true));
        }
    }
}

/// A click on a contact badge works every contact of the device, with Shift this one only.
/// A pushbutton has one actuator, so Shift+click latches all of its contacts.
pub(super) fn flips_every_contact(project: &Project, symbol: SymbolId, shift: bool) -> bool {
    !shift || is_momentary(project, symbol)
}

/// The symbols that switch together with `symbol`: the ones drawn for the
/// same device from the same library symbol (the three single-pole halves of
/// a breaker, joined by its mechanical link), and the contact blocks of a
/// hand-operated device drawn as plain contacts, `symbol` itself first.
pub(super) fn together(project: &Project, symbol: SymbolId) -> Vec<SymbolId> {
    let Some(this) = project.symbol(symbol) else {
        return vec![symbol];
    };
    let mut members = vec![symbol];
    if let Some(device) = this.device() {
        let drawn = project.symbols_of_device(device);
        // A push button or switch drawn with one more contact block elsewhere (the stop button in
        // two coil rungs) is still one device: its contact blocks are drawn as plain contacts and
        // move with it, whichever of its drawings is clicked.
        let by_hand = drawn.iter().any(|s| s.symbol.0.contains("/operators/"));
        let moves = |s: &novo_core::SymbolInstance| {
            s.symbol.0.contains("/operators/") || s.symbol.0.contains("/contacts/")
        };
        members.extend(
            drawn
                .into_iter()
                .filter(|s| {
                    s.id != symbol
                        && !s.pass_through.is_empty()
                        && (s.symbol == this.symbol || (by_hand && moves(this) && moves(s)))
                })
                .map(|s| s.id),
        );
    }
    members
}

/// A pushbutton or foot switch: it springs back when let go. Its second contact block drawn
/// elsewhere as a plain contact is the same button and springs back too.
pub(super) fn is_momentary(project: &Project, symbol: SymbolId) -> bool {
    together(project, symbol).into_iter().any(|member| {
        project
            .symbol(member)
            .is_some_and(|s| novo_sim::explain::is_pushbutton_key(&s.symbol.0))
    })
}

/// A fuse is not a switch: a click on its dot only picks it, a double-click pulls it or puts it
/// back (walk B5-69: picking a fuse for a lesson step switched the supply off unnoticed).
pub(super) fn is_fuse(project: &Project, symbol: SymbolId) -> bool {
    project.symbol(symbol).is_some_and(|s| {
        let name = s.symbol.0.rsplit('/').next().unwrap_or_default();
        name.starts_with("fuse")
    })
}

/// One wire of the page and what it carries.
pub(super) struct LitWire {
    pub id: WireId,
    pub net: Option<NetId>,
    pub points: Vec<egui::Vec2>,
    pub live: Live,
}

/// The wires of `page` as world polylines (mm) with their live state.
pub(super) fn lit_wires(project: &Project, page: PageId, solved: &Solved) -> Vec<LitWire> {
    project
        .wires()
        .filter(|w| w.page == page)
        .filter_map(|w| {
            let a = project.endpoint_position(w.from)?;
            let b = project.endpoint_position(w.to)?;
            let mut points = vec![egui::vec2(a.x as f32, a.y as f32)];
            points.extend(w.route.iter().map(|p| egui::vec2(p.x as f32, p.y as f32)));
            points.push(egui::vec2(b.x as f32, b.y as f32));
            let net = solved.wire_net(w);
            let live = net.map_or(Live::Dead, |n| solved.settled.solution.net(n).clone());
            // No current runs through a broken wire: it takes a colour, not a place on a path.
            let net = net.filter(|_| !solved.broken.contains_key(&w.id));
            Some(LitWire {
                id: w.id,
                net,
                points,
                live,
            })
        })
        .collect()
}

/// Distance in screen points from `p` to the segment `a`-`b`.
fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((p - a).dot(ab)) / len2).clamp(0.0, 1.0)
    };
    (a + ab * t).distance(p)
}

/// A switched pole of the page, for its badge.
pub(super) struct PoleBadge {
    pub symbol: SymbolId,
    pub group: usize,
    /// Page position (mm) halfway between the pole's pins.
    pub at: egui::Vec2,
    pub closed: bool,
    /// The poles of this symbol are not all in the same state (a per-pole override).
    pub mixed: bool,
    /// The pins are one above the other: the symbol's texts (tag, cross reference) start
    /// just right of the line between them.
    pub vertical: bool,
}

/// Where a pole badge is painted when its click target is centred at `target`.
pub(super) fn badge_paint_centre(target: egui::Pos2, vertical: bool) -> egui::Pos2 {
    let lean = if vertical { BADGE_LEAN } else { 0.0 };
    target - egui::vec2(lean, 0.0)
}

pub(super) fn pole_badges(project: &Project, page: PageId, poles: &PoleState) -> Vec<PoleBadge> {
    let rest = novo_sim::rest_state(project);
    let mut badges = Vec::new();
    for symbol in project.symbols().filter(|s| s.page == page) {
        // In step means all at rest or all away from it: a make and a break contact differ.
        let (mut worked_poles, mut all_poles) = (0, 0);
        for member in together(project, symbol.id) {
            let n = project.symbol(member).map_or(0, |m| m.pass_through.len());
            all_poles += n;
            worked_poles += (0..n)
                .filter(|&g| poles.is_closed(member, g) != rest.is_closed(member, g))
                .count();
        }
        let mixed = worked_poles != 0 && worked_poles != all_poles;
        for (group, pins) in symbol.pass_through.iter().enumerate() {
            let at: Vec<_> = pins
                .iter()
                .filter_map(|&p| symbol.pin_position(p))
                .collect();
            if at.len() < 2 {
                continue;
            }
            let n = at.len() as f64;
            let x = at.iter().map(|p| p.x).sum::<f64>() / n;
            let y = at.iter().map(|p| p.y).sum::<f64>() / n;
            let vertical = at.iter().all(|p| (p.x - x).abs() < 0.01);
            badges.push(PoleBadge {
                vertical,
                symbol: symbol.id,
                group,
                at: egui::vec2(x as f32, y as f32),
                closed: poles.is_closed(symbol.id, group),
                mixed,
            });
        }
    }
    badges
}

/// A hand-operated device for the Operate list.
pub(super) struct Operator {
    /// The first symbol of the device; the others follow it.
    pub symbol: SymbolId,
    pub label: String,
    pub kind: &'static str,
    /// What the state is in words.
    pub state: &'static str,
    /// What the button does when used.
    pub action: &'static str,
    pub momentary: bool,
    /// Away from its rest position.
    pub active: bool,
    /// The device's description ("Start"), shown beside the button so two buttons in a
    /// narrow card are told apart. Empty when it has none.
    pub purpose: String,
}

/// The push buttons, selectors, emergency stops and breakers of the page that
/// no coil drives, one row per device, in tag order.
pub(super) fn operators(project: &Project, page: PageId, poles: &PoleState) -> Vec<Operator> {
    operators_against(project, page, poles, poles, &novo_sim::rest_state(project))
}

/// Draws the poles of a contactor or relay as its coil works them, so that one pole that
/// disagrees with the others (welded or stuck) does not stand out.
pub(super) fn hide_split_poles(
    project: &Project,
    badges: &mut [PoleBadge],
    driven: &BTreeSet<SymbolId>,
    energized: &BTreeSet<SymbolId>,
) {
    let rest = novo_sim::rest_state(project);
    for badge in badges
        .iter_mut()
        .filter(|b| b.mixed && driven.contains(&b.symbol))
    {
        let device = project.symbol(badge.symbol).and_then(|s| s.device());
        let pulled = energized
            .iter()
            .any(|&c| project.symbol(c).and_then(|s| s.device()) == device);
        badge.closed = rest.is_closed(badge.symbol, badge.group) != pulled;
        badge.mixed = false;
    }
}

/// What the card and a hovered wire say while a metering lesson keeps the live colours off.
pub(super) const COLOURS_OFF: &str =
    "Live colours are off in this lesson: a plain wire is not proven dead. Meter it.";

/// Puts the contacts of `devices` in `shown` where a healthy plant with the same coils in
/// would have them, so a hidden fault in one of them is not drawn.
fn draw_as_commanded(
    project: &Project,
    shown: &mut PoleState,
    devices: &[&str],
    hand: &PoleState,
    forced: &BTreeSet<SymbolId>,
    energized: &BTreeSet<SymbolId>,
    clock: &Clock,
) {
    let devices: BTreeSet<_> = devices
        .iter()
        .filter_map(|tag| novo_sim::inject::device_by_text(project, tag).ok())
        .collect();
    if devices.is_empty() {
        return;
    }
    let healthy = settle_timed(
        project,
        &project.netlist(),
        hand,
        forced,
        energized,
        &mut clock.clone(),
    );
    for symbol in project.symbols() {
        if symbol.device().is_some_and(|d| devices.contains(&d)) {
            for group in 0..symbol.pass_through.len() {
                shown.set(symbol.id, group, healthy.poles.is_closed(symbol.id, group));
            }
        }
    }
}

/// `settled` with the contacts of hand buttons and switches put as the person left them, so
/// that a defect in one of them is not drawn. Breakers keep what they did, except one of
/// `burnt` (a hidden contact that does not close): its handle stands as it was left.
fn handle_poles(
    project: &Project,
    page: PageId,
    hand: &PoleState,
    settled: &PoleState,
    burnt: &[&str],
) -> PoleState {
    let burnt: BTreeSet<_> = burnt
        .iter()
        .filter_map(|tag| novo_sim::inject::device_by_text(project, tag).ok())
        .collect();
    let mut shown = settled.clone();
    for op in operators(project, page, hand) {
        let device = project.symbol(op.symbol).and_then(|s| s.device());
        if op.kind == "breaker" && !device.is_some_and(|d| burnt.contains(&d)) {
            continue;
        }
        for member in together(project, op.symbol) {
            for group in 0..project.symbol(member).map_or(0, |s| s.pass_through.len()) {
                shown.set(member, group, hand.is_closed(member, group));
            }
        }
    }
    shown
}

/// [`operators`] with the rest state worked out by the caller, so a scan over
/// many pages computes it once. `hand` is where the person left each handle and
/// button, `settled` what the contacts do with any defect in them: a button
/// whose contact is burnt is not "pressed" (B5-11), while a tripped breaker's
/// handle does show off.
fn operators_against(
    project: &Project,
    page: PageId,
    hand: &PoleState,
    settled: &PoleState,
    rest: &PoleState,
) -> Vec<Operator> {
    use novo_sim::explain::{HandKind, hand_kind};
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for s in project.symbols().filter(|s| s.page == page) {
        let key = s.symbol.0.as_str();
        if s.pass_through.is_empty()
            || s.device().is_none()
            || !(key.contains("/operators/")
                || matches!(
                    hand_kind(key),
                    HandKind::Protective | HandKind::EmergencyStop
                ))
        {
            continue;
        }
        // A contact a coil drives is not operated by hand.
        if s.device().is_some_and(|d| {
            project
                .symbols_of_device(d)
                .iter()
                .any(|m| novo_sim::is_coil(m))
        }) {
            continue;
        }
        let first = together(project, s.id)[0];
        if s.device().is_some_and(|d| !seen.insert(d)) {
            continue;
        }
        let kind = hand_kind(key);
        // A tripped breaker's handle shows it; a blown cartridge looks like a good one, so a
        // fuse's row follows the hand and cannot give a planted fault away (walk PC2-200).
        let fuse = is_fuse(project, s.id);
        let poles = if kind == HandKind::Protective && !fuse {
            settled
        } else {
            hand
        };
        let active = together(project, s.id).iter().any(|&m| {
            (0..project.symbol(m).map_or(0, |x| x.pass_through.len()))
                .any(|g| poles.is_closed(m, g) != rest.is_closed(m, g))
        });
        let (kind_text, state, action) = match (kind, active) {
            (HandKind::Protective, false) if fuse => ("fuse", "fitted", "Pull"),
            (HandKind::Protective, true) if fuse => ("fuse", "pulled", "Put back"),
            (HandKind::Pushbutton, false) => ("push button", "released", "Hold to press"),
            (HandKind::Pushbutton, true) => ("push button", "pressed", "Hold to press"),
            (HandKind::EmergencyStop, false) => ("emergency stop", "released", "Press in"),
            (HandKind::EmergencyStop, true) => ("emergency stop", "pressed in", "Release"),
            (HandKind::Protective, false) => ("breaker", "on", "Switch off"),
            (HandKind::Protective, true) => ("breaker", "off", "Switch on"),
            (HandKind::Switch, false) => ("switch", "at rest", "Operate"),
            (HandKind::Switch, true) => ("switch", "operated", "Return"),
        };
        out.push(Operator {
            symbol: first,
            label: symbol_name(project, s.id),
            kind: kind_text,
            state,
            action,
            momentary: kind == HandKind::Pushbutton,
            active,
            purpose: s
                .device()
                .and_then(|d| project.device(d))
                .map(|d| d.description.trim().to_owned())
                .unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// The other page to go to for the push buttons, with the name to show for it ("2 Control
/// circuit"): the one that draws the most coils of the devices whose contacts are on this page,
/// else the first page in page order that has a button.
pub(super) fn operator_page(project: &Project, current: PageId) -> Option<(PageId, String)> {
    let rest = novo_sim::rest_state(project);
    let here: BTreeSet<DeviceId> = project
        .symbols()
        .filter(|s| s.page == current)
        .filter_map(|s| s.device())
        .collect();
    let coils_of_here = |page: PageId| {
        project
            .symbols()
            .filter(|s| s.page == page && is_coil(s))
            .filter(|s| s.device().is_some_and(|d| here.contains(&d)))
            .count()
    };
    project
        .pages_in_order()
        .into_iter()
        .filter(|p| p.id != current)
        .filter(|p| {
            operators_against(project, p.id, &rest, &rest, &rest)
                .iter()
                .any(|o| o.momentary)
        })
        // The first of the best, so page order settles a tie.
        .min_by_key(|p| std::cmp::Reverse(coils_of_here(p.id)))
        .map(|p| {
            let name = if p.title.is_empty() {
                p.name.clone()
            } else {
                format!("{} {}", p.name, p.title)
            };
            (p.id, name)
        })
}

/// A coil of the page, for its badge.
pub(super) struct CoilBadge {
    pub symbol: SymbolId,
    pub at: egui::Vec2,
    pub on: bool,
    /// A PLC digital output rather than a coil.
    pub output: bool,
}

/// The coils of the page and the PLC outputs, which are switched by hand
/// just the same.
pub(super) fn coil_badges(
    project: &Project,
    page: PageId,
    energized: &BTreeSet<SymbolId>,
    forced: &BTreeSet<SymbolId>,
) -> Vec<CoilBadge> {
    project
        .symbols()
        .filter(|s| s.page == page)
        .filter_map(|s| {
            if is_coil(s) {
                let a = s.pin_position(0)?;
                let b = s.pin_position(1)?;
                Some(CoilBadge {
                    symbol: s.id,
                    at: egui::vec2(((a.x + b.x) / 2.0) as f32, ((a.y + b.y) / 2.0) as f32),
                    on: energized.contains(&s.id),
                    output: false,
                })
            } else if is_plc_output(s) {
                let a = s.pin_position(0)?;
                Some(CoilBadge {
                    symbol: s.id,
                    at: egui::vec2(a.x as f32, (a.y - 5.0) as f32),
                    on: forced.contains(&s.id),
                    output: true,
                })
            } else {
                None
            }
        })
        .collect()
}

/// The PLC inputs of the page with their pin positions, and whether the pin
/// carries a potential.
pub(super) fn input_marks(
    project: &Project,
    page: PageId,
    seen: &BTreeSet<SymbolId>,
) -> Vec<(egui::Vec2, bool)> {
    project
        .symbols()
        .filter(|s| s.page == page && is_plc_input(s))
        .filter_map(|s| {
            let a = s.pin_position(0)?;
            Some((egui::vec2(a.x as f32, a.y as f32), seen.contains(&s.id)))
        })
        .collect()
}

/// Where the lit horns, buzzers and valves of the page are, for a glow.
pub(super) fn load_glows(
    project: &Project,
    page: PageId,
    netlist: &Netlist,
    solution: &Solution,
) -> Vec<(SymbolId, egui::Vec2)> {
    let on = loads_on(project, netlist, solution);
    project
        .symbols()
        .filter(|s| s.page == page && is_load(s) && on.contains(&s.id))
        // Lamps and motors are animated by live_anim; the rest still glow.
        .filter(|s| !is_lamp(s) && !is_motor(s))
        .filter_map(|s| {
            let points: Vec<_> = (0..s.pins.len())
                .filter_map(|pin| s.pin_position(pin as u16))
                .collect();
            if points.is_empty() {
                return None;
            }
            let n = points.len() as f64;
            let x = points.iter().map(|p| p.x).sum::<f64>() / n;
            let y = points.iter().map(|p| p.y).sum::<f64>() / n;
            Some((s.id, egui::vec2(x as f32, y as f32)))
        })
        .collect()
}

/// How a potential is drawn: its kind first, then its name for the line
/// conductors, so L1, L2 and L3 stay apart.
pub(super) fn potential_color(potential: &Potential) -> egui::Color32 {
    let palette = *crate::theme::potentials();
    let color = |c| novo_theme::canvas::to_color32(c);
    match potential.kind {
        PotentialKind::ProtectiveEarth => color(palette.protective_earth),
        PotentialKind::Pen => color(palette.pen),
        PotentialKind::Neutral => color(palette.neutral),
        PotentialKind::DcPositive => color(palette.dc_positive),
        PotentialKind::DcNegative => color(palette.dc_negative),
        PotentialKind::Line | PotentialKind::Signal => {
            let slot = novo_sim::phase_number(&potential.name).map_or_else(
                || potential.name.bytes().map(usize::from).sum::<usize>(),
                |d| d.saturating_sub(1) as usize,
            ) % palette.line.len();
            color(palette.line[slot])
        }
    }
}

/// What the legend lists: each potential reaching the page, with how many
/// nets of it, and the nets where potentials meet.
#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Legend {
    pub carried: BTreeMap<PotentialId, usize>,
    pub shorted: usize,
}

pub(super) fn legend(
    wires: &[LitWire],
    project: &Project,
    page: PageId,
    solved: &Solved,
) -> Legend {
    let mut seen: Vec<NetId> = Vec::new();
    let mut legend = Legend::default();
    for wire in project.wires().filter(|w| w.page == page) {
        let Some(net) = solved.wire_net(wire) else {
            continue;
        };
        if seen.contains(&net) {
            continue;
        }
        seen.push(net);
        match solved.settled.solution.net(net) {
            Live::Dead => {}
            Live::Carries(p) => *legend.carried.entry(*p).or_default() += 1,
            Live::Shorted(_) => legend.shorted += 1,
        }
    }
    let _ = wires;
    legend
}

/// What the tooltip of a hovered wire says. A lit wire never says "0 V" (a net
/// the analysis has no source model for reads that), and a dead one never says
/// a voltage: "Carries nothing · 24.0 V DC" contradicted itself (B7-583).
fn wire_tip<C>(
    live: &Live,
    colors: &BTreeMap<PotentialId, (String, C)>,
    reading: Option<String>,
    on_path: bool,
) -> String {
    let text = match live {
        Live::Dead => "Carries nothing".to_string(),
        Live::Carries(p) => format!("Carries {}", colors.get(p).map_or("?", |c| c.0.as_str())),
        Live::Shorted(ps) => format!(
            "Short: {}",
            ps.iter()
                .filter_map(|p| colors.get(p).map(|c| c.0.as_str()))
                .collect::<Vec<_>>()
                .join(" meets ")
        ),
    };
    let reading = reading.filter(|r| match live {
        Live::Carries(_) => r != "0 V",
        Live::Dead => r == "0 V",
        Live::Shorted(_) => true,
    });
    match (on_path, reading, live) {
        (true, Some(r), _) => format!("{text} · on a current path · {r}"),
        (true, None, _) => format!("{text} · on a current path"),
        (false, Some(_), Live::Shorted(_)) | (false, None, _) => text,
        (false, Some(r), _) => format!("{text} · {r}"),
    }
}

/// The status-bar line when Live switches on: it names only what exists, so
/// it never points at pole badges or buttons the page does not have.
fn live_status(supply: bool, badges: bool) -> &'static str {
    match (supply, badges) {
        (false, _) => {
            "Live potentials: no supply is defined yet. Place a feed or add the supply circuit from the Live card"
        }
        (true, true) => {
            "Live potentials: the plant starts at rest, break contacts closed. Click a pole badge to switch the device, hold a pushbutton to press it"
        }
        (true, false) => {
            "Live potentials: the plant starts at rest. This page has no switched contacts; use Why? to ask about a wire or a device"
        }
    }
}

/// The status line when Live switches on over the plate or the 3D view.
const CABINET_STATUS: &str = "Live potentials: wires take the colour of what they carry, devices are on, live or off. Work the buttons and switches on the Live card";

/// What one frame of the live view works out and then draws and shows.
struct Snap {
    page: PageId,
    viewport: novo_canvas::Viewport,
    dt: f64,
    timing: Option<f64>,
    wires: Vec<LitWire>,
    legend: Legend,
    /// Live colours are off (a metering lesson with a hidden fault).
    blind: bool,
    badges: Vec<PoleBadge>,
    driven: BTreeSet<SymbolId>,
    energized: BTreeSet<SymbolId>,
    coils: Vec<CoilBadge>,
    inputs: Vec<(egui::Vec2, bool)>,
    colors: BTreeMap<PotentialId, (String, egui::Color32)>,
    states: novo_sim::DeviceStates,
    poles: PoleState,
    /// `poles` as the dots show them: what the contact blades are drawn from.
    drawn: PoleState,
    story: Option<String>,
    supply: bool,
    live_flags: Vec<novo_flags::Flag>,
    answer: Option<novo_sim::explain::Answer>,
    path_nets: BTreeSet<NetId>,
    break_symbols: BTreeSet<SymbolId>,
    answer_dead: bool,
    analysis: novo_sim::network::Analysis,
    glows: Vec<(SymbolId, egui::Vec2)>,
    flow: BTreeSet<NetId>,
    timers: BTreeMap<SymbolId, novo_sim::TimerProgress>,
    names: BTreeMap<SymbolId, String>,
    soft: Vec<SymbolId>,
    drives: Vec<SymbolId>,
    standing: Vec<SymbolId>,
    psu: Vec<novo_sim::psu::SupplyLoad>,
}

/// What the badges and the card found under the pointer this frame.
#[derive(Default)]
struct Hands {
    clicked: Option<(SymbolId, usize, bool)>,
    pressed: Option<(SymbolId, usize)>,
    /// The press or click above came from a button on the card, not from the drawing.
    from_card: bool,
    coil_clicked: Option<(SymbolId, bool)>,
    /// The mouse button is down on this coil.
    coil_down: Option<SymbolId>,
    /// A badge that only picks its device (a fuse).
    picked: Option<SymbolId>,
    pole_rect: Option<egui::Rect>,
    coil_rect: Option<egui::Rect>,
    output_rect: Option<egui::Rect>,
    asked: Option<Target>,
    animating: bool,
}

/// What the card asked for this frame.
#[derive(Default)]
struct CardOut {
    leave: bool,
    open_all: bool,
    open_plc: bool,
    open_controller: bool,
    open_protection: bool,
    open_motor: Option<SymbolId>,
    toggle_why: bool,
    toggle_measure: bool,
    toggle_recorder: bool,
    measure_rect: Option<egui::Rect>,
    reset_rect: Option<egui::Rect>,
    toggle_flow: bool,
    flow_rect: Option<egui::Rect>,
    clear_why: bool,
    follow: Option<SymbolId>,
    go_to: Option<PageId>,
    place_feed: bool,
    add_supply: bool,
    head_seen: f32,
    card_rect: Option<egui::Rect>,
    flag_click: Option<(novo_flags::FlagId, egui::Pos2)>,
    plc_running: bool,
}

/// Maps a point of the page to the screen, for the viewport of the canvas.
fn to_screen_fn(
    viewport: novo_canvas::Viewport,
    canvas: egui::Rect,
) -> impl Fn(egui::Vec2) -> egui::Pos2 {
    move |p: egui::Vec2| {
        let s = viewport.world_to_screen(novo_canvas::Vec2::new(p.x, p.y));
        canvas.min + egui::vec2(s.x, s.y)
    }
}

impl NovoApp {
    /// Shift+L: the live potentials view on or off.
    pub(super) fn toggle_live(&mut self) {
        self.wb.live.on ^= true;
        self.wb.live.head_height = 0.0;
        if self.wb.live.on {
            if let Some(doc) = self.backend.document() {
                self.wb.live.reset_poles(doc.project());
            }
            self.wb.live.cogs.reset();
            self.wb.live.recorder.restart();
            self.wb.live.pace = Default::default();
            self.tour_tick("live");
            let (supply, badges) = match (self.current_page, self.backend.document()) {
                (Some(page), Some(doc)) => {
                    let project = doc.project();
                    let solved = self.wb.live.solved(project, 0.0);
                    (
                        novo_sim::explain::has_supply(&solved.netlist),
                        !pole_badges(project, page, &solved.settled.poles).is_empty(),
                    )
                }
                _ => (true, true),
            };
            let status = match self.workspace() {
                Workspace::Cabinet | Workspace::View3d => CABINET_STATUS,
                _ => live_status(supply, badges),
            };
            self.message(Level::Info, status);
        }
    }

    /// `sim.why`: switches the live view on if it is off and waits for a
    /// click on a wire or a device.
    pub(super) fn ask_why(&mut self) {
        if !self.wb.live.on {
            self.toggle_live();
        }
        self.wb.live.why_mode = true;
        self.put_tool_away();
        self.message(
            Level::Info,
            "Click a wire or a device to see why it is lit or dead",
        );
    }

    /// Hands the canvas the wire looks of the live view (none when it is off).
    pub(super) fn light_wires(&mut self, looks: HashMap<WireId, WireLook>) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        if let Some(view) = self.canvas.schematic() {
            view.set_wire_looks(doc.project(), looks);
        }
    }

    /// Paints the live view over the canvas and shows its card and badges.
    pub(super) fn live_view(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        self.keep_text_off(Vec::new());
        if !self.wb.live.on {
            // The EMC net class overlay lights the wires itself.
            if !self.wb.emc_sch.on {
                self.light_wires(HashMap::new());
            }
            return;
        }
        self.live_escape(ctx);
        if !self.wb.live.on {
            // The EMC net class overlay lights the wires itself.
            if !self.wb.emc_sch.on {
                self.light_wires(HashMap::new());
            }
            return;
        }
        self.live_one_tool();
        let Some(snap) = self.live_snapshot(ctx) else {
            return;
        };
        self.live_dump_badges(&snap);
        let leads = self
            .backend
            .document()
            .filter(|_| self.wb.live.measure.on)
            .map(|doc| self.wb.live.measure.leads(doc.project(), snap.page))
            .unwrap_or_default();
        self.keep_text_off(
            snap.badges
                .iter()
                .map(|b| (b.at, BADGE + BADGE_LEAN))
                .chain(snap.coils.iter().map(|b| (b.at, COIL_CLEAR)))
                .chain(leads.iter().map(|l| (l.1, super::measure::LEAD + 1.0)))
                .collect(),
        );
        let animating = self.live_paint_devices(ctx, canvas, &snap);
        self.live_wire_looks(&snap);
        self.live_flow_marks(ctx, canvas, &snap);
        self.live_wire_hover(ctx, canvas, &snap);
        let (asked, alt) = self.live_ask_why(ctx, canvas, &snap);
        {
            let to_screen = to_screen_fn(snap.viewport, canvas);
            let badge_points: Vec<egui::Pos2> = snap
                .badges
                .iter()
                .map(|b| to_screen(b.at))
                .chain(snap.coils.iter().map(|b| to_screen(b.at)))
                .collect();
            self.live_measure_pick(ctx, canvas, &to_screen, snap.page, &badge_points);
        }
        // While asking why, the badges only show: a click on one explains its
        // device instead of operating it.
        let explaining = self.wb.live.why_mode || alt;
        let mut hands = Hands {
            asked,
            animating,
            ..Hands::default()
        };
        self.live_badges(ctx, canvas, &snap, explaining, &mut hands);
        if !explaining {
            self.live_symbol_press(ctx, canvas, &snap, &mut hands);
        }
        let out = self.live_card(ctx, canvas, &snap, &mut hands);
        self.live_apply(ctx, canvas, &snap, out, hands);
        self.recorder_window(ctx, canvas);
    }

    /// The badges at these places of the page (mm), each with its radius on screen: enlarged text of
    /// the drawing steps aside for them from the next frame on (B7-53).
    fn keep_text_off(&mut self, badges: Vec<(egui::Vec2, f32)>) {
        if let Some(view) = self.canvas.schematic() {
            view.canvas.badges = badges
                .into_iter()
                .map(|(b, radius)| (novo_canvas::vec2(b.x, b.y), radius))
                .collect();
        }
    }

    /// One thing at a time has the pointer: taking a drawing tool closes the meter and drops the
    /// Why? question. Before, the tool was lit and said "Click a pin to start", but every click
    /// went to the meter (walk B7-56).
    fn live_one_tool(&mut self) {
        let in_hand = self
            .canvas
            .schematic_ref()
            .is_some_and(|v| match v.editor.tool() {
                novo_editor::Tool::Select | novo_editor::Tool::Move(_) => false,
                // A press on a pin starts a wire with nothing in hand.
                novo_editor::Tool::Wire(w) => !(w.drag || w.picked || w.pull),
                _ => true,
            });
        let taken = in_hand && !self.wb.live.had_tool;
        self.wb.live.had_tool = in_hand;
        self.wb.live.tool_closed_meter &= in_hand;
        if !taken {
            return;
        }
        self.wb.live.why_mode = false;
        self.wb.live.tool_closed_meter = std::mem::take(&mut self.wb.live.measure.on);
    }

    /// The other way round: the meter or the Why? question takes the pointer from a drawing tool.
    fn put_tool_away(&mut self) {
        if let Some(view) = self.canvas.schematic() {
            view.editor.leave_tool();
        }
        self.wb.live.had_tool = false;
    }

    /// A push button is pressed by its symbol too, not only by its round badge: the mouse button
    /// held on it holds it (B5-73). Measuring keeps its own clicks.
    fn live_symbol_press(
        &self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        snap: &Snap,
        hands: &mut Hands,
    ) {
        // While a lesson asks to select a device, a click on it (its tag is part of it) selects
        // and does not work the button.
        if hands.pressed.is_some()
            || self.learn_asks_to_select()
            || self.wb.live.measure.on
            || !ctx.input(|i| i.pointer.primary_pressed() && !i.modifiers.shift)
        {
            return;
        }
        let Some(pointer) = ctx.pointer_interact_pos().filter(|p| canvas.contains(*p)) else {
            return;
        };
        if ctx
            .layer_id_at(pointer)
            .is_some_and(|l| l.order != egui::Order::Background)
        {
            return;
        }
        let (Some(view), Some(doc)) = (self.canvas.schematic_ref(), self.backend.document()) else {
            return;
        };
        let at = pointer - canvas.min;
        let world = snap.viewport.screen_to_world(novo_canvas::vec2(at.x, at.y));
        // A press on a pin, or with a drawing tool in hand, draws: it must not work the button
        // as well, or a wire dragged from a start button seals its contactor in.
        if !matches!(view.editor.tool(), novo_editor::Tool::Select)
            || view.editor.pin_under_pointer().is_some()
        {
            return;
        }
        if let Some(symbol) = view.symbol_at(world)
            && is_momentary(doc.project(), symbol)
            && !snap.driven.contains(&symbol)
        {
            hands.pressed = Some((symbol, 0));
        }
    }

    /// Notes where the badges are, for the scene dump.
    fn live_dump_badges(&mut self, snap: &Snap) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let tag_of = |symbol: SymbolId| {
            project
                .pin_designation(PinRef::new(symbol, 0))
                .and_then(|d| d.rsplit_once(':').map(|(tag, _)| tag.to_owned()))
        };
        let mut out = Vec::new();
        for b in snap.badges.iter() {
            if let Some(tag) = tag_of(b.symbol) {
                out.push((tag, "pole", b.group, f64::from(b.at.x), f64::from(b.at.y)));
            }
        }
        for b in snap.coils.iter() {
            if let Some(tag) = tag_of(b.symbol) {
                let kind = if b.output { "output" } else { "coil" };
                out.push((tag, kind, 0, f64::from(b.at.x), f64::from(b.at.y)));
            }
        }
        self.wb.live.badge_dump = out;
    }

    /// Escape leaves the live view when nothing else is using the key.
    fn live_escape(&mut self, ctx: &egui::Context) {
        // Escape, when nothing else is using it (the command field, the
        // pages flyout, a menu, a text box or a dialog such as the PLC window).
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !self.wb.field.is_open()
            && !self.outline_open
            && !ctx.text_edit_focused()
            && !egui::Popup::is_any_open(ctx)
            && !self.wb.live.popup_at_start
            && !self.wb.live.tool_at_start
            && !super::panel::dialog_on_top(ctx)
            && self.wb.live.escaped_in != Some(ctx.cumulative_frame_nr())
        {
            self.wb.live.escaped_in = Some(ctx.cumulative_frame_nr());
            self.live_step_back();
        }
    }

    /// Escape in the live view: one level back, and a word when that switched the view off.
    pub(super) fn live_step_back(&mut self) {
        self.wb.live.escape();
        if !self.wb.live.on {
            let text = match self.wb.keymap.shortcut_text("sim.live") {
                Some(key) => format!("Live view off. Press {key} to switch it on again"),
                None => "Live view off".to_owned(),
            };
            self.message(Level::Info, text);
        }
    }

    /// Works out everything one frame of the live view draws and shows.
    fn live_snapshot(&mut self, ctx: &egui::Context) -> Option<Snap> {
        let (Some(page), Some(doc)) = (self.current_page, self.backend.document()) else {
            return None;
        };
        let view = self.canvas.schematic_ref()?;
        let viewport = view.canvas.viewport;
        let project = doc.project();
        let live = &mut self.wb.live;
        live.plc.sync(project, view.editor.catalog.library());
        let dt = live.cabinet.claim(
            ctx.cumulative_frame_nr(),
            f64::from(ctx.input(|i| i.stable_dt)),
        );
        live.pace.tick(ctx.input(|i| i.time));
        let dt = live.pace.apply(dt);
        // A hoist run steps the circuit itself, in small fixed ticks; the frame only reads it.
        let running = super::hoist_run::advance(
            &mut self.wb.sim_windows.hoist,
            &mut self.wb.live,
            project,
            dt,
        ) | super::drive_run::advance(
            &mut self.wb.sim_windows.drive_run,
            &mut self.wb.live,
            project,
            dt,
        );
        let solve_dt = super::process_sim::advance(
            &mut self.wb.sim_windows,
            &mut self.wb.live,
            project,
            dt,
            running,
        );
        // A self-check gives no hints: a welded pole must not be marked (walk row PC2-62).
        let unhinted = self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.lesson().kind == novo_learn::Kind::Selfcheck);
        // A metering lesson keeps the live colours off until its planted fault is repaired.
        let colours_off = self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.lesson().hide_live_colours);
        let live = &mut self.wb.live;
        let blind = colours_off && live.defects.any_masked();
        let why_target = if blind { None } else { live.why };
        let hide_flow_marks = live.hide_flow;
        // The symbols a controller held at the end of the last frame (they are not for clicking).
        let controller_driven = live.ctl.driven().clone();
        live.solved(project, solve_dt);
        let input_faults = live
            .defects
            .prepared_for(project)
            .map(|p| p.faults().clone());
        let solved = live.solved.as_ref().expect("solved above");
        let timing = solved.settled.timing.then_some(solved.settled.remaining);
        let wires = lit_wires(project, page, solved);
        let legend = if blind {
            Legend::default()
        } else {
            legend(&wires, project, page, solved)
        };
        // A hidden fault must not show on the handle: the dot of a burnt button contact is
        // drawn as its button stands (B5-11).
        let mut badges = if live.defects.any_masked() {
            let mut shown = handle_poles(
                project,
                page,
                &live.poles,
                &solved.settled.poles,
                &live.defects.hidden_open_contacts(),
            );
            if blind {
                draw_as_commanded(
                    project,
                    &mut shown,
                    &live.defects.hidden_contacts(),
                    &live.poles,
                    &live.forced,
                    &solved.settled.energized,
                    &live.clock,
                );
            }
            pole_badges(project, page, &shown)
        } else {
            pole_badges(project, page, &solved.settled.poles)
        };
        let mut driven = solved.settled.driven.clone();
        driven.extend(controller_driven);
        let energized = solved.settled.energized.clone();
        if unhinted {
            hide_split_poles(project, &mut badges, &driven, &energized);
        }
        let shown: BTreeSet<SymbolId> = solved.forced.union(&solved.plc_on).copied().collect();
        let coils = coil_badges(project, page, &energized, &shown);
        let mut seen = inputs_seen(project, &solved.netlist, &solved.settled.solution);
        if let Some(f) = &input_faults {
            seen = f.read_inputs(&seen);
        }
        let inputs = input_marks(project, page, &seen);
        let colors: BTreeMap<PotentialId, (String, egui::Color32)> = project
            .potentials()
            .map(|p| (p.id, (p.name.clone(), potential_color(p))))
            .collect();
        let mut states = novo_sim::device_states(project, &solved.netlist, &solved.settled);
        // The story keeps the circuit's own account, so it gains no line while a button is held;
        // it only drops "brake is shut" for a motor the drive run turns.
        let mut told = states.clone();
        self.wb
            .sim_windows
            .drive_run
            .turn_motors(project, &mut states);
        told.waiting.retain(|m| states.waiting.contains(m));
        told.assumed.retain(|m| states.assumed.contains(m));
        let poles = solved.settled.poles.clone();
        // The blades are drawn as their dots show them, so a hidden fault stays hidden.
        let mut drawn = poles.clone();
        for badge in &badges {
            drawn.set(badge.symbol, badge.group, badge.closed);
        }
        // A lesson that keeps a fault hidden also keeps its cause out of this line (R-04).
        let story = novo_sim::explain::story_hiding(
            project,
            &solved.settled,
            &told,
            // Named as the drawing in view prints it (SO-31).
            &|s| name_on_page(project, page, s),
            live.defects.any_masked(),
        );
        // Normal use names the injected defect on the card; a hidden-fault lesson does not.
        let defect_note = if live.defects.any_masked() {
            None
        } else {
            live.defects.summary().map(|(n, label)| {
                if n > 1 {
                    format!("Defect: {label} (+{} more)", n - 1)
                } else {
                    format!("Defect: {label}")
                }
            })
        };
        let supply = novo_sim::explain::has_supply(&solved.netlist);
        let mut live_drafts = Vec::new();
        if let Some(note) = &defect_note {
            live_drafts.push(super::sim::flags::live_draft(
                "defect",
                false,
                note,
                vec!["Injected from Simulate > Defects and walk-throughs; Repair there puts the plant back.".to_owned()],
            ));
        }
        // Gone once the device is no longer tripped, by the breaker itself or by a defect.
        if let Some(r) = live.refused.as_ref().filter(|r| {
            let guard = live.protect.bench.guard(r.id);
            live.defects.trips(project, r.id) || guard.is_some_and(|g| g.tripped.is_some())
        }) {
            live_drafts.push(super::sim::flags::live_draft(
                "switch_on",
                false,
                &r.text,
                Vec::new(),
            ));
        }
        if !supply {
            live_drafts.push(super::sim::flags::live_draft(
                "no_supply",
                false,
                "No supply in the drawing",
                vec![novo_sim::explain::NO_SUPPLY.to_owned()],
            ));
        }
        if legend.shorted > 0 {
            live_drafts.push(super::sim::flags::live_draft(
                "short",
                true,
                "Short circuit",
                vec![format!(
                    "{} short{}: potentials meet",
                    legend.shorted,
                    if legend.shorted == 1 { "" } else { "s" }
                )],
            ));
        }
        super::sim::flags::set_flags(&mut self.wb.flags, super::sim::flags::LIVE, live_drafts);
        let live_flags = super::sim::flags::flags_in(&self.wb.flags.store, super::sim::flags::LIVE);
        let answer = why_target.map(|target| {
            let name = |s: SymbolId| symbol_name(project, s);
            match target {
                Target::Wire(id) => {
                    // Asked of the wire itself, not of its place on a current path: a
                    // broken wire has no such place and still needs its answer.
                    project
                        .wire(id)
                        .and_then(|w| solved.wire_net(w))
                        .map(|net| {
                            novo_sim::explain::answer_net(
                                project,
                                &solved.netlist,
                                &solved.settled,
                                net,
                                &name,
                            )
                        })
                }
                Target::Symbol(id) => Some(novo_sim::explain::answer_symbol(
                    project,
                    &solved.netlist,
                    &solved.settled,
                    &solved.forced,
                    id,
                    &name,
                )),
            }
        });
        let answer = answer.flatten();
        let path_nets: BTreeSet<NetId> = answer
            .as_ref()
            .map(|a| a.nets.iter().copied().collect())
            .unwrap_or_default();
        let break_symbols: BTreeSet<SymbolId> = answer
            .as_ref()
            .map(|a| a.breaks.iter().copied().collect())
            .unwrap_or_default();
        let answer_dead = answer.as_ref().is_some_and(|a| a.dead);
        let analysis = self
            .wb
            .sim
            .analysis(project, &solved.netlist, &solved.settled.poles)
            .clone();
        if live.recorder.open {
            let currents: Vec<(SymbolId, f64)> = states
                .motors
                .keys()
                .map(|&m| (m, analysis.load(m).map_or(0.0, |f| f.current)))
                .collect();
            live.recorder
                .rec
                .sample(project, &solved.netlist, &solved.settled, &currents, dt);
        }
        let glows = load_glows(project, page, &solved.netlist, &solved.settled.solution);
        let sinks: BTreeSet<SymbolId> =
            loads_on(project, &solved.netlist, &solved.settled.solution)
                .into_iter()
                .filter(|s| analysis.load(*s).is_none_or(|f| f.current > 1e-6))
                .chain(energized.iter().copied())
                .collect();
        let flow = if hide_flow_marks || blind {
            BTreeSet::new()
        } else {
            flow::flow_nets(
                project,
                &solved.netlist,
                &solved.settled.solution,
                &solved.settled.poles,
                &sinks,
            )
        };
        let timers = novo_sim::timer_progress(project, live.timer_clock());
        let names: BTreeMap<SymbolId, String> = badges
            .iter()
            .map(|b| (b.symbol, symbol_name(project, b.symbol)))
            .collect();
        Some(Snap {
            blind,
            page,
            viewport,
            dt,
            timing,
            psu: novo_sim::psu::loading(project, &solved.netlist, &solved.settled, &analysis),
            soft: novo_sim::softstart::powered(project, &solved.netlist, &solved.settled),
            drives: novo_sim::softstart::drives_powered(project, &solved.netlist, &solved.settled),
            standing: novo_sim::softstart::drives_standing(
                project,
                &solved.netlist,
                &solved.settled,
            ),
            wires,
            legend,
            badges,
            driven,
            energized,
            coils,
            inputs,
            colors,
            states,
            poles,
            drawn,
            story,
            supply,
            live_flags,
            answer,
            path_nets,
            break_symbols,
            answer_dead,
            analysis,
            glows,
            flow,
            timers,
            names,
        })
    }

    /// Devices: lamps glow, motors turn, coils pull in; hoist and drive badges.
    fn live_paint_devices(&mut self, ctx: &egui::Context, canvas: egui::Rect, snap: &Snap) -> bool {
        let Some(doc) = self.backend.document() else {
            return false;
        };
        let project = doc.project();
        let page = snap.page;
        let viewport = snap.viewport;
        let dt = snap.dt;
        let energized = &snap.energized;
        let states = &snap.states;
        let poles = &snap.drawn;
        let timers = &snap.timers;
        let to_screen = to_screen_fn(viewport, canvas);
        // Devices: lamps glow, motors turn, coils pull in.
        let animating = self.wb.live.anim.paint(&Frame {
            ctx,
            canvas,
            zoom: viewport.zoom,
            to_screen: &to_screen,
            project,
            library: self
                .canvas
                .schematic_ref()
                .map(|v| v.editor.catalog.library()),
            page,
            states,
            energized,
            poles,
            timers,
            reduced: self.settings.reduce_motion,
            dt: dt as f32,
        });

        paint_breaks(
            ctx,
            canvas,
            &to_screen,
            project,
            page,
            &self.wb.live.defects.visible_breaks(),
        );
        self.wb
            .live
            .order
            .paint(ctx, canvas, &to_screen, project, page);
        super::hoist_run::paint_badges(
            ctx,
            canvas,
            &to_screen,
            project,
            self.canvas
                .schematic_ref()
                .map(|v| v.editor.catalog.library()),
            page,
            &self.wb.sim_windows.hoist,
        );
        super::drive_run::paint_badges(
            ctx,
            canvas,
            &to_screen,
            project,
            self.canvas
                .schematic_ref()
                .map(|v| v.editor.catalog.library()),
            page,
            &self.wb.sim_windows.drive_run,
        );
        animating
    }

    /// Wires: lit in their colour, dimmed when nothing reaches them.
    fn live_wire_looks(&mut self, snap: &Snap) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let wires = &snap.wires;
        let colors = &snap.colors;
        let path_nets = &snap.path_nets;
        let answer_dead = snap.answer_dead;
        // Wires: lit in their colour, dimmed when nothing reaches them. The
        // canvas draws them in its wire layer, under the symbols and text.
        let dead_wire = crate::theme::potentials().dead;
        let looks = wires
            .iter()
            .filter(|_| !snap.blind)
            .map(|wire| {
                let (color, width) = match &wire.live {
                    Live::Dead => (novo_theme::canvas::to_color32(dead_wire), 2.5),
                    Live::Carries(p) => {
                        let color = colors
                            .get(p)
                            .map_or(crate::theme::ui_palette().accent, |c| c.1);
                        (color.gamma_multiply(0.9), LIT_WIDTH)
                    }
                    Live::Shorted(_) => (crate::theme::ui_palette().error, LIT_WIDTH + 1.0),
                };
                // The route of a "Why?" answer is drawn heavier, in amber when
                // it ends in a break.
                let on_path = wire.net.is_some_and(|n| path_nets.contains(&n));
                // The dead part itself stays in the dead colour, only heavier: drawn in the amber
                // of the live route it read as lit (walk F9-2).
                let (color, width) = match (on_path, answer_dead) {
                    (true, true) if matches!(wire.live, Live::Dead) => (color, width + 2.0),
                    (true, true) => (crate::theme::ui_palette().warning, LIT_WIDTH + 2.0),
                    (true, false) => (color, width + 2.5),
                    _ => (color, width),
                };
                let [r, g, b, a] = color.to_srgba_unmultiplied();
                (
                    wire.id,
                    WireLook {
                        color: novo_canvas::Color::rgba(r, g, b, a),
                        width,
                    },
                )
            })
            .collect();
        if let Some(view) = self.canvas.schematic() {
            view.set_wire_looks(project, looks);
        }
    }

    /// Current paths: thin dashes on the wires that lie on a route to a device drawing current.
    fn live_flow_marks(&mut self, ctx: &egui::Context, canvas: egui::Rect, snap: &Snap) {
        let viewport = snap.viewport;
        let wires = &snap.wires;
        let flow = &snap.flow;
        let to_screen = to_screen_fn(viewport, canvas);
        // Current paths: thin dashes on the wires that lie on a route to a
        // device drawing current. A model of where, not how much or which way.
        if !flow.is_empty() {
            let time = super::motion::clock(ctx, self.settings.reduce_motion);
            let painter = ctx
                // Background: above the canvas, below every card and badge.
                .layer_painter(egui::LayerId::new(
                    egui::Order::Background,
                    egui::Id::new("live_flow"),
                ))
                .with_clip_rect(canvas);
            let ink = crate::theme::ui_palette().text_strong;
            let alpha = flow::dash_alpha(time);
            // A dark halo under a bright, thick dash: visible on every wire colour (walk W-CUR).
            let halo = egui::Stroke::new(
                5.0,
                crate::theme::ui_palette()
                    .sunken
                    .gamma_multiply(0.85 * alpha),
            );
            let stroke = egui::Stroke::new(3.0, ink.gamma_multiply(alpha));
            for wire in wires
                .iter()
                .filter(|w| w.net.is_some_and(|n| flow.contains(&n)))
            {
                let screen: Vec<egui::Pos2> = wire.points.iter().map(|p| to_screen(*p)).collect();
                for [a, b] in flow::dashes(&screen) {
                    painter.line_segment([a, b], halo);
                    painter.line_segment([a, b], stroke);
                }
            }
            if time.is_some() {
                ctx.request_repaint_after(super::motion::frame_spacing(ctx));
            }
        }
    }

    /// Hovering a wire says what it carries right now.
    fn live_wire_hover(&mut self, ctx: &egui::Context, canvas: egui::Rect, snap: &Snap) {
        let viewport = snap.viewport;
        let wires = &snap.wires;
        let colors = &snap.colors;
        let analysis = &snap.analysis;
        let flow = &snap.flow;
        let to_screen = to_screen_fn(viewport, canvas);
        // Hovering a wire says what it carries right now.
        if let Some(pointer) = ctx.pointer_hover_pos()
            && canvas.contains(pointer)
            && ctx
                .layer_id_at(pointer)
                .is_none_or(|l| l.order == egui::Order::Background)
        {
            let hit = wires.iter().find(|w| {
                w.points.windows(2).any(|seg| {
                    distance_to_segment(pointer, to_screen(seg[0]), to_screen(seg[1]))
                        <= HOVER_REACH
                })
            });
            if let Some(wire) = hit {
                let reading = wire
                    .net
                    .map(|net| super::sim::reading_text(analysis.net(net)));
                let on_path = wire.net.is_some_and(|net| flow.contains(&net));
                // With the colours off a reading would give the fault away too.
                let text = if snap.blind {
                    COLOURS_OFF.to_string()
                } else {
                    wire_tip(&wire.live, colors, reading, on_path)
                };
                egui::Area::new(egui::Id::new("live_wire_tip"))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pointer + egui::vec2(14.0, 14.0))
                    .show(ctx, |ui| {
                        // The area keeps the last tip's width: a longer one must not wrap
                        // into it, a word to a line (PC2-357).
                        egui::Frame::popup(ui.style())
                            .show(ui, |ui| ui.add(egui::Label::new(text).extend()));
                    });
            }
        }
    }

    /// "Why?": a click in Why mode, or an Alt+click, asks about the device under the pointer, else the wire.
    fn live_ask_why(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        snap: &Snap,
    ) -> (Option<Target>, bool) {
        let viewport = snap.viewport;
        let Some(doc) = self.backend.document() else {
            return (None, false);
        };
        let project = doc.project();
        let page = snap.page;
        let wires = &snap.wires;
        let badges = &snap.badges;
        let coils = &snap.coils;
        let to_screen = to_screen_fn(viewport, canvas);
        let mut asked: Option<Target> = None;
        let alt = ctx.input(|i| i.modifiers.alt);
        if (self.wb.live.why_mode || alt)
            && ctx.input(|i| i.pointer.primary_clicked())
            && let Some(pointer) = ctx.pointer_interact_pos()
            && canvas.contains(pointer)
            && ctx
                .layer_id_at(pointer)
                .is_none_or(|l| l.order == egui::Order::Background)
        {
            // A badge is part of its device: a click on it asks about that device.
            let on_badge = badges
                .iter()
                .map(|b| (b.symbol, b.at))
                .chain(coils.iter().map(|b| (b.symbol, b.at)))
                .find(|(_, at)| to_screen(*at).distance(pointer) <= BADGE * 1.2)
                .map(|(symbol, _)| Target::Symbol(symbol));
            let device = project
                .symbols()
                .filter(|s| s.page == page && s.pins.len() >= 2)
                .filter_map(|s| {
                    let pts: Vec<egui::Pos2> = (0..s.pins.len())
                        .filter_map(|p| s.pin_position(p as u16))
                        .map(|p| to_screen(egui::vec2(p.x as f32, p.y as f32)))
                        .collect();
                    let rect = egui::Rect::from_points(&pts).expand(WHY_REACH);
                    rect.contains(pointer)
                        .then_some((rect.width() * rect.height(), s.id))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| Target::Symbol(id));
            let device = on_badge.or(device);
            let wire = || {
                wires
                    .iter()
                    .find(|w| {
                        w.points.windows(2).any(|seg| {
                            distance_to_segment(pointer, to_screen(seg[0]), to_screen(seg[1]))
                                <= HOVER_REACH
                        })
                    })
                    .map(|w| Target::Wire(w.id))
            };
            asked = device.or_else(wire);
        }
        (asked, alt)
    }

    /// Pole, coil and PLC input badges, and the glow behind lit loads.
    fn live_badges(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        snap: &Snap,
        explaining: bool,
        hands: &mut Hands,
    ) {
        let viewport = snap.viewport;
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let badges = &snap.badges;
        let driven = &snap.driven;
        let coils = &snap.coils;
        let inputs = &snap.inputs;
        let break_symbols = &snap.break_symbols;
        let glows = &snap.glows;
        let names = &snap.names;
        let to_screen = to_screen_fn(viewport, canvas);
        // Pole badges: a click closes or opens the pole.
        let reduced = self.settings.reduce_motion;
        let time = ctx.input(|i| i.time);
        // The first badge of each kind, for lessons to point at.
        for badge in badges {
            let at = to_screen(badge.at);
            if !canvas.expand(BADGE).contains(at) {
                continue;
            }
            let id = egui::Id::new(("live_pole", badge.symbol, badge.group));
            egui::Area::new(id)
                .order(egui::Order::Background)
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos(at)
                .interactable(!explaining)
                .show(ctx, |ui| {
                    let (rect, response) = ui
                        .allocate_exact_size(
                            egui::Vec2::splat(BADGE * 2.4),
                            egui::Sense::click_and_drag(),
                        );
                    let p = ui.painter();
                    // Painted a little left of a vertical pole, clear of the cross reference
                    // beside it; the click target stays centred.
                    let centre = badge_paint_centre(rect.center(), badge.vertical);
                    if break_symbols.contains(&badge.symbol) {
                        // The open contact a "Why?" answer points at.
                        let pulse = if reduced {
                            1.0
                        } else {
                            0.6 + 0.4 * (time * 5.0).sin().abs() as f32
                        };
                        p.circle_stroke(
                            centre,
                            BADGE + 4.0 * pulse,
                            egui::Stroke::new(2.5, crate::theme::ui_palette().warning),
                        );
                    }
                    if badge.mixed {
                        p.circle_stroke(
                            centre,
                            BADGE + 2.0,
                            egui::Stroke::new(1.5, crate::theme::ui_palette().warning),
                        );
                    }
                    if badge.closed {
                        p.circle_filled(centre, BADGE, crate::theme::ui_palette().success);
                    } else {
                        p.circle_filled(centre, BADGE, crate::theme::ui_palette().panel);
                        p.circle_stroke(
                            centre,
                            BADGE,
                            egui::Stroke::new(1.5, crate::theme::ui_palette().text_secondary),
                        );
                    }
                    hands.pole_rect.get_or_insert(rect);
                    let name = names.get(&badge.symbol).map_or("", String::as_str);
                    let state = match (badge.closed, badge.mixed) {
                        (true, true) => "closed, driven apart from its other poles",
                        (false, true) => "open, driven apart from its other poles",
                        (true, false) => "closed",
                        (false, false) => "open",
                    };
                    let tip = if driven.contains(&badge.symbol) {
                        format!("{name} · {state}, follows its coil")
                    } else if is_fuse(project, badge.symbol) {
                        format!(
                            "{name} · {state} · click to pick it, double-click to {}",
                            if badge.closed { "pull the fuse" } else { "put it back" },
                        )
                    } else if is_momentary(project, badge.symbol) {
                        // Short: a wide tooltip lay over the next contact (R2B53-4).
                        if self.wb.live.latched(project, badge.symbol) {
                            format!("{name} · latched, Shift+click to release")
                        } else {
                            format!("{name} · hold to press\nShift+click keeps it held")
                        }
                    } else {
                        format!(
                            "{name} · {state} · click to {} every pole, Shift+click for this pole only",
                            if badge.closed { "open" } else { "close" },
                        )
                    };
                    let shift = ui.input(|i| i.modifiers.shift);
                    let momentary = is_momentary(project, badge.symbol) && !shift;
                    // A tap can go down and come up inside one frame (a touchpad, a slow frame):
                    // then only `clicked` shows it, and it is a press all the same.
                    if momentary && (response.is_pointer_button_down_on() || response.clicked()) {
                        hands.pressed = Some((badge.symbol, badge.group));
                    }
                    // After a press the tip stays off until the pointer leaves: it lay over the
                    // contact the press is meant to show (PC2-318).
                    let quiet_id = response.id.with("tip_quiet");
                    if momentary && response.is_pointer_button_down_on() {
                        ui.data_mut(|d| d.insert_temp(quiet_id, true));
                    } else if !response.contains_pointer() {
                        ui.data_mut(|d| d.remove::<bool>(quiet_id));
                    }
                    let quiet = ui.data(|d| d.get_temp::<bool>(quiet_id)).unwrap_or(false);
                    // Not under a window opened over the badge by a key, the pointer still here.
                    let response = if response.contains_pointer() && !quiet {
                        response.on_hover_text(tip)
                    } else {
                        response
                    };
                    if response.clicked() && !momentary {
                        if is_fuse(project, badge.symbol) && !response.double_clicked() {
                            hands.picked = Some(badge.symbol);
                        } else {
                            let all = flips_every_contact(project, badge.symbol, shift);
                            hands.clicked = Some((badge.symbol, badge.group, all));
                        }
                    }
                });
        }

        // Coil badges: a click picks the coil and holding pushes it in; a PLC output's badge
        // switches on a click and stays.
        for badge in coils {
            let at = to_screen(badge.at);
            if !canvas.expand(BADGE).contains(at) {
                continue;
            }
            let id = egui::Id::new(("live_coil", badge.symbol));
            egui::Area::new(id)
                .order(egui::Order::Background)
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos(at)
                .interactable(!explaining)
                .show(ctx, |ui| {
                    let (rect, response) = ui
                        .allocate_exact_size(egui::Vec2::splat(BADGE * 2.4), egui::Sense::click());
                    let square =
                        egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(BADGE * 2.0));
                    let p = ui.painter();
                    if badge.on {
                        p.rect_filled(square, 2.0, crate::theme::ui_palette().success);
                    } else {
                        p.rect_filled(square, 2.0, crate::theme::ui_palette().panel);
                        p.rect_stroke(
                            square,
                            2.0,
                            egui::Stroke::new(1.5, crate::theme::ui_palette().text_secondary),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if badge.output {
                        hands.output_rect.get_or_insert(rect);
                    } else {
                        hands.coil_rect.get_or_insert(rect);
                    }
                    let name = symbol_name(project, badge.symbol);
                    let state = if badge.on { "on" } else { "off" };
                    let tip = if badge.output {
                        let other = if badge.on { "off" } else { "on" };
                        format!("{name} · output {state} · click to switch it {other}")
                    } else {
                        format!("{name} · coil {state} · hold to push it in by hand")
                    };
                    if !badge.output && response.is_pointer_button_down_on() {
                        hands.coil_down = Some(badge.symbol);
                    }
                    if response.on_hover_text(tip).clicked() {
                        hands.coil_clicked = Some((badge.symbol, badge.output));
                    }
                });
        }

        // PLC inputs: a dot that fills when the pin carries a potential.
        for (n, (at, high)) in inputs.iter().enumerate() {
            let at = to_screen(*at);
            if !canvas.expand(BADGE).contains(at) {
                continue;
            }
            egui::Area::new(egui::Id::new(("live_input", n)))
                .order(egui::Order::Background)
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos(at)
                .interactable(false)
                .show(ctx, |ui| {
                    let (rect, _) = ui
                        .allocate_exact_size(egui::Vec2::splat(BADGE * 1.6), egui::Sense::hover());
                    let p = ui.painter();
                    if *high {
                        p.circle_filled(
                            rect.center(),
                            BADGE * 0.7,
                            crate::theme::ui_palette().success,
                        );
                    } else {
                        p.circle_stroke(
                            rect.center(),
                            BADGE * 0.7,
                            egui::Stroke::new(1.5, crate::theme::ui_palette().text_secondary),
                        );
                    }
                });
        }

        // Outputs that have current: a soft glow behind the lamp or motor.
        for (symbol, at) in glows {
            let at = to_screen(*at);
            if !canvas.expand(BADGE * 4.0).contains(at) {
                continue;
            }
            egui::Area::new(egui::Id::new(("live_load", *symbol)))
                .order(egui::Order::Background)
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos(at)
                .interactable(false)
                .show(ctx, |ui| {
                    let (rect, _) = ui
                        .allocate_exact_size(egui::Vec2::splat(BADGE * 5.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.circle_filled(
                        rect.center(),
                        BADGE * 2.5,
                        crate::theme::ui_palette().warning.gamma_multiply(0.18),
                    );
                    p.circle_filled(
                        rect.center(),
                        BADGE * 1.5,
                        crate::theme::ui_palette().warning.gamma_multiply(0.35),
                    );
                });
        }
    }

    /// Writes the order of switching to a text file the user picks.
    fn save_timeline(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Text", &["txt"])
            .set_file_name("switching timeline.txt")
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, self.wb.live.order.timeline()) {
            Ok(()) => {
                self.job_ok("live.timeline");
                self.message(Level::Info, "Saved the switching timeline".to_owned());
            }
            Err(e) => self.job_flag(
                "live.timeline",
                true,
                "Could not save the timeline",
                e.to_string(),
                None,
            ),
        }
    }

    /// The "Live potentials" card: story, operate buttons, legend, Why? and the values block.
    fn live_card(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        snap: &Snap,
        hands: &mut Hands,
    ) -> CardOut {
        let reveal_reset = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .is_some_and(|s| {
                s.solve.iter().any(|op| {
                    matches!(op, novo_learn::lesson::SolveOp::UiClick(u) if u.ui_click == "live.reset")
                })
            });
        let Some(doc) = self.backend.document() else {
            return CardOut::default();
        };
        let project = doc.project();
        let page = snap.page;
        let timing = snap.timing;
        let legend = &snap.legend;
        let badges = &snap.badges;
        let colors = &snap.colors;
        let poles = &snap.poles;
        let story = &snap.story;
        let pushed_in = self.wb.live.pushing.filter(|p| p.2).map(|p| p.0);
        let supply = snap.supply;
        let live_flags = &snap.live_flags;
        let answer = &snap.answer;
        let analysis = &snap.analysis;
        let flow = &snap.flow;
        let closed = badges.iter().filter(|b| b.closed).count();
        let mut open_all = false;
        let mut reset_rect: Option<egui::Rect> = None;
        let mut leave = false;
        let mut open_plc = false;
        let mut open_controller = false;
        let mut open_protection = false;
        let plc_running = self.wb.live.plc.is_running();
        // Only what the drawing can use: no PLC or radio buttons on a plain starter.
        let has_plc = plc_running
            || project
                .symbols()
                .any(|s| s.symbol.0.starts_with("iec/plc/"));
        let has_receiver = self.wb.live.ctl.open
            || !super::controller::live::stored(project).is_empty()
            || !super::controller::live::receivers(project).is_empty();
        let mut open_motor: Option<SymbolId> = None;
        let mut order = std::mem::take(&mut self.wb.live.order);
        let mut save_order = false;
        let mut toggle_why = false;
        let mut toggle_measure = false;
        let mut toggle_recorder = false;
        let recorder_on = self.wb.live.recorder.open;
        let mut measure_rect: Option<egui::Rect> = None;
        let measure_on = self.wb.live.measure.on;
        let mut toggle_flow = false;
        let mut flow_rect: Option<egui::Rect> = None;
        let mut flag_click = None;
        let hide_flow = self.wb.live.hide_flow;
        let mut ramps = std::mem::take(&mut self.wb.live.ramps);
        let mut pace = self.wb.live.pace;
        let counts_seconds = self.wb.live.defects.flickering()
            || project.symbols().any(novo_sim::is_timer_contact)
            || !snap.soft.is_empty()
            || !snap.drives.is_empty();
        // A lesson step that points at "Current paths" (inside Details) opens Details, so the
        // learner can reach the box.
        let details_for_lesson = self.learn.run.as_ref().is_some_and(|run| {
            run.step()
                .and_then(|s| s.point.as_ref())
                .and_then(|t| t.ui.as_ref())
                .is_some_and(|u| u.ids().contains(&"live.current_paths"))
        });
        let mut clear_why = false;
        let mut follow: Option<SymbolId> = None;
        let why_mode = self.wb.live.why_mode;
        // The card must not show a hidden fault either: "off" on a breaker nobody tripped
        // would name it.
        let burnt = self.wb.live.defects.hidden_open_contacts();
        let shown = (!burnt.is_empty())
            .then(|| handle_poles(project, page, &self.wb.live.poles, poles, &burnt));
        let operators = self.wb.live.operate.list(
            project,
            page,
            &self.wb.live.poles,
            shown.as_ref().unwrap_or(poles),
        );
        let masked = self.wb.live.defects.any_masked();
        let tripped: BTreeSet<SymbolId> = operators
            .iter()
            .filter(|o| !(masked && o.kind == "fuse"))
            .filter(|o| self.wb.live.tripped_guard(project, o.symbol).is_some())
            .map(|o| o.symbol)
            .collect();
        // Held down by Shift+click: a plain press does not let it up, so the card says so.
        let latched: BTreeSet<SymbolId> = operators
            .iter()
            .filter(|o| o.momentary && self.wb.live.latched(project, o.symbol))
            .map(|o| o.symbol)
            .collect();
        let mut go_to: Option<PageId> = None;
        let mut place_feed = false;
        let mut add_supply = false;
        let has_buttons = operators.iter().any(|o| o.momentary);
        let elsewhere = if !has_buttons {
            self.wb.live.operate.elsewhere(project, page)
        } else {
            None
        };
        // A lesson step that points at the card's own control must be able to reach it: a floating
        // inspector dragged over the card would otherwise swallow the click.
        if details_for_lesson {
            ctx.move_to_top(egui::LayerId::new(
                egui::Order::Middle,
                egui::Id::new(("panel", "live_card")),
            ));
        }
        self.wb.live.head_height = self.wb.live.head_height.max(self.wb.live.head_last);
        // The block above the Operate buttons only grows while Live runs (not just while a button
        // is held), so Reset and the other buttons never move under the pointer (B5-56).
        let defects_open = self.wb.live.defects.open;
        let head_height = self.wb.live.head_height;
        let mut head_seen = 0.0_f32;
        let card = super::panel::Panel::new(
            "live_card",
            "Live potentials",
            canvas,
            super::panel::Side::Right,
            240.0,
        )
        .top(10.0)
        .fixed_open()
        .fit()
        .dockable()
        .scrolls()
        .show(ctx, |ui| {
            // Docked, the Close button is in the pane's header (a row of its own cost the card
            // its last rows beside a lesson card or a Controller); floating it stays here.
            if super::panel_dock::take_live_close(ui.ctx()) {
                leave = true;
            }
            if super::panel_dock::slot_of(ui.ctx(), "live_card").is_none()
                && ui
                    .small_button("× Close")
                    .on_hover_text(super::tips::hover(ui.ctx(), "Close", "sim.live"))
                    .clicked()
            {
                leave = true;
            }
            if pace.wanted(counts_seconds) {
                pace.row(ui);
            }
            // Everything above the Operate buttons sits in one block that never gets shorter
            // while Live runs: the story line and the hint change length as contacts close.
            let head_min = head_height;
            let head = ui.scope(|ui| {
                ui.set_min_height(head_min);
                if let Some(c) = super::sim::flags::strip(ui, live_flags) {
                    flag_click = Some(c);
                }
                if !supply {
                    // Nothing can light up, whatever is hands.pressed: say so first.
                    ui.add(egui::Label::new(novo_sim::explain::NO_SUPPLY_FIX).wrap());
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button("Place a feed")
                            .on_hover_text("Start the Place tool with one potential feed. Click to put it on an open supply point, then right-click it to set L1, L2, L3, N or PE")
                            .clicked()
                        {
                            place_feed = true;
                        }
                        if ui
                            .small_button("Add supply circuit…")
                            .on_hover_text("Open the Three-phase supply macro: main switch and breakers, with open points for L1 L2 L3, N and PE")
                            .clicked()
                        {
                            add_supply = true;
                        }
                    });
                    ui.add_space(2.0);
                }
                if snap.blind {
                    ui.add(egui::Label::new(egui::RichText::new(COLOURS_OFF).weak()).wrap());
                }
                if badges.is_empty() {
                    // What the plant does is still worth reading on a page that only has
                    // lamps and coils (walk, batch 25: a lesson sends the reader there).
                    if let Some(said) = story.as_deref().filter(|_| supply) {
                        ui.add(egui::Label::new(egui::RichText::new(said).strong()).wrap());
                    }
                    ui.weak("No switched contacts on this page");
                } else {
                    // "At rest" only for the plant at rest: after a switch or a fault is changed
                    // and nothing runs, the card says so instead (walk F9-4, SO-38).
                    let said = story.as_deref().unwrap_or_else(|| {
                        if *poles == novo_sim::rest_state(project) {
                            "At rest"
                        } else {
                            "Nothing running"
                        }
                    });
                    if supply {
                        ui.add(egui::Label::new(egui::RichText::new(said).strong()).wrap())
                            .on_hover_text(format!("{closed} of {} poles closed", badges.len()));
                    }
                    if let Some(coil) = pushed_in {
                        let name = symbol_name(project, coil);
                        ui.add(egui::Label::new(format!("{name} is pushed in by hand")).wrap());
                    }
                    if supply && !has_buttons {
                        // The buttons are on another page: say where, also while something runs.
                        match &elsewhere {
                            Some((page, name)) => {
                                ui.add(egui::Label::new(format!("The buttons are on page {name}.")).wrap());
                                if ui.small_button(format!("Go to page {name}")).clicked() {
                                    go_to = Some(*page);
                                }
                            }
                            None if story.is_none() => {
                                ui.weak("This drawing has no push button to press.");
                            }
                            None => {}
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if !badges.is_empty() {
                        let reset = ui
                            .small_button("Reset")
                            .on_hover_text("Back to the plant at rest");
                        reset_rect = Some(reset.rect);
                        // A lesson step asks for Reset: the card may have been scrolled down
                        // to a Why? answer, so bring the button back once (PC2-229).
                        let seen = egui::Id::new("live_reset_revealed");
                        if reveal_reset
                            && !ui.ctx().data(|d| d.get_temp::<bool>(seen).unwrap_or(false))
                        {
                            ui.scroll_to_rect(reset.rect, Some(egui::Align::Center));
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(seen, reveal_reset));
                        if reset.clicked() {
                            open_all = true;
                        }
                    }
                    if ui
                        .selectable_label(why_mode, "Why?")
                        .on_hover_text(
                            "Then click a wire or a device to see why it is lit or dead. Holding Alt while you click does the same at any time",
                        )
                        .clicked()
                    {
                        toggle_why = true;
                    }
                    let measuring = ui
                        .selectable_label(measure_on, "Measure")
                        .on_hover_text(
                            "A multimeter on the drawing: voltage, resistance or continuity, and current",
                        );
                    measure_rect = Some(measuring.rect);
                    if measuring.clicked() {
                        toggle_measure = true;
                    }
                    if ui
                        .selectable_label(recorder_on, "Recorder")
                        .on_hover_text(
                            "A time chart of buttons, coils, contacts, lamps and motors, with two measuring cursors and a trigger",
                        )
                        .clicked()
                    {
                        toggle_recorder = true;
                    }
                    if answer.is_some() && ui.small_button("Clear").clicked() {
                        clear_why = true;
                    }
                    if let Some(left) = timing {
                        ui.weak(format!("{left:.1} s"));
                    }
                });
            });
            head_seen = head.response.rect.height();
            if !operators.is_empty() {
                ui.add_space(2.0);
                // As tall as the canvas allows, so no row is cut off.
                egui::ScrollArea::vertical()
                    .max_height((canvas.height() - 330.0).clamp(120.0, 420.0))
                    .auto_shrink([false, true])
                    .id_salt("live_operate")
                    .show(ui, |ui| {
                        let before = (hands.pressed, hands.clicked);
                        operate_rows(
                            ui,
                            &operators,
                            &tripped,
                            &latched,
                            &mut hands.pressed,
                            &mut hands.clicked,
                        );
                        hands.from_card |= before != (hands.pressed, hands.clicked);
                    });
            }
            ui.horizontal(|ui| {
                if has_plc
                    && ui
                    .small_button("PLC program…")
                    .on_hover_text("Run a ladder or Structured Text program on the drawn I/O")
                    .clicked()
                {
                    open_plc = true;
                }
                if has_receiver
                    && ui
                    .small_button("Controller…")
                    .on_hover_text(
                        "A virtual radio or pendant that presses the contacts of a receiver in the drawing (Simulate > Controller panel)",
                    )
                    .clicked()
                {
                    open_controller = true;
                }
                if ui
                    .small_button("Protection…")
                    .on_hover_text(
                        "Overload relays, RCDs and breakers act in time on the drawn currents (also in the command field: protective devices)",
                    )
                    .clicked()
                {
                    open_protection = true;
                }
                if plc_running {
                    ui.colored_label(crate::theme::ui_palette().success, "running");
                }
            });
            ramps.ui(
                    ui,
                    project,
                    &snap.soft,
                    &snap.drives,
                    &snap.standing,
                    pace.now(),
                );
            supply_card::ui(ui, project, &snap.psu);
            if has_plc && !plc_running {
                // PW-B-166: a drawn PLC (a safety PLC on a crane too) has no model until a program
                // runs on it, so the relays its outputs drive stay open. Say so instead of leaving
                // a motion that waits for such a relay looking broken.
                ui.weak(
                    "A PLC is drawn but no program runs on it, so the contacts and relays its outputs drive stay open and a motion released by them does not run here. Open PLC program… and press Run.",
                );
            }
            if why_mode && answer.is_none() {
                ui.weak("Click a wire or a device");
                if !supply {
                    super::window_help::note(
                        ui,
                        "Until a feed is placed the answer is always: no supply.",
                    );
                }
            }
            if let Some(a) = answer {
                let title = ui.add(egui::Label::new(egui::RichText::new(&a.title).strong()).wrap());
                // A new answer scrolls into view in the (squeezed) Live card, so the learner
                // who clicked Why? sees it without scrolling by hand (KOP-408 step 4).
                let seen = egui::Id::new("live_why_seen");
                let key = (a.title.clone(), a.lines.len());
                let mut fresh =
                    ui.data(|d| d.get_temp::<(String, usize)>(seen)).as_ref() != Some(&key);
                if fresh {
                    title.scroll_to_me(Some(egui::Align::Min));
                    ui.data_mut(|d| d.insert_temp(seen, key));
                }
                for line in &a.lines {
                    if let Some(symbol) = line.symbol {
                        let named = ui
                            .add(
                                egui::Label::new(
                                    egui::RichText::new(&line.text)
                                        .color(crate::theme::ui_palette().accent)
                                        .underline(),
                                )
                                .wrap()
                                .sense(egui::Sense::click()),
                            )
                            .on_hover_text("Ask why about this one");
                        // In a card only a few lines tall the title alone would push the
                        // first named contact out of sight: that line is the answer.
                        if std::mem::take(&mut fresh) {
                            // No width, at the left edge: only the height scrolls.
                            let mut rect = named.rect;
                            rect.set_width(0.0);
                            ui.scroll_to_rect(rect, Some(egui::Align::Max));
                        }
                        if named.clicked() {
                            follow = Some(symbol);
                        }
                    } else {
                        ui.add(egui::Label::new(&line.text).wrap());
                    }
                }
                super::window_help::note(
                    ui,
                    "Follows potentials, not currents: no direction of flow is modelled.",
                );
            }
            if !flow.is_empty() || hide_flow || defects_open {
                let mut shown = !hide_flow;
                let check = ui.checkbox(&mut shown, "Current paths").on_hover_text(
                    "Bold dashes on the wires that lie on a route to a device drawing current, as the model works it out from the closed contacts. They show where, not how much or which way",
                );
                flow_rect = Some(check.rect);
                if check.changed() {
                    toggle_flow = true;
                }
            } else {
                // The docked card is anchored at its foot: keep the line's room, or every
                // button above jumps when the circuit switches on (CHW-39).
                ui.allocate_space(egui::vec2(1.0, ui.spacing().interact_size.y));
            }
            save_order |= order.ui(ui);
            egui::CollapsingHeader::new("Details")
                .id_salt("live_details")
                .default_open(false)
                .open(details_for_lesson.then_some(true))
                .show(ui, |ui| {
                ui.add_space(2.0);
                for (potential, nets) in &legend.carried {
                    let Some((name, color)) = colors.get(potential) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 4.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, *color);
                        ui.label(name);
                        ui.weak(format!("{nets} net{}", if *nets == 1 { "" } else { "s" }));
                    });
                }
                ui.add_space(2.0);
                open_motor =
                    super::sim::values_block(ui, project, analysis, &|s| symbol_name(project, s));
                if legend.carried.is_empty() && legend.shorted == 0 {
                    ui.weak("Nothing is energized");
                }
                });
        });
        self.wb.live.order = order;
        if save_order {
            self.save_timeline();
        }
        self.wb.live.ramps = ramps;
        self.wb.live.pace = pace;
        CardOut {
            leave,
            open_all,
            open_plc,
            open_controller,
            open_protection,
            open_motor,
            toggle_why,
            toggle_measure,
            toggle_recorder,
            measure_rect,
            reset_rect,
            toggle_flow,
            flow_rect,
            clear_why,
            follow,
            go_to,
            place_feed,
            add_supply,
            head_seen,
            card_rect: card.map(|c| c.response.rect),
            flag_click,
            plc_running,
        }
    }

    /// Hands what the frame found back to the app: anchors, repaints and the clicks.
    fn live_apply(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        snap: &Snap,
        out: CardOut,
        hands: Hands,
    ) {
        let timing = snap.timing;
        let driven = &snap.driven;
        let break_symbols = &snap.break_symbols;
        let CardOut {
            leave,
            open_all,
            open_plc,
            open_controller,
            open_protection,
            open_motor,
            toggle_why,
            toggle_measure,
            toggle_recorder,
            measure_rect,
            reset_rect,
            toggle_flow,
            flow_rect,
            clear_why,
            follow,
            go_to,
            place_feed,
            add_supply,
            head_seen,
            card_rect,
            flag_click,
            plc_running,
        } = out;
        let Hands {
            clicked,
            pressed,
            from_card,
            coil_clicked,
            coil_down,
            picked,
            pole_rect,
            coil_rect,
            output_rect,
            asked,
            animating,
        } = hands;
        self.wb.live.head_last = head_seen;
        self.wb.live.head_height = self.wb.live.head_height.max(head_seen);
        // The card floats over the sheet: tell the canvas how much of its edge it takes, so a
        // drawing fitted close sits beside it, not under it.
        if let Some(rect) = card_rect
            && let Some(view) = self.canvas.schematic()
        {
            let taken = (rect.right() - canvas.left() + 12.0).max(0.0);
            if rect.center().x < canvas.center().x {
                view.canvas.card_room[0] = view.canvas.card_room[0].max(taken);
            } else {
                view.canvas.card_room[1] =
                    view.canvas.card_room[1].max((canvas.right() - rect.left() + 12.0).max(0.0));
            }
        }
        for (id, rect, label) in [
            ("live.card", card_rect, "Live potentials"),
            ("live.pole", pole_rect, "Pole badge"),
            ("live.coil", coil_rect, "Coil badge"),
            ("live.output", output_rect, "Output badge"),
            ("live.current_paths", flow_rect, "Current paths"),
            ("live.measure", measure_rect, "Measure"),
            ("live.reset", reset_rect, "Reset"),
        ] {
            if let Some(rect) = rect {
                self.anchor(id, rect, label);
            }
        }
        // Draws again only when something changed; egui repaints on input.
        if toggle_recorder {
            self.toggle_recorder(ctx);
        }
        if open_all {
            self.learn_signal("live_reset");
        }
        if open_plc {
            self.learn_command("sim.plc_program");
            self.wb.live.plc.window = true;
        }
        if open_controller {
            self.wb.live.ctl.open ^= true;
        }
        if open_protection {
            self.wb.live.protect.open ^= true;
        }
        let cogs_running = self.wb.live.cogs.running();
        if leave
            || open_all
            || toggle_why
            || toggle_measure
            || toggle_recorder
            || toggle_flow
            || asked.is_some()
            || follow.is_some()
            || clicked.is_some()
            || timing.is_some()
            || animating
            || plc_running
            || cogs_running
            || self.wb.live.defects.flickering()
        {
            ctx.request_repaint();
        }
        if flag_click.is_some() {
            self.wb.flags.open = flag_click;
        }
        if let Some(page) = go_to {
            self.show_page(page);
        }
        if place_feed {
            self.begin_place(novo_editor::potential::FEED_SYMBOL, None);
        }
        if add_supply {
            self.open_macro_place(Some("Three-phase supply"));
        }
        if toggle_flow {
            // The anchor above only places the pointer; the click itself is told here.
            self.learn_event(novo_learn::Event::Clicked("live.current_paths".to_owned()));
            self.wb.live.hide_flow ^= true;
        }
        if toggle_measure {
            self.wb.live.measure.on ^= true;
            self.wb.live.measure.open_pending = self.wb.live.measure.on;
            if self.wb.live.measure.on {
                self.put_tool_away();
            }
            self.learn_event(novo_learn::Event::Clicked("live.measure".to_owned()));
        }
        if toggle_why {
            self.wb.live.why_mode ^= true;
            if self.wb.live.why_mode {
                self.put_tool_away();
            }
            self.learn_event(novo_learn::Event::Clicked("live.why".to_owned()));
        }
        if clear_why {
            self.wb.live.why = None;
            self.wb.live.why_mode = false;
        }
        if let Some(target) = asked {
            self.wb.live.why = Some(target);
            self.wb.live.why_mode = false;
            self.learn_signal("live_why_asked");
        }
        if let Some(symbol) = follow {
            self.wb.live.why = Some(Target::Symbol(symbol));
        }
        if !break_symbols.is_empty() && !self.settings.reduce_motion {
            ctx.request_repaint();
        }
        if let Some(motor) = open_motor {
            self.open_motor_start_for(motor);
        }
        if leave {
            self.wb.live.leave();
        }
        if open_all {
            self.live_reset();
        }
        if let Some((coil, output)) = coil_clicked {
            self.live_coil_clicked(coil, output);
        }
        self.live_push(ctx, coil_down);
        // A card button works the device without selecting it: a selection opens the Inspector,
        // which squeezes the card so that the other buttons drop out of sight.
        self.live_hold(ctx, pressed, driven, !from_card);
        if let Some((symbol, group, together)) = clicked {
            if driven.contains(&symbol) {
                // It follows its coil, so a click cannot work it; it still selects (R2B55-2).
                if !from_card {
                    self.live_select(symbol);
                }
            } else if from_card {
                self.live_pole_flip(symbol, group, together);
            } else {
                self.live_pole_clicked(symbol, group, together);
            }
        }
        if let Some(symbol) = picked {
            self.live_select(symbol);
        }
        self.controller_card(ctx, canvas);
        self.defects_card(ctx, canvas);
        self.measure_card(ctx, canvas);
        self.protect_card(ctx, canvas);
    }

    /// Back to the plant at rest.
    fn live_reset(&mut self) {
        if let Some(doc) = self.backend.document() {
            self.wb.live.reset_poles(doc.project());
        }
        self.wb.live.forced.clear();
        self.wb.live.clock.reset();
        self.wb.live.ctl.reset_state();
        self.wb.live.cogs.reset();
    }

    /// Presses the button held this frame and lets it go when the mouse button comes up.
    fn live_hold(
        &mut self,
        ctx: &egui::Context,
        pressed: Option<(SymbolId, usize)>,
        driven: &BTreeSet<SymbolId>,
        select: bool,
    ) {
        match pressed {
            Some((symbol, group)) if !driven.contains(&symbol) => {
                // The canvas underneath took the same press as a click on the device.
                self.live_unselect(symbol);
                if select {
                    self.live_pole_pressed(symbol, group);
                } else {
                    self.live_pole_down(symbol, group);
                }
                ctx.request_repaint();
            }
            // A press stays down until the mouse button comes up, wherever the pointer is by now:
            // the button may have moved, or the pointer drifted off it.
            None if self.wb.live.held.is_some() && ctx.input(|i| i.pointer.primary_down()) => {
                ctx.request_repaint();
            }
            None if self.wb.live.held.is_some() => {
                if let Some((symbol, _)) = self.wb.live.held {
                    self.live_unselect(symbol);
                }
                if let Some(doc) = self.backend.document() {
                    self.wb.live.release(doc.project());
                }
                self.learn_signal("live_button_let_go");
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    /// A click on a badge works the device and also selects it, as a click on the device does
    /// (AC-17: selecting devices in the live view is allowed).
    pub(super) fn live_select(&mut self, symbol: SymbolId) {
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&[novo_core::AnyId::Symbol(symbol)]);
        }
    }

    /// The mouse button held on a coil pushes it in by hand, as on the front of a contactor, and
    /// it springs back when the button comes up. A click is over before that.
    fn live_push(&mut self, ctx: &egui::Context, down: Option<SymbolId>) {
        const HOLD_S: f64 = 0.35;
        let (now, held) = ctx.input(|i| (i.time, i.pointer.primary_down()));
        if let Some(coil) = down
            && self.wb.live.pushing.is_none()
        {
            self.wb.live.pushing = Some((coil, now, false));
        }
        match self.wb.live.pushing {
            Some((coil, since, pushed)) if held => {
                if !pushed && now - since >= HOLD_S {
                    self.wb.live.forced.insert(coil);
                    self.wb.live.pushing = Some((coil, since, true));
                }
                ctx.request_repaint();
            }
            Some((coil, _, pushed)) => {
                if pushed {
                    self.wb.live.forced.remove(&coil);
                }
                self.wb.live.pushing = None;
                ctx.request_repaint();
            }
            None => {}
        }
    }

    /// Pressing a push button presses it and nothing else: no selection, so the Inspector does
    /// not open over the Live card. A step that asks to select a device keeps the selection.
    fn live_unselect(&mut self, symbol: SymbolId) {
        if self.learn_asks_to_select() {
            return;
        }
        if let Some(view) = self.canvas.schematic()
            && view.selection() == [novo_core::AnyId::Symbol(symbol)]
        {
            view.select_ids(&[]);
        }
    }

    /// A click on a coil badge picks the coil; on a PLC output badge it also switches the output.
    pub(super) fn live_coil_clicked(&mut self, coil: SymbolId, output: bool) {
        // As for a pole badge: in a lesson a selection opens the Inspector over the lamp the
        // step says to watch, so only a step that asks for one gets it (PC2-293).
        if self.learn.run.is_none() || self.learn_asks_to_select() {
            self.live_select(coil);
        }
        self.learn_event(novo_learn::Event::Clicked(
            if output { "live.output" } else { "live.coil" }.to_owned(),
        ));
        if output && !self.wb.live.forced.remove(&coil) {
            self.wb.live.forced.insert(coil);
        }
    }

    /// A pushbutton's badge goes down: its poles switch until it is let go.
    pub(super) fn live_pole_pressed(&mut self, symbol: SymbolId, group: usize) {
        if self.wb.live.held.is_none() && self.learn_asks_to_select() {
            self.live_select(symbol);
        }
        self.live_pole_down(symbol, group);
    }

    /// [`Self::live_pole_pressed`] without selecting the device.
    fn live_pole_down(&mut self, symbol: SymbolId, group: usize) {
        if self.wb.live.held.is_none() {
            self.learn_event(novo_learn::Event::Clicked("live.pole".to_owned()));
        }
        if let Some(doc) = self.backend.document() {
            // A button latched by Shift+click is already down: a plain press changes nothing.
            // It used to open the poles while the mouse was down, so a motor's release step
            // ticked while the motor ran on (B7-1097).
            if !self.wb.live.latched(doc.project(), symbol) {
                self.wb.live.press(doc.project(), symbol, group);
            }
        }
    }

    /// Switching on a tripped device resets it; flipping its poles would change nothing on
    /// screen. Says why when it cannot come on. True when the click is dealt with.
    fn live_switch_on_tripped(&mut self, symbol: SymbolId) -> bool {
        let Some(doc) = self.backend.document() else {
            return false;
        };
        let project = doc.project();
        let name = symbol_name(project, symbol);
        if let Some(id) = self.wb.live.tripped_guard(project, symbol) {
            self.wb.live.protect_reset(project, id);
            if let Some(why) = self.wb.live.protect.refused.clone() {
                let text = format!("{name} stays off. {why}");
                self.wb.live.refused = Some(Refused { id, text });
            }
            return true;
        }
        // Tripped by a defect in the plant: only repairing that lets it come on.
        let device = project
            .symbol(symbol)
            .and_then(|s| s.device())
            .and_then(|d| project.device(d));
        let Some(id) = device.map(|d| d.id) else {
            return false;
        };
        if !self.wb.live.defects.trips(project, id) {
            return false;
        }
        // A lesson that hides the fault must not be told where it is.
        let text = if self.wb.live.defects.any_masked() {
            format!("{name} does not stay on")
        } else {
            format!("{name} has tripped. Reset it under In the plant now, then it stays on")
        };
        self.wb.live.refused = Some(Refused { id, text });
        true
    }

    /// A click on a pole badge: `together` flips every pole of the symbol
    /// (a plain click), else this pole only (Shift+click).
    pub(super) fn live_pole_clicked(&mut self, symbol: SymbolId, group: usize, together: bool) {
        // In a lesson a selection opens the Inspector over half of the Learn card, so only a
        // step that asks for one gets it (PC2-116).
        if self.learn.run.is_none() || self.learn_asks_to_select() {
            self.live_select(symbol);
        }
        // "Click the device" must not work it as well: a learner who did opened the overload
        // contact and then read it as the fault (walk row B7-54).
        if !self.learn_asks_to_select() {
            self.wb.inspector.live_switched = Some(symbol);
            self.live_pole_flip(symbol, group, together);
        }
    }

    /// [`Self::live_pole_clicked`] without selecting the device.
    fn live_pole_flip(&mut self, symbol: SymbolId, group: usize, together: bool) {
        self.learn_event(novo_learn::Event::Clicked("live.pole".to_owned()));
        self.wb.live.refused = None;
        // Pulling a blown fuse is only pulling it: no word about the trip (PC2-200).
        let hidden_fuse = self.wb.live.defects.any_masked()
            && self
                .backend
                .document()
                .is_some_and(|d| is_fuse(d.project(), symbol));
        if !hidden_fuse && self.live_switch_on_tripped(symbol) {
            return;
        }
        if together {
            if let Some(doc) = self.backend.document() {
                self.wb.live.flip_together(doc.project(), symbol, group);
            }
        } else {
            self.wb.live.flip(symbol, group);
        }
        // Pulling a fuse kills what it feeds: say so, and how to undo it (walk B5-69).
        if let Some(doc) = self.backend.document()
            && is_fuse(doc.project(), symbol)
        {
            let name = symbol_name(doc.project(), symbol);
            let text = if self.wb.live.poles.is_closed(symbol, group) {
                format!("{name} is back in")
            } else {
                format!(
                    "{name} is pulled: what it feeds is dead. Double-click its dot to put it back"
                )
            };
            self.message(Level::Info, text);
        }
        // An overload contact opened by a click looks like a fault in the circuit: say what it is.
        if let Some(doc) = self.backend.document()
            && is_overload_contact(doc.project(), symbol)
            && !self.wb.live.poles.is_closed(symbol, group)
        {
            let name = symbol_name(doc.project(), symbol);
            self.message(
                Level::Info,
                format!("{name} is opened by hand: click its dot again to close it"),
            );
        }
    }
}

fn is_overload_contact(project: &Project, symbol: SymbolId) -> bool {
    project
        .symbol(symbol)
        .is_some_and(|s| s.symbol.0.ends_with("/thermal_nc"))
}

/// A symbol's name for a tooltip: its device tag, else its library name.
fn name_on_page(project: &Project, page: PageId, symbol: SymbolId) -> String {
    project
        .symbol(symbol)
        .and_then(|s| s.device())
        .and_then(|d| project.device(d))
        .map_or_else(
            || symbol_name(project, symbol),
            |d| novo_canvas::model::drawn_tag(project, page, &d.tag),
        )
}

fn symbol_name(project: &Project, symbol: SymbolId) -> String {
    let Some(s) = project.symbol(symbol) else {
        return String::new();
    };
    match &s.role {
        SymbolRole::Device { device, .. } => project
            .device(*device)
            .map_or_else(|| s.symbol.0.clone(), |d| d.tag.to_string()),
        _ => s.symbol.0.clone(),
    }
}

#[cfg(test)]
mod tests {
    mod blind;
    mod broken;
    mod changeover;
    mod dock_resize;
    mod hold;
    mod no_drag;
    mod one_tool;
    mod operator_list;
    mod planted;
    mod safety_seal_in;
    mod select;
    mod stays_on;
    mod tripped;

    #[test]
    fn the_stop_button_drawn_in_two_rungs_moves_as_one_button() {
        let mut doc = novo_core::Document::default();
        crate::app::example::door::build_door_example(&mut doc).unwrap();
        let project = doc.project();
        let stop: Vec<_> = project
            .symbols()
            .filter(|s| s.device().is_some() && symbol_name(project, s.id).ends_with("-S3"))
            .map(|s| s.id)
            .collect();
        assert!(stop.len() >= 2, "the roller door draws -S3 in two rungs");
        let group = together(project, stop[0]);
        for id in &stop {
            assert!(group.contains(id), "every drawing of -S3 moves together");
        }
    }

    #[test]
    fn the_status_line_names_only_what_the_page_has() {
        assert!(live_status(false, false).contains("no supply"));
        assert!(!live_status(false, true).contains("pole badge"));
        assert!(live_status(true, true).contains("pole badge"));
        let bare = live_status(true, false);
        assert!(!bare.contains("pole badge") && bare.contains("Why?"));
    }

    use super::*;
    use novo_core::{Document, Endpoint, Pin, Placement, Point};

    fn block(tx: &mut novo_core::Tx<'_>, page: PageId, y: f64, role: SymbolRole) -> SymbolId {
        tx.place_symbol(
            page,
            "test/block",
            Placement::at(Point::new(0.0, y)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
            role,
        )
        .unwrap()
    }

    /// L1 feed, a contact, a load. Returns the page and the contact.
    fn circuit(doc: &mut Document) -> (PageId, SymbolId) {
        let (out, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let feed = block(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
                let contact = block(tx, page, 40.0, SymbolRole::Unassigned);
                tx.update::<novo_core::SymbolInstance>(contact, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                let load = block(tx, page, 80.0, SymbolRole::Unassigned);
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(contact, 0))?;
                tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(load, 0))?;
                Ok((page, contact))
            })
            .unwrap();
        out
    }

    #[test]
    fn closing_a_pole_lights_the_wire_behind_it() {
        let mut doc = Document::default();
        let (page, contact) = circuit(&mut doc);
        let mut live = LiveView::default();
        let carrying = |live: &mut LiveView| {
            let solved = live.solved(doc.project(), 0.0);
            lit_wires(doc.project(), page, solved)
                .iter()
                .filter(|w| matches!(w.live, Live::Carries(_)))
                .count()
        };
        // The wire from the feed to the contact is lit at rest; the one
        // behind the contact is not.
        assert_eq!(carrying(&mut live), 1);
        live.flip(contact, 0);
        assert_eq!(carrying(&mut live), 2);
        live.flip(contact, 0);
        assert_eq!(carrying(&mut live), 1);
        live.flip_together(doc.project(), contact, 0);
        assert!(live.poles.is_closed(contact, 0));
    }

    #[test]
    fn current_paths_run_from_a_supply_to_the_load_and_skip_dead_ends() {
        let mut doc = Document::default();
        let (contact, stub, load) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let feed = block(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
                let neutral = block(tx, page, 200.0, SymbolRole::PotentialFeed { potential: n });
                let contact = block(tx, page, 40.0, SymbolRole::Unassigned);
                tx.update::<novo_core::SymbolInstance>(contact, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                let load = block(tx, page, 80.0, SymbolRole::Unassigned);
                // A second closed contact leading to a symbol nothing flows in.
                let stub = block(tx, page, 120.0, SymbolRole::Unassigned);
                tx.update::<novo_core::SymbolInstance>(stub, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                let beyond = block(tx, page, 160.0, SymbolRole::Unassigned);
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(contact, 0))?;
                tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(load, 0))?;
                tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(stub, 0))?;
                tx.connect(Endpoint::pin(stub, 1), Endpoint::pin(beyond, 0))?;
                tx.connect(Endpoint::pin(load, 1), Endpoint::pin(neutral, 1))?;
                Ok((contact, stub, load))
            })
            .unwrap()
            .0;
        let project = doc.project();
        let sinks = BTreeSet::from([load]);
        let paths = |poles: &PoleState| {
            let netlist = project.netlist();
            let solution = novo_sim::solve(project, &netlist, poles);
            let nets = super::flow::flow_nets(project, &netlist, &solution, poles, &sinks);
            let on = |s: SymbolId, pin: u16| {
                netlist
                    .net_of(Endpoint::pin(s, pin))
                    .is_some_and(|n| nets.contains(&n))
            };
            (on(contact, 0), on(contact, 1), on(stub, 1))
        };
        // At rest nothing is closed, so no route exists.
        assert_eq!(paths(&PoleState::all_open()), (false, false, false));
        let mut poles = PoleState::all_open();
        poles.set(contact, 0, true);
        poles.set(stub, 0, true);
        // Feed side and load side are on the route; the stub beyond is not.
        assert_eq!(paths(&poles), (true, true, false));
    }

    fn part(
        tx: &mut novo_core::Tx<'_>,
        page: PageId,
        key: &str,
        y: f64,
        role: SymbolRole,
    ) -> SymbolId {
        let id = tx
            .place_symbol(
                page,
                key,
                Placement::at(Point::new(0.0, y)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                role,
            )
            .unwrap();
        if key.contains("contact") {
            tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
                .unwrap();
        }
        id
    }

    /// Start button, hold contact of -K1 in parallel, coil -K1.
    fn seal_in(doc: &mut Document) -> (SymbolId, SymbolId, SymbolId, novo_core::DeviceId) {
        let (out, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let k1 = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
                let feed = part(
                    tx,
                    page,
                    "t/feed",
                    0.0,
                    SymbolRole::PotentialFeed { potential: l1 },
                );
                let neutral = part(
                    tx,
                    page,
                    "t/feed",
                    10.0,
                    SymbolRole::PotentialFeed { potential: n },
                );
                let start = part(tx, page, "t/contact/no", 20.0, SymbolRole::Unassigned);
                // Not -K1's yet: only the hand moves it.
                let hold = part(tx, page, "t/contact/no", 30.0, SymbolRole::Unassigned);
                let role = SymbolRole::Device {
                    device: k1,
                    main: true,
                };
                let coil = part(tx, page, "t/coil", 40.0, role);
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(start, 0))?;
                tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(hold, 0))?;
                tx.connect(Endpoint::pin(start, 1), Endpoint::pin(coil, 0))?;
                tx.connect(Endpoint::pin(hold, 1), Endpoint::pin(coil, 0))?;
                tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(neutral, 1))?;
                Ok((start, hold, coil, k1))
            })
            .unwrap();
        out
    }

    /// A contact closed by hand before it belonged to the coil must not
    /// stay latched once the coil drops out.
    #[test]
    fn a_contact_follows_its_coil_not_an_old_click() {
        let mut doc = Document::default();
        let (start, hold, coil, k1) = seal_in(&mut doc);
        let mut live = LiveView::default();
        let state = |live: &mut LiveView, doc: &Document| {
            let s = live.solved(doc.project(), 0.0);
            (
                s.settled.energized.contains(&coil),
                s.settled.poles.is_closed(hold, 0),
            )
        };
        // The stale click: the hold contact closed by hand feeds the coil.
        live.flip(hold, 0);
        assert_eq!(state(&mut live, &doc), (true, true));
        // The view is restarted before the contact is assigned.
        live.invalidate();
        // It becomes -K1's contact: the coil is off, so it opens.
        doc.transact("Assign", |tx| {
            tx.update::<novo_core::SymbolInstance>(hold, |s| {
                s.role = SymbolRole::Device {
                    device: k1,
                    main: false,
                };
            })
        })
        .unwrap();
        assert_eq!(state(&mut live, &doc), (false, false), "follows the coil");
        // Press start: the coil pulls in and closes it; released: it holds.
        live.flip(start, 0);
        assert_eq!(state(&mut live, &doc), (true, true));
        live.flip(start, 0);
        assert_eq!(state(&mut live, &doc), (true, true), "sealed in");
        // Breaker open (nothing feeds): both drop and stay down.
        live.poles = PoleState::all_open();
        live.invalidate();
        assert_eq!(state(&mut live, &doc), (false, false));
    }

    fn three_pole(doc: &mut Document) -> SymbolId {
        let (id, _) = doc
            .transact("Breaker", |tx| {
                let page = tx.add_page("1")?;
                let q = block(tx, page, 0.0, SymbolRole::Unassigned);
                tx.update::<novo_core::SymbolInstance>(q, |s| {
                    s.pass_through = vec![vec![0, 1]; 3]
                })?;
                Ok(q)
            })
            .unwrap();
        id
    }

    #[test]
    fn a_click_switches_all_poles_of_a_breaker_together() {
        let mut doc = Document::default();
        let q = three_pole(&mut doc);
        let mut live = LiveView::default();
        live.flip_together(doc.project(), q, 1);
        assert!((0..3).all(|g| live.poles.is_closed(q, g)));
        live.flip_together(doc.project(), q, 2);
        assert!((0..3).all(|g| !live.poles.is_closed(q, g)));
    }

    #[test]
    fn a_pole_override_moves_one_pole_and_the_next_click_puts_them_back_in_step() {
        let mut doc = Document::default();
        let q = three_pole(&mut doc);
        let page = doc.project().symbol(q).unwrap().page;
        let mut live = LiveView::default();
        live.flip_together(doc.project(), q, 0);
        live.flip(q, 1);
        assert!(live.poles.is_closed(q, 0) && !live.poles.is_closed(q, 1));
        let badges = pole_badges(doc.project(), page, &live.poles);
        assert!(badges.iter().all(|b| b.mixed));
        // Clicking the open pole closes every pole; clicking a closed one opens them.
        live.flip_together(doc.project(), q, 1);
        assert!((0..3).all(|g| live.poles.is_closed(q, g)));
        let badges = pole_badges(doc.project(), page, &live.poles);
        assert!(badges.iter().all(|b| !b.mixed));
        live.flip(q, 2);
        live.flip_together(doc.project(), q, 0);
        assert!((0..3).all(|g| !live.poles.is_closed(q, g)));
    }

    #[test]
    fn single_pole_symbols_of_one_device_switch_together_and_a_pushbutton_springs_back() {
        let mut doc = Document::default();
        let (page, poles) = doc
            .transact("Breaker", |tx| {
                let page = tx.add_page("1")?;
                let f1 = tx.add_device(novo_core::DeviceTag::product("F1"), "")?;
                let s1 = tx.add_device(novo_core::DeviceTag::product("S1"), "")?;
                let mut ids = Vec::new();
                for _ in 0..3 {
                    let id = block(
                        tx,
                        page,
                        0.0,
                        SymbolRole::Device {
                            device: f1,
                            main: true,
                        },
                    );
                    tx.update::<novo_core::SymbolInstance>(id, |s| {
                        s.symbol = novo_core::SymbolKey("iec/protection/mcb_1p".into());
                        s.pass_through = vec![vec![0, 1]]
                    })?;
                    ids.push(id);
                }
                let push = block(
                    tx,
                    page,
                    0.0,
                    SymbolRole::Device {
                        device: s1,
                        main: true,
                    },
                );
                tx.update::<novo_core::SymbolInstance>(push, |s| {
                    s.symbol = novo_core::SymbolKey("iec/operators/pushbutton_no".into());
                    s.pass_through = vec![vec![0, 1]]
                })?;
                ids.push(push);
                Ok((page, ids))
            })
            .unwrap()
            .0;
        let project = doc.project();
        let mut live = LiveView::default();
        live.reset_poles(project);
        // Breaker halves start on and switch off together from any one of them.
        assert!(poles[..3].iter().all(|&p| live.poles.is_closed(p, 0)));
        live.flip_together(project, poles[1], 0);
        assert!(poles[..3].iter().all(|&p| !live.poles.is_closed(p, 0)));
        live.flip(poles[2], 0);
        assert!(
            pole_badges(project, page, &live.poles)
                .iter()
                .filter(|b| poles[..3].contains(&b.symbol))
                .all(|b| b.mixed)
        );
        // A pushbutton is closed only while held.
        let push = poles[3];
        assert!(is_momentary(project, push) && !is_momentary(project, poles[0]));
        assert!(!live.poles.is_closed(push, 0));
        live.press(project, push, 0);
        assert!(live.poles.is_closed(push, 0));
        live.release(project);
        assert!(!live.poles.is_closed(push, 0));
        assert!(!live.latched(project, push));
        // Latched down by Shift+click, and still so after a plain press (B7-1097).
        live.flip_together(project, push, 0);
        assert!(live.latched(project, push));
        live.press(project, push, 0);
        live.release(project);
        assert!(live.latched(project, push));
    }

    #[test]
    fn the_legend_counts_nets_and_each_pole_gets_a_badge() {
        let mut doc = Document::default();
        let (page, contact) = circuit(&mut doc);
        let mut live = LiveView::default();
        live.flip(contact, 0);
        let solved = live.solved(doc.project(), 0.0);
        let wires = lit_wires(doc.project(), page, solved);
        let l = legend(&wires, doc.project(), page, solved);
        assert_eq!(l.carried.len(), 1);
        assert_eq!(*l.carried.values().next().unwrap(), 2);
        assert_eq!(l.shorted, 0);
        let badges = pole_badges(doc.project(), page, &live.poles);
        assert_eq!(badges.len(), 1);
        assert!(badges[0].closed);
        assert_eq!(badges[0].at, egui::vec2(0.0, 44.0));
    }

    #[test]
    fn line_conductors_get_separate_colours() {
        let mut doc = Document::default();
        doc.transact("Potentials", |tx| {
            for name in ["L1", "L2", "L3"] {
                tx.add_potential(name, PotentialKind::Line)?;
            }
            Ok(())
        })
        .unwrap();
        let colors: Vec<_> = doc.project().potentials().map(potential_color).collect();
        assert_eq!(colors.len(), 3);
        assert!(colors[0] != colors[1] && colors[1] != colors[2] && colors[0] != colors[2]);
    }

    /// A page with nothing to operate points at the page that has the buttons.
    #[test]
    fn a_page_without_buttons_points_to_the_page_that_has_them() {
        let mut doc = Document::default();
        let (out, _) = doc
            .transact("Draw", |tx| {
                let main = tx.add_page("1")?;
                let control = tx.add_page("2")?;
                let s1 = tx.add_device(novo_core::DeviceTag::product("S1"), "")?;
                let role = SymbolRole::Device {
                    device: s1,
                    main: true,
                };
                let start = part(tx, control, "iec/operators/pushbutton_no", 0.0, role);
                tx.update::<novo_core::SymbolInstance>(start, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                Ok((main, control))
            })
            .unwrap();
        let (main, control) = out;
        let project = doc.project();
        let rest = novo_sim::rest_state(project);
        assert!(operators(project, main, &rest).is_empty());
        let (page, name) = operator_page(project, main).expect("page 2 has a button");
        assert_eq!(page, control);
        assert!(name.starts_with('2'));
        assert!(operator_page(project, control).is_none());
    }

    /// With several control pages, the one that drives this page's contacts is named (PW-B-066).
    #[test]
    fn the_button_page_named_is_the_one_that_drives_this_pages_contacts() {
        let mut doc = Document::default();
        let (out, _) = doc
            .transact("Draw", |tx| {
                let power = tx.add_page("1")?;
                let pages = [tx.add_page("2")?, tx.add_page("3")?];
                let device = |device| SymbolRole::Device { device, main: true };
                for (page, n) in pages.into_iter().zip(1..) {
                    let s = tx.add_device(novo_core::DeviceTag::product(format!("S{n}")), "")?;
                    let start = part(tx, page, "iec/operators/pushbutton_no", 0.0, device(s));
                    tx.update::<novo_core::SymbolInstance>(start, |s| {
                        s.pass_through = vec![vec![0, 1]]
                    })?;
                }
                let k2 = tx.add_device(novo_core::DeviceTag::product("K2"), "")?;
                part(tx, pages[1], "iec/coils/relay", 40.0, device(k2));
                part(tx, power, "iec/contacts/no", 0.0, device(k2));
                Ok((power, pages))
            })
            .unwrap();
        let (power, pages) = out;
        let project = doc.project();
        assert_eq!(operator_page(project, power).unwrap().0, pages[1]);
        // A page with no contacts of theirs keeps the first page with a button.
        assert_eq!(operator_page(project, pages[1]).unwrap().0, pages[0]);
    }

    /// The Operate list holds the hand devices only, with plain-words state.
    #[test]
    fn the_operate_list_shows_buttons_not_coil_driven_contacts() {
        let mut doc = Document::default();
        let (out, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let s1 = tx.add_device(novo_core::DeviceTag::product("S1"), "")?;
                let k1 = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
                let dev = |device, main| SymbolRole::Device { device, main };
                let start = part(tx, page, "iec/operators/pushbutton_no", 0.0, dev(s1, true));
                let seal = part(tx, page, "iec/contacts/contact_no", 10.0, dev(k1, false));
                part(tx, page, "iec/relays/coil", 20.0, dev(k1, true));
                tx.update::<novo_core::SymbolInstance>(start, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                Ok((page, start, seal))
            })
            .unwrap();
        let (page, start, _seal) = out;
        let project = doc.project();
        let rest = novo_sim::rest_state(project);
        let ops = operators(project, page, &rest);
        assert_eq!(ops.len(), 1, "the seal-in contact belongs to a coil");
        assert_eq!(
            (ops[0].symbol, ops[0].state, ops[0].active),
            (start, "released", false)
        );
        let mut pressed = rest.clone();
        pressed.set_all(project, start, true);
        let ops = operators(project, page, &pressed);
        assert_eq!((ops[0].state, ops[0].active), ("pressed", true));
        assert!(ops[0].momentary);
        // B5-11: a contact that differs because of a defect is not a press.
        let ops = operators_against(project, page, &rest, &pressed, &rest);
        assert_eq!((ops[0].state, ops[0].active), ("released", false));
        let shown = handle_poles(project, page, &rest, &pressed, &[]);
        assert_eq!(shown.is_closed(start, 0), rest.is_closed(start, 0));
    }

    #[test]
    fn a_hidden_open_contact_leaves_the_breaker_handle_on() {
        let mut doc = Document::default();
        let (out, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let f1 = tx.add_device(novo_core::DeviceTag::product("F1"), "")?;
                let role = SymbolRole::Device {
                    device: f1,
                    main: true,
                };
                let breaker = part(tx, page, "iec/protection/breaker_1p", 0.0, role);
                tx.update::<novo_core::SymbolInstance>(breaker, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                Ok((page, breaker))
            })
            .unwrap();
        let (page, breaker) = out;
        let project = doc.project();
        let rest = novo_sim::rest_state(project);
        let mut open = rest.clone();
        open.set_all(project, breaker, false);
        // Tripped, or a fault the person was told about: the handle shows off.
        let shown = handle_poles(project, page, &rest, &open, &[]);
        assert!(!shown.is_closed(breaker, 0));
        let shown = handle_poles(project, page, &rest, &open, &["-F1"]);
        assert!(shown.is_closed(breaker, 0));
    }

    /// PC2-200: a fuse is pulled, not switched, and a blown one looks like a good one.
    #[test]
    fn a_blown_fuse_does_not_show_on_its_row() {
        let mut doc = Document::default();
        let (out, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let f1 = tx.add_device(novo_core::DeviceTag::product("F1"), "")?;
                let role = SymbolRole::Device {
                    device: f1,
                    main: true,
                };
                let fuse = part(tx, page, "iec/protection/fuse_3p", 0.0, role);
                tx.update::<novo_core::SymbolInstance>(fuse, |s| {
                    s.pass_through = vec![vec![0, 1]]
                })?;
                Ok((page, fuse))
            })
            .unwrap();
        let (page, fuse) = out;
        let project = doc.project();
        let rest = novo_sim::rest_state(project);
        let mut blown = rest.clone();
        blown.set_all(project, fuse, !rest.is_closed(fuse, 0));
        let ops = operators_against(project, page, &rest, &blown, &rest);
        assert_eq!(
            (ops[0].kind, ops[0].state, ops[0].action, ops[0].active),
            ("fuse", "fitted", "Pull", false)
        );
        let ops = operators_against(project, page, &blown, &blown, &rest);
        assert_eq!((ops[0].state, ops[0].action), ("pulled", "Put back"));
        let shown = handle_poles(project, page, &rest, &blown, &[]);
        assert_eq!(shown.is_closed(fuse, 0), rest.is_closed(fuse, 0));
    }
}

#[cfg(test)]
mod hover_tests {
    use super::*;

    #[test]
    fn distance_to_a_segment_clamps_at_its_ends() {
        let a = egui::pos2(0.0, 0.0);
        let b = egui::pos2(10.0, 0.0);
        assert_eq!(distance_to_segment(egui::pos2(5.0, 3.0), a, b), 3.0);
        assert_eq!(distance_to_segment(egui::pos2(-4.0, 3.0), a, b), 5.0);
        assert_eq!(distance_to_segment(egui::pos2(1.0, 1.0), a, a), 2f32.sqrt());
    }
}

#[cfg(test)]
mod lesson_badge_tests {
    use crate::app::gate1_tests::Drive;

    /// PC2-116: in a lesson a badge click works the device and leaves the Inspector shut.
    #[test]
    fn a_pole_badge_in_a_lesson_selects_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::from_secs(3600);
        d.app.start_lesson_now("live-view");
        d.frame();
        let page = d.app.current_page().unwrap();
        let project = d.app.document().unwrap().project();
        let badge = super::pole_badges(project, page, &novo_sim::PoleState::all_open())
            .into_iter()
            .next()
            .expect("the first page has a switch");
        d.app.live_pole_clicked(badge.symbol, badge.group, true);
        d.frame();
        assert!(d.app.canvas.schematic().unwrap().selection().is_empty());
    }
}

#[cfg(test)]
mod fuse_card_tests {
    use super::{is_fuse, operators};
    use novo_core::{DeviceTag, Document, Page, Pin, Placement, Point, SymbolInstance, SymbolRole};

    /// PC2-200: the card said "breaker, off, Switch on" for a blown fuse and gave the fault away.
    #[test]
    fn a_blown_fuse_reads_as_a_fuse_left_in() {
        let mut doc = Document::default();
        let ((page, symbol), _) = doc
            .transact("set up", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<Page>(page, |p| p.structure = "+CAB".parse().unwrap())?;
                let f = tx.add_device(DeviceTag::parse("-F1").unwrap(), "")?;
                let symbol = tx.place_symbol(
                    page,
                    "iec/protection/fuse",
                    Placement::at(Point::new(40.0, 40.0)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                    SymbolRole::Device {
                        device: f,
                        main: true,
                    },
                )?;
                tx.update::<SymbolInstance>(symbol, |s| s.pass_through = vec![vec![0, 1]])?;
                Ok((page, symbol))
            })
            .unwrap();
        let project = doc.project();
        assert!(is_fuse(project, symbol));
        let rest = novo_sim::rest_state(project);
        let ops = operators(project, page, &rest);
        let op = &ops[0];
        assert_eq!((op.kind, op.state, op.action), ("fuse", "fitted", "Pull"));
    }
}

#[cfg(test)]
mod wire_tip_tests {
    use super::*;

    /// B7-583: "Carries nothing · 24.0 V DC" contradicted itself.
    #[test]
    fn a_dead_wire_names_no_voltage() {
        let none: BTreeMap<PotentialId, (String, ())> = BTreeMap::new();
        let volts = Some("24.0 V DC".to_owned());
        assert_eq!(
            wire_tip(&Live::Dead, &none, volts, false),
            "Carries nothing"
        );
        let zero = Some("0 V".to_owned());
        assert_eq!(
            wire_tip(&Live::Dead, &none, zero, false),
            "Carries nothing · 0 V"
        );
    }
}
