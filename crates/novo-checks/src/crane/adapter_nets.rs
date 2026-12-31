//! Adapter part 3: potentials and conductors (C09, C10, C11, C14, C15, C16) and displayed tags (B05, F04).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, DeviceKind, Endpoint, NetId, Netlist, PotentialId, PotentialKind, Project, SymbolRole,
    TextContent,
};

use super::adapter_paths::Extras;
use super::{
    CoilSide, CoilSupply, Conductor, ConductorKind, DisplayedTag, FunctionCodes, Model,
    MotorWinding, NetUse, NeutralDevice, NeutralUse, Phase, VoltageClass,
};

fn class_of(project: &Project, id: PotentialId) -> Option<String> {
    match project.potential(id)?.properties.get("crane.class")? {
        novo_core::Value::Text(t) => Some(t.trim().to_lowercase()),
        _ => None,
    }
}

fn phase_of(name: &str) -> Option<Phase> {
    let name = name.trim();
    match name
        .strip_suffix(".IN")
        .unwrap_or(name)
        .rsplit(['.', '_', ' '])
        .next()?
        .to_uppercase()
        .as_str()
    {
        "L1" => Some(Phase::L1),
        "L2" => Some(Phase::L2),
        "L3" => Some(Phase::L3),
        _ => None,
    }
}

/// Every potential that can be on the net: its own, carried, and reachable through poles.
fn on_net(netlist: &Netlist, net: NetId) -> BTreeSet<PotentialId> {
    let n = netlist.net(net);
    n.potentials
        .iter()
        .chain(&n.defined)
        .chain(&n.carried)
        .chain(&n.reachable)
        .copied()
        .collect()
}

pub(super) fn fill(project: &Project, extras: &Extras, model: &mut Model) {
    let netlist = project.netlist();
    let numbers: BTreeMap<_, u32> = project
        .pages()
        .enumerate()
        .map(|(i, p)| (p.id, p.name.trim().parse().unwrap_or(i as u32 + 1)))
        .collect();
    let any_class = project
        .potentials()
        .any(|p| p.properties.contains_key("crane.class"));
    model.codes = extras.codes.as_ref().map(|(s, c)| FunctionCodes {
        supply: s.clone(),
        control: c.clone(),
    });

    // C09, C10: one net, what defines it.
    for net in netlist.nets() {
        let mut defined: Vec<_> = net
            .defined
            .iter()
            .filter_map(|p| project.potential(*p))
            .collect();
        // A source declared on a device pin (`source.pin`, a transformer or supply output) gives way
        // to a feed drawn on the same net: the drawn feed names what the conductor carries.
        let owned = |p: &novo_core::Potential| p.properties.contains_key("source.pin");
        if defined.iter().any(|p| !owned(p)) {
            defined.retain(|p| !owned(p));
        }
        if defined.is_empty() {
            continue;
        }
        let page = netlist.pages_of_net(project, net.id).first().copied();
        let function = page
            .and_then(|p| project.page(p))
            .map(|p| {
                novo_core::DeviceTag {
                    function: p.structure.function.clone(),
                    ..Default::default()
                }
                .to_string()
            })
            .unwrap_or_default();
        let class = defined
            .iter()
            .map(|p| match class_of(project, p.id).as_deref() {
                Some("supply") => VoltageClass::Supply,
                Some("control") => VoltageClass::Control,
                _ if p.voltage.is_some_and(|v| v >= 380.0) => VoltageClass::Supply,
                _ => VoltageClass::Other,
            })
            .find(|c| *c != VoltageClass::Other)
            .unwrap_or(VoltageClass::Other);
        model.nets.push(NetUse {
            name: defined
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("/"),
            page: page.and_then(|p| numbers.get(&p).copied()).unwrap_or(0),
            sources: defined.iter().map(|p| p.name.clone()).collect(),
            voltages: defined
                .iter()
                .filter_map(|p| p.voltage)
                .map(|v| format!("{v} V"))
                .collect(),
            function_code: function,
            class,
        });
    }

    // C11: switched poles in a PE or N conductor.
    let mut breaks: BTreeMap<PotentialId, Vec<String>> = BTreeMap::new();
    for s in project.symbols() {
        let SymbolRole::Device { device, .. } = &s.role else {
            continue;
        };
        let Some(d) = project.device(*device) else {
            continue;
        };
        // A device marked as opening the neutral, or a residual-current device (`crane.kind` rcd or
        // rcbo), which carries the neutral through its sensing core: not a break.
        let allowed = matches!(
            d.properties.get("crane.switches_neutral"),
            Some(novo_core::Value::Bool(true))
        ) || matches!(
            d.properties.get("crane.kind"),
            Some(novo_core::Value::Text(k)) if matches!(k.trim().to_lowercase().as_str(), "rcd" | "rcbo")
        );
        for group in &s.pass_through {
            let nets: Vec<NetId> = group
                .iter()
                .filter_map(|p| netlist.net_of(Endpoint::pin(s.id, *p)))
                .collect();
            let shared: BTreeSet<PotentialId> = nets
                .iter()
                .map(|n| on_net(&netlist, *n))
                .reduce(|a, b| a.intersection(&b).copied().collect())
                .unwrap_or_default();
            for p in shared {
                let Some(pot) = project.potential(p) else {
                    continue;
                };
                let neutral_ok = pot.kind == PotentialKind::Neutral && allowed;
                if matches!(
                    pot.kind,
                    PotentialKind::ProtectiveEarth | PotentialKind::Neutral | PotentialKind::Pen
                ) && !neutral_ok
                {
                    let page = numbers.get(&s.page).copied().unwrap_or(0);
                    breaks
                        .entry(p)
                        .or_default()
                        .push(format!("page {page}, {}", d.tag));
                }
            }
        }
    }
    for (p, b) in breaks {
        let Some(pot) = project.potential(p) else {
            continue;
        };
        model.conductors.push(Conductor {
            kind: if pot.kind == PotentialKind::Neutral {
                ConductorKind::N
            } else {
                ConductorKind::Pe
            },
            name: pot.name.clone(),
            breaks: b,
        });
    }

    windings(project, &netlist, model);

    // C15: only when the potentials say which side is control and which zero.
    if any_class {
        for s in project.symbols().filter(|s| s.symbol.0.contains("coil")) {
            let Some(d) = s.device().and_then(|d| project.device(d)) else {
                continue;
            };
            let side = |pin: u16| -> CoilSide {
                let Some(net) = netlist.net_of(Endpoint::pin(s.id, pin)) else {
                    return CoilSide::Other;
                };
                let classes: Vec<String> = on_net(&netlist, net)
                    .into_iter()
                    .filter_map(|p| class_of(project, p))
                    .collect();
                if classes.iter().any(|c| c == "control") {
                    CoilSide::Control
                } else if classes.iter().any(|c| c == "zero") {
                    CoilSide::Zero
                } else {
                    CoilSide::Other
                }
            };
            model.coil_supplies.push(CoilSupply {
                tag: d.tag.to_string(),
                sides: [side(0), side(1)],
            });
        }
    }

    // C16: devices on a neutral net.
    let neutral_nets: Vec<NetId> = netlist
        .nets()
        .iter()
        .filter(|n| {
            on_net(&netlist, n.id).iter().any(|p| {
                project
                    .potential(*p)
                    .is_some_and(|p| p.kind == PotentialKind::Neutral)
            })
        })
        .map(|n| n.id)
        .collect();
    let mut seen = BTreeSet::new();
    for n in neutral_nets {
        for d in netlist.devices_on_net(project, n) {
            let Some(dev) = project.device(d) else {
                continue;
            };
            if dev.kind != DeviceKind::General || !seen.insert(d) {
                continue;
            }
            let text = |key: &str| match dev.properties.get(key) {
                Some(novo_core::Value::Text(t)) => Some(t.as_str()),
                _ => None,
            };
            // A transformer is where the neutral starts; a terminal, plug or earth link only
            // carries it on, and a converter on a single-phase control supply uses it legitimately.
            let on_symbol = |keys: &[&str]| {
                project
                    .symbols()
                    .any(|s| s.device() == Some(d) && keys.iter().any(|k| s.symbol.0.contains(k)))
            };
            let kind = match text("crane.neutral") {
                Some("supply") => NeutralDevice::Supply,
                Some("external") => NeutralDevice::External,
                Some("carrier") => NeutralDevice::Carrier,
                _ if text("crane.kind") == Some("transformer") || on_symbol(&["transformer"]) => {
                    NeutralDevice::Supply
                }
                _ if on_symbol(&["terminal", "plug", "connector", "pe_link", "converter"]) => {
                    NeutralDevice::Carrier
                }
                _ => NeutralDevice::Other,
            };
            model.neutral_uses.push(NeutralUse {
                device: dev.tag.to_string(),
                kind,
            });
        }
    }

    // B05, F04: tags drawn next to symbols.
    for t in project.texts() {
        let Some(AnyId::Symbol(sid)) = t.attached_to else {
            continue;
        };
        let Some(s) = project.symbol(sid) else {
            continue;
        };
        let Some(d) = s.device().and_then(|d| project.device(d)) else {
            continue;
        };
        let displayed = match &t.content {
            TextContent::DeviceTag => d.tag.to_string(),
            TextContent::Literal { text } => text.clone(),
            _ => continue,
        };
        let function = novo_core::DeviceTag {
            function: d.tag.function.clone(),
            ..Default::default()
        }
        .to_string();
        model.displayed_tags.push(DisplayedTag {
            page: numbers.get(&t.page).copied().unwrap_or(0),
            device_tag: d.tag.to_string(),
            device_function: function,
            displayed: displayed.clone(),
        });
        if let TextContent::Literal { .. } = &t.content
            && let Some(tagged) = model.tagged.iter_mut().find(|x| x.tag == d.tag.to_string())
        {
            tagged.displayed_tag = Some(displayed);
        }
    }
}

/// `1U`/`U1` style pin names: (winding, phase letter index).
fn winding_pin(name: &str) -> Option<(String, usize)> {
    let name = name.trim().to_uppercase();
    let letter = name.chars().find(|c| matches!(c, 'U'..='W'))?;
    let rest: String = name.chars().filter(|c| *c != letter).collect();
    if rest.chars().count() > 1
        || (!rest.is_empty() && !rest.chars().all(|c| c.is_ascii_digit()))
        || name.len() > 3
    {
        return None;
    }
    Some((rest, "UVW".find(letter)?))
}

fn windings(project: &Project, netlist: &Netlist, model: &mut Model) {
    for d in project.devices() {
        if !matches!(d.properties.get("crane.kind"), Some(novo_core::Value::Text(k)) if k == "motor")
        {
            continue;
        }
        for s in project
            .symbols()
            .filter(|s| matches!(&s.role, SymbolRole::Device { device, .. } if *device == d.id))
        {
            let mut groups: BTreeMap<String, [Option<BTreeSet<Phase>>; 3]> = BTreeMap::new();
            for (i, pin) in s.pins.iter().enumerate() {
                let Some((w, k)) = winding_pin(&pin.name) else {
                    continue;
                };
                let phases: BTreeSet<Phase> = netlist
                    .net_of(Endpoint::pin(s.id, i as u16))
                    .map(|n| on_net(netlist, n))
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|p| project.potential(p).and_then(|p| phase_of(&p.name)))
                    .collect();
                groups.entry(w).or_default()[k] = Some(phases);
            }
            for (w, sets) in groups {
                if sets.iter().all(Option::is_none) {
                    continue;
                }
                let sets: [BTreeSet<Phase>; 3] = sets.map(Option::unwrap_or_default);
                model.windings.push(MotorWinding {
                    motor: d.tag.to_string(),
                    winding: if w.is_empty() { "1".into() } else { w },
                    phases: assign(&sets),
                });
            }
        }
    }
}

/// Three different phases, one per connection, if the sets allow it; else the first of each set.
fn assign(sets: &[BTreeSet<Phase>; 3]) -> [Option<Phase>; 3] {
    for a in &sets[0] {
        for b in &sets[1] {
            for c in &sets[2] {
                if a != b && b != c && a != c {
                    return [Some(*a), Some(*b), Some(*c)];
                }
            }
        }
    }
    sets.clone().map(|s| s.into_iter().next())
}
