use novo_core::{DeviceTag, Pin, Placement, Point, Project, SymbolRole};
use novo_layout::model::{belonging, in_the_field};
use novo_layout::site::{Site, SiteSource, site_of};

/// A device with one drawn symbol of `key`.
fn drawn(tag: &str, key: &str) -> Project {
    let mut p = Project::new("t");
    p.transact("setup", |tx| {
        tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "Cabinet", true)?;
        let page = tx.add_page("P1")?;
        let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
        tx.place_symbol(
            page,
            key,
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        )?;
        Ok(())
    })
    .unwrap();
    p
}

fn site(tag: &str, key: &str) -> (Site, SiteSource) {
    let p = drawn(tag, key);
    let d = p.devices().next().unwrap();
    site_of(&p, d)
}

#[test]
fn sensors_batteries_and_generators_are_in_the_field_by_their_symbol() {
    // Tags with a letter code that says nothing about the field.
    for key in [
        "iec/sensors/pt100",
        "iec/sensors/proximity_no",
        "iec/sensors/float_nc",
        "iec/sources/battery",
        "iec/motors/generator_3ph",
    ] {
        assert_eq!(
            site("+CAB-X1", key),
            (Site::Field, SiteSource::Symbol),
            "{key}"
        );
    }
}

#[test]
fn supplies_and_contactors_stay_in_the_cabinet() {
    for key in ["iec/supplies/power_supply_dc", "iec/sources/ac_source"] {
        assert_eq!(site("+CAB-G1", key).0, Site::Plate, "{key}");
    }
}

#[test]
fn place_all_leaves_field_symbols_out_and_names_them() {
    let p = drawn("+CAB-B1", "iec/sensors/pt100");
    let cab = p.structures().find(|s| s.enclosure).unwrap().id;
    assert!(belonging(&p, cab).is_empty());
    assert_eq!(in_the_field(&p, cab).len(), 1);
}

#[test]
fn a_stated_plate_site_beats_the_symbol() {
    let mut p = drawn("+CAB-B1", "iec/sensors/pt100");
    let id = p.devices().next().unwrap().id;
    p.transact("state", |tx| {
        tx.set_property(
            id,
            novo_layout::site::SITE_KEY,
            Some(novo_core::Value::Text("plate".into())),
        )
    })
    .unwrap();
    let d = p.devices().next().unwrap();
    assert_eq!(site_of(&p, d), (Site::Plate, SiteSource::Stated));
}
