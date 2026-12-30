//! The one reading of a device's stated power.

/// The power in kW from what a device states, looked up by property key.
///
/// `power_w` is what the Inspector wrote before its Power field was in kW. It is
/// only ever typed by a person, so where a device holds both it is the entry
/// that was meant, and it wins over `power_kw`.
pub fn stated_kw(stated: impl Fn(&str) -> Option<f64>) -> Option<f64> {
    let positive = |key| stated(key).filter(|v| v.is_finite() && *v > 0.0);
    positive("power_w")
        .map(|w| w / 1000.0)
        .or_else(|| positive("power_kw"))
}

#[cfg(test)]
mod tests {
    use super::stated_kw;

    #[test]
    fn either_field_is_read_and_the_typed_watts_win() {
        let of = |w: Option<f64>, kw: Option<f64>| {
            stated_kw(|key| match key {
                "power_w" => w,
                "power_kw" => kw,
                _ => None,
            })
        };
        assert_eq!(of(None, Some(2.2)), Some(2.2));
        assert_eq!(of(Some(15_000.0), None), Some(15.0));
        assert_eq!(of(Some(15_000.0), Some(2.2)), Some(15.0));
        assert_eq!(of(Some(0.0), Some(2.2)), Some(2.2));
        assert_eq!(of(None, None), None);
    }
}
