//! Parts drawn on top of each other get wired together where their pins touch: the editor joins
//! touching pins, and a person means it when they place two parts against each other. A generator
//! that lays one part over another gets the same wire without anyone being told (B7-449: a brake
//! rectifier on a junction column shorted a motor lead to the brake rail). This finds those joins
//! in a finished project, so the tests of every generator, kit and example can refuse them.

use novo_core::{Document, Endpoint, Netlist, Point, Project, SymbolInstance, WireId};
use novo_symbols::{Library, Pack};

/// How far two bodies must reach into each other on both axes (mm) to count as overlapping.
/// Parts placed pin to pin only touch.
const OVERLAP_MM: f64 = 0.5;

fn body(symbol: &SymbolInstance) -> Option<(Point, Point)> {
    let definition = Library::shared(Pack::Iec).get(&symbol.symbol.0)?;
    Some(novo_wiring::row::bounds_on_page(
        definition,
        &symbol.placement,
    ))
}

fn overlapping(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    let (Some((a0, a1)), Some((b0, b1))) = (body(a), body(b)) else {
        return false;
    };
    a1.x.min(b1.x) - a0.x.max(b0.x) > OVERLAP_MM && a1.y.min(b1.y) - a0.y.max(b0.y) > OVERLAP_MM
}

/// The wires of no length between pins of two overlapping parts that are the only thing holding
/// two wired nets together: without the overlap the design keeps them apart. A pin that hangs on
/// the touch and has nothing else on it (a relay socket drawn on its coil) joins no two nets and is
/// not counted. One line each.
pub fn touch_joins(project: &Project) -> Vec<String> {
    let found: Vec<(WireId, Endpoint, Endpoint)> = project
        .wires()
        .filter_map(|w| {
            let (Endpoint::Pin { symbol: a, pin: i }, Endpoint::Pin { symbol: b, pin: j }) =
                (w.from, w.to)
            else {
                return None;
            };
            let (a, b) = (project.symbol(a)?, project.symbol(b)?);
            let (p, q) = (a.pin_position(i)?, b.pin_position(j)?);
            (a.id != b.id && p.approx_eq(q, 1e-3) && overlapping(a, b))
                .then_some((w.id, w.from, w.to))
        })
        .collect();
    if found.is_empty() {
        return Vec::new();
    }
    let mut without = Document::new(project.clone());
    without
        .transact("Without the touching joins", |tx| {
            found.iter().try_for_each(|f| tx.remove(f.0))
        })
        .expect("the wires are there");
    let nets = Netlist::build(without.project());
    let describe = |end: Endpoint| {
        let Endpoint::Pin { symbol, pin } = end else {
            return format!("{end:?}");
        };
        let Some(s) = project.symbol(symbol) else {
            return format!("{end:?}");
        };
        let tag = s
            .device()
            .and_then(|d| project.device(d))
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        let name = s.pins.get(usize::from(pin)).map(|p| p.name.as_str());
        format!("{} {tag}:{}", s.symbol.0, name.unwrap_or("?"))
    };
    found
        .iter()
        .filter(|&&(_, from, to)| {
            let (a, b) = (nets.net_of(from), nets.net_of(to));
            a != b
                && [a, b]
                    .iter()
                    .all(|n| n.is_some_and(|n| nets.net(n).endpoints.len() > 1))
        })
        .map(|&(wire, from, to)| {
            let page = project
                .wire(wire)
                .and_then(|w| project.page(w.page))
                .map(|p| p.name.clone())
                .unwrap_or_default();
            format!(
                "page {page}: {} touches {} at {:?}",
                describe(from),
                describe(to),
                project.endpoint_position(from).map(|p| (p.x, p.y))
            )
        })
        .collect()
}
