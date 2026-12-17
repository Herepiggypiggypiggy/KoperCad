//! Coordination type of motor starters (IEC 60947-4-1) against what the
//! project needs. Reads the maker's statement from the devices
//! (`coordination_type`, `coordination_ka`, see
//! [`crate::protection::map`]) or a maker row for the exact protective
//! device and contactor (`coordination_pairs`, see [`crate::protection::pairs`]); says nothing when nothing is stated.

use novo_core::Netlist;

use crate::protection::map::{StarterVerdict, starter_rows};
use crate::protection::model::Study;
use crate::{Context, Problem, ProblemKind};

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let study = Study::read(project, netlist);
    if study.devices.is_empty() {
        return;
    }
    // The Issues list reads what the parts of the project carry; tables a
    // person keeps in a file are added in the Protection window only.
    let (tables, _) = crate::protection::pairs::project_tables(project);
    for row in starter_rows(&study, project, &tables) {
        if !matches!(
            row.verdict,
            StarterVerdict::TypeTooLow
                | StarterVerdict::BelowIk
                | StarterVerdict::BelowVoltage
                | StarterVerdict::NotInTable
        ) {
            continue;
        }
        let symbols = project
            .symbols()
            .filter(|s| {
                s.device()
                    .is_some_and(|d| row.devices.contains(&d) || d == study.devices[row.scpd].id)
            })
            .map(|s| s.id.into())
            .collect::<Vec<_>>();
        if symbols.is_empty() {
            continue;
        }
        out.push(Problem::new(
            ProblemKind::StarterCoordination,
            symbols,
            row.text(),
        ));
    }
}
