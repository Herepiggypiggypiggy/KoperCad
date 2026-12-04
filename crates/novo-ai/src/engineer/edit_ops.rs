//! Edits that exist for changing a page that is already drawn: make room for
//! a new circuit and re-route the wires that an edit disturbed.
//!
//! Both go through the editor's own transform and router (the same code a
//! person's drag and "tidy" use), so wires follow, cross-references and tags
//! are untouched and the whole change is one undo step.

use super::layout::{drawing_area, symbol_rect, title_block};
use super::resolve;
use novo_core::{AnyId, Endpoint, Point, Tx, Wire, WireId};
use novo_editor::edit::{self, Transform};
use serde_json::{Value, json};

fn number(args: &Value, key: &str) -> Result<Option<f64>, String> {
    match &args[key] {
        Value::Null => Ok(None),
        v => v
            .as_f64()
            .map(Some)
            .ok_or_else(|| format!("{key} must be a number")),
    }
}

/// Pushes everything on a page that lies right of `right_of_x` (or below
/// `below_y`) away by `by` mm, so a new circuit fits in the gap. Wires between
/// moved parts keep their shape; wires across the gap are re-routed.
pub fn make_room(
    tx: &mut Tx<'_>,
    library: &novo_symbols::Library,
    args: &Value,
) -> Result<String, String> {
    let page_id = resolve::page_arg(tx.project(), args)?;
    let right_of = number(args, "right_of_x")?;
    let below = number(args, "below_y")?;
    let by = number(args, "by")?.ok_or("by (mm) is missing")?;
    if right_of.is_some() == below.is_some() {
        return Err("give exactly one of right_of_x or below_y".into());
    }
    if by <= 0.0 || by > 400.0 {
        return Err("by must be between 0 and 400 mm".into());
    }
    let project = tx.project();
    let page = project.page(page_id).ok_or("no such page")?;
    let area = drawing_area(page);
    let title = title_block(page);
    let beyond = |p: Point| match (right_of, below) {
        (Some(x), _) => p.x >= x,
        (_, Some(y)) => p.y >= y,
        _ => false,
    };
    let shift = match (right_of, below) {
        (Some(_), _) => Point::new(by, 0.0),
        _ => Point::new(0.0, by),
    };
    let mut ids: Vec<AnyId> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    for s in project.symbols().filter(|s| s.page == page_id) {
        let r = symbol_rect(library, s);
        let (lo, hi) = match (right_of, below) {
            (Some(_), _) => (r.min_x, r.max_x),
            _ => (r.min_y, r.max_y),
        };
        let cut = right_of.or(below).unwrap_or(0.0);
        if lo >= cut - 1.0 {
            let moved = symbol_rect(library, s);
            let moved = super::layout::Rect {
                min_x: moved.min_x + shift.x,
                min_y: moved.min_y + shift.y,
                max_x: moved.max_x + shift.x,
                max_y: moved.max_y + shift.y,
            };
            if !moved.inside(&area, 0.0) {
                return Err(format!(
                    "moving everything past {cut:.0} mm by {by:.0} mm would push {} out of the page frame; \
                     use a smaller gap or put the new circuit on a new page",
                    super::layout::name_of(project, s)
                ));
            }
            if moved.overlaps(&title) && !r.overlaps(&title) {
                return Err(format!(
                    "moving {} would put it on the title block; use a smaller gap",
                    super::layout::name_of(project, s)
                ));
            }
            ids.push(AnyId::Symbol(s.id));
            tags.push(super::layout::name_of(project, s));
        } else if hi > cut + 1.0 {
            return Err(format!(
                "{} straddles the cut at {cut:.0} mm; choose a cut in the empty gap between parts \
                 (page_map columns_x and rows_y show them)",
                super::layout::name_of(project, s)
            ));
        }
    }
    for j in project.junctions().filter(|j| j.page == page_id) {
        if beyond(j.position) {
            ids.push(AnyId::Junction(j.id));
        }
    }
    if ids.is_empty() {
        return Err(
            "nothing lies beyond that cut, so there is nothing to move: use the free space".into(),
        );
    }
    let crossing = project
        .wires()
        .filter(|w| w.page == page_id)
        .filter(|w| {
            let a = project.endpoint_position(w.from);
            let b = project.endpoint_position(w.to);
            matches!((a, b), (Some(a), Some(b)) if beyond(a) != beyond(b))
        })
        .count();
    // free texts (notes, headings) beyond the cut go with the block; texts attached to a
    // part or wire already move with their object
    let texts: Vec<novo_core::TextId> = project
        .texts()
        .filter(|t| t.page == page_id && t.attached_to.is_none() && beyond(t.placement.offset))
        .map(|t| t.id)
        .collect();
    for t in project.texts().filter(|t| texts.contains(&t.id)) {
        let to = Point::new(
            t.placement.offset.x + shift.x,
            t.placement.offset.y + shift.y,
        );
        if to.x > area.max_x || to.y > area.max_y {
            return Err(format!(
                "moving everything past {:.0} mm by {by:.0} mm would push a note out of the page frame; \
                 use a smaller gap or move the note first",
                right_of.or(below).unwrap_or(0.0)
            ));
        }
    }
    edit::transform(tx, &ids, Transform::Move(shift)).map_err(|e| e.to_string())?;
    for id in &texts {
        let mut placement = tx
            .project()
            .text(*id)
            .ok_or("a note disappeared")?
            .placement;
        placement.offset = Point::new(placement.offset.x + shift.x, placement.offset.y + shift.y);
        tx.move_text(*id, placement).map_err(|e| e.to_string())?;
    }
    tags.sort();
    tags.dedup();
    Ok(format!(
        "Moved {} part(s){} {} by {by:.0} mm to open a gap ({}); {crossing} wire(s) across the gap were re-routed",
        tags.len(),
        if texts.is_empty() {
            String::new()
        } else {
            format!(" and {} note(s)", texts.len())
        },
        if right_of.is_some() { "right" } else { "down" },
        tags.join(", ")
    ))
}

/// Re-routes the wires on the given devices (or every wire of a page) with
/// the program's router. Wires a person drew by hand keep their route unless
/// `include_hand_drawn` is true.
pub fn tidy_wires(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let include = args["include_hand_drawn"].as_bool().unwrap_or(false);
    let mut wanted: Vec<WireId> = Vec::new();
    let project = tx.project();
    if let Some(list) = args["devices"].as_array() {
        for d in list {
            let tag = d.as_str().ok_or("devices must be tags such as -K1")?;
            let id = resolve::device_arg(project, &json!({"device": tag}))?;
            for s in project.symbols_of_device(id) {
                for (i, _) in s.pins.iter().enumerate() {
                    let end = Endpoint::Pin {
                        symbol: s.id,
                        pin: i as u16,
                    };
                    wanted.extend(project.wires_at(end));
                }
            }
        }
    } else {
        let page = resolve::page_arg(project, args)?;
        wanted.extend(project.wires().filter(|w| w.page == page).map(|w| w.id));
    }
    wanted.sort();
    wanted.dedup();
    let mut done = 0usize;
    let mut kept = 0usize;
    for id in wanted {
        let hand = tx.project().wire(id).is_some_and(|w: &Wire| w.hand_drawn);
        if hand && !include {
            kept += 1;
            continue;
        }
        edit::reroute(tx, id).map_err(|e| e.to_string())?;
        done += 1;
    }
    if done + kept == 0 {
        return Err("no wires to re-route there".into());
    }
    Ok(format!(
        "Re-routed {done} wire(s){}",
        if kept > 0 {
            format!("; kept {kept} hand-drawn wire(s) as they were")
        } else {
            String::new()
        }
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::score::edit_score;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::verify;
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

    #[test]
    fn making_room_moves_the_right_side_as_one_block_and_keeps_every_connection() {
        let mut h = starter();
        let before = h.draft().clone();
        // the gap between the power column and the control column
        let out = h
            .apply(
                "make_room",
                &json!({"page": "1", "right_of_x": 75, "by": 40}),
            )
            .unwrap();
        assert!(out.contains("-S1") || out.contains("-F3"), "{out}");
        let es = edit_score(&before, h.draft(), None);
        assert_eq!(es.intact, 40, "{es:?}");
        assert_eq!(es.calm, 20, "{es:?}");
        // control column moved, power column did not
        let moved = verify::diff(&before, h.draft()).devices_moved;
        assert!(moved.contains(&"-S1".to_string()), "{moved:?}");
        // and the page still has no new layout warnings
        let found = crate::engineer::layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn a_cut_through_a_part_is_refused_and_changes_nothing() {
        let mut h = starter();
        let before = h.draft().clone();
        let e = h
            .apply(
                "make_room",
                &json!({"page": "1", "right_of_x": 50, "by": 20}),
            )
            .unwrap_err();
        assert!(e.contains("straddles"), "{e}");
        assert!(verify::diff(&before, h.draft()).is_empty());
    }

    #[test]
    fn a_gap_that_pushes_parts_out_of_the_frame_is_refused() {
        let mut h = starter();
        let e = h
            .apply(
                "make_room",
                &json!({"page": "1", "right_of_x": 75, "by": 390}),
            )
            .unwrap_err();
        assert!(e.contains("frame"), "{e}");
    }

    #[test]
    fn tidy_wires_reroutes_the_wires_of_a_device() {
        let mut h = starter();
        h.apply("move_device", &json!({"device": "-K1", "dx": 0, "dy": 25}))
            .unwrap();
        let out = h.apply("tidy_wires", &json!({"devices": ["-K1"]})).unwrap();
        assert!(out.starts_with("Re-routed"), "{out}");
    }

    #[test]
    fn deleting_a_device_and_scattering_parts_costs_points() {
        let mut h = starter();
        let before = h.draft().clone();
        h.apply("remove_device", &json!({"device": "-S2"})).unwrap();
        h.apply("move_device", &json!({"device": "-M1", "dx": 13, "dy": 7}))
            .unwrap();
        h.apply("move_device", &json!({"device": "-S1", "dx": 5, "dy": 0}))
            .unwrap();
        let es = edit_score(&before, h.draft(), None);
        assert!(es.intact < 40 && es.calm < 20 && es.total() < 90, "{es:?}");
        assert!(es.notes.iter().any(|n| n.contains("deleted")), "{es:?}");
    }

    #[test]
    fn the_change_set_names_what_moved_and_was_re_routed() {
        let mut h = starter();
        let before = h.draft().clone();
        h.apply(
            "make_room",
            &json!({"page": "1", "right_of_x": 75, "by": 40}),
        )
        .unwrap();
        let lines = verify::diff(&before, h.draft()).lines().join("; ");
        assert!(lines.contains("Moved (already on the page)"), "{lines}");
    }

    fn text_at(p: &novo_core::Project, content: &str) -> novo_core::Point {
        p.texts()
            .find(|t| matches!(&t.content, novo_core::TextContent::Literal { text } if text == content))
            .map(|t| t.placement.offset)
            .expect("text")
    }

    fn with_notes(notes: &[(&str, f64, f64)]) -> novo_core::Project {
        let mut p = starter().draft().clone();
        let page = p.pages().next().unwrap().id;
        for (content, x, y) in notes {
            p.transact("note", |tx| {
                tx.add_text(
                    page,
                    novo_core::TextContent::Literal {
                        text: content.to_string(),
                    },
                    novo_core::TextPlacement {
                        offset: novo_core::Point::new(*x, *y),
                        ..Default::default()
                    },
                    None,
                )
            })
            .unwrap();
        }
        p
    }

    fn room(p: &mut novo_core::Project) -> Result<String, String> {
        let resources = Resources::new(Vec::new());
        crate::engineer::actions::run_on(
            p,
            &resources.env(),
            "make_room",
            &json!({"page": "1", "right_of_x": 75, "by": 40}),
        )
    }

    #[test]
    fn free_notes_beyond_the_cut_move_with_the_block_and_others_stay() {
        let mut p = with_notes(&[("control", 100.0, 40.0), ("power", 45.0, 40.0)]);
        let out = room(&mut p).unwrap();
        assert!(out.contains("1 note(s)"), "{out}");
        assert_eq!(text_at(&p, "control").x, 140.0);
        assert_eq!(text_at(&p, "power").x, 45.0);
    }

    #[test]
    fn a_note_that_would_leave_the_frame_stops_the_move() {
        let mut p = with_notes(&[("edge", 395.0, 40.0)]);
        let before = text_at(&p, "edge");
        let e = room(&mut p).unwrap_err();
        assert!(e.contains("note"), "{e}");
        assert_eq!(text_at(&p, "edge"), before);
    }
}
