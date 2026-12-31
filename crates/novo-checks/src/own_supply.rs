//! A frequency drive's statement of the supplies it makes itself (device property
//! [`novo_sim::OWN_SUPPLY_KEY`]) that the simulation cannot follow: a name that is no supply of
//! the project, or a device that is not a drive with its mains wired. Without this the statement
//! is ignored and the supply stays on in the simulation when the drive has no mains.

use novo_core::AnyId;
use novo_sim::OwnSupplyProblem;

use crate::safety_link::tag_of;
use crate::{Context, Problem, ProblemKind};

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for (device, problem) in novo_sim::own_supply_problems(project) {
        let tag = tag_of(project, device);
        let message = match problem {
            OwnSupplyProblem::UnknownName(name) => format!(
                "{tag} states `{name}` as its own supply, but the project has no supply of that \
                 name. The simulation ignores it: correct the {key} property or name the \
                 potential.",
                key = novo_sim::OWN_SUPPLY_KEY
            ),
            OwnSupplyProblem::NotADrive => format!(
                "{tag} has a {key} property, but it is followed only for a frequency drive with \
                 its mains wired. The simulation ignores it.",
                key = novo_sim::OWN_SUPPLY_KEY
            ),
        };
        let mut at: Vec<AnyId> = project
            .symbols_of_device(device)
            .iter()
            .map(|s| AnyId::Symbol(s.id))
            .collect();
        if at.is_empty() {
            at.push(AnyId::Device(device));
        }
        out.push(Problem::new(ProblemKind::OwnSupplyIgnored, at, message));
    }
}
