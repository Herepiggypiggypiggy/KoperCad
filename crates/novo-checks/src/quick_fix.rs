//! One-click repairs for the problems that have only one sensible answer.

use novo_core::{AnyId, Command, DeviceId, Project, SymbolRole};

use crate::{PinFix, Problem, ProblemKind, pin_fix};

/// The repair of `problem`, or `None` when choosing it takes a person. One undo step.
pub fn quick_fix(project: &Project, problem: &Problem) -> Option<PinFix> {
    match problem.kind {
        ProblemKind::PinNames | ProblemKind::Plc => pin_fix(project, problem),
        ProblemKind::ZeroLengthWire => remove(&problem.at, "Delete the empty wire"),
        // Two wires between the same pins: the second goes. One wire across a device: it goes.
        ProblemKind::RedundantWire => remove(
            problem
                .at
                .get(1..)
                .filter(|r| !r.is_empty())
                .unwrap_or(&problem.at),
            "Delete the extra wire",
        ),
        ProblemKind::DanglingJunction => remove(&problem.at, "Delete the junction"),
        ProblemKind::DuplicateTag => retag(project, problem),
        _ => None,
    }
}

fn remove(ids: &[AnyId], label: &str) -> Option<PinFix> {
    let commands: Vec<Command> = ids.iter().map(|&id| Command::Remove { id }).collect();
    batch(label.to_owned(), commands, None)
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
}
