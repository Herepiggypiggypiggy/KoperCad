//! Number formatting helpers.

/// `v` with at most `decimals` decimals and no trailing zeros: `1.50` with two
/// decimals is `1.5`, `4.0` is `4`. Used for conductor areas in mm².
pub fn trim_decimals(v: f64, decimals: usize) -> String {
    let t = format!("{v:.decimals$}");
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_zeros_and_point_are_dropped() {
        assert_eq!(trim_decimals(1.5, 2), "1.5");
        assert_eq!(trim_decimals(4.0, 2), "4");
        assert_eq!(trim_decimals(0.75, 2), "0.75");
        assert_eq!(trim_decimals(2.5, 3), "2.5");
        assert_eq!(trim_decimals(0.0, 3), "0");
        assert_eq!(trim_decimals(10.0, 3), "10");
        assert_eq!(trim_decimals(0.0004, 3), "0");
        assert_eq!(trim_decimals(0.0006, 3), "0.001");
    }

    #[test]
    fn zero_decimals_keeps_integer_zeros() {
        assert_eq!(trim_decimals(100.0, 0), "100");
        assert_eq!(trim_decimals(0.4, 0), "0");
    }
}
