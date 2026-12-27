use super::*;
use novo_layout::drill::{DeviceFeatures, Hole, Surface};
use novo_layout::state::CabinetLayout;
use novo_layout::workpack::{WireCut, WireGroup, build};
use novo_layout::{Margins, Placement, Plate, Rail, Size};

pub(super) fn sample_pack() -> Pack {
    pack(3, false)
}

pub(super) fn pack(wires: usize, long_text: bool) -> Pack {
    let mut l = CabinetLayout::new(Plate {
        width: 800.0,
        height: 600.0,
        margin: 10.0,
    });
    l.rails = vec![Rail {
        id: 1,
        x: 50.0,
        y: 100.0,
        length: 1900.0,
        vertical: false,
    }];
    let mk = |id: u64, x: f64, rail: Option<u64>| Placement {
        id,
        x,
        y: 100.0,
        rotated: false,
        size: Size {
            width: 45.0,
            height: 90.0,
            guessed: false,
        },
        clearance: None,
        margins: Margins::default(),
        rail,
    };
    l.placements = vec![mk(1, 100.0, Some(1)), mk(2, 300.0, None)];
    let holes = (0..12)
        .map(|i| Hole {
            dx: 3.0 + i as f64,
            dy: 5.0,
            dia: 4.5,
        })
        .collect();
    let f = vec![DeviceFeatures {
        id: 2,
        label: "-Q2".into(),
        surface: Surface::Plate,
        holes,
        cutout: None,
        problems: Vec::new(),
    }];
    let from = if long_text {
        "=A1+CAB1-X1:1234567890123456789012345678901234567890"
    } else {
        "-Q1:1"
    };
    let g = vec![WireGroup {
        title: "Power".into(),
        wires: (0..wires)
            .map(|i| WireCut {
                number: format!("W{i}"),
                from: from.into(),
                to: "-Q2:2".into(),
                cut_mm: 250.0 + i as f64,
                kind: "1.5 mm2 black".into(),
                estimated: false,
                end_mm: Some(10.0),
                fitting: "ferrule",
                part: None,
                strip_from_mm: Some(10.0),
                strip_to_mm: Some(10.0),
                strip_basis: "typical",
                ferrule: String::new(),
            })
            .collect(),
    }];
    build("+CAB1", &l, &f, &|id| format!("-Q{id}"), &g)
}

fn inside(m: &Marks, y0: f64) -> Vec<String> {
    let (x1, y1) = (CARD_X + CARD_W, y0 + CARD_H);
    let mut bad = Vec::new();
    for t in &m.texts {
        let (x, y) = t.pos;
        if x < CARD_X || x > x1 || y < y0 || y > y1 {
            bad.push(format!("text {:?} at {x:.1},{y:.1}", t.text));
        }
    }
    for (_, s) in &m.shapes {
        let pts = match *s {
            MarkShape::Line { a, b } => vec![a, b],
            MarkShape::Rect { min, max } => vec![min, max],
            MarkShape::Circle { centre, .. } => vec![centre],
        };
        for (x, y) in pts {
            if x < CARD_X - 0.01 || x > x1 + 0.01 || y < y0 - 0.01 || y > y1 + 0.01 {
                bad.push(format!("shape at {x:.1},{y:.1}"));
            }
        }
    }
    bad
}

#[test]
fn every_card_stays_inside_its_half_page() {
    for (wires, long) in [(3, false), (20, true)] {
        let p = pack(wires, long);
        assert!(!p.cards.is_empty());
        for card in &p.cards {
            for y0 in CARD_Y {
                let m = card_marks(card, &p.cabinet, y0);
                let bad = inside(&m, y0);
                assert!(
                    bad.is_empty(),
                    "{} {}: {bad:?}",
                    card.mark,
                    card.steps_text()
                );
            }
        }
    }
}

#[test]
fn opening_cards_stay_inside_their_half_page() {
    use novo_layout::workpack::{OpeningJob, OpeningWall, add_opening_cards};
    let job = |wall, w: f64, h: f64| OpeningJob {
        name: "x".into(),
        what: "filter fan".into(),
        wall,
        along: 300.0,
        down: Some(200.0),
        width: w,
        height: h,
        size: (600.0, 800.0),
        depth: 250.0,
    };
    let mut p = pack(0, false);
    add_opening_cards(
        &mut p,
        &[
            job(OpeningWall::Door, 120.0, 120.0),
            job(OpeningWall::Door, 400.0, 60.0),
            job(OpeningWall::Left, 500.0, 200.0),
            job(OpeningWall::Top, 250.0, 120.0),
        ],
    );
    let cards: Vec<&Card> = p
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Opening)
        .collect();
    assert_eq!(cards.len(), 4);
    // The cover and every tick-off page say the cut-outs come first.
    let cover = cover_marks(&p, "Crane", None);
    let words: String = cover.texts.iter().map(|t| format!("{} ", t.text)).collect();
    assert!(words.contains("4 cut-out cards"), "{words}");
    assert!(words.contains("FIRST"), "{words}");
    let sheet = overview_marks(&p, 0..p.overview.len().min(5), (1, 1));
    assert!(
        sheet
            .texts
            .iter()
            .any(|t| t.text.contains("4 CUT-OUT cards"))
    );
    for card in cards {
        for y0 in CARD_Y {
            let m = card_marks(card, &p.cabinet, y0);
            let bad = inside(&m, y0);
            assert!(bad.is_empty(), "{}: {bad:?}", card.mark);
            assert!(m.texts.iter().any(|t| t.text == "CUT-OUT"));
            // Nothing of the card is cut off with dots.
            assert!(
                !m.texts.iter().any(|t| t.text.ends_with("...")),
                "{}: {:?}",
                card.mark,
                m.texts
                    .iter()
                    .filter(|t| t.text.ends_with("..."))
                    .map(|t| &t.text)
                    .collect::<Vec<_>>()
            );
            assert!(!m.texts.iter().any(|t| t.text.starts_with("CARD STEP")));
        }
    }
}

fn rail_pack(rail_len: f64, xs: &[f64]) -> Pack {
    let mut l = CabinetLayout::new(Plate {
        width: 800.0,
        height: 600.0,
        margin: 10.0,
    });
    l.rails = vec![Rail {
        id: 1,
        x: 50.0,
        y: 100.0,
        length: rail_len,
        vertical: false,
    }];
    l.placements = xs
        .iter()
        .enumerate()
        .map(|(i, x)| Placement {
            id: i as u64 + 1,
            x: *x,
            y: 100.0,
            rotated: false,
            size: Size {
                width: 45.0,
                height: 90.0,
                guessed: false,
            },
            clearance: None,
            margins: Margins::default(),
            rail: Some(1),
        })
        .collect();
    build("+CAB1", &l, &[], &|id| format!("=A1+CAB1-K{id}"), &[])
}

#[test]
fn clipped_devices_are_boxes_on_the_rail_strip_as_wide_as_the_device() {
    // 300 mm rail at 1:2 (150 x 17.5 on paper): a 45 mm device is 22.5 mm wide.
    let p = rail_pack(300.0, &[60.0, 200.0]);
    let card = &p.cards[0];
    let t = card.template.as_ref().unwrap();
    let s = template_scale(t.width, t.height, CARD_W - 24.0, t.height);
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    let boxes: Vec<f64> = m
        .shapes
        .iter()
        .filter_map(|(layer, sh)| match (layer, sh) {
            (Layer::Devices, MarkShape::Rect { min, max })
                if (max.1 - min.1) < t.height * s && (max.1 - min.1) > 1.0 =>
            {
                Some(max.0 - min.0)
            }
            _ => None,
        })
        .collect();
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    assert!(
        boxes.iter().all(|w| (w - 45.0 * s).abs() < 1e-6),
        "{boxes:?}"
    );
    // The designation is on the box, K1 and K2 of =A1+CAB1-Kn.
    for k in ["K1", "K2"] {
        assert!(m.texts.iter().any(|t| t.text == k), "{k}");
    }
    assert!(inside(&m, CARD_Y[0]).is_empty());
}

/// `RAIL_DUMP=/tmp/rail.pdf cargo test -p novo-pdf --lib rail_dump` writes a
/// 1 000 mm rail card to look at.
#[test]
fn rail_dump() {
    if let Ok(path) = std::env::var("RAIL_DUMP") {
        let p = rail_pack(1000.0, &[60.0, 200.0, 340.0, 480.0, 620.0, 760.0]);
        std::fs::write(path, export_card_pdf(&p, 0, "Demo").unwrap()).unwrap();
    }
}

#[test]
fn a_rail_card_with_six_clipped_devices_prints_all_six_positions() {
    let xs = [60.0, 200.0, 340.0, 480.0, 620.0, 760.0];
    let p = rail_pack(1000.0, &xs);
    let m = card_marks(&p.cards[0], &p.cabinet, CARD_Y[0]);
    let all: String = m
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    // Rail starts at x 50: the devices sit 10, 150, 290, 430, 570 and 710 mm along it.
    for (k, at) in (1..=6).zip([10, 150, 290, 430, 570, 710]) {
        assert!(
            all.contains(&format!("K{k} at {at}")),
            "K{k} at {at} missing in {all}"
        );
    }
    assert!(!all.contains("more lines"), "{all}");
    assert!(inside(&m, CARD_Y[0]).is_empty());
}

#[test]
fn a_box_too_narrow_for_its_label_keeps_only_its_outline() {
    // 6000 mm rail at 1:20: a 45 mm device is 2.25 mm wide.
    let p = rail_pack(6000.0, &[60.0]);
    let m = card_marks(&p.cards[0], &p.cabinet, CARD_Y[0]);
    assert!(!m.texts.iter().any(|t| t.text == "K1"));
    assert!(m.shapes.iter().any(|(l, _)| *l == Layer::Devices));
}

#[test]
fn a_wire_sharing_its_number_shows_which_of_them_it_is_under_the_number() {
    let mut p = pack(9, true);
    let card = p
        .cards
        .iter_mut()
        .find(|c| c.kind == CardKind::Wires)
        .unwrap();
    card.wires[0].part = Some((1, 2));
    card.wires[1].part = Some((2, 2));
    let card = p.cards.iter().find(|c| c.kind == CardKind::Wires).unwrap();
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    let parts: Vec<_> = m
        .texts
        .iter()
        .filter(|t| t.text.ends_with(" of 2"))
        .collect();
    assert_eq!(parts.len(), 2);
    let number = m
        .texts
        .iter()
        .find(|t| t.text == card.wires[0].number)
        .unwrap();
    // Under its own wire number, at the same left edge.
    assert_eq!(parts[0].pos.0, number.pos.0);
    assert!(parts[0].pos.1 > number.pos.1);
    assert!(inside(&m, CARD_Y[0]).is_empty());
}

#[test]
fn a_strip_text_for_two_different_ends_keeps_its_source_word() {
    let mut p = pack(9, true);
    let card = p
        .cards
        .iter_mut()
        .find(|c| c.kind == CardKind::Wires)
        .unwrap();
    card.wires[0].strip_from_mm = Some(8.0);
    card.wires[0].strip_to_mm = Some(12.5);
    let card = p.cards.iter().find(|c| c.kind == CardKind::Wires).unwrap();
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    assert!(
        m.texts.iter().any(|t| t.text == "strip 8/12.5 mm typ."),
        "{:?}",
        m.texts
            .iter()
            .filter(|t| t.text.starts_with("strip"))
            .collect::<Vec<_>>()
    );
    assert!(inside(&m, CARD_Y[0]).is_empty());
}

#[test]
fn the_note_of_a_two_metre_duct_stays_inside_its_card() {
    let mut p = pack(0, false);
    let mut card = p.cards[0].clone();
    card.kind = CardKind::Duct;
    card.template = None;
    card.notes = vec![
        "The duct is placed from the layout.".into(),
        novo_layout::workpack::duct_fixing_note(2000.0),
    ];
    p.cards = vec![card];
    let m = card_marks(&p.cards[0], &p.cabinet, CARD_Y[0]);
    assert!(
        m.texts
            .iter()
            .any(|t| t.text.contains("Fixing (a planning rule"))
    );
    assert!(
        inside(&m, CARD_Y[0]).is_empty(),
        "{:?}",
        inside(&m, CARD_Y[0])
    );
}

#[test]
fn a_label_card_prints_its_stock_and_note_inside_the_card() {
    let mut p = pack(0, false);
    let mut card = p.cards[0].clone();
    card.kind = CardKind::Labels;
    card.labels = (0..12).map(|i| format!("=A1+CAB-K{i}")).collect();
    card.tools = vec![
        "Labels printed on A4 3x8, 70 x 37 mm (Bench output > Labels tab sets the stock)".into(),
    ];
    card.notes = vec!["The label text is the device tag. Print at 100 %, no page scaling.".into()];
    p.cards = vec![card];
    let m = card_marks(&p.cards[0], &p.cabinet, CARD_Y[0]);
    for want in ["Labels printed on A4 3x8", "Print at 100 %"] {
        assert!(m.texts.iter().any(|t| t.text.contains(want)), "{want}");
    }
    assert!(
        inside(&m, CARD_Y[0]).is_empty(),
        "{:?}",
        inside(&m, CARD_Y[0])
    );
}

#[test]
fn outside_the_plate_wires_get_cards_named_on_the_cover_and_the_tick_off_sheet() {
    use novo_layout::workpack::add_outside_wire_cards;
    let mut p = pack(0, false);
    let wires = pack(9, true)
        .cards
        .iter()
        .find(|c| c.kind == CardKind::Wires)
        .unwrap()
        .wires
        .clone();
    add_outside_wire_cards(&mut p, wires.clone());
    let cards: Vec<&Card> = p
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Outside)
        .collect();
    assert_eq!(
        cards.iter().map(|c| c.wires.len()).sum::<usize>(),
        wires.len()
    );
    let cover = cover_marks(&p, "Crane", None);
    let words: String = cover.texts.iter().map(|t| format!("{} ", t.text)).collect();
    assert!(words.contains("Wires outside the plate"), "{words}");
    let sheet = overview_marks(&p, 0..p.overview.len().min(5), (1, 1));
    assert!(
        sheet
            .texts
            .iter()
            .any(|t| t.text.contains("Wires outside the plate"))
    );
    for card in cards {
        for y0 in CARD_Y {
            let m = card_marks(card, &p.cabinet, y0);
            assert!(inside(&m, y0).is_empty(), "{:?}", inside(&m, y0));
            assert!(m.texts.iter().any(|t| t.text == "EXTRA CARD"));
            assert!(m.texts.iter().any(|t| t.text == "Wires outside the plate"));
            assert!(!m.texts.iter().any(|t| t.text.starts_with("CARD STEP")));
            // The same table as a wire card: a row per wire.
            assert!(m.texts.iter().any(|t| t.text == "Per end"));
        }
    }
}

#[test]
fn a_wire_card_shows_each_wires_end_allowance_inside_its_columns() {
    let p = pack(9, true);
    let card = p.cards.iter().find(|c| c.kind == CardKind::Wires).unwrap();
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    assert!(m.texts.iter().any(|t| t.text == "Per end"));
    let ends: Vec<_> = m
        .texts
        .iter()
        .filter(|t| t.text == "10 mm ferrule")
        .collect();
    assert_eq!(ends.len(), card.wires.len());
    // The size column ends before the allowance column starts.
    let kinds: Vec<_> = m
        .texts
        .iter()
        .filter(|t| t.text.starts_with("1.5 mm2"))
        .collect();
    assert_eq!(kinds.len(), card.wires.len());
    assert!(kinds[0].pos.0 < ends[0].pos.0);
    assert!(inside(&m, CARD_Y[0]).is_empty());
    // The strip length sits under the allowance, one per wire, inside the card.
    let strips: Vec<_> = m
        .texts
        .iter()
        .filter(|t| t.text == "strip 10 mm typ.")
        .collect();
    assert_eq!(strips.len(), card.wires.len());
    assert!(strips[0].pos.1 > ends[0].pos.1);
    assert_eq!(strips[0].pos.0, ends[0].pos.0);
}

#[test]
fn a_long_wire_size_and_colour_is_not_cut_off_by_the_end_column() {
    let mut p = pack(3, false);
    let card = p
        .cards
        .iter_mut()
        .find(|c| c.kind == CardKind::Wires)
        .unwrap();
    card.wires[0].kind = "2.5 mm2 green/yellow".into();
    card.wires[1].end_mm = None;
    let m = card_marks(card, "+CAB1", CARD_Y[0]);
    assert!(m.texts.iter().any(|t| t.text == "2.5 mm2 green/yellow"));
    // No allowance in the cut list: an empty cell, never "0".
    let ends = m
        .texts
        .iter()
        .filter(|t| t.text.ends_with("ferrule") || t.text == "0 mm")
        .count();
    assert_eq!(ends, card.wires.len() - 1);
}

#[test]
fn a_scaled_templates_hint_stays_clear_of_its_dimension_labels() {
    use novo_layout::workpack::{OpeningJob, OpeningWall, add_opening_cards};
    let mut p = pack(0, false);
    add_opening_cards(
        &mut p,
        &[OpeningJob {
            name: "x".into(),
            what: "grille".into(),
            wall: OpeningWall::Door,
            along: 300.0,
            down: Some(200.0),
            width: 60.0,
            height: 60.0,
            size: (600.0, 800.0),
            depth: 250.0,
        }],
    );
    let card = p.cards.first().unwrap();
    assert_eq!(card.kind, CardKind::Opening);
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    let hint = m
        .texts
        .iter()
        .find(|t| t.text.contains("Measure from the list"))
        .expect("hint");
    // Labels above the frame: the numeric ones in the block column.
    let labels: Vec<_> = m
        .texts
        .iter()
        .filter(|t| {
            t.pos.0 > CARD_X + BLOCK_X
                && t.text.trim_end_matches(" mm").parse::<f64>().is_ok()
                && t.pos.1 < hint.pos.1 + 10.0
        })
        .collect();
    assert!(!labels.is_empty());
    for l in labels {
        assert!(
            l.pos.1 >= hint.pos.1 + 2.4,
            "{} at {} hint at {}",
            l.text,
            l.pos.1,
            hint.pos.1
        );
    }
}

#[test]
fn wiring_opening_cards_stay_inside_their_half_page() {
    use novo_layout::openings::{Opening, OpeningShape};
    use novo_layout::workpack::add_wiring_opening_cards;
    let mut l = CabinetLayout::new(Plate {
        width: 800.0,
        height: 600.0,
        margin: 10.0,
    });
    l.surface_sizes.insert("door".into(), (600.0, 800.0));
    let mk = |shape, surface: &str| Opening {
        name: "cable entry".into(),
        surface: surface.into(),
        shape,
        x: 300.0,
        y: 200.0,
        keep: 5.0,
        exit: None,
        carries: Vec::new(),
    };
    l.openings = vec![
        mk(OpeningShape::Round { dia: 25.0 }, "plate"),
        mk(OpeningShape::Rect { w: 300.0, h: 40.0 }, "door"),
    ];
    let mut p = pack(0, false);
    add_wiring_opening_cards(&mut p, &l);
    for card in p.cards.iter().filter(|c| c.kind == CardKind::Opening) {
        for y0 in CARD_Y {
            let m = card_marks(card, &p.cabinet, y0);
            let bad = inside(&m, y0);
            assert!(bad.is_empty(), "{}: {bad:?}", card.mark);
            assert!(
                !m.texts.iter().any(|t| t.text.ends_with("...")),
                "{}",
                card.mark
            );
        }
    }
}

#[test]
fn card_text_does_not_run_past_the_right_edge() {
    let p = pack(20, true);
    let right = CARD_X + CARD_W;
    for card in &p.cards {
        let m = card_marks(card, &p.cabinet, CARD_Y[0]);
        for t in m.texts.iter().filter(|t| t.h == HAlign::Left) {
            let w = t.text.chars().count() as f64 * t.height * 0.5;
            assert!(
                t.pos.0 + w <= right + 0.5,
                "{} {:?} ends at {:.1}",
                card.mark,
                t.text,
                t.pos.0 + w
            );
        }
    }
}

#[test]
fn scale_is_one_when_it_fits_and_a_stated_fraction_when_not() {
    assert_eq!(template_scale(45.0, 90.0, 94.0, 100.0), 1.0);
    assert_eq!(template_scale(400.0, 35.0, 166.0, 35.0), 1.0 / 2.5);
    assert_eq!(template_scale(1900.0, 35.0, 166.0, 35.0), 1.0 / 20.0);
    // Nothing fits: the smallest stated scale, never an unstated one.
    assert_eq!(template_scale(1.0e6, 35.0, 166.0, 35.0), 1.0 / 50.0);
    assert!(scale_text(1.0).contains("true size"));
    assert!(scale_text(1.0 / 2.5).contains("1:2.5"));
    assert!(scale_text(0.4).contains("NOT true size"));
}
