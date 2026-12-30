//! External terminals against the IEC 61439-1 Annex A range for the
//! protective device above the run.

use novo_checks::{Problem, ProblemKind, Severity, check};
use novo_core::*;
use novo_parts::{CatalogPart, DataSource, PartTerminal};
use novo_tests::{Board, distribution_board};

/// The distribution board with a terminal put at the motor end of the first
/// wire of the 16 A run to M1 (the breaker above it is 16 A). The terminal's
/// part states `range` for its point 1 (maker data), or nothing.
fn board_with_terminal(range: Option<(f64, f64)>) -> (Document, Board) {
    let mut doc = Document::default();
    let board = distribution_board(&mut doc).unwrap();
    doc.transact("Terminal", |tx| {
        let strip = tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
        let mut part = None;
        for (i, wire) in board.wires["m1"].into_iter().enumerate() {
            let page = tx.project().wire(wire).map(|w| w.page).expect("wire page");
            let terminal = tx.add_terminal(strip, (i + 1).to_string())?;
            let sym = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(10.0 + 10.0 * i as f64, 10.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?;
            if let Some(range) = range
                && part.is_none()
            {
                let mut p = CatalogPart::new("Acme", "TB-1");
                p.terminals = vec![PartTerminal {
                    name: "1".into(),
                    wire_mm2: Some(range),
                    ..Default::default()
                }];
                p.sources.insert(
                    novo_parts::CONNECTION_SOURCE_KEY.into(),
                    DataSource::MakerDatasheet,
                );
                let model = p.to_model(PartId::from(0));
                let id = tx.add_part(&model.manufacturer, &model.order_number)?;
                tx.update::<Part>(id, |x| x.properties = model.properties.clone())?;
                part = Some(id);
            }
            if let Some(id) = part {
                tx.update::<Terminal>(terminal, |t| t.part = Some(id))?;
            }
            let original = tx.project().wire(wire).map(|w| w.to).expect("wire");
            tx.update::<Wire>(wire, |w| w.to = Endpoint::pin(sym, 0))?;
            tx.connect(Endpoint::pin(sym, 1), original)?;
        }
        Ok(())
    })
    .unwrap();
    (doc, board)
}

fn found(doc: &Document) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::WireRange && p.message.contains("Annex A"))
        .collect()
}

#[test]
fn a_terminal_that_takes_the_annex_a_range_is_quiet() {
    // 16 A: 1.5 to 4 mm².
    let (doc, _) = board_with_terminal(Some((1.5, 4.0)));
    assert!(found(&doc).is_empty(), "{:?}", found(&doc));
    // A wider range covers it too.
    let (doc, _) = board_with_terminal(Some((0.5, 6.0)));
    assert!(found(&doc).is_empty());
}

#[test]
fn a_terminal_that_cannot_take_the_largest_conductor_is_a_warning() {
    let (doc, _) = board_with_terminal(Some((1.5, 2.5)));
    let p = found(&doc);
    // One finding per phase terminal.
    assert_eq!(p.len(), 3, "{p:?}");
    assert_eq!(p[0].severity, Severity::Warning);
    assert!(
        p[0].message.contains("takes 1.5–2.5 mm²"),
        "{}",
        p[0].message
    );
    assert!(
        p[0].message.contains("16 A circuit takes 1.5–4 mm²"),
        "{}",
        p[0].message
    );
}

#[test]
fn a_terminal_that_cannot_take_the_smallest_conductor_is_a_warning() {
    let (doc, _) = board_with_terminal(Some((2.5, 4.0)));
    assert_eq!(found(&doc).len(), 3);
}

#[test]
fn a_part_that_states_no_range_is_not_judged() {
    let (doc, _) = board_with_terminal(None);
    assert!(found(&doc).is_empty());
}

/// The same board with the terminals ordered as `order` and the run to M1
/// wired in `mm2`, behind a breaker of `breaker_a`.
fn board_with_block(order: &str, mm2: f64, breaker_a: f64) -> Document {
    let (mut doc, board) = board_with_terminal(None);
    doc.transact("Block", |tx| {
        let part = tx.add_part("Phoenix Contact", order)?;
        let terminals: Vec<_> = tx.project().terminals().map(|t| t.id).collect();
        for id in terminals {
            tx.update::<Terminal>(id, |t| t.part = Some(part))?;
        }
        for wire in board.wires["m1"] {
            tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(mm2))?;
        }
        let q2 = tx
            .project()
            .devices()
            .find(|d| d.tag.to_string().ends_with("-Q2"))
            .map(|d| d.id)
            .expect("Q2");
        tx.set_property(q2, "rated_current_a", Some(breaker_a.into()))?;
        Ok(())
    })
    .unwrap();
    doc
}

fn too_small(doc: &Document) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::WireRange && p.severity == Severity::Error)
        .collect()
}

#[test]
fn a_cable_too_large_for_its_block_is_an_error() {
    let fits = board_with_block("3044076", 2.5, 16.0);
    assert!(too_small(&fits).is_empty(), "{:?}", too_small(&fits));
    let found = too_small(&board_with_block("3044076", 120.0, 16.0));
    assert!(
        found[0].message.contains("does not fit") && found[0].message.contains("UT 2,5"),
        "{found:?}"
    );
    // A UT 10 block takes the 10 mm² cable.
    assert!(too_small(&board_with_block("3044160", 10.0, 16.0)).is_empty());
}

#[test]
fn a_protective_device_above_the_block_rating_is_an_error() {
    let found = too_small(&board_with_block("3044076", 2.5, 32.0));
    assert!(
        found
            .iter()
            .any(|p| p.message.contains("rated 24 A on a 32 A circuit")),
        "{found:?}"
    );
}

#[test]
fn a_block_that_is_too_small_says_what_the_block_has_to_take() {
    let fits = board_with_block("3044076", 2.5, 16.0);
    assert!(novo_checks::undersized_blocks(fits.project()).is_empty());
    let doc = board_with_block("3044076", 10.0, 32.0);
    let needs = novo_checks::undersized_blocks(doc.project());
    // One block for each of the three phases.
    assert_eq!(needs.len(), 3, "{needs:?}");
    let need = needs.values().next().unwrap();
    assert_eq!((need.conductor_mm2, need.protection_a), (10.0, Some(32.0)));
}

#[test]
fn the_repair_puts_a_block_that_holds_it_on_every_terminal_at_once() {
    let mut doc = board_with_block("3044076", 10.0, 32.0);
    let (changed, _) = doc
        .transact("Larger blocks", novo_checks::use_larger_blocks)
        .unwrap();
    assert_eq!(changed, 3);
    assert!(too_small(&doc).is_empty(), "{:?}", too_small(&doc));
    assert!(novo_checks::undersized_blocks(doc.project()).is_empty());
    let block = doc.project().parts().find(|p| p.order_number == "3044160");
    assert!(
        block.is_some_and(|p| !p.description.is_empty()),
        "{block:?}"
    );
}

#[test]
fn the_repair_lengthens_a_rail_the_wider_blocks_would_outgrow() {
    let mut doc = board_with_block("3044076", 10.0, 32.0);
    let (cab, rail) = {
        let (ids, _) = doc
            .transact("Cabinet", |tx| {
                let strip = tx.project().terminals().next().expect("terminal").strip;
                tx.set_property(strip, "width_mm", Some(Value::Float(3.0 * 5.2)))?;
                tx.set_property(strip, "height_mm", Some(Value::Float(45.0)))?;
                tx.set_property(strip, "depth_mm", Some(Value::Float(47.0)))?;
                let cab = tx.add_structure(DeviceTag::parse("+C1")?, "Cabinet", true)?;
                novo_layout::model::set_plate(
                    tx,
                    cab,
                    MountingPlate {
                        width: 400.0,
                        height: 300.0,
                        margin: 10.0,
                    },
                )?;
                let rail = tx.add_rail(cab, 40.0, 150.0, 36.0, RailKind::DinRail)?;
                // Placed once to learn how tall the strip is drawn, then on the rail.
                novo_layout::model::place_device(tx, cab, strip.raw(), 100.0, 40.0, false)?;
                let height = novo_layout::model::load(tx.project(), cab)
                    .expect("plate")
                    .placements[0]
                    .size
                    .height;
                novo_layout::model::place_device(
                    tx,
                    cab,
                    strip.raw(),
                    50.0,
                    150.0 - height / 2.0,
                    false,
                )?;
                Ok((cab, rail))
            })
            .unwrap();
        ids
    };
    let tight = |doc: &Document| {
        let l = novo_layout::model::load(doc.project(), cab).unwrap();
        novo_layout::stock::tight_rails(&l.rails, &l.placements)
    };
    assert!(tight(&doc).is_empty(), "{:?}", tight(&doc));
    let mounted = doc
        .project()
        .all::<CabinetPlacement>()
        .all(|p| p.rail == Some(rail));
    assert!(mounted, "the strip stands on the rail");
    let before = doc.project().get::<Rail>(rail).unwrap().length;
    doc.transact("Larger blocks", novo_checks::use_larger_blocks)
        .unwrap();
    assert!(doc.project().get::<Rail>(rail).unwrap().length > before);
    assert!(tight(&doc).is_empty(), "{:?}", tight(&doc));
}
