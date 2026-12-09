//! Transformer taps: the winding ends a single-phase transformer has, with
//! the voltage at each, edited per device.
//!
//! The library symbols (`transformer_1ph_coil*`) draw a fixed set of pins.
//! A real transformer has the taps its nameplate says, so the taps are data
//! of the device and the placed symbol follows: pins and artwork are written
//! to the instance (the way an imported drawing travels, `novo_symbols::drawn`),
//! the pin names print on the sheet and every tap that is a secondary output
//! defines a potential of its own (see `sources`).
//!
//! Model, one winding on each side:
//!
//! - Primary: the common end `1.1`, the nominal end `1.2` and any number of
//!   taps, each with the voltage between it and `1.1`. Primary taps are
//!   inputs: what is wired to them is the supply.
//! - Secondary: `L-` the reference end (0 V), `L+` the full voltage
//!   (`secondary_voltage_v`) and any number of taps between, each with the
//!   voltage between it and `L-`. With a centre tap `M` is half way and is
//!   the 0 V reference instead (`L+` and `L-` carry half the voltage each).
//! - A screen between the windings, optionally brought out as `PE`.
//!
//! Tap names are plain numbers (`115`, `2.3`): the designation printed on the
//! nameplate. A tap keeps its pin when it is renamed; a pin that has a wire
//! cannot be removed.
//!
//! Stored on the device as `taps.primary` and `taps.secondary` (`name=volts`
//! separated by commas, voltage optional), `taps.centre`, `taps.screen` and
//! `taps.pe`.

use std::borrow::Cow;
use std::collections::BTreeMap;

use novo_core::{
    DeviceId, Direction, Endpoint, Pin, Point, Project, Result, SymbolId, SymbolInstance,
    SymbolRole, Tx, Value,
};
use novo_symbols::Symbol;
use novo_symbols::drawn::{self, ART_PROPERTY};
use novo_symbols::{Align, Connection, Direction as SymDir, Graphic, Stroke};

/// Device property: primary taps (`name=volts,...`).
pub const PRIMARY: &str = "taps.primary";
/// Device property: secondary taps between `L+` and `L-`.
pub const SECONDARY: &str = "taps.secondary";
/// Device property: the secondary has a centre tap `M`.
pub const CENTRE: &str = "taps.centre";
/// Device property: a screen between the windings.
pub const SCREEN: &str = "taps.screen";
/// Device property: the screen has a `PE` pin.
pub const PE: &str = "taps.pe";
/// Instance property: where the tag is printed, `x y align` (`l`, `c`, `r`).
pub const TAG_PROPERTY: &str = "art.tag";

/// Most taps on one side.
pub const MAX_TAPS: usize = 8;
/// The primary common end.
pub const COMMON: &str = "1.1";
/// The primary nominal end; the voltage the transformer is built for.
pub const NOMINAL: &str = "1.2";

/// One tap of a winding.
#[derive(Debug, Clone, PartialEq)]
pub struct Tap {
    /// The designation printed at the pin.
    pub name: String,
    /// Volts between this tap and the winding's reference end.
    pub voltage: Option<f64>,
    /// The name the pin has now, so a rename keeps its wires.
    pub was: Option<String>,
}

impl Tap {
    pub fn new(name: &str, voltage: Option<f64>) -> Tap {
        Tap {
            name: name.to_owned(),
            voltage,
            was: None,
        }
    }

    fn existing(name: &str, voltage: Option<f64>) -> Tap {
        Tap {
            name: name.to_owned(),
            voltage,
            was: Some(name.to_owned()),
        }
    }
}

/// The taps of one transformer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Taps {
    /// Primary pins after `1.1`, including `1.2`.
    pub primary: Vec<Tap>,
    /// Secondary taps between `L+` and `L-`.
    pub secondary: Vec<Tap>,
    pub centre: bool,
    pub screen: bool,
    pub pe: bool,
}

/// Why a set of taps is refused.
#[derive(Debug, Clone, PartialEq)]
pub enum TapError {
    /// The name is not a plain number of at most six characters.
    Name(String),
    /// The name is used twice, or is one of the fixed pins.
    Duplicate(String),
    /// A voltage that is not a positive number.
    Voltage(String),
    /// More than [`MAX_TAPS`] on one side.
    TooMany,
    /// The nominal end `1.2` was taken away.
    NoNominal,
    /// A pin that is wired cannot be removed.
    InUse(String),
}

impl std::fmt::Display for TapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TapError::Name(n) => write!(f, "'{n}' is not a tap name (a number such as 115)"),
            TapError::Duplicate(n) => write!(f, "'{n}' is already a pin"),
            TapError::Voltage(n) => write!(f, "tap {n}: the voltage must be above 0"),
            TapError::TooMany => write!(f, "at most {MAX_TAPS} taps on a side"),
            TapError::NoNominal => write!(f, "the primary needs {NOMINAL}"),
            TapError::InUse(n) => write!(f, "tap {n} has a wire; remove the wire first"),
        }
    }
}

impl std::error::Error for TapError {}

fn fixed(name: &str) -> bool {
    matches!(name, "1.1" | "L+" | "L-" | "M" | "PE")
}

/// Whether `name` is a plain number: digits with at most one dot in the
/// middle, six characters at most.
pub fn valid_name(name: &str) -> bool {
    let n = name.len();
    if n == 0 || n > 6 || !name.as_bytes()[0].is_ascii_digit() {
        return false;
    }
    let dots = name.bytes().filter(|b| *b == b'.').count();
    dots <= 1 && !name.ends_with('.') && name.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

fn text_of(v: Option<&Value>) -> &str {
    match v {
        Some(Value::Text(t)) => t,
        _ => "",
    }
}

fn parse_list(text: &str) -> Vec<(String, Option<f64>)> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|item| match item.split_once('=') {
            Some((n, v)) => (
                n.trim().to_owned(),
                v.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
            ),
            None => (item.to_owned(), None),
        })
        .collect()
}

fn write_list(taps: &[Tap]) -> String {
    taps.iter()
        .map(|t| match t.voltage {
            Some(v) => format!("{}={}", t.name, v),
            None => t.name.clone(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn bool_of(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Bool(true)))
}

fn sort_by_voltage(taps: &mut [Tap], descending: bool) {
    taps.sort_by(|a, b| {
        let key = |t: &Tap| t.voltage.unwrap_or(f64::INFINITY);
        let o = key(a).total_cmp(&key(b));
        let o = if descending { o.reverse() } else { o };
        // No voltage: after the others whatever the direction.
        match (a.voltage, b.voltage) {
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            _ => o,
        }
    });
}

impl Taps {
    /// The taps a device has: what it states, else what the library symbol
    /// of its transformer draws (pins that leave upwards belong to the
    /// primary).
    pub fn of_device(project: &Project, device: DeviceId, symbol: &Symbol) -> Taps {
        let props = project.device(device).map(|d| &d.properties);
        let stated = props.is_some_and(|p| p.contains_key(PRIMARY) || p.contains_key(SECONDARY));
        if stated {
            let props = props.expect("checked");
            let mut t = Taps {
                primary: parse_list(text_of(props.get(PRIMARY)))
                    .into_iter()
                    .map(|(n, v)| Tap::existing(&n, v))
                    .collect(),
                secondary: parse_list(text_of(props.get(SECONDARY)))
                    .into_iter()
                    .map(|(n, v)| Tap::existing(&n, v))
                    .collect(),
                centre: bool_of(props.get(CENTRE)),
                screen: bool_of(props.get(SCREEN)),
                pe: bool_of(props.get(PE)),
            };
            t.normalise();
            return t;
        }
        let mut t = Taps::from_symbol(symbol);
        t.normalise();
        t
    }

    /// The taps of a device read from the pins its placed transformer symbol
    /// has (no library needed): what it states, else what the pins say.
    /// `None` when the device has no single-phase transformer symbol.
    pub fn of_placed(project: &Project, device: DeviceId) -> Option<Taps> {
        let inst = project.symbols().find(|s| {
            s.device() == Some(device)
                && s.symbol.0.contains("/transformers/transformer_1ph")
                && !s.pins.is_empty()
        })?;
        let props = &project.device(device)?.properties;
        let mut t = if props.contains_key(PRIMARY) || props.contains_key(SECONDARY) {
            Taps {
                primary: parse_list(text_of(props.get(PRIMARY)))
                    .into_iter()
                    .map(|(n, v)| Tap::existing(&n, v))
                    .collect(),
                secondary: parse_list(text_of(props.get(SECONDARY)))
                    .into_iter()
                    .map(|(n, v)| Tap::existing(&n, v))
                    .collect(),
                centre: bool_of(props.get(CENTRE)),
                screen: bool_of(props.get(SCREEN)),
                pe: bool_of(props.get(PE)),
            }
        } else {
            let mut t = Taps::default();
            for p in &inst.pins {
                match p.name.as_str() {
                    "1.1" | "L+" | "L-" => {}
                    "M" => t.centre = true,
                    "PE" => {
                        t.pe = true;
                        t.screen = true;
                    }
                    n if n == NOMINAL || valid_name(n) => {
                        let tap = Tap::existing(n, default_voltage(n));
                        if p.direction == Some(Direction::Up) {
                            t.primary.push(tap);
                        } else {
                            t.secondary.push(tap);
                        }
                    }
                    _ => {}
                }
            }
            t
        };
        t.normalise();
        Some(t)
    }

    /// The first free tap name for a new tap: `1.3`, `1.4`, ... on the
    /// primary, `2.1`, `2.2`, ... on the secondary.
    pub fn next_name(&self, primary: bool) -> String {
        let prefix = if primary { "1" } else { "2" };
        let first = if primary { 3 } else { 1 };
        (first..)
            .map(|n| format!("{prefix}.{n}"))
            .find(|name| {
                !fixed(name)
                    && name != NOMINAL
                    && !self
                        .primary
                        .iter()
                        .chain(&self.secondary)
                        .any(|t| &t.name == name)
            })
            .unwrap_or_default()
    }

    /// The taps a library symbol draws.
    pub fn from_symbol(symbol: &Symbol) -> Taps {
        let mut t = Taps::default();
        for c in &symbol.connections {
            let name = c.id.as_str();
            match name {
                "1.1" | "L+" | "L-" => {}
                "M" => t.centre = true,
                "PE" => {
                    t.pe = true;
                    t.screen = true;
                }
                _ if !valid_name(name) && name != NOMINAL => {}
                _ => {
                    let v = default_voltage(name);
                    if c.dir == SymDir::Up {
                        t.primary.push(Tap::existing(name, v));
                    } else {
                        t.secondary.push(Tap::existing(name, v));
                    }
                }
            }
        }
        if symbol.graphics.iter().any(|g| {
            matches!(
                g,
                Graphic::Line {
                    stroke: Stroke::Dashed,
                    ..
                }
            )
        }) {
            t.screen = true;
        }
        t
    }

    /// Sorts the taps along their windings and makes sure `1.2` is there.
    pub fn normalise(&mut self) {
        if !self.primary.iter().any(|t| t.name == NOMINAL) {
            self.primary.push(Tap::existing(NOMINAL, None));
        }
        sort_by_voltage(&mut self.primary, false);
        sort_by_voltage(&mut self.secondary, true);
        if self.pe {
            self.screen = true;
        }
    }

    /// Whether the taps can be drawn: names, voltages and counts.
    pub fn validate(&self) -> std::result::Result<(), TapError> {
        if self.primary.len() > MAX_TAPS + 1 || self.secondary.len() > MAX_TAPS {
            return Err(TapError::TooMany);
        }
        if !self.primary.iter().any(|t| t.name == NOMINAL) {
            return Err(TapError::NoNominal);
        }
        let mut seen: Vec<&str> = Vec::new();
        for t in self.primary.iter().chain(&self.secondary) {
            let primary_end = t.name == NOMINAL && self.primary.iter().any(|p| std::ptr::eq(p, t));
            if !primary_end && (!valid_name(&t.name) || fixed(&t.name)) {
                return Err(if fixed(&t.name) {
                    TapError::Duplicate(t.name.clone())
                } else {
                    TapError::Name(t.name.clone())
                });
            }
            if seen.contains(&t.name.as_str()) {
                return Err(TapError::Duplicate(t.name.clone()));
            }
            seen.push(&t.name);
            if t.voltage.is_some_and(|v| v <= 0.0 || !v.is_finite()) {
                return Err(TapError::Voltage(t.name.clone()));
            }
        }
        Ok(())
    }

    /// Pin names in drawing order: primary left to right, then the
    /// secondary, then `PE`.
    pub fn pin_names(&self) -> Vec<String> {
        self.layout().pins.iter().map(|p| p.name.clone()).collect()
    }

    /// The secondary taps as potentials need them: name and voltage to the
    /// reference end.
    pub fn secondary_outputs(&self) -> &[Tap] {
        &self.secondary
    }

    /// The drawing: pins and artwork in symbol coordinates (millimetres).
    pub fn layout(&self) -> Layout {
        let mut t = self.clone();
        t.normalise();
        let np = 1 + t.primary.len();
        let ns = 2 + t.secondary.len() + usize::from(t.centre);
        let span = |n: usize| (8 * (n - 1)).max(16);
        let (sp, ss) = (span(np), span(ns));
        let width = sp.max(ss);
        let off = |s: usize| ((width - s) / 16 * 8) as f64;
        let (op, os) = (off(sp), off(ss));
        let place =
            |o: f64, s: usize, n: usize, i: usize| o + (s as f64) * i as f64 / (n - 1) as f64;

        let mut pins = Vec::new();
        let mut names: Vec<&str> = vec![COMMON];
        names.extend(t.primary.iter().map(|p| p.name.as_str()));
        for (i, n) in names.iter().enumerate() {
            pins.push(LayoutPin::new(n, place(op, sp, np, i), 0.0, Direction::Up));
        }
        let mut sec: Vec<&str> = vec!["L+"];
        let mid = t.secondary.len().div_ceil(2);
        for (i, tap) in t.secondary.iter().enumerate() {
            if t.centre && i == mid {
                sec.push("M");
            }
            sec.push(&tap.name);
        }
        if t.centre && mid >= t.secondary.len() {
            sec.push("M");
        }
        sec.push("L-");
        for (i, n) in sec.iter().enumerate() {
            pins.push(LayoutPin::new(
                n,
                place(os, ss, ns, i),
                40.0,
                Direction::Down,
            ));
        }
        let wmax = width as f64;
        let pe_x = wmax + 8.0;
        if t.pe {
            pins.push(LayoutPin::new("PE", pe_x, 20.0, Direction::Right));
        }

        let mut g = Vec::new();
        let arcs = |x0: f64, s: usize, y: f64, top: bool, g: &mut Vec<Graphic>| {
            for k in 0..s / 4 {
                g.push(Graphic::Arc {
                    center: [x0 + 2.0 + 4.0 * k as f64, y],
                    r: 2.0,
                    start: if top { 180.0 } else { 0.0 },
                    end: if top { 360.0 } else { 180.0 },
                    stroke: Stroke::Solid,
                });
            }
        };
        for p in pins.iter().filter(|p| p.y == 0.0) {
            g.push(line([p.x, 0.0], [p.x, 12.0]));
        }
        arcs(op, sp, 12.0, true, &mut g);
        for p in pins.iter().filter(|p| p.y == 40.0) {
            g.push(line([p.x, 40.0], [p.x, 28.0]));
        }
        arcs(os, ss, 28.0, false, &mut g);
        if t.screen {
            let end = if t.pe { pe_x } else { wmax };
            g.push(Graphic::Line {
                from: [0.0, 20.0],
                to: [end, 20.0],
                stroke: Stroke::Dashed,
            });
        }
        Layout {
            pins,
            graphics: g,
            tag: [-3.0, 20.0],
        }
    }
}

fn line(from: [f64; 2], to: [f64; 2]) -> Graphic {
    Graphic::Line {
        from,
        to,
        stroke: Stroke::Solid,
    }
}

/// A tap name that reads as a voltage (`380`, `115`) is that voltage until
/// the user says otherwise; `1.2` and names like `2.3` are not.
fn default_voltage(name: &str) -> Option<f64> {
    let v: f64 = name.parse().ok()?;
    (name.bytes().all(|b| b.is_ascii_digit()) && v >= 12.0).then_some(v)
}

/// A pin of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPin {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub dir: Direction,
}

impl LayoutPin {
    fn new(name: &str, x: f64, y: f64, dir: Direction) -> LayoutPin {
        LayoutPin {
            name: name.to_owned(),
            x,
            y,
            dir,
        }
    }
}

/// Pins and artwork of a tapped transformer.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub pins: Vec<LayoutPin>,
    pub graphics: Vec<Graphic>,
    pub tag: [f64; 2],
}

/// The library symbol with the instance's own pins, so everything that
/// finds a pin by its designation (`sources`) sees the pins the sheet has.
/// The symbol itself when the instance has none of its own.
pub fn effective<'a>(base: &'a Symbol, inst: &SymbolInstance) -> Cow<'a, Symbol> {
    if !base.function.starts_with("transformer.1ph")
        || !inst.properties.contains_key(ART_PROPERTY)
        || inst.pins.is_empty()
    {
        return Cow::Borrowed(base);
    }
    let same = inst.pins.len() == base.connections.len()
        && inst
            .pins
            .iter()
            .zip(&base.connections)
            .all(|(p, c)| p.name == c.id);
    if same {
        return Cow::Borrowed(base);
    }
    let mut s = base.clone();
    s.connections = inst
        .pins
        .iter()
        .map(|p| Connection {
            id: p.name.clone(),
            at: [p.offset.x, p.offset.y],
            dir: p.direction.map_or(SymDir::Down, sym_dir),
            role: (p.name == "PE").then(|| "pe".to_owned()),
            optional: p.optional,
        })
        .collect();
    Cow::Owned(s)
}

fn sym_dir(d: Direction) -> SymDir {
    match d {
        Direction::Up => SymDir::Up,
        Direction::Down => SymDir::Down,
        Direction::Left => SymDir::Left,
        Direction::Right => SymDir::Right,
    }
}

/// What [`apply`] did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    /// Placed symbols redrawn.
    pub symbols: usize,
}

/// Which pins of the instance have a wire.
fn wired(project: &Project, symbol: SymbolId) -> BTreeMap<u16, usize> {
    let mut out = BTreeMap::new();
    for w in project.wires() {
        for e in w.ends() {
            if let Endpoint::Pin { symbol: s, pin } = e
                && s == symbol
            {
                *out.entry(pin).or_insert(0) += 1;
            }
        }
    }
    out
}

fn remap(list: &mut Vec<Vec<u16>>, map: &BTreeMap<u16, u16>) {
    for g in list.iter_mut() {
        *g = g.iter().filter_map(|p| map.get(p).copied()).collect();
    }
    list.retain(|g| g.len() > 1);
}

/// Saves `taps` on the device and redraws every transformer symbol of it:
/// the pins by name (a renamed tap keeps its pin, wires and potential), new
/// pins at the end of the pin list when they have no predecessor, the
/// artwork and the tag position. Source potentials follow with
/// `sources::refresh`. Refuses (`InUse`) to remove a pin that has a wire.
pub fn apply(tx: &mut Tx<'_>, device: DeviceId, taps: &Taps) -> Result<Applied> {
    let mut taps = taps.clone();
    taps.normalise();
    taps.validate()
        .map_err(|e| novo_core::ModelError::Format(e.to_string()))?;
    let layout = taps.layout();
    // Rename map: pin name now -> pin name wanted.
    let renames: BTreeMap<String, String> = taps
        .primary
        .iter()
        .chain(&taps.secondary)
        .filter_map(|t| t.was.as_ref().map(|w| (w.clone(), t.name.clone())))
        .collect();

    let symbols: Vec<SymbolId> = tx
        .project()
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::Device { device: d, .. } if d == device))
        .filter(|s| !s.pins.is_empty())
        .map(|s| s.id)
        .collect();
    let mut done = 0;
    for id in symbols {
        let Some(inst) = tx.project().symbol(id).cloned() else {
            continue;
        };
        if !inst.pins.iter().any(|p| p.name == COMMON) && !inst.pins.iter().any(|p| p.name == "L+")
        {
            continue;
        }
        let wires = wired(tx.project(), id);
        // Where each old pin goes.
        let wanted: Vec<&str> = layout.pins.iter().map(|p| p.name.as_str()).collect();
        let mut map: BTreeMap<u16, u16> = BTreeMap::new();
        for (old, pin) in inst.pins.iter().enumerate() {
            let target = renames.get(&pin.name).map(String::as_str).or_else(|| {
                // Fixed pins (1.1, L+, L-, M, PE) keep their names.
                wanted
                    .contains(&pin.name.as_str())
                    .then_some(pin.name.as_str())
            });
            let new = target.and_then(|n| wanted.iter().position(|w| *w == n));
            match (new, u16::try_from(old)) {
                (Some(n), Ok(o)) => {
                    map.insert(o, u16::try_from(n).unwrap_or(u16::MAX));
                }
                (None, Ok(o)) if wires.contains_key(&o) => {
                    return Err(novo_core::ModelError::Format(
                        TapError::InUse(pin.name.clone()).to_string(),
                    ));
                }
                _ => {}
            }
        }
        let pins: Vec<Pin> = layout
            .pins
            .iter()
            .map(|p| Pin::new(p.name.clone(), p.x, p.y).with_direction(p.dir))
            .collect();
        // A source potential is owned by the pin it leaves on: when the pin
        // moves, the owner key follows, so the potential keeps following its
        // device.
        let moved: Vec<(novo_core::PotentialId, String)> = inst
            .feeds
            .iter()
            .filter_map(|f| {
                let new = *map.get(&f.pin)?;
                (new != f.pin).then(|| (f.potential, crate::sources::owner_key(id, new)))
            })
            .filter(|(pot, _)| {
                tx.project().potential(*pot).is_some_and(|p| {
                    matches!(
                        p.properties.get(crate::sources::OWNER),
                        Some(Value::Text(k)) if inst.feeds.iter().any(|f| f.potential == *pot
                            && *k == crate::sources::owner_key(id, f.pin))
                    )
                })
            })
            .collect();
        let art = drawn::encode(&layout.graphics);
        let tag = format!("{} {} r", layout.tag[0], layout.tag[1]);
        // The feeds that survive follow their pins.
        tx.update::<SymbolInstance>(id, |s| {
            s.pins = pins;
            s.feeds = s
                .feeds
                .iter()
                .filter_map(|f| {
                    map.get(&f.pin).map(|&p| novo_core::PinFeed {
                        pin: p,
                        potential: f.potential,
                    })
                })
                .collect();
            s.feeds.sort();
            remap(&mut s.bridges, &map);
            remap(&mut s.pass_through, &map);
            s.properties
                .insert(ART_PROPERTY.to_owned(), Value::from(art.as_str()));
            s.properties
                .insert(TAG_PROPERTY.to_owned(), Value::from(tag.as_str()));
        })?;
        for (pot, key) in moved {
            tx.set_property(pot, crate::sources::OWNER, Some(Value::from(key.as_str())))?;
        }
        let moves: Vec<(novo_core::WireId, Endpoint, Endpoint)> = tx
            .project()
            .wires()
            .filter(|w| {
                w.ends()
                    .iter()
                    .any(|e| matches!(e, Endpoint::Pin { symbol, .. } if *symbol == id))
            })
            .map(|w| (w.id, w.from, w.to))
            .collect();
        for (wid, from, to) in moves {
            let fix = |e: Endpoint| match e {
                Endpoint::Pin { symbol, pin } if symbol == id => Endpoint::Pin {
                    symbol,
                    pin: map.get(&pin).copied().unwrap_or(pin),
                },
                other => other,
            };
            let (nf, nt) = (fix(from), fix(to));
            if nf != from || nt != to {
                tx.update::<novo_core::Wire>(wid, |w| {
                    w.from = nf;
                    w.to = nt;
                })?;
            }
        }
        done += 1;
    }

    let set =
        |tx: &mut Tx<'_>, key: &str, value: Option<Value>| tx.set_property(device, key, value);
    set(
        tx,
        PRIMARY,
        Some(Value::from(write_list(&taps.primary).as_str())),
    )?;
    set(
        tx,
        SECONDARY,
        Some(Value::from(write_list(&taps.secondary).as_str())),
    )?;
    set(tx, CENTRE, taps.centre.then(|| Value::from(true)))?;
    set(tx, SCREEN, taps.screen.then(|| Value::from(true)))?;
    set(tx, PE, taps.pe.then(|| Value::from(true)))?;
    Ok(Applied { symbols: done })
}

/// A primary tap the supply is wired to.
#[derive(Debug, Clone, PartialEq)]
pub struct Fed {
    /// The pin name of the tap (`1.2`, `380`).
    pub tap: String,
    /// The voltage the tap is rated for, when stated.
    pub rated: Option<f64>,
    /// The nominal voltage between `1.1` and the tap, from the potentials
    /// on those nets.
    pub applied: f64,
}

/// A name that ends in a digit reads as a phase (`L1`, `L3`); a source output
/// (`-T1:115`) never does.
fn phase_named(name: &str) -> bool {
    !name.contains(':') && name.chars().any(|c| c.is_ascii_digit())
}

/// The nominal voltage between two nets from the potentials they carry:
/// line to line for two lines, line to neutral for a line and a neutral or
/// earth (the line voltage over root three in a three-phase system), the
/// supply voltage for DC. `None` while a net carries no potential with a
/// voltage.
pub fn nominal_between(
    project: &Project,
    netlist: &novo_core::Netlist,
    a: novo_core::NetId,
    b: novo_core::NetId,
) -> Option<f64> {
    use novo_core::PotentialKind::Line;
    let pot = |n: novo_core::NetId| {
        let net = netlist.net(n);
        net.potentials
            .iter()
            .chain(net.reachable.iter())
            .find_map(|&p| project.potential(p).map(|p| (p.kind, p.voltage)))
    };
    let three_phase = project
        .potentials()
        .filter(|p| p.kind == Line && phase_named(&p.name))
        .count()
        >= 2;
    let ((ka, va), (kb, vb)) = (pot(a)?, pot(b)?);
    let to_neutral = |v: Option<f64>| v.map(|v| if three_phase { v / 3f64.sqrt() } else { v });
    match (ka, kb) {
        (Line, Line) => va.or(vb),
        (Line, _) => to_neutral(va),
        (_, Line) => to_neutral(vb),
        _ => va.or(vb),
    }
}

/// The primary taps of a single-phase transformer symbol that the supply is
/// wired to: those whose net carries a voltage against the net of `1.1`.
pub fn fed_taps(
    project: &Project,
    netlist: &novo_core::Netlist,
    inst: &SymbolInstance,
) -> Vec<Fed> {
    let Some(device) = inst.device() else {
        return Vec::new();
    };
    let Some(taps) = Taps::of_placed(project, device) else {
        return Vec::new();
    };
    let net = |name: &str| {
        let pin = inst.pins.iter().position(|p| p.name == name)?;
        netlist.net_of(Endpoint::pin(inst.id, u16::try_from(pin).ok()?))
    };
    let Some(common) = net(COMMON) else {
        return Vec::new();
    };
    taps.primary
        .iter()
        .filter_map(|t| {
            let applied = nominal_between(project, netlist, common, net(&t.name)?)?;
            (applied > 0.0).then(|| Fed {
                tap: t.name.clone(),
                rated: t.voltage,
                applied,
            })
        })
        .collect()
}

/// Where the tag of an instance with its own drawing goes.
pub fn tag_position(inst: &SymbolInstance) -> Option<(Point, Align)> {
    let Some(Value::Text(t)) = inst.properties.get(TAG_PROPERTY) else {
        return None;
    };
    let mut it = t.split_whitespace();
    let x: f64 = it.next()?.parse().ok()?;
    let y: f64 = it.next()?.parse().ok()?;
    let a = match it.next()? {
        "l" => Align::Left,
        "c" => Align::Center,
        _ => Align::Right,
    };
    Some((Point::new(x, y), a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taps(primary: &[(&str, f64)], secondary: &[(&str, f64)]) -> Taps {
        let mk = |l: &[(&str, f64)]| l.iter().map(|(n, v)| Tap::new(n, Some(*v))).collect();
        Taps {
            primary: mk(primary),
            secondary: mk(secondary),
            ..Taps::default()
        }
    }

    #[test]
    fn names_are_plain_numbers() {
        for ok in ["115", "2.3", "400", "1"] {
            assert!(valid_name(ok), "{ok}");
        }
        for bad in ["", "L+", "x1", "1.", ".5", "1.2.3", "1234567", "1 5"] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn taps_sit_along_the_winding_by_voltage() {
        let mut t = taps(
            &[("380", 380.0), ("1.2", 400.0), ("415", 415.0)],
            &[("24", 24.0), ("48", 48.0)],
        );
        t.normalise();
        assert_eq!(
            t.pin_names(),
            ["1.1", "380", "1.2", "415", "L+", "48", "24", "L-"]
        );
    }

    #[test]
    fn every_pin_is_on_the_8_mm_grid_and_ends_on_an_arc() {
        for n in 0..=6 {
            let mut t = taps(&[], &[]);
            for i in 0..n {
                t.secondary
                    .push(Tap::new(&format!("2.{}", i + 1), Some(10.0 + f64::from(i))));
                t.primary.push(Tap::new(&format!("1.{}", i + 3), None));
            }
            t.primary.push(Tap::new(NOMINAL, Some(400.0)));
            t.centre = n % 2 == 0;
            t.pe = n % 3 == 0;
            t.validate().unwrap();
            let l = t.layout();
            for p in &l.pins {
                assert!(p.x % 8.0 == 0.0, "{} at {}", p.name, p.x);
            }
            let mut names: Vec<_> = l.pins.iter().map(|p| p.name.clone()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), l.pins.len(), "unique pins");
            // Each pin has its lead drawn.
            let leads = l
                .graphics
                .iter()
                .filter(|g| {
                    matches!(
                        g,
                        Graphic::Line {
                            stroke: Stroke::Solid,
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(leads, l.pins.iter().filter(|p| p.name != "PE").count());
        }
    }

    #[test]
    fn the_nominal_end_cannot_be_dropped_and_names_do_not_repeat() {
        let mut t = taps(&[("1.2", 400.0)], &[]);
        assert!(t.validate().is_ok());
        t.primary.clear();
        assert_eq!(t.validate(), Err(TapError::NoNominal));
        let mut t = taps(&[("1.2", 400.0), ("2.1", 5.0)], &[("2.1", 5.0)]);
        assert_eq!(t.validate(), Err(TapError::Duplicate("2.1".into())));
        t.secondary.clear();
        t.primary.push(Tap::new("1.1", None));
        assert_eq!(t.validate(), Err(TapError::Duplicate("1.1".into())));
    }

    #[test]
    fn a_new_tap_gets_the_next_free_designation() {
        let mut t = taps(&[("1.2", 400.0)], &[("2.1", 5.0)]);
        assert_eq!(t.next_name(true), "1.3");
        assert_eq!(t.next_name(false), "2.2");
        t.primary.push(Tap::new("1.3", None));
        assert_eq!(t.next_name(true), "1.4");
    }

    #[test]
    fn the_list_text_round_trips() {
        let t = taps(&[("1.2", 400.0)], &[("115", 115.5)]);
        let back = parse_list(&write_list(&t.secondary));
        assert_eq!(back, vec![("115".to_owned(), Some(115.5))]);
        assert_eq!(
            parse_list("a=,b"),
            vec![("a".into(), None), ("b".into(), None)]
        );
    }
}
