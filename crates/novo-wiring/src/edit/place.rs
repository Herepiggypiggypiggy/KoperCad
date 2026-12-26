//! Placing devices and symbols.

use super::*;
use crate::catalog::direction;

/// What a placement attaches to, beyond the symbol itself.
#[derive(Debug, Clone, Default)]
pub struct PlaceOptions {
    /// The device a symbol belongs to: the parent of a child symbol (an
    /// auxiliary contact of `-K1`) or the device whose main function is
    /// placed (`coil K1`).
    /// Untyped aspects come from the page's structure. A tag that names no
    /// device yet creates it (scripts); the editor refuses that with a
    /// notice instead.
    pub parent: Option<DeviceTag>,
    /// Terminal strip for terminal symbols; `None` joins the strip the
    /// terminal is drawn next to, else starts a strip with the next free
    /// `-X` number (see [`adjacent_strip`]).
    pub strip: Option<DeviceId>,
    /// Potential of a potential feed; `None` gives the first of `L1`, `L2`,
    /// `L3`, ... that no feed on the page carries yet (see [`next_feed_name`]).
    pub potential: Option<PotentialId>,
    /// Name of an interruption point; `None` gives the next free one.
    pub interruption: Option<String>,
    /// Connect pins that land on wires (on by default; scripts may turn it
    /// off).
    pub auto_connect: bool,
    /// How a new device is numbered.
    pub numbering: Numbering,
    /// A numbered terminal drawn before the first of its strip takes number
    /// 1 and the strip is renumbered after it (the editor sets it; scripts
    /// and examples number by hand).
    pub renumber_before_first: bool,
}

impl PlaceOptions {
    pub fn new() -> Self {
        PlaceOptions {
            auto_connect: true,
            ..PlaceOptions::default()
        }
    }
}

/// Gives the device of a freshly placed main symbol the properties a custom
/// device starts with. A key the device already has is kept, and a symbol
/// that is not the main function of its device (a contact of an existing
/// device) changes nothing.
pub fn apply_device_defaults(
    tx: &mut Tx<'_>,
    symbol: SymbolId,
    defaults: &novo_core::Properties,
) -> Result<()> {
    let Some(SymbolRole::Device { device, main: true }) =
        tx.project().symbol(symbol).map(|s| s.role.clone())
    else {
        return Ok(());
    };
    for (key, value) in defaults {
        let has = tx
            .project()
            .device(device)
            .is_some_and(|d| d.properties.contains_key(key));
        if !has {
            tx.set_property(device, key.clone(), Some(value.clone()))?;
        }
    }
    Ok(())
}

/// The symbol carrying `device`'s main function, if it has one.
pub fn main_symbol(project: &Project, device: DeviceId) -> Option<SymbolId> {
    project
        .symbols_of_device(device)
        .into_iter()
        .find(|s| matches!(s.role, SymbolRole::Device { main: true, .. }))
        .map(|s| s.id)
}

/// A new device for a placed symbol: a plug or socket (function
/// `connector.*`) is a connector, which gives it the Other half field and the
/// plug checks, anything else an ordinary device.
fn add_device_for(
    tx: &mut Tx<'_>,
    symbol: &Symbol,
    tag: DeviceTag,
    description: String,
) -> Result<DeviceId> {
    if symbol.function.starts_with("connector.") {
        tx.add_device_of_kind(tag, description, DeviceKind::Connector)
    } else {
        tx.add_device(tag, description)
    }
}

/// Places a library symbol as a tagged device (or terminal, potential feed,
/// interruption point) with no questions asked, and connects its pins to
/// what they land on. Returns the new symbol.
pub fn place(
    tx: &mut Tx<'_>,
    page: PageId,
    symbol: &Symbol,
    placement: Placement,
    options: &PlaceOptions,
) -> Result<SymbolId> {
    let mut pins = model_pins(symbol);
    let (bridges, pass_through) = model_groups(symbol);
    let mut provisional_feed: Option<String> = None;
    let mut renumber_after: Option<DeviceId> = None;
    let role = match classify(symbol) {
        SymbolClass::Main { letter } => {
            let letter = crate::catalog::letter_for(symbol, tx.project(), letter);
            let device = match &options.parent {
                // `coil K1`: the main function of that device, created when
                // it does not exist yet. A device has one main function, so
                // a second one is refused.
                Some(tag) => {
                    let tag = complete_tag(tx.project(), page, tag);
                    match tx.project().devices_by_tag(&tag).first() {
                        Some(&d) => {
                            if let Some(main) = main_symbol(tx.project(), d) {
                                return Err(ModelError::AlreadyExists(main.into()));
                            }
                            d
                        }
                        None => add_device_for(tx, symbol, tag, symbol.name.clone())?,
                    }
                }
                None => {
                    let at = placement.origin;
                    let tag = new_device_tag_at(tx.project(), page, letter, at, options.numbering);
                    add_device_for(tx, symbol, tag, symbol.name.clone())?
                }
            };
            SymbolRole::Device { device, main: true }
        }
        SymbolClass::Child { letter } => {
            let device = match &options.parent {
                Some(tag) => {
                    let tag = complete_tag(tx.project(), page, tag);
                    match tx.project().devices_by_tag(&tag).first() {
                        Some(&d) => d,
                        None => tx.add_device(tag, "")?,
                    }
                }
                None => {
                    let tag = new_device_tag(tx.project(), page, letter, options.numbering);
                    add_device_for(tx, symbol, tag, symbol.name.clone())?
                }
            };
            let defaults: Vec<&str> = pins.iter().map(|p| p.name.as_str()).collect();
            if let Some(names) = child_pin_names(tx.project(), device, &defaults) {
                for (pin, name) in pins.iter_mut().zip(names) {
                    pin.name = name;
                }
            }
            SymbolRole::Device {
                device,
                main: false,
            }
        }
        SymbolClass::Terminal { kind } => {
            let strip = match options.strip.filter(|s| strip_exists(tx.project(), *s)) {
                Some(s) => s,
                None => strip_for(tx, page, placement.origin)?,
            };
            let levels = bridges.len().max(1);
            let name = next_terminal_name(tx.project(), strip, kind);
            // A numbered terminal drawn before the first one of its strip
            // goes first and the strip is renumbered after it.
            let first = matches!(
                kind,
                TerminalKind::Feedthrough | TerminalKind::Fuse | TerminalKind::Disconnect
            ) && options.renumber_before_first
                && drawn_before_the_strip(tx.project(), page, strip, placement.origin);
            let first_order = tx
                .project()
                .terminals_of_strip(strip)
                .iter()
                .map(|t| t.order)
                .min()
                .map(|o| o - 10);
            let mut terminals = Vec::with_capacity(levels);
            for level in 0..levels {
                let t = tx.add_terminal(strip, name.clone())?;
                tx.update::<Terminal>(t, |t| {
                    t.kind = kind;
                    t.level = u8::try_from(level + 1).unwrap_or(u8::MAX);
                    if let Some(order) = first_order.filter(|_| first) {
                        t.order = order;
                    }
                })?;
                // A block drawn from a saved definition carries it, with the
                // positions of its level, in this same step.
                if let Some(def) = novo_terminals::configurator::def_of_symbol_id(&symbol.id)
                    .filter(|d| tx.project().block_def(*d).is_some())
                    && let Some(d) = tx.project().block_def(def)
                {
                    let positions = novo_terminals::configurator::positions_of_level(&d, level);
                    tx.set_terminal_block(t, Some(def), positions)?;
                }
                terminals.push(t);
            }
            renumber_after = first.then_some(strip);
            SymbolRole::Terminal { terminals }
        }
        SymbolClass::PotentialFeed => {
            let potential = match options.potential {
                Some(p) if tx.project().potential(p).is_some() => p,
                // The earth feed is PE, not the next line conductor.
                _ if symbol.id.ends_with("/potential_feed_pe") => {
                    find_or_add_potential(tx, "PE", PotentialKind::ProtectiveEarth, None)?
                }
                // A fresh name for now; what the feed is attached to decides
                // later (see `feed_name`).
                _ => {
                    let name = next_feed_name(tx.project(), page);
                    let id = find_or_add_potential(tx, &name, PotentialKind::Line, None)?;
                    provisional_feed = Some(name);
                    id
                }
            };
            SymbolRole::PotentialFeed { potential }
        }
        SymbolClass::Interruption => SymbolRole::Interruption {
            name: options
                .interruption
                .clone()
                .unwrap_or_else(|| next_interruption_name(tx.project())),
        },
        SymbolClass::Plain => SymbolRole::Unassigned,
    };
    let key = novo_core::SymbolKey(symbol.id.clone());
    let id = tx.insert(|id| SymbolInstance {
        id,
        page,
        symbol: key,
        placement,
        role,
        pins,
        bridges,
        pass_through,
        feeds: Vec::new(),
        properties: Default::default(),
    })?;
    if let Some(strip) = renumber_after {
        novo_terminals::renumber(tx, strip)?;
    }
    // An earth symbol is the protective earth potential on its net.
    if matches!(symbol.function.as_str(), "earth" | "earth.pe") {
        let pe = find_or_add_potential(tx, "PE", PotentialKind::ProtectiveEarth, None)?;
        tx.set_pin_feed(id, 0, Some(pe))?;
    }
    // A drive, power supply or transformer defines the potentials of its
    // outputs (`sources`).
    crate::sources::declare(tx, id, symbol)?;
    if options.auto_connect {
        auto_connect(tx, id)?;
    } else {
        // Whatever the preference, a pin on an open wire end is that wire's end.
        join_coincident(tx, page)?;
    }
    if let Some(name) = provisional_feed {
        feed_name::mark(tx, id, &name)?;
        feed_name::retarget(tx, page)?;
    }
    Ok(id)
}

/// How near (mm) a free pin must be to the spot a potential feed is dropped on for the feed to
/// be lifted onto it.
const FEED_REACH_MM: f64 = 6.0;

/// A potential feed dropped on (or beside) a free pin of a device is moved so its own pin lands
/// exactly on that pin, and the two connect. Dropped "on" the pin the way a learner reads
/// "just above the pin", the feed used to sit on the device with its pin inside it: it looked
/// connected, was not, and "Show where it goes" lit nothing (B5-13). Every other symbol, and a
/// feed with no free pin in reach, keeps its placement.
pub fn feed_onto_pin(
    project: &Project,
    page: PageId,
    symbol: &Symbol,
    placement: Placement,
) -> Placement {
    if !matches!(classify(symbol), SymbolClass::PotentialFeed) {
        return placement;
    }
    let Some(c) = symbol.connections.first() else {
        return placement;
    };
    let own = placement.apply(Point::new(c.at[0], c.at[1]));
    let mut best: Option<(f64, Point, Option<Direction>)> = None;
    for &s in &project.page_contents(page).symbols {
        let Some(sym) = project.symbol(s) else {
            continue;
        };
        if matches!(sym.role, SymbolRole::PotentialFeed { .. }) {
            continue;
        }
        for i in 0..sym.pins.len() as u16 {
            let Some(q) = sym.pin_position(i) else {
                continue;
            };
            if !is_free(project, Endpoint::pin(s, i)) {
                continue;
            }
            // A feed drawn with its own pin already on the pin is on it, however far its
            // origin is (a feed dropped just above a coil's lower pin).
            let d = if q.approx_eq(own, 1e-3) {
                0.0
            } else {
                (q.x - placement.origin.x).hypot(q.y - placement.origin.y)
            };
            if d <= FEED_REACH_MM && best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, q, sym.pin_direction(i)));
            }
        }
    }
    let Some((_, q, pin_dir)) = best else {
        return feed_onto_wire(project, page, c, placement);
    };
    // The feed's wire leaves it the same way as the wire leaves the pin: its arrow would lie on
    // the device (under a coil, L8-08). Unless the user turned it, it goes on the other side.
    let turned = Placement {
        rotation: Rotation::R180,
        ..placement
    };
    let placement = if placement.rotation == Rotation::R0
        && pin_dir == Some(placement.apply_direction(direction(c.dir)))
    {
        turned
    } else {
        placement
    };
    let own = placement.apply(Point::new(c.at[0], c.at[1]));
    // The turned feed's pin moved: bring it back to the pin.
    if q.approx_eq(own, 1e-3) {
        return placement;
    }
    Placement {
        origin: Point::new(
            placement.origin.x + q.x - own.x,
            placement.origin.y + q.y - own.y,
        ),
        ..placement
    }
}

/// The symbol to place for `symbol` dropped at `placement`: a one-ended terminal dropped in
/// the middle of a wire that runs along it is its feed-through form. One-ended, both halves of
/// the wire ended on the same side of the terminal: it looked in series, the strip read "end
/// (internal side)" and the field cable had nowhere to land (PW-A-034). Anything else, and a
/// one-ended terminal at the end of a wire or across it, stays as picked.
pub fn through_form<'a>(
    project: &Project,
    catalog: &'a crate::catalog::Catalog,
    page: PageId,
    symbol: &'a Symbol,
    placement: Placement,
) -> &'a Symbol {
    if symbol.connections.len() != 1 || !symbol.id.contains("/terminals/terminal") {
        return symbol;
    }
    let Some(through) = catalog.get(&symbol.id.replacen("_end", "", 1)) else {
        return symbol;
    };
    let c = &symbol.connections[0];
    let at = placement.apply(Point::new(c.at[0], c.at[1]));
    let axis = placement.apply_direction(direction(c.dir)).vector();
    let inside = wires_through(project, page, at)
        .into_iter()
        .any(|(w, seg)| {
            let Some(points) = wire_points(project, w) else {
                return false;
            };
            let (a, b) = (points[seg], points[seg + 1]);
            let along = ((b.x - a.x) * axis.y - (b.y - a.y) * axis.x).abs() < EPS;
            along && !at.approx_eq(points[0], EPS) && !at.approx_eq(points[points.len() - 1], EPS)
        });
    if inside && through.connections.len() == 2 {
        through
    } else {
        symbol
    }
}

/// With no free pin in reach: a feed clicked on (or beside) a wire that runs across its own
/// connection direction is moved so its pin lies on that wire, and placing it then taps the
/// wire. Left at the click, the pin hung 8 mm past the wire: the feed looked connected and was
/// not (PW-A-036). A wire along the connection direction needs no move.
fn feed_onto_wire(
    project: &Project,
    page: PageId,
    c: &novo_symbols::Connection,
    placement: Placement,
) -> Placement {
    let own = placement.apply(Point::new(c.at[0], c.at[1]));
    let axis = placement.apply_direction(direction(c.dir)).vector();
    let at = placement.origin;
    let mut best: Option<(f64, Point)> = None;
    for &w in &project.page_contents(page).wires {
        let Some(points) = wire_points(project, w) else {
            continue;
        };
        for seg in points.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            if (dx * axis.x + dy * axis.y).abs() > EPS || dx.hypot(dy) < EPS {
                continue;
            }
            // The point of the segment beside the feed's pin, and how far the click is from it.
            let t =
                (((own.x - a.x) * dx + (own.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let foot = Point::new(a.x + t * dx, a.y + t * dy);
            // Already on a wire: leave the feed where it was put.
            if foot.approx_eq(own, 1e-3) {
                return placement;
            }
            let d = (foot.x - at.x).hypot(foot.y - at.y);
            if d <= FEED_REACH_MM && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, foot));
            }
        }
    }
    let Some((_, foot)) = best else {
        return placement;
    };
    Placement {
        origin: Point::new(at.x + foot.x - own.x, at.y + foot.y - own.y),
        ..placement
    }
}

/// The name a new potential feed gets: the first of `L1`, `L2`, `L3`, ...
/// that no potential in the project carries yet, so a row of feeds reads
/// L1, L2, L3 and a new feed never joins an existing conductor by its name.
/// (`page` is kept for the callers; the rule is the project's.)
/// (Same rule as `novo_workflow::insert::next_feed_name`.)
pub fn next_feed_name(project: &Project, _page: PageId) -> String {
    let taken: Vec<&str> = project.potentials().map(|p| p.name.as_str()).collect();
    (1u32..)
        .map(|n| format!("L{n}"))
        .find(|name| !taken.iter().any(|t| t.eq_ignore_ascii_case(name)))
        .expect("an unbounded range has a free name")
}
