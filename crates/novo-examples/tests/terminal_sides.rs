//! A terminal's connection point 1 is its cabinet side. Every shipped example and generated
//! lineup has to wire it that way, or the terminal diagrams list the sides swapped.

use novo_core::{Document, Project, SymbolRole};

/// Terminals whose two sides are the wrong way round, as `strip:name (internal / external)`.
fn swapped(p: &Project) -> Vec<String> {
    let mut bad = Vec::new();
    for terminal in p.terminals() {
        let Some(strip) = p.device(terminal.strip) else {
            continue;
        };
        // The field is its own location in every generated project: `+FLD`, `+FLD1`.
        let away = |symbol: novo_core::SymbolId| match p.symbol(symbol).map(|s| &s.role) {
            Some(SymbolRole::Device { device, .. }) => p
                .device(*device)
                .is_some_and(|d| d.tag.location.last().is_some_and(|l| l.starts_with("FLD"))),
            _ => false,
        };
        let here = |symbol: novo_core::SymbolId| match p.symbol(symbol).map(|s| &s.role) {
            Some(SymbolRole::Device { device, .. }) => p
                .device(*device)
                .is_some_and(|d| d.tag.location == strip.tag.location),
            _ => false,
        };
        for o in novo_terminals::occurrences(p, terminal.id) {
            let inner = &o.internal.targets;
            let outer = &o.external.targets;
            // A field device on the cabinet side, with only the cabinet on the field side.
            let field_inside = inner.iter().any(|t| away(t.pin.symbol))
                && !outer.iter().any(|t| away(t.pin.symbol));
            // The incoming supply on the cabinet side of its own supply terminal.
            let supply_inside = strip.tag.product.last().is_some_and(|s| s == "X0")
                && inner.iter().any(|t| {
                    matches!(
                        p.symbol(t.pin.symbol).map(|s| &s.role),
                        Some(SymbolRole::PotentialFeed { .. })
                    )
                })
                && !outer.iter().any(|t| away(t.pin.symbol))
                // A device of this cabinet, or another terminal of it.
                && outer.iter().any(|t| {
                    here(t.pin.symbol)
                        || matches!(
                            p.symbol(t.pin.symbol).map(|s| &s.role),
                            Some(SymbolRole::Terminal { .. })
                        )
                });
            if field_inside || supply_inside {
                let names = |v: &[novo_terminals::Target]| {
                    v.iter()
                        .map(|t| t.designation.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                bad.push(format!(
                    "{}:{} (internal {} / external {})",
                    strip.tag,
                    terminal.name,
                    names(inner),
                    names(outer)
                ));
            }
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

#[test]
fn no_shipped_example_lists_a_terminals_sides_swapped() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut all: Vec<(String, Document)> = Vec::new();
    for spec in novo_examples::all_examples(&root) {
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        all.push((spec.id.to_string(), doc));
    }
    for (id, config) in [
        ("hall", novo_examples::lineup::hall()),
        ("process-site", novo_examples::lineup::process_site()),
    ] {
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &config.build_spec().unwrap())
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        all.push((format!("lineup {id}"), doc));
    }
    let mut report = String::new();
    for (id, doc) in &all {
        let bad = swapped(doc.project());
        if !bad.is_empty() {
            report.push_str(&format!(
                "{id}: {} swapped, e.g. {}\n",
                bad.len(),
                bad.iter().take(6).cloned().collect::<Vec<_>>().join("; ")
            ));
        }
    }
    assert!(report.is_empty(), "swapped terminal sides:\n{report}");
}
