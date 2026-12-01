//! Placing a macro: tags, wire numbers, preview and undo.

use novo_core::*;
use novo_workflow::macro_place::{
    Bounds, PlaceOptions, PlaceView, WireNumbers, capture, captured_parts, free_origin,
    origin_in_view, parts_from_json, parts_to_json, place_macro, preview, selection_origin,
};

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

fn pins() -> Vec<Pin> {
    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)]
}

/// Draws breaker -Q1 wired to motor -M1 (wire numbered `W1`) on a page and
/// captures it as the block `starter`.
fn starter() -> BlockDefinition {
    let mut doc = Document::default();
    let (def, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.update::<Page>(page, |p| p.structure = tag("=A1"))?;
            let q = tx.add_device(tag("=A1-Q1"), "Breaker")?;
            let m = tx.add_device(tag("=A1-M1"), "Motor")?;
            let mut sym = |x: f64, d: DeviceId| {
                tx.place_symbol(
                    page,
                    "x",
                    Placement::at(Point::new(x, 0.0)),
                    pins(),
                    SymbolRole::Device {
                        device: d,
                        main: true,
                    },
                )
            };
            let (q1, m1) = (sym(10.0, q)?, sym(30.0, m)?);
            let wire = tx.connect(Endpoint::pin(q1, 1), Endpoint::pin(m1, 0))?;
            tx.update::<Wire>(wire, |w| w.number = Some("W1".into()))?;
            let id = tx.define_block(
                "starter",
                &[q1.into(), m1.into()],
                Point::new(10.0, 0.0),
                Vec::new(),
            )?;
            Ok(tx.project().block_definition(id).unwrap().clone())
        })
        .unwrap();
    def
}

/// A project with one page and a breaker -Q1 already drawn, and a wire
/// numbered `W1`.
fn target() -> (Document, PageId) {
    let mut doc = Document::default();
    let (page, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.update::<Page>(page, |p| p.structure = tag("=A1"))?;
            let q = tx.add_device(tag("=A1-Q1"), "Breaker")?;
            let a = tx.place_symbol(
                page,
                "x",
                Placement::at(Point::new(0.0, 0.0)),
                pins(),
                SymbolRole::Device {
                    device: q,
                    main: true,
                },
            )?;
            let b = tx.place_symbol(
                page,
                "x",
                Placement::at(Point::new(0.0, 50.0)),
                pins(),
                SymbolRole::Unassigned,
            )?;
            let wire = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
            tx.update::<Wire>(wire, |w| w.number = Some("W1".into()))?;
            Ok(page)
        })
        .unwrap();
    (doc, page)
}

fn place(
    doc: &mut Document,
    page: PageId,
    options: &PlaceOptions,
) -> novo_workflow::macro_place::Placed {
    let (placed, _) = doc
        .transact("Place macro", |tx| {
            place_macro(tx, starter(), page, Point::new(100.0, 0.0), options)
        })
        .unwrap();
    placed
}

#[test]
fn tags_continue_and_placed_wires_are_numbered_by_the_scheme() {
    let (mut doc, page) = target();
    let placed = place(&mut doc, page, &PlaceOptions::default());
    assert_eq!(placed.report.tags, vec![tag("=A1-M1"), tag("=A1-Q2")]);
    assert_eq!(placed.report.cleared_wires, 1);
    assert!(placed.report.kept_wire_numbers.is_empty());
    assert!(!placed.report.reused_definition);
    assert_eq!(placed.report.numbered_wires, vec!["1".to_string()]);
    let mut numbers: Vec<_> = doc
        .project()
        .wires()
        .filter_map(|w| w.number.clone())
        .collect();
    numbers.sort();
    assert_eq!(numbers, ["1", "W1"], "the target's own number is untouched");
}

#[test]
fn the_project_scheme_decides_the_placed_numbers() {
    let (mut doc, page) = target();
    doc.transact("Scheme", |tx| {
        let mut scheme = novo_numbering::Scheme::new(novo_numbering::SchemeKind::ByPage);
        scheme.prefix = "C".into();
        scheme.store(tx)
    })
    .unwrap();
    let placed = place(&mut doc, page, &PlaceOptions::default());
    assert_eq!(placed.report.numbered_wires, vec!["C1.1".to_string()]);
    // A second placement continues the series.
    let again = place(&mut doc, page, &PlaceOptions::default());
    assert_eq!(again.report.numbered_wires, vec!["C1.2".to_string()]);
}

#[test]
fn clear_leaves_the_placed_wires_unnumbered() {
    let (mut doc, page) = target();
    let options = PlaceOptions {
        wire_numbers: WireNumbers::Clear,
        ..PlaceOptions::default()
    };
    let placed = place(&mut doc, page, &options);
    assert!(placed.report.numbered_wires.is_empty());
    let numbered = doc.project().wires().filter(|w| w.number.is_some()).count();
    assert_eq!(numbered, 1, "only the target's own wire is numbered");
}

#[test]
fn keep_drops_a_clashing_number_and_says_so() {
    let (mut doc, page) = target();
    let options = PlaceOptions {
        wire_numbers: WireNumbers::Keep,
        ..PlaceOptions::default()
    };
    let placed = place(&mut doc, page, &options);
    assert_eq!(placed.report.clashes, vec!["W1".to_string()]);
    assert!(placed.report.kept_wire_numbers.is_empty());
    assert_eq!(placed.report.numbered_wires, vec!["1".to_string()]);

    // In an empty project the number survives.
    let mut empty = Document::default();
    let (p, _) = empty.transact("Page", |tx| tx.add_page("1")).unwrap();
    let placed = place(&mut empty, p, &options);
    assert_eq!(placed.report.kept_wire_numbers, vec!["W1".to_string()]);
}

#[test]
fn preview_matches_the_placement_and_changes_nothing() {
    let (mut doc, page) = target();
    let before = doc.project().to_json();
    let options = PlaceOptions::default();
    let report = preview(
        doc.project(),
        &starter(),
        page,
        Point::new(100.0, 0.0),
        &options,
    )
    .unwrap();
    assert_eq!(doc.project().to_json(), before);
    let placed = place(&mut doc, page, &options);
    assert_eq!(report, placed.report);
}

#[test]
fn one_undo_step_and_the_definition_is_reused() {
    let (mut doc, page) = target();
    let depth = doc.undo_depth();
    let first = place(&mut doc, page, &PlaceOptions::default());
    assert_eq!(doc.undo_depth(), depth + 1);
    let second = place(&mut doc, page, &PlaceOptions::default());
    assert!(second.report.reused_definition);
    assert_eq!(first.definition, second.definition);
    assert_eq!(second.report.tags, vec![tag("=A1-M2"), tag("=A1-Q3")]);
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.project().block_definitions().count(), 0);
    assert_eq!(doc.project().devices().count(), 1);
}

#[test]
fn a_different_definition_under_the_same_name_is_refused() {
    let (mut doc, page) = target();
    place(&mut doc, page, &PlaceOptions::default());
    let mut other = starter();
    other.description = "x".into();
    other.members.pop();
    let result = doc.transact("Place macro", |tx| {
        place_macro(tx, other, page, Point::default(), &PlaceOptions::default())
    });
    assert!(matches!(result, Err(ModelError::DuplicateBlock(_))));
}

#[test]
fn capture_leaves_the_project_alone_and_places_elsewhere() {
    let (mut doc, page) = target();
    let items: Vec<AnyId> = doc.project().symbols().map(|s| s.id.into()).collect();
    let before = doc.project().to_json();
    let def = capture(doc.project(), "pair", "Two symbols", &items).unwrap();
    assert_eq!(doc.project().to_json(), before);
    assert_eq!(def.name, "pair");
    assert_eq!(def.description, "Two symbols");
    assert_eq!(
        selection_origin(doc.project(), &items),
        Point::new(0.0, 0.0)
    );

    let origin = free_origin(doc.project(), page, 20.0);
    assert_eq!(origin, Point::new(20.0, 0.0));
    let (placed, _) = doc
        .transact("Place macro", |tx| {
            place_macro(tx, def, page, origin, &PlaceOptions::default())
        })
        .unwrap();
    assert_eq!(placed.report.tags, vec![tag("=A1-Q2")]);
}

#[test]
fn capture_refuses_terminals_and_an_empty_page_has_the_origin() {
    let mut doc = Document::default();
    let (_page, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let strip = tx.add_terminal_strip(tag("=A1-X1"))?;
            let t = tx.add_terminal(strip, "1")?;
            tx.place_symbol(
                page,
                "terminal",
                Placement::at(Point::new(5.0, 5.0)),
                pins(),
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            Ok(page)
        })
        .unwrap();
    let items: Vec<AnyId> = doc.project().symbols().map(|s| s.id.into()).collect();
    assert!(capture(doc.project(), "x", "", &items).is_err());
    let (empty, _) = doc.transact("Page", |tx| tx.add_page("2")).unwrap();
    assert_eq!(
        free_origin(doc.project(), empty, 20.0),
        Point::new(0.0, 0.0)
    );
}

#[test]
fn free_origin_clears_the_pins_of_a_wide_symbol() {
    let mut doc = Document::default();
    let (page, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.place_symbol(
                page,
                "x",
                Placement::at(Point::new(10.0, 4.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 50.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            Ok(page)
        })
        .unwrap();
    assert_eq!(
        free_origin(doc.project(), page, 20.0),
        Point::new(80.0, 4.0)
    );
}

#[test]
fn parts_travel_with_the_macro_and_are_added_once() {
    let (mut doc, page) = target();
    let (items, _) = doc
        .transact("Part", |tx| {
            let q = tx.project().devices().next().unwrap().id;
            let part = tx.add_part("ABB", "2CDS253001R0164")?;
            tx.update::<Part>(part, |p| p.description = "MCB 1P 16A".into())?;
            tx.assign_part(q, part)?;
            Ok(tx
                .project()
                .symbols()
                .map(|s| AnyId::from(s.id))
                .collect::<Vec<_>>())
        })
        .unwrap();
    let def = capture(doc.project(), "pair", "", &items).unwrap();
    let parts = captured_parts(doc.project(), &def);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].order_number, "2CDS253001R0164");

    // Through the file's JSON and into a project that has no such part.
    let parts = parts_from_json(&parts_to_json(&parts));
    assert_eq!(parts.len(), 1);
    assert!(parts_from_json(&serde_json::json!([{"device": "x"}, 3])).is_empty());
    let mut empty = Document::default();
    let (p, _) = empty.transact("Page", |tx| tx.add_page("1")).unwrap();
    let options = PlaceOptions {
        parts,
        ..PlaceOptions::default()
    };
    let place_here = |doc: &mut Document| {
        let def = def.clone();
        let options = options.clone();
        doc.transact("Place", move |tx| {
            place_macro(tx, def, p, Point::default(), &options)
        })
        .unwrap()
        .0
    };
    let first = place_here(&mut empty);
    assert_eq!(first.report.parts_assigned, 1);
    place_here(&mut empty);
    assert_eq!(empty.project().parts().count(), 1, "the part is added once");
    let part = empty.project().parts().next().unwrap();
    assert_eq!(part.description, "MCB 1P 16A");
    let assigned = empty
        .project()
        .devices()
        .filter(|d| d.parts == vec![part.id])
        .count();
    assert_eq!(assigned, 2);

    // Without parts in the options none is assigned.
    let plain = doc
        .transact("Place", |tx| {
            place_macro(
                tx,
                def.clone(),
                page,
                Point::new(100.0, 0.0),
                &PlaceOptions::default(),
            )
        })
        .unwrap()
        .0;
    assert_eq!(plain.report.parts_assigned, 0);
}

fn view(pointer: Option<Point>) -> PlaceView {
    PlaceView {
        visible: Some((Point::new(100.0, 100.0), Point::new(400.0, 300.0))),
        pointer,
        sheet: Some((420.0, 297.0)),
        grid: 5.0,
    }
}

#[test]
fn a_macro_lands_at_the_pointer_snapped_to_the_grid() {
    let (doc, page) = target();
    let (at, outside) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &view(Some(Point::new(213.0, 152.0))),
        20.0,
    );
    assert_eq!(at, Point::new(215.0, 150.0));
    assert!(!outside);
}

#[test]
fn a_macro_on_an_empty_page_lands_at_the_pointer_too() {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    let (at, _) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &view(Some(Point::new(200.0, 120.0))),
        20.0,
    );
    assert_eq!(at, Point::new(200.0, 120.0));
    // With no pointer on the drawing the empty page starts inside the frame, not on the sheet's
    // own corner (the ruler).
    let (at, _) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &view(None),
        20.0,
    );
    assert_eq!(at, Point::new(20.0, 20.0));
}

#[test]
fn a_macro_at_the_pointer_stays_on_the_sheet() {
    let (doc, page) = target();
    let (at, _) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &view(Some(Point::new(399.0, 299.0))),
        20.0,
    );
    // 420 - 60 - 10 and, above the title block, 297 - 40 - 50, snapped to the 5 mm grid.
    assert_eq!(at, Point::new(350.0, 205.0));
}

#[test]
fn a_pointer_off_screen_or_on_drawn_symbols_falls_back_to_the_view() {
    let (doc, page) = target();
    // Off screen: the corner of the view (110, 110 → grid).
    let (at, outside) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &view(Some(Point::new(900.0, 900.0))),
        20.0,
    );
    assert_eq!(at, Point::new(110.0, 110.0));
    assert!(!outside);
    // On the drawn symbols (they sit at 0..50 mm): the view's corner when
    // that is free, and beside the drawing when the view is on them too.
    let on_drawing = PlaceView {
        visible: Some((Point::new(0.0, 0.0), Point::new(300.0, 200.0))),
        pointer: Some(Point::new(5.0, 5.0)),
        sheet: Some((420.0, 297.0)),
        grid: 5.0,
    };
    let (at, outside) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(60.0, 40.0),
        &on_drawing,
        20.0,
    );
    assert_eq!(at, free_origin(doc.project(), page, 20.0));
    assert!(outside);
}

#[test]
fn the_box_of_a_circuit_drawn_away_from_the_origin_lands_on_the_pointer() {
    let (doc, page) = target();
    // A starter is drawn at (40, 50) in its own coordinates: placing at the
    // pointer minus that offset puts the box's top-left under the pointer.
    let bounds = Bounds {
        min: Point::new(25.0, 35.0),
        size: (60.0, 40.0),
    };
    let (origin, outside) = origin_in_view(
        doc.project(),
        page,
        bounds,
        &view(Some(Point::new(200.0, 150.0))),
        20.0,
    );
    assert_eq!(origin, Point::new(175.0, 115.0));
    assert!(!outside);
}

#[test]
fn a_box_over_the_title_block_is_moved_clear_of_it_and_one_that_fits_stays() {
    let sheet = Some((420.0, 297.0));
    // Asked at the bottom right corner: the title block (150 x 50 mm) is there.
    let moved = novo_workflow::macro_place::fit_on_sheet(
        Point::new(390.0, 270.0),
        (60.0, 40.0),
        sheet,
        0.0,
    );
    assert_eq!(moved, Point::new(350.0, 207.0));
    // In free space on the left it stays where it was asked.
    let kept =
        novo_workflow::macro_place::fit_on_sheet(Point::new(50.0, 50.0), (60.0, 40.0), sheet, 0.0);
    assert_eq!(kept, Point::new(50.0, 50.0));
}

#[test]
fn a_circuit_with_no_room_beside_the_drawing_lands_on_the_sheet_not_past_its_edge() {
    let (doc, page) = target();
    // 380 mm wide: beside the drawing it would run past the right edge.
    let on_drawing = PlaceView {
        visible: Some((Point::new(0.0, 0.0), Point::new(300.0, 200.0))),
        pointer: Some(Point::new(5.0, 5.0)),
        sheet: Some((420.0, 297.0)),
        grid: 5.0,
    };
    let (at, outside) = origin_in_view(
        doc.project(),
        page,
        Bounds::at_origin(380.0, 40.0),
        &on_drawing,
        20.0,
    );
    assert!(outside, "the view had no room, so the view follows");
    assert!(at.x >= 0.0 && at.y >= 0.0);
    assert!(at.x + 380.0 <= 420.0, "past the right edge: {at:?}");
    assert!(at.y + 40.0 <= 297.0, "past the bottom edge: {at:?}");
    // Wider than the space left of the title block, so it stays above it.
    assert!(at.y + 40.0 <= 297.0 - 50.0, "over the title block: {at:?}");
}

#[test]
fn the_first_place_on_an_empty_page_is_inside_the_frame() {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    let project = doc.project();
    let view = PlaceView {
        visible: None,
        pointer: None,
        sheet: Some((420.0, 297.0)),
        grid: 4.0,
    };
    let (origin, _) = origin_in_view(project, page, Bounds::at_origin(60.0, 40.0), &view, 20.0);
    assert!(
        origin.x >= 20.0 && origin.y >= 20.0,
        "the corner of the sheet is the ruler, not drawing room: {origin:?}"
    );
    assert_eq!((origin.x / 4.0).fract(), 0.0);
}
