//! What a wire carries, as the model knows it: the potentials of its net,
//! the phase, the voltage when stated, and whether the potential is declared
//! on the net or carried in through switching devices. Nothing is guessed
//! from pin names; a wire whose net has no potential says so.
//!
//! Colours are not here: the Cabinet's wire look (`novo_routing::look`)
//! turns what this module reports into a colour, one rule for the plate,
//! the 3D view and the pictures Claude reads.

use novo_core::{Netlist, PotentialKind, Project, WireId};

/// One of the three phases of a line system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    L1,
    L2,
    L3,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::L1 => "L1",
            Phase::L2 => "L2",
            Phase::L3 => "L3",
        }
    }
}

/// The phase a line potential's name stands for: `L1`, `L2`, `L3`, a drive
/// output `U`, `V`, `W`, or either behind a source tag (`T1-L2`, `-T1:2V`).
/// Anything else (`T1-2U1`, `24V AC`) is a line without a phase.
pub fn phase_of(name: &str) -> Option<Phase> {
    // `L1.IN` is L1 ahead of the main switch; `C1.L1` is L1 of the first crane.
    let name = name.strip_suffix(".IN").unwrap_or(name);
    let last = name.rsplit(['-', ':', '.']).next()?.trim();
    let last = last.trim_start_matches(|c: char| c.is_ascii_digit());
    match last.to_ascii_uppercase().as_str() {
        "L1" | "U" => Some(Phase::L1),
        "L2" | "V" => Some(Phase::L2),
        "L3" | "W" => Some(Phase::L3),
        _ => None,
    }
}

/// The legend name of a potential: `L1`, `L2`, `L3`, `AC` (a line without a
/// phase), `N`, `PE`, `DC +`, `0 V` (`DC -` for a rail below it, see `wire_potential`). `None` for a signal.
pub fn label(kind: PotentialKind, name: &str) -> Option<&'static str> {
    Some(match kind {
        PotentialKind::Line => phase_of(name).map_or("AC", Phase::name),
        PotentialKind::Neutral => "N",
        PotentialKind::ProtectiveEarth | PotentialKind::Pen => "PE",
        PotentialKind::DcPositive => "DC +",
        PotentialKind::DcNegative => "0 V",
        PotentialKind::Signal => return None,
    })
}

/// How a wire got its potential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Defined on the wire's own net: a feed, a source pin, a supply terminal.
    Declared,
    /// Carried in through switched poles (contacts, breakers, fuses, a soft
    /// starter) from the nearest source.
    Carried,
}

impl Origin {
    pub fn word(self) -> &'static str {
        match self {
            Origin::Declared => "declared here",
            Origin::Carried => "carried through switching devices",
        }
    }
}

/// What the model says a wire carries.
#[derive(Debug, Clone, PartialEq)]
pub struct WirePotential {
    /// Potential names, sorted. More than one when the net is switched
    /// between potentials.
    pub names: Vec<String>,
    /// The legend name when exactly one potential applies.
    pub label: Option<&'static str>,
    pub phase: Option<Phase>,
    pub voltage: Option<f64>,
    pub origin: Origin,
}

/// The potential of a wire from the netlist, `None` when its net has none.
pub fn wire_potential(project: &Project, netlist: &Netlist, wire: WireId) -> Option<WirePotential> {
    let w = project.wire(wire)?;
    let net = netlist.net(netlist.net_of_wire(w)?);
    if net.potentials.is_empty() {
        return None;
    }
    let mut names: Vec<String> = net
        .potentials
        .iter()
        .filter_map(|p| project.potential(*p).map(|p| p.name.clone()))
        .collect();
    names.sort();
    let one = match net.potentials.as_slice() {
        [p] => project.potential(*p),
        _ => None,
    };
    Some(WirePotential {
        label: one.and_then(|p| match (p.kind, p.voltage) {
            // The minus rail of a dual supply sits below the reference, so it is not "0 V".
            (PotentialKind::DcNegative, Some(v)) if v < 0.0 => Some("DC -"),
            _ => label(p.kind, &p.name),
        }),
        phase: one
            .filter(|p| p.kind == PotentialKind::Line)
            .and_then(|p| phase_of(&p.name)),
        voltage: one.and_then(|p| p.voltage),
        origin: if net.defined.is_empty() {
            Origin::Carried
        } else {
            Origin::Declared
        },
        names,
    })
}

/// How the Cabinet draws a wire: the colour of the potential the model knows on its net
/// (declared there or carried in through switching devices, so a drive's U, V and W count),
/// else, only when the net has none, a guess from the wire number and pin names that the
/// look marks as such. One rule for the plate, the 3D view and the pictures Claude reads.
pub fn wire_look(
    project: &Project,
    netlist: &Netlist,
    wire: &novo_core::Wire,
) -> novo_routing::look::Look {
    use novo_routing::look::{Conductor, Look};
    let conductor = wire_potential(project, netlist, wire.id)
        .and_then(|p| p.label)
        .and_then(|l| match l {
            "L1" => Some(Conductor::L1),
            "L2" => Some(Conductor::L2),
            "L3" => Some(Conductor::L3),
            "AC" => Some(Conductor::Ac),
            "N" => Some(Conductor::Neutral),
            "PE" => Some(Conductor::Earth),
            "DC +" => Some(Conductor::DcPlus),
            "0 V" => Some(Conductor::DcMinus),
            "DC -" => Some(Conductor::DcBelowZero),
            _ => None,
        });
    conductor.map_or_else(|| Look::from_pins(project, wire), Look::from_potential)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_from_names() {
        assert_eq!(phase_of("L1"), Some(Phase::L1));
        assert_eq!(phase_of("W"), Some(Phase::L3));
        assert_eq!(phase_of("T1-2V"), Some(Phase::L2));
        assert_eq!(phase_of("T1-L3"), Some(Phase::L3));
        assert_eq!(phase_of("T1-2U1"), None);
        assert_eq!(phase_of("L"), None);
        // Ahead of the main switch, and with the crane's number in front.
        assert_eq!(phase_of("L1.IN"), Some(Phase::L1));
        assert_eq!(phase_of("C1.L2"), Some(Phase::L2));
        assert_eq!(phase_of("C2.L3.IN"), Some(Phase::L3));
    }

    #[test]
    fn the_legend_tells_the_phases_apart() {
        let l = |k, n| label(k, n).unwrap();
        assert_eq!(l(PotentialKind::Line, "L2"), "L2");
        assert_eq!(l(PotentialKind::Line, "W"), "L3");
        assert_eq!(l(PotentialKind::Line, "T1-2U1"), "AC");
        assert_eq!(l(PotentialKind::DcNegative, "0V"), "0 V");
        assert_eq!(l(PotentialKind::Pen, "PEN"), "PE");
        assert!(label(PotentialKind::Signal, "x").is_none());
    }
}
