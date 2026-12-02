//! Dutch aliases: navigate commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Navigate
    nl("nav.partner", &[], &["naar partner", "kruisverwijzing"]),
    nl(
        "nav.all_references",
        &[],
        &["alle verwijzingen", "waar gebruikt"],
    ),
    nl("nav.show_schematic", &[], &["toon in schema", "in schema"]),
    nl("nav.show_cabinet", &[], &["toon in kast", "in kast"]),
    nl("nav.show_3d", &[], &["toon in 3d", "in 3d"]),
    nl("nav.back", &[], &["terug"]),
    nl("nav.forward", &[], &["vooruit"]),
    nl("nav.previous_page", &[], &["vorige pagina"]),
    nl("nav.next_page", &[], &["volgende pagina"]),
];
