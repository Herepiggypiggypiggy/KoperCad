//! A custom device made in the creator is placed like a library symbol: it
//! gets the tag letter of its kind, carries the typed loss, current and size
//! on the device (so heat and layout read them), joins into nets, and one
//! undo takes the whole placement back.

use novo_core::{Document, Point, Value};
use novo_editor::{Catalog, Editor};
use novo_parts::custom_device::{DeviceSpec, Kind, library_of};
use novo_symbols::Library;

fn editor_with(specs: &[(String, DeviceSpec)]) -> Editor {
    let (custom, problems) = library_of(specs);
    assert!(problems.is_empty(), "{problems:?}");
    let (library, left_out) = Library::builtin().unwrap().layered(&custom);
    assert!(left_out.is_empty());
    let mut catalog = Catalog::new(library);
    for (slug, spec) in specs {
        catalog.set_device_defaults(&format!("custom/{slug}"), spec.device_properties());
    }
    let mut editor = Editor::default();
    editor.catalog = catalog;
    editor.auto_connect = false;
    editor
}

#[test]
fn placing_a_custom_device_carries_its_data_and_one_undo_removes_it() {
    let mut spec = DeviceSpec::starter("EV charger", Kind::Converter);
    spec.data.power_loss_w = Some(450.0);
    spec.data.rated_current_a = Some(32.0);
    spec.data.width_mm = Some(300.0);
    spec.data.height_mm = Some(400.0);
    spec.data.depth_mm = Some(150.0);
    let mut editor = editor_with(&[("evc".into(), spec)]);

    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    assert!(editor.begin_place("custom/evc", None));
    editor.click(&mut doc, page, Point::new(80.0, 80.0), 1.5);

    let project = doc.project();
    let device = project.devices().next().expect("a device was placed");
    assert!(device.tag.to_string().contains("-T"), "tag {}", device.tag);
    assert_eq!(
        device.properties.get("power_loss_w"),
        Some(&Value::Float(450.0))
    );
    assert_eq!(
        device.properties.get("rated_current_a"),
        Some(&Value::Float(32.0))
    );
    assert_eq!(
        device.properties.get("power_loss_source"),
        Some(&Value::Text("typed".into()))
    );
    // The layout reads the typed size, the heat estimate the typed loss.
    let size = novo_layout::model::device_size(project, device);
    assert_eq!((size.width, size.height), (300.0, 400.0));
    assert_eq!(
        novo_thermal::bridge::device_loss_w(project, device),
        Some(450.0)
    );
    assert!(!novo_thermal::bridge::device_loss_estimated(
        project, device
    ));

    doc.undo().unwrap();
    assert!(doc.project().devices().next().is_none());
    assert!(doc.project().symbols().next().is_none());
}

#[test]
fn a_busbar_makes_all_its_pins_one_net_for_the_netlist() {
    let spec = DeviceSpec::starter("Busbar 3x", Kind::Busbar);
    let mut editor = editor_with(&[("busbar-3x".into(), spec)]);
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    assert!(editor.begin_place("custom/busbar-3x", None));
    editor.click(&mut doc, page, Point::new(80.0, 80.0), 1.5);
    let symbol = doc.project().symbols().next().expect("placed");
    assert_eq!(symbol.bridges.len(), 1);
    assert_eq!(symbol.bridges[0].len(), 6);
}
