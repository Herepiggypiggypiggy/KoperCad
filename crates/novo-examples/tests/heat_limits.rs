//! The door and the pump are judged by the heat result, so every device in their cabinet that gives
//! off heat has a temperature limit: a part with a loss and no limit never fails, which would let the
//! example pass on a gap. The limits are estimates until read from the maker's datasheet (see
//! `docs/catalog-heat-sources.md`).

use novo_core::{DeviceTag, Document};
use novo_examples::gates::ExampleSpec;
use novo_thermal::{Options, simulate_steady_with};

fn spec(id: &str) -> ExampleSpec {
    novo_examples::all_examples(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no example {id}"))
}

fn devices_without_a_limit(id: &str) -> Vec<String> {
    let spec = spec(id);
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
    let p = doc.project();
    let cab = p
        .structures()
        .find(|s| s.tag == DeviceTag::parse(spec.cabinet.unwrap()).unwrap())
        .unwrap()
        .id;
    let scenario = novo_examples::gallery::cooled_scenario(p, cab).expect("a heat scenario");
    let result = simulate_steady_with(
        &scenario,
        Options {
            bands: false,
            advice: false,
        },
    )
    .expect("the heat run");
    result
        .devices
        .iter()
        .filter(|d| d.loss_w > 0.0 && d.margin_k.is_none())
        .map(|d| {
            p.devices()
                .find(|x| x.id.0 == d.id)
                .map_or_else(|| d.id.to_string(), |x| x.tag.to_string())
        })
        .collect()
}

#[test]
fn every_device_of_the_door_that_gives_off_heat_has_a_limit() {
    assert_eq!(devices_without_a_limit("roller-door"), Vec::<String>::new());
}

#[test]
fn every_device_of_the_pump_that_gives_off_heat_has_a_limit() {
    assert_eq!(
        devices_without_a_limit("pump-station"),
        Vec::<String>::new()
    );
}
