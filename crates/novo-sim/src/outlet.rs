//! A supply named again behind a switch.
//!
//! A drawing gives a supply its name where it enters (`L1` at the incoming terminals) and uses
//! the same name, or a new one, after the main switch, a breaker or a fuse, and after a power
//! supply. Those later names are not supplies of their own: with the switch open nothing may
//! reach them. Here such a definition is an *outlet*: it exists only while the pole in front of
//! it is closed and fed (a power supply's output: only while the power supply is fed), and every
//! other definition of the same potential further down is fed from the outlets.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use novo_core::{AnyId, Endpoint, Net, Netlist, PotentialId, Project, SymbolId, SymbolInstance};

use crate::{Gate, Live, PoleState, Solution, plc};

/// What has to hold for an outlet to carry its potential.
#[derive(Debug)]
enum Through {
    /// A closed pole with a live net in front of it.
    Pole {
        symbol: SymbolId,
        group: usize,
        input: usize,
    },
    /// A power supply's output: live while its wired inputs are.
    Source { inputs: Vec<usize> },
    /// A name with no name in front of it: live while every pole from it back to a main switch
    /// or a converter is closed and the converter's inputs are live (no inputs: a main switch).
    Unnamed {
        poles: Vec<(SymbolId, usize)>,
        inputs: Vec<usize>,
    },
}

#[derive(Debug)]
struct Outlet {
    potential: PotentialId,
    net: usize,
    through: Through,
}

#[derive(Debug, Default)]
pub(crate) struct Outlets {
    outlets: Vec<Outlet>,
    /// The definitions fed from the outlets rather than supplies themselves.
    distributed: BTreeSet<(usize, PotentialId)>,
    /// By outlet net and potential: the distributed nets the name joins to it.
    joins: BTreeMap<(usize, PotentialId), Vec<usize>>,
    /// By a name given behind a switch or a converter: the names of the same conductor in front
    /// of it (`CE` behind a breaker is the control transformer's `L+`, `MB1` behind the main
    /// contactor is `MA1`).
    renames: BTreeMap<PotentialId, BTreeSet<PotentialId>>,
}

impl Outlets {
    pub(crate) fn len(&self) -> usize {
        self.outlets.len()
    }

    /// Which outlets are fed, judged by the last solution (`None`: none yet).
    pub(crate) fn fed(&self, state: &PoleState, last: Option<&Solution>) -> Vec<bool> {
        let live = |n: usize| last.is_some_and(|s| !matches!(s.nets[n], Live::Dead));
        self.outlets
            .iter()
            .map(|o| match &o.through {
                Through::Pole {
                    symbol,
                    group,
                    input,
                } => state.is_closed(*symbol, *group) && live(*input),
                Through::Source { inputs } => inputs.iter().all(|&n| live(n)),
                Through::Unnamed { poles, inputs } => {
                    poles.iter().all(|&(s, g)| state.is_closed(s, g))
                        && inputs.iter().all(|&n| live(n))
                }
            })
            .collect()
    }

    /// Whether `net`'s definition of `potential` stands as a supply of its own right now.
    pub(crate) fn defines(&self, net: usize, potential: PotentialId, fed: &[bool]) -> bool {
        if self.distributed.contains(&(net, potential)) {
            return false;
        }
        let mut here = self
            .outlets
            .iter()
            .zip(fed)
            .filter(|(o, _)| o.net == net && o.potential == potential)
            .peekable();
        here.peek().is_none() || here.any(|(_, &fed)| fed)
    }

    /// Whether `net` takes `potential` from the outlets. Such a net has its name already: no
    /// walk enters it through a pole.
    pub(crate) fn takes(&self, net: usize, potential: PotentialId) -> bool {
        self.distributed.contains(&(net, potential))
    }

    /// The fed outlet nets that give `net` its `potential`.
    pub(crate) fn feeders<'a>(
        &'a self,
        net: usize,
        potential: PotentialId,
        fed: &'a [bool],
    ) -> impl Iterator<Item = usize> + 'a {
        self.joins
            .iter()
            .filter(move |((from, p), to)| {
                *p == potential && to.contains(&net) && self.defines(*from, potential, fed)
            })
            .map(|((from, _), _)| *from)
    }

    /// Takes the later names out of `met` where the earlier name of the same conductor is there
    /// too: a supply does not short against itself under a second name.
    pub(crate) fn one_name(&self, met: &mut Vec<PotentialId>) {
        if met.len() < 2 {
            return;
        }
        let all = met.clone();
        met.retain(|p| {
            !all.iter()
                .any(|q| self.renamed(*p, *q) && !self.renamed(*q, *p))
        });
    }

    /// Whether `later` is a name given further down the conductor named `earlier`.
    fn renamed(&self, later: PotentialId, earlier: PotentialId) -> bool {
        let mut seen = BTreeSet::from([later]);
        let mut queue = vec![later];
        while let Some(at) = queue.pop() {
            for &before in self.renames.get(&at).into_iter().flatten() {
                if before == earlier {
                    return true;
                }
                if seen.insert(before) {
                    queue.push(before);
                }
            }
        }
        false
    }

    /// The nets an outlet net feeds by name.
    pub(crate) fn joined(&self, net: usize, potential: PotentialId) -> &[usize] {
        self.joins.get(&(net, potential)).map_or(&[], Vec::as_slice)
    }
}

/// The function (`=A1`) of the page a net is drawn on; empty outside any function.
fn function_of<'a>(project: &'a Project, net: &Net) -> &'a [String] {
    net.endpoints
        .iter()
        .find_map(|end| match end {
            Endpoint::Pin { symbol, .. } => {
                let page = project.symbol(*symbol)?.page;
                Some(project.page(page)?.structure.function.as_slice())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// Terminals and connectors join their pins for good: nothing to switch.
fn switches(key: &str) -> bool {
    // A terminal, connector or distribution block joins its pins: there is nothing in it to close.
    !key.contains("/terminals/")
        && !key.contains("/connectors/")
        && !key.contains("/modules/module_box")
}

/// A way across a symbol from one net to another, upstream: (symbol, group, from, to).
type Step<'a> = (&'a SymbolInstance, usize, usize, usize);

/// Every way upstream across a symbol: a pole from its output to its input, a block that joins
/// more pins than two in every direction.
fn steps<'a>(project: &'a Project, netlist: &Netlist) -> Vec<Step<'a>> {
    let mut out = Vec::new();
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            let nets: Vec<usize> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .map(|n| n.0 as usize)
                .collect();
            if let ([_, _], &[input, output]) = (&group[..], &nets[..]) {
                out.push((symbol, g, output, input));
            } else if group.len() > 2 {
                for &a in &nets {
                    out.extend(nets.iter().map(|&b| (symbol, g, a, b)));
                }
            }
        }
    }
    out
}

/// The poles to close, and the converter's inputs (empty for a main switch).
type Behind = (Vec<(SymbolId, usize)>, Vec<usize>);

/// What has to be closed from a pole back to the nearest main switch or converter output;
/// `None` when neither is behind it.
fn to_supply(
    from_net: &[Vec<Step<'_>>],
    gates: &[Gate],
    (symbol, group, input, output): (&SymbolInstance, usize, usize, usize),
) -> Option<Behind> {
    let main = |s: &SymbolInstance| s.symbol.0.contains("/switches/main_switch");
    let mut seen = BTreeSet::from([output, input]);
    let mut queue = VecDeque::from([(input, vec![(symbol.id, group)], main(symbol))]);
    while let Some((net, path, at_switch)) = queue.pop_front() {
        if at_switch {
            return Some((path, Vec::new()));
        }
        if let Some(gate) = gates.iter().find(|g| g.outputs.contains(&net)) {
            return Some((path, gate.inputs.clone()));
        }
        for &(s, g, _, to) in &from_net[net] {
            if !seen.insert(to) {
                continue;
            }
            let mut path = path.clone();
            let switched = switches(&s.symbol.0);
            // A terminal, connector or block has nothing to close.
            if switched {
                path.push((s.id, g));
            }
            queue.push_back((to, path, switched && main(s)));
        }
    }
    None
}

/// The names on the conductor that arrives at `input`: the first named nets met walking
/// upstream, through terminals, blocks and poles from their output to their input only.
fn names_upstream(nets: &[Net], from_net: &[Vec<Step<'_>>], input: usize) -> Vec<PotentialId> {
    let mut seen = BTreeSet::from([input]);
    let mut queue = vec![input];
    let mut names = Vec::new();
    while let Some(net) = queue.pop() {
        if !nets[net].defined.is_empty() {
            names.extend(nets[net].defined.iter().copied());
            continue;
        }
        queue.extend(
            from_net[net]
                .iter()
                .map(|step| step.3)
                .filter(|&n| seen.insert(n)),
        );
    }
    names
}

/// The named nets at `output` or past the terminals and blocks behind it, away from `input`.
fn named_after(nets: &[Net], joined: &[Vec<usize>], output: usize, input: usize) -> Vec<usize> {
    let mut seen = BTreeSet::from([input, output]);
    let mut queue = VecDeque::from([output]);
    let mut named = Vec::new();
    while let Some(net) = queue.pop_front() {
        if !nets[net].defined.is_empty() {
            named.push(net);
            continue;
        }
        queue.extend(joined[net].iter().copied().filter(|&n| seen.insert(n)));
    }
    named
}

/// Finds the outlets of a drawing and what each feeds.
pub(crate) fn find(project: &Project, netlist: &Netlist, gates: &[Gate]) -> Outlets {
    let nets = netlist.nets();
    let net_of = |symbol, pin| {
        netlist
            .net_of(Endpoint::pin(symbol, pin))
            .map(|n| n.0 as usize)
    };
    // Every pole as (symbol, group, input net, output net).
    let mut poles = Vec::new();
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if let [a, b] = group[..]
                && let (Some(a), Some(b)) = (net_of(symbol.id, a), net_of(symbol.id, b))
                && a != b
            {
                poles.push((symbol, g, a, b));
            }
        }
    }
    let upstream_steps = steps(project, netlist);
    // The steps that leave each net, in drawing order: the walk back looks them up by net.
    let mut from_net: Vec<Vec<Step<'_>>> = vec![Vec::new(); nets.len()];
    for &step in &upstream_steps {
        from_net[step.2].push(step);
    }
    let mut joined: Vec<Vec<usize>> = vec![Vec::new(); nets.len()];
    for &(symbol, group, a, b) in &upstream_steps {
        if symbol.pass_through[group].len() > 2 && a != b {
            joined[a].push(b);
        }
    }
    for &(symbol, _, a, b) in &poles {
        if !switches(&symbol.symbol.0) {
            joined[a].push(b);
            joined[b].push(a);
        }
    }
    let mut beside: Vec<Vec<usize>> = vec![Vec::new(); nets.len()];
    for &(_, _, a, b) in &poles {
        beside[a].push(b);
        beside[b].push(a);
    }
    // A block that joins more pins than two is on the way to a supply too.
    for &(symbol, group, a, b) in &upstream_steps {
        if symbol.pass_through[group].len() > 2 && a != b {
            beside[a].push(b);
        }
    }
    let mut outlets = Vec::new();
    let mut renames: BTreeMap<PotentialId, BTreeSet<PotentialId>> = BTreeMap::new();
    // The nets in front of an outlet, by potential: supplies or outlets further up.
    let mut above: BTreeMap<PotentialId, BTreeSet<usize>> = BTreeMap::new();
    for &(symbol, group, input, output) in &poles {
        if !switches(&symbol.symbol.0) {
            continue;
        }
        // The name may stand on the pole's output or past the terminals and blocks after it.
        let named = named_after(nets, &joined, output, input);
        if named.is_empty() {
            continue;
        }
        // Walk back from the pole's input to whatever supplies it, not through the output.
        let mut seen = BTreeSet::from([output, input]);
        let mut queue = VecDeque::from([input]);
        let mut behind = Vec::new();
        let mut supplied = false;
        while let Some(net) = queue.pop_front() {
            behind.push(net);
            if !nets[net].defined.is_empty() {
                supplied = true;
                continue;
            }
            queue.extend(beside[net].iter().copied().filter(|&n| seen.insert(n)));
        }
        let unnamed = if supplied {
            None
        } else {
            to_supply(&from_net, gates, (symbol, group, input, output))
        };
        if !supplied && unnamed.is_none() {
            continue;
        }
        let earlier = names_upstream(nets, &from_net, input);
        for net in named {
            for &potential in &nets[net].defined {
                renames
                    .entry(potential)
                    .or_default()
                    .extend(earlier.iter().copied().filter(|&e| e != potential));
                above.entry(potential).or_default().extend(&behind);
                outlets.push(Outlet {
                    potential,
                    net,
                    through: match &unnamed {
                        Some((poles, inputs)) => Through::Unnamed {
                            poles: poles.clone(),
                            inputs: inputs.clone(),
                        },
                        None => Through::Pole {
                            symbol: symbol.id,
                            group,
                            input,
                        },
                    },
                });
            }
        }
    }
    for gate in gates {
        // A name may also stand past the terminals and blocks behind the output (`0 V` on a
        // distribution block): it dies with the converter too.
        let mut seen: BTreeSet<usize> = gate.outputs.iter().copied().collect();
        let mut queue: Vec<usize> = seen.iter().copied().collect();
        while let Some(at) = queue.pop() {
            queue.extend(joined[at].iter().copied().filter(|&n| seen.insert(n)));
        }
        for &output in &gate.outputs {
            let earlier = &nets[output].defined;
            let mut behind = BTreeSet::from([output]);
            let mut queue = vec![output];
            while let Some(at) = queue.pop() {
                queue.extend(joined[at].iter().copied().filter(|&n| behind.insert(n)));
            }
            for n in behind.into_iter().filter(|&n| n != output) {
                for &potential in &nets[n].defined {
                    renames
                        .entry(potential)
                        .or_default()
                        .extend(earlier.iter().copied().filter(|&e| e != potential));
                }
            }
        }
        for n in seen {
            for &potential in &nets[n].defined {
                outlets.push(Outlet {
                    potential,
                    net: n,
                    through: Through::Source {
                        inputs: gate.inputs.clone(),
                    },
                });
            }
        }
    }
    let mut distributed = BTreeSet::new();
    let mut joins: BTreeMap<(usize, PotentialId), Vec<usize>> = BTreeMap::new();
    let named: BTreeSet<PotentialId> = outlets.iter().map(|o| o.potential).collect();
    // Looked up once per net: every potential asks for them.
    let functions: Vec<&[String]> = nets.iter().map(|net| function_of(project, net)).collect();
    for potential in named {
        let upstream = above.get(&potential);
        let is_above = |n: usize| upstream.is_some_and(|a| a.contains(&n));
        let own: BTreeSet<usize> = outlets
            .iter()
            .filter(|o| o.potential == potential)
            .map(|o| o.net)
            .collect();
        // The furthest down outlets feed the rest of the drawing.
        // A name that only a terminal carries (`N` on the way out to a switched load) labels
        // that run of wire; it is not where the rest of the drawing gets the supply from.
        // Unless terminals are all that names it: an incoming strip with no feed symbol.
        let on_terminals_only = nets
            .iter()
            .flat_map(|n| &n.sources)
            .filter(|s| s.potential == potential)
            .all(|s| matches!(s.by, AnyId::Terminal(_)));
        let furthest: Vec<usize> = own.iter().copied().filter(|&n| !is_above(n)).collect();
        let feeders: Vec<usize> = furthest
            .iter()
            .copied()
            .filter(|&n| {
                on_terminals_only
                    || nets[n]
                        .sources
                        .iter()
                        .any(|s| s.potential == potential && !matches!(s.by, AnyId::Terminal(_)))
            })
            .collect();
        if feeders.is_empty() && !furthest.is_empty() {
            continue;
        }
        for (n, net) in nets.iter().enumerate() {
            if own.contains(&n) || is_above(n) {
                continue;
            }
            // A PLC output's name exists only while the output is on: it is not fed by name.
            let standing = net.sources.iter().any(|s| {
                s.potential == potential
                    && !matches!(s.by, AnyId::Symbol(id)
                        if project.symbol(id).is_some_and(plc::is_plc_output))
            });
            if !standing {
                continue;
            }
            distributed.insert((n, potential));
            // A part of the plant with its own switch for this supply takes the name from that
            // switch alone: its neighbour's switch does not feed it.
            let here = functions[n];
            let mine = |f: &usize| !here.is_empty() && functions[*f] == here;
            let only_mine = feeders.iter().any(mine);
            for &from in feeders.iter().filter(|f| !only_mine || mine(f)) {
                joins.entry((from, potential)).or_default().push(n);
            }
        }
    }
    Outlets {
        outlets,
        distributed,
        joins,
        renames,
    }
}
