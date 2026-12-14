//! Guard for the live demo example: it is the drawing shown in clips and screenshots, so every wire
//! runs along the grid axes, and everything sits well inside the page border and clear of the title
//! block. The teaching motor starter fails the first check on purpose (its hold branch is diagonal).

use novo_core::Document;

fn build(id: &str) -> Document {
    let spec = novo_examples::all_examples(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )
    .into_iter()
    .find(|s| s.id == id)
    .unwrap_or_else(|| panic!("no example {id}"));
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
    doc
}

fn diagonal_segments(doc: &Document) -> usize {
    let p = doc.project();
    let mut n = 0;
    for w in p.wires() {
        let pts = novo_wiring::geometry::wire_points(p, w.id).expect("wire ends are placed");
        n += pts
            .windows(2)
            .filter(|s| (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6)
            .count();
    }
    n
}

#[test]
fn live_demo_has_right_angle_wires_only() {
    assert_eq!(diagonal_segments(&build("motor-starter-live")), 0);
}

#[test]
fn the_teaching_starter_still_has_its_flaws() {
    // Guard of the guard: the check sees the diagonal wires of the teaching starter, so it would
    // fail the live demo if it ever got one.
    assert!(diagonal_segments(&build("motor-starter")) > 0);
}

#[test]
fn live_demo_keeps_clear_of_the_border_and_title_block() {
    let doc = build("motor-starter-live");
    let p = doc.project();
    // A3 sheet: frame at 10 mm, title block from x 270 and y 250 (millimetres, y down).
    let inside = |x: f64, y: f64| (24.0..=396.0).contains(&x) && (24.0..=244.0).contains(&y);
    for s in p.symbols() {
        let at = s.placement.origin;
        assert!(
            inside(at.x, at.y),
            "{:?} at {:?} is too close to the border",
            s.symbol,
            at
        );
    }
    for w in p.wires() {
        for pt in novo_wiring::geometry::wire_points(p, w.id).unwrap() {
            assert!(
                inside(pt.x, pt.y),
                "a wire point at {pt:?} is too close to the border"
            );
        }
    }
}
