//! Poles of one device that close together, and the conductor each net is
//! permanently on: what the short checks and the wire tool both read.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Endpoint, NetId, Netlist, Potential, PotentialId, PotentialKind, Project, SymbolInstance,
};

/// Symbol library folders whose poles all close together: protective
/// devices, main switches and contactor main contacts. Changeover switches
/// and auxiliary contacts are left out on purpose.
pub fn closes_together(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    let folder = ["/protection/", "/contactors/", "/switches/"]
        .iter()
        .any(|f| key.contains(f));
    folder && !key.contains("changeover")
}

/// Whether two conductors must never meet.
pub fn clash(a: &Potential, b: &Potential) -> bool {
    use PotentialKind::{DcNegative, DcPositive, Line, Neutral, Pen, ProtectiveEarth};
    if a.id == b.id {
        return false;
    }
    let pair = |x: PotentialKind, y: PotentialKind| {
        (a.kind == x && b.kind == y) || (a.kind == y && b.kind == x)
    };
    (a.kind == Line && b.kind == Line)
        || pair(Line, Neutral)
        || pair(Line, ProtectiveEarth)
        || pair(Line, Pen)
        || pair(Line, DcPositive)
        || pair(Line, DcNegative)
        || (a.kind == DcPositive && b.kind == DcPositive)
        || pair(DcPositive, DcNegative)
        || pair(DcPositive, ProtectiveEarth)
        || pair(DcPositive, Neutral)
        || pair(DcPositive, Pen)
}

/// Whether a symbol's poles are normally closed, so a conductor passes
/// through them for good: fuses, breakers and switches. Contactors and
/// contacts are left out on purpose, and so are changeover switches.
pub fn normally_closed(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    (key.contains("/protection/") || key.contains("/switches/")) && !key.contains("changeover")
}

/// The one conductor each net is permanently on: the potential it defines,
/// or the one that reaches it through normally closed poles only. A net two
/// different conductors reach has none.
pub fn permanent_conductors(project: &Project, netlist: &Netlist) -> BTreeMap<NetId, PotentialId> {
    let mut edges: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
    for symbol in project.symbols().filter(|s| normally_closed(s)) {
        for group in &symbol.pass_through {
            let nets: Vec<NetId> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .collect();
            for &a in &nets {
                for &b in &nets {
                    if a != b {
                        edges.entry(a).or_default().push(b);
                    }
                }
            }
        }
    }
    let mut reached: BTreeMap<NetId, BTreeSet<PotentialId>> = BTreeMap::new();
    for net in netlist.nets() {
        let [potential] = net.defined.as_slice() else {
            continue;
        };
        // Walk outward; a net that defines its own potential stops the walk.
        let mut queue = vec![net.id];
        let mut seen: BTreeSet<NetId> = BTreeSet::from([net.id]);
        reached.entry(net.id).or_default().insert(*potential);
        while let Some(at) = queue.pop() {
            for &next in edges.get(&at).into_iter().flatten() {
                if !netlist.net(next).defined.is_empty() || !seen.insert(next) {
                    continue;
                }
                reached.entry(next).or_default().insert(*potential);
                queue.push(next);
            }
        }
    }
    reached
        .into_iter()
        .filter_map(
            |(net, set)| match set.iter().collect::<Vec<_>>().as_slice() {
                [single] => Some((net, **single)),
                _ => None,
            },
        )
        .collect()
}

/// The two conductors a wire between nets `a` and `b` would short through
/// the poles of one device: a multi-pole device whose poles close together
/// has one pole on `a` and another on `b`, and the other sides of those
/// poles are permanently on conductors that must never meet. The same case
/// the short check reports after the wire is drawn, found before.
pub fn pole_short_between(
    project: &Project,
    netlist: &Netlist,
    a: NetId,
    b: NetId,
) -> Option<(PotentialId, PotentialId)> {
    if a == b {
        return None;
    }
    let permanent = permanent_conductors(project, netlist);
    for symbol in project.symbols() {
        if !closes_together(symbol) || symbol.pass_through.len() < 2 {
            continue;
        }
        let net_of = |pin: u16| netlist.net_of(Endpoint::pin(symbol.id, pin));
        for (i, g1) in symbol.pass_through.iter().enumerate() {
            for g2 in &symbol.pass_through[i + 1..] {
                if g1.iter().any(|p| g2.contains(p)) {
                    continue;
                }
                for &p in g1 {
                    for &q in g2 {
                        let (Some(x), Some(y)) = (net_of(p), net_of(q)) else {
                            continue;
                        };
                        if !((x == a && y == b) || (x == b && y == a)) {
                            continue;
                        }
                        for &p2 in g1.iter().filter(|&&n| n != p) {
                            for &q2 in g2.iter().filter(|&&n| n != q) {
                                let (Some(n1), Some(n2)) = (net_of(p2), net_of(q2)) else {
                                    continue;
                                };
                                let (Some(&c1), Some(&c2)) =
                                    (permanent.get(&n1), permanent.get(&n2))
                                else {
                                    continue;
                                };
                                if let (Some(c1), Some(c2)) =
                                    (project.potential(c1), project.potential(c2))
                                    && clash(c1, c2)
                                {
                                    return Some((c1.id, c2.id));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}
