//! The main switch is in every load's path: in the wire list of every shipped example that has
//! one, nothing but the incoming strip is on its supply side, and every phase connection behind it
//! is wired to it. A workshop that builds from the list cannot leave the switch out or go round it.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{Endpoint, PotentialKind, Project, SymbolRole};
use novo_reports::{Report, WireList};

use crate::shipped_examples::examples;

/// Device property of a circuit that is meant to be fed from before the switch.
const EXCEPTED: &str = "excepted_circuit";

fn find(parent: &mut BTreeMap<String, String>, a: &str) -> String {
    let next = parent
        .entry(a.to_owned())
        .or_insert_with(|| a.to_owned())
        .clone();
    if next == a {
        return next;
    }
    let root = find(parent, &next);
    parent.insert(a.to_owned(), root.clone());
    root
}

/// The wire list as joined groups of pin designations.
fn groups(project: &Project) -> BTreeMap<String, String> {
    let mut parent = BTreeMap::new();
    for row in WireList
        .generate(project)
        .sections
        .iter()
        .flat_map(|s| &s.rows)
    {
        let (from, to) = (row.cells[1].to_string(), row.cells[2].to_string());
        let (a, b) = (find(&mut parent, &from), find(&mut parent, &to));
        parent.insert(a, b);
    }
    let keys: Vec<String> = parent.keys().cloned().collect();
    keys.into_iter()
        .map(|k| {
            let root = find(&mut parent, &k);
            (k, root)
        })
        .collect()
}

/// What goes round the main switch in one project.
fn bypasses(project: &Project, checked: &mut usize) -> Vec<String> {
    let mut failures = Vec::new();
    let netlist = project.netlist();
    let groups = groups(project);
    let switches: BTreeSet<String> = project
        .devices()
        .filter(|d| {
            project
                .symbols_of_device(d.id)
                .iter()
                .any(|s| s.symbol.0.contains("switch_disconnector"))
        })
        .flat_map(|d| ["1", "3", "5"].map(|pin| format!("{}:{pin}", d.tag)))
        .collect();
    let switch_loads: BTreeSet<String> = switches
        .iter()
        .filter_map(|pin| {
            let (tag, line) = pin.rsplit_once(':')?;
            let load = line.parse::<u32>().ok()? + 1;
            Some(format!("{tag}:{load}"))
        })
        .collect();
    for device in project.devices() {
        let symbols = project.symbols_of_device(device.id);
        if !symbols
            .iter()
            .any(|s| s.symbol.0.contains("switch_disconnector"))
        {
            continue;
        }
        let tag = device.tag.to_string();
        for (line, load) in [("1", "2"), ("3", "4"), ("5", "6")] {
            let (line, load) = (format!("{tag}:{line}"), format!("{tag}:{load}"));
            // A pole that the drawing wires has a row in the list and a name behind it.
            let wired = netlist.nets().iter().any(|n| {
                n.endpoints.len() > 1
                    && n.endpoints.iter().any(|e| {
                        e.as_pin()
                            .is_some_and(|p| project.pin_designation(p).as_deref() == Some(&load))
                    })
            });
            if wired && !groups.contains_key(&load) {
                failures.push(format!("{load} is wired in the drawing and has no row"));
            }
            if let Some(group) = groups.get(&line) {
                // Only the incoming strip (and an excepted circuit) may share the supply side.
                for (pin, _) in groups.iter().filter(|(p, g)| *g == group && **p != line) {
                    let name = pin.split(':').next().unwrap_or_default();
                    // Another main switch on the same supply is not a way round this one.
                    if !name.ends_with("-X0") && !excepted(project, name) && !switches.contains(pin)
                    {
                        failures.push(format!("{pin} is wired to the supply side of {line}"));
                    }
                }
            }
            // Every connection point on a net that is named like the load side is wired to
            // a main switch's load side, however the name is brought there.
            let Some(out) = netlist.nets().iter().find(|n| {
                n.endpoints.iter().any(|e| {
                    e.as_pin()
                        .is_some_and(|p| project.pin_designation(p).as_deref() == Some(&load))
                })
            }) else {
                continue;
            };
            let Some(&potential) = out.defined.iter().find(|p| {
                project
                    .potential(**p)
                    .is_some_and(|p| p.kind == PotentialKind::Line)
            }) else {
                // A neutral pole has its own name; a pole with none at all is a gap.
                if wired && out.defined.is_empty() {
                    failures.push(format!("{load} carries no name of its own"));
                }
                continue;
            };
            *checked += 1;
            let behind: BTreeSet<&String> = switch_loads
                .iter()
                .filter_map(|pin| groups.get(pin))
                .collect();
            let pins: BTreeSet<String> = netlist
                .nets()
                .iter()
                .filter(|n| n.defined.contains(&potential))
                .flat_map(|n| n.endpoints.iter())
                .filter_map(|e: &Endpoint| e.as_pin())
                // A potential definition or interruption point is not a connection point.
                .filter(|p| {
                    project.symbol(p.symbol).is_some_and(|s| {
                        matches!(
                            s.role,
                            SymbolRole::Device { .. } | SymbolRole::Terminal { .. }
                        )
                    })
                })
                .filter_map(|p| project.pin_designation(p))
                .filter(|pin| {
                    let name = pin.split(':').next().unwrap_or_default();
                    !switches.contains(pin) && !name.ends_with("-X0") && !excepted(project, name)
                })
                .collect();
            for pin in &pins {
                if !groups.get(pin).is_some_and(|g| behind.contains(g)) {
                    failures.push(format!("no wire path from {load} to {pin}"));
                }
            }
        }
    }
    failures
}

fn excepted(project: &Project, tag: &str) -> bool {
    project
        .devices()
        .any(|d| d.tag.to_string() == tag && d.properties.contains_key(EXCEPTED))
}

#[test]
fn every_load_of_a_shipped_example_is_wired_through_its_main_switch() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for example in examples() {
        failures.extend(
            bypasses(example.project(), &mut checked)
                .into_iter()
                .map(|f| format!("{}: {f}", example.id)),
        );
    }
    assert!(
        failures.is_empty(),
        "{} fault(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
    // The shipped and kit examples have well over ten three-pole main switches.
    assert!(checked >= 30, "only {checked} switch poles were checked");
}

/// A link keeps its own size: two places that only share the name behind the switch do not
/// lend each other their cross-sections, which the cut list would read. These examples have no
/// drawn net with two sizes, so no row of theirs may have two.
#[test]
fn a_link_behind_the_main_switch_has_one_size() {
    let one_size = [
        "hoist-basic",
        "site-plant",
        "process-site",
        "house-board-ev",
    ];
    let mut failures = Vec::new();
    let mut checked = 0;
    for example in examples().iter().filter(|e| one_size.contains(&e.id)) {
        checked += 1;
        for row in WireList
            .generate(example.project())
            .sections
            .iter()
            .flat_map(|s| &s.rows)
        {
            let size = row.cells[5].to_string();
            if size.contains(", ") {
                failures.push(format!(
                    "{}: {} to {} has {size}",
                    example.id, row.cells[1], row.cells[2]
                ));
            }
        }
    }
    assert_eq!(checked, one_size.len(), "an example is gone or renamed");
    assert!(
        failures.is_empty(),
        "{} row(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The cross-section of one row; the smallest, where a row lists several.
fn section(cell: &str) -> Option<f64> {
    cell.split(',')
        .filter_map(|s| s.trim().parse::<f64>().ok())
        .min_by(f64::total_cmp)
}

/// What a row asks of its wire: the size listed, or for a link flagged as drawn thinner the size
/// under "Needs mm²" (which may carry a word such as "(estimate)").
fn asked(mm2: &str, needs: &str, sizing: &str) -> Option<f64> {
    match sizing.contains("drawn ") {
        true => needs.split_whitespace().next()?.parse().ok(),
        false => section(mm2),
    }
}

/// The links behind each main switch that are thinner than what they feed, walking the wire
/// list from the switch's load pin. A device ends the walk: no row goes through it, so a
/// protective device limits what is behind it by itself.
fn thin_links(project: &Project) -> Vec<String> {
    let mut at: BTreeMap<String, Vec<(String, Option<f64>)>> = BTreeMap::new();
    for row in WireList
        .generate(project)
        .sections
        .iter()
        .flat_map(|s| &s.rows)
    {
        let (from, to) = (row.cells[1].to_string(), row.cells[2].to_string());
        let cell = |i: usize| row.cells[i].to_string();
        let size = asked(&cell(5), &cell(10), &cell(11));
        at.entry(from.clone()).or_default().push((to.clone(), size));
        at.entry(to).or_default().push((from, size));
    }
    /// The largest section at or behind `pin`, and the thin links on the way.
    fn walk(
        at: &BTreeMap<String, Vec<(String, Option<f64>)>>,
        pin: &str,
        seen: &mut BTreeSet<String>,
        thin: &mut Vec<String>,
    ) -> f64 {
        let mut largest = 0.0_f64;
        for (next, size) in at.get(pin).into_iter().flatten() {
            if !seen.insert(next.clone()) {
                continue;
            }
            let behind = walk(at, next, seen, thin);
            if let Some(size) = *size {
                if size < behind {
                    thin.push(format!(
                        "{pin} to {next} is {size} mm2, {behind} mm2 behind it"
                    ));
                }
                largest = largest.max(size);
            }
            largest = largest.max(behind);
        }
        largest
    }
    let mut thin = Vec::new();
    for device in project.devices() {
        if !project
            .symbols_of_device(device.id)
            .iter()
            .any(|s| s.symbol.0.contains("switch_disconnector"))
        {
            continue;
        }
        for pole in ["2", "4", "6", "8"] {
            let pin = format!("{}:{pole}", device.tag);
            let mut seen = BTreeSet::from([pin.clone()]);
            walk(&at, &pin, &mut seen, &mut thin);
        }
    }
    thin
}

#[test]
fn no_link_behind_a_main_switch_is_thinner_than_what_it_feeds() {
    let mut failures = Vec::new();
    for example in examples() {
        let thin = thin_links(example.project());
        if !thin.is_empty() {
            failures.push(format!(
                "{}: {} thin, first {}",
                example.id,
                thin.len(),
                thin[0]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The wire out of the main switch carries what the incoming wire carries: it is judged the same
/// and drawn no thinner, not sized for the one feeder it happens to run to first.
#[test]
fn the_wire_out_of_the_main_switch_is_judged_like_the_wire_into_it() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for example in examples() {
        let project = example.project();
        let rows: Vec<Vec<String>> = WireList
            .generate(project)
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| r.cells.iter().map(ToString::to_string).collect())
            .collect();
        for device in project.devices() {
            let is_switch = project
                .symbols_of_device(device.id)
                .iter()
                .any(|s| s.symbol.0.contains("switch_disconnector"));
            if !is_switch {
                continue;
            }
            for (line, load) in [("1", "2"), ("3", "4"), ("5", "6")] {
                let end = |pin: &str| format!("{}:{pin}", device.tag);
                let (into_pin, out_pin) = (end(line), end(load));
                let Some(into) = rows.iter().find(|r| r[2] == into_pin) else {
                    continue;
                };
                for out in rows.iter().filter(|r| r[1] == out_pin) {
                    checked += 1;
                    let thinner =
                        asked(&out[5], &out[10], &out[11]) < asked(&into[5], &into[10], &into[11]);
                    // A link flagged as drawn thinner asks for the supply's size instead.
                    let judged_apart =
                        !out[11].contains("drawn ") && !into[10].is_empty() && out[10] != into[10];
                    if thinner || judged_apart {
                        failures.push(format!(
                            "{} {}: in {} needs {:?}, out {} needs {:?}",
                            example.id,
                            end(load),
                            into[5],
                            into[10],
                            out[5],
                            out[10]
                        ));
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no main switch was checked");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A thin wire drawn behind the switch keeps its size in the lists, shows what it needs and is
/// never "ok".
#[test]
fn a_thin_wire_behind_the_main_switch_is_never_ok() {
    let example = examples()
        .iter()
        .find(|e| e.id == "production-hall-mcc")
        .expect("the example");
    let rows: Vec<Vec<String>> = WireList
        .generate(example.project())
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .map(|r| r.cells.iter().map(ToString::to_string).collect::<Vec<_>>())
        .filter(|c| c[11].contains("drawn "))
        .collect();
    assert!(!rows.is_empty(), "no thin wire is reported");
    for r in &rows {
        assert!(!r[11].starts_with("ok"), "{r:?}");
        assert!(
            r[11].contains(&format!("drawn {}, carries", r[5])),
            "the size is not the drawn one: {r:?}"
        );
        assert!(asked(&r[5], &r[10], &r[11]) > section(&r[5]), "{r:?}");
    }
    let cut = novo_reports::WireCut.generate(example.project());
    assert!(
        cut.sections
            .iter()
            .flat_map(|s| &s.rows)
            .any(|r| r.cells.iter().any(|c| c.to_string().contains("(supply "))),
        "the cut list does not say what a thin link carries"
    );
}
