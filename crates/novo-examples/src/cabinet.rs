//! Cabinet steps every example shares: parts get their catalog data, the enclosure and plate are
//! made on the cabinet structure, and the rules planner places rails, ducts and devices.

use novo_core::{
    DeviceTag, MountingPlate, Part, Result as ModelResult, Structure, StructureId, Tx, Value,
};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::{apply_plan, load, set_enclosure, set_plate};
use novo_layout::rules::RuleSet;
use novo_parts::{Catalog, DataSource, PartKey};

/// The fixture's parts are bare (maker and order number). Gives each one
/// that the starter catalog knows its sizes and technical data, so the
/// cabinet, 3D and heat have real numbers to work with. Catalog data is
/// copied, never invented here.
pub fn give_parts_their_data(tx: &mut Tx<'_>) -> ModelResult<()> {
    let catalog = Catalog::starter();
    let parts: Vec<_> = tx.project().all::<Part>().map(|p| p.id).collect();
    for id in parts {
        let Some(part) = tx.project().get::<Part>(id) else {
            continue;
        };
        let Some(known) = catalog.get(&PartKey::new(&part.manufacturer, &part.order_number)) else {
            continue;
        };
        let estimated = known.source_of(novo_parts::keys::POWER_LOSS_W) == DataSource::Estimated;
        let known = known.to_model(id);
        tx.update::<Part>(id, |p| {
            p.type_number = known.type_number;
            p.description = known.description;
            p.properties = known.properties;
            if estimated {
                p.properties.insert(
                    novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
                    Value::Text("estimated".into()),
                );
            }
        })?;
    }
    Ok(())
}

/// The cabinet structure at `location` (`+CAB`), made an enclosure with its
/// mounting plate and enclosure interior.
pub fn prepare_cabinet(
    tx: &mut Tx<'_>,
    location: &str,
    plate: MountingPlate,
    enclosure: &Enclosure,
) -> ModelResult<StructureId> {
    // The outline filing has already made the structure of the location.
    let tag = DeviceTag::parse(location)?;
    let existing = tx
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .map(|s| s.id);
    let cab = match existing {
        Some(id) => id,
        None => tx.add_structure(tag, "Control cabinet", true)?,
    };
    tx.update::<Structure>(cab, |s| {
        s.enclosure = true;
        s.description = "Control cabinet".into();
    })?;
    set_plate(tx, cab, plate)?;
    set_enclosure(tx, cab, enclosure)?;
    Ok(cab)
}

/// Lets the rules planner propose rails, ducts and device places for the
/// devices of the cabinet (what Place all does).
pub fn plan_cabinet(tx: &mut Tx<'_>, cab: StructureId) -> ModelResult<()> {
    // Pilot devices (buttons, lamps) would go to the door, which needs a
    // wiring opening before their wires can be routed; the examples draw
    // every wire, so they stay on the plate.
    let location = tx
        .project()
        .structures()
        .find(|s| s.id == cab)
        .map(|s| s.tag.location.clone());
    if let Some(location) = location {
        let pilots: Vec<_> = tx
            .project()
            .devices()
            .filter(|d| {
                d.tag.location == location
                    && matches!(
                        d.tag.letter_code().to_ascii_uppercase().as_str(),
                        "S" | "H" | "P"
                    )
                    && novo_layout::site::stated_site(tx.project(), d).is_none()
            })
            .map(|d| d.id)
            .collect();
        for pilot in pilots {
            tx.set_property(
                pilot,
                novo_layout::site::SITE_KEY,
                Some(Value::Text("plate".into())),
            )?;
        }
    }
    let layout = load(tx.project(), cab).expect("the plate was just set");
    let (plan, _) = novo_layout::autoplan::plan(tx.project(), cab, &layout, &RuleSet::standard());
    apply_plan(tx, cab, &plan)
}
