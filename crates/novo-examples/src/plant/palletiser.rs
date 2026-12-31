//! Palletiser: a two-axis servo gantry takes boxes from the infeed conveyor and stacks them on a
//! pallet in a brick pattern, six layers high.
//!
//! The gantry axes follow setpoints the PLC writes as analog words (0..27648 over 3 m travel and
//! over 2 m height); each axis ramps at 2 m/s^2 up to 1 m/s and slows to arrive exactly. The stack is
//! judged like a real one: a box set down more than 30 mm above its support is "dropped hard", a box
//! that is not over its slot is "misplaced", columns of the same pattern more than three layers high
//! "collapse", and the boxes of the bottom layer are crushed when the weight above them per box
//! exceeds the cardboard's 450 N.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const PALLETISER_ST: &str = "\
(* Palletiser: a box at the end of the infeed is gripped, lifted, carried over the pallet and set
   down in its slot. Layers alternate between pattern A (3 boxes) and B (2 boxes, shifted half a
   box). After 6 layers the full pallet is sent away. Teaching example. *)
PROGRAM Palletiser
VAR
    box_at AT %IX0.0 : BOOL;   (* box at the end of the infeed *)
    held   AT %IX0.1 : BOOL;   (* gripper holds a box *)
    start  AT %IX1.0 : BOOL;
    grip   AT %QX0.0 : BOOL;
    belt   AT %QX0.1 : BOOL;
    sendoff AT %QX0.2 : BOOL;
    xs     AT %QW64 : INT;     (* x setpoint, 0..27648 = 0..3 m *)
    zs     AT %QW66 : INT;     (* z setpoint, 0..27648 = 0..2 m *)
    xc     AT %IW64 : INT;
    zc     AT %IW66 : INT;
    x      : REAL;
    z      : REAL;
    xt     : REAL;
    zt     : REAL;
    layers : INT;
    layer  : INT;
    idx    : INT;
    per    : INT;
    odd    : BOOL;
    step   : INT;
    run    : BOOL;
    in_pos : BOOL;
    moved  : BOOL;
    ready  : BOOL;
    settle : TON;
    gp     : TON;
    out    : TON;
END_VAR

layers := 6;
moved := FALSE;
IF NOT ready THEN
    xt := 0.5; zt := 1.6;   (* stay where the gantry stands until the first box is gripped *)
    ready := TRUE;
END_IF;
x := INT_TO_REAL(xc) * 3.0 / 27648.0;
z := INT_TO_REAL(zc) * 2.0 / 27648.0;
in_pos := x - xt < 0.003 AND xt - x < 0.003 AND z - zt < 0.003 AND zt - z < 0.003;
settle(IN := in_pos, PT := T#300ms);
run := run OR start;
belt := run AND NOT box_at;
odd := layer = 1 OR layer = 3 OR layer = 5;
IF odd THEN per := 2; ELSE per := 3; END_IF;

IF step = 0 AND run AND box_at AND NOT held THEN
    xt := 0.5;   (* the empty gantry first travels high over the stack, and only then goes down *)
    moved := TRUE;
    step := 9;
END_IF;
IF step = 9 AND settle.Q AND NOT moved THEN
    zt := 0.5;
    moved := TRUE;
    step := 1;
END_IF;
IF step = 1 AND settle.Q AND NOT moved THEN
    moved := TRUE;
    step := 2;
END_IF;
grip := step >= 2 AND step <= 5;
gp(IN := step = 2 AND held, PT := T#300ms);
IF step = 2 AND gp.Q THEN
    zt := 1.6;
    moved := TRUE;
    step := 3;
END_IF;
IF step = 3 AND settle.Q AND NOT moved THEN
    moved := TRUE;
    IF odd THEN
        xt := 2.0 - 0.2 + 0.4 * INT_TO_REAL(idx);
    ELSE
        xt := 2.0 - 0.4 + 0.4 * INT_TO_REAL(idx);
    END_IF;
    step := 4;
END_IF;
IF step = 4 AND settle.Q AND NOT moved THEN
    moved := TRUE;
    zt := 0.15 + 0.2 * INT_TO_REAL(layer);
    step := 5;
END_IF;
IF step = 5 AND settle.Q AND NOT moved THEN
    moved := TRUE;
    step := 6;
END_IF;
IF step = 6 AND NOT held THEN
    zt := 1.6;
    moved := TRUE;
    step := 7;
END_IF;
IF step = 7 AND settle.Q AND NOT moved THEN
    moved := TRUE;
    idx := idx + 1;
    IF idx >= per THEN
        idx := 0;
        layer := layer + 1;
    END_IF;
    IF layer >= layers THEN
        step := 8;
    ELSE
        step := 0;
    END_IF;
END_IF;
out(IN := step = 8, PT := T#2s);
sendoff := step = 8;
IF step = 8 AND out.Q THEN
    layer := 0;
    idx := 0;
    step := 0;
END_IF;
xs := REAL_TO_INT(xt * 27648.0 / 3.0);
zs := REAL_TO_INT(zt * 27648.0 / 2.0);
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Start",
        address: "%IX1.0",
        momentary: true,
    },
    Operator {
        label: "Feed box",
        address: "%IX1.1",
        momentary: true,
    },
];

pub const X_RANGE_M: f64 = 3.0;
pub const Z_RANGE_M: f64 = 2.0;
const V_MAX: f64 = 1.0;
const ACCEL: f64 = 2.0;
const PICK_X: f64 = 0.5;
const PICK_Z: f64 = 0.5;
const PALLET_X: f64 = 2.0;
const DECK_M: f64 = 0.15;
pub const BOX_M: f64 = 0.4;
pub const BOX_H: f64 = 0.2;
pub const BOX_KG: f64 = 10.0;
pub const CRUSH_N: f64 = 450.0;
const SLOT_TOL: f64 = 0.03;
const HARD_DROP_M: f64 = 0.03;
const G: f64 = 9.81;

/// A servo axis that follows a setpoint along a braking-optimal profile.
#[derive(Clone, Copy, Debug, Default)]
pub struct Servo {
    pub pos: f64,
    pub v: f64,
}

impl Servo {
    pub fn step(&mut self, dt: f64, setpoint: f64) {
        let e = setpoint - self.pos;
        // The fastest speed from which the axis can still stop on the target at ACCEL.
        let want = if e.abs() < 1e-4 {
            0.0
        } else {
            e.signum() * (2.0 * ACCEL * e.abs()).sqrt().min(V_MAX)
        };
        let dv = ACCEL * dt;
        self.v += (want - self.v).clamp(-dv, dv);
        let next = self.pos + self.v * dt;
        // Do not step past the target.
        if (setpoint - self.pos) * (setpoint - next) <= 0.0 {
            self.pos = setpoint;
            self.v = 0.0;
        } else {
            self.pos = next;
        }
    }
}

/// X offsets from the pallet centre of the boxes in a layer, m.
pub fn pattern(layer: usize) -> &'static [f64] {
    if layer.is_multiple_of(2) {
        &[-0.4, 0.0, 0.4]
    } else {
        &[-0.2, 0.2]
    }
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    layer: usize,
    x: f64,
    crushed: bool,
}

/// The plant.
pub struct Palletiser {
    x: Servo,
    z: Servo,
    infeed: Vec<f64>,
    holding: bool,
    belt_phase: f64,
    stack: Vec<Placed>,
    pallets: u32,
    boxes: u32,
    misplaced: u32,
    hard_drops: u32,
    collapsed: bool,
    crushed: u32,
    send_s: f64,
    feed_was_down: bool,
    /// Fault: the gripper loses the box when it lifts (vacuum/finger failure).
    pub gripper_weak: bool,
}

impl Palletiser {
    pub fn new() -> Self {
        Self {
            x: Servo { pos: 0.5, v: 0.0 },
            z: Servo { pos: 1.6, v: 0.0 },
            infeed: Vec::new(),
            holding: false,
            belt_phase: 0.0,
            stack: Vec::new(),
            pallets: 0,
            boxes: 0,
            misplaced: 0,
            hard_drops: 0,
            collapsed: false,
            crushed: 0,
            send_s: 0.0,
            feed_was_down: false,
            gripper_weak: false,
        }
    }

    pub fn pallets(&self) -> u32 {
        self.pallets
    }

    pub fn boxes(&self) -> u32 {
        self.boxes
    }

    pub fn hard_drops(&self) -> u32 {
        self.hard_drops
    }

    pub fn misplaced(&self) -> u32 {
        self.misplaced
    }

    pub fn collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn crushed(&self) -> u32 {
        self.crushed
    }

    fn box_at_pick(&self) -> bool {
        self.infeed.iter().any(|&x| x >= PICK_X - 0.02)
    }

    fn layers(&self) -> usize {
        self.stack.iter().map(|b| b.layer + 1).max().unwrap_or(0)
    }

    /// Top of the support below a box set down at offset `dx` on the given layer, m.
    fn support_top(&self, layer: usize, dx: f64) -> f64 {
        if layer == 0 {
            return DECK_M;
        }
        let supported = self
            .stack
            .iter()
            .filter(|b| b.layer == layer - 1)
            .map(|b| (BOX_M - (b.x - dx).abs()).max(0.0))
            .sum::<f64>();
        if supported >= BOX_M * 0.5 {
            DECK_M + BOX_H * layer as f64
        } else {
            DECK_M
        }
    }

    /// Weight above the bottom layer shared per bottom box, N.
    pub fn bottom_load_n(&self) -> f64 {
        let bottom = self.stack.iter().filter(|b| b.layer == 0).count();
        let above = self.stack.iter().filter(|b| b.layer > 0).count();
        if bottom == 0 {
            0.0
        } else {
            above as f64 * BOX_KG * G / bottom as f64
        }
    }

    fn release(&mut self) {
        if !self.holding {
            return;
        }
        self.holding = false;
        let dx = self.x.pos - PALLET_X;
        if (self.x.pos - PICK_X).abs() < 0.1 {
            // Let go over the conveyor: the box falls onto it.
            self.infeed.push(PICK_X);
            return;
        }
        if !(-0.7..=0.7).contains(&dx) {
            self.misplaced += 1;
            return;
        }
        // The layer the box lands in: the one whose top is just below the box bottom.
        let layer = (((self.z.pos - DECK_M) / BOX_H) + 0.35).floor().max(0.0) as usize;
        let layer = layer.min(self.layers());
        let slots = pattern(layer);
        if !slots.iter().any(|s| (s - dx).abs() <= SLOT_TOL)
            || self
                .stack
                .iter()
                .any(|b| b.layer == layer && (b.x - dx).abs() < 0.2)
        {
            self.misplaced += 1;
        }
        let top = self.support_top(layer, dx);
        let drop = self.z.pos - top;
        if drop > HARD_DROP_M {
            self.hard_drops += 1;
        }
        self.stack.push(Placed {
            layer,
            x: dx,
            crushed: false,
        });
        self.boxes += 1;
        // Collapse: a column of the same pattern, more than three layers high.
        let l = self.layers();
        if l >= 4 {
            let tower = (0..l).all(|k| {
                // Boxes of layer k sit over the same x as those of layer 0.
                self.stack.iter().filter(|b| b.layer == k).all(|b| {
                    self.stack
                        .iter()
                        .any(|c| c.layer == 0 && (c.x - b.x).abs() < 0.05)
                })
            });
            if tower {
                self.collapsed = true;
            }
        }
        // Crush: weight above the bottom layer shared per bottom box.
        if self.bottom_load_n() > CRUSH_N {
            for b in self.stack.iter_mut().filter(|b| b.layer == 0 && !b.crushed) {
                b.crushed = true;
                self.crushed += 1;
            }
        }
    }
}

impl Default for Palletiser {
    fn default() -> Self {
        Self::new()
    }
}

fn counts(value: f64, range: f64) -> i64 {
    ((value / range).clamp(0.0, 1.0) * 27648.0).round() as i64
}

impl Plant for Palletiser {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let xs = outputs.real_at("%QW64") / 27648.0 * X_RANGE_M;
        let zs = outputs.real_at("%QW66") / 27648.0 * Z_RANGE_M;
        self.x.step(dt_s, xs.clamp(0.0, X_RANGE_M));
        self.z.step(dt_s, zs.clamp(0.0, Z_RANGE_M));
        // Infeed belt: boxes move up to the stop at the pick position.
        if outputs.bool_at("%QX0.1") {
            let mut order: Vec<usize> = (0..self.infeed.len()).collect();
            order.sort_by(|&a, &b| self.infeed[b].total_cmp(&self.infeed[a]));
            let mut ahead: Option<f64> = None;
            for i in order {
                let limit = ahead.map_or(PICK_X, |a| (a - BOX_M - 0.02).min(PICK_X));
                self.infeed[i] = (self.infeed[i] + 0.4 * dt_s).min(limit.max(self.infeed[i]));
                ahead = Some(self.infeed[i]);
            }
        }
        self.belt_phase += dt_s;
        // Gripper.
        let grip = outputs.bool_at("%QX0.0");
        if grip
            && !self.holding
            && (self.x.pos - PICK_X).abs() < 0.02
            && (self.z.pos - PICK_Z).abs() < 0.02
            && let Some(i) = self.infeed.iter().position(|&x| x >= PICK_X - 0.02)
        {
            self.infeed.remove(i);
            self.holding = true;
        } else if !grip && self.holding {
            self.release();
        }
        if self.holding && self.gripper_weak && self.z.v > 0.2 {
            // The box slips out of the gripper while lifting: it falls where it is.
            self.holding = false;
            self.hard_drops += 1;
            self.misplaced += 1;
        }
        // A full pallet is sent away.
        if outputs.bool_at("%QX0.2") {
            self.send_s += dt_s;
            if self.send_s >= 1.0 && !self.stack.is_empty() {
                self.pallets += 1;
                self.stack.clear();
                self.collapsed = false;
            }
        } else {
            self.send_s = 0.0;
        }

        let mut inp = IoImage::new();
        inp.set_bool("%IX0.0", self.box_at_pick());
        inp.set_bool("%IX0.1", self.holding);
        inp.set("%IW64", IoValue::Int(counts(self.x.pos, X_RANGE_M)));
        inp.set("%IW66", IoValue::Int(counts(self.z.pos, Z_RANGE_M)));
        inp
    }

    fn reset(&mut self) {
        let w = self.gripper_weak;
        *self = Self::new();
        self.gripper_weak = w;
    }
}

const IDS: u64 = 1700;
const PL_BELT: u64 = IDS;
const PL_GANTRY: u64 = IDS + 1; // 2 posts + beam = 3
const PL_CARRIAGE: u64 = IDS + 4;
const PL_ROD: u64 = IDS + 5;
const PL_GRIPPER: u64 = IDS + 6;
const PL_PALLET: u64 = IDS + 7;
const PL_EYE: u64 = IDS + 8;
const PL_BELT_LEG: u64 = IDS + 9; // 2
const PL_EYE_POST: u64 = IDS + 11;
const PL_BOX: u64 = IDS + 20; // stack up to 40
const PL_INFEED: u64 = IDS + 70; // up to 6
const PL_HELDBOX: u64 = IDS + 80;
const PL_LAMP: u64 = IDS + 81;

impl Demo for Palletiser {
    fn kind(&self) -> DemoKind {
        DemoKind::Palletiser
    }

    fn program(&self) -> &'static str {
        PALLETISER_ST
    }

    fn operators(&self) -> &'static [Operator] {
        OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![FaultInfo::new(
            "Gripper weak",
            "The gripper loses the box when it lifts: the box drops and counts as a hard drop",
            self.gripper_weak,
        )]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        if name == "Gripper weak" {
            self.gripper_weak = on;
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.1");
        if down && !self.feed_was_down {
            let room = self.infeed.iter().all(|&x| x > -1.0 + BOX_M + 0.05);
            if room && self.infeed.len() < 6 {
                self.infeed.push(-1.0);
            }
        }
        self.feed_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[
                ("B1 box at the pick position", "%IX0.0", false),
                ("B2 gripper holds a box", "%IX0.1", false),
                ("Y1 gripper", "%QX0.0", true),
                ("M1 infeed belt", "%QX0.1", true),
                ("Y2 send pallet away", "%QX0.2", true),
            ],
            inputs,
            outputs,
        );
        for (name, address, output, on) in [
            (
                "B3 x position (0..3 m)",
                "%IW64",
                false,
                inputs.real_at("%IW64") > 0.0,
            ),
            (
                "B4 z position (0..2 m)",
                "%IW66",
                false,
                inputs.real_at("%IW66") > 0.0,
            ),
            (
                "Y3 x setpoint (0..3 m)",
                "%QW64",
                true,
                outputs.real_at("%QW64") > 0.0,
            ),
            (
                "Y4 z setpoint (0..2 m)",
                "%QW66",
                true,
                outputs.real_at("%QW66") > 0.0,
            ),
        ] {
            r.push(SignalRow {
                name,
                address,
                output,
                on,
            });
        }
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let mut b = Builder::new(3_800.0, 2_800.0);
        let belt_on = outputs.bool_at("%QX0.1");
        b.nbx(
            ItemKind::Other,
            PL_BELT,
            (-700.0, -250.0, 400.0),
            (2_000.0, 500.0, 100.0),
            if belt_on {
                colour::BELT_RUN
            } else {
                colour::BELT_STOP
            },
            Some(signal_label("M1 infeed", "%QX0.1", on_off(belt_on))),
        );
        for (n, x) in [-1_650.0_f32, 250.0].into_iter().enumerate() {
            b.nbx(
                ItemKind::Other,
                PL_BELT_LEG + n as u64,
                (x, -230.0, 0.0),
                (50.0, 50.0, 400.0),
                colour::STEEL,
                None,
            );
        }
        for (n, x) in [-1_300.0_f32, 2_400.0].into_iter().enumerate() {
            b.nbx(
                ItemKind::Other,
                PL_GANTRY + n as u64,
                (x, -450.0, 0.0),
                (100.0, 100.0, 2_300.0),
                colour::STEEL,
                None,
            );
        }
        b.nbx(
            ItemKind::Other,
            PL_GANTRY + 2,
            (550.0, -470.0, 2_300.0),
            (3_800.0, 140.0, 140.0),
            colour::STEEL_DARK,
            None,
        );
        let gx = (self.x.pos * 1000.0) as f32 - 600.0;
        let gz = (self.z.pos * 1000.0) as f32;
        b.nbx(
            ItemKind::Device,
            PL_CARRIAGE,
            (gx, -480.0, 2_250.0),
            (360.0, 560.0, 200.0),
            lit(self.x.v.abs() > 0.001 || self.z.v.abs() > 0.001),
            Some(signal_label(
                "Y3/Y4 servo axes",
                "%QW64/66",
                &format!(
                    "setpoint counts x {:.0} z {:.0}, now x {:.3} m  z {:.3} m",
                    outputs.real_at("%QW64"),
                    outputs.real_at("%QW66"),
                    self.x.pos,
                    self.z.pos
                ),
            )),
        );
        b.nbx(
            ItemKind::Other,
            PL_ROD,
            (gx, -30.0, gz + 250.0),
            (60.0, 60.0, (2_250.0 - gz - 250.0).max(10.0)),
            colour::STEEL,
            None,
        );
        let grip = outputs.bool_at("%QX0.0");
        b.nbx(
            ItemKind::Device,
            PL_GRIPPER,
            (gx, -150.0, gz + 200.0),
            (460.0, 300.0, 50.0),
            lit(grip),
            Some(signal_label("Y1 gripper", "%QX0.0", on_off(grip))),
        );
        // Pallet and stack, positions relative to the pallet centre.
        let px = (PALLET_X * 1000.0) as f32 - 600.0;
        b.nbx(
            ItemKind::Other,
            PL_PALLET,
            (px, -450.0, 0.0),
            (1_300.0, 900.0, (DECK_M * 1000.0) as f32),
            colour::STEEL_DARK,
            None,
        );
        for (n, p) in self.stack.iter().take(40).enumerate() {
            b.nbx(
                ItemKind::Other,
                PL_BOX + n as u64,
                (
                    px + (p.x * 1000.0) as f32,
                    -190.0,
                    ((DECK_M + BOX_H * p.layer as f64) * 1000.0) as f32,
                ),
                (390.0, 380.0, if p.crushed { 120.0 } else { 195.0 }),
                if p.crushed {
                    colour::BEAM_BLOCKED
                } else {
                    colour::SHORT_PRODUCT
                },
                None,
            );
        }
        for (n, &x) in self.infeed.iter().take(6).enumerate() {
            b.nbx(
                ItemKind::Other,
                PL_INFEED + n as u64,
                (((x - 0.5) * 1000.0) as f32 - 100.0, -190.0, 500.0),
                (390.0, 380.0, 195.0),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        if self.holding {
            b.nbx(
                ItemKind::Other,
                PL_HELDBOX,
                (gx, -190.0, gz),
                (390.0, 380.0, 195.0),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        let eye = inputs.bool_at("%IX0.0");
        b.nbx(
            ItemKind::Other,
            PL_EYE_POST,
            (-90.0, -290.0, 0.0),
            (40.0, 40.0, 600.0),
            colour::STEEL,
            None,
        );
        b.nbx(
            ItemKind::Device,
            PL_EYE,
            (-100.0, -300.0, 600.0),
            (60.0, 60.0, 60.0),
            lit(eye),
            Some(signal_label("B1 box", "%IX0.0", on_off(eye))),
        );
        b.nbx(
            ItemKind::Device,
            PL_LAMP,
            (-1_300.0, -440.0, 2_440.0),
            (80.0, 80.0, 80.0),
            if self.collapsed {
                colour::BEAM_BLOCKED
            } else {
                colour::LIT
            },
            Some(format!(
                "Stack {}",
                if self.collapsed { "COLLAPSED" } else { "ok" }
            )),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            (
                "Now".into(),
                if self.holding {
                    "carrying a box"
                } else {
                    "waiting for a box"
                }
                .into(),
            ),
            ("Pallets".into(), self.pallets.to_string()),
            ("Boxes on pallet".into(), self.stack.len().to_string()),
            ("Boxes stacked".into(), self.boxes.to_string()),
            ("Misplaced".into(), self.misplaced.to_string()),
            ("Hard drops".into(), self.hard_drops.to_string()),
            ("Crushed".into(), self.crushed.to_string()),
            (
                "Collapsed".into(),
                if self.collapsed {
                    "yes".into()
                } else {
                    "no".into()
                },
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn get(sim: &CoSim, key: &str) -> String {
        sim.demo
            .status()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    fn feed_and_run(sim: &mut CoSim, boxes: usize, seconds: f64) {
        sim.advance(0.3);
        sim.set_operator("%IX1.0", true);
        sim.advance(0.2);
        sim.set_operator("%IX1.0", false);
        let per = seconds / boxes as f64;
        for _ in 0..boxes {
            sim.set_operator("%IX1.1", true);
            sim.advance(0.2);
            sim.set_operator("%IX1.1", false);
            sim.advance(per);
        }
    }

    #[test]
    fn a_servo_move_of_one_metre_takes_one_and_a_half_seconds() {
        // 1 m/s limit, 2 m/s^2: 0.5 s accelerating over 0.25 m, 0.5 s braking over 0.25 m and
        // 0.5 m at 1 m/s in between: 1.5 s.
        let mut s = Servo::default();
        let mut t = 0.0;
        while (s.pos - 1.0).abs() > 1e-9 && t < 5.0 {
            s.step(0.001, 1.0);
            t += 0.001;
        }
        assert!((t - 1.5_f64).abs() < 0.03, "{t}");
    }

    #[test]
    fn the_brick_pattern_gives_three_and_two_boxes_per_layer() {
        assert_eq!(pattern(0).len(), 3);
        assert_eq!(pattern(1).len(), 2);
        assert_eq!(pattern(4).len(), 3);
        // Six layers: 3+2+3+2+3+2 = 15 boxes.
        assert_eq!((0..6).map(|l| pattern(l).len()).sum::<usize>(), 15);
    }

    #[test]
    fn crushing_depends_on_the_weight_above_each_bottom_box() {
        // Six layers, 15 boxes: 12 above the 3 bottom boxes = 12 * 98.1 / 3 = 392 N (under 450).
        // Eight layers, 20 boxes: 17 above = 17 * 98.1 / 3 = 556 N (over 450).
        let mut p = Palletiser::new();
        for l in 0..6 {
            for &x in pattern(l) {
                p.stack.push(Placed {
                    layer: l,
                    x,
                    crushed: false,
                });
            }
        }
        assert!(
            (p.bottom_load_n() - 392.4).abs() < 0.1,
            "{}",
            p.bottom_load_n()
        );
        for l in 6..8 {
            for &x in pattern(l) {
                p.stack.push(Placed {
                    layer: l,
                    x,
                    crushed: false,
                });
            }
        }
        assert!(
            (p.bottom_load_n() - 555.9).abs() < 0.2,
            "{}",
            p.bottom_load_n()
        );
        assert!(p.bottom_load_n() > CRUSH_N);
    }

    #[test]
    fn the_program_stacks_a_full_pallet_in_the_right_pattern() {
        let mut sim = CoSim::new(DemoKind::Palletiser).unwrap();
        feed_and_run(&mut sim, 15, 15.0 * 12.0);
        sim.advance(30.0);
        assert_eq!(get(&sim, "Pallets"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "Misplaced"), "0");
        assert_eq!(get(&sim, "Hard drops"), "0");
        assert_eq!(get(&sim, "Crushed"), "0");
        assert_eq!(get(&sim, "Collapsed"), "no");
    }

    #[test]
    fn eight_layers_crush_the_bottom_boxes() {
        let eight = PALLETISER_ST.replace("layers := 6;", "layers := 8;");
        let mut sim = CoSim::with_program(DemoKind::Palletiser, &eight).unwrap();
        feed_and_run(&mut sim, 20, 20.0 * 12.0);
        assert!(
            get(&sim, "Crushed").parse::<u32>().unwrap() >= 3,
            "{:?}",
            sim.demo.status()
        );
    }

    #[test]
    fn dropping_from_ten_centimetres_counts_hard_drops() {
        let high = PALLETISER_ST.replace(
            "zt := 0.15 + 0.2 * INT_TO_REAL(layer);",
            "zt := 0.25 + 0.2 * INT_TO_REAL(layer);",
        );
        let mut sim = CoSim::with_program(DemoKind::Palletiser, &high).unwrap();
        feed_and_run(&mut sim, 3, 3.0 * 12.0);
        assert!(
            get(&sim, "Hard drops").parse::<u32>().unwrap() >= 1,
            "{:?}",
            sim.demo.status()
        );
    }

    fn axes_m(sim: &CoSim) -> (f64, f64) {
        let at = |a: &str| sim.inputs().get(a).map_or(0.0, |v| v.as_real());
        (
            at("%IW64") * X_RANGE_M / 27648.0,
            at("%IW66") * Z_RANGE_M / 27648.0,
        )
    }

    #[test]
    fn the_gripper_closes_only_over_the_box_it_picks() {
        let mut sim = CoSim::new(DemoKind::Palletiser).unwrap();
        feed_and_run(&mut sim, 1, 1.0);
        for _ in 0..4000 {
            sim.advance(0.02);
            if sim.outputs().bool_at("%QX0.0") && !sim.inputs().bool_at("%IX0.1") {
                let (x, z) = axes_m(&sim);
                assert!(
                    (x - PICK_X).abs() < 0.02 && (z - PICK_Z).abs() < 0.02,
                    "the gripper closed at x {x:.3} m, z {z:.3} m, not over the box at the end of the infeed"
                );
            }
        }
        assert_eq!(get(&sim, "Boxes stacked"), "1", "{:?}", sim.demo.status());
    }

    #[test]
    fn the_empty_gantry_never_goes_sideways_below_the_height_of_the_stack() {
        let mut sim = CoSim::new(DemoKind::Palletiser).unwrap();
        feed_and_run(&mut sim, 10, 1.0);
        let mut sideways = 0;
        let mut last_x = axes_m(&sim).0;
        for _ in 0..40_000 {
            sim.advance(0.02);
            let holding = sim.inputs().bool_at("%IX0.1");
            let (x, z) = axes_m(&sim);
            if !holding && z < 1.5 && (x - last_x).abs() > 0.0005 {
                sideways += 1;
            }
            last_x = x;
        }
        assert_eq!(
            sideways, 0,
            "the empty gripper moved sideways below the height of the stack"
        );
        // It also moved at all: boxes went onto the pallet.
        assert!(
            get(&sim, "Boxes stacked").parse::<u32>().unwrap() >= 3,
            "{:?}",
            sim.demo.status()
        );
    }

    #[test]
    fn the_gantry_stands_still_until_the_first_start() {
        let mut sim = CoSim::new(DemoKind::Palletiser).unwrap();
        sim.advance(6.0);
        let (x, z) = axes_m(&sim);
        assert!(
            (x - 0.5).abs() < 0.005 && (z - 1.6).abs() < 0.005,
            "x {x}, z {z}"
        );
    }

    #[test]
    fn the_picked_box_the_gantry_and_the_pallet_stand_on_one_line() {
        let mut p = Palletiser::new();
        p.infeed.push(PICK_X);
        p.holding = true;
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let y_of = |raw: u64| {
            let i = scene
                .items
                .iter()
                .find(|i| i.id.raw == raw)
                .unwrap_or_else(|| panic!("item {raw} is not in the scene"));
            let b = scene.world_bounds(i);
            (b.min.z + b.max.z) / 2.0
        };
        let line = y_of(PL_HELDBOX);
        for (name, raw) in [
            ("infeed box", PL_INFEED),
            ("belt", PL_BELT),
            ("gripper", PL_GRIPPER),
            ("rod", PL_ROD),
            ("pallet", PL_PALLET),
        ] {
            assert!(
                (y_of(raw) - line).abs() < 1.0,
                "{name} is off the line of the gantry"
            );
        }
    }

    // The pick box is 0.4 m wide about PICK_X; the pallet is 1.2 m wide about PALLET_X.
    const _: () = assert!(
        PICK_X + BOX_M / 2.0 < PALLET_X - 0.6,
        "the infeed box overlaps the pallet"
    );

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Palletiser::new();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut p = Palletiser::new();
        for l in 0..6 {
            for &x in pattern(l) {
                p.stack.push(Placed {
                    layer: l,
                    x,
                    crushed: l == 0,
                });
            }
        }
        p.infeed.push(0.0);
        p.holding = true;
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
