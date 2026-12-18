//! Hoist in 3D (`sim.hoist3d`, Simulate > Hoist in 3D, or the button in Hoist run): the hook of
//! a simulated hoist drawn on a generic overhead crane. The numbers come from the hoist loop of
//! the Hoist run window (hook height, the conditions it reports, the heights of the bound limit
//! switches); the crane around them is a generic picture, see `CRANE_PICTURE_LEAVES_OUT`.

use super::crane::setup::{CraneSetup, JibSetup, SecondBridge, UnitRelays};
use super::crane::state::{ModelSlot, Status};
use super::hoist_run::conditions;
use super::{Level, NovoApp};
use eframe::egui;
use novo_machine::cl_winch_loop::ClWinchModule;
use novo_machine::hoist_loop::{HoistModule, LimitKind};
use novo_machine::port::CircuitPort;
use novo_machine::swing::{DEFAULT_DAMPING_RATIO, SWING_MODEL_LEAVES_OUT, Swing};
use novo_view3d::camera::ViewPreset;
use novo_view3d::crane::jib::{self, JibLayout, JibState};
use novo_view3d::crane::{
    CRANE_PICTURE_LEAVES_OUT, CraneLayout, CraneState, Lamp, LimitFlag, LimitMark, TravelMark,
    block_bounds, build, hook_bounds, machine_bounds, rope_length_mm,
};
use novo_view3d::crane_model::MODEL_PICTURE_LEAVES_OUT;
use novo_view3d::crane_runway::{self, RUNWAY_PICTURE_LEAVES_OUT, Zone, ZoneLayout};
use novo_view3d::palette::View3dTheme;
use novo_view3d::widget::{View3d, ViewOptions};
use novo_view3d::{Look, MeshLibrary, Scene};
use std::sync::Arc;

const VIEW_ID: u64 = 0x4801_5700;

/// The two-bridge scene with what it was built from: layout, zones, the lit zone, the states.
type BuiltRunway = (
    CraneLayout,
    ZoneLayout,
    Option<Zone>,
    Vec<CraneState>,
    Arc<Scene>,
);

/// What the Hoist in 3D window remembers.
pub(crate) struct Hoist3d {
    pub(super) open: bool,
    view: View3d,
    library: Arc<MeshLibrary>,
    layout: CraneLayout,
    bridge_m: f32,
    trolley_m: f32,
    /// Which hoist of the run the picture follows, by index.
    follow: usize,
    /// The travel axes (by device tag) of a Drive run that move the bridge and the trolley.
    bridge_axis: Option<String>,
    trolley_axis: Option<String>,
    /// The swing of the hook along the runway (x) and across the span (z), and the axis speeds of
    /// the last frame, from which the acceleration is taken.
    swing: [Swing; 2],
    last_speed: [f64; 2],
    /// A second bridge on the runway, its zones and its own swing and speeds.
    second: Option<SecondBridge>,
    zones: ZoneLayout,
    /// The relays of the first crane's distance unit in the schematic.
    unit: UnitRelays,
    swing2: [Swing; 2],
    last_speed2: [f64; 2],
    /// The scene of two bridges on one runway with what it was built from.
    built_runway: Option<BuiltRunway>,
    /// The setup as the project last had it, read from or written to the project info.
    synced: CraneSetup,
    /// The scene of the last frame and what it was built from, so an unchanged picture is not
    /// uploaded again.
    built: Option<(CraneLayout, CraneState, Arc<Scene>)>,
    /// A slewing jib crane instead of the bridge crane, when the project is one.
    pub(super) jib: Option<JibSetup>,
    /// The jib scene of the last frame and what it was built from.
    jib_built: Option<JibFrame>,
    revision: u64,
    needs_fit: bool,
    pending_preset: Option<ViewPreset>,
    /// Frame the hook on the next frame.
    frame_hook: bool,
    frame_block: bool,
    /// The crane model of the user's own that replaces the generic crane, when one is asked for.
    pub(super) model: ModelSlot,
    /// The scene of the model's last frame with what it was built from, and the meshes it needs.
    model_built: Option<ModelFrame>,
    /// Whether everything that rides with the trolley cleared the end-limit flags in the last
    /// frame of the generic crane (`None`: no flag, or the user's own model). Read by the scene dump.
    pub(super) flags_clear: Option<bool>,
    /// Whether the trolley cleared the end trucks in the last frame of the generic crane.
    pub(super) ends_clear: Option<bool>,
}

/// One frame of the jib picture: what it was built from, so an unchanged picture is not built and
/// uploaded again.
struct JibFrame {
    layout: CraneLayout,
    jib: JibLayout,
    outreach_m: f32,
    state: CraneState,
    turn: JibState,
    scene: Arc<Scene>,
}

/// One frame of the moving model: what it was built from, so an unchanged picture is not built
/// and uploaded again.
struct ModelFrame {
    generation: u64,
    highlight: Option<usize>,
    state: CraneState,
    load: Option<[f32; 3]>,
    layout: CraneLayout,
    scene: Arc<Scene>,
    library: Arc<MeshLibrary>,
}

impl Default for Hoist3d {
    fn default() -> Self {
        let layout = CraneLayout::default();
        Self {
            open: false,
            view: View3d::new(VIEW_ID),
            library: Arc::new(MeshLibrary::new()),
            // Near one end, so a travel drive that runs forward has room to go.
            bridge_m: layout.runway_m * 0.2,
            trolley_m: layout.span_m * 0.5,
            layout,
            follow: 0,
            bridge_axis: None,
            trolley_axis: None,
            swing: [new_swing(), new_swing()],
            last_speed: [0.0; 2],
            second: None,
            zones: ZoneLayout::default(),
            unit: UnitRelays::default(),
            swing2: [new_swing(), new_swing()],
            last_speed2: [0.0; 2],
            built_runway: None,
            synced: CraneSetup::default(),
            built: None,
            jib: None,
            jib_built: None,
            revision: 0,
            needs_fit: true,
            pending_preset: None,
            frame_hook: false,
            frame_block: false,
            model: ModelSlot::default(),
            model_built: None,
            flags_clear: None,
            ends_clear: None,
        }
    }
}

fn new_swing() -> Swing {
    Swing::new(4.0, DEFAULT_DAMPING_RATIO).expect("the default swing numbers are valid")
}

/// What the picture says about a model that holds only a hoist unit.
const HOIST_UNIT_LEAVES_OUT: &[&str] = &[
    "Your model has no rails or girders, so its hook and hoist solids stand in the generic crane: the runway, bridge, trolley and rope around them are not yours, and the drum does not turn",
];

/// What one frame of travel did to the picture: the positions of the bridge and the trolley and
/// the hook's lean, in the order (x, z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Travel {
    pub bridge_m: f32,
    pub trolley_m: f32,
    pub swing_rad: [f32; 2],
    /// An axis ran past the end of the runway or the span and the picture holds at the end.
    pub bridge_at_end: bool,
    pub trolley_at_end: bool,
    /// The jib's angle, radians clockwise seen from above (a jib crane; 0 for a bridge crane).
    pub slew_rad: f32,
}

impl Hoist3d {
    /// What the project remembers of the picture, as the window has it now.
    fn setup(&self) -> CraneSetup {
        CraneSetup {
            layout: self.layout,
            bridge_m: self.bridge_m,
            trolley_m: self.trolley_m,
            bridge_axis: self.bridge_axis.clone(),
            trolley_axis: self.trolley_axis.clone(),
            model: self.model.want().cloned(),
            jib: self.jib.clone(),
            second: self.second.clone(),
            zones: self.zones,
            unit: self.unit.clone(),
        }
    }

    /// Puts a setup read from the project into the window.
    fn apply(&mut self, s: &CraneSetup) {
        self.layout = s.layout;
        self.bridge_m = s.bridge_m;
        self.trolley_m = s.trolley_m;
        self.bridge_axis = s.bridge_axis.clone();
        self.trolley_axis = s.trolley_axis.clone();
        self.model.set_want(s.model.clone());
        self.jib = s.jib.clone();
        self.second = s.second.clone();
        self.zones = s.zones;
        self.unit = s.unit.clone();
        self.needs_fit = true;
    }

    /// One frame of travel: the axes that drive the bridge and the trolley give a position and a
    /// speed (`None` for an axis that is not driven or has no run), the swing steps with the
    /// acceleration of each axis over `dt_s`. `rope_m` is the length of the rope.
    pub(super) fn travel(
        &mut self,
        dt_s: f64,
        driven: [Option<(f64, f64)>; 2],
        rope_m: f64,
    ) -> Travel {
        let start = [f64::from(self.bridge_m), f64::from(self.trolley_m)];
        let (bridge_end, trolley_end) = self.travel_ends();
        let end = [f64::from(bridge_end), f64::from(trolley_end)];
        let lo = [0.0, f64::from(self.trolley_floor_m())];
        step_travel(
            dt_s,
            driven,
            rope_m,
            start,
            end,
            lo,
            &mut self.swing,
            &mut self.last_speed,
        )
    }

    /// The same for the second bridge, which always rides the generic crane's runway and span.
    pub(super) fn travel_second(
        &mut self,
        dt_s: f64,
        driven: [Option<(f64, f64)>; 2],
        rope_m: f64,
    ) -> Option<Travel> {
        let b = self.second.as_ref()?;
        let start = [f64::from(b.bridge_m), f64::from(b.trolley_m)];
        let end = [
            f64::from(self.layout.runway_m),
            f64::from(self.layout.span_m),
        ];
        let lo = [
            0.0,
            f64::from(novo_view3d::crane::size::TROLLEY_END_CLEARANCE / 1000.0),
        ];
        Some(step_travel(
            dt_s,
            driven,
            rope_m,
            start,
            end,
            lo,
            &mut self.swing2,
            &mut self.last_speed2,
        ))
    }

    /// One frame of a slewing jib: the slew axis gives its position (m along the pitch circle of
    /// the slew ring, radius `ring_m`) and speed, the angle is the start plus position over radius,
    /// and the hook leans against the tangential acceleration of the outreach (the same one
    /// pendulum as for a travel axis, across the jib: the picture's x).
    pub(super) fn jib_travel(
        &mut self,
        dt_s: f64,
        slew: Option<(f64, f64)>,
        ring_m: f64,
        rope_m: f64,
    ) -> Travel {
        let Some(j) = self.jib.clone() else {
            return self.travel(dt_s, [None, None], rope_m);
        };
        let (p, v) = slew.unwrap_or((0.0, 0.0));
        let angle = f64::from(j.start_deg).to_radians() + p / ring_m;
        // Clockwise carries the hook towards -x at angle 0.
        let tangential = -v / ring_m * f64::from(j.outreach_m);
        if dt_s > 0.0 {
            let jump = slew.is_some() && self.last_speed[0] == 0.0 && tangential.abs() > 3.0;
            let accel = if slew.is_some() && !jump {
                ((tangential - self.last_speed[0]) / dt_s).clamp(-10.0, 10.0)
            } else {
                0.0
            };
            self.swing[0].set_length_m(rope_m);
            self.swing[0].step(dt_s, accel);
            self.swing[1].set_length_m(rope_m);
            self.swing[1].step(dt_s, 0.0);
        }
        self.last_speed[0] = tangential;
        Travel {
            bridge_m: 0.0,
            trolley_m: j.outreach_m,
            swing_rad: [
                self.swing[0].angle_rad() as f32,
                self.swing[1].angle_rad() as f32,
            ],
            bridge_at_end: false,
            trolley_at_end: false,
            slew_rad: angle as f32,
        }
    }

    /// The jib scene for `state`, rebuilt only when something it is built from changed.
    fn jib_scene(&mut self, state: &CraneState, turn: &JibState) -> Arc<Scene> {
        let (Some(j), layout) = (self.jib.as_ref(), self.layout) else {
            return self.scene_for(state);
        };
        let jl = JibLayout {
            reach_m: j.reach_m,
            mast_m: j.mast_m,
        };
        let outreach = j.outreach_m;
        if let Some(f) = &self.jib_built
            && f.layout == layout
            && f.jib == jl
            && f.outreach_m == outreach
            && f.state == *state
            && f.turn == *turn
        {
            return f.scene.clone();
        }
        self.revision += 1;
        let mut scene = jib::build(&layout, &jl, outreach, state, turn);
        scene.revision = self.revision;
        novo_view3d::crane_parts::ensure(Arc::make_mut(&mut self.library), &scene);
        let scene = Arc::new(scene);
        self.jib_built = Some(JibFrame {
            layout,
            jib: jl,
            outreach_m: outreach,
            state: state.clone(),
            turn: turn.clone(),
            scene: scene.clone(),
        });
        scene
    }

    /// How close the trolley may come to either end of the girder, m. The generic crane keeps its
    /// drum and body off the end trucks and their buffers; a model of the user's own has no such
    /// margin (its own extent is the limit).
    fn trolley_floor_m(&self) -> f32 {
        match self.model.motion() {
            Some(m) if m.unit.is_none() => 0.0,
            _ => novo_view3d::crane::size::TROLLEY_END_CLEARANCE / 1000.0,
        }
    }

    /// How far the bridge and the trolley can travel, m: the model's rails and girder when one is
    /// shown, else the runway and the span of the generic crane.
    fn travel_ends(&self) -> (f32, f32) {
        match self.model.motion() {
            Some(m) if m.unit.is_none() => (m.rig.extent_m[0], m.rig.extent_m[1]),
            _ => (self.layout.runway_m, self.layout.span_m),
        }
    }

    /// The typed start position of the bridge, m.
    #[cfg(test)]
    pub(super) fn bridge_start_m(&self) -> f32 {
        self.bridge_m
    }

    /// The hook is still swinging enough to be worth another frame.
    fn swinging(&self) -> bool {
        self.swing
            .iter()
            .any(|s| s.angle_rad().abs() > 2e-4 || s.rate_rad_s().abs() > 2e-4)
    }
}

/// One frame of travel for one bridge: positions held inside `lo..end` and the swing stepped with
/// the acceleration of each axis.
#[allow(clippy::too_many_arguments)]
fn step_travel(
    dt_s: f64,
    driven: [Option<(f64, f64)>; 2],
    rope_m: f64,
    start: [f64; 2],
    end: [f64; 2],
    lo: [f64; 2],
    swing: &mut [Swing; 2],
    last_speed: &mut [f64; 2],
) -> Travel {
    let mut pos = [0.0; 2];
    let mut at_end = [false; 2];
    for i in 0..2 {
        let (p, v) = driven[i].unwrap_or((0.0, 0.0));
        let want = start[i] + p;
        pos[i] = want.clamp(lo[i], (end[i] - lo[i]).max(lo[i]));
        at_end[i] = (want - pos[i]).abs() > 1e-6;
        // An axis held at its end of the picture has no speed to swing the hook with.
        let v = if at_end[i] { 0.0 } else { v };
        if dt_s > 0.0 {
            // A speed that appears from nothing (a run starting) is not a jolt.
            let jump = driven[i].is_some() && last_speed[i] == 0.0 && v.abs() > 3.0;
            let accel = if driven[i].is_some() && !jump {
                ((v - last_speed[i]) / dt_s).clamp(-10.0, 10.0)
            } else {
                0.0
            };
            swing[i].set_length_m(rope_m);
            swing[i].step(dt_s, accel);
        }
        last_speed[i] = v;
    }
    Travel {
        bridge_m: pos[0] as f32,
        trolley_m: pos[1] as f32,
        swing_rad: [swing[0].angle_rad() as f32, swing[1].angle_rad() as f32],
        slew_rad: 0.0,
        bridge_at_end: at_end[0],
        trolley_at_end: at_end[1],
    }
}

/// The picture's numbers for one hoist: its hook, the limit flags and whether it reports a problem.
pub(super) fn state_of(module: Option<&HoistModule>, bridge_m: f32, trolley_m: f32) -> CraneState {
    let Some(m) = module else {
        return CraneState {
            bridge_m,
            trolley_m,
            ..Default::default()
        };
    };
    CraneState {
        user: None,
        bridge_m,
        trolley_m,
        hook_m: m.height_m() as f32,
        swing_rad: [0.0; 2],
        lamps: [Lamp::Off; 2],
        slack_m: 0.0,
        warning: !conditions(m).is_empty(),
        bridge_limits: Vec::new(),
        trolley_limits: Vec::new(),
        limits: m
            .binding
            .limits
            .iter()
            .map(|l| LimitMark {
                height_m: (l.binding.actuate_at_mm / 1000.0) as f32,
                kind: match l.kind {
                    LimitKind::Upper => LimitFlag::Upper,
                    LimitKind::Lower => LimitFlag::Lower,
                },
            })
            .collect(),
    }
}

/// What the picture leaves out when it follows a closed-loop winch of Drive run.
const WINCH_PICTURE_LEAVES_OUT: &[&str] = &[
    "A closed-loop winch is drawn as a hook on a vertical rope at its height; the ground it may rest on and the load cell reading are in the line above the picture, not drawn; slack rope lies in a heap beside the block (at most 12 pieces); the brake and drive state are the two lamps on the control box",
    "The swing is the same one-pendulum model as for a hoist, from the travel axes picked here; a rope that hangs at an angle from the start is not drawn",
];

/// The picture's numbers for one closed-loop winch of Drive run: its hook, the limit flags and
/// whether the drive tripped or the rope reports a problem.
pub(super) fn winch_state_of(m: &ClWinchModule, bridge_m: f32, trolley_m: f32) -> CraneState {
    let lamps = m.snapshot().map_or([Lamp::Off; 2], |s| {
        [
            match s.brake_state {
                novo_drive::brake::BrakeState::Released => Lamp::Green,
                novo_drive::brake::BrakeState::Applied => Lamp::Amber,
            },
            if s.drive.fault.is_some() {
                Lamp::Red
            } else if s.hook_speed_m_s.abs() > 0.005 {
                Lamp::Green
            } else {
                Lamp::Off
            },
        ]
    });
    CraneState {
        user: None,
        lamps,
        slack_m: m.snapshot().map_or(0.0, |s| s.slack_m as f32),
        bridge_m,
        trolley_m,
        hook_m: m.height_m() as f32,
        swing_rad: [0.0; 2],
        warning: m
            .snapshot()
            .is_some_and(|s| s.drive.fault.is_some() || s.slack_m > 0.0 || m.lifting_inhibited()),
        bridge_limits: Vec::new(),
        trolley_limits: Vec::new(),
        limits: m
            .binding
            .limits
            .iter()
            .map(|l| LimitMark {
                height_m: (l.binding.actuate_at_mm / 1000.0) as f32,
                kind: match l.kind {
                    LimitKind::Upper => LimitFlag::Upper,
                    LimitKind::Lower => LimitFlag::Lower,
                },
            })
            .collect(),
    }
}

/// The line under the controls for a closed-loop winch: where the hook is and what it does.
pub(super) fn winch_line(m: &ClWinchModule) -> String {
    let s = m.snapshot();
    let v = s.map_or(0.0, |s| s.hook_speed_m_s);
    let way = if v.abs() < 0.005 {
        "standing"
    } else if v > 0.0 {
        "rising"
    } else {
        "lowering"
    };
    let mut line = format!(
        "{}: hook {:+.2} m from its start, {:.2} m/s, {way}",
        m.id,
        m.height_m(),
        v.abs()
    );
    if let Some(s) = s {
        if s.resting {
            line.push_str(" \u{b7} resting on the ground");
        }
        if s.slack_m > 0.005 {
            line.push_str(&format!(" \u{b7} slack rope {:.0} mm", s.slack_m * 1000.0));
        }
        if let Some(f) = s.drive.fault {
            line.push_str(&format!(" \u{b7} drive tripped ({})", f.code()));
        }
    }
    if let Some(pct) = m.load_pct() {
        line.push_str(&format!(" \u{b7} load {pct:.0} % of rated"));
    }
    line
}

/// The end limits of a travel axis as flag positions in the picture: the start of the axis plus the
/// distance set on its motor. Nothing without an axis or a project.
pub(super) fn travel_marks(
    project: Option<&novo_core::Project>,
    axis: Option<&str>,
    start_m: f32,
) -> Vec<TravelMark> {
    let (Some(project), Some(axis)) = (project, axis) else {
        return Vec::new();
    };
    super::drive_run::travel_limits_of(project, axis)
        .into_iter()
        .map(|(forward, m)| TravelMark {
            position_m: start_m + m as f32,
            kind: if forward {
                LimitFlag::Upper
            } else {
                LimitFlag::Lower
            },
        })
        .collect()
}

/// The line under the controls: where the hook is and what it does.
pub(super) fn hook_line(module: &HoistModule) -> String {
    let h = module.height_m();
    let v = module.snapshot().map_or(0.0, |s| s.hook_speed_m_s);
    let way = if v.abs() < 0.005 {
        "standing"
    } else if v > 0.0 {
        "rising"
    } else {
        "lowering"
    };
    format!(
        "{}: hook {:+.2} m from its start, {:.2} m/s, {way}",
        module.id,
        h,
        v.abs()
    )
}

impl NovoApp {
    /// Keeps the window and the project in step. A setup the project holds that the window does
    /// not (a project just opened, an undo) is taken into the window; a setup the user changed in
    /// the window is saved in the project, one undo step, once the mouse button is up so a drag
    /// is not a hundred steps.
    fn sync_crane_setup(&mut self, ctx: &egui::Context, axes: &[String]) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let stored = CraneSetup::from_properties(&doc.project().info().properties)
            .without_missing_axes(axes);
        let g = &mut self.wb.sim_windows.hoist.three_d;
        if stored != g.synced {
            g.apply(&stored);
            g.synced = stored;
            return;
        }
        let now = g.setup();
        if now == g.synced || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        g.synced = now.clone();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Crane picture", |tx| {
            tx.set_info(|i| now.write_properties(&mut i.properties))
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.message(Level::Error, format!("Crane picture: {e}")),
        }
    }

    /// The zone each crane's distance unit reports, read from its relays in the live view: the unit's
    /// outputs are closed while the way is clear, so a stop relay that has dropped out is the stop
    /// zone, a slow-down relay that has dropped out the slow-down zone. `None` for a crane without
    /// relays set (`crane3d.unit.*`, `crane3d.second.unit.*`), with Live off or relays the drawing
    /// does not have.
    fn unit_zones(&mut self) -> [Option<Zone>; 2] {
        let g = &self.wb.sim_windows.hoist.three_d;
        let relays = [
            g.unit.clone(),
            g.second
                .as_ref()
                .map(|b| b.unit.clone())
                .unwrap_or_default(),
        ];
        if !self.wb.live.on || !relays.iter().any(UnitRelays::is_set) {
            return [None; 2];
        }
        let Some(doc) = self.backend.document() else {
            return [None; 2];
        };
        let mut circuit = super::hoist_run::LiveCircuit::new(&mut self.wb.live, doc.project());
        circuit.settle(0.0);
        relays.map(|r| {
            let known = r
                .slow
                .iter()
                .chain(&r.stop)
                .all(|t| circuit.knows_device(t));
            if !r.is_set() || !known {
                return None;
            }
            if r.stop.iter().any(|t| !circuit.is_energised(t)) {
                Some(Zone::Stop)
            } else if r.slow.as_ref().is_some_and(|t| !circuit.is_energised(t)) {
                Some(Zone::Slow)
            } else {
                Some(Zone::Clear)
            }
        })
    }

    pub(super) fn toggle_hoist_3d(&mut self) {
        self.wb.sim_windows.hoist.three_d.open ^= true;
    }

    pub(super) fn hoist_3d_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.hoist.three_d.open {
            return;
        }
        let dark = ctx.global_style().visuals.dark_mode;
        let reduced = self.settings.reduce_motion;
        let mut open = true;
        let mut start = false;
        let mut open_drive = false;
        let running = self.wb.sim_windows.hoist.is_running();
        // The hoists of Hoist run, then the closed-loop winches of Drive run.
        let hoists = self.wb.sim_windows.hoist.hoist_ids();
        let hoist_count = hoists.len();
        let names: Vec<String> = hoists
            .into_iter()
            .chain(self.wb.sim_windows.drive_run.winch_ids())
            .collect();
        if self.wb.sim_windows.hoist.three_d.follow >= names.len().max(1) {
            self.wb.sim_windows.hoist.three_d.follow = 0;
        }
        let follow = self.wb.sim_windows.hoist.three_d.follow;
        // What the picture needs of the hoist, taken before the window borrows the state mutably.
        let line = match follow.checked_sub(hoist_count) {
            None => self.wb.sim_windows.hoist.module_at(follow).map(hook_line),
            Some(i) => self.wb.sim_windows.drive_run.winch_at(i).map(winch_line),
        };
        // The travel axes of the project, and what the axes picked for the bridge and the trolley
        // did this frame.
        let axes: Vec<String> = self
            .backend
            .document()
            .map(|d| super::drive_run::travel_ids(d.project()))
            .unwrap_or_default();
        self.sync_crane_setup(ctx, &axes);
        {
            let wake = ctx.clone();
            let g = &mut self.wb.sim_windows.hoist.three_d;
            if g.model.update(move || wake.request_repaint()) {
                g.needs_fit = true;
            }
            if matches!(g.model.status(), Status::Reading { .. }) {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let dt = f64::from(ctx.input(|i| i.stable_dt).clamp(0.0, 0.1));
        let hook_m = match follow.checked_sub(hoist_count) {
            None => self
                .wb
                .sim_windows
                .hoist
                .module_at(follow)
                .map_or(0.0, |m| m.height_m() as f32),
            Some(i) => self
                .wb
                .sim_windows
                .drive_run
                .winch_at(i)
                .map_or(0.0, |m| m.height_m() as f32),
        };
        let driven = {
            let g = &self.wb.sim_windows.hoist.three_d;
            let drive = &self.wb.sim_windows.drive_run;
            [
                g.bridge_axis.as_deref().and_then(|id| drive.travel_of(id)),
                g.trolley_axis.as_deref().and_then(|id| drive.travel_of(id)),
            ]
        };
        let rope_m = {
            let g = &self.wb.sim_windows.hoist.three_d;
            f64::from(match g.model.motion() {
                Some(m) if m.unit.is_none() => m.rig.rope_length_mm(hook_m),
                _ => rope_length_mm(&g.layout, hook_m),
            }) / 1000.0
        };
        let jib = self.wb.sim_windows.hoist.three_d.jib.clone();
        let travel = if let Some(j) = &jib {
            let ring_m = match (&j.slew_axis, self.backend.document()) {
                (Some(tag), Some(d)) => super::drive_run::slew_ring_m(d.project(), tag),
                _ => 1.0,
            };
            let slew = j
                .slew_axis
                .as_deref()
                .and_then(|id| self.wb.sim_windows.drive_run.travel_of(id));
            self.wb
                .sim_windows
                .hoist
                .three_d
                .jib_travel(dt, slew, ring_m, rope_m)
        } else {
            self.wb.sim_windows.hoist.three_d.travel(dt, driven, rope_m)
        };
        // The slew end limits as angles at the jib's start angle, for the flags on the foundation.
        let slew_marks: Vec<TravelMark> = match (&jib, self.backend.document()) {
            (Some(j), Some(d)) => j
                .slew_axis
                .as_deref()
                .map(|tag| {
                    let ring_m = super::drive_run::slew_ring_m(d.project(), tag);
                    super::drive_run::travel_limits_of(d.project(), tag)
                        .into_iter()
                        .map(|(forward, m)| TravelMark {
                            position_m: j.start_deg.to_radians() + (m / ring_m) as f32,
                            kind: if forward {
                                LimitFlag::Upper
                            } else {
                                LimitFlag::Lower
                            },
                        })
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        // The second bridge: its hook, axes and travel this frame.
        let second = if self.wb.sim_windows.hoist.three_d.jib.is_some() {
            None
        } else {
            let f = self
                .wb
                .sim_windows
                .hoist
                .three_d
                .second
                .as_ref()
                .map(|b| b.follow.min(names.len().saturating_sub(1)));
            f.and_then(|f| {
                let hook = match f.checked_sub(hoist_count) {
                    None => self
                        .wb
                        .sim_windows
                        .hoist
                        .module_at(f)
                        .map_or(0.0, |m| m.height_m() as f32),
                    Some(i) => self
                        .wb
                        .sim_windows
                        .drive_run
                        .winch_at(i)
                        .map_or(0.0, |m| m.height_m() as f32),
                };
                let driven2 = {
                    let g = &self.wb.sim_windows.hoist.three_d;
                    let drive = &self.wb.sim_windows.drive_run;
                    let b = g.second.as_ref()?;
                    [
                        b.bridge_axis.as_deref().and_then(|id| drive.travel_of(id)),
                        b.trolley_axis.as_deref().and_then(|id| drive.travel_of(id)),
                    ]
                };
                let rope2 = f64::from(rope_length_mm(
                    &self.wb.sim_windows.hoist.three_d.layout,
                    hook,
                )) / 1000.0;
                let t = self
                    .wb
                    .sim_windows
                    .hoist
                    .three_d
                    .travel_second(dt, driven2, rope2)?;
                let base = match f.checked_sub(hoist_count) {
                    None => self
                        .wb
                        .sim_windows
                        .hoist
                        .module_at(f)
                        .map(|m| state_of(Some(m), t.bridge_m, t.trolley_m)),
                    Some(i) => self
                        .wb
                        .sim_windows
                        .drive_run
                        .winch_at(i)
                        .map(|m| winch_state_of(m, t.bridge_m, t.trolley_m)),
                }
                .unwrap_or_else(|| state_of(None, t.bridge_m, t.trolley_m));
                let g = &self.wb.sim_windows.hoist.three_d;
                let b = g.second.as_ref()?;
                let project = self.backend.document().map(|d| d.project());
                Some((
                    t,
                    CraneState {
                        swing_rad: t.swing_rad,
                        bridge_limits: travel_marks(project, b.bridge_axis.as_deref(), b.bridge_m),
                        trolley_limits: travel_marks(
                            project,
                            b.trolley_axis.as_deref(),
                            b.trolley_m,
                        ),
                        ..base
                    },
                ))
            })
        };
        // What the distance units of the schematic say, while Live is on: one zone per crane.
        let units = self.unit_zones();
        let lit = units.iter().flatten().copied().max_by_key(|z| match z {
            Zone::Clear => 0,
            Zone::Slow => 1,
            Zone::Stop => 2,
        });
        let hoist_state = match follow.checked_sub(hoist_count) {
            None => self
                .wb
                .sim_windows
                .hoist
                .module_at(follow)
                .map(|m| state_of(Some(m), travel.bridge_m, travel.trolley_m)),
            Some(i) => self
                .wb
                .sim_windows
                .drive_run
                .winch_at(i)
                .map(|m| winch_state_of(m, travel.bridge_m, travel.trolley_m)),
        };
        // The end limits of the picked axes, as flags: where the axis starts plus the distance
        // set on the motor.
        let (bridge_marks, trolley_marks) = {
            let g = &self.wb.sim_windows.hoist.three_d;
            let project = self.backend.document().map(|d| d.project());
            (
                travel_marks(project, g.bridge_axis.as_deref(), g.bridge_m),
                travel_marks(project, g.trolley_axis.as_deref(), g.trolley_m),
            )
        };
        let (bridge_end, trolley_end) = self.wb.sim_windows.hoist.three_d.travel_ends();
        let outside = [(&bridge_marks, bridge_end), (&trolley_marks, trolley_end)]
            .iter()
            .map(|(marks, end)| {
                marks
                    .iter()
                    .filter(|m| !(0.0..=*end).contains(&m.position_m))
                    .count()
            })
            .sum::<usize>();
        let g = &mut self.wb.sim_windows.hoist.three_d;
        let swinging = g.swinging();
        let drive_running = self.wb.sim_windows.drive_run.is_running();
        let drive_run = &self.wb.sim_windows.drive_run;
        let axis_status = |id: &str| drive_run.travel_status(id);
        // The window opens at the right edge: the Live card at the left keeps its buttons. It
        // lives on the Foreground layer like Drive run, so the two raise each other when clicked
        // (on the Middle layer Drive run always covered it, and the controls under it could not
        // be reached).
        super::panel::dialog(ctx, "Hoist in 3D", [760.0, 650.0])
            .default_pos([(ctx.content_rect().max.x - 770.0).max(310.0), 80.0])
            .order(egui::Order::Foreground)
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                // The controls scroll in what the picture leaves: the picture takes the free
                // height, at least PICTURE_MIN_PX, so it stays usable at 1366x768.
                let controls_h = (ui.available_height() - PICTURE_MIN_PX - 36.0).max(90.0);
                egui::ScrollArea::vertical()
                    .id_salt("hoist3d_controls")
                    .max_height(controls_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if names.len() > 1 {
                        follow_picker(ui, "hoist3d_follow", &names, &mut g.follow);
                    }
                    let mut refit = false;
                    let unit = g.model.motion().is_some_and(|m| m.unit.is_some());
                    let model_on = g.model.shown() && !unit;
                    let (bridge_end, trolley_end) = g.travel_ends();
                    if let Some(j) = g.jib.as_mut() {
                        ui.label("Outreach");
                        let top = j.reach_m;
                        number_f32(ui, &mut j.outreach_m, 0.5..=top, "m")
                            .on_hover_text("Where the hoist stands along the jib, from the mast axis");
                        ui.label("Jib");
                        refit |= number_f32(ui, &mut j.reach_m, 2.0..=30.0, "m").changed();
                        ui.label("Mast");
                        refit |= number_f32(ui, &mut j.mast_m, 2.0..=30.0, "m")
                            .on_hover_text("Height of the underside of the jib")
                            .changed();
                        ui.label(if j.slew_axis.is_some() {
                            "Slew start"
                        } else {
                            "Slew"
                        });
                        number_f32(ui, &mut j.start_deg, -720.0..=720.0, "\u{b0}")
                            .on_hover_text("Clockwise seen from above; 0 is along +z");
                        j.outreach_m = j.outreach_m.min(j.reach_m);
                        ui.label("Hook start");
                        number_f32(ui, &mut g.layout.hook_start_m, 0.5..=25.0, "m");
                    } else {
                        ui.label(if g.bridge_axis.is_some() {
                            "Bridge start"
                        } else {
                            "Bridge"
                        });
                        ui.add(
                            egui::DragValue::new(&mut g.bridge_m)
                                .range(0.0..=bridge_end)
                                .speed(0.05)
                                .suffix(" m"),
                        );
                        ui.label(if g.trolley_axis.is_some() {
                            "Trolley start"
                        } else {
                            "Trolley"
                        });
                        ui.add(
                            egui::DragValue::new(&mut g.trolley_m)
                                .range(0.0..=trolley_end)
                                .speed(0.05)
                                .suffix(" m"),
                        );
                    }
                    if !model_on && g.jib.is_none() {
                        ui.label("Runway");
                        refit |= ui
                            .add(
                                egui::DragValue::new(&mut g.layout.runway_m)
                                    .range(4.0..=80.0)
                                    .suffix(" m"),
                            )
                            .changed();
                        ui.label("Span");
                        refit |= ui
                            .add(
                                egui::DragValue::new(&mut g.layout.span_m)
                                    .range(2.0..=40.0)
                                    .suffix(" m"),
                            )
                            .changed();
                        ui.label("Rail height");
                        refit |= ui
                            .add(
                                egui::DragValue::new(&mut g.layout.rail_m)
                                    .range(3.0..=30.0)
                                    .suffix(" m"),
                            )
                            .changed();
                        ui.label("Hook start");
                        ui.add(
                            egui::DragValue::new(&mut g.layout.hook_start_m)
                                .range(0.5..=25.0)
                                .suffix(" m"),
                        )
                        .on_hover_text(
                            "Height of the top of the hook block above the floor at hook height 0",
                        );
                    }
                    {
                        let mut with_load = g.layout.load_m.is_some();
                        if ui.checkbox(&mut with_load, "Load").changed() {
                            g.layout.load_m = with_load.then_some([1.2, 0.8, 0.8]);
                        }
                    }
                    if ui.button("Fit").clicked() || refit {
                        g.needs_fit = true;
                    }
                    if ui
                        .button("Hook")
                        .on_hover_text("Frame the hook, the rope and the load")
                        .clicked()
                    {
                        g.frame_hook = true;
                    }
                    if ui
                        .button("Block")
                        .on_hover_text("Close-up of the hook block")
                        .clicked()
                    {
                        g.frame_block = true;
                    }
                    for (label, preset) in [
                        ("Front", ViewPreset::Front),
                        ("Side", ViewPreset::Right),
                        ("Iso", ViewPreset::Iso),
                    ] {
                        if ui.button(label).clicked() {
                            g.pending_preset = Some(preset);
                        }
                    }
                    super::crane::ui::bar(ui, &mut g.model);
                });
                let (bridge_end, trolley_end) = g.travel_ends();
                g.bridge_m = g.bridge_m.clamp(0.0, bridge_end);
                g.trolley_m = g.trolley_m.clamp(0.0, trolley_end);
                ui.horizontal_wrapped(|ui| {
                    if let Some(j) = g.jib.as_mut() {
                        ui.label("Slew driven by");
                        axis_picker(ui, "hoist3d_slew_axis", &axes, &mut j.slew_axis);
                        if j.slew_axis.is_some() {
                            ui.weak(format!(
                                "Jib {:+.1}\u{b0}, swing {:+.1}\u{b0} across the jib",
                                travel.slew_rad.to_degrees(),
                                travel.swing_rad[0].to_degrees()
                            ));
                        }
                    } else {
                        ui.label("Bridge driven by");
                        axis_picker(ui, "hoist3d_bridge_axis", &axes, &mut g.bridge_axis);
                        ui.label("Trolley driven by");
                        axis_picker(ui, "hoist3d_trolley_axis", &axes, &mut g.trolley_axis);
                    }
                });
                if g.jib.is_none() {
                    // One row: the box and the zone the gap lies in. The setup folds away so the
                    // picture keeps its height at 1366x768.
                    ui.horizontal_wrapped(|ui| {
                        let mut two = g.second.is_some();
                        if ui
                            .checkbox(&mut two, "Second bridge")
                            .on_hover_text("A second crane on the same runway, with its zones")
                            .changed()
                        {
                            g.second = two.then(|| SecondBridge::new(&g.layout));
                            g.needs_fit = true;
                        }
                        if let Some((t2, _)) = &second {
                            let gap = (t2.bridge_m - travel.bridge_m).abs()
                                - novo_view3d::crane_runway::truck_len_m();
                            let (word, kind) =
                                match novo_view3d::crane_runway::zone_of(gap, &g.zones) {
                                    Zone::Clear => ("Clear", 0),
                                    Zone::Slow => ("Slow-down zone", 1),
                                    Zone::Stop => ("Stop zone", 2),
                                };
                            let text = format!("Gap between the bridges {gap:.1} m (model, estimate): {word}");
                            if kind == 0 {
                                ui.weak(text);
                            } else {
                                // A zone is information about the picture, not a fault: bold, not
                                // the warning colour (keeps the view3d problem census down).
                                ui.strong(text);
                            }
                            if units.iter().any(Option::is_some) {
                                let word = |u: Option<Zone>| match u {
                                    None => "no reading",
                                    Some(Zone::Clear) => "clear",
                                    Some(Zone::Slow) => "slow-down: unit output open",
                                    Some(Zone::Stop) => "stop: unit outputs open",
                                };
                                ui.label(format!(
                                    "Distance units (read from the schematic): crane 1 {}; crane 2 {}",
                                    word(units[0]),
                                    word(units[1])
                                ))
                                .on_hover_text(
                                    "From the relays of each distance unit in the live view; the strips are lit with the worse of the two.",
                                );
                            }
                            ui.weak("Not a safety function")
                                .on_hover_text(
                                    "The zones are a picture of the distances you set. The distance unit and the safety circuit in the schematic decide; nothing here stops a crane.",
                                );
                        }
                    });
                    let (runway, span) = (g.layout.runway_m, g.layout.span_m);
                    let mut zones = g.zones;
                    if let Some(b) = g.second.as_mut() {
                        egui::CollapsingHeader::new("Second bridge setup")
                            .id_salt("hoist3d_second_setup")
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Start");
                                    number_f32(ui, &mut b.bridge_m, 0.0..=runway, "m");
                                    ui.label("Trolley");
                                    number_f32(ui, &mut b.trolley_m, 0.0..=span, "m");
                                    if names.len() > 1 {
                                        follow_picker(ui, "hoist3d_follow2", &names, &mut b.follow);
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Bridge driven by");
                                    axis_picker(
                                        ui,
                                        "hoist3d_bridge_axis2",
                                        &axes,
                                        &mut b.bridge_axis,
                                    );
                                    ui.label("Trolley driven by");
                                    axis_picker(
                                        ui,
                                        "hoist3d_trolley_axis2",
                                        &axes,
                                        &mut b.trolley_axis,
                                    );
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Slow-down within");
                                    number_f32(ui, &mut zones.slow_m, 0.1..=40.0, "m (estimate)");
                                    ui.label("Stop within");
                                    number_f32(ui, &mut zones.stop_m, 0.1..=40.0, "m (estimate)");
                                });
                            });
                        zones.stop_m = zones.stop_m.min(zones.slow_m);
                    }
                    g.zones = zones;
                    egui::CollapsingHeader::new("Distance unit relays")
                        .id_salt("hoist3d_unit_relays")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.weak("Relay device tags; a dropped-out relay reads as its zone (Live on).");
                            unit_relay_row(ui, "hoist3d_unit1", "Crane 1", &mut g.unit);
                            if let Some(b) = g.second.as_mut() {
                                unit_relay_row(ui, "hoist3d_unit2", "Crane 2", &mut b.unit);
                            }
                        });
                }
                if axes.is_empty() {
                    ui.weak("No travel axis");
                    super::window_help::add(
                        ui.ctx(),
                        "No travel axis in this project: enter a moving mass under Travel drive \
                         in a motor's property sheet, run it in Simulate > Drive run, then pick \
                         it here.",
                    );
                } else if (g.bridge_axis.is_some()
                    || g.trolley_axis.is_some()
                    || g.jib.as_ref().is_some_and(|j| j.slew_axis.is_some()))
                    && !drive_running
                {
                    super::window_help::add(ui.ctx(), "The axes move while Drive run runs.");
                    if ui.button("Drive run").clicked() {
                        open_drive = true;
                    }
                }
                let slew_axis = g.jib.as_ref().and_then(|j| j.slew_axis.clone());
                // Every line that comes and goes with the run (the hook line, the axis states, the
                // ends reached, the swing) stands in one block of fixed height, one row each, cut
                // at the window edge: a line appearing at an end stop must not push the picture
                // down or widen the window.
                let axis_states: Vec<String> = [
                    g.bridge_axis.as_deref(),
                    g.trolley_axis.as_deref(),
                    slew_axis.as_deref(),
                ]
                .into_iter()
                .flatten()
                .filter_map(axis_status)
                .collect();
                let swing = (g.jib.is_none() && (g.bridge_axis.is_some() || g.trolley_axis.is_some()))
                    .then_some(travel.swing_rad);
                let ends = [travel.bridge_at_end, travel.trolley_at_end];
                for (at_end, what) in ends.into_iter().zip(["bridge", "trolley"]) {
                    if at_end {
                        super::window_help::add(
                            ui.ctx(),
                            format!(
                                "The {what} went past the end of the picture: it holds at the end (the drive does not know)."
                            ),
                        );
                    }
                }
                if outside > 0 {
                    super::window_help::add(
                        ui.ctx(),
                        format!("{outside} end limit(s) lie outside the picture and are not drawn."),
                    );
                }
                let rows = status_rows(
                    line.as_deref(),
                    running,
                    ends,
                    outside,
                    &axis_states,
                    swing,
                );
                for (text, warn) in rows {
                    let rich = if warn {
                        egui::RichText::new(text).color(crate::theme::ui_palette().warning)
                    } else {
                        egui::RichText::new(text)
                    };
                    ui.add(egui::Label::new(rich).truncate());
                }
                if line.is_none() && !running {
                    ui.horizontal(|ui| {
                        ui.weak("No run");
                        if ui.button("Hoist run").clicked() {
                            start = true;
                        }
                    });
                    super::window_help::add(
                        ui.ctx(),
                        "No run: the hook stands at its start. Press Start in Hoist run.",
                    );
                }
                    });
                let unit = g.model.motion().is_some_and(|m| m.unit.is_some());
                let model_on = g.model.shown() && !unit;
                let state = CraneState {
                    user: g.model.motion().and_then(|m| m.unit.cloned()),
                    swing_rad: travel.swing_rad,
                    bridge_limits: bridge_marks,
                    trolley_limits: trolley_marks,
                    ..hoist_state
                        .clone()
                        .unwrap_or_else(|| state_of(None, travel.bridge_m, travel.trolley_m))
                };
                let (scene, library) = if g.jib.is_some() {
                    let turn = JibState {
                        slew_rad: travel.slew_rad,
                        limits: slew_marks.clone(),
                    };
                    let scene = g.jib_scene(&state, &turn);
                    (scene, g.library.clone())
                } else if let Some((_, state2)) = &second {
                    g.runway_picture(&[state.clone(), state2.clone()], lit)
                } else {
                    g.picture(&state)
                };
                g.flags_clear = match g.model.motion() {
                    _ if g.jib.is_some() => None,
                    Some(m) if state.user.is_none() => {
                        novo_view3d::crane_motion::trolley_clear_of_limit_flags(&scene, m.rig)
                    }
                    _ => novo_view3d::crane::trolley_clear_of_limit_flags(&scene),
                };
                g.ends_clear = (g.jib.is_none()
                    && (g.model.motion().is_none() || state.user.is_some()))
                .then(|| novo_view3d::crane::trolley_clear_of_end_trucks(&scene));
                let theme = if dark {
                    View3dTheme::Dark
                } else {
                    View3dTheme::Light
                };
                let now = ui.input(|i| i.time);
                if g.needs_fit {
                    g.needs_fit = false;
                    g.pending_preset = g.pending_preset.or(Some(ViewPreset::Iso));
                }
                if let Some(p) = g.pending_preset.take() {
                    g.view
                        .go_to_bounds(p, &machine_bounds(&scene), now, reduced);
                }
                if std::mem::take(&mut g.frame_block) {
                    // The close-up is of the drawn crane; a placed model has its own hook view.
                    if g.model.shown() || g.jib.is_some() {
                        g.frame_hook = true;
                    } else {
                        g.view
                            .frame_bounds(&block_bounds(&g.layout, &state), now, reduced);
                    }
                }
                if std::mem::take(&mut g.frame_hook) {
                    let b = g
                        .model
                        .motion()
                        .filter(|m| m.unit.is_none() && g.jib.is_none())
                        .and_then(|m| m.rig.hook_view(state.hook_m))
                        .or_else(|| g.model.hook_bounds())
                        .unwrap_or_else(|| {
                            if g.jib.is_some() {
                                machine_bounds(&scene)
                            } else {
                                hook_bounds(&g.layout, &state)
                            }
                        });
                    g.view.frame_bounds(&b, now, reduced);
                }
                let height = (ui.available_height() - 36.0).max(PICTURE_MIN_PX);
                ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                    g.view.show(
                        ui,
                        &scene,
                        &library,
                        &Look::for_theme(theme),
                        ViewOptions {
                            reduced_motion: reduced,
                        },
                    );
                });
                ui.label(egui::RichText::new("Picture, not measurement").strong());
                let winch_notes: &[&str] = if g.follow >= hoist_count {
                    WINCH_PICTURE_LEAVES_OUT
                } else {
                    &[]
                };
                let mut notes = String::from("Picture, not measurement:");
                let own: &[&str] = if second.is_some() {
                    RUNWAY_PICTURE_LEAVES_OUT
                } else if model_on {
                    MODEL_PICTURE_LEAVES_OUT
                } else {
                    CRANE_PICTURE_LEAVES_OUT
                };
                let unit_note: &[&str] = if unit { HOIST_UNIT_LEAVES_OUT } else { &[] };
                for line in unit_note
                    .iter()
                    .chain(own)
                    .chain(SWING_MODEL_LEAVES_OUT)
                    .chain(winch_notes)
                {
                    notes.push_str(&format!("\n\u{2022} {line}"));
                }
                super::window_help::add(ui.ctx(), notes);
                super::window_help::add(
                    ui.ctx(),
                    "The yellow line on the floor is a drawn marking, not a computed safety clearance.",
                );
                super::window_help::add(
                    ui.ctx(),
                    "The two lamps on the crane's control box show brake (left: green released, amber applied) and drive (right: green moving, red fault). They light only for a closed-loop winch in Drive run, and are dark otherwise.",
                );
            });
        if !open {
            self.wb.sim_windows.hoist.three_d.open = false;
        }
        if start {
            self.wb.sim_windows.hoist.open = true;
        }
        if open_drive {
            self.wb.sim_windows.drive_run.open = true;
        }
        if self.wb.sim_windows.hoist.three_d.open
            && (running || drive_running || swinging || second.is_some())
        {
            ctx.request_repaint();
        }
    }
}

/// Rows of the status block in Hoist in 3D: the most that can show at once (hook line, end note,
/// limits not drawn, two axis states, swing; a jib has the slew state and no swing).
const STATUS_SLOTS: usize = 6;

/// The least height of the picture in Hoist in 3D, px: the controls above it scroll instead.
const PICTURE_MIN_PX: f32 = 350.0;

/// The lines that come and go with the run, in the order of what matters: the hook line, the end
/// note, the limits not drawn, the axis states, the swing. Never more than `STATUS_SLOTS`.
fn status_rows(
    line: Option<&str>,
    running: bool,
    at_end: [bool; 2],
    outside: usize,
    axis_states: &[String],
    swing_rad: Option<[f32; 2]>,
) -> Vec<(String, bool)> {
    let mut rows: Vec<(String, bool)> = Vec::new();
    match line {
        Some(text) => rows.push((text.to_string(), false)),
        None if running => rows.push(("This run has no hoist.".into(), false)),
        None => {}
    }
    let ends: Vec<&str> = [(at_end[0], "bridge"), (at_end[1], "trolley")]
        .into_iter()
        .filter_map(|(e, what)| e.then_some(what))
        .collect();
    if !ends.is_empty() {
        let who = if ends.len() == 2 {
            "bridge and the trolley are".to_string()
        } else {
            format!("{} is", ends[0])
        };
        rows.push((
            format!("\u{2022} The {who} at the end of the picture"),
            true,
        ));
    }
    if outside > 0 {
        rows.push((format!("\u{2022} {outside} end limit(s) not drawn"), false));
    }
    rows.extend(axis_states.iter().map(|t| (t.clone(), false)));
    if let Some(swing) = swing_rad {
        rows.push((
            format!(
                "Swing {:+.1}\u{b0} along the runway, {:+.1}\u{b0} across",
                swing[0].to_degrees(),
                swing[1].to_degrees()
            ),
            false,
        ));
    }
    rows.truncate(STATUS_SLOTS);
    rows
}

/// A combo box over the travel axes with "none" first.
fn axis_picker(ui: &mut egui::Ui, id: &str, axes: &[String], choice: &mut Option<String>) {
    let mut choices: Vec<(Option<String>, String)> = vec![(None, "none".to_owned())];
    choices.extend(axes.iter().map(|a| (Some(a.clone()), a.clone())));
    novo_theme::kit::dropdown_of(ui, id, choice, &choices);
}

/// One crane's distance unit relays as two text fields: the slow-down relay tag and the stop
/// relay tags (comma separated). An empty field clears the relay. The text being typed is kept
/// in egui memory per field (a typed trailing comma must survive the next frame); the field is
/// rebuilt from the relays only while it is not focused.
fn unit_relay_row(ui: &mut egui::Ui, id: &str, who: &str, unit: &mut UnitRelays) {
    // Two rows per crane: the stop relays take the rest of the width, so the field is never cut
    // at the window edge (the window is only about 740 points wide at 1366x768).
    ui.strong(who);
    ui.horizontal(|ui| {
        ui.label("Slow-down relay");
        let width = ui.available_width().clamp(90.0, 260.0);
        if let Some(text) = relay_text_field(
            ui,
            egui::Id::new((id, "slow")),
            unit.slow.clone().unwrap_or_default(),
            width,
            "=CRN+CAB1-K91",
        ) {
            let t = text.trim();
            unit.slow = (!t.is_empty()).then(|| t.to_owned());
        }
    });
    ui.horizontal(|ui| {
        ui.label("Stop relays");
        let width = (ui.available_width() - 24.0).clamp(90.0, 420.0);
        if let Some(text) = relay_text_field(
            ui,
            egui::Id::new((id, "stop")),
            unit.stop.join(", "),
            width,
            "=CRN+CAB1-K92, =CRN+CAB1-K93",
        ) {
            unit.stop = split_relays(&text);
        }
    });
}

/// The relay tags of a comma separated field, empty parts dropped.
fn split_relays(text: &str) -> Vec<String> {
    text.split(',')
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// A single-line field whose raw text lives in egui memory while it has focus; `current` is the
/// text the model shows otherwise. Returns the raw text when the user changed it this frame.
fn relay_text_field(
    ui: &mut egui::Ui,
    id: egui::Id,
    current: String,
    width: f32,
    hint: &str,
) -> Option<String> {
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| current.clone());
    let focused = ui.memory(|m| m.has_focus(id));
    if !focused {
        text = current;
    }
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(width)
            .hint_text(hint),
    );
    let changed = r.changed();
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    changed.then_some(text)
}

/// The kit dropdown over the project's travel-model names (which one the picture follows).
fn follow_picker(ui: &mut egui::Ui, id: &str, names: &[String], follow: &mut usize) {
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    novo_theme::kit::dropdown(ui, id, follow, &labels);
}

impl Hoist3d {
    /// The scene to draw and the meshes it needs: the crane model of the user's own, moving with
    /// `state`, when one is shown, else the generic crane for `state`.
    fn picture(&mut self, state: &CraneState) -> (Arc<Scene>, Arc<MeshLibrary>) {
        if let Some(m) = self.model.motion() {
            let load = self.layout.load_m;
            let fresh = self.model_built.as_ref().is_some_and(|f| {
                f.generation == m.generation
                    && f.highlight == m.highlight
                    && f.load == load
                    && f.layout == self.layout
                    && f.state == *state
            });
            if !fresh {
                self.revision += 1;
                // A hoist unit stands in the generic crane; a whole crane moves by its roles.
                let mut scene = if state.user.is_some() {
                    build(&self.layout, state)
                } else {
                    novo_view3d::crane_motion::scene_with(m.plan, m.rig, state, load, m.highlight)
                };
                scene.revision = self.revision;
                // Keep the model's meshes while only the numbers change.
                let mut library = match &self.model_built {
                    Some(f) if f.generation == m.generation => f.library.clone(),
                    _ => m.library.clone(),
                };
                if novo_view3d::crane_parts::lacks(&library, &scene) {
                    novo_view3d::crane_parts::ensure(Arc::make_mut(&mut library), &scene);
                }
                self.model_built = Some(ModelFrame {
                    generation: m.generation,
                    highlight: m.highlight,
                    state: state.clone(),
                    load,
                    layout: self.layout,
                    scene: Arc::new(scene),
                    library,
                });
                // The generic crane is built again with a newer revision when it comes back.
                self.built = None;
            }
            if let Some(f) = &self.model_built {
                return (f.scene.clone(), f.library.clone());
            }
        }
        self.model_built = None;
        (self.scene_for(state), self.library.clone())
    }

    /// The scene of two bridges on one runway (the generic crane; a model of the user's own is not
    /// drawn here), rebuilt only when the layout, the zones or the numbers changed.
    fn runway_picture(
        &mut self,
        states: &[CraneState],
        lit: Option<Zone>,
    ) -> (Arc<Scene>, Arc<MeshLibrary>) {
        self.model_built = None;
        if let Some((l, z, li, s, scene)) = &self.built_runway
            && *l == self.layout
            && *z == self.zones
            && *li == lit
            && s == states
        {
            return (scene.clone(), self.library.clone());
        }
        self.revision += 1;
        let mut scene = crane_runway::build_lit(&self.layout, states, &self.zones, lit);
        scene.revision = self.revision;
        novo_view3d::crane_parts::ensure(Arc::make_mut(&mut self.library), &scene);
        let scene = Arc::new(scene);
        self.built_runway = Some((self.layout, self.zones, lit, states.to_vec(), scene.clone()));
        (scene, self.library.clone())
    }

    /// The scene for `state`, rebuilt only when the layout or the numbers changed.
    fn scene_for(&mut self, state: &CraneState) -> Arc<Scene> {
        if let Some((l, s, scene)) = &self.built
            && *l == self.layout
            && s == state
        {
            return scene.clone();
        }
        self.revision += 1;
        let mut scene = build(&self.layout, state);
        scene.revision = self.revision;
        // The crane parts are meshes: make the ones this scene asks for and the library lacks.
        novo_view3d::crane_parts::ensure(Arc::make_mut(&mut self.library), &scene);
        let scene = Arc::new(scene);
        self.built = Some((self.layout, state.clone(), scene.clone()));
        scene
    }
}

/// A kit number field for an `f32` value (unit outside the text, outline when out of range).
fn number_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
) -> egui::Response {
    let mut v = f64::from(*value);
    let r = ui.add(
        novo_theme::kit::NumberField::new(&mut v)
            .range(f64::from(*range.start())..=f64::from(*range.end()))
            .unit(unit),
    );
    if r.changed() {
        *value = v as f32;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_block_keeps_the_most_important_rows_in_order_and_holds_the_fullest_case() {
        let states = vec!["bridge state".to_string(), "trolley state".to_string()];
        let rows = status_rows(
            Some("hook line"),
            true,
            [true, true],
            2,
            &states,
            Some([0.1, 0.2]),
        );
        let text: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(rows.len(), 6, "{text:?}");
        assert_eq!(text[0], "hook line");
        assert!(
            text[1].contains("bridge and the trolley are at the end"),
            "{text:?}"
        );
        assert!(rows[1].1, "the end note is the warning row");
        assert!(text[2].contains("2 end limit(s) not drawn"));
        assert_eq!(&text[3..5], ["bridge state", "trolley state"]);
        assert!(text[5].starts_with("Swing"));
        // No run, nothing to show; a run without a hoist says so.
        assert!(status_rows(None, false, [false; 2], 0, &[], None).is_empty());
        assert_eq!(
            status_rows(None, true, [false; 2], 0, &[], None)[0].0,
            "This run has no hoist."
        );
        // One axis at its end names it.
        let one = status_rows(None, false, [false, true], 0, &[], None);
        assert!(
            one[0].0.contains("The trolley is at the end"),
            "{:?}",
            one[0]
        );
    }

    #[test]
    fn without_a_driven_axis_the_picture_stands_where_it_was_typed_and_does_not_swing() {
        let mut g = Hoist3d::default();
        let (b, t) = (g.bridge_m, g.trolley_m);
        let travel = g.travel(0.016, [None, None], 4.0);
        assert_eq!((travel.bridge_m, travel.trolley_m), (b, t));
        assert_eq!(travel.swing_rad, [0.0, 0.0]);
        assert!(!g.swinging());
    }

    #[test]
    fn a_driven_axis_adds_its_position_to_the_typed_start() {
        let mut g = Hoist3d::default();
        let travel = g.travel(0.016, [Some((1.25, 0.0)), Some((-0.5, 0.0))], 4.0);
        assert!((travel.bridge_m - (g.bridge_m + 1.25)).abs() < 1e-5);
        assert!((travel.trolley_m - (g.trolley_m - 0.5)).abs() < 1e-5);
    }

    #[test]
    fn a_second_bridge_travels_on_its_own_start_and_swings_on_its_own() {
        let mut g = Hoist3d::default();
        assert!(g.travel_second(0.016, [None, None], 4.0).is_none());
        g.second = Some(SecondBridge::new(&g.layout));
        let start = g.second.as_ref().unwrap().bridge_m;
        let t = g
            .travel_second(0.016, [Some((-1.5, 0.0)), None], 4.0)
            .unwrap();
        assert!((t.bridge_m - (start - 1.5)).abs() < 1e-5);
        // The first bridge did not move.
        let first = g.travel(0.016, [None, None], 4.0);
        assert_eq!(first.bridge_m, g.bridge_m);
    }

    #[test]
    fn two_bridges_are_one_scene_that_is_kept_until_something_moves() {
        let mut g = Hoist3d::default();
        let a = CraneState {
            bridge_m: 2.0,
            ..Default::default()
        };
        let b = CraneState {
            bridge_m: 9.0,
            ..Default::default()
        };
        let (s1, _) = g.runway_picture(&[a.clone(), b.clone()], None);
        let (s2, _) = g.runway_picture(&[a.clone(), b.clone()], None);
        assert!(Arc::ptr_eq(&s1, &s2));
        let c = CraneState { bridge_m: 8.0, ..b };
        let (s3, _) = g.runway_picture(&[a, c], None);
        assert!(!Arc::ptr_eq(&s1, &s3));
        assert!(s3.revision > s1.revision);
    }

    #[test]
    fn an_axis_past_the_end_is_held_there_and_reported() {
        let mut g = Hoist3d::default();
        let travel = g.travel(0.016, [Some((100.0, 0.5)), Some((100.0, 0.5))], 4.0);
        assert_eq!(travel.bridge_m, g.layout.runway_m);
        // The trolley stops a drum's length short of the end truck, not on it.
        let margin = novo_view3d::crane::size::TROLLEY_END_CLEARANCE / 1000.0;
        assert!((travel.trolley_m - (g.layout.span_m - margin)).abs() < 1e-4);
        assert!(travel.bridge_at_end && travel.trolley_at_end);
        // Held axes carry no speed, so they do not swing the hook.
        assert_eq!(g.last_speed, [0.0, 0.0]);
        let travel = g.travel(0.016, [Some((-100.0, 0.0)), None], 4.0);
        assert_eq!(travel.bridge_m, 0.0);
        assert!(travel.bridge_at_end);
        let travel = g.travel(0.016, [None, Some((-100.0, 0.0))], 4.0);
        assert!((travel.trolley_m - margin).abs() < 1e-4);
        assert!(travel.trolley_at_end);
    }

    #[test]
    fn a_speed_that_appears_out_of_nothing_is_not_a_jolt() {
        let mut g = Hoist3d::default();
        // A run that starts with the axis already at speed (a window opened late) does not
        // throw the hook about.
        let _ = g.travel(0.016, [Some((3.0, 4.0)), None], 4.0);
        assert!(g.swing[0].angle_rad().abs() < 1e-9);
    }

    #[test]
    fn speeding_up_leans_the_hook_back_and_it_keeps_swinging_after_the_axis_stops() {
        let mut g = Hoist3d::default();
        // 1 m/s^2 for 2 s, then the axis stops dead.
        let mut v = 0.0;
        let mut pos = 0.0;
        let mut lean = 0.0_f32;
        for _ in 0..125 {
            v += 1.0 * 0.016;
            pos += v * 0.016;
            let t = g.travel(0.016, [Some((pos, v)), None], 4.0);
            lean = lean.min(t.swing_rad[0]);
        }
        assert!(lean < -0.05, "{lean}");
        let t = g.travel(0.016, [Some((pos, 0.0)), None], 4.0);
        assert!(t.swing_rad[0] != 0.0);
        assert!(g.swinging());
    }

    fn jib_window() -> Hoist3d {
        Hoist3d {
            jib: Some(JibSetup {
                start_deg: 10.0,
                ..JibSetup::default()
            }),
            ..Hoist3d::default()
        }
    }

    #[test]
    fn a_slew_position_is_the_arc_over_the_ring_radius_added_to_the_start_angle() {
        let mut g = jib_window();
        // A quarter turn at a ring radius of 0.9 m is an arc of 0.9 pi / 2 m.
        let arc = 0.9 * std::f64::consts::FRAC_PI_2;
        let t = g.jib_travel(0.016, Some((arc, 0.0)), 0.9, 4.0);
        let want = 10.0_f32.to_radians() + std::f32::consts::FRAC_PI_2;
        assert!((t.slew_rad - want).abs() < 1e-5, "{}", t.slew_rad);
        // No run: the jib stands at its start and the hook hangs straight.
        let still = jib_window().jib_travel(0.016, None, 0.9, 4.0);
        assert!((still.slew_rad - 10.0_f32.to_radians()).abs() < 1e-6);
        assert_eq!(still.swing_rad, [0.0, 0.0]);
        // The trolley stands at the outreach.
        assert_eq!(still.trolley_m, 5.0);
    }

    #[test]
    fn turning_clockwise_leans_the_hook_the_other_way_across_the_jib() {
        let mut g = jib_window();
        // 0.05 rad/s^2 for 2 s at a 5 m outreach: 0.25 m/s^2 along the circle.
        let (mut w, mut a) = (0.0, 0.0);
        let mut lean = 0.0_f32;
        for _ in 0..125 {
            w += 0.05 * 0.016;
            a += w * 0.016;
            let t = g.jib_travel(0.016, Some((a * 0.9, w * 0.9)), 0.9, 4.0);
            lean = lean.max(t.swing_rad[0]);
        }
        // A bridge axis speeding up towards +x leans the hook to -x; clockwise at angle 0 goes
        // towards -x, so the hook leans to +x.
        assert!(lean > 0.01, "{lean}");
        assert!(g.swinging());
    }

    #[test]
    fn the_jib_scene_is_rebuilt_only_when_something_it_is_built_from_changes() {
        let mut g = jib_window();
        let state = CraneState::default();
        let turn = JibState::default();
        let a = g.jib_scene(&state, &turn);
        let b = g.jib_scene(&state, &turn);
        assert!(Arc::ptr_eq(&a, &b));
        let turned = JibState {
            slew_rad: 0.5,
            ..JibState::default()
        };
        let c = g.jib_scene(&state, &turned);
        assert!(!Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn the_scene_changes_when_the_hook_swings_and_not_when_nothing_moved() {
        let mut g = Hoist3d::default();
        let still = CraneState::default();
        let a = g.scene_for(&still);
        let rev = g.revision;
        let b = g.scene_for(&still);
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(g.revision, rev);
        let swung = CraneState {
            swing_rad: [0.1, 0.0],
            ..Default::default()
        };
        let c = g.scene_for(&swung);
        assert!(!Arc::ptr_eq(&a, &c));
        assert!(g.revision > rev);
    }
}

#[cfg(test)]
mod relay_field_tests {
    use super::split_relays;

    #[test]
    fn a_comma_list_splits_into_trimmed_tags_and_drops_empty_parts() {
        assert_eq!(split_relays("A, B,"), vec!["A", "B"]);
        assert!(split_relays(" , ").is_empty());
    }
}
