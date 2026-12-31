//! Two more training plants: a pneumatic press station and an oven with a thermostat.
//!
//! Both are driven by a program of your own on the virtual PLC (or on the drawing's PLC) and
//! have a 3D picture. The oven is a lumped heat balance, the press a cylinder with travel times;
//! the tests check both against hand calculations.

use novo_scene3d::scene::{ItemKind, Scene};

use super::actuator::{Cylinder, CylinderDrive};
use super::bench::{CylinderEl, Element};
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::process::Lag;
use super::scene::{Builder, colour, lit, on_off, signal_label};
use super::sensor::{Transmitter, counts_from_ma};

pub(super) fn rows(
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

// ------------------------------------------------------------------------ press station

const PRESS_ST: &str = "\
(* Press station: Start presses the part that is in the press. The cylinder extends until the
   front switch, holds 1 s, then retracts to the back switch. Teaching example. *)
PROGRAM Press
VAR
    back    AT %IX0.0 : BOOL;   (* cylinder back switch *)
    front   AT %IX0.1 : BOOL;   (* cylinder front switch *)
    part    AT %IX0.2 : BOOL;   (* part in the press *)
    start   AT %IX0.3 : BOOL;   (* start push button *)
    ext     AT %QX0.0 : BOOL;   (* extend solenoid *)
    ret     AT %QX0.1 : BOOL;   (* retract solenoid *)
    step    : INT;
    holding : BOOL;
    hold    : TON;
END_VAR

IF step = 0 AND start AND part AND back THEN
    step := 1;
END_IF;
IF step = 1 AND front THEN
    step := 2;
END_IF;
holding := step = 2;
hold(IN := holding, PT := T#1s);
IF step = 2 AND hold.Q THEN
    step := 3;
END_IF;
IF step = 3 AND back THEN
    step := 0;
END_IF;
ext := step = 1 OR step = 2;
ret := step = 3;
END_PROGRAM
";

const PRESS_OPS: &[Operator] = &[
    Operator {
        label: "Place part",
        address: "%IX0.4",
        momentary: true,
    },
    Operator {
        label: "Start",
        address: "%IX0.3",
        momentary: true,
    },
];

/// Stroke times of the press cylinder, s.
const PRESS_EXTEND_S: f64 = 0.6;
const PRESS_RETRACT_S: f64 = 0.5;

/// A double-acting cylinder that presses a part on a table.
pub struct Press {
    cylinder: CylinderEl,
    planted: Vec<&'static str>,
    part: bool,
    pressed: bool,
    cycles: u32,
    place_was_down: bool,
}

impl Press {
    pub fn new() -> Self {
        Self {
            cylinder: CylinderEl::new(
                "press",
                Cylinder::new(CylinderDrive::DoubleActing, PRESS_EXTEND_S, PRESS_RETRACT_S),
                "%QX0.0",
                Some("%QX0.1"),
                "%IX0.0",
                "%IX0.1",
            ),
            planted: Vec::new(),
            part: false,
            pressed: false,
            cycles: 0,
            place_was_down: false,
        }
    }

    pub fn cycles(&self) -> u32 {
        self.cycles
    }

    pub fn position(&self) -> f64 {
        self.cylinder.cylinder.position()
    }
}

impl Default for Press {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Press {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        self.cylinder.step(dt_s, outputs, &mut inp);
        let cyl = &self.cylinder.cylinder;
        if self.part && cyl.front_switch() {
            self.pressed = true;
        }
        // The pressed part is taken out once the ram is back.
        if self.pressed && cyl.back_switch() {
            self.part = false;
            self.pressed = false;
            self.cycles += 1;
        }
        inp.set_bool("%IX0.2", self.part);
        inp
    }

    fn reset(&mut self) {
        self.cylinder.reset();
        self.part = false;
        self.pressed = false;
        self.cycles = 0;
    }
}

const PR_BASE: u64 = 800;
const PR_POST: u64 = 801;
const PR_BEAM: u64 = 803;
const PR_BODY: u64 = 804;
const PR_ROD: u64 = 805;
const PR_PLATE: u64 = 806;
const PR_PART: u64 = 807;
const PR_BACK: u64 = 808;
const PR_FRONT: u64 = 809;
const PR_EYE: u64 = 810;
const PR_BUTTON: u64 = 811;

/// Height of the table top and of a part before and after pressing, mm.
const TABLE_Z: f32 = 100.0;
const PART_H: f32 = 60.0;
const PRESSED_H: f32 = 25.0;
const RAM_TOP_Z: f32 = 420.0;

impl Demo for Press {
    fn kind(&self) -> DemoKind {
        DemoKind::PressStation
    }

    fn program(&self) -> &'static str {
        PRESS_ST
    }

    fn operators(&self) -> &'static [Operator] {
        PRESS_OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![
            FaultInfo::new(
                "Back switch wire broken",
                "The back end switch reads FALSE even when the press is up: a program that waits for it never starts a stroke",
                self.planted.contains(&"Back switch wire broken"),
            ),
            FaultInfo::new(
                "Front switch stuck on",
                "The front end switch reads TRUE whatever the press does. The sample program holds the press for 1 s and still presses; a program that lets go on the switch releases at once and the part is not pressed",
                self.planted.contains(&"Front switch stuck on"),
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        use crate::plant::FieldFault;
        let key = match name {
            "Back switch wire broken" => "Back switch wire broken",
            "Front switch stuck on" => "Front switch stuck on",
            _ => return,
        };
        self.planted.retain(|n| *n != key);
        if on {
            self.planted.push(key);
        }
        self.cylinder.clear_faults();
        for n in self.planted.clone() {
            if n == "Back switch wire broken" {
                self.cylinder.inject("back", FieldFault::WireBreak);
            } else {
                self.cylinder.inject("front", FieldFault::Stuck(true));
            }
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX0.4");
        if down && !self.place_was_down && !self.part {
            self.part = true;
            self.pressed = false;
        }
        self.place_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 back", "%IX0.0", false),
                ("B2 front", "%IX0.1", false),
                ("B3 part", "%IX0.2", false),
                ("S1 start", "%IX0.3", false),
                ("Y1 extend", "%QX0.0", true),
                ("Y2 retract", "%QX0.1", true),
            ],
            inputs,
            outputs,
        )
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let pos = self.position() as f32;
        let ram_bottom = RAM_TOP_Z - 80.0 - pos * (RAM_TOP_Z - 80.0 - (TABLE_Z + PRESSED_H));
        // The part is squashed by the ram as it comes down.
        let part_h = if self.pressed {
            PRESSED_H
        } else {
            (ram_bottom - TABLE_Z).clamp(PRESSED_H, PART_H)
        };
        let mut b = Builder::new(1400.0, 1000.0);
        b.bx(
            ItemKind::Other,
            PR_BASE,
            (0.0, 0.0, 0.0),
            (1200.0, 700.0, TABLE_Z),
            colour::STEEL_DARK,
            None,
        );
        for (n, x) in [-520.0_f32, 520.0].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                PR_POST + n as u64,
                (x, 250.0, TABLE_Z),
                (100.0, 100.0, 850.0),
                colour::STEEL,
                None,
            );
        }
        b.bx(
            ItemKind::Other,
            PR_BEAM,
            (0.0, 250.0, TABLE_Z + 850.0),
            (1140.0, 140.0, 120.0),
            colour::STEEL,
            None,
        );
        // Cylinder body hangs under the beam; rod and ram plate follow the position.
        b.bx(
            ItemKind::Device,
            PR_BODY,
            (0.0, 250.0, RAM_TOP_Z + 160.0),
            (150.0, 150.0, 520.0),
            lit(outputs.bool_at("%QX0.0") || outputs.bool_at("%QX0.1")),
            Some(signal_label(
                "Y1/Y2 cylinder",
                "%QX0.0/1",
                if outputs.bool_at("%QX0.0") {
                    "EXTENDING"
                } else if outputs.bool_at("%QX0.1") {
                    "RETRACTING"
                } else {
                    "holding"
                },
            )),
        );
        b.bx(
            ItemKind::Other,
            PR_ROD,
            (0.0, 250.0, ram_bottom + 40.0),
            (
                50.0,
                50.0,
                (RAM_TOP_Z + 160.0 - ram_bottom - 40.0).max(10.0),
            ),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Other,
            PR_PLATE,
            (0.0, 250.0, ram_bottom),
            (300.0, 300.0, 40.0),
            colour::PUSH_OUT,
            None,
        );
        b.bx(
            ItemKind::Other,
            PR_PART,
            (0.0, 250.0, TABLE_Z),
            (200.0, 200.0, part_h),
            colour::SHORT_PRODUCT,
            None,
        );
        // The part box is only drawn while a part is in the press.
        if !self.part {
            b.scene.items.pop();
        }
        // End switches on a rail beside the cylinder and the part sensor on the table.
        b.bx(
            ItemKind::Device,
            PR_BACK,
            (-250.0, 250.0, RAM_TOP_Z + 380.0),
            (110.0, 60.0, 60.0),
            lit(inputs.bool_at("%IX0.0")),
            Some(signal_label(
                "B1 back",
                "%IX0.0",
                if inputs.bool_at("%IX0.0") {
                    "ON"
                } else {
                    "off"
                },
            )),
        );
        b.bx(
            ItemKind::Device,
            PR_FRONT,
            (-250.0, 250.0, TABLE_Z + 220.0),
            (110.0, 60.0, 60.0),
            lit(inputs.bool_at("%IX0.1")),
            Some(signal_label(
                "B2 front",
                "%IX0.1",
                if inputs.bool_at("%IX0.1") {
                    "ON"
                } else {
                    "off"
                },
            )),
        );
        b.bx(
            ItemKind::Device,
            PR_EYE,
            (330.0, 250.0, TABLE_Z),
            (110.0, 80.0, 80.0),
            lit(inputs.bool_at("%IX0.2")),
            Some(signal_label(
                "B3 part",
                "%IX0.2",
                if inputs.bool_at("%IX0.2") {
                    "ON"
                } else {
                    "off"
                },
            )),
        );
        b.bx(
            ItemKind::Device,
            PR_BUTTON,
            (-420.0, -250.0, TABLE_Z),
            (140.0, 140.0, 140.0),
            lit(inputs.bool_at("%IX0.3")),
            Some(signal_label(
                "S1 start",
                "%IX0.3",
                if inputs.bool_at("%IX0.3") {
                    "PRESSED"
                } else {
                    "off"
                },
            )),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            (
                "Ram".into(),
                format!("{:.0} % out", self.position() * 100.0),
            ),
            ("Parts pressed".into(), self.cycles.to_string()),
        ]
    }
}

// ------------------------------------------------------------------------------- oven

const OVEN_ST: &str = "\
(* Oven with a thermostat: the heater switches on below 78 C and off above 82 C (80 C with 2 K
   either way). The door switch stops the heater. A broken temperature wire reads below zero and
   trips the alarm until AUTO is switched off. Teaching example. *)
PROGRAM Oven
VAR
    auto    AT %IX0.0 : BOOL;   (* AUTO switch *)
    door    AT %IX0.1 : BOOL;   (* door open switch *)
    temp    AT %IW64  : INT;    (* temperature, raw counts 0..27648 = 0..200 C *)
    heater  AT %QX0.0 : BOOL;
    alarm   AT %QX0.1 : BOOL;
    want    : BOOL;
    fault   : BOOL;
END_VAR

IF temp < 0 THEN
    fault := TRUE;
END_IF;
IF NOT auto THEN
    fault := FALSE;
END_IF;
IF temp < 10783 THEN
    want := TRUE;
END_IF;
IF temp > 11336 THEN
    want := FALSE;
END_IF;
heater := want AND auto AND NOT door AND NOT fault;
alarm := fault;
END_PROGRAM
";

const OVEN_OPS: &[Operator] = &[
    Operator {
        label: "Auto",
        address: "%IX0.0",
        momentary: false,
    },
    Operator {
        label: "Door open",
        address: "%IX0.1",
        momentary: false,
    },
];

pub const OVEN_AMBIENT_C: f64 = 20.0;
/// Heater power, W.
pub const OVEN_HEATER_W: f64 = 1500.0;
/// Heat capacity of the oven and its load, J/K.
pub const OVEN_CAPACITY_J_K: f64 = 2250.0;
/// Heat loss to the room per kelvin above ambient, door closed and open, W/K.
pub const OVEN_LOSS_CLOSED_W_K: f64 = 15.0;
pub const OVEN_LOSS_OPEN_W_K: f64 = 30.0;
/// Transport delay between the heater and the probe, s.
pub const OVEN_DEAD_S: f64 = 5.0;
const OVEN_PID_ST: &str = "\
(* Oven with a PI controller on a power controller (%QW64, 0..27648 counts = 0..100 %).
   Tuned by the lambda method for the oven's model (gain 100 K per full power, time constant 150 s,
   delay 5 s): Ti = 150 s, Kc = 150 / (100 (30 + 5)) = 0.0429 per K, so the closed loop is
   about as quick as 30 s plus the delay. The scan is 10 ms. The integral stops growing while the
   output is at a limit (anti-windup). Teaching example. *)
PROGRAM OvenPid
VAR
    auto    AT %IX0.0 : BOOL;   (* AUTO switch *)
    door    AT %IX0.1 : BOOL;   (* door open: a disturbance, the program does not look at it *)
    high    AT %IX0.2 : BOOL;   (* setpoint switch: 80 C, or 85 C when on *)
    temp    AT %IW64  : INT;    (* temperature, raw counts 0..27648 = 0..200 C *)
    power   AT %QW64  : INT;    (* heater power, raw counts 0..27648 *)
    pv      : REAL;
    sp      : REAL;
    err     : REAL;
    integ   : REAL;
    u       : REAL;
END_VAR

pv := INT_TO_REAL(temp) * 200.0 / 27648.0;
IF high THEN
    sp := 85.0;
ELSE
    sp := 80.0;
END_IF;
err := sp - pv;
u := 0.042857 * (err + integ / 150.0);
IF auto AND temp >= 0 THEN
    IF (u < 1.0 OR err < 0.0) AND (u > 0.0 OR err > 0.0) THEN
        integ := integ + err * 0.01;
    END_IF;
    u := 0.042857 * (err + integ / 150.0);
ELSE
    integ := 0.0;
    u := 0.0;
END_IF;
IF u > 1.0 THEN
    u := 1.0;
END_IF;
IF u < 0.0 THEN
    u := 0.0;
END_IF;
power := REAL_TO_INT(u * 27648.0);
END_PROGRAM
";

const OVEN_PID_OPS: &[Operator] = &[
    Operator {
        label: "Auto",
        address: "%IX0.0",
        momentary: false,
    },
    Operator {
        label: "Door open",
        address: "%IX0.1",
        momentary: false,
    },
    Operator {
        label: "Setpoint 85 °C",
        address: "%IX0.2",
        momentary: false,
    },
];

/// The probe measures 0..200 C.
pub const OVEN_RANGE_C: f64 = 200.0;

/// A lumped heat balance `C dT/dt = P - h (T - Tamb)`: the temperature rise above ambient is a
/// first-order lag of gain `P/h` and time constant `C/h`, with a transport delay to the probe. An
/// open door doubles `h`.
pub struct Oven {
    lag: Lag,
    door_open: bool,
    /// Heater power as a fraction of full power, `0..=1`.
    power: f64,
    /// A power controller on an analog output (`%QW64`, 0..27648 counts) instead of a contactor.
    analog: bool,
    /// The setpoint switch of the PID demo (shown in the status line).
    high_setpoint: bool,
    probe: Transmitter,
}

impl Oven {
    pub fn new() -> Self {
        Self {
            lag: Lag::new(
                OVEN_HEATER_W / OVEN_LOSS_CLOSED_W_K,
                OVEN_CAPACITY_J_K / OVEN_LOSS_CLOSED_W_K,
                OVEN_DEAD_S,
            ),
            door_open: false,
            power: 0.0,
            analog: false,
            high_setpoint: false,
            probe: Transmitter::new(0.0, OVEN_RANGE_C, 7),
        }
    }

    /// The same oven with the heater on a power controller, for a PID program.
    pub fn pid() -> Self {
        Self {
            analog: true,
            ..Self::new()
        }
    }

    /// Heater power now, `0..=1`.
    pub fn power(&self) -> f64 {
        self.power
    }

    pub fn temperature_c(&self) -> f64 {
        OVEN_AMBIENT_C + self.lag.output()
    }
}

impl Default for Oven {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Oven {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        self.power = if self.analog {
            (outputs.get("%QW64").map_or(0.0, IoValue::as_real) / 27_648.0).clamp(0.0, 1.0)
        } else if outputs.bool_at("%QX0.0") {
            1.0
        } else {
            0.0
        };
        let loss = if self.door_open {
            OVEN_LOSS_OPEN_W_K
        } else {
            OVEN_LOSS_CLOSED_W_K
        };
        self.lag.gain = OVEN_HEATER_W / loss;
        self.lag.tau_s = OVEN_CAPACITY_J_K / loss;
        self.lag.step(dt_s, self.power);
        let mut inp = IoImage::new();
        let ma = self.probe.current_ma(self.temperature_c());
        inp.set("%IW64", IoValue::Int(counts_from_ma(ma)));
        inp
    }

    fn reset(&mut self) {
        self.lag.reset(0.0);
        self.power = 0.0;
    }
}

const OV_BODY: u64 = 700;
const OV_DOOR: u64 = 701;
const OV_COIL: u64 = 702;
const OV_LEG: u64 = 740;
const OV_TUBE: u64 = 720;
const OV_MERCURY: u64 = 721;
const OV_SWITCH: u64 = 722;
const OV_HEATER: u64 = 723;
const OV_LAMP: u64 = 724;

impl Demo for Oven {
    fn kind(&self) -> DemoKind {
        if self.analog {
            DemoKind::OvenPid
        } else {
            DemoKind::OvenThermostat
        }
    }

    fn program(&self) -> &'static str {
        if self.analog { OVEN_PID_ST } else { OVEN_ST }
    }

    fn operators(&self) -> &'static [Operator] {
        if self.analog { OVEN_PID_OPS } else { OVEN_OPS }
    }

    fn operator_defaults(&self) -> IoImage {
        let mut i = IoImage::new();
        i.set_bool("%IX0.0", true);
        i
    }

    fn faults(&self) -> Vec<FaultInfo> {
        use crate::plant::FieldFault;
        vec![
            FaultInfo::new(
                "Probe wire broken",
                "The temperature probe reads below zero: the program must trip its alarm and never heat",
                self.probe.fault() == Some(FieldFault::WireBreak),
            ),
            FaultInfo::new(
                "Probe noise",
                "The temperature reading jitters by 3 degrees: a thermostat or PI loop must not chatter",
                matches!(self.probe.fault(), Some(FieldFault::Noise { .. })),
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        use crate::plant::FieldFault;
        let fault = match name {
            "Probe wire broken" => FieldFault::WireBreak,
            "Probe noise" => FieldFault::Noise { amplitude: 3.0 },
            _ => return,
        };
        if on {
            self.probe.inject(fault);
        } else {
            self.probe.clear_fault();
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        self.door_open = operator.bool_at("%IX0.1");
        self.high_setpoint = operator.bool_at("%IX0.2");
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = if self.analog {
            let mut r = rows(
                &[
                    ("S1 auto", "%IX0.0", false),
                    ("S2 door open", "%IX0.1", false),
                    ("S3 setpoint 85 C", "%IX0.2", false),
                ],
                inputs,
                outputs,
            );
            r.push(SignalRow {
                name: "E1 heater power",
                address: "%QW64",
                output: true,
                on: self.power > 0.0,
            });
            r
        } else {
            rows(
                &[
                    ("S1 auto", "%IX0.0", false),
                    ("S2 door open", "%IX0.1", false),
                    ("E1 heater", "%QX0.0", true),
                    ("H1 alarm", "%QX0.1", true),
                ],
                inputs,
                outputs,
            )
        };
        r.push(SignalRow {
            name: "B1 temperature",
            address: "%IW64",
            output: false,
            on: inputs.get("%IW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let heater = self.power > 0.0;
        let alarm = outputs.bool_at("%QX0.1");
        let t = self.temperature_c();
        let mut b = Builder::new(2000.0, 1200.0);
        // Four legs and the body.
        for (n, (sx, sy)) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            b.bx(
                ItemKind::Other,
                OV_LEG + n as u64,
                (sx * 450.0, sy * 280.0, 0.0),
                (70.0, 70.0, 250.0),
                colour::STEEL_DARK,
                None,
            );
        }
        let warm = ((t - OVEN_AMBIENT_C) / 100.0).clamp(0.0, 1.0) as f32;
        let body_tint = [
            (150.0 + 90.0 * warm) as u8,
            (156.0 - 40.0 * warm) as u8,
            (166.0 - 80.0 * warm) as u8,
        ];
        // The chamber is open at the front behind a glass door, so the coils can be seen: back,
        // two sides, floor and a top that carries the label.
        let (w, d, h, z0, wall) = (1000.0_f32, 650.0_f32, 700.0_f32, 250.0_f32, 50.0_f32);
        b.bx(
            ItemKind::Other,
            OV_BODY + 10,
            (0.0, d / 2.0 - wall / 2.0, z0),
            (w, wall, h),
            body_tint,
            None,
        );
        for (n, x) in [-(w / 2.0 - wall / 2.0), w / 2.0 - wall / 2.0]
            .into_iter()
            .enumerate()
        {
            b.bx(
                ItemKind::Other,
                OV_BODY + 11 + n as u64,
                (x, 0.0, z0),
                (wall, d, h),
                body_tint,
                None,
            );
        }
        b.bx(
            ItemKind::Other,
            OV_BODY + 13,
            (0.0, 0.0, z0),
            (w, d, wall),
            body_tint,
            None,
        );
        b.bx(
            ItemKind::Device,
            OV_BODY,
            (0.0, 0.0, z0 + h - wall),
            (w, d, wall),
            body_tint,
            Some(format!("Oven {t:.0} °C")),
        );
        // Heating coils on the floor of the chamber, glowing while the heater is on.
        for n in 0..3 {
            b.bx(
                ItemKind::Device,
                if n == 0 { OV_HEATER } else { OV_COIL + n },
                (0.0, -150.0 + 150.0 * n as f32, 330.0),
                (800.0, 40.0, 40.0),
                // The coils glow from dark brown to orange with the power.
                [
                    (90.0 + 165.0 * self.power as f32) as u8,
                    (60.0 + 60.0 * self.power as f32) as u8,
                    (50.0 - 20.0 * self.power as f32) as u8,
                ],
                (n == 0).then(|| {
                    if self.analog {
                        signal_label(
                            "E1 heater power",
                            "%QW64",
                            &format!("{:.0} %", self.power * 100.0),
                        )
                    } else {
                        signal_label("E1 heater", "%QX0.0", on_off(heater))
                    }
                }),
            );
        }
        // The door slides aside when it is open.
        let door_open = inputs.bool_at("%IX0.1");
        let door = b.bx(
            ItemKind::Door,
            OV_DOOR,
            (if door_open { 1050.0 } else { 0.0 }, -345.0, 300.0),
            (900.0, 40.0, 600.0),
            colour::DOOR,
            None,
        );
        door.translucent = true;
        b.bx(
            ItemKind::Device,
            OV_SWITCH,
            (-560.0, -330.0, 650.0),
            (90.0, 70.0, 90.0),
            lit(door_open),
            Some(signal_label(
                "S2 door open",
                "%IX0.1",
                if door_open { "OPEN" } else { "closed" },
            )),
        );
        // Thermometer: a glass tube with a column as high as the temperature.
        let tube_h = 600.0;
        b.bx(
            ItemKind::Other,
            OV_TUBE,
            (800.0, -300.0, 250.0),
            (60.0, 60.0, tube_h),
            colour::GLASS,
            None,
        )
        .translucent = true;
        let col_h = (tube_h * (t / OVEN_RANGE_C) as f32).clamp(8.0, tube_h);
        b.bx(
            ItemKind::Device,
            OV_MERCURY,
            (800.0, -300.0, 250.0),
            (70.0, 70.0, col_h),
            [230, 60, 50],
            Some(signal_label(
                "B1 temperature",
                "%IW64",
                &format!("{t:.0} °C"),
            )),
        );
        b.bx(
            ItemKind::Device,
            OV_LAMP,
            (-560.0, -330.0, 800.0),
            (90.0, 70.0, 90.0),
            if alarm {
                colour::BEAM_BLOCKED
            } else {
                colour::DARK
            },
            Some(signal_label("H1 alarm", "%QX0.1", on_off(alarm))),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            (
                "Temperature".into(),
                format!("{:.1} °C", self.temperature_c()),
            ),
            (
                "Setpoint".into(),
                if !self.analog {
                    "80 °C (78..82)".into()
                } else if self.high_setpoint {
                    "85 °C".into()
                } else {
                    "80 °C".into()
                },
            ),
            (
                "Heater".into(),
                if self.analog {
                    format!("{:.0} %", self.power * 100.0)
                } else if self.power > 0.0 {
                    "on".into()
                } else {
                    "off".into()
                },
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn press_button(sim: &mut CoSim, address: &str, seconds: f64) {
        sim.set_operator(address, true);
        sim.advance(seconds);
        sim.set_operator(address, false);
    }

    #[test]
    fn the_oven_heats_like_a_first_order_lag_with_a_delay() {
        // Heater on all the time, door closed: rise = (P/h)(1 - exp(-(t - 5)/tau)) with P/h = 100 K
        // and tau = C/h = 150 s. At 150 s: 100 (1 - exp(-145/150)) = 61.94 K, 81.94 C.
        let mut oven = Oven::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        for _ in 0..15_000 {
            oven.step(0.01, &out);
        }
        assert!(
            (oven.temperature_c() - 81.94).abs() < 0.1,
            "{}",
            oven.temperature_c()
        );
        // Probe counts: 81.94 C of 200 C at 4-20 mA is (81.94 / 200) * 27648 = 11327.
        let counts = oven.step(0.01, &out).get("%IW64").unwrap().as_real();
        assert!((counts - 11_327.0).abs() < 25.0, "{counts}");
    }

    #[test]
    fn an_open_door_doubles_the_loss_and_halves_the_final_rise() {
        // Door open: P/h = 50 K, so the oven settles at 70 C however long the heater runs.
        let mut oven = Oven::new();
        let mut open = IoImage::new();
        open.set_bool("%IX0.1", true);
        oven.operators_changed(&open);
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        for _ in 0..(3000 * 100) {
            oven.step(0.01, &out);
        }
        assert!(
            (oven.temperature_c() - 70.0).abs() < 0.05,
            "{}",
            oven.temperature_c()
        );
    }

    #[test]
    fn the_thermostat_program_holds_the_oven_near_80_degrees() {
        // The heater first switches off when the probe reads 82 C, the rise being 62 K:
        // t = 5 - 150 ln(1 - 0.62) = 150.1 s. The delay keeps heating the probe a few seconds more.
        let mut sim = CoSim::new(DemoKind::OvenThermostat).unwrap();
        let mut off_at = None;
        while sim.time_s() < 400.0 {
            sim.advance(0.5);
            if off_at.is_none() && sim.time_s() > 10.0 && !sim.outputs().bool_at("%QX0.0") {
                off_at = Some(sim.time_s());
            }
        }
        let t = off_at.expect("the heater switches off");
        assert!((149.5..=152.0).contains(&t), "{t}");
        // From then on it cycles inside a band around 80 C.
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        while sim.time_s() < 1200.0 {
            sim.advance(0.5);
            let temp: f64 = sim.demo.status()[0]
                .1
                .trim_end_matches(" °C")
                .parse()
                .unwrap();
            lo = lo.min(temp);
            hi = hi.max(temp);
        }
        assert!(lo > 74.0 && hi < 86.0, "{lo}..{hi}");
    }

    #[test]
    fn an_open_door_stops_the_heater_and_the_oven_cools_with_the_open_door_time_constant() {
        let mut sim = CoSim::new(DemoKind::OvenThermostat).unwrap();
        sim.advance(160.0);
        let start: f64 = sim.demo.status()[0]
            .1
            .trim_end_matches(" °C")
            .parse()
            .unwrap();
        sim.set_operator("%IX0.1", true);
        sim.advance(0.5);
        assert!(!sim.outputs().bool_at("%QX0.0"));
        // The delayed heater input still feeds for 5 s; after 60 more s of cooling with tau = 75 s
        // the rise has fallen by at least exp(-60/75) = 0.449 of its value.
        sim.advance(60.0);
        let later: f64 = sim.demo.status()[0]
            .1
            .trim_end_matches(" °C")
            .parse()
            .unwrap();
        assert!(
            (later - 20.0) < (start - 20.0) * 0.46 + 4.0,
            "{start} -> {later}"
        );
        assert!(later < start - 15.0);
    }

    #[test]
    fn a_broken_probe_wire_trips_the_alarm_and_never_heats() {
        let mut sim = CoSim::new(DemoKind::OvenThermostat).unwrap();
        // The probe reads 0 mA: below zero counts, the program latches the fault.
        let mut oven = Oven::new();
        oven.probe.inject(crate::plant::FieldFault::WireBreak);
        sim.demo = Box::new(oven);
        sim.advance(2.0);
        assert!(sim.outputs().bool_at("%QX0.1"), "alarm");
        assert!(!sim.outputs().bool_at("%QX0.0"), "heater");
    }

    #[test]
    fn one_press_cycle_takes_extend_hold_and_retract_time() {
        // Place a part, press Start: extend 0.6 s, hold 1.0 s, retract 0.5 s = 2.1 s, plus a few
        // scans of 10 ms between the steps.
        let mut sim = CoSim::new(DemoKind::PressStation).unwrap();
        press_button(&mut sim, "%IX0.4", 0.05);
        sim.advance(0.2);
        assert!(sim.inputs().bool_at("%IX0.2"), "part present");
        press_button(&mut sim, "%IX0.3", 0.05);
        sim.advance(0.65);
        assert!(sim.inputs().bool_at("%IX0.1"), "front switch after 0.6 s");
        assert!(sim.outputs().bool_at("%QX0.0"));
        sim.advance(0.9); // t = 1.5 s into the cycle: still holding
        assert!(sim.inputs().bool_at("%IX0.1"));
        assert_eq!(sim.demo.status()[1].1, "0");
        sim.advance(1.0); // 2.5 s: back at home, part taken out
        assert!(sim.inputs().bool_at("%IX0.0"));
        assert!(!sim.inputs().bool_at("%IX0.2"));
        assert_eq!(sim.demo.status()[1].1, "1");
    }

    #[test]
    fn start_without_a_part_does_nothing() {
        let mut sim = CoSim::new(DemoKind::PressStation).unwrap();
        press_button(&mut sim, "%IX0.3", 0.1);
        sim.advance(2.0);
        assert!(sim.inputs().bool_at("%IX0.0"));
        assert!(!sim.outputs().bool_at("%QX0.0"));
    }

    #[test]
    fn the_scenes_have_unique_ids_and_follow_the_state() {
        for kind in [DemoKind::PressStation, DemoKind::OvenThermostat] {
            let sim = CoSim::new(kind).unwrap();
            let scene = sim.scene();
            let mut ids: Vec<_> = scene.items.iter().map(|i| i.id).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "{kind:?}: ids are unique");
            assert!(!scene.bounds().is_empty());
        }
        // The press ram comes down while it extends.
        let mut sim = CoSim::new(DemoKind::PressStation).unwrap();
        let ram_y = |s: &Scene| {
            s.items
                .iter()
                .find(|i| i.id.raw == PR_PLATE)
                .unwrap()
                .pose
                .translation
                .y
        };
        let up = ram_y(&sim.scene());
        press_button(&mut sim, "%IX0.4", 0.05);
        press_button(&mut sim, "%IX0.3", 0.05);
        sim.advance(0.4);
        assert!(ram_y(&sim.scene()) < up - 100.0);
        // The oven's column grows with the temperature.
        let mut sim = CoSim::new(DemoKind::OvenThermostat).unwrap();
        let column = |s: &Scene| {
            s.items
                .iter()
                .find(|i| i.id.raw == OV_MERCURY)
                .unwrap()
                .size
                .y
        };
        let cold = column(&sim.scene());
        sim.advance(60.0);
        assert!(column(&sim.scene()) > cold + 50.0);
    }

    /// The same PI loop in Rust, on the same oven model, 10 ms steps: a reference for the program.
    fn reference_pi(seconds: f64, step_at: f64, sp_before: f64, sp_after: f64) -> Vec<(f64, f64)> {
        let mut oven = Oven::pid();
        let (kc, ti, dt) = (150.0 / (100.0 * 35.0), 150.0, 0.01);
        let mut integ = 0.0;
        let mut u;
        let mut trace = Vec::new();
        let mut t = 0.0;
        let mut out = IoImage::new();
        while t < seconds {
            // The program reads the probe as raw counts of the last step.
            let counts = oven.step(0.0, &out).get("%IW64").unwrap().as_real();
            let pv = counts * 200.0 / 27648.0;
            let sp = if t >= step_at { sp_after } else { sp_before };
            let err = sp - pv;
            u = kc * (err + integ / ti);
            if (u < 1.0 || err < 0.0) && (u > 0.0 || err > 0.0) {
                integ += err * dt;
            }
            u = (kc * (err + integ / ti)).clamp(0.0, 1.0);
            out.set("%QW64", IoValue::Int((u * 27648.0) as i64));
            oven.step(dt, &out);
            t += dt;
            trace.push((t, oven.temperature_c()));
        }
        trace
    }

    #[test]
    fn the_pid_program_matches_the_same_loop_written_in_rust() {
        let mut sim = CoSim::new(DemoKind::OvenPid).unwrap();
        let reference = reference_pi(1800.0, 1500.0, 80.0, 85.0);
        let mut worst = 0.0_f64;
        let mut next = 0;
        while sim.time_s() < 1800.0 {
            if sim.time_s() >= 1500.0 - 0.05 {
                sim.set_operator("%IX0.2", true);
            }
            sim.advance(5.0);
            next += 500;
            let temp: f64 = sim.demo.status()[0]
                .1
                .trim_end_matches(" °C")
                .parse()
                .unwrap();
            worst = worst.max((temp - reference[(next - 1).min(reference.len() - 1)].1).abs());
        }
        // The program rounds the output to a count and the probe to a count: far below 0.2 K.
        assert!(worst < 0.2, "worst difference {worst} K");
    }

    #[test]
    fn lambda_tuning_gives_a_quick_step_without_overshoot() {
        // Lambda tuning (SIMC): Ti = tau = 150 s, Kc = tau / (K (lambda + theta)) = 0.0429 / K with
        // lambda = 30 s, theta = 5 s. The loop is then k e^(-theta s) / s with k = 1/35 per s, so a
        // 5 K step settles without overshoot worth the name (k theta = 0.14 < 0.37 keeps it
        // non-oscillating) and covers 63 % in about 1/k + theta = 40 s.
        let trace = reference_pi(2200.0, 1500.0, 80.0, 85.0);
        let at = |t: f64| trace[(t * 100.0) as usize - 1].1;
        assert!(
            (at(1499.0) - 80.0).abs() < 0.05,
            "steady before the step: {}",
            at(1499.0)
        );
        let peak = trace
            .iter()
            .filter(|(t, _)| *t > 1500.0)
            .map(|p| p.1)
            .fold(0.0, f64::max);
        assert!(
            peak - 85.0 < 0.25,
            "overshoot {} K of a 5 K step",
            peak - 85.0
        );
        // 63.2 % of the step: first time above 80 + 0.632 * 5 = 83.16 C.
        let t63 = trace
            .iter()
            .find(|(t, y)| *t > 1500.0 && *y >= 83.16)
            .unwrap()
            .0
            - 1500.0;
        assert!((34.0..=46.0).contains(&t63), "63 % after {t63} s");
        assert!((at(1500.0 + 300.0) - 85.0).abs() < 0.1);
    }

    #[test]
    fn the_door_is_a_disturbance_the_pid_loop_takes_back() {
        // With the door open the loss doubles: holding 80 C would take 60 K * 30 W/K = 1800 W,
        // more than the 1500 W heater has. The loop saturates at full power and the oven settles
        // at 20 + 1500 / 30 = 70 C, not 80.
        let mut sim = CoSim::new(DemoKind::OvenPid).unwrap();
        sim.advance(600.0);
        sim.set_operator("%IX0.1", true);
        sim.advance(2500.0);
        let temp: f64 = sim.demo.status()[0]
            .1
            .trim_end_matches(" °C")
            .parse()
            .unwrap();
        assert!((temp - 70.0).abs() < 0.3, "{temp}");
        assert!(
            (sim.demo.status()[2].1.starts_with("100")),
            "{:?}",
            sim.demo.status()
        );
    }
}
