//! The project's letter rules decide the letter of a newly placed contactor
//! or breaker (PRT-D-16); a project without them keeps K and F.

use novo_core::{Document, PageId, Placement, Point, Rotation, Value};
use novo_editor::edit::{self, PlaceOptions};

fn setup(rules: &[(&str, &str)]) -> (Document, PageId) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    doc.transact("Rules", |tx| {
        tx.set_info(|i| {
            for (k, v) in rules {
                i.properties
                    .insert((*k).to_owned(), Value::Text((*v).to_owned()));
            }
        })
    })
    .unwrap();
    (doc, page)
}

fn tag_of(doc: &mut Document, page: PageId, key: &str, y: f64) -> String {
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(key).unwrap().clone();
    let placement = Placement {
        origin: Point::new(80.0, y),
        rotation: Rotation::R0,
        mirrored: false,
    };
    let (id, _) = doc
        .transact("place", |tx| {
            edit::place(tx, page, &sym, placement, &PlaceOptions::new())
        })
        .unwrap();
    let device = doc.project().symbol(id).unwrap().device().unwrap();
    doc.project().device(device).unwrap().tag.to_string()
}

#[test]
fn defaults_code_a_contactor_k_and_a_circuit_breaker_f() {
    let (mut doc, page) = setup(&[]);
    assert!(tag_of(&mut doc, page, "iec/coils/contactor", 80.0).contains('K'));
    assert!(tag_of(&mut doc, page, "iec/protection/mcb_1p", 160.0).contains('F'));
}

#[test]
fn the_contactor_rule_makes_a_contactor_coil_q_and_leaves_a_relay_coil_k() {
    let (mut doc, page) = setup(&[("letter.contactor", "q")]);
    assert!(tag_of(&mut doc, page, "iec/coils/contactor", 80.0).contains('Q'));
    assert!(tag_of(&mut doc, page, "iec/coils/relay", 160.0).contains('K'));
}

#[test]
fn the_breaker_rule_codes_every_breaker_q_or_f() {
    let (mut doc, page) = setup(&[("letter.breaker", "q")]);
    assert!(tag_of(&mut doc, page, "iec/protection/mcb_1p", 80.0).contains('Q'));
    let (mut doc, page) = setup(&[("letter.breaker", "f")]);
    assert!(
        tag_of(
            &mut doc,
            page,
            "iec/protection/motor_protection_breaker",
            80.0
        )
        .contains('F')
    );
}
