//! Four-floor passenger lift: a traction drive with fast and slow speed, a counterweight, a car
//! door with end switches, level and slow-down switches at every floor and call buttons.
//!
//! The drive is a two-speed (fast 1.0 m/s, levelling 0.15 m/s) drive that ramps at 0.8 m/s^2 and
//! stops with a brake at 2.0 m/s^2. The motor power follows the force balance of car, load and
//! counterweight, so a full car going up and an empty car going up use very different energy; the
//! status line shows both. The door chain is a real interlock: with the door not closed the drive
//! does not move.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, Plant};
use super::pneumatic::G;
use super::scene::{Builder, colour, lit, on_off, signal_label};

const LIFT_ST: &str = "\
(* Lift, four floors: a call on a floor button sends the car there. The car doors close, the drive
   runs fast until the slow-down switch of the target floor, then slow until the level switch.
   The doors open for 3 s. Calls on the present floor just open the doors. Teaching example. *)
PROGRAM Lift
VAR
    l0 AT %IX0.0 : BOOL;   (* level floor 0 *)
    l1 AT %IX0.1 : BOOL;
    l2 AT %IX0.2 : BOOL;
    l3 AT %IX0.3 : BOOL;
    a0 AT %IX0.4 : BOOL;   (* slow-down zone floor 0 *)
    a1 AT %IX0.5 : BOOL;
    a2 AT %IX0.6 : BOOL;
    a3 AT %IX0.7 : BOOL;
    shut   AT %IX1.0 : BOOL;   (* car door closed *)
    opened AT %IX1.1 : BOOL;   (* car door open *)
    call0  AT %IX2.0 : BOOL;
    call1  AT %IX2.1 : BOOL;
    call2  AT %IX2.2 : BOOL;
    call3  AT %IX2.3 : BOOL;
    up     AT %QX0.0 : BOOL;
    down   AT %QX0.1 : BOOL;
    fast   AT %QX0.2 : BOOL;
    dopen  AT %QX0.3 : BOOL;
    dclose AT %QX0.4 : BOOL;
    lamp0  AT %QX1.0 : BOOL;
    lamp1  AT %QX1.1 : BOOL;
    lamp2  AT %QX1.2 : BOOL;
    lamp3  AT %QX1.3 : BOOL;
    c0 : BOOL;
    c1 : BOOL;
    c2 : BOOL;
    c3 : BOOL;
    floor  : INT;
    target : INT;
    best   : INT;
    d      : INT;
    step   : INT;
    settle : TON;
    hold   : TON;
END_VAR

IF l0 THEN floor := 0; END_IF;
IF l1 THEN floor := 1; END_IF;
IF l2 THEN floor := 2; END_IF;
IF l3 THEN floor := 3; END_IF;
c0 := c0 OR call0;
c1 := c1 OR call1;
c2 := c2 OR call2;
c3 := c3 OR call3;

IF step = 0 THEN
    IF (floor = 0 AND c0) OR (floor = 1 AND c1) OR (floor = 2 AND c2) OR (floor = 3 AND c3) THEN
        step := 6;
    ELSIF c0 OR c1 OR c2 OR c3 THEN
        best := 99;
        d := floor - 0;
        IF d < 0 THEN d := 0 - d; END_IF;
        IF c0 AND d < best THEN best := d; target := 0; END_IF;
        d := floor - 1;
        IF d < 0 THEN d := 0 - d; END_IF;
        IF c1 AND d < best THEN best := d; target := 1; END_IF;
        d := floor - 2;
        IF d < 0 THEN d := 0 - d; END_IF;
        IF c2 AND d < best THEN best := d; target := 2; END_IF;
        d := floor - 3;
        IF d < 0 THEN d := 0 - d; END_IF;
        IF c3 AND d < best THEN best := d; target := 3; END_IF;
        step := 1;
    END_IF;
END_IF;
IF step = 1 AND shut THEN
    step := 2;
END_IF;
IF step = 2 AND ((target = 0 AND l0) OR (target = 1 AND l1) OR (target = 2 AND l2) OR (target = 3 AND l3)) THEN
    step := 3;
END_IF;
settle(IN := step = 3, PT := T#500ms);
IF step = 3 AND settle.Q THEN
    step := 6;
END_IF;
IF step = 6 THEN
    IF floor = 0 THEN c0 := FALSE; END_IF;
    IF floor = 1 THEN c1 := FALSE; END_IF;
    IF floor = 2 THEN c2 := FALSE; END_IF;
    IF floor = 3 THEN c3 := FALSE; END_IF;
END_IF;
IF step = 6 AND opened THEN
    step := 7;
END_IF;
hold(IN := step = 7, PT := T#3s);
IF step = 7 AND hold.Q THEN
    step := 8;
END_IF;
IF step = 8 AND shut THEN
    step := 0;
END_IF;

up := step = 2 AND target > floor;
down := step = 2 AND target < floor;
fast := step = 2 AND NOT ((target = 0 AND a0) OR (target = 1 AND a1) OR (target = 2 AND a2) OR (target = 3 AND a3));
dclose := step = 1 OR step = 8;
dopen := step = 6 OR step = 7 OR step = 3;
lamp0 := c0;
lamp1 := c1;
lamp2 := c2;
lamp3 := c3;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Call 0",
        address: "%IX2.0",
        momentary: true,
    },
    Operator {
        label: "Call 1",
        address: "%IX2.1",
        momentary: true,
    },
    Operator {
        label: "Call 2",
        address: "%IX2.2",
        momentary: true,
    },
    Operator {
        label: "Call 3",
        address: "%IX2.3",
        momentary: true,
    },
    Operator {
        label: "Load 630 kg",
        address: "%IX2.4",
        momentary: false,
    },
];

pub const FLOORS: usize = 4;
pub const FLOOR_HEIGHT_M: f64 = 3.0;
pub const V_FAST: f64 = 1.0;
pub const V_SLOW: f64 = 0.15;
pub const RAMP: f64 = 0.8;
pub const BRAKE: f64 = 2.0;
/// Car mass, counterweight (car + half the rated load) and rated load, kg.
pub const CAR_KG: f64 = 800.0;
pub const RATED_KG: f64 = 630.0;
pub const CW_KG: f64 = CAR_KG + 0.5 * RATED_KG;
const GUIDE_FRICTION_N: f64 = 300.0;
const DRIVE_EFFICIENCY: f64 = 0.8;
const LEVEL_BAND_M: f64 = 0.015;
const SLOW_ZONE_M: f64 = 0.7;
const DOOR_TIME_S: f64 = 2.0;

/// The lift plant.
pub struct Lift {
    /// Fault: the door closed switch reads TRUE even with the door open.
    pub door_switch_stuck_closed: bool,
    y_m: f64,
    v: f64,
    door: f64,
    load_kg: f64,
    energy_j: f64,
    power_w: f64,
    blocked_s: f64,
}

impl Lift {
    pub fn new() -> Self {
        Self {
            door_switch_stuck_closed: false,
            y_m: 0.0,
            v: 0.0,
            door: 0.0,
            load_kg: 0.0,
            energy_j: 0.0,
            power_w: 0.0,
            blocked_s: 0.0,
        }
    }

    pub fn height_m(&self) -> f64 {
        self.y_m
    }

    pub fn speed_ms(&self) -> f64 {
        self.v
    }

    pub fn door_open_fraction(&self) -> f64 {
        self.door
    }

    pub fn set_load_kg(&mut self, kg: f64) {
        self.load_kg = kg;
    }

    pub fn power_w(&self) -> f64 {
        self.power_w
    }

    pub fn energy_wh(&self) -> f64 {
        self.energy_j / 3600.0
    }

    /// Seconds the drive was asked to run with the door not closed.
    pub fn blocked_s(&self) -> f64 {
        self.blocked_s
    }

    fn door_closed(&self) -> bool {
        self.door <= 0.005
    }

    fn door_open(&self) -> bool {
        self.door >= 0.995
    }

    fn level(&self, floor: usize) -> bool {
        (self.y_m - floor as f64 * FLOOR_HEIGHT_M).abs() <= LEVEL_BAND_M
    }

    fn zone(&self, floor: usize) -> bool {
        (self.y_m - floor as f64 * FLOOR_HEIGHT_M).abs() <= SLOW_ZONE_M
    }

    /// Motor power for the present force balance, W: lifting the unbalanced mass against gravity
    /// plus guide friction, divided by the drive's efficiency (a regenerating drive is not credited).
    pub fn motor_power_w(&self, v: f64, accel: f64) -> f64 {
        let unbalance = CAR_KG + self.load_kg - CW_KG;
        let moving_mass = CAR_KG + self.load_kg + CW_KG;
        let sign = v.signum();
        let force = unbalance * G + sign * GUIDE_FRICTION_N + moving_mass * accel;
        (force * v / DRIVE_EFFICIENCY).max(0.0)
    }
}

impl Default for Lift {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Lift {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let up = outputs.bool_at("%QX0.0");
        let down = outputs.bool_at("%QX0.1");
        let fast = outputs.bool_at("%QX0.2");
        let door_cmd = match (outputs.bool_at("%QX0.3"), outputs.bool_at("%QX0.4")) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        self.door = (self.door + door_cmd * dt_s / DOOR_TIME_S).clamp(0.0, 1.0);

        let want_dir = match (up, down) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        // The door chain: the drive only runs with the door closed.
        let dir = if want_dir != 0.0 && !self.door_closed() {
            self.blocked_s += dt_s;
            0.0
        } else {
            want_dir
        };
        let before = self.v;
        if dir == 0.0 {
            // The brake sets: a fixed deceleration to rest.
            let dv = BRAKE * dt_s;
            self.v = if self.v.abs() <= dv {
                0.0
            } else {
                self.v - self.v.signum() * dv
            };
        } else {
            let target = dir * if fast { V_FAST } else { V_SLOW };
            // Speeding up and slowing down use the same 0.8 m/s^2 ramp.
            let dv = RAMP * dt_s;
            self.v += (target - self.v).clamp(-dv, dv);
        }
        self.y_m = (self.y_m + self.v * dt_s).clamp(0.0, (FLOORS - 1) as f64 * FLOOR_HEIGHT_M);
        if self.y_m <= 0.0 && self.v < 0.0
            || self.y_m >= (FLOORS - 1) as f64 * FLOOR_HEIGHT_M && self.v > 0.0
        {
            self.v = 0.0;
        }
        let accel = if dt_s > 0.0 {
            (self.v - before) / dt_s
        } else {
            0.0
        };
        self.power_w = if dir == 0.0 {
            0.0
        } else {
            self.motor_power_w(self.v, accel)
        };
        self.energy_j += self.power_w * dt_s;

        let mut inp = IoImage::new();
        for f in 0..FLOORS {
            inp.set_bool(&format!("%IX0.{f}"), self.level(f));
            inp.set_bool(&format!("%IX0.{}", 4 + f), self.zone(f));
        }
        inp.set_bool(
            "%IX1.0",
            self.door_closed() || self.door_switch_stuck_closed,
        );
        inp.set_bool("%IX1.1", self.door_open());
        inp
    }

    fn reset(&mut self) {
        let load = self.load_kg;
        *self = Self::new();
        self.load_kg = load;
    }
}

const IDS: u64 = 1200;
const LF_POST: u64 = IDS; // 4
const LF_SLAB: u64 = IDS + 4; // 4
const LF_CAR: u64 = IDS + 8;
const LF_CW: u64 = IDS + 9;
const LF_ROPE_CAR: u64 = IDS + 10;
const LF_ROPE_CW: u64 = IDS + 11;
const LF_MACHINE: u64 = IDS + 12;
const LF_DOOR_L: u64 = IDS + 13;
const LF_DOOR_R: u64 = IDS + 14;
const LF_LEVEL: u64 = IDS + 20; // 4
const LF_ZONE: u64 = IDS + 24; // 4
const LF_BUTTON: u64 = IDS + 28; // 4
const LF_SW_SHUT: u64 = IDS + 32;
const LF_SW_OPEN: u64 = IDS + 33;
const LF_LOAD: u64 = IDS + 34;

impl Demo for Lift {
    fn kind(&self) -> DemoKind {
        DemoKind::Lift
    }

    fn program(&self) -> &'static str {
        LIFT_ST
    }

    fn operators(&self) -> &'static [Operator] {
        OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![FaultInfo::new(
            "Door closed switch stuck on",
            "The closed switch reads TRUE with the door open. The plant's own interlock still keeps the car standing while the door is open, so the car does not move; the program only believes the door is shut",
            self.door_switch_stuck_closed,
        )]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        if name == "Door closed switch stuck on" {
            self.door_switch_stuck_closed = on;
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let loaded = operator.bool_at("%IX2.4");
        self.set_load_kg(if loaded { RATED_KG } else { 0.0 });
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B0 level 0", "%IX0.0", false),
                ("B1 level 1", "%IX0.1", false),
                ("B2 level 2", "%IX0.2", false),
                ("B3 level 3", "%IX0.3", false),
                ("B4 slow zone 0", "%IX0.4", false),
                ("B5 slow zone 1", "%IX0.5", false),
                ("B6 slow zone 2", "%IX0.6", false),
                ("B7 slow zone 3", "%IX0.7", false),
                ("B8 door closed", "%IX1.0", false),
                ("B9 door open", "%IX1.1", false),
                ("Q1 drive up", "%QX0.0", true),
                ("Q2 drive down", "%QX0.1", true),
                ("Q3 fast", "%QX0.2", true),
                ("M1 door open", "%QX0.3", true),
                ("M2 door close", "%QX0.4", true),
            ],
            inputs,
            outputs,
        )
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let top = 3.0 * FLOOR_HEIGHT_M as f32 * 1000.0 + 2_800.0;
        let mut b = Builder::new(3_600.0, top + 800.0);
        let shaft_w = 1_800.0_f32;
        for (n, (x, y)) in [
            (-1_000.0_f32, -800.0),
            (1_000.0, -800.0),
            (-1_000.0, 800.0),
            (1_000.0, 800.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.bx(
                ItemKind::Other,
                LF_POST + n as u64,
                (x, y, 0.0),
                (80.0, 80.0, top),
                colour::STEEL_DARK,
                None,
            );
        }
        for f in 0..FLOORS {
            let z = f as f32 * FLOOR_HEIGHT_M as f32 * 1000.0;
            b.bx(
                ItemKind::Other,
                LF_SLAB + f as u64,
                (-1_700.0, 0.0, z - 40.0),
                (1_500.0, 2_200.0, 40.0),
                colour::STEEL,
                None,
            );
            // Level and slow-down switches and the call button of this floor.
            let lvl = inputs.bool_at(&format!("%IX0.{f}"));
            let zone = inputs.bool_at(&format!("%IX0.{}", 4 + f));
            b.bx(
                ItemKind::Device,
                LF_LEVEL + f as u64,
                (-1_050.0, -300.0, z + 1_200.0),
                (60.0, 60.0, 60.0),
                lit(lvl),
                Some(signal_label(
                    &format!("B{f} level"),
                    &format!("%IX0.{f}"),
                    on_off(lvl),
                )),
            );
            b.bx(
                ItemKind::Device,
                LF_ZONE + f as u64,
                (-1_050.0, 300.0, z + 1_200.0),
                (60.0, 60.0, 60.0),
                lit(zone),
                Some(signal_label(
                    &format!("B{} slow zone", 4 + f),
                    &format!("%IX0.{}", 4 + f),
                    on_off(zone),
                )),
            );
            let call = outputs.bool_at(&format!("%QX1.{f}"));
            b.bx(
                ItemKind::Device,
                LF_BUTTON + f as u64,
                (-1_300.0, 1_000.0, z + 1_000.0),
                (80.0, 80.0, 120.0),
                if call { colour::PUSH_OUT } else { colour::DARK },
                Some(signal_label(
                    &format!("H{f} call lamp"),
                    &format!("%QX1.{f}"),
                    on_off(call),
                )),
            );
        }
        // The car, its doors and the counterweight (opposite motion).
        let zc = (self.y_m * 1000.0) as f32;
        b.bx(
            ItemKind::Device,
            LF_CAR,
            (0.0, 0.0, zc),
            (shaft_w * 0.7, 1_400.0, 2_200.0),
            lit(outputs.bool_at("%QX0.0") || outputs.bool_at("%QX0.1")),
            Some(signal_label(
                "Q1/Q2 drive",
                "%QX0.0/1",
                &format!("{:.2} m/s  {:.1} kW", self.v, self.power_w / 1000.0),
            )),
        );
        let slide = (self.door * 380.0) as f32;
        b.bx(
            ItemKind::Other,
            LF_DOOR_L,
            (-190.0 - slide, -720.0, zc),
            (380.0, 40.0, 2_000.0),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Other,
            LF_DOOR_R,
            (190.0 + slide, -720.0, zc),
            (380.0, 40.0, 2_000.0),
            colour::STEEL,
            None,
        );
        let swing = (3.0 * FLOOR_HEIGHT_M * 1000.0) as f32;
        let zcw = swing - zc;
        b.bx(
            ItemKind::Other,
            LF_CW,
            (800.0, 0.0, zcw),
            (200.0, 500.0, 1_800.0),
            colour::STEEL_DARK,
            None,
        );
        let machine_z = top - 300.0;
        b.bx(
            ItemKind::Device,
            LF_MACHINE,
            (0.0, 0.0, machine_z),
            (1_800.0, 500.0, 300.0),
            lit(self.v.abs() > 0.001),
            None,
        );
        b.bx(
            ItemKind::Other,
            LF_ROPE_CAR,
            (0.0, 0.0, zc + 2_200.0),
            (20.0, 20.0, (machine_z - zc - 2_200.0).max(10.0)),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Other,
            LF_ROPE_CW,
            (800.0, 0.0, zcw + 1_800.0),
            (20.0, 20.0, (machine_z - zcw - 1_800.0).max(10.0)),
            colour::STEEL,
            None,
        );
        for (id, name, address, z) in [
            (LF_SW_SHUT, "B8 door closed", "%IX1.0", 600.0),
            (LF_SW_OPEN, "B9 door open", "%IX1.1", 900.0),
        ] {
            let on = inputs.bool_at(address);
            b.bx(
                ItemKind::Device,
                id,
                (500.0, -700.0, zc + z),
                (60.0, 60.0, 60.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        if self.load_kg > 0.0 {
            b.bx(
                ItemKind::Other,
                LF_LOAD,
                (0.0, 100.0, zc + 40.0),
                (500.0, 500.0, 1_100.0),
                colour::LONG_PRODUCT,
                None,
            );
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        let floor = (self.y_m / FLOOR_HEIGHT_M).round() as i32;
        vec![
            ("Height".into(), format!("{:.2} m", self.y_m)),
            (
                "Floor".into(),
                if self.level(floor.clamp(0, 3) as usize) {
                    floor.to_string()
                } else {
                    "-".into()
                },
            ),
            ("Speed".into(), format!("{:.2} m/s", self.v)),
            ("Motor".into(), format!("{:.2} kW", self.power_w / 1000.0)),
            ("Energy".into(), format!("{:.1} Wh", self.energy_wh())),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn status(sim: &CoSim, key: &str) -> String {
        sim.demo
            .status()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    fn press(sim: &mut CoSim, address: &str) {
        sim.set_operator(address, true);
        sim.advance(0.2);
        sim.set_operator(address, false);
    }

    #[test]
    fn fast_up_for_two_seconds_travels_hand_calculated_distance() {
        // Ramp 0.8 m/s^2 to 1.0 m/s takes 1.25 s over 0.625 m; the other 0.75 s at 1 m/s add
        // 0.75 m: 1.375 m after 2.0 s. The door must be closed (it is, at the start).
        let mut l = Lift::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        out.set_bool("%QX0.2", true);
        for _ in 0..200 {
            l.step(0.01, &out);
        }
        assert!((l.height_m() - 1.375).abs() < 0.01, "{}", l.height_m());
        assert!((l.speed_ms() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn motor_power_follows_the_force_balance() {
        // Full car (630 kg) going up at 1 m/s: the counterweight (800 + 315 = 1115 kg) is lighter
        // than car plus load (1430 kg): unbalance 315 kg = 3090 N, plus 300 N friction, over 0.8:
        // (3090.15 + 300) / 0.8 = 4237.7 W. An empty car going up has the heavier counterweight
        // and takes only friction minus the imbalance: the drive brakes, no consumption.
        let mut l = Lift::new();
        l.set_load_kg(630.0);
        let p = l.motor_power_w(1.0, 0.0);
        assert!((p - 4237.7).abs() < 1.0, "{p}");
        l.set_load_kg(0.0);
        assert_eq!(l.motor_power_w(1.0, 0.0), 0.0);
        // Down with a full car regenerates: not credited either.
        l.set_load_kg(630.0);
        assert_eq!(l.motor_power_w(-1.0, 0.0), 0.0);
    }

    #[test]
    fn the_drive_does_not_run_with_the_door_open() {
        let mut l = Lift::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.3", true);
        for _ in 0..300 {
            l.step(0.01, &out);
        }
        assert!(l.door_open_fraction() > 0.99);
        out.set_bool("%QX0.3", false);
        out.set_bool("%QX0.0", true);
        out.set_bool("%QX0.2", true);
        for _ in 0..100 {
            l.step(0.01, &out);
        }
        assert_eq!(l.height_m(), 0.0);
        assert!(l.blocked_s() > 0.9);
    }

    #[test]
    fn a_call_from_floor_three_brings_the_car_level_with_the_doors_open() {
        // 9 m: close doors (nothing to do, already closed), accelerate 1.25 s over 0.625 m, cruise
        // to the slow-down switch 0.7 m before the floor (8.3 m), ramp down 0.8 m/s^2 to 0.15 m/s
        // (about 1.06 s over 0.6 m), creep 0.1 m at 0.15 m/s (about 0.7 s): roughly 11 s, then
        // the doors need 2 s.
        let mut sim = CoSim::new(DemoKind::Lift).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX2.3");
        let mut t = 0.0;
        while status(&sim, "Floor") != "3" && t < 30.0 {
            sim.advance(0.1);
            t += 0.1;
        }
        assert_eq!(status(&sim, "Floor"), "3");
        assert!(t > 8.0 && t < 16.0, "{t}");
        sim.advance(3.0);
        assert!(sim.inputs().bool_at("%IX1.1"), "doors open at the landing");
    }

    #[test]
    fn a_full_car_uses_more_energy_going_up() {
        let run = |load: bool| {
            let mut sim = CoSim::new(DemoKind::Lift).unwrap();
            if load {
                sim.set_operator("%IX2.4", true);
            }
            sim.advance(0.5);
            press(&mut sim, "%IX2.2");
            sim.advance(20.0);
            status(&sim, "Energy")
                .trim_end_matches(" Wh")
                .parse::<f64>()
                .unwrap()
        };
        let full = run(true);
        let empty = run(false);
        assert!(full > empty + 5.0, "{full} {empty}");
    }

    #[test]
    fn a_door_switch_stuck_closed_reads_true_but_the_car_still_stands_with_the_door_open() {
        let mut l = Lift::new();
        l.door_switch_stuck_closed = true;
        let mut out = IoImage::new();
        out.set_bool("%QX0.3", true); // open the door
        for _ in 0..600 {
            l.step(0.01, &out);
        }
        assert!(l.door_open_fraction() > 0.99);
        out.set_bool("%QX0.0", true);
        out.set_bool("%QX0.2", true);
        let mut last = IoImage::new();
        for _ in 0..300 {
            last = l.step(0.01, &out);
        }
        assert!(last.bool_at("%IX1.0"), "the stuck switch still says closed");
        assert!(
            l.height_m() < 0.001,
            "the interlock keeps the car standing: {}",
            l.height_m()
        );
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut l = Lift::new();
        l.set_load_kg(630.0);
        let scene = l.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
