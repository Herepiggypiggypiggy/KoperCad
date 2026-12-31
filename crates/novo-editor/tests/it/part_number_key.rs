//! The Delete key on a picked part number writes the device property that the canvas reads when it draws
//! part numbers. The editor writes the key as a literal (novo-canvas is optional there), so this keeps
//! the two in step.
#![cfg(feature = "art")]

use novo_canvas::model::{SHOW_DESCRIPTION_KEY, SHOW_PART_KEY};
use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};
use novo_editor::Editor;

#[test]
fn hide_part_number_writes_the_key_the_canvas_reads() {
    let mut doc = Document::default();
    let ((sym, dev), _) = doc
        .transact("device", |tx| {
            let page = tx.add_page("1")?;
            let dev = tx.add_device(DeviceTag::parse("-K1")?, "Contactor")?;
            let sym = tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(40.0, 40.0)),
                vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 8.0)],
                SymbolRole::Device {
                    device: dev,
                    main: true,
                },
            )?;
            Ok((sym, dev))
        })
        .unwrap();
    doc.transact("describe", |tx| {
        tx.set_property(dev, SHOW_DESCRIPTION_KEY, Some(Value::Bool(true)))
    })
    .unwrap();
    let mut editor = Editor::default();
    assert!(editor.hide_part_number(&mut doc, sym));
    let device = doc.project().device(dev).unwrap();
    assert_eq!(
        device.properties.get(SHOW_PART_KEY),
        Some(&Value::Bool(false)),
        "the editor and novo-canvas must use the same key"
    );
    assert!(
        !novo_canvas::model::description_wanted(doc.project(), dev),
        "the description goes with the label it is part of"
    );
}
