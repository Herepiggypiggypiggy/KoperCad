
use super::*;

#[test]
fn rail_strips_use_the_card_width_and_stay_true_to_their_stated_scale() {
    let (aw, band, max) = (166.0, 35.0, RAIL_STRIP_MAX_MM);
    // Short: true size. 400 mm keeps 1:2.5 on one line.
    assert_eq!(rail_strip_plan(150.0, band, aw, max).scale, 1.0);
    let p = rail_strip_plan(400.0, band, aw, max);
    assert_eq!((p.scale, p.windows), (0.4, 1));
    // A 1 000 mm rail was 1:10; in two windows it is 1:5.
    let p = rail_strip_plan(1000.0, band, aw, max);
    assert_eq!((p.scale, p.windows), (0.2, 2));
    assert!(p.window_mm * p.scale <= aw && p.height_mm <= max);
    // Windows cover the whole rail and every plan fits the card or is
    // the smallest scale.
    for len in [120.0, 333.0, 800.0, 1250.0, 2000.0, 3000.0, 6000.0] {
        let p = rail_strip_plan(len, band, aw, max);
        assert!(p.window_mm * p.windows as f64 >= len, "{len}");
        assert!(p.window_mm * p.scale <= aw + 1e-9, "{len}");
        assert!(p.height_mm <= max || p.scale == RAIL_SCALES[RAIL_SCALES.len() - 1]);
    }
}

fn rail_template(length: f64, xs: &[f64]) -> Template {
    Template {
        width: length,
        height: 35.0,
        caption: String::new(),
        origin: String::new(),
        rail: true,
        holes: xs
            .iter()
            .enumerate()
            .map(|(i, x)| novo_layout::workpack::TemplateHole {
                x: *x,
                y: 17.5,
                dia: 5.5,
                no: i + 1,
            })
            .collect(),
        cutout: None,
        clips: Vec::new(),
    }
}

#[test]
fn a_long_rail_strip_labels_hole_positions_and_the_pitch_in_every_window() {
    let t = rail_template(1000.0, &[40.0, 204.0, 368.0, 532.0, 696.0, 860.0]);
    let mut m = Marks::default();
    let strip = rail_strip(&mut m, &t, 22.0, 30.0, 166.0);
    let texts: Vec<&str> = m.texts.iter().map(|t| t.text.as_str()).collect();
    for want in ["40", "204", "368", "532", "696", "860", "164"] {
        assert!(texts.contains(&want), "{want} missing in {texts:?}");
    }
    assert!(texts.iter().any(|t| t.starts_with("rail 0 to ")));
    assert!(texts.iter().any(|t| t.starts_with("rail 830 to ")));
    // The strip stays inside its band of the card.
    assert!(
        strip.bottom <= 30.0 + 4.0 + RAIL_STRIP_MAX_MM + 1.0,
        "{}",
        strip.bottom
    );
    // No window is wider than the card's strip area.
    for (_, shape) in &m.shapes {
        if let MarkShape::Rect { min, max } = shape {
            assert!(max.0 - min.0 <= 166.0 + 1e-6);
        }
    }
}
