//! Pick and place unit: a horizontal and a vertical pneumatic axis with a vacuum gripper.
//!
//! The unit takes a part from the pick station and puts it down at the place station. Both axes
//! are [`Axis`] models with real forces (supply pressure, bore, mass, friction, gravity); the
//! gripper holds the part by vacuum and lets it fall if the vacuum is too weak.
//!
//! Faults to plant (public fields, also reachable from the viewer's fault choices): a low supply
//! pressure, a leaking cup, a stuck vacuum switch.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, Plant};
use super::pneumatic::{Axis, AxisSpec, Drive, G, Gripper, Orientation};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const PICKPLACE_ST: &str = "\
(* Pick and place: Start moves one part from the pick station to the place station. The vertical
   axis goes down, the vacuum picks the part, the axis lifts, the horizontal axis carries it over,
   it goes down, the vacuum is switched off and the axis is lifted again. If the vacuum switch
   does not respond in 3 s the program lifts and raises the alarm lamp. Teaching example. *)
PROGRAM PickPlace
VAR
    x_pick  AT %IX0.0 : BOOL;   (* horizontal axis at the pick station *)
    x_place AT %IX0.1 : BOOL;   (* horizontal axis at the place station *)
    z_up    AT %IX0.2 : BOOL;   (* vertical axis up *)
    z_down  AT %IX0.3 : BOOL;   (* vertical axis down *)
    vac_ok  AT %IX0.4 : BOOL;   (* vacuum switch *)
    part    AT %IX0.5 : BOOL;   (* part at the pick station *)
    start   AT %IX1.0 : BOOL;   (* start push button *)
    to_place AT %QX0.0 : BOOL;
    to_pick  AT %QX0.1 : BOOL;
    down     AT %QX0.2 : BOOL;
    up       AT %QX0.3 : BOOL;
    vacuum   AT %QX0.4 : BOOL;
    alarm    AT %QX0.5 : BOOL;
    step    : INT;
    grip    : TON;
    wait    : TON;
    release : TON;
END_VAR

IF step = 0 AND start AND part AND x_pick AND z_up THEN
    step := 1;
END_IF;
IF step = 1 AND z_down THEN
    step := 2;
END_IF;
grip(IN := step = 2 AND vac_ok, PT := T#300ms);
wait(IN := step = 2, PT := T#3s);
IF step = 2 AND grip.Q THEN
    step := 3;
END_IF;
IF step = 2 AND wait.Q THEN
    step := 9;
END_IF;
IF step = 3 AND z_up THEN
    step := 4;
END_IF;
IF step = 4 AND x_place THEN
    step := 5;
END_IF;
IF step = 5 AND z_down THEN
    step := 6;
END_IF;
release(IN := step = 6, PT := T#400ms);
IF step = 6 AND release.Q THEN
    step := 7;
END_IF;
IF step = 7 AND z_up THEN
    step := 8;
END_IF;
IF step = 8 AND x_pick THEN
    step := 0;
END_IF;
IF step = 9 AND z_up AND start THEN
    step := 8;
END_IF;
to_place := step = 4;
to_pick := step = 8;
down := step = 1 OR step = 5;
up := step = 3 OR step = 7 OR step = 9;
vacuum := step = 2 OR step = 3 OR step = 4 OR step = 5;
alarm := step = 9;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Feed part",
        address: "%IX1.1",
        momentary: true,
    },
    Operator {
        label: "Start",
        address: "%IX1.0",
        momentary: true,
    },
];

/// Station positions on the horizontal axis (retracted = pick, extended = place), mm.
const X_PICK_MM: f32 = -200.0;
const X_PLACE_MM: f32 = 200.0;
const TABLE_Z: f32 = 100.0;
const PART_H: f32 = 40.0;
const PART_W: f32 = 70.0;
const Z_LOW: f32 = TABLE_Z + PART_H;
/// The part: 0.5 kg.
const PART_KG: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    None,
    AtPick,
    /// On the cups.
    Gripped,
    /// Falling to the table at this x (m) from this height (m), time already fallen (s).
    Falling {
        x_m: f64,
        from_m: f64,
        t_s: f64,
    },
    Delivered,
    Lost,
}

/// The unit: two axes, the gripper, the part.
pub struct PickPlace {
    x: Axis,
    z: Axis,
    gripper: Gripper,
    part: Part,
    delivered: u32,
    dropped: u32,
    feed_was_down: bool,
    /// Fault: the vacuum switch reads this when set (stuck on or off).
    pub switch_stuck: Option<bool>,
}

impl PickPlace {
    pub fn new() -> Self {
        let x = AxisSpec {
            bore_m: 0.032,
            stroke_m: 0.4,
            efficiency: 0.9,
            friction_n: 20.0,
            mass_kg: 8.0,
            v_max_ms: 0.8,
            a_max_ms2: 10.0,
            orientation: Orientation::Horizontal,
        };
        let z = AxisSpec {
            bore_m: 0.025,
            stroke_m: 0.15,
            efficiency: 0.9,
            friction_n: 12.0,
            mass_kg: 2.0,
            v_max_ms: 0.5,
            a_max_ms2: 8.0,
            orientation: Orientation::VerticalDown,
        };
        Self {
            x: Axis::new(x, 6.0),
            z: Axis::new(z, 6.0),
            gripper: Gripper::new(),
            part: Part::None,
            delivered: 0,
            dropped: 0,
            feed_was_down: false,
            switch_stuck: None,
        }
    }

    /// Supply pressure of both axes, bar gauge (a fault lowers it).
    pub fn set_supply_bar(&mut self, bar: f64) {
        self.x.supply_bar = bar;
        self.z.supply_bar = bar;
    }

    /// Fault: a leaking cup (0 = no vacuum at all, 1 = healthy).
    pub fn set_cup_leak(&mut self, fraction_of_vacuum: f64) {
        self.gripper.leak_fraction = fraction_of_vacuum;
    }

    pub fn delivered(&self) -> u32 {
        self.delivered
    }

    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    pub fn gripper(&self) -> &Gripper {
        &self.gripper
    }

    pub fn x_axis(&self) -> &Axis {
        &self.x
    }

    pub fn z_axis(&self) -> &Axis {
        &self.z
    }

    fn x_mm(&self) -> f32 {
        X_PICK_MM + (X_PLACE_MM - X_PICK_MM) * self.x.fraction() as f32
    }

    /// Height of the underside of the cups, mm.
    fn cup_z_mm(&self) -> f32 {
        Z_LOW + (1.0 - self.z.fraction() as f32) * (self.z.spec.stroke_m as f32 * 1000.0)
    }

    fn over_pick(&self) -> bool {
        self.x.back_switch()
    }

    fn over_place(&self) -> bool {
        self.x.front_switch()
    }

    fn cups_on_part(&self) -> bool {
        match self.part {
            // Once the part is on the cups it stays sealed wherever the axes carry it.
            Part::Gripped => true,
            Part::AtPick => self.z.front_switch() && self.over_pick(),
            _ => false,
        }
    }
}

/// A pressure with two decimals and never "-0.00".
fn bar_text(bar: f64) -> String {
    format!("{:.2} bar", (bar * 100.0).round() / 100.0 + 0.0)
}

impl Default for PickPlace {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for PickPlace {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let x_drive = Drive::from_solenoids(outputs.bool_at("%QX0.0"), outputs.bool_at("%QX0.1"));
        let z_drive = Drive::from_solenoids(outputs.bool_at("%QX0.2"), outputs.bool_at("%QX0.3"));
        let ejector = outputs.bool_at("%QX0.4");
        let carried = if self.part == Part::Gripped {
            PART_KG
        } else {
            0.0
        };
        self.x.payload_kg = carried;
        self.z.payload_kg = carried;
        let vx0 = self.x.velocity_ms();
        let vz0 = self.z.velocity_ms();
        self.x.step(dt_s, x_drive);
        self.z.step(dt_s, z_drive);
        let sealed = self.cups_on_part();
        self.gripper.step(dt_s, ejector, sealed);

        // The part sticks to the cups once the vacuum is on a sealed part.
        if self.part == Part::AtPick && sealed && self.gripper.switch_on() {
            self.part = Part::Gripped;
        }
        if self.part == Part::Gripped {
            // Acceleration of the carried part (the larger of both axes) against the holding force.
            let ax = (self.x.velocity_ms() - vx0).abs() / dt_s;
            let az = (self.z.velocity_ms() - vz0).abs() / dt_s;
            let accel = ax.max(az);
            if !self.gripper.holds(PART_KG, accel.min(30.0)) {
                self.part = Part::Falling {
                    x_m: f64::from(self.x_mm()) / 1000.0,
                    from_m: f64::from(self.cup_z_mm() - Z_LOW) / 1000.0,
                    t_s: 0.0,
                };
                self.dropped += 1;
            }
        }
        if let Part::Falling { x_m, from_m, t_s } = self.part {
            let t = t_s + dt_s;
            let fallen = 0.5 * G * t * t;
            if fallen >= from_m {
                let at_place = (x_m * 1000.0 - f64::from(X_PLACE_MM)).abs() < 40.0;
                // A part let go over the place station at the bottom is a delivery; one that
                // falls anywhere else is lost.
                if at_place && from_m < 0.01 {
                    self.part = Part::Delivered;
                } else {
                    self.part = Part::Lost;
                }
            } else {
                self.part = Part::Falling {
                    x_m,
                    from_m,
                    t_s: t,
                };
            }
        }
        // Vacuum switched off over the place station: the part is set down.
        if self.part == Part::Gripped && !ejector && self.gripper.vacuum_bar() > -0.2 {
            let at_place = self.over_place();
            let low = self.z.front_switch();
            self.part = if at_place && low {
                self.delivered += 1;
                Part::Delivered
            } else {
                self.dropped += 1;
                Part::Falling {
                    x_m: f64::from(self.x_mm()) / 1000.0,
                    from_m: f64::from(self.cup_z_mm() - Z_LOW) / 1000.0,
                    t_s: 0.0,
                }
            };
        }

        let mut inp = IoImage::new();
        inp.set_bool("%IX0.0", self.over_pick());
        inp.set_bool("%IX0.1", self.over_place());
        inp.set_bool("%IX0.2", self.z.back_switch());
        inp.set_bool("%IX0.3", self.z.front_switch());
        inp.set_bool(
            "%IX0.4",
            self.switch_stuck
                .unwrap_or_else(|| self.gripper.switch_on()),
        );
        inp.set_bool("%IX0.5", self.part == Part::AtPick);
        inp
    }

    fn reset(&mut self) {
        let leak = self.gripper.leak_fraction;
        let bar = self.x.supply_bar;
        self.x.reset();
        self.z.reset();
        self.gripper.reset();
        self.gripper.leak_fraction = leak;
        self.x.supply_bar = bar;
        self.z.supply_bar = bar;
        self.part = Part::None;
        self.delivered = 0;
        self.dropped = 0;
    }
}

const IDS: u64 = 1000;
const OP_BASE: u64 = IDS;
const OP_COLUMN: u64 = IDS + 1; // two
const OP_RAIL: u64 = IDS + 3;
const OP_CARRIAGE: u64 = IDS + 4;
const OP_ZBODY: u64 = IDS + 5;
const OP_ZROD: u64 = IDS + 6;
const OP_CUPS: u64 = IDS + 7;
const OP_PART: u64 = IDS + 8;
const OP_PICK: u64 = IDS + 9;
const OP_PLACE: u64 = IDS + 10;
const OP_XPICK: u64 = IDS + 11;
const OP_XPLACE: u64 = IDS + 12;
const OP_ZUP: u64 = IDS + 13;
const OP_ZDOWN: u64 = IDS + 14;
const OP_VAC: u64 = IDS + 15;
const OP_LAMP: u64 = IDS + 16;
const OP_XBODY: u64 = IDS + 17;
const OP_DELIVERED: u64 = IDS + 20; // a few

impl Demo for PickPlace {
    fn kind(&self) -> DemoKind {
        DemoKind::PickPlace
    }

    fn program(&self) -> &'static str {
        PICKPLACE_ST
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
                "Low air pressure",
                "Supply 0.5 bar instead of 6: the lift axis needs about 0.72 bar for its own weight and friction, so it cannot come back up",
                self.x.supply_bar < 1.0,
            ),
            FaultInfo::new(
                "Leaking cup",
                "The cups only reach a fifth of the vacuum: the vacuum switch never closes",
                self.gripper.leak_fraction < 0.5,
            ),
            FaultInfo::new(
                "Vacuum switch stuck off",
                "The switch reads FALSE whatever the cups hold",
                self.switch_stuck == Some(false),
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Low air pressure" => self.set_supply_bar(if on { 0.5 } else { 6.0 }),
            "Leaking cup" => self.set_cup_leak(if on { 0.2 } else { 1.0 }),
            "Vacuum switch stuck off" => self.switch_stuck = on.then_some(false),
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.1");
        if down
            && !self.feed_was_down
            && matches!(self.part, Part::None | Part::Delivered | Part::Lost)
            && self.over_pick()
        {
            self.part = Part::AtPick;
        }
        self.feed_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 axis at pick", "%IX0.0", false),
                ("B2 axis at place", "%IX0.1", false),
                ("B3 lift up", "%IX0.2", false),
                ("B4 lift down", "%IX0.3", false),
                ("B5 vacuum switch", "%IX0.4", false),
                ("B6 part at pick", "%IX0.5", false),
                ("Y1 to place", "%QX0.0", true),
                ("Y2 to pick", "%QX0.1", true),
                ("Y3 down", "%QX0.2", true),
                ("Y4 up", "%QX0.3", true),
                ("Y5 vacuum", "%QX0.4", true),
                ("H1 alarm lamp", "%QX0.5", true),
            ],
            inputs,
            outputs,
        )
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let mut b = Builder::new(1000.0, 900.0);
        b.bx(
            ItemKind::Other,
            OP_BASE,
            (0.0, 0.0, 0.0),
            (900.0, 500.0, TABLE_Z),
            colour::STEEL_DARK,
            None,
        );
        for (n, x) in [-430.0_f32, 430.0].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                OP_COLUMN + n as u64,
                (x, 200.0, TABLE_Z),
                (60.0, 60.0, 520.0),
                colour::STEEL,
                None,
            );
        }
        b.bx(
            ItemKind::Other,
            OP_RAIL,
            (0.0, 200.0, TABLE_Z + 520.0),
            (900.0, 70.0, 70.0),
            colour::STEEL,
            None,
        );
        // Horizontal cylinder body along the rail, carriage on it.
        let cx = self.x_mm();
        b.bx(
            ItemKind::Device,
            OP_XBODY,
            (-60.0, 200.0, TABLE_Z + 590.0),
            (560.0, 60.0, 60.0),
            lit(outputs.bool_at("%QX0.0") || outputs.bool_at("%QX0.1")),
            Some(signal_label(
                "Y1/Y2 horizontal axis",
                "%QX0.0/1",
                if outputs.bool_at("%QX0.0") {
                    "to place"
                } else if outputs.bool_at("%QX0.1") {
                    "to pick"
                } else {
                    "holding"
                },
            )),
        );
        b.bx(
            ItemKind::Other,
            OP_CARRIAGE,
            (cx, 200.0, TABLE_Z + 440.0),
            (120.0, 110.0, 110.0),
            colour::PUSH_OUT,
            None,
        );
        // Vertical cylinder under the carriage; its rod carries the cups.
        let cup_z = self.cup_z_mm();
        b.bx(
            ItemKind::Device,
            OP_ZBODY,
            (cx, 200.0, TABLE_Z + 340.0),
            (50.0, 50.0, 100.0),
            lit(outputs.bool_at("%QX0.2") || outputs.bool_at("%QX0.3")),
            Some(signal_label(
                "Y3/Y4 lift",
                "%QX0.2/3",
                if outputs.bool_at("%QX0.2") {
                    "down"
                } else if outputs.bool_at("%QX0.3") {
                    "up"
                } else {
                    "holding"
                },
            )),
        );
        b.bx(
            ItemKind::Other,
            OP_ZROD,
            (cx, 200.0, cup_z + 30.0),
            (20.0, 20.0, (TABLE_Z + 340.0 - cup_z - 30.0).max(10.0)),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Device,
            OP_CUPS,
            (cx, 200.0, cup_z),
            (80.0, 40.0, 30.0),
            lit(outputs.bool_at("%QX0.4")),
            Some(signal_label(
                "Y5 vacuum",
                "%QX0.4",
                &bar_text(self.gripper.vacuum_bar()),
            )),
        );
        // Pick and place pads.
        b.bx(
            ItemKind::Other,
            OP_PICK,
            (X_PICK_MM, 200.0, TABLE_Z),
            (110.0, 110.0, 6.0),
            colour::BELT_RUN,
            None,
        );
        b.bx(
            ItemKind::Other,
            OP_PLACE,
            (X_PLACE_MM, 200.0, TABLE_Z),
            (110.0, 110.0, 6.0),
            colour::LONG_PRODUCT,
            None,
        );
        // The part: where it is now.
        let part_pos = match self.part {
            Part::None | Part::Lost => None,
            Part::AtPick => Some((X_PICK_MM, TABLE_Z + 6.0)),
            Part::Gripped => Some((cx, cup_z - PART_H)),
            Part::Falling { x_m, from_m, t_s } => {
                let fallen = (0.5 * G * t_s * t_s).min(from_m);
                Some((
                    (x_m * 1000.0) as f32,
                    Z_LOW - PART_H + ((from_m - fallen) * 1000.0) as f32,
                ))
            }
            Part::Delivered => Some((X_PLACE_MM, TABLE_Z + 6.0)),
        };
        if let Some((px, pz)) = part_pos {
            b.bx(
                ItemKind::Other,
                OP_PART,
                (px, 200.0, pz),
                (PART_W, PART_W, PART_H),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        // Sensors.
        for (id, name, address, x, z) in [
            (OP_XPICK, "B1 at pick", "%IX0.0", -330.0, TABLE_Z + 620.0),
            (OP_XPLACE, "B2 at place", "%IX0.1", 330.0, TABLE_Z + 620.0),
            (OP_ZUP, "B3 up", "%IX0.2", cx + 70.0, TABLE_Z + 360.0),
            (OP_ZDOWN, "B4 down", "%IX0.3", cx + 70.0, TABLE_Z + 270.0),
            (OP_VAC, "B5 vacuum", "%IX0.4", cx - 80.0, TABLE_Z + 330.0),
        ] {
            let on = inputs.bool_at(address);
            b.bx(
                ItemKind::Device,
                id,
                (x, 200.0, z),
                (40.0, 30.0, 30.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        let alarm = outputs.bool_at("%QX0.5");
        b.bx(
            ItemKind::Device,
            OP_LAMP,
            (-430.0, 200.0, TABLE_Z + 520.0),
            (50.0, 50.0, 50.0),
            if alarm {
                colour::BEAM_BLOCKED
            } else {
                colour::DARK
            },
            Some(signal_label("H1 alarm", "%QX0.5", on_off(alarm))),
        );
        // A tray of delivered parts.
        for n in 0..self.delivered.min(8) {
            b.bx(
                ItemKind::Other,
                OP_DELIVERED + u64::from(n),
                (
                    330.0,
                    -80.0 + 30.0 * (n % 4) as f32,
                    TABLE_Z + 40.0 * (n / 4) as f32,
                ),
                (50.0, 24.0, 30.0),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Delivered".into(), self.delivered.to_string()),
            ("Dropped".into(), self.dropped.to_string()),
            ("Vacuum".into(), bar_text(self.gripper.vacuum_bar())),
            ("Supply".into(), format!("{:.1} bar", self.x.supply_bar)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn press_start(sim: &mut CoSim) {
        sim.advance(0.3);
        sim.set_operator("%IX1.1", true);
        sim.advance(0.1);
        sim.set_operator("%IX1.1", false);
        sim.advance(0.1);
        sim.set_operator("%IX1.0", true);
        sim.advance(0.1);
        sim.set_operator("%IX1.0", false);
    }

    fn status(sim: &CoSim, key: &str) -> String {
        sim.demo
            .status()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    #[test]
    fn one_cycle_delivers_the_part_in_about_four_seconds() {
        // Hand count: Z down 0.15 m (about 0.34 s incl. run-up), vacuum builds to -0.4 bar from
        // 0 with tau 0.12 s towards -0.6 (t = 0.12 ln(3) = 0.13 s) plus the 0.3 s filter, lift 0.4
        // s, carry 0.4 m in about 0.55 s, down 0.34 s, release 0.4 s, lift 0.4 s, back 0.55 s:
        // roughly 3.7 s to the end of the cycle.
        let mut sim = CoSim::new(DemoKind::PickPlace).unwrap();
        press_start(&mut sim);
        let mut t = 0.0;
        while status(&sim, "Delivered") == "0" && t < 10.0 {
            sim.advance(0.05);
            t += 0.05;
        }
        assert_eq!(status(&sim, "Delivered"), "1");
        assert!(t > 1.5 && t < 5.0, "{t}");
        assert_eq!(status(&sim, "Dropped"), "0");
    }

    #[test]
    fn a_leaking_cup_stops_the_cycle_with_the_alarm() {
        // At 20 % of the ejector's vacuum: -0.12 bar, above the -0.4 bar switch: no pick.
        let mut plant = PickPlace::new();
        plant.set_cup_leak(0.2);
        let mut sim = CoSim::with_demo(Box::new(plant), PICKPLACE_ST).unwrap();
        press_start(&mut sim);
        sim.advance(6.0);
        assert_eq!(status(&sim, "Delivered"), "0");
        let outs = sim.outputs();
        assert!(outs.bool_at("%QX0.5"), "alarm lamp should be on");
        assert!(!outs.bool_at("%QX0.4"), "vacuum must be off in the alarm");
    }

    #[test]
    fn low_supply_pressure_stalls_the_lift_before_the_pick() {
        // The vertical axis: 25 mm bore, 2 kg moving. At 1 bar: F = 1e5 * 4.909e-4 * 0.9 =
        // 44.2 N against weight 19.6 N + 12 N friction: it lifts slowly but does. At 0.5 bar:
        // 22.1 N < 31.6 N: it cannot lift even without the part.
        let mut z = Axis::new(PickPlace::new().z.spec, 0.5);
        z.step(3.0, Drive::Extend);
        assert!(z.front_switch());
        z.step(3.0, Drive::Retract);
        assert!(!z.back_switch());
    }

    #[test]
    fn the_low_air_pressure_fault_really_stalls_the_lift() {
        let mut p = PickPlace::new();
        p.set_fault("Low air pressure", true);
        assert!((p.x.supply_bar - 0.5).abs() < 1e-12);
        p.z.step(3.0, Drive::Extend);
        p.z.step(3.0, Drive::Retract);
        assert!(
            !p.z.back_switch(),
            "the lift came back up at {} bar",
            p.z.supply_bar
        );
        // At 2 bar it would have lifted 88 N against 31.6 N: that is not a fault.
        let mut q = PickPlace::new();
        q.set_supply_bar(2.0);
        q.z.step(3.0, Drive::Extend);
        q.z.step(3.0, Drive::Retract);
        assert!(q.z.back_switch());
    }

    #[test]
    fn scene_shapes_have_unique_ids() {
        let plant = PickPlace::new();
        let scene = plant.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| i.id).collect();
        let n = ids.len();
        ids.sort_by_key(|i| format!("{i:?}"));
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn faults_are_listed_and_planted_by_name() {
        let mut p = PickPlace::new();
        assert!(p.faults().iter().all(|f| !f.on), "a new plant is healthy");
        p.set_fault("Leaking cup", true);
        p.set_fault("Low air pressure", true);
        let on: Vec<_> = p
            .faults()
            .into_iter()
            .filter(|f| f.on)
            .map(|f| f.name)
            .collect();
        assert_eq!(on, ["Low air pressure", "Leaking cup"]);
        p.set_fault("Leaking cup", false);
        assert!(!p.faults().iter().any(|f| f.name == "Leaking cup" && f.on));
    }
}
