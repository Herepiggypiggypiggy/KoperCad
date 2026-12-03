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
use super::resolve::text_of;
use novo_core::Tx;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// `F1 = -F1, S1 = -S1` from the answer of `build_circuit`.
fn tags_of(said: &str) -> Vec<(String, String)> {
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
        let (Some(a), Some(b)) = (l[0].as_str(), l[1].as_str()) else {
            return Err(format!(
                "{l}: a link is [\"F1:2\", \"K1:A1\", \"24V\"] (name optional)"
            ));
        };
        let mut c = json!({"from": pin_name(a, &tags)?, "to": pin_name(b, &tags)?});
        if let Some(n) = text_of(&l[2]) {
            c["name"] = json!(n);
        }
        run(tx, env, "connect", &c).map_err(|e| format!("link {a} to {b}: {e}"))?;
        links += 1;
    }
    Ok(format!(
        "Build machine: pages {}, {} devices, {links} links. Tags: {}",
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
