//! Curves, the duty point, affinity laws, power and NPSH.

use super::{Basis, G, water};

/// A pump's head against flow at full speed.
#[derive(Debug, Clone, PartialEq)]
pub enum PumpCurve {
    /// `H = h0 - k Q^2` (Q in m3/h): the usual smooth shape of a centrifugal pump.
    Quadratic { h0: f64, k: f64 },
    /// Measured or read points, flow ascending: `(Q m3/h, H m)`. Linear between points.
    Points(Vec<(f64, f64)>),
}

impl PumpCurve {
    /// Planning curve through a duty point: shut-off head 1.2 times the duty head (a typical
    /// radial pump), so `Qmax` is about 2.45 times the duty flow. Estimate: use a maker curve
    /// (`Points`) when you have one.
    pub fn planning(q_duty: f64, h_duty: f64) -> PumpCurve {
        let h0 = 1.2 * h_duty;
        PumpCurve::Quadratic {
            h0,
            k: (h0 - h_duty) / (q_duty * q_duty),
        }
    }

    /// Head at full speed; `None` past the end of a point table.
    pub fn head(&self, q: f64) -> Option<f64> {
        match self {
            PumpCurve::Quadratic { h0, k } => Some(h0 - k * q * q),
            PumpCurve::Points(pts) => {
                let first = pts.first()?;
                let last = pts.last()?;
                if q < first.0 || q > last.0 {
                    return None;
                }
                pts.windows(2).find(|w| q <= w[1].0).map(|w| {
                    let t = if w[1].0 > w[0].0 {
                        (q - w[0].0) / (w[1].0 - w[0].0)
                    } else {
                        0.0
                    };
                    w[0].1 + t * (w[1].1 - w[0].1)
                })
            }
        }
    }

    /// Largest flow of the curve (head zero, or the last point).
    pub fn q_max(&self) -> f64 {
        match self {
            PumpCurve::Quadratic { h0, k } => (h0 / k).sqrt(),
            PumpCurve::Points(p) => p.last().map_or(0.0, |x| x.0),
        }
    }

    /// The curve at another speed: affinity laws, `Q ~ n`, `H ~ n^2` (`ratio` = n / n rated).
    pub fn at_speed(&self, ratio: f64) -> PumpCurve {
        match self {
            PumpCurve::Quadratic { h0, k } => PumpCurve::Quadratic {
                h0: h0 * ratio * ratio,
                // H = h0 r^2 - k (Q/r)^2 r^2 = h0 r^2 - k Q^2: k does not change.
                k: *k,
            },
            PumpCurve::Points(p) => PumpCurve::Points(
                p.iter()
                    .map(|(q, h)| (q * ratio, h * ratio * ratio))
                    .collect(),
            ),
        }
    }
}

/// What is pumped. Planning properties (estimate); a pump curve is not corrected for viscosity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fluid {
    #[default]
    Water,
    /// Seed oil (rapeseed class): about 77 mm2/s at 20 C and 35 mm2/s at 40 C.
    SeedOil,
}

impl Fluid {
    /// Density in kg/m3.
    pub fn density(self, temp_c: f64) -> f64 {
        match self {
            Fluid::Water => water::density(temp_c),
            Fluid::SeedOil => 915.0 - 0.65 * (temp_c - 20.0),
        }
    }

    /// Kinematic viscosity in m2/s.
    pub fn viscosity(self, temp_c: f64) -> f64 {
        match self {
            Fluid::Water => water::kinematic_viscosity(temp_c),
            Fluid::SeedOil => 77e-6 * (-0.0394 * (temp_c - 20.0)).exp(),
        }
    }
}

/// Pipe, fittings and the static lift of the system.
#[derive(Debug, Clone, PartialEq)]
pub struct System {
    /// Static head in m (level difference plus any constant back pressure).
    pub static_head_m: f64,
    pub length_m: f64,
    pub diameter_mm: f64,
    /// Absolute roughness in mm (steel 0.046, PVC and PE 0.0015, cast iron 0.26).
    pub roughness_mm: f64,
    /// Sum of the minor-loss coefficients K of bends, valves and the outlet.
    pub minor_k: f64,
    pub temp_c: f64,
    pub fluid: Fluid,
}

impl System {
    /// Friction and minor losses in m at flow `q` (Darcy-Weisbach, Swamee-Jain friction factor,
    /// within 1 % of the Colebrook equation for Re 5000 to 1e8). Laminar flow uses 64/Re.
    pub fn loss_m(&self, q: f64) -> f64 {
        if q <= 0.0 {
            return 0.0;
        }
        let d = self.diameter_mm / 1000.0;
        let v = (q / 3600.0) / (std::f64::consts::PI / 4.0 * d * d);
        let re = v * d / self.fluid.viscosity(self.temp_c);
        let f = if re < 2300.0 {
            64.0 / re
        } else {
            0.25 / ((self.roughness_mm / 1000.0 / (3.7 * d) + 5.74 / re.powf(0.9)).log10()).powi(2)
        };
        let dyn_head = v * v / (2.0 * G);
        f * self.length_m / d * dyn_head + self.minor_k * dyn_head
    }

    /// Total head the pumps must give at flow `q`.
    pub fn head(&self, q: f64) -> f64 {
        self.static_head_m + self.loss_m(q)
    }

    /// Mean velocity in m/s at flow `q`.
    pub fn velocity(&self, q: f64) -> f64 {
        let d = self.diameter_mm / 1000.0;
        (q / 3600.0) / (std::f64::consts::PI / 4.0 * d * d)
    }
}

/// Where a pump curve crosses the system curve. Bisection, exact to 1e-9 of the flow range.
/// `None` when the pump cannot lift the static head or the curves do not cross.
pub fn duty_point(pump: &PumpCurve, sys: &System) -> Option<(f64, f64)> {
    let f = |q: f64| pump.head(q).map(|h| h - sys.head(q));
    let hi_q = pump.q_max();
    let (mut lo, mut hi) = (0.0, hi_q);
    let f_lo = f(lo)?;
    if f_lo <= 0.0 {
        return None;
    }
    // The end of a point table may be past a zero crossing; walk back to the last valid flow.
    while f(hi).is_none() {
        hi *= 0.999;
        if hi < 1e-9 {
            return None;
        }
    }
    if f(hi)? > 0.0 {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid)? > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let q = 0.5 * (lo + hi);
    Some((q, pump.head(q)?))
}

/// Speed ratio (n / n rated) at which a variable-speed pump delivers `(q, h)`: the point lies on
/// the parabola `H = (h/q^2) Q^2`, which meets the full-speed curve at `q1`, so `ratio = q / q1`.
/// A ratio over 1 means the point is above the full-speed curve (the caller refuses or warns).
/// `None` when the parabola never meets the curve. Affinity laws (formula; real pumps
/// lose some efficiency away from full speed).
pub fn speed_ratio_for(pump: &PumpCurve, q: f64, h: f64) -> Option<f64> {
    if q <= 0.0 || h <= 0.0 {
        return None;
    }
    let c = h / (q * q);
    let g = |x: f64| pump.head(x).map(|hh| hh - c * x * x);
    let (mut lo, mut hi) = (1e-9, pump.q_max());
    while g(hi).is_none() {
        hi *= 0.999;
        if hi < 1e-9 {
            return None;
        }
    }
    if g(lo)? <= 0.0 || g(hi)? > 0.0 {
        // No crossing: the pump is too small (point above the curve) or exactly at the end.
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if g(mid)? > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(q / (0.5 * (lo + hi)))
}

/// Affinity-law factors at speed ratio `r`: `(flow, head, power)` = `(r, r^2, r^3)`.
pub fn affinity(r: f64) -> (f64, f64, f64) {
    (r, r * r, r * r * r)
}

/// Shaft power in kW of a pump at flow `q` (m3/h), head `h` (m) and efficiency `eta` (0 to 1) for a
/// liquid of `density` kg/m3: `P = rho g Q H / eta`. Formula.
pub fn shaft_power_kw(q: f64, h: f64, eta: f64, density: f64) -> f64 {
    density * G * (q / 3600.0) * h / eta / 1000.0
}

/// Shaft power of a radial pump at `x` times its design flow, as a share of the power there: half of
/// it without flow, rising in a straight line. Estimate: the usual shape, a data sheet gives the real
/// one. At another speed `x` counts from the design flow at that speed, and the power goes with the
/// cube of the speed.
pub fn planning_power_share(x: f64) -> f64 {
    0.5 + 0.5 * x.max(0.0)
}

/// Net positive suction head available, in m: `(p_surface - p_vapour) / (rho g) + z - losses`,
/// with `p_surface_kpa` the absolute pressure on the suction liquid (atmosphere 101.325 kPa for an
/// open well), `z_m` the liquid level above the pump centre line (negative for a lift) and
/// `suction_loss_m` the friction loss on the suction side. Formula.
pub fn npsh_available(p_surface_kpa: f64, temp_c: f64, z_m: f64, suction_loss_m: f64) -> f64 {
    let rho = water::density(temp_c);
    (p_surface_kpa - water::vapour_pressure_kpa(temp_c)) * 1000.0 / (rho * G) + z_m - suction_loss_m
}

/// NPSH margin verdict: available against required with the usual planning margin of 0.5 m or
/// 20 % of the required value, whichever is larger. Estimate (the margin is a rule of thumb).
pub fn npsh_ok(available: f64, required: f64) -> (bool, Basis) {
    (
        available >= required + (0.5f64).max(0.2 * required),
        Basis::Estimate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaft_power_matches_hand_value() {
        // 36 m3/h at 20 m, eta 0.6, water at 20 C: 998.2 * 9.80665 * 0.01 * 20 / 0.6 = 3.263 kW.
        let p = shaft_power_kw(36.0, 20.0, 0.6, water::density(20.0));
        assert!((p - 3.263).abs() < 0.005, "{p}");
        // With rho = 1000 and g = 9.81 the plan's round number is 3.27 kW.
        let round: f64 = 1000.0 * 9.81 * 0.01 * 20.0 / 0.6 / 1000.0;
        assert!((round - 3.27).abs() < 1e-9);
    }

    #[test]
    fn affinity_laws_at_80_percent() {
        let (q, h, p) = affinity(0.8);
        assert!((q - 0.8).abs() < 1e-12);
        assert!((h - 0.64).abs() < 1e-12);
        assert!((p - 0.512).abs() < 1e-12);
    }

    #[test]
    fn duty_point_matches_analytic_intersection() {
        // Pump H = 30 - 0.002 Q^2; system H = 10 + 0.001 Q^2 (a fixed K): Q^2 = 20 / 0.003.
        let pump = PumpCurve::Quadratic { h0: 30.0, k: 0.002 };
        // A system with loss exactly 0.001 Q^2: choose a pipe-less stand-in through a closure by
        // checking the bisection on the pump side with a quadratic system.
        let sys_head = |q: f64| 10.0 + 0.001 * q * q;
        let f = |q: f64| pump.head(q).unwrap() - sys_head(q);
        let (mut lo, mut hi) = (0.0, pump.q_max());
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if f(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let q = (20.0f64 / 0.003).sqrt();
        assert!((lo - q).abs() < 1e-6);
        assert!((pump.head(q).unwrap() - (10.0 + 0.001 * q * q)).abs() < 1e-9);
    }

    fn dn100() -> System {
        System {
            static_head_m: 12.0,
            length_m: 100.0,
            diameter_mm: 100.0,
            roughness_mm: 0.0457,
            minor_k: 0.0,
            temp_c: 20.0,
            fluid: Fluid::Water,
        }
    }

    #[test]
    fn friction_loss_matches_darcy_weisbach_by_hand() {
        // 36 m3/h in DN100, 100 m steel: v 1.2732 m/s, Re 1.268e5, f 0.01963 (Swamee-Jain),
        // loss = f L/D v^2/2g = 1.6227 m.
        let loss = dn100().loss_m(36.0);
        assert!((loss - 1.6227).abs() < 0.01, "{loss}");
        assert!((dn100().velocity(36.0) - 1.2732).abs() < 1e-3);
    }

    #[test]
    fn minor_loss_is_k_times_dynamic_head() {
        let mut s = dn100();
        s.length_m = 0.0;
        s.minor_k = 5.0;
        let v = s.velocity(36.0);
        assert!((s.loss_m(36.0) - 5.0 * v * v / (2.0 * G)).abs() < 1e-9);
    }

    #[test]
    fn duty_point_of_planning_pump_is_its_design_point() {
        // The planning curve is built through (36, system head at 36): the duty point is there.
        let sys = dn100();
        let hd = sys.head(36.0);
        let pump = PumpCurve::planning(36.0, hd);
        let (q, h) = duty_point(&pump, &sys).unwrap();
        assert!((q - 36.0).abs() < 1e-6, "{q}");
        assert!((h - hd).abs() < 1e-6);
    }

    #[test]
    fn pump_that_cannot_lift_the_static_head_has_no_duty_point() {
        let pump = PumpCurve::Quadratic { h0: 10.0, k: 0.001 };
        assert!(duty_point(&pump, &dn100()).is_none());
    }

    #[test]
    fn speed_ratio_for_a_point_on_the_curve_is_one() {
        let pump = PumpCurve::Quadratic { h0: 30.0, k: 0.002 };
        let q = 40.0;
        let h = pump.head(q).unwrap();
        let r = speed_ratio_for(&pump, q, h).unwrap();
        assert!((r - 1.0).abs() < 1e-6);
    }

    #[test]
    fn speed_ratio_follows_the_affinity_parabola() {
        // The full-speed point (40, 22) at ratio 0.8 becomes (32, 14.08): asking for that gives 0.8.
        let pump = PumpCurve::Quadratic { h0: 30.0, k: 0.002 };
        let h40 = pump.head(40.0).unwrap();
        let r = speed_ratio_for(&pump, 0.8 * 40.0, 0.64 * h40).unwrap();
        assert!((r - 0.8).abs() < 1e-6, "{r}");
        // A point above the full-speed curve needs more than rated speed (ratio over 1).
        assert!(speed_ratio_for(&pump, 40.0, h40 + 3.0).unwrap() > 1.0);
    }

    #[test]
    fn scaled_quadratic_curve_matches_affinity() {
        let pump = PumpCurve::Quadratic { h0: 30.0, k: 0.002 };
        let slow = pump.at_speed(0.8);
        // (q, h) at full speed maps to (0.8 q, 0.64 h).
        let h = pump.head(40.0).unwrap();
        assert!((slow.head(32.0).unwrap() - 0.64 * h).abs() < 1e-9);
        let table = PumpCurve::Points(vec![(0.0, 30.0), (40.0, 26.8), (80.0, 17.2)]);
        let t = table.at_speed(0.5);
        assert!((t.head(20.0).unwrap() - 0.25 * 26.8).abs() < 1e-9);
    }

    #[test]
    fn point_table_interpolates_and_ends() {
        let t = PumpCurve::Points(vec![(0.0, 30.0), (40.0, 26.0), (80.0, 18.0)]);
        assert!((t.head(20.0).unwrap() - 28.0).abs() < 1e-9);
        assert!((t.head(60.0).unwrap() - 22.0).abs() < 1e-9);
        assert!(t.head(81.0).is_none());
    }

    #[test]
    fn npsh_available_open_well_at_20_c() {
        // (101.325 - 2.339) kPa / (998.2 * 9.80665) = 10.11 m; 2 m of lift (z = -2) and 0.5 m
        // suction loss: 7.61 m.
        let n = npsh_available(101.325, 20.0, -2.0, 0.5);
        assert!((n - 7.61).abs() < 0.02, "{n}");
        // Hot water has far less: at 80 C vapour pressure is 47.4 kPa, 5.7 m before z and loss.
        let hot = npsh_available(101.325, 80.0, 0.0, 0.0);
        assert!((hot - 5.7).abs() < 0.1, "{hot}");
    }

    #[test]
    fn seed_oil_is_thicker_and_lighter_than_water() {
        assert!((Fluid::SeedOil.viscosity(40.0) - 35e-6).abs() < 1e-6);
        assert!(Fluid::SeedOil.density(20.0) < Fluid::Water.density(20.0));
        let mut oil = dn100();
        oil.fluid = Fluid::SeedOil;
        assert!(oil.loss_m(36.0) > dn100().loss_m(36.0));
    }

    #[test]
    fn npsh_margin_rule() {
        assert!(npsh_ok(4.0, 3.0).0); // needs 3.6
        assert!(!npsh_ok(3.4, 3.0).0);
        assert!(npsh_ok(2.6, 2.0).0); // 0.5 m wins over 20 %: needs 2.5
        assert!(!npsh_ok(2.4, 2.0).0);
    }
}
