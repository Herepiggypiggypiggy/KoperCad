//! Which switch controls which light: switches and lights with the same
//! letter belong together, as on a drawn installation plan. Also the height
//! at which a point is mounted.

use std::collections::BTreeMap;

use novo_core::{Command, Project, SymbolId, SymbolInstance, SymbolRole, Value};
use novo_symbols::Pack;

use super::{circuit_of, natural, points};

/// Symbol property of a switch or light: its group letter.
pub const KEY_GROUP: &str = "plan.group";
/// Symbol property of a point: height of its middle above the floor, mm.
pub const KEY_HEIGHT: &str = "plan.height_mm";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Light,
    /// Switches at one place: single, series, double pole, dimmer, button.
    Switch,
    TwoWay,
    Intermediate,
}

/// What a point is as far as switching goes; `None` for sockets and others.
pub fn kind(symbol: &SymbolInstance) -> Option<Kind> {
    let path = Pack::path_of(&symbol.symbol.0);
    let name = path.strip_prefix("installation/")?;
    match name {
        "switch_two_way" => Some(Kind::TwoWay),
        "switch_intermediate" => Some(Kind::Intermediate),
        "dimmer" | "push_button" => Some(Kind::Switch),
        n if n.starts_with("switch") => Some(Kind::Switch),
        n if n.starts_with("light") || n.starts_with("luminaire") => Some(Kind::Light),
        _ => None,
    }
}

pub fn group_of(symbol: &SymbolInstance) -> Option<&str> {
    match symbol.properties.get(KEY_GROUP)? {
        Value::Text(t) if !t.is_empty() => Some(t),
        _ => None,
    }
}

pub fn height_of(symbol: &SymbolInstance) -> Option<f64> {
    match symbol.properties.get(KEY_HEIGHT)? {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        _ => None,
    }
}

fn set(symbol: SymbolId, key: &str, value: Option<Value>) -> Command {
    Command::SetProperty {
        target: symbol.into(),
        key: key.into(),
        value,
    }
}

/// The first letter no switch or light carries: a, b, ... z, aa, ab.
fn free_letter(project: &Project) -> String {
    let used: std::collections::BTreeSet<&str> =
        points(project, None).filter_map(group_of).collect();
    let letter = |mut n: usize| {
        let mut out = Vec::new();
        loop {
            out.push(b'a' + (n % 26) as u8);
            if n < 26 {
                break;
            }
            n = n / 26 - 1;
        }
        out.iter().rev().map(|&b| char::from(b)).collect::<String>()
    };
    (0..)
        .map(letter)
        .find(|l| !used.contains(l.as_str()))
        .unwrap_or_default()
}

/// Whether the selection holds both a switch and a light to tie together.
pub fn can_link(project: &Project, selected: &[SymbolId]) -> bool {
    let kinds: Vec<Kind> = selected
        .iter()
        .filter_map(|&s| kind(project.symbol(s)?))
        .collect();
    kinds.contains(&Kind::Light) && kinds.iter().any(|&k| k != Kind::Light)
}

/// Gives the selected switches and lights one letter: the one a selected
/// point already has (so a second two-way switch joins its group), else the
/// next free one.
pub fn link(project: &Project, selected: &[SymbolId]) -> Vec<Command> {
    let members: Vec<&SymbolInstance> = selected
        .iter()
        .filter_map(|&s| project.symbol(s))
        .filter(|s| kind(s).is_some())
        .collect();
    let mut letters: Vec<&str> = members.iter().filter_map(|s| group_of(s)).collect();
    letters.sort_by_key(|l| (l.len(), *l));
    let letter = letters
        .first()
        .map_or_else(|| free_letter(project), |l| (*l).to_owned());
    members
        .iter()
        .map(|s| set(s.id, KEY_GROUP, Some(Value::Text(letter.clone()))))
        .collect()
}

/// Takes the letter off the selected points.
pub fn unlink(project: &Project, selected: &[SymbolId]) -> Vec<Command> {
    selected
        .iter()
        .filter(|&&s| project.symbol(s).is_some_and(|s| group_of(s).is_some()))
        .map(|&s| set(s, KEY_GROUP, None))
        .collect()
}

/// States how high the selected points are mounted; `None` takes it away.
pub fn set_height(selected: &[SymbolId], mm: Option<f64>) -> Vec<Command> {
    selected
        .iter()
        .map(|&s| set(s, KEY_HEIGHT, mm.map(Value::Float)))
        .collect()
}

fn tag(project: &Project, symbol: &SymbolInstance) -> String {
    let device = match symbol.role {
        SymbolRole::Device { device, .. } => project.device(device),
        _ => None,
    };
    device.map_or_else(String::new, |d| {
        d.tag.to_string().trim_start_matches('-').to_owned()
    })
}

fn names(project: &Project, members: &[&SymbolInstance]) -> String {
    let mut tags: Vec<String> = members.iter().map(|s| tag(project, s)).collect();
    tags.sort_by_cached_key(|t| natural(t));
    tags.join(" and ")
}

/// What does not add up between switches and lights: each entry is the text
/// and the points it is about. Silent until a first letter is given.
pub fn problems(project: &Project) -> Vec<(String, Vec<SymbolId>)> {
    let mut groups: BTreeMap<(usize, &str), Vec<&SymbolInstance>> = BTreeMap::new();
    let mut loose = Vec::new();
    for s in points(project, None).filter(|s| kind(s).is_some()) {
        match group_of(s) {
            Some(g) => groups.entry((g.len(), g)).or_default().push(s),
            None => loose.push(s),
        }
    }
    if groups.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for ((_, letter), members) in &groups {
        let of = |k: Kind| -> Vec<&SymbolInstance> {
            members
                .iter()
                .copied()
                .filter(|s| kind(s) == Some(k))
                .collect()
        };
        let lights = of(Kind::Light);
        let (one_place, two_way, between) =
            (of(Kind::Switch), of(Kind::TwoWay), of(Kind::Intermediate));
        let ids: Vec<SymbolId> = members.iter().map(|s| s.id).collect();
        let mut note = |text: String| out.push((format!("Group {letter}: {text}"), ids.clone()));
        let switches = members.len() - lights.len();
        if lights.is_empty() {
            note("has a switch but no light".into());
        }
        if switches == 0 {
            note("has a light but no switch".into());
        }
        if two_way.len() == 1 && one_place.is_empty() {
            note(format!(
                "{} is a two-way switch and needs a second one",
                names(project, &two_way)
            ));
        }
        if switches > 1 && !one_place.is_empty() {
            note(format!(
                "{} cannot work one light from two places; use two-way switches",
                names(project, &one_place)
            ));
        }
        if !between.is_empty() && two_way.len() < 2 {
            note("an intermediate switch goes between two two-way switches".into());
        }
        let mut circuits: Vec<_> = members
            .iter()
            .filter_map(|s| circuit_of(project, s))
            .collect();
        circuits.sort_unstable();
        circuits.dedup();
        if circuits.len() > 1 {
            note("its switches and lights are on different circuits".into());
        }
    }
    for s in loose {
        // A circuit that has letters should have them on every point.
        let circuit = circuit_of(project, s);
        let lettered = groups
            .values()
            .flatten()
            .any(|m| circuit_of(project, m) == circuit);
        if lettered {
            let what = if kind(s) == Some(Kind::Light) {
                "no switch letter yet"
            } else {
                "switches no light yet"
            };
            out.push((format!("{}: {what}", tag(project, s)), vec![s.id]));
        }
    }
    out
}
