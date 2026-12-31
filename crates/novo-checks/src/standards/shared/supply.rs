//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// Every power load reaches the supply only through a disconnecting device.
pub(in crate::standards) fn supply_disconnect(
    e: &Env<'_>,
    s: &mut Sink,
    set: StandardSet,
    id: &'static str,
    lock_id: &'static str,
) {
    debug_assert!(e.on(set));
    let project = e.project;
    let loads = devices_of_class(e, Class::is_power_load);
    if loads.is_empty() {
        return;
    }
    let starts = live_sources(e);
    if starts.is_empty() {
        s.unknown(
            id,
            e.anchor(),
            "No supply feed (a Line potential defined on a net) is drawn, so the path from the supply to the loads cannot be followed".to_owned(),
        );
        return;
    }
    let isolating = |sym: SymbolId, strict: bool| -> bool {
        let Some(symbol) = project.symbol(sym) else {
            return false;
        };
        match class_of(symbol) {
            c if c.is_isolator() => true,
            Class::Breaker => match breaker_isolating(e, symbol) {
                Some(yes) => yes,
                None => !strict,
            },
            _ => false,
        }
    };
    let lenient = e.nets.reach(&starts, |sym| isolating(sym, false));
    let strict = e.nets.reach(&starts, |sym| isolating(sym, true));
    let open = e.nets.reach(&starts, |_| false);
    let mut isolators: BTreeSet<DeviceId> = BTreeSet::new();
    for (device, symbols) in &loads {
        let nets: Vec<NetId> = symbols
            .iter()
            .flat_map(|sym| e.nets.live_nets_of(sym))
            .collect();
        let tag = e.tag(*device);
        if lenient.any(&nets) {
            s.fail(
                id,
                at_symbols(e, *device),
                format!(
                    "{tag} can be reached from the supply without passing a disconnecting device"
                ),
            );
        } else if strict.any(&nets) {
            s.unknown(
                id,
                at_symbols(e, *device),
                format!("{tag} is reached through a circuit breaker only; state `isolating = true` on it if it is suitable for isolation"),
            );
        } else if open.any(&nets) {
            s.pass_note(
                id,
                format!("{tag}: reached only through a disconnecting device"),
            );
            for net in &nets {
                for sym in e.nets.upstream(*net).poles.keys() {
                    if let Some(symbol) = project.symbol(*sym)
                        && isolating(*sym, true)
                        && let Some(d) = symbol_device(symbol)
                    {
                        isolators.insert(d);
                    }
                }
            }
        } else {
            s.unknown(
                id,
                at_symbols(e, *device),
                format!("{tag} is not reached by any supply feed through switched poles"),
            );
        }
    }
    for device in isolators {
        let tag = e.tag(device);
        match device_flag(e, device, "lockable") {
            Some(true) => s.pass_note(lock_id, format!("{tag}: lockable in OFF")),
            Some(false) => s.fail(
                lock_id,
                at_symbols(e, device),
                format!("{tag} cannot be locked in the OFF position"),
            ),
            None => s.unknown(
                lock_id,
                at_symbols(e, device),
                format!("{tag}: state whether it can be locked in OFF (`lockable`)"),
            ),
        }
    }
}

// ----- conductor colours ---------------------------------------------------

/// The colours a standard allows per kind of conductor.
pub(in crate::standards) struct Scheme {
    pub(super) pe: Vec<Colour>,
    pub(super) neutral: Vec<Colour>,
    pub(super) ac_power: Vec<Colour>,
    pub(super) dc_power: Vec<Colour>,
    pub(super) ac_control: Vec<Colour>,
    pub(super) dc_control: Vec<Colour>,
    /// Circuits that stay live with the supply off.
    pub(super) excepted: Vec<Colour>,
}

impl Scheme {
    pub(in crate::standards) fn iec60204(e: &Env<'_>) -> Scheme {
        Scheme::build(
            e,
            StandardSet::Iec60204,
            Scheme {
                pe: vec![Colour::GreenYellow],
                neutral: vec![Colour::Blue],
                ac_power: vec![Colour::Black],
                dc_power: vec![Colour::Black],
                ac_control: vec![Colour::Red],
                dc_control: vec![Colour::Blue],
                excepted: vec![Colour::Orange],
            },
        )
    }

    pub(in crate::standards) fn nfpa79(e: &Env<'_>) -> Scheme {
        Scheme::build(
            e,
            StandardSet::Nfpa79,
            Scheme {
                pe: vec![Colour::Green, Colour::GreenYellow],
                neutral: vec![Colour::White, Colour::Grey, Colour::WhiteBlue],
                ac_power: vec![Colour::Black],
                dc_power: vec![Colour::Blue],
                ac_control: vec![Colour::Red],
                dc_control: vec![Colour::Blue],
                excepted: vec![Colour::Yellow, Colour::Orange],
            },
        )
    }

    pub(super) fn build(e: &Env<'_>, set: StandardSet, mut base: Scheme) -> Scheme {
        let p = &e.params;
        for (slot, name) in [
            (&mut base.pe, "pe"),
            (&mut base.neutral, "neutral"),
            (&mut base.ac_power, "ac_power"),
            (&mut base.dc_power, "dc_power"),
            (&mut base.ac_control, "ac_control"),
            (&mut base.dc_control, "dc_control"),
            (&mut base.excepted, "excepted"),
        ] {
            if let Some(colours) = p.colours(set, name) {
                *slot = colours;
            }
        }
        base
    }
}

pub(super) fn list(colours: &[Colour]) -> String {
    colours
        .iter()
        .map(|c| c.name())
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Conductor colours: protective, neutral and the power and control
/// circuits. Failures are grouped per net and colour; wires without a colour
/// are one "unknown" per rule.
pub(in crate::standards) fn colours(
    e: &Env<'_>,
    s: &mut Sink,
    scheme: &Scheme,
    pe_id: &'static str,
    neutral_id: &'static str,
    conductor_id: &'static str,
) {
    let project = e.project;
    let mut ok_colours: BTreeMap<(&'static str, &'static str), usize> = BTreeMap::new();
    let mut unset: BTreeMap<&'static str, Vec<AnyId>> = BTreeMap::new();
    let mut unreadable: BTreeMap<&'static str, Vec<(AnyId, String)>> = BTreeMap::new();
    let mut unclassified: Vec<AnyId> = Vec::new();
    // (rule, net, colour) -> wires
    let mut wrong: BTreeMap<(&'static str, NetId, Colour), Vec<WireId>> = BTreeMap::new();
    let mut reserved: BTreeMap<(NetId, Colour), Vec<WireId>> = BTreeMap::new();
    let mut no_current: Vec<AnyId> = Vec::new();
    for wire in project.wires() {
        let Some(net) = e.nets.netlist.net_of_wire(wire) else {
            continue;
        };
        let circuit = e.nets.circuit(net);
        let current = e.nets.current(net);
        let (rule, allowed): (&'static str, Option<Vec<Colour>>) = match circuit {
            Circuit::ProtectiveEarth => (pe_id, Some(scheme.pe.clone())),
            Circuit::Neutral => (neutral_id, Some(scheme.neutral.clone())),
            Circuit::Power | Circuit::Control => {
                let (ac, dc) = if circuit == Circuit::Power {
                    (&scheme.ac_power, &scheme.dc_power)
                } else {
                    (&scheme.ac_control, &scheme.dc_control)
                };
                let allowed = match current {
                    Current::Ac => Some(ac.clone()),
                    Current::Dc => Some(dc.clone()),
                    Current::Unknown => (ac == dc).then(|| ac.clone()),
                };
                (conductor_id, allowed)
            }
            Circuit::Unknown => (conductor_id, None),
        };
        let read = wire_colour(e, wire.id);
        // Green-yellow belongs to the protective conductor alone.
        if let Read::Known(Colour::GreenYellow) = read
            && circuit != Circuit::ProtectiveEarth
        {
            if circuit == Circuit::Unknown {
                s.unknown(
                    pe_id,
                    vec![AnyId::Wire(wire.id)],
                    "A green-yellow wire is in a circuit that could not be classified; give its net a PE potential if it is a protective conductor".to_owned(),
                );
            } else {
                reserved
                    .entry((net, Colour::GreenYellow))
                    .or_default()
                    .push(wire.id);
            }
            continue;
        }
        let Some(allowed) = allowed else {
            if circuit == Circuit::Unknown {
                unclassified.push(AnyId::Wire(wire.id));
            } else {
                no_current.push(AnyId::Wire(wire.id));
            }
            continue;
        };
        match read {
            Read::Unset => {
                unset.entry(rule).or_default().push(AnyId::Wire(wire.id));
            }
            Read::Unreadable(text) => unreadable
                .entry(rule)
                .or_default()
                .push((AnyId::Wire(wire.id), text)),
            Read::Known(colour) => {
                let excepted = rule == conductor_id && scheme.excepted.contains(&colour);
                if allowed.contains(&colour) || excepted {
                    s.pass(rule);
                    *ok_colours.entry((rule, colour.name())).or_default() += 1;
                } else {
                    wrong.entry((rule, net, colour)).or_default().push(wire.id);
                }
            }
        }
    }
    // Two nets can carry one name (L3 before and after a breaker): their lines then name the
    // wires, or they read as the same line twice (PC2-325).
    let mut shared_names = BTreeMap::new();
    for &(rule, net, colour) in wrong.keys() {
        *shared_names
            .entry((rule, net_label(e, net), colour.name()))
            .or_insert(0) += 1;
    }
    for ((rule, net, colour), wires) in wrong {
        let circuit = e.nets.circuit(net);
        let label = net_label(e, net);
        let wanted = match circuit {
            Circuit::ProtectiveEarth => list(&scheme.pe),
            Circuit::Neutral => list(&scheme.neutral),
            _ => {
                let (ac, dc) = if circuit == Circuit::Power {
                    (&scheme.ac_power, &scheme.dc_power)
                } else {
                    (&scheme.ac_control, &scheme.dc_control)
                };
                match e.nets.current(net) {
                    Current::Dc => list(dc),
                    _ => list(ac),
                }
            }
        };
        let what = match circuit {
            Circuit::ProtectiveEarth => "protective-earth",
            Circuit::Neutral => "neutral",
            Circuit::Power => "power",
            Circuit::Control => "control",
            Circuit::Unknown => "",
        };
        let numbers: Vec<String> = wires
            .iter()
            .filter_map(|w| project.wire(*w)?.number.clone())
            .collect();
        let which =
            if shared_names[&(rule, label.clone(), colour.name())] > 1 && !numbers.is_empty() {
                format!(" (wire {})", numbers.join(", "))
            } else {
                String::new()
            };
        s.fail(
            rule,
            wires.iter().map(|w| AnyId::Wire(*w)).collect(),
            format!(
                "{} on {what} net {label} {} {}, which should be {wanted}{which}",
                plural(wires.len(), "wire", "wires"),
                if wires.len() == 1 { "is" } else { "are" },
                colour.name()
            ),
        );
    }
    for ((net, colour), wires) in reserved {
        s.fail(
            pe_id,
            wires.iter().map(|w| AnyId::Wire(*w)).collect(),
            format!(
                "{} on net {} {} {}, a colour reserved for the protective conductor",
                plural(wires.len(), "wire", "wires"),
                net_label(e, net),
                if wires.len() == 1 { "is" } else { "are" },
                colour.name()
            ),
        );
    }
    for ((rule, colour), n) in ok_colours {
        s.note(rule, format!("{} {colour}", plural(n, "wire", "wires")));
    }
    for (rule, wires) in unset {
        s.unknown(
            rule,
            wires.clone(),
            format!(
                "{} no colour set",
                plural_have(wires.len(), "wire has", "wires have")
            ),
        );
    }
    for (rule, wires) in unreadable {
        let names: BTreeSet<String> = wires.iter().map(|(_, t)| t.clone()).collect();
        s.unknown(
            rule,
            wires.iter().map(|(a, _)| *a).collect(),
            format!(
                "{} a colour that is not a known code or name ({})",
                plural_have(wires.len(), "wire carries", "wires carry"),
                names.into_iter().collect::<Vec<_>>().join(", ")
            ),
        );
    }
    if !no_current.is_empty() {
        s.unknown(
            conductor_id,
            no_current.clone(),
            format!(
                "{} in a power or control circuit whose current type (ac or dc) is not known and whose colours differ between the two; assign a potential to the circuit",
                plural_have(no_current.len(), "wire is", "wires are")
            ),
        );
    }
    if !unclassified.is_empty() {
        s.unknown(
            conductor_id,
            unclassified.clone(),
            format!(
                "{} in a circuit that could not be classified as power or control; assign potentials or connect their loads",
                plural_have(unclassified.len(), "wire is", "wires are")
            ),
        );
    }
}

// ----- control circuits ----------------------------------------------------
