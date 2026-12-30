//! Every page of the pumping kit's drawings stays inside the frame of its sheet and clear of the
//! title block, for every pump arrangement and every shipped example (walk B, PW-B-197 and
//! PW-B-221).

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
                bad.push(format!(
                    "page {} {:?}: {:?} from {low:?} to {high:?}",
                    page.name, page.title, s.symbol
                ));
            }
        }
        for w in p.wires().filter(|w| w.page == page.id) {
            for pt in novo_wiring::geometry::wire_points(p, w.id).expect("routed") {
                if !ok(pt, pt) {
                    bad.push(format!("page {}: wire at {pt:?}", page.name));
                }
            }
        }
    }
    (seen, bad)
}

#[test]
fn every_pump_arrangement_keeps_every_page_inside_the_sheet() {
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
            let (pages, bad) = misplaced(&doc);
            assert!(pages > 1, "{duty}+{standby} {control:?}: {pages} pages");
            assert_eq!(bad, Vec::<String>::new(), "{duty}+{standby} {control:?}");
        }
    }
}

#[test]
fn every_kit_example_keeps_every_page_inside_the_sheet() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bad = Vec::new();
    const KIT: [&str; 6] = [
        "ahu-electric-heater",
        "ahu-water-coil",
        "booster-set",
        "oil-transfer-vfd",
        "sump-pit-duplex",
        "treatment-skid",
    ];
    let specs: Vec<_> = novo_examples::all_examples(&root)
        .into_iter()
        .filter(|s| KIT.contains(&s.id))
        .collect();
    assert_eq!(specs.len(), KIT.len());
    for spec in specs {
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let (pages, found) = misplaced(&doc);
        assert!(pages > 0, "{}: no page was looked at", spec.id);
        bad.extend(found.into_iter().map(|b| format!("{}: {b}", spec.id)));
    }
    assert_eq!(bad, Vec::<String>::new());
}
