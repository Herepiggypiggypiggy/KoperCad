//! Conductors and terminals of IEC 60204-1:2018: the smallest cross-section
//! (12.2), the voltage drop of the machine's own wiring (12.5), and the
//! marking of the incoming supply and protective-earth terminals (5.1, 5.2).
//!
//! The minimum cross-sections and the drop limit were read in the Dutch copy
//! of the 2018 edition and can be overridden per project. The marking rules
//! use the letter codes of IEC 60445 (L1 L2 L3 N PE); the 60445 table itself
//! is not on file, so only the clause that asks for the marking was read.

use novo_core::{AnyId, PotentialKind, TerminalKind, WireId};

use super::*;
use crate::calc::drop::DEFAULT_MACHINE_LIMIT_PERCENT;

/// Default smallest copper cross-sections, mm² (Table 5 of the 2018
/// edition, as read in the Dutch copy on 2026-12-07).
///
/// Inside enclosures every kind of conductor in a main circuit may be
/// 0.75 mm² and a control conductor 0.2 mm². Outside, a single-core
/// flexible main conductor needs 1.0 mm² (solid 1.5 mm², not told apart
/// here), a conductor of a multicore cable 0.75 mm², a single-core control
/// conductor 1.0 mm² and a control core of a multicore cable 0.2 mm².
pub(crate) const MIN_POWER_INSIDE_MM2: f64 = 0.75;
pub(crate) const MIN_POWER_OUTSIDE_MM2: f64 = 1.0;
pub(crate) const MIN_POWER_MULTICORE_MM2: f64 = 0.75;
pub(crate) const MIN_CONTROL_INSIDE_MM2: f64 = 0.2;
pub(crate) const MIN_CONTROL_OUTSIDE_MM2: f64 = 1.0;
pub(crate) const MIN_CONTROL_MULTICORE_MM2: f64 = 0.2;

/// Whether both ends of a wire are on devices at one location (`+CAB`): the
/// wire then lies inside one enclosure. Ends without a location tag are not
/// told apart, so a wire without locations counts as inside.
fn inside_enclosure(e: &Env<'_>, wire: &novo_core::Wire) -> bool {
    let loc = |end: novo_core::Endpoint| {
        let device = crate::plant::endpoint_device(e.project, end)?;
        Some(e.project.device(device)?.tag.location.clone())
    };
    match (loc(wire.from), loc(wire.to)) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

/// The smallest section for a wire: by circuit, by cable core or single
/// conductor, and by inside or outside an enclosure.
fn min_section_of(
    e: &Env<'_>,
    set: StandardSet,
    wire: &novo_core::Wire,
    circuit: Circuit,
) -> Option<f64> {
    let multicore = e.project.core_of_wire(wire.id).is_some();
    let inside = !multicore && inside_enclosure(e, wire);
    let (name, default) = match (circuit, multicore, inside) {
        (Circuit::Power | Circuit::Neutral | Circuit::ProtectiveEarth, true, _) => {
            ("min_mm2_power_multicore", MIN_POWER_MULTICORE_MM2)
        }
        (Circuit::Power | Circuit::Neutral | Circuit::ProtectiveEarth, false, true) => {
            ("min_mm2_power_inside", MIN_POWER_INSIDE_MM2)
        }
        (Circuit::Power | Circuit::Neutral | Circuit::ProtectiveEarth, false, false) => {
            ("min_mm2_power_outside", MIN_POWER_OUTSIDE_MM2)
        }
        (Circuit::Control, true, _) => ("min_mm2_control_multicore", MIN_CONTROL_MULTICORE_MM2),
        (Circuit::Control, false, true) => ("min_mm2_control_inside", MIN_CONTROL_INSIDE_MM2),
        (Circuit::Control, false, false) => ("min_mm2_control_outside", MIN_CONTROL_OUTSIDE_MM2),
        (Circuit::Unknown, _, _) => return None,
    };
    Some(e.params.limit(set, name, default))
}

/// No conductor is thinner than the table's smallest section for its use.
pub(in crate::standards) fn min_section(
    e: &Env<'_>,
    s: &mut Sink,
    set: StandardSet,
    id: &'static str,
) {
    let project = e.project;
    let mut no_section: Vec<AnyId> = Vec::new();
    for wire in project.wires() {
        let Some(net) = e.nets.netlist.net_of_wire(wire) else {
            continue;
        };
        let Some(min) = min_section_of(e, set, wire, e.nets.circuit(net)) else {
            continue;
        };
        match wire_section(e, wire.id) {
            Some(mm2) if mm2 + 1e-9 < min => s.fail(
                id,
                vec![AnyId::Wire(wire.id)],
                format!(
                    "{} is {} mm²; the smallest section for this use is {} mm²",
                    wire_name(e, wire.id),
                    number(mm2),
                    number(min)
                ),
            ),
            Some(_) => s.pass(id),
            None => no_section.push(AnyId::Wire(wire.id)),
        }
    }
    if !no_section.is_empty() {
        s.unknown(
            id,
            no_section.clone(),
            format!(
                "{} without a cross-section ({} of the {} in power and control circuits)",
                plural(no_section.len(), "wire", "wires"),
                no_section.len(),
                plural(project.wires().count(), "wire", "wires")
            ),
        );
    }
}

fn wire_name(e: &Env<'_>, wire: WireId) -> String {
    match e.project.wire(wire).and_then(|w| w.number.as_deref()) {
        Some(n) if !n.is_empty() => format!("Wire {n}"),
        _ => "A wire".to_owned(),
    }
}

/// The voltage drop from the supply (or the output of a transformer or power
/// supply) to each load stays within the machine limit.
pub(in crate::standards) fn voltage_drop(
    e: &Env<'_>,
    s: &mut Sink,
    set: StandardSet,
    id: &'static str,
) {
    use crate::single_line::{Origin, single_line};
    static TABLES: std::sync::OnceLock<crate::calc::tables::TableSet> = std::sync::OnceLock::new();
    let tables = TABLES.get_or_init(crate::calc::tables::TableSet::builtin);
    let limit = e
        .params
        .limit(set, "max_drop_pct", DEFAULT_MACHINE_LIMIT_PERCENT);
    let diagram = single_line(e.project, e.nets.netlist, tables, &BTreeMap::new());
    let mut open: Vec<AnyId> = Vec::new();
    for node in &diagram.nodes {
        let Some(link) = &node.link else { continue };
        let Some(total) = link.drop_total_percent.value else {
            open.extend(link.segments.iter().map(|g| AnyId::Wire(g.wire)));
            continue;
        };
        let at: Vec<AnyId> = link.segments.iter().map(|g| AnyId::Wire(g.wire)).collect();
        let estimate = if link.drop_total_percent.origin == Origin::Assumed {
            " (estimate)"
        } else {
            ""
        };
        if total > limit + 1e-9 {
            s.fail(
                id,
                at,
                format!(
                    "{}: {} % voltage drop{estimate} against the limit of {} %",
                    node.tag,
                    number((total * 100.0).round() / 100.0),
                    number(limit)
                ),
            );
        } else {
            s.pass_note(
                id,
                format!(
                    "{}: {} %",
                    node.tag,
                    number((total * 100.0).round() / 100.0)
                ),
            );
        }
    }
    if !open.is_empty() {
        s.unknown(
            id,
            open,
            "Runs without a length, cross-section or load current: the drop cannot be worked out"
                .to_owned(),
        );
    }
}

/// The letter code a supply terminal carries for what it feeds.
fn supply_codes(kind: PotentialKind) -> Option<&'static [&'static str]> {
    match kind {
        PotentialKind::Line => Some(&["L1", "L2", "L3", "L"]),
        PotentialKind::Neutral => Some(&["N"]),
        PotentialKind::ProtectiveEarth => Some(&["PE"]),
        PotentialKind::Pen => Some(&["PEN"]),
        PotentialKind::DcPositive => Some(&["L+"]),
        PotentialKind::DcNegative => Some(&["L-", "M"]),
        PotentialKind::Signal => None,
    }
}

fn terminal_label(e: &Env<'_>, t: &novo_core::Terminal) -> String {
    format!("{}:{}", e.tag(t.strip), t.name)
}

fn is_pe_name(name: &str) -> bool {
    let n = name.trim().to_ascii_uppercase();
    n.strip_prefix("PE")
        .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
}

/// Incoming supply terminals carry the letter code of what they feed.
pub(in crate::standards) fn supply_terminal_marking(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    for t in e.project.terminals() {
        let Some(pot) = t.feed.and_then(|p| e.project.potential(p)) else {
            continue;
        };
        let Some(codes) = supply_codes(pot.kind) else {
            continue;
        };
        let name = t.name.trim().to_ascii_uppercase();
        let label = terminal_label(e, t);
        let at = vec![AnyId::Terminal(t.id)];
        if codes.contains(&name.as_str())
            || (pot.kind == PotentialKind::ProtectiveEarth && is_pe_name(&name))
        {
            s.pass_note(id, format!("{label} marked {}", t.name.trim()));
        } else {
            s.fail(
                id,
                at,
                format!(
                    "{label} takes the incoming {} and is marked \"{}\"; the code is {}",
                    kind_word(pot.kind),
                    t.name.trim(),
                    codes.join(" or ")
                ),
            );
        }
    }
}

fn kind_word(kind: PotentialKind) -> &'static str {
    match kind {
        PotentialKind::Line => "line conductor",
        PotentialKind::Neutral => "neutral",
        PotentialKind::ProtectiveEarth => "protective earth",
        PotentialKind::Pen => "PEN conductor",
        PotentialKind::DcPositive => "dc positive",
        PotentialKind::DcNegative => "dc negative",
        PotentialKind::Signal => "signal",
    }
}

/// A terminal for a protective conductor is marked PE, and nothing else is.
pub(in crate::standards) fn pe_terminal_marking(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    for t in e.project.terminals() {
        let named_pe = is_pe_name(&t.name);
        let is_pe = t.kind == TerminalKind::ProtectiveEarth;
        let label = terminal_label(e, t);
        let at = vec![AnyId::Terminal(t.id)];
        match (is_pe, named_pe) {
            (true, true) => s.pass_note(id, format!("{label} marked PE")),
            (true, false) => s.fail(
                id,
                at,
                format!("{label} is a protective-earth terminal and is not marked PE"),
            ),
            (false, true) => s.fail(
                id,
                at,
                format!("{label} is marked PE but is not a protective-earth terminal"),
            ),
            (false, false) => {}
        }
    }
}

/// The smallest protective section for a phase section (Table 1 steps).
fn pe_for_phase(phase_mm2: f64) -> f64 {
    if phase_mm2 <= 16.0 {
        phase_mm2
    } else if phase_mm2 <= 35.0 {
        16.0
    } else {
        phase_mm2 / 2.0
    }
}

/// The pins of the terminal symbols a terminal sits on, as wire endpoints.
fn terminal_pins(e: &Env<'_>, terminal: novo_core::TerminalId) -> Vec<novo_core::PinRef> {
    let mut out = Vec::new();
    for sym in e.project.symbols() {
        for pin in 0..sym.pins.len() {
            let Ok(pin) = u16::try_from(pin) else { break };
            if sym.terminal_of_pin(pin) == Some(terminal) {
                out.push(novo_core::PinRef::new(sym.id, pin));
            }
        }
    }
    out
}

/// Every strip that takes an incoming line supply has a PE terminal, and
/// that terminal takes the protective conductor the phase conductors need.
pub(in crate::standards) fn pe_terminal_present(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let project = e.project;
    let mut strips: BTreeMap<novo_core::DeviceId, Vec<&novo_core::Terminal>> = BTreeMap::new();
    for t in project.terminals() {
        strips.entry(t.strip).or_default().push(t);
    }
    for (strip, terminals) in strips {
        let supply: Vec<_> = terminals
            .iter()
            .filter(|t| {
                t.feed
                    .and_then(|p| project.potential(p))
                    .is_some_and(|p| p.kind == PotentialKind::Line)
            })
            .collect();
        if supply.is_empty() {
            continue;
        }
        let tag = e.tag(strip);
        let pes: Vec<_> = terminals
            .iter()
            .filter(|t| t.kind == TerminalKind::ProtectiveEarth)
            .collect();
        if pes.is_empty() {
            s.fail(
                id,
                supply.iter().map(|t| AnyId::Terminal(t.id)).collect(),
                format!("{tag} takes an incoming supply and has no PE terminal"),
            );
            continue;
        }
        // The largest phase conductor on the supply terminals.
        let phase = supply
            .iter()
            .flat_map(|t| terminal_pins(e, t.id))
            .flat_map(|pin| project.wires_at(novo_core::Endpoint::pin(pin.symbol, pin.pin)))
            .filter_map(|w| wire_section(e, w))
            .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))));
        let Some(phase) = phase else {
            s.pass_note(
                id,
                format!("{tag} has a PE terminal (size not judged: no phase cross-section)"),
            );
            continue;
        };
        let need = pe_for_phase(phase);
        let widest = pes
            .iter()
            .filter_map(|t| {
                terminal_pins(e, t.id)
                    .into_iter()
                    .find_map(|pin| crate::point_data(project, pin))
                    .and_then(|d| d.data.wire_mm2)
                    .map(|(_, hi)| hi)
            })
            .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))));
        match widest {
            Some(hi) if hi + 1e-9 < need => s.fail(
                id,
                pes.iter().map(|t| AnyId::Terminal(t.id)).collect(),
                format!(
                    "{tag}: the PE terminal takes up to {} mm² and phase conductors of {} mm² need a {} mm² protective conductor",
                    number(hi),
                    number(phase),
                    number(need)
                ),
            ),
            Some(_) => s.pass_note(id, format!("{tag}: PE terminal takes {} mm²", number(need))),
            None => s.pass_note(
                id,
                format!("{tag} has a PE terminal (capacity not stated by its part)"),
            ),
        }
    }
}
