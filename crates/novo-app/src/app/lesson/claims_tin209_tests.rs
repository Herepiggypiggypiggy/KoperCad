//! What the Tin heat lessons (TIN-209) quote from the heat panel, checked against the code that draws it.
//! The lesson text is the claim.

#[test]
fn the_heat_lessons_quote_strings_the_heat_panel_draws() {
    let vents = include_str!("../view3d/vents.rs");
    // "Cooling selection proposes", "Add the filter fan and a grille to the cabinet" and
    // "A fan alone moves no air in a closed cabinet".
    assert!(
        vents
            .contains("Cooling selection proposes {} × {} ({:.0} m³/h installed, model estimate).")
    );
    assert!(vents.contains("\"Add {} to the cabinet\""));
    assert!(vents.contains("\"the filter fan\""));
    assert!(vents.contains("{fans} and a grille"));
    assert!(vents.contains("a fan alone moves no air in a closed cabinet"));
    // "None: the enclosure is sealed" under Vents and fans.
    assert!(vents.contains("None: the enclosure is sealed"));
}
