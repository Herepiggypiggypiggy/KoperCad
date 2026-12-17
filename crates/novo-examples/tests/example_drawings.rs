//! Guard for every shipped example drawing: no wire segment runs on a slant, and no two symbols
//! on a page sit on the same spot. Lessons (docs/learning/PIPELINE.md) draw over these examples,
//! so a crooked wire here is a crooked wire in the learner's first hour.

use novo_core::Document;

fn built() -> Vec<(String, Document)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    novo_examples::all_examples(&root)
        .into_iter()
        .filter_map(|spec| {
            let mut doc = Document::default();
            (spec.build)(&mut doc).ok()?;
            Some((spec.id.to_string(), doc))
        })
        .collect()
}

#[test]
fn no_shipped_example_has_a_slanted_wire() {
    let mut bad = Vec::new();
    for (id, doc) in built() {
        let p = doc.project();
        for w in p.wires() {
            let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
                continue;
            };
            for s in pts.windows(2) {
                if (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6 {
                    bad.push(format!(
                        "{id}: wire {:?} runs from ({}, {}) to ({}, {})",
                        w.id, s[0].x, s[0].y, s[1].x, s[1].y
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "slanted wires:\n{}", bad.join("\n"));
}

#[test]
fn no_shipped_example_stacks_two_symbols_on_one_spot() {
    let mut bad = Vec::new();
    for (id, doc) in built() {
        let p = doc.project();
        let syms: Vec<_> = p.symbols().collect();
        for (i, a) in syms.iter().enumerate() {
            for b in &syms[i + 1..] {
                if a.page == b.page
                    && (a.placement.origin.x - b.placement.origin.x).abs() < 1e-6
                    && (a.placement.origin.y - b.placement.origin.y).abs() < 1e-6
                {
                    bad.push(format!("{id}: {:?} and {:?}", a.symbol, b.symbol));
                }
            }
        }
    }
    assert!(bad.is_empty(), "stacked symbols:\n{}", bad.join("\n"));
}
