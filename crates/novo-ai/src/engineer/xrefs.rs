//! What an edit does to the cross references: who else is drawn for the
//! same device, what a removal would take with it, and which references
//! changed. Computed from the program's own reference index
//! (`novo_xref`), never by the model.

use novo_core::{DeviceId, Project, SymbolId};
use novo_xref::{Reference, XrefIndex};
use std::collections::{BTreeMap, BTreeSet};

fn index(project: &Project) -> XrefIndex {
    XrefIndex::build(project, super::host::library())
}

fn what(r: &Reference) -> String {
    if r.main {
        format!("main symbol at {}", r.target())
    } else if r.kind.is_contact() {
        format!("contact at {}", r.target())
    } else {
        format!("symbol at {}", r.target())
    }
}

/// Where a device is drawn, in reading order: `coil at 1.3`, `contact at 2.5`.
pub fn drawn(project: &Project, device: DeviceId) -> Vec<String> {
    index(project)
        .device_references(device)
        .into_iter()
        .map(what)
        .collect()
}

/// The places a device is drawn other than the given symbols.
pub fn drawn_elsewhere(project: &Project, device: DeviceId, own: &[SymbolId]) -> Vec<String> {
    index(project)
        .device_references(device)
        .into_iter()
        .filter(|r| !own.contains(&r.symbol))
        .map(what)
        .collect()
}

/// A sentence for a step's note: what else is drawn for a device that is
/// about to go, or empty when it is drawn once.
pub fn also_drawn_note(project: &Project, device: DeviceId, own: &[SymbolId]) -> Option<String> {
    let others = drawn_elsewhere(project, device, own);
    if others.is_empty() {
        return None;
    }
    let tag = project.device(device)?.tag.to_string();
    Some(format!(
        "{tag} is also drawn at: {}. Removing the device takes those with it.",
        others.join(", ")
    ))
}

/// Unresolved cross references, one readable line each (a stable text, so
/// two projects can be compared).
pub fn broken(project: &Project) -> BTreeSet<String> {
    use novo_xref::Issue;
    let name = |d: DeviceId| {
        project
            .device(d)
            .map(|d| d.tag.to_string())
            .unwrap_or_else(|| "a device".into())
    };
    index(project)
        .issues()
        .into_iter()
        .map(|i| match i {
            Issue::NoMain { device, .. } => format!("{} has contacts but no coil", name(device)),
            Issue::SeveralMains { device, .. } => {
                format!("{} is drawn with several coils", name(device))
            }
            Issue::TooManyContacts {
                device,
                kind,
                drawn,
                available,
            } => format!(
                "{} has {drawn} {} contacts drawn but only {available}",
                name(device),
                kind.label()
            ),
            Issue::LoneInterruption { name, .. } => {
                format!("the continuation {name} has no partner")
            }
        })
        .collect()
}

/// Devices whose places changed between two projects, as `-K1: contact at
/// 2.5 -> contact at 2.5, contact at 3.1`.
pub fn changed(before: &Project, after: &Project) -> Vec<String> {
    let (a, b) = (index(before), index(after));
    let table = |p: &Project, idx: &XrefIndex| -> BTreeMap<DeviceId, Vec<String>> {
        let mut out: BTreeMap<DeviceId, Vec<String>> = BTreeMap::new();
        for d in p.devices() {
            let rows: Vec<String> = idx.device_references(d.id).into_iter().map(what).collect();
            if rows.len() > 1 || rows.iter().any(|r| r.starts_with("main")) {
                out.insert(d.id, rows);
            }
        }
        out
    };
    let (ta, tb) = (table(before, &a), table(after, &b));
    let mut lines = Vec::new();
    for (device, old) in &ta {
        if after.device(*device).is_none() && old.len() > 1 {
            let tag = before
                .device(*device)
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            lines.push(format!("{tag}: removed with {}", old.join(", ")));
        }
    }
    for (device, new) in &tb {
        let old = ta.get(device).cloned().unwrap_or_default();
        if &old != new && !old.is_empty() {
            let tag = after
                .device(*device)
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            lines.push(format!("{tag}: {} -> {}", old.join(", "), new.join(", ")));
        }
    }
    lines
}

/// Devices drawn in more than one place, with where.
pub fn linked_devices(project: &Project) -> Vec<(String, Vec<String>)> {
    let idx = index(project);
    let mut out = Vec::new();
    for d in project.devices() {
        let rows: Vec<String> = idx.device_references(d.id).into_iter().map(what).collect();
        if rows.len() > 1 {
            out.push((d.tag.to_string(), rows));
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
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
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h
    }

    fn with_contact_on_page_two() -> EngineerHost {
        let mut h = host();
        h.apply("add_page", &json!({"name": "2"})).unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/contacts/no", "page": "2", "parent": "-K1"}),
        )
        .unwrap();
        h
    }

    fn k1(p: &Project) -> DeviceId {
        p.devices().find(|d| d.tag.to_string() == "-K1").unwrap().id
    }

    #[test]
    fn a_device_drawn_on_two_pages_is_noticed_before_it_is_removed() {
        let h = with_contact_on_page_two();
        let p = h.draft();
        let places = drawn(p, k1(p));
        assert!(places.iter().any(|x| x.ends_with("at 2.1")), "{places:?}");
        let note =
            crate::engineer::actions::note_before(p, "remove_device", &json!({"device": "-K1"}))
                .expect("a note");
        assert!(note.contains("-K1 is also drawn at"), "{note}");
        assert!(note.contains("2.1"), "{note}");
        // a device drawn once has nothing to warn about
        assert!(
            crate::engineer::actions::note_before(p, "remove_device", &json!({"device": "-S1"}))
                .is_none()
        );
    }

    #[test]
    fn the_page_map_lists_devices_drawn_on_other_pages() {
        let h = with_contact_on_page_two();
        let p = h.draft();
        let page = p.pages().find(|x| x.name == "1").unwrap();
        let map = crate::engineer::pagemap::page_map(p, crate::engineer::host::library(), page);
        let linked = map["linked_elsewhere"].as_array().unwrap();
        assert!(
            linked
                .iter()
                .any(|l| l["device"] == "-K1" && l["also_drawn_at"].to_string().contains("2.1")),
            "{linked:?}"
        );
    }

    #[test]
    fn removing_the_device_lists_what_went_with_it() {
        let mut h = with_contact_on_page_two();
        let before = h.draft().clone();
        h.apply("remove_device", &json!({"device": "-K1"})).unwrap();
        let lines = changed(&before, h.draft());
        assert!(
            lines.iter().any(|l| l.starts_with("-K1: removed with")),
            "{lines:?}"
        );
        let d = crate::engineer::verify::diff(&before, h.draft());
        assert!(!d.xrefs_changed.is_empty());
    }

    #[test]
    fn leaving_contacts_without_a_coil_is_a_broken_reference_and_costs_intact_points() {
        let base = with_contact_on_page_two();
        let before = base.draft().clone();
        assert!(broken(&before).is_empty());
        // take the main symbol away but keep the contacts: build the state directly
        let mut after = before.clone();
        let k = k1(&after);
        let idx = XrefIndex::build(&after, crate::engineer::host::library());
        let main = idx
            .device_references(k)
            .into_iter()
            .find(|r| r.main)
            .map(|r| r.symbol)
            .unwrap();
        after
            .transact("take the coil away", |tx| {
                tx.remove(novo_core::AnyId::Symbol(main))
            })
            .map_err(|e| e.to_string())
            .unwrap();
        let found = broken(&after);
        assert!(found.iter().any(|l| l.contains("-K1")), "{found:?}");
        let s = crate::engineer::score::edit_score(&before, &after, None);
        assert!(s.intact < 40, "{s:?}");
        assert!(
            s.notes
                .iter()
                .any(|n| n.contains("cross references broken")),
            "{:?}",
            s.notes
        );
    }
}
