//! Part of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Planning rule for fixing a wiring duct to the plate when the layout does
/// not say how: a fixing 25 mm from each end and none further apart than
/// 200 mm. An assumption (common practice), not a datasheet value.
pub const DUCT_FIXING_END_MM: f64 = 25.0;
pub const DUCT_FIXING_PITCH_MM: f64 = 200.0;

/// The fixing positions along a duct of `length` mm, from its start, mm. A length that is no
/// duct's (see [`crate::drill::rail_length_is_sane`]) has none: a stored length must never size
/// the list.
pub fn duct_fixings(length: f64) -> Vec<f64> {
    if !crate::drill::rail_length_is_sane(length) {
        return Vec::new();
    }
    if length <= 2.0 * DUCT_FIXING_END_MM {
        return vec![length / 2.0];
    }
    let span = length - 2.0 * DUCT_FIXING_END_MM;
    let gaps = (span / DUCT_FIXING_PITCH_MM).ceil().max(1.0) as usize;
    (0..=gaps)
        .map(|i| DUCT_FIXING_END_MM + span * i as f64 / gaps as f64)
        .collect()
}

pub fn duct_fixing_note(length: f64) -> String {
    let at = duct_fixings(length);
    let list = at.iter().map(|x| mm(*x)).collect::<Vec<_>>().join(", ");
    format!(
        "Fixing (a planning rule, not a datasheet value): {} rivets or screws on the centre line of the duct base at {list} mm from the start; the duct maker's instructions win. These holes are not in the drilling list.",
        at.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absurd_duct_length_has_no_fixings() {
        for length in [4_294_967_296.0, 9.2e18, f64::INFINITY, f64::NAN, -1.0] {
            assert!(duct_fixings(length).is_empty(), "{length}");
        }
        assert_eq!(duct_fixings(450.0).len(), 3);
    }
}
