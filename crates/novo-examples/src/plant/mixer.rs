//! Batch mixing plant with two recipes: two ingredient tanks, a weighed mixing vessel with an
//! agitator and a steam heater, and a drain.
//!
//! The physics is a mass and energy balance. The ingredient tanks empty by Torricelli's law (the
//! flow falls with the square root of the fill), the vessel is weighed on a load cell (0..500 kg as
//! 0..27648 counts), the contents heat with the steam power minus the losses, and an ingredient at
//! ambient temperature cools the batch as it is added. The probe reads the bulk temperature; it only
//! follows quickly while the agitator runs. A heater that is not covered by liquid overheats: the
//! plant counts that as damage.

use novo_scene3d::scene::{ItemKind, Scene};

use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const MIXER_ST: &str = "\
(* Batch mixer, two recipes. Recipe 1: 60 kg A, 40 kg B, 40 C. Recipe 2 (switch): 30 kg A, 70 kg B,
   60 C. Start fills A, then B (the load cell adds up), then the agitator runs and the heater heats
   to the recipe temperature, holds it 20 s and drains the batch. Teaching example. *)
PROGRAM Mixer
VAR
    weight AT %IW64 : INT;     (* load cell, 0..27648 = 0..500 kg *)
    probe  AT %IW66 : INT;     (* temperature, 0..27648 = 0..100 C *)
    start  AT %IX1.0 : BOOL;
    recipe2 AT %IX1.1 : BOOL;  (* switch: recipe 2 *)
    fill_a AT %QX0.0 : BOOL;
    fill_b AT %QX0.1 : BOOL;
    stir   AT %QX0.2 : BOOL;
    heat   AT %QX0.3 : BOOL;
    drain  AT %QX0.4 : BOOL;
    done   AT %QX0.5 : BOOL;
    kg     : REAL;
    deg    : REAL;
    a_kg   : REAL;
    b_kg   : REAL;
    t_set  : REAL;
    step   : INT;
    hold   : TON;
    settle : TON;
END_VAR

kg := INT_TO_REAL(weight) * 500.0 / 27648.0;
deg := INT_TO_REAL(probe) * 100.0 / 27648.0;

IF step = 0 AND start THEN
    IF recipe2 THEN
        a_kg := 30.0; b_kg := 70.0; t_set := 60.0;
    ELSE
        a_kg := 60.0; b_kg := 40.0; t_set := 40.0;
    END_IF;
    step := 1;
END_IF;
IF step = 1 AND kg >= a_kg THEN
    step := 2;
END_IF;
settle(IN := step = 2, PT := T#1s);
IF step = 2 AND settle.Q THEN
    step := 3;
END_IF;
IF step = 3 AND kg >= a_kg + b_kg THEN
    step := 4;
END_IF;
IF step = 4 AND deg >= t_set THEN
    step := 5;
END_IF;
hold(IN := step = 5, PT := T#20s);
IF step = 5 AND hold.Q THEN
    step := 6;
END_IF;
IF step = 6 AND kg < 0.1 THEN
    step := 0;
END_IF;
fill_a := step = 1;
fill_b := step = 3;
stir := step >= 3 AND step <= 5;
heat := step = 4 OR (step = 5 AND deg < t_set - 1.0);
drain := step = 6;
done := step = 0 AND kg < 1.0;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Start",
        address: "%IX1.0",
        momentary: true,
    },
    Operator {
        label: "Recipe 2",
        address: "%IX1.1",
        momentary: false,
    },
];

/// Ingredient tanks: full contents, kg, and the flow of the open valve when full, kg/s.
pub const TANK_FULL_KG: f64 = 1000.0;
pub const FLOW_A_KGS: f64 = 5.0;
pub const FLOW_B_KGS: f64 = 2.5;
const DRAIN_KGS: f64 = 8.0;
pub const SPECIFIC_HEAT: f64 = 3800.0;
pub const HEATER_W: f64 = 40_000.0;
const LOSS_W_K: f64 = 20.0;
const AMBIENT_C: f64 = 20.0;
const VALVE_S: f64 = 0.05;
const SCALE_KG: f64 = 500.0;
const SCALE_C: f64 = 100.0;
/// The heater element is covered above this mass, kg.
const COVERED_KG: f64 = 40.0;

#[derive(Clone, Copy, Debug, Default)]
struct Valve {
    open: f64,
}

impl Valve {
    fn step(&mut self, dt: f64, command: bool, stuck: Option<bool>) {
        let cmd = stuck.unwrap_or(command);
        let d = dt / VALVE_S;
        self.open = if cmd {
            (self.open + d).min(1.0)
        } else {
            (self.open - d).max(0.0)
        };
    }
}

/// The plant.
pub struct Mixer {
    tank_a: f64,
    tank_b: f64,
    vessel_kg: f64,
    /// Fractions of the vessel by ingredient, kg of each.
    a_in: f64,
    b_in: f64,
    bulk_c: f64,
    probe_c: f64,
    va: Valve,
    vb: Valve,
    vd: Valve,
    batches: u32,
    last_batch: Option<(f64, f64, f64)>,
    peak_c: f64,
    /// Seconds the heater was on while uncovered.
    dry_heater_s: f64,
    draining_batch: Option<(f64, f64)>,
    start_was_down: bool,
    /// Fault: a valve stuck open or shut (None = works).
    pub valve_a_stuck: Option<bool>,
    pub valve_b_stuck: Option<bool>,
    /// Fault: the drain valve leaks at this kg/s even when closed.
    pub vessel_leak_kgs: f64,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            tank_a: TANK_FULL_KG,
            tank_b: TANK_FULL_KG,
            vessel_kg: 0.0,
            a_in: 0.0,
            b_in: 0.0,
            bulk_c: AMBIENT_C,
            probe_c: AMBIENT_C,
            va: Valve::default(),
            vb: Valve::default(),
            vd: Valve::default(),
            batches: 0,
            last_batch: None,
            peak_c: AMBIENT_C,
            dry_heater_s: 0.0,
            draining_batch: None,
            start_was_down: false,
            valve_a_stuck: None,
            valve_b_stuck: None,
            vessel_leak_kgs: 0.0,
        }
    }

    pub fn vessel_kg(&self) -> f64 {
        self.vessel_kg
    }

    pub fn bulk_c(&self) -> f64 {
        self.bulk_c
    }

    pub fn tank_a_kg(&self) -> f64 {
        self.tank_a
    }

    pub fn tank_b_kg(&self) -> f64 {
        self.tank_b
    }

    pub fn batches(&self) -> u32 {
        self.batches
    }

    pub fn last_batch(&self) -> Option<(f64, f64, f64)> {
        self.last_batch
    }

    pub fn dry_heater_s(&self) -> f64 {
        self.dry_heater_s
    }

    pub fn peak_c(&self) -> f64 {
        self.peak_c
    }

    /// Mass flow out of an ingredient tank holding `m` kg through a valve open by `open`.
    pub fn torricelli(q_full: f64, m: f64, open: f64) -> f64 {
        q_full * (m / TANK_FULL_KG).max(0.0).sqrt() * open
    }

    fn add_ingredient(&mut self, kg: f64, is_a: bool) {
        if kg <= 0.0 {
            return;
        }
        // Mixing with an ingredient at ambient temperature.
        let total = self.vessel_kg + kg;
        self.bulk_c = (self.bulk_c * self.vessel_kg + AMBIENT_C * kg) / total;
        self.vessel_kg = total;
        if is_a {
            self.a_in += kg;
        } else {
            self.b_in += kg;
        }
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

fn counts(value: f64, range: f64) -> i64 {
    ((value / range).clamp(0.0, 1.0) * 27648.0).round() as i64
}

impl Plant for Mixer {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        self.va
            .step(dt_s, outputs.bool_at("%QX0.0"), self.valve_a_stuck);
        self.vb
            .step(dt_s, outputs.bool_at("%QX0.1"), self.valve_b_stuck);
        self.vd.step(dt_s, outputs.bool_at("%QX0.4"), None);
        let stirring = outputs.bool_at("%QX0.2");
        let heating = outputs.bool_at("%QX0.3");

        // Ingredients flow in.
        let qa = Self::torricelli(FLOW_A_KGS, self.tank_a, self.va.open) * dt_s;
        let qb = Self::torricelli(FLOW_B_KGS, self.tank_b, self.vb.open) * dt_s;
        let qa = qa.min(self.tank_a);
        let qb = qb.min(self.tank_b);
        self.tank_a -= qa;
        self.tank_b -= qb;
        self.add_ingredient(qa, true);
        self.add_ingredient(qb, false);

        // Heat balance of the batch: steam power while the element is covered.
        if self.vessel_kg > 0.1 {
            let covered = self.vessel_kg >= COVERED_KG;
            let power = if heating {
                if covered {
                    HEATER_W
                } else {
                    self.dry_heater_s += dt_s;
                    0.0
                }
            } else {
                0.0
            };
            let loss = LOSS_W_K * (self.bulk_c - AMBIENT_C);
            self.bulk_c += (power - loss) * dt_s / (self.vessel_kg * SPECIFIC_HEAT);
        } else {
            self.bulk_c = AMBIENT_C;
        }
        // The probe sits in the liquid: quick while stirred, slow in still liquid.
        let tau = if stirring { 3.0 } else { 60.0 };
        self.probe_c += (self.bulk_c - self.probe_c) * (1.0 - (-dt_s / tau).exp());
        self.peak_c = self.peak_c.max(self.bulk_c);

        // Drain (and leak).
        let leak = self.vessel_leak_kgs;
        let out = ((DRAIN_KGS * self.vd.open + leak) * dt_s).min(self.vessel_kg);
        if out > 0.0 {
            if self.draining_batch.is_none() && self.vd.open > 0.5 {
                self.draining_batch = Some((self.a_in, self.b_in));
            }
            let frac = out / self.vessel_kg;
            self.a_in -= self.a_in * frac;
            self.b_in -= self.b_in * frac;
            self.vessel_kg -= out;
        }
        if self.vessel_kg < 0.2 && self.draining_batch.is_some() {
            if let Some((a, b)) = self.draining_batch.take() {
                self.batches += 1;
                self.last_batch = Some((a, b, self.peak_c.max(self.bulk_c)));
            }
            self.vessel_kg = 0.0;
            self.a_in = 0.0;
            self.b_in = 0.0;
            self.peak_c = AMBIENT_C;
        }

        let mut inp = IoImage::new();
        inp.set("%IW64", IoValue::Int(counts(self.vessel_kg, SCALE_KG)));
        inp.set("%IW66", IoValue::Int(counts(self.probe_c, SCALE_C)));
        inp
    }

    fn reset(&mut self) {
        let (a, b, l) = (self.valve_a_stuck, self.valve_b_stuck, self.vessel_leak_kgs);
        *self = Self::new();
        self.valve_a_stuck = a;
        self.valve_b_stuck = b;
        self.vessel_leak_kgs = l;
    }
}

const IDS: u64 = 1300;
const MX_TANK_A: u64 = IDS;
const MX_TANK_B: u64 = IDS + 1;
const MX_LEVEL_A: u64 = IDS + 2;
const MX_LEVEL_B: u64 = IDS + 3;
const MX_VESSEL: u64 = IDS + 4;
const MX_LIQUID: u64 = IDS + 5;
const MX_PIPE_A: u64 = IDS + 6;
const MX_PIPE_B: u64 = IDS + 7;
const MX_VALVE_A: u64 = IDS + 8;
const MX_VALVE_B: u64 = IDS + 9;
const MX_VALVE_D: u64 = IDS + 10;
const MX_MOTOR: u64 = IDS + 11;
const MX_SHAFT: u64 = IDS + 12;
const MX_PADDLE: u64 = IDS + 13;
const MX_COIL: u64 = IDS + 14;
const MX_CELL: u64 = IDS + 15; // 2
const MX_PROBE: u64 = IDS + 18;
const MX_STAND: u64 = IDS + 19; // 4
const MX_LAMP: u64 = IDS + 24;
const MX_DRAIN: u64 = IDS + 25;
const MX_STREAM_A: u64 = IDS + 26;
const MX_STREAM_B: u64 = IDS + 27;

impl Demo for Mixer {
    fn kind(&self) -> DemoKind {
        DemoKind::Mixer
    }

    fn program(&self) -> &'static str {
        MIXER_ST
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
                "Valve A stuck shut",
                "Ingredient A never flows: the load cell does not rise",
                self.valve_a_stuck == Some(false),
            ),
            FaultInfo::new(
                "Valve B stuck open",
                "Ingredient B keeps flowing past the recipe",
                self.valve_b_stuck == Some(true),
            ),
            FaultInfo::new(
                "Drain leaks",
                "The closed drain loses 0.5 kg/s: the weight sinks while heating",
                self.vessel_leak_kgs > 0.0,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Valve A stuck shut" => self.valve_a_stuck = on.then_some(false),
            "Valve B stuck open" => self.valve_b_stuck = on.then_some(true),
            "Drain leaks" => self.vessel_leak_kgs = if on { 0.5 } else { 0.0 },
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        self.start_was_down = operator.bool_at("%IX1.0");
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[
                ("S1 start", "%IX1.0", false),
                ("S2 recipe 2", "%IX1.1", false),
                ("Y1 valve A", "%QX0.0", true),
                ("Y2 valve B", "%QX0.1", true),
                ("M1 agitator", "%QX0.2", true),
                ("E1 heater", "%QX0.3", true),
                ("Y3 drain", "%QX0.4", true),
                ("H1 done", "%QX0.5", true),
            ],
            inputs,
            outputs,
        );
        r.push(SignalRow {
            name: "B1 load cell (0..500 kg)",
            address: "%IW64",
            output: false,
            on: inputs.get("%IW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r.push(SignalRow {
            name: "B2 probe (0..100 C)",
            address: "%IW66",
            output: false,
            on: inputs.get("%IW66").is_some_and(|v| v.as_real() > 0.0),
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let mut b = Builder::new(2_800.0, 3_000.0);
        // Ingredient tanks on legs: A left, B right, level shown as the liquid box.
        for (id, lid, x, kg, name, tint) in [
            (
                MX_TANK_A,
                MX_LEVEL_A,
                -900.0_f32,
                self.tank_a,
                "A",
                colour::SHORT_PRODUCT,
            ),
            (
                MX_TANK_B,
                MX_LEVEL_B,
                900.0,
                self.tank_b,
                "B",
                colour::LONG_PRODUCT,
            ),
        ] {
            b.bx(
                ItemKind::Other,
                id,
                (x, 0.0, 1_500.0),
                (700.0, 700.0, 900.0),
                colour::STEEL,
                Some(format!("Tank {name}: {kg:.0} kg")),
            );
            let h = (kg / TANK_FULL_KG).clamp(0.0, 1.0) as f32 * 860.0;
            if h > 4.0 {
                b.bx(
                    ItemKind::Other,
                    lid,
                    (x, 0.0, 1_520.0),
                    (640.0, 640.0, h),
                    tint,
                    None,
                );
            }
        }
        // Pipes with valves down to the vessel.
        for (id, vid, x, open, name, address) in [
            (
                MX_PIPE_A,
                MX_VALVE_A,
                -900.0_f32,
                self.va.open,
                "Y1 valve A",
                "%QX0.0",
            ),
            (
                MX_PIPE_B,
                MX_VALVE_B,
                900.0,
                self.vb.open,
                "Y2 valve B",
                "%QX0.1",
            ),
        ] {
            b.bx(
                ItemKind::Other,
                id,
                (x, 0.0, 1_050.0),
                (60.0, 60.0, 450.0),
                colour::STEEL_DARK,
                None,
            );
            b.bx(
                ItemKind::Device,
                vid,
                (x, 0.0, 1_200.0),
                (140.0, 140.0, 120.0),
                lit(open > 0.5),
                Some(signal_label(
                    name,
                    address,
                    // The output, and where the valve really is: it takes time to move.
                    &format!(
                        "{} ({:.0} % open)",
                        on_off(outputs.bool_at(address)),
                        open * 100.0
                    ),
                )),
            );
            if open > 0.5 {
                let sid = if x < 0.0 { MX_STREAM_A } else { MX_STREAM_B };
                b.bx(
                    ItemKind::Other,
                    sid,
                    (x * 0.35, 0.0, 700.0),
                    (30.0, 30.0, 330.0),
                    colour::LONG_PRODUCT,
                    None,
                );
            }
        }
        // Vessel on a weighing frame: four legs, two load cells.
        b.bx(
            ItemKind::Other,
            MX_VESSEL,
            (0.0, 0.0, 300.0),
            (900.0, 900.0, 700.0),
            colour::STEEL,
            Some(format!(
                "Vessel {:.1} kg, {:.1} C",
                self.vessel_kg, self.bulk_c
            )),
        );
        for (n, (x, y)) in [
            (-380.0_f32, -380.0),
            (380.0, -380.0),
            (-380.0, 380.0),
            (380.0, 380.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.bx(
                ItemKind::Other,
                MX_STAND + n as u64,
                (x, y, 0.0),
                (60.0, 60.0, 300.0),
                colour::STEEL_DARK,
                None,
            );
        }
        let wc = counts(self.vessel_kg, SCALE_KG);
        b.bx(
            ItemKind::Device,
            MX_CELL,
            (-380.0, -380.0, 250.0),
            (120.0, 120.0, 60.0),
            lit(wc > 0),
            Some(signal_label(
                "B1 load cell",
                "%IW64",
                &format!("{:.0} kg", self.vessel_kg),
            )),
        );
        b.bx(
            ItemKind::Other,
            MX_CELL + 1,
            (380.0, -380.0, 250.0),
            (120.0, 120.0, 60.0),
            colour::STEEL_DARK,
            None,
        );
        let lh = (self.vessel_kg / SCALE_KG).clamp(0.0, 1.0) as f32 * 660.0;
        if lh > 4.0 {
            let warm = ((self.bulk_c - AMBIENT_C) / 60.0).clamp(0.0, 1.0) as f32;
            let tint = [
                (80.0 + 150.0 * warm) as u8,
                (140.0 - 50.0 * warm) as u8,
                (200.0 - 140.0 * warm) as u8,
            ];
            b.bx(
                ItemKind::Other,
                MX_LIQUID,
                (0.0, 0.0, 320.0),
                (820.0, 820.0, lh),
                tint,
                None,
            );
        }
        // Heater coil: glows while on.
        let heater = outputs.bool_at("%QX0.3");
        b.bx(
            ItemKind::Device,
            MX_COIL,
            (0.0, 0.0, 310.0),
            (700.0, 700.0, 30.0),
            if heater { [240, 110, 40] } else { colour::DARK },
            Some(signal_label("E1 heater", "%QX0.3", on_off(heater))),
        );
        // Agitator: motor on top, shaft, paddle that turns with a flash.
        let stir = outputs.bool_at("%QX0.2");
        b.bx(
            ItemKind::Device,
            MX_MOTOR,
            (0.0, 0.0, 1_000.0),
            (220.0, 220.0, 200.0),
            lit(stir),
            Some(signal_label("M1 agitator", "%QX0.2", on_off(stir))),
        );
        b.bx(
            ItemKind::Other,
            MX_SHAFT,
            (0.0, 0.0, 400.0),
            (40.0, 40.0, 600.0),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Other,
            MX_PADDLE,
            (0.0, 0.0, 450.0),
            (500.0, 60.0, 40.0),
            colour::STEEL,
            None,
        );
        b.bx(
            ItemKind::Device,
            MX_PROBE,
            (330.0, 0.0, 600.0),
            (50.0, 50.0, 420.0),
            lit(self.probe_c > 30.0),
            Some(signal_label(
                "B2 probe",
                "%IW66",
                &format!("{:.1} C", self.probe_c),
            )),
        );
        // Drain valve and pipe below the vessel.
        b.bx(
            ItemKind::Device,
            MX_VALVE_D,
            (0.0, 460.0, 330.0),
            (140.0, 140.0, 120.0),
            lit(self.vd.open > 0.5),
            Some(signal_label(
                "Y3 drain",
                "%QX0.4",
                &format!(
                    "{} ({:.0} % open)",
                    on_off(outputs.bool_at("%QX0.4")),
                    self.vd.open * 100.0
                ),
            )),
        );
        b.bx(
            ItemKind::Other,
            MX_DRAIN,
            (0.0, 700.0, 200.0),
            (120.0, 420.0, 40.0),
            colour::STEEL_DARK,
            None,
        );
        let done = outputs.bool_at("%QX0.5");
        b.bx(
            ItemKind::Device,
            MX_LAMP,
            (1_300.0, -500.0, 300.0),
            (80.0, 80.0, 80.0),
            if done { colour::LIT } else { colour::DARK },
            Some(signal_label("H1 done", "%QX0.5", on_off(done))),
        );
        let _ = inputs;
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Vessel".into(), format!("{:.1} kg", self.vessel_kg)),
            ("Temperature".into(), format!("{:.1} C", self.bulk_c)),
            ("Batches".into(), self.batches.to_string()),
            (
                "Last batch".into(),
                self.last_batch.map_or("-".into(), |(a, b, t)| {
                    format!("A {a:.1} kg, B {b:.1} kg, peak {t:.0} C")
                }),
            ),
            (
                "Tank A / B".into(),
                format!("{:.0} / {:.0} kg", self.tank_a, self.tank_b),
            ),
            ("Heater dry".into(), format!("{:.0} s", self.dry_heater_s)),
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
    fn a_tank_empties_by_torricellis_law() {
        // dm/dt = -q0 sqrt(m/M): sqrt(m) = sqrt(M) - q0 t / (2 sqrt(M)). M = 1000, q0 = 5 kg/s,
        // t = 100 s: sqrt(m) = 31.623 - 7.906 = 23.717, m = 562.5 kg.
        let mut m = Mixer::new();
        m.va.open = 1.0;
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        for _ in 0..10_000 {
            m.step(0.01, &out);
        }
        // The valve starts open, so nothing is lost to its opening.
        assert!((m.tank_a_kg() - 562.5).abs() < 1.5, "{}", m.tank_a_kg());
        // What left the tank is in the vessel.
        assert!((TANK_FULL_KG - m.tank_a_kg() - m.vessel_kg()).abs() < 1e-6);
    }

    #[test]
    fn heating_follows_the_energy_balance() {
        // 100 kg at 3800 J/(kg K) is 380 kJ/K; 40 kW for 60 s is 2.4 MJ: +6.316 K (the loss of
        // about 20 W/K * 3 K is 0.2 percent). The load cell shows 100 kg as 5530 counts.
        let mut m = Mixer::new();
        m.vessel_kg = 100.0;
        let mut out = IoImage::new();
        out.set_bool("%QX0.3", true);
        out.set_bool("%QX0.2", true);
        for _ in 0..6_000 {
            m.step(0.01, &out);
        }
        assert!((m.bulk_c() - 20.0 - 6.31).abs() < 0.1, "{}", m.bulk_c());
        let counts = m
            .step(0.01, &IoImage::new())
            .get("%IW64")
            .unwrap()
            .as_real();
        assert_eq!(counts, 5530.0);
    }

    #[test]
    fn an_ingredient_at_ambient_cools_the_batch() {
        // 50 kg at 60 C plus 50 kg at 20 C: (50*60 + 50*20)/100 = 40 C.
        let mut m = Mixer::new();
        m.vessel_kg = 50.0;
        m.bulk_c = 60.0;
        m.add_ingredient(50.0, true);
        assert!((m.bulk_c() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn recipe_one_makes_a_batch_of_60_kg_a_and_40_kg_b_at_40_c() {
        let mut sim = CoSim::new(DemoKind::Mixer).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(600.0);
        let status = sim.demo.status();
        let batch = &status.iter().find(|(k, _)| k == "Last batch").unwrap().1;
        assert!(batch.starts_with("A 60"), "{status:?}");
        // A 0.05 s valve closing at 5 kg/s overshoots by at most a quarter kilogram each.
        let a: f64 = batch[2..].split(' ').next().unwrap().parse().unwrap();
        assert!((a - 60.0).abs() < 1.0, "{a}");
        assert!(
            batch.contains("B 40") || batch.contains("B 41") || batch.contains("B 39"),
            "{batch}"
        );
        assert_eq!(status.iter().find(|(k, _)| k == "Batches").unwrap().1, "1");
        assert_eq!(
            status.iter().find(|(k, _)| k == "Heater dry").unwrap().1,
            "0 s"
        );
    }

    #[test]
    fn recipe_two_changes_masses_and_temperature() {
        let mut sim = CoSim::new(DemoKind::Mixer).unwrap();
        sim.set_operator("%IX1.1", true);
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(700.0);
        let status = sim.demo.status();
        let batch = &status.iter().find(|(k, _)| k == "Last batch").unwrap().1;
        assert!(batch.starts_with("A 30"), "{batch}");
        assert!(
            batch.contains("peak 60") || batch.contains("peak 61"),
            "{batch}"
        );
    }

    #[test]
    fn a_heater_without_liquid_over_it_is_counted() {
        let mut m = Mixer::new();
        m.vessel_kg = 20.0;
        let mut out = IoImage::new();
        out.set_bool("%QX0.3", true);
        for _ in 0..500 {
            m.step(0.01, &out);
        }
        assert!((m.dry_heater_s() - 5.0).abs() < 0.05);
    }

    #[test]
    fn a_still_liquid_reads_late() {
        // Without the agitator the probe lags the bulk with 60 s: after 10 s of a 5 K step it has
        // gone 5 * (1 - e^(-10/60)) = 0.77 K. With the agitator (3 s): 4.82 K.
        let mut still = Mixer::new();
        still.vessel_kg = 100.0;
        still.bulk_c = 25.0;
        let mut stirred = Mixer::new();
        stirred.vessel_kg = 100.0;
        stirred.bulk_c = 25.0;
        let off = IoImage::new();
        let mut on = IoImage::new();
        on.set_bool("%QX0.2", true);
        for _ in 0..1000 {
            still.step(0.01, &off);
            stirred.step(0.01, &on);
        }
        assert!(
            (still.probe_c - 20.0 - 0.77).abs() < 0.1,
            "{}",
            still.probe_c
        );
        assert!(
            (stirred.probe_c - 20.0 - 4.82).abs() < 0.15,
            "{}",
            stirred.probe_c
        );
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut m = Mixer::new();
        m.vessel_kg = 200.0;
        m.va.open = 1.0;
        m.vb.open = 1.0;
        let scene = m.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
