//! Guard for every shipped example drawing: no wire segment runs on a slant, and no two symbols
//! on a page sit on the same spot. Lessons (docs/learning/PIPELINE.md) draw over these examples,
//! so a crooked wire here is a crooked wire in the learner's first hour.

use novo_core::Document;

fn built() -> Vec<(String, Document)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    novo_examples::all_examples(&root)
        .into_iter()
        .map(|spec| {
            let mut doc = Document::default();
            (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
            (spec.id.to_string(), doc)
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

/// Wires that reach a potential symbol (24 V, 0 V, L1 ...) by turning back on themselves: right,
/// down, left, up into the pin. Found in the Motor control centre example (learner walk H2): the
/// 0V arrow was drawn pin-down, so every wire looped round it. A potential that is a sink hangs from
/// its pin (`down = true`), so the wire drops straight in.
#[test]
fn no_wire_loops_round_a_potential_symbol() {
    let mut bad = Vec::new();
    for (id, doc) in built() {
        let p = doc.project();
        for w in p.wires() {
            let at_feed = [w.from, w.to].iter().any(|end| match end {
                novo_core::Endpoint::Pin { symbol, .. } => p
                    .symbol(*symbol)
                    .is_some_and(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. })),
                _ => false,
            });
            if !at_feed {
                continue;
            }
            let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
                continue;
            };
            let seg: Vec<_> = pts.windows(2).map(|s| s[1] - s[0]).collect();
            let u_turn = seg.windows(3).any(|t| {
                let (a, c) = (t[0], t[2]);
                let (la, lc) = (a.x.hypot(a.y), c.x.hypot(c.y));
                la > 1e-6 && lc > 1e-6 && (a.x * c.x + a.y * c.y) < -1e-6 * la * lc
            });
            if u_turn {
                bad.push(format!(
                    "{id}: wire {:?} on page {:?} {:?} {:?}",
                    w.id, w.page, w.from, pts
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "wires loop into potential symbols:\n{}",
        bad.join("\n")
    );
}

/// Two wires must not run over each other (the `wire.overlap` check draws a warning triangle there).
/// Every shipped example is free of them.
#[test]
fn no_two_wires_overlap_in_the_examples() {
    let mut bad = Vec::new();
    for (id, doc) in built() {
        let p = doc.project();
        for page in p.pages() {
            for (a, o) in novo_wiring::overlap::page_overlaps(p, page.id) {
                bad.push(format!(
                    "{id}: wires {:?} and {:?} on page {:?}",
                    a, o.wire, page.id
                ));
            }
        }
    }
    assert!(bad.is_empty(), "wires overlap:\n{}", bad.join("\n"));
}

/// A motor protector or overload relay cannot be set above the top of its own setting range, so
/// no shipped example may carry a rating (stated or estimated) above `setting_max_a`. An estimate
/// that lands outside the range of the part is the quiet kind of error: the checks skip it.
#[test]
fn no_example_device_is_rated_outside_its_setting_range() {
    let number = |props: &std::collections::BTreeMap<String, novo_core::Value>, key: &str| {
        props.get(key).and_then(|v| match v {
            novo_core::Value::Float(f) => Some(*f),
            novo_core::Value::Int(i) => Some(*i as f64),
            _ => None,
        })
    };
    let mut bad = Vec::new();
    for (id, doc) in built() {
        let p = doc.project();
        for d in p.devices() {
            let from = |key: &str| {
                number(&d.properties, key).or_else(|| {
                    d.parts
                        .iter()
                        .filter_map(|x| p.part(*x))
                        .find_map(|x| number(&x.properties, key))
                })
            };
            let (Some(rated), Some(top)) = (from("rated_current_a"), from("setting_max_a")) else {
                continue;
            };
            if rated > top + 1e-9 {
                bad.push(format!(
                    "{id}: {} is rated {rated} A but its part sets up to {top} A only",
                    d.tag
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "rated outside the range:\n{}",
        bad.join("\n")
    );
}

/// No shipped example may drive a motor with a protector that cannot be set to the motor's
/// current, nor rate a protector above its own setting range: the project check says both in the
/// motor-starter findings, so a shipped example has none of those findings.
#[test]
fn no_example_motor_is_on_a_protector_that_is_too_small_for_it() {
    let mut bad = Vec::new();
    for (id, doc) in built() {
        for problem in novo_checks::check(doc.project()) {
            if problem.kind == novo_checks::ProblemKind::MotorStarter
                && (problem.message.contains("cannot be set to the motor")
                    || problem.message.contains("setting range ends"))
            {
                // Open: the crane drives draw an estimated 6.77 A (3 kW) and the part catalogue has
                // no motor protector between 6.3 A and 7 A (a 5.5 to 8 A one is missing). Listed
                // so the list cannot grow unseen; it goes when the part is added.
                let known_gap = problem.message.contains("6.77 A")
                    && ["=CRN", "=GNT", "=MRH"]
                        .iter()
                        .any(|p| problem.message.starts_with(p));
                if !known_gap {
                    bad.push(format!("{id}: {}", problem.message));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "protector and motor do not fit:\n{}",
        bad.join("\n")
    );
}
