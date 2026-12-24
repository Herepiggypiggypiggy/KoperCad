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

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Document, PageId, Placement, Point};

    use super::super::assign;
    use super::*;

    fn plan_page() -> (Document, PageId) {
        let mut doc = Document::default();
        let page = doc.transact("page", |tx| tx.add_page("1")).expect("page").0;
        (doc, page)
    }

    fn place(doc: &mut Document, page: PageId, symbol: &str, tag: &str) -> SymbolId {
        let symbol = format!("iec/installation/{symbol}");
        doc.transact("place", |tx| {
            let device = tx.add_device(DeviceTag::parse(tag)?, "")?;
            tx.place_symbol(
                page,
                symbol.as_str(),
                Placement::at(Point::new(40.0, 40.0)),
                Vec::new(),
                SymbolRole::Device { device, main: true },
            )
        })
        .expect("place")
        .0
    }

    fn run(doc: &mut Document, commands: Vec<Command>) {
        for c in commands {
            doc.execute(c).expect("command");
        }
    }

    fn letter(doc: &Document, s: SymbolId) -> Option<String> {
        group_of(doc.project().symbol(s).expect("point")).map(str::to_owned)
    }

    fn texts(doc: &Document) -> Vec<String> {
        problems(doc.project()).into_iter().map(|p| p.0).collect()
    }

    #[test]
    fn linking_takes_the_next_letter_and_a_selected_letter_is_kept() {
        let (mut doc, p) = plan_page();
        let e1 = place(&mut doc, p, "light_ceiling", "-E1");
        let e2 = place(&mut doc, p, "light_wall", "-E2");
        let s1 = place(&mut doc, p, "switch_two_way", "-S1");
        let s2 = place(&mut doc, p, "switch_two_way", "-S2");
        let s3 = place(&mut doc, p, "switch_single", "-S3");
        let socket = place(&mut doc, p, "socket", "-X1");
        assert!(!can_link(doc.project(), &[e1, socket]), "no switch");
        assert!(!can_link(doc.project(), &[s1, s2]), "no light");
        assert!(can_link(doc.project(), &[s1, e1]));

        let c = link(doc.project(), &[s1, e1, socket]);
        run(&mut doc, c);
        assert_eq!(letter(&doc, e1).as_deref(), Some("a"));
        assert_eq!(letter(&doc, socket), None, "a socket is not switched");
        let c = link(doc.project(), &[s3, e2]);
        run(&mut doc, c);
        assert_eq!(letter(&doc, e2).as_deref(), Some("b"));
        let c = link(doc.project(), &[s2, e1]);
        run(&mut doc, c);
        assert_eq!(letter(&doc, s2).as_deref(), Some("a"), "joins the group");
        assert!(texts(&doc).is_empty(), "{:?}", texts(&doc));

        let c = unlink(doc.project(), &[s2, socket]);
        assert_eq!(c.len(), 1, "only what had a letter");
        run(&mut doc, c);
        assert_eq!(letter(&doc, s2), None);
    }

    #[test]
    fn groups_that_cannot_be_wired_are_named() {
        let (mut doc, p) = plan_page();
        let e1 = place(&mut doc, p, "light_ceiling", "-E1");
        assert!(texts(&doc).is_empty(), "silent before the first letter");
        let s1 = place(&mut doc, p, "switch_two_way", "-S1");
        let c = link(doc.project(), &[s1, e1]);
        run(&mut doc, c);
        assert_eq!(
            texts(&doc),
            ["Group a: S1 is a two-way switch and needs a second one"]
        );

        let s2 = place(&mut doc, p, "switch_single", "-S2");
        let c = link(doc.project(), &[s2, e1]);
        run(&mut doc, c);
        assert_eq!(
            texts(&doc),
            ["Group a: S2 cannot work one light from two places; use two-way switches"]
        );

        let c = unlink(doc.project(), &[s1, s2]);
        run(&mut doc, c);
        assert_eq!(
            texts(&doc),
            [
                "Group a: has a light but no switch",
                "S1: switches no light yet",
                "S2: switches no light yet"
            ]
        );

        let c = link(doc.project(), &[s2, e1]);
        run(&mut doc, c);
        let c = unlink(doc.project(), &[e1]);
        run(&mut doc, c);
        assert_eq!(
            texts(&doc),
            [
                "Group a: has a switch but no light",
                "E1: no switch letter yet",
                "S1: switches no light yet"
            ]
        );

        let i1 = place(&mut doc, p, "switch_intermediate", "-S3");
        let c = link(doc.project(), &[i1, e1, s1]);
        run(&mut doc, c);
        assert!(
            texts(&doc)
                .iter()
                .any(|t| t.ends_with("goes between two two-way switches")),
            "{:?}",
            texts(&doc)
        );
    }

    #[test]
    fn a_group_over_two_circuits_is_named() {
        let (mut doc, p) = plan_page();
        let e1 = place(&mut doc, p, "light_ceiling", "-E1");
        let s1 = place(&mut doc, p, "switch_single", "-S1");
        let breaker = |doc: &mut Document, tag: &str| {
            doc.transact("breaker", |tx| tx.add_device(DeviceTag::parse(tag)?, ""))
                .expect("breaker")
                .0
        };
        let (f1, f2) = (breaker(&mut doc, "-F1"), breaker(&mut doc, "-F2"));
        run(&mut doc, assign(&[e1], Some(f1)));
        run(&mut doc, assign(&[s1], Some(f2)));
        let c = link(doc.project(), &[s1, e1]);
        run(&mut doc, c);
        assert_eq!(
            texts(&doc),
            ["Group a: its switches and lights are on different circuits"]
        );
    }

    #[test]
    fn a_mounting_height_is_stored_and_taken_away() {
        let (mut doc, p) = plan_page();
        let x = place(&mut doc, p, "socket", "-X1");
        run(&mut doc, set_height(&[x], Some(1100.0)));
        let height = |doc: &Document| height_of(doc.project().symbol(x).expect("socket"));
        assert_eq!(height(&doc), Some(1100.0));
        run(&mut doc, set_height(&[x], None));
        assert_eq!(height(&doc), None);
    }
}
