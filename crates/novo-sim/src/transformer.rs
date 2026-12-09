//! Transformer regulation: what a transformer's secondary gives under load.
//!
//! The model is the usual short-circuit equivalent: an ideal winding behind
//! one series impedance referred to the secondary,
//!
//! ```text
//! Z = uk/100 · U2² / S        R = ukr/100 · U2² / S        X = √(Z² − R²)
//! ```
//!
//! with `U2` the rated secondary (line-to-line for three phase) and `S` the
//! rated apparent power, `uk` the short-circuit voltage and `ukr` its
//! resistive part (copper losses). Single phase and three phase use the same
//! formula (per-phase star equivalent), see IEC 60076-1 and IEC 61558-1.
//!
//! Regulation is the textbook expression for a load `β` (fraction of rated
//! current) at power factor `cos φ` (lagging):
//!
//! ```text
//! ΔU% ≈ β (ur cos φ + ux sin φ) + β² (ux cos φ − ur sin φ)² / 200
//! ```
//!
//! The simulator does not use this formula: it puts `R + jX` in series with
//! the secondary and solves the circuit, so the loaded voltage is exact for
//! the load the drawing really draws. The formula is the check the tests
//! compare against.
//!
//! The data comes from the device (`uk_percent`, `ukr_percent`,
//! `regulation_percent`) or its part; whatever is missing is estimated from
//! the rated power ([`typical_uk`]) and says so ([`Basis`]).

/// Where the impedance of a transformer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// `uk` and `ukr` both stated.
    Stated,
    /// `uk` stated, the resistive part estimated from the rated power.
    PartlyStated,
    /// Regulation at rated load stated (`regulation_percent`, cos φ = 1),
    /// from which the resistive part follows.
    FromRegulation,
    /// Nothing stated: typical values for this size.
    Estimated,
}

impl Basis {
    pub fn is_estimate(self) -> bool {
        !matches!(self, Basis::Stated)
    }
}

/// A transformer's rating, enough to model its regulation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    /// Rated apparent power, VA.
    pub s_va: f64,
    /// Rated secondary voltage (line-to-line for three phase), V.
    pub u2: f64,
    pub phases: u8,
    /// Short-circuit voltage, percent.
    pub uk: f64,
    /// Resistive part of it, percent.
    pub ukr: f64,
    pub basis: Basis,
}

/// What was stated for a transformer; `None` is estimated.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stated {
    pub uk: Option<f64>,
    pub ukr: Option<f64>,
    /// Voltage regulation at rated load and cos φ = 1, percent.
    pub regulation: Option<f64>,
}

/// Typical `(uk, ukr)` in percent for a dry-type transformer of `s_va`:
/// small control transformers (IEC 61558-2-2) regulate by 10 to 25 %,
/// distribution sizes by 2 to 6 %. A planning figure, not a catalogue value.
pub fn typical_uk(s_va: f64) -> (f64, f64) {
    const TABLE: [(f64, f64, f64); 12] = [
        (25.0, 30.0, 28.0),
        (63.0, 22.0, 19.0),
        (100.0, 18.0, 15.0),
        (160.0, 14.0, 11.0),
        (250.0, 11.0, 8.0),
        (400.0, 9.0, 6.0),
        (630.0, 7.5, 4.5),
        (1_000.0, 6.0, 3.2),
        (2_500.0, 5.0, 2.2),
        (10_000.0, 4.5, 1.5),
        (63_000.0, 4.0, 1.0),
        (400_000.0, 4.0, 0.8),
    ];
    let s = s_va.clamp(TABLE[0].0, TABLE[TABLE.len() - 1].0);
    let i = TABLE
        .iter()
        .position(|r| r.0 >= s)
        .unwrap_or(TABLE.len() - 1)
        .max(1);
    let (a, b) = (TABLE[i - 1], TABLE[i]);
    let f = ((s / a.0).ln() / (b.0 / a.0).ln()).clamp(0.0, 1.0);
    (a.1 + f * (b.1 - a.1), a.2 + f * (b.2 - a.2))
}

impl Rating {
    /// The rating of a transformer of `s_va` VA and `u2` volts with what is
    /// stated; the rest is estimated. `None` for a rating that makes no sense.
    pub fn new(s_va: f64, u2: f64, phases: u8, stated: Stated) -> Option<Rating> {
        if !(s_va > 0.0 && u2 > 0.0) || !(1..=3).contains(&phases) {
            return None;
        }
        let (tuk, tukr) = typical_uk(s_va);
        let (uk, ukr, basis) = match stated {
            Stated {
                uk: Some(uk),
                ukr: Some(ukr),
                ..
            } if uk > 0.0 && ukr >= 0.0 => (uk, ukr.min(uk), Basis::Stated),
            Stated {
                uk: Some(uk),
                regulation: Some(r),
                ..
            } if uk > 0.0 && r > 0.0 => (uk, ur_from_regulation(r, uk), Basis::FromRegulation),
            Stated {
                uk: Some(uk),
                ukr: None,
                ..
            } if uk > 0.0 => (uk, (uk * tukr / tuk).min(uk), Basis::PartlyStated),
            Stated {
                ukr: Some(ukr),
                uk: None,
                ..
            } if ukr > 0.0 => (ukr.max(tuk), ukr, Basis::PartlyStated),
            Stated {
                regulation: Some(r),
                ..
            } if r > 0.0 => {
                let uk = tuk.max(r * 1.02);
                (uk, ur_from_regulation(r, uk), Basis::FromRegulation)
            }
            _ => (tuk, tukr, Basis::Estimated),
        };
        Some(Rating {
            s_va,
            u2,
            phases,
            uk,
            ukr,
            basis,
        })
    }

    /// Rated secondary current, A.
    pub fn i2(&self) -> f64 {
        match self.phases {
            3 => self.s_va / (3f64.sqrt() * self.u2),
            _ => self.s_va / self.u2,
        }
    }

    /// Base impedance `U2² / S`, ohm per phase.
    fn base(&self) -> f64 {
        self.u2 * self.u2 / self.s_va
    }

    /// Series resistance referred to the secondary, ohm per phase.
    pub fn r(&self) -> f64 {
        self.ukr / 100.0 * self.base()
    }

    /// Series reactance referred to the secondary, ohm per phase.
    pub fn x(&self) -> f64 {
        let ux2 = (self.uk * self.uk - self.ukr * self.ukr).max(0.0);
        ux2.sqrt() / 100.0 * self.base()
    }

    /// Reactive part of `uk`, percent.
    pub fn ukx(&self) -> f64 {
        (self.uk * self.uk - self.ukr * self.ukr).max(0.0).sqrt()
    }

    /// Voltage regulation in percent of the no-load voltage for a load
    /// `beta` (1.0 is rated current) at `cos_phi`, lagging for `inductive`
    /// and leading otherwise: the textbook expression.
    pub fn regulation_pct(&self, beta: f64, cos_phi: f64, inductive: bool) -> f64 {
        let cos = cos_phi.clamp(0.0, 1.0);
        let sin = (1.0 - cos * cos).sqrt() * if inductive { 1.0 } else { -1.0 };
        let (ur, ux) = (self.ukr, self.ukx());
        beta * (ur * cos + ux * sin) + beta * beta * (ux * cos - ur * sin).powi(2) / 200.0
    }

    /// Secondary voltage under `beta` of rated current at `cos_phi`, volts
    /// (the textbook regulation applied to the rated voltage).
    pub fn loaded_voltage(&self, beta: f64, cos_phi: f64, inductive: bool) -> f64 {
        self.u2 * (1.0 - self.regulation_pct(beta, cos_phi, inductive) / 100.0)
    }
}

/// The resistive part `ur` that gives regulation `r` percent at rated load
/// and cos φ = 1 for a short-circuit voltage `uk` (inverts
/// `ur + (uk² − ur²)/200 = r`).
fn ur_from_regulation(r: f64, uk: f64) -> f64 {
    let d = 10_000.0 - 200.0 * r + uk * uk;
    (100.0 - d.max(0.0).sqrt()).clamp(0.0, uk)
}

/// What the secondary does under the inrush of the coils it feeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inrush {
    /// Apparent power drawn while the coils pull in, VA.
    pub s_va: f64,
    /// Power factor while pulling in (the open magnetic circuit makes it low).
    pub cos_phi: f64,
}

/// AC contactor coil data: sealed (holding) apparent power, VA, and what the
/// coil draws while it pulls in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoilVa {
    pub hold_va: f64,
    pub pull_in_va: f64,
    pub pull_in_cos: f64,
    /// Whether the pull-in figure was stated (else it is the typical ratio).
    pub stated: bool,
}

/// Typical ratio of pull-in to sealed apparent power of an AC contactor coil
/// (open air gap), and its power factor: 6 to 10 times and 0.3 to 0.5 for
/// small contactors. Used when the coil says nothing.
pub const TYPICAL_PULL_IN_RATIO: f64 = 8.0;
pub const TYPICAL_PULL_IN_COS: f64 = 0.4;

impl CoilVa {
    /// A coil of `hold_va` sealed, with its stated pull-in VA or the typical
    /// ratio.
    pub fn new(hold_va: f64, pull_in_va: Option<f64>, pull_in_cos: Option<f64>) -> CoilVa {
        CoilVa {
            hold_va,
            pull_in_va: pull_in_va
                .filter(|v| *v > 0.0)
                .unwrap_or(hold_va * TYPICAL_PULL_IN_RATIO),
            pull_in_cos: pull_in_cos
                .filter(|c| *c > 0.0 && *c <= 1.0)
                .unwrap_or(TYPICAL_PULL_IN_COS),
            stated: pull_in_va.is_some_and(|v| v > 0.0),
        }
    }
}

/// The worst case of a control transformer: the coil of `coils` that pulls in
/// largest while the rest are sealed (a contactor closes one at a time; the
/// rest hold). Returns the inrush as one apparent power with the
/// power-weighted power factor.
pub fn worst_pull_in(coils: &[CoilVa]) -> Option<Inrush> {
    let hold_total: f64 = coils.iter().map(|c| c.hold_va).sum();
    let big = coils
        .iter()
        .max_by(|a, b| (a.pull_in_va - a.hold_va).total_cmp(&(b.pull_in_va - b.hold_va)))?;
    let sealed = hold_total - big.hold_va;
    let s = big.pull_in_va + sealed;
    // Power factor of the sum: active parts add, the sealed coils run at
    // about 0.5 lagging (small AC coils), the pulling one at its own figure.
    let sealed_cos = 0.5;
    let p = big.pull_in_va * big.pull_in_cos + sealed * sealed_cos;
    Some(Inrush {
        s_va: s,
        cos_phi: (p / s).clamp(0.05, 1.0),
    })
}

/// Secondary voltage in percent of no-load while the transformer delivers
/// `inrush`: the exact phasor drop over `R + jX`, an inductive load.
pub fn voltage_under(rating: &Rating, inrush: Inrush) -> f64 {
    let i = match rating.phases {
        3 => inrush.s_va / (3f64.sqrt() * rating.u2),
        _ => inrush.s_va / rating.u2,
    };
    // Per-phase EMF is the rated phase voltage; the load voltage is the
    // solution of |E − I·Z|, with the load current lagging the load voltage.
    let e = match rating.phases {
        3 => rating.u2 / 3f64.sqrt(),
        _ => rating.u2,
    };
    let (r, x) = (rating.r(), rating.x());
    let cos = inrush.cos_phi;
    let sin = (1.0 - cos * cos).sqrt();
    // Take the load voltage as the reference: E = V + I(cos − j sin)(R + jX),
    // so |E|² = (V + I(R cos + X sin))² + (I(X cos − R sin))². Solve for V.
    let b = i * (r * cos + x * sin);
    let c = i * (x * cos - r * sin);
    let v = ((e * e - c * c).max(0.0)).sqrt() - b;
    (v / e * 100.0).clamp(0.0, 100.0)
}

/// Lowest secondary voltage, percent of rated, at which a contactor coil still
/// pulls in (85 %, IEC 60947-4-1).
pub const COIL_MIN_PCT: f64 = 85.0;
/// Lowest secondary voltage, percent of rated, the loads run on continuously
/// (a drop beyond 5 % under load is flagged).
pub const RUN_MIN_PCT: f64 = 95.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    /// Textbook case (Chapman-style): 1 kVA, 230 V, uk 6 %, ukr 3 %.
    #[test]
    fn impedance_of_a_one_kva_transformer() {
        let t = Rating::new(
            1000.0,
            230.0,
            1,
            Stated {
                uk: Some(6.0),
                ukr: Some(3.0),
                regulation: None,
            },
        )
        .unwrap();
        assert_eq!(t.basis, Basis::Stated);
        near(t.i2(), 4.348, 0.001);
        // Zbase = 52.9 ohm: R = 1.587, Z = 3.174, X = 2.749.
        near(t.r(), 1.587, 0.001);
        near(t.x(), 2.749, 0.002);
    }

    #[test]
    fn regulation_at_rated_load_for_unity_and_lagging_load() {
        let t = Rating::new(
            1000.0,
            230.0,
            1,
            Stated {
                uk: Some(6.0),
                ukr: Some(3.0),
                regulation: None,
            },
        )
        .unwrap();
        // ux = 5.196. cos 1: 3 + 5.196²/200 = 3.135 %.
        near(t.regulation_pct(1.0, 1.0, true), 3.135, 0.001);
        // cos 0.8 lagging: 3·0.8 + 5.196·0.6 + (5.196·0.8 − 3·0.6)²/200
        near(t.regulation_pct(1.0, 0.8, true), 5.5455, 0.01);
        // Leading load raises the voltage.
        assert!(t.regulation_pct(1.0, 0.8, false) < 0.0);
        // Half load at unity: 1.5 + 0.25·27/200.
        near(t.regulation_pct(0.5, 1.0, true), 1.5338, 0.001);
        near(
            t.loaded_voltage(1.0, 1.0, true),
            230.0 * (1.0 - 0.03135),
            0.01,
        );
    }

    #[test]
    fn regulation_stated_gives_the_resistive_part() {
        let t = Rating::new(
            400.0,
            24.0,
            1,
            Stated {
                uk: Some(9.0),
                ukr: None,
                regulation: Some(6.0),
            },
        )
        .unwrap();
        assert_eq!(t.basis, Basis::FromRegulation);
        near(t.regulation_pct(1.0, 1.0, true), 6.0, 0.001);
    }

    #[test]
    fn missing_data_is_estimated_and_ordered_by_size() {
        let small = Rating::new(63.0, 24.0, 1, Stated::default()).unwrap();
        let big = Rating::new(1000.0, 24.0, 1, Stated::default()).unwrap();
        assert_eq!(small.basis, Basis::Estimated);
        assert!(small.basis.is_estimate());
        assert!(small.regulation_pct(1.0, 1.0, true) > 15.0);
        assert!(big.regulation_pct(1.0, 1.0, true) < 5.0);
        assert!(Rating::new(0.0, 24.0, 1, Stated::default()).is_none());
        assert!(Rating::new(100.0, 24.0, 4, Stated::default()).is_none());
    }

    #[test]
    fn three_phase_rated_current() {
        let t = Rating::new(100_000.0, 400.0, 3, Stated::default()).unwrap();
        near(t.i2(), 144.34, 0.01);
        // Zbase = 1.6 ohm per phase.
        near(t.r() / t.ukr, 0.016, 1e-6);
    }

    #[test]
    fn control_transformer_inrush_sags_more_than_run() {
        // 160 VA, 24 V control transformer, one contactor 5 VA sealed,
        // 40 VA pull-in, with 20 VA of other coils sealed.
        let t = Rating::new(
            160.0,
            24.0,
            1,
            Stated {
                uk: Some(12.0),
                ukr: Some(9.0),
                regulation: None,
            },
        )
        .unwrap();
        let coils = [
            CoilVa::new(5.0, Some(40.0), Some(0.4)),
            CoilVa::new(10.0, None, None),
            CoilVa::new(10.0, None, None),
        ];
        // The pulling coil is the largest rise: 40 + 20 sealed = 60 VA... the
        // typical-ratio coils pull in at 80 VA each, so one of those leads.
        let worst = worst_pull_in(&coils).unwrap();
        near(worst.s_va, 80.0 + 5.0 + 10.0, 1e-9);
        let v = voltage_under(&t, worst);
        let run = voltage_under(
            &t,
            Inrush {
                s_va: 25.0,
                cos_phi: 0.5,
            },
        );
        assert!(v < run, "{v} vs {run}");
        assert!(v > 70.0 && v < 95.0, "{v}");
        // Matches the closed form at a small load.
        let small = Inrush {
            s_va: 16.0,
            cos_phi: 1.0,
        };
        let beta = small.s_va / t.s_va;
        near(
            voltage_under(&t, small),
            100.0 - t.regulation_pct(beta, 1.0, true),
            0.15,
        );
    }
}
