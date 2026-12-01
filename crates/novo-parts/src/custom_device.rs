//! Custom devices: a device the symbol library lacks (EV charger, PV array,
//! busbar, a one-off machine part) made by the user from a plain form.
//!
//! A [`DeviceSpec`] is what the person fills in: a name, what kind of thing
//! it is, its connection points (name, side, kind), the electrical data
//! (power loss, voltage, current) and the size. From it the engine builds
//!
//! - a real library [`Symbol`] ([`DeviceSpec::symbol`]): a box or a busbar
//!   bar with leads on the 4 mm grid, the pin names written inside, a tag
//!   anchor and a behavior slot the netlist and simulation read, and
//! - the properties a placed device carries ([`DeviceSpec::device_properties`]),
//!   so the heat estimate, the cabinet layout and the calculations read the
//!   figures the person typed, marked as typed or estimated, and
//! - an optional catalog part ([`DeviceSpec::catalog_part`]) for the BOM.
//!
//! Specs are stored in two places: in the project (as text properties of the
//! project info, so the project file is complete on its own, see
//! [`project_specs`]) and in the user's own symbol folder ([`save_to_folder`],
//! [`load_folder`]) where the generated symbol sits beside the editable
//! `.kcdevice` file. The engine is pure: no drawing, no model edits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use novo_core::{Properties, Value};
use novo_symbols::{
    Anchor, Behavior, Connection, Direction, GRID, Graphic, Library, Symbol, validate,
};
use serde::{Deserialize, Serialize};

use crate::schema::DataSource;
use crate::{CatalogPart, Dimensions};

/// The library category (and folder) custom devices live in.
pub const CATEGORY: &str = "custom";
/// File extension of a stored spec (TOML text).
pub const SPEC_EXTENSION: &str = "kcdevice";
/// Project info property prefix: `custom_device.<slug>` holds one spec.
pub const PROJECT_PREFIX: &str = "custom_device.";
/// Most pins one device may have.
pub const MAX_PINS: usize = 64;
/// Longest pin name that fits the 8 mm pin pitch.
pub const MAX_PIN_NAME: usize = 6;
/// Longest text in the body of the symbol.
pub const MAX_GLYPH: usize = 4;

const PITCH: f64 = 8.0;
const LEAD: f64 = 8.0;
const MIN_BODY: f64 = 24.0;
const LABEL_SIZE: f64 = 2.0;
const GLYPH_SIZE: f64 = 3.5;
const BAR_THICKNESS: f64 = 4.0;

/// What the device is. Sets the behavior the simulation reads, the function
/// type and with it the tag letter (IEC 81346-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Any equipment that is not one of the others (tag letter A).
    #[default]
    Device,
    /// Consumes energy: charger, heater, lighting (E).
    Load,
    /// Delivers energy: PV array, battery, generator (G).
    Source,
    /// Changes voltage or current type: charger, UPS, inverter, power supply (T).
    Converter,
    /// Senses or reads: RFID reader, camera, level probe (B).
    Sensor,
    /// Shows or measures: indicator, meter (P).
    Meter,
    /// All pins are joined inside: busbar, distribution block (W).
    Busbar,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Device,
        Kind::Load,
        Kind::Source,
        Kind::Converter,
        Kind::Sensor,
        Kind::Meter,
        Kind::Busbar,
    ];

    /// The name shown in the creator.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Device => "Equipment",
            Kind::Load => "Load (consumes energy)",
            Kind::Source => "Source (delivers energy)",
            Kind::Converter => "Converter (charger, UPS, inverter)",
            Kind::Sensor => "Sensor or reader",
            Kind::Meter => "Indicator or meter",
            Kind::Busbar => "Busbar (all pins joined)",
        }
    }

    /// The tag letter a new device of this kind gets.
    pub fn letter(self) -> &'static str {
        match self {
            Kind::Device => "A",
            Kind::Load => "E",
            Kind::Source => "G",
            Kind::Converter => "T",
            Kind::Sensor => "B",
            Kind::Meter => "P",
            Kind::Busbar => "W",
        }
    }

    /// The function type of the symbol (`load.custom`), from which the tag
    /// letter follows.
    pub fn function(self) -> &'static str {
        match self {
            Kind::Device => "controller.custom",
            Kind::Load => "load.custom",
            Kind::Source => "source.custom",
            Kind::Converter => "converter.custom",
            Kind::Sensor => "sensor.custom",
            Kind::Meter => "meter.custom",
            Kind::Busbar => "busbar.custom",
        }
    }
}

/// How the body is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// An outlined box with the pin names inside.
    #[default]
    Box,
    /// A thick bar with pins on the top and bottom edge only.
    Bar,
}

impl Shape {
    pub const ALL: [Shape; 2] = [Shape::Box, Shape::Bar];

    pub fn label(self) -> &'static str {
        match self {
            Shape::Box => "Box",
            Shape::Bar => "Bar",
        }
    }
}

/// The edge of the body a pin sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

    pub fn label(self) -> &'static str {
        match self {
            Side::Top => "Top",
            Side::Bottom => "Bottom",
            Side::Left => "Left",
            Side::Right => "Right",
        }
    }

    fn direction(self) -> Direction {
        match self {
            Side::Top => Direction::Up,
            Side::Bottom => Direction::Down,
            Side::Left => Direction::Left,
            Side::Right => Direction::Right,
        }
    }
}

/// What a connection point carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinKind {
    /// Energy comes in here.
    #[default]
    PowerIn,
    /// Energy goes out here.
    PowerOut,
    Neutral,
    /// Protective earth.
    Earth,
    /// Control, data or sensor signal.
    Signal,
}

impl PinKind {
    pub const ALL: [PinKind; 5] = [
        PinKind::PowerIn,
        PinKind::PowerOut,
        PinKind::Neutral,
        PinKind::Earth,
        PinKind::Signal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PinKind::PowerIn => "Power in",
            PinKind::PowerOut => "Power out",
            PinKind::Neutral => "Neutral",
            PinKind::Earth => "Earth (PE)",
            PinKind::Signal => "Signal",
        }
    }
}

/// AC or DC, for the energy a source or converter delivers or takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Supply {
    #[default]
    Ac,
    Dc,
}

impl Supply {
    pub fn label(self) -> &'static str {
        match self {
            Supply::Ac => "AC",
            Supply::Dc => "DC",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Supply::Ac => "ac",
            Supply::Dc => "dc",
        }
    }
}

/// One connection point.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PinSpec {
    /// The marking printed at the pin: `L1`, `PE`, `DC+`. Unique in the device.
    pub name: String,
    pub side: Side,
    pub kind: PinKind,
    /// A spare pin that may stay unconnected without a design check
    /// reporting it open.
    #[serde(default)]
    pub optional: bool,
}

impl PinSpec {
    pub fn new(name: &str, side: Side, kind: PinKind) -> Self {
        PinSpec {
            name: name.to_owned(),
            side,
            kind,
            optional: false,
        }
    }
}

/// The electrical and mechanical data. A figure left empty is unknown and
/// stays unknown: the heat estimate says "no loss data" for the device
/// rather than counting 0 W.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DeviceData {
    /// Power loss at rated load, W (heat given off inside the cabinet).
    pub power_loss_w: Option<f64>,
    /// The loss is a planning estimate, not a maker figure.
    #[serde(default)]
    pub loss_estimated: bool,
    pub rated_voltage_v: Option<f64>,
    pub rated_current_a: Option<f64>,
    pub rated_power_kw: Option<f64>,
    /// Size on the mounting plate (width along the rail, height, depth), mm.
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub depth_mm: Option<f64>,
}

/// What the person fills in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub shape: Shape,
    /// Short text in the middle of the body (`EV`, `PV`, `UPS`).
    #[serde(default)]
    pub glyph: String,
    #[serde(default)]
    pub pins: Vec<PinSpec>,
    /// What a source delivers, or a converter takes in.
    #[serde(default)]
    pub supply_in: Supply,
    /// What a converter delivers (a source uses this too).
    #[serde(default)]
    pub supply_out: Supply,
    #[serde(default)]
    pub data: DeviceData,
    /// Extra words the search matches.
    #[serde(default)]
    pub keywords: Vec<String>,
}

impl Default for DeviceSpec {
    fn default() -> Self {
        DeviceSpec::new("")
    }
}

/// One thing wrong or worth knowing about a spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Blocks saving.
    pub error: bool,
    /// In plain words.
    pub text: String,
}

fn err(text: impl Into<String>) -> Problem {
    Problem {
        error: true,
        text: text.into(),
    }
}

fn note(text: impl Into<String>) -> Problem {
    Problem {
        error: false,
        text: text.into(),
    }
}

/// A file name and id segment from a name: lowercase letters, digits and
/// `-`; `EV charger 22 kW` becomes `ev-charger-22-kw`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().to_lowercase().chars() {
        let c = match c {
            'ä' | 'á' | 'à' | 'â' => 'a',
            'ö' | 'ó' | 'ò' | 'ô' => 'o',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            other => other,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.truncate(48);
    let out = out.trim_matches('-').to_owned();
    if out.is_empty() { "device".into() } else { out }
}

/// `slug` made unique among `taken` (`ev-charger`, `ev-charger-2`, ...).
pub fn unique_slug(name: &str, taken: &[String]) -> String {
    let base = slug(name);
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|s| !taken.contains(s))
        .unwrap_or(base)
}

/// The library id of a custom device with this slug.
pub fn symbol_id(slug: &str) -> String {
    format!("{CATEGORY}/{slug}")
}

/// Whether a library id is a custom device.
pub fn is_custom_id(id: &str) -> bool {
    id.strip_prefix(CATEGORY)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn round_up(v: f64, to: f64) -> f64 {
    (v / to).ceil() * to
}

fn text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * 0.6
}

impl DeviceSpec {
    /// A starting point: a named device with a power in and out pin.
    pub fn new(name: &str) -> Self {
        DeviceSpec {
            name: name.to_owned(),
            description: String::new(),
            kind: Kind::Device,
            shape: Shape::Box,
            glyph: String::new(),
            pins: vec![
                PinSpec::new("1", Side::Top, PinKind::PowerIn),
                PinSpec::new("2", Side::Bottom, PinKind::PowerOut),
            ],
            supply_in: Supply::Ac,
            supply_out: Supply::Ac,
            data: DeviceData::default(),
            keywords: Vec::new(),
        }
    }

    /// The device as a starting point for a kind: sensible pins to edit
    /// rather than an empty list.
    pub fn starter(name: &str, kind: Kind) -> Self {
        let mut spec = DeviceSpec::new(name);
        spec.kind = kind;
        let pins = match kind {
            Kind::Device | Kind::Load => vec![
                PinSpec::new("L1", Side::Top, PinKind::PowerIn),
                PinSpec::new("N", Side::Top, PinKind::Neutral),
                PinSpec::new("PE", Side::Top, PinKind::Earth),
            ],
            Kind::Source => vec![
                PinSpec::new("+", Side::Bottom, PinKind::PowerOut),
                PinSpec::new("-", Side::Bottom, PinKind::PowerOut),
                PinSpec::new("PE", Side::Bottom, PinKind::Earth),
            ],
            Kind::Converter => vec![
                PinSpec::new("L1", Side::Top, PinKind::PowerIn),
                PinSpec::new("N", Side::Top, PinKind::Neutral),
                PinSpec::new("PE", Side::Top, PinKind::Earth),
                PinSpec::new("+", Side::Bottom, PinKind::PowerOut),
                PinSpec::new("-", Side::Bottom, PinKind::PowerOut),
            ],
            Kind::Sensor => vec![
                PinSpec::new("+24V", Side::Top, PinKind::PowerIn),
                PinSpec::new("0V", Side::Top, PinKind::PowerIn),
                PinSpec::new("OUT", Side::Bottom, PinKind::Signal),
            ],
            Kind::Meter => vec![
                PinSpec::new("1", Side::Top, PinKind::PowerIn),
                PinSpec::new("2", Side::Bottom, PinKind::PowerOut),
            ],
            Kind::Busbar => {
                // A bar is fed on top and tapped below.
                spec.shape = Shape::Bar;
                let mut pins = Vec::new();
                for n in ["L1", "L2", "L3"] {
                    pins.push(PinSpec::new(n, Side::Top, PinKind::PowerIn));
                }
                for n in ["L1b", "L2b", "L3b"] {
                    pins.push(PinSpec::new(n, Side::Bottom, PinKind::PowerIn));
                }
                pins
            }
        };
        spec.pins = pins;
        if kind == Kind::Source {
            spec.supply_out = Supply::Dc;
        }
        spec
    }

    pub fn slug(&self) -> String {
        slug(&self.name)
    }

    /// Everything wrong with the spec (errors block saving) and what is
    /// worth knowing (notes).
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push(err("Give the device a name"));
        }
        if self.glyph.chars().count() > MAX_GLYPH {
            out.push(err(format!(
                "The text in the body is at most {MAX_GLYPH} characters"
            )));
        }
        if self.pins.is_empty() {
            out.push(err("Add at least one connection point"));
        }
        if self.pins.len() > MAX_PINS {
            out.push(err(format!("At most {MAX_PINS} connection points")));
        }
        let mut seen: Vec<&str> = Vec::new();
        for (i, pin) in self.pins.iter().enumerate() {
            let name = pin.name.trim();
            if name.is_empty() {
                out.push(err(format!("Connection point {} has no name", i + 1)));
            } else if name.chars().count() > MAX_PIN_NAME {
                out.push(err(format!(
                    "{name}: a pin name is at most {MAX_PIN_NAME} characters"
                )));
            } else if seen.contains(&name) {
                out.push(err(format!("{name} is used for two connection points")));
            }
            seen.push(name);
        }
        match self.kind {
            Kind::Converter => {
                let any = |k| self.pins.iter().any(|p| p.kind == k);
                if !any(PinKind::PowerIn) || !any(PinKind::PowerOut) {
                    out.push(err(
                        "A converter needs at least one Power in and one Power out pin",
                    ));
                }
            }
            Kind::Busbar if self.pins.len() < 2 => {
                out.push(err("A busbar needs at least two connection points"));
            }
            _ => {}
        }
        if self.shape == Shape::Bar
            && self
                .pins
                .iter()
                .any(|p| matches!(p.side, Side::Left | Side::Right))
        {
            out.push(err("A bar has its connection points on the top and bottom"));
        }
        for (label, v, allow_zero) in [
            ("Power loss", self.data.power_loss_w, true),
            ("Rated voltage", self.data.rated_voltage_v, false),
            ("Rated current", self.data.rated_current_a, false),
            ("Rated power", self.data.rated_power_kw, false),
            ("Width", self.data.width_mm, false),
            ("Height", self.data.height_mm, false),
            ("Depth", self.data.depth_mm, false),
        ] {
            if let Some(v) = v
                && (!v.is_finite() || v < 0.0 || (!allow_zero && v == 0.0))
            {
                out.push(err(format!("{label} must be a positive number")));
            }
        }
        let sizes = [self.data.width_mm, self.data.height_mm, self.data.depth_mm];
        let given = sizes.iter().filter(|s| s.is_some()).count();
        if given != 0 && given != 3 {
            out.push(err("Give width, height and depth together, or none"));
        }
        if !out.iter().any(|p| p.error) {
            if self.data.power_loss_w.is_none() && self.kind != Kind::Busbar {
                out.push(note(
                    "No power loss given: the heat estimate lists this device as having no loss data",
                ));
            }
            if given == 0 {
                out.push(note(
                    "No size given: the cabinet layout guesses a size for this device",
                ));
            }
            if let (Some(kw), Some(loss)) = (self.data.rated_power_kw, self.data.power_loss_w)
                && loss > kw * 1000.0
            {
                out.push(note("The power loss is more than the rated power"));
            }
            if self.kind == Kind::Busbar && self.data.rated_current_a.is_none() {
                out.push(note(
                    "No rated current given: busbar checks cannot judge this bar",
                ));
            }
        }
        out
    }

    /// Whether the spec can be saved.
    pub fn is_valid(&self) -> bool {
        !self.problems().iter().any(|p| p.error)
    }

    fn side_pins(&self, side: Side) -> Vec<&PinSpec> {
        self.pins.iter().filter(|p| p.side == side).collect()
    }

    /// The size of the body in mm (before the leads), from the pin counts
    /// and the names written inside.
    fn body_size(&self) -> (f64, f64) {
        let count = |s| self.side_pins(s).len() as f64;
        let label_w = |s: Side| {
            self.side_pins(s)
                .iter()
                .map(|p| text_width(p.name.trim(), LABEL_SIZE))
                .fold(0.0, f64::max)
        };
        let across = |n: f64| if n == 0.0 { 0.0 } else { PITCH * (n + 1.0) };
        match self.shape {
            Shape::Bar => {
                let w = across(count(Side::Top).max(count(Side::Bottom))).max(2.0 * PITCH);
                (round_up(w, PITCH), BAR_THICKNESS)
            }
            Shape::Box => {
                let glyph = text_width(self.glyph.trim(), GLYPH_SIZE);
                let inner = label_w(Side::Left) + label_w(Side::Right) + glyph + 6.0;
                let w = across(count(Side::Top).max(count(Side::Bottom)))
                    .max(inner)
                    .max(MIN_BODY);
                let h = across(count(Side::Left).max(count(Side::Right))).max(MIN_BODY);
                (round_up(w, PITCH), round_up(h, PITCH))
            }
        }
    }

    /// The symbol: id `custom/<slug>`, drawn on the 4 mm grid with the
    /// origin at the top left of the leads.
    pub fn symbol(&self) -> Result<Symbol, Vec<String>> {
        self.symbol_with_slug(&self.slug())
    }

    /// Like [`DeviceSpec::symbol`] with the id's slug chosen by the caller
    /// (a second device with the same name gets `name-2`).
    pub fn symbol_with_slug(&self, slug: &str) -> Result<Symbol, Vec<String>> {
        let errors: Vec<String> = self
            .problems()
            .into_iter()
            .filter(|p| p.error)
            .map(|p| p.text)
            .collect();
        if !errors.is_empty() {
            return Err(errors);
        }
        let (w, h) = self.body_size();
        let top = self.side_pins(Side::Top);
        let bottom = self.side_pins(Side::Bottom);
        let left = self.side_pins(Side::Left);
        let right = self.side_pins(Side::Right);
        let x0 = if left.is_empty() { 0.0 } else { LEAD };
        let y0 = if top.is_empty() { 0.0 } else { LEAD };
        let total_w = x0 + w + if right.is_empty() { 0.0 } else { LEAD };
        let total_h = y0 + h + if bottom.is_empty() { 0.0 } else { LEAD };

        let mut graphics = Vec::new();
        let mut connections = Vec::new();
        // Leads and connection points, side by side in pin order.
        let spread = |n: usize, span: f64, i: usize| {
            let start = (span - PITCH * (n as f64 - 1.0)) / 2.0;
            start + PITCH * i as f64
        };
        let bar = self.shape == Shape::Bar;
        let mut add = |pin: &PinSpec, at: [f64; 2], edge: [f64; 2], graphics: &mut Vec<Graphic>| {
            graphics.push(Graphic::Line {
                from: at,
                to: edge,
                stroke: Default::default(),
            });
            connections.push(Connection {
                id: pin.name.trim().to_owned(),
                at,
                dir: pin.side.direction(),
                role: match pin.kind {
                    PinKind::Earth => Some("pe".into()),
                    PinKind::Neutral => Some("n".into()),
                    _ => None,
                },
                optional: pin.optional,
            });
        };
        let mut labels = Vec::new();
        for (i, pin) in top.iter().enumerate() {
            let x = x0 + spread(top.len(), w, i);
            add(pin, [x, 0.0], [x, y0], &mut graphics);
            labels.push(label(
                pin,
                x,
                if bar { y0 - LEAD / 2.0 } else { y0 + 3.0 },
                Side::Top,
                bar,
            ));
        }
        for (i, pin) in bottom.iter().enumerate() {
            let x = x0 + spread(bottom.len(), w, i);
            add(pin, [x, total_h], [x, y0 + h], &mut graphics);
            labels.push(label(
                pin,
                x,
                if bar {
                    y0 + h + LEAD / 2.0
                } else {
                    y0 + h - 3.0
                },
                Side::Bottom,
                bar,
            ));
        }
        for (i, pin) in left.iter().enumerate() {
            let y = y0 + spread(left.len(), h, i);
            add(pin, [0.0, y], [x0, y], &mut graphics);
            labels.push(label(pin, x0 + 1.5, y, Side::Left, false));
        }
        for (i, pin) in right.iter().enumerate() {
            let y = y0 + spread(right.len(), h, i);
            add(pin, [total_w, y], [x0 + w, y], &mut graphics);
            labels.push(label(pin, x0 + w - 1.5, y, Side::Right, false));
        }
        graphics.push(Graphic::Rect {
            at: [x0, y0],
            size: [w, h],
            fill: bar,
            stroke: Default::default(),
        });
        let glyph = self.glyph.trim();
        if !glyph.is_empty() && !bar {
            graphics.push(Graphic::Text {
                at: [x0 + w / 2.0, y0 + h / 2.0],
                text: glyph.to_owned(),
                size: GLYPH_SIZE,
                align: novo_symbols::Align::Center,
            });
        }
        graphics.extend(labels);

        let names = |kinds: &[PinKind]| -> Vec<String> {
            self.pins
                .iter()
                .filter(|p| kinds.contains(&p.kind))
                .map(|p| p.name.trim().to_owned())
                .collect()
        };
        let list =
            |v: Vec<String>| toml::Value::Array(v.into_iter().map(toml::Value::String).collect());
        let groups = |g: Vec<Vec<String>>| toml::Value::Array(g.into_iter().map(list).collect());
        let mut params = toml::Table::new();
        let kind = match self.kind {
            Kind::Busbar => {
                let all: Vec<String> = self.pins.iter().map(|p| p.name.trim().to_owned()).collect();
                params.insert("poles".into(), groups(vec![all]));
                "conductor"
            }
            Kind::Source => {
                let out = names(&[PinKind::PowerOut, PinKind::Neutral]);
                if !out.is_empty() {
                    params.insert("ports".into(), groups(vec![out]));
                }
                params.insert("type".into(), self.supply_out.text().into());
                "source"
            }
            Kind::Converter => {
                params.insert(
                    "ports".into(),
                    groups(vec![
                        names(&[PinKind::PowerIn]),
                        names(&[PinKind::PowerOut]),
                    ]),
                );
                params.insert("input".into(), self.supply_in.text().into());
                params.insert("output".into(), self.supply_out.text().into());
                "converter"
            }
            Kind::Meter => {
                let power = names(&[PinKind::PowerIn, PinKind::PowerOut, PinKind::Neutral]);
                if power.len() == 2 {
                    params.insert("poles".into(), groups(vec![power]));
                }
                "meter"
            }
            Kind::Device | Kind::Load | Kind::Sensor => {
                let power = names(&[PinKind::PowerIn, PinKind::PowerOut, PinKind::Neutral]);
                if power.len() == 2 {
                    params.insert("poles".into(), groups(vec![power]));
                }
                "load"
            }
        };

        let mut keywords: Vec<String> = self
            .keywords
            .iter()
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        for word in self.name.split_whitespace() {
            let w = word.to_lowercase();
            if !keywords.contains(&w) {
                keywords.push(w);
            }
        }
        keywords.push("custom".into());
        let symbol = Symbol {
            format: novo_symbols::FORMAT_VERSION,
            id: symbol_id(slug),
            name: self.name.trim().to_owned(),
            description: if self.description.trim().is_empty() {
                "Custom device".to_owned()
            } else {
                self.description.trim().to_owned()
            },
            standard: "Custom".to_owned(),
            category: CATEGORY.to_owned(),
            function: self.kind.function().to_owned(),
            keywords,
            aliases: Vec::new(),
            favorite: false,
            connections,
            anchors: vec![
                Anchor {
                    role: "tag".into(),
                    at: [x0, -4.0],
                    align: novo_symbols::Align::Left,
                },
                Anchor {
                    role: "function_text".into(),
                    at: [x0, total_h + 4.0],
                    align: novo_symbols::Align::Left,
                },
            ],
            bridges: Vec::new(),
            graphics,
            behavior: Behavior {
                kind: kind.into(),
                params,
            },
        };
        let issues = validate(&symbol);
        if issues.is_empty() {
            Ok(symbol)
        } else {
            Err(issues.into_iter().map(|i| i.message).collect())
        }
    }

    /// The properties a placed device of this kind carries: the figures the
    /// person typed, in the keys the heat estimate, the layout and the
    /// calculations read. Empty figures are left out (unknown stays unknown).
    pub fn device_properties(&self) -> Properties {
        let mut p = Properties::new();
        let mut put = |key: &str, v: Option<f64>| {
            if let Some(v) = v.filter(|v| v.is_finite()) {
                p.insert(key.to_owned(), Value::Float(v));
            }
        };
        put("power_loss_w", self.data.power_loss_w);
        put("rated_voltage_v", self.data.rated_voltage_v);
        put("rated_current_a", self.data.rated_current_a);
        put("rated_power_kw", self.data.rated_power_kw);
        put("width_mm", self.data.width_mm);
        put("height_mm", self.data.height_mm);
        put("depth_mm", self.data.depth_mm);
        if self.data.power_loss_w.is_some() {
            p.insert(
                "power_loss_source".into(),
                Value::Text(
                    if self.data.loss_estimated {
                        "estimated"
                    } else {
                        "typed"
                    }
                    .into(),
                ),
            );
        }
        p
    }

    /// A catalog part for the BOM: the maker and order number are the
    /// person's own (`maker` may be their company or "Own design").
    pub fn catalog_part(&self, maker: &str, order_number: &str) -> CatalogPart {
        let mut part = CatalogPart::new(maker, order_number);
        part.description = self.name.trim().to_owned();
        part.function = self.kind.function().to_owned();
        part.letter_codes = vec![self.kind.letter().to_owned()];
        part.keywords = self.symbol().map(|s| s.keywords).unwrap_or_default();
        let (w, h, d) = (self.data.width_mm, self.data.height_mm, self.data.depth_mm);
        if let (Some(width_mm), Some(height_mm), Some(depth_mm)) = (w, h, d) {
            part.dimensions = Some(Dimensions {
                width_mm,
                height_mm,
                depth_mm,
            });
        }
        let mut sources = BTreeMap::new();
        for (key, v) in self.device_properties() {
            if key == "power_loss_source"
                || matches!(key.as_str(), "width_mm" | "height_mm" | "depth_mm")
            {
                continue;
            }
            let source = if key == "power_loss_w" && self.data.loss_estimated {
                DataSource::Estimated
            } else {
                DataSource::Typed
            };
            sources.insert(key.clone(), source);
            part.data.insert(key, v);
        }
        part.sources = sources;
        part
    }

    /// The spec as TOML text (what `.kcdevice` and the project hold).
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_toml(text: &str) -> Result<DeviceSpec, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

fn label(pin: &PinSpec, x: f64, y: f64, side: Side, outside: bool) -> Graphic {
    use novo_symbols::Align;
    let (at, align) = match (side, outside) {
        (Side::Top | Side::Bottom, true) => ([x + 1.5, y], Align::Left),
        (Side::Top | Side::Bottom, false) => ([x, y], Align::Center),
        (Side::Left, _) => ([x, y], Align::Left),
        (Side::Right, _) => ([x, y], Align::Right),
    };
    Graphic::Text {
        at,
        text: pin.name.trim().to_owned(),
        size: LABEL_SIZE,
        align,
    }
}

// ---- Stored in the project ------------------------------------------------

/// The project property that holds the spec with this slug.
pub fn project_key(slug: &str) -> String {
    format!("{PROJECT_PREFIX}{slug}")
}

/// The custom devices stored in a project's info properties, by slug, and
/// the properties that could not be read (a hand-edited file).
pub fn project_specs(properties: &Properties) -> (Vec<(String, DeviceSpec)>, Vec<String>) {
    let mut specs = Vec::new();
    let mut bad = Vec::new();
    for (key, value) in properties {
        let Some(slug) = key.strip_prefix(PROJECT_PREFIX) else {
            continue;
        };
        let Value::Text(text) = value else {
            bad.push(format!("{key}: not text"));
            continue;
        };
        match DeviceSpec::from_toml(text) {
            Ok(spec) => specs.push((slug.to_owned(), spec)),
            Err(e) => bad.push(format!("{key}: {e}")),
        }
    }
    (specs, bad)
}

/// A library of the given devices: one symbol each under its slug. A device
/// whose symbol cannot be built is left out and listed.
pub fn library_of(specs: &[(String, DeviceSpec)]) -> (Library, Vec<String>) {
    let mut sources = Vec::new();
    let mut problems = Vec::new();
    for (slug, spec) in specs {
        match spec.symbol_with_slug(slug) {
            Ok(symbol) => match toml::to_string(&symbol) {
                Ok(text) => sources.push((symbol.id.clone(), text)),
                Err(e) => problems.push(format!("{}: {e}", spec.name)),
            },
            Err(e) => problems.push(format!("{}: {}", spec.name, e.join("; "))),
        }
    }
    let (library, bad) =
        Library::from_sources_lenient(sources.iter().map(|(i, t)| (i.clone(), t.as_str())));
    problems.extend(bad.iter().map(|b| b.to_string()));
    (library, problems)
}

// ---- Stored in the user's folder ------------------------------------------

fn folder_of(root: &Path) -> PathBuf {
    root.join(CATEGORY)
}

/// Writes the device into the user's symbol folder: the symbol
/// (`custom/<slug>.toml`, read by the symbol library) and the spec
/// (`custom/<slug>.kcdevice`, read by [`load_folder`] to edit it again).
/// Both are written whole before they replace the old files.
pub fn save_to_folder(root: &Path, slug: &str, spec: &DeviceSpec) -> Result<(), String> {
    let symbol = spec.symbol_with_slug(slug).map_err(|e| e.join("; "))?;
    let symbol_text = toml::to_string(&symbol).map_err(|e| e.to_string())?;
    let dir = folder_of(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write_whole(
        &dir.join(format!("{slug}.{SPEC_EXTENSION}")),
        &spec.to_toml(),
    )?;
    write_whole(&dir.join(format!("{slug}.toml")), &symbol_text)
}

/// The slugs that already have a file in the folder, loadable or not, so a
/// new device never writes over one that failed to load.
pub fn slugs_on_disk(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder_of(root)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            (ext == "toml" || ext == SPEC_EXTENSION)
                .then(|| path.file_stem()?.to_str().map(str::to_owned))
                .flatten()
        })
        .collect()
}

/// Removes the device from the folder.
pub fn delete_from_folder(root: &Path, slug: &str) -> Result<(), String> {
    let dir = folder_of(root);
    for ext in [SPEC_EXTENSION, "toml"] {
        let path = dir.join(format!("{slug}.{ext}"));
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(())
}

/// The devices in the folder, by slug, and the files that could not be read.
pub fn load_folder(root: &Path) -> (Vec<(String, DeviceSpec)>, Vec<String>) {
    let dir = folder_of(root);
    let mut specs = Vec::new();
    let mut bad = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (specs, bad);
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == SPEC_EXTENSION))
        .collect();
    paths.sort();
    for path in paths {
        let slug = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| DeviceSpec::from_toml(&t))
        {
            Ok(spec) => specs.push((slug, spec)),
            Err(e) => bad.push(format!("{}: {e}", path.display())),
        }
    }
    (specs, bad)
}

fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[allow(dead_code)]
const _GRID_IS_FOUR: () = assert!(GRID == 4.0);

#[cfg(test)]
mod tests {
    use super::*;

    fn charger() -> DeviceSpec {
        let mut s = DeviceSpec::starter("EV charger 22 kW", Kind::Converter);
        s.glyph = "EV".into();
        s.data.power_loss_w = Some(450.0);
        s.data.rated_voltage_v = Some(400.0);
        s.data.rated_current_a = Some(32.0);
        s.data.width_mm = Some(300.0);
        s.data.height_mm = Some(400.0);
        s.data.depth_mm = Some(150.0);
        s
    }

    #[test]
    fn every_kind_builds_a_valid_symbol_from_its_starter() {
        for kind in Kind::ALL {
            let spec = DeviceSpec::starter("Thing", kind);
            let symbol = spec.symbol().unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
            assert_eq!(symbol.id, "custom/thing");
            assert_eq!(symbol.connections.len(), spec.pins.len());
            // The library accepts it too (same checks, plus alias rules).
            let (lib, problems) = library_of(&[("thing".into(), spec)]);
            assert!(problems.is_empty(), "{kind:?}: {problems:?}");
            assert!(lib.get("custom/thing").is_some());
        }
    }

    #[test]
    fn the_symbol_round_trips_through_toml_and_the_library() {
        let spec = charger();
        let symbol = spec.symbol().unwrap();
        let text = toml::to_string(&symbol).unwrap();
        let lib =
            Library::from_sources([("custom/ev-charger-22-kw".to_owned(), text.as_str())]).unwrap();
        let got = lib.get("custom/ev-charger-22-kw").unwrap();
        assert_eq!(got.function, "converter.custom");
        assert_eq!(novo_symbols::letter_code(&got.function), Some("T"));
        assert_eq!(got.behavior.kind, "converter");
        assert_eq!(got.behavior.ports(), vec![vec!["L1"], vec!["+", "-"]]);
    }

    #[test]
    fn pins_sit_on_the_grid_on_their_sides_with_roles() {
        let symbol = charger().symbol().unwrap();
        for c in &symbol.connections {
            for v in c.at {
                assert!((v / GRID - (v / GRID).round()).abs() < 1e-9, "{c:?}");
            }
        }
        let pe = symbol.connection("PE").unwrap();
        assert_eq!(pe.role.as_deref(), Some("pe"));
        assert_eq!(pe.dir, Direction::Up);
        assert_eq!(symbol.connection("N").unwrap().role.as_deref(), Some("n"));
        let plus = symbol.connection("+").unwrap();
        assert_eq!(plus.dir, Direction::Down);
        assert!(plus.at[1] > symbol.connection("L1").unwrap().at[1]);
    }

    #[test]
    fn a_busbar_joins_all_its_pins_so_they_are_one_net() {
        let spec = DeviceSpec::starter("Busbar 3x", Kind::Busbar);
        let symbol = spec.symbol().unwrap();
        let bridges = symbol.bridges();
        assert_eq!(bridges.len(), 1);
        assert_eq!(bridges[0].len(), spec.pins.len());
        assert_eq!(novo_symbols::letter_code(&symbol.function), Some("W"));
    }

    #[test]
    fn side_pins_get_labels_inside_and_a_wide_enough_body() {
        let mut s = DeviceSpec::new("RFID reader");
        s.kind = Kind::Sensor;
        s.glyph = "RFID".into();
        s.pins = vec![
            PinSpec::new("24V", Side::Left, PinKind::PowerIn),
            PinSpec::new("0V", Side::Left, PinKind::PowerIn),
            PinSpec::new("ETH", Side::Right, PinKind::Signal),
            PinSpec::new("RS485", Side::Right, PinKind::Signal),
            PinSpec::new("OUT1", Side::Bottom, PinKind::Signal),
        ];
        let symbol = s.symbol().unwrap();
        let texts: Vec<_> = symbol
            .graphics
            .iter()
            .filter_map(|g| match g {
                Graphic::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        for want in ["RFID", "24V", "0V", "ETH", "RS485", "OUT1"] {
            assert!(texts.contains(&want), "{want} missing in {texts:?}");
        }
        let (min, max) = symbol.bounds();
        assert!(max[0] - min[0] >= 40.0, "wide enough for the names");
    }

    #[test]
    fn mistakes_are_named_in_plain_words() {
        let mut s = DeviceSpec::new("");
        s.pins = vec![
            PinSpec::new("A", Side::Top, PinKind::Signal),
            PinSpec::new("A", Side::Top, PinKind::Signal),
            PinSpec::new("TOOLONGNAME", Side::Top, PinKind::Signal),
            PinSpec::new("", Side::Top, PinKind::Signal),
        ];
        s.data.power_loss_w = Some(-3.0);
        s.data.width_mm = Some(100.0);
        let text: Vec<String> = s.problems().into_iter().map(|p| p.text).collect();
        for want in [
            "Give the device a name",
            "A is used for two connection points",
            "TOOLONGNAME: a pin name is at most 6 characters",
            "Connection point 4 has no name",
            "Power loss must be a positive number",
            "Give width, height and depth together, or none",
        ] {
            assert!(text.iter().any(|t| t == want), "{want} not in {text:?}");
        }
        assert!(!s.is_valid());
        assert!(s.symbol().is_err());

        let mut conv = DeviceSpec::starter("Conv", Kind::Converter);
        conv.pins.retain(|p| p.kind != PinKind::PowerOut);
        assert!(
            conv.problems()
                .iter()
                .any(|p| p.error && p.text.contains("Power in and one Power out"))
        );
        let mut bar = DeviceSpec::starter("Bar", Kind::Busbar);
        bar.pins[0].side = Side::Left;
        assert!(
            bar.problems()
                .iter()
                .any(|p| p.error && p.text.contains("top and bottom"))
        );
    }

    #[test]
    fn unknown_figures_stay_unknown_with_a_note() {
        let s = DeviceSpec::starter("Box", Kind::Load);
        let notes: Vec<_> = s.problems().into_iter().filter(|p| !p.error).collect();
        assert!(notes.iter().any(|p| p.text.contains("no loss data")));
        assert!(notes.iter().any(|p| p.text.contains("guesses a size")));
        assert!(s.device_properties().is_empty());
    }

    #[test]
    fn device_properties_use_the_keys_heat_and_layout_read() {
        let p = charger().device_properties();
        assert_eq!(p.get("power_loss_w"), Some(&Value::Float(450.0)));
        assert_eq!(p.get("rated_current_a"), Some(&Value::Float(32.0)));
        assert_eq!(p.get("rated_voltage_v"), Some(&Value::Float(400.0)));
        assert_eq!(p.get("width_mm"), Some(&Value::Float(300.0)));
        assert_eq!(
            p.get("power_loss_source"),
            Some(&Value::Text("typed".into()))
        );
        let mut s = charger();
        s.data.loss_estimated = true;
        assert_eq!(
            s.device_properties().get("power_loss_source"),
            Some(&Value::Text("estimated".into()))
        );
    }

    #[test]
    fn the_catalog_part_carries_the_data_with_typed_sources() {
        let part = charger().catalog_part("Own design", "EVC-22");
        assert_eq!(part.data.get("power_loss_w"), Some(&Value::Float(450.0)));
        assert_eq!(part.sources.get("power_loss_w"), Some(&DataSource::Typed));
        assert_eq!(part.dimensions.unwrap().width_mm, 300.0);
        assert_eq!(part.letter_codes, vec!["T".to_owned()]);
    }

    #[test]
    fn slugs_are_file_safe_and_unique() {
        assert_eq!(slug("EV charger 22 kW"), "ev-charger-22-kw");
        assert_eq!(slug("  Pumpe für Öl "), "pumpe-fur-ol");
        assert_eq!(slug("???"), "device");
        let taken = vec!["pump".to_owned(), "pump-2".to_owned()];
        assert_eq!(unique_slug("Pump", &taken), "pump-3");
        assert!(is_custom_id("custom/pump"));
        assert!(!is_custom_id("iec/contacts/no"));
        assert!(!is_custom_id("customer/x"));
    }

    #[test]
    fn project_storage_round_trips_and_lists_unreadable_entries() {
        let spec = charger();
        let mut props = Properties::new();
        props.insert(project_key("evc"), Value::Text(spec.to_toml()));
        props.insert(project_key("broken"), Value::Text("this is [not".into()));
        props.insert("other".into(), Value::Text("x".into()));
        let (specs, bad) = project_specs(&props);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].0, "evc");
        assert_eq!(specs[0].1, spec);
        assert_eq!(bad.len(), 1);
        assert!(bad[0].starts_with("custom_device.broken"));
        let (lib, problems) = library_of(&specs);
        assert!(problems.is_empty());
        assert!(lib.get("custom/evc").is_some());
    }

    #[test]
    fn the_user_folder_holds_symbol_and_spec_and_loads_back() {
        let dir = tempfile::tempdir().unwrap();
        let spec = charger();
        save_to_folder(dir.path(), "evc", &spec).unwrap();
        // The folder reads as a symbol library on its own (id = path).
        let (lib, bad) = Library::load_dir_lenient(dir.path()).unwrap();
        assert!(bad.is_empty(), "{bad:?}");
        assert!(lib.get("custom/evc").is_some());
        let (specs, bad) = load_folder(dir.path());
        assert!(bad.is_empty());
        assert_eq!(specs, vec![("evc".to_owned(), spec)]);
        delete_from_folder(dir.path(), "evc").unwrap();
        assert!(load_folder(dir.path()).0.is_empty());
        assert!(Library::load_dir_lenient(dir.path()).unwrap().0.is_empty());
    }

    #[test]
    fn a_file_that_does_not_load_still_holds_its_slug() {
        let dir = tempfile::tempdir().unwrap();
        save_to_folder(dir.path(), "coll", &charger()).unwrap();
        std::fs::write(dir.path().join("custom/bad.kcdevice"), "name = ").unwrap();
        let mut slugs = slugs_on_disk(dir.path());
        slugs.sort();
        slugs.dedup();
        assert_eq!(slugs, vec!["bad".to_owned(), "coll".to_owned()]);
        assert_eq!(unique_slug("Bad!", &slugs), "bad-2");
    }

    #[test]
    fn a_bad_spec_file_is_listed_and_does_not_hide_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        save_to_folder(dir.path(), "ok", &charger()).unwrap();
        std::fs::write(dir.path().join("custom/bad.kcdevice"), "name = ").unwrap();
        let (specs, bad) = load_folder(dir.path());
        assert_eq!(specs.len(), 1);
        assert_eq!(bad.len(), 1);
    }

    #[test]
    fn a_hundred_random_shapes_always_give_valid_symbols() {
        // Deterministic pseudo-random pin layouts: the grid, the lead
        // endpoints and the library checks hold for any mix of sides.
        let mut seed = 12345u64;
        let mut next = move |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for case in 0..100 {
            let mut s = DeviceSpec::new(&format!("Case {case}"));
            s.kind = Kind::ALL[next(Kind::ALL.len() as u64) as usize];
            s.glyph = ["", "X", "PV", "UPS"][next(4) as usize].into();
            let n = 1 + next(12) as usize;
            s.pins = (0..n)
                .map(|i| {
                    PinSpec::new(
                        &format!("P{i}"),
                        Side::ALL[next(4) as usize],
                        PinKind::ALL[next(5) as usize],
                    )
                })
                .collect();
            if s.kind == Kind::Converter {
                s.pins[0].kind = PinKind::PowerIn;
                if n > 1 {
                    s.pins[1].kind = PinKind::PowerOut;
                } else {
                    s.kind = Kind::Device;
                }
            }
            if s.kind == Kind::Busbar && n < 2 {
                s.kind = Kind::Device;
            }
            if s.kind == Kind::Busbar {
                s.shape = Shape::Bar;
                for (i, p) in s.pins.iter_mut().enumerate() {
                    p.side = if i % 2 == 0 { Side::Top } else { Side::Bottom };
                }
            }
            let r = s.symbol();
            assert!(r.is_ok(), "case {case}: {:?} {:?}", s, r.err());
        }
    }
}
