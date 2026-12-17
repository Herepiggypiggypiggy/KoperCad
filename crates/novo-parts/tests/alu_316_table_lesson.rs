//! What the lesson `alu-316-parts-table` tells the learner to type and what it says happens.
//!
//! All data here is made up (maker "Demo Maker").

use novo_parts::*;

/// The three lines of `prices.csv` as the lesson spells them.
const PRICES: &str = "Maker;Order number;Description;Rated current [A];Power loss [W];Price\n\
Demo Maker;DM-9;Contactor 9 A;9;1,2;12,50 EUR\n\
Demo Maker;DM-12;Contactor 12 A;12;1,5;14,80 EUR\n";

fn preview(mapping: &Mapping, sheet: &Sheet) -> ImportPreview {
    build_preview(sheet, mapping, "prices.csv", "2026-12-15", &Catalog::new())
}

fn sheet() -> Sheet {
    TableFile::read("prices.csv", PRICES.as_bytes())
        .unwrap()
        .sheets
        .remove(0)
}

#[test]
fn the_price_list_of_the_lesson_maps_by_header_units_and_adds_two_new_parts() {
    let sheet = sheet();
    let mapping = Mapping::suggest(&sheet, 0);
    let target = |h: &str| {
        mapping
            .columns
            .iter()
            .find(|c| c.header == h)
            .unwrap_or_else(|| panic!("no column {h}"))
            .target
            .clone()
    };
    assert_eq!(target("Maker"), Target::Manufacturer);
    assert_eq!(target("Order number"), Target::OrderNumber);
    assert_eq!(
        target("Rated current [A]"),
        Target::Measure("rated_current_a")
    );
    assert_eq!(target("Power loss [W]"), Target::Measure("power_loss_w"));
    assert_eq!(target("Price"), Target::Price);
    let p = preview(&mapping, &sheet);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    // The window's button reads "Add 2 parts to the catalog".
    assert_eq!(p.counts().new + p.counts().changed, 2);
    let first = &p.parts[0];
    assert_eq!(first.order_number, "DM-9");
    assert_eq!(first.data["power_loss_w"], novo_core::Value::Float(1.2));
    let price = first.price.as_ref().unwrap();
    assert_eq!((price.amount, price.currency.as_str()), (12.5, "EUR"));
}

#[test]
fn the_lesson_source_label_defaults_to_not_stated_and_typed_by_a_person_is_recorded() {
    let sheet = sheet();
    let mut mapping = Mapping::suggest(&sheet, 0);
    // "Source not stated": the default never claims the maker.
    let p = preview(&mapping, &sheet);
    assert_eq!(p.parts[0].source_of("power_loss_w"), DataSource::Unknown);
    mapping.origin = DataSource::Typed;
    let p = preview(&mapping, &sheet);
    assert_eq!(p.parts[0].source_of("power_loss_w"), DataSource::Typed);
    let prov = p.parts[0].provenance.as_ref().unwrap();
    assert_eq!(prov.source, "import:table");
    assert!(!prov.redistributable());
}
