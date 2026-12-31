//! Waste water neutralisation tank: a batch of acid or alkaline water is brought to pH 6..9 before it
//! may be discharged.
//!
//! The chemistry is the charge balance of strong acids and bases in water. With the net charge
//! `N = [H+] - [OH-]` (mol/L, the acid in excess counts positive) and the water product
//! `Kw = 1e-14`, the hydrogen ion concentration is `x = (N + sqrt(N^2 + 4 Kw)) / 2` and `pH = -log10 x`.
//! Dosing adds the reagent's charge, the feed adds the feed's, and the tank is perfectly mixed, so the
//! net charge in moles is simply summed and divided by the volume. The probe follows the bulk value
//! with a time constant of 3 s while the stirrer runs and 40 s in still liquid. The curve is very steep
//! around pH 7: one second of dosing moves a tank at pH 7 by about two pH units, which is why a
//! program doses in pulses and waits for the mixing.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const NEUTRAL_ST: &str = "\
(* Neutralisation tank: fill a batch, dose base or acid until the pH is 6.5..8.5 for 5 s, then
   discharge. Far from neutral (pH below 4 or above 10) the pump runs continuously; near neutral the
   curve is steep, so it doses 0.5 s pulses (smaller than the 6.5..8.5 window, so one pulse cannot jump across it) and waits 6 s after each for the stirrer to mix. Switch
   Alkaline feed selects an alkaline batch. Teaching example. *)
PROGRAM Neutral
VAR
    low    AT %IX0.0 : BOOL;
    high   AT %IX0.1 : BOOL;
    start  AT %IX1.0 : BOOL;
    ph_raw AT %IW64 : INT;     (* pH 0..14 = 0..27648 *)
    inlet  AT %QX0.0 : BOOL;
    base   AT %QX0.1 : BOOL;
    acid   AT %QX0.2 : BOOL;
    stir   AT %QX0.3 : BOOL;
    outlet AT %QX0.4 : BOOL;
    alarm  AT %QX0.5 : BOOL;
    ph     : REAL;
    step   : INT;
    need_base : BOOL;
    need_acid : BOOL;
    far_low   : BOOL;
    far_high  : BOOL;
    to_base   : BOOL;
    waiting   : BOOL;
    trig   : R_TRIG;
    pulse  : TP;
    pulse_end : F_TRIG;
    settle : TON;
    good   : TON;
    treat  : TON;
    filling : TON;
    drained : TON;
END_VAR

ph := INT_TO_REAL(ph_raw) * 14.0 / 27648.0;
need_base := ph < 6.5;
need_acid := ph > 8.5;
far_low := ph < 4.0;
far_high := ph > 10.0;

IF step = 0 AND start AND NOT high THEN
    step := 1;
END_IF;
IF step = 1 AND high THEN
    step := 2;
END_IF;

pulse_end(CLK := pulse.Q);
IF pulse_end.Q THEN
    waiting := TRUE;
END_IF;
settle(IN := waiting, PT := T#6s);
IF settle.Q THEN
    waiting := FALSE;
END_IF;
trig(CLK := step = 2 AND NOT pulse.Q AND NOT waiting AND (need_base OR need_acid) AND NOT far_low AND NOT far_high);
IF trig.Q THEN
    to_base := need_base;
END_IF;
pulse(IN := trig.Q, PT := T#500ms);

good(IN := step = 2 AND NOT need_base AND NOT need_acid AND NOT pulse.Q AND NOT waiting, PT := T#5s);
IF step = 2 AND good.Q THEN
    step := 3;
END_IF;
treat(IN := step = 2, PT := T#900s);
drained(IN := step = 3 AND NOT low, PT := T#8s);
IF step = 3 AND drained.Q THEN
    step := 0;
END_IF;

inlet := step = 1;
stir := step = 2;
base := (pulse.Q AND to_base) OR (step = 2 AND far_low);
acid := (pulse.Q AND NOT to_base) OR (step = 2 AND far_high);
outlet := step = 3;
filling(IN := step = 1, PT := T#150s);   (* a normal fill takes 100 s *)
alarm := treat.Q OR filling.Q;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Start",
        address: "%IX1.0",
        momentary: true,
    },
    Operator {
        label: "Alkaline feed",
        address: "%IX1.1",
        momentary: false,
    },
];

/// Tank volume at the high switch, m3 (the low switch trips at 2 percent of it).
pub const VOLUME_M3: f64 = 0.2;
/// Inflow and discharge when the valve is open, m3/s.
pub const FLOW_M3S: f64 = 0.002;
/// Discharge flow when its valve is open, m3/s (a smaller pipe than the inlet).
pub const OUT_FLOW_M3S: f64 = 0.0015;
/// Reagent strength, mol/m3 (0.1 mol/L), and pump flow, m3/s (0.01 L/s).
pub const REAGENT_MOL_M3: f64 = 100.0;
pub const DOSE_M3S: f64 = 1.0e-5;
/// Net charge of the feed, mol/m3: pH 3 acid water (+1) or pH 10.7 alkaline water (-0.5).
pub const ACID_FEED_MOL_M3: f64 = 1.0;
pub const ALKALINE_FEED_MOL_M3: f64 = -0.5;
const KW: f64 = 1.0e-14;
const VALVE_S: f64 = 0.05;
/// Discharge is allowed between these pH values.
pub const LIMIT_LOW: f64 = 6.0;
pub const LIMIT_HIGH: f64 = 9.0;

/// pH of water with net charge `n_mol_m3` (acid in excess positive), by the charge balance.
pub fn ph_of(n_mol_m3: f64) -> f64 {
    let n = n_mol_m3 / 1000.0; // mol/L
    let x = (n + (n * n + 4.0 * KW).sqrt()) / 2.0;
    -x.log10()
}

#[derive(Clone, Copy, Debug, Default)]
struct Valve {
    open: f64,
}

impl Valve {
    fn step(&mut self, dt: f64, command: bool) {
        let d = dt / VALVE_S;
        self.open = if command {
            (self.open + d).min(1.0)
        } else {
            (self.open - d).max(0.0)
        };
    }
}

pub struct Neutral {
    volume_m3: f64,
    /// Net charge in the tank, mol.
    charge_mol: f64,
    probe_ph: f64,
    inlet: Valve,
    outlet: Valve,
    base_on: bool,
    acid_on: bool,
    alkaline_feed: bool,
    batches: u32,
    bad_discharges: u32,
    /// pH of the water that left in the present discharge, volume weighted.
    out_volume: f64,
    out_ph_sum: f64,
    start_was_down: bool,
    /// Fault: the probe reads this many pH too high.
    pub probe_offset: f64,
    /// Fault: the base pump does not move any reagent.
    pub base_pump_dead: bool,
    /// Fault: the discharge valve is stuck open.
    pub outlet_stuck_open: bool,
}

impl Neutral {
    pub fn new() -> Self {
        Self {
            volume_m3: 0.0,
            charge_mol: 0.0,
            probe_ph: 7.0,
            inlet: Valve::default(),
            outlet: Valve::default(),
            base_on: false,
            acid_on: false,
            alkaline_feed: false,
            batches: 0,
            bad_discharges: 0,
            out_volume: 0.0,
            out_ph_sum: 0.0,
            start_was_down: false,
            probe_offset: 0.0,
            base_pump_dead: false,
            outlet_stuck_open: false,
        }
    }

    pub fn volume_m3(&self) -> f64 {
        self.volume_m3
    }

    pub fn ph(&self) -> f64 {
        if self.volume_m3 < 1e-6 {
            7.0
        } else {
            ph_of(self.charge_mol / self.volume_m3)
        }
    }

    pub fn probe_ph(&self) -> f64 {
        self.probe_ph
    }

    pub fn batches(&self) -> u32 {
        self.batches
    }

    /// Discharges whose volume weighted pH was outside 6..9.
    pub fn bad_discharges(&self) -> u32 {
        self.bad_discharges
    }

    pub fn set_alkaline_feed(&mut self, on: bool) {
        self.alkaline_feed = on;
    }

    #[cfg(test)]
    fn fill_with(&mut self, volume_m3: f64, charge_mol: f64) {
        self.volume_m3 = volume_m3;
        self.charge_mol = charge_mol;
        self.probe_ph = self.ph();
    }
}

impl Default for Neutral {
    fn default() -> Self {
        Self::new()
    }
}

fn counts(ph: f64) -> i64 {
    ((ph / 14.0).clamp(0.0, 1.0) * 27648.0).round() as i64
}

impl Plant for Neutral {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        self.inlet.step(dt_s, outputs.bool_at("%QX0.0"));
        self.outlet
            .step(dt_s, outputs.bool_at("%QX0.4") || self.outlet_stuck_open);
        self.base_on = outputs.bool_at("%QX0.1");
        self.acid_on = outputs.bool_at("%QX0.2");
        let stirring = outputs.bool_at("%QX0.3");

        // Feed in, up to the tank's volume.
        let room = (VOLUME_M3 * 1.05 - self.volume_m3).max(0.0);
        let q_in = (FLOW_M3S * self.inlet.open * dt_s).min(room);
        let feed = if self.alkaline_feed {
            ALKALINE_FEED_MOL_M3
        } else {
            ACID_FEED_MOL_M3
        };
        self.volume_m3 += q_in;
        self.charge_mol += q_in * feed;

        // Dosing: base carries charge -100 mol/m3 (it takes up acid), acid +100.
        if self.base_on && !self.base_pump_dead {
            let q = DOSE_M3S * dt_s;
            self.volume_m3 += q;
            self.charge_mol -= q * REAGENT_MOL_M3;
        }
        if self.acid_on {
            let q = DOSE_M3S * dt_s;
            self.volume_m3 += q;
            self.charge_mol += q * REAGENT_MOL_M3;
        }

        // Discharge: what leaves has the bulk charge concentration.
        let q_out = (OUT_FLOW_M3S * self.outlet.open * dt_s).min(self.volume_m3);
        if q_out > 0.0 {
            let ph = self.ph();
            self.out_volume += q_out;
            self.out_ph_sum += ph * q_out;
            let n = self.charge_mol / self.volume_m3;
            self.volume_m3 -= q_out;
            self.charge_mol = n * self.volume_m3;
        }
        if self.volume_m3 < 0.002 && self.out_volume > 0.05 {
            let mean = self.out_ph_sum / self.out_volume;
            self.batches += 1;
            if !(LIMIT_LOW..=LIMIT_HIGH).contains(&mean) {
                self.bad_discharges += 1;
            }
            self.out_volume = 0.0;
            self.out_ph_sum = 0.0;
            self.volume_m3 = 0.0;
            self.charge_mol = 0.0;
        }

        // The probe follows the bulk quickly while stirred.
        let bulk = self.ph();
        let tau = if stirring { 3.0 } else { 40.0 };
        self.probe_ph += (bulk - self.probe_ph) * (1.0 - (-dt_s / tau).exp());

        let mut inp = IoImage::new();
        inp.set_bool("%IX0.0", self.volume_m3 > 0.02 * VOLUME_M3);
        inp.set_bool("%IX0.1", self.volume_m3 >= VOLUME_M3);
        inp.set(
            "%IW64",
            IoValue::Int(counts(self.probe_ph + self.probe_offset)),
        );
        inp
    }

    fn reset(&mut self) {
        let (o, d, s, a) = (
            self.probe_offset,
            self.base_pump_dead,
            self.outlet_stuck_open,
            self.alkaline_feed,
        );
        *self = Self::new();
        self.probe_offset = o;
        self.base_pump_dead = d;
        self.outlet_stuck_open = s;
        self.alkaline_feed = a;
    }
}

const IDS: u64 = 1900;
const NT_TANK: u64 = IDS;
const NT_LIQUID: u64 = IDS + 1;
const NT_PIPE_IN: u64 = IDS + 2;
const NT_VALVE_IN: u64 = IDS + 3;
const NT_BARREL_BASE: u64 = IDS + 4;
const NT_BARREL_ACID: u64 = IDS + 5;
const NT_PUMP_BASE: u64 = IDS + 6;
const NT_PUMP_ACID: u64 = IDS + 7;
const NT_MOTOR: u64 = IDS + 8;
const NT_SHAFT: u64 = IDS + 9;
const NT_PADDLE: u64 = IDS + 10;
const NT_PROBE: u64 = IDS + 11;
const NT_VALVE_OUT: u64 = IDS + 12;
const NT_PIPE_OUT: u64 = IDS + 13;
const NT_LAMP: u64 = IDS + 14;
const NT_LOW: u64 = IDS + 15;
const NT_HIGH: u64 = IDS + 16;
const NT_TUBE_BASE: u64 = IDS + 17;
const NT_TUBE_ACID: u64 = IDS + 18;
const NT_LEG: u64 = IDS + 30; // 4
const NT_WALL: u64 = IDS + 34; // 3
const NT_BRIDGE: u64 = IDS + 37;
const NT_STUB: u64 = IDS + 38;
const NT_POST: u64 = IDS + 39;
// The horizontal tubes use the vertical tube's id + 10.

impl Demo for Neutral {
    fn kind(&self) -> DemoKind {
        DemoKind::Neutral
    }

    fn program(&self) -> &'static str {
        NEUTRAL_ST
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
                "pH probe reads 1.5 too high",
                "The probe reads 1.5 too high. An acid batch reads 4.5 instead of 3, so it is not far from neutral: the program doses 0.5 s pulses only, the batch takes about 47 minutes, the 900 s alarm lights long before the end, and the water is discharged acid (about pH 5) when the probe says 6.5",
                self.probe_offset != 0.0,
            ),
            FaultInfo::new(
                "Base pump dead",
                "The base pump runs but moves no reagent: the pH never rises and the alarm comes after 900 s",
                self.base_pump_dead,
            ),
            FaultInfo::new(
                "Discharge valve stuck open",
                "Water leaves while the tank fills (1.5 L/s out, 2 L/s in): untreated water is discharged, the tank fills slowly and the alarm comes after 150 s in the fill step",
                self.outlet_stuck_open,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "pH probe reads 1.5 too high" => self.probe_offset = if on { 1.5 } else { 0.0 },
            "Base pump dead" => self.base_pump_dead = on,
            "Discharge valve stuck open" => self.outlet_stuck_open = on,
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        self.start_was_down = operator.bool_at("%IX1.0");
        self.alkaline_feed = operator.bool_at("%IX1.1");
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[
                ("B1 low level", "%IX0.0", false),
                ("B2 high level", "%IX0.1", false),
                ("S1 start", "%IX1.0", false),
                ("S2 alkaline feed", "%IX1.1", false),
                ("Y1 inlet valve", "%QX0.0", true),
                ("M1 base pump", "%QX0.1", true),
                ("M2 acid pump", "%QX0.2", true),
                ("M3 stirrer", "%QX0.3", true),
                ("Y2 discharge valve", "%QX0.4", true),
                ("H1 alarm", "%QX0.5", true),
            ],
            inputs,
            outputs,
        );
        r.push(SignalRow {
            name: "B3 pH probe (0..14)",
            address: "%IW64",
            output: false,
            on: inputs.get("%IW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        // x along, y across (near edge), z up (base). The tank is an open vessel on four legs, its
        // front left open as a sight window so that the liquid can be seen.
        let mut b = Builder::new(2_400.0, 2_400.0);
        for (n, (lx, ly)) in [
            (-450.0, -480.0),
            (450.0, -480.0),
            (-450.0, 420.0),
            (450.0, 420.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.nbx(
                ItemKind::Other,
                NT_LEG + n as u64,
                (lx, ly, 0.0),
                (60.0, 60.0, 700.0),
                colour::STEEL_DARK,
                None,
            );
        }
        b.nbx(
            ItemKind::Other,
            NT_TANK,
            (0.0, -500.0, 700.0),
            (1_000.0, 1_000.0, 20.0),
            colour::STEEL,
            Some(format!(
                "Tank {:.0} L, pH {:.2}",
                self.volume_m3 * 1000.0,
                self.ph()
            )),
        );
        for (n, (wx, wy, sx, sy)) in [
            (0.0, 480.0, 1_000.0, 20.0),
            (-490.0, -500.0, 20.0, 1_000.0),
            (490.0, -500.0, 20.0, 1_000.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.nbx(
                ItemKind::Other,
                NT_WALL + n as u64,
                (wx, wy, 720.0),
                (sx, sy, 960.0),
                colour::STEEL,
                None,
            );
        }
        let h = (self.volume_m3 / VOLUME_M3).clamp(0.0, 1.05) as f32 * 940.0;
        if h > 4.0 {
            // Indicator colour: red acid, green neutral, violet alkaline.
            let p = self.ph();
            let tint = if p < 6.0 {
                [210, 80, 70]
            } else if p <= 9.0 {
                [80, 190, 110]
            } else {
                [140, 90, 200]
            };
            b.nbx(
                ItemKind::Other,
                NT_LIQUID,
                (0.0, -460.0, 720.0),
                (940.0, 920.0, h),
                tint,
                None,
            );
        }
        // Inlet from the left, into the side of the tank above the liquid.
        let inlet = self.inlet.open > 0.5;
        b.nbx(
            ItemKind::Other,
            NT_PIPE_IN,
            (-900.0, -35.0, 1_500.0),
            (800.0, 70.0, 70.0),
            colour::STEEL_DARK,
            None,
        );
        b.nbx(
            ItemKind::Device,
            NT_VALVE_IN,
            (-700.0, -70.0, 1_465.0),
            (140.0, 140.0, 140.0),
            lit(inlet),
            Some(signal_label("Y1 inlet valve", "%QX0.0", on_off(inlet))),
        );
        // Reagent barrels behind the tank, pumps on top of them and a tube from each pump up and
        // into the tank through its back wall.
        for (bid, pid, tid, x, name, address, on, tint) in [
            (
                NT_BARREL_BASE,
                NT_PUMP_BASE,
                NT_TUBE_BASE,
                -350.0_f32,
                "M1 base pump",
                "%QX0.1",
                self.base_on,
                [90, 140, 220],
            ),
            (
                NT_BARREL_ACID,
                NT_PUMP_ACID,
                NT_TUBE_ACID,
                350.0,
                "M2 acid pump",
                "%QX0.2",
                self.acid_on,
                [220, 120, 90],
            ),
        ] {
            b.nbx(
                ItemKind::Other,
                bid,
                (x, 900.0, 0.0),
                (320.0, 320.0, 600.0),
                tint,
                None,
            );
            b.nbx(
                ItemKind::Device,
                pid,
                (x, 980.0, 600.0),
                (160.0, 160.0, 120.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
            // Riser from the pump to the height of the tank's dosing point, then across to the tank.
            b.nbx(
                ItemKind::Other,
                tid,
                (x, 1_045.0, 720.0),
                (30.0, 30.0, 610.0),
                colour::STEEL_DARK,
                None,
            );
            b.nbx(
                ItemKind::Other,
                tid + 10,
                (x, 300.0, 1_300.0),
                (30.0, 775.0, 30.0),
                colour::STEEL_DARK,
                None,
            );
        }
        // Stirrer on a bridge over the open tank.
        let stir = outputs.bool_at("%QX0.3");
        b.nbx(
            ItemKind::Other,
            NT_BRIDGE,
            (0.0, -60.0, 1_680.0),
            (1_040.0, 120.0, 40.0),
            colour::STEEL,
            None,
        );
        b.nbx(
            ItemKind::Device,
            NT_MOTOR,
            (0.0, -120.0, 1_720.0),
            (240.0, 240.0, 200.0),
            lit(stir),
            Some(signal_label("M3 stirrer", "%QX0.3", on_off(stir))),
        );
        b.nbx(
            ItemKind::Other,
            NT_SHAFT,
            (0.0, -20.0, 800.0),
            (40.0, 40.0, 880.0),
            colour::STEEL,
            None,
        );
        b.nbx(
            ItemKind::Other,
            NT_PADDLE,
            (0.0, -30.0, 800.0),
            (500.0, 60.0, 40.0),
            colour::STEEL,
            None,
        );
        // pH probe hanging from the bridge, and the level switches on the side wall.
        b.nbx(
            ItemKind::Device,
            NT_PROBE,
            (380.0, -25.0, 900.0),
            (50.0, 50.0, 780.0),
            lit(self.probe_ph + self.probe_offset > 6.0),
            Some(signal_label(
                "B3 pH probe",
                "%IW64",
                &format!("pH {:.2}", self.probe_ph + self.probe_offset),
            )),
        );
        let lo = inputs.bool_at("%IX0.0");
        let hi = inputs.bool_at("%IX0.1");
        b.nbx(
            ItemKind::Device,
            NT_LOW,
            (-530.0, -30.0, 760.0),
            (60.0, 60.0, 60.0),
            lit(lo),
            Some(signal_label("B1 low level", "%IX0.0", on_off(lo))),
        );
        b.nbx(
            ItemKind::Device,
            NT_HIGH,
            (-530.0, -30.0, 1_600.0),
            (60.0, 60.0, 60.0),
            lit(hi),
            Some(signal_label("B2 high level", "%IX0.1", on_off(hi))),
        );
        // Discharge: a stub under the tank floor, the valve under it and the pipe to the front.
        let open = self.outlet.open > 0.5;
        b.nbx(
            ItemKind::Other,
            NT_STUB,
            (0.0, -35.0, 640.0),
            (70.0, 70.0, 60.0),
            colour::STEEL_DARK,
            None,
        );
        b.nbx(
            ItemKind::Device,
            NT_VALVE_OUT,
            (0.0, -70.0, 500.0),
            (140.0, 140.0, 140.0),
            lit(open),
            Some(signal_label(
                "Y2 discharge valve",
                "%QX0.4",
                &format!(
                    "{} ({:.0} % open)",
                    on_off(outputs.bool_at("%QX0.4")),
                    self.outlet.open * 100.0
                ),
            )),
        );
        b.nbx(
            ItemKind::Other,
            NT_PIPE_OUT,
            (0.0, -900.0, 535.0),
            (70.0, 830.0, 70.0),
            colour::STEEL_DARK,
            None,
        );
        // Alarm lamp on a post.
        let alarm = outputs.bool_at("%QX0.5");
        b.nbx(
            ItemKind::Other,
            NT_POST,
            (900.0, -20.0, 0.0),
            (40.0, 40.0, 300.0),
            colour::STEEL_DARK,
            None,
        );
        b.nbx(
            ItemKind::Device,
            NT_LAMP,
            (900.0, -40.0, 300.0),
            (80.0, 80.0, 80.0),
            if alarm { colour::LIT } else { colour::DARK },
            Some(signal_label("H1 alarm", "%QX0.5", on_off(alarm))),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Volume".into(), format!("{:.0} L", self.volume_m3 * 1000.0)),
            ("pH (true)".into(), format!("{:.2}", self.ph())),
            (
                "pH (probe)".into(),
                format!("{:.2}", self.probe_ph + self.probe_offset),
            ),
            ("Batches".into(), self.batches.to_string()),
            ("Illegal discharges".into(), self.bad_discharges.to_string()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn press(sim: &mut CoSim, address: &str) {
        sim.set_operator(address, true);
        sim.advance(0.2);
        sim.set_operator(address, false);
    }

    #[test]
    fn the_charge_balance_gives_the_textbook_ph() {
        // Strong acid 1e-3 mol/L: pH 3. Neutral: 7. Strong base 1e-3 mol/L: pOH 3, pH 11.
        assert!((ph_of(1.0) - 3.0).abs() < 1e-6, "{}", ph_of(1.0));
        assert!((ph_of(0.0) - 7.0).abs() < 1e-9);
        assert!((ph_of(-1.0) - 11.0).abs() < 1e-6, "{}", ph_of(-1.0));
        // 1e-7 mol/L of acid in water: x = (1e-7 + sqrt(1e-14 + 4e-14)) / 2 = 1.618e-7, pH 6.791.
        assert!((ph_of(1.0e-4) - 6.791).abs() < 0.001, "{}", ph_of(1.0e-4));
    }

    #[test]
    fn a_pulse_of_base_moves_a_neutral_tank_by_two_ph() {
        // 1 s of the pump: 1e-5 L... 1e-5 m3 * 100 mol/m3 = 1e-3 mol in 0.2 m3 = 5e-3 mol/m3 =
        // 5e-6 mol/L of base: pOH = 5.301, pH 8.699.
        let mut n = Neutral::new();
        n.fill_with(VOLUME_M3, 0.0);
        let mut out = IoImage::new();
        out.set_bool("%QX0.1", true);
        for _ in 0..100 {
            n.step(0.01, &out);
        }
        // The extra 10 mL of reagent adds 0.005 percent of volume and is negligible.
        assert!((n.ph() - 8.699).abs() < 0.01, "{}", n.ph());
    }

    #[test]
    fn neutralising_a_full_batch_takes_the_moles_over_the_dose_rate() {
        // 0.2 m3 at +1 mol/m3 carries 0.2 mol of acid excess; the pump gives 1e-3 mol/s: 200 s.
        let mut n = Neutral::new();
        n.fill_with(VOLUME_M3, 0.2);
        assert!((n.ph() - 3.0).abs() < 0.01);
        let mut out = IoImage::new();
        out.set_bool("%QX0.1", true);
        let mut t = 0.0_f64;
        while n.ph() < 6.99 && t < 400.0 {
            n.step(0.01, &out);
            t += 0.01;
        }
        // Dosing also dilutes slightly: 2 L of reagent in 200 L.
        assert!((t - 200.0).abs() < 4.0, "{t}");
    }

    #[test]
    fn the_probe_lags_less_while_stirred() {
        let mut still = Neutral::new();
        still.fill_with(VOLUME_M3, 0.2);
        still.probe_ph = 7.0;
        let mut stirred = Neutral::new();
        stirred.fill_with(VOLUME_M3, 0.2);
        stirred.probe_ph = 7.0;
        let idle = IoImage::new();
        let mut run = IoImage::new();
        run.set_bool("%QX0.3", true);
        for _ in 0..1000 {
            still.step(0.01, &idle);
            stirred.step(0.01, &run);
        }
        // After 10 s toward pH 3: 1 - exp(-10/3) = 0.964 stirred, 1 - exp(-10/40) = 0.221 still.
        let moved_stirred = (7.0 - stirred.probe_ph()) / 4.0;
        let moved_still = (7.0 - still.probe_ph()) / 4.0;
        assert!((moved_stirred - 0.964).abs() < 0.01, "{moved_stirred}");
        assert!((moved_still - 0.221).abs() < 0.01, "{moved_still}");
    }

    #[test]
    fn the_program_treats_and_discharges_an_acid_batch_within_limits() {
        let mut sim = CoSim::new(DemoKind::Neutral).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        let mut t = 0.0_f64;
        while sim.demo.status()[3].1 == "0" && t < 1500.0 {
            sim.advance(1.0);
            t += 1.0;
        }
        let st = sim.demo.status();
        assert_eq!(st[3].1, "1", "one batch: {st:?} after {t} s");
        assert_eq!(st[4].1, "0", "no illegal discharge: {st:?}");
    }

    #[test]
    fn the_program_neutralises_an_alkaline_batch_with_acid() {
        let mut sim = CoSim::new(DemoKind::Neutral).unwrap();
        sim.set_operator("%IX1.1", true);
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        let mut t = 0.0_f64;
        while sim.demo.status()[3].1 == "0" && t < 1500.0 {
            sim.advance(1.0);
            t += 1.0;
        }
        let st = sim.demo.status();
        assert_eq!(st[3].1, "1", "one batch: {st:?} after {t} s");
        assert_eq!(st[4].1, "0", "no illegal discharge: {st:?}");
    }

    fn ph_when_the_discharge_opens(alkaline: bool) -> f64 {
        let mut sim = CoSim::new(DemoKind::Neutral).unwrap();
        if alkaline {
            sim.set_operator("%IX1.1", true);
        }
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        for _ in 0..15_000 {
            sim.advance(0.1);
            if sim.outputs().bool_at("%QX0.4") {
                return sim.demo.status()[1].1.parse().unwrap();
            }
        }
        panic!("the discharge never opened");
    }

    #[test]
    fn a_healthy_acid_batch_takes_this_long() {
        let mut sim = CoSim::new(DemoKind::Neutral).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        let mut t = 0.0_f64;
        while !sim.outputs().bool_at("%QX0.4") && t < 3000.0 {
            sim.advance(1.0);
            t += 1.0;
        }
        // 100 s of filling, then dosing and mixing: measured 516 s.
        assert!((450.0..600.0).contains(&t), "the discharge opened at {t} s");
    }

    #[test]
    fn a_batch_leaves_well_inside_the_window_not_on_its_edge() {
        // One dosing pulse is 0.5 s x 1e-3 mol/s = 5e-4 mol; the 6.5..8.5 window is 6.9e-4 mol wide,
        // so the batch cannot end on the far edge of it.
        for alkaline in [false, true] {
            let ph = ph_when_the_discharge_opens(alkaline);
            assert!((6.6..=8.4).contains(&ph), "alkaline {alkaline}: pH {ph}");
        }
    }

    #[test]
    fn a_stuck_open_discharge_valve_is_noticed_while_filling() {
        let mut p = Neutral::new();
        p.outlet_stuck_open = true;
        let mut sim = CoSim::with_demo(Box::new(p), NEUTRAL_ST).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(200.0);
        assert!(
            sim.outputs().bool_at("%QX0.5"),
            "no alarm in the fill step: {:?}",
            sim.demo.status()
        );
        // It does fill, slowly: 0.5 L/s net.
        let volume: f64 = sim.demo.status()[0]
            .1
            .trim_end_matches(" L")
            .parse()
            .unwrap();
        assert!(volume > 50.0, "{volume} L");
    }

    #[test]
    fn a_drifted_probe_makes_the_plant_discharge_acid_water() {
        let mut demo = DemoKind::Neutral.build();
        demo.set_fault("pH probe reads 1.5 too high", true);
        let mut sim = CoSim::with_demo(demo, NEUTRAL_ST).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        let mut t = 0.0_f64;
        let mut alarm_at = None;
        while sim.demo.status()[3].1 == "0" && t < 3500.0 {
            sim.advance(1.0);
            t += 1.0;
            if alarm_at.is_none() && sim.outputs().bool_at("%QX0.5") {
                alarm_at = Some(t);
            }
        }
        let st = sim.demo.status();
        assert_eq!(st[3].1, "1", "{st:?}");
        // The program stops when the probe says 6.5, the water is at 5.0: below the limit of 6.
        assert_eq!(st[4].1, "1", "{st:?}");
        // The acid batch reads 4.5, not far from neutral, so it is dosed in 0.5 s pulses only: the batch takes
        // 40 minutes or so, and the 900 s alarm comes long before the end.
        let alarm = alarm_at.expect("the alarm lights");
        assert!((850.0..1100.0).contains(&alarm), "alarm at {alarm} s");
        assert!(t > 2000.0, "the batch took {t} s");
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Neutral::new();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn a_dead_base_pump_ends_in_the_alarm() {
        let mut demo = DemoKind::Neutral.build();
        demo.set_fault("Base pump dead", true);
        let mut sim = CoSim::with_demo(demo, NEUTRAL_ST).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(1100.0);
        assert!(
            sim.outputs().bool_at("%QX0.5"),
            "alarm after 900 s of treatment"
        );
        assert_eq!(sim.demo.status()[3].1, "0");
    }
}
