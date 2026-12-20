//! What the ALU-308 lessons of group C (harmonics, power factor, metering and CT burden) quote: the
//! numbers are worked from their formulas here, and each test also checks that the lesson text still
//! says the worked value, so an edit of either side fails. Registered in the lesson's own `assets/lessons/<id>/claims.toml`.
//! Not engine claims: the engines for these lessons are not built yet (the lessons are drafts).

use novo_checks::calc::starter::typical_cos_phi;

const HARMONICS: &str = include_str!("../../../../../assets/lessons/alu-308-harmonics/lesson.toml");
const POWER_FACTOR: &str =
    include_str!("../../../../../assets/lessons/alu-308-power-factor/lesson.toml");
const METERING: &str =
    include_str!("../../../../../assets/lessons/alu-308-metering-ct/lesson.toml");

/// The lesson text without its `#` comment lines: only what a learner can read is claimed.
fn shown(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn says(text: &str, what: &str) {
    assert!(text.contains(what), "the lesson no longer says `{what}`");
}

#[test]
fn the_harmonics_lesson_quotes_tdd_and_the_supply_ratio() {
    // 40 % THDi at half of the full-load current is 20 % of full load.
    let tdd: f64 = 40.0 * 0.5;
    assert!((tdd - 20.0).abs() < 1e-9);
    says(HARMONICS, "40 % THDi while the drive runs at half");
    // 10 kA over 250 A is ratio 40. The limit table itself is not held, so the lesson quotes no share.
    let ratio: f64 = 10_000.0 / 250.0;
    assert!((ratio - 40.0).abs() < 1e-9);
    says(HARMONICS, "10 000 A divided by 250 A is 40");
    for banned in ["5 % below ratio", "8 % from", "from 20 to 50", "12 % from"] {
        assert!(
            !shown(HARMONICS).contains(banned),
            "no limit-table share: `{banned}`"
        );
    }
    // The typical ladder of the research notes, marked typical in the text.
    for band in [
        "90 to 120 %",
        "35 to 45 %",
        "5 to 10 %",
        "10 to 12 %",
        "3 to 5 %",
    ] {
        says(HARMONICS, band);
    }
    says(HARMONICS, "Typical");
}

#[test]
fn the_power_factor_lesson_quotes_the_bank_current_and_the_resonance() {
    // 50 kvar at 400 V: 72 A.
    let i = 50_000.0 / (3f64.sqrt() * 400.0);
    assert_eq!(i.round() as i64, 72);
    says(POWER_FACTOR, "is 72 A");
    // The breaker factors of a bank (1.5, 1.31) come from capacitor makers and are not held: not quoted.
    for banned in ["108 A", "94 A", "1.31", "times 1.5", "1.3 to 1.5"] {
        assert!(
            !shown(POWER_FACTOR).contains(banned),
            "no bank breaker factor: `{banned}`"
        );
    }
    says(POWER_FACTOR, "the factor the bank maker's data gives");
    // Resonance order sqrt(10 000 kVA / 350 kvar) = 5.35, 267 Hz at 50 Hz.
    let h0 = (10_000.0f64 / 350.0).sqrt();
    assert!((h0 - 5.35).abs() < 0.01, "{h0}");
    assert_eq!((h0 * 50.0).round() as i64, 267);
    says(POWER_FACTOR, "is 28.6, and its square root is 5.35: 267 Hz");
    // Detuning reactors: tuning order 1/sqrt(p).
    for (p, order) in [(0.07f64, 3.78), (0.057, 4.2), (0.14, 2.67)] {
        let n = 1.0 / p.sqrt();
        assert!((n - order).abs() < 0.03, "{p}: {n}");
    }
    assert_eq!((50.0 / 0.07f64.sqrt()).round() as i64, 189);
    says(POWER_FACTOR, "is 3.78, about 190 Hz on 50 Hz");
    says(POWER_FACTOR, "4.2");
    says(POWER_FACTOR, "2.7");
    // The typical power factor the lesson quotes for a 4 kW motor.
    assert!((typical_cos_phi(4.0) - 0.80).abs() < 1e-9);
    says(POWER_FACTOR, "0.80 for 4 kW");
}

#[test]
fn the_metering_lesson_quotes_the_ratio_and_the_burden() {
    // 60 A through 100/5 A: 3 A.
    assert!((60.0 * 5.0 / 100.0 - 3.0_f64).abs() < 1e-9);
    says(METERING, "60 A times 5 / 100 is 3 A");
    // 40 m of 2.5 mm2 copper: R = 40 x 0.0178 / 2.5 = 0.285 ohm; 5 A gives 7.1 VA; 1 A gives 0.29 VA.
    let r: f64 = 40.0 * 0.0178 / 2.5;
    assert!((r - 0.285).abs() < 0.001, "{r}");
    assert!((25.0 * 0.285 - 7.1_f64).abs() < 0.05);
    assert!((1.0 * 0.285 - 0.29_f64).abs() < 0.01);
    says(METERING, "25 A squared times 0.285 ohm is 7.1 VA");
    says(METERING, "about 0.29 VA");
    // The ratio the meter multiplies by.
    assert_eq!(100 / 5, 20);
    says(METERING, "ratio of 20");
}
