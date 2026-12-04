//! Edits that reach across pages: put a new page into the middle of the
//! reading order, and carry parts to another page with their wires, writing
//! every wire that crosses over as a pair of named interruption points.
//!
//! Names of existing pages never change (the references that print them
//! stay valid); only the reading order does.

use super::actions::{Env, run};
use super::layout::{Rect, symbol_rect};
use super::resolve;
use novo_core::{AnyId, Command, Endpoint, Point, SymbolId, Tx};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Adds a page and puts it right after `after` in the reading order.
pub fn insert_page(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let name = resolve::text_of(&args["name"]).ok_or("name is missing")?;
    let after = resolve::text_of(&args["after"]).ok_or("after (a page name) is missing")?;
    let anchor = resolve::page(tx.project(), &after)?;
    let mut add = json!({"name": name});
    if let Some(title) = resolve::text_of(&args["title"]) {
        add["title"] = json!(title);
    }
    run(tx, env, "add_page", &add)?;
    let new = resolve::page(tx.project(), &name)?;
    let mut order: Vec<novo_core::PageId> = tx
        .project()
        .sibling_pages(anchor)
        .into_iter()
        .filter(|p| *p != new)
        .collect();
    let at = order
        .iter()
        .position(|p| *p == anchor)
        .ok_or("the page to insert after is not in the reading order")?;
    order.insert(at + 1, new);
    tx.execute(Command::ReorderPages { pages: order })
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Insert page {name} after page {after}; no page is renamed"
    ))
}

/// A pin that stays and is joined to `start` through junctions (and the wires between
/// them), not counting `skip` or the moving symbols: the other side of a cut branch.
fn behind_junction(
    p: &novo_core::Project,
    start: novo_core::JunctionId,
    moving: &BTreeSet<SymbolId>,
    skip: novo_core::WireId,
) -> Option<(SymbolId, u16)> {
    let mut seen = BTreeSet::new();
    let mut todo = vec![start];
    while let Some(j) = todo.pop() {
        if !seen.insert(j) {
            continue;
        }
        for wid in p.wires_at(Endpoint::Junction { junction: j }) {
            if wid == skip {
                continue;
            }
            let Some(w) = p.wire(wid) else { continue };
            for e in [w.from, w.to] {
                match e {
                    Endpoint::Pin { symbol, pin } if !moving.contains(&symbol) => {
                        return Some((symbol, pin));
                    }
                    Endpoint::Junction { junction } => todo.push(junction),
                    _ => {}
                }
            }
        }
    }
    None
}

/// Moves whole devices to another page. Wires between the moved parts go
/// with them; a wire that joins a moved part to one that stays is replaced
/// by an interruption point on each side with the same name, so the
/// connection and the cross references survive.
pub fn move_to_page(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let page = resolve::page_arg(tx.project(), args)?;
    let page_name = tx
        .project()
        .page(page)
        .map(|p| p.name.clone())
        .ok_or("no such page")?;
    let tags: Vec<String> = args["devices"]
        .as_array()
        .map(|a| a.iter().filter_map(resolve::text_of).collect())
        .unwrap_or_default();
    if tags.is_empty() {
        return Err("devices is missing: a list of tags such as [\"-H1\", \"-K2\"]".into());
    }
    let mut symbols: BTreeSet<SymbolId> = BTreeSet::new();
    let mut names: Vec<String> = Vec::new();
    for t in &tags {
        let device = resolve::device(tx.project(), t)?;
        let own: Vec<SymbolId> = tx
            .project()
            .symbols_of_device(device)
            .iter()
            .map(|s| s.id)
            .collect();
        if own.is_empty() {
            return Err(format!("{t} is not drawn on any page"));
        }
        symbols.extend(own);
        names.push(t.clone());
    }
    if symbols
        .iter()
        .all(|s| tx.project().symbol(*s).is_some_and(|s| s.page == page))
    {
        return Err(format!(
            "those devices are already on page {page_name}; use move_device to shift them"
        ));
    }
    // The wires that cross: both ends must be pins, so they can become links.
    struct Crossing {
        wire: novo_core::WireId,
        keep: (SymbolId, u16),
        stay: (SymbolId, u16),
        number: Option<String>,
    }
    let mut crossing: Vec<Crossing> = Vec::new();
    {
        let p = tx.project();
        let mut seen = BTreeSet::new();
        for s in &symbols {
            for w in p.wires().filter(|w| {
                let on = |e: Endpoint| matches!(e, Endpoint::Pin { symbol, .. } if symbol == *s);
                on(w.from) || on(w.to)
            }) {
                if !seen.insert(w.id) {
                    continue;
                }
                let inside = |e: Endpoint| matches!(e, Endpoint::Pin { symbol, .. } if symbols.contains(&symbol));
                let other = |e: Endpoint| {
                    // the end of the wire that stays: a pin, or the pin behind a junction
                    match e {
                        Endpoint::Pin { symbol, pin } => Some((symbol, pin)),
                        Endpoint::Junction { junction } => {
                            behind_junction(p, junction, &symbols, w.id)
                        }
                        Endpoint::Free { .. } => None,
                    }
                };
                let (inside_end, outer_end) = if inside(w.from) {
                    (w.from, w.to)
                } else {
                    (w.to, w.from)
                };
                if inside(outer_end) {
                    continue; // both ends move: the wire goes along
                }
                let (
                    Endpoint::Pin {
                        symbol: ks,
                        pin: kp,
                    },
                    Some(stay),
                ) = (inside_end, other(outer_end))
                else {
                    return Err(
                        "a wire of those devices runs to a loose end, or to a junction with no part behind it; rewire it first"
                            .into(),
                    );
                };
                crossing.push(Crossing {
                    wire: w.id,
                    keep: (ks, kp),
                    stay,
                    number: w.number.clone(),
                });
            }
        }
    }
    // Where they land on the target page.
    let boxes: Vec<Rect> = {
        let p = tx.project();
        symbols
            .iter()
            .filter_map(|s| p.symbol(*s))
            .map(|s| symbol_rect(env.library, s))
            .collect()
    };
    let min_x = boxes.iter().map(|r| r.min_x).fold(f64::INFINITY, f64::min);
    let min_y = boxes.iter().map(|r| r.min_y).fold(f64::INFINITY, f64::min);
    let max_x = boxes
        .iter()
        .map(|r| r.max_x)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = boxes
        .iter()
        .map(|r| r.max_y)
        .fold(f64::NEG_INFINITY, f64::max);
    let (at, note) = match (args["x"].as_f64(), args["y"].as_f64()) {
        (Some(x), Some(y)) => (Point::new(x, y), String::new()),
        (None, None) => {
            super::build::find_spot(tx, env, page, &page_name, (max_x - min_x, max_y - min_y))?
        }
        _ => return Err("give both x and y, or neither".into()),
    };
    let offset = Point::new(at.x - min_x, at.y - min_y);
    // Cut the crossing wires, move, then link them again across the pages.
    let ends: Vec<(Value, Value, Option<String>)> = {
        let p = tx.project();
        let pin = |(s, i): (SymbolId, u16)| -> Value {
            let name = p
                .symbol(s)
                .and_then(|s| s.pins.get(usize::from(i)))
                .map(|x| x.name.clone())
                .unwrap_or_default();
            json!({"symbol_id": s.raw(), "pin": name})
        };
        crossing
            .iter()
            .map(|c| (pin(c.keep), pin(c.stay), c.number.clone()))
            .collect()
    };
    for c in &crossing {
        tx.remove(AnyId::Wire(c.wire)).map_err(|e| e.to_string())?;
    }
    let items: Vec<AnyId> = symbols.iter().map(|s| AnyId::Symbol(*s)).collect();
    tx.execute(Command::MoveToPage {
        items,
        page,
        offset,
    })
    .map_err(|e| e.to_string())?;
    let mut links = 0;
    let numbered = ends.iter().filter(|e| e.2.is_some()).count();
    for (keep, stay, _number) in &ends {
        run(tx, env, "connect", &json!({"from": keep, "to": stay}))
            .map_err(|e| format!("could not link a cut wire across the pages: {e}"))?;
        links += 1;
    }
    Ok(format!(
        "Move {} to page {page_name}; {links} wire(s) across the pages became interruption points{}.{note}",
        names.join(", "),
        if numbered > 0 {
            format!(" ({numbered} had a wire number: run number_wires again)")
        } else {
            String::new()
        }
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::score::{edit_score, score};
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use serde_json::json;

    fn starter() -> EngineerHost {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h
    }

    fn page_names(h: &EngineerHost) -> Vec<String> {
        h.draft()
            .pages_in_order()
            .iter()
            .map(|p| p.name.clone())
            .collect()
    }

    #[test]
    fn a_page_goes_into_the_middle_without_renaming_anything() {
        let mut h = starter();
        h.apply("add_page", &json!({"name": "2"})).unwrap();
        h.apply("add_page", &json!({"name": "3"})).unwrap();
        h.apply(
            "insert_page",
            &json!({"name": "1a", "after": "1", "title": "Signals"}),
        )
        .unwrap();
        assert_eq!(page_names(&h), ["1", "1a", "2", "3"]);
    }

    #[test]
    fn a_part_moves_to_another_page_and_its_wires_become_links() {
        let mut h = starter();
        h.apply("insert_page", &json!({"name": "2", "after": "1"}))
            .unwrap();
        let before = h.draft().clone();
        let said = h
            .apply("move_to_page", &json!({"devices": ["-S2"], "page": "2"}))
            .unwrap();
        assert!(said.contains("interruption points"), "{said}");
        let p = h.draft();
        let s2 = p.devices().find(|d| d.tag.to_string() == "-S2").unwrap();
        let page2 = p.pages().find(|x| x.name == "2").unwrap();
        assert!(
            p.symbols_of_device(s2.id)
                .iter()
                .all(|s| s.page == page2.id),
            "the button is on page 2"
        );
        // every old connection still holds (through the links), nothing was deleted
        let es = edit_score(&before, p, score(&before, p, 0).as_ref());
        assert_eq!(es.intact, 40, "{}", es.text());
        let links = p
            .symbols()
            .filter(|s| matches!(&s.role, novo_core::SymbolRole::Interruption { .. }))
            .count();
        assert!(links >= 2, "{links}");
        let found = crate::engineer::verify::problems(p)
            .into_iter()
            .filter(|l| l.kind == "LoneInterruption")
            .collect::<Vec<_>>();
        assert!(found.is_empty(), "{found:?}");
        // moving to the page it is already on is refused with advice
        let e = h
            .apply("move_to_page", &json!({"devices": ["-S2"], "page": "2"}))
            .unwrap_err();
        assert!(e.contains("already on page 2"), "{e}");
    }
}
