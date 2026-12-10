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

// --- Upstream impedance -------------------------------------------------

/// X/R of the upstream supply when only its short-circuit current is known
/// (the figure the simulator uses for every source, low-voltage network).
pub const SUPPLY_X_OVER_R: f64 = 10.0;

/// The impedance of a supply at the transformer's primary, referred to the
/// secondary: `Z = c·U1 / (√3·Ik)` per phase at the primary (single phase:
/// `U1/Ik`), times `(U2/U1)²`. `c` is 1 here: the supply voltage is the
/// applied one. Returns `(R, X)` in ohm on the secondary side, with the usual
/// X/R of [`SUPPLY_X_OVER_R`].
pub fn upstream_on_secondary(ik_ka: f64, u1: f64, u2: f64, phases: u8) -> Option<(f64, f64)> {
    if !(ik_ka > 0.0 && u1 > 0.0 && u2 > 0.0) {
        return None;
    }
    let per_phase = if phases == 3 { u1 / 3f64.sqrt() } else { u1 };
    let z1 = per_phase / (ik_ka * 1000.0);
    let k = (u2 / u1).powi(2);
    // The per-phase impedance at u1 maps to the per-phase impedance at u2
    // by the squared voltage ratio in both the star-equivalent and the
    // single-phase case.
    let z = z1 * k;
    let r = z / (1.0 + SUPPLY_X_OVER_R * SUPPLY_X_OVER_R).sqrt();
    Some((r, SUPPLY_X_OVER_R * r))
}

impl Rating {
    /// Prospective three-phase (or single-phase) short-circuit current at
    /// the secondary terminals, kA, with an extra series `(R, X)` of the
    /// supply behind the transformer (`None`: an infinite supply).
    pub fn secondary_ik_ka(&self, upstream: Option<(f64, f64)>) -> f64 {
        let (ur, ux) = upstream.unwrap_or((0.0, 0.0));
        let z = (self.r() + ur).hypot(self.x() + ux);
        let v = match self.phases {
            3 => self.u2 / 3f64.sqrt(),
            _ => self.u2,
        };
        v / z / 1000.0
    }
}

// --- Vector group -------------------------------------------------------

/// How a winding is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winding {
    Delta,
    Star,
    Zigzag,
}

/// A transformer's vector group, `Dyn11`, `YNyn0`, `Yzn5`, `Dd0` (IEC 60076-1
/// Annex D): primary and secondary connection, whether each star point is
/// brought out, and the clock number of the secondary (each hour is 30°,
/// the secondary lagging the primary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VectorGroup {
    pub primary: Winding,
    pub primary_neutral: bool,
    pub secondary: Winding,
    pub secondary_neutral: bool,
    /// 0 to 11.
    pub clock: u8,
}

impl VectorGroup {
    /// Parses `Dyn11`, `YNyn0`, `Yzn5`, `Dd0` (case of the first letters tells
    /// primary from secondary: capitals primary, small letters secondary).
    pub fn parse(text: &str) -> Option<VectorGroup> {
        let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let digits_at = t.find(|c: char| c.is_ascii_digit())?;
        let (letters, num) = t.split_at(digits_at);
        let clock: u8 = num.parse().ok().filter(|c| *c <= 11)?;
        let mut chars = letters.chars().peekable();
        let first = chars.next()?;
        let primary = match first {
            'D' => Winding::Delta,
            'Y' => Winding::Star,
            'Z' => Winding::Zigzag,
            _ => return None,
        };
        let mut primary_neutral = false;
        if chars.peek() == Some(&'N') {
            primary_neutral = true;
            chars.next();
        }
        let second = chars.next()?;
        let secondary = match second {
            'd' => Winding::Delta,
            'y' => Winding::Star,
            'z' => Winding::Zigzag,
            _ => return None,
        };
        let secondary_neutral = chars.next() == Some('n');
        if chars.next().is_some() {
            return None;
        }
        // Same connections shift by even hours only (star-star, delta-delta),
        // unlike connections by odd ones.
        let unlike = (primary == Winding::Delta) != (secondary == Winding::Delta)
            && (primary == Winding::Delta || secondary == Winding::Delta);
        let zigzag = primary == Winding::Zigzag || secondary == Winding::Zigzag;
        if !zigzag && unlike != (clock % 2 == 1) {
            return None;
        }
        Some(VectorGroup {
            primary,
            primary_neutral,
            secondary,
            secondary_neutral,
            clock,
        })
    }

    /// The group as written.
    pub fn label(&self) -> String {
        let w = |w: Winding, upper: bool| {
            let c = match w {
                Winding::Delta => 'd',
                Winding::Star => 'y',
                Winding::Zigzag => 'z',
            };
            if upper { c.to_ascii_uppercase() } else { c }
        };
        format!(
            "{}{}{}{}{}",
            w(self.primary, true),
            if self.primary_neutral { "N" } else { "" },
            w(self.secondary, false),
            if self.secondary_neutral { "n" } else { "" },
            self.clock
        )
    }

    /// Phase shift of the secondary against the primary, degrees (lagging,
    /// so negative).
    pub fn shift_deg(&self) -> f64 {
        -30.0 * f64::from(self.clock)
    }

    /// Zero-sequence impedance over the positive-sequence one, seen from the
    /// secondary, for a three-limb core transformer: a delta or zigzag
    /// winding that closes the zero-sequence flux gives about 1, a star-star
    /// group with the primary star point not connected gives a high value (an
    /// estimate for a core with no delta tertiary; measure it on the part).
    pub fn z0_ratio(&self) -> f64 {
        use Winding::*;
        match (self.primary, self.primary_neutral, self.secondary) {
            (_, _, Zigzag) => 0.1,
            (Delta, _, Star) => 1.0,
            (Star, true, Star) => 3.0,
            (Star, false, Star) => 10.0,
            (Zigzag, _, _) => 1.0,
            (_, _, Delta) => f64::INFINITY,
        }
    }

    /// Whether the secondary has a star point to load unbalanced current.
    pub fn secondary_has_neutral(&self) -> bool {
        self.secondary_neutral && matches!(self.secondary, Winding::Star | Winding::Zigzag)
    }

    /// Whether this transformer can run in parallel with `other` on the same
    /// secondary: the same clock number (IEC 60076-1 Annex D).
    pub fn parallel_with(&self, other: &VectorGroup) -> bool {
        self.clock == other.clock
    }
}

/// Single-phase-to-earth short-circuit current at the secondary, kA, from
/// the positive-sequence impedance of the transformer plus upstream, and the
/// group's zero-sequence ratio: `Ik1 = √3·U / (2 Z1 + Z0)` with `U` line-to-line. `None` when the
/// group has no secondary star point to fault to.
pub fn secondary_ik1_ka(
    rating: &Rating,
    group: &VectorGroup,
    upstream: Option<(f64, f64)>,
) -> Option<f64> {
    if rating.phases != 3 || !group.secondary_has_neutral() {
        return None;
    }
    let (ur, ux) = upstream.unwrap_or((0.0, 0.0));
    let z1 = (rating.r() + ur).hypot(rating.x() + ux);
    // The upstream supply does not stand behind the transformer's zero
    // sequence if its primary is a delta or an unearthed star.
    let z0 = rating.r().hypot(rating.x()) * group.z0_ratio();
    if !z0.is_finite() {
        return None;
    }
    Some(3f64.sqrt() * rating.u2 / (2.0 * z1 + z0) / 1000.0)
}

// --- Magnetising inrush ------------------------------------------------

/// Energising inrush of a transformer: the first peak over the rated primary
/// peak (`ratio = Î / (√2·I1n)`, I1n RMS) and the time constant of its decay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagnetisingInrush {
    pub ratio: f64,
    pub tau_s: f64,
    /// Both from the nameplate or the part (`inrush_ratio`, `inrush_tau_s`).
    pub stated: bool,
}

/// Typical `(ratio, tau)` by rated power (IEC 60076 does not state them; the
/// figures follow the ranges makers publish: 10 to 15 times for small
/// dry-type units, 8 to 12 for distribution, time constants from tens of
/// milliseconds to a second). A planning figure.
pub fn typical_inrush(s_va: f64) -> (f64, f64) {
    const TABLE: [(f64, f64, f64); 7] = [
        (100.0, 15.0, 0.05),
        (1_000.0, 13.0, 0.1),
        (10_000.0, 12.0, 0.2),
        (100_000.0, 11.0, 0.3),
        (630_000.0, 10.0, 0.5),
        (1_600_000.0, 9.0, 0.7),
        (5_000_000.0, 8.0, 1.0),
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

impl MagnetisingInrush {
    /// The inrush of a transformer of `s_va`, with `ratio` and `tau_s` where
    /// stated.
    pub fn new(s_va: f64, ratio: Option<f64>, tau_s: Option<f64>) -> MagnetisingInrush {
        let (tr, tt) = typical_inrush(s_va);
        let ratio = ratio.filter(|r| *r > 1.0);
        let tau = tau_s.filter(|t| *t > 0.0);
        MagnetisingInrush {
            ratio: ratio.unwrap_or(tr),
            tau_s: tau.unwrap_or(tt),
            stated: ratio.is_some() && tau.is_some(),
        }
    }

    /// First peak, amperes, for a rated primary current `i1n` (RMS).
    pub fn peak_a(&self, i1n: f64) -> f64 {
        self.ratio * i1n * 2f64.sqrt()
    }

    /// RMS-equivalent envelope `t` seconds after switching on, amperes: the
    /// peak decays exponentially, and a breaker's magnetic release sees the
    /// RMS equivalent of the first peaks.
    pub fn rms_at(&self, i1n: f64, t: f64) -> f64 {
        self.ratio * i1n * (-t / self.tau_s).exp()
    }
}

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

    #[test]
    fn vector_groups_parse_and_shift() {
        let g = VectorGroup::parse("Dyn11").unwrap();
        assert_eq!(
            (g.primary, g.secondary, g.clock),
            (Winding::Delta, Winding::Star, 11)
        );
        assert!(g.secondary_has_neutral() && !g.primary_neutral);
        assert_eq!(g.shift_deg(), -330.0);
        assert_eq!(g.label(), "Dyn11");
        let g = VectorGroup::parse("YNyn0").unwrap();
        assert!(g.primary_neutral && g.secondary_neutral);
        assert_eq!(VectorGroup::parse("Dd0").unwrap().label(), "Dd0");
        assert_eq!(
            VectorGroup::parse("Yzn5").unwrap().secondary,
            Winding::Zigzag
        );
        // Like connections give even clocks, unlike ones odd: Dy0 is no group.
        assert!(VectorGroup::parse("Dy0").is_none());
        assert!(VectorGroup::parse("Yy1").is_none());
        assert!(VectorGroup::parse("Dyn12").is_none());
        assert!(VectorGroup::parse("nonsense").is_none());
        assert!(
            VectorGroup::parse("Dyn11")
                .unwrap()
                .parallel_with(&VectorGroup::parse("Dyn11").unwrap())
        );
        assert!(
            !VectorGroup::parse("Dyn11")
                .unwrap()
                .parallel_with(&VectorGroup::parse("Dyn5").unwrap())
        );
    }

    /// 400 kVA, 400 V, uk 4 %, ukr 1 %, Dyn11 against Yyn0 with the same
    /// data: Ik3 = 400/(sqrt3 * 0.04 * 0.4) = 14.43 kA; Dyn11 gives
    /// Ik1 = Ik3 (Z0 = Z1), Yyn0 (Z0 = 10 Z1 estimate) gives 3/12 of it.
    #[test]
    fn earth_fault_current_follows_the_vector_group() {
        let t = Rating::new(
            400_000.0,
            400.0,
            3,
            Stated {
                uk: Some(4.0),
                ukr: Some(1.0),
                regulation: None,
            },
        )
        .unwrap();
        near(t.secondary_ik_ka(None), 14.434, 0.01);
        let dyn11 = secondary_ik1_ka(&t, &VectorGroup::parse("Dyn11").unwrap(), None).unwrap();
        // Z0 = Z1: the single-phase fault current equals the three-phase one.
        near(dyn11, 14.434, 0.02);
        let yyn = secondary_ik1_ka(&t, &VectorGroup::parse("Yyn0").unwrap(), None).unwrap();
        assert!(yyn < dyn11 / 3.0, "{yyn} vs {dyn11}");
        // No secondary star point, nothing to fault to.
        assert!(secondary_ik1_ka(&t, &VectorGroup::parse("Dd0").unwrap(), None).is_none());
    }

    #[test]
    fn upstream_impedance_adds_to_the_transformer() {
        // 10 kA at 400 V, behind a 400/24 V unit: Z1 = 23.1 mohm at the
        // primary, 0.0831 mohm at 24 V.
        let (r, x) = upstream_on_secondary(10.0, 400.0, 24.0, 3).unwrap();
        near(r.hypot(x) * 1e3, 0.0831, 0.001);
        let t = Rating::new(63_000.0, 24.0, 3, Stated::default()).unwrap();
        assert!(t.secondary_ik_ka(Some((r, x))) < t.secondary_ik_ka(None));
        assert!(upstream_on_secondary(0.0, 400.0, 24.0, 3).is_none());
    }

    #[test]
    fn magnetising_inrush_decays_and_scales() {
        let small = MagnetisingInrush::new(160.0, None, None);
        let big = MagnetisingInrush::new(630_000.0, None, None);
        assert!(small.ratio > big.ratio && small.tau_s < big.tau_s);
        let own = MagnetisingInrush::new(160.0, Some(20.0), Some(0.08));
        assert!(own.stated);
        near(own.peak_a(1.0), 20.0 * 2f64.sqrt(), 1e-9);
        near(own.rms_at(1.0, 0.08), 20.0 / std::f64::consts::E, 1e-9);
    }
}
