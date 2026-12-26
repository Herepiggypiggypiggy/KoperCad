//! The page "Emergency stop, reset and start" of every station stays inside the frame of its A3
//! sheet and clear of the title block, for every pump arrangement and every shipped example
//! (walk B, PW-B-197).

use novo_core::{Document, Point};
use novo_examples::lineup::{Control, PumpStationInput, pump_station};
use novo_examples::pumping::duty::Scheme;

/// What lies outside the frame (10 mm in) or in the title block (from x 270, y 250).
fn misplaced(doc: &Document) -> (usize, Vec<String>) {
    let lib = novo_symbols::Library::builtin().unwrap();
    let p = doc.project();
    let ok = |a: Point, b: Point| {
        a.x >= 10.0 && a.y >= 10.0 && b.x <= 410.0 && b.y <= 285.0 && (b.x <= 270.0 || b.y <= 250.0)
    };
    let mut bad = Vec::new();
    let mut seen = 0;
    for page in p.pages() {
        if page.title != "Emergency stop, reset and start" {
            continue;
        }
        seen += 1;
        for s in p.symbols().filter(|s| s.page == page.id) {
            let (min, max) = lib.get(&s.symbol.0).expect("known symbol").bounds();
            let at = [
                [min[0], min[1]],
                [max[0], max[1]],
                [min[0], max[1]],
                [max[0], min[1]],
            ]
            .map(|c| s.placement.apply(Point::new(c[0], c[1])));
            let low = at
                .iter()
                .fold(at[0], |m, c| Point::new(m.x.min(c.x), m.y.min(c.y)));
            let high = at
                .iter()
                .fold(at[0], |m, c| Point::new(m.x.max(c.x), m.y.max(c.y)));
            if !ok(low, high) {
                bad.push(format!("{:?} from {low:?} to {high:?}", s.symbol));
            }
        }
        for w in p.wires().filter(|w| w.page == page.id) {
            for pt in novo_wiring::geometry::wire_points(p, w.id).expect("routed") {
                if !ok(pt, pt) {
                    bad.push(format!("wire at {pt:?}"));
                }
            }
        }
    }
    (seen, bad)
}

#[test]
fn every_pump_arrangement_keeps_the_start_page_inside_the_sheet() {
    let pressure = Control::Pressure {
        cut_in_bar: 3.0,
        cut_out_bar: 4.5,
    };
    for (duty, standby) in [(1, 1), (2, 1), (3, 1), (2, 2)] {
        for control in [Control::Level, pressure] {
            let input = PumpStationInput {
                scheme: Scheme { duty, standby },
                control,
                ..PumpStationInput::default()
            };
            let spec = pump_station(&input).unwrap().texts.parse().unwrap();
            let mut doc = Document::default();
            novo_examples::build::build_spec(&mut doc, &spec).unwrap();
            assert_eq!(
                misplaced(&doc),
                (1, Vec::new()),
                "{duty}+{standby} {control:?}"
            );
        }
    }
}

#[test]
fn every_shipped_example_keeps_the_start_page_inside_the_sheet() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut seen, mut bad) = (0, Vec::new());
    for spec in novo_examples::all_examples(&root) {
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let (pages, found) = misplaced(&doc);
        seen += pages;
        bad.extend(found.into_iter().map(|b| format!("{}: {b}", spec.id)));
    }
    assert!(seen > 0, "no start page was looked at");
    assert_eq!(bad, Vec::<String>::new());
}
