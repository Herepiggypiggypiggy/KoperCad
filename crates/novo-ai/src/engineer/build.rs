//! `build_circuit`: Claude says WHAT is connected, the program decides where.
//!
//! Claude gives columns of devices (signal flows down each column) and a list
//! of pin-to-pin connections in names (`S1:14` to `K1:A1`). The program places
//! the devices on a grid inside the frame, clear of what is there, with room
//! between them, and draws every wire with the same router the person uses.
//! No coordinates are involved, so nothing lands on the frame or in a heap,
//! and one call is one validated step: if a connection cannot be made, nothing
//! is built and the answer names every one that failed.

use super::actions::{Env, run};
use super::layout;
use super::resolve::{self, text_of};
use novo_core::{Placement, Point, Rotation, Tx};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Space between columns and between devices of a column, in mm.
const COLUMN_GAP: f64 = 30.0;
const ROW_GAP: f64 = 16.0;

struct Spec {
    reference: String,
    symbol: String,
    rotation: u64,
    parent: Option<String>,
}

fn rotation_of(deg: u64) -> Result<Rotation, String> {
    match deg {
        0 => Ok(Rotation::R0),
        90 => Ok(Rotation::R90),
        180 => Ok(Rotation::R180),
        270 => Ok(Rotation::R270),
        other => Err(format!("rotation must be 0, 90, 180 or 270, not {other}")),
    }
}

fn parse_columns(args: &Value) -> Result<Vec<Vec<Spec>>, String> {
    let columns = args["columns"].as_array().filter(|c| !c.is_empty()).ok_or(
        "columns is missing: a list of columns, each a list of devices from top to bottom",
    )?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (i, col) in columns.iter().enumerate() {
        let list = col
            .as_array()
            .filter(|c| !c.is_empty())
            .ok_or_else(|| format!("column {} must be a non-empty list of devices", i + 1))?;
        let mut specs = Vec::new();
        for d in list {
            let reference = text_of(&d["ref"]).ok_or(
                "every device needs a ref, a short name such as S1 or K1coil, used in connections",
            )?;
            if !seen.insert(reference.clone()) {
                return Err(format!("ref {reference:?} is used twice"));
            }
            specs.push(Spec {
                symbol: text_of(&d["symbol"]).ok_or_else(|| {
                    format!("device {reference} needs a symbol (see list_symbols)")
                })?,
                rotation: d["rotation"].as_u64().unwrap_or(0),
                parent: text_of(&d["parent"]),
                reference,
            });
        }
        out.push(specs);
    }
    Ok(out)
}

/// The tag of the device of the newest symbol after `before`.
fn new_tag(tx: &Tx<'_>, before: &BTreeSet<u64>) -> Option<String> {
    let p = tx.project();
    p.symbols()
        .filter(|s| !before.contains(&s.id.raw()))
        .find_map(|s| {
            s.device()
                .and_then(|d| p.device(d))
                .map(|d| d.tag.to_string())
        })
}

/// Gap kept between the new circuit and the edge of the free region it goes into, in mm.
const INSET: f64 = 6.0;
/// Extra room asked of `make_room` beyond what the circuit needs, in mm.
const SLACK: f64 = 4.0;

type Spot = layout::Rect;

fn fits(region: &Spot, size: (f64, f64)) -> bool {
    region.max_x - region.min_x >= size.0 + INSET && region.max_y - region.min_y >= size.1 + INSET
}

/// Where a circuit of `size` goes when the caller gave no position: the old
/// default spot when that is clear, else the tightest free region of the page
/// (`page_map`'s `free_regions`), else a gap opened with `make_room`.
pub(super) fn find_spot(
    tx: &mut Tx<'_>,
    env: &Env<'_>,
    page: novo_core::PageId,
    page_name: &str,
    size: (f64, f64),
) -> Result<(Point, String), String> {
    let regions = |tx: &Tx<'_>| -> Vec<Spot> {
        let p = tx.project();
        p.page(page)
            .map(|pg| super::pagemap::free_regions(p, env.library, pg, 20.0, 12))
            .unwrap_or_default()
    };
    let pick = |regs: &[Spot]| -> Option<Point> {
        regs.iter()
            .filter(|r| fits(r, size))
            .min_by(|a, b| {
                let area = |r: &Spot| (r.max_x - r.min_x) * (r.max_y - r.min_y);
                area(a).total_cmp(&area(b))
            })
            .map(|r| Point::new(r.min_x + INSET, r.min_y + INSET))
    };
    let regs = regions(tx);
    // the default spot (right of the drawing, else below it) when it lies in clear space
    let default = {
        let p = tx.project();
        let pg = p.page(page).ok_or("no such page")?;
        layout::macro_origin(p, env.library, pg, Point::new(0.0, 0.0), size)
    };
    let default_box = Spot {
        min_x: default.x,
        min_y: default.y,
        max_x: default.x + size.0,
        max_y: default.y + size.1,
    };
    let clear = |b: &Spot| {
        regs.iter().any(|r| {
            b.min_x >= r.min_x && b.min_y >= r.min_y && b.max_x <= r.max_x && b.max_y <= r.max_y
        })
    };
    if clear(&default_box) {
        return Ok((default, String::new()));
    }
    if let Some(at) = pick(&regs) {
        return Ok((at, " Placed in a free region of the page.".into()));
    }
    // nothing is big enough: open a gap beside the biggest region with make_room
    let mut order = regs.clone();
    order.sort_by(|a, b| {
        let area = |r: &Spot| (r.max_x - r.min_x) * (r.max_y - r.min_y);
        area(b).total_cmp(&area(a))
    });
    for r in order.iter().take(4) {
        let need_w = size.0 + INSET - (r.max_x - r.min_x);
        let need_h = size.1 + INSET - (r.max_y - r.min_y);
        let attempts: Vec<Value> = if need_w > 0.0 && need_h <= 0.0 {
            [r.min_x + 2.0, r.max_x - 2.0]
                .iter()
                .map(|x| json!({"page": page_name, "right_of_x": x, "by": (need_w + SLACK).ceil()}))
                .collect()
        } else if need_h > 0.0 && need_w <= 0.0 {
            [r.min_y + 2.0, r.max_y - 2.0]
                .iter()
                .map(|y| json!({"page": page_name, "below_y": y, "by": (need_h + SLACK).ceil()}))
                .collect()
        } else {
            continue;
        };
        for a in attempts {
            // one gap at most: a second make_room on top of a first one that did not help
            // would move the page twice
            if let Ok(said) = run(tx, env, "make_room", &a) {
                return match pick(&regions(tx)) {
                    Some(at) => Ok((at, format!(" No free region was big enough, so: {said}."))),
                    None => Ok((default, String::new())),
                };
            }
        }
    }
    // last resort: the old default, which the size check below may still refuse
    Ok((default, String::new()))
}

pub fn build_circuit(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let page = resolve::page_arg(tx.project(), args)?;
    let page_name = tx
        .project()
        .page(page)
        .map(|p| p.name.clone())
        .ok_or("no such page")?;
    let columns = parse_columns(args)?;
    // Sizes of every device at its rotation, from the library.
    let mut sizes: Vec<Vec<(f64, f64, f64)>> = Vec::new(); // width, height, min_y
    for col in &columns {
        let mut s = Vec::new();
        for d in col {
            let sym = env
                .library
                .get(&d.symbol)
                .or_else(|| env.library.by_alias(&d.symbol))
                .ok_or_else(|| {
                    format!(
                        "device {}: there is no symbol {:?}; use list_symbols",
                        d.reference, d.symbol
                    )
                })?;
            let (min, max) = sym.bounds();
            let r = layout::local_rect(
                min,
                max,
                Placement {
                    origin: Point::new(0.0, 0.0),
                    rotation: rotation_of(d.rotation)?,
                    mirrored: false,
                },
            );
            s.push((r.max_x - r.min_x, r.max_y - r.min_y, r.min_y));
        }
        sizes.push(s);
    }
    let widths: Vec<f64> = sizes
        .iter()
        .map(|c| c.iter().map(|s| s.0).fold(0.0, f64::max))
        .collect();
    let heights: Vec<f64> = sizes
        .iter()
        .map(|c| c.iter().map(|s| s.1).sum::<f64>() + ROW_GAP * (c.len() as f64 - 1.0))
        .collect();
    let width = widths.iter().sum::<f64>() + COLUMN_GAP * (columns.len() as f64 - 1.0);
    let height = heights.iter().cloned().fold(0.0, f64::max);
    let (area, top_left) = {
        let p = tx.project();
        let pg = p.page(page).ok_or("no such page")?;
        let a = layout::drawing_area(pg);
        let t = match (args["x"].as_f64(), args["y"].as_f64()) {
            (Some(x), Some(y)) => Some(Point::new(x, y)),
            (None, None) => None,
            _ => return Err("give both x and y, or neither".into()),
        };
        (a, t)
    };
    let mut placed_note = String::new();
    let top_left = match top_left {
        Some(t) => t,
        None => {
            let (t, note) = find_spot(tx, env, page, &page_name, (width, height))?;
            placed_note = note;
            t
        }
    };
    if top_left.x + width > area.max_x || top_left.y + height > area.max_y {
        return Err(format!(
            "the circuit is {width:.0} x {height:.0} mm and does not fit the page from ({:.0}, {:.0}); \
             use fewer columns or split it over two pages",
            top_left.x, top_left.y
        ));
    }
    // Place the devices.
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    let mut summary = Vec::new();
    let mut x = top_left.x;
    for (ci, col) in columns.iter().enumerate() {
        let centre = x + widths[ci] / 2.0;
        let mut y = top_left.y;
        for (di, d) in col.iter().enumerate() {
            let (_, h, min_y) = sizes[ci][di];
            let before: BTreeSet<u64> = tx.project().symbols().map(|s| s.id.raw()).collect();
            let mut a = json!({"symbol": d.symbol, "page": page_name, "x": centre,
                               "y": y - min_y, "rotation": d.rotation});
            if let Some(parent) = &d.parent {
                let tag = tags.get(parent).cloned().unwrap_or_else(|| parent.clone());
                a["parent"] = json!(tag);
            }
            run(tx, env, "place_symbol", &a).map_err(|e| format!("device {}: {e}", d.reference))?;
            let tag = new_tag(tx, &before)
                .or_else(|| d.parent.as_ref().and_then(|p| tags.get(p).cloned()))
                .ok_or_else(|| format!("device {} was placed but has no tag", d.reference))?;
            summary.push(format!("{} = {tag}", d.reference));
            tags.insert(d.reference.clone(), tag);
            y += h + ROW_GAP;
        }
        x += widths[ci] + COLUMN_GAP;
    }
    // Wire them.
    let name = |s: &str| -> String {
        match s.rsplit_once(':') {
            Some((r, pin)) => match tags.get(r.trim()) {
                Some(tag) => format!("{tag}:{pin}"),
                None => s.to_string(),
            },
            None => s.to_string(),
        }
    };
    let mut failed = Vec::new();
    let mut wires = 0;
    for c in args["connections"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let (Some(a), Some(b)) = (c[0].as_str(), c[1].as_str()) else {
            failed.push(format!("{c}: a connection is [\"S1:14\", \"K1:A1\"]"));
            continue;
        };
        match run(tx, env, "connect", &json!({"from": name(a), "to": name(b)})) {
            Ok(_) => wires += 1,
            Err(e) => failed.push(format!("{a} to {b}: {e}")),
        }
    }
    if !failed.is_empty() {
        return Err(format!(
            "nothing was built because {} connection(s) failed: {}",
            failed.len(),
            failed.join(" | ")
        ));
    }
    Ok(format!(
        "Build circuit on page {page_name}: {} devices in {} columns, {wires} wires, covering x {:.0} to {:.0}, y {:.0} to {:.0} mm.{placed_note} Tags: {}",
        tags.len(),
        columns.len(),
        top_left.x,
        top_left.x + width,
        top_left.y,
        top_left.y + height,
        summary.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout};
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
        h
    }

    fn lamp() -> serde_json::Value {
        json!({"page": "1",
          "columns": [
            [{"ref": "F1", "symbol": "fuse"}, {"ref": "S1", "symbol": "iec/operators/pushbutton_mushroom_no"},
             {"ref": "H1", "symbol": "lamp"}],
            [{"ref": "K1", "symbol": "iec/coils/relay"}]],
          "connections": [["F1:2", "S1:13"], ["S1:14", "H1:X1"], ["K1:A1", "S1:14"], ["K1:A2", "H1:X2"]]})
    }

    #[test]
    fn a_circuit_from_connections_lands_in_the_frame_wired_and_clean() {
        let mut h = host();
        let said = h.apply("build_circuit", &lamp()).unwrap();
        assert!(
            said.contains("4 wires") && said.contains("F1 = -F1"),
            "{said}"
        );
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        let open: Vec<_> = crate::engineer::verify::problems(h.draft())
            .into_iter()
            .filter(|l| l.kind == "UnconnectedPin" && l.message.contains("-S1"))
            .collect();
        assert!(open.is_empty(), "{open:?}");
        // a second circuit goes beside, not on top
        h.apply("build_circuit", &lamp()).unwrap();
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn a_batch_runs_in_order_and_stops_at_the_first_failure() {
        use crate::tools::ToolHost;
        let mut h = host();
        let reply = h.call(
            "propose_batch",
            &json!({"steps": [
                {"action": "add_page", "args": {"name": "2"}},
                {"action": "build_circuit", "args": lamp()},
                {"action": "frobnicate", "args": {}},
                {"action": "build_circuit", "args": lamp()},
            ]}),
        );
        assert!(reply.text.contains("1. add_page"), "{}", reply.text);
        assert!(reply.text.contains("2. build_circuit"), "{}", reply.text);
        assert!(
            reply.is_error && reply.text.contains("3. frobnicate: CANNOT"),
            "{}",
            reply.text
        );
        assert_eq!(h.steps().len(), 3); // page 1, page 2, the circuit; the last step did not run
        assert!(
            reply.text.contains("Design checks after this step"),
            "{}",
            reply.text
        );
        assert!(h.outcome().verified);
        let empty = h.call("propose_batch", &json!({"steps": []}));
        assert!(empty.is_error);
    }

    #[test]
    fn new_wires_are_numbered_and_every_edit_answers_with_the_checks() {
        use crate::tools::ToolHost;
        let mut h = host();
        let reply = h.call(
            "propose_edit",
            &json!({"action": "build_circuit", "args": lamp()}),
        );
        assert!(!reply.is_error, "{}", reply.text);
        assert!(
            reply.text.contains("Design checks after this step"),
            "{}",
            reply.text
        );
        assert!(h.draft().wires().count() > 0);
        assert!(
            h.draft().wires().all(|w| w.number.is_some()),
            "unnumbered wires after build_circuit"
        );
        assert!(h.outcome().verified);
    }

    #[test]
    fn a_failing_connection_builds_nothing_and_names_it() {
        let mut h = host();
        let mut a = lamp();
        a["connections"] = json!([["F1:2", "S1:13"], ["S1:99", "H1:X1"]]);
        let e = h.apply("build_circuit", &a).unwrap_err();
        assert!(
            e.contains("nothing was built") && e.contains("S1:99"),
            "{e}"
        );
        assert_eq!(h.draft().symbols().count(), 0);
        assert_eq!(h.steps().len(), 1); // only add_page
    }

    #[test]
    fn too_big_for_the_page_is_refused_with_advice() {
        let mut h = host();
        let col: Vec<_> = (0..40)
            .map(|i| json!({"ref": format!("F{i}"), "symbol": "fuse"}))
            .collect();
        let e = h
            .apply("build_circuit", &json!({"page": "1", "columns": [col]}))
            .unwrap_err();
        assert!(e.contains("does not fit"), "{e}");
    }

    fn a_wall_of_fuses(h: &mut EngineerHost) {
        let col: Vec<_> = (0..7)
            .map(|i| json!({"ref": format!("W{i}"), "symbol": "fuse"}))
            .collect();
        h.apply(
            "build_circuit",
            &json!({"page": "1", "x": 200, "y": 25, "columns": [col]}),
        )
        .unwrap();
    }

    fn wide() -> serde_json::Value {
        let cols: Vec<_> = (0..9)
            .map(|i| json!([{"ref": format!("L{i}"), "symbol": "lamp"}]))
            .collect();
        json!({"page": "1", "columns": cols})
    }

    #[test]
    fn a_circuit_goes_into_a_free_region_when_the_default_spot_is_taken() {
        let mut h = host();
        for _ in 0..8 {
            h.apply("build_circuit", &lamp()).unwrap();
        }
        let said = h.apply("build_circuit", &lamp()).unwrap();
        assert!(said.contains("Placed in a free region"), "{said}");
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn when_no_region_is_big_enough_a_gap_is_opened_with_make_room() {
        let mut h = host();
        a_wall_of_fuses(&mut h);
        let before: Vec<_> = h
            .draft()
            .symbols()
            .map(|s| (s.id, s.placement.origin.x))
            .collect();
        let said = h.apply("build_circuit", &wide()).unwrap();
        assert!(said.contains("so: Moved"), "{said}");
        // the wall moved as one block and the new circuit is clear of it
        let moved: Vec<f64> = before
            .iter()
            .filter_map(|(id, x)| h.draft().symbol(*id).map(|s| s.placement.origin.x - x))
            .collect();
        assert!(
            moved.iter().all(|d| (d - moved[0]).abs() < 0.01),
            "{moved:?}"
        );
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }
}
