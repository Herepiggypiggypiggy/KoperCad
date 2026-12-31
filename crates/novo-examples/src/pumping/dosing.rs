//! Chemical dosing into a pipe before a contact tank: metering pumps give a solution in proportion to
//! the water, the water stays a while in the tank, and an analyser at the outlet says what is left.
//!
//! The contact tank is a row of equal mixed cells, the usual model for a tank between fully mixed and
//! plug flow; its share `t10 / T` follows from the number of cells. The water uses up a part of the
//! chemical at once (its demand) and the rest decays at a constant rate per hour. Each cell's balance
//! is solved exactly over a step. Estimates, not modelled: the chemistry behind demand and decay (pH,
//! temperature, by-products) and the strokes of the pump within a minute.

use serde::{Deserialize, Serialize};

/// The project property that holds a [`DosingSpec`] as TOML.
pub const DOSING_KEY: &str = "process.dosing";
/// The device property that says what a contact watches ([`Watch::key`]).
pub const WATCH_KEY: &str = "process.dosing_watch";
/// Water below this share of the design flow does not close the flow switch (planning).
pub const FLOW_SHARE: f64 = 0.1;
/// The float in the dosing tank opens below this share of its content.
pub const EMPTY_SHARE: f64 = 0.1;
/// A metering pump follows its signal down to this share of its full delivery (planning).
pub const LEAST_STROKE: f64 = 0.02;
/// Share of a full tank that leaks into the bund in an hour, when it leaks.
const LEAK_PER_HOUR: f64 = 0.05;
/// Liquid that lifts the float in the bund, l.
const BUND_L: f64 = 1.0;
/// Longest step of the integration, seconds.
pub const MAX_STEP_S: f64 = 2.0;
/// More cells than this and a tank counts as a pipe.
pub const MOST_CELLS: usize = 40;

/// What a contact of the station watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watch {
    /// Water flows in the pipe.
    Flow,
    /// Solution in the tank.
    Tank,
    /// Liquid in the bund around the tank.
    Bund,
    /// Enough of the chemical left at the outlet.
    Residual,
}

impl Watch {
    pub const ALL: [Watch; 4] = [Watch::Flow, Watch::Tank, Watch::Bund, Watch::Residual];

    pub fn key(self) -> &'static str {
        match self {
            Watch::Flow => "flow",
            Watch::Tank => "tank",
            Watch::Bund => "bund",
            Watch::Residual => "residual",
        }
    }

    pub fn parse(key: &str) -> Option<Watch> {
        Watch::ALL.into_iter().find(|w| w.key() == key)
    }
}

/// The station, as the project keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DosingSpec {
    pub design_flow_m3h: f64,
    /// Wanted dose, mg of the chemical per litre of water.
    pub dose_mg_l: f64,
    /// Chemical in the solution, g/l.
    pub solution_g_l: f64,
    /// Full delivery of one metering pump, l/h.
    pub pump_lph: f64,
    /// The pumps follow the flow meter; else they give the same whatever flows.
    pub proportional: bool,
    pub tank_l: f64,
    pub contact_m3: f64,
    /// Mixed cells in a row that stand for the contact tank.
    pub cells: usize,
    /// What the water uses up at once, mg/l, and the share that decays in an hour.
    pub demand_mg_l: f64,
    pub decay_per_h: f64,
    /// The analyser reports less than this.
    pub min_residual_mg_l: f64,
}

/// Solution that gives a dose, l/h. Formula on the inputs.
pub fn delivery_lph(flow_m3h: f64, dose_mg_l: f64, solution_g_l: f64) -> f64 {
    super::treatment::dosing_lph(flow_m3h, dose_mg_l, solution_g_l)
}

/// Share of the mean stay after which a tenth of the water has left a row of `cells` equal mixed
/// cells. Exact for that model.
pub fn t10_share(cells: usize) -> f64 {
    let n = cells.clamp(1, MOST_CELLS) as f64;
    // Share of the water that left by `x` times the mean stay.
    let left = |x: f64| {
        let (mut term, mut sum) = (1.0, 1.0);
        for i in 1..cells.clamp(1, MOST_CELLS) {
            term *= n * x / i as f64;
            sum += term;
        }
        1.0 - (-n * x).exp() * sum
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..50 {
        let x = 0.5 * (low + high);
        if left(x) < 0.1 {
            low = x;
        } else {
            high = x;
        }
    }
    0.5 * (low + high)
}

impl DosingSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<DosingSpec, String> {
        let spec: DosingSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        spec.check()?;
        Ok(spec)
    }

    /// Says in one sentence what no station can do.
    pub fn check(&self) -> Result<(), String> {
        let positive = [
            self.design_flow_m3h,
            self.dose_mg_l,
            self.solution_g_l,
            self.pump_lph,
            self.tank_l,
            self.contact_m3,
        ];
        let not_negative = [self.demand_mg_l, self.decay_per_h, self.min_residual_mg_l];
        if !positive.iter().all(|v| v.is_finite() && *v > 0.0)
            || !not_negative.iter().all(|v| v.is_finite() && *v >= 0.0)
            || !(1..=MOST_CELLS).contains(&self.cells)
        {
            return Err("a flow, dose or size of the dosing station is out of range".into());
        }
        if self.design_lph() > self.pump_lph * 1.0001 {
            return Err(format!(
                "the dose takes {:.1} l/h and the pump gives {:.1} l/h at most",
                self.design_lph(),
                self.pump_lph
            ));
        }
        Ok(())
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("plain numbers")
    }

    /// Delivery that gives the dose at the design flow, l/h.
    pub fn design_lph(&self) -> f64 {
        delivery_lph(self.design_flow_m3h, self.dose_mg_l, self.solution_g_l)
    }

    /// Share of its full delivery a running pump gives with this flow in the pipe.
    pub fn stroke(&self, flow_m3h: f64) -> f64 {
        let at_design = self.design_lph() / self.pump_lph;
        if self.proportional {
            (at_design * flow_m3h / self.design_flow_m3h).clamp(LEAST_STROKE, 1.0)
        } else {
            at_design
        }
    }

    /// Mean time the water is in the contact tank, minutes; `None` without flow.
    pub fn stay_min(&self, flow_m3h: f64) -> Option<f64> {
        (flow_m3h > 0.0).then_some(self.contact_m3 / flow_m3h * 60.0)
    }

    /// What is left at the outlet after a long time at this flow and dose. Exact for the model.
    pub fn settled_mg_l(&self, flow_m3h: f64, dose_mg_l: f64) -> f64 {
        let Some(stay) = self.stay_min(flow_m3h) else {
            return 0.0;
        };
        let n = self.cells as f64;
        let start = (dose_mg_l - self.demand_mg_l).max(0.0);
        start / (1.0 + self.decay_per_h * stay / 60.0 / n).powi(self.cells as i32)
    }
}

/// One metering pump and what it did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Metering {
    /// Solution it gives now, l/h, and since the start, l.
    pub lph: f64,
    pub given_l: f64,
    pub running: bool,
    pub starts: usize,
    /// Gas in the pump head: it runs and gives nothing.
    pub gas: bool,
}

/// The station in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Dosing {
    pub spec: DosingSpec,
    pub flow_m3h: f64,
    pub tank_l: f64,
    pub bund_l: f64,
    pub time_s: f64,
    pub pumps: Vec<Metering>,
    /// What the pumps bring into the water now, mg/l.
    pub dose_mg_l: f64,
    /// What each cell of the contact tank holds, mg/l.
    pub cells: Vec<f64>,
    pub leaks: bool,
    /// A contact that hangs, whatever the water does.
    pub stuck: [Option<bool>; 4],
}

impl Dosing {
    /// A full tank, half the design flow and a contact tank with clean water.
    pub fn new(spec: DosingSpec, pumps: usize) -> Dosing {
        Dosing {
            flow_m3h: 0.5 * spec.design_flow_m3h,
            tank_l: spec.tank_l,
            bund_l: 0.0,
            time_s: 0.0,
            pumps: vec![Metering::default(); pumps],
            dose_mg_l: 0.0,
            cells: vec![0.0; spec.cells],
            leaks: false,
            stuck: [None; 4],
            spec,
        }
    }

    /// The contact tank as it is after the pumps dosed this flow for a long time.
    pub fn settle(&mut self) {
        let dose = self.spec.stroke(self.flow_m3h) * self.spec.pump_lph * self.spec.solution_g_l
            / self.flow_m3h.max(1e-9);
        for (i, cell) in self.cells.iter_mut().enumerate() {
            // The first cells of a tank are a shorter tank.
            let part = DosingSpec {
                cells: i + 1,
                contact_m3: self.spec.contact_m3 * (i + 1) as f64 / self.spec.cells as f64,
                ..self.spec.clone()
            };
            *cell = part.settled_mg_l(self.flow_m3h, dose);
        }
    }

    /// Clean water in the contact tank.
    pub fn flush(&mut self) {
        self.cells.fill(0.0);
    }

    /// The same station from the start, with what the person set.
    pub fn at_rest(&self) -> Dosing {
        Dosing {
            flow_m3h: self.flow_m3h,
            leaks: self.leaks,
            stuck: self.stuck,
            pumps: self
                .pumps
                .iter()
                .map(|p| Metering {
                    gas: p.gas,
                    ..Metering::default()
                })
                .collect(),
            ..Dosing::new(self.spec.clone(), self.pumps.len())
        }
    }

    /// Chemical left in the water that leaves the contact tank, mg/l.
    pub fn residual_mg_l(&self) -> f64 {
        self.cells.last().copied().unwrap_or(0.0)
    }

    /// Whether a contact says that what it watches is the case.
    pub fn holds(&self, watch: Watch) -> bool {
        self.stuck[watch as usize].unwrap_or(match watch {
            Watch::Flow => self.flow_m3h >= FLOW_SHARE * self.spec.design_flow_m3h,
            Watch::Tank => self.tank_l > EMPTY_SHARE * self.spec.tank_l,
            Watch::Bund => self.bund_l >= BUND_L,
            Watch::Residual => self.residual_mg_l() >= self.spec.min_residual_mg_l,
        })
    }

    /// Lets `dt_s` seconds pass; `on` says which pumps have voltage.
    pub fn step(&mut self, dt_s: f64, on: &[bool]) {
        if !(dt_s.is_finite() && dt_s >= 0.0) {
            return;
        }
        for (i, pump) in self.pumps.iter_mut().enumerate() {
            let runs = on.get(i).copied().unwrap_or(false);
            pump.starts += usize::from(runs && !pump.running);
            pump.running = runs;
        }
        let steps = (dt_s / MAX_STEP_S).ceil().max(1.0) as usize;
        for _ in 0..steps {
            self.small_step(dt_s / steps as f64);
        }
    }

    fn small_step(&mut self, dt_s: f64) {
        let hours = dt_s / 3600.0;
        let stroke = self.spec.stroke(self.flow_m3h);
        let mut given = 0.0;
        for pump in &mut self.pumps {
            let l = if pump.running && !pump.gas {
                (stroke * self.spec.pump_lph * hours).min(self.tank_l - given)
            } else {
                0.0
            };
            pump.lph = if hours > 0.0 { l / hours } else { 0.0 };
            pump.given_l += l;
            given += l;
        }
        self.tank_l -= given;
        if self.leaks {
            let lost = (LEAK_PER_HOUR * self.spec.tank_l * hours).min(self.tank_l);
            self.tank_l -= lost;
            self.bund_l += lost;
        }
        // Grams into the pipe. In standing water they pile up at the injection point: they count
        // for the first cell.
        let grams = given * self.spec.solution_g_l;
        let water = self.flow_m3h * hours;
        self.dose_mg_l = if water > 0.0 { grams / water } else { 0.0 };
        let cell_m3 = self.spec.contact_m3 / self.cells.len() as f64;
        let turn = self.flow_m3h / cell_m3;
        let rate = turn + self.spec.decay_per_h;
        let mut inlet = (self.dose_mg_l - self.spec.demand_mg_l).max(0.0);
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if i == 0 && water <= 0.0 {
                *cell += grams / cell_m3;
            }
            let was = *cell;
            if rate > 0.0 {
                let end = turn * inlet / rate;
                *cell = end + (was - end) * (-rate * hours).exp();
            }
            // What left on the way to the next cell: the mean over the step.
            inlet = 0.5 * (was + *cell);
        }
        self.time_s += dt_s;
    }

    /// Days the tank lasts at this delivery; `None` when nothing is given.
    pub fn tank_days(&self) -> Option<f64> {
        let lph: f64 = self.pumps.iter().map(|p| p.lph).sum();
        (lph > 0.0).then(|| (self.tank_l - EMPTY_SHARE * self.spec.tank_l).max(0.0) / lph / 24.0)
    }

    /// Chemical left at the outlet times the time a tenth of the water has left in, mg/l min.
    pub fn ct_mg_min_l(&self) -> Option<f64> {
        let stay = self.spec.stay_min(self.flow_m3h)?;
        Some(self.residual_mg_l() * stay * t10_share(self.spec.cells))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40 m3/h, 2 mg/l out of a 25 g/l solution, half an hour in a tank with baffles.
    fn spec() -> DosingSpec {
        DosingSpec {
            design_flow_m3h: 40.0,
            dose_mg_l: 2.0,
            solution_g_l: 25.0,
            pump_lph: 4.0,
            proportional: true,
            tank_l: 100.0,
            contact_m3: 20.0,
            cells: 4,
            demand_mg_l: 0.6,
            decay_per_h: 0.4,
            min_residual_mg_l: 0.5,
        }
    }

    fn hours(s: &mut Dosing, hours: usize, on: &[bool]) {
        for _ in 0..hours * 360 {
            s.step(10.0, on);
        }
    }

    #[test]
    fn the_delivery_is_the_dose_over_the_strength() {
        // 40 m3/h of 2 mg/l is 80 g/h; at 25 g/l that is 3.2 l/h.
        assert!((spec().design_lph() - 3.2).abs() < 1e-12);
    }

    /// One mixed tank: a tenth has left after -ln(0.9) of the mean stay. More cells come nearer to
    /// plug flow.
    #[test]
    fn a_tank_with_more_cells_holds_the_water_longer() {
        assert!((t10_share(1) - 0.105_360_5).abs() < 1e-6);
        assert!((t10_share(2) - 0.265_9).abs() < 1e-3);
        assert!((1..MOST_CELLS).all(|n| t10_share(n) < t10_share(n + 1)));
        assert!(t10_share(MOST_CELLS) < 1.0);
    }

    #[test]
    fn the_outlet_settles_where_the_formula_says() {
        let mut s = Dosing::new(spec(), 1);
        s.flow_m3h = 40.0;
        hours(&mut s, 6, &[true]);
        assert!((s.dose_mg_l - 2.0).abs() < 1e-9);
        let exact = s.spec.settled_mg_l(40.0, 2.0);
        assert!((s.residual_mg_l() - exact).abs() < 1e-3, "{exact}");
        assert!(exact > 1.1 && exact < 1.4, "{exact}");
        assert!(s.holds(Watch::Residual));
    }

    #[test]
    fn a_settled_tank_stays_as_it_is() {
        let mut s = Dosing::new(spec(), 1);
        s.settle();
        let was = s.cells.clone();
        hours(&mut s, 2, &[true]);
        for (now, was) in s.cells.iter().zip(was) {
            assert!((now - was).abs() < 1e-3, "{now} {was}");
        }
        s.flush();
        assert_eq!(s.residual_mg_l(), 0.0);
    }

    #[test]
    fn a_pump_that_follows_the_meter_keeps_the_dose_and_a_fixed_one_does_not() {
        for (proportional, dose) in [(true, 2.0), (false, 8.0)] {
            let mut s = Dosing::new(
                DosingSpec {
                    proportional,
                    ..spec()
                },
                1,
            );
            s.flow_m3h = 10.0;
            s.step(60.0, &[true]);
            assert!((s.dose_mg_l - dose).abs() < 1e-9, "{}", s.dose_mg_l);
        }
    }

    /// Grams given are grams that left, grams decayed and grams in the tank.
    #[test]
    fn no_chemical_is_lost_without_demand_and_decay() {
        let mut s = Dosing::new(
            DosingSpec {
                demand_mg_l: 0.0,
                decay_per_h: 0.0,
                ..spec()
            },
            1,
        );
        s.flow_m3h = 30.0;
        let mut out = 0.0;
        for i in 0..3600 {
            let was = s.residual_mg_l();
            s.step(1.0, &[i < 2400]);
            out += 0.5 * (was + s.residual_mg_l()) * 30.0 / 3600.0;
        }
        let kept: f64 = s.cells.iter().sum::<f64>() * 5.0;
        let given = s.pumps[0].given_l * 25.0;
        assert!(
            (given - out - kept).abs() / given < 1e-3,
            "{given} {out} {kept}"
        );
        assert!((100.0 - s.tank_l - s.pumps[0].given_l).abs() < 1e-9);
    }

    #[test]
    fn a_pump_that_runs_in_standing_water_piles_the_chemical_up() {
        let mut s = Dosing::new(spec(), 1);
        s.flow_m3h = 0.0;
        assert!(!s.holds(Watch::Flow));
        hours(&mut s, 5, &[true]);
        assert!(s.pumps[0].given_l > 0.3);
        assert!(s.cells[0] > 0.5 && s.cells[1] == 0.0, "{:?}", s.cells);
        // The slug goes on when the water runs again.
        s.flow_m3h = 40.0;
        s.step(300.0, &[false]);
        assert!(s.cells[1] > 0.1);
    }

    #[test]
    fn gas_an_empty_tank_and_a_leak_show_at_their_contacts() {
        let mut s = Dosing::new(spec(), 2);
        s.flow_m3h = 40.0;
        hours(&mut s, 4, &[true, false]);
        s.pumps[0].gas = true;
        hours(&mut s, 3, &[true, false]);
        assert!(s.pumps[0].running && s.pumps[0].lph == 0.0);
        assert!(!s.holds(Watch::Residual));
        hours(&mut s, 4, &[false, true]);
        assert!(s.holds(Watch::Residual));
        s.leaks = true;
        hours(&mut s, 1, &[false, true]);
        assert!(s.holds(Watch::Bund) && s.holds(Watch::Tank));
        hours(&mut s, 24, &[false, true]);
        assert!(!s.holds(Watch::Tank));
        assert_eq!(s.at_rest().tank_l, 100.0);
        assert!(s.at_rest().pumps[0].gas);
    }

    #[test]
    fn the_property_comes_back_as_it_was() {
        let s = spec();
        assert_eq!(DosingSpec::parse(&s.to_toml()).unwrap(), s);
        let small = DosingSpec {
            pump_lph: 2.0,
            ..spec()
        };
        let e = DosingSpec::parse(&small.to_toml()).unwrap_err();
        assert!(e.contains("3.2 l/h"), "{e}");
    }
}
