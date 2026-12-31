//! Two sources into one motor: contactors that feed the same load from different supplies
//! (a bypass beside a drive output, the forward and reverse contactor of a reversing starter)
//! must not close together, or the supplies are joined through them.
//!
//! A pair is found from the drawing: two contactors of different devices whose poles meet on
//! one net on the load side (taken through fuses, breakers and overload relays, which are
//! closed) while their line sides are on different nets. A pair counts as interlocked when
//! the coil circuit of each contactor holds a break contact of the other (the contacts of a
//! coil circuit are followed through nets that only hold coils and contacts), or when either
//! device carries the property `mechanical_interlock` (a mechanical interlock between the
//! contactors, which a drawing does not show). What the drawing cannot show, such as an
//! interlock done in a PLC program, is not judged: the message says the pair is not
//! interlocked in the drawing.
//!
//! A second source may also arrive through a transformer: a contactor into the winding of an
//! autotransformer whose tap meets the load beside a direct contactor. Transformer windings
//! (pin `1x` to pin `2x`) are followed for that, and the pair counts when its load sides meet
//! only through a transformer, even when both are fed from one net.
//!
//! Not seen: a source that arrives through a converter instead of a second contactor, and
//! break contacts that sit on a branch parallel to a make contact.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, DeviceId, Endpoint, NetId, Netlist, Project, SymbolId, SymbolInstance, SymbolRole,
};

use crate::{Context, Problem, ProblemKind};

/// How far a coil circuit is followed through contacts.
const DEPTH: usize = 6;

fn last(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

fn is_contactor(symbol: &SymbolInstance) -> bool {
    symbol.symbol.0.contains("/contactors/") && symbol.pass_through.len() >= 2
}

fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

fn is_coil(symbol: &SymbolInstance) -> bool {
    symbol.symbol.0.contains("/coils/")
}

fn is_contact(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    symbol.pins.len() == 2 && (key.contains("/contacts/") || key.contains("/operators/"))
}

fn is_break_contact(symbol: &SymbolInstance) -> bool {
    let name = last(&symbol.symbol.0);
    symbol.symbol.0.contains("/contacts/")
        && (name == "nc" || name.starts_with("nc_") || name.ends_with("_nc"))
}

/// One pole of a contactor: its line and load nets (classes through fuses and breakers) and
/// the load class when transformer windings are followed too.
struct Pole {
    symbol: SymbolId,
    line: NetId,
    load: NetId,
    load_through: NetId,
}

/// Groups nets joined through fuses, breakers, switches and overload relays.
struct Classes {
    parent: BTreeMap<NetId, NetId>,
}

impl Classes {
    fn new(project: &Project, netlist: &Netlist, through_transformers: bool) -> Classes {
        let mut c = Classes {
            parent: BTreeMap::new(),
        };
        if through_transformers {
            for symbol in project.symbols() {
                let key = symbol.symbol.0.as_str();
                if !(key.contains("/transformers/transformer_")
                    || key.contains("/transformers/autotransformer_"))
                {
                    continue;
                }
                for (i, primary) in symbol.pins.iter().enumerate() {
                    let Some(rest) = primary.name.strip_prefix('1') else {
                        continue;
                    };
                    let secondary = format!("2{rest}");
                    let Some(j) = symbol.pins.iter().position(|p| p.name == secondary) else {
                        continue;
                    };
                    if let (Ok(i), Ok(j)) = (u16::try_from(i), u16::try_from(j))
                        && let (Some(a), Some(b)) = (
                            netlist.net_of(Endpoint::pin(symbol.id, i)),
                            netlist.net_of(Endpoint::pin(symbol.id, j)),
                        )
                    {
                        c.union(a, b);
                    }
                }
            }
        }
        for symbol in project.symbols() {
            let key = symbol.symbol.0.as_str();
            let closed = (key.contains("/protection/") || key.contains("/switches/"))
                && !key.contains("changeover");
            if !closed {
                continue;
            }
            for group in &symbol.pass_through {
                let nets: Vec<NetId> = group
                    .iter()
                    .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                    .collect();
                for w in nets.windows(2) {
                    c.union(w[0], w[1]);
                }
            }
        }
        c
    }

    fn find(&mut self, n: NetId) -> NetId {
        let p = *self.parent.get(&n).unwrap_or(&n);
        if p == n {
            return n;
        }
        let root = self.find(p);
        self.parent.insert(n, root);
        root
    }

    fn union(&mut self, a: NetId, b: NetId) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent.insert(a, b);
        }
    }
}

/// The break contacts of other devices in the coil circuit of `device`.
fn breaks_in_coil_circuit(
    project: &Project,
    netlist: &Netlist,
    device: DeviceId,
) -> BTreeSet<DeviceId> {
    let mut found = BTreeSet::new();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut queue: Vec<(NetId, usize)> = Vec::new();
    for coil in project
        .symbols()
        .filter(|s| is_coil(s) && device_of(s) == Some(device))
    {
        for pin in 0..coil.pins.len() {
            let Ok(pin) = u16::try_from(pin) else {
                continue;
            };
            if let Some(n) = netlist.net_of(Endpoint::pin(coil.id, pin))
                && seen.insert(n)
            {
                queue.push((n, 0));
            }
        }
    }
    while let Some((net, depth)) = queue.pop() {
        for end in &netlist.net(net).endpoints {
            let Endpoint::Pin { symbol, pin } = end else {
                continue;
            };
            let Some(sym) = project.symbol(*symbol) else {
                continue;
            };
            if !is_contact(sym) {
                continue;
            }
            if is_break_contact(sym)
                && let Some(d) = device_of(sym)
                && d != device
            {
                found.insert(d);
            }
            if depth + 1 >= DEPTH {
                continue;
            }
            // Through the contact to its other side, onto nets of coils and contacts only.
            let other = u16::from(*pin == 0);
            if let Some(next) = netlist.net_of(Endpoint::pin(sym.id, other))
                && seen.insert(next)
                && only_coils_and_contacts(project, netlist, next)
            {
                queue.push((next, depth + 1));
            }
        }
    }
    found
}

fn only_coils_and_contacts(project: &Project, netlist: &Netlist, net: NetId) -> bool {
    netlist.net(net).endpoints.iter().all(|e| match e {
        Endpoint::Pin { symbol, .. } => project
            .symbol(*symbol)
            .is_some_and(|s| is_coil(s) || is_contact(s)),
        _ => true,
    })
}

fn mechanical(project: &Project, device: DeviceId) -> bool {
    project.device(device).is_some_and(|d| {
        d.properties
            .get("mechanical_interlock")
            .is_some_and(|v| match v {
                novo_core::Value::Bool(b) => *b,
                other => !matches!(
                    other.to_string().trim().to_lowercase().as_str(),
                    "" | "no" | "false" | "0"
                ),
            })
    })
}

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let contactors: Vec<&SymbolInstance> = project
        .symbols()
        .filter(|s| is_contactor(s) && device_of(s).is_some())
        .collect();
    if contactors.len() < 2 {
        return;
    }
    let mut plain = Classes::new(project, netlist, false);
    let mut through = Classes::new(project, netlist, true);
    // Per contactor device: per pole the line-side and load-side classes.
    let mut poles: BTreeMap<DeviceId, Vec<Pole>> = BTreeMap::new();
    for s in &contactors {
        let Some(device) = device_of(s) else { continue };
        for group in &s.pass_through {
            let [a, b] = group.as_slice() else { continue };
            let (a, b) = (*a.min(b), *a.max(b));
            let (Some(line), Some(load)) = (
                netlist.net_of(Endpoint::pin(s.id, a)),
                netlist.net_of(Endpoint::pin(s.id, b)),
            ) else {
                continue;
            };
            poles.entry(device).or_default().push(Pole {
                symbol: s.id,
                line: plain.find(line),
                load: plain.find(load),
                load_through: through.find(load),
            });
        }
    }
    let devices: Vec<DeviceId> = poles.keys().copied().collect();
    let mut breaks: BTreeMap<DeviceId, BTreeSet<DeviceId>> = BTreeMap::new();
    for (i, &a) in devices.iter().enumerate() {
        for &b in &devices[i + 1..] {
            // The load sides meet (through transformer windings too), and the two do not
            // simply run in parallel from one net to one net.
            let shared = poles[&a].iter().any(|pa| {
                poles[&b].iter().any(|pb| {
                    pa.load_through == pb.load_through
                        && !(pa.load == pb.load && pa.line == pb.line)
                })
            });
            if !shared || mechanical(project, a) || mechanical(project, b) {
                continue;
            }
            let ab = breaks
                .entry(a)
                .or_insert_with(|| breaks_in_coil_circuit(project, netlist, a))
                .contains(&b);
            let ba = breaks
                .entry(b)
                .or_insert_with(|| breaks_in_coil_circuit(project, netlist, b))
                .contains(&a);
            if ab && ba {
                continue;
            }
            let tag = |d: DeviceId| {
                project
                    .device(d)
                    .map_or_else(String::new, |d| d.tag.to_string())
            };
            let (ta, tb) = (tag(a), tag(b));
            let missing = match (ab, ba) {
                (false, false) => {
                    "neither coil circuit holds a break contact of the other".to_string()
                }
                (false, true) => format!("the coil circuit of {ta} holds no break contact of {tb}"),
                _ => format!("the coil circuit of {tb} holds no break contact of {ta}"),
            };
            let mut at: Vec<AnyId> = Vec::new();
            for d in [a, b] {
                at.extend(poles[&d].iter().take(1).map(|p| AnyId::Symbol(p.symbol)));
            }
            out.push(Problem::new(
                ProblemKind::SourceInterlock,
                at,
                format!(
                    "{ta} and {tb} feed the same load from different supplies and are not interlocked in the drawing: {missing}; if both close, the supplies are joined through them (a mechanical interlock or one in a program is not seen: if there is one, tick Mechanical interlock in the Inspector of either contactor)"
                ),
            ));
        }
    }
}
