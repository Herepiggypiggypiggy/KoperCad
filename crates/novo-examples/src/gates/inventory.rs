//! The twelve component groups of an example (design section 1) with what the built project holds.

use novo_core::{DeviceKind, PageKind, Project};

use super::{ExampleSpec, Roots, Status};

/// The twelve groups, in the design's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Structure,
    Pages,
    Symbols,
    Wiring,
    TerminalsCables,
    Plc,
    Parts,
    Cabinet,
    Heat,
    Simulation,
    Norms,
    Outputs,
}

impl Group {
    pub const ALL: [Group; 12] = [
        Group::Structure,
        Group::Pages,
        Group::Symbols,
        Group::Wiring,
        Group::TerminalsCables,
        Group::Plc,
        Group::Parts,
        Group::Cabinet,
        Group::Heat,
        Group::Simulation,
        Group::Norms,
        Group::Outputs,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Structure => "1 Structure",
            Group::Pages => "2 Pages",
            Group::Symbols => "3 Symbols and devices",
            Group::Wiring => "4 Wiring",
            Group::TerminalsCables => "5 Terminals and cables",
            Group::Plc => "6 PLC and I/O",
            Group::Parts => "7 Parts",
            Group::Cabinet => "8 Cabinet",
            Group::Heat => "9 Heat and airflow",
            Group::Simulation => "10 Simulation",
            Group::Norms => "11 Norms and checks",
            Group::Outputs => "12 Outputs and teaching",
        }
    }
}

/// A group's status and the counts behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupCell {
    pub status: Status,
    pub detail: String,
}

fn cell(status: Status, detail: impl Into<String>) -> GroupCell {
    GroupCell {
        status,
        detail: detail.into(),
    }
}

/// Counts every group for a built project. Groups 8 to 12 reuse the gate measurements so the two
/// tables never disagree.
pub fn inventory(spec: &ExampleSpec, p: &Project, roots: &Roots) -> Vec<(Group, GroupCell)> {
    let gate = |g| super::measure::gate(g, spec, p, roots);
    let from_gate = |g| {
        let c = gate(g);
        cell(c.status, c.detail)
    };
    let info = p.info();
    let structures = p.structures().count();
    let drawn = p
        .pages()
        .filter(|x| !matches!(x.kind, PageKind::Generated { .. }))
        .count();
    let generated = p.pages().count() - drawn;
    let devices = p.devices().count();
    let strips = p
        .devices()
        .filter(|d| matches!(d.kind, DeviceKind::TerminalStrip))
        .count();
    let symbols = p.symbols().count();
    let dupes = p.duplicate_tags().len();
    let wires = p.wires().count();
    let numbered = p.wires().filter(|w| w.number.is_some()).count();
    let sized = p.wires().filter(|w| w.cross_section_mm2.is_some()).count();
    let terminals = p.terminals().count();
    let cables = p.cables().count();
    let with_part = p.cables().filter(|c| c.part.is_some()).count();
    let parts = p.parts().count();
    let plc = gate(super::Gate::Plc);
    let described = !info.description.trim().is_empty();

    let mut out = Vec::new();
    out.push((
        Group::Structure,
        cell(
            if structures > 0 && described {
                Status::Done
            } else {
                Status::Partial
            },
            format!(
                "{structures} structures, description {}",
                if described { "yes" } else { "no" }
            ),
        ),
    ));
    out.push((
        Group::Pages,
        cell(
            if drawn >= 2 && generated > 0 {
                Status::Done
            } else {
                Status::Partial
            },
            format!("{drawn} drawn, {generated} generated"),
        ),
    ));
    out.push((
        Group::Symbols,
        cell(
            if devices > 0 && dupes == 0 {
                Status::Done
            } else {
                Status::Partial
            },
            format!(
                "{devices} devices ({strips} strips), {symbols} symbols, {dupes} duplicate tags"
            ),
        ),
    ));
    out.push((
        Group::Wiring,
        cell(
            if wires > 0 && numbered == wires && sized == wires {
                Status::Done
            } else if wires > 0 {
                Status::Partial
            } else {
                Status::Missing
            },
            format!(
                "{wires} wires, {numbered} numbered, {sized} sized, {} potentials",
                p.potentials().count()
            ),
        ),
    ));
    out.push((
        Group::TerminalsCables,
        cell(
            if terminals > 0 && cables > 0 && with_part == cables {
                Status::Done
            } else if terminals > 0 || cables > 0 {
                Status::Partial
            } else {
                Status::NotApplicable
            },
            format!("{terminals} terminals, {cables} cables ({with_part} with a part)"),
        ),
    ));
    out.push((Group::Plc, from_gate_plc(&plc)));
    out.push((
        Group::Parts,
        cell(
            gate(super::Gate::Parts).status,
            format!("{parts} parts; {}", gate(super::Gate::Parts).detail),
        ),
    ));
    out.push((Group::Cabinet, from_gate(super::Gate::Cabinet)));
    out.push((Group::Heat, from_gate(super::Gate::Heat)));
    out.push((Group::Simulation, from_gate(super::Gate::Sim)));
    out.push((Group::Norms, from_gate(super::Gate::Checks)));
    let docs = gate(super::Gate::Docs);
    let outputs = gate(super::Gate::Outputs);
    let worst = if outputs.status == Status::Missing || docs.status == Status::Missing {
        Status::Missing
    } else if outputs.status == Status::Done && docs.status == Status::Done {
        Status::Done
    } else {
        Status::Partial
    };
    out.push((
        Group::Outputs,
        cell(worst, format!("{}; {}", outputs.detail, docs.detail)),
    ));
    out
}

fn from_gate_plc(c: &super::Cell) -> GroupCell {
    cell(c.status, c.detail.clone())
}
