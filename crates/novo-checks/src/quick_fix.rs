//! One-click repairs for the problems that have only one sensible answer.

use novo_core::{AnyId, Command, DeviceId, Project, SymbolRole};

use crate::{PinFix, Problem, ProblemKind, pin_fix};

/// The repair of `problem`, or `None` when choosing it takes a person. One undo step.
pub fn quick_fix(project: &Project, problem: &Problem) -> Option<PinFix> {
    match problem.kind {
        ProblemKind::PinNames | ProblemKind::Plc => pin_fix(project, problem),
        ProblemKind::ZeroLengthWire => remove(&problem.at, "Delete the empty wire"),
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
    use novo_core::WireId;

    fn removed(wires: &[u64]) -> Vec<AnyId> {
        let at = wires.iter().map(|&n| AnyId::Wire(WireId(n))).collect();
        let problem = Problem::new(ProblemKind::RedundantWire, at, "x".into());
        let fix = quick_fix(&Project::default(), &problem).expect("a repair");
        let Command::Batch { commands, .. } = fix.command else {
            panic!("one undo step");
        };
        commands
            .into_iter()
            .map(|c| match c {
                Command::Remove { id } => id,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_redundant_wire_repair_keeps_the_first_of_two_and_removes_a_lone_one() {
        assert_eq!(removed(&[1, 2]), [AnyId::Wire(WireId(2))]);
        assert_eq!(removed(&[1]), [AnyId::Wire(WireId(1))]);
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
}
