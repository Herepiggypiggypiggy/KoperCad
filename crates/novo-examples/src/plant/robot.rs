//! Robot sorter: a servo arm with a vacuum gripper takes parts of two kinds from an infeed belt and
//! sorts them into two bins, plastic into bin A and metal into bin B.
//!
//! The horizontal axis is a servo that follows an analog setpoint (`%QW64`, 0..27648 counts for
//! 0..1.2 m) along a braking-optimal profile (1 m/s, 2 m/s2) and reports its position as `%IW64`.
//! The vertical stroke of 0.2 m is a pneumatic cylinder (0.5 m/s) with end switches. The gripper is
//! the vacuum gripper of the pick and place unit: a part is held only while the vacuum force covers
//! twice its weight and acceleration. An inductive sensor at the pick position tells metal from
//! plastic. A part released over the wrong bin counts as a wrong sort, one released anywhere else
//! or with the arm up is dropped.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::pneumatic::Gripper;
use super::scene::{Builder, colour, lit, on_off, signal_label};

const ROBOT_ST: &str = "\
(* Robot sorter (the alarm latches until Auto is switched off): a part on the infeed belt is taken to bin A (plastic, 0.7 m) or bin B (metal,
   1.1 m). The belt runs until the eye sees a part, the arm goes to the pick position (0.1 m), down,
   vacuum, up, over the bin, down, release, up, back. If the vacuum does not close within 3 s the
   arm lifts and raises the alarm lamp. The setpoint is an analog word: 0..1.2 m = 0..27648.
   Teaching example. *)
PROGRAM Robot
VAR
    z_up    AT %IX0.0 : BOOL;
    z_down  AT %IX0.1 : BOOL;
    part    AT %IX0.2 : BOOL;   (* part at the pick position *)
    metal   AT %IX0.3 : BOOL;   (* inductive sensor: TRUE for metal *)
    vac_ok  AT %IX0.4 : BOOL;
    auto    AT %IX1.0 : BOOL;
    xpos    AT %IW64  : INT;    (* arm position, 0..27648 = 0..1.2 m *)
    xset    AT %QW64  : INT;
    down    AT %QX0.0 : BOOL;
    vacuum  AT %QX0.1 : BOOL;
    belt    AT %QX0.2 : BOOL;
    alarm   AT %QX0.3 : BOOL;
    pos_m   : REAL;
    target  : REAL;
    to_bin  : REAL;
    step    : INT;
    grip    : TON;
    giveup  : TON;
    release : TON;
    fault   : BOOL;
    ready   : BOOL;
END_VAR

pos_m := INT_TO_REAL(xpos) * 1.2 / 27648.0;
IF NOT ready THEN
    target := 0.1;   (* the arm stands over the pick position: hold it there *)
    ready := TRUE;
END_IF;
IF NOT auto THEN
    fault := FALSE;
END_IF;
IF step = 0 AND auto AND part AND z_up AND NOT fault THEN
    to_bin := 0.7;
    IF metal THEN
        to_bin := 1.1;
    END_IF;
    target := 0.1;
    step := 1;
END_IF;
IF step = 1 AND ABS(pos_m - 0.1) < 0.005 THEN
    step := 2;
END_IF;
IF step = 2 AND z_down THEN
    step := 3;
END_IF;
grip(IN := step = 3 AND vac_ok, PT := T#400ms);
giveup(IN := step = 3, PT := T#3s);
IF step = 3 AND grip.Q THEN
    step := 4;
END_IF;
IF step = 3 AND giveup.Q THEN
    step := 9;
END_IF;
IF step = 4 AND z_up THEN
    target := to_bin;
    step := 5;
END_IF;
IF step = 5 AND ABS(pos_m - to_bin) < 0.005 THEN
    step := 6;
END_IF;
IF step = 6 AND z_down THEN
    step := 7;
END_IF;
release(IN := step = 7, PT := T#500ms);
IF step = 7 AND release.Q THEN
    step := 8;
END_IF;
IF step = 8 AND z_up THEN
    target := 0.1;
    step := 0;
END_IF;
IF step = 9 AND z_up THEN
    fault := TRUE;
    target := 0.1;
    step := 0;
END_IF;
xset := REAL_TO_INT(target / 1.2 * 27648.0);
down := step = 2 OR step = 3 OR step = 6 OR step = 7;
vacuum := step >= 3 AND step <= 6;
belt := auto AND step = 0 AND NOT part AND NOT fault;
alarm := fault OR step = 9;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Feed part",
        address: "%IX1.1",
        momentary: true,
    },
    Operator {
        label: "Auto",
        address: "%IX1.0",
        momentary: false,
    },
    Operator {
        label: "Metal part",
        address: "%IX1.2",
        momentary: false,
    },
];

const RANGE_M: f64 = 1.2;
const V_MAX: f64 = 1.0;
const ACCEL: f64 = 2.0;
const PICK_X: f64 = 0.1;
const BIN_A_X: f64 = 0.7;
const BIN_B_X: f64 = 1.1;
const BIN_TOL: f64 = 0.04;
const STROKE_M: f64 = 0.2;
const Z_SPEED: f64 = 0.5;
const BELT_V: f64 = 0.3;
const BELT_START_M: f64 = -0.6;
const PART_KG: f64 = 0.3;
const MAX_ON_BELT: usize = 4;

/// A servo axis that follows a setpoint along a braking-optimal profile.
#[derive(Clone, Copy, Debug, Default)]
struct Servo {
    pos: f64,
    v: f64,
}

impl Servo {
    fn step(&mut self, dt: f64, setpoint: f64) -> f64 {
        let e = setpoint - self.pos;
        let want = if e.abs() < 1e-4 {
            0.0
        } else {
            e.signum() * (2.0 * ACCEL * e.abs()).sqrt().min(V_MAX)
        };
        let dv = ACCEL * dt;
        let before = self.v;
        self.v += (want - self.v).clamp(-dv, dv);
        let next = self.pos + self.v * dt;
        if (setpoint - self.pos) * (setpoint - next) <= 0.0 {
            self.pos = setpoint;
            self.v = 0.0;
        } else {
            self.pos = next;
        }
        (self.v - before) / dt
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Item {
    /// Belt position of the part's front edge in metres; the pick position is 0.
    belt_m: f64,
    metal: bool,
}

pub struct Robot {
    arm: Servo,
    z: f64,
    gripper: Gripper,
    belt: Vec<Item>,
    held: Option<Item>,
    sorted_ok: u32,
    sorted_wrong: u32,
    dropped: u32,
    bin_a: u32,
    bin_b: u32,
    /// What lies in each bin, in the order it arrived (true = metal), for the picture.
    bin_a_parts: Vec<bool>,
    bin_b_parts: Vec<bool>,
    accel_ms2: f64,
    feed_was_down: bool,
    /// Fault: the vacuum switch reads this when set.
    pub switch_stuck: Option<bool>,
    /// Fault: the inductive sensor reads FALSE for every part (metal looks like plastic).
    pub metal_sensor_dead: bool,
    /// Fault: the arm position feedback reads this many metres too far.
    pub encoder_offset_m: f64,
}

impl Robot {
    pub fn new() -> Self {
        Self {
            arm: Servo {
                pos: PICK_X,
                v: 0.0,
            },
            z: 0.0,
            gripper: Gripper::new(),
            belt: Vec::new(),
            held: None,
            sorted_ok: 0,
            sorted_wrong: 0,
            dropped: 0,
            bin_a: 0,
            bin_b: 0,
            bin_a_parts: Vec::new(),
            bin_b_parts: Vec::new(),
            accel_ms2: 0.0,
            feed_was_down: false,
            switch_stuck: None,
            metal_sensor_dead: false,
            encoder_offset_m: 0.0,
        }
    }

    pub fn sorted_ok(&self) -> u32 {
        self.sorted_ok
    }

    pub fn sorted_wrong(&self) -> u32 {
        self.sorted_wrong
    }

    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    pub fn arm_m(&self) -> f64 {
        self.arm.pos
    }

    fn part_at_pick(&self) -> Option<&Item> {
        self.belt.iter().find(|i| i.belt_m >= -0.005)
    }

    fn over_pick(&self) -> bool {
        (self.arm.pos - PICK_X).abs() < 0.03
    }

    fn cups_on_part(&self) -> bool {
        self.held.is_some()
            || (self.over_pick() && self.z > STROKE_M - 0.01 && self.part_at_pick().is_some())
    }
}

/// A pressure with two decimals and never "-0.00".
fn bar_text(bar: f64) -> String {
    format!("{:.2} bar", (bar * 100.0).round() / 100.0 + 0.0)
}

impl Default for Robot {
    fn default() -> Self {
        Self::new()
    }
}

fn counts(m: f64) -> i64 {
    ((m / RANGE_M).clamp(0.0, 1.0) * 27648.0).round() as i64
}

impl Plant for Robot {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let setpoint = (outputs.real_at("%QW64") / 27648.0 * RANGE_M).clamp(0.0, RANGE_M);
        // The drive closes its position loop on its own encoder: a faulty encoder moves the arm.
        let setpoint = (setpoint - self.encoder_offset_m).clamp(0.0, RANGE_M);
        self.accel_ms2 = self.arm.step(dt_s, setpoint).abs();
        let down = outputs.bool_at("%QX0.0");
        let dz = Z_SPEED * dt_s;
        self.z = if down {
            (self.z + dz).min(STROKE_M)
        } else {
            (self.z - dz).max(0.0)
        };
        let ejector = outputs.bool_at("%QX0.1");
        let belt_on = outputs.bool_at("%QX0.2");

        // Infeed: parts ride the belt and stop at the stop plate (belt position 0).
        if belt_on {
            let mut front = 0.0_f64;
            for item in self.belt.iter_mut().rev() {
                item.belt_m = (item.belt_m + BELT_V * dt_s).min(front);
                front = item.belt_m - 0.08;
            }
        }

        let sealed = self.cups_on_part();
        self.gripper.step(dt_s, ejector, sealed);
        // Pick up: cups sealed on the part at the pick position, vacuum on the switch.
        if self.held.is_none()
            && self.over_pick()
            && self.z > STROKE_M - 0.01
            && ejector
            && self.gripper.switch_on()
            && let Some(idx) = self.belt.iter().position(|i| i.belt_m >= -0.005)
        {
            self.held = Some(self.belt.remove(idx));
        }
        // A held part stays on the cups only while the vacuum force covers it.
        if self.held.is_some() && !self.gripper.holds(PART_KG, self.accel_ms2.min(30.0)) && ejector
        {
            self.held = None;
            self.dropped += 1;
        }
        // Vacuum off: the part is set down.
        if let Some(item) = self.held
            && !ejector
            && self.gripper.vacuum_bar() > -0.2
        {
            self.held = None;
            let low = self.z > STROKE_M - 0.01;
            let at_a = (self.arm.pos - BIN_A_X).abs() < BIN_TOL;
            let at_b = (self.arm.pos - BIN_B_X).abs() < BIN_TOL;
            if low && (at_a || at_b) {
                if at_a {
                    self.bin_a += 1;
                    self.bin_a_parts.push(item.metal);
                } else {
                    self.bin_b += 1;
                    self.bin_b_parts.push(item.metal);
                }
                if (at_b && item.metal) || (at_a && !item.metal) {
                    self.sorted_ok += 1;
                } else {
                    self.sorted_wrong += 1;
                }
            } else {
                self.dropped += 1;
            }
        }

        let mut inp = IoImage::new();
        inp.set_bool("%IX0.0", self.z < 0.005);
        inp.set_bool("%IX0.1", self.z > STROKE_M - 0.005);
        inp.set_bool("%IX0.2", self.part_at_pick().is_some());
        inp.set_bool(
            "%IX0.3",
            !self.metal_sensor_dead && self.part_at_pick().is_some_and(|i| i.metal),
        );
        inp.set_bool(
            "%IX0.4",
            self.switch_stuck
                .unwrap_or_else(|| self.gripper.switch_on()),
        );
        inp.set(
            "%IW64",
            IoValue::Int(counts(self.arm.pos + self.encoder_offset_m)),
        );
        inp
    }

    fn reset(&mut self) {
        let (s, m, e, leak) = (
            self.switch_stuck,
            self.metal_sensor_dead,
            self.encoder_offset_m,
            self.gripper.leak_fraction,
        );
        *self = Self::new();
        self.switch_stuck = s;
        self.metal_sensor_dead = m;
        self.encoder_offset_m = e;
        self.gripper.leak_fraction = leak;
    }
}

const IDS: u64 = 2000;
const RB_BASE: u64 = IDS;
const RB_BELT: u64 = IDS + 1;
const RB_STOP: u64 = IDS + 2;
const RB_COL: u64 = IDS + 3; // 2
const RB_RAIL: u64 = IDS + 5;
const RB_CARRIAGE: u64 = IDS + 6;
const RB_ROD: u64 = IDS + 7;
const RB_CUPS: u64 = IDS + 8;
const RB_HELD: u64 = IDS + 9;
const RB_BIN_A: u64 = IDS + 10;
const RB_BIN_B: u64 = IDS + 11;
const RB_EYE: u64 = IDS + 12;
const RB_IND: u64 = IDS + 13;
const RB_LAMP: u64 = IDS + 14;
const RB_ZUP: u64 = IDS + 15;
const RB_ZDOWN: u64 = IDS + 16;
const RB_VAC: u64 = IDS + 17;
const RB_PART: u64 = IDS + 20; // MAX_ON_BELT
const RB_FILL_A: u64 = IDS + 30; // a few
const RB_FILL_B: u64 = IDS + 40;

impl Demo for Robot {
    fn kind(&self) -> DemoKind {
        DemoKind::Robot
    }

    fn program(&self) -> &'static str {
        ROBOT_ST
    }

    fn operators(&self) -> &'static [Operator] {
        OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![
            FaultInfo::new(
                "Metal sensor dead",
                "The inductive sensor reads FALSE for every part: metal parts go into the plastic bin",
                self.metal_sensor_dead,
            ),
            FaultInfo::new(
                "Arm encoder offset",
                "The position feedback reads 40 mm too far: the arm stops 40 mm short of the pick position, the cups miss the part and the alarm comes after 3 s",
                self.encoder_offset_m != 0.0,
            ),
            FaultInfo::new(
                "Vacuum switch stuck off",
                "The switch reads FALSE whatever the cups hold: the arm lifts after 3 s and lights the alarm",
                self.switch_stuck == Some(false),
            ),
            FaultInfo::new(
                "Weak vacuum",
                "The cups only reach a fifth of the vacuum: the switch never closes",
                self.gripper.leak_fraction < 0.5,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Metal sensor dead" => self.metal_sensor_dead = on,
            "Arm encoder offset" => self.encoder_offset_m = if on { 0.04 } else { 0.0 },
            "Vacuum switch stuck off" => self.switch_stuck = on.then_some(false),
            "Weak vacuum" => self.gripper.leak_fraction = if on { 0.2 } else { 1.0 },
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.1");
        if down && !self.feed_was_down && self.belt.len() < MAX_ON_BELT {
            let room = self.belt.iter().all(|i| i.belt_m > BELT_START_M + 0.12);
            if room {
                self.belt.insert(
                    0,
                    Item {
                        belt_m: BELT_START_M,
                        metal: operator.bool_at("%IX1.2"),
                    },
                );
            }
        }
        self.feed_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[
                ("B1 arm up", "%IX0.0", false),
                ("B2 arm down", "%IX0.1", false),
                ("B3 part at pick", "%IX0.2", false),
                ("B4 metal sensor", "%IX0.3", false),
                ("B5 vacuum switch", "%IX0.4", false),
                ("S1 auto", "%IX1.0", false),
                ("Y1 arm down", "%QX0.0", true),
                ("Y2 vacuum", "%QX0.1", true),
                ("M1 infeed belt", "%QX0.2", true),
                ("H1 alarm lamp", "%QX0.3", true),
            ],
            inputs,
            outputs,
        );
        r.push(SignalRow {
            name: "B6 arm position (0..1.2 m)",
            address: "%IW64",
            output: false,
            on: inputs.get("%IW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r.push(SignalRow {
            name: "Y3 arm setpoint (0..1.2 m)",
            address: "%QW64",
            output: true,
            on: outputs.get("%QW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let mut b = Builder::new(2_800.0, 2_000.0);
        let mm = |m: f64| (m * 1000.0) as f32;
        // Everything stands on one line, y = 0: the belt, the arm and the bins. A box is placed by
        // its middle in x and by its near edge in y (so a box of depth d sits at -d / 2), and by its
        // base in z.
        let y = |depth: f32| -depth / 2.0;
        // Base plate (top at 40 mm) and infeed belt (x from -700 to 200 mm, top at 140 mm).
        b.nbx(
            ItemKind::Other,
            RB_BASE,
            (325.0, y(700.0), 0.0),
            (2_450.0, 700.0, 40.0),
            colour::STEEL_DARK,
            None,
        );
        let belt_on = outputs.bool_at("%QX0.2");
        b.nbx(
            ItemKind::Device,
            RB_BELT,
            (-250.0, y(160.0), 90.0),
            (900.0, 160.0, 50.0),
            lit(belt_on),
            Some(signal_label("M1 infeed belt", "%QX0.2", on_off(belt_on))),
        );
        b.nbx(
            ItemKind::Other,
            RB_STOP,
            (160.0, y(160.0), 140.0),
            (20.0, 160.0, 100.0),
            colour::STEEL,
            None,
        );
        // A part is 70 x 70 x 40 mm and stands on the belt; the part at the pick is under the cups.
        for (n, i) in self.belt.iter().enumerate().take(MAX_ON_BELT) {
            b.nbx(
                ItemKind::Other,
                RB_PART + n as u64,
                (mm(PICK_X + i.belt_m), y(70.0), 140.0),
                (70.0, 70.0, 40.0),
                if i.metal {
                    [170, 175, 185]
                } else {
                    colour::SHORT_PRODUCT
                },
                None,
            );
        }
        let eye = inputs.bool_at("%IX0.2");
        b.nbx(
            ItemKind::Device,
            RB_EYE,
            (60.0, -110.0, 140.0),
            (30.0, 30.0, 30.0),
            lit(eye),
            Some(signal_label("B3 part at pick", "%IX0.2", on_off(eye))),
        );
        let ind = inputs.bool_at("%IX0.3");
        b.nbx(
            ItemKind::Device,
            RB_IND,
            (60.0, 100.0, 140.0),
            (30.0, 30.0, 30.0),
            lit(ind),
            Some(signal_label("B4 metal sensor", "%IX0.3", on_off(ind))),
        );
        // Portal: a column at each end of the rail, standing on the plate (top 40 mm), rail on top.
        for (n, x) in [-800.0_f32, 1_250.0].into_iter().enumerate() {
            b.nbx(
                ItemKind::Other,
                RB_COL + n as u64,
                (x, y(60.0), 40.0),
                (80.0, 60.0, 940.0),
                colour::STEEL,
                None,
            );
        }
        b.nbx(
            ItemKind::Other,
            RB_RAIL,
            (225.0, y(100.0), 980.0),
            (2_150.0, 100.0, 80.0),
            colour::STEEL,
            None,
        );
        // The carriage hangs under the rail (base 860, top 980); the rod runs from the carriage down
        // to the cups, which stop on the part top (180 mm) at the full stroke.
        let ax = mm(self.arm.pos);
        b.nbx(
            ItemKind::Device,
            RB_CARRIAGE,
            (ax, y(140.0), 860.0),
            (160.0, 140.0, 120.0),
            lit(self.arm.v.abs() > 0.01),
            Some(signal_label(
                "B6 arm position",
                "%IW64",
                // What the encoder sends, not where the arm is (they differ with the encoder fault).
                &format!("{:.3} m", self.arm.pos + self.encoder_offset_m),
            )),
        );
        let zmm = mm(self.z);
        let cups_base = 380.0 - zmm;
        b.nbx(
            ItemKind::Other,
            RB_ROD,
            (ax, y(30.0), cups_base + 30.0),
            (30.0, 30.0, 860.0 - (cups_base + 30.0)),
            colour::STEEL,
            None,
        );
        let vac = outputs.bool_at("%QX0.1");
        b.nbx(
            ItemKind::Device,
            RB_CUPS,
            (ax, y(50.0), cups_base),
            (90.0, 50.0, 30.0),
            lit(vac),
            Some(signal_label(
                "Y2 vacuum",
                "%QX0.1",
                &bar_text(self.gripper.vacuum_bar()),
            )),
        );
        if let Some(item) = self.held {
            b.nbx(
                ItemKind::Other,
                RB_HELD,
                (ax, y(70.0), cups_base - 40.0),
                (70.0, 70.0, 40.0),
                if item.metal {
                    [170, 175, 185]
                } else {
                    colour::SHORT_PRODUCT
                },
                None,
            );
        }
        // Bins: an open tray (floor and four walls) so that the parts in it can be seen.
        for (id, fill_id, x, n, name, parts) in [
            (
                RB_BIN_A,
                RB_FILL_A,
                mm(BIN_A_X),
                self.bin_a,
                "A plastic",
                &self.bin_a_parts,
            ),
            (
                RB_BIN_B,
                RB_FILL_B,
                mm(BIN_B_X),
                self.bin_b,
                "B metal",
                &self.bin_b_parts,
            ),
        ] {
            b.nbx(
                ItemKind::Other,
                id,
                (x, y(200.0), 40.0),
                (200.0, 200.0, 10.0),
                colour::STEEL,
                Some(format!("Bin {name}: {n}")),
            );
            let wall = |b: &mut Builder, k: u64, c: (f32, f32), size: (f32, f32), high: f32| {
                b.nbx(
                    ItemKind::Other,
                    IDS + 100 + (id - RB_BIN_A) * 10 + k,
                    (c.0, c.1, 50.0),
                    (size.0, size.1, high),
                    colour::STEEL,
                    None,
                );
            };
            wall(&mut b, 0, (x - 95.0, y(200.0)), (10.0, 200.0), 90.0);
            wall(&mut b, 1, (x + 95.0, y(200.0)), (10.0, 200.0), 90.0);
            // The walls along the line of sight are low and the parts 60 mm high, so the parts in the tray are seen.
            wall(&mut b, 2, (x, -100.0), (200.0, 10.0), 35.0);
            wall(&mut b, 3, (x, 90.0), (200.0, 10.0), 35.0);
            for k in 0..n.min(6) {
                b.nbx(
                    ItemKind::Other,
                    fill_id + u64::from(k),
                    (
                        x - 60.0 + 60.0 * (k % 3) as f32,
                        -60.0 + 70.0 * (k / 3) as f32,
                        50.0,
                    ),
                    (50.0, 50.0, 60.0),
                    // Each part keeps its own colour: a metal part in bin A is a wrong sort and looks it.
                    if parts.get(k as usize).copied().unwrap_or(false) {
                        [170, 175, 185]
                    } else {
                        colour::SHORT_PRODUCT
                    },
                    None,
                );
            }
        }
        // End switches and lamp, on the carriage.
        let up = inputs.bool_at("%IX0.0");
        let dn = inputs.bool_at("%IX0.1");
        b.nbx(
            ItemKind::Device,
            RB_ZUP,
            (ax + 90.0, y(30.0), 880.0),
            (30.0, 30.0, 30.0),
            lit(up),
            Some(signal_label("B1 arm up", "%IX0.0", on_off(up))),
        );
        b.nbx(
            ItemKind::Device,
            RB_ZDOWN,
            (ax + 30.0, y(30.0), 680.0),
            (30.0, 30.0, 30.0),
            lit(dn),
            Some(signal_label("B2 arm down", "%IX0.1", on_off(dn))),
        );
        let sw = inputs.bool_at("%IX0.4");
        b.nbx(
            ItemKind::Device,
            RB_VAC,
            (ax - 90.0, y(30.0), 880.0),
            (30.0, 30.0, 30.0),
            lit(sw),
            Some(signal_label("B5 vacuum switch", "%IX0.4", on_off(sw))),
        );
        let alarm = outputs.bool_at("%QX0.3");
        b.nbx(
            ItemKind::Device,
            RB_LAMP,
            (1_250.0, -250.0, 40.0),
            (80.0, 80.0, 80.0),
            if alarm { colour::LIT } else { colour::DARK },
            Some(signal_label("H1 alarm lamp", "%QX0.3", on_off(alarm))),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Sorted right".into(), self.sorted_ok.to_string()),
            ("Sorted wrong".into(), self.sorted_wrong.to_string()),
            ("Dropped".into(), self.dropped.to_string()),
            ("Arm (true)".into(), format!("{:.3} m", self.arm.pos)),
            ("Vacuum".into(), bar_text(self.gripper.vacuum_bar())),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn feed(sim: &mut CoSim, metal: bool) {
        sim.set_operator("%IX1.2", metal);
        sim.set_operator("%IX1.1", true);
        sim.advance(0.1);
        sim.set_operator("%IX1.1", false);
    }

    fn sorted(sim: &CoSim) -> (String, String, String) {
        let s = sim.demo.status();
        (s[0].1.clone(), s[1].1.clone(), s[2].1.clone())
    }

    #[test]
    fn the_servo_covers_a_metre_in_one_and_a_half_seconds() {
        // 2 m/s2 and 1 m/s: accelerate 0.5 s over 0.25 m, brake 0.5 s over 0.25 m, 0.5 m at 1 m/s.
        let mut s = Servo { pos: 0.0, v: 0.0 };
        let mut t = 0.0;
        while s.pos < 1.0 && t < 5.0 {
            s.step(0.001, 1.0);
            t += 0.001;
        }
        assert!((t - 1.5_f64).abs() < 0.03, "{t}");
    }

    #[test]
    fn one_part_each_kind_is_sorted_into_its_own_bin() {
        let mut sim = CoSim::new(DemoKind::Robot).unwrap();
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        feed(&mut sim, false);
        sim.advance(25.0);
        feed(&mut sim, true);
        sim.advance(25.0);
        assert_eq!(
            sorted(&sim),
            ("2".into(), "0".into(), "0".into()),
            "{:?}",
            sim.demo.status()
        );
    }

    #[test]
    fn a_dead_metal_sensor_sorts_metal_into_the_plastic_bin() {
        let mut demo = DemoKind::Robot.build();
        demo.set_fault("Metal sensor dead", true);
        let mut sim = CoSim::with_demo(demo, ROBOT_ST).unwrap();
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        feed(&mut sim, true);
        sim.advance(30.0);
        assert_eq!(
            sorted(&sim),
            ("0".into(), "1".into(), "0".into()),
            "{:?}",
            sim.demo.status()
        );
    }

    #[test]
    fn a_leaking_cup_ends_in_the_alarm_and_the_part_stays_on_the_belt() {
        let mut demo = DemoKind::Robot.build();
        demo.set_fault("Weak vacuum", true);
        let mut sim = CoSim::with_demo(demo, ROBOT_ST).unwrap();
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        feed(&mut sim, false);
        sim.advance(12.0);
        assert!(
            sim.outputs().bool_at("%QX0.3"),
            "alarm after 3 s without vacuum"
        );
        assert_eq!(sorted(&sim), ("0".into(), "0".into(), "0".into()));
    }

    #[test]
    fn an_encoder_offset_makes_the_cups_miss_the_part() {
        let mut demo = DemoKind::Robot.build();
        demo.set_fault("Arm encoder offset", true);
        let mut sim = CoSim::with_demo(demo, ROBOT_ST).unwrap();
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        feed(&mut sim, false);
        sim.advance(30.0);
        // The arm stops 40 mm short of every target, so at the pick (window +-30 mm) the cups are
        // beside the part: no vacuum, the alarm after 3 s and nothing sorted.
        assert!(sim.outputs().bool_at("%QX0.3"));
        assert_eq!(sorted(&sim), ("0".into(), "0".into(), "0".into()));
    }

    #[test]
    fn a_heavy_acceleration_would_drop_a_part_but_the_servo_limit_keeps_it() {
        // The cups hold 37.7 N; the part needs 2 x 0.3 x (9.81 + 2) = 7.1 N: a safety factor of 5.
        let mut g = Gripper::new();
        for _ in 0..200 {
            g.step(0.01, true, true);
        }
        assert!(g.holds(PART_KG, ACCEL));
        assert!(!g.holds(PART_KG * 6.0, ACCEL));
    }
    #[test]
    fn weak_vacuum_survives_a_reset_like_the_other_faults() {
        let mut demo = Robot::new();
        demo.set_fault("Weak vacuum", true);
        demo.set_fault("Arm encoder offset", true);
        demo.reset();
        for name in ["Weak vacuum", "Arm encoder offset"] {
            assert!(
                demo.faults().iter().any(|f| f.name == name && f.on),
                "{name} was lost at the reset"
            );
        }
    }

    #[test]
    fn the_arm_stays_over_the_pick_position_before_the_first_part() {
        let mut sim = CoSim::new(DemoKind::Robot).unwrap();
        sim.advance(5.0);
        let at = sim.inputs().get("%IW64").map_or(0.0, |v| v.as_real()) * RANGE_M / 27648.0;
        assert!((at - PICK_X).abs() < 0.005, "the arm drove to {at} m");
    }

    #[test]
    fn the_arm_label_in_the_3d_scene_shows_the_encoder_word_not_the_true_position() {
        let mut r = Robot::new();
        r.encoder_offset_m = 0.04;
        let scene = r.scene(&IoImage::new(), &IoImage::new());
        let label = scene
            .items
            .iter()
            .find(|i| i.id.raw == RB_CARRIAGE)
            .and_then(|i| i.label.clone())
            .unwrap();
        // The arm stands at 0.100 m; the encoder sends 0.140 m, and so does the label.
        assert!(label.contains("0.140 m"), "{label}");
        let word = r.step(0.0, &IoImage::new()).get("%IW64").unwrap().as_real();
        assert!((word - counts(0.14) as f64).abs() < 1.0);
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Robot::new();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn a_metal_part_in_the_plastic_bin_is_drawn_as_metal() {
        let mut r = Robot::new();
        r.bin_a = 2;
        r.bin_a_parts = vec![false, true];
        let scene = r.scene(&IoImage::new(), &IoImage::new());
        let tint = |raw: u64| scene.items.iter().find(|i| i.id.raw == raw).unwrap().tint;
        assert_ne!(tint(RB_FILL_A), tint(RB_FILL_A + 1));
        assert_eq!(tint(RB_FILL_A + 1), Some([170, 175, 185]));
    }

    #[test]
    fn the_parts_in_the_bins_lie_inside_the_tray_walls() {
        let mut r = Robot::new();
        r.bin_a = 6;
        r.bin_a_parts = vec![false; 6];
        let scene = r.scene(&IoImage::new(), &IoImage::new());
        let b = |raw: u64| {
            let i = scene.items.iter().find(|i| i.id.raw == raw).unwrap();
            scene.world_bounds(i)
        };
        let floor = b(RB_BIN_A);
        for k in 0..6 {
            let part = b(RB_FILL_A + k);
            assert!(
                part.min.x >= floor.min.x
                    && part.max.x <= floor.max.x
                    && part.min.z >= floor.min.z
                    && part.max.z <= floor.max.z,
                "part {k} {part:?} is outside the bin floor {floor:?}"
            );
        }
    }

    #[test]
    fn parts_in_a_bin_stand_above_the_walls_along_the_line_of_sight_and_the_plate_carries_columns_and_belt()
     {
        let mut r = Robot::new();
        r.bin_a = 2;
        r.bin_a_parts = vec![true, false];
        let scene = r.scene(&IoImage::new(), &IoImage::new());
        let b = |raw: u64| {
            let i = scene.items.iter().find(|i| i.id.raw == raw).unwrap();
            scene.world_bounds(i)
        };
        for k in 0..2 {
            let part = b(RB_FILL_A + k);
            for wall in [IDS + 100 + 2, IDS + 100 + 3] {
                assert!(
                    part.max.y > b(wall).max.y + 10.0,
                    "part {k} is hidden behind a wall"
                );
            }
        }
        let plate = b(RB_BASE);
        for (name, raw) in [
            ("left column", RB_COL),
            ("right column", RB_COL + 1),
            ("belt", RB_BELT),
        ] {
            let it = b(raw);
            assert!(
                it.min.x >= plate.min.x - 1e-3 && it.max.x <= plate.max.x + 1e-3,
                "{name} {it:?} hangs over the plate {plate:?}"
            );
        }
    }

    #[test]
    fn the_infeed_belt_does_not_run_until_auto_is_switched_on() {
        let mut sim = CoSim::new(DemoKind::Robot).unwrap();
        sim.advance(2.0);
        assert!(!sim.outputs().bool_at("%QX0.2"), "belt runs with Auto off");
        sim.set_operator("%IX1.0", true);
        sim.advance(1.0);
        assert!(sim.outputs().bool_at("%QX0.2"), "belt stopped with Auto on");
    }

    #[test]
    fn the_parts_the_arm_and_the_cups_stand_on_one_line_and_touch() {
        let mut r = Robot::new();
        r.belt.push(Item {
            belt_m: 0.0,
            metal: false,
        });
        r.z = STROKE_M;
        let scene = r.scene(&IoImage::new(), &IoImage::new());
        let get = |raw: u64| {
            scene
                .items
                .iter()
                .find(|i| i.id.raw == raw)
                .unwrap_or_else(|| panic!("item {raw}"))
        };
        let mid = |raw: u64| {
            let b = scene.world_bounds(get(raw));
            (b.min.z + b.max.z) / 2.0
        };
        let line = mid(RB_CARRIAGE);
        for raw in [
            RB_BELT, RB_PART, RB_ROD, RB_CUPS, RB_BIN_A, RB_BIN_B, RB_COL,
        ] {
            assert!(
                (mid(raw) - line).abs() < 1.0,
                "item {raw} is off the arm's line"
            );
        }
        // At the full stroke the cups sit on the part: cups bottom (scene y minus half height) at the
        // part top.
        let bottom = |raw: u64| get(raw).pose.translation.y - get(raw).size.y / 2.0;
        let top = |raw: u64| get(raw).pose.translation.y + get(raw).size.y / 2.0;
        assert!(
            (bottom(RB_CUPS) - top(RB_PART)).abs() < 1.0,
            "cups {} part {}",
            bottom(RB_CUPS),
            top(RB_PART)
        );
        // The rod joins the cups to the carriage.
        assert!((bottom(RB_CARRIAGE) - top(RB_ROD)).abs() < 1.0);
        assert!((bottom(RB_ROD) - top(RB_CUPS)).abs() < 1.0);
    }
}
