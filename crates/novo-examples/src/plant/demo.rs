//! Ready-made training plants wired to a virtual PLC (T20-T22 closed loop).
//!
//! Each [`Demo`] is a field side (sorting conveyor, tank with pump, sliding door) with the
//! channel addresses it uses, a Structured Text program that runs it, the operator inputs a
//! person would press, and the 3D scene of its present state. [`CoSim`] runs a
//! `novo_sim::program::Controller` against it, one scan per step: the scan reads the input image
//! the plant presented, the plant takes the scan's output image for the period the scan lasted.
//!
//! The programs are teaching examples, not verified machine programs.

use novo_scene3d::scene::Scene;
use novo_sim::program::{Controller, ParseError, Program, ScanConfig, ScanReport};

use super::actuator::Valve;
use super::bench::{Element, TankStation, ValveEl};
use super::flow::{Diverter, End, FlowEl, Line, Source};
use super::io::{IoImage, Plant};
use super::process::Tank;
use super::scene::{
    BeltGeometry, ConveyorSignals, DoorSignals, TankSignals, conveyor_scene, door_scene, tank_scene,
};

/// Which training plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoKind {
    SortingConveyor,
    TankAndPump,
    SlidingDoor,
    PressStation,
    OvenThermostat,
    OvenPid,
    BottleFiller,
    PickPlace,
    CarPark,
    Lift,
    Mixer,
    PackLine,
    Stacker,
    Heating,
    Palletiser,
    Neutral,
    Robot,
    Custom,
}

impl DemoKind {
    pub const ALL: [DemoKind; 18] = [
        DemoKind::SortingConveyor,
        DemoKind::TankAndPump,
        DemoKind::SlidingDoor,
        DemoKind::PressStation,
        DemoKind::OvenThermostat,
        DemoKind::OvenPid,
        DemoKind::BottleFiller,
        DemoKind::PickPlace,
        DemoKind::CarPark,
        DemoKind::Lift,
        DemoKind::Mixer,
        DemoKind::PackLine,
        DemoKind::Stacker,
        DemoKind::Heating,
        DemoKind::Palletiser,
        DemoKind::Neutral,
        DemoKind::Robot,
        DemoKind::Custom,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DemoKind::SortingConveyor => "Sorting conveyor",
            DemoKind::TankAndPump => "Tank and pump",
            DemoKind::SlidingDoor => "Sliding door",
            DemoKind::PressStation => "Press station",
            DemoKind::OvenThermostat => "Oven",
            DemoKind::OvenPid => "Oven (PID)",
            DemoKind::BottleFiller => "Bottle filler",
            DemoKind::PickPlace => "Pick and place",
            DemoKind::CarPark => "Car park barrier",
            DemoKind::Lift => "Lift",
            DemoKind::Mixer => "Batch mixer",
            DemoKind::PackLine => "Packaging line",
            DemoKind::Stacker => "Stacker lane",
            DemoKind::Heating => "Heating plant",
            DemoKind::Palletiser => "Palletiser",
            DemoKind::Neutral => "Neutralisation tank",
            DemoKind::Robot => "Robot sorter",
            DemoKind::Custom => "Your own plant",
        }
    }

    pub fn build(self) -> Box<dyn Demo> {
        match self {
            DemoKind::SortingConveyor => Box::new(Sorting::new()),
            DemoKind::TankAndPump => Box::new(TankPump::new()),
            DemoKind::SlidingDoor => Box::new(Door::new()),
            DemoKind::PressStation => Box::new(super::cells::Press::new()),
            DemoKind::OvenThermostat => Box::new(super::cells::Oven::new()),
            DemoKind::OvenPid => Box::new(super::cells::Oven::pid()),
            DemoKind::BottleFiller => Box::new(super::bottling::Filler::new()),
            DemoKind::PickPlace => Box::new(super::pickplace::PickPlace::new()),
            DemoKind::CarPark => Box::new(super::carpark::CarPark::new()),
            DemoKind::Lift => Box::new(super::lift::Lift::new()),
            DemoKind::Mixer => Box::new(super::mixer::Mixer::new()),
            DemoKind::PackLine => Box::new(super::packline::PackLine::new()),
            DemoKind::Stacker => Box::new(super::stacker::Stacker::new()),
            DemoKind::Heating => Box::new(super::heating::Heating::new()),
            DemoKind::Palletiser => Box::new(super::palletiser::Palletiser::new()),
            DemoKind::Neutral => Box::new(super::neutral::Neutral::new()),
            DemoKind::Robot => Box::new(super::robot::Robot::new()),
            DemoKind::Custom => Box::new(
                super::custom::Custom::parse(super::custom::SAMPLE).expect("the sample parses"),
            ),
        }
    }
}

/// An operator input a person can press, for the viewer's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operator {
    pub label: &'static str,
    pub address: &'static str,
    /// Springs back when released (a push button) or stays (a switch).
    pub momentary: bool,
}

/// One wired signal for the viewer's legend: name, address, direction, state.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalRow {
    pub name: &'static str,
    pub address: &'static str,
    /// An output of the PLC (a coil, a motor) rather than an input.
    pub output: bool,
    pub on: bool,
}

fn rows(
    spec: &[(&'static str, &'static str, bool)],
    inputs: &IoImage,
    outputs: &IoImage,
) -> Vec<SignalRow> {
    spec.iter()
        .map(|&(name, address, output)| SignalRow {
            name,
            address,
            output,
            on: if output { outputs } else { inputs }.bool_at(address),
        })
        .collect()
}

/// A training plant: the field side of a PLC plus what a viewer needs.
pub trait Demo: Plant {
    fn kind(&self) -> DemoKind;
    /// Structured Text that runs this plant.
    fn program(&self) -> &'static str;
    fn operators(&self) -> &'static [Operator];
    /// Operator inputs at power-up (NC buttons read TRUE while healthy).
    fn operator_defaults(&self) -> IoImage;
    /// The scene of the present state; sensors show the signals in `inputs`, actuators the
    /// `outputs` the PLC wrote.
    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene;
    /// Every wired signal with its state, for the legend beside the picture.
    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow>;
    /// A few live numbers for a status line: name and value text.
    fn status(&self) -> Vec<(String, String)>;
    /// The operator inputs (buttons, switches a person sets) before each step, for a plant on
    /// which a person acts physically: a door opened, a part put in.
    fn operators_changed(&mut self, _operator: &IoImage) {}
    /// The faults a person can plant in this plant, with their present state.
    fn faults(&self) -> Vec<FaultInfo> {
        Vec::new()
    }
    /// Plants (`on`) or clears a fault by the name `faults` lists.
    fn set_fault(&mut self, _name: &str, _on: bool) {}
}

/// A fault a person can plant in a training plant, for the viewer's fault list.
#[derive(Clone, Debug, PartialEq)]
pub struct FaultInfo {
    pub name: &'static str,
    /// What the fault is, and what the PLC will see of it.
    pub hint: &'static str,
    pub on: bool,
}

impl FaultInfo {
    pub fn new(name: &'static str, hint: &'static str, on: bool) -> Self {
        Self { name, hint, on }
    }
}

// ---------------------------------------------------------------- sorting conveyor

const SORTER_ST: &str = "\
(* Sorting conveyor: short products pass, long ones are pushed off at the diverter.
   A long product keeps the eye blocked longer than 0.6 s. Teaching example. *)
PROGRAM Sorter
VAR
    eye     AT %IX0.0 : BOOL;   (* photo-eye over the belt, blocked = TRUE *)
    start   AT %IX0.1 : BOOL;   (* start push button *)
    stop_ok AT %IX0.2 : BOOL;   (* stop push button, NC: TRUE while healthy *)
    belt    AT %QX0.0 : BOOL;   (* belt motor *)
    push    AT %QX0.1 : BOOL;   (* diverter pusher *)
    run     : BOOL;
    pending : BOOL;
    long_seen : TON;
    trig    : R_TRIG;
    wait    : TON;
    pulse   : TP;
    done    : F_TRIG;
    started : R_TRIG;
END_VAR

(* Only a new press of Start runs the belt, never a button already held. *)
started(CLK := start);
run := (started.Q OR run) AND stop_ok;
belt := run;
long_seen(IN := eye AND run, PT := T#600ms);
trig(CLK := long_seen.Q);
IF trig.Q THEN
    pending := TRUE;
END_IF;
(* The long product needs about 3.5 s from the eye to the diverter. *)
wait(IN := pending, PT := T#3500ms);
pulse(IN := wait.Q, PT := T#1s);
push := pulse.Q;
done(CLK := pulse.Q);
IF done.Q THEN
    pending := FALSE;
END_IF;
END_PROGRAM
";

const SORTER_OPS: &[Operator] = &[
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

pub struct Sorting {
    belt: FlowEl,
}

impl Sorting {
    pub fn new() -> Self {
        let mut line = Line::new(&[6.0], End::Sink);
        line.diverters.push(Diverter::new(4.0));
        let mut source = Source::new(3.0, 0.2, 1.0, 0.05);
        source.enable = Some("%QX0.0".into());
        source.every_other_length_m = Some(0.5);
        let belt = FlowEl::new("belt", line)
            .drive("%QX0.0", 0.5, 1.0, 1.0)
            .diverter("%QX0.1")
            .beam(2.0, "%IX0.0")
            .source(source);
        Self { belt }
    }

    pub fn line(&self) -> &Line {
        &self.belt.line
    }
}

impl Default for Sorting {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Sorting {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        self.belt.step(dt_s, outputs, &mut inp);
        inp
    }

    fn reset(&mut self) {
        self.belt.reset();
    }
}

impl Demo for Sorting {
    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 photo-eye", "%IX0.0", false),
                ("S1 start", "%IX0.1", false),
                ("S2 stop (NC)", "%IX0.2", false),
                ("M1 belt motor", "%QX0.0", true),
                ("Y1 pusher", "%QX0.1", true),
            ],
            inputs,
            outputs,
        )
    }

    fn kind(&self) -> DemoKind {
        DemoKind::SortingConveyor
    }

    fn program(&self) -> &'static str {
        SORTER_ST
    }

    fn operators(&self) -> &'static [Operator] {
        SORTER_OPS
    }

    fn operator_defaults(&self) -> IoImage {
        let mut i = IoImage::new();
        i.set_bool("%IX0.2", true);
        i
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let sig = ConveyorSignals {
            eye: inputs.bool_at("%IX0.0"),
            motor: outputs.bool_at("%QX0.0"),
            pusher: outputs.bool_at("%QX0.1"),
        };
        conveyor_scene(&self.belt.line, 2.0, sig, BeltGeometry::default())
    }

    fn status(&self) -> Vec<(String, String)> {
        let c = &self.belt.line.counters;
        vec![
            (
                "On the belt".into(),
                self.belt.line.products().len().to_string(),
            ),
            ("Passed".into(), c.consumed.to_string()),
            ("Pushed off".into(), c.diverted.to_string()),
        ]
    }
}

// ---------------------------------------------------------------- tank and pump

const TANK_ST: &str = "\
(* Tank with a fill pump: fills when the level falls below the low switch, stops at the
   high switch. The outlet opens while the draw-off switch is on. A broken level wire reads
   below zero and trips the alarm. Teaching example. *)
PROGRAM Tank
VAR
    low     AT %IX0.0 : BOOL;   (* TRUE while the level is above the low switch *)
    high    AT %IX0.1 : BOOL;   (* TRUE at the high switch *)
    auto    AT %IX0.3 : BOOL;   (* AUTO switch *)
    draw    AT %IX0.4 : BOOL;   (* draw-off switch *)
    level   AT %IW64  : INT;    (* level, raw counts 0..27648 *)
    pump    AT %QX0.0 : BOOL;
    outlet  AT %QX0.1 : BOOL;
    alarm   AT %QX0.2 : BOOL;
    fill    : BOOL;
    fault   : BOOL;
END_VAR

IF level < 0 THEN
    fault := TRUE;
END_IF;
IF NOT low THEN
    fill := TRUE;
END_IF;
IF high THEN
    fill := FALSE;
END_IF;
pump := fill AND auto AND NOT fault;
outlet := draw;
alarm := fault;
END_PROGRAM
";

const TANK_OPS: &[Operator] = &[
    Operator {
        label: "Auto",
        address: "%IX0.3",
        momentary: false,
    },
    Operator {
        label: "Draw off",
        address: "%IX0.4",
        momentary: false,
    },
];

pub struct TankPump {
    station: TankStation,
    /// Names of the faults planted from the viewer.
    planted: Vec<&'static str>,
}

impl TankPump {
    pub fn new() -> Self {
        // 1 m2, 2 m high; pump 20 L/s; outlet 10 L/s at 1 m of level (q = 0.01 * sqrt(h)).
        let station = TankStation::new(
            "tank",
            Tank::new(1.0, 2.0, 0.01),
            0.02,
            "%QX0.0",
            "%QX0.1",
            "%IX0.0",
            "%IX0.1",
            "%IW64",
        );
        Self {
            station,
            planted: Vec::new(),
        }
    }

    pub fn station(&self) -> &TankStation {
        &self.station
    }

    pub fn station_mut(&mut self) -> &mut TankStation {
        &mut self.station
    }
}

impl Default for TankPump {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for TankPump {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        self.station.step(dt_s, outputs, &mut inp);
        inp
    }

    fn reset(&mut self) {
        self.station.reset();
    }
}

impl Demo for TankPump {
    fn faults(&self) -> Vec<FaultInfo> {
        const LIST: [(&str, &str); 3] = [
            (
                "Low level wire broken",
                "The low switch cable is cut: it reads dry (FALSE) whatever the level",
            ),
            (
                "High level wire broken",
                "The high switch cable is cut: it never reports full",
            ),
            (
                "Level transmitter wire broken",
                "The 4-20 mA loop reads 0 mA, below the 4 mA of an empty tank: the level word is under its range, which a program can tell from a real empty tank",
            ),
        ];
        LIST.iter()
            .map(|(n, h)| FaultInfo::new(n, h, self.planted.contains(n)))
            .collect()
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        let key = match name {
            "Low level wire broken" => "Low level wire broken",
            "High level wire broken" => "High level wire broken",
            "Level transmitter wire broken" => "Level transmitter wire broken",
            _ => return,
        };
        self.planted.retain(|n| *n != key);
        self.station.clear_faults();
        if on {
            self.planted.push(key);
        }
        for n in self.planted.clone() {
            let signal = match n {
                "Low level wire broken" => "low",
                "High level wire broken" => "high",
                _ => "level",
            };
            self.station
                .inject(signal, crate::plant::FieldFault::WireBreak);
        }
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("S1 low level", "%IX0.0", false),
                ("S2 high level", "%IX0.1", false),
                ("S3 auto", "%IX0.3", false),
                ("S4 draw off", "%IX0.4", false),
                ("M1 pump", "%QX0.0", true),
                ("Y1 outlet valve", "%QX0.1", true),
                ("H1 alarm", "%QX0.2", true),
            ],
            inputs,
            outputs,
        )
    }

    fn kind(&self) -> DemoKind {
        DemoKind::TankAndPump
    }

    fn program(&self) -> &'static str {
        TANK_ST
    }

    fn operators(&self) -> &'static [Operator] {
        TANK_OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let sig = TankSignals {
            low: inputs.bool_at("%IX0.0"),
            high: inputs.bool_at("%IX0.1"),
            pump: outputs.bool_at("%QX0.0"),
            outlet: outputs.bool_at("%QX0.1"),
        };
        tank_scene(
            &self.station.tank,
            &self.station.pump,
            &self.station.outlet,
            sig,
        )
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            (
                "Level".into(),
                format!("{:.2} m", self.station.tank.level_m()),
            ),
            (
                "Pump".into(),
                format!("{:.0} %", self.station.pump.speed() * 100.0),
            ),
        ]
    }
}

// ---------------------------------------------------------------- sliding door

const DOOR_ST: &str = "\
(* Sliding door: opens on the request button, stays open 3 s once fully open, then closes.
   The light barrier reopens it while it is closing. Teaching example. *)
PROGRAM Door
VAR
    closed  AT %IX0.0 : BOOL;   (* closed end switch *)
    opened  AT %IX0.1 : BOOL;   (* open end switch *)
    req     AT %IX0.2 : BOOL;   (* request push button *)
    barrier AT %IX0.3 : BOOL;   (* light barrier blocked = TRUE *)
    drive   AT %QX0.0 : BOOL;   (* open command *)
    want    : BOOL;
    hold    : TON;
END_VAR

IF req THEN
    want := TRUE;
END_IF;
hold(IN := opened, PT := T#3s);
IF hold.Q AND NOT barrier THEN
    want := FALSE;
END_IF;
IF barrier AND NOT closed THEN
    want := TRUE;
END_IF;
drive := want;
END_PROGRAM
";

const DOOR_OPS: &[Operator] = &[
    Operator {
        label: "Request",
        address: "%IX0.2",
        momentary: true,
    },
    Operator {
        label: "Person in the way",
        address: "%IX0.3",
        momentary: false,
    },
];

pub struct Door {
    leaf: ValveEl,
    planted: Vec<&'static str>,
}

const DOOR_TRAVEL_MM: f32 = 1000.0;

impl Door {
    pub fn new() -> Self {
        Self {
            leaf: ValveEl::new("door", Valve::new(2.0, 2.0), "%QX0.0", "%IX0.0", "%IX0.1"),
            planted: Vec::new(),
        }
    }

    pub fn position(&self) -> f64 {
        self.leaf.opening()
    }
}

impl Default for Door {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Door {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        self.leaf.step(dt_s, outputs, &mut inp);
        inp
    }

    fn reset(&mut self) {
        self.leaf.reset();
    }
}

impl Demo for Door {
    fn faults(&self) -> Vec<FaultInfo> {
        vec![
            FaultInfo::new(
                "Closed switch wire broken",
                "The closed end switch reads FALSE even with the door shut: a program that waits for it never sees the door closed",
                self.planted.contains(&"Closed switch wire broken"),
            ),
            FaultInfo::new(
                "Open switch stuck on",
                "The open end switch reads TRUE whatever the leaf does: a program stops driving the leaf open too early",
                self.planted.contains(&"Open switch stuck on"),
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        use crate::plant::FieldFault;
        let key = match name {
            "Closed switch wire broken" => "Closed switch wire broken",
            "Open switch stuck on" => "Open switch stuck on",
            _ => return,
        };
        self.planted.retain(|n| *n != key);
        if on {
            self.planted.push(key);
        }
        self.leaf.clear_faults();
        for n in self.planted.clone() {
            if n == "Closed switch wire broken" {
                self.leaf.inject("closed", FieldFault::WireBreak);
            } else {
                self.leaf.inject("open", FieldFault::Stuck(true));
            }
        }
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 closed", "%IX0.0", false),
                ("B2 open", "%IX0.1", false),
                ("S1 request", "%IX0.2", false),
                ("B3 light barrier", "%IX0.3", false),
                ("M1 door drive", "%QX0.0", true),
            ],
            inputs,
            outputs,
        )
    }

    fn kind(&self) -> DemoKind {
        DemoKind::SlidingDoor
    }

    fn program(&self) -> &'static str {
        DOOR_ST
    }

    fn operators(&self) -> &'static [Operator] {
        DOOR_OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let sig = DoorSignals {
            closed: inputs.bool_at("%IX0.0"),
            open: inputs.bool_at("%IX0.1"),
            barrier: inputs.bool_at("%IX0.3"),
            drive: outputs.bool_at("%QX0.0"),
        };
        door_scene(self.leaf.opening(), DOOR_TRAVEL_MM, sig)
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![(
            "Door".into(),
            format!("{:.0} % open", self.leaf.opening() * 100.0),
        )]
    }
}

// ---------------------------------------------------------------- the closed loop

/// A virtual PLC wired to a training plant.
pub struct CoSim {
    pub controller: Controller,
    pub demo: Box<dyn Demo>,
    operator: IoImage,
    plant_inputs: IoImage,
    last_outputs: IoImage,
    time_s: f64,
    steps: u64,
    /// What the plant did, recorded against plant time (empty until channels are added).
    pub trend: super::trend::PlantTrend,
}

impl CoSim {
    /// The demo's own program, running with a 10 ms cyclic task.
    pub fn new(kind: DemoKind) -> Result<CoSim, ParseError> {
        let text = kind.build().program();
        Self::with_program(kind, text)
    }

    /// The plant of `kind` running a program of your own (Structured Text or ladder).
    pub fn with_program(kind: DemoKind, text: &str) -> Result<CoSim, ParseError> {
        Self::with_demo(kind.build(), text)
    }

    /// A plant you built yourself (for instance with a fault set) running `text`.
    pub fn with_demo(demo: Box<dyn Demo>, text: &str) -> Result<CoSim, ParseError> {
        let program = Program::parse(text)?;
        let operator = demo.operator_defaults();
        let mut sim = CoSim {
            controller: Controller::running(program, ScanConfig::cyclic_ms(10)),
            demo,
            operator,
            plant_inputs: IoImage::new(),
            last_outputs: IoImage::new(),
            time_s: 0.0,
            steps: 0,
            trend: super::trend::PlantTrend::for_rows(&[]),
        };
        // The plant presents its start state before the first scan.
        sim.plant_inputs = sim.demo.step(0.0, &IoImage::new());
        sim.trend = super::trend::PlantTrend::for_rows(&sim.signals());
        Ok(sim)
    }

    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Press, release or switch an operator input.
    pub fn set_operator(&mut self, address: &str, value: bool) {
        self.operator.set_bool(address, value);
    }

    /// What the PLC reads this instant: the plant's signals with the operator's on top.
    pub fn inputs(&self) -> IoImage {
        let mut i = self.plant_inputs.clone();
        i.merge(&self.operator);
        i
    }

    pub fn outputs(&self) -> &IoImage {
        &self.last_outputs
    }

    pub fn signals(&self) -> Vec<SignalRow> {
        self.demo.signals(&self.inputs(), &self.last_outputs)
    }

    pub fn scene(&self) -> Scene {
        self.demo.scene(&self.inputs(), &self.last_outputs)
    }

    /// One scan and the plant for as long as the scan's period lasted.
    pub fn step(&mut self) -> ScanReport {
        self.demo.operators_changed(&self.operator);
        let report = self.controller.scan(&self.inputs().to_sim());
        self.last_outputs = IoImage::from_sim(&report.outputs);
        let dt = report.period_us as f64 / 1e6;
        self.plant_inputs = self.demo.step(dt, &self.last_outputs);
        self.time_s += dt;
        self.steps += 1;
        self.record_trend();
        report
    }

    /// How many steps the plant has had, for the picture's revision counter.
    pub fn revision(&self) -> u64 {
        self.steps
    }

    /// The plant on its own, for a controller that lives outside: the plant runs for `dt`
    /// seconds with `outputs` from that controller (in steps of at most 10 ms, as it runs under
    /// [`CoSim::step`]). The program and the controller in this value are not used.
    pub fn step_with(&mut self, dt: f64, outputs: &IoImage) {
        self.demo.operators_changed(&self.operator);
        const SLICE: f64 = 0.01;
        self.last_outputs = outputs.clone();
        let mut left = dt.max(0.0);
        while left > 1e-12 {
            let slice = left.min(SLICE);
            self.plant_inputs = self.demo.step(slice, outputs);
            self.time_s += slice;
            self.steps += 1;
            left -= slice;
        }
        self.record_trend();
    }

    fn record_trend(&mut self) {
        if !self.trend.channels.is_empty() {
            let inputs = self.inputs();
            self.trend.record(self.time_s, &inputs, &self.last_outputs);
        }
    }

    /// What an outside controller must be given: every signal the plant makes, and an operator
    /// input only while it differs from its power-up level, so that a push button drawn on the
    /// same address still works the rest of the time.
    pub fn bound_inputs(&self) -> IoImage {
        let mut image = self.plant_inputs.clone();
        let defaults = self.demo.operator_defaults();
        for (address, value) in self.operator.iter() {
            if defaults.get(address) != Some(value) {
                image.set(address, value);
            }
        }
        image
    }

    pub fn advance(&mut self, seconds: f64) {
        let until = self.time_s + seconds;
        while self.time_s < until - 1e-9 {
            self.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(sim: &mut CoSim, address: &str, seconds: f64) {
        sim.set_operator(address, true);
        sim.advance(seconds);
        sim.set_operator(address, false);
    }

    #[test]
    fn a_controller_outside_the_value_runs_the_plant_like_the_built_in_one() {
        // The drawing's PLC is such an outside controller: it scans on the inputs
        // `bound_inputs` gives and the plant steps with what it wrote. Same program, same
        // 10 ms period, so the products pushed off and passed must match the 75 s run of the
        // built-in loop (11 and 11).
        let mut outside = CoSim::new(DemoKind::SortingConveyor).unwrap();
        let mut controller = Controller::running(
            Program::parse(DemoKind::SortingConveyor.build().program()).unwrap(),
            ScanConfig::cyclic_ms(10),
        );
        let mut t = 0.0;
        while t < 75.0 - 1e-9 {
            // Start pressed from 0.5 s to 0.6 s.
            outside.set_operator("%IX0.1", (0.5..0.6).contains(&t));
            let mut inputs = outside.demo.operator_defaults();
            inputs.merge(&outside.bound_inputs());
            let report = controller.scan(&inputs.to_sim());
            let dt = report.period_us as f64 / 1e6;
            outside.step_with(dt, &IoImage::from_sim(&report.outputs));
            t += dt;
        }
        let status = outside.demo.status();
        assert_eq!(status[2].0, "Pushed off");
        assert_eq!(status[2].1, "11");
        assert_eq!(status[1].0, "Passed");
        assert_eq!(status[1].1, "11");
    }

    #[test]
    fn bound_inputs_leave_an_operator_at_rest_alone() {
        let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
        // Stop is NC and reads TRUE at rest, start is FALSE at rest: neither is handed over.
        assert!(sim.bound_inputs().get("%IX0.1").is_none());
        assert!(sim.bound_inputs().get("%IX0.2").is_none());
        sim.set_operator("%IX0.1", true);
        assert!(sim.bound_inputs().bool_at("%IX0.1"));
        sim.set_operator("%IX0.2", false);
        assert!(!sim.bound_inputs().bool_at("%IX0.2"));
        assert!(sim.bound_inputs().get("%IX0.2").is_some());
        // The photo-eye is the plant's own signal and is always handed over.
        assert!(sim.bound_inputs().get("%IX0.0").is_some());
    }

    #[test]
    fn every_demo_program_parses() {
        for kind in DemoKind::ALL {
            CoSim::new(kind).unwrap_or_else(|e| panic!("{}: {e}", kind.title()));
        }
    }

    #[test]
    fn a_held_start_does_not_run_a_stopped_belt_again() {
        for kind in [DemoKind::SortingConveyor, DemoKind::BottleFiller] {
            let belt = |sim: &CoSim| sim.outputs().bool_at("%QX0.0");
            let mut sim = CoSim::new(kind).unwrap();
            sim.set_operator("%IX0.1", true);
            sim.advance(0.2);
            assert!(belt(&sim), "{kind:?}: a press of Start runs");
            sim.set_operator("%IX0.2", false);
            sim.advance(0.2);
            sim.set_operator("%IX0.2", true);
            sim.advance(0.5);
            assert!(!belt(&sim), "{kind:?}: the held Start ran it again");
            sim.set_operator("%IX0.1", false);
            sim.advance(0.1);
            press(&mut sim, "%IX0.1", 0.2);
            assert!(belt(&sim), "{kind:?}: a new press runs");
        }
    }

    #[test]
    fn sorter_pushes_off_every_long_product_and_passes_every_short_one() {
        // Start at 0.5 s. A product every 3 s from then on, alternating 0.2 m (odd ids) and
        // 0.5 m (even ids). A long one is blocked at the eye for 1.0 s, longer than the 0.6 s the
        // program waits, so it is pushed at 4 m. Longs spawn at 3.5 + 6j s and reach the pusher
        // about 9 s later, so by 75 s: j = 0..=10, 11 products. Shorts spawn at 0.5 + 6j and leave
        // the 6 m belt 12.9 s later: j = 0..=10, 11 products.
        let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX0.1", 0.1);
        sim.advance(75.0 - 0.6);
        let line = {
            let sorting = sim.demo.status();
            assert_eq!(sorting[2].0, "Pushed off");
            sorting
        };
        assert_eq!(line[2].1, "11");
        assert_eq!(line[1].1, "11");
    }

    #[test]
    fn sorter_stops_when_the_stop_button_is_pressed() {
        let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
        press(&mut sim, "%IX0.1", 0.1);
        sim.advance(5.0);
        assert!(sim.outputs().bool_at("%QX0.0"));
        press(&mut sim, "%IX0.2", 0.1); // not pressed = TRUE; pressing sets it TRUE too
        // The stop button is NC: pressing it opens the contact, the input reads FALSE.
        sim.set_operator("%IX0.2", false);
        sim.advance(0.1);
        assert!(!sim.outputs().bool_at("%QX0.0"));
    }

    #[test]
    fn stopped_cpu_means_a_stopped_plant() {
        let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
        press(&mut sim, "%IX0.1", 0.1);
        sim.advance(2.0);
        sim.controller.stop();
        sim.advance(0.1);
        assert!(!sim.outputs().bool_at("%QX0.0"), "outputs go off in STOP");
    }

    #[test]
    fn tank_cycles_between_the_low_and_high_switch() {
        let mut sim = CoSim::new(DemoKind::TankAndPump).unwrap();
        sim.set_operator("%IX0.3", true); // AUTO
        sim.set_operator("%IX0.4", true); // draw off
        let mut starts = 0;
        let mut was = false;
        let (mut lo, mut hi) = (f64::MAX, 0.0_f64);
        for _ in 0..(20 * 60 * 100) {
            sim.step();
            let pump = sim.outputs().bool_at("%QX0.0");
            if pump && !was {
                starts += 1;
            }
            was = pump;
            if sim.time_s() > 300.0 {
                let level: f64 = sim.demo.status()[0]
                    .1
                    .trim_end_matches(" m")
                    .parse()
                    .unwrap();
                lo = lo.min(level);
                hi = hi.max(level);
            }
        }
        assert!(starts >= 3, "{starts} pump starts in 20 minutes");
        // Switches at 0.4 m and 1.6 m; the pump runs up/down and the outlet draws 10 L/s.
        assert!(lo > 0.3 && hi < 1.75, "level band {lo}..{hi}");
    }

    #[test]
    fn a_broken_level_wire_trips_the_alarm_and_stops_the_pump() {
        let mut sim = CoSim::new(DemoKind::TankAndPump).unwrap();
        sim.set_operator("%IX0.3", true);
        sim.advance(2.0);
        assert!(sim.outputs().bool_at("%QX0.0"), "empty tank: pump runs");
        let mut tank = TankPump::new();
        // Same wire fault through the plant interface.
        assert!(
            tank.station_mut()
                .inject("level", crate::plant::FieldFault::WireBreak)
        );
        sim.demo = Box::new(tank);
        sim.advance(0.1);
        assert!(sim.outputs().bool_at("%QX0.2"), "alarm");
        assert!(!sim.outputs().bool_at("%QX0.0"), "pump off");
    }

    #[test]
    fn door_opens_holds_three_seconds_and_closes() {
        // Valve: 2 s open, 2 s close. Request at 0, fully open at 2.0 s, hold 3 s, closing from
        // about 5.0 s, closed at about 7.0 s.
        let mut sim = CoSim::new(DemoKind::SlidingDoor).unwrap();
        press(&mut sim, "%IX0.2", 0.05);
        sim.advance(1.0);
        let half = sim.demo.status()[0].1.clone();
        assert!(half.starts_with("4") || half.starts_with("5"), "{half}");
        sim.advance(1.5); // t = 2.55
        assert_eq!(sim.demo.status()[0].1, "100 % open");
        sim.advance(2.0); // t = 4.55: still holding
        assert_eq!(sim.demo.status()[0].1, "100 % open");
        sim.advance(1.0); // t = 5.55: closing
        assert_ne!(sim.demo.status()[0].1, "100 % open");
        sim.advance(2.0); // t = 7.55
        assert_eq!(sim.demo.status()[0].1, "0 % open");
    }

    #[test]
    fn the_barrier_reopens_a_closing_door() {
        let mut sim = CoSim::new(DemoKind::SlidingDoor).unwrap();
        press(&mut sim, "%IX0.2", 0.05);
        sim.advance(5.5); // closing
        sim.set_operator("%IX0.3", true);
        sim.advance(3.0);
        assert_eq!(sim.demo.status()[0].1, "100 % open");
        sim.set_operator("%IX0.3", false);
        sim.advance(6.0);
        assert_eq!(sim.demo.status()[0].1, "0 % open");
    }

    #[test]
    fn scenes_show_the_signals_the_plc_reads() {
        let mut sim = CoSim::new(DemoKind::SlidingDoor).unwrap();
        let closed = sim.scene();
        let sw = |s: &Scene| {
            s.items
                .iter()
                .find(|i| i.id.raw == crate::plant::scene::raw::SWITCH)
                .and_then(|i| i.tint)
        };
        // Closed end switch is on while the door is shut, off once it moves.
        assert_eq!(sw(&closed), Some(crate::plant::scene::colour::LIT));
        press(&mut sim, "%IX0.2", 0.05);
        sim.advance(1.0);
        assert_eq!(sw(&sim.scene()), Some(crate::plant::scene::colour::DARK));
    }

    #[test]
    fn the_legend_lists_every_wired_signal_with_its_state() {
        let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
        press(&mut sim, "%IX0.1", 0.1);
        sim.advance(1.0);
        let rows = sim.signals();
        let motor = rows.iter().find(|r| r.address == "%QX0.0").unwrap();
        assert!(motor.on && motor.output);
        let stop = rows.iter().find(|r| r.address == "%IX0.2").unwrap();
        assert!(stop.on, "NC stop reads TRUE while healthy");
        for kind in DemoKind::ALL {
            let sim = CoSim::new(kind).unwrap();
            assert!(sim.signals().len() >= 5);
        }
    }

    #[test]
    fn the_closed_loop_is_deterministic() {
        let run = || {
            let mut sim = CoSim::new(DemoKind::SortingConveyor).unwrap();
            press(&mut sim, "%IX0.1", 0.1);
            sim.advance(40.0);
            (sim.demo.status(), sim.controller.state_hash())
        };
        assert_eq!(run(), run());
    }
}

#[cfg(test)]
mod hold_tests {
    use super::*;

    /// One press must start one action: every plant, every momentary button, after the other buttons were pressed once.
    #[test]
    fn a_button_held_for_two_seconds_does_the_same_as_a_press() {
        for kind in DemoKind::ALL {
            if kind == DemoKind::Custom {
                continue;
            }
            let ops: Vec<Operator> = kind.build().operators().to_vec();
            for op in ops.iter().filter(|o| o.momentary) {
                // A button is pressed against its rest value: a normally closed one reads TRUE at rest.
                let rest = |address: &str| kind.build().operator_defaults().bool_at(address);
                let run = |hold: f64| {
                    let mut sim = CoSim::new(kind).unwrap();
                    sim.advance(1.0);
                    for other in ops.iter().filter(|o| o.momentary) {
                        sim.set_operator(other.address, !rest(other.address));
                        sim.advance(0.2);
                        sim.set_operator(other.address, rest(other.address));
                        sim.advance(3.0);
                    }
                    sim.set_operator(op.address, !rest(op.address));
                    sim.advance(hold);
                    sim.set_operator(op.address, rest(op.address));
                    sim.advance(240.0 - hold);
                    sim.demo.status()
                };
                let (a, b) = (run(0.2), run(2.0));
                assert_eq!(
                    a, b,
                    "{kind:?}: {} acts differently when it is held for 2 s than when it is pressed",
                    op.label
                );
            }
        }
    }
}
