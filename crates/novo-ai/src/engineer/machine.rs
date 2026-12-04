//! `build_machine`: a whole machine over several pages in one validated step.
//!
//! Claude gives the pages (name, title, columns of devices and the connections
//! inside the page, as for `build_circuit`), the links between pages and, per
//! page, the potential every open supply entry is fed from. The program creates
//! the pages, builds each one, draws the continuations (a named interruption
//! point on both pages) and ends the supply entries, so refs are one set of tags
//! over the whole machine. All or nothing: the first failure names itself and
//! nothing is built.

use super::actions::{Env, run};
use super::field;
use super::resolve::text_of;
use novo_core::Tx;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// `F1 = -F1, S1 = -S1` from the answer of `build_circuit`.
pub(super) fn tags_of(said: &str) -> Vec<(String, String)> {
    let Some((_, list)) = said.split_once("Tags: ") else {
        return Vec::new();
    };
    list.split(", ")
        .filter_map(|p| p.split_once(" = "))
        .map(|(r, t)| (r.trim().to_string(), t.trim().to_string()))
        .collect()
}

fn pin_name(spec: &str, tags: &BTreeMap<String, String>) -> Result<String, String> {
    let (r, pin) = spec
        .rsplit_once(':')
        .ok_or_else(|| format!("{spec:?} must be ref:pin, e.g. \"K1:A1\""))?;
    let tag = tags.get(r.trim()).ok_or_else(|| {
        format!(
            "ref {r:?} is not a device of any page (refs: {})",
            tags.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    })?;
    Ok(format!("{tag}:{pin}"))
}

pub fn build_machine(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let pages = args["pages"]
        .as_array()
        .filter(|p| !p.is_empty())
        .ok_or("pages is missing: a list of pages, each {name, title, columns, connections}")?;
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    let mut said = Vec::new();
    let before: BTreeSet<u64> = tx.project().devices().map(|d| d.id.raw()).collect();
    let mut in_field = false;
    for page in pages {
        let name = text_of(&page["name"]).ok_or("every page needs a name")?;
        if !tx.project().pages().any(|p| p.name == name) {
            let mut a = json!({"name": name});
            if let Some(t) = text_of(&page["title"]) {
                a["title"] = json!(t);
            }
            run(tx, env, "add_page", &a)?;
        }
        let mut a = page.clone();
        a["page"] = json!(name);
        // a contact whose coil is on an earlier page names it by ref
        if let Some(cols) = a["columns"].as_array_mut() {
            for d in cols.iter_mut().filter_map(|c| c.as_array_mut()).flatten() {
                if let Some(parent) = text_of(&d["parent"])
                    && let Some(tag) = tags.get(&parent)
                {
                    d["parent"] = json!(tag);
                }
            }
        }
        let built = run(tx, env, "build_circuit", &a).map_err(|e| format!("page {name}: {e}"))?;
        for (r, t) in tags_of(&built) {
            if tags.insert(r.clone(), t).is_some() {
                return Err(format!(
                    "ref {r:?} is used on two pages; refs are one set over the machine so tags stay unique"
                ));
            }
        }
        // devices in the field get their location in the tag (+FLD-M1)
        for d in page["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|c| c.as_array())
            .flatten()
        {
            let (Some(r), Some(loc)) = (text_of(&d["ref"]), text_of(&d["location"])) else {
                continue;
            };
            let Some(tag) = tags.get(&r).cloned() else {
                continue;
            };
            let loc = loc.trim_start_matches('+');
            let mut parsed = novo_core::DeviceTag::parse(&tag).map_err(|e| e.to_string())?;
            parsed.location = vec![loc.to_string()];
            let new = parsed.to_string();
            run(
                tx,
                env,
                "rename_device",
                &json!({"device": tag, "tag": new}),
            )
            .map_err(|e| format!("device {r}: {e}"))?;
            tags.insert(r, new);
            in_field = true;
        }
        if let Some(supply) = page.get("supply").filter(|s| s.is_object()) {
            let mapped: serde_json::Map<String, Value> = supply
                .as_object()
                .into_iter()
                .flatten()
                .map(|(pot, pins)| {
                    let list = pins
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(|s| pin_name(s, &tags).map(Value::from))
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok((pot.clone(), Value::Array(list)))
                })
                .collect::<Result<_, String>>()
                .map_err(|e: String| format!("page {name} supply: {e}"))?;
            run(
                tx,
                env,
                "supply_pins",
                &json!({"page": name, "supply": mapped}),
            )
            .map_err(|e| format!("page {name} supply: {e}"))?;
        }
        said.push(name);
    }
    let mut links = 0;
    for l in args["links"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        // [from, to, name?] or {"from", "to", "name"?, "terminal"?}
        let (a, b, name, terminal) = if l.is_object() {
            (
                l["from"].as_str(),
                l["to"].as_str(),
                text_of(&l["name"]),
                l.get("terminal").filter(|t| !t.is_null()).cloned(),
            )
        } else {
            (l[0].as_str(), l[1].as_str(), text_of(&l[2]), None)
        };
        let (Some(a), Some(b)) = (a, b) else {
            return Err(format!(
                "{l}: a link is [\"F1:2\", \"K1:A1\", \"24V\"] (name optional) or \
                 {{\"from\": \"F1:2\", \"to\": \"K1:A1\", \"terminal\": \"X1\"}}"
            ));
        };
        let mut c = json!({"from": pin_name(a, &tags)?, "to": pin_name(b, &tags)?});
        if let Some(n) = name {
            c["name"] = json!(n);
        }
        if let Some(t) = terminal {
            c["terminal"] = t;
        }
        run(tx, env, "connect", &c).map_err(|e| format!("link {a} to {b}: {e}"))?;
        links += 1;
    }
    let mut extra = String::new();
    if let Some(plc) = args.get("plc").filter(|p| p.is_object()) {
        let said = run(tx, env, "plc_io", plc).map_err(|e| format!("plc: {e}"))?;
        extra.push_str(&format!(" {said}."));
    }
    if in_field {
        let cabinet = text_of(&args["cabinet"]).unwrap_or_else(|| "CAB".into());
        let cabinet = cabinet.trim_start_matches('+');
        let renamed = field::put_in_cabinet(tx, cabinet, &|id| !before.contains(&id))?;
        for (old, new) in &renamed {
            for t in tags.values_mut().filter(|t| *t == old) {
                *t = new.clone();
            }
        }
        extra.push_str(&format!(
            " Devices without a location are in +{cabinet} ({} renamed).",
            renamed.len()
        ));
    }
    if args["cables"].as_bool().unwrap_or(false) {
        let said = run(tx, env, "add_cables", &json!({})).map_err(|e| format!("cables: {e}"))?;
        extra.push_str(&format!(" {said}."));
    }
    let strips = field::strip_summary(tx.project());
    if !strips.is_empty() {
        extra.push_str(&format!(" Terminal strips: {strips}."));
    }
    Ok(format!(
        "Build machine: pages {}, {} devices, {links} links.{extra} Tags: {}",
        said.join(", "),
        tags.len(),
        tags.iter()
            .map(|(r, t)| format!("{r} = {t}"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout, verify};
    use serde_json::json;

    fn host() -> EngineerHost {
        EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        )
    }

    fn machine() -> serde_json::Value {
        json!({"pages": [
          {"name": "1", "title": "Supply",
           "columns": [[{"ref": "F1", "symbol": "fuse"}]],
           "connections": []},
          {"name": "2", "title": "Control",
           "columns": [[{"ref": "S1", "symbol": "iec/operators/pushbutton_mushroom_no"},
                        {"ref": "H1", "symbol": "lamp"}]],
           "connections": [["S1:14", "H1:X1"]]}],
         "links": [["F1:2", "S1:13", "24V"]]})
    }

    #[test]
    fn two_pages_and_their_link_come_in_one_step_clean() {
        let mut h = host();
        let said = h.apply("build_machine", &machine()).unwrap();
        assert!(
            said.contains("2 devices") || said.contains("3 devices"),
            "{said}"
        );
        assert!(said.contains("1 links"), "{said}");
        let p = h.draft();
        assert_eq!(p.pages().count(), 2);
        let found = layout::audit(p, crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        let lone: Vec<_> = verify::problems(p)
            .into_iter()
            .filter(|l| l.kind == "LoneInterruption")
            .collect();
        assert!(lone.is_empty(), "{lone:?}");
        assert_eq!(h.steps().len(), 1);
    }

    #[test]
    fn a_bad_link_builds_nothing() {
        let mut h = host();
        let mut a = machine();
        a["links"] = json!([["F1:2", "X9:1"]]);
        let e = h.apply("build_machine", &a).unwrap_err();
        assert!(e.contains("X9"), "{e}");
        assert_eq!(h.draft().pages().count(), 0);
    }

    #[test]
    fn a_ref_on_two_pages_is_refused() {
        let mut h = host();
        let mut a = machine();
        a["pages"][1]["columns"][0][0]["ref"] = json!("F1");
        a["pages"][1]["connections"] = json!([]);
        let e = h.apply("build_machine", &a).unwrap_err();
        assert!(e.contains("two pages"), "{e}");
    }
}

#[cfg(test)]
mod field_tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout};
    use serde_json::json;

    fn host() -> EngineerHost {
        EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        )
    }

    fn field() -> serde_json::Value {
        json!({"pages": [
          {"name": "1", "title": "Cabinet",
           "columns": [[{"ref": "F1", "symbol": "fuse"}, {"ref": "K1", "symbol": "iec/coils/relay"}]],
           "connections": []},
          {"name": "2", "title": "Field",
           "columns": [[{"ref": "P1", "symbol": "lamp", "location": "FLD"}]],
           "connections": []}],
         "links": [{"from": "F1:2", "to": "P1:X1", "terminal": true, "name": "L1F"},
                   {"from": "K1:A1", "to": "P1:X2", "terminal": true, "name": "L2F"}],
         "cables": true})
    }

    #[test]
    fn field_wiring_goes_through_a_strip_and_becomes_a_cable() {
        let mut h = host();
        let said = h.apply("build_machine", &field()).unwrap();
        assert!(said.contains("1 cable"), "one strip, one cable: {said}");
        assert!(said.contains("+CAB") && said.contains("cable"), "{said}");
        assert!(said.contains("Cable schedule:"), "{said}");
        assert!(said.contains("2 wires"), "{said}");
        let p = h.draft();
        assert!(p.devices().any(|d| d.tag.to_string() == "+FLD-P1"));
        assert!(p.devices().any(|d| d.tag.to_string() == "+CAB-F1"));
        assert!(p.terminals().count() >= 2, "terminals");
        assert!(p.cables().count() >= 1, "cables");
        let found = layout::audit(p, crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn named_strips_are_made_and_numbered_each_on_its_own() {
        let mut h = host();
        let mut a = field();
        a["links"][0]["terminal"] = json!("X1");
        a["links"][1]["terminal"] = json!("X2");
        let said = h.apply("build_machine", &a).unwrap();
        assert!(said.contains("Terminal strips:"), "{said}");
        let p = h.draft();
        let strips: Vec<_> = p
            .devices()
            .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
            .map(|d| d.tag.to_string())
            .collect();
        assert_eq!(strips.len(), 2, "{strips:?}");
        for d in p
            .devices()
            .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        {
            let names: Vec<_> = p
                .terminals_of_strip(d.id)
                .iter()
                .map(|t| t.name.clone())
                .collect();
            assert_eq!(names, vec!["1".to_string()], "{}", d.tag);
        }
        assert!(
            said.contains("X1: 1 (1 terminal)") && said.contains("X2: 1 (1 terminal)"),
            "{said}"
        );
    }

    #[test]
    fn terminal_true_with_two_strips_asks_for_a_name() {
        let mut h = host();
        let mut a = field();
        a["links"][0]["terminal"] = json!("X1");
        a["links"][1]["terminal"] = json!("X2");
        h.apply("build_machine", &a).unwrap();
        let e = h
            .apply(
                "connect",
                &json!({"from": "-F1:2", "to": "-P1:X1", "terminal": true}),
            )
            .unwrap_err();
        assert!(e.contains("ambiguous") && e.contains("X2"), "{e}");
    }

    #[test]
    fn no_cable_when_nothing_leaves_the_cabinet() {
        let mut h = host();
        let mut a = field();
        a["pages"][1]["columns"][0][0]["location"] = json!(null);
        let e = h.apply("build_machine", &a).unwrap_err();
        assert!(e.contains("no wire needs a cable"), "{e}");
    }
}
