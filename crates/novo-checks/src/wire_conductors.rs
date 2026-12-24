//! Protective and neutral conductors of a run, against the phase wires
//! between the same two devices.
//!
//! - **Protective conductor** (IEC 60364-5-54 §543, Table 54.2; IEC 60204-1
//!   §8.2.2): at least the phase section up to 16 mm², 16 mm² for phases up
//!   to 35 mm², half the phase above. Where the protective device states its
//!   let-through energy (`let_through_i2t`) the adiabatic rule
//!   `S ≥ √(I²t) / k` is also accepted, which can be smaller; the wire passes
//!   when it meets either. The let-through energy is the maker's value at the
//!   prospective current, an upper bound for an earth fault, so that basis is
//!   marked `(estimate)`.
//! - **Neutral** (IEC 60364-5-52 §524): the phase section for a two-wire
//!   run and for a three-phase run up to 16 mm² copper; above that it may be
//!   the larger of 16 mm² and half the phase, only for a balanced load
//!   without harmonics, which the drawing cannot say, so that case is marked
//!   `(estimate)`.
//!
//! The phase section is the largest stated section among the phase wires of
//! the run. A run whose phases state none is not judged: nothing is guessed.

use std::collections::BTreeMap;

use novo_core::{Netlist, PotentialKind, Project, WireId};

use crate::calc::pe::min_pe_section;
use crate::calc_checks::{device_let_through, wire_insulation, wire_section};
use crate::single_line::SingleLine;
use crate::wire_size::{Pair, Verdict, pair_of};

/// Which conductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Protective,
    Neutral,
}

impl Role {
    /// Two letters for a narrow column.
    pub fn short(self) -> &'static str {
        match self {
            Role::Protective => "PE",
            Role::Neutral => "N",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Protective => "protective conductor",
            Role::Neutral => "neutral",
        }
    }
}

/// One protective or neutral wire against its run's phases.
#[derive(Debug, Clone, PartialEq)]
pub struct ConductorSize {
    pub wire: WireId,
    pub role: Role,
    /// Largest stated phase section of the run, mm².
    pub phase_mm2: f64,
    pub stated_mm2: Option<f64>,
    /// The smallest section that meets the rule, mm².
    pub required_mm2: f64,
    /// The rule in a few words.
    pub basis: String,
    /// The requirement rests on an assumption the drawing cannot confirm.
    pub estimate: bool,
    pub verdict: Verdict,
}

impl ConductorSize {
    /// `2.5 mm² (estimate)` for a table cell, without the unit.
    pub fn needs_text(&self) -> String {
        let n = crate::single_line::fmt(self.required_mm2);
        if self.estimate {
            format!("{n} (estimate)")
        } else {
            n
        }
    }

    /// One sentence for the Check list and the wire list.
    pub fn sentence(&self) -> String {
        format!(
            "{} is {} mm² but needs {} mm² next to {} mm² phase conductors ({}{})",
            self.role.label(),
            self.stated_mm2
                .map_or("?".to_owned(), crate::single_line::fmt),
            crate::single_line::fmt(self.required_mm2),
            crate::single_line::fmt(self.phase_mm2),
            self.basis,
            if self.estimate { ", estimate" } else { "" }
        )
    }
}

/// Table 54.2 / §524 rules, pure: the smallest protective section for a phase
/// section, and the smallest neutral for a phase section.
pub fn neutral_section(phase_mm2: f64, three_phase: bool) -> (f64, bool) {
    if !three_phase || phase_mm2 <= 16.0 {
        (phase_mm2, false)
    } else {
        ((phase_mm2 / 2.0).max(16.0), true)
    }
}

/// Sizes the protective and neutral wires of every run of the diagram.
pub fn size_conductors(
    project: &Project,
    netlist: &Netlist,
    diagram: &SingleLine,
) -> BTreeMap<WireId, ConductorSize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Phase,
        Pe,
        Neutral,
        /// Control, signal and DC wires: not part of the comparison.
        Other,
    }
    let mut by_pair: BTreeMap<Pair, Vec<(WireId, Kind)>> = BTreeMap::new();
    for w in project.wires() {
        let kind = match netlist
            .net_of_wire(w)
            .and_then(|n| netlist.net(n).potential())
            .and_then(|p| project.potential(p))
            .map(|p| p.kind)
        {
            Some(PotentialKind::ProtectiveEarth) => Kind::Pe,
            Some(PotentialKind::Neutral) => Kind::Neutral,
            Some(PotentialKind::Line) => Kind::Phase,
            _ => Kind::Other,
        };
        if let Some(key) = pair_of(project, w) {
            by_pair.entry(key).or_default().push((w.id, kind));
        }
    }
    let mut out: BTreeMap<WireId, ConductorSize> = BTreeMap::new();
    for node in &diagram.nodes {
        let Some(link) = &node.link else { continue };
        let i2t = link.protected_by.as_ref().and_then(|(tag, _)| {
            let device = project.devices().find(|d| d.tag.to_string() == *tag)?;
            device_let_through(project, device.id).filter(|(e, _)| e.is_finite() && *e > 0.0)
        });
        for seg in &link.segments {
            let Some(key) = project.wire(seg.wire).and_then(|w| pair_of(project, w)) else {
                continue;
            };
            let Some(wires) = by_pair.get(&key) else {
                continue;
            };
            let phase = wires
                .iter()
                .filter(|(_, k)| *k == Kind::Phase)
                .filter_map(|(w, _)| project.wire(*w).and_then(|w| wire_section(project, w)))
                .fold(None::<f64>, |m, s| Some(m.map_or(s, |m| m.max(s))));
            let Some(phase) = phase else { continue };
            // Protective (or neutral) wires between the same two devices run
            // in parallel: their sections count together.
            let group_total = |want: Kind| -> (f64, usize, bool) {
                let mut total = 0.0;
                let mut n = 0;
                let mut all_stated = true;
                for (w, _) in wires.iter().filter(|(_, k)| *k == want) {
                    n += 1;
                    match project.wire(*w).and_then(|w| wire_section(project, w)) {
                        Some(s) => total += s,
                        None => all_stated = false,
                    }
                }
                (total, n, all_stated)
            };
            for (id, kind) in wires
                .iter()
                .filter(|(_, k)| matches!(k, Kind::Pe | Kind::Neutral))
            {
                let Some(wire) = project.wire(*id) else {
                    continue;
                };
                let own = wire_section(project, wire);
                let (total, count, all_stated) = group_total(*kind);
                let parallel = count > 1 && all_stated;
                let stated = if parallel { Some(total) } else { own };
                let (role, required, basis, estimate) = match kind {
                    Kind::Pe => {
                        let table = min_pe_section(phase).unwrap_or(phase);
                        let adiabatic = i2t.map(|(e, from)| {
                            (e.sqrt() / wire_insulation(project, wire).k_copper(), from)
                        });
                        match adiabatic {
                            Some((a, from)) if a < table => (
                                Role::Protective,
                                a,
                                format!(
                                    "adiabatic rule from the device's let-through energy ({})",
                                    from.phrase()
                                ),
                                true,
                            ),
                            _ => (
                                Role::Protective,
                                table,
                                "IEC 60364-5-54 Table 54.2".to_owned(),
                                false,
                            ),
                        }
                    }
                    _ => {
                        let (n, estimate) = neutral_section(phase, link.three_phase);
                        (
                            Role::Neutral,
                            n,
                            if estimate {
                                "reduced neutral, balanced load assumed (IEC 60364-5-52 §524)"
                            } else {
                                "same as the phase (IEC 60364-5-52 §524)"
                            }
                            .to_owned(),
                            estimate,
                        )
                    }
                };
                let basis = if parallel {
                    format!("{basis}; {count} parallel wires counted together")
                } else {
                    basis
                };
                let verdict = match stated {
                    None => Verdict::NoSection,
                    Some(s) if s + 1e-9 < required => Verdict::Undersized,
                    Some(_) => Verdict::Adequate,
                };
                out.entry(*id).or_insert(ConductorSize {
                    wire: *id,
                    role,
                    phase_mm2: phase,
                    stated_mm2: stated,
                    required_mm2: required,
                    basis,
                    estimate,
                    verdict,
                });
            }
        }
    }
    out
}

/// Undersized protective and neutral wires as Check-list errors.
///
/// A protective wire already marked (or whose cable is marked) by an earlier
/// protective-conductor or standards problem is left to that problem. Wires with no stated section
/// are not reported here (the wire list says "no section").
pub(crate) fn problems(
    cx: &crate::Context<'_>,
    tables: &crate::calc::tables::TableSet,
    out: &mut Vec<crate::Problem>,
) {
    use crate::{Problem, ProblemKind, Severity};
    use novo_core::AnyId;
    let project = cx.project;
    let netlist = project.netlist();
    let diagram = crate::single_line::single_line(
        project,
        &netlist,
        tables,
        &std::collections::BTreeMap::new(),
    );
    let sized = size_conductors(project, &netlist, &diagram);
    let marked: std::collections::BTreeSet<WireId> = out
        .iter()
        .filter(|p| {
            matches!(
                p.kind,
                ProblemKind::ProtectiveConductor | ProblemKind::Standard
            )
        })
        .flat_map(|p| p.at.iter())
        .filter_map(|a| match a {
            AnyId::Wire(w) => Some(*w),
            _ => None,
        })
        .collect();
    let marked_cables: std::collections::BTreeSet<novo_core::CableId> = out
        .iter()
        .filter(|p| p.kind == ProblemKind::ProtectiveConductor)
        .flat_map(|p| p.at.iter())
        .filter_map(|a| match a {
            AnyId::Cable(c) => Some(*c),
            _ => None,
        })
        .collect();
    for c in sized.values().filter(|c| c.verdict == Verdict::Undersized) {
        let cable_marked = project
            .core_of_wire(c.wire)
            .is_some_and(|(cable, _)| marked_cables.contains(&cable));
        if c.role == Role::Protective && (marked.contains(&c.wire) || cable_marked) {
            continue;
        }
        let kind = match c.role {
            Role::Protective => ProblemKind::ProtectiveConductor,
            Role::Neutral => ProblemKind::CableRating,
        };
        let mut problem = Problem::new(kind, vec![AnyId::Wire(c.wire)], c.sentence());
        problem.severity = Severity::Error;
        out.push(problem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_the_phase_up_to_16_and_in_single_phase() {
        assert_eq!(neutral_section(6.0, true), (6.0, false));
        assert_eq!(neutral_section(16.0, true), (16.0, false));
        assert_eq!(neutral_section(35.0, false), (35.0, false));
    }

    #[test]
    fn a_reduced_neutral_above_16_is_half_but_not_below_16_and_an_estimate() {
        assert_eq!(neutral_section(25.0, true), (16.0, true));
        assert_eq!(neutral_section(50.0, true), (25.0, true));
        assert_eq!(neutral_section(95.0, true), (47.5, true));
    }
}
