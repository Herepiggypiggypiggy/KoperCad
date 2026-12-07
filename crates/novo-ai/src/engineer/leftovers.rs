//! `clean_leftovers`: take out what this draft left behind and nothing else.
//!
//! Rebuilding a circuit or removing a device leaves two kinds of debris that no
//! other action can delete: interruption points with no wire at all, and terminals
//! of a strip the draft created that no wire ever reached. Both carry no
//! information, so they go. Anything that still has a wire (an interruption point
//! without a partner, an open pin) is reported and left alone: closing it would
//! mean guessing what the person wants. Only things created in this draft are
//! touched; what the project already had is never removed.

use novo_core::{AnyId, Endpoint, Project, SymbolRole, Tx};
use novo_wiring::edit;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Symbols this draft created that carry nothing: `(id, what)`.
pub fn find(draft: &Project, base: &Project) -> Vec<(u64, &'static str)> {
    let mut out = Vec::new();
    for s in draft.symbols() {
        if base.symbol(s.id).is_some() {
            continue;
        }
        let wired = (0..s.pins.len() as u16)
            .any(|i| draft.wires_at(Endpoint::pin(s.id, i)).next().is_some());
        if wired {
            continue;
        }
        match &s.role {
            SymbolRole::Interruption { .. } => out.push((s.id.raw(), "interruption point")),
            SymbolRole::Terminal { .. } => out.push((s.id.raw(), "terminal")),
            _ => {}
        }
    }
    out
}

/// Lone interruption points that still carry a wire, as `name on page`: reported, not removed.
pub fn lone_with_wire(draft: &Project) -> Vec<String> {
    let mut count = std::collections::BTreeMap::<&str, usize>::new();
    for s in draft.symbols() {
        if let SymbolRole::Interruption { name } = &s.role {
            *count.entry(name.as_str()).or_default() += 1;
        }
    }
    draft
        .symbols()
        .filter_map(|s| match &s.role {
            SymbolRole::Interruption { name } if count.get(name.as_str()) == Some(&1) => {
                let page = draft.page(s.page).map_or("?", |p| p.name.as_str());
                Some(format!("{name} on page {page}"))
            }
            _ => None,
        })
        .collect()
}

/// The sentence about lone points that still carry a wire (empty when there are none).
pub fn wired_note(draft: &Project) -> String {
    let lone = lone_with_wire(draft);
    if lone.is_empty() {
        String::new()
    } else {
        format!(
            " Still wired and left alone, needing a partner or a decision: {}.",
            lone.join(", ")
        )
    }
}

/// The action: deletes exactly the symbols the host chose (`symbols`), after checking
/// that each is still a bare interruption point or terminal.
pub fn clean(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let ids: Vec<u64> = args["symbols"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .ok_or("clean_leftovers runs through the engineer host, which picks the symbols")?;
    let mut doomed = Vec::new();
    for id in &ids {
        let p = tx.project();
        let Some(s) = p.symbol((*id).into()) else {
            continue;
        };
        let bare =
            (0..s.pins.len() as u16).all(|i| p.wires_at(Endpoint::pin(s.id, i)).next().is_none());
        let kind = matches!(
            s.role,
            SymbolRole::Interruption { .. } | SymbolRole::Terminal { .. }
        );
        if !bare || !kind {
            return Err(format!(
                "symbol {id} is not a bare interruption point or terminal any more"
            ));
        }
        doomed.push(AnyId::Symbol(s.id));
    }
    let n = doomed.len();
    edit::delete(tx, &doomed).map_err(|e| e.to_string())?;
    Ok(format!("Clean up {n} leftover symbol(s) with no wire"))
}

/// The host's side: picks the symbols, runs the action with them, and words the report.
pub fn plan_args(draft: &Project, base: &Project) -> (Value, usize) {
    let found = find(draft, base);
    let ids: BTreeSet<u64> = found.iter().map(|(i, _)| *i).collect();
    (
        json!({"symbols": ids.iter().collect::<Vec<_>>()}),
        ids.len(),
    )
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use novo_core::{Project, SymbolRole};
    use serde_json::json;

    fn host() -> EngineerHost {
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply("add_page", &json!({"name": "2"})).unwrap();
        h
    }

    fn points(h: &EngineerHost) -> usize {
        h.draft()
            .symbols()
            .filter(|s| matches!(s.role, SymbolRole::Interruption { .. }))
            .count()
    }

    #[test]
    fn a_removed_device_leaves_a_bare_marker_that_clean_leftovers_takes_out() {
        let mut h = host();
        h.apply("place_symbol", &json!({"symbol": "fuse", "page": "1"}))
            .unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/coils/relay", "page": "2"}),
        )
        .unwrap();
        h.apply(
            "connect",
            &json!({"from": "-F1:2", "to": "-K1:A1", "name": "24V"}),
        )
        .unwrap();
        assert_eq!(points(&h), 2);
        h.apply("remove_device", &json!({"device": "-K1"})).unwrap();
        // The marker on page 2 lost its wire with the relay; its partner on page 1 still has one.
        assert_eq!(points(&h), 2);
        let said = h.apply("clean_leftovers", &json!({})).unwrap();
        assert!(said.contains("1 leftover"), "{said}");
        assert!(
            said.contains("24V on page 1"),
            "the wired lone point is reported: {said}"
        );
        assert_eq!(points(&h), 1, "the one that still carries a wire stays");
        // Nothing more to do now but report.
        let again = h.apply("clean_leftovers", &json!({})).unwrap();
        assert!(again.contains("Nothing bare"), "{again}");
    }

    #[test]
    fn what_the_project_already_had_is_never_cleaned() {
        let mut h = host();
        h.apply("place_symbol", &json!({"symbol": "fuse", "page": "1"}))
            .unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/coils/relay", "page": "2"}),
        )
        .unwrap();
        h.apply(
            "connect",
            &json!({"from": "-F1:2", "to": "-K1:A1", "name": "24V"}),
        )
        .unwrap();
        h.apply("remove_device", &json!({"device": "-K1"})).unwrap();
        // The turn ends; the draft becomes the project the next turn starts from.
        let mut next = EngineerHost::new(
            h.draft().clone(),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        let said = next.apply("clean_leftovers", &json!({})).unwrap();
        assert!(said.contains("Nothing bare"), "{said}");
        assert_eq!(points(&next), 2);
    }

    #[test]
    fn bare_terminals_go_too_and_the_change_set_replays_on_the_real_project() {
        let mut h = host();
        h.apply("place_symbol", &json!({"symbol": "fuse", "page": "1"}))
            .unwrap();
        h.apply(
            "supply_pins",
            &json!({"page": "1", "supply": {"L1": ["-F1:1"], "N": ["-F1:2"]}}),
        )
        .unwrap();
        let terminals = |p: &Project| {
            p.symbols()
                .filter(|s| matches!(s.role, SymbolRole::Terminal { .. }))
                .count()
        };
        assert!(terminals(h.draft()) >= 2);
        h.apply("remove_device", &json!({"device": "-F1"})).unwrap();
        let said = h.apply("clean_leftovers", &json!({})).unwrap();
        assert!(said.contains("leftover"), "{said}");
        assert_eq!(terminals(h.draft()), 0);
        // The same steps on a fresh copy of the project land on the same result.
        let mut doc = novo_core::Document::new(Project::new("T"));
        let res = Resources::new(Vec::new());
        let setup = [
            ("add_page", json!({"name": "1"})),
            ("add_page", json!({"name": "2"})),
        ];
        let mut steps = Vec::new();
        for (a, args) in &setup {
            steps.push(crate::engineer::Step {
                action: (*a).into(),
                args: args.clone(),
                summary: String::new(),
                note: None,
            });
        }
        steps.extend(h.steps().iter().skip(2).cloned());
        crate::engineer::host::commit(&mut doc, &res, &steps, "replay").unwrap();
        assert_eq!(terminals(doc.project()), 0);
    }
}
