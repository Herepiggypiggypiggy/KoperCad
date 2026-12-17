//! Cable entries for Claude (`docs/design/cable-entries.md`, slice E4): reading the glands and
//! where each cable goes in the `cabinet` section, setting entries, and assigning cables. They go
//! through the functions the Cabinet's Entries tab uses (`novo_layout::entry_project`), in the
//! draft, so the person sees them in the change set and applies them as one undo step.

use super::cabinet::enclosure_arg;
use super::resolve::text_of;
use novo_core::{Project, StructureId, Tx};
use novo_layout::entries::{self, CableNeed, Entry, Side, Size, Source, gland};
use novo_layout::entry_project as ep;
use serde_json::{Value, json};

/// The cables that leave the enclosure as assignment sees them (the facts routing uses too).
fn needs(p: &Project, s: StructureId) -> Vec<CableNeed> {
    ep::leaving(p, s)
        .into_iter()
        .filter_map(|(id, (x, y))| {
            novo_routing::entry::cable_need(p, id, novo_routing::Point::new(x, y))
        })
        .collect()
}

/// The `entries` part of an enclosure's cabinet entry: the glands, which cable each takes (and
/// whether that is the designer's or a proposal) and what is wrong, in words.
pub fn section(p: &Project, s: StructureId) -> Value {
    let (list, unreadable) = ep::read(p, s);
    let needs = needs(p, s);
    if list.is_empty() && needs.is_empty() && unreadable.is_empty() {
        return Value::Null;
    }
    let a = entries::assign(&list, &needs);
    json!({
        "entries": list.iter().map(|e| json!({
            "name": e.name, "wall": e.side.key(), "x_mm": e.x, "y_mm": e.y,
            "size": ep::size_label(e.size), "hole_mm": e.size.hole_mm(),
            "emc_gland": e.shield, "part": e.part, "depth_mm": e.depth_mm,
            "cables": a.assigned.iter().filter(|x| x.entry == e.name).map(|x| json!({
                "cable": x.cable,
                "by": if x.source == Source::Explicit { "designer" } else { "proposal, not stored" },
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "cables_leaving": needs.iter().map(|n| json!({
            "cable": n.tag,
            "outside_diameter_mm": n.od_mm.map(|d| (d * 10.0).round() / 10.0),
            "diameter_is_an_estimate": n.od_estimated,
            "shielded": n.shielded,
            "entry": a.entry_of(&n.tag).map(|x| x.entry.clone()),
        })).collect::<Vec<_>>(),
        "problems": a.problems.iter().map(|p| p.text.clone()).chain(unreadable).collect::<Vec<_>>(),
        "note": "gland sizes come from a table of typical values and cable diameters from the cores are estimates; set_cabinet_entries and assign_cable_entries change this",
    })
}

fn number(args: &Value, key: &str) -> Result<f64, String> {
    args[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{key} must be a number in millimetres"))
}

/// One `entries` item of `set_cabinet_entries`, as an [`Entry`] (keeping what is already
/// stored under that name when the item does not say).
fn entry_of(old: Option<&Entry>, item: &Value) -> Result<Entry, String> {
    let name = text_of(&item["name"])
        .ok_or("an entry needs a name")?
        .to_ascii_lowercase();
    let mut e = old.cloned().unwrap_or_else(|| Entry {
        name: name.clone(),
        side: Side::Bottom,
        x: 0.0,
        y: 0.0,
        size: Size::Gland(gland("M25").expect("M25 is in the table")),
        plate: None,
        depth_mm: None,
        part: None,
        shield: false,
        cables: Vec::new(),
    });
    if let Some(w) = item["wall"].as_str() {
        e.side = Side::from_key(&w.to_ascii_lowercase())
            .ok_or("wall is bottom, top, left, right, roof or floor")?;
    }
    if !item["x"].is_null() {
        e.x = number(item, "x")?;
    } else if old.is_none() {
        return Err(format!("entry {name}: x and y (plate mm) are needed"));
    }
    if !item["y"].is_null() {
        e.y = number(item, "y")?;
    } else if old.is_none() {
        return Err(format!("entry {name}: x and y (plate mm) are needed"));
    }
    if let Some(sz) = item["size"].as_str() {
        e.size = match sz.strip_prefix("hole ").or_else(|| sz.strip_prefix("hole")) {
            Some(d) => Size::Hole {
                dia_mm: d
                    .trim()
                    .parse()
                    .map_err(|_| "hole needs a diameter, such as \"hole 22\"")?,
            },
            None => Size::Gland(gland(sz).ok_or_else(|| {
                format!("{sz} is not a gland size (M12 to M63, PG7 to PG48) or \"hole D\"")
            })?),
        };
    }
    if item["depth"].is_null() {
    } else if let Some(d) = item["depth"]
        .as_f64()
        .filter(|d| d.is_finite() && *d >= 0.0)
    {
        e.depth_mm = Some(d);
    } else {
        return Err(format!(
            "entry {name}: depth is a distance in mm from the back wall, 0 or more"
        ));
    }
    if let Some(b) = item["emc_gland"].as_bool() {
        e.shield = b;
    }
    if let Some(p) = item["part"].as_str() {
        e.part = Some(p.to_owned());
    }
    if let Some(list) = item["cables"].as_array() {
        e.cables = list.iter().filter_map(text_of).collect();
    }
    e.name = name;
    Ok(e)
}

/// Adds or changes entries and takes entries away.
pub fn set_cabinet_entries(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let s = enclosure_arg(tx.project(), args)?;
    let (before, _) = ep::read(tx.project(), s);
    let mut changed = 0;
    for item in args["entries"].as_array().into_iter().flatten() {
        let name = text_of(&item["name"])
            .unwrap_or_default()
            .to_ascii_lowercase();
        let e = entry_of(before.iter().find(|e| e.name == name), item)?;
        ep::set_entry(tx, s, &e).map_err(|e| e.to_string())?;
        changed += 1;
    }
    let mut removed = 0;
    for name in args["remove"].as_array().into_iter().flatten() {
        let name = text_of(name).ok_or("remove lists entry names")?;
        ep::remove_entry(tx, s, &name.to_ascii_lowercase()).map_err(|e| e.to_string())?;
        removed += 1;
    }
    if changed + removed == 0 {
        return Err("give entries to set, or names to remove".into());
    }
    Ok(format!("Cable entries: {changed} set, {removed} removed"))
}

/// Writes the proposed entry of every cable into the entries; with `add_entries` first adds one
/// gland per cable that fits none.
pub fn assign_cable_entries(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let s = enclosure_arg(tx.project(), args)?;
    let mut added = 0;
    if args["add_entries"].as_bool() == Some(true) {
        let n = needs(tx.project(), s);
        for e in ep::propose_entries(tx.project(), s, &n) {
            ep::set_entry(tx, s, &e).map_err(|e| e.to_string())?;
            added += 1;
        }
    }
    let (list, _) = ep::read(tx.project(), s);
    if list.is_empty() {
        return Err("the enclosure has no entries; set_cabinet_entries or add_entries true".into());
    }
    let a = entries::assign(&list, &needs(tx.project(), s));
    let written = ep::write_assignment(tx, s, &a).map_err(|e| e.to_string())?;
    let problems: Vec<String> = a.problems.iter().map(|p| p.text.clone()).collect();
    Ok(format!(
        "{added} entries added, {written} cables assigned{}",
        if problems.is_empty() {
            String::new()
        } else {
            format!(". Still open: {}", problems.join("; "))
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{DeviceTag, MountingPlate};

    fn project() -> Project {
        let mut p = Project::new("t");
        p.transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )
        })
        .unwrap();
        p
    }

    fn run(p: &mut Project, action: &str, args: Value) -> Result<String, String> {
        let res = crate::engineer::Resources::new(Vec::new());
        crate::engineer::actions::run_on(p, &res.env(), action, &args)
    }

    #[test]
    fn entries_are_set_changed_read_and_removed() {
        let mut p = project();
        run(
            &mut p,
            "set_cabinet_entries",
            json!({"entries": [
                {"name": "E1", "wall": "bottom", "x": 150, "y": 800, "size": "M25"},
                {"name": "e2", "wall": "left", "x": 0, "y": 300, "size": "hole 22", "emc_gland": true}]}),
        )
        .unwrap();
        // Changing one field keeps the rest.
        run(
            &mut p,
            "set_cabinet_entries",
            json!({"entries": [{"name": "e1", "x": 200}]}),
        )
        .unwrap();
        let s = p.structures().next().unwrap().id;
        let sec = section(&p, s);
        let e1 = &sec["entries"][0];
        assert_eq!(
            (
                e1["name"].as_str(),
                e1["x_mm"].as_f64(),
                e1["size"].as_str()
            ),
            (Some("e1"), Some(200.0), Some("M25"))
        );
        assert_eq!(sec["entries"][1]["size"], "hole 22");
        assert_eq!(sec["entries"][1]["emc_gland"], true);
        run(&mut p, "set_cabinet_entries", json!({"remove": ["e2"]})).unwrap();
        assert_eq!(section(&p, s)["entries"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn bad_entries_are_refused_with_a_reason() {
        let mut p = project();
        let base = p.clone();
        let why = |a: Value| run(&mut base.clone(), "set_cabinet_entries", a).unwrap_err();
        assert!(why(json!({"entries": [{"name": "e1", "wall": "bottom", "x": 1, "y": 800, "size": "M99"}]})).contains("not a gland size"));
        assert!(
            why(json!({"entries": [{"name": "e1", "wall": "sideways", "x": 1, "y": 1}]}))
                .contains("wall")
        );
        assert!(
            why(json!({"entries": [{"name": "e1", "x": 5000, "y": 1}]})).contains("off the plate")
        );
        assert!(why(json!({"entries": [{"name": "e1"}]})).contains("x and y"));
        assert!(why(json!({})).contains("give entries"));
        assert!(
            run(&mut p, "assign_cable_entries", json!({}))
                .unwrap_err()
                .contains("no entries")
        );
    }

    #[test]
    fn depth_is_read_and_checked() {
        let ok = entry_of(
            None,
            &json!({"name": "e1", "wall": "left", "x": 0, "y": 100, "depth": 120}),
        )
        .unwrap();
        assert_eq!(ok.depth_mm, Some(120.0));
        assert!(entry_of(None, &json!({"name": "e1", "x": 0, "y": 1, "depth": -5})).is_err());
    }
}
