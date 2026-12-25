//! Power quality planning figures: the harmonic current of rectifier drives
//! and the neutral of a circuit with third harmonics.
//!
//! Nothing here is a measurement. The drive figures are typical values for
//! the kind of input stage, not a standard's: the maker's data sheet has the
//! real one. The neutral rule is NEN 1010 (IEC 60364-5-52) table 52.E.1,
//! for four- and five-core cables with a balanced three-phase load.

/// The input stage of a drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontEnd {
    #[default]
    SixPulse,
    SixPulseReactor,
    TwelvePulse,
    ActiveFrontEnd,
}

impl FrontEnd {
    pub const ALL: [FrontEnd; 4] = [
        FrontEnd::SixPulse,
        FrontEnd::SixPulseReactor,
        FrontEnd::TwelvePulse,
        FrontEnd::ActiveFrontEnd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FrontEnd::SixPulse => "6-pulse, no reactor",
            FrontEnd::SixPulseReactor => "6-pulse with line reactor or DC choke",
            FrontEnd::TwelvePulse => "12-pulse",
            FrontEnd::ActiveFrontEnd => "Active front end",
        }
    }

    /// Typical THDi at full load, percent of the fundamental: the middle
    /// and the usual range.
    pub fn typical_thdi_pct(self) -> (f64, f64, f64) {
        match self {
            FrontEnd::SixPulse => (100.0, 90.0, 120.0),
            FrontEnd::SixPulseReactor => (40.0, 35.0, 45.0),
            FrontEnd::TwelvePulse => (12.0, 8.0, 15.0),
            FrontEnd::ActiveFrontEnd => (5.0, 3.0, 5.0),
        }
    }
}

/// The harmonic current of drives and linear loads on one supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harmonics {
    /// Harmonic current, A rms.
    pub harmonic_a: f64,
    /// THDi at the supply, percent of the fundamental.
    pub thdi_pct: f64,
    /// The rms current the cable and transformer carry, A.
    pub rms_a: f64,
}

/// Adds the currents without their phase angles: the fundamentals
/// arithmetically and the harmonics arithmetically. `None` for a current
/// that is negative or not a number, or no current at all.
pub fn harmonics(drive_a: f64, front_end: FrontEnd, linear_a: f64) -> Option<Harmonics> {
    let valid = |a: f64| a.is_finite() && a >= 0.0;
    if !valid(drive_a) || !valid(linear_a) || drive_a + linear_a <= 0.0 {
        return None;
    }
    let fundamental = drive_a + linear_a;
    let harmonic = drive_a * front_end.typical_thdi_pct().0 / 100.0;
    Some(Harmonics {
        harmonic_a: harmonic,
        thdi_pct: 100.0 * harmonic / fundamental,
        rms_a: fundamental.hypot(harmonic),
    })
}

/// What NEN 1010 table 52.E.1 says about a four- or five-core cable whose
/// neutral carries third harmonics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Neutral {
    /// Neutral current, A: three times the third-harmonic current of a phase.
    pub neutral_a: f64,
    /// Whether the cable is sized on the neutral current.
    pub sized_on_neutral: bool,
    /// The reduction factor of the table.
    pub factor: f64,
    /// The current the cable's ordinary three-loaded-conductor rating must
    /// reach, A.
    pub required_rating_a: f64,
}

/// `phase_a` is the design current of a phase, `third_pct` the share of the
/// third harmonic in it. `None` for values that are not positive numbers or a
/// share above 100 %.
pub fn neutral(phase_a: f64, third_pct: f64) -> Option<Neutral> {
    if !(phase_a.is_finite() && phase_a > 0.0 && (0.0..=100.0).contains(&third_pct)) {
        return None;
    }
    let neutral_a = 3.0 * phase_a * third_pct / 100.0;
    let (sized_on_neutral, factor) = if third_pct <= 15.0 {
        (false, 1.0)
    } else if third_pct <= 33.0 {
        (false, 0.86)
    } else if third_pct <= 45.0 {
        (true, 0.86)
    } else {
        (true, 1.0)
    };
    let carried = if sized_on_neutral { neutral_a } else { phase_a };
    Some(Neutral {
        neutral_a,
        sized_on_neutral,
        factor,
        required_rating_a: carried / factor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example of NEN 1010 52.E.2: a 39 A load.
    #[test]
    fn neutral_rule_gives_the_standards_worked_example() {
        for (share, wanted) in [(20.0, 45.3), (40.0, 54.4), (50.0, 58.5)] {
            let n = neutral(39.0, share).unwrap();
            assert!(
                (n.required_rating_a - wanted).abs() < 0.1,
                "{share} %: {}",
                n.required_rating_a
            );
        }
        assert_eq!(neutral(39.0, 15.0).unwrap().required_rating_a, 39.0);
        assert!(neutral(39.0, 101.0).is_none());
        assert!(neutral(0.0, 20.0).is_none());
    }

    #[test]
    fn linear_load_dilutes_the_distortion_and_a_reactor_lowers_it() {
        let alone = harmonics(10.0, FrontEnd::SixPulse, 0.0).unwrap();
        assert_eq!(alone.thdi_pct, 100.0);
        assert!((alone.rms_a - 14.142).abs() < 0.001);
        let mixed = harmonics(10.0, FrontEnd::SixPulse, 30.0).unwrap();
        assert_eq!(mixed.thdi_pct, 25.0);
        let choked = harmonics(10.0, FrontEnd::SixPulseReactor, 0.0).unwrap();
        assert_eq!(choked.thdi_pct, 40.0);
        assert!(harmonics(0.0, FrontEnd::SixPulse, 0.0).is_none());
        assert!(harmonics(-1.0, FrontEnd::SixPulse, 3.0).is_none());
    }
}
