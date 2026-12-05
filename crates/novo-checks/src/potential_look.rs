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
/// output `U`, `V`, `W`, or either behind a source tag (`T1-L2`, `T1-2V`).
/// Anything else (`T1-2U1`, `24V AC`) is a line without a phase.
pub fn phase_of(name: &str) -> Option<Phase> {
    let last = name.rsplit('-').next()?.trim();
    let last = last.trim_start_matches(|c: char| c.is_ascii_digit());
    match last.to_ascii_uppercase().as_str() {
        "L1" | "U" => Some(Phase::L1),
        "L2" | "V" => Some(Phase::L2),
        "L3" | "W" => Some(Phase::L3),
        _ => None,
    }
}

/// The name of a potential as shown to a person: `+24V (estimate)` when the
/// name rests on an assumed voltage (a supply that states none, see
/// `novo_wiring::sources::VOLTAGE_BASIS`) and no voltage has been stated
/// since.
pub fn display_name(potential: &novo_core::Potential) -> String {
    let assumed = potential.voltage.is_none()
        && matches!(
            potential.properties.get("voltage_basis"),
            Some(novo_core::Value::Text(t)) if t == "assumed"
        );
    if assumed {
        format!("{} (estimate)", potential.name)
    } else {
        potential.name.clone()
    }
}

/// The legend name of a potential: `L1`, `L2`, `L3`, `AC` (a line without a
/// phase), `N`, `PE`, `DC +`, `0 V`. `None` for a signal.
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
    /// The name of a potential here rests on an assumed voltage (see
    /// [`display_name`]).
    pub estimate: bool,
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
        label: one.and_then(|p| label(p.kind, &p.name)),
        phase: one
            .filter(|p| p.kind == PotentialKind::Line)
            .and_then(|p| phase_of(&p.name)),
        voltage: one.and_then(|p| p.voltage),
        estimate: net
            .potentials
            .iter()
            .filter_map(|p| project.potential(*p))
            .any(|p| display_name(p) != p.name),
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
    }

    #[test]
    fn an_assumed_voltage_is_called_an_estimate_until_one_is_stated() {
        let mut p = novo_core::Potential {
            id: novo_core::PotentialId::from(1),
            name: "+24V".into(),
            kind: PotentialKind::DcPositive,
            voltage: None,
            properties: Default::default(),
        };
        assert_eq!(display_name(&p), "+24V");
        p.properties
            .insert("voltage_basis".into(), "assumed".into());
        assert_eq!(display_name(&p), "+24V (estimate)");
        p.voltage = Some(24.0);
        assert_eq!(display_name(&p), "+24V");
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
