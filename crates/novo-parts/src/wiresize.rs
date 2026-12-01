//! Conductor sizes written in American units: `14 AWG`, `#14`, `4/0 AWG`, `22-10 AWG`,
//! `250 kcmil`. The catalog stores square millimetres, so a table import converts here.
//!
//! The AWG gauge follows the standard formula `d = 0.127 mm * 92^((36 - n) / 39)` (n = -3
//! for 4/0, -2 for 3/0, -1 for 2/0, 0 for 1/0); `1 kcmil = 0.506707 mm²` (MCM is the same
//! unit). A larger gauge number is a smaller conductor, so a range `22-10 AWG` runs from the
//! area of 22 up to the area of 10 whichever way round it is written.

/// A conductor size or range in square millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireSize {
    /// The smallest conductor, `None` when the text named one size only.
    pub min: Option<f64>,
    pub max: f64,
    /// `"AWG"` or `"kcmil"`: what the text was written in.
    pub unit: &'static str,
}

const KCMIL_MM2: f64 = 0.506_707;

/// Area in mm² of AWG gauge `n` (-3 is 4/0), rounded to three decimals the way wire tables
/// print it (14 AWG is 2.081, 4/0 is 107.219).
pub fn awg_area_mm2(n: i32) -> f64 {
    let d = 0.127 * 92f64.powf((36.0 - f64::from(n)) / 39.0);
    round3(std::f64::consts::FRAC_PI_4 * d * d)
}

/// Area in mm² of `kcmil` thousand circular mils.
pub fn kcmil_area_mm2(kcmil: f64) -> f64 {
    round3(kcmil * KCMIL_MM2)
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Whether `unit` (as the header gave it, any case) is an American conductor unit.
pub fn is_american_unit(unit: &str) -> bool {
    matches!(
        unit.trim().to_lowercase().as_str(),
        "awg" | "kcmil" | "mcm" | "kcm"
    )
}

/// Reads `raw` as an American conductor size. `column_unit` is the unit the header named, used
/// when the cell has none. `None` when the text is not in AWG or kcmil (the caller then reads
/// it as mm²). `Some(Err(why))` for an American size that cannot be right.
pub fn parse(raw: &str, column_unit: &str) -> Option<Result<WireSize, String>> {
    let text = raw
        .trim()
        .to_lowercase()
        .replace(['\u{a0}', '\u{202f}'], " ");
    let has_awg = text.contains("awg");
    let has_kcmil = text.contains("kcmil") || text.contains("mcm");
    let in_text = match (has_awg, has_kcmil) {
        (true, true) => Some("both"),
        (true, false) => Some("awg"),
        (false, true) => Some("kcmil"),
        _ => None,
    };
    let unit = match in_text {
        Some("both") => "AWG/kcmil",
        Some("awg") => "AWG",
        Some(_) => "kcmil",
        // `#14` is how American drawings write a gauge.
        None if text.starts_with('#')
            && text[1..].starts_with(|c: char| {
                c.is_ascii_digit() || matches!(c, '-' | '+' | '\u{2212}')
            }) =>
        {
            "AWG"
        }
        None if is_american_unit(column_unit) => {
            if column_unit.trim().eq_ignore_ascii_case("awg") {
                "AWG"
            } else {
                "kcmil"
            }
        }
        None => return None,
    };
    // `14 AWG (2.5 mm²)`: the metric size beside it is the maker's own figure; let the
    // ordinary reader take it.
    if text.contains("mm") {
        return None;
    }
    // A sign in front of the first number is not a range sign: there is no "-3 AWG" (the aught
    // sizes are written 3/0), and reading it as 3 AWG would store a wrong conductor.
    if text
        .trim_start_matches(['#', ' '])
        .starts_with(['-', '\u{2212}', '+'])
    {
        return Some(Err(format!(
            "\"{raw}\" has a sign in front of the size; write aught sizes as 4/0, not -3. Left unknown"
        )));
    }
    let numbers = numbers_of(&text, unit != "kcmil");
    if numbers.is_empty() {
        return Some(Err(format!("\"{raw}\" holds no {unit} size; left unknown")));
    }
    if numbers.len() > 2 {
        return Some(Err(format!(
            "\"{raw}\" holds more than a range of {unit} sizes; left unknown"
        )));
    }
    let mut areas = Vec::new();
    for (at, n) in numbers.iter().enumerate() {
        // `6 AWG - 350 kcmil`: the last number is the kcmil one.
        let is_awg = unit == "AWG" || (unit == "AWG/kcmil" && at + 1 < numbers.len());
        let area = if is_awg {
            if n.fract() != 0.0 || !(-3.0..=40.0).contains(n) {
                return Some(Err(format!(
                    "\"{raw}\": {n} is not an AWG size (4/0 to 40); left unknown"
                )));
            }
            awg_area_mm2(*n as i32)
        } else {
            if *n <= 0.0 || *n > 5000.0 {
                return Some(Err(format!(
                    "\"{raw}\": {n} kcmil is not a conductor size; left unknown"
                )));
            }
            kcmil_area_mm2(*n)
        };
        areas.push(area);
    }
    let lo = areas.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = areas.iter().copied().fold(0.0, f64::max);
    Some(Ok(WireSize {
        min: (areas.len() == 2).then_some(lo),
        max: hi,
        unit,
    }))
}

/// The numbers in `text`: gauge `n/0` counts as `1 - n`; `#` and unit words are skipped.
fn numbers_of(text: &str, gauge: bool) -> Vec<f64> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' || b[i] == b',') {
            i += 1;
        }
        let token = text[start..i]
            .trim_end_matches(['.', ','])
            .replace(',', ".");
        let Ok(n) = token.parse::<f64>() else {
            continue;
        };
        // `4/0`, `3/0`: aught sizes.
        if gauge && text[i..].starts_with("/0") && n.fract() == 0.0 && (1.0..=4.0).contains(&n) {
            out.push(1.0 - n);
            i += 2;
            continue;
        }
        // A negative gauge is not written; the `-` between two numbers is a range sign.
        out.push(n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str, unit: &str) -> WireSize {
        parse(raw, unit).unwrap().unwrap()
    }

    #[test]
    fn gauges_match_the_published_table() {
        // NEC chapter 9 table 8 / ASTM B258, mm² to three decimals.
        for (n, mm2) in [
            (30, 0.051),
            (26, 0.129),
            (22, 0.326),
            (20, 0.518),
            (18, 0.823),
            (16, 1.309),
            (14, 2.081),
            (12, 3.307),
            (10, 5.261),
            (8, 8.367),
            (6, 13.30),
            (4, 21.15),
            (2, 33.62),
            (1, 42.41),
            (0, 53.49),
            (-1, 67.43),
            (-2, 85.01),
            (-3, 107.2),
        ] {
            let got = awg_area_mm2(n);
            assert!((got - mm2).abs() / mm2 < 0.002, "{n} AWG: {got} vs {mm2}");
        }
    }

    #[test]
    fn single_sizes_and_the_ways_makers_write_them() {
        for raw in ["14 AWG", "AWG 14", "#14", "14AWG", " 14 awg solid"] {
            let w = ok(raw, "");
            assert_eq!((w.min, w.max, w.unit), (None, 2.081, "AWG"), "{raw}");
        }
        assert_eq!(ok("4/0 AWG", "").max, 107.219);
        assert_eq!(ok("2/0", "awg").max, 67.431);
        assert_eq!(ok("14", "AWG").max, 2.081, "the header names the unit");
    }

    #[test]
    fn a_range_runs_from_the_larger_gauge_number_to_the_smaller() {
        for raw in [
            "22-10 AWG",
            "10-22 AWG",
            "22 ... 10 AWG",
            "22 to 10 AWG",
            "22–10 AWG",
        ] {
            let w = ok(raw, "");
            assert_eq!((w.min, w.max), (Some(0.326), 5.261), "{raw}");
        }
        let w = ok("14-4/0 AWG", "");
        assert_eq!((w.min, w.max), (Some(2.081), 107.219));
    }

    #[test]
    fn kcmil_and_mcm() {
        let w = ok("250 kcmil", "");
        assert_eq!((w.min, w.max, w.unit), (None, 126.677, "kcmil"));
        assert_eq!(ok("500 MCM", "").max, 253.354);
        let w = ok("6 AWG - 350 kcmil", "");
        assert!(parse("6 AWG - 350 kcmil", "").is_some() && w.max > 170.0);
    }

    #[test]
    fn metric_text_and_wrong_sizes_are_not_converted_silently() {
        assert!(parse("2,5 mm²", "").is_none());
        assert!(parse("2,5", "mm2").is_none());
        assert!(parse("14 AWG (2.5 mm²)", "").is_none());
        assert!(parse("15 AWG", "").unwrap().is_ok());
        assert!(parse("14.5 AWG", "").unwrap().is_err());
        assert!(parse("50 AWG", "").unwrap().is_err());
        assert!(parse("AWG", "").unwrap().is_err());
        assert!(parse("22-14-10 AWG", "").unwrap().is_err());
        assert!(parse("0 kcmil", "").unwrap().is_err());
        for raw in [
            "-3 AWG",
            "#-3",
            "\u{2212}3 AWG",
            "-14 AWG",
            "+14 AWG",
            "-250 kcmil",
        ] {
            let why = parse(raw, "").unwrap().unwrap_err();
            assert!(why.contains("sign"), "{raw}: {why}");
        }
        // A range sign between two numbers is still a range.
        assert!(parse("22-10 AWG", "").unwrap().is_ok());
    }
}
