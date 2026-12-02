//! Part of the former single-file `single_line.rs`; no behaviour change.

use super::*;

pub(super) struct Route {
    pub(super) wires: Vec<WireId>,
    pub(super) via: BTreeSet<SymbolId>,
    pub(super) traced: bool,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) enum Join {
    Bridge(SymbolId, usize),
    Terminal(TerminalId),
    Interruption(String),
}

/// The wires on the way from `from` to `to` inside one net, crossing
/// bridges, terminals and interruption points at no cost. Falls back to
/// every wire of the net when no way is found.
pub(super) fn route(
    project: &Project,
    netlist: &Netlist,
    net: NetId,
    from: &[Endpoint],
    to: &[Endpoint],
) -> Route {
    let net = netlist.net(net);
    let index: HashMap<Endpoint, usize> = net
        .endpoints
        .iter()
        .enumerate()
        .map(|(i, e)| (*e, i))
        .collect();
    let symbols_of = |ends: &mut dyn Iterator<Item = usize>| -> BTreeSet<SymbolId> {
        ends.filter_map(|i| match net.endpoints[i] {
            Endpoint::Pin { symbol, .. } => Some(symbol),
            _ => None,
        })
        .collect()
    };
    if from.iter().any(|e| to.contains(e)) {
        return Route {
            wires: Vec::new(),
            via: BTreeSet::new(),
            traced: true,
        };
    }
    let mut edges: Vec<Vec<(usize, Option<WireId>)>> = vec![Vec::new(); net.endpoints.len()];
    for id in &net.wires {
        let Some(wire) = project.wire(*id) else {
            continue;
        };
        if let (Some(&a), Some(&b)) = (index.get(&wire.from), index.get(&wire.to)) {
            edges[a].push((b, Some(*id)));
            edges[b].push((a, Some(*id)));
        }
    }
    let mut joins: HashMap<Join, Vec<usize>> = HashMap::new();
    for (i, end) in net.endpoints.iter().enumerate() {
        let Endpoint::Pin { symbol, pin } = end else {
            continue;
        };
        let Some(s) = project.symbol(*symbol) else {
            continue;
        };
        for (g, group) in s.bridges.iter().enumerate() {
            if group.contains(pin) {
                joins.entry(Join::Bridge(s.id, g)).or_default().push(i);
            }
        }
        if let Some(t) = s.terminal_of_pin(*pin) {
            joins.entry(Join::Terminal(t)).or_default().push(i);
        }
        if let SymbolRole::Interruption { name } = &s.role {
            joins
                .entry(Join::Interruption(name.clone()))
                .or_default()
                .push(i);
        }
    }
    for members in joins.values() {
        for pair in members.windows(2) {
            edges[pair[0]].push((pair[1], None));
            edges[pair[1]].push((pair[0], None));
        }
    }

    // 0-1 breadth first search: wires cost one, joins nothing.
    let starts: Vec<usize> = from.iter().filter_map(|e| index.get(e).copied()).collect();
    let goals: BTreeSet<usize> = to.iter().filter_map(|e| index.get(e).copied()).collect();
    let mut cost = vec![u32::MAX; edges.len()];
    let mut prev: Vec<Option<(usize, Option<WireId>)>> = vec![None; edges.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &s in &starts {
        cost[s] = 0;
        queue.push_back(s);
    }
    while let Some(a) = queue.pop_front() {
        for &(b, wire) in &edges[a] {
            let c = cost[a] + u32::from(wire.is_some());
            if c < cost[b] {
                cost[b] = c;
                prev[b] = Some((a, wire));
                if wire.is_some() {
                    queue.push_back(b);
                } else {
                    queue.push_front(b);
                }
            }
        }
    }
    let best = goals
        .iter()
        .copied()
        .filter(|g| cost[*g] != u32::MAX)
        .min_by_key(|g| (cost[*g], *g));
    let Some(goal) = best else {
        return Route {
            wires: net.wires.clone(),
            via: symbols_of(&mut (0..net.endpoints.len())),
            traced: false,
        };
    };
    let mut wires = Vec::new();
    let mut walked = vec![goal];
    let mut at = goal;
    while let Some((p, wire)) = prev[at] {
        if let Some(w) = wire {
            wires.push(w);
        }
        walked.push(p);
        at = p;
    }
    wires.reverse();
    Route {
        wires,
        via: symbols_of(&mut walked.into_iter()),
        traced: true,
    }
}

// ---------------------------------------------------------------------------
// Numbers
