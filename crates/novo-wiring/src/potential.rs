//! Potentials (DESIGN.md §2 and §9): declared once at a source and flowing
//! from there, never assigned wire by wire. Select the three incoming
//! conductors, right click, take "Declare source: 3~ 400 V (L1, L2, L3)".
//!
//! A source is a potential feed symbol on a wire (the model's potential
//! definition point), so the potential flows through connected wires,
//! contacts and terminals, and changing the source changes everything
//! downstream. Wires that already carry a potential from upstream show
//! what they carry instead; overriding one conductor waits for the model's
//! wire potential (WS-02). PE, N and PEN recognised from connection names
//! (`-X4:PE`) are automatic under a switchable rule, not a menu choice.

use novo_core::{
    Endpoint, Netlist, PageId, Placement, Point, PotentialKind, Project, Result, Rotation,
    SymbolId, SymbolRole, TerminalKind, Tx, WireId,
};
use novo_symbols::Symbol;

use crate::edit::{self, PlaceOptions, find_or_add_potential};
use crate::geometry::{EPS, snap, wire_points};

/// Library id of the potential feed symbol.
pub const FEED_SYMBOL: &str = "iec/connectivity/potential_feed";

/// The feed drawn as the protective earth symbol: same pin as
/// [`FEED_SYMBOL`], so wires stay where they are when a feed becomes PE.
pub const FEED_PE_SYMBOL: &str = "iec/connectivity/potential_feed_pe";

/// Whether a feed of this potential kind is drawn with the earth symbol.
pub fn draws_as_earth(kind: PotentialKind) -> bool {
    matches!(kind, PotentialKind::ProtectiveEarth | PotentialKind::Pen)
}

/// One potential to give one wire.
#[derive(Debug, Clone, PartialEq)]
pub struct PotentialSpec {
    pub name: String,
    pub kind: PotentialKind,
    /// Nominal voltage in volts.
    pub voltage: Option<f64>,
}

impl PotentialSpec {
    pub fn new(name: &str, kind: PotentialKind, voltage: Option<f64>) -> Self {
        PotentialSpec {
            name: name.into(),
            kind,
            voltage,
        }
    }
}

/// A right-click choice: one potential per selected wire, in page order.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub specs: Vec<PotentialSpec>,
}

/// The potential part of the context menu for selected wires.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PotentialMenu {
    /// The selected wires in page order; `Suggestion::specs` pair with them.
    pub wires: Vec<WireId>,
    /// What the wires carry, shown first when any carries something
    /// ("Carries L1 · L2 · L3").
    pub carried: Option<String>,
    /// Sources to declare (or change, where the source sits on these very
    /// wires), best first. Empty when a wire's potential flows in from
    /// upstream: that is changed at its source.
    pub declare: Vec<Suggestion>,
}

/// Builds the potential menu for wires. `supply_names` is the rule that
/// recognises PE, N and PEN from connection names.
pub fn menu(project: &Project, wires: &[WireId], supply_names: bool) -> PotentialMenu {
    let wires = page_order(project, wires);
    if wires.is_empty() {
        return PotentialMenu::default();
    }
    let netlist = project.netlist();
    let mut names = Vec::new();
    let mut any = false;
    let mut upstream = false;
    let mut own_source = false;
    for &w in &wires {
        let has_feed = net_has_feed(project, &netlist, w);
        if let Some(name) = wire_potential(project, &netlist, w) {
            any = true;
            own_source |= has_feed;
            upstream |= !has_feed;
            names.push(name);
        } else if let Some(spec) = supply_names
            .then(|| inferred(project, &netlist, w))
            .flatten()
        {
            any = true;
            upstream = true;
            names.push(format!("{} (by name)", spec.name));
        } else {
            names.push("none".into());
        }
    }
    let carried = any.then(|| carries_line(&names));
    let declare = if upstream {
        Vec::new()
    } else {
        let verb = if own_source {
            "Change source"
        } else {
            "Declare source"
        };
        suggestions(wires.len())
            .into_iter()
            .map(|s| Suggestion {
                label: format!("{verb}: {}", s.label),
                ..s
            })
            .collect()
    };
    PotentialMenu {
        wires,
        carried,
        declare,
    }
}

/// How many potentials the menu header names before it counts the rest.
const CARRIES_SHOWN: usize = 5;

/// "Carries L1 · L2 · L3": each potential once, in page order, so a whole selected feeder
/// does not make a header wider than the screen (PC2-99).
fn carries_line(names: &[String]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if !seen.contains(&name.as_str()) {
            seen.push(name);
        }
    }
    let shown = seen.len().min(CARRIES_SHOWN);
    let mut line = format!("Carries {}", seen[..shown].join(" · "));
    if seen.len() > shown {
        line.push_str(&format!(" and {} more", seen.len() - shown));
    }
    line
}

/// Whether a wire's net holds a potential feed itself (its source is here).
fn net_has_feed(project: &Project, netlist: &Netlist, wire: WireId) -> bool {
    let Some(net) = project.wire(wire).and_then(|w| netlist.net_of_wire(w)) else {
        return false;
    };
    netlist.net(net).endpoints.iter().any(|e| match *e {
        Endpoint::Pin { symbol, .. } => project
            .symbol(symbol)
            .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. })),
        _ => false,
    })
}

fn line(name: &str, v: f64) -> PotentialSpec {
    PotentialSpec::new(name, PotentialKind::Line, Some(v))
}
fn pe() -> PotentialSpec {
    PotentialSpec::new("PE", PotentialKind::ProtectiveEarth, None)
}
fn n() -> PotentialSpec {
    PotentialSpec::new("N", PotentialKind::Neutral, None)
}
fn pen() -> PotentialSpec {
    PotentialSpec::new("PEN", PotentialKind::ProtectiveEarth, None)
}

/// Sorts wires the way they read on the page: parallel horizontal wires top
/// to bottom, parallel vertical wires left to right.
pub fn page_order(project: &Project, wires: &[WireId]) -> Vec<WireId> {
    let mut keyed: Vec<(WireId, Point, bool)> = wires
        .iter()
        .filter_map(|&w| {
            let pts = wire_points(project, w)?;
            // The longest segment decides the wire's direction.
            let (a, b) = pts
                .windows(2)
                .map(|s| (s[0], s[1]))
                .max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))?;
            let vertical = (b.y - a.y).abs() > (b.x - a.x).abs();
            Some((
                w,
                Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
                vertical,
            ))
        })
        .collect();
    let vertical = keyed.iter().filter(|k| k.2).count() * 2 > keyed.len();
    keyed.sort_by(|a, b| {
        if vertical {
            a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y))
        } else {
            a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x))
        }
    });
    keyed.into_iter().map(|k| k.0).collect()
}

/// The potential a net's connections imply: a pin or terminal named `PE`,
/// `N` or `PEN` (`-X4:PE`), or a PE or N terminal.
pub fn inferred(project: &Project, netlist: &Netlist, wire: WireId) -> Option<PotentialSpec> {
    let w = project.wire(wire)?;
    let net = netlist.net(netlist.net_of_wire(w)?);
    for end in &net.endpoints {
        let Endpoint::Pin { symbol, pin } = *end else {
            continue;
        };
        let Some(sym) = project.symbol(symbol) else {
            continue;
        };
        let mut names: Vec<String> = Vec::new();
        if let Some(t) = sym.terminal_of_pin(pin).and_then(|t| project.terminal(t)) {
            match t.kind {
                TerminalKind::ProtectiveEarth => return Some(pe()),
                TerminalKind::Neutral => return Some(n()),
                _ => names.push(t.name.clone()),
            }
        } else if matches!(sym.role, SymbolRole::Device { .. } | SymbolRole::Unassigned) {
            names.extend(sym.pins.get(usize::from(pin)).map(|p| p.name.clone()));
        }
        for name in names {
            match name.to_uppercase().as_str() {
                "PE" => return Some(pe()),
                "PEN" => return Some(pen()),
                "N" => return Some(n()),
                _ => {}
            }
        }
    }
    None
}

/// The standard sets for a number of wires, best first, unlabelled by
/// verb; [`menu`] decides whether they are offered.
pub fn suggestions(wires: usize) -> Vec<Suggestion> {
    let s = |label: &str, specs: Vec<PotentialSpec>| Suggestion {
        label: label.into(),
        specs,
    };
    match wires {
        1 => vec![
            s("PE", vec![pe()]),
            s("N", vec![n()]),
            s("PEN", vec![pen()]),
            s("L 230 V", vec![line("L", 230.0)]),
            s(
                "+24 V DC",
                vec![PotentialSpec::new(
                    "24V",
                    PotentialKind::DcPositive,
                    Some(24.0),
                )],
            ),
            s(
                "0 V DC",
                vec![PotentialSpec::new(
                    "0V",
                    PotentialKind::DcNegative,
                    Some(0.0),
                )],
            ),
        ],
        2 => vec![
            s("230 V (L, N)", vec![line("L", 230.0), n()]),
            s(
                "24 V DC (+24 V, 0 V)",
                vec![
                    PotentialSpec::new("24V", PotentialKind::DcPositive, Some(24.0)),
                    PotentialSpec::new("0V", PotentialKind::DcNegative, Some(0.0)),
                ],
            ),
            s("230 V (L, PE)", vec![line("L", 230.0), pe()]),
        ],
        3 => vec![
            s(
                "3~ 400 V (L1, L2, L3)",
                vec![line("L1", 400.0), line("L2", 400.0), line("L3", 400.0)],
            ),
            s("230 V (L, N, PE)", vec![line("L", 230.0), n(), pe()]),
        ],
        4 => vec![
            s(
                "3~ 400 V + PE (L1, L2, L3, PE)",
                vec![
                    line("L1", 400.0),
                    line("L2", 400.0),
                    line("L3", 400.0),
                    pe(),
                ],
            ),
            s(
                "3~ 400 V + N (L1, L2, L3, N)",
                vec![line("L1", 400.0), line("L2", 400.0), line("L3", 400.0), n()],
            ),
            s(
                "3~ 400 V, PEN (L1, L2, L3, PEN)",
                vec![
                    line("L1", 400.0),
                    line("L2", 400.0),
                    line("L3", 400.0),
                    pen(),
                ],
            ),
        ],
        5 => vec![s(
            "3~ 400 V + N + PE (L1, L2, L3, N, PE)",
            vec![
                line("L1", 400.0),
                line("L2", 400.0),
                line("L3", 400.0),
                n(),
                pe(),
            ],
        )],
        _ => Vec::new(),
    }
}

/// Gives each wire its potential: removes any potential feed already in its
/// net and hangs a new one on the wire, so the whole net changes at once.
/// `wires` and `specs` pair up in order.
pub fn assign(
    tx: &mut Tx<'_>,
    feed: &Symbol,
    earth_feed: &Symbol,
    wires: &[WireId],
    specs: &[PotentialSpec],
) -> Result<()> {
    for (&wire, spec) in wires.iter().zip(specs) {
        let Some(page) = tx.project().wire(wire).map(|w| w.page) else {
            continue;
        };
        let potential = find_or_add_potential(tx, &spec.name, spec.kind, spec.voltage)?;
        // Feeds already defining this net are re-pointed at the new potential
        // in place. Deleting them would take their wires along (a wire that
        // runs from the feed's pin to a device loses its end) and leave the
        // device pin unconnected.
        let netlist = tx.project().netlist();
        let w = tx.project().wire(wire).expect("checked above").clone();
        if let Some(net) = netlist.net_of_wire(&w) {
            let old: Vec<SymbolId> = netlist
                .net(net)
                .endpoints
                .iter()
                .filter_map(|e| match *e {
                    Endpoint::Pin { symbol, .. } => Some(symbol),
                    _ => None,
                })
                .filter(|&s| {
                    tx.project()
                        .symbol(s)
                        .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
                })
                .collect();
            if !old.is_empty() {
                let symbols = FeedSymbols {
                    line: feed.id.clone(),
                    earth: earth_feed.id.clone(),
                };
                set_feed_potential(tx, &old, spec, &symbols)?;
                continue;
            }
        }
        // The wire may have been joined with another by the tidy-up; find
        // the wire at the same place again.
        let wire = if tx.project().wire(wire).is_some() {
            wire
        } else {
            let Some(p) = w
                .route
                .first()
                .copied()
                .or_else(|| tx.project().endpoint_position(w.from))
            else {
                continue;
            };
            match edit::wire_near(tx.project(), page, p, EPS) {
                Some(w) => w,
                None => continue,
            }
        };
        let Some(placement) = feed_placement(tx.project(), wire) else {
            continue;
        };
        let options = PlaceOptions {
            potential: Some(potential),
            ..PlaceOptions::new()
        };
        let art = if draws_as_earth(spec.kind) {
            earth_feed
        } else {
            feed
        };
        edit::place(tx, page, art, placement, &options)?;
        novo_terminals::mark_earthed(tx)?;
    }
    Ok(())
}

/// Where a feed goes on a wire: on its first segment, standing on the wire
/// from above. On a vertical wire the feed's arrow lies along the wire
/// itself, so feeds on parallel phases 8 mm apart do not collide; on a
/// horizontal wire it stands on the wire. The pin lands 12 mm in from the
/// start (on the 4 mm grid) or halfway along a shorter segment.
fn feed_placement(project: &Project, wire: WireId) -> Option<Placement> {
    let pts = wire_points(project, wire)?;
    let (seg_a, seg_b) = pts
        .windows(2)
        .map(|s| (s[0], s[1]))
        .find(|(a, b)| a.distance(*b) > 2.0 * EPS)?;
    let len = seg_a.distance(seg_b);
    let dir = Point::new((seg_b.x - seg_a.x) / len, (seg_b.y - seg_a.y) / len);
    let along = if len > 24.0 { 12.0 } else { len / 2.0 };
    let mut at = Point::new(seg_a.x + dir.x * along, seg_a.y + dir.y * along);
    let snapped = snap(at, 4.0);
    let inside = |p: Point| {
        let t = (p.x - seg_a.x) * dir.x + (p.y - seg_a.y) * dir.y;
        let off = ((p.x - seg_a.x) * dir.y - (p.y - seg_a.y) * dir.x).abs();
        t > EPS && t < len - EPS && off < EPS
    };
    if inside(snapped) {
        at = snapped;
    }
    // The feed's pin is 8 mm below its origin and points down.
    Some(Placement {
        origin: Point::new(at.x, at.y - 8.0),
        rotation: Rotation::R0,
        mirrored: false,
    })
}

/// Right-click a feed, Set potential: gives every feed in `feeds` the named
/// potential (created from `spec` when missing). The wires and terminals on
/// them follow through the netlist, so this is one undo step for the lot.
/// Symbols that are not potential feeds are skipped; returns those changed.
pub fn set_feed_potential(
    tx: &mut Tx<'_>,
    feeds: &[SymbolId],
    spec: &PotentialSpec,
    symbols: &FeedSymbols,
) -> Result<Vec<SymbolId>> {
    let named = crate::clash::Named::of(tx.project());
    let potential = find_or_add_potential(tx, &spec.name, spec.kind, spec.voltage)?;
    let key = symbols.for_kind(spec.kind);
    let mut changed = Vec::new();
    for &feed in feeds {
        let Some(sym) = tx.project().symbol(feed) else {
            continue;
        };
        let SymbolRole::PotentialFeed { potential: p } = sym.role else {
            continue;
        };
        let wrong_art = sym.symbol.0 != key;
        if p == potential && !wrong_art {
            continue;
        }
        if p != potential {
            tx.set_role(feed, SymbolRole::PotentialFeed { potential })?;
        }
        if wrong_art {
            tx.set_symbol_key(feed, key.into())?;
        }
        changed.push(feed);
    }
    named.carry(tx)?;
    if !changed.is_empty() {
        // A terminal already on the wire becomes a PE terminal when the net
        // turns into PE, as it would have been had the PE feed come first.
        novo_terminals::mark_earthed(tx)?;
    }
    Ok(changed)
}

/// "Number automatically" on feeds: the line feeds among `feeds` (all of
/// them when `feeds` holds none) are named `L1`, `L2`, ... in drawing order,
/// page by page and left to right. Other potentials (PE, N, 24 V) keep their
/// names. Returns how many feeds got a different name.
pub fn renumber_feeds(tx: &mut Tx<'_>, feeds: &[SymbolId]) -> Result<usize> {
    let project = tx.project();
    let is_line = |s: &novo_core::SymbolInstance| match s.role {
        SymbolRole::PotentialFeed { potential } => project
            .potential(potential)
            .is_some_and(|p| p.kind == PotentialKind::Line),
        _ => false,
    };
    let mut picked: Vec<(usize, f64, f64, SymbolId)> = project
        .symbols()
        .filter(|s| is_line(s) && (feeds.is_empty() || feeds.contains(&s.id)))
        .map(|s| {
            let page = project
                .pages_in_order()
                .iter()
                .position(|p| p.id == s.page)
                .unwrap_or(usize::MAX);
            (page, s.placement.origin.x, s.placement.origin.y, s.id)
        })
        .collect();
    picked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    let named = crate::clash::Named::of(tx.project());
    let mut changed = 0;
    for (n, (_, _, _, feed)) in picked.into_iter().enumerate() {
        let name = format!("L{}", n + 1);
        let Some(SymbolRole::PotentialFeed { potential }) =
            tx.project().symbol(feed).map(|s| s.role.clone())
        else {
            continue;
        };
        let Some(old) = tx.project().potential(potential).cloned() else {
            continue;
        };
        if old.name == name {
            continue;
        }
        let target = find_or_add_potential(tx, &name, old.kind, old.voltage)?;
        tx.set_role(feed, SymbolRole::PotentialFeed { potential: target })?;
        // A numbered feed is the person's own now, not a provisional name.
        tx.set_property(feed, crate::feed_name::PROVISIONAL, None)?;
        changed += 1;
    }
    named.carry(tx)?;
    Ok(changed)
}

/// The names the selected feeds get, in order, for `count` feeds.
///
/// AC: one to three feeds are `L1`..`L3`; four are `L1, L2, L3, PE` (no `N`
/// before there are five); five are `L1, L2, L3, N, PE`; more than five
/// carry on with `L4`.. before `N` and `PE`. DC (every selected feed is a
/// DC potential): `L+`; `L+, M`; `L+, M, PE`; `L+, L-, M, PE`. `None` when
/// there is no such set (five or more DC feeds).
pub fn feed_set(count: usize, dc: bool) -> Option<Vec<(&'static str, PotentialKind)>> {
    use PotentialKind::*;
    if dc {
        let all = [
            ("L+", DcPositive),
            ("L-", DcNegative),
            ("M", DcNegative),
            ("PE", ProtectiveEarth),
        ];
        let pick: &[usize] = match count {
            1 => &[0],
            2 => &[0, 2],
            3 => &[0, 2, 3],
            4 => &[0, 1, 2, 3],
            _ => return None,
        };
        return Some(pick.iter().map(|&i| all[i]).collect());
    }
    let mut out: Vec<(&'static str, PotentialKind)> = Vec::new();
    match count {
        0 => {}
        1..=3 => out.extend((1..=count).map(|n| (LINE_NAMES[n - 1], Line))),
        4 => {
            out.extend(LINE_NAMES[..3].iter().map(|n| (*n, Line)));
            out.push(("PE", ProtectiveEarth));
        }
        _ => {
            out.extend(
                (1..=count - 2).map(|n| (LINE_NAMES.get(n - 1).copied().unwrap_or("L"), Line)),
            );
            out.push(("N", Neutral));
            out.push(("PE", ProtectiveEarth));
        }
    }
    Some(out)
}

const LINE_NAMES: [&str; 8] = ["L1", "L2", "L3", "L4", "L5", "L6", "L7", "L8"];

/// "Number feeds" (keyboard shortcut Shift+N): names the potential feeds in
/// `feeds` by how many there are (see [`feed_set`]), in drawing order: page
/// by page, left to right, or top to bottom when the feeds sit in a column.
/// Feeds that are not potential feeds are skipped. One transaction, so one
/// undo step. Returns how many feeds got a different potential, or an error
/// text when there is no such set.
pub fn number_feeds(
    tx: &mut Tx<'_>,
    feeds: &[SymbolId],
    symbols: &FeedSymbols,
) -> Result<std::result::Result<usize, String>> {
    let project = tx.project();
    let mut picked: Vec<(usize, Point, SymbolId, PotentialKind, Option<f64>)> = Vec::new();
    for &f in feeds {
        let Some(sym) = project.symbol(f) else {
            continue;
        };
        let SymbolRole::PotentialFeed { potential } = sym.role else {
            continue;
        };
        let Some(p) = project.potential(potential) else {
            continue;
        };
        let page = project
            .pages_in_order()
            .iter()
            .position(|pg| pg.id == sym.page)
            .unwrap_or(usize::MAX);
        picked.push((page, sym.placement.origin, f, p.kind, p.voltage));
    }
    if picked.is_empty() {
        return Ok(Ok(0));
    }
    let dc = picked
        .iter()
        .all(|(_, _, _, k, _)| matches!(k, PotentialKind::DcPositive | PotentialKind::DcNegative));
    let Some(set) = feed_set(picked.len(), dc) else {
        return Ok(Err(format!("No naming for {} DC feeds", picked.len())));
    };
    let voltage = picked.iter().find_map(|(_, _, _, k, v)| match k {
        PotentialKind::Line | PotentialKind::DcPositive => *v,
        _ => None,
    });
    // A column reads top to bottom (y grows downwards), a row left to right.
    let (min_x, max_x, min_y, max_y) = picked.iter().fold(
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
        |(a, b, c, d), (_, o, ..)| (a.min(o.x), b.max(o.x), c.min(o.y), d.max(o.y)),
    );
    let column = (max_y - min_y) > (max_x - min_x);
    picked.sort_by(|a, b| {
        let by_pos = if column {
            a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x))
        } else {
            a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y))
        };
        a.0.cmp(&b.0).then(by_pos).then(a.2.cmp(&b.2))
    });
    let mut changed = 0;
    for ((_, _, feed, ..), (name, kind)) in picked.into_iter().zip(set) {
        let v = match kind {
            PotentialKind::Line | PotentialKind::DcPositive => voltage,
            _ => None,
        };
        let spec = PotentialSpec::new(name, kind, v);
        if !set_feed_potential(tx, &[feed], &spec, symbols)?.is_empty() {
            changed += 1;
        }
        // A numbered feed is the person's own now, not a provisional name.
        tx.set_property(feed, crate::feed_name::PROVISIONAL, None)?;
    }
    Ok(Ok(changed))
}

/// The two symbols a potential feed is drawn with, in the project's pack.
#[derive(Debug, Clone)]
pub struct FeedSymbols {
    pub line: String,
    pub earth: String,
}

impl Default for FeedSymbols {
    /// The IEC pack.
    fn default() -> Self {
        Self {
            line: FEED_SYMBOL.into(),
            earth: FEED_PE_SYMBOL.into(),
        }
    }
}

impl FeedSymbols {
    /// The symbol for a feed of this potential kind.
    pub fn for_kind(&self, kind: PotentialKind) -> &str {
        if draws_as_earth(kind) {
            &self.earth
        } else {
            &self.line
        }
    }
}

/// The potential names of a wire's net, for status text.
pub fn wire_potential(project: &Project, netlist: &Netlist, wire: WireId) -> Option<String> {
    let w = project.wire(wire)?;
    let net = netlist.net(netlist.net_of_wire(w)?);
    let names: Vec<&str> = net
        .potentials
        .iter()
        .filter_map(|p| project.potential(*p).map(|p| p.name.as_str()))
        .collect();
    (!names.is_empty()).then(|| names.join(" / "))
}

/// Wires on a page, for scripts that select by page.
pub fn page_wires(project: &Project, page: PageId) -> Vec<WireId> {
    project.page_contents(page).wires
}

#[cfg(test)]
mod carries_tests {
    use super::carries_line;

    #[test]
    fn a_header_names_each_potential_once_and_counts_the_rest() {
        let names: Vec<String> = ["L1", "L2", "L1", "L3", "N", "PE", "24V", "0V", "PE"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(
            carries_line(&names),
            "Carries L1 · L2 · L3 · N · PE and 2 more"
        );
        assert_eq!(carries_line(&names[..3]), "Carries L1 · L2");
    }
}
