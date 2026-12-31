//! One-click repairs for the problems that have only one sensible answer.

use novo_core::{AnyId, Command, DeviceId, Endpoint, Project, SymbolRole};

use crate::{PinFix, Problem, ProblemKind, pin_fix};

/// The repair of `problem`, or `None` when choosing it takes a person. One undo step.
pub fn quick_fix(project: &Project, problem: &Problem) -> Option<PinFix> {
    // The list can be older than the drawing: nothing is repaired around a thing that is gone.
    let wire_gone = |id: &AnyId| matches!(*id, AnyId::Wire(w) if project.wire(w).is_none());
    if problem.at.iter().any(wire_gone) {
        return None;
    }
    match problem.kind {
        ProblemKind::PinNames | ProblemKind::Plc => pin_fix(project, problem),
        ProblemKind::ZeroLengthWire => remove_empty_wire(project, &problem.at),
        ProblemKind::RedundantWire => remove_extra_wire(project, &problem.at),
        ProblemKind::DanglingJunction => remove(&problem.at, "Delete the junction"),
        ProblemKind::DuplicateTag => retag(project, problem),
        _ => None,
    }
}

fn remove(ids: &[AnyId], label: &str) -> Option<PinFix> {
    let commands: Vec<Command> = ids.iter().map(|&id| Command::Remove { id }).collect();
    batch(label.to_owned(), commands, None)
}

/// A wire of no length can still be the connection (a pin to a junction on it), so it goes
/// only when other wires keep its ends joined, or one end leads nowhere else.
fn remove_empty_wire(project: &Project, at: &[AnyId]) -> Option<PinFix> {
    let [AnyId::Wire(id)] = at else {
        return None;
    };
    let wire = project.wire(*id)?;
    let others = || project.wires().filter(|w| w.id != *id);
    let leads_nowhere = |end: Endpoint| {
        matches!(end, Endpoint::Free { .. })
            || (matches!(end, Endpoint::Junction { .. })
                && !others().any(|w| w.ends().contains(&end)))
    };
    let mut seen = vec![wire.from];
    let mut next = 0;
    while next < seen.len() {
        let here = seen[next];
        next += 1;
        for w in others() {
            if w.ends().contains(&here) {
                for end in w.ends() {
                    if !seen.contains(&end) {
                        seen.push(end);
                    }
                }
            }
        }
    }
    let kept = seen.contains(&wire.to) || leads_nowhere(wire.from) || leads_nowhere(wire.to);
    if !kept {
        return None;
    }
    remove(at, "Delete the empty wire")
}

/// Two wires between the same pins: the one that says less goes, the second when neither says
/// anything. With a number, colour, size or core on both, which to keep takes a person. One
/// wire across a device goes.
fn remove_extra_wire(project: &Project, at: &[AnyId]) -> Option<PinFix> {
    let label = "Delete the extra wire";
    if at.len() < 2 {
        return remove(at, label);
    }
    let says_something = |id: &AnyId| {
        let AnyId::Wire(w) = *id else { return false };
        project.cable_of_wire(w).is_some()
            || project.wire(w).is_some_and(|w| {
                w.number.as_deref().is_some_and(|n| !n.is_empty())
                    || w.color.is_some()
                    || w.cross_section_mm2.is_some()
                    || w.potential.is_some()
                    || !w.properties.is_empty()
            })
    };
    let (kept, bare): (Vec<AnyId>, Vec<AnyId>) = at.iter().copied().partition(says_something);
    match kept.len() {
        0 => remove(&bare[1..], label),
        1 => remove(&bare, label),
        _ => None,
    }
}

fn batch(label: String, commands: Vec<Command>, note: Option<String>) -> Option<PinFix> {
    if commands.is_empty() {
        return None;
    }
    Some(PinFix {
        command: Command::Batch {
            label: label.clone(),
            commands,
        },
        label,
        note,
    })
}

/// Every device after the first gets the next free number of its letter.
fn retag(project: &Project, problem: &Problem) -> Option<PinFix> {
    let mut devices: Vec<DeviceId> = Vec::new();
    for &id in &problem.at {
        let device = match id {
            AnyId::Device(d) => Some(d),
            AnyId::Symbol(s) => project.symbol(s).and_then(|s| s.device()),
            _ => None,
        };
        if let Some(d) = device
            && !devices.contains(&d)
        {
            devices.push(d);
        }
    }
    // A contact drawn under its coil's tag wants linking to the coil, not a number of
    // its own: that takes a person.
    let loose_contact = |d: &DeviceId| {
        let symbols = project.symbols_of_device(*d);
        !symbols.is_empty()
            && symbols
                .iter()
                .all(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
    };
    if devices.iter().any(loose_contact) {
        return None;
    }
    // Repaired since the list was made: the tags differ now, and renumbering again would
    // change a device that is already unique.
    let tags: Vec<String> = devices
        .iter()
        .filter_map(|&d| project.device(d))
        .map(|d| d.tag.to_string())
        .collect();
    if tags.len() != devices.len() || tags.windows(2).any(|w| w[0] != w[1]) {
        return None;
    }
    // A cable under the same tag keeps the error after the devices are apart: a person's choice.
    if project
        .cables()
        .any(|c| tags.first().is_some_and(|t| c.tag.to_string() == *t))
    {
        return None;
    }
    let mut commands = Vec::new();
    let mut names = Vec::new();
    for (taken, &id) in (0..).zip(devices.iter().skip(1)) {
        let tag = &project.device(id)?.tag;
        if tag.letter_code().is_empty() {
            return None;
        }
        let number = project.next_tag_number(tag, tag.letter_code()) + taken;
        let tag = tag.with_number(number);
        names.push(tag.to_string());
        commands.push(Command::SetTag { device: id, tag });
    }
    batch(
        format!("Renumber to {}", names.join(", ")),
        commands,
        Some("The first device keeps its tag.".to_owned()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which of `n` bare wires between the same two junctions the repair removes.
    fn removed(n: usize) -> Vec<usize> {
        let mut project = Project::default();
        let wires = project
            .transact("wires", |tx| {
                let page = tx.add_page("1")?;
                let a = tx.add_junction(page, novo_core::Point::new(0.0, 0.0))?;
                let b = tx.add_junction(page, novo_core::Point::new(10.0, 0.0))?;
                (0..n)
                    .map(|_| tx.connect(a, b))
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
            .0;
        let at = wires.iter().map(|&w| AnyId::Wire(w)).collect();
        let problem = Problem::new(ProblemKind::RedundantWire, at, "x".into());
        let fix = quick_fix(&project, &problem).expect("a repair");
        let Command::Batch { commands, .. } = fix.command else {
            panic!("one undo step");
        };
        commands
            .into_iter()
            .map(|c| match c {
                Command::Remove { id: AnyId::Wire(w) } => {
                    wires.iter().position(|&x| x == w).unwrap()
                }
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_redundant_wire_repair_keeps_the_first_of_two_and_removes_a_lone_one() {
        assert_eq!(removed(2), [1]);
        assert_eq!(removed(1), [0]);
    }

    #[test]
    fn the_wire_that_carries_a_number_stays() {
        let mut project = Project::default();
        let wires = project
            .transact("wires", |tx| {
                let page = tx.add_page("1")?;
                let a = tx.add_junction(page, novo_core::Point::new(0.0, 0.0))?;
                let b = tx.add_junction(page, novo_core::Point::new(10.0, 0.0))?;
                Ok([tx.connect(a, b)?, tx.connect(a, b)?])
            })
            .unwrap()
            .0;
        let gone = |project: &Project| {
            let at = wires.iter().map(|&w| AnyId::Wire(w)).collect();
            let problem = Problem::new(ProblemKind::RedundantWire, at, "x".into());
            quick_fix(project, &problem).map(|fix| match fix.command {
                Command::Batch { commands, .. } => commands,
                other => panic!("{other:?}"),
            })
        };
        let number = |project: &mut Project, wire, n: &str| {
            project
                .transact("number", |tx| {
                    tx.update::<novo_core::Wire>(wire, |w| w.number = Some(n.to_owned()))
                })
                .unwrap();
        };
        number(&mut project, wires[1], "17");
        assert_eq!(
            gone(&project),
            Some(vec![Command::Remove {
                id: AnyId::Wire(wires[0])
            }])
        );
        number(&mut project, wires[0], "18");
        assert_eq!(gone(&project), None);
    }

    #[test]
    fn a_renumbering_already_done_is_not_done_again() {
        let mut project = Project::default();
        let ((a, b), _) = project
            .transact("devices", |tx| {
                let a = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
                let b = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
                Ok((a, b))
            })
            .unwrap();
        let at = vec![AnyId::Device(a), AnyId::Device(b)];
        let problem = Problem::new(ProblemKind::DuplicateTag, at, "x".into());
        assert!(quick_fix(&project, &problem).is_some());
        project
            .transact("renumber", |tx| {
                tx.update::<novo_core::Device>(b, |d| d.tag = novo_core::DeviceTag::product("K2"))
            })
            .unwrap();
        assert!(quick_fix(&project, &problem).is_none());
    }

    #[test]
    fn an_empty_wire_that_is_the_connection_is_not_offered() {
        let mut project = Project::default();
        let ((tie, other), _) = project
            .transact("wires", |tx| {
                let page = tx.add_page("1")?;
                let at = novo_core::Point::new(0.0, 0.0);
                let a = tx.add_junction(page, at)?;
                let b = tx.add_junction(page, at)?;
                let c = tx.add_junction(page, novo_core::Point::new(10.0, 0.0))?;
                let d = tx.add_junction(page, novo_core::Point::new(-10.0, 0.0))?;
                tx.connect(d, a)?;
                Ok((tx.connect(a, b)?, tx.connect(b, c)?))
            })
            .unwrap();
        let offered = |project: &Project, wire| {
            let problem = Problem::new(
                ProblemKind::ZeroLengthWire,
                vec![AnyId::Wire(wire)],
                "x".into(),
            );
            quick_fix(project, &problem).is_some()
        };
        assert!(!offered(&project, tie), "it joins the two wires");
        // With nothing beyond one end it joins nothing and may go.
        project.transact("cut", |tx| tx.remove(other)).unwrap();
        assert!(offered(&project, tie));
        assert!(!offered(&project, other), "a wire that is gone");
    }
}
