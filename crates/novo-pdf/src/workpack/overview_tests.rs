use super::*;

#[test]
fn a_long_step_text_is_wrapped_and_keeps_its_position() {
    let mut p = tests_pack();
    p.overview[0].text = "Cut a 50 mm wide wiring duct to 530 mm and fit it level at x 55, y 250 on the mounting plate of the cabinet".to_owned();
    let m = overview_marks(&p, 0..1, (1, 1));
    let joined: String = m
        .texts
        .iter()
        .filter(|t| t.pos.0 >= 15.0 + 56.0 - 0.01 && t.pos.1 > 28.0)
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("x 55, y 250"), "{joined}");
    assert!(!joined.contains("..."), "{joined}");
}

fn tests_pack() -> Pack {
    tests::sample_pack()
}

#[test]
fn strip_card_prints_length_ferrule_and_a_marker_twice_per_wire() {
    let mut p = tests::pack(3, true);
    let mut g = vec![novo_layout::workpack::WireGroup {
        title: "Power".to_owned(),
        wires: p
            .cards
            .iter()
            .find(|c| c.kind == CardKind::Wires)
            .unwrap()
            .wires
            .clone(),
    }];
    for w in &mut g[0].wires {
        w.ferrule = "1.5 mm2 black, 8 mm".to_owned();
    }
    novo_layout::workpack::add_strip_cards(&mut p, &g);
    let card = p.cards.iter().find(|c| c.kind == CardKind::Strips).unwrap();
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    let words: Vec<&str> = m.texts.iter().map(|t| t.text.as_str()).collect();
    assert!(words.contains(&"EXTRA CARD"), "{words:?}");
    let n = card.wires.len();
    assert_eq!(
        words
            .iter()
            .filter(|w| **w == "1.5 mm2 black, 8 mm")
            .count(),
        n
    );
    let first = &card.wires[0];
    assert!(words.contains(&mm(first.cut_mm).as_str()));
    // The marker text is printed on both sides of the fold line.
    assert_eq!(
        words.iter().filter(|w| **w == first.number).count(),
        // marker twice, plus the number column
        3
    );
    // Three tick boxes per row, plus the footer's.
    let boxes = m
        .shapes
        .iter()
        .filter(|(l, s)| {
            *l == Layer::Table
                && matches!(s, MarkShape::Rect { min, max }
                        if (max.0 - min.0 - 4.6).abs() < 1e-6)
        })
        .count();
    assert_eq!(boxes, 3 * n);
    assert!(strip_note(1).contains("not build steps"));
}

#[test]
fn cut_out_template_axes_carry_a_unit() {
    use novo_layout::workpack::{OpeningJob, OpeningWall, add_opening_cards};
    let mut p = tests_pack();
    add_opening_cards(
        &mut p,
        &[OpeningJob {
            name: "x".into(),
            what: "grille".into(),
            wall: OpeningWall::Door,
            along: 300.0,
            down: Some(200.0),
            width: 150.0,
            height: 100.0,
            size: (600.0, 800.0),
            depth: 250.0,
        }],
    );
    let card = &p.cards[0];
    let m = card_marks(card, &p.cabinet, CARD_Y[0]);
    for want in ["85 mm", "60 mm"] {
        assert!(m.texts.iter().any(|t| t.text == want), "{want}");
    }
    assert!(!m.texts.iter().any(|t| t.text == "85" || t.text == "60"));
    let origin = &card.template.as_ref().unwrap().origin;
    assert!(origin.contains("Frame 170 x 120 mm"), "{origin}");
    // Cut-outs are the first cards and the cover says so.
    assert_eq!(p.cards[0].kind, CardKind::Opening);
    let cover = cover_marks(&p, "Crane", None);
    let words: String = cover.texts.iter().map(|t| format!("{} ", t.text)).collect();
    assert!(words.contains("at the front"), "{words}");
}
