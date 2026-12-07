//! Short-circuit withstand of the assembly (IEC 61439-1 clauses 5.3.4,
//! 5.3.5 and 10.11): the peak factor, the rated peak, and whether the rated
//! Icw or Icc covers the prospective current at the incoming terminals.

use crate::Severity;

/// The peak factor `n` and power factor for a short-circuit current of
/// `ik_ka` rms (the table of IEC 61439-1 and IEC 60947-1 for the peak
/// current, own copy of the values; check against the owned edition).
///
/// Returns `(cos φ, n)`.
pub fn peak_factor(ik_ka: f64) -> (f64, f64) {
    if ik_ka <= 5.0 {
        (0.7, 1.5)
    } else if ik_ka <= 10.0 {
        (0.5, 1.7)
    } else if ik_ka <= 20.0 {
        (0.3, 2.0)
    } else if ik_ka <= 50.0 {
        (0.25, 2.1)
    } else {
        (0.2, 2.2)
    }
}

/// The peak current in kA that goes with `ik_ka` rms.
pub fn peak_ka(ik_ka: f64) -> f64 {
    ik_ka * peak_factor(ik_ka).1
}

/// A rated limit used to cover the prospective current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rated {
    /// Short-time withstand current, kA for `t` seconds.
    Icw { ka: f64, t_s: f64 },
    /// Conditional short-circuit current with a named protective device.
    Icc { ka: f64 },
}

/// What the incoming protective device does to the current, when known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limiter {
    /// Peak let-through (cut-off) current at the prospective current, kA.
    pub cutoff_peak_ka: f64,
}

/// What 10.11 asks, as far as the entered values go.
#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    /// Highest prospective current at the incoming terminals, kA rms.
    pub ik_ka: Option<f64>,
    /// The peak factor and the peak the assembly must withstand, kA.
    pub peak_factor: Option<f64>,
    pub peak_ka: Option<f64>,
    /// The rating that covers it, if one does.
    pub covered_by: Option<Rated>,
    /// The rated peak withstand that belongs to the covering rating, kA.
    pub rated_peak_ka: Option<f64>,
    /// True when 10.11 needs no test, comparison or assessment: the rated
    /// current is at most 10 kA, or a current limiter keeps the cut-off peak
    /// at or below 17 kA.
    pub exempt: bool,
    pub exempt_why: Option<String>,
    pub findings: Vec<(Severity, String)>,
}

/// kA threshold below which no short-circuit verification is needed.
pub const EXEMPT_KA: f64 = 10.0;
/// The other cases in which 10.11 needs no verification, not decided here
/// because the drawing does not carry the data: shown on the sheet.
pub const OTHER_EXEMPTIONS: &str = "auxiliary circuits fed from a transformer of at most 10 kVA (1.6 kVA below 110 V secondary) with at least 4 % impedance, and converter outputs whose electronic short-circuit protection limits the cut-off to 17 kA";
/// Cut-off peak below which no short-circuit verification is needed, kA.
pub const EXEMPT_CUTOFF_KA: f64 = 17.0;

/// Weighs the ratings against the prospective current.
pub fn assess(
    ik_ka: Option<f64>,
    icw: Option<(f64, f64)>,
    icc: Option<f64>,
    limiter: Option<Limiter>,
) -> Assessment {
    let mut a = Assessment {
        ik_ka,
        peak_factor: None,
        peak_ka: None,
        covered_by: None,
        rated_peak_ka: None,
        exempt: false,
        exempt_why: None,
        findings: Vec::new(),
    };
    let icw = icw.filter(|(k, _)| *k > 0.0);
    let icc = icc.filter(|k| *k > 0.0);
    if let Some(ik) = ik_ka.filter(|k| *k > 0.0) {
        let (_, n) = peak_factor(ik);
        a.peak_factor = Some(n);
        a.peak_ka = Some(ik * n);
        // Icc is the better entry when the incoming protective device is
        // what keeps the current down; Icw when the assembly itself carries
        // it for the stated time. Either covers the current.
        if let Some((k, t)) = icw.filter(|(k, _)| *k >= ik) {
            a.covered_by = Some(Rated::Icw { ka: k, t_s: t });
            a.rated_peak_ka = Some(peak_ka(k));
        } else if let Some(k) = icc.filter(|k| *k >= ik) {
            a.covered_by = Some(Rated::Icc { ka: k });
            a.rated_peak_ka = Some(peak_ka(k));
        }
        if a.covered_by.is_none() {
            let best = icw
                .map(|(k, _)| k)
                .into_iter()
                .chain(icc)
                .fold(0.0, f64::max);
            if best > 0.0 {
                a.findings.push((
                    Severity::Error,
                    format!(
                        "the prospective short-circuit current at the incoming terminals is {} kA, the assembly is rated {} kA",
                        super::num(ik),
                        super::num(best)
                    ),
                ));
            } else {
                a.findings.push((
                    Severity::Warning,
                    format!(
                        "the prospective short-circuit current is {} kA but no Icw or Icc is entered for the assembly",
                        super::num(ik)
                    ),
                ));
            }
        }
        if let Some(l) = limiter.filter(|l| l.cutoff_peak_ka > 0.0)
            && l.cutoff_peak_ka <= EXEMPT_CUTOFF_KA
        {
            a.exempt = true;
            a.exempt_why = Some(format!(
                "the incoming device cuts the peak to {} kA (limit {} kA)",
                super::num(l.cutoff_peak_ka),
                super::num(EXEMPT_CUTOFF_KA)
            ));
        }
    } else {
        a.findings.push((
            Severity::Info,
            "the prospective short-circuit current at the supply is not entered (Protection window), so the rating is not compared".into(),
        ));
    }
    let rated = icw
        .map(|(k, _)| k)
        .into_iter()
        .chain(icc)
        .fold(0.0, f64::max);
    if !a.exempt && rated > 0.0 && rated <= EXEMPT_KA {
        a.exempt = true;
        a.exempt_why = Some(format!(
            "the rated Icw or Icc is {} kA, not above {} kA",
            super::num(rated),
            super::num(EXEMPT_KA)
        ));
    }
    if let Some(Rated::Icw { t_s, .. }) = a.covered_by
        && t_s < 1.0
    {
        a.findings.push((
            Severity::Info,
            format!(
                "Icw is stated for {} s: the incoming device must clear within that time",
                super::num(t_s)
            ),
        ));
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_factor_steps() {
        assert_eq!(peak_factor(4.0).1, 1.5);
        assert_eq!(peak_factor(10.0).1, 1.7);
        assert_eq!(peak_factor(10.1).1, 2.0);
        assert_eq!(peak_factor(25.0).1, 2.1);
        assert_eq!(peak_factor(70.0).1, 2.2);
        assert!((peak_ka(25.0) - 52.5).abs() < 1e-9);
    }

    #[test]
    fn icw_covers_or_not() {
        let a = assess(Some(25.0), Some((30.0, 1.0)), None, None);
        assert!(matches!(a.covered_by, Some(Rated::Icw { .. })));
        assert!((a.rated_peak_ka.unwrap() - 63.0).abs() < 1e-9);
        assert!(a.findings.is_empty() && !a.exempt);
        let b = assess(Some(25.0), Some((20.0, 1.0)), None, None);
        assert!(b.covered_by.is_none());
        assert_eq!(b.findings[0].0, Severity::Error);
    }

    #[test]
    fn icc_covers_and_missing_rating_warns() {
        let a = assess(Some(40.0), None, Some(50.0), None);
        assert!(matches!(a.covered_by, Some(Rated::Icc { .. })));
        let b = assess(Some(40.0), None, None, None);
        assert_eq!(b.findings[0].0, Severity::Warning);
    }

    #[test]
    fn exemption_by_low_rating_or_limiter() {
        let a = assess(Some(6.0), Some((10.0, 1.0)), None, None);
        assert!(a.exempt);
        let b = assess(
            Some(30.0),
            Some((35.0, 1.0)),
            None,
            Some(Limiter {
                cutoff_peak_ka: 15.0,
            }),
        );
        assert!(b.exempt);
        let c = assess(
            Some(30.0),
            Some((35.0, 1.0)),
            None,
            Some(Limiter {
                cutoff_peak_ka: 20.0,
            }),
        );
        assert!(!c.exempt);
    }

    #[test]
    fn no_supply_is_info() {
        let a = assess(None, Some((10.0, 1.0)), None, None);
        assert_eq!(a.findings[0].0, Severity::Info);
    }
}
