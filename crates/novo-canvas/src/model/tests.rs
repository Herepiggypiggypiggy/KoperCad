use super::*;
use novo_core::{DeviceTag, Document, Pin, Placement as MPlacement, Value};

fn doc() -> (Document, PageId, SymbolId, SymbolId, WireId) {
    let mut doc = Document::default();
    let ((page, k1, s1, w), _) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let k = tx.add_device(DeviceTag::parse("-K1")?, "Contactor")?;
            let s = tx.add_device(DeviceTag::parse("-S1")?, "Start")?;
            let k1 = tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: k,
                    main: true,
                },
            )?;
            let s1 = tx.place_symbol(
                page,
                "iec/no",
                MPlacement::at(Point::new(100.0, 60.0)),
                vec![Pin::new("13", 0.0, -5.0), Pin::new("14", 0.0, 5.0)],
                SymbolRole::Device {
                    device: s,
                    main: true,
                },
            )?;
            let w = tx.connect(Endpoint::pin(s1, 1), Endpoint::pin(k1, 0))?;
            Ok((page, k1, s1, w))
        })
        .unwrap();
    (doc, page, k1, s1, w)
}

#[test]
fn builds_page_items() {
    let (doc, page, k1, s1, w) = doc();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let scene = ps.scene();
    // Frame + 2 symbols + 1 wire.
    assert_eq!(scene.len(), 4);
    let coil = scene.get(item_id(k1)).unwrap();
    assert_eq!(coil.labels[0].text, "-K1");
    let snaps: Vec<Vec2> = coil.snap_points.iter().map(|s| s.pos).collect();
    assert_eq!(snaps, vec![Vec2::new(100.0, 95.0), Vec2::new(100.0, 105.0)]);
    // The wire runs from S1:14 to K1:A1.
    let wire = scene.get(item_id(w)).unwrap();
    let Shape::Polyline { points, .. } = &wire.primitives[0].shape else {
        panic!()
    };
    assert_eq!(
        points,
        &vec![Vec2::new(100.0, 65.0), Vec2::new(100.0, 95.0)]
    );
    assert_eq!(ps.model_id(item_id(s1)), Some(AnyId::Symbol(s1)));
    // Picking the wire on the canvas gives back the model wire.
    let hit = scene.pick(Vec2::new(100.2, 80.0), 1.0, 2.0).unwrap();
    assert_eq!(ps.model_id(hit.id), Some(AnyId::Wire(w)));
}

/// A vertical wire at `x` between two new symbols, from y 80 to y 120.
fn wire_at(doc: &mut Document, page: PageId, x: f32) -> (WireId, novo_core::ChangeSet) {
    wire_span(doc, page, x, 75.0, 125.0)
}

/// A vertical wire at `x` between two new symbols at `top` and `bottom`.
fn wire_span(
    doc: &mut Document,
    page: PageId,
    x: f32,
    top: f32,
    bottom: f32,
) -> (WireId, novo_core::ChangeSet) {
    doc.transact("wire", |tx| {
        let d = tx.add_device(DeviceTag::parse("-X9")?, "Terminal")?;
        let mut place = |y: f32| {
            tx.place_symbol(
                page,
                "iec/no",
                MPlacement::at(Point::new(f64::from(x), f64::from(y))),
                vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: false,
                },
            )
        };
        let top = place(top)?;
        let bottom = place(bottom)?;
        tx.connect(Endpoint::pin(top, 1), Endpoint::pin(bottom, 0))
    })
    .unwrap()
}

#[test]
fn wires_that_part_after_a_shared_stretch_get_a_dot_where_they_part() {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    let (ids, _) = doc
        .transact("wires", |tx| {
            let d = tx.add_device(DeviceTag::parse("-X9")?, "Terminal")?;
            let mut place = |x: f64, y: f64| {
                tx.place_symbol(
                    page,
                    "iec/no",
                    MPlacement::at(Point::new(x, y)),
                    vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)],
                    SymbolRole::Device {
                        device: d,
                        main: false,
                    },
                )
            };
            let a = place(100.0, 100.0)?;
            let b = place(100.0, 160.0)?;
            let c = place(140.0, 160.0)?;
            let straight = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
            let bent = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(c, 0))?;
            tx.update::<novo_core::Wire>(bent, |w| {
                w.route = vec![Point::new(100.0, 130.0), Point::new(140.0, 130.0)];
            })?;
            Ok((straight, bent))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let discs = |w: WireId| {
        ps.scene()
            .get(item_id(w))
            .unwrap()
            .primitives
            .iter()
            .filter(|p| matches!(p.shape, Shape::Circle { .. }))
            .count()
    };
    // Both wires start on the pin (a dot each at the pin); only the bent one has the extra
    // dot, at its first corner where it leaves the shared stretch.
    assert_eq!(discs(ids.1), discs(ids.0) + 1);
    assert_eq!(ps.branch_dot_count(doc.project()), 1);
}

fn right_note(symbol: SymbolId) -> SymbolNote {
    SymbolNote {
        symbol,
        lines: vec!["95-96 2.1".into()],
        warning: false,
        anchor: NoteAnchor::Right,
        rows: Vec::new(),
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    }
}

fn note_label_of(ps: &PageScene, symbol: SymbolId) -> Label {
    ps.scene()
        .get(item_id(symbol))
        .unwrap()
        .labels
        .last()
        .unwrap()
        .clone()
}

#[test]
fn a_note_a_wire_would_cross_moves_to_a_free_place_and_back() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [right_note(k1)], &PlaceholderArt);
    let home = note_label_of(&ps, k1);
    // A wire is drawn right through the note.
    let x = home.bounds().center().x;
    let (wire, _) = wire_at(&mut doc, page, x);
    ps.rebuild(doc.project(), &PlaceholderArt);
    let moved = note_label_of(&ps, k1);
    assert_ne!(moved.pos, home.pos, "the note left the wire");
    let wire_item = ps.scene().get(item_id(wire)).unwrap();
    for p in &wire_item.primitives {
        if let Shape::Polyline { points, .. } = &p.shape {
            for pair in points.windows(2) {
                assert!(
                    !crate::geom::segment_intersects_aabb(pair[0], pair[1], &moved.bounds()),
                    "{:?} still crosses the wire",
                    moved.bounds()
                );
            }
        }
    }
    // Same drawing, same place.
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert_eq!(note_label_of(&ps, k1), moved);
    // Deleting the wire brings the note back.
    let (_, changes) = doc.transact("delete", |tx| tx.remove(wire)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(note_label_of(&ps, k1).pos, home.pos);
}

#[test]
fn a_contact_table_moves_off_a_wire_as_a_whole() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let table = SymbolNote {
        symbol: k1,
        lines: Vec::new(),
        warning: false,
        anchor: NoteAnchor::Below,
        rows: vec![
            NoteRow::new(NoteGlyph::NormallyClosed, "95-96", "2.1"),
            NoteRow::new(NoteGlyph::NormallyOpen, "13-14", "2.2"),
        ],
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    };
    ps.set_notes(doc.project(), [table], &PlaceholderArt);
    let item = |ps: &PageScene| ps.scene().get(item_id(k1)).unwrap().clone();
    let home = item(&ps);
    let rows_box = |it: &Item, from: usize| -> crate::Aabb {
        it.labels[from..]
            .iter()
            .map(Label::bounds)
            .fold(crate::Aabb::EMPTY, |b, l| b.union(&l))
    };
    let first = home.labels.iter().position(|l| l.text == "95").unwrap();
    let home_box = rows_box(&home, first);
    // A wire runs down through the middle of the table.
    let (wire, _) = wire_at(&mut doc, page, home_box.center().x);
    ps.rebuild(doc.project(), &PlaceholderArt);
    let moved = item(&ps);
    let at = moved.labels.iter().position(|l| l.text == "95").unwrap();
    let moved_box = rows_box(&moved, at);
    assert_ne!(moved_box.min, home_box.min, "the table moved");
    // It moved whole: every row kept its place inside the table.
    assert!(
        ((moved_box.max - moved_box.min) - (home_box.max - home_box.min))
            .abs()
            .max_element()
            < 1e-3
    );
    assert_eq!(moved.primitives.len(), home.primitives.len());
    let wire_item = ps.scene().get(item_id(wire)).unwrap();
    let Shape::Polyline { points, .. } = &wire_item.primitives[0].shape else {
        panic!()
    };
    for l in &moved.labels[at..] {
        assert!(
            !crate::geom::segment_intersects_aabb(points[0], points[1], &l.bounds()),
            "{:?} is still crossed",
            l.text
        );
    }
}

#[test]
fn two_competing_notes_settle_and_stay_put() {
    let (mut doc, page, k1, _s1, _w) = doc();
    // A third symbol right beside the coil, so both notes want the
    // same room.
    let (x, _) = doc
        .transact("beside", |tx| {
            let d = tx.add_device(DeviceTag::parse("-K2")?, "Relay")?;
            tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(112.0, 100.0)),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(
        doc.project(),
        [right_note(k1), right_note(x)],
        &PlaceholderArt,
    );
    let both = |ps: &PageScene| (note_label_of(ps, k1), note_label_of(ps, x));
    ps.rebuild(doc.project(), &PlaceholderArt);
    let (a, b) = both(&ps);
    assert!(
        !a.bounds().intersects(&b.bounds()),
        "the two notes overlap: {:?} {:?}",
        a.bounds(),
        b.bounds()
    );
    // Placing again changes nothing.
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert_eq!(both(&ps), (a.clone(), b.clone()));
    // Nor does an edit far away.
    let ((far, _), _) = doc
        .transact("far", |tx| {
            let d = tx.add_device(DeviceTag::parse("-K9")?, "Far")?;
            let far = tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(500.0, 500.0)),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            Ok((far, ()))
        })
        .unwrap();
    ps.rebuild(doc.project(), &PlaceholderArt);
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(far, MPlacement::at(Point::new(520.0, 500.0)))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(both(&ps), (a, b));
}

#[test]
fn a_note_the_user_placed_is_an_obstacle_whatever_its_id() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let (x, _) = doc
        .transact("beside", |tx| {
            let d = tx.add_device(DeviceTag::parse("-K2")?, "Relay")?;
            tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(112.0, 160.0)),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(
        doc.project(),
        [right_note(k1), right_note(x)],
        &PlaceholderArt,
    );
    let home = note_label_of(&ps, k1).bounds();
    let default_x = note_label_of(&ps, x).bounds();
    // The later symbol's note is put by hand exactly on the first one's
    // place.
    let by = home.min - default_x.min;
    doc.transact("put", |tx| {
        tx.update::<SymbolInstance>(x, |s| {
            s.properties
                .insert(NOTE_DX.into(), Value::Float(f64::from(by.x)));
            s.properties
                .insert(NOTE_DY.into(), Value::Float(f64::from(by.y)));
        })
    })
    .unwrap();
    ps.rebuild(doc.project(), &PlaceholderArt);
    let (a, b) = (note_label_of(&ps, k1), note_label_of(&ps, x));
    assert!(
        (b.bounds().min - home.min).abs().max_element() < 1e-3,
        "the placed note stays"
    );
    assert!(
        !a.bounds().intersects(&b.bounds()),
        "the automatic note moved off it: {:?} {:?}",
        a.bounds(),
        b.bounds()
    );
}

#[test]
fn a_wire_far_below_a_tall_table_still_moves_it() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let rows: Vec<NoteRow> = (0..40)
        .map(|i| NoteRow::new(NoteGlyph::NormallyOpen, "13-14", &format!("2.{i}")))
        .collect();
    let table = SymbolNote {
        symbol: k1,
        lines: Vec::new(),
        warning: false,
        anchor: NoteAnchor::Below,
        rows,
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    };
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [table], &PlaceholderArt);
    let labels_of = |ps: &PageScene| {
        ps.scene()
            .get(item_id(k1))
            .unwrap()
            .labels
            .iter()
            .filter(|l| l.text == "13")
            .cloned()
            .collect::<Vec<_>>()
    };
    let home = labels_of(&ps);
    assert_eq!(home.len(), 40);
    let ink = ps.scene().get(item_id(k1)).unwrap().primitives[0]
        .shape
        .bounds();
    let x = home[0].bounds().center().x;
    // Far more than 60 mm below the ink, inside the table's lower rows.
    let top = ink.max.y + 110.0;
    assert!(home[39].bounds().max.y > top + 10.0, "the table is tall");
    let (_, changes) = wire_span(&mut doc, page, x, top - 5.0, top + 15.0);
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    let moved = labels_of(&ps);
    assert_ne!(moved[0].pos, home[0].pos, "the table moved off the wire");
}

#[test]
fn a_wire_drawn_later_moves_the_note_through_apply() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [right_note(k1)], &PlaceholderArt);
    let home = note_label_of(&ps, k1);
    let x = home.bounds().center().x;
    let (_, (_, changes)) = (0, wire_at(&mut doc, page, x));
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_ne!(note_label_of(&ps, k1).pos, home.pos);
}

#[test]
fn a_note_the_user_moved_stays_where_it_is() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [right_note(k1)], &PlaceholderArt);
    let home = note_label_of(&ps, k1);
    doc.transact("move the note", |tx| {
        tx.update::<SymbolInstance>(k1, |s| {
            s.properties.insert(NOTE_DX.into(), Value::Float(30.0));
            s.properties.insert(NOTE_DY.into(), Value::Float(-8.0));
        })
    })
    .unwrap();
    ps.rebuild(doc.project(), &PlaceholderArt);
    let by = Vec2::new(30.0, -8.0);
    assert_eq!(note_label_of(&ps, k1).pos, home.pos + by);
    // A wire through its new place does not move it.
    let x = note_label_of(&ps, k1).bounds().center().x;
    let _ = wire_at(&mut doc, page, x);
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert_eq!(note_label_of(&ps, k1).pos, home.pos + by);
}

/// A note set to fade where crossed is at full opacity while nothing
/// touches it and fades the moment a wire runs through it (here it is
/// moved by hand, so it cannot slip to a free place).
#[test]
fn a_note_set_to_fade_where_crossed_fades_only_while_it_is_crossed() {
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let note = |fade| SymbolNote {
        fade,
        ..right_note(k1)
    };
    doc.transact("move the note", |tx| {
        tx.update::<SymbolInstance>(k1, |s| {
            s.properties.insert(NOTE_DX.into(), Value::Float(30.0));
            s.properties.insert(NOTE_DY.into(), Value::Float(-8.0));
        })
    })
    .unwrap();
    ps.rebuild(doc.project(), &PlaceholderArt);
    let alpha = ps.style.note_fade_alpha;
    for fade in [NoteFade::WhereCrossed, NoteFade::Clear, NoteFade::Faded] {
        let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        ps.set_notes(doc.project(), [note(fade)], &PlaceholderArt);
        let free = note_label_of(&ps, k1).color.0[3];
        assert_eq!(
            free,
            if fade == NoteFade::Faded { alpha } else { 255 },
            "{fade:?} with nothing in the way"
        );
    }
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(
        doc.project(),
        [note(NoteFade::WhereCrossed)],
        &PlaceholderArt,
    );
    assert_eq!(note_label_of(&ps, k1).color.0[3], 255, "free: full");
    let x = note_label_of(&ps, k1).bounds().center().x;
    let (_, changes) = wire_at(&mut doc, page, x);
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(note_label_of(&ps, k1).color.0[3], alpha, "crossed: faded");
    // The same note that always stays clear is not touched by the wire.
    let mut clear = PageScene::new(doc.project(), page, &PlaceholderArt);
    clear.set_notes(doc.project(), [note(NoteFade::Clear)], &PlaceholderArt);
    assert_eq!(note_label_of(&clear, k1).color.0[3], 255);
}

#[test]
fn notes_are_drawn_with_the_symbol_and_survive_edits() {
    let (mut doc, page, k1, s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let note = |lines: &[&str], warning| SymbolNote {
        symbol: k1,
        lines: lines.iter().map(|l| l.to_string()).collect(),
        warning,
        anchor: NoteAnchor::TopRight,
        rows: Vec::new(),
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    };
    let labels =
        |ps: &PageScene| -> Vec<Label> { ps.scene().get(item_id(k1)).unwrap().labels.clone() };
    assert!(ps.set_notes(
        doc.project(),
        [note(&["13-14 /1.2", "23-24 /1.3"], false)],
        &PlaceholderArt
    ));
    let l = labels(&ps);
    // The tag stays first; the note follows, above the ink's top right.
    assert_eq!(l[0].text, "-K1");
    let n = l.last().unwrap();
    assert_eq!(n.text, "13-14 /1.2\n23-24 /1.3");
    assert_eq!(n.color, ps.style.note_color);
    assert_eq!(n.anchor, Anchor::BottomLeft);
    assert_eq!(n.height, ps.style.tag_height);
    let ink = ps.scene().get(item_id(k1)).unwrap().primitives[0]
        .shape
        .bounds();
    assert!(
        n.pos.x > ink.max.x && n.pos.y < ink.min.y,
        "{:?} vs {ink:?}",
        n.pos
    );
    // The same notes again change nothing.
    assert!(!ps.set_notes(
        doc.project(),
        [note(&["13-14 /1.2", "23-24 /1.3"], false)],
        &PlaceholderArt
    ));
    // Moving the symbol carries its note along.
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(k1, MPlacement::at(Point::new(150.0, 100.0)))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let moved = labels(&ps);
    assert_eq!(moved.last().unwrap().text, n.text);
    assert!((moved.last().unwrap().pos.x - n.pos.x - 50.0).abs() < 1e-3);
    // So does a full rebuild.
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert_eq!(labels(&ps).len(), moved.len());
    // A warning switches colour; an empty note is dropped.
    ps.set_notes(
        doc.project(),
        [note(&["13-14 /1.2"], true)],
        &PlaceholderArt,
    );
    assert_eq!(
        labels(&ps).last().unwrap().color,
        ps.style.note_warning_color
    );
    assert!(ps.set_notes(doc.project(), [note(&[" "], false)], &PlaceholderArt));
    assert_eq!(labels(&ps).len(), 1);
    assert_eq!(ps.scene().get(item_id(s1)).unwrap().labels.len(), 1);
}

#[test]
fn note_anchors_place_contact_images_below_and_references_under_the_tag() {
    let (doc, page, k1, s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let note = |symbol, anchor, warning| SymbolNote {
        symbol,
        lines: vec!["13-14 /1.2".into()],
        warning,
        anchor,
        rows: Vec::new(),
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    };
    ps.set_notes(
        doc.project(),
        [
            note(k1, NoteAnchor::Below, true),
            note(s1, NoteAnchor::Right, false),
        ],
        &PlaceholderArt,
    );
    let item = |id| ps.scene().get(item_id(id)).unwrap().clone();
    let ink = |it: &Item| {
        it.primitives
            .iter()
            .fold(crate::Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()))
    };
    // A coil's contact image: under the ink, left-aligned with it.
    let coil = item(k1);
    let below = coil.labels.last().unwrap();
    assert_eq!(below.anchor, Anchor::TopLeft);
    assert_eq!(below.pos.x, ink(&coil).min.x);
    assert!(below.pos.y > ink(&coil).max.y);
    // A warning keeps its colour under selection; plain notes do not.
    assert!(below.keep_color);
    // A contact's reference: one line under its tag, aligned with it.
    let contact = item(s1);
    let (tag, reference) = (&contact.labels[0], contact.labels.last().unwrap());
    assert_eq!(reference.pos.x, tag.bounds().min.x);
    assert!(reference.pos.y >= tag.bounds().max.y);
    assert!(!reference.keep_color);
}

#[test]
fn a_coil_note_with_rows_draws_the_contact_table_under_the_symbol() {
    let (doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let row = |glyph, pins: &str, loc: &str| NoteRow::new(glyph, pins, loc);
    let rows = vec![
        row(NoteGlyph::NormallyOpen, "13-14", "2.3"),
        row(NoteGlyph::NormallyClosed, "21-22", "3.5"),
    ];
    let table = |density| SymbolNote {
        symbol: k1,
        lines: vec!["! 3 NO drawn, 2 available".into()],
        warning: false,
        anchor: NoteAnchor::Below,
        rows: rows.clone(),
        density,
        fade: NoteFade::Clear,
    };
    let bare = ps.scene().get(item_id(k1)).unwrap().clone();
    ps.set_notes(doc.project(), [table(NoteDensity::Full)], &PlaceholderArt);
    let item = ps.scene().get(item_id(k1)).unwrap().clone();
    assert!(item.primitives.len() > bare.primitives.len());
    let texts: Vec<&str> = item.labels.iter().map(|l| l.text.as_str()).collect();
    for want in [
        "13",
        "14",
        "2.3",
        "21",
        "22",
        "3.5",
        "! 3 NO drawn, 2 available",
    ] {
        assert!(texts.contains(&want), "{want} in {texts:?}");
    }
    let at = |t: &str| item.labels.iter().find(|l| l.text == t).unwrap().pos;
    // Columns line up and rows read top to bottom, warning last.
    assert_eq!(at("13").x, at("21").x);
    assert_eq!(at("14").x, at("22").x);
    assert_eq!(at("2.3").x, at("3.5").x);
    assert!(at("2.3").x > at("14").x);
    assert!(at("13").x < at("14").x);
    assert_eq!(at("13").y, at("14").y);
    assert!(at("13").y < at("21").y);
    assert!(at("21").y < at("! 3 NO drawn, 2 available").y);
    // Compact packs the same rows tighter.
    let full_gap = at("21").y - at("13").y;
    ps.set_notes(
        doc.project(),
        [table(NoteDensity::Compact)],
        &PlaceholderArt,
    );
    let item = ps.scene().get(item_id(k1)).unwrap().clone();
    let y = |t: &str| item.labels.iter().find(|l| l.text == t).unwrap().pos.y;
    assert!(y("21") - y("13") < full_gap);
    // Clearing the note restores the bare symbol.
    ps.set_notes(doc.project(), [], &PlaceholderArt);
    assert_eq!(
        ps.scene().get(item_id(k1)).unwrap().primitives.len(),
        bare.primitives.len()
    );
}

/// A faded table keeps its layout and only loses opacity, so it can be
/// faded and restored without anything moving.
#[test]
fn a_faded_table_is_drawn_in_the_same_place_at_a_lower_opacity() {
    let (doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let table = |faded| SymbolNote {
        symbol: k1,
        lines: vec!["! warning".into()],
        warning: false,
        anchor: NoteAnchor::Below,
        rows: vec![NoteRow::new(NoteGlyph::NormallyOpen, "13-14", "2.3")],
        density: NoteDensity::Full,
        fade: if faded {
            NoteFade::Faded
        } else {
            NoteFade::Clear
        },
    };
    ps.set_notes(doc.project(), [table(false)], &PlaceholderArt);
    let full = ps.scene().get(item_id(k1)).unwrap().clone();
    assert!(ps.set_notes(doc.project(), [table(true)], &PlaceholderArt));
    let faded = ps.scene().get(item_id(k1)).unwrap().clone();
    assert_eq!(full.labels.len(), faded.labels.len());
    assert_eq!(full.primitives.len(), faded.primitives.len());
    let alpha = ps.style.note_fade_alpha;
    for text in ["13", "14", "2.3", "! warning"] {
        let of = |item: &crate::scene::Item| {
            item.labels
                .iter()
                .find(|l| l.text == text)
                .cloned()
                .unwrap()
        };
        let (a, b) = (of(&full), of(&faded));
        assert_eq!(a.pos, b.pos, "{text} does not move");
        assert_eq!(a.color.0[3], 255, "{text}");
        assert_eq!(b.color.0[3], alpha, "{text} faded");
    }
    // The table's own strokes fade too (the symbol itself does not).
    let table_strokes = |item: &crate::scene::Item| {
        item.primitives
            .iter()
            .filter_map(|p| p.stroke.map(|s| s.color.0[3]))
            .collect::<Vec<_>>()
    };
    let (fa, fu) = (table_strokes(&faded), table_strokes(&full));
    assert!(
        fa.iter().filter(|&&a| a == alpha).count() > fu.iter().filter(|&&a| a == alpha).count()
    );
    // Restoring brings the full opacity back.
    ps.set_notes(doc.project(), [table(false)], &PlaceholderArt);
    let back = ps.scene().get(item_id(k1)).unwrap().clone();
    assert_eq!(table_strokes(&back), table_strokes(&full));
}

/// Two rows of one strip over the same x range (supply terminals at
/// the top of a page, motor outputs at the bottom) are two runs, one
/// name each, not one run per terminal.
#[test]
fn two_rows_of_a_strip_are_two_runs() {
    let aligned: &[(f64, f64)] = &[
        (100.0, 50.0),
        (105.0, 50.0),
        (110.0, 50.0),
        (100.0, 150.0),
        (105.0, 150.0),
        (110.0, 150.0),
    ];
    let staggered: &[(f64, f64)] = &[
        (100.0, 50.0),
        (102.5, 120.0),
        (110.0, 50.0),
        (112.5, 120.0),
        (120.0, 50.0),
        (122.5, 120.0),
    ];
    for (at, expect) in [(aligned, vec![0, 3]), (staggered, vec![0, 1])] {
        let mut doc = Document::default();
        let ((page, syms), _) = doc
            .transact("strip", |tx| {
                let page = tx.add_page("1")?;
                let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
                let mut syms = Vec::new();
                for (i, &(x, y)) in at.iter().enumerate() {
                    let t = tx.add_terminal(x1, (i + 1).to_string())?;
                    syms.push(tx.place_symbol(
                        page,
                        "iec/terminal",
                        MPlacement::at(Point::new(x, y)),
                        vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                        SymbolRole::Terminal { terminals: vec![t] },
                    )?);
                }
                Ok((page, syms))
            })
            .unwrap();
        let heads = strip_heads(doc.project(), page);
        let named: Vec<usize> = (0..syms.len())
            .filter(|&i| heads.contains_key(&syms[i]))
            .collect();
        assert_eq!(named, expect, "{at:?}");
    }
}

#[test]
fn an_old_project_with_a_jumper_over_a_skipped_terminal_still_draws_its_bar() {
    // Projects saved before the bridge refusal can hold terminals 1 and 3 in one group with
    // terminal 2, which carries no jumper, between them. The bar still crosses all three.
    let mut doc = Document::default();
    let (page, _) = doc
        .transact("old strip", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            for (i, x) in [100.0, 108.0, 116.0].into_iter().enumerate() {
                let t = tx.add_terminal(x1, (i + 1).to_string())?;
                if i != 1 {
                    tx.update::<novo_core::Terminal>(t, |t| t.jumper = Some(1))?;
                }
                tx.place_symbol(
                    page,
                    BRIDGED_SYMBOL,
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
            }
            Ok(page)
        })
        .unwrap();
    assert_eq!(
        bridge_bars(doc.project(), page),
        vec![(Vec2::new(100.0, 51.4), Vec2::new(116.0, 51.4))],
        "one bar from the first to the last grouped terminal"
    );
}

#[test]
fn a_run_of_connected_terminals_gets_one_bar_first_lead_to_last() {
    let mut doc = Document::default();
    let ((page, last), _) = doc
        .transact("strip", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            // Three connected in a row, one far away in the same group,
            // one connected alone in another group.
            let at = [(100.0, 50.0, 1), (108.0, 50.0, 1), (116.0, 50.0, 1)]
                .into_iter()
                .chain([(200.0, 50.0, 1), (100.0, 150.0, 2)]);
            let mut last = None;
            for (i, (x, y, group)) in at.enumerate() {
                let t = tx.add_terminal(x1, (i + 1).to_string())?;
                tx.update::<novo_core::Terminal>(t, |t| t.jumper = Some(group))?;
                let sym = tx.place_symbol(
                    page,
                    BRIDGED_SYMBOL,
                    MPlacement::at(Point::new(x, y)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                if i == 2 {
                    last = Some((t, sym));
                }
            }
            Ok((page, last.unwrap()))
        })
        .unwrap();
    let bars = bridge_bars(doc.project(), page);
    assert_eq!(
        bars,
        vec![(Vec2::new(100.0, 51.4), Vec2::new(116.0, 51.4))],
        "one bar across the run; lone terminals draw none"
    );
    // A jumper that skips terminals on the same line is one bar across the gap.
    let (_, _) = doc
        .transact("skip", |tx| {
            let id = tx
                .project()
                .symbols()
                .find(|s| s.placement.origin == Point::new(116.0, 50.0))
                .map(|s| s.id)
                .unwrap();
            tx.move_symbol(id, MPlacement::at(Point::new(148.0, 50.0)))
        })
        .unwrap();
    assert_eq!(
        bridge_bars(doc.project(), page),
        vec![(Vec2::new(100.0, 51.4), Vec2::new(148.0, 51.4))],
        "a skip of 32 mm on one line keeps one bar"
    );
    let (_, _) = doc
        .transact("back", |tx| {
            let id = tx
                .project()
                .symbols()
                .find(|s| s.placement.origin == Point::new(148.0, 50.0))
                .map(|s| s.id)
                .unwrap();
            tx.move_symbol(id, MPlacement::at(Point::new(116.0, 50.0)))
        })
        .unwrap();
    // A one-ended terminal joins the run like any other.
    let (_, _) = doc
        .transact("end", |tx| {
            let id = tx
                .project()
                .symbols()
                .find(|s| s.placement.origin == Point::new(100.0, 50.0))
                .map(|s| s.id)
                .unwrap();
            tx.update::<novo_core::SymbolInstance>(id, |s| {
                s.symbol = key(END_BRIDGED_SYMBOL);
            })
        })
        .unwrap();
    assert_eq!(bridge_bars(doc.project(), page).len(), 1);
    // Another strip style (the disconnect terminal has no dot variant) keeps the bridge.
    let (_, _) = doc
        .transact("style", |tx| {
            let ids: Vec<_> = tx.project().symbols().map(|s| s.id).collect();
            for id in ids {
                tx.update::<novo_core::SymbolInstance>(id, |s| {
                    s.symbol = key("iec/terminals/terminal_disconnect");
                })?;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(bridge_bars(doc.project(), page).len(), 1);
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    assert!(ps.scene().contains(BARS_ITEM));
    // Taking the far terminal's neighbour into the run extends the bar.
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(last.1, MPlacement::at(Point::new(124.0, 50.0)))
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(
        bridge_bars(doc.project(), page)[0].1,
        Vec2::new(124.0, 51.4)
    );
    // Unjumpering them removes the bars.
    let (_, changes) = doc
        .transact("free", |tx| {
            let ids: Vec<_> = tx.project().terminals().map(|t| t.id).collect();
            for t in ids {
                tx.update::<novo_core::Terminal>(t, |t| t.jumper = None)?;
            }
            Ok(())
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(!ps.scene().contains(BARS_ITEM));
}

#[test]
fn strip_label_clears_the_terminal_name_on_the_left() {
    // A library terminal that puts its own name left of the pins.
    struct LeftName;
    impl SymbolArt for LeftName {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            None
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(-5.0, 0.0), Anchor::CenterRight))
        }
    }
    for rotation in [novo_core::Rotation::R0, novo_core::Rotation::R90] {
        let mut doc = Document::default();
        let ((page, sym), _) = doc
            .transact("strip", |tx| {
                let page = tx.add_page("1")?;
                let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
                let t = tx.add_terminal(x1, "1")?;
                let sym = tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement {
                        origin: Point::new(100.0, 50.0),
                        rotation,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                Ok((page, sym))
            })
            .unwrap();
        let ps = PageScene::new(doc.project(), page, &LeftName);
        let item = ps.scene().get(item_id(sym)).unwrap();
        let name = item.labels.iter().find(|l| l.text == "1").unwrap();
        let strip = item.labels.iter().find(|l| l.text == "-X1").unwrap();
        let (a, b) = (name.bounds(), strip.bounds());
        assert!(
            a.min.x >= b.max.x || b.min.x >= a.max.x || a.min.y >= b.max.y || b.min.y >= a.max.y,
            "{rotation:?}: strip label {b:?} overlaps the terminal name {a:?}"
        );
    }
}

#[test]
fn names_of_close_terminals_stand_on_two_levels() {
    struct Name;
    impl SymbolArt for Name {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            None
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(0.0, 4.0), Anchor::Center))
        }
    }
    let mut doc = Document::default();
    let ((page, syms), _) = doc
        .transact("strip", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut syms = Vec::new();
            for k in 0..4 {
                let t = tx.add_terminal(x1, format!("{}", 10 + k))?;
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement {
                        origin: Point::new(100.0 + 4.0 * f64::from(k), 50.0),
                        rotation: novo_core::Rotation::R0,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, syms))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &Name);
    let name = |i: usize, text: &str| {
        let item = ps.scene().get(item_id(syms[i])).unwrap();
        item.labels
            .iter()
            .find(|l| l.text == text)
            .unwrap()
            .bounds()
    };
    let (a, b) = (name(0, "10"), name(1, "11"));
    // Neighbours on different levels never overlap.
    assert!(a.min.y >= b.max.y || b.min.y >= a.max.y, "{a:?} {b:?}");
}

/// Terminals 8 mm apart (the usual strip) put their names above the circles on one row, each right
/// of its own wire, not alternately high and low.
#[test]
fn names_of_terminals_at_the_usual_pitch_stand_on_one_row_above() {
    struct Name;
    impl SymbolArt for Name {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            None
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(-3.0, 4.0), Anchor::CenterRight))
        }
    }
    let mut doc = Document::default();
    let ((page, syms), _) = doc
        .transact("strip", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut syms = Vec::new();
            for k in 0..3 {
                let t = tx.add_terminal(x1, format!("L{}", 1 + k))?;
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminals/terminal",
                    MPlacement {
                        origin: Point::new(100.0 + 8.0 * f64::from(k), 50.0),
                        rotation: novo_core::Rotation::R0,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, syms))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &Name);
    let name = |i: usize| {
        let item = ps.scene().get(item_id(syms[i])).unwrap();
        item.labels
            .iter()
            .find(|l| l.text.starts_with('L'))
            .unwrap()
            .bounds()
    };
    let (a, b, c) = (name(0), name(1), name(2));
    assert!((a.min.y - b.min.y).abs() < 1e-3 && (b.min.y - c.min.y).abs() < 1e-3);
    // Right of its own wire, clear of the next wire, above the circle (at y = 54).
    assert!(a.min.x > 100.0 && a.max.x < 108.0, "{a:?}");
    assert!(a.max.y < 54.0, "{a:?}");
}

#[test]
fn a_strip_name_goes_above_when_another_strip_stands_left() {
    let mut doc = Document::default();
    let ((page, head), _) = doc
        .transact("strips", |tx| {
            let page = tx.add_page("1")?;
            let mut head = None;
            for (strip, x) in [("-X1", 100.0), ("-X2", 112.0)] {
                let s = tx.add_terminal_strip(DeviceTag::parse(strip)?)?;
                let t = tx.add_terminal(s, "1")?;
                let sym = tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement {
                        origin: Point::new(x, 50.0),
                        rotation: novo_core::Rotation::R0,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                head = Some(sym);
            }
            Ok((page, head.unwrap()))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let item = ps.scene().get(item_id(head)).unwrap();
    let strip = item.labels.iter().find(|l| l.text == "-X2").unwrap();
    // Above the row, not left of it where -X1's terminal stands.
    assert!(strip.pos.y < 50.0, "{:?}", strip.pos);
}

#[test]
fn a_strip_name_above_the_row_goes_right_of_its_terminal_when_a_wire_runs_left_of_it() {
    let mut doc = Document::default();
    let ((page, near, head), _) = doc
        .transact("strips", |tx| {
            let page = tx.add_page("1")?;
            let mut ids = Vec::new();
            for (tag, x) in [("-X1", 104.0), ("+CAB-X2", 112.0)] {
                let s = tx.add_terminal_strip(DeviceTag::parse(tag)?)?;
                let t = tx.add_terminal(s, "1")?;
                ids.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, ids[0], ids[1]))
        })
        .unwrap();
    let place = |ps: &PageScene| {
        let item = ps.scene().get(item_id(head)).unwrap();
        let label = item.labels.iter().find(|l| l.text == "+CAB-X2").unwrap();
        label.bounds()
    };
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    assert!(place(&ps).max.x < 112.0);
    // A wire up from the neighbour, in the open drawing just as in one built afresh.
    let (wire, changes) = doc
        .transact("wire", |tx| {
            let up = tx.add_junction(page, Point::new(104.0, 20.0))?;
            tx.connect(Endpoint::pin(near, 0), Endpoint::from(up))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(place(&ps).min.x > 112.0, "{:?}", place(&ps));
    let fresh = PageScene::new(doc.project(), page, &PlaceholderArt);
    assert_eq!(place(&ps), place(&fresh));
    let (_, changes) = doc.transact("away", |tx| tx.remove(wire)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(place(&ps).max.x < 112.0);
}

/// A terminal with its name on top, as far right of its middle as the name says.
struct NameOnTop;
impl SymbolArt for NameOnTop {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        None
    }
    fn tag_anchor(&self, s: &SymbolInstance) -> Option<(Vec2, Anchor)> {
        let far = s.symbol.0 == "test/name_far";
        Some((
            Vec2::new(if far { 5.0 } else { -20.0 }, -4.0),
            Anchor::Center,
        ))
    }
}

#[test]
fn a_strip_name_above_the_row_clears_a_terminal_name_hanging_over_it() {
    let mut doc = Document::default();
    let ((page, left, head), _) = doc
        .transact("strips", |tx| {
            let page = tx.add_page("1")?;
            let mut ids = Vec::new();
            for (tag, x) in [("-X1", 100.0), ("-X2", 112.0)] {
                let s = tx.add_terminal_strip(DeviceTag::parse(tag)?)?;
                let t = tx.add_terminal(s, "1")?;
                ids.push(tx.place_symbol(
                    page,
                    "test/name_near",
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, ids[0], ids[1]))
        })
        .unwrap();
    let strip = |ps: &PageScene| {
        let item = ps.scene().get(item_id(head)).unwrap();
        item.labels.iter().find(|l| l.text == "-X2").unwrap().pos.y
    };
    let mut ps = PageScene::new(doc.project(), page, &NameOnTop);
    let free = strip(&ps);
    // The neighbour's name moves over the strip name: that one goes closer to its row, in the
    // open drawing just as in one built afresh.
    let (_, changes) = doc
        .transact("other symbol", |tx| {
            tx.update::<SymbolInstance>(left, |s| s.symbol.0 = "test/name_far".into())
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &NameOnTop);
    assert!(strip(&ps) > free, "{} against {free}", strip(&ps));
    let fresh = PageScene::new(doc.project(), page, &NameOnTop);
    assert_eq!(strip(&ps), strip(&fresh));
}

#[test]
fn a_tag_with_only_tight_places_left_takes_one_instead_of_a_line() {
    // Lines so close together that a tag fits between two of them, but not with the usual air.
    let height = Label::new(Vec2::ZERO, "-K1", ModelStyle::default().tag_height)
        .bounds()
        .size()
        .y;
    let step = f64::from(height) + 0.79;
    let mut doc = Document::default();
    let ((page, coil), _) = doc
        .transact("coil", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("-K1")?, "Coil")?;
            let coil = tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            for k in -10..=10 {
                let y = 100.0 + step * f64::from(k);
                let a = tx.add_junction(page, Point::new(40.0, y))?;
                let b = tx.add_junction(page, Point::new(160.0, y))?;
                tx.connect(Endpoint::from(a), Endpoint::from(b))?;
            }
            Ok((page, coil))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &RightTag);
    let b = ps.scene().get(item_id(coil)).unwrap().labels[0].bounds();
    for k in -10..=10 {
        let y = 100.0 + step as f32 * k as f32;
        assert!(
            b.max.y <= y || b.min.y >= y,
            "{b:?} lies on the line at {y}"
        );
    }
}

#[test]
fn a_device_moved_beside_terminals_redraws_their_names() {
    let mut doc = Document::default();
    let ((page, syms, dev), _) = doc
        .transact("row", |tx| {
            let page = tx.add_page("1")?;
            let s = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut syms = Vec::new();
            for k in 0..3 {
                let t = tx.add_terminal(s, format!("{k}"))?;
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement {
                        origin: Point::new(100.0 + 4.0 * f64::from(k), 50.0),
                        rotation: novo_core::Rotation::R0,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            let d = tx.add_device(DeviceTag::parse("-K1")?, "Coil")?;
            let dev = tx.place_symbol(
                page,
                "iec/coil",
                MPlacement {
                    origin: Point::new(100.0, 80.0),
                    rotation: novo_core::Rotation::R0,
                    mirrored: false,
                },
                vec![Pin::new("A1", 0.0, -2.5), Pin::new("A2", 0.0, 2.5)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            Ok((page, syms, dev))
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(
                dev,
                MPlacement {
                    origin: Point::new(102.0, 50.0),
                    rotation: novo_core::Rotation::R0,
                    mirrored: false,
                },
            )
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    // The refresh ran: the page agrees with a scene built afresh.
    let fresh = PageScene::new(doc.project(), page, &PlaceholderArt);
    let y_of = |ps: &PageScene, i: usize| ps.scene().get(item_id(syms[i])).unwrap().labels[0].pos.y;
    for i in 0..3 {
        assert_eq!(y_of(&ps, i), y_of(&fresh, i));
    }
}

#[test]
fn a_rotated_strip_name_drops_between_terminals_when_another_strip_is_above() {
    let mut doc = Document::default();
    let ((page, head), _) = doc
        .transact("columns", |tx| {
            let page = tx.add_page("1")?;
            let mut head = None;
            for (strip, y) in [("-X1", 60.0), ("-X2", 72.0)] {
                let s = tx.add_terminal_strip(DeviceTag::parse(strip)?)?;
                let t = tx.add_terminal(s, "1")?;
                head = Some(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement {
                        origin: Point::new(100.0, y),
                        rotation: novo_core::Rotation::R90,
                        mirrored: false,
                    },
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, head.unwrap()))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let item = ps.scene().get(item_id(head)).unwrap();
    let strip = item.labels.iter().find(|l| l.text == "-X2").unwrap();
    // Below the head's own row (y grows down), not on it.
    assert!(strip.pos.y > 72.0, "{:?}", strip.pos);
}

/// Two coils 10 mm apart whose library tag stands right of the symbol,
/// on top of the next coil.
fn coils_with_right_tags(doc: &mut Document, second_x: f64) -> (PageId, SymbolId, SymbolId) {
    let ((page, a, b), _) = doc
        .transact("coils", |tx| {
            let page = tx.add_page("1")?;
            let mut ids = Vec::new();
            for (tag, x) in [("-K1", 100.0), ("-K2", second_x)] {
                let d = tx.add_device(DeviceTag::parse(tag)?, "Coil")?;
                ids.push(tx.place_symbol(
                    page,
                    "iec/coil",
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                    SymbolRole::Device {
                        device: d,
                        main: true,
                    },
                )?);
            }
            Ok((page, ids[0], ids[1]))
        })
        .unwrap();
    (page, a, b)
}

struct RightTag;
impl SymbolArt for RightTag {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        Some(vec![Primitive::stroked(
            Shape::rect(Vec2::new(-3.0, -5.0), Vec2::new(3.0, 5.0)),
            Stroke::world(0.25, crate::Color::rgb(255, 255, 255)),
        )])
    }
    fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
        Some((Vec2::new(4.0, 0.0), Anchor::CenterLeft))
    }
}

#[test]
fn a_device_tag_moves_off_the_next_symbol_and_back() {
    let mut doc = Document::default();
    let (page, a, _) = coils_with_right_tags(&mut doc, 108.0);
    let ps = PageScene::new(doc.project(), page, &RightTag);
    let tag = &ps.scene().get(item_id(a)).unwrap().labels[0];
    // The library place (right of the coil, x 104) is on the next coil
    // at 105..111: the tag moved to a free place instead.
    let b = tag.bounds();
    assert!(
        b.max.x < 105.0 || b.min.x > 111.0 || b.min.y > 55.0 || b.max.y < 45.0,
        "{b:?}"
    );
    // Far apart again: the library place is free and the tag is there.
    let mut doc = Document::default();
    let (page, a, _) = coils_with_right_tags(&mut doc, 140.0);
    let ps = PageScene::new(doc.project(), page, &RightTag);
    let tag = &ps.scene().get(item_id(a)).unwrap().labels[0];
    assert_eq!(tag.pos, Vec2::new(104.0, 50.0));
}

#[test]
fn device_tags_after_an_edit_equal_a_fresh_build() {
    let mut doc = Document::default();
    let (page, a, b) = coils_with_right_tags(&mut doc, 140.0);
    let mut ps = PageScene::new(doc.project(), page, &RightTag);
    // The second coil moves next to the first, then back.
    for x in [108.0, 140.0, 108.0] {
        let (_, changes) = doc
            .transact("move", |tx| {
                tx.move_symbol(b, MPlacement::at(Point::new(x, 50.0)))
            })
            .unwrap();
        ps.apply(doc.project(), &changes, &RightTag);
        let fresh = PageScene::new(doc.project(), page, &RightTag);
        for s in [a, b] {
            let (l1, l2) = (
                &ps.scene().get(item_id(s)).unwrap().labels[0],
                &fresh.scene().get(item_id(s)).unwrap().labels[0],
            );
            assert_eq!((l1.pos, l1.anchor), (l2.pos, l2.anchor), "x {x}");
        }
    }
}

#[test]
fn a_potential_feed_name_moves_off_the_next_feed() {
    let mut doc = Document::default();
    let ((page, first, second), _) = doc
        .transact("feeds", |tx| {
            let page = tx.add_page("1")?;
            let pot = tx.add_potential("L1", novo_core::PotentialKind::default())?;
            let mut ids = Vec::new();
            for x in [100.0, 108.0] {
                ids.push(tx.place_symbol(
                    page,
                    "iec/feed",
                    MPlacement::at(Point::new(x, 40.0)),
                    vec![Pin::new("1", 0.0, 5.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok((page, ids[0], ids[1]))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &RightTag);
    let name = ps.scene().get(item_id(first)).unwrap().labels[0].bounds();
    let body = ps.scene().get(item_id(second)).unwrap().primitives[0]
        .shape
        .bounds();
    assert!(!name.intersects(&body), "{name:?} on {body:?}");
}

#[test]
fn a_tag_never_grows_back_over_its_symbol_when_mirrored_or_turned() {
    // A coil-like body with its library tag to the right of it.
    struct Body;
    impl SymbolArt for Body {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            Some(vec![Primitive::stroked(
                Shape::rect(Vec2::new(-2.0, -3.0), Vec2::new(2.0, 3.0)),
                Stroke::world(0.25, crate::Color::rgb(255, 255, 255)),
            )])
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(5.0, 0.0), Anchor::CenterLeft))
        }
    }
    for rotation in [
        novo_core::Rotation::R0,
        novo_core::Rotation::R90,
        novo_core::Rotation::R180,
        novo_core::Rotation::R270,
    ] {
        for mirrored in [false, true] {
            let mut doc = Document::default();
            let ((page, _), _) = doc
                .transact("coil", |tx| {
                    let page = tx.add_page("1")?;
                    let device = tx.add_device(DeviceTag::parse("-K1")?, "Coil")?;
                    let sym = tx.place_symbol(
                        page,
                        "iec/coil",
                        MPlacement {
                            origin: Point::new(100.0, 50.0),
                            rotation,
                            mirrored,
                        },
                        vec![Pin::new("A1", 0.0, -3.0), Pin::new("A2", 0.0, 3.0)],
                        SymbolRole::Device { device, main: true },
                    )?;
                    Ok((page, sym))
                })
                .unwrap();
            let ps = PageScene::new(doc.project(), page, &Body);
            let audit = crate::text_audit::audit(ps.scene());
            assert!(
                audit.text_on_ink.is_empty(),
                "{rotation:?} mirrored {mirrored}: {:?}",
                audit.describe()
            );
        }
    }
}

#[test]
fn each_run_of_terminals_names_its_strip_once() {
    let mut doc = Document::default();
    let ((page, syms), _) = doc
        .transact("strip", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut syms = Vec::new();
            // Two runs: 1..3 at x 100..110, then 4 at x 200.
            for (i, x) in [100.0, 105.0, 110.0, 200.0].into_iter().enumerate() {
                let t = tx.add_terminal(x1, (i + 1).to_string())?;
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, syms))
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let named = |ps: &PageScene| -> Vec<usize> {
        (0..syms.len())
            .filter(|&i| {
                ps.scene()
                    .get(item_id(syms[i]))
                    .unwrap()
                    .labels
                    .iter()
                    .any(|l| l.text == "-X1")
            })
            .collect()
    };
    assert_eq!(named(&ps), vec![0, 3]);
    // The name sits left of the terminal, its own name stays first.
    let first = ps.scene().get(item_id(syms[0])).unwrap();
    assert_eq!(first.labels[0].text, "1");
    let strip = first.labels.iter().find(|l| l.text == "-X1").unwrap();
    assert_eq!(strip.anchor, Anchor::CenterRight);
    assert!(strip.pos.x < 100.0);
    // Moving the first terminal away hands the name to the next one.
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(syms[0], MPlacement::at(Point::new(300.0, 50.0)))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(named(&ps), vec![0, 1, 3]);
    // Renaming the strip renames its runs.
    let x1 = doc
        .project()
        .terminal(match &doc.project().symbol(syms[1]).unwrap().role {
            SymbolRole::Terminal { terminals } => terminals[0],
            _ => unreachable!(),
        })
        .unwrap()
        .strip;
    let (_, changes) = doc
        .transact("retag", |tx| {
            tx.update::<novo_core::Device>(x1, |d| d.tag = DeviceTag::parse("-X2").unwrap())
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let texts: Vec<String> = ps
        .scene()
        .get(item_id(syms[1]))
        .unwrap()
        .labels
        .iter()
        .map(|l| l.text.clone())
        .collect();
    assert!(texts.contains(&"-X2".to_string()), "{texts:?}");
}

#[test]
fn moving_a_symbol_updates_its_wires() {
    let (mut doc, page, k1, _s1, w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(
                k1,
                MPlacement {
                    origin: Point::new(140.0, 100.0),
                    rotation: Rotation::R90,
                    mirrored: false,
                },
            )
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    let wire = ps.scene().get(item_id(w)).unwrap();
    let Shape::Polyline { points, .. } = &wire.primitives[0].shape else {
        panic!()
    };
    // A1 at (0, -5) rotated a quarter turn counter-clockwise is (-5, 0).
    assert_eq!(points.last().copied(), Some(Vec2::new(135.0, 100.0)));
    let coil = ps.scene().get(item_id(k1)).unwrap();
    assert!(
        coil.snap_points
            .iter()
            .any(|s| s.pos.distance(Vec2::new(135.0, 100.0)) < 1e-4)
    );
}

#[test]
fn retagging_and_removal() {
    let (mut doc, page, k1, s1, w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let device = doc.project().symbol(k1).unwrap().device().unwrap();
    let (_, changes) = doc
        .transact("retag", |tx| tx.set_tag(device, DeviceTag::parse("-K7")?))
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(ps.scene().get(item_id(k1)).unwrap().labels[0].text, "-K7");

    let (_, changes) = doc.transact("delete", |tx| tx.remove(s1)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(!ps.scene().contains(item_id(s1)));
    // Deleting a symbol deletes its wires in the model; both leave the canvas.
    assert!(doc.project().wire(w).is_none());
    assert!(!ps.scene().contains(item_id(w)));
    assert_eq!(ps.scene().len(), 2);
}

#[test]
fn renaming_a_potential_relabels_its_feeds() {
    let (mut doc, page, ..) = doc();
    let ((pot, feed), _) = doc
        .transact("feed", |tx| {
            let pot = tx.add_potential("L+", novo_core::PotentialKind::default())?;
            let feed = tx.place_symbol(
                page,
                "iec/feed",
                MPlacement::at(Point::new(40.0, 40.0)),
                vec![Pin::new("1", 0.0, 5.0)],
                SymbolRole::PotentialFeed { potential: pot },
            )?;
            Ok((pot, feed))
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    assert_eq!(ps.scene().get(item_id(feed)).unwrap().labels[0].text, "L+");
    let (_, changes) = doc
        .transact("rename", |tx| {
            tx.update::<novo_core::Potential>(pot, |p| p.name = "24V".into())
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(ps.scene().get(item_id(feed)).unwrap().labels[0].text, "24V");
}

#[test]
fn terminals_show_their_name_and_never_steal_a_neighbours_click() {
    let (mut doc, page, ..) = doc();
    let ((t1, s1, s2), _) = doc
        .transact("strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("=A1+CAB-X1")?)?;
            let mut syms = Vec::new();
            let mut first = None;
            for (i, name) in ["1", "2"].into_iter().enumerate() {
                let t = tx.add_terminal(strip, name)?;
                first.get_or_insert(t);
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    // 8 mm apart, as on the Gate 1 strip.
                    MPlacement::at(Point::new(40.0 + 8.0 * i as f64, 140.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((first.unwrap(), syms[0], syms[1]))
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    assert_eq!(ps.scene().get(item_id(s1)).unwrap().labels[0].text, "1");
    // Just inside -X1:2's outline, where -X1:1's tag box runs over it:
    // the body wins over the neighbour's text.
    let p = Vec2::new(48.0, 138.5);
    let tag = &ps.scene().get(item_id(s1)).unwrap().labels[0];
    assert!(
        tag.distance(p) < 0.5,
        "the repro needs the tag over the body"
    );
    let hit = ps.scene().pick(p, 1.0, 1.0).unwrap();
    assert_eq!(hit.id, item_id(s2));
    assert_eq!(hit.label, None);
    // Renaming the terminal relabels its symbol.
    let (_, changes) = doc
        .transact("rename", |tx| {
            tx.update::<novo_core::Terminal>(t1, |t| t.name = "PE".into())
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(ps.scene().get(item_id(s1)).unwrap().labels[0].text, "PE");
}

#[test]
fn tag_stays_right_of_mirrored_symbols() {
    let (mut doc, page, k1, ..) = doc();
    let (_, _) = doc
        .transact("mirror", |tx| {
            tx.move_symbol(
                k1,
                MPlacement {
                    origin: Point::new(100.0, 100.0),
                    rotation: Rotation::R0,
                    mirrored: true,
                },
            )
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let label = &ps.scene().get(item_id(k1)).unwrap().labels[0];
    assert_eq!(label.anchor, Anchor::CenterLeft);
    assert!(label.pos.x > 100.0, "{label:?}");
}

#[test]
fn junction_glyphs_point_where_they_say() {
    let style = ModelStyle::default();
    let ends = |g| -> Vec<Vec2> {
        junction_glyph(g, Vec2::ZERO, &style)
            .into_iter()
            .filter_map(|p| match p.shape {
                Shape::Line { b, .. } => Some(b / JUNCTION_STUB),
                _ => None,
            })
            .collect()
    };
    // A T with its stem down: stem down, through line left and right.
    let tee = ends(JunctionGlyph::Tee { stem: 0 });
    assert_eq!(tee.len(), 3);
    for d in [Vec2::Y, Vec2::X, -Vec2::X] {
        assert!(tee.iter().any(|e| e.distance(d) < 1e-6), "{tee:?}");
    }
    // One quarter turn clockwise: the stem points left.
    let turned = ends(JunctionGlyph::Tee { stem: 1 });
    assert!(turned.iter().any(|e| e.distance(-Vec2::X) < 1e-6));
    assert!(!turned.iter().any(|e| e.distance(Vec2::X) < 1e-6));
    // The default corner joins right and down.
    let corner = ends(JunctionGlyph::Corner { quarter_turns: 0 });
    assert_eq!(corner.len(), 2);
    assert!(corner.iter().any(|e| e.distance(Vec2::X) < 1e-6));
    assert!(corner.iter().any(|e| e.distance(Vec2::Y) < 1e-6));
}

#[test]
fn wire_end_glyph_flag_clears_the_wire() {
    let style = ModelStyle::default();
    let prims = wire_end_glyph(Vec2::ZERO, Vec2::X, &style);
    assert_eq!(prims.len(), 2, "pole and pennant");
    // The flag stands to the side of the line the wire ran along (the
    // x axis) and starts past the ring, never on the wire.
    let flag = prims[0].shape.bounds();
    assert!(flag.min.x >= style.wire_end_radius - 1e-4);
    assert!(flag.max.y.abs() > style.wire_end_radius || flag.min.y.abs() > style.wire_end_radius);
    // A zero direction still draws something sensible.
    assert_eq!(wire_end_glyph(Vec2::ZERO, Vec2::ZERO, &style).len(), 2);
}

#[test]
fn junction_dots_use_the_accent() {
    let style = ModelStyle::default();
    assert_ne!(style.joint_color, style.wire.color);
    let dot = &junction_glyph(JunctionGlyph::Dot, Vec2::ZERO, &style)[0];
    assert_eq!(dot.fill, Some(style.joint_color));
    // A wire landing on a pin is the wire colour, not the copper.
    assert_eq!(style.pin_joint_color, style.wire.color);
    assert_ne!(style.pin_joint_color, style.joint_color);
}

#[test]
fn junction_glyph_follows_topology() {
    use JunctionGlyph::*;
    let (x, y) = (Vec2::X, Vec2::Y);
    assert_eq!(
        JunctionGlyph::from_directions([x, -x, y * 3.0]),
        Tee { stem: 0 }
    );
    assert_eq!(JunctionGlyph::from_directions([-y, y, x]), Tee { stem: 3 });
    assert_eq!(
        JunctionGlyph::from_directions([x, y]),
        Corner { quarter_turns: 0 }
    );
    assert_eq!(
        JunctionGlyph::from_directions([-x, -y]),
        Corner { quarter_turns: 2 }
    );
    // Fewer than three conductors: no dot (DESIGN.md §2).
    assert_eq!(JunctionGlyph::from_directions([x, -x]), Plain);
    assert_eq!(JunctionGlyph::from_directions([x]), Plain);
    assert_eq!(JunctionGlyph::from_directions([]), Plain);
    assert!(junction_glyph(Plain, Vec2::ZERO, &ModelStyle::default()).is_empty());
    assert_eq!(JunctionGlyph::from_directions([x, -x, y, -y]), Dot);
    // Out-of-range quarter turns wrap instead of overflowing.
    assert_eq!(
        junction_glyph(Tee { stem: 255 }, Vec2::ZERO, &ModelStyle::default()).len(),
        4
    );

    // Wires are counted, not sides: three or more wires always get a
    // dot, even when they leave on only two sides.
    let dotted = |g: JunctionGlyph| {
        junction_glyph(g, Vec2::ZERO, &ModelStyle::default())
            .iter()
            .any(|p| matches!(p.shape, Shape::Circle { .. }))
    };
    assert_eq!(JunctionGlyph::from_directions([x, y, y]), Dot);
    assert_eq!(JunctionGlyph::from_directions([x, x, y, y]), Dot);
    assert_eq!(JunctionGlyph::from_directions([x, y, Vec2::ZERO]), Dot);
    assert_eq!(
        JunctionGlyph::from_directions([x, -x, y, y]),
        Tee { stem: 0 }
    );
    for dirs in [
        vec![x, y, y],
        vec![x, x, y, y],
        vec![x, -x, y],
        vec![x, -x, y, y],
        vec![x, -x, y, -y],
    ] {
        assert!(
            dotted(JunctionGlyph::from_directions(dirs.clone())),
            "{dirs:?}"
        );
    }
    assert!(!dotted(JunctionGlyph::from_directions([x, y])));

    // The demo's self-hold branch: both junctions are Ts, and removing
    // the branch wire leaves a straight run, drawn with no dot.
    let (mut doc, page) = demo_document().unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let lines = |ps: &PageScene, j: JunctionId| {
        ps.scene()
            .get(item_id(j))
            .unwrap()
            .primitives
            .iter()
            .filter(|p| matches!(p.shape, Shape::Line { .. }))
            .count()
    };
    let junctions = doc.project().page_contents(page).junctions;
    assert_eq!(junctions.len(), 2);
    for &j in &junctions {
        assert_eq!(lines(&ps, j), 3, "a T has three stubs");
    }
    let j = junctions[0];
    let pos = doc.project().junction(j).unwrap().position;
    let branch = doc
        .project()
        .wires_at(Endpoint::junction(j))
        .find(|&w| {
            let wire = doc.project().wire(w).unwrap();
            let other = if wire.from == Endpoint::junction(j) {
                wire.to
            } else {
                wire.from
            };
            let first = wire
                .route
                .first()
                .copied()
                .or_else(|| doc.project().endpoint_position(other))
                .unwrap();
            (first.y - pos.y).abs() < 1e-6
        })
        .expect("a horizontal branch");
    let (_, changes) = doc.transact("cut", |tx| tx.remove(branch)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(
        ps.scene().get(item_id(j)).unwrap().primitives.is_empty(),
        "a straight run has no dot"
    );
}

#[test]
fn three_wires_on_two_sides_keep_their_dot() {
    let mut doc = Document::default();
    let ((page, j), _) = doc
        .transact("node", |tx| {
            let page = tx.add_page("1")?;
            let j = tx.add_junction(page, Point::new(50.0, 50.0))?;
            // One wire leaves right, two leave down.
            let a = tx.place_symbol(
                page,
                "iec/x",
                MPlacement::at(Point::new(60.0, 50.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            let b = tx.place_symbol(
                page,
                "iec/x",
                MPlacement::at(Point::new(50.0, 60.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                SymbolRole::Unassigned,
            )?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(a, 0))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(b, 0))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(b, 1))?;
            Ok((page, j))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let node = ps.scene().get(item_id(j)).unwrap();
    assert!(
        node.primitives
            .iter()
            .any(|p| matches!(p.shape, Shape::Circle { .. })),
        "a three-wire node must show its dot"
    );
    // At 57 % zoom the dot in mm is under a pixel: a solid dot of a fixed screen size
    // keeps the node readable, and it is bigger than the connected end's.
    let dot = node
        .handles
        .iter()
        .find(|h| h.round && !h.ring)
        .expect("a screen-size junction dot");
    assert_eq!(dot.half, ps.style.junction_min_px);
    assert!(ps.style.junction_min_px > ps.style.pin_joint_min_px);
}

#[test]
fn a_wire_landing_on_a_pin_shows_a_small_screen_size_dot() {
    let mut doc = Document::default();
    let ((page, w), _) = doc
        .transact("end", |tx| {
            let page = tx.add_page("1")?;
            let a = tx.place_symbol(
                page,
                "iec/x",
                MPlacement::at(Point::new(60.0, 50.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            let w = tx.connect(
                Endpoint::pin(a, 0),
                Endpoint::Free {
                    at: Point::new(90.0, 50.0),
                },
            )?;
            Ok((page, w))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let handles = &ps.scene().get(item_id(w)).unwrap().handles;
    // One round dot on the connected end, one ring on the open end: told apart by shape.
    let dots = handles.iter().filter(|h| h.round && !h.ring).count();
    let rings = handles.iter().filter(|h| h.ring).count();
    assert_eq!((dots, rings), (1, 1));
    let dot = handles.iter().find(|h| h.round && !h.ring).unwrap();
    assert_eq!(dot.half, ps.style.pin_joint_min_px);
    assert!(ps.style.wire_end_cap_px > ps.style.junction_min_px);
}

#[test]
fn text_records_are_drawn_and_follow_their_hosts() {
    use novo_core::{TextPlacement, Wire};
    let (mut doc, page, k1, _s1, w) = doc();
    let at = |x: f64, y: f64| TextPlacement {
        offset: Point::new(x, y),
        ..Default::default()
    };
    let ((note, tag, pot_text), _) = doc
        .transact("texts", |tx| {
            let note = tx.add_text(
                page,
                TextContent::Literal {
                    text: "Note".into(),
                },
                at(30.0, 40.0),
                None,
            )?;
            let tag = tx.add_text(
                page,
                TextContent::DeviceTag,
                TextPlacement {
                    offset: Point::new(-8.0, 0.0),
                    rotation: Rotation::R90,
                    anchor: TextAnchor::MiddleRight,
                },
                Some(k1.into()),
            )?;
            let pot_text =
                tx.add_text(page, TextContent::Potential, at(2.0, 0.0), Some(w.into()))?;
            Ok((note, tag, pot_text))
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let label = |ps: &PageScene, t: TextId| ps.scene().get(item_id(t)).map(|i| i.labels[0].clone());
    let note_label = label(&ps, note).unwrap();
    assert_eq!(note_label.text, "Note");
    assert_eq!(note_label.pos, Vec2::new(30.0, 40.0));
    let tag_label = label(&ps, tag).unwrap();
    assert_eq!(tag_label.text, "-K1");
    assert_eq!(tag_label.pos, Vec2::new(92.0, 100.0));
    assert_eq!(tag_label.anchor, Anchor::CenterRight);
    assert_eq!(tag_label.rotation, -FRAC_PI_2);
    // The tag text replaces the symbol's own tag: never drawn twice.
    let coil = ps.scene().get(item_id(k1)).unwrap();
    assert!(
        coil.labels.iter().all(|l| l.text != "-K1"),
        "{:?}",
        coil.labels
    );
    // The wire defines no potential yet, so its label shows nothing.
    assert!(label(&ps, pot_text).is_none());
    // Picking a text gives back the text record.
    let hit = ps.scene().pick(Vec2::new(31.0, 39.0), 0.5, 2.0).unwrap();
    assert_eq!(ps.model_id(hit.id), Some(AnyId::Text(note)));

    // Moving the text, retagging the device and moving the symbol all
    // redraw the tag text.
    let device = doc.project().symbol(k1).unwrap().device().unwrap();
    let (_, changes) = doc
        .transact("edit", |tx| {
            tx.move_text(note, at(35.0, 45.0))?;
            tx.set_tag(device, DeviceTag::parse("-K9")?)?;
            tx.move_symbol(k1, MPlacement::at(Point::new(120.0, 100.0)))
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(label(&ps, note).unwrap().pos, Vec2::new(35.0, 45.0));
    let tag_label = label(&ps, tag).unwrap();
    assert_eq!(tag_label.text, "-K9");
    assert_eq!(tag_label.pos, Vec2::new(112.0, 100.0));

    // Assigning and renaming the wire's potential relabels it.
    let (pot, changes) = doc
        .transact("potential", |tx| {
            let pot = tx.add_potential("L1", novo_core::PotentialKind::Line)?;
            tx.set_wire_potential(w, Some(pot))?;
            Ok(pot)
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(label(&ps, pot_text).unwrap().text, "L1");
    let (_, changes) = doc
        .transact("rename", |tx| {
            tx.update::<novo_core::Potential>(pot, |p| p.name = "L2".into())
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(label(&ps, pot_text).unwrap().text, "L2");
    let (_, changes) = doc
        .transact("clear", |tx| tx.update::<Wire>(w, |w| w.potential = None))
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(label(&ps, pot_text).is_none());

    // Removing the tag text brings the symbol's own tag back.
    let (_, changes) = doc.transact("untag", |tx| tx.remove(tag)).unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(!ps.scene().contains(item_id(tag)));
    assert_eq!(ps.scene().get(item_id(k1)).unwrap().labels[0].text, "-K9");

    // Adding one back hides it again; deleting the symbol deletes both.
    let (tag, changes) = doc
        .transact("retag", |tx| {
            tx.add_text(page, TextContent::DeviceTag, at(5.0, 0.0), Some(k1.into()))
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(
        ps.scene()
            .get(item_id(k1))
            .unwrap()
            .labels
            .iter()
            .all(|l| l.text != "-K9")
    );
    let (_, changes) = doc.transact("delete", |tx| tx.remove(k1)).unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(!ps.scene().contains(item_id(tag)));
    assert!(!ps.scene().contains(item_id(k1)));
    assert!(!ps.scene().contains(item_id(pot_text)));
    assert!(ps.scene().contains(item_id(note)));
    assert!(ps.model_id(item_id(tag)).is_none());

    // Undo restores the texts with their hosts.
    let changes = doc.undo().unwrap().unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert_eq!(label(&ps, tag).unwrap().text, "-K9");
}

#[test]
fn artwork_text_and_tag_anchor() {
    struct Motor;
    impl SymbolArt for Motor {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            Some(vec![Primitive::stroked(
                Shape::circle(Vec2::ZERO, 5.0),
                Stroke::default(),
            )])
        }
        fn labels(&self, _: &SymbolInstance) -> Vec<Label> {
            vec![Label::new(Vec2::new(0.0, 1.0), "M", 3.5).anchored(Anchor::Center)]
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(-7.0, 0.0), Anchor::CenterRight))
        }
    }
    let (doc, page, k1, ..) = doc();
    let ps = PageScene::new(doc.project(), page, &Motor);
    let item = ps.scene().get(item_id(k1)).unwrap();
    // The tag first, at the art's anchor; then the artwork text, placed.
    assert_eq!(item.labels[0].text, "-K1");
    assert_eq!(item.labels[0].pos, Vec2::new(93.0, 100.0));
    assert_eq!(item.labels[0].anchor, Anchor::CenterRight);
    assert_eq!(item.labels[1].text, "M");
    assert_eq!(item.labels[1].pos, Vec2::new(100.0, 101.0));
    assert_eq!(item.labels[1].color, ps.style.symbol.color);
    // Text is pickable on its own.
    let hit = ps.scene().pick(Vec2::new(100.0, 101.0), 0.5, 2.0).unwrap();
    assert_eq!(hit.label, Some(1));
}

#[test]
fn an_open_wire_end_shows_a_ring_and_a_flag() {
    let mut doc = Document::default();
    let ((page, closed, open), _) = doc
        .transact("wires", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut pins = Vec::new();
            for x in [100.0, 140.0] {
                let t = tx.add_terminal(x1, "1")?;
                pins.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    MPlacement::at(Point::new(x, 50.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            let closed = tx.connect(Endpoint::pin(pins[0], 1), Endpoint::pin(pins[1], 0))?;
            let open = tx.connect(
                Endpoint::pin(pins[0], 0),
                Endpoint::Free {
                    at: Point::new(100.0, 20.0),
                },
            )?;
            Ok((page, closed, open))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let count = |w| ps.scene().get(item_id(w)).unwrap().primitives.len();
    // The open wire has the closed wire's line and dot plus pole and
    // pennant; the ring is a screen-size handle on the open end.
    assert_eq!(count(open), 1 + 1 + 2);
    assert_eq!(count(closed), 1 + 2);
    let rings: Vec<_> = ps
        .scene()
        .get(item_id(open))
        .unwrap()
        .handles
        .iter()
        .filter(|h| h.ring)
        .copied()
        .collect();
    assert_eq!(rings.len(), 1);
    assert!((rings[0].at - Vec2::new(100.0, 20.0)).length() < 1e-3);
    assert_eq!(rings[0].half, ps.style.wire_end_cap_px);
    assert!(
        ps.scene()
            .get(item_id(closed))
            .unwrap()
            .handles
            .iter()
            .all(|h| !h.ring)
    );
}

#[test]
fn double_click_tells_text_component_and_wire_apart() {
    let mut doc = Document::default();
    let ((page, sym, wire), _) = doc
        .transact("dc", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let sym = tx.place_symbol(
                page,
                "iec/terminal",
                MPlacement::at(Point::new(100.0, 50.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let wire = tx.connect(
                Endpoint::pin(sym, 0),
                Endpoint::Free {
                    at: Point::new(100.0, 20.0),
                },
            )?;
            Ok((page, sym, wire))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let hit = |id: ItemId, label| Hit {
        id,
        distance: 0.0,
        label,
    };
    let t = |h| ps.double_click_target(Some(&h));
    assert_eq!(
        t(hit(item_id(sym), None)),
        DoubleClickTarget::Component(sym)
    );
    assert_eq!(t(hit(item_id(wire), None)), DoubleClickTarget::Wire(wire));
    assert_eq!(
        t(hit(item_id(sym), Some(0))),
        DoubleClickTarget::Text(AnyId::Symbol(sym))
    );
    assert_eq!(ps.double_click_target(None), DoubleClickTarget::Empty);
}

#[test]
fn label_hits_name_the_owner_and_the_kind_of_text() {
    let mut doc = Document::default();
    let ((page, x1, sym, wire, free), _) = doc
        .transact("labels", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let sym = tx.place_symbol(
                page,
                "iec/terminal",
                MPlacement::at(Point::new(100.0, 50.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let wire = tx.connect(
                Endpoint::pin(sym, 0),
                Endpoint::Free {
                    at: Point::new(100.0, 20.0),
                },
            )?;
            let free = tx.add_text(
                page,
                TextContent::Literal {
                    text: "Note".into(),
                },
                novo_core::TextPlacement {
                    offset: Point::new(60.0, 60.0),
                    ..Default::default()
                },
                None,
            )?;
            Ok((page, x1, sym, wire, free))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let label = |id: ItemId, label| {
        ps.label_hit(
            doc.project(),
            &Hit {
                id,
                distance: 0.0,
                label,
            },
        )
    };
    // The terminal's own name is its tag, the first label.
    let tag = label(item_id(sym), Some(0)).unwrap();
    assert_eq!(
        (tag.owner, tag.kind),
        (AnyId::Symbol(sym), LabelKind::TerminalName)
    );
    let strip = label(item_id(sym), Some(1)).unwrap();
    assert_eq!(strip.owner, AnyId::Device(x1));
    assert_eq!(strip.kind, LabelKind::StripTag);
    assert_eq!(
        label(item_id(wire), Some(0)).unwrap().kind,
        LabelKind::WireNumber
    );
    let lit = label(item_id(free), Some(0)).unwrap();
    assert_eq!((lit.kind, lit.text), (LabelKind::Literal, Some(free)));
    // A hit on a line, not on text, is no label hit.
    assert_eq!(label(item_id(sym), None), None);
}

/// A wire from a terminal's pin up and over to an open end, with two
/// corners at (100, 30) and (140, 30).
fn bent_wire() -> (Document, PageId, WireId) {
    let mut doc = Document::default();
    let ((page, wire), _) = doc
        .transact("bent", |tx| {
            let page = tx.add_page("1")?;
            let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let sym = tx.place_symbol(
                page,
                "iec/terminal",
                MPlacement::at(Point::new(100.0, 50.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let wire = tx.connect(
                Endpoint::pin(sym, 0),
                Endpoint::Free {
                    at: Point::new(140.0, 47.5),
                },
            )?;
            tx.update::<novo_core::Wire>(wire, |w| {
                w.route = vec![Point::new(100.0, 30.0), Point::new(140.0, 30.0)];
            })?;
            Ok((page, wire))
        })
        .unwrap();
    (doc, page, wire)
}

#[test]
fn a_cable_is_drawn_over_its_core_wires_and_goes_with_it() {
    let (mut doc, page, wire) = bent_wire();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let prims = |ps: &PageScene| ps.scene().get(item_id(wire)).unwrap().primitives.len();
    let labels = |ps: &PageScene| ps.scene().get(item_id(wire)).unwrap().labels.len();
    let (before_prims, before_labels) = (prims(&ps), labels(&ps));
    let (cable, changes) = doc
        .transact("cable", |tx| {
            tx.add_cable(
                DeviceTag::parse("-W1").unwrap(),
                vec![{
                    let mut core = novo_core::CableCore::new("1");
                    core.wire = Some(wire);
                    core
                }],
            )
        })
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    // A sheath under the wire and the cable's tag on it.
    assert_eq!(prims(&ps), before_prims + 1);
    assert_eq!(labels(&ps), before_labels + 1);
    let sheath = ps.scene().get(item_id(wire)).unwrap().primitives[0]
        .stroke
        .unwrap();
    assert!(sheath.width > ps.style.wire.width);
    let (_, changes) = doc.transact("remove", |tx| tx.remove(cable)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(prims(&ps), before_prims);
    assert_eq!(labels(&ps), before_labels);
}

#[test]
fn a_cable_of_several_cores_is_marked_once() {
    let (mut doc, page, first) = bent_wire();
    // A second core on the same page, laid beside the first.
    let (second, _) = doc
        .transact("second", |tx| {
            let sym = tx.place_symbol(
                page,
                "iec/terminal",
                MPlacement::at(Point::new(100.0, 90.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Unassigned,
            )?;
            let wire = tx.connect(
                Endpoint::pin(sym, 0),
                Endpoint::Free {
                    at: Point::new(140.0, 87.5),
                },
            )?;
            Ok(wire)
        })
        .unwrap();
    let (_, changes) = doc
        .transact("cable", |tx| {
            tx.add_cable(
                DeviceTag::parse("-W1").unwrap(),
                [first, second]
                    .into_iter()
                    .enumerate()
                    .map(|(i, w)| {
                        let mut core = novo_core::CableCore::new(format!("{}", i + 1));
                        core.wire = Some(w);
                        core
                    })
                    .collect(),
            )
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let tags = |wire| {
        ps.scene()
            .get(item_id(wire))
            .unwrap()
            .labels
            .iter()
            .filter(|l| l.text == "-W1")
            .count()
    };
    assert_eq!(tags(first) + tags(second), 1, "one mark for the cable");
    assert_eq!(tags(first), 1, "on its first core");
}

#[test]
fn a_wire_look_replaces_the_stroke_and_clears() {
    let (doc, page, wire) = bent_wire();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let stroke_of = |ps: &PageScene| {
        let item = ps.scene().get(item_id(wire)).unwrap();
        item.primitives[0].stroke.unwrap()
    };
    assert_eq!(stroke_of(&ps), ps.style.wire);
    let look = WireLook {
        color: Color::rgb(10, 200, 30),
        width: 4.5,
    };
    ps.set_wire_looks(doc.project(), HashMap::from([(wire, look)]));
    assert_eq!(stroke_of(&ps), Stroke::screen(4.5, look.color));
    ps.set_wire_looks(doc.project(), HashMap::new());
    assert_eq!(stroke_of(&ps), ps.style.wire);
}

#[test]
fn a_click_on_a_wire_never_picks_it_whole() {
    let (doc, page, wire) = bent_wire();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    // By default a click picks the wire whole (until the editor picks
    // its parts)...
    assert!(ps.scene().pick(Vec2::new(120.0, 30.0), 2.0, 4.0).is_some());
    let style = ModelStyle {
        wires_pick_whole: false,
        ..ps.style
    };
    ps.set_style(style, doc.project(), &PlaceholderArt);
    // On the straight run, and right on a corner: no pick by click.
    assert!(ps.scene().pick(Vec2::new(120.0, 30.0), 2.0, 4.0).is_none());
    assert!(ps.scene().pick(Vec2::new(100.0, 30.0), 2.0, 4.0).is_none());
    // A box still selects it.
    let rect = crate::Aabb::from_corners(Vec2::new(90.0, 20.0), Vec2::new(150.0, 55.0));
    let ids = ps
        .scene()
        .box_select(&rect, crate::scene::BoxMode::Crossing, 4.0);
    assert!(ids.contains(&item_id(wire)));
}

#[test]
fn wire_parts_are_corners_and_segments() {
    let (doc, page, wire) = bent_wire();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let part = |x, y| ps.wire_part_at(doc.project(), Vec2::new(x, y), 1.5);
    let kind = |x, y| part(x, y).map(|p| (p.wire, p.kind));
    // A corner wins where it is within reach, even on a run.
    assert_eq!(kind(100.0, 30.5), Some((wire, WirePartKind::Corner(0))));
    assert_eq!(kind(140.0, 29.6), Some((wire, WirePartKind::Corner(1))));
    // Mid run: the segment (0 up, 1 across, 2 down).
    assert_eq!(kind(100.0, 40.0), Some((wire, WirePartKind::Segment(0))));
    assert_eq!(kind(120.0, 30.2), Some((wire, WirePartKind::Segment(1))));
    assert_eq!(kind(140.0, 40.0), Some((wire, WirePartKind::Segment(2))));
    assert_eq!(kind(120.0, 20.0), None);
}

#[test]
fn corners_are_drawn_and_a_focused_run_lights_its_corners() {
    let (doc, page, wire) = bent_wire();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let handles = |ps: &PageScene| {
        let mut h = ps.scene().get(item_id(wire)).unwrap().handles.clone();
        h.retain(|h| !h.ring && !h.round);
        h
    };
    let prims = |ps: &PageScene| ps.scene().get(item_id(wire)).unwrap().primitives.len();
    // Corners are screen-size handles; the line, the pin dot and the
    // open end's pole and pennant stay primitives (its ring is a handle).
    let plain = prims(&ps);
    assert_eq!(plain, 1 + 1 + 2);
    let base = handles(&ps);
    assert_eq!(base.len(), 2);
    assert!(base.iter().all(|h| h.half == ps.style.corner_half));
    let focus = ps.style.focus_color;
    let lit = |ps: &PageScene| {
        let item = ps.scene().get(item_id(wire)).unwrap();
        item.handles.iter().filter(|h| h.color == focus).count()
            + item
                .primitives
                .iter()
                .filter(|p| p.stroke.is_some_and(|s| s.color == focus))
                .count()
    };
    assert_eq!(lit(&ps), 0);
    // The across run: the run itself and both of its corners.
    let seg = WirePart {
        wire,
        kind: WirePartKind::Segment(1),
    };
    ps.set_wire_focus(doc.project(), Some(seg));
    assert_eq!(lit(&ps), 3);
    // A corner lights just itself, drawn larger than the plain ones.
    let corner = WirePart {
        wire,
        kind: WirePartKind::Corner(0),
    };
    ps.set_wire_focus(doc.project(), Some(corner));
    assert_eq!(lit(&ps), 1);
    assert!(handles(&ps).iter().any(|h| h.half > ps.style.corner_half));
    ps.set_wire_focus(doc.project(), None);
    assert_eq!(prims(&ps), plain);
    assert_eq!(handles(&ps), base);
}

#[test]
fn label_kinds_follow_the_symbol_role() {
    let mut doc = Document::default();
    let ((page, feed, int), _) = doc
        .transact("roles", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", novo_core::PotentialKind::Line)?;
            let feed = tx.place_symbol(
                page,
                "iec/potential",
                MPlacement::at(Point::new(50.0, 50.0)),
                vec![Pin::new("1", 0.0, 2.5)],
                SymbolRole::PotentialFeed { potential: l1 },
            )?;
            let int = tx.place_symbol(
                page,
                "iec/interruption",
                MPlacement::at(Point::new(80.0, 50.0)),
                vec![Pin::new("1", 0.0, 2.5)],
                SymbolRole::Interruption { name: "A1".into() },
            )?;
            Ok((page, feed, int))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let kind = |s: SymbolId| {
        ps.label_hit(
            doc.project(),
            &Hit {
                id: item_id(s),
                distance: 0.0,
                label: Some(0),
            },
        )
        .map(|l| l.kind)
    };
    assert_eq!(kind(feed), Some(LabelKind::Potential));
    assert_eq!(kind(int), Some(LabelKind::InterruptionName));
}

#[test]
fn interruption_names_five_millimetres_apart_do_not_overlap() {
    let mut doc = Document::default();
    let ((page, ips), _) = doc
        .transact("ips", |tx| {
            let page = tx.add_page("1")?;
            let mut ips = Vec::new();
            for (i, name) in ["IP1", "IP2", "IP3"].into_iter().enumerate() {
                ips.push(tx.place_symbol(
                    page,
                    "iec/interruption",
                    MPlacement::at(Point::new(80.0 + 5.0 * i as f64, 50.0)),
                    vec![Pin::new("1", 0.0, 2.5)],
                    SymbolRole::Interruption { name: name.into() },
                )?);
            }
            Ok((page, ips))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let names: Vec<Label> = ips
        .iter()
        .map(|s| ps.scene().get(item_id(*s)).unwrap().labels[0].clone())
        .collect();
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            assert!(
                !a.bounds().intersects(&b.bounds()),
                "{} and {} overlap: {:?} {:?}",
                a.text,
                b.text,
                a.bounds(),
                b.bounds()
            );
        }
    }
}

#[test]
fn page_scene_hands_the_sheet_to_the_view() {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    let style = ModelStyle {
        sheet_fill: Some(Color::rgb(19, 19, 21)),
        ..ModelStyle::default()
    };
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_style(style, doc.project(), &PlaceholderArt);
    let sheet = ps.scene().sheet().expect("a page has a sheet");
    assert_eq!(sheet.fill, Some(Color::rgb(19, 19, 21)));
    assert!(!sheet.lines.is_empty(), "frame lines keep dots clear");
    // The frame item no longer fills: the view paints the sheet under
    // the grid dots.
    let frame = ps.scene().get(item_id(page)).unwrap();
    assert!(frame.primitives.iter().all(|p| p.fill.is_none()));
}

#[test]
fn the_title_block_prints_the_page_and_the_set_revision() {
    let (doc, page, ..) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let texts = |ps: &PageScene| -> Vec<String> {
        ps.scene()
            .get(item_id(page))
            .unwrap()
            .labels
            .iter()
            .map(|l| l.text.clone())
            .collect()
    };
    let revisions = |page: Option<(&str, &str)>, project: &str| TitleRevisions {
        page: page.map(|(i, d)| (i.to_owned(), d.to_owned())),
        project: Some(project.to_owned()),
        ..TitleRevisions::default()
    };
    // An untouched page keeps its own index while the set moves on.
    let old = revisions(Some(("A", "2026-09-01")), "D");
    assert_eq!(old.text(), "A  2026-09-01  (set D)");
    assert!(ps.set_revisions(doc.project(), Some(old)));
    assert!(texts(&ps).contains(&"A  2026-09-01  (set D)".to_owned()));
    // A page changed in the latest revision shows just that.
    let current = revisions(Some(("D", "2026-10-15")), "D");
    assert_eq!(current.text(), "D  2026-10-15");
    // A page added since the latest revision has none yet.
    assert_eq!(revisions(None, "D").text(), "(set D)");
    assert!(ps.set_revisions(doc.project(), Some(current)));
    assert!(!ps.set_revisions(
        doc.project(),
        Some(revisions(Some(("D", "2026-10-15")), "D"))
    ));
}

#[test]
fn the_revision_table_moves_off_a_part_drawn_where_it_stood() {
    let (mut doc, page, ..) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let revisions = TitleRevisions {
        table: vec![RevisionRow {
            index: "A".into(),
            ..RevisionRow::default()
        }],
        ..TitleRevisions::default()
    };
    ps.set_revisions(doc.project(), Some(revisions));
    let head = |ps: &PageScene| {
        ps.scene()
            .get(item_id(page))
            .unwrap()
            .labels
            .iter()
            .find(|l| l.text == "Changed")
            .expect("the table has a head row")
            .pos
    };
    let above = head(&ps);
    let (motor, changes) = doc
        .transact("motor", |tx| {
            let device = tx.add_device(DeviceTag::parse("-M1")?, "Motor")?;
            tx.place_symbol(
                page,
                "iec/coil",
                MPlacement::at(Point::new(f64::from(above.x), f64::from(above.y))),
                Vec::new(),
                SymbolRole::Device { device, main: true },
            )
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let moved = head(&ps);
    let part = ps.scene().item_bounds(item_id(motor)).unwrap();
    assert!(moved != above, "the table left the part's place");
    assert!(
        !part.intersects(&crate::Aabb::from_corners(moved, moved)),
        "{moved} is on {part:?}"
    );
    // Built afresh it stands in the same place.
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert_eq!(head(&ps), moved);
    // With the part gone it goes back above the title block.
    let (_, changes) = doc.transact("delete", |tx| tx.remove(motor)).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(head(&ps), above);
}

#[test]
fn frame_has_columns_and_title_block() {
    let (mut doc, page, ..) = doc();
    doc.transact("info", |tx| {
        tx.set_info(|i| {
            i.name = "Pump station".into();
            i.properties
                .insert("revision".into(), novo_core::Value::Text("B".into()));
            i.properties
                .insert("drawn_by".into(), novo_core::Value::Text("TT".into()));
        })?;
        tx.update::<novo_core::Page>(page, |p| {
            p.title = "Power".into();
            p.properties.insert(
                "structure".into(),
                novo_core::Value::Text("=A1+CAB1".into()),
            );
        })
    })
    .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let texts = |ps: &PageScene| -> Vec<String> {
        ps.scene()
            .get(item_id(page))
            .unwrap()
            .labels
            .iter()
            .map(|l| l.text.clone())
            .collect()
    };
    let t = texts(&ps);
    let columns = doc.project().page(page).unwrap().format.columns as usize;
    // Each column number appears top and bottom.
    assert_eq!(t.iter().filter(|s| *s == "1").count(), 2);
    assert!(t.contains(&columns.to_string()));
    for want in [
        "Pump station",
        "1  Power",
        "1 of 1",
        "=A1+CAB1",
        "B",
        "TT / ",
    ] {
        assert!(t.iter().any(|s| s == want), "{want} missing from {t:?}");
    }
    // Column numbers sit on PageFormat::column_at's grid.
    let format = doc.project().page(page).unwrap().format;
    let frame = ps.scene().get(item_id(page)).unwrap();
    for l in frame
        .labels
        .iter()
        .filter(|l| l.text.parse::<u16>().is_ok())
    {
        assert_eq!(format.column_at(f64::from(l.pos.x)).to_string(), l.text);
    }

    // Adding a page changes "n of m"; info changes redraw too.
    let (_, changes) = doc.transact("page", |tx| tx.add_page("2")).unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(texts(&ps).iter().any(|s| s == "1 of 2"));
    let (_, changes) = doc
        .transact("rename", |tx| tx.set_info(|i| i.name = "Mill".into()))
        .unwrap();
    assert!(ps.apply(doc.project(), &changes, &PlaceholderArt));
    assert!(texts(&ps).iter().any(|s| s == "Mill"));
}

#[test]
fn generated_sheets_draw_inside_the_frame() {
    let (mut doc, page, ..) = doc();
    doc.transact("structure", |tx| {
        tx.update::<novo_core::Page>(page, |p| {
            p.title = "Bill of materials".into();
            p.structure = DeviceTag::parse("=A1+CAB1").unwrap();
        })
    })
    .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let frame = |ps: &PageScene| ps.scene().get(item_id(page)).unwrap().clone();
    let before = frame(&ps);
    let texts = |ps: &PageScene| -> Vec<String> {
        frame(ps).labels.iter().map(|l| l.text.clone()).collect()
    };
    assert!(texts(&ps).iter().any(|s| s == "=A1+CAB1"));

    let cell = |x: f32, text: &str, align| SheetText {
        min: Vec2::new(x, 20.0),
        size: Vec2::new(30.0, 5.0),
        text: text.into(),
        height: 2.5,
        align,
        // Header cells; the long one must still fit when bold.
        bold: x != 45.0,
    };
    let sheet = SheetContent {
        name: "20b".into(),
        number: Some((2, 3)),
        texts: vec![
            cell(15.0, "-K1", Anchor::CenterLeft),
            cell(45.0, "12 pcs", Anchor::CenterRight),
            cell(
                75.0,
                "A very long article description that cannot fit",
                Anchor::CenterLeft,
            ),
        ],
        lines: vec![SheetLine {
            from: Vec2::new(15.0, 25.0),
            to: Vec2::new(105.0, 25.0),
            heavy: true,
        }],
    };
    assert!(ps.set_sheet(doc.project(), Some(sheet.clone())));
    assert!(!ps.set_sheet(doc.project(), Some(sheet.clone())));
    let f = frame(&ps);
    assert_eq!(f.primitives.len(), before.primitives.len() + 1);
    let label = |text: &str| f.labels.iter().find(|l| l.text == text).cloned();
    let k1 = label("-K1").expect("left cell");
    assert_eq!(
        (k1.pos, k1.anchor),
        (Vec2::new(15.0, 22.5), Anchor::CenterLeft)
    );
    assert!(k1.bold);
    let qty = label("12 pcs").expect("right cell");
    assert!(!qty.bold);
    assert_eq!(
        (qty.pos, qty.anchor),
        (Vec2::new(75.0, 22.5), Anchor::CenterRight)
    );
    // Too long for its box: cut with an ellipsis, inside the box.
    let long = f
        .labels
        .iter()
        .find(|l| l.text.starts_with("A very"))
        .unwrap();
    assert!(long.text.ends_with('…'));
    assert!(long.size().x <= 30.0 + 1e-3, "{}", long.size().x);
    // The title block names the sheet and counts sheets.
    let t = texts(&ps);
    for want in ["20b  Bill of materials", "2 of 3"] {
        assert!(t.iter().any(|s| s == want), "{want} missing from {t:?}");
    }
    // Kept across a rebuild; None goes back to the page alone.
    ps.rebuild(doc.project(), &PlaceholderArt);
    assert!(texts(&ps).iter().any(|s| s == "-K1"));
    assert!(ps.set_sheet(doc.project(), None));
    assert_eq!(frame(&ps).primitives.len(), before.primitives.len());
    assert!(texts(&ps).iter().any(|s| s == "1  Bill of materials"));

    // Generated pages never count among the schematic pages.
    let (_, changes) = doc
        .transact("report", |tx| {
            let p = tx.add_page("20")?;
            tx.update::<novo_core::Page>(p, |p| {
                p.kind = PageKind::Generated {
                    generator: "bom".into(),
                }
            })
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert!(texts(&ps).iter().any(|s| s == "1 of 1"), "{:?}", texts(&ps));
}

#[test]
fn identical_symbols_share_one_drawing() {
    use std::cell::Cell;
    struct Counting(Cell<usize>);
    impl SymbolArt for Counting {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            self.0.set(self.0.get() + 1);
            None
        }
    }
    let (doc, page) = demo_document().unwrap();
    let art = Counting(Cell::new(0));
    let ps = PageScene::new(doc.project(), page, &art);
    let symbols = doc.project().page_contents(page).symbols.len();
    let kinds: std::collections::HashSet<ArtKey> = doc
        .project()
        .page_contents(page)
        .symbols
        .iter()
        .map(|&s| ArtKey::of(doc.project().symbol(s).unwrap()))
        .collect();
    assert!(kinds.len() < symbols, "the demo repeats a symbol");
    assert_eq!(art.0.get(), kinds.len());
    assert_eq!(ps.scene().len(), 1 + symbols + 2 + 12);
}

#[test]
fn demo_document_draws() {
    let (doc, page) = demo_document().unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    // Frame, 7 symbols, 2 junctions, 6 + 6 wires.
    assert_eq!(ps.scene().len(), 1 + 7 + 2 + 12);
    let b = ps.scene().bounds();
    assert!(b.max.x <= 420.5 && b.max.y <= 297.5, "{b:?}");
}

#[test]
fn undo_restores_wires() {
    let (mut doc, page, k1, _s1, w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let before = ps.scene().get(item_id(w)).cloned();
    let (_, changes) = doc
        .transact("move", |tx| {
            tx.move_symbol(k1, MPlacement::at(Point::new(150.0, 150.0)))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_ne!(ps.scene().get(item_id(w)).cloned(), before);
    let changes = doc.undo().unwrap().unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(ps.scene().get(item_id(w)).cloned(), before);
}

#[test]
fn mirrored_placement_matches_model() {
    let p = MPlacement {
        origin: Point::new(10.0, 20.0),
        rotation: Rotation::R270,
        mirrored: true,
    };
    let ours = placement(&p).affine();
    for local in [Point::new(2.0, 0.0), Point::new(-1.0, 3.0)] {
        let a = vec(p.apply(local));
        let b = ours.transform_point2(vec(local));
        assert!(a.distance(b) < 1e-4, "{a} vs {b}");
    }
}

#[test]
fn custom_art_is_used() {
    struct Art;
    impl SymbolArt for Art {
        fn artwork(&self, s: &SymbolInstance) -> Option<Vec<Primitive>> {
            (s.symbol == key("iec/coil")).then(|| {
                vec![Primitive::stroked(
                    Shape::circle(Vec2::ZERO, 3.0),
                    Stroke::default(),
                )]
            })
        }
    }
    let (doc, page, k1, s1, _) = doc();
    let ps = PageScene::new(doc.project(), page, &Art);
    let coil = ps.scene().get(item_id(k1)).unwrap();
    assert!(
        matches!(coil.primitives[0].shape, Shape::Circle { center, .. } if center == Vec2::new(100.0, 100.0))
    );
    assert!(is_placeholder(&Art, doc.project().symbol(s1).unwrap()));
}

#[test]
fn a_contact_table_blocked_below_stays_against_its_device() {
    // The overload relay case of the motor starter: wires leave the poles under the symbol, so the
    // table cannot sit below it. It goes beside the symbol's lower left corner, touching it, and
    // not off to a far side (it read as detached from its contact).
    let (mut doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let table = SymbolNote {
        symbol: k1,
        lines: Vec::new(),
        warning: false,
        anchor: NoteAnchor::Below,
        rows: vec![NoteRow::new(NoteGlyph::NormallyClosed, "95-96", "2.1")],
        density: NoteDensity::default(),
        fade: NoteFade::Clear,
    };
    ps.set_notes(doc.project(), [table], &PlaceholderArt);
    let item = |ps: &PageScene| ps.scene().get(item_id(k1)).unwrap().clone();
    let first = |it: &Item| it.labels.iter().position(|l| l.text == "95").unwrap();
    let home = item(&ps);
    let home_box = home.labels[first(&home)..]
        .iter()
        .map(Label::bounds)
        .fold(crate::Aabb::EMPTY, |b, l| b.union(&l));
    wire_at(&mut doc, page, home_box.center().x);
    ps.rebuild(doc.project(), &PlaceholderArt);
    let moved = item(&ps);
    let moved_box = moved.labels[first(&moved)..]
        .iter()
        .map(Label::bounds)
        .fold(crate::Aabb::EMPTY, |b, l| b.union(&l));
    assert_ne!(moved_box.min, home_box.min, "the table moved off the wire");
    // The coil sits at (100, 100), pins at y 95 and 105: the table is beside the symbol, on either
    // side, with its top at the symbol's bottom, within a few millimetres.
    let beside = (moved_box.max.x - 100.0)
        .abs()
        .min((moved_box.min.x - 100.0).abs());
    assert!(
        beside < 8.0 && (moved_box.min.y - 105.0).abs() < 8.0,
        "table at {moved_box:?} is not against the symbol"
    );
}

#[test]
fn pin_numbers_are_drawn_when_the_style_asks_for_them() {
    let mut doc = Document::default();
    let (page, s1) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("-S1")?, "Start")?;
            let s = tx.place_symbol(
                page,
                "iec/no",
                MPlacement::at(Point::new(100.0, 60.0)),
                vec![
                    Pin::new("13", 0.0, -5.0).with_direction(novo_core::Direction::Up),
                    Pin::new("14", 0.0, 5.0).with_direction(novo_core::Direction::Down),
                ],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            Ok((page, s))
        })
        .unwrap()
        .0;
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let texts = |ps: &PageScene| -> Vec<String> {
        ps.scene()
            .get(item_id(s1))
            .unwrap()
            .labels
            .iter()
            .map(|l| l.text.clone())
            .collect()
    };
    assert!(!texts(&ps).contains(&"13".to_string()));
    let style = ModelStyle {
        pin_numbers: true,
        ..ModelStyle::default()
    };
    ps.set_style(style, doc.project(), &PlaceholderArt);
    let t = texts(&ps);
    assert!(
        t.contains(&"13".to_string()) && t.contains(&"14".to_string()),
        "{t:?}"
    );
    // A pin number is never the colour of a wire number (RW-114).
    let n13 = ps
        .scene()
        .get(item_id(s1))
        .unwrap()
        .labels
        .iter()
        .find(|l| l.text == "13")
        .unwrap();
    assert_eq!(n13.color, ps.style.pin_number_color);
    assert_ne!(n13.color, ps.style.wire.color);
}

/// Art that names its one pin on either side of the lead, as the library art does.
struct PinNamedArt;

impl SymbolArt for PinNamedArt {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        None
    }
    fn labels(&self, symbol: &SymbolInstance) -> Vec<Label> {
        symbol
            .pins
            .iter()
            .map(|p| {
                let at = Vec2::new(p.offset.x as f32, p.offset.y as f32);
                let mut first = Label::new(at + Vec2::new(4.5, 0.0), p.name.clone(), 1.8)
                    .anchored(Anchor::CenterLeft);
                first.alt = Some(Box::new(
                    Label::new(at + Vec2::new(-4.5, 0.0), p.name.clone(), 1.8)
                        .anchored(Anchor::CenterRight),
                ));
                first
            })
            .collect()
    }
}

/// A pin name never stands on the sheet's frame line: when its first spot touches the line the
/// name takes the other side of the lead (RW-53 follow-up, crane symbol pages).
#[test]
fn a_pin_name_keeps_off_the_frame_line() {
    let mut doc = Document::default();
    let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
    // The drawing frame is the line 10 mm inside the sheet edge: stand beside its right side.
    let probe = PageScene::new(doc.project(), page, &PinNamedArt);
    let lines = probe.scene().sheet().expect("a sheet").lines.clone();
    let line = lines
        .iter()
        .find(|(a, b)| {
            (a.x - 410.0).abs() < 1e-3 && (b.x - 410.0).abs() < 1e-3 && (a.y - b.y).abs() > 50.0
        })
        .copied()
        .expect("a vertical frame line");
    let (fx, fy) = (line.0.x, (line.0.y + line.1.y) * 0.5);
    let sym = doc
        .transact("sym", |tx| {
            let d = tx.add_device(DeviceTag::parse("-K1")?, "x")?;
            tx.place_symbol(
                page,
                "iec/coil",
                // The first spot (4.5 mm right of the pin) starts on the line.
                MPlacement::at(Point::new(f64::from(fx) - 4.5, f64::from(fy))),
                vec![Pin::new("A1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )
        })
        .unwrap()
        .0;
    let ps = PageScene::new(doc.project(), page, &PinNamedArt);
    let item = ps.scene().get(item_id(sym)).unwrap();
    let name = item
        .labels
        .iter()
        .find(|l| l.text == "A1" && l.alt.is_some())
        .expect("the name is still drawn");
    let b = name.bounds();
    assert!(
        b.max.x < fx - 0.3 || b.min.x > fx + 0.3,
        "name {b:?} touches the frame line at x = {fx}"
    );
}

/// Terminals whose library drawing asks for the name in the middle, below the circle.
struct NameBelow;

impl SymbolArt for NameBelow {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        None
    }
    fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
        Some((Vec2::new(0.0, 4.0), Anchor::Center))
    }
}

/// A row of terminals named `names`, each `pitch` right of the one before, drawn as `symbol`.
fn terminal_row(symbol: &str, names: &[&str], pitch: f64) -> (Document, PageId, Vec<SymbolId>) {
    let mut doc = Document::default();
    let ((page, syms), _) = doc
        .transact("row", |tx| {
            let page = tx.add_page("1")?;
            let mut syms = Vec::new();
            for (i, name) in names.iter().enumerate() {
                // Every terminal in a strip of its own: neighbours of any strip count.
                let strip = tx.add_terminal_strip(DeviceTag::parse(&format!("-X{i}"))?)?;
                let t = tx.add_terminal(strip, *name)?;
                syms.push(tx.place_symbol(
                    page,
                    symbol,
                    MPlacement::at(Point::new(100.0 + pitch * i as f64, 50.0)),
                    vec![Pin::new("1", 0.0, -8.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            Ok((page, syms))
        })
        .unwrap();
    (doc, page, syms)
}

#[test]
fn names_of_a_tight_terminal_row_stand_right_of_their_leads() {
    for symbol in ["iec/terminals/terminal", "iec/terminals/terminal_pe"] {
        let (doc, page, syms) = terminal_row(symbol, &["11", "12", "13"], 6.5);
        let ps = PageScene::new(doc.project(), page, &NameBelow);
        let mut boxes = Vec::new();
        for (i, s) in syms.iter().enumerate() {
            let name = &ps.scene().get(item_id(*s)).unwrap().labels[0];
            let b = name.bounds();
            let lead = 100.0 + 6.5 * i as f32;
            assert!(b.min.x > lead + 1.0, "{symbol}: name on its lead, {b:?}");
            assert!(
                b.max.x < lead + 6.5,
                "{symbol}: name on the next lead, {b:?}"
            );
            boxes.push(b);
        }
        // All on one row.
        assert!(
            boxes
                .windows(2)
                .all(|w| (w[0].min.y - w[1].min.y).abs() < 0.01)
        );
    }
}

#[test]
fn a_terminal_name_wider_than_its_gap_stands_upright() {
    let (doc, page, syms) = terminal_row("iec/terminals/terminal", &["L1.1", "L2.1", "PE"], 6.0);
    let ps = PageScene::new(doc.project(), page, &NameBelow);
    let name = |i: usize| &ps.scene().get(item_id(syms[i])).unwrap().labels[0];
    for i in 0..2 {
        assert_ne!(name(i).rotation, 0.0, "{}", name(i).text);
        let (b, lead) = (name(i).bounds(), 100.0 + 6.0 * i as f32);
        assert!(b.min.x > lead && b.max.x < lead + 6.0, "{b:?}");
    }
    // The last has no neighbour on its right and stays level.
    assert_eq!(name(2).rotation, 0.0);
}

/// Numbered wires, each from one point to another; wires that meet share a junction.
type NumberedWire = (&'static str, (f64, f64), (f64, f64));

fn numbered_wires(wires: &[NumberedWire]) -> (Document, PageId, Vec<WireId>) {
    let mut doc = Document::default();
    let ((page, ids), _) = doc
        .transact("wires", |tx| {
            let page = tx.add_page("1")?;
            let mut at: Vec<((f64, f64), JunctionId)> = Vec::new();
            let mut ids = Vec::new();
            for &(number, a, b) in wires {
                let mut end = |tx: &mut novo_core::Tx<'_>, p| -> novo_core::Result<Endpoint> {
                    if let Some((_, j)) = at.iter().find(|(q, _)| *q == p) {
                        return Ok(Endpoint::from(*j));
                    }
                    let j = tx.add_junction(page, Point::new(p.0, p.1))?;
                    at.push((p, j));
                    Ok(Endpoint::from(j))
                };
                let (from, to) = (end(tx, a)?, end(tx, b)?);
                let w = tx.connect(from, to)?;
                tx.update::<novo_core::Wire>(w, |w| {
                    w.number = (!number.is_empty()).then(|| number.into());
                })?;
                ids.push(w);
            }
            Ok((page, ids))
        })
        .unwrap();
    (doc, page, ids)
}

#[test]
fn a_wire_number_slides_off_a_wire_that_crosses_it() {
    let level = ("21", (40.0, 100.0), (100.0, 100.0));
    let (doc, page, ids) = numbered_wires(&[level]);
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let number = |ps: &PageScene, w| ps.scene().get(item_id(w)).unwrap().labels[0].clone();
    assert_eq!(
        number(&ps, ids[0]).pos.x,
        70.0,
        "alone it stands in the middle"
    );

    let (mut doc, page, ids) = numbered_wires(&[level, ("", (70.0, 60.0), (70.0, 140.0))]);
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let b = number(&ps, ids[0]).bounds();
    assert!(b.max.x < 70.0 || b.min.x > 70.0, "{b:?} is crossed at 70");
    assert!(b.min.x >= 40.0 && b.max.x <= 100.0, "{b:?} left its wire");
    // It goes back when the crossing wire goes, as on a page drawn afresh.
    let (_, changes) = doc.transact("delete", |tx| tx.remove(ids[1])).unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    assert_eq!(number(&ps, ids[0]).pos.x, 70.0);
}

/// The search for a place along a wire of 100 km never ended and filled the memory.
#[test]
fn a_wire_number_finds_its_place_on_a_very_long_wire() {
    for far in [1.0e6, 1.0e8, 1.0e12] {
        let long = ("21", (0.0, 100.0), (far, 100.0));
        let crossing = ("", (far / 2.0, 60.0), (far / 2.0, 140.0));
        let (doc, page, ids) = numbered_wires(&[long, crossing]);
        let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        let label = &ps.scene().get(item_id(ids[0])).unwrap().labels[0];
        assert!(label.pos.x.is_finite() && label.text == "21", "{far}");
    }
}

#[test]
fn a_short_link_without_room_shows_no_number_when_the_wire_beside_it_does() {
    let crossing = ("", (101.5, 60.0), (101.5, 140.0));
    for (link, text) in [("5", ""), ("6", "6")] {
        let (doc, page, ids) = numbered_wires(&[
            ("5", (40.0, 100.0), (100.0, 100.0)),
            (link, (100.0, 100.0), (103.0, 100.0)),
            crossing,
        ]);
        let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        let number = |w| ps.scene().get(item_id(w)).unwrap().labels[0].text.clone();
        assert_eq!(number(ids[0]), "5");
        assert_eq!(
            number(ids[1]),
            text,
            "a number of its own is never left out"
        );
    }
}

#[test]
fn an_open_wire_end_that_names_a_potential_shows_the_name() {
    let (mut doc, page, ids) = numbered_wires(&[("2", (100.0, 60.0), (100.0, 90.0))]);
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let named = |ps: &PageScene, doc: &Document| -> Vec<(String, Vec2)> {
        doc.project()
            .page_contents(page)
            .junctions
            .iter()
            .flat_map(|j| ps.scene().get(item_id(*j)).unwrap().labels.clone())
            .map(|l| (l.text.clone(), l.bounds().center()))
            .collect()
    };
    assert_eq!(named(&ps, &doc), []);
    let (_, changes) = doc
        .transact("name", |tx| {
            let l0 = tx.add_potential("L.0", novo_core::PotentialKind::Line)?;
            tx.update::<novo_core::Wire>(ids[0], |w| w.potential = Some(l0))
        })
        .unwrap();
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let names = named(&ps, &doc);
    assert_eq!(
        names.len(),
        2,
        "both ends of a wire that hangs loose: {names:?}"
    );
    assert!(
        names
            .iter()
            .all(|(text, at)| text == "L.0" && (at.y < 60.0 || at.y > 90.0))
    );
}

#[test]
fn the_name_at_a_named_wire_end_takes_the_tag_colour_not_black() {
    let mut doc = Document::default();
    let ((page, junction), _) = doc
        .transact("named end", |tx| {
            let page = tx.add_page("1")?;
            let a = tx.add_junction(page, Point::new(40.0, 40.0))?;
            let b = tx.add_junction(page, Point::new(80.0, 40.0))?;
            let wire = tx.connect(Endpoint::from(a), Endpoint::from(b))?;
            let pot = tx.add_potential("L1", novo_core::PotentialKind::default())?;
            tx.update::<novo_core::Wire>(wire, |w| w.potential = Some(pot))?;
            Ok((page, a))
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let label = &ps.scene().get(item_id(junction)).unwrap().labels[0];
    assert_eq!(label.text, "L1");
    assert_eq!(label.color, ModelStyle::default().tag_color);
}

/// A part number between two devices is read as the part of the nearer one, so on a page where
/// the places next to its own tag are taken it still stands nearer to its own device.
#[test]
fn a_part_number_stands_nearer_to_its_own_device() {
    for spacing in [16.0, 20.0, 24.0, 32.0] {
        let mut doc = Document::default();
        let (page, _) = doc
            .transact("setup", |tx| {
                let page = tx.add_page("1")?;
                for i in 0..5 {
                    let at = |y| MPlacement::at(Point::new(80.0 + spacing * f64::from(i), y));
                    let device = tx.add_device(DeviceTag::parse(&format!("-B{i}"))?, "Switch")?;
                    let part = tx.add_part("", format!("THERMO-NC-12{i}C"))?;
                    tx.assign_part(device, part)?;
                    let pins = || vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)];
                    let role = SymbolRole::Device { device, main: true };
                    let switch = tx.place_symbol(page, "iec/no", at(100.0), pins(), role)?;
                    let coil = tx.add_device(DeviceTag::parse(&format!("-K{i}"))?, "Relay")?;
                    let role = SymbolRole::Device {
                        device: coil,
                        main: true,
                    };
                    let relay = tx.place_symbol(page, "iec/coil", at(120.0), pins(), role)?;
                    tx.connect(Endpoint::pin(switch, 1), Endpoint::pin(relay, 0))?;
                }
                Ok(page)
            })
            .unwrap();
        let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        ps.style.part_numbers_default = true;
        ps.rebuild(doc.project(), &PlaceholderArt);
        let parts = ps.scene().iter().flat_map(|(_, i)| &i.labels);
        let parts = parts
            .filter(|l| l.text.replace('\n', "").starts_with("THERMO"))
            .count();
        assert!(parts > 0, "at {spacing} mm the page shows no part numbers");
        assert_eq!(ps.parts_astray(), [], "at {spacing} mm");
    }
}

/// A contact table of three contacts under the coil `k1`.
fn mirror(k1: SymbolId) -> SymbolNote {
    let row = |pins| NoteRow::new(NoteGlyph::NormallyOpen, pins, "1.2");
    SymbolNote {
        symbol: k1,
        lines: Vec::new(),
        warning: false,
        anchor: NoteAnchor::Below,
        rows: vec![row("1-2"), row("3-4"), row("5-6")],
        density: NoteDensity::Full,
        fade: NoteFade::Clear,
    }
}

/// The lines and texts the contact table of `k1` added to its item.
fn table_boxes(ps: &PageScene, k1: SymbolId) -> Vec<crate::Aabb> {
    let slot = &ps.note_slots[&k1];
    let item = ps.scene().get(item_id(k1)).unwrap();
    item.primitives[slot.primitives..]
        .iter()
        .map(|p| p.shape.bounds())
        .collect()
}

#[test]
fn a_contact_table_keeps_off_the_way_of_an_open_coil_pin() {
    let (doc, page, k1, _s1, _w) = doc();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [mirror(k1)], &PlaceholderArt);
    // Where the wire of the open pin A2 will run.
    let way = crate::Aabb::new(Vec2::new(99.5, 105.5), Vec2::new(100.5, 111.0));
    assert!(table_boxes(&ps, k1).iter().all(|b| !b.intersects(&way)));
}

#[test]
fn a_contact_table_with_no_room_at_full_size_is_drawn_compact_between_the_wires() {
    let (mut doc, page, k1, _s1, _w) = doc();
    // Lines across the page every 12 mm: a compact table fits between two, a full one does not.
    doc.transact("lines", |tx| {
        let d = tx.add_device(DeviceTag::parse("-X9")?, "Terminal")?;
        for i in 0..16 {
            let y = 22.0 + 12.0 * f64::from(i);
            let mut place = |x: f64| {
                tx.place_symbol(
                    page,
                    "iec/no",
                    MPlacement::at(Point::new(x, y)),
                    vec![Pin::new("1", -5.0, 0.0), Pin::new("2", 5.0, 0.0)],
                    SymbolRole::Device {
                        device: d,
                        main: false,
                    },
                )
            };
            let (left, right) = (place(10.0)?, place(190.0)?);
            tx.connect(Endpoint::pin(left, 1), Endpoint::pin(right, 0))?;
        }
        Ok(())
    })
    .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.set_notes(doc.project(), [mirror(k1)], &PlaceholderArt);
    let slot = &ps.note_slots[&k1];
    assert!(!slot.crossed, "the table lies on a wire");
}

/// PW-A-040: on a wire shorter than the tag, the tag ran along it through the terminals.
#[test]
fn a_cable_tag_on_a_short_upright_wire_stands_level_beside_it() {
    let (mut doc, page, _) = bent_wire();
    let (wire, _) = doc
        .transact("short", |tx| {
            let sym = tx.place_symbol(
                page,
                "iec/terminal",
                MPlacement::at(Point::new(200.0, 90.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Unassigned,
            )?;
            let wire = tx.connect(
                Endpoint::pin(sym, 1),
                Endpoint::Free {
                    at: Point::new(200.0, 97.0),
                },
            )?;
            let mut core = novo_core::CableCore::new("1");
            core.wire = Some(wire);
            tx.add_cable(DeviceTag::parse("=PRESS-W4").unwrap(), vec![core])?;
            Ok(wire)
        })
        .unwrap();
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let item = ps.scene().get(item_id(wire)).unwrap();
    let tag = item
        .labels
        .iter()
        .find(|l| l.text == "=PRESS-W4")
        .expect("cable tag");
    assert_eq!(tag.rotation, 0.0, "level, not along the wire");
    assert!(tag.bounds().max.x < 200.0, "left of the wire: {tag:?}");
}

/// Line ends, and labels as text, place and height.
type Drawn = (Vec<(Vec2, Vec2)>, Vec<(String, Vec2, f32)>);

/// The floor plan item of a page that holds only the bath or shower `wet`.
fn wet_item(wet: &str) -> Drawn {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    for (key, value) in [
        ("plan.scale", Value::Float(50.0)),
        ("plan.wet", Value::Text(wet.into())),
    ] {
        doc.execute(novo_core::Command::SetProperty {
            target: page.into(),
            key: key.into(),
            value: Some(value),
        })
        .unwrap();
    }
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let item = ps.scene().get(crate::ItemId(u64::MAX - 3)).unwrap();
    let lines = item
        .primitives
        .iter()
        .map(|p| match p.shape {
            crate::Shape::Line { a, b } => (a, b),
            _ => panic!("only lines"),
        })
        .collect();
    let labels = item
        .labels
        .iter()
        .map(|l| (l.text.clone(), l.pos, l.height))
        .collect();
    (lines, labels)
}

fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).length() < 1e-3
}

#[test]
fn a_bath_is_drawn_with_zone_2_round_it() {
    let (lines, labels) = wet_item(r#"[{"kind":"tray","a":[84.0,48.0],"b":[48.0,72.0]}]"#);
    let corners = [(48.0, 48.0), (84.0, 48.0), (84.0, 72.0), (48.0, 72.0)];
    let corners = corners.map(|(x, y)| Vec2::new(x, y));
    // 0.6 m at 1:50 is 12 mm; each corner turns a quarter in eight steps.
    let outer: Vec<Vec2> = (0..36)
        .map(|i| {
            let angle = (180.0 + (i / 9) as f32 * 90.0 + (i % 9) as f32 * 11.25).to_radians();
            corners[i / 9] + Vec2::new(angle.cos(), angle.sin()) * 12.0
        })
        .collect();
    assert_eq!(lines.len(), 4 + 36);
    for (points, lines) in [(corners.to_vec(), &lines[..4]), (outer, &lines[4..])] {
        for (i, (a, b)) in lines.iter().enumerate() {
            assert!(near(*a, points[i]), "{i}: {a:?}");
            assert!(near(*b, points[(i + 1) % points.len()]), "{i}: {b:?}");
        }
    }
    assert_eq!(
        labels,
        [("bath / shower".to_owned(), Vec2::new(66.0, 60.0), 2.5)]
    );
}

#[test]
fn an_open_shower_is_drawn_as_the_circle_of_zone_1() {
    let (lines, labels) = wet_item(r#"[{"kind":"open","at":[100.0,80.0]}]"#);
    let at = Vec2::new(100.0, 80.0);
    // 1.2 m at 1:50 is 24 mm, in 48 pieces.
    assert_eq!(lines.len(), 48);
    let point = |i: usize| {
        let angle = (i as f32 * 7.5).to_radians();
        at + Vec2::new(angle.cos(), angle.sin()) * 24.0
    };
    for (i, (a, b)) in lines.iter().enumerate() {
        assert!(near(*a, point(i)), "{i}: {a:?}");
        assert!(near(*b, point(i + 1)), "{i}: {b:?}");
    }
    assert_eq!(labels, [("shower, zone 1".to_owned(), at, 2.5)]);
}

/// Draws nothing, so only the pin numbers are on the page.
struct NoArt;

impl SymbolArt for NoArt {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        Some(Vec::new())
    }
}

/// The numbers of a multi-pole device stand in two straight rows, each just below its pin, whether
/// its pins store a direction or not (the shipped examples' do not: 3 and 5 stood above the pin,
/// next to the wire numbers).
#[test]
fn the_pin_numbers_of_every_pole_stand_in_line() {
    use novo_core::Direction;
    for stored in [false, true] {
        let mut doc = Document::default();
        let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        let pins: Vec<Pin> = (0..6)
            .map(|i| {
                let (x, y) = (f64::from(i / 2) * 8.0, f64::from(i % 2) * 16.0);
                let pin = Pin::new((i + 1).to_string(), x, y);
                match (stored, i % 2) {
                    (false, _) => pin,
                    (true, 0) => pin.with_direction(Direction::Up),
                    (true, _) => pin.with_direction(Direction::Down),
                }
            })
            .collect();
        let sym = doc
            .transact("sym", |tx| {
                let d = tx.add_device(DeviceTag::parse("-F1")?, "x")?;
                tx.place_symbol(
                    page,
                    "iec/protection/fuse_3p",
                    MPlacement::at(Point::new(40.0, 64.0)),
                    pins,
                    SymbolRole::Device {
                        device: d,
                        main: true,
                    },
                )
            })
            .unwrap()
            .0;
        let mut ps = PageScene::new(doc.project(), page, &NoArt);
        let style = ModelStyle {
            pin_numbers: true,
            ..ModelStyle::default()
        };
        ps.set_style(style, doc.project(), &NoArt);
        let item = ps.scene().get(item_id(sym)).unwrap();
        for i in 0..6_u16 {
            let name = (i + 1).to_string();
            let label = item
                .labels
                .iter()
                .find(|l| l.text == name)
                .unwrap_or_else(|| panic!("pin {name} (stored {stored}) not in {:?}", item.labels));
            let pin = Vec2::new(
                40.0 + f32::from(i / 2) * 8.0,
                64.0 + f32::from(i % 2) * 16.0,
            );
            let off = label.pos - pin;
            assert!(
                (off - Vec2::new(1.2, 0.6)).length() < 1e-3 && label.anchor == Anchor::TopLeft,
                "pin {name} (stored {stored}): {off:?} {:?}",
                label.anchor
            );
        }
    }
}

/// A box whose edge is at the pin and whose own print fills the place just above: the number has
/// no room below the pin and none right above it.
struct BoxUnderPin;

impl SymbolArt for BoxUnderPin {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        let stroke = crate::Stroke::default();
        let across = |y| Shape::line(Vec2::new(-4.0, y), Vec2::new(4.0, y));
        // Lines all the way down the box, and one of print above the pin.
        let lines = [-1.5, 0.0, 1.5, 3.0, 4.5, 6.0].map(across);
        Some(
            lines
                .into_iter()
                .map(|l| Primitive::stroked(l, stroke))
                .collect(),
        )
    }
}

#[test]
fn a_top_pin_with_no_room_below_keeps_its_number_further_up() {
    let mut doc = Document::default();
    let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
    let sym = doc
        .transact("sym", |tx| {
            let d = tx.add_device(DeviceTag::parse("-A1")?, "x")?;
            tx.place_symbol(
                page,
                "iec/box",
                MPlacement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("21", 0.0, 0.0).with_direction(novo_core::Direction::Up)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )
        })
        .unwrap()
        .0;
    let mut ps = PageScene::new(doc.project(), page, &BoxUnderPin);
    let style = ModelStyle {
        pin_numbers: true,
        ..ModelStyle::default()
    };
    ps.set_style(style, doc.project(), &BoxUnderPin);
    let item = ps.scene().get(item_id(sym)).unwrap();
    let number = item.labels.iter().find(|l| l.text == "21");
    let number = number.unwrap_or_else(|| panic!("number lost: {:?}", item.labels));
    assert!(number.pos.y < 100.0 - 0.6 - 1e-3, "{:?}", number.pos);
}

/// A wire drawn later through a part number moves it: the edit does not draw the symbol again,
/// so it is the change next to it that says to place it again.
#[test]
fn a_wire_drawn_through_a_part_number_moves_it() {
    let mut doc = Document::default();
    let (page, _) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(DeviceTag::parse("-B1")?, "Switch")?;
            let part = tx.add_part("", "THERMO-NC-12")?;
            tx.assign_part(device, part)?;
            tx.place_symbol(
                page,
                "iec/no",
                MPlacement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)],
                SymbolRole::Device { device, main: true },
            )?;
            Ok(page)
        })
        .unwrap();
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    ps.style.part_numbers_default = true;
    ps.rebuild(doc.project(), &PlaceholderArt);
    let part = |ps: &PageScene| {
        let labels = ps.scene().iter().flat_map(|(_, i)| &i.labels);
        labels
            .into_iter()
            .find(|l| l.text.replace('\n', "").starts_with("THERMO"))
            .map(Label::bounds)
    };
    let before = part(&ps).expect("the part number is drawn");
    let x = before.center().x;
    let (_, changes) = wire_at(&mut doc, page, x);
    ps.apply(doc.project(), &changes, &PlaceholderArt);
    let after = part(&ps).expect("the part number still has a place");
    assert!(
        after.max.x < x || after.min.x > x,
        "still under the wire at {x}: {after:?}"
    );
}
