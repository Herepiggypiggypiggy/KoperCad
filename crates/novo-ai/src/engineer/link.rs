//! Wires that continue on another page.
//!
//! A machine is many pages, and a connection between two pages is not a wire:
//! it is an interruption point on each page, drawn next to the pin and wired to
//! it, with the same name on both (the name is the electrical node; the cross
//! reference text on the drawing is derived from it). `connect` calls this when
//! the two pins are on different pages, so Claude writes the connection it means
//! and the program draws the continuation, in the direction the wire leaves the
//! pin, inside the frame and clear of what is there.

use super::actions::{Env, run};
use super::layout::{self, Rect};
use super::resolve::{PinRef, text_of};
use novo_core::{Endpoint, Placement, Point, Rotation, SymbolRole, Tx};
use novo_editor::edit::{self, PlaceOptions};
use serde_json::{Value, json};

const SYMBOL: &str = "iec/connectivity/interruption_point";
/// Wire length between the pin and the interruption point, tried in order.
const GAPS: [f64; 5] = [8.0, 12.0, 18.0, 26.0, 36.0];

/// The first free `IPn` name.
fn free_name(tx: &Tx<'_>) -> String {
    let used: Vec<&str> = tx
        .project()
        .symbols()
        .filter_map(|s| match &s.role {
            SymbolRole::Interruption { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    (1..)
        .map(|n| format!("IP{n}"))
        .find(|n| !used.contains(&n.as_str()))
        .expect("a free name")
}

/// Unit steps in the order tried: the way the pin leaves its symbol first.
fn directions(away: Point) -> Vec<Point> {
    let all = [
        Point::new(0.0, 1.0),
        Point::new(0.0, -1.0),
        Point::new(1.0, 0.0),
        Point::new(-1.0, 0.0),
    ];
    let dot = |d: &Point| d.x * away.x + d.y * away.y;
    let mut v = all.to_vec();
    v.sort_by(|a, b| {
        dot(b)
            .partial_cmp(&dot(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    v
}

fn rotation_for(step: Point) -> Option<Rotation> {
    [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
        .into_iter()
        .find(|r| {
            let v = r.apply(Point::new(0.0, 1.0));
            (v.x - step.x).abs() < 1e-9 && (v.y - step.y).abs() < 1e-9
        })
}

/// Where a symbol with its first pin at its origin and its body running away from it
/// (`bounds` in symbol coordinates) can go next to `pin`: in the direction the pin leaves its
/// symbol if there is room, else another, inside the frame and clear of what is there.
pub(super) fn find_spot(
    tx: &Tx<'_>,
    env: &Env<'_>,
    pin: PinRef,
    bounds: ([f64; 2], [f64; 2]),
    what: &str,
) -> Result<Placement, String> {
    let (min, max) = bounds;
    let p = tx.project();
    let page = p.page(pin.page).ok_or("no such page")?;
    let owner = p.symbol(pin.symbol).ok_or("no such symbol")?;
    let own = layout::symbol_rect(env.library, owner);
    let centre = Point::new((own.min_x + own.max_x) / 2.0, (own.min_y + own.max_y) / 2.0);
    let taken: Vec<Rect> = p
        .symbols()
        .filter(|s| s.page == pin.page)
        .map(|s| layout::symbol_rect(env.library, s))
        .collect();
    let area = layout::drawing_area(page);
    let title = layout::title_block(page);
    let away = Point::new(pin.at.x - centre.x, pin.at.y - centre.y);
    for gap in GAPS {
        for step in directions(away) {
            let Some(rotation) = rotation_for(step) else {
                continue;
            };
            let placement = Placement {
                origin: Point::new(pin.at.x + step.x * gap, pin.at.y + step.y * gap),
                rotation,
                mirrored: false,
            };
            let r = layout::local_rect(min, max, placement);
            let wire = Rect {
                min_x: pin.at.x.min(placement.origin.x),
                min_y: pin.at.y.min(placement.origin.y),
                max_x: pin.at.x.max(placement.origin.x),
                max_y: pin.at.y.max(placement.origin.y),
            };
            let clear =
                |t: &Rect| !(t.overlaps_rect(&r) || (gap > 8.0 && wire_hits(t, &wire, pin.at)));
            if r.inside_rect(&area) && !title.overlaps_rect(&r) && taken.iter().all(clear) {
                return Ok(placement);
            }
        }
    }
    Err(format!(
        "no room beside that pin for {what}; move a device or use a pin that has free space around it"
    ))
}

/// The pin's name on its symbol.
pub(super) fn pin_name_of(tx: &Tx<'_>, pin: PinRef) -> Result<String, String> {
    let owner = tx.project().symbol(pin.symbol).ok_or("no such symbol")?;
    match pin.end {
        Endpoint::Pin { pin: i, .. } => owner
            .pins
            .get(usize::from(i))
            .map(|q| q.name.clone())
            .ok_or_else(|| "no such pin".to_string()),
        _ => Err("that needs a pin".into()),
    }
}

/// Draws an interruption point called `name` next to `pin` and wires it.
fn continuation(tx: &mut Tx<'_>, env: &Env<'_>, pin: PinRef, name: &str) -> Result<(), String> {
    let sym = env
        .library
        .get(SYMBOL)
        .ok_or("the library has no interruption point")?;
    let pin_name = pin_name_of(tx, pin)?;
    let placement = find_spot(
        tx,
        env,
        pin,
        sym.bounds(),
        &format!("the continuation {name}"),
    )?;
    let options = PlaceOptions {
        interruption: Some(name.to_string()),
        auto_connect: false,
        ..PlaceOptions::new()
    };
    let ip = edit::place(tx, pin.page, sym, placement, &options).map_err(|e| e.to_string())?;
    run(
        tx,
        env,
        "connect",
        &json!({
            "from": {"symbol_id": pin.symbol.raw(), "pin": pin_name},
            "to": {"symbol_id": ip.raw(), "pin": "1"}
        }),
    )
    .map(|_| ())
}

/// Whether the new wire from the pin would run through `t` (ignoring the symbol the pin is on).
fn wire_hits(t: &Rect, wire: &Rect, pin: Point) -> bool {
    let on_pin = pin.x >= t.min_x - 0.5
        && pin.x <= t.max_x + 0.5
        && pin.y >= t.min_y - 0.5
        && pin.y <= t.max_y + 0.5;
    !on_pin && t.overlaps_rect(wire)
}

pub fn connect_across(
    tx: &mut Tx<'_>,
    env: &Env<'_>,
    from: PinRef,
    to: PinRef,
    args: &Value,
) -> Result<String, String> {
    let name = text_of(&args["name"]).unwrap_or_else(|| free_name(tx));
    let pages = |tx: &Tx<'_>| {
        let p = tx.project();
        (
            p.page(from.page)
                .map(|x| x.name.clone())
                .unwrap_or_default(),
            p.page(to.page).map(|x| x.name.clone()).unwrap_or_default(),
        )
    };
    continuation(tx, env, from, &name)?;
    continuation(tx, env, to, &name)?;
    let (a, b) = pages(tx);
    Ok(format!(
        "Continue the wire from page {a} to page {b} with interruption points named {name}"
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout, verify};
    use serde_json::json;

    fn host() -> EngineerHost {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply("add_page", &json!({"name": "2"})).unwrap();
        h
    }

    #[test]
    fn parallel_phase_wires_between_neighbours_each_get_a_lane_of_their_own() {
        // Three starters in a row, with the supply side of each breaker wired to
        // its neighbour: the three phases need separate lanes.
        let mut h = host();
        let args = json!({"page": "2", "columns": [[{"ref":"Q2","symbol":"iec/protection/motor_protection_breaker"},{"ref":"K1","symbol":"iec/contactors/main_3p"},{"ref":"M1","symbol":"iec/motors/motor_3ph"}],[{"ref":"Q3","symbol":"iec/protection/motor_protection_breaker"},{"ref":"K2","symbol":"iec/contactors/main_3p"},{"ref":"M2","symbol":"iec/motors/motor_3ph"}],[{"ref":"Q4","symbol":"iec/protection/motor_protection_breaker"},{"ref":"K3","symbol":"iec/contactors/main_3p"},{"ref":"M3","symbol":"iec/motors/motor_3ph"}]], "connections": [
            ["Q2:2","K1:1"],["Q2:4","K1:3"],["Q2:6","K1:5"],
            ["Q3:2","K2:1"],["Q3:4","K2:3"],["Q3:6","K2:5"],
            ["Q4:2","K3:1"],["Q4:4","K3:3"],["Q4:6","K3:5"],
            ["Q2:1","Q3:1"],["Q2:3","Q3:3"],["Q2:5","Q3:5"],
            ["Q3:1","Q4:1"],["Q3:3","Q4:3"],["Q3:5","Q4:5"]]});
        let said = h
            .apply("build_circuit", &args)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(said.contains("15 wires"), "{said}");
        let ips = h
            .draft()
            .symbols()
            .filter(|s| matches!(s.role, novo_core::SymbolRole::Interruption { .. }))
            .count();
        assert_eq!(ips, 0, "the feeds are drawn, not continued by name");
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn several_symbol_searches_come_back_in_one_call() {
        let mut h = host();
        let r = crate::tools::ToolHost::call(
            &mut h,
            "list_symbols",
            &json!({"queries": ["motor", "contactor"]}),
        );
        let v: serde_json::Value = serde_json::from_str(&r.text).unwrap();
        assert!(
            v["results"]["motor"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        );
        assert!(
            v["results"]["contactor"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        );
    }

    #[test]
    fn a_wire_between_pages_becomes_two_named_interruption_points() {
        let mut h = host();
        h.apply("place_symbol", &json!({"symbol": "fuse", "page": "1"}))
            .unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/coils/relay", "page": "2"}),
        )
        .unwrap();
        let said = h
            .apply(
                "connect",
                &json!({"from": "-F1:2", "to": "-K1:A1", "name": "24V"}),
            )
            .unwrap();
        assert!(said.contains("24V"), "{said}");
        let p = h.draft();
        let ips: Vec<_> = p
            .symbols()
            .filter(|s| matches!(&s.role, novo_core::SymbolRole::Interruption { name } if name == "24V"))
            .collect();
        assert_eq!(ips.len(), 2);
        assert_ne!(ips[0].page, ips[1].page);
        assert_eq!(p.wires().count(), 2);
        let found = layout::audit(p, crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        let lone: Vec<_> = verify::problems(p)
            .into_iter()
            .filter(|l| l.message.to_lowercase().contains("interruption"))
            .collect();
        assert!(lone.is_empty(), "{lone:?}");
    }

    #[test]
    fn without_a_name_the_next_free_one_is_used_and_each_link_gets_its_own() {
        let mut h = host();
        for sym in ["fuse", "fuse"] {
            h.apply("place_symbol", &json!({"symbol": sym, "page": "1"}))
                .unwrap();
        }
        for sym in ["lamp", "lamp"] {
            h.apply("place_symbol", &json!({"symbol": sym, "page": "2"}))
                .unwrap();
        }
        h.apply("connect", &json!({"from": "-F1:2", "to": "-P1:X1"}))
            .unwrap();
        h.apply("connect", &json!({"from": "-F2:2", "to": "-P2:X1"}))
            .unwrap();
        let mut names: Vec<String> = h
            .draft()
            .symbols()
            .filter_map(|s| match &s.role {
                novo_core::SymbolRole::Interruption { name } => Some(name.clone()),
                _ => None,
            })
            .collect();
        names.sort();
        assert_eq!(names, ["IP1", "IP1", "IP2", "IP2"]);
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }
}
