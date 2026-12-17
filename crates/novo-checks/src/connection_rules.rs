//! Checks of the kind EPLAN's project check runs, which KoperCAD did not
//! have yet. Sources are listed in `docs/design/eplan-nets.md`; the rules
//! are written from the behaviour the findings describe, not from EPLAN's
//! content.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{AnyId, DeviceId, Endpoint, Netlist, SymbolRole};

use crate::{Context, Problem, ProblemKind};

/// A name used by more than two interruption points: a branch, one feeder
/// serving several pages. KoperCAD joins every point of a name into one net
/// and shows the one-to-many cross reference, so nothing is wrong here; the
/// note is for the day the project goes to a tool that pairs interruption
/// points two by two in page order (EPLAN), where a third point of one name
/// has no partner.
pub(crate) fn ambiguous_interruptions(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let mut by_name: BTreeMap<&str, Vec<&novo_core::SymbolInstance>> = BTreeMap::new();
    for symbol in cx.project.symbols() {
        if let SymbolRole::Interruption { name } = &symbol.role {
            by_name.entry(name.as_str()).or_default().push(symbol);
        }
    }
    for (name, symbols) in by_name {
        if symbols.len() > 2 {
            let mut pages: Vec<&str> = Vec::new();
            for s in &symbols {
                if let Some(page) = cx.project.page(s.page)
                    && !pages.contains(&page.name.as_str())
                {
                    pages.push(page.name.as_str());
                }
            }
            out.push(Problem::new(
                ProblemKind::AmbiguousInterruption,
                symbols.iter().map(|s| s.id.into()).collect(),
                format!(
                    "Interruption point {name} joins {} points (pages {}) into one net, a branch; \
                     tools that pair interruption points two by two need a name per pair",
                    symbols.len(),
                    pages.join(", ")
                ),
            ));
        }
    }
}

/// A wire number used on two nets.
///
/// Several numbers on one net are not reported: the two sides of a terminal,
/// a fuse or a cable core are separate connections that share a net, and
/// KoperCAD's own lessons number each branch of a junction separately.
pub(crate) fn wire_numbers(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let mut by_number: BTreeMap<&str, BTreeMap<u32, Vec<AnyId>>> = BTreeMap::new();
    for wire in cx.project.wires() {
        let Some(number) = wire.number.as_deref().filter(|n| !n.is_empty()) else {
            continue;
        };
        let Some(net) = netlist.net_of_wire(wire) else {
            continue;
        };
        by_number
            .entry(number)
            .or_default()
            .entry(net.0)
            .or_default()
            .push(wire.id.into());
    }
    for (number, nets) in by_number {
        if nets.len() > 1 {
            let at = nets.into_values().flatten().collect::<Vec<_>>();
            out.push(Problem::new(
                ProblemKind::WireNumber,
                at,
                format!("Wire number {number} is on more than one net"),
            ));
        }
    }
}

/// A device without a product level (`-K1`): it cannot be told apart in
/// lists and cross references.
pub(crate) fn untagged_devices(cx: &Context<'_>, out: &mut Vec<Problem>) {
    for device in cx.project.devices() {
        if device.tag.product.is_empty() {
            let name = if device.tag.is_empty() {
                "A device".to_owned()
            } else {
                format!("Device {}", device.tag)
            };
            out.push(Problem::new(
                ProblemKind::UntaggedDevice,
                vec![device.id.into()],
                format!("{name} has no device designation"),
            ));
        }
    }
}

/// Two pages with one name in the same structure.
pub(crate) fn duplicate_pages(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let mut by_name: BTreeMap<(String, &str), Vec<AnyId>> = BTreeMap::new();
    for page in cx.project.pages() {
        by_name
            .entry((page.structure.to_string(), page.name.as_str()))
            .or_default()
            .push(page.id.into());
    }
    for ((structure, name), pages) in by_name {
        if pages.len() > 1 {
            let full = if structure.is_empty() {
                name.to_owned()
            } else {
                format!("{structure}/{name}")
            };
            out.push(Problem::new(
                ProblemKind::DuplicatePage,
                pages,
                format!("Page {full} exists more than once"),
            ));
        }
    }
}

/// A junction no wire ends on: a leftover dot that joins nothing (EPLAN
/// reports a node whose legs have no connection). A junction with a single
/// wire is not reported: it is a legitimate wire end, for example where a
/// bus is started.
pub(crate) fn dangling_junctions(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let used: BTreeSet<_> = cx
        .project
        .wires()
        .flat_map(|w| [w.from, w.to])
        .filter_map(|end| match end {
            Endpoint::Junction { junction } => Some(junction),
            _ => None,
        })
        .collect();
    for junction in cx.project.junctions() {
        if !used.contains(&junction.id) {
            out.push(Problem::new(
                ProblemKind::DanglingJunction,
                vec![junction.id.into()],
                "A junction with no wire joins nothing".to_owned(),
            ));
        }
    }
}

/// A terminal without a name: it cannot be told apart on its strip or in the
/// terminal plan.
pub(crate) fn unnamed_terminals(cx: &Context<'_>, out: &mut Vec<Problem>) {
    for terminal in cx.project.terminals() {
        if terminal.name.trim().is_empty() {
            out.push(Problem::new(
                ProblemKind::UnnamedTerminal,
                vec![terminal.id.into()],
                "A terminal has no number or name".to_owned(),
            ));
        }
    }
}

/// Entry points of one terminal. IEC 61666:2010 Annex A (informative) shows
/// a terminal with several entry points for conductors, designated by a full
/// stop and a suffix behind the terminal's marking: `-X1:11.1`, `-X1:11.2`, or
/// `-X1:11.A`, `-X1:11.B`. Two things make that scheme unclear on a strip:
/// the base `11` also exists as a terminal of its own (then `-X1:11` names
/// the terminal and its entries), and the entries of one terminal use
/// numbers for some and letters for others. Terminals whose names only
/// contain a full stop without a base (`1.5`) are plain names and are not
/// touched; a base counts when at least one entry `<base>.<suffix>` exists.
pub(crate) fn entry_point_names(cx: &Context<'_>, out: &mut Vec<Problem>) {
    // strip -> base -> (suffix kinds, terminals of the entries)
    type Entries = BTreeMap<String, (BTreeSet<bool>, Vec<AnyId>)>;
    let mut strips: BTreeMap<DeviceId, (BTreeMap<String, AnyId>, Entries)> = BTreeMap::new();
    for terminal in cx.project.terminals() {
        let name = terminal.name.trim();
        let slot = strips.entry(terminal.strip).or_default();
        match name.rsplit_once('.') {
            Some((base, suffix))
                if !base.is_empty()
                    && !suffix.is_empty()
                    && (suffix.chars().all(|c| c.is_ascii_digit())
                        || suffix.chars().all(|c| c.is_ascii_alphabetic())) =>
            {
                let entry = slot.1.entry(base.to_owned()).or_default();
                entry.0.insert(suffix.chars().all(|c| c.is_ascii_digit()));
                entry.1.push(terminal.id.into());
            }
            _ => {
                if !name.is_empty() {
                    slot.0.insert(name.to_owned(), terminal.id.into());
                }
            }
        }
    }
    for (strip, (whole, entries)) in strips {
        let Some(device) = cx.project.device(strip) else {
            continue;
        };
        for (base, (kinds, mut at)) in entries {
            if let Some(&base_id) = whole.get(&base) {
                let mut both = at.clone();
                both.push(base_id);
                both.sort();
                out.push(Problem::new(
                    ProblemKind::EntryPointName,
                    both,
                    format!(
                        "{}: terminal {base} and its entry points {base}.x both exist, so {}:{base} does not name one terminal",
                        device.tag, device.tag
                    ),
                ));
            }
            if kinds.len() > 1 {
                at.sort();
                at.dedup();
                out.push(Problem::new(
                    ProblemKind::EntryPointName,
                    at,
                    format!(
                        "{}: entry points of terminal {base} are named with numbers and with letters; use one convention (IEC 61666 Annex A)",
                        device.tag
                    ),
                ));
            }
        }
    }
}

/// Two pins of one device with the same designation. IEC 61666 clause 4.1
/// asks that every terminal is identified unambiguously within its object, so
/// `-K1:13` must name one pin. Unnamed pins are left to the pin-name checks.
/// A symbol drawn twice for one function is reported by the contact checks.
pub(crate) fn duplicate_pins(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let mut devices: Vec<_> = cx.by_device.iter().collect();
    devices.sort_by_key(|(id, _)| **id);
    for (&device, symbols) in devices {
        let Some(dev) = cx.project.device(device) else {
            continue;
        };
        let mut by_name: BTreeMap<&str, Vec<AnyId>> = BTreeMap::new();
        for symbol in symbols {
            // A PLC channel symbol is identified by its channel (`DI 3`), not
            // by its pin name; every channel draws pin `1`.
            if novo_symbols::Pack::path_of(&symbol.symbol.0).starts_with("plc/") {
                continue;
            }
            for pin in &symbol.pins {
                let name = pin.name.trim();
                if !name.is_empty() {
                    by_name.entry(name).or_default().push(symbol.id.into());
                }
            }
        }
        for (name, mut at) in by_name {
            if at.len() > 1 {
                at.sort();
                at.dedup();
                out.push(Problem::new(
                    ProblemKind::DuplicatePin,
                    at,
                    format!(
                        "{}: pin {name} is on more than one place; {}:{name} does not name one terminal",
                        dev.tag, dev.tag
                    ),
                ));
            }
        }
    }
}

/// The same short tag under two function or location levels: two different
/// devices that read alike without their structure.
pub(crate) fn same_short_tags(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let mut by_short: BTreeMap<String, Vec<(String, AnyId)>> = BTreeMap::new();
    for device in cx.project.devices() {
        if device.tag.product.is_empty() {
            continue;
        }
        let short = format!("-{}", device.tag.product.join("-"));
        let structure = format!(
            "{}{}",
            device
                .tag
                .function
                .iter()
                .map(|f| format!("={f}"))
                .collect::<String>(),
            device
                .tag
                .location
                .iter()
                .map(|l| format!("+{l}"))
                .collect::<String>()
        );
        by_short
            .entry(short)
            .or_default()
            .push((structure, device.id.into()));
    }
    for (short, devices) in by_short {
        let structures: BTreeSet<&str> = devices.iter().map(|(s, _)| s.as_str()).collect();
        if structures.len() > 1 {
            let list: Vec<&str> = structures
                .iter()
                .map(|s| if s.is_empty() { "(none)" } else { s })
                .collect();
            let message = format!(
                "{short} is used under {}: separate devices",
                list.join(", ")
            );
            let at = devices.iter().map(|(_, id)| *id).collect();
            out.push(Problem::new(ProblemKind::SameShortTag, at, message));
        }
    }
}
