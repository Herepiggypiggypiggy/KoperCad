//! A bottle filling station: bottles ride a belt, a stopper holds one under the filler, a valve
//! lets product flow at a fixed rate and a flow meter reports the rate to the PLC, which adds the
//! volume up. The model keeps the volume of every bottle, so a program that fills too long or too
//! short shows as spilled product and rejected bottles.

use std::collections::BTreeMap;

use novo_scene3d::scene::{ItemKind, Scene};

use super::actuator::Valve;
use super::bench::Element;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::flow::{End, FlowEl, Line, Source, Stopper};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const FILLER_ST: &str = "\
(* Bottle filler: the belt runs after Start. A bottle held by the stopper under the filler for
   0.5 s is filled until the flow meter has added up 500 mL, then the stopper lets it go for 1 s.
   The flow meter reports 0..200 mL/s as raw counts 0..27648; the scan is 10 ms. Teaching example. *)
PROGRAM Filler
VAR
    eye     AT %IX0.0 : BOOL;   (* photo-eye at the filler, blocked = TRUE *)
    start   AT %IX0.1 : BOOL;   (* start push button *)
    stop_ok AT %IX0.2 : BOOL;   (* stop push button, NC: TRUE while healthy *)
    rate    AT %IW66  : INT;    (* flow meter, raw counts 0..27648 = 0..200 mL/s *)
    belt    AT %QX0.0 : BOOL;   (* belt motor *)
    stopper AT %QX0.1 : BOOL;   (* stopper cylinder, extended = holds the bottle *)
    valve   AT %QX0.2 : BOOL;   (* fill valve *)
    run     : BOOL;
    step    : INT;
    steady  : BOOL;
    settle  : TON;
    free    : TON;
    releasing : BOOL;
    vol     : REAL;
    flow    : REAL;
    started : R_TRIG;
END_VAR

(* Only a new press of Start runs the belt, never a button already held. *)
started(CLK := start);
run := (started.Q OR run) AND stop_ok;
belt := run;
steady := eye AND step = 0 AND run;
settle(IN := steady, PT := T#500ms);
IF step = 0 AND settle.Q THEN
    step := 1;
    vol := 0.0;
END_IF;
flow := INT_TO_REAL(rate) * 200.0 / 27648.0;
IF step = 1 THEN
    vol := vol + flow * 0.01;
END_IF;
IF step = 1 AND vol >= 500.0 THEN
    step := 2;
END_IF;
releasing := step = 2;
free(IN := releasing, PT := T#1s);
IF step = 2 AND free.Q THEN
    step := 0;
END_IF;
valve := step = 1;
stopper := run AND step < 2;
END_PROGRAM
";

const FILLER_OPS: &[Operator] = &[
    Operator {
        label: "Start",
        address: "%IX0.1",
        momentary: true,
    },
    Operator {
        label: "Stop",
        address: "%IX0.2",
        momentary: true,
    },
];

/// Flow through the open fill valve, mL/s, and the flow meter's range.
pub const FILL_FLOW_ML_S: f64 = 100.0;
pub const METER_RANGE_ML_S: f64 = 200.0;
/// What a bottle holds before it spills, mL; the filling target and the tolerance of a good bottle.
pub const BOTTLE_CAPACITY_ML: f64 = 550.0;
pub const FILL_TARGET_ML: f64 = 500.0;
pub const FILL_TOLERANCE_ML: f64 = 5.0;

/// Where the stopper holds a bottle's leading edge, m, and so where the filler stands.
const STOPPER_X: f64 = 1.7;
const BOTTLE_LEN_M: f64 = 0.1;
const STATION_X: f64 = STOPPER_X - BOTTLE_LEN_M / 2.0;

/// What happened to the bottles that left the belt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub good: u32,
    pub under: u32,
    pub over: u32,
}

pub struct Filler {
    belt: FlowEl,
    valve: Valve,
    /// Volume in each bottle on the belt, mL, by product id.
    volumes: BTreeMap<u32, f64>,
    pub tally: Tally,
    pub spilled_ml: f64,
    flow_ml_s: f64,
    beam_dead: bool,
}

impl Filler {
    pub fn new() -> Self {
        let mut line = Line::new(&[2.6], End::Sink);
        line.stoppers.push(Stopper {
            x_m: STOPPER_X,
            extended: false,
        });
        let mut source = Source::new(8.0, BOTTLE_LEN_M, 0.6, 0.1);
        source.enable = Some("%QX0.0".into());
        let belt = FlowEl::new("belt", line)
            .drive("%QX0.0", 0.3, 0.2, 0.2)
            .stopper("%QX0.1")
            .beam(STATION_X, "%IX0.0")
            .source(source);
        Self {
            belt,
            valve: Valve::solenoid(),
            volumes: BTreeMap::new(),
            tally: Tally::default(),
            spilled_ml: 0.0,
            flow_ml_s: 0.0,
            beam_dead: false,
        }
    }

    pub fn line(&self) -> &Line {
        &self.belt.line
    }

    /// The bottle held at the filler, if one stands there: id and volume in mL.
    pub fn bottle_at_filler(&self) -> Option<(u32, f64)> {
        self.belt
            .line
            .products()
            .iter()
            .find(|p| (p.centre_m() - STATION_X).abs() < 0.02)
            .map(|p| (p.id, self.volumes.get(&p.id).copied().unwrap_or(0.0)))
    }
}

impl Default for Filler {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Filler {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        let before: Vec<u32> = self.belt.line.products().iter().map(|p| p.id).collect();
        self.belt.step(dt_s, outputs, &mut inp);
        // New bottles are empty.
        for p in self.belt.line.products() {
            self.volumes.entry(p.id).or_insert(0.0);
        }
        // Bottles that left the belt are judged by their volume.
        let now: Vec<u32> = self.belt.line.products().iter().map(|p| p.id).collect();
        for id in before.into_iter().filter(|id| !now.contains(id)) {
            if let Some(v) = self.volumes.remove(&id) {
                if (v - FILL_TARGET_ML).abs() <= FILL_TOLERANCE_ML {
                    self.tally.good += 1;
                } else if v < FILL_TARGET_ML {
                    self.tally.under += 1;
                } else {
                    self.tally.over += 1;
                }
            }
        }
        // The valve passes a fixed rate while open; into the bottle under the filler, else on
        // the floor, and above the capacity into the spill.
        self.valve.step(dt_s, outputs.bool_at("%QX0.2"));
        self.flow_ml_s = FILL_FLOW_ML_S * self.valve.opening();
        let poured = self.flow_ml_s * dt_s;
        match self.bottle_at_filler() {
            Some((id, v)) => {
                let new = v + poured;
                let kept = new.min(BOTTLE_CAPACITY_ML);
                self.spilled_ml += new - kept;
                self.volumes.insert(id, kept);
            }
            None => self.spilled_ml += poured,
        }
        let counts = (self.flow_ml_s / METER_RANGE_ML_S * 27_648.0).round() as i64;
        inp.set("%IW66", IoValue::Int(counts));
        inp
    }

    fn reset(&mut self) {
        *self = Self::new();
    }
}

const BT_BELT: u64 = 900;
const BT_RAIL: u64 = 901;
const BT_LEG: u64 = 910;
const BT_TANK: u64 = 930;
const BT_NOZZLE: u64 = 931;
const BT_STREAM: u64 = 932;
const BT_STOPPER: u64 = 933;
const BT_EYE: u64 = 934;
const BT_METER: u64 = 935;
const BT_MOTOR: u64 = 936;
const BT_BOTTLE: u64 = 20_000;

impl Demo for Filler {
    fn kind(&self) -> DemoKind {
        DemoKind::BottleFiller
    }

    fn program(&self) -> &'static str {
        FILLER_ST
    }

    fn operators(&self) -> &'static [Operator] {
        FILLER_OPS
    }

    fn operator_defaults(&self) -> IoImage {
        let mut i = IoImage::new();
        i.set_bool("%IX0.2", true);
        i
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![FaultInfo::new(
            "Bottle sensor wire broken",
            "The photo-eye at the filler reads FALSE: a program waiting for a bottle never fills",
            self.beam_dead,
        )]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        if name == "Bottle sensor wire broken" {
            self.beam_dead = on;
            self.belt.clear_faults();
            if on {
                self.belt
                    .inject("beam0", crate::plant::FieldFault::WireBreak);
            }
        }
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = super::cells::rows(
            &[
                ("B1 bottle at filler", "%IX0.0", false),
                ("S1 start", "%IX0.1", false),
                ("S2 stop (NC)", "%IX0.2", false),
                ("M1 belt motor", "%QX0.0", true),
                ("Y1 stopper", "%QX0.1", true),
                ("Y2 fill valve", "%QX0.2", true),
            ],
            inputs,
            outputs,
        );
        r.push(SignalRow {
            name: "F1 flow meter",
            address: "%IW66",
            output: false,
            on: self.flow_ml_s > 0.0,
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let line = &self.belt.line;
        let length = (line.length_m() * 1000.0) as f32;
        let top = 700.0_f32;
        let w = 300.0_f32;
        let mut b = Builder::new(length, top + 900.0);
        let tint = if outputs.bool_at("%QX0.0") {
            colour::BELT_RUN
        } else {
            colour::BELT_STOP
        };
        b.bx(
            ItemKind::Other,
            BT_BELT,
            (length / 2.0, 0.0, top - 30.0),
            (length, w, 30.0),
            tint,
            None,
        );
        for (n, y) in [-(w / 2.0 + 20.0), w / 2.0 + 20.0].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                BT_RAIL + n as u64,
                (length / 2.0, y, top - 120.0),
                (length, 40.0, 150.0),
                colour::STEEL,
                None,
            );
        }
        for (n, x) in [150.0, length / 2.0, length - 150.0]
            .into_iter()
            .enumerate()
        {
            for (m, y) in [-(w / 2.0 + 20.0), w / 2.0 + 20.0].into_iter().enumerate() {
                b.bx(
                    ItemKind::Other,
                    BT_LEG + (n * 2 + m) as u64,
                    (x, y, 0.0),
                    (60.0, 40.0, top - 120.0),
                    colour::STEEL_DARK,
                    None,
                );
            }
        }
        b.bx(
            ItemKind::Device,
            BT_MOTOR,
            (length + 120.0, 0.0, top - 160.0),
            (200.0, 160.0, 160.0),
            lit(outputs.bool_at("%QX0.0")),
            Some(signal_label(
                "M1 belt",
                "%QX0.0",
                on_off(outputs.bool_at("%QX0.0")),
            )),
        );
        // Bottles: a glass body with the product in it as high as its volume, and a cap.
        let station = (STATION_X * 1000.0) as f32;
        for p in line.products() {
            let x = (p.centre_m() * 1000.0) as f32;
            let v = self.volumes.get(&p.id).copied().unwrap_or(0.0);
            let full = (v / BOTTLE_CAPACITY_ML).clamp(0.0, 1.0) as f32;
            let id = BT_BOTTLE + u64::from(p.id) * 3;
            b.bx(
                ItemKind::Other,
                id,
                (x, 0.0, top),
                (90.0, 90.0, 220.0),
                [120, 140, 150],
                None,
            )
            .translucent = true;
            if full > 0.0 {
                b.bx(
                    ItemKind::Other,
                    id + 1,
                    (x, 0.0, top + 5.0),
                    (80.0, 80.0, 210.0 * full),
                    [20, 110, 235],
                    None,
                );
            }
            b.bx(
                ItemKind::Other,
                id + 2,
                (x, 0.0, top + 220.0),
                (50.0, 50.0, 30.0),
                colour::PUSH_OUT,
                None,
            );
        }
        // Supply tank on a gantry over the filler, a nozzle and the stream while the valve is open.
        let open = self.valve.opening() > 0.0;
        b.bx(
            ItemKind::Other,
            BT_TANK,
            (station, 0.0, top + 600.0),
            (320.0, 260.0, 220.0),
            colour::GLASS,
            None,
        )
        .translucent = true;
        b.bx(
            ItemKind::Device,
            BT_NOZZLE,
            (station, 0.0, top + 360.0),
            (80.0, 80.0, 240.0),
            if open {
                colour::VALVE_OPEN
            } else {
                colour::VALVE_CLOSED
            },
            Some(signal_label("Y2 fill valve", "%QX0.2", on_off(open))),
        );
        if open {
            b.bx(
                ItemKind::Other,
                BT_STREAM,
                (station, 0.0, top + 225.0),
                (24.0, 24.0, 135.0),
                colour::PIPE_FLOW,
                None,
            );
        }
        // The stopper cylinder reaches in from the side while it is extended.
        let ext = outputs.bool_at("%QX0.1");
        b.bx(
            ItemKind::Device,
            BT_STOPPER,
            (
                STOPPER_X as f32 * 1000.0 + 20.0,
                if ext { -50.0 } else { -170.0 },
                top,
            ),
            (30.0, 160.0, 120.0),
            if ext {
                colour::PUSH_OUT
            } else {
                colour::PUSH_HOME
            },
            Some(signal_label(
                "Y1 stopper",
                "%QX0.1",
                if ext { "HOLDING" } else { "open" },
            )),
        );
        let eye = inputs.bool_at("%IX0.0");
        b.bx(
            ItemKind::Device,
            BT_EYE,
            (station, w / 2.0 + 90.0, top + 60.0),
            (110.0, 60.0, 60.0),
            lit(eye),
            Some(signal_label("B1 bottle", "%IX0.0", on_off(eye))),
        );
        b.bx(
            ItemKind::Device,
            BT_METER,
            (station - 250.0, 0.0, top + 420.0),
            (140.0, 100.0, 100.0),
            lit(self.flow_ml_s > 0.0),
            Some(signal_label(
                "F1 flow",
                "%IW66",
                &format!("{:.0} mL/s", self.flow_ml_s),
            )),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        let t = self.tally;
        vec![
            (
                "At filler".into(),
                self.bottle_at_filler()
                    .map_or("-".into(), |(_, v)| format!("{v:.0} mL")),
            ),
            ("Good".into(), t.good.to_string()),
            ("Under / over".into(), format!("{} / {}", t.under, t.over)),
            ("Spilled".into(), format!("{:.0} mL", self.spilled_ml)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn start(sim: &mut CoSim) {
        sim.advance(0.5);
        sim.set_operator("%IX0.1", true);
        sim.advance(0.1);
        sim.set_operator("%IX0.1", false);
    }

    #[test]
    fn the_valve_pours_at_the_fixed_rate_and_the_meter_reports_it() {
        // 100 mL/s of a 200 mL/s range is 13824 of 27648 counts; 5.0 s of an open valve gives
        // 500 mL, less the 0.05 s the solenoid takes to open (half of it lost: 2.5 mL).
        let mut f = Filler::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.2", true);
        let mut counts = 0.0;
        for _ in 0..500 {
            counts = f.step(0.01, &out).get("%IW66").unwrap().as_real();
        }
        assert_eq!(counts, 13_824.0);
        assert!((f.spilled_ml - 497.5).abs() < 0.6, "{}", f.spilled_ml);
    }

    #[test]
    fn the_program_fills_every_bottle_to_500_ml() {
        // The infeed makes a bottle at once when the belt starts (0.5 s) and then every 8 s. A bottle
        // needs 1.7 m / 0.3 m/s = 5.67 s to the stopper, settles 0.5 s, is filled for 5.0 s, is
        // let go for 1 s and then needs the 1.0 m to the end, 3.33 s: 15.5 s after it was made.
        // By 100 s the bottles made at 0.5 + 8 k with 0.5 + 8 k + 15.5 <= 100, k = 0..=10, have
        // left: 11 bottles, all good.
        let mut sim = CoSim::new(DemoKind::BottleFiller).unwrap();
        start(&mut sim);
        let mut max_at_filler = 0.0_f64;
        while sim.time_s() < 100.0 {
            sim.advance(0.25);
            if let Some(v) = sim.demo.status()[0].1.strip_suffix(" mL") {
                max_at_filler = max_at_filler.max(v.parse().unwrap());
            }
        }
        let status = sim.demo.status();
        assert_eq!(
            status[1],
            ("Good".to_string(), "11".to_string()),
            "{status:?}"
        );
        assert_eq!(status[2].1, "0 / 0");
        assert!((max_at_filler - 500.0).abs() < 3.0, "{max_at_filler}");
        // Product only goes into bottles: a few mL at most, from the sample a scan late.
        let spilled: f64 = status[3].1.trim_end_matches(" mL").parse().unwrap();
        assert!(spilled < 5.0, "{spilled}");
    }

    #[test]
    fn a_program_that_fills_too_long_overfills_and_spills() {
        // The same line on a program that opens the valve 6.5 s: 650 mL of product, the bottle
        // holds 550 mL: 100 mL spill per bottle and every bottle counts as overfilled.
        let long = FILLER_ST.replace("vol >= 500.0", "vol >= 650.0");
        let mut sim = CoSim::with_program(DemoKind::BottleFiller, &long).unwrap();
        start(&mut sim);
        sim.advance(40.0);
        let status = sim.demo.status();
        let over: u32 = status[2].1.split(" / ").nth(1).unwrap().parse().unwrap();
        assert!(over >= 1, "{status:?}");
        let spilled: f64 = status[3].1.trim_end_matches(" mL").parse().unwrap();
        assert!(spilled > 90.0, "{spilled}");
    }

    #[test]
    fn a_stopped_belt_stops_the_infeed_and_the_bottles() {
        let mut sim = CoSim::new(DemoKind::BottleFiller).unwrap();
        start(&mut sim);
        sim.advance(3.0);
        sim.set_operator("%IX0.2", false);
        sim.advance(0.2);
        sim.set_operator("%IX0.2", true);
        let on_belt = sim.demo.status()[0].1.clone();
        sim.advance(20.0);
        assert!(!sim.outputs().bool_at("%QX0.0"));
        assert_eq!(sim.demo.status()[0].1, on_belt);
    }

    #[test]
    fn the_scene_shows_the_fill_level_and_the_stream() {
        let mut sim = CoSim::new(DemoKind::BottleFiller).unwrap();
        start(&mut sim);
        sim.advance(9.0);
        let scene = sim.scene();
        let mut ids: Vec<_> = scene.items.iter().map(|i| i.id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "ids are unique");
        assert!(sim.outputs().bool_at("%QX0.2"), "filling now");
        assert!(scene.items.iter().any(|i| i.id.raw == BT_STREAM));
    }
}
