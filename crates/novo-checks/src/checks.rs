//! The individual checks. Each appends its problems in any order; `check`
//! sorts them afterwards.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use novo_core::{
    AnyId, DeviceId, DeviceKind, DeviceTag, Endpoint, Netlist, PageId, Point, SameName, SymbolId,
    SymbolInstance, SymbolRole, TerminalKind, Value,
};

use crate::contacts::{ContactKind, contact_limit_property};
use crate::{Context, Problem, ProblemKind, Severity};

/// Positions closer than this (mm) are one point.
const EPS: f64 = 1e-6;

/// A page and a position on it snapped to a micrometre grid.
type GridKey = (PageId, i64, i64);

/// A position snapped to a micrometre grid, for finding coincident points.
fn grid_key(page: PageId, p: Point) -> GridKey {
    // Saturating float-to-int casts; drawings are far inside i64 range.
    (
        page,
        (p.x * 1000.0).round() as i64,
        (p.y * 1000.0).round() as i64,
    )
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Connection points no wire ends on. A point that lies on another pin or a
/// junction without a wire is reported too, with its own wording: touching
/// is not a connection in the model (the editor draws a wire when pins
/// touch, DESIGN.md §2), so it looks connected but is not.
///
/// A spare point (`Pin::optional`, from the symbol library) may stay free;
/// it is still reported when it touches another point without a wire,
/// since that looks connected but is not.
///
/// The free side of a symbol that joins its sides inside (a terminal, a plug
/// pin) whose other side is wired is reported as an info, not a warning: the
/// signal is carried on, the side is simply not used.
pub(crate) fn unconnected_pins(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    // Free pins first; most projects have few, so the position lookup below
    // only tracks their points. Wired pins come from one sorted pass over
    // the wires, searched per symbol, which is much faster than a map lookup
    // per pin on large pages.
    let mut wired: Vec<(SymbolId, u16)> = project
        .wires()
        .flat_map(|w| w.ends())
        .filter_map(|end| end.as_pin().map(|p| (p.symbol, p.pin)))
        .collect();
    wired.sort_unstable();
    wired.dedup();
    // Per free pin: its name, whether it is a spare point, where it is,
    // whether its symbol carries the signal on, and its point in mm.
    type FreePin<'a> = (&'a str, bool, GridKey, bool, Point);
    let mut free: Vec<(&SymbolInstance, Vec<FreePin<'_>>)> = Vec::new();
    for symbol in project.symbols() {
        let start = wired.partition_point(|w| w.0 < symbol.id);
        let end = start + wired[start..].partition_point(|w| w.0 == symbol.id);
        let wired_here = &wired[start..end];
        let mut pins = Vec::new();
        for (index, pin) in symbol.pins.iter().enumerate() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            if wired_here.binary_search(&(symbol.id, index)).is_err() {
                let at = symbol.placement.apply(pin.offset);
                // The free side of a symbol that joins its sides inside
                // (a terminal, a plug pin) whose other side is wired.
                let bridged = symbol.bridges.iter().any(|g| {
                    g.contains(&index)
                        && g.iter()
                            .any(|&o| wired_here.binary_search(&(symbol.id, o)).is_ok())
                });
                pins.push((
                    pin.name.as_str(),
                    pin.optional,
                    grid_key(symbol.page, at),
                    bridged,
                    at,
                ));
            }
        }
        if !pins.is_empty() {
            free.push((symbol, pins));
        }
    }
    if free.is_empty() {
        return;
    }
    // How many connection points (pins, junctions) sit on each free pin's
    // point; more than one means it touches something.
    let mut points: HashMap<GridKey, u32> = free
        .iter()
        .flat_map(|(_, pins)| pins.iter().map(|&(_, _, key, _, _)| (key, 0)))
        .collect();
    let mut count = |key| {
        if let Some(n) = points.get_mut(&key) {
            *n += 1;
        }
    };
    for symbol in project.symbols() {
        for pin in &symbol.pins {
            count(grid_key(symbol.page, symbol.placement.apply(pin.offset)));
        }
    }
    for junction in project.junctions() {
        count(grid_key(junction.page, junction.position));
    }
    for (symbol, pins) in free {
        let (touching, alone): (Vec<_>, Vec<_>) = pins
            .into_iter()
            .partition(|(_, _, key, ..)| points[key] > 1);
        // A spare point left free is fine.
        let alone: Vec<_> = alone
            .into_iter()
            .filter(|(_, optional, ..)| !optional)
            .collect();
        // The free side of a terminal or plug pin whose other side is wired
        // is one conductor with it: an info, not an open end. A side that
        // touches another point stays a warning (it looks joined and is not).
        let (bridged, alone): (Vec<_>, Vec<_>) = alone
            .into_iter()
            .partition(|&(_, _, _, bridged, _)| bridged);
        if touching.is_empty() && alone.is_empty() && bridged.is_empty() {
            continue;
        }
        let names = |list: Vec<FreePin<'_>>| {
            list.into_iter()
                .map(|(name, ..)| name)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let label = cx.symbol_label(symbol);
        if !bridged.is_empty() {
            let n = bridged.len();
            let mut p = Problem::new(
                ProblemKind::UnconnectedPin,
                vec![symbol.id.into()],
                format!(
                    "{label}: {} {} of a wired terminal",
                    names(bridged),
                    if n == 1 {
                        "is the free side"
                    } else {
                        "are the free sides"
                    }
                ),
            );
            p.severity = Severity::Info;
            out.push(p);
        }
        if touching.is_empty() && alone.is_empty() {
            continue;
        }
        // With one open pin among several, the triangle goes to that pin:
        // at the corner of the symbol it reads as another one.
        let mark_at = match (alone.as_slice(), touching.as_slice()) {
            ([pin], []) | ([], [pin]) if symbol.pins.len() > 1 => Some(pin.4),
            _ => None,
        };
        let mut parts = Vec::new();
        if !alone.is_empty() {
            parts.push(format!("{} not connected", names(alone)));
        }
        if !touching.is_empty() {
            let verb = if touching.len() == 1 {
                "touches"
            } else {
                "touch"
            };
            parts.push(format!(
                "{} {verb} another point but no wire joins them",
                names(touching)
            ));
        }
        let mut problem = Problem::new(
            ProblemKind::UnconnectedPin,
            vec![symbol.id.into()],
            format!("{label}: {}", parts.join("; ")),
        );
        problem.mark_at = mark_at;
        out.push(problem);
    }
}

/// What to mark for a device: its first drawn function (main first), or the
/// device itself when it is not drawn. Terminal strips are drawn through
/// their terminals.
fn device_mark(cx: &Context<'_>, device: DeviceId) -> AnyId {
    if let Some(symbol) = cx.by_device.get(&device).and_then(|s| s.first()) {
        return symbol.id.into();
    }
    cx.project
        .terminals_of_strip(device)
        .iter()
        .find_map(|t| cx.by_terminal.get(&t.id)?.first())
        .map_or(device.into(), |s| s.id.into())
}

/// One tag on several devices or cables. Empty tags are ignored. Same
/// result as `Project::duplicate_tags`, found by sorting on the device code
/// first, which is several times faster on large projects.
pub(crate) fn duplicate_tags(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    fn code(tag: &DeviceTag) -> &str {
        tag.product.last().map_or("", String::as_str)
    }
    let mut tags: Vec<(&str, &DeviceTag, AnyId)> = project
        .devices()
        .map(|d| (code(&d.tag), &d.tag, AnyId::from(d.id)))
        .chain(
            project
                .cables()
                .map(|c| (code(&c.tag), &c.tag, AnyId::from(c.id))),
        )
        .filter(|(_, tag, _)| !tag.is_empty())
        .collect();
    tags.sort_unstable_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(b.1)).then(a.2.cmp(&b.2)));
    let mut duplicates: Vec<(&DeviceTag, Vec<AnyId>)> = Vec::new();
    for group in tags.chunk_by(|a, b| a.1 == b.1) {
        if group.len() > 1 {
            duplicates.push((group[0].1, group.iter().map(|g| g.2).collect()));
        }
    }
    for (tag, ids) in duplicates {
        let devices = ids
            .iter()
            .filter(|id| matches!(id, AnyId::Device(_)))
            .count();
        let cables = ids.len() - devices;
        let users = match (devices, cables) {
            (d, 0) => plural(d, "device", "devices"),
            (0, c) => plural(c, "cable", "cables"),
            (d, c) => format!(
                "{} and {}",
                plural(d, "device", "devices"),
                plural(c, "cable", "cables")
            ),
        };
        let at = ids
            .iter()
            .map(|&id| match id {
                AnyId::Device(d) => device_mark(cx, d),
                other => other,
            })
            .collect();
        out.push(Problem::new(
            ProblemKind::DuplicateTag,
            at,
            format!("{tag} is used by {users}"),
        ));
    }
}

/// Terminals sharing a name and level on one strip while the project's
/// same-name rule is off. Under `Join` they are one point by intent, and
/// `Refuse` never lets them exist.
pub(crate) fn duplicate_terminals(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    if project.info().rules.terminals.same_name != SameName::Off {
        return;
    }
    for group in project.terminal_designation_groups() {
        let Some(name) = group.first().and_then(|&t| project.terminal_designation(t)) else {
            continue;
        };
        let at = group
            .iter()
            .map(|&t| {
                cx.by_terminal
                    .get(&t)
                    .and_then(|s| s.first())
                    .map_or(t.into(), |s| s.id.into())
            })
            .collect();
        out.push(Problem::new(
            ProblemKind::DuplicateTerminal,
            at,
            format!(
                "{name} is on its strip {} times as separate terminals",
                group.len()
            ),
        ));
    }
}

const LIMITED: [ContactKind; 4] = [
    ContactKind::Power,
    ContactKind::NormallyOpen,
    ContactKind::NormallyClosed,
    ContactKind::Changeover,
];

/// Main functions and contacts of each device: no main function, several
/// main functions, and more contacts of a kind than the device has.
pub(crate) fn device_functions(cx: &Context<'_>, out: &mut Vec<Problem>) {
    for device in cx.project.devices() {
        // A PLC card is drawn as channels, it has no coil.
        if device.kind == DeviceKind::Plc {
            continue;
        }
        let Some(symbols) = cx.by_device.get(&device.id) else {
            continue;
        };
        let is_main =
            |s: &&&SymbolInstance| matches!(s.role, SymbolRole::Device { main: true, .. });
        let mains: Vec<&SymbolInstance> = symbols.iter().filter(is_main).copied().collect();
        let tag = &device.tag;
        if mains.is_empty() {
            out.push(Problem::new(
                ProblemKind::NoMainFunction,
                symbols.iter().map(|s| s.id.into()).collect(),
                format!("{tag} is drawn without its main function (coil)"),
            ));
        } else if mains.len() > 1 {
            out.push(Problem::new(
                ProblemKind::SeveralMainFunctions,
                mains.iter().map(|s| s.id.into()).collect(),
                format!("{tag} has {} main functions", mains.len()),
            ));
        }
        for kind in LIMITED {
            let Some(Value::Int(limit)) =
                contact_limit_property(kind).and_then(|key| device.properties.get(key))
            else {
                continue;
            };
            let available = usize::try_from(*limit).unwrap_or(0);
            let drawn: Vec<AnyId> = symbols
                .iter()
                .filter(|s| !is_main(s) && ContactKind::of_key(&s.symbol) == kind)
                .map(|s| s.id.into())
                .collect();
            if drawn.len() > available {
                out.push(Problem::new(
                    ProblemKind::TooManyContacts,
                    drawn.clone(),
                    format!(
                        "{tag}: {} {} contacts drawn, {available} available",
                        drawn.len(),
                        kind.label()
                    ),
                ));
            }
        }
    }
}

/// Interruption points whose name appears only once in the project. When
/// other points on other pages are alone too, the message names them: the
/// likely partners, joined by "Link cross reference" (right-click, then click
/// the other) or by giving both the same name.
pub(crate) fn lone_interruptions(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let mut by_name: BTreeMap<&str, Vec<&SymbolInstance>> = BTreeMap::new();
    for symbol in cx.project.symbols() {
        if let SymbolRole::Interruption { name } = &symbol.role {
            by_name.entry(name.as_str()).or_default().push(symbol);
        }
    }
    let lone: Vec<(&str, &SymbolInstance)> = by_name
        .iter()
        .filter_map(|(name, symbols)| match symbols.as_slice() {
            [lone] => Some((*name, *lone)),
            _ => None,
        })
        .collect();
    for &(name, point) in &lone {
        let others: Vec<String> = lone
            .iter()
            .filter(|(_, o)| o.page != point.page)
            .map(|(n, o)| {
                let page = cx.project.page(o.page).map_or("?", |p| p.name.as_str());
                format!("{n} on page {page}")
            })
            .collect();
        let mut message = format!("Interruption point {name} has no partner");
        if !others.is_empty() {
            let shown = others
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let more = others.len().saturating_sub(3);
            message.push_str(&format!(
                "; {shown}{} {} no partner either. Right-click one and choose Link \
                 cross reference, then click the other, to give them one name",
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                },
                if others.len() == 1 { "has" } else { "have" }
            ));
        }
        out.push(Problem::new(
            ProblemKind::LoneInterruption,
            vec![point.id.into()],
            message,
        ));
    }
}

/// Nets where two or more potentials are defined (`Netlist::potential_conflicts`).
/// Marks what defines them, as the netlist names it (`Net::sources`): feed
/// symbols and source pins with a feed, wires with a potential, supply
/// terminals and, under the terminal-name rule, terminals named like a
/// potential (marked through their symbols on the net).
pub(crate) fn potential_conflicts(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    // Names stated as one conductor are one name, not a short.
    let stated = novo_sim::stated_names(project, netlist);
    for net in netlist.potential_conflicts() {
        let firsts: BTreeSet<_> = net
            .defined
            .iter()
            .map(|p| stated.get(p).unwrap_or(p))
            .collect();
        if firsts.len() == 1 {
            continue;
        }
        let names: Vec<&str> = net
            .defined
            .iter()
            .filter_map(|&p| project.potential(p).map(|p| p.name.as_str()))
            .collect();
        let mut symbols = BTreeSet::new();
        let mut wires = BTreeSet::new();
        for source in &net.sources {
            match source.by {
                AnyId::Symbol(s) => {
                    symbols.insert(s);
                }
                AnyId::Wire(w) => {
                    wires.insert(w);
                }
                // A terminal is drawn through its symbols; mark those on
                // this net.
                AnyId::Terminal(t) => symbols.extend(
                    project
                        .symbols_of_terminal(t)
                        .into_iter()
                        .map(|s| s.id)
                        .filter(|s| {
                            net.endpoints
                                .iter()
                                .any(|e| e.as_pin().is_some_and(|p| p.symbol == *s))
                        }),
                ),
                _ => {}
            }
        }
        let mut at: Vec<AnyId> = symbols.into_iter().map(AnyId::from).collect();
        at.extend(wires.into_iter().map(AnyId::from));
        if at.is_empty() {
            at.extend(net.wires.iter().map(|&w| AnyId::from(w)));
        }
        let list = match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.join(""),
        };
        out.push(Problem::new(
            ProblemKind::PotentialConflict,
            at,
            format!("{list} are defined on one net: a short"),
        ));
    }
}

/// Wires whose drawn length is zero. Two pins of different symbols at one
/// point are exempt: that is how touching pins connect (DESIGN.md §2).
pub(crate) fn zero_length_wires(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for wire in project.wires() {
        // Two pins of different symbols may coincide: that is how touching
        // pins connect. Skipping them first saves the position lookups for
        // most wires.
        if let (Endpoint::Pin { symbol: a, .. }, Endpoint::Pin { symbol: b, .. }) =
            (wire.from, wire.to)
            && a != b
        {
            continue;
        }
        let (Some(from), Some(to)) = (
            project.endpoint_position(wire.from),
            project.endpoint_position(wire.to),
        ) else {
            continue;
        };
        // Zero length: every point of the route lies on the start.
        let on_start = |p: &Point| p.distance(from) <= EPS;
        if !on_start(&to) || !wire.route.iter().all(on_start) {
            continue;
        }
        out.push(Problem::new(
            ProblemKind::ZeroLengthWire,
            vec![wire.id.into()],
            format!(
                "The wire from {} to {} has zero length",
                cx.endpoint_label(wire.from),
                cx.endpoint_label(wire.to)
            ),
        ));
    }
}

/// Wires with an open end ([`Endpoint::Free`]): drawn on purpose while
/// sketching, but a finished page has none. One problem per open end.
pub(crate) fn open_wires(cx: &Context<'_>, out: &mut Vec<Problem>) {
    for wire in cx.project.wires() {
        for (end, other) in [(wire.from, wire.to), (wire.to, wire.from)] {
            let Endpoint::Free { at } = end else {
                continue;
            };
            let message = if other.is_free() {
                format!("The wire has an open end at {:.1}, {:.1} mm", at.x, at.y)
            } else {
                format!(
                    "The wire from {} has an open end at {:.1}, {:.1} mm",
                    cx.endpoint_label(other),
                    at.x,
                    at.y
                )
            };
            let mut problem = Problem::new(ProblemKind::OpenWire, vec![wire.id.into()], message);
            problem.mark_at = Some(at);
            out.push(problem);
        }
    }
}

/// Devices and cables without a part. Info only: parts are assigned late
/// (WS-07 proposes them), and DESIGN.md §6 step 7 lists them in Issues.
/// A terminal strip is judged by its terminals: their article is their own
/// part or the strip's style for their kind
/// ([`novo_terminals::terminal_part`], the rule the strip editor, the bill
/// of materials and `novo_parts::missing_parts` share), never the strip
/// device's own part list. A strip is flagged once, naming its terminals
/// without an article.
pub(crate) fn missing_parts(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for device in project.devices() {
        if device.kind == DeviceKind::TerminalStrip {
            // A strip whose cable lands on a device directly has no blocks to name; say so
            // once, so a parts list without those terminals is not a surprise (PW-B-280).
            let direct = device
                .properties
                .contains_key(novo_terminals::DIRECT_CONNECTION);
            if direct {
                out.push(Problem::new(
                    ProblemKind::MissingPart,
                    vec![device_mark(cx, device.id)],
                    format!(
                        "{}: the cable lands directly on its device, so no terminals are ordered; our planning terminal ladder ends at 35 mm2, a high-current block (for example the Phoenix Contact UKH 150) would hold it",
                        device.tag
                    ),
                ));
            }
            let bare: Vec<String> = project
                .terminals_of_strip(device.id)
                .iter()
                .filter(|t| !direct && novo_terminals::terminal_part(project, t.id).is_none())
                .map(|t| t.name.clone())
                .collect();
            if !bare.is_empty() {
                out.push(Problem::new(
                    ProblemKind::MissingPart,
                    vec![device_mark(cx, device.id)],
                    format!("{} terminals {} have no part", device.tag, bare.join(", ")),
                ));
            }
        } else if device.parts.is_empty() {
            out.push(Problem::new(
                ProblemKind::MissingPart,
                vec![device_mark(cx, device.id)],
                format!("{} has no part", device.tag),
            ));
        }
    }
    for cable in project.cables() {
        if cable.part.is_none() {
            out.push(Problem::new(
                ProblemKind::MissingPart,
                vec![cable.id.into()],
                format!("{} has no part", cable.tag),
            ));
        }
    }
}

/// The first row of [`AMPACITY_B2`] that is our own calculation and not a value of IEC 60204-1.
const FIRST_OWN_ROW_MM2: f64 = 50.0;

/// Current-carrying capacity of copper conductors with PVC insulation, in
/// amperes, by cross-section in mm²: IEC 60204-1 (Table 6), installation
/// method B2 (cable in conduit or a wiring duct, the usual case in a
/// cabinet), 40 °C ambient. Smaller sections than listed scale down from
/// the smallest; larger ones are not judged (the check says so).
///
/// The rows above 35 mm² are not IEC 60204-1 values: they are calculated by us. The base is the
/// NEN 1010 annex 52.D formula I = a * S^m for PVC, three loaded conductors, method B2, 30 °C
/// (a = 11.65, m = 0.6005, S = 47.5 for the nominal 50 mm² cable), brought to 40 °C with
/// sqrt((70 - 40) / (70 - 30)) = 0.866 (the losses go with I², PVC limit 70 °C), and then scaled
/// by 83 / (the same calculation at 35 mm²) = 0.973, so that the new rows keep the caution of the
/// IEC 60204-1 rows below them. Rounded down: 50 mm² 99 A, 70 mm² 125 A.
const AMPACITY_B2: [(f64, f64); 12] = [
    (0.75, 7.6),
    (1.0, 9.6),
    (1.5, 12.2),
    (2.5, 16.5),
    (4.0, 23.0),
    (6.0, 29.0),
    (10.0, 40.0),
    (16.0, 53.0),
    (25.0, 67.0),
    (35.0, 83.0),
    (50.0, 99.0),
    (70.0, 125.0),
];

/// What a conductor of `mm2` carries (see [`AMPACITY_B2`]): the value for
/// the largest listed section not above it. `None` above the table.
pub fn ampacity(mm2: f64) -> Option<f64> {
    let (smallest, smallest_a) = AMPACITY_B2[0];
    let (largest, _) = AMPACITY_B2[AMPACITY_B2.len() - 1];
    if mm2.is_nan() || mm2 <= 0.0 || mm2 > largest + EPS {
        return None;
    }
    if mm2 < smallest - EPS {
        return Some(smallest_a * mm2 / smallest);
    }
    AMPACITY_B2
        .iter()
        .rev()
        .find(|(section, _)| *section <= mm2 + EPS)
        .map(|&(_, amps)| amps)
}

/// Whether a symbol is an overcurrent protective device, by its library key
/// (`iec/protection/...`): fuses, breakers (MCB, RCBO, motor protection) and
/// overload relays. Residual-current devices, surge arresters and
/// magnetic-only motor circuit protectors do not protect a wire against
/// overload.
pub(crate) fn protects_against_overload(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    let Some(name) = key
        .rsplit('/')
        .next()
        .filter(|_| key.contains("/protection/"))
    else {
        return false;
    };
    [
        "fuse",
        "mcb",
        "rcbo",
        "motor_protection_breaker",
        "overload_relay",
    ]
    .iter()
    .any(|kind| name.starts_with(kind))
}

/// A protective device set within a range (overload relay, motor
/// protection breaker), whose rated current is the top of that range.
fn is_adjustable(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    let name = key.rsplit('/').next().unwrap_or_default();
    name.starts_with("overload_relay") || name.starts_with("motor_protection_breaker")
}

/// Wires an overcurrent protective device protects (and, on a building kit board, the wires on its
/// main switch and main residual current device, which hang on the main fuse the board keeps) that are thinner than
/// its rated current needs ([`Project::rated_current_a`]: the device's own
/// `rated_current_a`, else its part's): the wires ending on it, and on its
/// load side (even-numbered connection points, IEC 60445: `2`, `4`, `6`)
/// every wire of that net, through terminals and cable cores up to the next
/// device. A wire's cross-section is its own, else its cable core's; wires
/// without one are not checked. One problem per device, marking the
/// device's symbols and every such wire.
pub(crate) fn undersized_wires(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let section = |wire: &novo_core::Wire| {
        wire.cross_section_mm2.or_else(|| {
            let (cable, core) = project.core_of_wire(wire.id)?;
            project.cable(cable)?.cores.get(core)?.cross_section_mm2
        })
    };
    // (symbols, wires, thinnest cross-section, adjustable)
    type Found = (
        BTreeSet<SymbolId>,
        BTreeSet<novo_core::WireId>,
        Option<f64>,
        bool,
    );
    let mut by_device: BTreeMap<DeviceId, Found> = BTreeMap::new();
    // Devices with a wire thicker than the table goes: (symbols, wires, thickest mm²).
    let mut beyond: BTreeMap<DeviceId, (BTreeSet<SymbolId>, BTreeSet<novo_core::WireId>, f64)> =
        BTreeMap::new();
    // A board from the building kit keeps its main fuse (the figure the incoming check reads):
    // the wires on its main switch-disconnector, and on the selective main residual current
    // device of a TT board, hang on that fuse, which is not drawn. The message names it.
    let main_fuse_a = crate::incoming_supply::main_fuse_a(&project.info().properties);
    let props = &project.info().properties;
    let mut main_fuse_of: BTreeMap<DeviceId, f64> = BTreeMap::new();
    for symbol in project.symbols() {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        let rated = if protects_against_overload(symbol) {
            crate::calc_checks::rating_a(project, device).filter(|a| *a > 0.0)
        } else if (symbol.symbol.0.contains("/switch_disconnector")
            || symbol.symbol.0.contains("/protection/rcd"))
            && project
                .device(device)
                .is_some_and(|d| crate::incoming_supply::is_main_device(props, d))
        {
            if let Some(fuse) = main_fuse_a {
                main_fuse_of.insert(device, fuse);
            }
            main_fuse_a
        } else {
            None
        };
        let Some(rated) = rated else { continue };
        for (index, pin) in symbol.pins.iter().enumerate() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            let end = Endpoint::pin(symbol.id, index);
            let mut protected: BTreeSet<novo_core::WireId> = project.wires_at(end).collect();
            let load_side = pin.name.parse::<u32>().is_ok_and(|n| n % 2 == 0);
            if load_side && let Some(net) = netlist.net_of(end) {
                protected.extend(netlist.net(net).wires.iter().copied());
            }
            for wire in protected {
                let Some(wire) = project.wire(wire) else {
                    continue;
                };
                let Some(mm2) = section(wire) else { continue };
                let Some(amps) = ampacity(mm2) else {
                    // Above the last row of the table: not judged, and said so, but only when the
                    // rating is above what the last row carries (a thicker wire than needed is
                    // fine behind a device the last row already carries).
                    if rated <= AMPACITY_B2[AMPACITY_B2.len() - 1].1 + EPS {
                        continue;
                    }
                    let entry = beyond.entry(device).or_default();
                    entry.0.insert(symbol.id);
                    entry.1.insert(wire.id);
                    entry.2 = entry.2.max(mm2);
                    continue;
                };
                if amps + EPS < rated {
                    let entry = by_device.entry(device).or_default();
                    entry.0.insert(symbol.id);
                    entry.1.insert(wire.id);
                    entry.2 = Some(entry.2.map_or(mm2, |t| t.min(mm2)));
                    entry.3 |= is_adjustable(symbol);
                }
            }
        }
    }
    let flagged: BTreeSet<novo_core::WireId> = by_device
        .values()
        .flat_map(|f| f.1.iter().copied())
        .collect();
    undersized_for_load(project, netlist, &flagged, out);
    for (device, (symbols, wires, thickest)) in beyond {
        let Some(d) = project.device(device) else {
            continue;
        };
        let rated = main_fuse_of
            .get(&device)
            .copied()
            .or_else(|| crate::calc_checks::rating_a(project, device))
            .unwrap_or_default();
        let how = if main_fuse_of.contains_key(&device) {
            "is behind the main fuse of"
        } else {
            "is rated"
        };
        let mut at: Vec<AnyId> = symbols.into_iter().map(AnyId::from).collect();
        at.extend(wires.into_iter().map(AnyId::from));
        let mut problem = Problem::new(
            ProblemKind::UndersizedWire,
            at,
            format!(
                "{} {how} {} A, and a wire of {} mm² on it is thicker than the basic table goes ({} mm²): the wire is not judged against the rating",
                d.tag,
                number(rated),
                number(thickest),
                number(AMPACITY_B2[AMPACITY_B2.len() - 1].0)
            ),
        );
        problem.severity = Severity::Info;
        out.push(problem);
    }
    for (device, (symbols, wires, thinnest, adjustable)) in by_device {
        let Some(d) = project.device(device) else {
            continue;
        };
        let main_fuse = main_fuse_of.get(&device).copied();
        let rated = main_fuse
            .or_else(|| crate::calc_checks::rating_a(project, device))
            .unwrap_or_default();
        let thinnest = thinnest.unwrap_or_default();
        let carries = ampacity(thinnest).unwrap_or_default();
        let count = wires.len();
        let mut at: Vec<AnyId> = symbols.into_iter().map(AnyId::from).collect();
        at.extend(wires.into_iter().map(AnyId::from));
        // An overload relay or motor protection breaker is set within a
        // range: its rating is the top of it.
        let rated = format!(
            "{} {} A",
            if main_fuse.is_some() {
                "behind the main fuse of"
            } else if adjustable {
                "rated up to"
            } else {
                "rated"
            },
            number(rated)
        );
        // A supply net (L+, L1) can hold many wires: count them rather
        // than leave the reader to guess from the marks.
        // The row that judged the wire: the largest listed section not above it.
        let ours = if thinnest >= FIRST_OWN_ROW_MM2 - EPS {
            "; the rows above 35 mm² are calculated by us, not IEC 60204-1 values"
        } else {
            ""
        };
        let message = if count == 1 {
            format!(
                "{} is {rated}, but a {} mm² wire on it carries about {} A in the basic table (planning value{ours})",
                d.tag,
                number(thinnest),
                number(carries)
            )
        } else {
            format!(
                "{} is {rated}, but {count} wires on it are too thin; the thinnest, {} mm², carries about {} A in the basic table (planning value{ours})",
                d.tag,
                number(thinnest),
                number(carries)
            )
        };
        out.push(Problem::new(ProblemKind::UndersizedWire, at, message));
    }
}

/// Drawn wires that cannot carry their load where the device in front is set
/// low enough to hide it (a 10 A overload on a 37 kW motor). One problem per
/// load.
fn undersized_for_load(
    project: &novo_core::Project,
    netlist: &Netlist,
    flagged: &BTreeSet<novo_core::WireId>,
    out: &mut Vec<Problem>,
) {
    let tables = crate::calc::tables::TableSet::builtin();
    let sizes = crate::wire_size::size_wires(project, netlist, &tables);
    // Load and the section it needs, in hundredths, to the wires and the
    // thinnest drawn section.
    let mut by_load: BTreeMap<(u64, u64), (BTreeSet<novo_core::WireId>, f64)> = BTreeMap::new();
    for size in sizes.undersized() {
        let (Some(stated), Some(required)) = (size.stated_mm2, size.required_mm2) else {
            continue;
        };
        let above_device = size
            .protector
            .as_ref()
            .is_none_or(|(_, n)| size.load_a > *n);
        // With an installation method stated the cable rating check judges
        // the run. Without one, only a load above what the drawn section
        // carries even alone and at the reference temperature is reported,
        // not a shortfall that rests on grouping or ambient assumptions.
        let gross = size.assumed.contains(&"installation method C")
            && tables
                .ampacity(stated, size.insulation, size.method, size.loaded)
                .is_some_and(|bare| size.load_a > bare);
        if !above_device || !gross || flagged.contains(&size.wire) {
            continue;
        }
        let key = (
            (size.load_a * 100.0).round() as u64,
            (required * 100.0).round() as u64,
        );
        let entry = by_load
            .entry(key)
            .or_insert_with(|| (BTreeSet::new(), stated));
        entry.0.insert(size.wire);
        entry.1 = entry.1.min(stated);
    }
    for ((load, required), (wires, thinnest)) in by_load {
        let at: Vec<AnyId> = wires.iter().map(|w| (*w).into()).collect();
        let message = format!(
            "{} wire(s) carry {} A but the thinnest is {} mm²; they need {} mm² (planning value)",
            wires.len(),
            number(load as f64 / 100.0),
            number(thinnest),
            number(required as f64 / 100.0)
        );
        out.push(Problem::new(ProblemKind::UndersizedWire, at, message));
    }
}

/// The stated rated current of an adjustable device and the range its part
/// can be set to, when the one does not fit the other. KoperCAD's own
/// planning values are not judged, only stated ones.
pub(crate) fn outside_setting_range(
    project: &novo_core::Project,
    device: DeviceId,
) -> Option<(f64, f64, f64)> {
    let estimate = format!("rated_current_a{}", crate::calc_plan::BASIS_SUFFIX);
    let stored = project.device(device)?;
    if !stored.properties.contains_key("rated_current_a")
        || stored.properties.contains_key(estimate.as_str())
    {
        return None;
    }
    let stated = project.rated_current_a(device)?;
    let range = |key| crate::calc_checks::device_number(project, device, key);
    let min = range(crate::calc_checks::SETTING_MIN_A)?;
    let max = range(crate::calc_checks::SETTING_MAX_A)?;
    (min <= max && !(min - EPS..=max + EPS).contains(&stated)).then_some((stated, min, max))
}

/// A rated current stated on a device itself that lies outside the range its
/// part can be set to. Only devices whose part (or own fields) give both
/// ends of the range are judged.
pub(crate) fn settings_outside_range(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for device in project.devices() {
        let Some((stated, min, max)) = outside_setting_range(project, device.id) else {
            continue;
        };
        let at: Vec<AnyId> = project
            .symbols_of_device(device.id)
            .iter()
            .map(|s| AnyId::from(s.id))
            .collect();
        let message = format!(
            "{}: rated current {} A is outside its setting range of {} to {} A; correct the value or pick a part whose range holds it",
            device.tag,
            number(stated),
            number(min),
            number(max)
        );
        out.push(Problem::new(ProblemKind::SettingOutsideRange, at, message));
    }
}

/// `16`, `0.75`, `12.2`: at most two decimals, no trailing zeros.
fn number(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

/// Terminals whose article does not suit their kind, read with the catalog's
/// PE marker (`PE` in the keywords or type number, `UT 2,5-PE`;
/// [`novo_parts::terminal_kind_of`]) from the article the strip editor, the
/// bill of materials and the missing-parts check all use
/// ([`novo_terminals::terminal_part`]). Articles without a type number are
/// not judged. One problem per strip and mismatch, naming the terminals.
pub(crate) fn wrong_terminal_blocks(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for strip in project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
    {
        // (PE terminal on a plain block, plain terminal on a PE block)
        let mut wrong: [Vec<&novo_core::Terminal>; 2] = [Vec::new(), Vec::new()];
        for terminal in project.terminals_of_strip(strip.id) {
            let Some(part) =
                novo_terminals::terminal_part(project, terminal.id).and_then(|p| project.part(p))
            else {
                continue;
            };
            let catalog = novo_parts::CatalogPart::from_model(part);
            // A bare order number says nothing about the block: only judge
            // parts whose catalog data could carry the PE marker.
            if catalog.type_number.trim().is_empty() && catalog.keywords.is_empty() {
                continue;
            }
            let block_is_pe =
                novo_parts::terminal_kind_of(&catalog) == TerminalKind::ProtectiveEarth;
            let wants_pe = terminal.kind == TerminalKind::ProtectiveEarth;
            if wants_pe && !block_is_pe {
                wrong[0].push(terminal);
            } else if !wants_pe && block_is_pe {
                wrong[1].push(terminal);
            }
        }
        for (i, terminals) in wrong.into_iter().enumerate() {
            if terminals.is_empty() {
                continue;
            }
            let names: Vec<&str> = terminals.iter().map(|t| t.name.as_str()).collect();
            let one = names.len() == 1;
            let what = match (i, one) {
                // Said as what the catalog shows: a PE block the catalog
                // does not mark (WAGO "WPE" without keywords) is possible.
                (0, true) => "is a PE terminal, but its block is not marked PE in the catalog",
                (0, false) => "are PE terminals, but their block is not marked PE in the catalog",
                (_, true) => "is not a PE terminal, but its block is marked PE in the catalog",
                (_, false) => "are not PE terminals, but their block is marked PE in the catalog",
            };
            let mut at: Vec<AnyId> = terminals
                .iter()
                .flat_map(|t| project.symbols_of_terminal(t.id))
                .map(|s| AnyId::from(s.id))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if at.is_empty() {
                at.extend(terminals.iter().map(|t| AnyId::from(t.id)));
            }
            out.push(Problem::new(
                ProblemKind::WrongTerminalBlock,
                at,
                format!("{}:{} {what}", strip.tag, names.join(", ")),
            ));
        }
    }
}

/// novo-cables' cable checks, each finding marking the wire concerned (when
/// there is one) and the cable.
pub(crate) fn cable_cores(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    use novo_cables::Finding;
    let project = cx.project;
    for finding in novo_cables::check_with(project, netlist) {
        let mut at: Vec<AnyId> = match &finding {
            Finding::ProtectiveCoreMisused { wire, .. }
            | Finding::ProtectiveOnOtherCore { wire, .. }
            | Finding::UndersizedCore { wire, .. } => vec![(*wire).into()],
            Finding::SpareInUse { cable, core } | Finding::ShieldUnconnected { cable, core } => {
                project
                    .cable(*cable)
                    .and_then(|c| c.cores.get(*core))
                    .and_then(|c| c.wire)
                    .map(AnyId::from)
                    .into_iter()
                    .collect()
            }
            Finding::CoreCountExceeded { unassigned, .. } => {
                unassigned.iter().map(|&w| w.into()).collect()
            }
            Finding::MoreCoresThanPart { .. } => Vec::new(),
        };
        at.push(finding.cable().into());
        let mut problem = Problem::new(ProblemKind::CableCore, at, finding.message(project));
        if matches!(
            finding,
            Finding::ProtectiveCoreMisused { .. } | Finding::ProtectiveOnOtherCore { .. }
        ) {
            problem.severity = Severity::Error;
        }
        out.push(problem);
    }
}

/// novo-terminals' terminal checks, leaving out what other checks here
/// already report: an unwired terminal (an unconnected point), a duplicate
/// record under the off rule (a duplicate terminal) and a terminal's own
/// symbol or part (a deliberate choice, not a problem).
pub(crate) fn terminal_use(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    use novo_terminals::IssueKind;
    let project = cx.project;
    let refuse = project.info().rules.terminals.same_name == SameName::Refuse;
    for issue in novo_terminals::check(project, netlist) {
        let keep = match issue.kind {
            IssueKind::KindDiffersFromName { .. }
            | IssueKind::PotentialDiffersFromKind { .. }
            | IssueKind::SingleSided => true,
            IssueKind::DuplicateName => refuse,
            IssueKind::Unwired | IssueKind::StyleOverride => false,
        };
        if !keep {
            continue;
        }
        let at: Vec<AnyId> = match issue.symbol {
            Some(symbol) => vec![symbol.into()],
            None => match cx.by_terminal.get(&issue.terminal) {
                Some(symbols) if !symbols.is_empty() => {
                    symbols.iter().map(|s| s.id.into()).collect()
                }
                _ => vec![issue.terminal.into()],
            },
        };
        // The list's sentences end without a stop.
        let message = issue.message.trim_end_matches('.').to_owned();
        let mut problem = Problem::new(ProblemKind::TerminalUse, at, message);
        problem.severity = match issue.severity {
            novo_terminals::Severity::Error => Severity::Error,
            novo_terminals::Severity::Warning => Severity::Warning,
            novo_terminals::Severity::Info => Severity::Info,
        };
        out.push(problem);
    }
}

/// novo-plc's card and channel problems (plc.md §7), at novo-plc's
/// severity. A channel with no wire is left to the unconnected-point check,
/// which already marks its pins. Channels are recognised by the built-in
/// symbol keys ([`novo_plc::FromKey`]); the checks have no symbol library.
pub(crate) fn plc(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let index = novo_plc::PlcIndex::build(project, &novo_plc::FromKey);
    for issue in index.issues() {
        if matches!(issue, novo_plc::Issue::Unconnected { .. }) {
            continue;
        }
        let message = issue.message(project).trim_end_matches('.').to_owned();
        let mut problem = Problem::new(ProblemKind::Plc, issue.at(), message);
        if issue.is_error() {
            problem.severity = Severity::Error;
        }
        out.push(problem);
    }
}

/// Wires sharing a stretch of line on a page. Axis-aligned, positive length;
/// touching, crossing and a wire ending on another's side are fine. Wires
/// that leave one pin together may share the stretch chained from that pin.
/// One problem per pair of wires.
pub(crate) fn wire_overlaps(cx: &Context<'_>, out: &mut Vec<Problem>) {
    /// Bucket size in mm.
    const CELL: f64 = 50.0;
    /// Farthest bucket from the origin (500 m); a line beyond it shares the last.
    const MAX_CELL: i64 = 10_000;
    let project = cx.project;
    // (wire, page, from, to) per segment, bucketed per page and cell.
    let mut segments: Vec<(novo_core::WireId, Point, Point)> = Vec::new();
    let mut buckets: HashMap<(PageId, i64, i64), Vec<usize>> = HashMap::new();
    for wire in project.wires() {
        let (Some(a), Some(b)) = (
            project.endpoint_position(wire.from),
            project.endpoint_position(wire.to),
        ) else {
            continue;
        };
        let mut pts = vec![a];
        pts.extend(wire.route.iter().copied());
        pts.push(b);
        for seg in pts.windows(2) {
            let i = segments.len();
            segments.push((wire.id, seg[0], seg[1]));
            // Only a horizontal or vertical segment can share a stretch
            // (`shared_stretch`); a slanted one needs no bucket, and a
            // damaged coordinate must not ask for billions of them.
            let orthogonal =
                (seg[0].x - seg[1].x).abs() <= EPS || (seg[0].y - seg[1].y).abs() <= EPS;
            if !orthogonal {
                continue;
            }
            let cell = |v: f64| ((v / CELL).floor() as i64).clamp(-MAX_CELL, MAX_CELL);
            for cx_ in cell(seg[0].x.min(seg[1].x))..=cell(seg[0].x.max(seg[1].x)) {
                for cy in cell(seg[0].y.min(seg[1].y))..=cell(seg[0].y.max(seg[1].y)) {
                    buckets.entry((wire.page, cx_, cy)).or_default().push(i);
                }
            }
        }
    }
    // Stretches per pair of wires.
    let mut pairs: BTreeMap<(novo_core::WireId, novo_core::WireId), Vec<(Point, Point)>> =
        BTreeMap::new();
    for ids in buckets.values() {
        for (n, &i) in ids.iter().enumerate() {
            for &j in &ids[n + 1..] {
                let ((wi, a1, a2), (wj, b1, b2)) = (segments[i], segments[j]);
                if wi == wj {
                    continue;
                }
                if let Some(stretch) = shared_stretch(a1, a2, b1, b2) {
                    let list = pairs.entry((wi.min(wj), wi.max(wj))).or_default();
                    if !list.contains(&stretch) {
                        list.push(stretch);
                    }
                }
            }
        }
    }
    let mut shared: Vec<(novo_core::WireId, novo_core::WireId, f64)> = Vec::new();
    for ((w1, w2), mut stretches) in pairs {
        // Drop the stretches chained from a pin both wires end on.
        let (Some(a), Some(b)) = (project.wire(w1), project.wire(w2)) else {
            continue;
        };
        for end in a.ends() {
            if !matches!(end, Endpoint::Pin { .. }) || !b.ends().contains(&end) {
                continue;
            }
            let Some(mut at) = project.endpoint_position(end) else {
                continue;
            };
            while let Some(i) = stretches
                .iter()
                .position(|(f, t)| f.distance(at) <= EPS || t.distance(at) <= EPS)
            {
                let (f, t) = stretches.remove(i);
                at = if f.distance(at) <= EPS { t } else { f };
            }
        }
        if stretches.is_empty() {
            continue;
        }
        let length: f64 = stretches.iter().map(|(f, t)| f.distance(*t)).sum();
        shared.push((w1, w2, length));
    }
    // Wires that overlap each other, directly or through others, are one
    // finding: 12 parallel wires are one row, not 66 pairs.
    let mut group_of: BTreeMap<novo_core::WireId, novo_core::WireId> = BTreeMap::new();
    fn root(
        map: &mut BTreeMap<novo_core::WireId, novo_core::WireId>,
        w: novo_core::WireId,
    ) -> novo_core::WireId {
        let parent = *map.entry(w).or_insert(w);
        if parent == w {
            return w;
        }
        let top = root(map, parent);
        map.insert(w, top);
        top
    }
    for &(w1, w2, _) in &shared {
        let (r1, r2) = (root(&mut group_of, w1), root(&mut group_of, w2));
        if r1 != r2 {
            group_of.insert(r1.max(r2), r1.min(r2));
        }
    }
    let mut groups: BTreeMap<novo_core::WireId, Vec<(novo_core::WireId, novo_core::WireId, f64)>> =
        BTreeMap::new();
    for &(w1, w2, length) in &shared {
        let r = root(&mut group_of, w1);
        groups.entry(r).or_default().push((w1, w2, length));
    }
    for (_, pairs) in groups {
        let mut wires: Vec<novo_core::WireId> =
            pairs.iter().flat_map(|&(a, b, _)| [a, b]).collect();
        wires.sort();
        wires.dedup();
        let at: Vec<AnyId> = wires.iter().map(|&w| w.into()).collect();
        if let [(w1, w2, length)] = pairs[..] {
            let (Some(a), Some(b)) = (project.wire(w1), project.wire(w2)) else {
                continue;
            };
            out.push(Problem::new(
                ProblemKind::WireOverlap,
                at,
                format!(
                    "The wire from {} to {} and the wire from {} to {} share {length:.1} mm of line",
                    cx.endpoint_label(a.from),
                    cx.endpoint_label(a.to),
                    cx.endpoint_label(b.from),
                    cx.endpoint_label(b.to),
                ),
            ));
            continue;
        }
        let longest = pairs.iter().map(|p| p.2).fold(0.0_f64, f64::max);
        out.push(Problem::new(
            ProblemKind::WireOverlap,
            at,
            format!(
                "{} wires run on top of each other, sharing up to {longest:.1} mm of line",
                wires.len()
            ),
        ));
    }
}

/// The stretch of positive length two horizontal or two vertical segments
/// on one line share, ordered low to high.
fn shared_stretch(a1: Point, a2: Point, b1: Point, b2: Point) -> Option<(Point, Point)> {
    let same = |u: f64, v: f64| (u - v).abs() <= EPS;
    if same(a1.y, a2.y) && same(b1.y, b2.y) && same(a1.y, b1.y) {
        let lo = a1.x.min(a2.x).max(b1.x.min(b2.x));
        let hi = a1.x.max(a2.x).min(b1.x.max(b2.x));
        (hi - lo > EPS).then(|| (Point::new(lo, a1.y), Point::new(hi, a1.y)))
    } else if same(a1.x, a2.x) && same(b1.x, b2.x) && same(a1.x, b1.x) {
        let lo = a1.y.min(a2.y).max(b1.y.min(b2.y));
        let hi = a1.y.max(a2.y).min(b1.y.max(b2.y));
        (hi - lo > EPS).then(|| (Point::new(a1.x, lo), Point::new(a1.x, hi)))
    } else {
        None
    }
}
