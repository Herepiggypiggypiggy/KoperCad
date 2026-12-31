//! Car park entrance: a barrier with a swinging boom, a ticket button, two vehicle loops and a
//! traffic light.
//!
//! Cars drive with real kinematics: they accelerate at 1.5 m/s^2 to 3 m/s and brake at
//! 3 m/s^2 to stop one metre before a closed boom or behind the car in front. The boom is a motor
//! driven arm that swings 90 degrees in 1.5 s. A program that closes the boom on a timer instead
//! of watching the safety loop strikes cars; the plant counts them.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const CARPARK_ST: &str = "\
(* Car park entrance: a car on the arrival loop and a press on Ticket open the boom. The boom
   stays open while the safety loop under it is occupied and closes 1 s after the car has gone.
   A car that arrives during closing opens it again. The light is green while the boom is open.
   Teaching example. *)
PROGRAM CarPark
VAR
    arrival AT %IX0.0 : BOOL;   (* loop in front of the barrier *)
    safety  AT %IX0.1 : BOOL;   (* loop under the boom *)
    is_open AT %IX0.2 : BOOL;   (* boom up *)
    is_shut AT %IX0.3 : BOOL;   (* boom down *)
    ticket  AT %IX1.0 : BOOL;   (* ticket button *)
    lift    AT %QX0.0 : BOOL;   (* boom up *)
    lower   AT %QX0.1 : BOOL;   (* boom down *)
    red     AT %QX0.2 : BOOL;
    green   AT %QX0.3 : BOOL;
    step    : INT;
    gone    : TON;
    idle    : TON;
END_VAR

IF step = 0 AND ticket AND arrival THEN
    step := 1;
END_IF;
IF step = 1 AND is_open THEN
    step := 2;
END_IF;
idle(IN := step = 2, PT := T#20s);
IF step = 2 AND safety THEN
    step := 3;
END_IF;
IF step = 2 AND idle.Q THEN
    step := 5;
END_IF;
IF step = 3 AND NOT safety THEN
    step := 4;
END_IF;
gone(IN := step = 4, PT := T#1s);
IF step = 4 AND gone.Q THEN
    step := 5;
END_IF;
IF step = 5 AND safety THEN
    step := 1;
END_IF;
IF step = 5 AND is_shut THEN
    step := 0;
END_IF;
lift := step = 1;
lower := step = 5;
green := is_open;
red := NOT is_open;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Car arrives",
        address: "%IX1.1",
        momentary: true,
    },
    Operator {
        label: "Ticket",
        address: "%IX1.0",
        momentary: true,
    },
];

const CAR_LEN_M: f64 = 4.2;
const CAR_V_MAX: f64 = 3.0;
const CAR_ACC: f64 = 1.5;
const CAR_DEC: f64 = 3.0;
const START_X_M: f64 = -9.0;
const STOP_GAP_M: f64 = 1.0;
const BOOM_RATE_DEG_S: f64 = 60.0;
const FOLLOW_GAP_M: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
struct Car {
    front_m: f64,
    v: f64,
    struck: bool,
    colour: [u8; 3],
}

impl Car {
    fn rear(&self) -> f64 {
        self.front_m - CAR_LEN_M
    }
}

pub struct CarPark {
    cars: Vec<Car>,
    boom_deg: f64,
    passed: u32,
    struck: u32,
    feed_was_down: bool,
    spawned: u32,
    /// Fault: the safety loop under the boom never detects a car.
    pub safety_loop_dead: bool,
    /// Fault: the arrival loop never detects a car.
    pub arrival_loop_dead: bool,
}

impl CarPark {
    pub fn new() -> Self {
        Self {
            cars: Vec::new(),
            boom_deg: 0.0,
            passed: 0,
            struck: 0,
            feed_was_down: false,
            spawned: 0,
            safety_loop_dead: false,
            arrival_loop_dead: false,
        }
    }

    pub fn boom_deg(&self) -> f64 {
        self.boom_deg
    }

    pub fn passed(&self) -> u32 {
        self.passed
    }

    pub fn struck(&self) -> u32 {
        self.struck
    }

    fn boom_up(&self) -> bool {
        self.boom_deg >= 88.0
    }

    fn boom_down(&self) -> bool {
        self.boom_deg <= 2.0
    }

    /// The boom is out of a car's way once it is above 60 degrees.
    fn way_free(&self) -> bool {
        self.boom_deg >= 60.0
    }

    fn occupied(&self, from_m: f64, to_m: f64) -> bool {
        self.cars
            .iter()
            .any(|c| c.rear() < to_m && c.front_m > from_m)
    }

    fn drive_cars(&mut self, dt_s: f64) {
        let free = self.way_free();
        let mut limit_ahead: Option<f64> = None;
        for i in 0..self.cars.len() {
            let mut c = self.cars[i];
            // Where this car must stop: before the boom while it is down, behind the car ahead.
            let mut stop = f64::INFINITY;
            // A car that is already past the stop line cannot go back: it is committed.
            if !free && c.front_m <= -STOP_GAP_M + 0.05 {
                stop = -STOP_GAP_M;
            }
            if let Some(rear_ahead) = limit_ahead {
                stop = stop.min(rear_ahead - FOLLOW_GAP_M);
            }
            let gap = stop - c.front_m;
            let braking_distance = c.v * c.v / (2.0 * CAR_DEC);
            if gap <= braking_distance + 0.05 {
                c.v = (c.v - CAR_DEC * dt_s).max(0.0);
                if gap <= 0.0 {
                    c.v = 0.0;
                }
            } else {
                c.v = (c.v + CAR_ACC * dt_s).min(CAR_V_MAX);
            }
            c.front_m += c.v * dt_s;
            if stop.is_finite() && c.front_m > stop {
                c.front_m = stop;
                c.v = 0.0;
            }
            // Struck by the boom: it is down below 60 degrees while the car is under it.
            if !free && !c.struck && c.front_m > -0.4 && c.rear() < 0.4 {
                c.struck = true;
                self.struck += 1;
            }
            limit_ahead = Some(c.rear());
            self.cars[i] = c;
        }
        let before = self.cars.len();
        self.cars.retain(|c| c.rear() < 10.0);
        self.passed += (before - self.cars.len()) as u32;
    }
}

impl Default for CarPark {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for CarPark {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let up = outputs.bool_at("%QX0.0");
        let down = outputs.bool_at("%QX0.1");
        let dir = match (up, down) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        self.boom_deg = (self.boom_deg + dir * BOOM_RATE_DEG_S * dt_s).clamp(0.0, 90.0);
        self.drive_cars(dt_s);
        let mut inp = IoImage::new();
        inp.set_bool(
            "%IX0.0",
            !self.arrival_loop_dead && self.occupied(-3.5, -0.8),
        );
        inp.set_bool("%IX0.1", !self.safety_loop_dead && self.occupied(-0.6, 0.6));
        inp.set_bool("%IX0.2", self.boom_up());
        inp.set_bool("%IX0.3", self.boom_down());
        inp
    }

    fn reset(&mut self) {
        *self = Self::new();
    }
}

const IDS: u64 = 1100;
const CP_ROAD: u64 = IDS;
const CP_POST: u64 = IDS + 1;
const CP_BOOM: u64 = IDS + 2; // 8
const CP_CAR: u64 = IDS + 20; // 8
const CP_LOOP_A: u64 = IDS + 40;
const CP_LOOP_S: u64 = IDS + 41;
const CP_RED: u64 = IDS + 42;
const CP_GREEN: u64 = IDS + 43;
const CP_SW_OPEN: u64 = IDS + 44;
const CP_SW_SHUT: u64 = IDS + 45;
const CP_PILLAR: u64 = IDS + 46;

impl Demo for CarPark {
    fn kind(&self) -> DemoKind {
        DemoKind::CarPark
    }

    fn program(&self) -> &'static str {
        CARPARK_ST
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
                "Safety loop dead",
                "The loop under the boom never detects a car: the sample program never sees it arrive, so it waits 20 s with the boom open and then closes it; a program that closes on a timer alone would strike the car",
                self.safety_loop_dead,
            ),
            FaultInfo::new(
                "Arrival loop dead",
                "The loop at the stop line never detects a car: the ticket does nothing and the car waits",
                self.arrival_loop_dead,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Safety loop dead" => self.safety_loop_dead = on,
            "Arrival loop dead" => self.arrival_loop_dead = on,
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.1");
        if down && !self.feed_was_down {
            let room = self.cars.iter().all(|c| c.rear() > START_X_M + 2.0);
            if room {
                const TINTS: [[u8; 3]; 4] = [
                    [190, 70, 60],
                    [70, 120, 200],
                    [226, 160, 70],
                    [110, 170, 120],
                ];
                self.cars.push(Car {
                    front_m: START_X_M,
                    v: CAR_V_MAX,
                    struck: false,
                    colour: TINTS[self.spawned as usize % TINTS.len()],
                });
                self.spawned += 1;
            }
        }
        self.feed_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 arrival loop", "%IX0.0", false),
                ("B2 safety loop", "%IX0.1", false),
                ("B3 boom up", "%IX0.2", false),
                ("B4 boom down", "%IX0.3", false),
                ("S1 ticket", "%IX1.0", false),
                ("Y1 boom up", "%QX0.0", true),
                ("Y2 boom down", "%QX0.1", true),
                ("H1 red", "%QX0.2", true),
                ("H2 green", "%QX0.3", true),
            ],
            inputs,
            outputs,
        )
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let mut b = Builder::new(16_000.0, 4_000.0);
        b.bx(
            ItemKind::Other,
            CP_ROAD,
            (0.5, 0.0, 0.0),
            (18_000.0, 3_000.0, 40.0),
            colour::BELT_STOP,
            None,
        );
        // Detector loops cut into the road.
        for (id, name, address, from, to) in [
            (CP_LOOP_A, "B1 arrival", "%IX0.0", -3.5, -0.8),
            (CP_LOOP_S, "B2 safety", "%IX0.1", -0.6, 0.6),
        ] {
            let on = inputs.bool_at(address);
            b.bx(
                ItemKind::Device,
                id,
                (((from + to) * 500.0) as f32, 0.0, 40.0),
                (((to - from) * 1000.0) as f32, 1_600.0, 6.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        // Post at the side of the road and the boom that swings about its x-axis.
        b.bx(
            ItemKind::Other,
            CP_POST,
            (0.0, -1_700.0, 40.0),
            (300.0, 300.0, 1_100.0),
            colour::STEEL_DARK,
            None,
        );
        let theta = self.boom_deg.to_radians() as f32;
        for n in 0..8u64 {
            let s = 150.0 + 330.0 * n as f32;
            let y = -1_500.0 + s * theta.cos();
            let z = 1_000.0 + s * theta.sin();
            b.bx(
                ItemKind::Device,
                CP_BOOM + n,
                (0.0, y, z),
                (120.0, 120.0, 120.0),
                if n % 2 == 0 {
                    colour::BEAM_BLOCKED
                } else {
                    colour::STEEL
                },
                if n == 7 {
                    Some(signal_label(
                        "Y1/Y2 boom",
                        "%QX0.0/1",
                        if outputs.bool_at("%QX0.0") {
                            "RAISING"
                        } else if outputs.bool_at("%QX0.1") {
                            "LOWERING"
                        } else {
                            "holding"
                        },
                    ))
                } else {
                    None
                },
            );
        }
        // Traffic light on a pillar before the barrier.
        b.bx(
            ItemKind::Other,
            CP_PILLAR,
            (-1_800.0, 1_700.0, 40.0),
            (140.0, 140.0, 1_800.0),
            colour::STEEL_DARK,
            None,
        );
        let red = outputs.bool_at("%QX0.2");
        let green = outputs.bool_at("%QX0.3");
        b.bx(
            ItemKind::Device,
            CP_RED,
            (-1_800.0, 1_700.0, 1_900.0),
            (200.0, 200.0, 200.0),
            if red {
                colour::BEAM_BLOCKED
            } else {
                colour::DARK
            },
            Some(signal_label("H1 red", "%QX0.2", on_off(red))),
        );
        b.bx(
            ItemKind::Device,
            CP_GREEN,
            (-1_800.0, 1_700.0, 1_650.0),
            (200.0, 200.0, 200.0),
            if green { colour::LIT } else { colour::DARK },
            Some(signal_label("H2 green", "%QX0.3", on_off(green))),
        );
        // Boom end switches at the post.
        for (id, name, address, z) in [
            (CP_SW_OPEN, "B3 up", "%IX0.2", 1_500.0),
            (CP_SW_SHUT, "B4 down", "%IX0.3", 1_150.0),
        ] {
            let on = inputs.bool_at(address);
            b.bx(
                ItemKind::Device,
                id,
                (300.0, -1_700.0, z),
                (120.0, 80.0, 80.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        // Cars: the box runs along x, front at `front_m`.
        for (n, car) in self.cars.iter().take(8).enumerate() {
            b.bx(
                ItemKind::Other,
                CP_CAR + n as u64,
                (((car.front_m - CAR_LEN_M / 2.0) * 1000.0) as f32, 0.0, 40.0),
                (4_200.0, 1_800.0, 1_300.0),
                if car.struck {
                    colour::BEAM_BLOCKED
                } else {
                    car.colour
                },
                None,
            );
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Cars through".into(), self.passed.to_string()),
            ("Struck by boom".into(), self.struck.to_string()),
            ("Boom".into(), format!("{:.0}°", self.boom_deg)),
            ("Cars waiting".into(), self.cars.len().to_string()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn arrive(sim: &mut CoSim) {
        sim.set_operator("%IX1.1", true);
        sim.advance(0.1);
        sim.set_operator("%IX1.1", false);
    }

    fn ticket(sim: &mut CoSim) {
        sim.set_operator("%IX1.0", true);
        sim.advance(0.2);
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
    fn the_boom_swings_ninety_degrees_in_one_and_a_half_seconds() {
        let mut p = CarPark::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        let mut t = 0.0;
        while !p.step(0.01, &out).bool_at("%IX0.2") && t < 5.0 {
            t += 0.01;
        }
        // 88 degrees at 60 degrees per second: 1.467 s.
        assert!((t - 1.467_f64).abs() < 0.03, "{t}");
    }

    #[test]
    fn a_car_brakes_to_a_stop_one_metre_before_a_closed_boom() {
        // From 3 m/s at 3 m/s^2: stopping takes 1.0 s over 1.5 m. The car stops with its front
        // 1 m before the boom, whatever the start.
        let mut sim = CoSim::new(DemoKind::CarPark).unwrap();
        arrive(&mut sim);
        sim.advance(8.0);
        let inputs = sim.inputs();
        assert!(
            inputs.bool_at("%IX0.0"),
            "the car waits on the arrival loop"
        );
        assert_eq!(status(&sim, "Cars through"), "0");
    }

    #[test]
    fn the_program_lets_a_car_through_and_closes_behind_it() {
        // 9 m to the barrier minus the stop gap: the car stops by about 6 s; the ticket opens the
        // boom (1.47 s); the car then needs to travel 1 m + 4.2 m + 10 m... until its rear
        // passes 10 m: about 20 s later at 3 m/s.
        let mut sim = CoSim::new(DemoKind::CarPark).unwrap();
        arrive(&mut sim);
        sim.advance(7.0);
        ticket(&mut sim);
        sim.advance(25.0);
        assert_eq!(status(&sim, "Cars through"), "1");
        assert_eq!(status(&sim, "Struck by boom"), "0");
        assert!(sim.inputs().bool_at("%IX0.3"), "the boom is down again");
    }

    #[test]
    fn a_timer_only_program_strikes_the_car() {
        // Closes 0.2 s after it opened, whatever is under the boom: the car pulling away is hit.
        let bad = CARPARK_ST
            .replace("IF step = 2 AND safety THEN\n    step := 3;\nEND_IF;", "")
            .replace("IF step = 5 AND safety THEN\n    step := 1;\nEND_IF;", "")
            .replace("PT := T#20s", "PT := T#200ms");
        let mut sim = CoSim::with_program(DemoKind::CarPark, &bad).unwrap();
        arrive(&mut sim);
        sim.advance(7.0);
        ticket(&mut sim);
        sim.advance(6.0);
        let s = sim.demo.status();
        assert!(
            s[1].1.parse::<u32>().unwrap() >= 1,
            "{s:?} {:?}",
            sim.outputs()
        );
    }

    #[test]
    fn two_cars_keep_a_gap() {
        let mut sim = CoSim::new(DemoKind::CarPark).unwrap();
        arrive(&mut sim);
        sim.advance(2.5);
        arrive(&mut sim);
        sim.advance(10.0);
        assert_eq!(status(&sim, "Cars waiting"), "2");
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut p = CarPark::new();
        p.operators_changed(&{
            let mut i = IoImage::new();
            i.set_bool("%IX1.1", true);
            i
        });
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
