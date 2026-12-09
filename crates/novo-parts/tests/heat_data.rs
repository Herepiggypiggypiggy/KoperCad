//! Every starter-catalogue part that mounts on a DIN rail or a plate and gives off heat also states
//! the highest ambient it takes, so the heat result can judge it (an example never gets a pass because a
//! part has no limit). The values are estimates until read from the maker's datasheet; the source of
//! each is recorded and `docs/catalog-heat-sources.md` says where it comes from.

use novo_core::Value;
use novo_parts::{Catalog, DataSource};

#[test]
fn every_part_with_a_footprint_and_a_loss_has_a_temperature_limit() {
    let catalog = Catalog::starter();
    let mut missing = Vec::new();
    for part in catalog.parts() {
        let has_loss = part.data.contains_key("power_loss_w");
        let on_the_plate = part.data.get("mounting").is_some_and(
            |m| matches!(m, Value::Text(t) if t.contains("DIN rail") || t.contains("plate")),
        );
        if on_the_plate && has_loss && !part.data.contains_key("max_ambient_c") {
            missing.push(format!("{} {}", part.manufacturer, part.order_number));
        }
    }
    assert!(missing.is_empty(), "no max_ambient_c: {missing:?}");
}

#[test]
fn a_temperature_limit_says_where_it_came_from() {
    let catalog = Catalog::starter();
    for part in catalog.parts() {
        if part.data.contains_key("max_ambient_c") {
            let source = part.sources.get("max_ambient_c");
            assert!(
                matches!(
                    source,
                    Some(DataSource::Estimated | DataSource::MakerDatasheet)
                ),
                "{} {}: {source:?}",
                part.manufacturer,
                part.order_number
            );
        }
    }
}
