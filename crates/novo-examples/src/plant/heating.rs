//! Heating plant: a boiler, a circulation pump, a motorised mixing valve, a radiator circuit and a
//! room, with an outdoor temperature.
//!
//! The model is a heat balance in three places. The boiler water gains the burner power and loses what
//! the circuit draws and a little to the cellar. The mixing valve blends boiler water into the return
//! to give the flow temperature. The radiators give up heat to the room according to their mean water
//! temperature, and the room loses heat to the outside. The delivered heat has a closed form that the
//! tests check by hand. The program's own hysteresis keeps the boiler under its setpoint plus 4 K even
//! when the pump is dead. A burner that is forced on with no heat sink overheats until the safety
//! thermostat trips at 95 C, which the plant counts; it is a lockout, stays tripped and is reset by
//! hand once the boiler is below 80 C.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const HEATING_ST: &str = "\
(* Heating plant with weather compensation. The flow temperature follows the heating curve
   t_set = 20 + 1.32 * (20 - outdoor). A PI controller moves the mixing valve (0..1 as %QW64), the
   burner keeps the boiler 10 K above the flow setpoint, the pump starts below 16 C outdoors while the
   room is under 21 C and stays on until it is above 18 C outdoors or above 22 C in the room. Teaching example. *)
PROGRAM Heating
VAR
    out_c  AT %IW64 : INT;     (* outdoor, 0..27648 = -30..40 C *)
    flow_c AT %IW66 : INT;     (* flow, 0..27648 = 0..100 C *)
    boil_c AT %IW68 : INT;     (* boiler, 0..27648 = 0..120 C *)
    room_c AT %IW70 : INT;     (* room, 0..27648 = 0..40 C *)
    burner AT %QX0.0 : BOOL;
    pump   AT %QX0.1 : BOOL;
    valve  AT %QW64  : INT;    (* mixing valve, 0..27648 = 0..1 *)
    t_out  : REAL;
    t_flow : REAL;
    t_boil : REAL;
    t_room : REAL;
    t_set  : REAL;
    b_set  : REAL;
    err    : REAL;
    isum   : REAL;
    pos    : REAL;
    want   : BOOL;
END_VAR

t_out := INT_TO_REAL(out_c) * 70.0 / 27648.0 - 30.0;
t_flow := INT_TO_REAL(flow_c) * 100.0 / 27648.0;
t_boil := INT_TO_REAL(boil_c) * 120.0 / 27648.0;
t_room := INT_TO_REAL(room_c) * 40.0 / 27648.0;

t_set := 20.0 + 1.32 * (20.0 - t_out);
IF t_set < 25.0 THEN t_set := 25.0; END_IF;
IF t_set > 75.0 THEN t_set := 75.0; END_IF;
b_set := t_set + 10.0;
IF b_set < 50.0 THEN b_set := 50.0; END_IF;

IF t_out < 16.0 AND t_room < 21.0 THEN
    want := TRUE;
END_IF;
IF t_out > 18.0 OR t_room > 22.0 THEN
    want := FALSE;
END_IF;
pump := want;

IF want AND t_boil < b_set - 4.0 THEN
    burner := TRUE;
END_IF;
IF NOT want OR t_boil > b_set + 4.0 THEN
    burner := FALSE;
END_IF;

err := t_set - t_flow;
IF want THEN
    isum := isum + err * 0.01;
    IF isum > 1500.0 THEN isum := 1500.0; END_IF;
    IF isum < 0.0 THEN isum := 0.0; END_IF;
ELSE
    isum := 0.0;
END_IF;
pos := 0.03 * err + 0.03 / 120.0 * isum;
IF NOT want THEN pos := 0.0; END_IF;
IF pos < 0.0 THEN pos := 0.0; END_IF;
IF pos > 1.0 THEN pos := 1.0; END_IF;
valve := REAL_TO_INT(pos * 27648.0);
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Mild day (+8 C)",
        address: "%IX1.0",
        momentary: false,
    },
    Operator {
        label: "Reset thermostat",
        address: "%IX1.1",
        momentary: true,
    },
];

/// The safety thermostat can be reset by hand once the boiler has cooled below this, C.
const STB_RESET_BELOW_C: f64 = 80.0;

/// Water flow times specific heat of the heating circuit, W/K (0.25 kg/s of water).
pub const FLOW_CAP_W_K: f64 = 0.25 * 4186.0;
/// Radiator conductance to the room, W/K, at the working temperatures.
pub const RADIATOR_UA: f64 = 120.0;
/// Building loss to the outside, W/K.
pub const ROOM_LOSS_W_K: f64 = 150.0;
/// Room heat capacity (air, furniture and walls that follow quickly), J/K.
pub const ROOM_CAP_J_K: f64 = 600_000.0;
pub const BURNER_W: f64 = 12_000.0;
/// Boiler water content, J/K (40 kg).
pub const BOILER_CAP_J_K: f64 = 40.0 * 4186.0;
const BOILER_LOSS_W_K: f64 = 6.0;
const CELLAR_C: f64 = 15.0;
const STB_C: f64 = 95.0;
const VALVE_RATE: f64 = 1.0 / 60.0;
const OUTDOOR_COLD: f64 = -5.0;
const OUTDOOR_MILD: f64 = 8.0;

/// Heat delivered to the room by the radiators, W, for a boiler at `t_boiler`, a valve opening `pos`
/// (the share of boiler water in the flow) and a room at `t_room`.
///
/// Radiator: Q = UA (mean water - room), mean = (flow + return)/2. Circuit: Q = k (flow - return).
/// Mixing: flow - return = pos (boiler - return). Eliminating gives
/// Q = a (boiler - room) / (1 - a/k + a/(k pos)) with a = UA / (1 + UA / 2k).
pub fn circuit_heat_w(t_boiler: f64, pos: f64, t_room: f64) -> f64 {
    let k = FLOW_CAP_W_K;
    let a = RADIATOR_UA / (1.0 + RADIATOR_UA / (2.0 * k));
    let pos = pos.clamp(0.0, 1.0);
    if pos < 1e-6 {
        return 0.0;
    }
    (a * (t_boiler - t_room) / (1.0 - a / k + a / (k * pos))).max(0.0)
}

/// The plant.
pub struct Heating {
    boiler_c: f64,
    room_c: f64,
    flow_c: f64,
    return_c: f64,
    valve: f64,
    valve_cmd: f64,
    burner: bool,
    pump: bool,
    stb_tripped: bool,
    reset_was_down: bool,
    stb_trips: u32,
    burner_starts: u32,
    burner_s: f64,
    mild: bool,
    /// Fault: the pump does not run whatever the PLC says.
    pub pump_dead: bool,
    /// Fault: the mixing valve stays where it is.
    pub valve_stuck: bool,
}

impl Heating {
    pub fn new() -> Self {
        Self {
            boiler_c: 40.0,
            room_c: 16.0,
            flow_c: 16.0,
            return_c: 16.0,
            valve: 0.0,
            valve_cmd: 0.0,
            burner: false,
            pump: false,
            stb_tripped: false,
            reset_was_down: false,
            stb_trips: 0,
            burner_starts: 0,
            burner_s: 0.0,
            mild: false,
            pump_dead: false,
            valve_stuck: false,
        }
    }

    pub fn outdoor_c(&self) -> f64 {
        if self.mild {
            OUTDOOR_MILD
        } else {
            OUTDOOR_COLD
        }
    }

    pub fn room_c(&self) -> f64 {
        self.room_c
    }

    pub fn boiler_c(&self) -> f64 {
        self.boiler_c
    }

    pub fn flow_c(&self) -> f64 {
        self.flow_c
    }

    pub fn stb_trips(&self) -> u32 {
        self.stb_trips
    }

    pub fn burner_starts(&self) -> u32 {
        self.burner_starts
    }

    pub fn burner_hours(&self) -> f64 {
        self.burner_s / 3600.0
    }

    pub fn set_room_c(&mut self, c: f64) {
        self.room_c = c;
    }

    pub fn set_boiler_c(&mut self, c: f64) {
        self.boiler_c = c;
    }
}

impl Default for Heating {
    fn default() -> Self {
        Self::new()
    }
}

fn counts(value: f64, lo: f64, hi: f64) -> i64 {
    (((value - lo) / (hi - lo)).clamp(0.0, 1.0) * 27648.0).round() as i64
}

impl Plant for Heating {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let burner_cmd = outputs.bool_at("%QX0.0");
        self.pump = outputs.bool_at("%QX0.1") && !self.pump_dead;
        let target = (outputs.real_at("%QW64") / 27648.0).clamp(0.0, 1.0);
        if !self.valve_stuck {
            self.valve_cmd = target;
            let d = VALVE_RATE * dt_s;
            self.valve += (self.valve_cmd - self.valve).clamp(-d, d);
        }
        // The safety thermostat is a lockout: it stays tripped until somebody presses its reset
        // button, and the button only works once the boiler has cooled below 80 C.
        if self.boiler_c >= STB_C && !self.stb_tripped {
            self.stb_tripped = true;
            self.stb_trips += 1;
        }
        let firing = burner_cmd && !self.stb_tripped;
        if firing && !self.burner {
            self.burner_starts += 1;
        }
        self.burner = firing;
        if firing {
            self.burner_s += dt_s;
        }

        // Circuit.
        let q = if self.pump {
            circuit_heat_w(self.boiler_c, self.valve, self.room_c)
        } else {
            0.0
        };
        if self.pump && self.valve > 1e-6 {
            self.return_c = self.boiler_c - q / (FLOW_CAP_W_K * self.valve);
            self.flow_c = self.return_c + q / FLOW_CAP_W_K;
        } else {
            // Standing water cools towards the room.
            self.flow_c += (self.room_c - self.flow_c) * (dt_s / 600.0).min(1.0);
            self.return_c = self.flow_c;
        }
        let p_burner = if firing { BURNER_W } else { 0.0 };
        let boiler_loss = BOILER_LOSS_W_K * (self.boiler_c - CELLAR_C);
        self.boiler_c += (p_burner - q - boiler_loss) * dt_s / BOILER_CAP_J_K;
        let room_loss = ROOM_LOSS_W_K * (self.room_c - self.outdoor_c());
        self.room_c += (q - room_loss) * dt_s / ROOM_CAP_J_K;

        let mut inp = IoImage::new();
        inp.set("%IW64", IoValue::Int(counts(self.outdoor_c(), -30.0, 40.0)));
        inp.set("%IW66", IoValue::Int(counts(self.flow_c, 0.0, 100.0)));
        inp.set("%IW68", IoValue::Int(counts(self.boiler_c, 0.0, 120.0)));
        inp.set("%IW70", IoValue::Int(counts(self.room_c, 0.0, 40.0)));
        inp
    }

    fn reset(&mut self) {
        let (p, v, m) = (self.pump_dead, self.valve_stuck, self.mild);
        *self = Self::new();
        self.pump_dead = p;
        self.valve_stuck = v;
        self.mild = m;
    }
}

const IDS: u64 = 1600;
const HT_HOUSE: u64 = IDS;
const HT_ROOM: u64 = IDS + 1;
const HT_BOILER: u64 = IDS + 2;
const HT_FLAME: u64 = IDS + 3;
const HT_PUMP: u64 = IDS + 4;
const HT_MIX: u64 = IDS + 5;
const HT_FLOW_PIPE: u64 = IDS + 6;
const HT_RET_PIPE: u64 = IDS + 7;
const HT_RADIATOR: u64 = IDS + 8;
const HT_OUTDOOR: u64 = IDS + 9;
const HT_THERM_ROOM: u64 = IDS + 10;
const HT_THERM_FLOW: u64 = IDS + 11;
const HT_THERM_BOILER: u64 = IDS + 12;
const HT_STB: u64 = IDS + 13;
const HT_VALVE_BAR: u64 = IDS + 14;
const HT_FLOOR: u64 = IDS + 15;
const HT_CHIMNEY: u64 = IDS + 16;
const HT_WALL: u64 = IDS + 17; // 2

fn warm(c: f64) -> [u8; 3] {
    let t = ((c - 15.0) / 70.0).clamp(0.0, 1.0) as f32;
    [
        (70.0 + 170.0 * t) as u8,
        (120.0 - 60.0 * t) as u8,
        (210.0 - 170.0 * t) as u8,
    ]
}

impl Demo for Heating {
    fn kind(&self) -> DemoKind {
        DemoKind::Heating
    }

    fn program(&self) -> &'static str {
        HEATING_ST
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
                "Pump dead",
                "The pump does not run whatever the PLC says: the radiators stay cold",
                self.pump_dead,
            ),
            FaultInfo::new(
                "Mixing valve stuck",
                "The valve stays at the opening it had: a cold start keeps the flow cold however hot the boiler gets, and the radiator never warms up as the program intends",
                self.valve_stuck,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Pump dead" => self.pump_dead = on,
            "Mixing valve stuck" => self.valve_stuck = on,
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        self.mild = operator.bool_at("%IX1.0");
        let reset = operator.bool_at("%IX1.1");
        if reset && !self.reset_was_down && self.boiler_c < STB_RESET_BELOW_C {
            self.stb_tripped = false;
        }
        self.reset_was_down = reset;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[("E1 burner", "%QX0.0", true), ("M1 pump", "%QX0.1", true)],
            inputs,
            outputs,
        );
        for (name, address, output, on) in [
            ("B1 outdoor (-30..40 C)", "%IW64", false, true),
            ("B2 flow (0..100 C)", "%IW66", false, true),
            ("B3 boiler (0..120 C)", "%IW68", false, true),
            ("B4 room (0..40 C)", "%IW70", false, true),
        ] {
            r.push(SignalRow {
                name,
                address,
                output,
                on,
            });
        }
        r.push(SignalRow {
            name: "Y1 mixing valve (0..100 %)",
            address: "%QW64",
            output: true,
            on: outputs.real_at("%QW64") > 0.0,
        });
        r
    }

    fn scene(&self, _inputs: &IoImage, outputs: &IoImage) -> Scene {
        // x along, y across (near edge), z up (base). The room is cut away at the front: a floor,
        // a back wall and an end wall, so that the radiator and the pipes in it can be seen. The
        // pipe line runs at y = -700 from the boiler to the radiator, flow above return.
        const PIPE_Y: f32 = -730.0;
        let mut b = Builder::new(4_600.0, 2_800.0);
        b.nbx(
            ItemKind::Other,
            HT_FLOOR,
            (0.0, -1_300.0, -40.0),
            (5_400.0, 2_600.0, 40.0),
            colour::BELT_STOP,
            None,
        );
        b.nbx(
            ItemKind::Other,
            HT_HOUSE,
            (1_100.0, -1_100.0, 0.0),
            (2_400.0, 2_200.0, 100.0),
            colour::STEEL_DARK,
            None,
        );
        let tint = warm(self.room_c);
        b.nbx(
            ItemKind::Other,
            HT_ROOM,
            (1_100.0, -1_000.0, 100.0),
            (2_300.0, 2_000.0, 20.0),
            tint,
            Some(format!(
                "Room {:.1} C, outdoors {:.0} C",
                self.room_c,
                self.outdoor_c()
            )),
        );
        for (n, (wx, wy, sx, sy)) in [
            (1_100.0, 980.0, 2_300.0, 20.0),
            (2_240.0, -1_000.0, 20.0, 2_000.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.nbx(
                ItemKind::Other,
                HT_WALL + n as u64,
                (wx, wy, 120.0),
                (sx, sy, 1_380.0),
                tint,
                None,
            );
        }
        let heat = (self.valve * if self.pump { 1.0 } else { 0.0 }) as f32;
        b.nbx(
            ItemKind::Other,
            HT_RADIATOR,
            (1_800.0, -740.0, 100.0),
            (900.0, 80.0, 700.0),
            warm(self.flow_c),
            Some(format!(
                "Radiator, flow {:.1} C, return {:.1} C, heat {:.0} %",
                self.flow_c,
                self.return_c,
                heat * 100.0
            )),
        );
        // Boiler with the burner flame on its front.
        let burning = outputs.bool_at("%QX0.0") && !self.stb_tripped;
        b.nbx(
            ItemKind::Device,
            HT_BOILER,
            (-1_700.0, -1_050.0, 0.0),
            (700.0, 700.0, 1_300.0),
            warm(self.boiler_c),
            Some(signal_label(
                "E1 burner",
                "%QX0.0",
                &format!(
                    "{} ({}) {:.0} C",
                    on_off(outputs.bool_at("%QX0.0")),
                    if burning { "burning" } else { "not burning" },
                    self.boiler_c
                ),
            )),
        );
        b.nbx(
            ItemKind::Device,
            HT_FLAME,
            (-1_700.0, -1_110.0, 150.0),
            (300.0, 60.0, 300.0),
            if burning {
                [255, 150, 40]
            } else {
                colour::DARK
            },
            None,
        );
        b.nbx(
            ItemKind::Other,
            HT_CHIMNEY,
            (-1_700.0, -780.0, 1_300.0),
            (160.0, 160.0, 900.0),
            colour::STEEL,
            None,
        );
        b.nbx(
            ItemKind::Device,
            HT_STB,
            (-1_350.0, PIPE_Y - 15.0, 1_000.0),
            (90.0, 90.0, 90.0),
            if self.stb_tripped {
                colour::BEAM_BLOCKED
            } else {
                colour::LIT
            },
            Some(format!(
                "Safety thermostat 95 C: {} (trips {})",
                if self.stb_tripped { "TRIPPED" } else { "ok" },
                self.stb_trips
            )),
        );
        // Pump and mixing valve in the pipe line (the pipes run through their bodies).
        let pump = outputs.bool_at("%QX0.1");
        b.nbx(
            ItemKind::Device,
            HT_PUMP,
            (-600.0, -830.0, 0.0),
            (260.0, 260.0, 260.0),
            lit(self.pump),
            Some(signal_label(
                "M1 pump",
                "%QX0.1",
                &format!(
                    "{}{}",
                    on_off(pump),
                    if self.pump_dead { " (dead)" } else { "" }
                ),
            )),
        );
        b.nbx(
            ItemKind::Device,
            HT_MIX,
            (200.0, -850.0, 100.0),
            (300.0, 300.0, 300.0),
            lit(self.valve > 0.01),
            Some(signal_label(
                "Y1 mixing valve",
                "%QW64",
                &format!("{:.0} %", self.valve * 100.0),
            )),
        );
        b.nbx(
            ItemKind::Other,
            HT_VALVE_BAR,
            (200.0, PIPE_Y, 400.0),
            (60.0, 60.0, 500.0 * self.valve as f32 + 10.0),
            colour::PUSH_OUT,
            None,
        );
        b.nbx(
            ItemKind::Other,
            HT_FLOW_PIPE,
            (0.0, PIPE_Y, 210.0),
            (2_700.0, 60.0, 60.0),
            warm(self.flow_c),
            None,
        );
        b.nbx(
            ItemKind::Other,
            HT_RET_PIPE,
            (0.0, PIPE_Y, 110.0),
            (2_700.0, 60.0, 60.0),
            warm(self.return_c),
            None,
        );
        // Sensors: outdoor on the end wall (outside), flow on the pipe, boiler on its side, room on
        // the back wall.
        for (id, name, address, x, y, z, v) in [
            (
                HT_OUTDOOR,
                "B1 outdoor",
                "%IW64",
                2_290.0,
                0.0,
                400.0,
                self.outdoor_c(),
            ),
            (
                HT_THERM_FLOW,
                "B2 flow",
                "%IW66",
                700.0,
                PIPE_Y - 5.0,
                270.0,
                self.flow_c,
            ),
            (
                HT_THERM_BOILER,
                "B3 boiler",
                "%IW68",
                -1_350.0,
                PIPE_Y - 5.0,
                700.0,
                self.boiler_c,
            ),
            (
                HT_THERM_ROOM,
                "B4 room",
                "%IW70",
                1_400.0,
                910.0,
                900.0,
                self.room_c,
            ),
        ] {
            b.nbx(
                ItemKind::Device,
                id,
                (x, y, z),
                (70.0, 70.0, 220.0),
                warm(v),
                Some(signal_label(name, address, &format!("{v:.1} C"))),
            );
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Room".into(), format!("{:.1} C", self.room_c)),
            ("Boiler".into(), format!("{:.1} C", self.boiler_c)),
            ("Flow".into(), format!("{:.1} C", self.flow_c)),
            ("Outdoor".into(), format!("{:.0} C", self.outdoor_c())),
            ("Valve".into(), format!("{:.0} %", self.valve * 100.0)),
            ("Burner starts".into(), self.burner_starts.to_string()),
            ("STB trips".into(), self.stb_trips.to_string()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn get(sim: &CoSim, key: &str) -> f64 {
        sim.demo
            .status()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.split(' ').next().unwrap().parse().unwrap())
            .unwrap()
    }

    #[test]
    fn the_circuit_heat_has_the_hand_calculated_value() {
        // k = 0.25 * 4186 = 1046.5 W/K, UA = 120: a = 120 / (1 + 120/2093) = 113.5 W/K. With the
        // valve fully open and the boiler at 60 C and the room at 20 C: Q = a * 40 = 4540 W, return
        // 60 - 4540/1046.5 = 55.66 C, flow = boiler = 60 C.
        let q = circuit_heat_w(60.0, 1.0, 20.0);
        assert!((q - 4540.0).abs() < 2.0, "{q}");
        // Half open: Q = a * 40 / (1 - 0.1085 + 0.1085 * 2) = 4540 / 1.1085 = 4095.6 W.
        let q2 = circuit_heat_w(60.0, 0.5, 20.0);
        assert!((q2 - 4095.5).abs() < 3.0, "{q2}");
        assert_eq!(circuit_heat_w(60.0, 0.0, 20.0), 0.0);
    }

    #[test]
    fn a_room_with_fixed_flow_settles_at_the_balance_of_heat_in_and_loss() {
        // Flow 50 C fixed (valve 1, boiler 50): 113.5 (50 - T) = 150 (T + 5) gives T = 18.7 C.
        let mut h = Heating::new();
        h.set_boiler_c(50.0);
        h.room_c = 18.0;
        let mut out = IoImage::new();
        out.set_bool("%QX0.1", true);
        out.set("%QW64", IoValue::Real(27648.0));
        h.valve = 1.0;
        for _ in 0..400_000 {
            h.set_boiler_c(50.0);
            h.step(0.1, &out);
        }
        // The boiler is held, the rest follows: 18.7 C (the valve is fully open).
        assert!((h.room_c() - 18.7).abs() < 0.1, "{}", h.room_c());
    }

    #[test]
    fn the_program_keeps_the_room_near_twenty_on_a_cold_day() {
        let mut sim = CoSim::new(DemoKind::Heating).unwrap();
        sim.advance(5.0 * 3600.0);
        let room = get(&sim, "Room");
        assert!((room - 20.0).abs() < 1.5, "{room}");
        assert!(get(&sim, "Boiler") < 90.0);
        assert_eq!(get(&sim, "STB trips"), 0.0);
        // The flow follows the curve: 20 + 1.32 * 25 = 53 C.
        assert!(
            (get(&sim, "Flow") - 53.0).abs() < 3.0,
            "{}",
            get(&sim, "Flow")
        );
    }

    #[test]
    fn a_mild_day_needs_a_lower_flow_temperature() {
        let mut sim = CoSim::new(DemoKind::Heating).unwrap();
        sim.set_operator("%IX1.0", true);
        sim.advance(5.0 * 3600.0);
        // 20 + 1.32 * 12 = 35.8 C.
        let flow = get(&sim, "Flow");
        assert!((flow - 35.8).abs() < 3.0, "{flow}");
        assert!((get(&sim, "Room") - 20.0).abs() < 1.5);
    }

    #[test]
    fn a_burner_that_is_stuck_on_without_a_heat_sink_trips_the_thermostat() {
        // No circulation, 12 kW into 167 kJ/K less 6 W/K to the cellar: about 0.07 K/s, so from 40 C
        // the 95 C limit is reached in roughly 12.8 minutes, and the thermostat cuts the burner.
        let mut h = Heating::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        let mut t = 0.0;
        while h.stb_trips() == 0 && t < 3600.0 {
            h.step(1.0, &out);
            t += 1.0;
        }
        assert_eq!(h.stb_trips(), 1);
        assert!(t > 700.0 && t < 900.0, "{t}");
        for _ in 0..600 {
            h.step(1.0, &out);
        }
        assert!(h.boiler_c() < 100.0, "{}", h.boiler_c());
    }

    #[test]
    fn the_safety_thermostat_stays_tripped_until_it_is_reset_by_hand() {
        let mut h = Heating::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        while h.stb_trips() == 0 {
            h.step(1.0, &out);
        }
        // Burner command off: the boiler cools well below 70 C and the thermostat is still tripped.
        out.set_bool("%QX0.0", false);
        for _ in 0..3000 {
            h.step(10.0, &out);
        }
        assert!(h.boiler_c() < 70.0, "{}", h.boiler_c());
        out.set_bool("%QX0.0", true);
        h.step(1.0, &out);
        assert!(
            !h.burner,
            "the burner fired although the thermostat was never reset"
        );
        // Pressing reset while cold clears it, and a held button does not clear it again.
        let mut op = IoImage::new();
        op.set_bool("%IX1.1", true);
        h.operators_changed(&op);
        h.step(1.0, &out);
        assert!(h.burner);
    }

    #[test]
    fn a_dead_pump_with_the_program_still_regulates_the_boiler() {
        // The program's own hysteresis holds the boiler below its setpoint plus 4 K even when
        // nothing is drawn: the house just stays cold.
        let mut p = Heating::new();
        p.pump_dead = true;
        let mut sim = CoSim::with_demo(Box::new(p), HEATING_ST).unwrap();
        sim.advance(1800.0);
        assert!(get(&sim, "Boiler") < 70.0);
        assert!(get(&sim, "Room") < 10.0);
    }

    #[test]
    fn a_stuck_mixing_valve_keeps_the_flow_cold_at_a_cold_start() {
        let run = |stuck: bool| {
            let mut h = Heating::new();
            h.valve_stuck = stuck;
            let mut out = IoImage::new();
            out.set_bool("%QX0.0", true);
            out.set_bool("%QX0.1", true);
            out.set_real("%QW64", 27648.0);
            for _ in 0..900 {
                h.step(1.0, &out);
            }
            (h.flow_c(), h.boiler_c())
        };
        let (free_flow, _) = run(false);
        let (stuck_flow, boiler) = run(true);
        assert!(boiler > 50.0, "the boiler is warm: {boiler}");
        assert!(
            stuck_flow < free_flow - 10.0,
            "stuck {stuck_flow}, free {free_flow}"
        );
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Heating::new();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn scene_ids_are_unique() {
        let h = Heating::new();
        let scene = h.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
