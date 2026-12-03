//! Edits that change what is in the middle of a drawn circuit: put a part into
//! an existing wire, swap a part for another in place, take a part out and
//! close the gap it leaves.
//!
//! They go through the editor's own placing, wiring and deleting (the same
//! code a person's drag and Delete use), so tags, wire numbers, cross
//! references and the one undo step all behave as for a hand edit.

use super::actions::{Env, run};
use super::layout::{drawing_area, local_rect, name_of, symbol_rect};
use super::resolve;
use novo_core::{
    AnyId, Endpoint, Placement, Point, Project, Rotation, SymbolInstance, SymbolKey, Tx, Wire,
    WireId,
};
use novo_editor::edit;
use novo_editor::geometry::Target;
use serde_json::{Value, json};

/// Clear wire kept at each end of an inserted part, in mm.
const END_MARGIN: f64 = 5.0;
const GRID: f64 = 2.5;

fn snap(x: f64) -> f64 {
    (x / GRID).round() * GRID
}

/// The wire an edit means: the one that joins the two pins in `between`, or
/// the only wire on `pin`, or the wire with that id.
fn wire_of(project: &Project, args: &Value) -> Result<WireId, String> {
    if let Some(id) = args["wire_id"].as_u64() {
        let wire = WireId(id);
        return project
            .wire(wire)
            .map(|w| w.id)
            .ok_or_else(|| format!("there is no wire {id}; read section wires"));
    }
    if let Some(pair) = args["between"].as_array() {
        if pair.len() != 2 {
            return Err(
                "between needs exactly two pins, for example [\"-F1:2\", \"-K1:1\"]".into(),
            );
        }
        let a = resolve::pin(project, &pair[0])?;
        let b = resolve::pin(project, &pair[1])?;
        let found: Vec<WireId> = project
            .wires_at(a.end)
            .filter(|w| {
                project
                    .wire(*w)
                    .is_some_and(|w| w.from == b.end || w.to == b.end)
            })
            .collect();
        return match found.as_slice() {
            [w] => Ok(*w),
            [] => Err("no wire joins those two pins directly (they may be wired through a junction or another part); give wire_id from section wires, or pin".into()),
            _ => Err("more than one wire joins those pins; give wire_id".into()),
        };
    }
    if !args["pin"].is_null() {
        let p = resolve::pin(project, &args["pin"])?;
        let found: Vec<WireId> = project.wires_at(p.end).collect();
        return match found.as_slice() {
            [w] => Ok(*w),
            [] => Err("that pin has no wire".into()),
            _ => Err("that pin has several wires; use between or wire_id".into()),
        };
    }
    Err("say which wire: between [pinA, pinB], pin, or wire_id".into())
}

/// Puts a two-pin part into an existing wire, in series.
pub fn insert_in_wire(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let wanted = resolve::text_of(&args["symbol"]).ok_or("symbol is missing")?;
    let symbol = env
        .library
        .get(&wanted)
        .or_else(|| env.library.by_alias(&wanted))
        .ok_or_else(|| format!("there is no symbol {wanted:?}; use list_symbols to search"))?;
    let wire_id = wire_of(tx.project(), args)?;
    let project = tx.project();
    let wire = project.wire(wire_id).ok_or("no such wire")?;
    let page_id = wire.page;
    let page = project.page(page_id).ok_or("no such page")?;
    let points =
        novo_wiring::geometry::wire_points(project, wire_id).ok_or("that wire has no position")?;
    // the longest straight piece of the wire
    let (seg, len) = points
        .windows(2)
        .enumerate()
        .map(|(i, w)| (i, (w[1].x - w[0].x).hypot(w[1].y - w[0].y)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or("that wire is a single point")?;
    let (a, b) = (points[seg], points[seg + 1]);
    let dir = Point::new((b.x - a.x) / len, (b.y - a.y) / len);
    if dir.x.abs() > 1e-6 && dir.y.abs() > 1e-6 {
        return Err("the wire runs at an angle there; move one of its ends so it runs straight, or draw it again".into());
    }
    let pins = novo_wiring::catalog::model_pins(symbol);
    if pins.len() != 2 {
        return Err(format!(
            "{} has {} pins; insert_in_wire puts a two-pin part (fuse, lamp, contact, switch) in series. \
             For anything else place it with place_symbol and wire it with connect",
            symbol.name,
            pins.len()
        ));
    }
    let (o0, o1) = (pins[0].offset, pins[1].offset);
    // a turn that lays the part's pin axis along the wire, pin 1 at the source end
    let rotation = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
        .into_iter()
        .find(|r| {
            let (p0, p1) = (r.apply(o0), r.apply(o1));
            let v = Point::new(p1.x - p0.x, p1.y - p0.y);
            (v.x * dir.y - v.y * dir.x).abs() < 1e-6 && v.x * dir.x + v.y * dir.y > 0.0
        })
        .ok_or("that symbol cannot be turned to lie along this wire")?;
    let (p0, p1) = (rotation.apply(o0), rotation.apply(o1));
    let sep = (p1.x - p0.x).hypot(p1.y - p0.y);
    let room = len - 2.0 * END_MARGIN;
    if sep > room + 1e-6 {
        let need = (sep + 2.0 * END_MARGIN - len).ceil();
        let (axis, cut) = if dir.x.abs() > 0.5 {
            ("right_of_x", (a.x + b.x) / 2.0)
        } else {
            ("below_y", (a.y + b.y) / 2.0)
        };
        return Err(format!(
            "the straight piece of that wire is {len:.0} mm and {} needs {:.0} mm with {END_MARGIN:.0} mm of wire at each end. \
             Open at least {need:.0} mm first: make_room with {axis} {cut:.0} (the cut must lie in an empty gap, page_map shows them), \
             or move the part at the far end",
            symbol.name,
            sep + 2.0 * END_MARGIN
        ));
    }
    // where along the piece: `at` mm from its start, default the middle
    let along = args["at"].as_f64().unwrap_or((len - sep) / 2.0);
    let along = snap(along).clamp(END_MARGIN, len - sep - END_MARGIN);
    let start = Point::new(a.x + dir.x * along, a.y + dir.y * along);
    let origin = Point::new(start.x - p0.x, start.y - p0.y);
    // nothing else may stand where the part goes
    let (min, max) = symbol.bounds();
    let placement = Placement {
        origin,
        rotation,
        mirrored: false,
    };
    let rect = local_rect(min, max, placement);
    let area = drawing_area(page);
    if !rect.inside(&area, 0.0) {
        return Err("the part would leave the page frame there".into());
    }
    let ends: Vec<_> = [wire.from, wire.to]
        .iter()
        .filter_map(|e| match e {
            Endpoint::Pin { symbol, .. } => Some(*symbol),
            _ => None,
        })
        .collect();
    let guards: Vec<String> = project
        .symbols()
        .filter(|s| s.page == page_id && !ends.contains(&s.id))
        .filter(|s| symbol_rect(env.library, s).overlaps(&rect.grow(-1.0)))
        .map(|s| name_of(project, s))
        .collect();
    if !guards.is_empty() {
        return Err(format!(
            "{} would stand on {}. Put it elsewhere along the wire (at, in mm from the start of the straight piece) or make room first",
            symbol.name,
            guards.join(", ")
        ));
    }
    let mut place = json!({
        "symbol": symbol.id,
        "page": page.name,
        "x": origin.x,
        "y": origin.y,
        "rotation": match rotation {
            Rotation::R0 => 0, Rotation::R90 => 90, Rotation::R180 => 180, Rotation::R270 => 270,
        },
    });
    if !args["parent"].is_null() {
        place["parent"] = args["parent"].clone();
    }
    let placed = run(tx, env, "place_symbol", &place)?;
    // the wire must now run through the part
    let project = tx.project();
    let split = project
        .symbols()
        .filter(|s| s.page == page_id && s.placement == placement && s.symbol.0 == symbol.id)
        .any(|s| {
            (0..2u16).all(|i| {
                project
                    .wires_at(Endpoint::Pin {
                        symbol: s.id,
                        pin: i,
                    })
                    .next()
                    .is_some()
            })
        });
    if !split {
        return Err(
            "the part was placed but did not end up in series with the wire; nothing was changed"
                .into(),
        );
    }
    Ok(format!(
        "Inserted in a wire: {placed}. Both halves of the wire are kept; run number_wires so the new half gets its number"
    ))
}

/// Swaps the symbol of a device for another with the same number of pins,
/// keeping its tag, place and wires.
pub fn replace_device(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let wanted = resolve::text_of(&args["symbol"]).ok_or("symbol is missing")?;
    let symbol = env
        .library
        .get(&wanted)
        .or_else(|| env.library.by_alias(&wanted))
        .ok_or_else(|| format!("there is no symbol {wanted:?}; use list_symbols to search"))?;
    let project = tx.project();
    let tag = project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let drawn: Vec<&SymbolInstance> = project.symbols_of_device(device);
    let [old] = drawn.as_slice() else {
        return Err(format!(
            "{tag} is drawn {} times; replace_device swaps a device with one symbol. Remove it and place the new part with parent",
            drawn.len()
        ));
    };
    let new_pins = novo_wiring::catalog::model_pins(symbol);
    if new_pins.len() != old.pins.len() {
        return Err(format!(
            "{tag} has {} pins and {} has {}; a swap keeps the wires on their pins, so the pin count must match",
            old.pins.len(),
            symbol.name,
            new_pins.len()
        ));
    }
    let renamed: Vec<String> = old
        .pins
        .iter()
        .zip(&new_pins)
        .filter(|(a, b)| a.name != b.name)
        .map(|(a, b)| format!("{} to {}", a.name, b.name))
        .collect();
    let id = old.id;
    let wires: Vec<WireId> = (0..old.pins.len() as u16)
        .flat_map(|i| project.wires_at(Endpoint::Pin { symbol: id, pin: i }))
        .collect();
    let (bridges, pass) = novo_wiring::catalog::model_groups(symbol);
    let key = SymbolKey(symbol.id.clone());
    tx.update::<SymbolInstance>(id, |s| {
        s.symbol = key;
        for (pin, new) in s.pins.iter_mut().zip(new_pins) {
            pin.name = new.name;
            pin.offset = new.offset;
            pin.direction = new.direction;
            pin.optional = new.optional;
        }
        s.bridges = bridges;
        s.pass_through = pass;
    })
    .map_err(|e| e.to_string())?;
    let mut wires = wires;
    wires.sort();
    wires.dedup();
    for w in &wires {
        edit::reroute(tx, *w).map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "Replaced the symbol of {tag} by {}; {} re-routed{}",
        symbol.name,
        match wires.len() {
            1 => "1 wire".to_string(),
            n => format!("{n} wires"),
        },
        if renamed.is_empty() {
            String::new()
        } else {
            format!(" (pins renamed: {})", renamed.join(", "))
        }
    ))
}

/// Deletes an in-line two-pin part and joins the wire across the gap.
pub fn remove_and_heal(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let project = tx.project();
    let tag = project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let drawn: Vec<&SymbolInstance> = project.symbols_of_device(device);
    let [sym] = drawn.as_slice() else {
        return Err(format!(
            "{tag} is drawn {} times; remove_and_heal takes out a device with one symbol and two pins. Use remove_device and connect",
            drawn.len()
        ));
    };
    if sym.pins.len() != 2 {
        return Err(format!(
            "{tag} has {} pins; remove_and_heal is for an in-line part with two. Use remove_device and connect",
            sym.pins.len()
        ));
    }
    let id = sym.id;
    let page = sym.page;
    // the far end of the wire on each pin
    let mut far: Vec<(Endpoint, Option<String>)> = Vec::new();
    for pin in 0..2u16 {
        let at = Endpoint::Pin { symbol: id, pin };
        let ws: Vec<WireId> = project.wires_at(at).collect();
        let [w] = ws.as_slice() else {
            return Err(format!(
                "{tag} pin {} has {} wires; there is no single wire to join. Use remove_device and connect",
                pin + 1,
                ws.len()
            ));
        };
        let wire: &Wire = project.wire(*w).ok_or("no such wire")?;
        let other = if wire.from == at { wire.to } else { wire.from };
        if matches!(other, Endpoint::Free { .. }) {
            return Err(format!(
                "the wire on {tag} ends in the air; use remove_device"
            ));
        }
        far.push((other, wire.number.clone()));
    }
    let (a, b) = (far[0].0, far[1].0);
    let (pa, pb) = (
        project
            .endpoint_position(a)
            .ok_or("lost the upstream end")?,
        project
            .endpoint_position(b)
            .ok_or("lost the downstream end")?,
    );
    let number = far[0].1.clone().or_else(|| far[1].1.clone());
    edit::delete(tx, &[AnyId::Symbol(id)]).map_err(|e| e.to_string())?;
    // the far ends may have changed identity (a junction left with two wires
    // disappears), so find them again by where they were
    let project = tx.project();
    let at = |e: Endpoint, p: Point| -> Result<Target, String> {
        if project.endpoint_position(e).is_some() {
            return Ok(Target::Endpoint(
                e,
                project.endpoint_position(e).unwrap_or(p),
            ));
        }
        novo_editor::geometry::target_at(project, page, p, 1.0)
            .ok_or_else(|| format!("could not find where {tag} was connected after removing it; join the neighbours with connect"))
    };
    let (start, end) = (at(a, pa)?, at(b, pb)?);
    if let (Target::Endpoint(x, _), Target::Endpoint(y, _)) = (&start, &end)
        && novo_core::Netlist::build(project).connected(*x, *y)
    {
        return Ok(format!("Removed {tag}; the wire closes the gap by itself"));
    }
    edit::check_draw(project, page, start, &[], end).map_err(|_| {
        format!(
            "removing {tag} would leave a wire that cannot be routed cleanly; move a neighbour first or join the two ends with connect and via points"
        )
    })?;
    let wire = edit::draw_wire(tx, page, start, &[], end).map_err(|e| e.to_string())?;
    if let Some(n) = number {
        tx.update::<Wire>(wire, |w| w.number = Some(n))
            .map_err(|e| e.to_string())?;
    }
    Ok(format!("Removed {tag} and joined the wire across the gap"))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::score::edit_score;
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

    fn wires(h: &EngineerHost) -> usize {
        h.draft().wires().count()
    }

    #[test]
    fn a_wire_that_is_too_short_says_how_much_to_open() {
        let mut h = starter();
        // -F3 to -S1 on the control side is a short wire; a long part cannot fit
        let e = h
            .apply(
                "insert_in_wire",
                &json!({"between": ["-F3:2", "-S1:11"], "symbol": "iec/protection/fuse"}),
            )
            .unwrap_or_else(|o| o);
        assert!(
            e.contains("Open at least 10 mm first: make_room with below_y 84"),
            "{e}"
        );
        // following the advice works
        h.apply("make_room", &json!({"page": "1", "below_y": 84, "by": 10}))
            .unwrap();
        h.apply(
            "insert_in_wire",
            &json!({"between": ["-F3:2", "-S1:11"], "symbol": "iec/protection/fuse"}),
        )
        .unwrap();
    }

    #[test]
    fn a_two_pin_part_goes_into_a_wire_in_series_and_nothing_else_moves() {
        let mut h = starter();
        let before = h.draft().clone();
        let w0 = wires(&h);
        // the long wire between the overload and the motor on the power side
        let out = h.apply(
            "insert_in_wire",
            &json!({"between": ["-F2:2", "-M1:U1"], "symbol": "iec/protection/fuse"}),
        );
        let out = match out {
            Ok(o) => o,
            Err(e) => panic!("{e}"),
        };
        assert!(out.starts_with("Inserted in a wire"), "{out}");
        assert_eq!(wires(&h), w0 + 1);
        let es = edit_score(&before, h.draft(), None);
        assert_eq!(es.intact, 40, "{es:?}");
        assert_eq!(es.calm, 20, "{es:?}");
        let found = crate::engineer::layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn replacing_a_device_keeps_its_tag_and_wires() {
        let mut h = starter();
        let w0 = wires(&h);
        let before = h.draft().clone();
        let out = h
            .apply(
                "replace_device",
                &json!({"device": "-S2", "symbol": "iec/operators/pushbutton_mushroom_no"}),
            )
            .unwrap();
        assert!(out.starts_with("Replaced the symbol of -S2"), "{out}");
        assert_eq!(wires(&h), w0);
        let after = h.draft();
        let tag =
            |p: &novo_core::Project| p.devices().filter(|d| d.tag.to_string() == "-S2").count();
        assert_eq!(tag(&before), tag(after));
        let s = after
            .symbols()
            .find(|s| s.symbol.0 == "iec/operators/pushbutton_mushroom_no")
            .expect("swapped symbol");
        assert_eq!(s.pins.len(), 2);
        let es = edit_score(&before, after, None);
        assert_eq!(es.intact, 40, "{es:?}");
    }

    #[test]
    fn a_swap_with_another_pin_count_is_refused() {
        let mut h = starter();
        let e = h
            .apply(
                "replace_device",
                &json!({"device": "-S2", "symbol": "iec/protection/fuse_3p"}),
            )
            .unwrap_err();
        assert!(e.contains("pin count must match"), "{e}");
    }

    #[test]
    fn removing_an_in_line_part_closes_the_gap() {
        let mut h = starter();
        let open_before = open_pins(&h);
        // the stop button sits in line in the control circuit
        let out = h
            .apply("remove_and_heal", &json!({"device": "-S1"}))
            .unwrap();
        assert!(out.starts_with("Removed -S1"), "{out}");
        // no pin became open: the rung is still joined across the gap
        assert_eq!(open_pins(&h), open_before);
        // while a plain remove_device leaves ends open
        let mut plain = starter();
        plain
            .apply("remove_device", &json!({"device": "-S1"}))
            .unwrap();
        assert_ne!(open_pins(&plain), open_before);
    }

    fn open_pins(h: &EngineerHost) -> Vec<String> {
        crate::engineer::verify::problems_with_layout(h.draft())
            .into_iter()
            .filter(|l| l.kind == "UnconnectedPin" && l.severity == "warning")
            .map(|l| l.message)
            .collect()
    }

    #[test]
    fn a_three_pole_part_is_refused_with_the_reason() {
        let mut h = starter();
        let e = h
            .apply("remove_and_heal", &json!({"device": "-F1"}))
            .unwrap_err();
        assert!(e.contains("pins"), "{e}");
    }
}
