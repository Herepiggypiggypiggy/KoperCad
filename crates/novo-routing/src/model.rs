//! The bridge between the project model and the routing engine: read the
//! ducts on an enclosure's mounting plate. Engine duct ids are the raw
//! model ids of the rails.

use std::collections::{BTreeMap, HashMap};

use novo_core::{
    CabinetPlacement, DeviceId, Direction, PinRef, Project, Rail, RailKind, StructureId, SymbolRole,
};

use crate::{
    Anchor, Body, Clearance, Duct, Facing, Job, Kind, Network, Openings, Plan, Point, Point3,
    RailRow, Route, Rules, WireRules, plan_constrained,
};

/// The ducts on the plate of an enclosure, in model id order. DIN rails are
/// not ducts and are left out. A duct without a cross-section keeps
/// width and height 0, which the engine reports as unsized.
pub fn ducts(project: &Project, structure: StructureId) -> Vec<Duct> {
    let mut ducts: Vec<Duct> = project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::Duct)
        .map(|r| Duct {
            id: r.id.raw(),
            a: Point::new(r.x, r.y),
            b: if r.vertical {
                Point::new(r.x, r.y + r.length)
            } else {
                Point::new(r.x + r.length, r.y)
            },
            width: r.width,
            height: r.height,
        })
        .collect();
    // Ducts fitted at delivery, from the enclosure's spec (ids start at
    // `SPEC_DUCT_BASE`, past any model id).
    if let Some(st) = project.get::<novo_core::Structure>(structure) {
        let spec = novo_layout::spec::EnclosureSpec::read(&st.properties);
        let factory = spec
            .parts
            .iter()
            .filter(|p| p.kind == novo_layout::spec::PartKind::Duct);
        for (i, p) in factory.enumerate() {
            ducts.push(Duct {
                id: spec_duct_id(structure, i),
                a: Point::new(p.x, p.y),
                b: if p.vertical {
                    Point::new(p.x, p.y + p.length)
                } else {
                    Point::new(p.x + p.length, p.y)
                },
                width: p.width,
                height: p.height,
            });
        }
    }
    join_ducts_at_sides(&mut ducts);
    ducts
}

/// Duct ids at or above this belong to the enclosure's spec, not to a rail
/// of the model.
pub const SPEC_DUCT_BASE: u64 = 1 << 40;

/// The duct id of the `i`-th factory duct of an enclosure's spec: unique per
/// enclosure (at most 1024 factory ducts each).
pub fn spec_duct_id(structure: StructureId, i: usize) -> u64 {
    SPEC_DUCT_BASE + structure.raw() * 1024 + i as u64
}

/// Ducts meet in a T or a corner with one ending against the side of the
/// other (they never cross). The engine joins ducts where their centre lines
/// meet, so an end that lies against the side of another duct is carried on
/// to that duct's centre line: the wires turn there.
fn join_ducts_at_sides(ducts: &mut [Duct]) {
    const TOUCH_MM: f64 = 0.5;
    let others: Vec<Duct> = ducts.to_vec();
    for d in ducts.iter_mut() {
        let horizontal = (d.a.y - d.b.y).abs() < 1e-9;
        for end in 0..2 {
            let p = if end == 0 { d.a } else { d.b };
            let joined = others.iter().find_map(|o| {
                if o.id == d.id || !o.width.is_finite() {
                    return None;
                }
                let o_horizontal = (o.a.y - o.b.y).abs() < 1e-9;
                if o_horizontal == horizontal {
                    return None;
                }
                let half = o.width.max(0.0) / 2.0;
                // `o`'s run, and how far `p` is from its centre line.
                let (across, along, lo, hi) = if o_horizontal {
                    ((p.y - o.a.y).abs(), p.x, o.a.x.min(o.b.x), o.a.x.max(o.b.x))
                } else {
                    ((p.x - o.a.x).abs(), p.y, o.a.y.min(o.b.y), o.a.y.max(o.b.y))
                };
                // Against the side, not on the centre line (already joined).
                let against = half > 0.0 && (across - half).abs() <= TOUCH_MM;
                (against && along >= lo - TOUCH_MM && along <= hi + TOUCH_MM).then(|| {
                    if o_horizontal {
                        Point::new(p.x, o.a.y)
                    } else {
                        Point::new(o.a.x, p.y)
                    }
                })
            });
            if let Some(q) = joined {
                if end == 0 {
                    d.a = q;
                } else {
                    d.b = q;
                }
            }
        }
    }
}

/// Property on a duct: the pitch of its slots in millimetres (a wire
/// enters at the slot nearest its terminal). Without it a wire may enter
/// anywhere along the duct.
pub const SLOT_PITCH: &str = "duct.slot_pitch_mm";

/// Property on a duct: `closed` for a duct without side slots, which a wire
/// enters or leaves only at its ends.
pub const SLOTS: &str = "duct.slots";

/// How the wires get in and out of each duct of an enclosure, from the
/// ducts' [`SLOT_PITCH`] and [`SLOTS`] properties. Ducts that say nothing
/// are left out (anywhere).
fn duct_openings(project: &Project, structure: StructureId) -> Vec<(u64, Openings)> {
    let number = |v: &novo_core::Value| match v {
        novo_core::Value::Float(f) => Some(*f),
        novo_core::Value::Int(i) => Some(*i as f64),
        novo_core::Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        _ => None,
    };
    project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::Duct)
        .filter_map(|r| {
            let closed = matches!(
                r.properties.get(SLOTS),
                Some(novo_core::Value::Text(t)) if t.trim().eq_ignore_ascii_case("closed")
            );
            let pitch = r
                .properties
                .get(SLOT_PITCH)
                .and_then(number)
                .filter(|p| p.is_finite() && *p > 0.0);
            let o = if closed {
                Openings::Ends
            } else {
                Openings::Pitch {
                    pitch: pitch?,
                    first: pitch? / 2.0,
                }
            };
            Some((r.id.raw(), o))
        })
        .collect()
}

/// The devices on the plate of an enclosure as bodies, and for each DIN
/// rail with devices on it the extent of its row. A device on the door or
/// another surface is not on the plate and is left out.
fn bodies_and_rows(project: &Project, structure: StructureId) -> (Vec<Body>, Vec<RailRow>) {
    let off_plate = surfaces_of(project, structure).off_plate;
    let mut bodies = Vec::new();
    let mut across: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
    let rails: HashMap<u64, &Rail> = project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::DinRail)
        .map(|r| (r.id.raw(), r))
        .collect();
    for p in project
        .all::<CabinetPlacement>()
        .filter(|p| p.structure == structure)
    {
        let Some(device) = project.device(p.device) else {
            continue;
        };
        if off_plate.contains_key(&p.device.raw()) {
            continue;
        }
        let size = novo_layout::model::device_size(project, device);
        let (w, h) = if p.rotated {
            (size.height, size.width)
        } else {
            (size.width, size.height)
        };
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            continue;
        }
        bodies.push(Body {
            id: p.device.raw(),
            x0: p.x,
            y0: p.y,
            x1: p.x + w,
            y1: p.y + h,
        });
        if let Some(rail) = p.rail.and_then(|r| rails.get(&r.raw())) {
            let (lo, hi) = if rail.vertical {
                (p.x, p.x + w)
            } else {
                (p.y, p.y + h)
            };
            let e = across.entry(rail.id.raw()).or_insert((lo, hi));
            e.0 = e.0.min(lo);
            e.1 = e.1.max(hi);
        }
    }
    let rows = across
        .into_iter()
        .filter_map(|(id, across)| {
            let r = rails.get(&id)?;
            Some(RailRow {
                id,
                vertical: r.vertical,
                start: Point::new(r.x, r.y),
                length: r.length,
                across,
            })
        })
        .collect();
    (bodies, rows)
}

/// The DIN rails of an enclosure that carry devices, each with the extent of its row: where the
/// wiring channels of [`network`] run (see [`RailRow::channel_lines`]).
pub fn rail_rows(project: &Project, structure: StructureId) -> Vec<RailRow> {
    bodies_and_rows(project, structure).1
}

/// The routing network of an enclosure: its ducts with their slots, the
/// bodies of the devices on the plate (stubs go round them), and a wiring
/// channel along each DIN rail that carries devices.
pub fn network(project: &Project, structure: StructureId) -> Network {
    let (bodies, rows) = bodies_and_rows(project, structure);
    Network::new(&ducts(project, structure))
        .with_openings(&duct_openings(project, structure))
        .with_bodies(bodies)
        .with_rails(&rows)
}

/// One connection to route: the wire list's from and to pins. `id` is the
/// caller's own number and comes back on the route; `diameter_mm` is the
/// wire's outer diameter when known.
#[derive(Debug, Clone, PartialEq)]
pub struct Connection {
    pub id: u64,
    pub from: PinRef,
    pub to: PinRef,
    pub diameter_mm: Option<f64>,
}

/// Outer diameter of a wire of the given cross-section: the copper circle
/// plus about 0.8 mm of insulation each side (1.5 mm2 comes out at 3 mm).
/// Only steers duct fill. `None` for no size or a size that is not a
/// positive number. The one rule for the wire list, the cut list, the
/// checks and the Cabinet, so they fill a duct the same way.
pub fn wire_diameter_mm(cross_section_mm2: Option<f64>) -> Option<f64> {
    cross_section_mm2
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| 2.0 * (s / std::f64::consts::PI).sqrt() + 1.6)
}

/// The cross-section of a wire: its own, else its cable core's.
pub fn wire_section_mm2(project: &Project, wire: &novo_core::Wire) -> Option<f64> {
    wire.cross_section_mm2.or_else(|| {
        let (cable, core) = project.core_of_wire(wire.id)?;
        project.cable(cable)?.cores.get(core)?.cross_section_mm2
    })
}

/// The connections of a project's wires: every wire with a pin at both ends,
/// the id being the raw wire id, plus the connections behind junctions. The
/// diameter comes from [`wire_diameter_mm`] of the wire's cross-section (its
/// cable core's when the wire has none), `None` when it has no size. The
/// Cabinet, the checks and the wire list route the same connections by using
/// this.
///
/// A junction joins three or more wires; physically they are wires from pin
/// to pin. The pins that meet at a junction (through any chain of junctions)
/// are joined as the shortest spanning tree when their devices are placed (a
/// chain in wire id order when they are not), and each link carries the id of
/// the wire that reaches its far pin, so ids stay unique and map back to model
/// wires. A wire that ends open, or between two junctions only, is not
/// a connection.
pub fn wire_connections(project: &Project) -> Vec<Connection> {
    use novo_core::{Endpoint, JunctionId};
    use std::collections::BTreeMap;

    // Equal cables side by side (property `parallel`) take the room of one wire of the summed area:
    // the diameter grows by the root of their number.
    let diameter = |w: &novo_core::Wire| {
        wire_diameter_mm(wire_section_mm2(project, w))
            .map(|d| d * f64::from(novo_core::parallel_count(&w.properties)).sqrt())
    };
    let mut out: Vec<Connection> = Vec::new();
    let placements: HashMap<DeviceId, &CabinetPlacement> = project
        .all::<CabinetPlacement>()
        .map(|p| (p.device, p))
        .collect();
    // The placed pins that wires tie to a potential feed, by potential: (wire id, pin, diameter).
    type Ends = Vec<(u64, novo_core::PinRef, Option<f64>)>;
    let mut feeds: BTreeMap<novo_core::PotentialId, Ends> = BTreeMap::new();
    // Junctions grouped by the wires between them; each group's pin ends.
    let mut parent: BTreeMap<JunctionId, JunctionId> = BTreeMap::new();
    fn find(parent: &mut BTreeMap<JunctionId, JunctionId>, j: JunctionId) -> JunctionId {
        let p = *parent.entry(j).or_insert(j);
        if p == j {
            return j;
        }
        let root = find(parent, p);
        parent.insert(j, root);
        root
    }
    // The supply of a potential arrives at a terminal strip from outside the cabinet, by the
    // first wire (lowest id) from its feed to a terminal; that wire stays a leg to the cabinet
    // entry and its terminal is where the potential's pins are joined to.
    let mut supply: BTreeMap<novo_core::PotentialId, u64> = BTreeMap::new();
    for w in project.wires() {
        if let (Some(from), Some(to)) = (w.from.as_pin(), w.to.as_pin())
            && let Some(net) = feed_potential(project, from)
            && is_terminal_pin(project, to)
        {
            let id = supply.entry(net).or_insert(w.id.raw());
            *id = (*id).min(w.id.raw());
        }
    }
    let mut anchors: std::collections::BTreeSet<u64> = Default::default();
    // The two pins of each wire to a feed that is joined to its net instead (feed end included).
    // The wires of a pin of a power supply or transformer to a feed: that device drives the net.
    let mut sources: std::collections::BTreeSet<u64> = Default::default();
    let mut leads: BTreeMap<u64, (novo_core::PinRef, novo_core::PinRef)> = BTreeMap::new();
    for w in project.wires() {
        match (w.from, w.to) {
            (Endpoint::Pin { .. }, Endpoint::Pin { .. }) => {
                if let (Some(from), Some(to)) = (w.from.as_pin(), w.to.as_pin()) {
                    // A wire to a potential feed is the schematic's way to say "this pin is on that
                    // net": on the plate the pins of a net are joined to each other (below).
                    let feed = |pin: novo_core::PinRef| feed_potential(project, pin);
                    let placed =
                        |pin: novo_core::PinRef| anchor_of(project, &placements, pin).is_some();
                    match (feed(from), feed(to)) {
                        (Some(net), None)
                            if is_terminal_pin(project, to)
                                && supply.get(&net) == Some(&w.id.raw()) =>
                        {
                            // Stays a leg to the cabinet entry, and is where the net starts.
                            if placed(to) {
                                anchors.insert(w.id.raw());
                                feeds
                                    .entry(net)
                                    .or_default()
                                    .push((w.id.raw(), to, diameter(w)));
                            }
                        }
                        (Some(net), None) if placed(to) => {
                            feeds
                                .entry(net)
                                .or_default()
                                .push((w.id.raw(), to, diameter(w)));
                            leads.insert(w.id.raw(), (from, to));
                            if supplies(project, to) {
                                sources.insert(w.id.raw());
                            }
                            continue;
                        }
                        (None, Some(net)) if placed(from) => {
                            feeds
                                .entry(net)
                                .or_default()
                                .push((w.id.raw(), from, diameter(w)));
                            leads.insert(w.id.raw(), (from, to));
                            if supplies(project, from) {
                                sources.insert(w.id.raw());
                            }
                            continue;
                        }
                        _ => {}
                    }
                    out.push(Connection {
                        id: w.id.raw(),
                        from,
                        to,
                        diameter_mm: diameter(w),
                    });
                }
            }
            (Endpoint::Junction { junction: a }, Endpoint::Junction { junction: b }) => {
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                if ra != rb {
                    parent.insert(ra, rb);
                }
            }
            (Endpoint::Junction { junction }, _) | (_, Endpoint::Junction { junction }) => {
                find(&mut parent, junction);
            }
            _ => {}
        }
    }
    // The pin ends per junction group, with the wire that reaches each.
    let mut groups: BTreeMap<JunctionId, Ends> = BTreeMap::new();
    for w in project.wires() {
        let (pin, junction) = match (w.from, w.to) {
            (Endpoint::Pin { .. }, Endpoint::Junction { junction }) => (w.from.as_pin(), junction),
            (Endpoint::Junction { junction }, Endpoint::Pin { .. }) => (w.to.as_pin(), junction),
            _ => continue,
        };
        if let Some(pin) = pin {
            let root = find(&mut parent, junction);
            groups
                .entry(root)
                .or_default()
                .push((w.id.raw(), pin, diameter(w)));
        }
    }
    let feed_groups = feeds.into_values().map(|pins| (true, pins));
    for (feed_net, mut pins) in groups.into_values().map(|g| (false, g)).chain(feed_groups) {
        // The supply terminal of a net comes first: it is the root, and its own wire is the
        // entry leg, so it is never a link's far end.
        // Of a net supplied from outside a terminal takes the supply, else the pin lowest on the plate (its way to
        // the entry, which sits at the bottom wall, is the shortest and crosses the fewest
        // devices).
        let low = |p: &(u64, novo_core::PinRef, Option<f64>)| {
            if !feed_net {
                return 0;
            }
            anchor_of(project, &placements, p.1).map_or(0, |(_, a)| -((a.pos.y * 10.0) as i64))
        };
        pins.sort_by_key(|p| {
            (
                !(anchors.contains(&p.0) || sources.contains(&p.0)),
                feed_net && !is_terminal_pin(project, p.1),
                low(p),
                p.0,
            )
        });
        // A net that nothing on the plate drives (no supply terminal, no device output) is
        // supplied from outside at its first pin: that pin keeps its wire to the feed, a leg to
        // the cabinet entry (or none when the cabinet has no entry), and the other pins are
        // joined to it.
        if feed_net
            && !anchors.contains(&pins[0].0)
            && !sources.contains(&pins[0].0)
            && let Some((from, to)) = leads.get(&pins[0].0).copied()
        {
            out.push(Connection {
                id: pins[0].0,
                from,
                to,
                diameter_mm: pins[0].2,
            });
        }
        // Where each pin sits on its plate; `None` when its device is not placed.
        let at: Vec<Option<(StructureId, Point)>> = pins
            .iter()
            .map(|p| anchor_of(project, &placements, p.1).map(|(s, a)| (s, a.pos)))
            .collect();
        for (child, parent) in junction_tree(&at) {
            if anchors.contains(&pins[child].0) {
                continue;
            }
            out.push(Connection {
                id: pins[child].0,
                from: pins[parent].1,
                to: pins[child].1,
                diameter_mm: pins[child].2,
            });
        }
    }
    out.sort_by_key(|c| c.id);
    out
}

/// Whether a pin is on a power supply or a transformer (tag letter G or T): a device that makes
/// the potential it is wired to, not only takes it.
fn supplies(project: &Project, pin: novo_core::PinRef) -> bool {
    device_of_pin(project, pin)
        .and_then(|d| project.device(d))
        .is_some_and(|d| matches!(d.tag.letter_code().to_ascii_uppercase().as_str(), "G" | "T"))
}

fn is_terminal_pin(project: &Project, pin: novo_core::PinRef) -> bool {
    project
        .symbol(pin.symbol)
        .is_some_and(|s| matches!(s.role, SymbolRole::Terminal { .. }))
}

/// The potential a feed symbol's pin stands for; `None` for any other pin.
fn feed_potential(project: &Project, pin: novo_core::PinRef) -> Option<novo_core::PotentialId> {
    match &project.symbol(pin.symbol)?.role {
        novo_core::SymbolRole::PotentialFeed { potential } => Some(*potential),
        _ => None,
    }
}

/// The links that join the pins of one junction: `(child, parent)` indices into
/// `at`, the pins in wire id order. Pins on one plate are joined as the shortest
/// spanning tree by straight-line (Manhattan) distance, so a junction does not
/// send a wire across the plate when a neighbour is close. A pin whose device
/// is not placed, or sits on another plate, is as far from everything as any
/// pair can be, so the tree then follows wire id order for those and the result
/// is stable. The first pin is the root, and each other pin's link carries its
/// own wire id, so ids stay unique.
fn junction_tree(at: &[Option<(StructureId, Point)>]) -> Vec<(usize, usize)> {
    const FAR: f64 = 1e12;
    let dist = |a: usize, b: usize| match (at[a], at[b]) {
        (Some((sa, pa)), Some((sb, pb))) if sa == sb => (pa.x - pb.x).abs() + (pa.y - pb.y).abs(),
        _ => FAR,
    };
    let n = at.len();
    let mut joined = vec![false; n];
    let mut links = Vec::new();
    if n == 0 {
        return links;
    }
    joined[0] = true;
    // For every pin outside the tree, its cheapest link into it (distance, then the later pin).
    let mut near: Vec<(f64, usize)> = (0..n).map(|c| (dist(c, 0), 0)).collect();
    while links.len() + 1 < n {
        // Cheapest link from the tree to a pin outside it; ties go to the lowest
        // pin outside and, for it, the nearest earlier pin (the chain in id order).
        let mut best: Option<(f64, usize)> = None;
        for c in (0..n).filter(|&c| !joined[c]) {
            if best.is_none_or(|(bd, _)| near[c].0 < bd) {
                best = Some((near[c].0, c));
            }
        }
        let Some((_, c)) = best else { break };
        joined[c] = true;
        links.push((c, near[c].1));
        for o in (0..n).filter(|&o| !joined[o]) {
            let d = dist(o, c);
            // Among equal distances the pin with the higher index wins.
            if d < near[o].0 || (d == near[o].0 && c > near[o].1) {
                near[o] = (d, c);
            }
        }
    }
    links
}

/// Property on a wire: the ducts (ids, comma separated) it should stay out of
/// when another way exists. The router treats them as expensive, never as
/// forbidden, so a plate with one duct still routes the wire through it.
pub const AVOID_DUCTS: &str = "route.avoid_ducts";

/// The duct ids a wire's `route.avoid_ducts` names.
pub fn avoided_ducts(properties: &novo_core::Properties) -> Vec<u64> {
    match properties.get(AVOID_DUCTS) {
        Some(novo_core::Value::Text(t)) => {
            t.split(',').filter_map(|n| n.trim().parse().ok()).collect()
        }
        _ => Vec::new(),
    }
}

/// Property on a duct: the kinds of wire it is meant to carry, comma
/// separated (`power`, `earth`, `supply`, `signal`; see [`RouteClass`]).
/// Empty or missing means any wire: categories are optional and off until a
/// duct states one.
pub const DUCT_CARRIES: &str = "duct.carries";

/// The kind of a wire for duct categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteClass {
    /// Protective earth.
    Earth,
    /// Mains and motor wiring, and anything above 60 V.
    Power,
    /// Extra-low-voltage DC supply.
    Supply,
    /// Control and signal wires.
    Signal,
}

impl RouteClass {
    /// Every class, in the order the duct editor lists them.
    pub const ALL: [RouteClass; 4] = [
        RouteClass::Power,
        RouteClass::Supply,
        RouteClass::Signal,
        RouteClass::Earth,
    ];

    /// The word typed and stored for the class.
    pub fn word(self) -> &'static str {
        match self {
            RouteClass::Earth => "earth",
            RouteClass::Power => "power",
            RouteClass::Supply => "supply",
            RouteClass::Signal => "signal",
        }
    }

    /// The class a typed word names (case and spaces ignored).
    pub fn parse(word: &str) -> Option<RouteClass> {
        let w = word.trim().to_ascii_lowercase();
        RouteClass::ALL.into_iter().find(|c| c.word() == w)
    }
}

/// The kinds a duct is meant to carry, from its [`DUCT_CARRIES`] property.
/// Empty for a duct that states none (any wire). Words that are not a kind
/// are ignored.
pub fn duct_carries(properties: &novo_core::Properties) -> Vec<RouteClass> {
    match properties.get(DUCT_CARRIES) {
        Some(novo_core::Value::Text(t)) => {
            let mut v: Vec<RouteClass> = t.split(',').filter_map(RouteClass::parse).collect();
            v.sort();
            v.dedup();
            v
        }
        _ => Vec::new(),
    }
}

/// The class of a wire from its net's potential (kind and voltage), falling
/// back on its size: 2.5 mm² and up counts as power, as in the bench
/// sequence.
pub fn wire_route_class(project: &Project, wire: &novo_core::Wire) -> RouteClass {
    use novo_core::PotentialKind as K;
    let net = project.netlist();
    let potential = net
        .potential_of(wire.from)
        .or_else(|| net.potential_of(wire.to))
        .and_then(|p| project.potential(p));
    let high = |v: Option<f64>| v.is_some_and(|v| v > 60.0);
    match potential.map(|p| (p.kind, p.voltage)) {
        Some((K::ProtectiveEarth | K::Pen, _)) => RouteClass::Earth,
        Some((K::Line | K::Neutral, _)) => RouteClass::Power,
        Some((K::DcPositive | K::DcNegative, v)) if !high(v) => RouteClass::Supply,
        Some((K::DcPositive | K::DcNegative, _)) => RouteClass::Power,
        Some((K::Signal, v)) if high(v) => RouteClass::Power,
        _ if wire_section_mm2(project, wire).is_some_and(|s| s >= 2.5) => RouteClass::Power,
        _ => RouteClass::Signal,
    }
}

/// The ducts a wire is steered away from by duct categories: those that
/// state what they carry and do not carry its kind. Ducts without a stated
/// category never appear, so a project that sets none is routed as before.
/// A preference only: the router treats these like [`AVOID_DUCTS`].
pub fn category_avoided(class: RouteClass, carries: &BTreeMap<u64, Vec<RouteClass>>) -> Vec<u64> {
    carries
        .iter()
        .filter(|(_, c)| !c.is_empty() && !c.contains(&class))
        .map(|(id, _)| *id)
        .collect()
}

/// Property on a wire: other wires it must keep clear of, `id:mm` pairs comma
/// separated. A hard clearance between the ducts the two wires use (edge to
/// edge); when no way satisfies it the wire is routed without it and the plan
/// says so ([`novo_routing::Problem::ClearanceUnmet`]).
pub const KEEP_CLEAR: &str = "route.keep_clear";

/// The `(other wire id, mm)` pairs a wire's `route.keep_clear` names.
pub fn keep_clear(properties: &novo_core::Properties) -> Vec<(u64, f64)> {
    match properties.get(KEEP_CLEAR) {
        Some(novo_core::Value::Text(t)) => t
            .split(',')
            .filter_map(|e| {
                let (id, mm) = e.split_once(':')?;
                let mm: f64 = mm.trim().parse().ok()?;
                (mm.is_finite() && mm > 0.0).then_some((id.trim().parse().ok()?, mm))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Routes every wire of the project with the project's wire rules
/// ([`WireRules`]): the one call a screen needs. Routes and unrouted ids are
/// wire ids.
pub fn route_project(project: &Project) -> Routed {
    route_connections(
        project,
        &wire_connections(project),
        &WireRules::of(project).routing,
    )
}

/// Whether a pin is outside the enclosure whose plate has the other end: a
/// potential feed (the supply arrives from outside the drawing), or a device
/// whose location differs from the enclosure's.
fn is_outside(project: &Project, plate: StructureId, pin: PinRef) -> bool {
    let Some(symbol) = project.symbol(pin.symbol) else {
        return false;
    };
    if matches!(symbol.role, SymbolRole::PotentialFeed { .. }) {
        return true;
    }
    let (Some(device), Some(structure)) = (
        device_of_pin(project, pin).and_then(|d| project.device(d)),
        project.get::<novo_core::Structure>(plate),
    ) else {
        return false;
    };
    // A tag without a location says nothing about where the device is: it is
    // not "outside".
    !device.tag.location.is_empty()
        && !structure.tag.location.is_empty()
        && device.tag.location != structure.tag.location
}

/// The device a pin physically sits on: the device of a device symbol, or
/// the strip of a terminal symbol.
pub fn device_of_pin(project: &Project, pin: PinRef) -> Option<DeviceId> {
    let symbol = project.symbol(pin.symbol)?;
    match &symbol.role {
        SymbolRole::Device { device, .. } => Some(*device),
        SymbolRole::Terminal { .. } => {
            let terminal = project.terminal(symbol.terminal_of_pin(pin.pin)?)?;
            Some(terminal.strip)
        }
        _ => None,
    }
}

fn facing(direction: Option<Direction>) -> Facing {
    match direction {
        Some(Direction::Up) => Facing::Up,
        Some(Direction::Down) => Facing::Down,
        Some(Direction::Left) => Facing::Left,
        Some(Direction::Right) => Facing::Right,
        None => Facing::Any,
    }
}

/// How far a device stands off the plate: the depth of its first part that
/// has one, which is where the terminals' screws and wires are. `None` when
/// no part says.
fn device_height(project: &Project, device: &novo_core::Device) -> Option<f64> {
    device.parts.iter().find_map(|part| {
        let part = project.get::<novo_core::Part>(*part)?;
        let depth = match part.properties.get("depth_mm")? {
            novo_core::Value::Float(v) => *v,
            novo_core::Value::Int(v) => *v as f64,
            _ => return None,
        };
        (depth.is_finite() && depth > 0.0).then_some(depth)
    })
}

/// Where the part says terminal `marking` sits, in the schema frame
/// (back-left-bottom corner, millimetres), from the first part of the device
/// that has measured or estimated positions.
fn terminal_in_part(
    project: &Project,
    device: &novo_core::Device,
    marking: &str,
) -> Option<[f64; 3]> {
    device.parts.iter().find_map(|part| {
        let part = project.get::<novo_core::Part>(*part)?;
        novo_parts::terminal_position(&part.properties, marking)
    })
}

/// The edge of its device a pin leaves through: the library direction, else
/// read from where the pin sits among the other pins of its symbol (a pin on
/// the upper half of a symbol that is taller than wide leaves through the top,
/// and so on). `Any` for a symbol with one pin or pins in a point.
fn pin_side(symbol: &novo_core::SymbolInstance, ix: usize) -> Facing {
    let Some(pin) = symbol.pins.get(ix) else {
        return Facing::Any;
    };
    if pin.direction.is_some() {
        return facing(pin.direction);
    }
    if symbol.pins.len() < 2 {
        return Facing::Any;
    }
    let span = |f: fn(&novo_core::Pin) -> f64| {
        symbol
            .pins
            .iter()
            .map(f)
            .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let ((x0, x1), (y0, y1)) = (span(|p| p.offset.x), span(|p| p.offset.y));
    let (w, h) = (x1 - x0, y1 - y0);
    let (at, mid, low, high) = if h >= w {
        (pin.offset.y, (y0 + y1) / 2.0, Facing::Up, Facing::Down)
    } else {
        (pin.offset.x, (x0 + x1) / 2.0, Facing::Left, Facing::Right)
    };
    if w.max(h) < 1e-6 || (at - mid).abs() < 1e-6 {
        Facing::Any
    } else if at < mid {
        low
    } else {
        high
    }
}

/// Order of markings along an edge: letters first (`A1`, `A2`), then numbers
/// as numbers (`1`, `3`, `5`, `13`).
fn marking_order(a: &str, b: &str) -> std::cmp::Ordering {
    let numeric = |m: &str| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit());
    numeric(a)
        .cmp(&numeric(b))
        .then_with(|| novo_core::natural_cmp(a, b))
}

/// Where a pin without a position from its part is estimated to be: the
/// edge it leaves through and its slot among the pins of that edge, from
/// the markings in their order (`index` of `count`). `None` for pins that
/// are not on a device symbol.
fn edge_slot(project: &Project, device: DeviceId, pin: PinRef) -> Option<(Facing, usize, usize)> {
    let symbol = project.symbol(pin.symbol)?;
    let side = pin_side(symbol, usize::from(pin.pin));
    if side == Facing::Any {
        return Some((side, 0, 1));
    }
    let mine = &symbol.pins.get(usize::from(pin.pin))?.name;
    let mut names: Vec<&str> = Vec::new();
    for s in project.symbols_of_device(device) {
        for (ix, p) in s.pins.iter().enumerate() {
            if pin_side(s, ix) == side && !names.contains(&p.name.as_str()) {
                names.push(&p.name);
            }
        }
    }
    names.sort_by(|a, b| marking_order(a, b));
    let index = names.iter().position(|n| *n == mine.as_str())?;
    Some((side, index, names.len().max(1)))
}

/// A terminal of a strip: its slot along the strip's long side.
fn strip_slot(project: &Project, strip: DeviceId, pin: PinRef) -> Option<(usize, usize)> {
    let terminal = project.symbol(pin.symbol)?.terminal_of_pin(pin.pin)?;
    let all = project.terminals_of_strip(strip);
    let index = all.iter().position(|t| t.id == terminal)?;
    Some((index, all.len().max(1)))
}

/// Turns an edge a quarter turn clockwise, seen from the door.
fn turned(side: Facing) -> Facing {
    match side {
        Facing::Up => Facing::Right,
        Facing::Right => Facing::Down,
        Facing::Down => Facing::Left,
        Facing::Left => Facing::Up,
        Facing::Any => Facing::Any,
    }
}

/// Whether the part of a placed pin's device gives no position for it, so
/// the anchor is an estimate (see [`anchor_of`]).
fn is_estimated(project: &Project, pin: PinRef) -> bool {
    let Some(device) = device_of_pin(project, pin).and_then(|d| project.device(d)) else {
        return false;
    };
    let Some(marking) = project
        .symbol(pin.symbol)
        .and_then(|s| s.pins.get(usize::from(pin.pin)))
        .map(|p| p.name.as_str())
    else {
        return false;
    };
    terminal_in_part(project, device, marking).is_none()
}

/// Where a pin is on the mounting plate, or `None` when its device is not
/// placed on one. When the device's part has the position of the terminal
/// (the Parts window's "Detect connection points", or the maker's data) the
/// anchor is the terminal itself: x and y on the plate, turned with the
/// device, and the height off the plate from the part.
///
/// Without it the position is an estimate (see [`Routed::estimated`]): the pin
/// is put on the edge of the footprint it leaves through (the library's
/// direction, else read from where it sits in its symbol) at its slot among
/// the pins of that edge in marking order, so the wires of one device do not
/// all start from one point. A terminal strip spreads its terminals along
/// its long side in strip order. A pin with no side is the middle of the
/// footprint. Good to within the device size, which a cut length needs.
fn anchor_of(
    project: &Project,
    placements: &HashMap<DeviceId, &CabinetPlacement>,
    pin: PinRef,
) -> Option<(StructureId, Anchor)> {
    let device = project.device(device_of_pin(project, pin)?)?;
    let placed = placements.get(&device.id)?;
    let size = novo_layout::model::device_size(project, device);
    let (w, h) = if placed.rotated {
        (size.height, size.width)
    } else {
        (size.width, size.height)
    };
    let strip = matches!(
        project.symbol(pin.symbol)?.role,
        SymbolRole::Terminal { .. }
    );
    let slot = if strip {
        None
    } else {
        edge_slot(project, device.id, pin)
    };
    let library_side = if strip {
        facing(
            project
                .symbol(pin.symbol)?
                .pins
                .get(usize::from(pin.pin))?
                .direction,
        )
    } else {
        slot.map_or(Facing::Any, |(side, ..)| side)
    };
    // The library's own direction (before the symbol is turned on the
    // page): a contactor drawn sideways is still mounted upright. A turned
    // device (R) turns its edges with it.
    let facing = if placed.rotated {
        turned(library_side)
    } else {
        library_side
    };
    let z_mm = device_height(project, device);
    let (cx, cy) = (placed.x + w / 2.0, placed.y + h / 2.0);
    let marking = &project
        .symbol(pin.symbol)?
        .pins
        .get(usize::from(pin.pin))?
        .name;
    if let Some([px, py, pz]) = terminal_in_part(project, device, marking) {
        // The schema frame has y up from the bottom; the plate has y down.
        // Turned (R) the part goes clockwise seen from the door.
        let pos = if placed.rotated {
            Point::new(cx + py - size.height / 2.0, cy + px - size.width / 2.0)
        } else {
            Point::new(placed.x + px, placed.y + size.height - py)
        };
        let facing = if placed.rotated { Facing::Any } else { facing };
        return Some((
            placed.structure,
            Anchor {
                pos,
                facing: edge_facing(facing, pos, placed.x, placed.y, w, h),
                z_mm: Some(pz),
            },
        ));
    }
    // The fraction along an edge of the pin's slot: even steps with half a
    // step to each end.
    let along = |(index, count): (usize, usize)| (index as f64 + 0.5) / count as f64;
    let pos = if strip {
        let (index, count) = strip_slot(project, device.id, pin).unwrap_or((0, 1));
        let t = along((index, count));
        if w >= h {
            Point::new(placed.x + w * t, cy)
        } else {
            Point::new(cx, placed.y + h * t)
        }
    } else {
        let t = slot.map_or(0.5, |(_, i, n)| along((i, n)));
        match facing {
            Facing::Up => Point::new(placed.x + w * t, placed.y),
            Facing::Down => Point::new(placed.x + w * t, placed.y + h),
            Facing::Left => Point::new(placed.x, placed.y + h * t),
            Facing::Right => Point::new(placed.x + w, placed.y + h * t),
            Facing::Any => Point::new(cx, cy),
        }
    };
    Some((placed.structure, Anchor { pos, facing, z_mm }))
}

/// A terminal with no stated side that sits on the edge of its device leaves across that edge,
/// not along it: a wire must not run parallel to the body straight from its terminal. On a
/// corner the top or bottom edge wins (wires go to ducts above and below the rows). A terminal
/// inside the body, or with a side already, keeps what it has.
fn edge_facing(facing: Facing, pos: Point, x: f64, y: f64, w: f64, h: f64) -> Facing {
    const TOUCH_MM: f64 = 0.6;
    if facing != Facing::Any {
        return facing;
    }
    let inside_x = pos.x >= x - TOUCH_MM && pos.x <= x + w + TOUCH_MM;
    let inside_y = pos.y >= y - TOUCH_MM && pos.y <= y + h + TOUCH_MM;
    if inside_x && (pos.y - y).abs() <= TOUCH_MM {
        Facing::Up
    } else if inside_x && (pos.y - (y + h)).abs() <= TOUCH_MM {
        Facing::Down
    } else if inside_y && (pos.x - x).abs() <= TOUCH_MM {
        Facing::Left
    } else if inside_y && (pos.x - (x + w)).abs() <= TOUCH_MM {
        Facing::Right
    } else {
        Facing::Any
    }
}

/// The routes of a set of connections.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Routed {
    /// The route per connection id.
    pub routes: BTreeMap<u64, Route>,
    /// The plan per enclosure, with its duct fill and problems. Problem job
    /// ids are connection ids.
    pub plans: Vec<(StructureId, Plan)>,
    /// Connections that could not be routed: a device is not placed on a
    /// plate, the two ends are on different plates, or the id is used by
    /// more than one connection (ids must be unique; every use is listed).
    /// A connection from a device on the door (or another surface) to the
    /// plate with no opening between them is listed here too.
    pub unrouted: Vec<u64>,
    /// Routed connections with an end whose device depth is unknown: their
    /// length is flat (as if the terminals sat on the plate) and too short
    /// by the rise to the duct. The parts need a `depth_mm`.
    pub unknown_height: Vec<u64>,
    /// Routed connections with an end whose terminal position is an
    /// estimate: its part gives no position for the terminal, so the end is
    /// put on the device's edge by the pin's side and marking order (see
    /// `anchor_of`). Good to within the device size; the cut list should
    /// say so, and "Detect connection points" in the Parts window or the
    /// maker's data makes it exact.
    pub estimated: Vec<u64>,
    /// Connections with an end on a surface other than the plate (the door,
    /// a side wall), by connection id: how they get there.
    pub surface_legs: BTreeMap<u64, SurfaceLeg>,
    /// Connections routed from a placed device to the plate's cabinet entry
    /// point (value: the plate) because their other end is outside the
    /// enclosure (a supply feed, a device in another location). Their route
    /// ends at the entry: the part outside is not in the length. The route
    /// carries the service loop at the placed terminal and one at the entry.
    pub entry_legs: BTreeMap<u64, StructureId>,
    /// For the entry legs that end at a named entry (`entry.<name>`, see
    /// `docs/design/cable-entries.md`): the entry's name, by connection id. A leg missing here
    /// ends at the plate's single entry point.
    pub entry_names: BTreeMap<u64, String>,
    /// The cable-to-entry decisions per plate that has named entries, with their problems.
    pub entry_assignments: BTreeMap<StructureId, novo_layout::entries::Assignment>,
    /// Connections whose two ends sit on the plates of two different
    /// enclosures that both have an entry point (value: the two plates, the
    /// `from` end's first). Each end is routed to its own plate's entry
    /// point and the legs are in `cross_routes`. These connections are also
    /// in `unrouted`: the run between the two entries is not known, so no
    /// whole length is claimed.
    pub cross_legs: BTreeMap<u64, [StructureId; 2]>,
    /// The leg of a cross-cabinet connection inside one plate, by
    /// connection id and plate. Ends at that plate's entry point.
    pub cross_routes: BTreeMap<(u64, StructureId), Route>,
    /// Connections between two sections of one line-up (`crate::lineup`): each end is routed to
    /// the side-wall passage of its own plate (the legs are in `cross_routes`, the ends in
    /// `cross_legs`) and the transit between the plates is known, so these connections have a whole
    /// length ([`Routed::whole_length`]) and are not in `unrouted`.
    pub transits: BTreeMap<u64, crate::lineup::Transit>,
    /// Enclosures with a chosen `EnclosureSpec` that lacks a number the
    /// wiring needs (plate to door distance), with the field's name. Their
    /// door wires are cut without that distance; the checks say so, one line
    /// per enclosure. Enclosures without a spec are not listed (old projects
    /// behave as before).
    pub spec_gaps: Vec<(StructureId, &'static str)>,
    /// Routed connections whose path uses a duct or the cabinet entry from
    /// an enclosure's spec while a number of that spec is a catalogue or
    /// default value: the length is an estimate, not a measurement.
    pub spec_estimate: std::collections::BTreeSet<u64>,
}

impl Routed {
    /// The whole length of a connection between two sections of a line-up: both plate legs and the
    /// transit through the side walls, mm. `None` for any other connection or when a leg is
    /// missing.
    pub fn whole_length(&self, id: u64) -> Option<f64> {
        let t = self.transits.get(&id)?;
        let legs: Vec<f64> = t
            .ends
            .iter()
            .filter_map(|s| self.cross_routes.get(&(id, *s)))
            .map(|r| r.length_mm)
            .collect();
        (legs.len() == 2).then(|| legs.iter().sum::<f64>() + t.length_mm)
    }
}

/// The part of a wire that runs on a surface other than the mounting plate.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceLeg {
    /// The surface the device sits on.
    pub surface: String,
    /// The wiring opening the wire passes through; `None` when both ends
    /// are on that surface.
    pub opening: Option<String>,
    /// Wire length on the surface (from the opening to the terminal, or
    /// between the two terminals), including the service loop at the
    /// terminal, and the plate-to-door distance (`depth_mm`) when the
    /// enclosure has a spec with the numbers for it. This is a model: the
    /// hinge loop is not in it, and without a spec (or with `spec_gap` set)
    /// neither is the plate-to-door distance.
    pub length_mm: f64,
    /// Part of `length_mm` that crosses from the plate to the door:
    /// interior depth minus the plate setback, from the enclosure's
    /// `EnclosureSpec` (0 without a spec or with a gap in it).
    pub depth_mm: f64,
    /// The field of the enclosure's spec that is missing for the
    /// plate-to-door distance; the length is then without it.
    pub spec_gap: Option<&'static str>,
    /// The spec's numbers behind `depth_mm` include a catalogue or default
    /// value (`EnclosureSpec::notice`): the length is an estimate.
    pub estimate: bool,
}

/// Plate-to-door distance of a chosen enclosure: `Ok(None)` when the
/// structure has no spec, `Err` names the missing field.
fn door_gap(project: &Project, structure: StructureId) -> Result<Option<f64>, &'static str> {
    let Some(s) = project.get::<novo_core::Structure>(structure) else {
        return Ok(None);
    };
    let spec = novo_layout::spec::EnclosureSpec::read(&s.properties);
    if spec.is_empty() {
        return Ok(None);
    }
    let interior = spec.interior().map_err(|m| m.0)?;
    let setback = spec.plate_setback.ok_or("plate setback")?;
    Ok(Some((interior.depth - setback.value).max(0.0)))
}

/// The surface of a device's placement and what the structure offers
/// between surfaces, read once per enclosure.
struct Surfaces {
    off_plate: HashMap<u64, String>,
    openings: Vec<novo_layout::openings::Opening>,
}

fn surfaces_of(project: &Project, structure: StructureId) -> Surfaces {
    match novo_layout::model::load(project, structure) {
        Some(layout) => Surfaces {
            off_plate: layout.off_plate.into_iter().collect(),
            openings: layout.openings,
        },
        None => Surfaces {
            off_plate: HashMap::new(),
            openings: Vec::new(),
        },
    }
}

/// Routes connections through the ducts of the enclosures their devices are
/// placed in, one `plan` per enclosure.
///
/// A device on the door or another surface is not on the plate, so its
/// coordinates are not plate coordinates. A wire between two devices on the
/// same such surface is a straight run (`Kind::FreeAir`, no duct there). A
/// wire between the plate and such a surface leaves the plate through the
/// wiring opening that adds the least wire
/// ([`novo_layout::openings::best_passage`], an approximate choice: it ranks
/// by straight-line distance, while the plate leg runs through the ducts): the plate leg is routed through
/// the ducts to the opening and the rest is added to its length (see
/// [`SurfaceLeg`]).
pub fn route_connections(project: &Project, connections: &[Connection], rules: &Rules) -> Routed {
    let mut cx = Cx {
        project,
        rules,
        placements: project
            .all::<CabinetPlacement>()
            .map(|p| (p.device, p))
            .collect(),
        entries: HashMap::new(),
    };
    cx.entries = entry_plans(&cx, connections);
    let mut st = Pending {
        jobs: BTreeMap::new(),
        surfaces: HashMap::new(),
        out: Routed::default(),
        extra: Vec::new(),
        extra_cross: Vec::new(),
    };
    // A repeated id could not be told apart in the result: none of them is routed.
    let mut count: HashMap<u64, usize> = HashMap::new();
    for c in connections {
        *count.entry(c.id).or_default() += 1;
    }

    for c in connections {
        if count[&c.id] > 1 {
            st.out.unrouted.push(c.id);
            continue;
        }
        route_connection(&cx, &mut st, c);
    }
    let (avoid, keep) = route_constraints(project);
    let Pending {
        jobs,
        mut out,
        extra,
        extra_cross,
        ..
    } = st;
    plan_structures(project, rules, jobs, (&avoid, &keep), &mut out);
    for (plate, plan) in cx.entries {
        out.entry_assignments.insert(plate, plan.assignment);
    }
    settle(&mut out, extra);
    for (id, plate, mm) in extra_cross {
        match out.cross_routes.get_mut(&(id, plate)) {
            Some(r) => r.length_mm += mm,
            None => {
                out.surface_legs.remove(&id);
                if !out.unrouted.contains(&id) {
                    out.unrouted.push(id);
                }
            }
        }
    }
    out
}

/// A connection end on a plate: the structure and where it sits.
type End = Option<(StructureId, Anchor)>;
/// Per wire: the ducts to stay out of, and the clearances to keep.
type Avoid = BTreeMap<u64, Vec<u64>>;
type Keep = BTreeMap<u64, Vec<Clearance>>;

/// What the routing of every connection reads.
struct Cx<'a> {
    project: &'a Project,
    rules: &'a Rules,
    placements: HashMap<DeviceId, &'a CabinetPlacement>,
    /// Per plate with named entries: where each wire's cable leaves (connection id to the
    /// entry name and its point). Plates without named entries use their single entry point.
    entries: HashMap<StructureId, EntryPlan>,
}

/// The named entries of one plate and the entry each outgoing wire uses.
#[derive(Default)]
struct EntryPlan {
    wire: HashMap<u64, (String, Point)>,
    assignment: novo_layout::entries::Assignment,
}

/// What the connections have asked for so far.
struct Pending {
    jobs: BTreeMap<StructureId, Vec<Job>>,
    surfaces: HashMap<StructureId, Surfaces>,
    out: Routed,
    /// Extra length added to a route after the plan: (connection id, mm).
    extra: Vec<(u64, f64)>,
    /// The same for a leg of a wire between two sections: (connection id, plate, mm).
    extra_cross: Vec<(u64, StructureId, f64)>,
}

/// One connection: a job for the plan, a straight run, a leg through an opening, or unrouted.
fn route_connection(cx: &Cx<'_>, st: &mut Pending, c: &Connection) {
    let (project, placements) = (cx.project, &cx.placements);
    let (a, b) = (
        anchor_of(project, placements, c.from),
        anchor_of(project, placements, c.to),
    );
    if entry_leg(cx, st, c, (&a, &b)) {
        return;
    }
    let out = &mut st.out;
    let est = |anchor: &Option<(StructureId, Anchor)>, pin: PinRef| {
        anchor.is_some() && is_estimated(project, pin)
    };
    if est(&a, c.from) || est(&b, c.to) {
        out.estimated.push(c.id);
    }
    let ends = a.zip(b);
    let Some(((s1, from), (s2, to))) = ends else {
        out.unrouted.push(c.id);
        return;
    };
    if s1 != s2 {
        cross_structure(cx, st, c, ((s1, from), (s2, to)));
        return;
    }
    same_structure(cx, st, c, (s1, from, to));
}

/// For each plate with named entries, the entry each outgoing wire uses: the cable of the wire
/// is assigned an entry (the designer's own, else a proposal), and every wire of the cable
/// ends there. Wires without a cable keep the plate's single entry point.
fn entry_plans(cx: &Cx<'_>, connections: &[Connection]) -> HashMap<StructureId, EntryPlan> {
    let project = cx.project;
    let mut out: HashMap<StructureId, EntryPlan> = HashMap::new();
    // Per plate: the cable of each outgoing connection and where it starts.
    let mut wires: Option<HashMap<u64, novo_core::WireId>> = None;
    let mut cables: HashMap<StructureId, Vec<(novo_core::CableId, Point, Vec<u64>)>> =
        HashMap::new();
    for c in connections {
        let (a, b) = (
            anchor_of(project, &cx.placements, c.from),
            anchor_of(project, &cx.placements, c.to),
        );
        let (plate, inside, far) = match (a, b) {
            (Some((plate, inside)), None) => (plate, inside, c.to),
            (None, Some((plate, inside))) => (plate, inside, c.from),
            _ => continue,
        };
        if !is_outside(project, plate, far) || !has_named_entries(project, plate) {
            continue;
        }
        let ids =
            wires.get_or_insert_with(|| project.wires().map(|w| (w.id.raw(), w.id)).collect());
        let Some(cable) = ids.get(&c.id).and_then(|w| project.cable_of_wire(*w)) else {
            continue;
        };
        let list = cables.entry(plate).or_default();
        match list.iter_mut().find(|(k, _, _)| *k == cable) {
            Some((_, _, conns)) => conns.push(c.id),
            None => list.push((cable, inside.pos, vec![c.id])),
        }
    }
    for (plate, list) in cables {
        let (entries, _) = crate::entry::entries(project, plate);
        let given: Vec<_> = list.iter().map(|(c, near, _)| (*c, *near)).collect();
        let assignment = crate::entry::assignment(project, plate, &given);
        let mut plan = EntryPlan::default();
        for (cable, _, conns) in &list {
            let Some(tag) = project
                .get::<novo_core::Cable>(*cable)
                .map(|c| c.tag.to_string())
            else {
                continue;
            };
            let Some(entry) = assignment
                .entry_of(&tag)
                .and_then(|a| entries.iter().find(|e| e.name == a.entry))
            else {
                continue;
            };
            for id in conns {
                plan.wire
                    .insert(*id, (entry.name.clone(), Point::new(entry.x, entry.y)));
            }
        }
        plan.assignment = assignment;
        out.insert(plate, plan);
    }
    out
}

fn has_named_entries(project: &Project, plate: StructureId) -> bool {
    !crate::entry::entries(project, plate).0.is_empty()
}

/// One end on a plate with an entry point, the other outside the enclosure:
/// route to the entry point. True when the connection is handled.
fn entry_leg(cx: &Cx<'_>, st: &mut Pending, c: &Connection, (a, b): (&End, &End)) -> bool {
    let project = cx.project;
    let Pending { jobs, out, .. } = st;
    // One end on a plate with an entry point, the other outside the
    // enclosure: route to the entry point.
    let entry_leg = match (a, b) {
        (Some((plate, inside)), None) => Some((*plate, *inside, c.to, true)),
        (None, Some((plate, inside))) => Some((*plate, *inside, c.from, false)),
        _ => None,
    };
    if let Some((plate, inside, far, inside_is_from)) = entry_leg
        && is_outside(project, plate, far)
        && let Some((name, point)) = cx
            .entries
            .get(&plate)
            .and_then(|plan| plan.wire.get(&c.id))
            .map(|(n, p)| (Some(n.clone()), *p))
            .or_else(|| crate::entry::entry_point(project, plate).map(|p| (None, p)))
            // A wire without a cable on a plate with named entries still has to get in: it
            // takes the entry nearest to its terminal.
            .or_else(|| {
                // (A wire of a cable that fits no entry stays unrouted: that is said, not guessed.)
                if project
                    .cable_of_wire(novo_core::WireId::from(c.id))
                    .is_some()
                    || !is_terminal_pin(project, if inside_is_from { c.from } else { c.to })
                {
                    return None;
                }
                crate::entry::entries(project, plate)
                    .0
                    .iter()
                    .min_by(|a, b| {
                        let d = |e: &novo_layout::entries::Entry| {
                            (e.x - inside.pos.x).abs() + (e.y - inside.pos.y).abs()
                        };
                        d(a).total_cmp(&d(b))
                    })
                    .map(|e| (Some(e.name.clone()), Point::new(e.x, e.y)))
            })
    {
        if let Some(name) = name {
            out.entry_names.insert(c.id, name);
        }
        if inside.z_mm.is_none() {
            out.unknown_height.push(c.id);
        }
        let at_entry = Anchor {
            pos: point,
            facing: Facing::Any,
            z_mm: Some(0.0),
        };
        let (job_from, job_to) = if inside_is_from {
            (inside, at_entry)
        } else {
            (at_entry, inside)
        };
        jobs.entry(plate).or_default().push(Job {
            id: c.id,
            from: job_from,
            to: job_to,
            diameter_mm: c.diameter_mm,
        });
        out.entry_legs.insert(c.id, plate);
        return true;
    }
    false
}

/// The two ends are on plates of different enclosures: each leg goes to its entry point.
fn cross_structure(
    cx: &Cx<'_>,
    st: &mut Pending,
    c: &Connection,
    ((s1, from), (s2, to)): ((StructureId, Anchor), (StructureId, Anchor)),
) {
    let project = cx.project;
    let rules = cx.rules;
    let Pending {
        jobs,
        surfaces,
        out,
        extra_cross,
        ..
    } = st;
    // Sections of one line-up: through the side walls, a whole length.
    let transit = crate::lineup::transit(project, s1, s2);
    let lined = transit.is_some();
    if !lined {
        out.unrouted.push(c.id);
    }
    let (e1, e2) = match &transit {
        Some(_) => {
            let up = crate::lineup::leaves_toward_higher(project, s1, s2).unwrap_or(true);
            (
                crate::lineup::link_point(project, s1, up),
                crate::lineup::link_point(project, s2, !up),
            )
        }
        None => (
            crate::entry::entry_point(project, s1),
            crate::entry::entry_point(project, s2),
        ),
    };
    let mut surface_of = |plate: StructureId, pin: PinRef| -> Option<String> {
        surfaces
            .entry(plate)
            .or_insert_with(|| surfaces_of(project, plate))
            .off_plate
            .get(&device_of_pin(project, pin).map_or(0, |d| d.raw()))
            .cloned()
    };
    let (sf, st2) = (surface_of(s1, c.from), surface_of(s2, c.to));
    // A device on a door (or another surface) at one end of a wire between two sections: the wire
    // leaves that section's plate at the side-wall passage as any other, and the leg from the
    // door device to the plate goes through the wiring opening nearest to it, as in one section.
    // Devices on a surface at both ends stay unrouted (two surface legs per wire are not kept).
    if let (Some(e1), Some(e2)) = (e1, e2)
        && !(sf.is_some() && st2.is_some())
        && (lined || (sf.is_none() && st2.is_none()))
    {
        let at = |pos: Point| Anchor {
            pos,
            facing: Facing::Any,
            z_mm: Some(0.0),
        };
        // The end on a surface becomes an end at the opening's plate side; the length from the
        // opening to the terminal is added to that plate's leg afterwards.
        let mut end = |plate: StructureId,
                       surface: &Option<String>,
                       anchor: Anchor,
                       link: Point|
         -> Option<Anchor> {
            let Some(surface) = surface else {
                return Some(anchor);
            };
            let known = surfaces.get(&plate)?;
            let passage = novo_layout::openings::best_passage(
                &known.openings,
                novo_layout::surfaces::MAIN_PLATE,
                surface,
                (link.x, link.y),
                (anchor.pos.x, anchor.pos.y),
                loop_class(project, &known.openings, c.id),
            )?;
            let mut spec_gap = None;
            let estimate = project
                .get::<novo_core::Structure>(plate)
                .is_some_and(|st| {
                    novo_layout::spec::EnclosureSpec::read(&st.properties)
                        .notice()
                        .is_some()
                });
            let depth = match door_gap(project, plate) {
                Ok(d) => d.unwrap_or(0.0),
                Err(field) => {
                    spec_gap = Some(field);
                    if !out.spec_gaps.iter().any(|(p, _)| *p == plate) {
                        out.spec_gaps.push((plate, field));
                    }
                    0.0
                }
            };
            let leg = Point::new(passage.leave.0, passage.leave.1).manhattan(&anchor.pos)
                + rules.slack_mm
                + depth;
            extra_cross.push((c.id, plate, leg));
            out.surface_legs.insert(
                c.id,
                SurfaceLeg {
                    surface: surface.clone(),
                    opening: Some(passage.opening.name.clone()),
                    length_mm: leg,
                    depth_mm: depth,
                    spec_gap,
                    estimate,
                },
            );
            Some(at(Point::new(passage.enter.0, passage.enter.1)))
        };
        let a1 = end(s1, &sf, from, e1);
        let a2 = end(s2, &st2, to, e2);
        let (Some(from), Some(to)) = (a1, a2) else {
            out.unrouted.push(c.id);
            return;
        };
        if from.z_mm.is_none() || to.z_mm.is_none() {
            out.unknown_height.push(c.id);
        }
        jobs.entry(s1).or_default().push(Job {
            id: c.id,
            from,
            to: at(e1),
            diameter_mm: c.diameter_mm,
        });
        jobs.entry(s2).or_default().push(Job {
            id: c.id,
            from: at(e2),
            to,
            diameter_mm: c.diameter_mm,
        });
        out.cross_legs.insert(c.id, [s1, s2]);
        if let Some(t) = transit {
            out.transits.insert(c.id, t);
        }
    } else if lined {
        // A device on a door or another surface: no length is claimed.
        out.unrouted.push(c.id);
    }
}

/// Both ends in one enclosure: a job, a straight run on a surface, or a leg through an opening.
fn same_structure(
    cx: &Cx<'_>,
    st: &mut Pending,
    c: &Connection,
    (s1, from, to): (StructureId, Anchor, Anchor),
) {
    let project = cx.project;
    let rules = cx.rules;
    let Pending {
        jobs,
        surfaces,
        out,
        extra,
        ..
    } = st;
    let known = surfaces
        .entry(s1)
        .or_insert_with(|| surfaces_of(project, s1));
    let surface_of = |pin: PinRef| {
        device_of_pin(project, pin)
            .and_then(|d| known.off_plate.get(&d.raw()))
            .cloned()
    };
    let (sa, sb) = (surface_of(c.from), surface_of(c.to));
    match (sa, sb) {
        (None, None) => {
            if from.z_mm.is_none() || to.z_mm.is_none() {
                out.unknown_height.push(c.id);
            }
            jobs.entry(s1).or_default().push(Job {
                id: c.id,
                from,
                to,
                diameter_mm: c.diameter_mm,
            });
        }
        (Some(a), Some(b)) if a == b => {
            let length = from.pos.manhattan(&to.pos) + 2.0 * rules.slack_mm;
            out.routes.insert(
                c.id,
                Route {
                    job: c.id,
                    kind: Kind::FreeAir,
                    points: vec![from.pos, to.pos],
                    points3: vec![
                        Point3::new(from.pos.x, from.pos.y, 0.0),
                        Point3::new(to.pos.x, to.pos.y, 0.0),
                    ],
                    ducts: Vec::new(),
                    rails: Vec::new(),
                    blocked: false,
                    detour_mm: 0.0,
                    rise_mm: 0.0,
                    bends: 0,
                    length_mm: length.max(1.0),
                },
            );
            out.surface_legs.insert(
                c.id,
                SurfaceLeg {
                    surface: a,
                    opening: None,
                    length_mm: length,
                    depth_mm: 0.0,
                    spec_gap: None,
                    estimate: false,
                },
            );
        }
        (Some(_), Some(_)) => out.unrouted.push(c.id),
        (on_a, on_b) => {
            // One end on the plate, the other on a surface.
            let from_is_plate = on_a.is_none();
            let surface = on_a.or(on_b).unwrap_or_default();
            let (plate_end, off_end) = if from_is_plate {
                (from, to)
            } else {
                (to, from)
            };
            let Some(passage) = novo_layout::openings::best_passage(
                &known.openings,
                novo_layout::surfaces::MAIN_PLATE,
                &surface,
                (plate_end.pos.x, plate_end.pos.y),
                (off_end.pos.x, off_end.pos.y),
                loop_class(project, &known.openings, c.id),
            ) else {
                out.unrouted.push(c.id);
                return;
            };
            let at_opening = Anchor {
                pos: Point::new(passage.enter.0, passage.enter.1),
                facing: Facing::Any,
                z_mm: Some(0.0),
            };
            if plate_end.z_mm.is_none() {
                out.unknown_height.push(c.id);
            }
            let (job_from, job_to) = if from_is_plate {
                (plate_end, at_opening)
            } else {
                (at_opening, plate_end)
            };
            jobs.entry(s1).or_default().push(Job {
                id: c.id,
                from: job_from,
                to: job_to,
                diameter_mm: c.diameter_mm,
            });
            let mut spec_gap = None;
            let estimate = project.get::<novo_core::Structure>(s1).is_some_and(|st| {
                novo_layout::spec::EnclosureSpec::read(&st.properties)
                    .notice()
                    .is_some()
            });
            let depth = match door_gap(project, s1) {
                Ok(d) => d.unwrap_or(0.0),
                Err(field) => {
                    spec_gap = Some(field);
                    if !out.spec_gaps.iter().any(|(s, _)| *s == s1) {
                        out.spec_gaps.push((s1, field));
                    }
                    0.0
                }
            };
            let leg = Point::new(passage.leave.0, passage.leave.1).manhattan(&off_end.pos)
                + rules.slack_mm
                + depth;
            extra.push((c.id, leg));
            out.surface_legs.insert(
                c.id,
                SurfaceLeg {
                    surface,
                    opening: Some(passage.opening.name.clone()),
                    length_mm: leg,
                    depth_mm: depth,
                    spec_gap,
                    estimate,
                },
            );
        }
    }
}

/// The class word of a wire, for choosing the loop it crosses in. Only worked out when some
/// opening states what it carries.
fn loop_class(
    project: &Project,
    openings: &[novo_layout::openings::Opening],
    wire: u64,
) -> Option<&'static str> {
    if openings.iter().all(|o| o.carries.is_empty()) {
        return None;
    }
    let wire = project.wires().find(|w| w.id.raw() == wire)?;
    Some(crate::wire_class::wire_class(project, &project.netlist(), wire).id())
}

/// Wires asked to stay out of some ducts, and hard clearances between wires.
fn route_constraints(project: &Project) -> (Avoid, Keep) {
    // Wires asked to stay out of some ducts (`route.avoid_ducts`).
    // Plus the ducts whose stated category leaves the wire's kind out
    // (`duct.carries`): the same soft preference, and only for ducts that
    // state one.
    let carries: BTreeMap<u64, Vec<RouteClass>> = project
        .all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct)
        .map(|r| (r.id.raw(), duct_carries(&r.properties)))
        .filter(|(_, c)| !c.is_empty())
        .collect();
    let avoid: BTreeMap<u64, Vec<u64>> = project
        .wires()
        .filter_map(|w| {
            let mut ducts = avoided_ducts(&w.properties);
            if !carries.is_empty() {
                ducts.extend(category_avoided(wire_route_class(project, w), &carries));
                ducts.sort_unstable();
                ducts.dedup();
            }
            (!ducts.is_empty()).then_some((w.id.raw(), ducts))
        })
        .collect();
    // Hard clearances (`route.keep_clear`).
    let keep: BTreeMap<u64, Vec<Clearance>> = project
        .wires()
        .filter_map(|w| {
            let list: Vec<Clearance> = keep_clear(&w.properties)
                .into_iter()
                .filter(|(other, _)| *other != w.id.raw())
                .map(|(other, mm)| Clearance { other, mm })
                .collect();
            (!list.is_empty()).then_some((w.id.raw(), list))
        })
        .collect();
    (avoid, keep)
}

/// One plan per enclosure, and what each route says about its spec.
fn plan_structures(
    project: &Project,
    rules: &Rules,
    jobs: BTreeMap<StructureId, Vec<Job>>,
    (avoid, keep): (&Avoid, &Keep),
    out: &mut Routed,
) {
    for (structure, jobs) in jobs {
        let net = network(project, structure).with_way_round(rules.way_round);
        // A cable too thick for a wiring duct (the parallel supply of a large board) runs in the cable
        // compartment beside the ducts: it takes the same way for length and bends but no room in
        // a duct, so it is planned apart and its duct problems are left out (a planning choice).
        let thick = crate::plan::too_thick_for_a_duct(&jobs);
        let (apart, jobs): (Vec<Job>, Vec<Job>) =
            jobs.into_iter().partition(|j| thick.contains(&j.id));
        let mut p = plan_constrained(&net, &jobs, rules, avoid, keep);
        if !apart.is_empty() {
            let q = plan_constrained(&net, &apart, rules, avoid, keep);
            p.routes.extend(q.routes);
            p.problems.extend(q.problems.into_iter().filter(|x| {
                !matches!(
                    x,
                    crate::Problem::OverfullDuct { .. } | crate::Problem::UnsizedDuct { .. }
                )
            }));
        }
        let weak_spec = project
            .get::<novo_core::Structure>(structure)
            .is_some_and(|s| {
                novo_layout::spec::EnclosureSpec::read(&s.properties)
                    .notice()
                    .is_some()
            });
        let entry_spec = crate::entry::entry_from_spec(project, structure);
        for r in &p.routes {
            let on_spec_duct = r.ducts.iter().any(|d| *d >= SPEC_DUCT_BASE);
            let at_spec_entry = entry_spec && out.entry_legs.get(&r.job) == Some(&structure);
            if weak_spec && (on_spec_duct || at_spec_entry) {
                out.spec_estimate.insert(r.job);
            }
            if out.cross_legs.contains_key(&r.job) {
                out.cross_routes.insert((r.job, structure), r.clone());
            } else {
                out.routes.insert(r.job, r.clone());
            }
        }
        out.plans.push((structure, p));
    }
}

/// The estimated ends that got a route, and the surface legs added to their routes.
fn settle(out: &mut Routed, extra: Vec<(u64, f64)>) {
    // Only a wire that got a route can have an estimated end.
    let routed_ids: std::collections::HashSet<u64> = out
        .routes
        .keys()
        .copied()
        .chain(out.cross_routes.keys().map(|(id, _)| *id))
        .collect();
    out.estimated.retain(|id| routed_ids.contains(id));
    for (id, mm) in extra {
        match out.routes.get_mut(&id) {
            Some(route) => route.length_mm += mm,
            // The plate leg gave no route: the wire is not routed, and no
            // opening or length is claimed for it.
            None => {
                out.surface_legs.remove(&id);
                out.unrouted.push(id);
            }
        }
    }
}

/// Width taken for a duct whose catalogue data gives none, when keeping lanes inside it, mm.
const UNSIZED_DUCT_WIDTH_MM: f64 = 30.0;

/// The ducts of `structure` as rectangles on the plate, for keeping the drawn lanes of shared
/// wires inside them (see [`crate::look::lane_shifts_in`]).
pub fn duct_bands(project: &Project, structure: StructureId) -> Vec<crate::look::Band> {
    project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::Duct)
        .map(|r| {
            let w = if r.width > 0.0 {
                r.width
            } else {
                UNSIZED_DUCT_WIDTH_MM
            };
            if r.vertical {
                crate::look::Band {
                    x0: r.x - w / 2.0,
                    y0: r.y,
                    x1: r.x + w / 2.0,
                    y1: r.y + r.length,
                }
            } else {
                crate::look::Band {
                    x0: r.x,
                    y0: r.y - w / 2.0,
                    x1: r.x + r.length,
                    y1: r.y + w / 2.0,
                }
            }
        })
        .collect()
}

/// How many wires of the schematic no route was made for although a placed device is at one end
/// and the other end is a placed device or a potential feed: wires the cabinet shows missing
/// (a device standing unconnected). The scene dump reports it, and the example guard tests count it.
pub fn undrawn_wires(project: &Project) -> usize {
    let routed = route_project(project);
    let placed: std::collections::BTreeSet<_> = project
        .all::<novo_core::CabinetPlacement>()
        .map(|p| p.device)
        .collect();
    let feed = |pin: PinRef| {
        project
            .symbol(pin.symbol)
            .is_some_and(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. }))
    };
    let device = |pin: PinRef| device_of_pin(project, pin).filter(|d| placed.contains(d));
    let ends_ok = |p: PinRef| feed(p) || device(p).is_some();
    wire_connections(project)
        .into_iter()
        .filter(|c| routed.unrouted.contains(&c.id))
        .filter(|c| {
            ends_ok(c.from) && ends_ok(c.to) && (device(c.from).is_some() || device(c.to).is_some())
        })
        .count()
}

#[cfg(test)]
mod category_tests {
    use super::*;
    use novo_core::{Properties, Value};

    fn props(text: &str) -> Properties {
        let mut p = Properties::default();
        p.insert(DUCT_CARRIES.to_owned(), Value::Text(text.to_owned()));
        p
    }

    #[test]
    fn a_duct_without_a_category_carries_everything() {
        assert!(duct_carries(&Properties::default()).is_empty());
        assert!(duct_carries(&props("")).is_empty());
        // Words that are not a kind are ignored, never an error.
        assert!(duct_carries(&props("heavy")).is_empty());
    }

    #[test]
    fn the_kinds_read_back_sorted_and_without_repeats() {
        let v = duct_carries(&props(" Signal, power ,signal"));
        assert_eq!(v, vec![RouteClass::Power, RouteClass::Signal]);
    }

    #[test]
    fn only_ducts_that_state_a_category_without_the_kind_are_avoided() {
        let carries: BTreeMap<u64, Vec<RouteClass>> = [
            (1, vec![RouteClass::Power]),
            (2, vec![RouteClass::Signal, RouteClass::Supply]),
            (3, vec![]),
        ]
        .into();
        assert_eq!(category_avoided(RouteClass::Signal, &carries), vec![1]);
        assert_eq!(category_avoided(RouteClass::Power, &carries), vec![2]);
        assert_eq!(category_avoided(RouteClass::Earth, &carries), vec![1, 2]);
        assert!(category_avoided(RouteClass::Signal, &BTreeMap::new()).is_empty());
    }
}
