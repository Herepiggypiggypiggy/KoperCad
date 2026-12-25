//! The tag a device shows on a page: short when it has the page's structure,
//! once for the pins of a plug.

use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolId, SymbolRole};

use super::{ModelStyle, PageScene, PlaceholderArt, repeats_pin_tag, symbol_text};

fn pins(
    tx: &mut novo_core::Tx<'_>,
    page: novo_core::PageId,
    device: novo_core::DeviceId,
    key: &str,
    n: u8,
) -> Vec<SymbolId> {
    (0..n)
        .map(|i| {
            tx.place_symbol(
                page,
                key,
                Placement::at(Point::new(10.0 * f64::from(i), 0.0)),
                vec![Pin::new((i + 1).to_string(), 0.0, 0.0)],
                SymbolRole::Device {
                    device,
                    main: false,
                },
            )
            .unwrap()
        })
        .collect()
}

#[test]
fn a_tag_is_short_on_its_own_structure_and_full_elsewhere() {
    let mut doc = Document::default();
    let (page, own, other) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("05")?;
            tx.update::<novo_core::Page>(page, |p| {
                p.structure = DeviceTag::parse("=A1+CAB1").unwrap();
            })?;
            let own = tx.add_device(DeviceTag::parse("=A1+CAB1-XM1")?, "Strip")?;
            let other = tx.add_device(DeviceTag::parse("=B2+CAB2-X1")?, "Plug")?;
            let a = pins(tx, page, own, "iec/connectivity/device_pin", 1)[0];
            let b = pins(tx, page, other, "iec/connectivity/device_pin", 1)[0];
            Ok((page, a, b))
        })
        .unwrap()
        .0;
    let _ = page;
    let p = doc.project();
    let text = |s| symbol_text(p, p.symbol(s).unwrap());
    assert_eq!(text(own).as_deref(), Some("-XM1"));
    assert_eq!(text(other).as_deref(), Some("=B2+CAB2-X1"));
}

#[test]
fn a_page_without_structure_keeps_the_full_tag() {
    let mut doc = Document::default();
    let sym = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("=A1+CAB1-K1")?, "Relay")?;
            Ok(pins(tx, page, d, "iec/coils/relay", 1)[0])
        })
        .unwrap()
        .0;
    let p = doc.project();
    assert_eq!(
        symbol_text(p, p.symbol(sym).unwrap()).as_deref(),
        Some("=A1+CAB1-K1")
    );
}

#[test]
fn the_pins_of_a_plug_show_its_tag_once() {
    for key in ["iec/connectivity/device_pin", "import/box"] {
        let mut doc = Document::default();
        let ids = doc
            .transact("setup", |tx| {
                let page = tx.add_page("1")?;
                let d = tx.add_device(DeviceTag::parse("-X1")?, "Plug")?;
                Ok(pins(tx, page, d, key, 3))
            })
            .unwrap()
            .0;
        let p = doc.project();
        let repeats: Vec<bool> = ids
            .iter()
            .map(|&s| repeats_pin_tag(p, p.symbol(s).unwrap()))
            .collect();
        assert_eq!(repeats, [false, true, true], "{key}");
    }
}

#[test]
fn other_symbols_of_a_device_keep_their_tag_each() {
    // Two different symbols of a device, and two contacts far apart, keep a
    // tag each.
    let mut doc = Document::default();
    let ids = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("-K1")?, "Relay")?;
            let mut ids = pins(tx, page, d, "iec/contacts/no", 1);
            ids.extend(pins(tx, page, d, "iec/contacts/nc", 1));
            let role = SymbolRole::Device {
                device: d,
                main: false,
            };
            ids.push(tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(200.0, 0.0)),
                vec![Pin::new("13", 0.0, 0.0)],
                role,
            )?);
            Ok(ids)
        })
        .unwrap()
        .0;
    let p = doc.project();
    assert!(
        ids.iter()
            .all(|&s| !repeats_pin_tag(p, p.symbol(s).unwrap()))
    );
}

/// Three contacts of one device in a row, placed in this x order.
fn contact_row(xs: [f64; 3]) -> (Document, novo_core::PageId, Vec<SymbolId>) {
    let mut doc = Document::default();
    let (page, ids) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("-K12")?, "Contactor")?;
            let role = SymbolRole::Device {
                device: d,
                main: false,
            };
            let ids = xs
                .iter()
                .map(|&x| {
                    tx.place_symbol(
                        page,
                        "iec/contacts/no",
                        Placement::at(Point::new(x, 50.0)),
                        vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 16.0)],
                        role.clone(),
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>();
            Ok((page, ids))
        })
        .unwrap()
        .0;
    (doc, page, ids)
}

#[test]
fn the_contacts_of_a_row_show_the_tag_once_on_the_leftmost_whatever_the_order() {
    let (doc, _, ids) = contact_row([24.0, 0.0, 12.0]);
    let p = doc.project();
    let repeats: Vec<bool> = ids
        .iter()
        .map(|&s| repeats_pin_tag(p, p.symbol(s).unwrap()))
        .collect();
    assert_eq!(repeats, [true, false, true]);
}

/// F15-1, R3-5: two contacts of one device 16 mm apart or more (the hold-in contact
/// and the lamp contact on another branch) are not one row: each shows its tag.
#[test]
fn contacts_of_one_device_on_separate_branches_keep_a_tag_each() {
    let (doc, _, ids) = contact_row([0.0, 16.0, 40.0]);
    let p = doc.project();
    let repeats: Vec<bool> = ids
        .iter()
        .map(|&s| repeats_pin_tag(p, p.symbol(s).unwrap()))
        .collect();
    assert_eq!(repeats, [false, false, false]);
}

#[test]
fn the_notes_of_a_row_sit_alike_whichever_pole_shows_the_tag() {
    use super::PlaceholderArt;
    for xs in [[0.0, 12.0, 24.0], [24.0, 12.0, 0.0], [12.0, 24.0, 0.0]] {
        let (doc, page, ids) = contact_row(xs);
        let mut ps = super::PageScene::new(doc.project(), page, &PlaceholderArt);
        let notes: Vec<_> = ids
            .iter()
            .map(|&s| super::SymbolNote {
                symbol: s,
                lines: vec!["1.5".into()],
                warning: false,
                anchor: super::NoteAnchor::Right,
                rows: Vec::new(),
                density: Default::default(),
                fade: Default::default(),
            })
            .collect();
        ps.set_notes(doc.project(), notes, &PlaceholderArt);
        let rel: Vec<(f32, f32)> = ids
            .iter()
            .zip(xs)
            .map(|(&s, x)| {
                let l = ps
                    .scene()
                    .get(super::item_id(s))
                    .unwrap()
                    .labels
                    .last()
                    .unwrap()
                    .clone();
                (l.pos.x - x as f32, l.pos.y)
            })
            .collect();
        assert!(
            rel.iter().all(|r| *r == rel[0]),
            "{xs:?}: notes at {rel:?} are not at one place relative to their poles"
        );
    }
}

#[test]
fn the_single_poles_of_one_device_in_a_row_show_its_tag_once() {
    let mut doc = Document::default();
    let (near, far) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("1")?;
            let d = tx.add_device(DeviceTag::parse("-Q1")?, "Contactor")?;
            let near = pins(tx, page, d, "iec/contactors/main_1p", 3);
            // A second set of poles a page away from the first.
            let role = SymbolRole::Device {
                device: d,
                main: false,
            };
            let far = tx.place_symbol(
                page,
                "iec/contactors/main_1p",
                Placement::at(Point::new(200.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                role,
            )?;
            Ok((near, far))
        })
        .unwrap()
        .0;
    let p = doc.project();
    let repeats = |s: SymbolId| repeats_pin_tag(p, p.symbol(s).unwrap());
    assert_eq!(
        near.iter().map(|&s| repeats(s)).collect::<Vec<_>>(),
        [false, true, true]
    );
    assert!(!repeats(far), "poles far apart keep a tag each");
}

#[test]
fn a_part_number_follows_the_default_unless_the_device_chooses() {
    use novo_core::Value;
    let mut doc = Document::default();
    let (device, syms) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("05")?;
            let dev = tx.add_device(DeviceTag::parse("-Q1")?, "Breaker")?;
            let syms = pins(tx, page, dev, "iec/connectivity/device_pin", 2);
            let part = tx.add_part("Siemens", "3RT2015-1BB41")?;
            tx.assign_part(dev, part)?;
            Ok((dev, syms))
        })
        .unwrap()
        .0;
    let p = doc.project();
    assert_eq!(
        p.part_number_text(device).as_deref(),
        Some("Siemens 3RT2015-1BB41")
    );
    // The second pin symbol only repeats the tag, so the first carries it.
    assert_eq!(super::part_number_symbol(p, device), Some(syms[0]));
    let lines = |p: &novo_core::Project, default| {
        syms.iter()
            .map(|s| super::part_number_lines(p, p.symbol(*s).unwrap(), default))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines(p, true),
        vec![Some(vec!["Siemens 3RT2015-1BB41".to_owned()]), None]
    );
    assert_eq!(lines(p, false), vec![None, None]);
    doc.transact("off", |tx| {
        tx.set_property(device, super::SHOW_PART_KEY, Some(Value::Bool(false)))
    })
    .unwrap();
    assert_eq!(lines(doc.project(), true), vec![None, None]);
    doc.transact("on", |tx| {
        tx.set_property(device, super::SHOW_PART_KEY, Some(Value::Bool(true)))
    })
    .unwrap();
    assert!(lines(doc.project(), false)[0].is_some());
}

#[test]
fn a_long_part_number_wraps_on_dashes_into_two_or_three_lines() {
    use super::notes::wrap_lines;
    let text = "CONTACTOR-9A-24VDC-MIRROR";
    assert_eq!(
        wrap_lines(text, 2).as_deref(),
        Some("CONTACTOR-9A-\n24VDC-MIRROR")
    );
    assert_eq!(
        wrap_lines(text, 3).as_deref(),
        Some("CONTACTOR-\n9A-24VDC-\nMIRROR")
    );
    assert_eq!(wrap_lines("3NW7033", 2), None);
    assert_eq!(
        wrap_lines("Siemens/3SU1100", 2).as_deref(),
        Some("Siemens/\n3SU1100")
    );
}

#[test]
fn a_description_is_written_once_when_the_device_asks_for_it() {
    use novo_core::Value;
    let mut doc = Document::default();
    let (device, syms) = doc
        .transact("setup", |tx| {
            let page = tx.add_page("05")?;
            let dev = tx.add_device(
                DeviceTag::parse("-M1")?,
                "Circulation pump of the heating circuit",
            )?;
            Ok((dev, pins(tx, page, dev, "iec/connectivity/device_pin", 2)))
        })
        .unwrap()
        .0;
    let lines = |p: &novo_core::Project| {
        syms.iter()
            .map(|s| super::description_lines(p, p.symbol(*s).unwrap(), None))
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(doc.project()), vec![Vec::<String>::new(); 2]);
    assert!(super::drawing_texts(doc.project()).is_empty());
    doc.transact("on", |tx| {
        tx.set_property(device, super::SHOW_DESCRIPTION_KEY, Some(Value::Bool(true)))
    })
    .unwrap();
    let words = ["Circulation pump of the", "heating circuit"].map(str::to_owned);
    assert_eq!(lines(doc.project()), vec![words.to_vec(), Vec::new()]);
    assert_eq!(
        super::drawing_texts(doc.project()),
        ["Circulation pump of the heating circuit"],
        "it can be translated"
    );
}

#[test]
fn a_text_for_the_screen_only_is_not_on_paper() {
    use novo_core::{TextContent, TextPlacement, Value};
    let mut doc = Document::default();
    let ((page, note, printed), _) = doc
        .transact("draw", |tx| {
            let page = tx.add_page("1")?;
            let words = |text: &str| TextContent::Literal { text: text.into() };
            let at = |y| TextPlacement {
                offset: Point::new(40.0, y),
                ..TextPlacement::default()
            };
            let note = tx.add_text(page, words("Ask the customer"), at(40.0), None)?;
            tx.update::<novo_core::Text>(note, |t| {
                let key = novo_symbols::page_shape::SCREEN_ONLY_KEY;
                t.properties.insert(key.into(), Value::Bool(true));
            })?;
            Ok((
                page,
                note,
                tx.add_text(page, words("Main supply"), at(60.0), None)?,
            ))
        })
        .unwrap();
    let shown = |paper: bool| {
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let style = ModelStyle {
            paper,
            ..ModelStyle::default()
        };
        scene.set_style(style, doc.project(), &PlaceholderArt);
        [note, printed].map(|id| scene.scene().get(super::item_id(id)).is_some())
    };
    assert_eq!(shown(false), [true, true]);
    assert_eq!(shown(true), [false, true]);
}

#[test]
fn a_qr_code_is_drawn_square_and_an_empty_one_is_not_on_paper() {
    use novo_core::{TextContent, TextPlacement, Value};
    use novo_symbols::page_shape::{PageShape, SHAPE_KEY, ShapeKind};
    let mut doc = Document::default();
    let ((page, codes), _) = doc
        .transact("draw", |tx| {
            let page = tx.add_page("1")?;
            let mut codes = Vec::new();
            for (words, x) in [("https://example.org/a1", 100.0), ("", 200.0)] {
                let at = TextPlacement {
                    offset: Point::new(x, 100.0),
                    ..TextPlacement::default()
                };
                let id =
                    tx.add_text(page, TextContent::Literal { text: words.into() }, at, None)?;
                tx.update::<novo_core::Text>(id, |t| {
                    // Drawn up and to the left.
                    let shape = PageShape::new(ShapeKind::Qr, [-30.0, -30.0]);
                    t.properties
                        .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
                })?;
                codes.push(id);
            }
            Ok((page, codes))
        })
        .unwrap();
    let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
    let key = |n: usize| super::item_id(codes[n]);
    let full = scene.scene().get(key(0)).unwrap();
    assert!(full.primitives.len() > 100 && full.labels.is_empty());
    let area = full.primitives[0].shape.bounds();
    assert_eq!((area.min.x, area.max.y), (70.0, 100.0));
    assert!(full.primitives[1..].iter().all(|p| {
        let b = p.shape.bounds();
        b.min.x > 73.0 && b.max.x < 97.0
    }));
    assert_eq!(scene.scene().get(key(1)).unwrap().labels.len(), 1);
    let style = ModelStyle {
        paper: true,
        ..ModelStyle::default()
    };
    scene.set_style(style, doc.project(), &PlaceholderArt);
    let empty = scene.scene().get(key(1)).map_or(0, |i| i.primitives.len());
    assert_eq!(empty, 0);
}

#[test]
fn a_dimension_shows_its_distance_and_stays_upright_when_turned() {
    use novo_core::{Rotation, TextContent, TextPlacement, Value};
    use novo_symbols::page_shape::{PageShape, SHAPE_KEY, ShapeKind};
    let mut doc = Document::default();
    let ((page, ids), _) = doc
        .transact("draw", |tx| {
            let page = tx.add_page("1")?;
            let mut ids = Vec::new();
            for (words, rotation) in [("", Rotation::R0), ("rail", Rotation::R90)] {
                let at = TextPlacement {
                    offset: Point::new(100.0, 100.0),
                    rotation,
                    ..TextPlacement::default()
                };
                let id =
                    tx.add_text(page, TextContent::Literal { text: words.into() }, at, None)?;
                tx.update::<novo_core::Text>(id, |t| {
                    let shape = PageShape::new(ShapeKind::Dimension, [60.0, 0.0]);
                    t.properties
                        .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
                })?;
                ids.push(id);
            }
            Ok((page, ids))
        })
        .unwrap();
    let scene = PageScene::new(doc.project(), page, &PlaceholderArt);
    let label = |n: usize| &scene.scene().get(super::item_id(ids[n])).unwrap().labels[0];
    assert_eq!((label(0).text.as_str(), label(0).rotation), ("60", 0.0));
    assert_eq!((label(0).pos.x, label(0).pos.y), (130.0, 91.0));
    // Turned it goes up from the point, and the number reads from bottom to top beside it.
    assert_eq!(label(1).text, "60 rail");
    assert!((label(1).rotation + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!((label(1).pos.x, label(1).pos.y), (91.0, 70.0));
}
