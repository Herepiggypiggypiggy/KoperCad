//! Part of the former single-file `model.rs`; no behaviour change.

use super::*;

#[test]
fn terminal_parts_are_referenced_and_cleared_with_the_part() {
    let mut doc = Document::default();
    let ((terminal, clamp), _) = doc
        .transact("Strip", |tx| {
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let terminal = tx.add_terminal(x1, "1")?;
            let clamp = tx.add_part("Phoenix Contact", "3031212")?;
            tx.update::<Terminal>(terminal, |t| t.part = Some(clamp))?;
            Ok((terminal, clamp))
        })
        .unwrap();
    assert!(
        doc.project()
            .referrers(clamp)
            .any(|id| id == AnyId::from(terminal))
    );
    doc.transact("Delete part", |tx| tx.remove(clamp)).unwrap();
    assert_eq!(doc.project().get::<Terminal>(terminal).unwrap().part, None);

    // A part that does not exist is refused.
    let missing = PartId(9999);
    assert!(
        doc.transact("Bad part", |tx| {
            tx.update::<Terminal>(terminal, |t| t.part = Some(missing))
        })
        .is_err()
    );
}

#[test]
fn optional_pins_and_rated_current() {
    let mut doc = Document::default();
    let ((q1, part), _) = doc
        .transact("Breaker", |tx| {
            let page = tx.add_page("1")?;
            let q1 = tx.add_device(DeviceTag::parse("-Q1")?, "Breaker")?;
            tx.place_symbol(
                page,
                "iec/protection/breaker",
                Placement::at(Point::new(0.0, 0.0)),
                vec![
                    Pin::new("1", 0.0, 0.0),
                    Pin::new("2", 0.0, 10.0),
                    Pin::new("PE", 5.0, 10.0).optional(),
                ],
                SymbolRole::Device {
                    device: q1,
                    main: true,
                },
            )?;
            let part = tx.add_part("Acme", "B16")?;
            tx.update::<Part>(part, |p| {
                p.properties
                    .insert(RATED_CURRENT_A.into(), Value::Float(16.0));
            })?;
            Ok((q1, part))
        })
        .unwrap();
    let json = doc.project().to_json();
    assert_eq!(json.matches("\"optional\": true").count(), 1);
    let loaded = Project::from_json(&json).unwrap();
    let pins = &loaded.symbols().next().unwrap().pins;
    assert_eq!(pins.iter().filter(|p| p.optional).count(), 1);

    assert_eq!(doc.project().rated_current_a(q1), None);
    doc.transact("Assign", |tx| tx.assign_part(q1, part))
        .unwrap();
    assert_eq!(doc.project().rated_current_a(q1), Some(16.0));
    // A value on the device overrides its part.
    doc.transact("Override", |tx| {
        tx.set_property(q1, RATED_CURRENT_A, Some(Value::Int(10)))
    })
    .unwrap();
    assert_eq!(doc.project().rated_current_a(q1), Some(10.0));
}

#[test]
fn moving_to_another_page_carries_wires_and_labels() {
    let mut doc = Document::default();
    let ((p1, p2, a, b, stay, wire, label, cable), _) = doc
        .transact("Circuit", |tx| {
            let p1 = tx.add_page("1")?;
            let p2 = tx.add_page("2")?;
            let mut place = |x: f64| {
                tx.place_symbol(
                    p1,
                    "x",
                    Placement::at(Point::new(x, 0.0)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                    SymbolRole::Unassigned,
                )
            };
            let (a, b, stay) = (place(0.0)?, place(20.0)?, place(40.0)?);
            let wire = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 1))?;
            tx.update::<Wire>(wire, |w| w.route = vec![Point::new(0.0, 20.0)])?;
            let outside = tx.connect(Endpoint::pin(b, 0), Endpoint::pin(stay, 0))?;
            tx.remove(outside)?;
            let label = tx.add_text(
                p1,
                TextContent::WireNumber,
                TextPlacement::default(),
                Some(wire.into()),
            )?;
            let cable = tx.add_cable(
                DeviceTag::parse("-W1")?,
                vec![CableCore {
                    name: "1".into(),
                    cross_section_mm2: None,
                    shield: false,
                    wire: Some(wire),
                }],
            )?;
            tx.dismiss("terminal.suggest", vec![wire.into()])?;
            Ok((p1, p2, a, b, stay, wire, label, cable))
        })
        .unwrap();
    doc.execute(Command::MoveToPage {
        items: vec![a.into(), b.into()],
        page: p2,
        offset: Point::new(100.0, 0.0),
    })
    .unwrap();
    let project = doc.project();
    assert_eq!(project.symbol(a).unwrap().page, p2);
    assert_eq!(
        project.symbol(a).unwrap().placement.origin,
        Point::new(100.0, 0.0)
    );
    assert_eq!(project.wire(wire).unwrap().page, p2);
    assert_eq!(project.wire(wire).unwrap().route, [Point::new(100.0, 20.0)]);
    assert_eq!(project.text(label).unwrap().page, p2);
    assert_eq!(project.cable(cable).unwrap().cores[0].wire, Some(wire));
    assert!(project.is_dismissed("terminal.suggest", &[wire.into()]));
    assert!(
        project
            .netlist()
            .connected(Endpoint::pin(a, 1), Endpoint::pin(b, 1))
    );
    assert_eq!(project.symbol(stay).unwrap().page, p1);
    // One undo step puts everything back.
    doc.undo().unwrap();
    assert_eq!(doc.project().wire(wire).unwrap().page, p1);
    assert_eq!(doc.project().symbol(b).unwrap().page, p1);

    // A wire to something that stays is refused, with nothing changed.
    doc.transact("Wire out", |tx| {
        tx.connect(Endpoint::pin(b, 0), Endpoint::pin(stay, 0))
            .map(|_| ())
    })
    .unwrap();
    let before = doc.project().to_json();
    let err = doc
        .execute(Command::MoveToPage {
            items: vec![a.into(), b.into()],
            page: p2,
            offset: Point::default(),
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::WireLeavesSelection(_)));
    assert_eq!(doc.project().to_json(), before);
    // The editor can show every wire such a move would cut.
    let leaving = doc.project().wires_leaving(&[a.into(), b.into()]);
    assert_eq!(leaving.len(), 1);
    let cut = doc.project().wire(leaving[0]).unwrap();
    assert!(cut.ends().contains(&Endpoint::pin(stay, 0)));
    assert!(
        doc.project()
            .wires_leaving(&[a.into(), b.into(), stay.into()])
            .is_empty()
    );
}

#[test]
fn follow_up_work_joins_the_last_undo_step() {
    let mut doc = Document::default();
    // Nothing to join yet: the follow-up is its own step.
    doc.amend_last("Add report", |tx| tx.add_page("20"))
        .unwrap();
    assert_eq!(doc.undo_depth(), 1);
    doc.mark_saved();

    doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let (report, changes) = doc
        .amend_last("Add report", |tx| tx.add_page("21"))
        .unwrap();
    assert_eq!(changes.added.len(), 1);
    assert_eq!(doc.undo_depth(), 2);
    assert_eq!(doc.undo_label(), Some("Add page"));
    assert!(doc.is_dirty());

    // One undo takes back the edit and its follow-up.
    doc.undo().unwrap();
    assert_eq!(doc.project().pages().count(), 1);
    assert!(!doc.is_dirty());
    doc.redo().unwrap();
    assert!(doc.project().page(report).is_some());

    // After an undo there is no step to join.
    doc.undo().unwrap();
    doc.amend_last("Add report", |tx| tx.add_page("22"))
        .unwrap();
    assert_eq!(doc.undo_label(), Some("Add report"));
    assert!(!doc.can_redo());
}

#[test]
fn a_hand_drawn_mark_survives_copies_splits_and_files() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let wire = doc.project().wires().next().expect("a wire").id;
    doc.transact("Hand-draw", |tx| {
        tx.update::<Wire>(wire, |w| {
            w.route = vec![Point::new(30.0, 30.0), Point::new(30.0, 50.0)];
            w.hand_drawn = true;
        })
    })
    .unwrap();
    let json = doc.project().to_json();
    assert!(json.contains("hand_drawn"));
    let back = Project::from_json(&json).unwrap();
    assert!(back.wire(wire).unwrap().hand_drawn);
    let _ = s;
    let (_, second) = doc
        .transact("Branch", |tx| tx.split_wire(wire, Point::new(30.0, 40.0)))
        .unwrap()
        .0;
    assert!(doc.project().wire(second).unwrap().hand_drawn);
}

#[test]
fn a_tools_own_refusal_names_what_and_why() {
    let err = ModelError::Refused {
        what: "channel".into(),
        reason: "no free channel on this card".into(),
    };
    assert_eq!(err.to_string(), "channel: no free channel on this card");
}
