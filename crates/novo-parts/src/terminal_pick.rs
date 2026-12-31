//! One place that picks the DIN rail terminal block for a circuit, from the
//! cable's cross-section and the protective device above it. Generators, kits
//! and wizards call [`pick_terminal`] instead of naming a 2.5 mm² block.
//!
//! The ladder is the Phoenix Contact UT screw family. Order numbers,
//! connection ranges, rated currents and widths were read from maker data
//! sheets as distributors publish them; widths include no end cover. They are
//! planning figures: check the sheet of the block you order.

use novo_core::TerminalKind;

/// Rated current in A and the smallest and largest copper cross-section, in
/// mm², the external terminals take, in rising order of current
/// (IEC 61439-1 Annex A).
pub const ANNEX_A: &[(f64, f64, f64)] = &[
    (6.0, 0.75, 1.5),
    (8.0, 1.0, 2.5),
    (10.0, 1.0, 2.5),
    (13.0, 1.0, 2.5),
    (16.0, 1.5, 4.0),
    (20.0, 1.5, 6.0),
    (25.0, 2.5, 6.0),
    (32.0, 2.5, 10.0),
    (40.0, 4.0, 16.0),
    (63.0, 6.0, 25.0),
    (80.0, 10.0, 35.0),
    (100.0, 16.0, 50.0),
    (125.0, 25.0, 70.0),
    (160.0, 35.0, 95.0),
    (200.0, 50.0, 120.0),
    (250.0, 70.0, 150.0),
    (315.0, 95.0, 240.0),
];

/// The range for a circuit: the row of the smallest listed current that is at
/// least `rated_a`. `None` above the last row or for a non-positive current.
pub fn annex_a_range(rated_a: f64) -> Option<(f64, f64)> {
    if rated_a.is_nan() || rated_a <= 0.0 {
        return None;
    }
    ANNEX_A
        .iter()
        .find(|(a, _, _)| *a + 1e-9 >= rated_a)
        .map(|(_, lo, hi)| (*lo, *hi))
}

/// One size of the terminal ladder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalSize {
    /// The maker's type of the grey feed-through block, such as `UT 4`.
    pub type_number: &'static str,
    /// Nominal cross-section in mm².
    pub nominal_mm2: f64,
    /// Smallest and largest conductor both the grey and the PE block take.
    pub min_mm2: f64,
    pub max_mm2: f64,
    /// Rated current in A.
    pub rated_a: f64,
    /// Width on the rail in mm.
    pub width_mm: f64,
    /// Order number of the grey feed-through block.
    pub feed_through: &'static str,
    /// Order number of the blue block for a neutral, where this ladder has
    /// one; without it the neutral takes the grey block.
    pub blue: Option<&'static str>,
    /// Order number of the green-yellow PE block; none for the high-current
    /// blocks, whose PE conductor lands on a PE stud ([`PE_STUD`]).
    pub protective_earth: Option<&'static str>,
}

impl TerminalSize {
    /// The order number for a terminal of this kind. Fused and disconnect
    /// terminals are other block families: `None`.
    pub fn order_number(&self, kind: TerminalKind) -> Option<&'static str> {
        match kind {
            TerminalKind::Feedthrough => Some(self.feed_through),
            TerminalKind::Neutral => Some(self.blue.unwrap_or(self.feed_through)),
            TerminalKind::ProtectiveEarth => self.protective_earth,
            TerminalKind::Fuse | TerminalKind::Disconnect => None,
        }
    }
}

macro_rules! size {
    ($t:literal, $nom:literal, $min:literal, $max:literal, $a:literal, $w:literal,
     $grey:literal, $blue:expr, $pe:expr) => {
        TerminalSize {
            type_number: $t,
            nominal_mm2: $nom,
            min_mm2: $min,
            max_mm2: $max,
            rated_a: $a,
            width_mm: $w,
            feed_through: $grey,
            blue: $blue,
            protective_earth: $pe,
        }
    };
}

/// The ladder, smallest first.
pub const TERMINAL_SIZES: &[TerminalSize] = &[
    size!(
        "UT 2,5",
        2.5,
        0.14,
        4.0,
        24.0,
        5.2,
        "3044076",
        Some("3044089"),
        Some("3044092")
    ),
    size!(
        "UT 4",
        4.0,
        0.14,
        6.0,
        32.0,
        6.2,
        "3044102",
        None,
        Some("3044128")
    ),
    size!(
        "UT 6",
        6.0,
        0.2,
        10.0,
        41.0,
        8.2,
        "3044131",
        None,
        Some("3044157")
    ),
    size!(
        "UT 10",
        10.0,
        0.5,
        16.0,
        57.0,
        10.2,
        "3044160",
        None,
        Some("3044173")
    ),
    size!(
        "UT 16",
        16.0,
        1.5,
        25.0,
        76.0,
        12.2,
        "3044199",
        None,
        Some("3044212")
    ),
    size!(
        "UT 35",
        35.0,
        1.5,
        35.0,
        125.0,
        16.0,
        "3044225",
        None,
        Some("3044241")
    ),
    // High-current blocks, from the maker's data sheets (see the catalogue).
    size!(
        "UKH 95", 95.0, 25.0, 95.0, 232.0, 25.0, "3010013", None, None
    ),
    size!(
        "UKH 150", 150.0, 35.0, 150.0, 309.0, 31.0, "3010110", None, None
    ),
];

/// The PE landing for a conductor larger than any PE block of the ladder: a
/// generic stud to the main earthing terminal, with estimated figures.
pub const PE_STUD: (&str, &str) = ("Generic", "GEN-PE-STUD-150");

/// The width on the rail of a block of the ladder, by its order number.
pub fn ladder_width_mm(manufacturer: &str, order_number: &str) -> Option<f64> {
    if (manufacturer, order_number) == PE_STUD {
        return Some(40.0);
    }
    let (block, ..) = ladder_block(manufacturer, order_number)?;
    TERMINAL_SIZES
        .iter()
        .find(|s| s.type_number == block)
        .map(|s| s.width_mm)
}

/// A block of the ladder as ordered, for the design checks: its type, the
/// largest conductor it takes and its rated current. `None` for any other
/// part.
pub fn ladder_block(manufacturer: &str, order_number: &str) -> Option<(&'static str, f64, f64)> {
    if (manufacturer, order_number) == PE_STUD {
        return Some(("PE stud", 150.0, 309.0));
    }
    if !manufacturer.eq_ignore_ascii_case("Phoenix Contact") {
        return None;
    }
    // The blue 2.5 mm² block is the same size as the grey one.
    let order = if order_number == "3044089" {
        "3044076"
    } else {
        order_number
    };
    TERMINAL_SIZES.iter().find_map(|s| {
        if Some(order) == s.protective_earth {
            Some((s.type_number, s.max_mm2, s.rated_a))
        } else if order == s.feed_through || Some(order) == s.blue {
            // The grey UT 35 takes more than its PE block.
            let max = if order == "3044225" { 50.0 } else { s.max_mm2 };
            Some((s.type_number, max, s.rated_a))
        } else {
            None
        }
    })
}

/// The smallest block for a conductor of `conductor_mm2` on a circuit whose
/// protective device is rated `protection_a` (`None` for a PE conductor, or
/// where no device is known).
///
/// The block's nominal cross-section holds the conductor, its rated current
/// holds the device's, and it takes the largest conductor IEC 61439-1 Annex A
/// asks for at that current. `None` when no block in the ladder does: land
/// the cable on the device or a power block instead.
pub fn pick_terminal(
    conductor_mm2: f64,
    protection_a: Option<f64>,
) -> Option<&'static TerminalSize> {
    if !conductor_mm2.is_finite() || conductor_mm2 <= 0.0 {
        return None;
    }
    let current = protection_a.filter(|a| a.is_finite() && *a > 0.0);
    let annex_hi = current.and_then(annex_a_range).map(|(_, hi)| hi);
    TERMINAL_SIZES.iter().find(|s| {
        conductor_mm2 <= s.nominal_mm2 + 1e-9
            && current.is_none_or(|a| a <= s.rated_a + 1e-9)
            && annex_hi.is_none_or(|hi| hi <= s.max_mm2 + 1e-9)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(mm2: f64, a: Option<f64>) -> Option<&'static str> {
        pick_terminal(mm2, a).map(|s| s.type_number)
    }

    #[test]
    fn the_cable_and_the_protective_device_both_decide() {
        assert_eq!(picked(1.5, Some(10.0)), Some("UT 2,5"));
        assert_eq!(picked(2.5, Some(16.0)), Some("UT 2,5"));
        // Annex A asks up to 6 mm² at 20 A.
        assert_eq!(picked(2.5, Some(20.0)), Some("UT 4"));
        // The cable is larger than the current needs.
        assert_eq!(picked(10.0, Some(16.0)), Some("UT 10"));
        // The current is larger than the cable's own size would suggest.
        assert_eq!(picked(4.0, Some(63.0)), Some("UT 16"));
        assert_eq!(picked(1.5, None), Some("UT 2,5"));
        assert_eq!(picked(50.0, None), Some("UKH 95"));
        assert_eq!(picked(120.0, None), Some("UKH 150"));
        assert_eq!(picked(185.0, None), None);
        // Annex A asks up to 50 mm² at 125 A, more than UT 35 takes.
        assert_eq!(picked(35.0, Some(125.0)), Some("UKH 95"));
        assert_eq!(picked(0.0, Some(10.0)), None);
    }

    #[test]
    fn every_kind_of_block_has_its_own_number() {
        let small = pick_terminal(2.5, None).unwrap();
        assert_eq!(
            small.order_number(TerminalKind::ProtectiveEarth),
            Some("3044092")
        );
        assert_eq!(small.order_number(TerminalKind::Neutral), Some("3044089"));
        let large = pick_terminal(10.0, None).unwrap();
        assert_eq!(large.order_number(TerminalKind::Neutral), Some("3044160"));
        assert_eq!(
            large.order_number(TerminalKind::ProtectiveEarth),
            Some("3044173")
        );
        assert_eq!(large.order_number(TerminalKind::Fuse), None);
    }
}
