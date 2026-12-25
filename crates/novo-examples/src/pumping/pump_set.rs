//! Pumps in parallel on one pipe: where they work, what that costs in energy and whether a frequency
//! drive would pay.
//!
//! The working point is where the curves of the running pumps together meet the pipe (formula on the
//! curve). The power away from the design point, the motor and the drive are planning values, so
//! power, energy and cost are estimates. A pump with points read from its data sheet uses a smooth
//! curve through them ([`fit`]).

use super::hydraulics::{Fluid, PumpCurve, System, planning_power_share, shaft_power_kw};
use super::pit::PitSpec;
use super::sizing::{MOTOR_KW, pick_motor};
use super::{Basis, booster::BoosterSpec, cooling::CoolingSpec};

/// Losses of a frequency drive with its filters, as a share of what it takes (planning).
pub const DRIVE_EFFICIENCY: f64 = 0.965;
/// Slower than this share of full speed a pump motor is not run here: cooling and the pipe
/// (planning; the drive and motor makers give the real limit).
pub const MIN_SPEED: f64 = 0.5;
/// Slower water than this lets solids settle in the pipe, m/s (rule of thumb).
pub const MIN_VELOCITY: f64 = 0.7;

/// The smooth curve `H = h0 - k Q^2` closest to points read from a data sheet (least squares), and
/// the largest distance of a point from it in m. At least two points with different flows, and the
/// head has to fall with the flow.
pub fn fit(points: &[(f64, f64)]) -> Result<(PumpCurve, f64), String> {
    if points.len() < 2 {
        return Err("a pump curve needs at least two points".into());
    }
    if !points
        .iter()
        .all(|(q, h)| q.is_finite() && h.is_finite() && *q >= 0.0 && *h >= 0.0)
    {
        return Err("flow and head of a curve point must not be negative".into());
    }
    let n = points.len() as f64;
    let x = |q: f64| q * q;
    let mean_x = points.iter().map(|p| x(p.0)).sum::<f64>() / n;
    let mean_h = points.iter().map(|p| p.1).sum::<f64>() / n;
    let spread = points
        .iter()
        .map(|p| (x(p.0) - mean_x).powi(2))
        .sum::<f64>();
    if spread <= 1e-9 {
        return Err("the points of a pump curve need different flows".into());
    }
    let slope = points
        .iter()
        .map(|p| (x(p.0) - mean_x) * (p.1 - mean_h))
        .sum::<f64>()
        / spread;
    let (h0, k) = (mean_h - slope * mean_x, -slope);
    if k <= 0.0 || h0 <= 0.0 {
        return Err("the head of a pump curve has to fall with the flow".into());
    }
    let off = points
        .iter()
        .map(|(q, h)| (h0 - k * q * q - h).abs())
        .fold(0.0, f64::max);
    Ok((PumpCurve::Quadratic { h0, k }, off))
}

/// Planning efficiency of a standard motor near its rated load: from about 0.80 at 0.75 kW to 0.94
/// at 37 kW, rising with the logarithm of the size.
pub fn motor_efficiency(rated_kw: f64) -> (f64, Basis) {
    let share = (rated_kw.max(0.1) / 0.75).ln() / (37.0f64 / 0.75).ln();
    ((0.80 + 0.14 * share).clamp(0.70, 0.96), Basis::Estimate)
}

/// The pumps of a station on their pipe.
#[derive(Debug, Clone, PartialEq)]
pub struct PumpSet {
    /// Head of one pump at full speed without flow, m, and `k` of `H = h0 - k Q^2`.
    pub h0: f64,
    pub k: f64,
    /// Design flow of one pump at full speed, m3/h, and what it takes at the shaft there.
    pub design_flow_m3h: f64,
    pub design_shaft_kw: f64,
    pub pumps: usize,
    /// Rated power of one motor, kW: the size that would be picked, until the drawing says its own.
    pub motor_kw: f64,
    /// The pipe in the two states between which the station works, each with its name: the first
    /// is the harder one.
    pub pipes: [(&'static str, System); 2],
}

/// Where a pump set works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Working {
    pub running: usize,
    /// Share of full speed.
    pub speed: f64,
    /// All running pumps together.
    pub flow_m3h: f64,
    pub head_m: f64,
    /// Pump efficiency there (0 to 1).
    pub efficiency: f64,
    /// All running pumps together, at the shaft and from the supply.
    pub shaft_kw: f64,
    pub input_kw: f64,
    pub velocity_ms: f64,
}

impl Working {
    /// Energy from the supply for a cubic metre, kWh/m3.
    pub fn kwh_per_m3(&self) -> f64 {
        self.input_kw / self.flow_m3h
    }
}

/// A year of pumping the same volume every day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Year {
    pub at: Working,
    pub hours_per_day: f64,
    pub kwh: f64,
}

impl PumpSet {
    fn new(
        curve: PumpCurve,
        duty: (f64, f64),
        efficiency: f64,
        fluid: Fluid,
        pumps: usize,
        pipes: [(&'static str, System); 2],
    ) -> Option<PumpSet> {
        let PumpCurve::Quadratic { h0, k } = curve else {
            return None;
        };
        let density = fluid.density(pipes[0].1.temp_c);
        let shaft = shaft_power_kw(duty.0, duty.1, efficiency, density);
        let picked = pick_motor(shaft).motor_kw.unwrap_or(132.0);
        let mut set = PumpSet {
            h0,
            k,
            design_flow_m3h: duty.0,
            design_shaft_kw: shaft,
            pumps,
            motor_kw: picked,
            pipes,
        };
        let most = set.most_shaft_kw();
        set.motor_kw = MOTOR_KW
            .iter()
            .copied()
            .find(|kw| *kw >= picked && *kw >= most)
            .unwrap_or(picked);
        Some(set)
    }

    pub fn of_pit(pit: &PitSpec, pumps: usize) -> Option<PumpSet> {
        PumpSet::new(
            pit.curve(),
            (pit.pump_flow_m3h, pit.pump_head_m),
            pit.efficiency,
            pit.fluid(),
            pumps,
            [
                ("at the stop level", pit.system_at(pit.stop_m)),
                ("at the start level", pit.system_at(pit.start_m)),
            ],
        )
    }

    pub fn of_booster(set: &BoosterSpec, pumps: usize) -> Option<PumpSet> {
        PumpSet::new(
            set.curve(),
            (set.pump_flow_m3h, set.pump_head_m),
            set.efficiency,
            Fluid::Water,
            pumps,
            [
                ("at the cut-out pressure", set.system_at(set.cut_out_bar)),
                ("at the cut-in pressure", set.system_at(set.cut_in_bar)),
            ],
        )
    }

    pub fn of_cooling(station: &CoolingSpec, pumps: usize) -> Option<PumpSet> {
        PumpSet::new(
            station.curve(),
            (station.pump_flow_m3h, station.pump_head_m),
            station.efficiency,
            Fluid::Water,
            pumps,
            [
                ("with the strainer half clogged", station.system(0.5)),
                ("with a clean strainer", station.system(0.0)),
            ],
        )
    }

    /// Head of `running` pumps together at the total flow `q`, at `speed`; below zero past the end of
    /// the curve.
    pub fn head(&self, running: usize, speed: f64, q: f64) -> f64 {
        let each = q / running.max(1) as f64;
        self.h0 * speed * speed - self.k * each * each
    }

    /// Power one pump takes at the shaft at flow `q` and `speed` (planning).
    pub fn shaft_kw(&self, q: f64, speed: f64) -> f64 {
        let x = q / (self.design_flow_m3h * speed.max(1e-6));
        self.design_shaft_kw * planning_power_share(x) * speed.powi(3)
    }

    /// The most one pump takes at the shaft: alone on the pipe in its easier state, where it gives
    /// the most water.
    pub fn most_shaft_kw(&self) -> f64 {
        self.pipes
            .iter()
            .filter_map(|(_, pipe)| self.working(pipe, 1, 1.0, false))
            .map(|w| w.shaft_kw)
            .fold(self.design_shaft_kw, f64::max)
    }

    /// Where `running` pumps work on `pipe` at `speed`; `None` when they cannot lift the water.
    /// `drive` adds the losses of a frequency drive.
    pub fn working(
        &self,
        pipe: &System,
        running: usize,
        speed: f64,
        drive: bool,
    ) -> Option<Working> {
        if running == 0 || self.h0 * speed * speed <= pipe.static_head_m {
            return None;
        }
        let (mut lo, mut hi) = (0.0, running as f64 * speed * (self.h0 / self.k).sqrt());
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if self.head(running, speed, mid) > pipe.head(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let flow = 0.5 * (lo + hi);
        if flow <= 1e-6 {
            return None;
        }
        let head = pipe.head(flow);
        let shaft = self.shaft_kw(flow / running as f64, speed) * running as f64;
        let efficiency = shaft_power_kw(flow, head, 1.0, pipe.fluid.density(pipe.temp_c)) / shaft;
        let mut input = shaft / motor_efficiency(self.motor_kw).0;
        if drive {
            input /= DRIVE_EFFICIENCY;
        }
        Some(Working {
            running,
            speed,
            flow_m3h: flow,
            head_m: head,
            efficiency,
            shaft_kw: shaft,
            input_kw: input,
            velocity_ms: pipe.velocity(flow),
        })
    }

    /// A year of `m3_per_day` with `running` pumps going on and off at full speed. `None` when they
    /// cannot lift the water or do not get done in a day.
    pub fn year_at_full_speed(&self, running: usize, m3_per_day: f64) -> Option<Year> {
        self.year(
            self.working(&self.pipes[0].1, running, 1.0, false)?,
            m3_per_day,
        )
    }

    /// The same year on frequency drives, at the constant speed that takes the least energy and still
    /// gets the water away in a day without letting it creep through the pipe.
    pub fn year_on_drives(&self, running: usize, m3_per_day: f64) -> Option<Year> {
        let steps = 100;
        (0..=steps)
            .map(|i| MIN_SPEED + (1.0 - MIN_SPEED) * f64::from(i) / f64::from(steps))
            .filter_map(|speed| {
                let at = self.working(&self.pipes[0].1, running, speed, true)?;
                // At full speed the pipe is what it is.
                if at.velocity_ms < MIN_VELOCITY && speed < 1.0 {
                    return None;
                }
                self.year(at, m3_per_day)
            })
            .min_by(|a, b| a.kwh.total_cmp(&b.kwh))
    }

    fn year(&self, at: Working, m3_per_day: f64) -> Option<Year> {
        let hours_per_day = m3_per_day / at.flow_m3h;
        (hours_per_day <= 24.0).then_some(Year {
            at,
            hours_per_day,
            kwh: at.input_kw * hours_per_day * 365.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(static_head_m: f64, length_m: f64) -> PumpSet {
        let pipe = System {
            static_head_m,
            length_m,
            diameter_mm: 100.0,
            roughness_mm: 0.046,
            minor_k: 8.0,
            temp_c: 15.0,
            fluid: Fluid::Water,
        };
        let duty = (36.0, pipe.head(36.0));
        PumpSet::new(
            PumpCurve::planning(duty.0, duty.1),
            duty,
            0.65,
            Fluid::Water,
            2,
            [("hard", pipe.clone()), ("easy", pipe)],
        )
        .unwrap()
    }

    #[test]
    fn one_pump_works_at_its_design_point() {
        let s = set(12.0, 120.0);
        let at = s.working(&s.pipes[0].1, 1, 1.0, false).unwrap();
        assert!((at.flow_m3h - 36.0).abs() < 1e-6, "{at:?}");
        assert!((at.efficiency - 0.65).abs() < 1e-9);
        // 36 m3/h at 14.6 m and 0.65 is 2.2 kW at the shaft.
        let by_hand = 999.1 * 9.80665 * 0.01 * at.head_m / 0.65 / 1000.0;
        assert!((at.shaft_kw - by_hand).abs() < 0.01, "{at:?} {by_hand}");
    }

    #[test]
    fn a_pump_alone_on_an_easy_pipe_takes_more_than_at_its_design_point() {
        let mut s = set(20.0, 120.0);
        assert!((s.most_shaft_kw() - s.design_shaft_kw).abs() < 1e-6);
        s.pipes[1].1.static_head_m = 10.0;
        let easy = s.working(&s.pipes[1].1, 1, 1.0, false).unwrap();
        assert!(easy.flow_m3h > 1.3 * s.design_flow_m3h);
        assert!((s.most_shaft_kw() - easy.shaft_kw).abs() < 1e-9);
        // Half as much water again takes a quarter more power, at a lower efficiency.
        assert!((s.shaft_kw(54.0, 1.0) / s.design_shaft_kw - 1.25).abs() < 1e-9);
        assert!(easy.efficiency < 0.65);
    }

    #[test]
    fn two_pumps_on_one_pipe_give_less_than_twice_one() {
        let s = set(12.0, 120.0);
        let one = s.working(&s.pipes[0].1, 1, 1.0, false).unwrap();
        let two = s.working(&s.pipes[0].1, 2, 1.0, false).unwrap();
        assert!(two.flow_m3h > one.flow_m3h && two.flow_m3h < 2.0 * one.flow_m3h);
        assert!(two.head_m > one.head_m);
    }

    /// With friction alone the pump follows the affinity laws: at 80 % speed 0.8 of the flow, 0.64 of
    /// the head and 0.512 of the power (the friction factor changes a little with the flow).
    #[test]
    fn without_a_lift_the_speed_follows_the_affinity_laws() {
        let s = set(0.0, 800.0);
        let full = s.working(&s.pipes[0].1, 1, 1.0, false).unwrap();
        let slow = s.working(&s.pipes[0].1, 1, 0.8, false).unwrap();
        for (got, want) in [
            (slow.flow_m3h / full.flow_m3h, 0.8),
            (slow.head_m / full.head_m, 0.64),
            (slow.shaft_kw / full.shaft_kw, 0.512),
        ] {
            assert!((got - want).abs() < 0.012, "{got} for {want}");
        }
    }

    /// A long pipe pays back a drive; a pure lift does not: there the drive only adds its losses.
    #[test]
    fn a_drive_saves_on_friction_and_not_on_lift() {
        let year = |s: &PumpSet| {
            (
                s.year_at_full_speed(1, 300.0).unwrap().kwh,
                s.year_on_drives(1, 300.0).unwrap(),
            )
        };
        let (full, drive) = year(&set(2.0, 1500.0));
        assert!(drive.kwh < 0.75 * full, "{full} {drive:?}");
        assert!(drive.at.speed < 0.9 && drive.at.velocity_ms >= MIN_VELOCITY);
        let (full, drive) = year(&set(20.0, 5.0));
        assert!(drive.kwh > 0.97 * full, "{full} {drive:?}");
    }

    #[test]
    fn too_much_water_for_a_day_is_refused() {
        let s = set(12.0, 120.0);
        assert!(s.year_at_full_speed(1, 36.0 * 24.0 * 0.99).is_some());
        assert!(s.year_at_full_speed(1, 36.0 * 24.0 * 1.01).is_none());
    }

    #[test]
    fn points_of_a_smooth_curve_come_back_as_that_curve() {
        let read: Vec<(f64, f64)> = [0.0, 10.0, 20.0, 30.0]
            .map(|q| (q, 25.0 - 0.01 * q * q))
            .to_vec();
        let (curve, off) = fit(&read).unwrap();
        let PumpCurve::Quadratic { h0, k } = curve else {
            panic!()
        };
        assert!((h0 - 25.0).abs() < 1e-9 && (k - 0.01).abs() < 1e-12 && off < 1e-9);
        assert!(fit(&read[..1]).is_err());
        assert!(fit(&[(0.0, 10.0), (10.0, 12.0)]).is_err());
        assert!(fit(&[(5.0, 10.0), (5.0, 9.0)]).is_err());
    }

    #[test]
    fn bigger_motors_are_better() {
        let (small, big) = (motor_efficiency(0.75).0, motor_efficiency(37.0).0);
        assert!((small - 0.80).abs() < 1e-9 && (big - 0.94).abs() < 1e-9);
        assert!((0.80..0.94).contains(&motor_efficiency(4.0).0));
    }
}
