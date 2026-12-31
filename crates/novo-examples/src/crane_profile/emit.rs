//! Spec texts of a generated crane: the pages, devices, symbols and wires as the five spec files.
//!
//! A [`SymbolMap`] says which library symbol each generic symbol kind of the templates draws and
//! how its pins are named there. Kinds the map does not know are reported, not guessed. Wire ends
//! that need a position this emitter does not make (terminals, `ext:` points, cable ends) are
//! listed in `skipped_wires`.

use super::assemble::CraneProject;
use super::condition::Val;
use super::module_set::PageKind;
use super::pages::{Device, Page};
use super::pairing::BUS_PREFIX;
use super::profile::StandardProfile;
use crate::lineup::SpecTexts;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use toml::Value;

/// Library symbol of one generic kind, with pin renames (generic pin -> library pin).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SymbolEntry {
    pub library: String,
    pub pins: BTreeMap<String, String>,
    /// The pin names of the library symbol, once the map is checked against the library.
    pub known: Option<Vec<String>>,
    /// Library pins whose wire leaves downward: pin name -> (x, y) offset from the origin.
    pub faces_down: BTreeMap<String, (f64, f64)>,
    /// The same for a pooled box, per numbered size.
    pub pool_faces: BTreeMap<usize, BTreeMap<String, (f64, f64)>>,
    /// `pool = true`: the symbol is a block of numbered pins and every template pin name takes
    /// the next free one, in order of first use (junction and distribution blocks).
    pub pool: bool,
    /// `side = true`: the pooled box is a junction column (pins on the left and right, one row per
    /// wire): feeds come in on the left, one conductor per consumer leaves on the right.
    pub side: bool,
    /// `connector = true`: the device is a plug or socket, listed on the plug overview.
    pub connector: bool,
    /// Groups of template pins that hand a potential on to each other (`pass = [["in", "out"]]`):
    /// the switched paths of a box that stands for a switch, a key or a relay output.
    pub pass: Vec<Vec<String>>,
    /// Pin pairs found by name: `pass_suffixes = [["_1", "_2"]]` pairs `TFC_1` with `TFC_2` when
    /// both are used.
    pub pass_suffixes: Vec<[String; 2]>,
    /// `pass_feed = true`: a pin and the pins named after it (`L` and `L_e`, `L_c`) are one group,
    /// the way a distribution block gives one conductor per consumer.
    pub pass_feed: bool,
    /// Pins that make a voltage of their own (`sources = { V24 = "DRIVE_24V" }`): every wire at
    /// such a pin defines the named potential on its net.
    pub sources: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SymbolMap(pub BTreeMap<String, SymbolEntry>);

impl SymbolMap {
    /// `[kind]` tables with `symbol = "iec/..."` and an optional `pins = { generic = "library" }`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: toml::Table = text.parse().map_err(|e| format!("symbol map: {e}"))?;
        let mut out = BTreeMap::new();
        for (kind, v) in root {
            let library = v
                .get("symbol")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("symbol map: `{kind}` has no symbol"))?
                .to_owned();
            let pins = v
                .get("pins")
                .and_then(Value::as_table)
                .map(|t| {
                    t.iter()
                        .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                        .collect()
                })
                .unwrap_or_default();
            out.insert(
                kind,
                SymbolEntry {
                    library,
                    pins,
                    known: None,
                    faces_down: BTreeMap::new(),
                    pool_faces: BTreeMap::new(),
                    pool: v.get("pool").and_then(Value::as_bool).unwrap_or(false),
                    side: v.get("side").and_then(Value::as_bool).unwrap_or(false),
                    connector: v.get("connector").and_then(Value::as_bool).unwrap_or(false),
                    pass: v
                        .get("pass")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_array)
                                .map(|g| {
                                    g.iter()
                                        .filter_map(|x| x.as_str().map(str::to_owned))
                                        .collect()
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    pass_suffixes: v
                        .get("pass_suffixes")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_array)
                                .filter_map(|g| {
                                    Some([
                                        g.first()?.as_str()?.to_owned(),
                                        g.get(1)?.as_str()?.to_owned(),
                                    ])
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    pass_feed: v.get("pass_feed").and_then(Value::as_bool).unwrap_or(false),
                    sources: v
                        .get("sources")
                        .and_then(Value::as_table)
                        .map(|t| {
                            t.iter()
                                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                                .collect()
                        })
                        .unwrap_or_default(),
                },
            );
        }
        Ok(Self(out))
    }
}

impl SymbolMap {
    /// Reads the pin names of every mapped library symbol; returns the kinds whose symbol the
    /// library does not have.
    pub fn check_library(&mut self, lib: &novo_symbols::Library) -> Vec<String> {
        let mut missing = Vec::new();
        for (kind, e) in &mut self.0 {
            match lib.get(&e.library) {
                Some(sym) => {
                    e.known = Some(sym.connections.iter().map(|c| c.id.clone()).collect());
                    e.faces_down = sym
                        .connections
                        .iter()
                        .filter(|c| c.dir == novo_symbols::Direction::Down)
                        .map(|c| (c.id.clone(), (c.at[0], c.at[1])))
                        .collect();
                }
                None => missing.push(kind.clone()),
            }
            if e.pool {
                let family = e.library.trim_end_matches(|c: char| c.is_ascii_digit());
                for size in BOX_SIZES {
                    if let Some(sym) = lib.get(&format!("{family}{size}")) {
                        e.pool_faces.insert(
                            size,
                            sym.connections
                                .iter()
                                .filter(|c| c.dir == novo_symbols::Direction::Down)
                                .map(|c| (c.id.clone(), (c.at[0], c.at[1])))
                                .collect(),
                        );
                    }
                }
            }
        }
        missing
    }
}

/// Project identity for the example file.
#[derive(Debug, Clone)]
pub struct EmitInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Plant tag, for example `=CRN`.
    pub plant: String,
    pub cabinet: String,
    pub supply_v: f64,
    /// Further project properties kept in the project (the design report, the open points), as text.
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct Emitted {
    pub texts: Option<SpecTexts>,
    /// Symbol kinds the map does not know.
    pub unmapped: BTreeSet<String>,
    /// Wires with an end this emitter does not draw.
    pub skipped_wires: Vec<String>,
    /// Template pins that the mapped library symbol does not have (`kind has no pin X`).
    pub bad_pins: BTreeSet<String>,
}

/// The sizes of the numbered module boxes the library has.
const BOX_SIZES: [usize; 35] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 40, 48, 64,
];

/// How many different pins the wires of the page ask of the device `handle`.
fn pins_asked(page: &Page, handle: &str, copy: usize) -> usize {
    pins_used(page, handle, copy).len()
}

/// The template pins the wires of the page use on the device `handle`.
fn pins_used(page: &Page, handle: &str, copy: usize) -> BTreeSet<String> {
    let copies = page.devices.iter().filter(|c| c.id == handle).count();
    let mut seen = BTreeSet::new();
    for w in &page.wires {
        // The copy this wire's instance takes, as in `ends`.
        let k = if copies > 1 && w.cable_n > 0 {
            (w.cable_n as usize).min(copies)
        } else {
            1
        };
        if k != copy {
            continue;
        }
        for end in [&w.from, &w.to] {
            for part in end.split('&') {
                let part = part.trim().trim_end_matches(":f");
                if let Some((h, pin)) = part.split_once('.')
                    && h == handle
                {
                    seen.insert(pin.to_owned());
                }
            }
        }
    }
    seen
}

/// One placed symbol whose pass groups are filled in at the end of the page:
/// element id, handle, copy number, symbol name and the groups the device itself declares.
type PassTarget = (String, String, usize, String, Vec<Vec<String>>);

/// Where a junction column stands and which pin each wire takes.
struct SidePlan {
    /// The numbered size (rows) of the box.
    size: usize,
    /// The rows the wires need (above 32 the library has no column).
    rows: usize,
    /// The y of the top row.
    top_y: f64,
    /// Template pin -> pin number.
    pins: Vec<(String, usize)>,
    /// The pin numbers no wire uses.
    unused: Vec<usize>,
}

/// Plans a junction column. A pin that wires reach as their `to` end is a feed (left side), a pin
/// they leave from is an outlet (right side). The rows are filled from the bottom row up, which
/// stands one row above the terminal row: the outlets in the order the wires are listed, which is
/// the order of their terminals, so the wire to the nearest terminal takes the lowest row and no
/// two wires cross; the feeds with the device farthest from the box on the lowest row.
fn plan_side(page: &Page, d: &Device, map: &SymbolMap, profile: &StandardProfile) -> SidePlan {
    let box_x = x_of(d.col, profile);
    let dev_x = |h: &str| {
        page.devices
            .iter()
            .find(|c| c.id == h)
            .map(|c| x_of(c.col, profile))
    };
    // The y a pin of another device leaves downward at: a feed row there would run straight along the
    // wires that leave the same row of pins, so the feeds skip those rows.
    let pin_y = |part: &str| -> Option<f64> {
        let (h, pin) = part.trim().trim_end_matches(":f").split_once('.')?;
        let dev = page.devices.iter().find(|c| c.id == h)?;
        let entry = map.0.get(&dev.symbol)?;
        let (_, oy) = entry
            .faces_down
            .get(entry.pins.get(pin).map_or(pin, String::as_str))?;
        Some(y_of(&dev.guide, profile) + oy)
    };
    let mut blocked: Vec<f64> = Vec::new();
    let mut feeds: Vec<(String, f64, usize)> = Vec::new();
    let mut outlets: Vec<(String, usize)> = Vec::new();
    for (i, w) in page.wires.iter().enumerate() {
        for (end, other, is_to) in [(&w.from, &w.to, false), (&w.to, &w.from, true)] {
            for part in end.split('&') {
                let part = part.trim().trim_end_matches(":f");
                let Some((h, pin)) = part.split_once('.') else {
                    continue;
                };
                if h != d.id
                    || feeds.iter().any(|f| f.0 == pin)
                    || outlets.iter().any(|o| o.0 == pin)
                {
                    continue;
                }
                if is_to {
                    blocked.extend(other.split('&').filter_map(pin_y));
                    let far = other
                        .split('&')
                        .filter_map(|o| o.trim().split_once('.').and_then(|(h, _)| dev_x(h)))
                        .map(|x| (box_x - x).abs())
                        .fold(0.0_f64, f64::max);
                    feeds.push((pin.to_owned(), far, i));
                } else {
                    outlets.push((pin.to_owned(), i));
                }
            }
        }
    }
    feeds.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.cmp(&b.2)));
    outlets.sort_by_key(|o| o.1);
    // The row of each feed, counted from the bottom row, skipping the blocked heights.
    let bottom = y_of(&d.guide, profile) - 8.0;
    let mut feed_rows = Vec::new();
    let mut row = 0usize;
    for _ in &feeds {
        while blocked
            .iter()
            .any(|y| (bottom - 4.0 * row as f64 - y).abs() < 2.0)
        {
            row += 1;
        }
        feed_rows.push(row);
        row += 1;
    }
    let rows = feed_rows
        .last()
        .map_or(0, |r| r + 1)
        .max(outlets.len())
        .max(1);
    // The library has junction columns up to 32 rows; a page that needs more is reported.
    let size = BOX_SIZES
        .iter()
        .copied()
        .find(|s| *s >= rows)
        .unwrap_or(64)
        .min(32);
    let mut pins = Vec::new();
    for (f, r) in feeds.iter().zip(&feed_rows) {
        pins.push((f.0.clone(), size.saturating_sub(*r).max(1)));
    }
    for (k, o) in outlets.iter().enumerate() {
        pins.push((o.0.clone(), (2 * size).saturating_sub(k).max(1)));
    }
    let unused = (1..=2 * size)
        .filter(|n| !pins.iter().any(|p| p.1 == *n))
        .collect();
    SidePlan {
        size,
        rows,
        top_y: y_of(&d.guide, profile) - 8.0 - 4.0 * (size as f64 - 1.0),
        pins,
        unused,
    }
}

/// A device kind that only uses a potential: a coil, lamp, horn, heater, motor or resistor never
/// drives the rail its pin is wired to, so the rail keeps its own feed.
fn ends_a_potential(symbol: &str) -> bool {
    symbol.ends_with("_coil")
        || matches!(
            symbol,
            "lamp"
                | "horn"
                | "heater"
                | "motor_3ph"
                | "motor_3ph_6"
                | "braking_resistor"
                | "ptc_chain"
        )
}

fn q(s: &str) -> String {
    format!("{s:?}")
}

fn x_of(col: u32, profile: &StandardProfile) -> f64 {
    profile.frame.origin_mm + f64::from(col.saturating_sub(1)) * profile.frame.column_width_mm
}

/// Where the `k`-th terminal of a row that starts at `x0` stands, as x and a y shift: 8 mm
/// apart. Those that would leave the sheet stand in the 4 mm gaps of the row, and a row with no
/// gap left goes on below from the left.
/// Room for a strip tag such as `=CRN+A1P1-T3` left of a terminal.
const STRIP_TAG_MM: f64 = 24.0;

fn term_slot(x0: f64, k: u32, profile: &StandardProfile) -> (f64, f64) {
    let right = profile.frame.origin_mm
        + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm
        - 8.0;
    let left = profile.frame.origin_mm;
    let x0 = x0.min(right - 4.0).max(left);
    let fit = ((right - x0) / 8.0).floor() as u32 + 1;
    if k < fit {
        return (x0 + 8.0 * f64::from(k), 0.0);
    }
    let gap = k - fit;
    let gaps = ((right - x0 - 4.0) / 8.0).floor() as u32 + 1;
    if gap < gaps {
        return (x0 + 4.0 + 8.0 * f64::from(gap), 0.0);
    }
    // The strip's tag hangs left of the first terminal of the row and must stay in the frame.
    let left = left + STRIP_TAG_MM;
    let per_row = ((right - left) / 8.0).floor() as u32 + 1;
    let rest = gap - gaps;
    (
        left + 8.0 * f64::from(rest % per_row),
        56.0 * f64::from(1 + rest / per_row),
    )
}

/// Where copy `copy` (from 1) of `copies` of a device in column `col` stands: copies stand side
/// by side 20 mm apart, not on top of each other, and a row that would leave the sheet moves left.
fn copy_x(col: u32, copy: usize, copies: usize, profile: &StandardProfile) -> f64 {
    let right = profile.frame.origin_mm
        + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm
        - 8.0;
    let left = profile.frame.origin_mm;
    let gaps = copies.max(1) as f64 - 1.0;
    let x0 = x_of(col, profile).min(right - 20.0 * gaps).max(left);
    let step = if gaps > 0.0 {
        ((right - x0) / gaps).min(20.0)
    } else {
        20.0
    };
    x0 + step * (copy.max(1) as f64 - 1.0)
}

fn y_of(guide: &str, profile: &StandardProfile) -> f64 {
    profile
        .frame
        .guides
        .iter()
        .find(|(r, _)| r == guide)
        .map(|(_, y)| *y)
        .or_else(|| profile.frame.guides.first().map(|(_, y)| *y))
        .unwrap_or(32.0)
}

fn full_tag(p: &Page, tag: &str) -> String {
    format!("{}{}{}", p.function, p.location, tag)
}

/// One wire end.
#[derive(Clone, PartialEq)]
enum End {
    Pin { id: String, pin: String },
    Rail(String),
    Interruption(String),
    Unsupported,
}

/// The motion a page belongs to, as its design names it.
fn motion_of(page: &Page) -> Option<&'static str> {
    ["bridge", "crab", "hoist"]
        .into_iter()
        .find(|m| page.module.contains(m))
}

/// The current a motion's motor breaker is set to, for the breaker that protects the whole motion:
/// the figure its design decided. A page with a second motor breaker (main and fine-lift motor) is
/// left unstated, because the design does not give each breaker its own figure.
fn motor_setting(project: &CraneProject, page: &Page, device: &Device) -> Option<f64> {
    if device.slot != "breaker.mpcb" || !["Q1", "Qd", "Qh"].contains(&device.id.as_str()) {
        return None;
    }
    if page.devices.iter().any(|d| d.id == "Q2") {
        return None;
    }
    let motion = motion_of(page)?;
    let decision = &project
        .decisions
        .iter()
        .find(|d| d.crane == page.crane && d.motion == motion)?
        .decision;
    decision
        .get("protection_setting_a")
        .or_else(|| decision.get("feed_breaker_setting_a"))?
        .number
}

/// The section of a motion's power wire, from the wire size its design derived from the protection
/// setting (our estimate): the wire has a power pin of a breaker, contactor, drive, main switch or
/// motor at one end and a power pin or a terminal, rail or interruption at the other. Control wires
/// and the motor's sensor pins keep the default.
fn power_section(
    project: &CraneProject,
    page: &Page,
    map: &SymbolMap,
    from: &str,
    to: &str,
) -> Option<f64> {
    let motion = if page.module.contains("bridge") {
        "bridge"
    } else if page.module.contains("crab") {
        "crab"
    } else if page.module.contains("hoist") {
        "hoist"
    } else if page.module.contains("supply") || page.template == "main_contactor" {
        "supply"
    } else {
        return None;
    };
    let mm2 = project
        .decisions
        .iter()
        .find(|d| d.crane == page.crane && d.motion == motion)?
        .decision
        .get("wire_mm2")?
        .number?;
    // Some(true): a power pin; Some(false): another device pin; None: neutral (terminal, rail, point).
    let power_end = |text: &str| -> Option<bool> {
        let mut verdict = None;
        for part in text.split('&') {
            let part = part.trim().trim_end_matches(":f");
            // The rail of a motor's winding end (`M_<motor>_<pin>`) is the motor's power pin.
            if let Some(rail) = part.strip_prefix("rail:")
                && let Some(pin) = rail.strip_prefix("M_").and_then(|r| r.rsplit('_').next())
                && is_power_pin(pin)
            {
                verdict = Some(true);
                continue;
            }
            if part.starts_with("rail:") || part.starts_with("ip:") || part.starts_with("term:") {
                continue;
            }
            let (h, pin) = part.split_once('.')?;
            let dev = page.devices.iter().find(|d| d.id == h)?;
            if matches!(
                dev.symbol.as_str(),
                "terminal_strip" | "junction_block" | "junction_column"
            ) {
                continue;
            }
            let power = matches!(
                dev.symbol.as_str(),
                "breaker_3p_motor"
                    | "breaker_3p"
                    | "breaker_4p"
                    | "contactor_3p"
                    | "contactor_4p"
                    | "drive_vfd"
                    | "motor_3ph"
                    | "motor_3ph_6"
                    | "switch_main_3p"
            ) && map.0.contains_key(&dev.symbol)
                && is_power_pin(pin);
            if !power {
                return Some(false);
            }
            verdict = Some(true);
        }
        verdict
    };
    match (power_end(from), power_end(to)) {
        (Some(false), _) | (_, Some(false)) | (None, None) => None,
        _ => Some(mm2),
    }
}

/// A pin name that carries power: a pole number, a phase, or a motor winding end.
fn is_power_pin(pin: &str) -> bool {
    matches!(
        pin,
        "1" | "2" | "3" | "4" | "5" | "6" | "L1" | "L2" | "L3" | "U" | "V" | "W" | "PE"
    ) || (pin.len() == 2 || pin.len() == 3)
        && pin.chars().filter(|c| matches!(c, 'U'..='W')).count() == 1
        && pin
            .chars()
            .all(|c| matches!(c, 'U' | 'V' | 'W' | '1' | '2'))
}

/// What one page has drawn so far besides its devices.
#[derive(Default, Clone)]
struct PageState {
    rails: BTreeSet<String>,
    ips: BTreeSet<String>,
    /// Interruption points a rail feeds straight: ip -> rail. The point stands right under its rail,
    /// so the wire drops straight down and does not run along the rail row past the other feeds.
    ip_under: BTreeMap<String, String>,
    /// `(strip, function, allocated number)` of the page's terminal rows.
    terms: Vec<(String, String, u32)>,
    /// How many times a `(device, function)` was asked for: repeats take the next row.
    asked: BTreeMap<(String, String), usize>,
    /// Terminal elements: id -> (strip, name, x, y).
    term_elems: BTreeMap<String, (String, String, f64, f64)>,
    /// Where the pins wired to each drawn terminal stand, and the terminals that also go to a rail
    /// or interruption point (their places are settled while the wires are written).
    term_partners: BTreeMap<String, Vec<f64>>,
    term_fed: BTreeSet<String>,
    /// Where each device drawing on the page stands, by drawing id.
    device_x: BTreeMap<String, f64>,
    /// How high each device drawing on the page stands, by drawing id.
    device_y: BTreeMap<String, f64>,
    /// Terminals drawn with pin 2 on top, because their field wires come from above.
    turned: BTreeSet<String>,
    /// Where the pins wired to a rail or interruption point stand (`rail:R`, `ip:N` -> their x),
    /// so the feeds are lined up in the order of what they feed and their wires do not cross.
    partners: BTreeMap<String, Vec<f64>>,
    /// Template pins the mapped symbol does not have.
    bad_pins: BTreeSet<String>,
    /// Terminals drawn per device, for the x offset.
    drawn: BTreeMap<String, u32>,
    /// Pins given out by pooled symbols: (device, template pin) -> pin number.
    pooled: BTreeMap<(String, String), usize>,
    /// Rails a device pin drives on this page (`pin -> rail:R`): rail -> the driving pin's text.
    /// The pin is the source of the potential; no feed symbol is drawn for the rail here.
    driven: BTreeMap<String, String>,
    /// The driven rails whose driving pin belongs to a load (see `ends_a_potential`).
    driven_by_load: BTreeSet<String>,
    /// Device pins whose wire leaves downward: (drawing id, pin) -> estimated pin position.
    pin_below: BTreeMap<(String, String), (f64, f64)>,
    /// Numbered box size of every pooled device drawn on the page, by drawing id.
    box_size: BTreeMap<String, usize>,
    /// `(strip, function, number)` of every terminal of the crane, for `term:` ends on pages
    /// that have no strip device.
    cross: Vec<(String, String, u32)>,
}

/// Deals the places of a row of terminals out again in the order of the device pins they are wired
/// to, so their wires run down without crossing. Terminals on a rail or interruption point, and
/// those with no device pin, stay where they are.
impl PageState {
    /// The pin of a drawn terminal that faces down.
    fn lower_pin(&self, id: &str) -> &'static str {
        if self.turned.contains(id) { "1" } else { "2" }
    }
}

/// The terminals to draw with pin 2 on top: the field wires come down from a device above, so
/// into a lower pin they would pass the terminal and loop under it. A terminal whose inner side
/// is also wired from above (a device up there, or an interruption point) stays as it is.
fn turned_terminals(wires: &[(Vec<End>, Vec<End>)], st: &PageState) -> BTreeSet<String> {
    let mut field_above = BTreeSet::new();
    let mut inner_above = BTreeSet::new();
    for (from, to) in wires {
        for (end, other) in from
            .iter()
            .flat_map(|a| to.iter().flat_map(move |b| [(a, b), (b, a)]))
        {
            let End::Pin { id, pin } = end else { continue };
            let Some((.., y)) = st.term_elems.get(id) else {
                continue;
            };
            let above = match other {
                End::Pin { id, .. } => st.device_y.get(id).is_some_and(|d| d < y),
                End::Interruption(_) => true,
                _ => false,
            };
            if above && pin == "2" {
                field_above.insert(id.clone());
            } else if above {
                inner_above.insert(id.clone());
            }
        }
    }
    field_above.difference(&inner_above).cloned().collect()
}

fn line_up_terminals(st: &mut PageState, right: f64) {
    let mut rows: BTreeMap<i64, Vec<(f64, String)>> = BTreeMap::new();
    for (id, at) in &st.term_partners {
        if st.term_fed.contains(id) {
            continue;
        }
        if let Some((.., y)) = st.term_elems.get(id) {
            let mean = at.iter().sum::<f64>() / at.len() as f64;
            rows.entry((*y * 10.0).round() as i64)
                .or_default()
                .push((mean, id.clone()));
        }
    }
    for (y, row) in &mut rows {
        row.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        // The terminals of this row that stay put.
        let fixed: Vec<f64> = st
            .term_elems
            .iter()
            .filter(|(id, t)| {
                (t.3 * 10.0).round() as i64 == *y && !row.iter().any(|(_, moved)| moved == *id)
            })
            .map(|(_, t)| t.2)
            .collect();
        let wanted: Vec<f64> = row.iter().map(|(at, _)| *at).collect();
        let mut places: Vec<f64> = row.iter().map(|(_, id)| st.term_elems[id].2).collect();
        places.sort_by(f64::total_cmp);
        let places = under_partners(&wanted, &fixed, right).unwrap_or(places);
        for ((_, id), x) in row.iter().zip(places) {
            if let Some(t) = st.term_elems.get_mut(id) {
                t.2 = x;
            }
        }
    }
}

/// A place for each terminal near the pin it is wired to (`wanted`, left to right), on the 4 mm
/// grid, 8 mm apart and clear of the terminals that stay put. `None` when the pins are too close
/// together for that to untangle anything, or the row would leave the sheet.
fn under_partners(wanted: &[f64], fixed: &[f64], right: f64) -> Option<Vec<f64>> {
    let (first, last) = (wanted.first()?, wanted.last()?);
    if last - first < 16.0 * (wanted.len() as f64 - 1.0) {
        return None;
    }
    let mut out: Vec<f64> = Vec::with_capacity(wanted.len());
    for at in wanted {
        let mut x = (at / 4.0).round() * 4.0;
        if let Some(prev) = out.last() {
            x = x.max(prev + 8.0);
        }
        while fixed.iter().any(|f| (x - f).abs() < 8.0) {
            x += 4.0;
        }
        out.push(x);
    }
    (out.last()? <= &right).then_some(out)
}

/// The strip a terminal-strip device stands for, read from its note (`strip -T3 ...`).
fn strip_of(note: &str) -> Option<String> {
    let at = note.find("-T")?;
    let digits: String = note[at + 2..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then(|| format!("-T{digits}"))
}

fn ends(
    text: &str,
    inst: u32,
    page: &Page,
    map: &SymbolMap,
    st: &mut PageState,
    unmapped_devices: &BTreeSet<String>,
    profile: &StandardProfile,
) -> Vec<End> {
    text.split('&')
        .map(|part| {
            let part = part.trim();
            // A placeholder the answers did not fill: the wire is reported as skipped, not drawn.
            if part.contains('{') {
                return End::Unsupported;
            }
            // `term:<strip>/<function>` names a terminal of a strip: it is the strip device of
            // the page with that strip, asked for that function.
            let rewritten;
            let mut forced: Option<&Device> = None;
            let part = match part.strip_prefix("term:").and_then(|t| t.split_once('/')) {
                Some((strip, func)) => {
                    let (func, field) = match func.strip_suffix(":f") {
                        Some(f) => (f, ":f"),
                        None => (func, ""),
                    };
                    let dev = page.devices.iter().find(|d| {
                        d.symbol == "terminal_strip" && strip_of(&d.note).as_deref() == Some(strip)
                    });
                    // No strip device on this page: the terminal of the strip, drawn here again.
                    if dev.is_none() || !st.terms.iter().any(|(s, f, _)| s == strip && f == func) {
                        let Some((strip, number)) = st
                            .cross
                            .iter()
                            .find(|(s, f, _)| s == strip && f == func)
                            .map(|(s, _, n)| (s.clone(), *n))
                        else {
                            return End::Unsupported;
                        };
                        let id = format!(
                            "p{}_{}_{}",
                            page.number,
                            strip.trim_start_matches('-'),
                            number
                        );
                        let k = st.drawn.entry(format!("term:{strip}")).or_insert(0);
                        if !st.term_elems.contains_key(&id) {
                            let (x, row_y) = term_slot(x_of(1, profile), *k, profile);
                            *k += 1;
                            st.term_elems.insert(
                                id.clone(),
                                (
                                    strip,
                                    number.to_string(),
                                    x,
                                    y_of("terminals", profile).max(y_of("", profile) + 8.0) + row_y,
                                ),
                            );
                        }
                        return End::Pin {
                            id,
                            pin: if field.is_empty() { "1" } else { "2" }.to_owned(),
                        };
                    }
                    match dev {
                        Some(d) => {
                            forced = Some(d);
                            rewritten = format!("{}.{func}{field}", d.id);
                            rewritten.as_str()
                        }
                        None => return End::Unsupported,
                    }
                }
                None => part,
            };
            if let Some(r) = part.strip_prefix("rail:") {
                if let Some(drv) = st.driven.get(r).cloned()
                    && let Some(end) =
                        ends(&drv, inst, page, map, st, unmapped_devices, profile).pop()
                {
                    return end;
                }
                st.rails.insert(r.to_owned());
                return End::Rail(r.to_owned());
            }
            if part == "PE" {
                st.rails.insert("PE".to_owned());
                return End::Rail("PE".to_owned());
            }
            if let Some(n) = part.strip_prefix("ip:") {
                st.ips.insert(n.to_owned());
                return End::Interruption(n.to_owned());
            }
            let (part, field) = match part.strip_suffix(":f") {
                Some(p) => (p, true),
                None => (part, false),
            };
            let Some((handle, pin)) = part.split_once('.') else {
                return End::Unsupported;
            };
            let Some(d) = forced.or_else(|| page.devices.iter().find(|d| d.id == handle)) else {
                return End::Unsupported;
            };
            if d.symbol == "terminal_strip" {
                let want = strip_of(&d.note);
                let n = st
                    .asked
                    .entry((
                        format!("{handle}{}", if field { ":f" } else { "" }),
                        pin.to_owned(),
                    ))
                    .or_insert(0);
                let rows: Vec<&(String, String, u32)> = st
                    .terms
                    .iter()
                    .filter(|(s, f, _)| f == pin && want.as_ref().is_none_or(|w| w == s))
                    .collect();
                // A terminal used by two wires of one side keeps its row: when the repeats are
                // used up, the last row is taken again.
                let hit = match d.block {
                    Some(k) => rows.get(k as usize - 1),
                    None => rows.get(*n),
                }
                .or(rows.last())
                .map(|r| (*r).clone());
                *n += 1;
                let Some((strip, _, number)) = hit else {
                    return End::Unsupported;
                };
                let id = format!(
                    "p{}_{}_{}_{}",
                    page.number,
                    handle,
                    strip.trim_start_matches('-'),
                    number
                );
                let k = st.drawn.entry(handle.to_owned()).or_insert(0);
                if !st.term_elems.contains_key(&id) {
                    let (x, row_y) = term_slot(x_of(d.col, profile), *k, profile);
                    *k += 1;
                    st.term_elems.insert(
                        id.clone(),
                        (
                            strip,
                            number.to_string(),
                            x,
                            y_of(&d.guide, profile).max(y_of("", profile) + 8.0) + row_y,
                        ),
                    );
                }
                return End::Pin {
                    id,
                    pin: if field { "2" } else { "1" }.to_owned(),
                };
            }
            if unmapped_devices.contains(handle) {
                return End::Unsupported;
            }
            let entry = map.0.get(&d.symbol);
            let pooled_pin;
            let pin = if entry.is_some_and(|e| e.pool) {
                let copies = page.devices.iter().filter(|c| c.id == d.id).count();
                let copy = if copies > 1 && inst > 0 {
                    (inst as usize).min(copies)
                } else {
                    1
                };
                let key = format!("{handle}#{copy}");
                let taken = st.pooled.keys().filter(|(h, _)| *h == key).count();
                let n = *st.pooled.entry((key, pin.to_owned())).or_insert(taken + 1);
                pooled_pin = n.to_string();
                pooled_pin.as_str()
            } else {
                entry
                    .and_then(|e| e.pins.get(pin))
                    .map_or(pin, String::as_str)
            };
            if entry.is_some_and(|e| e.pool) && pin.parse::<usize>().is_ok_and(|n| n > 64) {
                st.bad_pins
                    .insert(format!("{} needs more than 64 pins", d.symbol));
                return End::Unsupported;
            }
            if let Some(known) = entry.filter(|e| !e.pool).and_then(|e| e.known.as_ref())
                && !pin.starts_with('#')
                && !known.iter().any(|k| k == pin)
            {
                st.bad_pins.insert(format!("{} has no pin {pin}", d.symbol));
                return End::Unsupported;
            }
            // A repeated device is drawn once per instance: instance n of a wire takes copy n,
            // a wire of no instance takes the first copy.
            let copies = page.devices.iter().filter(|c| c.id == d.id).count();
            let k = if copies > 1 && inst > 0 {
                (inst as usize).min(copies)
            } else {
                1
            };
            let id = if k == 1 {
                format!("p{}_{}", page.number, d.id)
            } else {
                format!("p{}_{}_{}", page.number, d.id, k)
            };
            st.device_x
                .insert(id.clone(), copy_x(d.col, k, copies, profile));
            st.device_y.insert(id.clone(), y_of(&d.guide, profile));
            let faces = entry.and_then(|e| {
                if e.pool {
                    e.pool_faces.get(st.box_size.get(&id)?)?.get(pin)
                } else {
                    e.faces_down.get(pin)
                }
            });
            if let Some((ox, oy)) = faces {
                st.pin_below.insert(
                    (id.clone(), pin.to_owned()),
                    (
                        copy_x(d.col, k, copies, profile) + ox,
                        y_of(&d.guide, profile) + oy,
                    ),
                );
            }
            End::Pin {
                id,
                pin: pin.to_owned(),
            }
        })
        .collect()
}

/// Where a column of interruption points stands, from the sheet's origin: their names end there.
const IP_COLUMN_MM: f64 = 112.0;
/// The room a long potential name needs under its terminal.
/// No wider than the run gap of a strip (20 mm): the strip is then named once beside the row,
/// not before every terminal, where the tag would print over the terminal to the left.
const FEED_PITCH_MM: f64 = 20.0;
/// Where a spread row stands: below the boxes of the terminal row, above the explanation.
const FEED_ROW_MM: f64 = 212.0;

/// Terminals with long potential names under them stand too close at the strip's own pitch: the
/// names print over each other. Such a row is spread out, in the same order, ending no further
/// right than the sheet allows, and the names move with their terminals. A row too full to fit
/// at that pitch is left as it is.
fn spread_feed_terminals(
    terms: &mut BTreeMap<String, (String, String, f64, f64)>,
    feeds: &BTreeMap<String, BTreeSet<String>>,
    below: &mut BTreeMap<String, (f64, f64)>,
    left: f64,
    right: f64,
) {
    let row_of = |y: f64| (y * 10.0).round() as i64;
    let crowded: BTreeSet<i64> = {
        let mut long: Vec<(i64, f64)> = feeds
            .iter()
            .filter(|(name, _)| name.len() > 4)
            .flat_map(|(_, ids)| ids.iter().filter_map(|id| terms.get(id)))
            .map(|t| (row_of(t.3), t.2))
            .collect();
        long.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        long.windows(2)
            .filter(|w| w[0].0 == w[1].0 && w[1].1 - w[0].1 < FEED_PITCH_MM)
            .map(|w| w[0].0)
            .collect()
    };
    for row in crowded {
        // The terminals that did not fit this row and stand below it come back into it.
        let mut ids: Vec<(f64, String)> = terms
            .iter()
            .filter(|(_, t)| row_of(t.3) >= row)
            .map(|(id, t)| (t.2, id.clone()))
            .collect();
        let base = terms
            .values()
            .filter(|t| row_of(t.3) == row)
            .map(|t| (t.2, t.3))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((first, y)) = base else {
            continue;
        };
        ids.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let span = FEED_PITCH_MM * (ids.len() as f64 - 1.0);
        if span > right - left {
            continue;
        }
        let start = first.min(right - span).max(left + STRIP_TAG_MM);
        for (i, (_, id)) in ids.iter().enumerate() {
            if let Some(t) = terms.get_mut(id) {
                t.2 = start + FEED_PITCH_MM * i as f64;
                t.3 = y.max(FEED_ROW_MM);
            }
        }
    }
    for (name, ids) in feeds {
        let x = ids
            .iter()
            .filter_map(|id| terms.get(id))
            .map(|t| t.2)
            .min_by(f64::total_cmp);
        let y = ids
            .iter()
            .filter_map(|id| terms.get(id))
            .map(|t| t.3 + 16.0)
            .max_by(f64::total_cmp);
        if let (Some(x), Some(y), Some(spot)) = (x, y, below.get_mut(name)) {
            spot.0 = x;
            spot.1 = spot.1.max(y);
        }
    }
}

/// Feeds under neighbouring pins stand a pin pitch apart, too close for their names: each short
/// name that would sit beside an earlier one is lowered until it has room. Long names (the field
/// side of a terminal strip) do not fit this way and are left in their row.
fn stagger_feeds(below: &mut BTreeMap<String, (f64, f64)>) {
    let mut order: Vec<String> = below.keys().filter(|n| n.len() <= 4).cloned().collect();
    order.sort_by(|a, b| below[a].0.total_cmp(&below[b].0).then_with(|| a.cmp(b)));
    let mut placed: Vec<(f64, f64)> = Vec::new();
    for name in order {
        let Some(spot) = below.get_mut(&name) else {
            continue;
        };
        // Never down into the title block at the bottom right, nor onto the explanation.
        let floor = if spot.0 >= 260.0 { 234.0 } else { 250.0 };
        while spot.1 + 10.0 < floor
            && placed
                .iter()
                .any(|(x, y)| (spot.0 - x).abs() < 12.0 && (spot.1 - y).abs() < 8.0)
        {
            spot.1 += 10.0;
        }
        placed.push(*spot);
    }
}

/// A control sheet reads from the supply down: the conditions of a rung above its coil. Module
/// templates name the coil row `switching` and the condition row `relay-or-plc-in`, which lies at
/// the foot of the sheet (under the title block), so on a sheet that holds only loads on the coil
/// rows and only contacts on the condition row, the rows are swapped for the control sheet's own.
/// Enable coils (`plc-or-relay-out`) take the row the loads leave free.
fn coils_below_conditions(project: &CraneProject) -> CraneProject {
    let load = |s: &str| s.ends_with("_coil") || s.starts_with("lamp") || s.starts_with("horn");
    let contact = |s: &str| s.contains("contact") || s.contains("aux");
    let mut out = project.clone();
    for page in &mut out.pages {
        let on = |g: &'static str| page.devices.iter().filter(move |d| d.guide == g);
        let control = page.kind == PageKind::Circuit
            && on("switching").next().is_some()
            && on("relay-or-plc-in").next().is_some()
            && on("switching").all(|d| load(&d.symbol))
            && on("plc-or-relay-out").all(|d| load(&d.symbol))
            && on("relay-or-plc-in").all(|d| contact(&d.symbol))
            && ["terminals", "cable-external", "plug-external"]
                .iter()
                .all(|g| page.devices.iter().all(|d| d.guide != *g));
        if !control {
            // Elsewhere the foot row still keeps its wiring clear of the explanation text,
            // unless cables or plugs stand in the space above it.
            if ["cable-external", "plug-external"]
                .iter()
                .all(|g| page.devices.iter().all(|d| d.guide != *g))
            {
                for d in &mut page.devices {
                    if d.guide == "relay-or-plc-in" {
                        d.guide = "foot-row".to_owned();
                    }
                }
            }
            continue;
        }
        for d in &mut page.devices {
            let row = match d.guide.as_str() {
                "switching" => "control-load",
                "relay-or-plc-in" => "control-condition",
                "plc-or-relay-out" => "control-enable",
                _ => continue,
            };
            d.guide = row.to_owned();
        }
    }
    out
}

/// Makes the five spec texts of the project.
pub fn emit(
    project: &CraneProject,
    profile: &StandardProfile,
    map: &SymbolMap,
    info: &EmitInfo,
) -> Emitted {
    let project = &coils_below_conditions(project);
    let mut out = Emitted::default();
    let mut example = String::new();
    let mut devices = String::new();
    let mut articles = String::new();
    let mut slots: BTreeSet<String> = BTreeSet::new();
    let mut panels: BTreeSet<String> = BTreeSet::new();
    let mut drawing = String::new();
    let mut wiring = String::new();
    let _ = writeln!(
        example,
        "schema = 1\nid = {}\nname = {}\ndescription = {}\nplant = {}\ncabinet = @CABINET@\nsupply_v = {:?}\nshort_circuit_ka = 10.0\ndefault_mm2 = 1.5\nreports = true\nsplit_fanouts = true\nroute_detours = true\n",
        q(&info.id),
        q(&info.name),
        q(&info.description),
        q(&info.plant),
        info.supply_v
    );
    // What the cover sheets can be filled with from the answers: the rest is the engineer's.
    let mut properties = info.properties.clone();
    properties
        .entry(novo_reports::front_keys::KIND.to_owned())
        .or_insert_with(|| "crane".to_owned());
    if let Some(Val::Text(v)) = project
        .instances
        .iter()
        .find_map(|i| i.ctx.get("control_voltage"))
    {
        properties
            .entry(novo_reports::front_keys::CONTROL.to_owned())
            .or_insert_with(|| v.replace("V_", " V "));
    }
    // The program sorts pages by group code; this keeps the supply in front, as numbered.
    properties
        .entry(novo_core::PAGE_GROUP_ORDER.to_owned())
        .or_insert_with(|| super::pages::GROUPS_FIRST.join(","));
    // The design report travels with the project; a generated page lays it out.
    properties
        .entry(novo_reports::DESIGN_REPORT_PROPERTY.to_owned())
        .or_insert_with(|| super::report::design_markdown(project, &info.name));
    if !project.checklist.is_empty() {
        properties
            .entry(novo_reports::CHECKLIST_PROPERTY.to_owned())
            .or_insert_with(|| project.checklist.clone());
    }
    let _ = writeln!(example, "[properties]");
    for (k, v) in &properties {
        let _ = writeln!(example, "{} = {}", q(k), q(v));
    }
    example.push('\n');
    let ipnames = interruption_names(project);
    // Two cranes in one project are two installations: each has its own potentials. With equal
    // names the program would take them for one net, and one pendant would drive both cranes.
    let several = project
        .pages
        .iter()
        .filter(|p| p.crane > 0)
        .map(|p| p.crane)
        .collect::<BTreeSet<_>>()
        .len()
        > 1;
    let potential_name = |crane: u32, name: &str| {
        // One protective earth joins both.
        if several && crane > 0 && name != "PE" {
            format!("C{crane}.{name}")
        } else {
            name.to_owned()
        }
    };
    let mut all_rails: BTreeSet<String> = BTreeSet::new();
    // Potentials that wires define themselves (`potential` on a module wire).
    let mut wire_potentials: BTreeSet<String> = BTreeSet::new();
    let mut used_cables: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut cable_mm2: BTreeMap<String, f64> = BTreeMap::new();
    // Per cable, the positions (in wire order) of the wires that carry protective earth: those cores are green-yellow.
    let mut term_keys: BTreeMap<String, String> = BTreeMap::new();
    let mut strip_blocks: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen_tags: BTreeSet<String> = BTreeSet::new();
    let mut sheets: Vec<_> = project.pages.iter().filter(|p| !p.is_slot()).collect();
    sheets.sort_by_key(|p| p.number);
    for page in sheets {
        let _ = writeln!(
            example,
            "[[page]]\nname = {}\ntitle = {}\nstructure = {}\n{}\n",
            q(&page.number.to_string()),
            q(&page.title),
            q(&format!("{}{}", page.function, page.location)),
            page_facts(profile)
        );
        let pg = page.number.to_string();
        furniture(&mut drawing, &pg, &page.explain, profile);
        let mut unmapped_devices = BTreeSet::new();
        let mut copies: BTreeMap<String, usize> = BTreeMap::new();
        let mut box_size: BTreeMap<String, usize> = BTreeMap::new();
        let mut side_plans: BTreeMap<String, SidePlan> = BTreeMap::new();
        let mut pass_targets: Vec<PassTarget> = Vec::new();
        for d in &page.devices {
            // A terminal strip is drawn through its terminals, not as a device.
            if d.symbol == "terminal_strip" {
                continue;
            }
            let Some(entry) = map.0.get(&d.symbol) else {
                out.unmapped.insert(d.symbol.clone());
                unmapped_devices.insert(d.id.clone());
                continue;
            };
            let tag = match &d.home {
                Some((f, l)) => format!("{f}{l}{}", d.tag),
                None => full_tag(page, &d.tag),
            };
            let parent_tag = d.parent.is_some() || d.tag.is_empty();
            if !parent_tag && seen_tags.insert(tag.clone()) {
                let kind = if d.slot.is_empty() {
                    &d.symbol
                } else {
                    &d.slot
                };
                slots.insert(kind.clone());
                let article = format!("article = {}\n", q(&format!("GEN-{kind}")));
                let location = location_of(&tag);
                if is_panel(location) {
                    panels.insert(location.to_owned());
                }
                let connector = if entry.connector {
                    "connector = true\n"
                } else {
                    ""
                };
                // A junction or distribution block only passes the neutral on.
                let carrier = d.symbol == "junction_block"
                    || d.symbol == "junction_column"
                    || d.slot == "distribution.block";
                // What is not in a panel, or is wired to one from the machine, never stands on a
                // plate.
                let field = !is_panel(location) || is_field_slot(kind);
                let mut text_props = Vec::new();
                if carrier {
                    text_props.push("\"crane.neutral\" = \"carrier\"".to_owned());
                }
                if field {
                    text_props.push(format!("{} = \"field\"", novo_layout::site::SITE_KEY));
                }
                let text_props = if text_props.is_empty() {
                    String::new()
                } else {
                    format!("text_props = {{ {} }}\n", text_props.join(", "))
                };
                let props = motor_setting(project, page, d)
                    .map(|a| format!("props = {{ setting_a = {a:?} }}\n"))
                    .unwrap_or_default();
                let _ = writeln!(
                    devices,
                    "[[device]]\ntag = {}\ndescription = {}\n{article}{connector}{text_props}{props}",
                    q(&tag),
                    q(&d.note)
                );
            }
            // A device that repeats keeps its plain id on the first copy.
            let copy_no = &{
                let k = copies.entry(d.id.clone()).or_insert(0usize);
                *k += 1;
                *k
            };
            let side = if entry.side && *copy_no == 1 {
                Some(plan_side(page, d, map, profile))
            } else {
                None
            };
            let _ = writeln!(
                drawing,
                "[[element]]\nkind = \"symbol\"\npage = {}\nid = {}\nsymbol = {}\nat = [{:?}, {:?}]\ntag = {}\n",
                q(&pg),
                q(&if *copy_no == 1 {
                    format!("p{}_{}", page.number, d.id)
                } else {
                    format!("p{}_{}_{}", page.number, d.id, *copy_no)
                }),
                q(&if entry.pool {
                    // The smallest numbered box that holds the pins the wires use.
                    let family = entry.library.trim_end_matches(|c: char| c.is_ascii_digit());
                    let want = pins_asked(page, &d.id, *copy_no).max(1);
                    let size = side.as_ref().map_or_else(
                        || BOX_SIZES.iter().copied().find(|s| *s >= want).unwrap_or(64),
                        |p| p.size,
                    );
                    box_size.insert(
                        if *copy_no == 1 {
                            format!("p{}_{}", page.number, d.id)
                        } else {
                            format!("p{}_{}_{}", page.number, d.id, *copy_no)
                        },
                        size,
                    );
                    format!("{family}{size}")
                } else {
                    entry.library.clone()
                }),
                // Copies of a repeated device stand side by side, not on top of each other.
                // A junction column keeps its column: its wires are planned from there.
                if side.is_some() {
                    x_of(d.col, profile) + 20.0 * (*copy_no as f64 - 1.0)
                } else {
                    copy_x(
                        d.col,
                        *copy_no,
                        page.devices.iter().filter(|c| c.id == d.id).count(),
                        profile,
                    )
                },
                side.as_ref()
                    .map_or_else(|| y_of(&d.guide, profile), |p| p.top_y),
                q(&tag)
            );
            let mut spare: Vec<String> = d
                .optional_pins
                .iter()
                .map(|p| q(entry.pins.get(p).map_or(p.as_str(), String::as_str)))
                .collect();
            if let Some(plan) = side {
                if plan.rows > 32 {
                    out.bad_pins
                        .insert(format!("{} needs more than 32 rows", d.symbol));
                }
                // The pins of the column no wire uses are spare.
                spare.extend(plan.unused.iter().map(|n| q(&n.to_string())));
                side_plans.insert(format!("{}#1", d.id), plan);
            }
            if !spare.is_empty() {
                // Spare pins, under the names of the library symbol.
                let _ = writeln!(drawing, "optional_pins = [{}]\n", spare.join(", "));
            }
            if !entry.pass.is_empty()
                || !entry.pass_suffixes.is_empty()
                || entry.pass_feed
                || !d.pass.is_empty()
            {
                // The pass groups need the pin numbers the wires give out: filled in below.
                let elid = if *copy_no == 1 {
                    format!("p{}_{}", page.number, d.id)
                } else {
                    format!("p{}_{}_{}", page.number, d.id, *copy_no)
                };
                let _ = writeln!(drawing, "@@PASS:{elid}@@");
                pass_targets.push((
                    elid,
                    d.id.clone(),
                    *copy_no,
                    d.symbol.clone(),
                    d.pass.clone(),
                ));
            }
        }
        let mut pooled: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (key, plan) in &side_plans {
            for (pin, n) in &plan.pins {
                pooled.insert((key.clone(), pin.clone()), *n);
            }
        }
        let mut st = PageState {
            pooled,
            box_size,
            terms: terminals_of(project, page),
            cross: project
                .terminals
                .iter()
                .filter(|t| t.crane == page.crane)
                .map(|t| (t.strip.clone(), t.func.clone(), t.number))
                .collect(),
            ..PageState::default()
        };
        let page_cables: Vec<&super::assemble::CableEntry> = project
            .cables
            .iter()
            .filter(|c| c.page == page.number)
            .collect();
        // A device pin wired to a rail drives it; the rail is then a carrier, not a source. Only
        // when another wire of the page uses the rail: otherwise the feed stays, the pin's link.
        let rail_uses = |r: &str| {
            page.wires
                .iter()
                .filter(|w| {
                    [&w.from, &w.to].iter().any(|e| {
                        e.split('&')
                            .any(|p| p.trim().strip_prefix("rail:") == Some(r))
                    })
                })
                .count()
        };
        for w in &page.wires {
            if let Some(r) = w.to.trim().strip_prefix("rail:")
                && let Some((h, _)) = w.from.split_once('.')
                && !w.from.contains('&')
                && !w.from.starts_with("rail:")
                && !w.from.starts_with("term:")
                && !w.from.starts_with("ip:")
                && page
                    .devices
                    .iter()
                    .any(|d| d.id == h && d.symbol != "terminal_strip")
                && rail_uses(r) > 1
            {
                st.driven
                    .entry(r.to_owned())
                    .or_insert_with(|| w.from.clone());
                // A coil or lamp cannot supply the rail: the rail's potential is then defined on
                // the wires that join it, not by the pin.
                if page
                    .devices
                    .iter()
                    .any(|d| d.id == h && ends_a_potential(&d.symbol))
                {
                    st.driven_by_load.insert(r.to_owned());
                }
            }
        }
        let mut below: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        let mut not_below: BTreeSet<String> = BTreeSet::new();
        // Which terminals to turn is known only once every wire has its ends: try them out on a
        // copy of the page first, so the real pass gives out the same rows and pins.
        {
            let mut trial = st.clone();
            let pairs: Vec<(Vec<End>, Vec<End>)> = page
                .wires
                .iter()
                .map(|w| {
                    let mut end = |text| {
                        ends(
                            text,
                            w.cable_n,
                            page,
                            map,
                            &mut trial,
                            &unmapped_devices,
                            profile,
                        )
                    };
                    (end(&w.from), end(&w.to))
                })
                .collect();
            st.turned = turned_terminals(&pairs, &trial);
        }
        // The terminals whose lower side each rail stands under.
        let mut feed_terms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for w in &page.wires {
            // The cable this wire is a core of: the n-th cable of its class on the page.
            let cable_tag = w.cable.as_deref().and_then(|key| {
                let class = key.split(':').next().unwrap_or_default();
                let of_class: Vec<_> = page_cables.iter().filter(|c| c.class == class).collect();
                // Several cables of one class on a page (two motors of one hoist): a wire that
                // names the terminal device of one of them (`M:Xm2`) is a core of that cable.
                let by_device = key
                    .split_once(':')
                    .filter(|_| w.cable_n == 0)
                    .and_then(|(_, dev)| of_class.iter().find(|c| c.from == dev));
                let c = by_device
                    .or_else(|| of_class.get((w.cable_n.max(1) - 1) as usize))
                    .or(of_class.last())?;
                (!c.name.is_empty()).then(|| {
                    (
                        format!(
                            "{}{}{}",
                            info.plant,
                            crane_location(c.crane, profile).trim_end_matches('-'),
                            c.name
                        ),
                        c.cores.clone(),
                    )
                })
            });
            let from = ends(
                &w.from,
                w.cable_n,
                page,
                map,
                &mut st,
                &unmapped_devices,
                profile,
            );
            let to = ends(
                &w.to,
                w.cable_n,
                page,
                map,
                &mut st,
                &unmapped_devices,
                profile,
            );
            for a in &from {
                for b in &to {
                    if a == b {
                        // The driving pin of a rail, wired to its own rail.
                        continue;
                    }
                    let (mut fa, mut fb) = (end_text(a, page), end_text(b, page));
                    for (end, other) in [(a, b), (b, a)] {
                        if let End::Pin { id: term, .. } = end
                            && st.term_elems.contains_key(term)
                        {
                            match other {
                                End::Pin { id, pin } => {
                                    if let Some(x) = st.device_x.get(id) {
                                        // Pins of one device follow each other by number.
                                        let at = x + pin.parse::<f64>().unwrap_or(0.0) * 1e-3;
                                        st.term_partners.entry(term.clone()).or_default().push(at);
                                    }
                                }
                                _ => {
                                    st.term_fed.insert(term.clone());
                                }
                            }
                        }
                        let key = match end {
                            End::Rail(r) => format!("rail:{r}"),
                            End::Interruption(n) => format!("ip:{n}"),
                            _ => continue,
                        };
                        let End::Pin { id, .. } = other else { continue };
                        let x = st
                            .term_elems
                            .get(id)
                            .map(|t| t.2)
                            .or_else(|| st.device_x.get(id).copied());
                        if let Some(x) = x {
                            st.partners.entry(key).or_default().push(x);
                        }
                    }
                    if let (End::Rail(r), End::Interruption(n))
                    | (End::Interruption(n), End::Rail(r)) = (a, b)
                        && !st.ip_under.values().any(|u| u == r)
                    {
                        st.ip_under.entry(n.clone()).or_insert_with(|| r.clone());
                    }
                    // A rail wired to pins whose wire leaves downward (field-side terminal pins,
                    // downward device pins) has a second feed below them, so no wire turns back.
                    for (r, other, text) in [(a, b, &mut fa), (b, a, &mut fb)] {
                        let End::Rail(name) = r else { continue };
                        let spot = match other {
                            End::Pin { id, pin }
                                if st.term_elems.contains_key(id) && pin == st.lower_pin(id) =>
                            {
                                let (_, _, x, y) = &st.term_elems[id];
                                Some((*x, *y + 16.0))
                            }
                            End::Pin { id, pin } => st
                                .pin_below
                                .get(&(id.clone(), pin.clone()))
                                .map(|(x, y)| (*x, *y + 8.0)),
                            _ => None,
                        };
                        if let End::Pin { id, pin } = other
                            && st.term_elems.contains_key(id)
                            && pin == st.lower_pin(id)
                        {
                            feed_terms
                                .entry(name.clone())
                                .or_default()
                                .insert(id.clone());
                        }
                        match spot {
                            Some((x, y)) => {
                                let e = below.entry(name.clone()).or_insert((x, y));
                                e.0 = e.0.min(x);
                                e.1 = e.1.max(y);
                                *text = Some(format!("p{}_rail_{name}_dn:#0", page.number));
                            }
                            None => {
                                not_below.insert(name.clone());
                            }
                        }
                    }
                    match (fa, fb) {
                        (Some(fa), Some(fb)) => {
                            let cable_line = match &cable_tag {
                                Some((tag, descr)) => {
                                    let e = used_cables
                                        .entry(tag.clone())
                                        .or_insert((0usize, descr.clone()));
                                    e.0 += 1;
                                    format!("cable = {}\n", q(tag))
                                }
                                None => String::new(),
                            };
                            let load_rail = [&w.from, &w.to].iter().find_map(|e| {
                                e.trim()
                                    .strip_prefix("rail:")
                                    .filter(|r| st.driven_by_load.contains(*r))
                                    .map(str::to_owned)
                            });
                            // A pin that makes a voltage of its own defines it on the wires it feeds.
                            let source = [&w.from, &w.to]
                                .iter()
                                .flat_map(|e| e.split('&'))
                                .find_map(|part| {
                                    let (h, pin) =
                                        part.trim().trim_end_matches(":f").split_once('.')?;
                                    let dev = page.devices.iter().find(|d| d.id == h)?;
                                    map.0.get(&dev.symbol)?.sources.get(pin).cloned()
                                });
                            let potential_line = match w
                                .potential
                                .as_ref()
                                .or(source.as_ref())
                                .or(load_rail.as_ref())
                            {
                                Some(name) => {
                                    let name = potential_name(page.crane, name);
                                    let line = format!("potential = {}\n", q(&name));
                                    wire_potentials.insert(name);
                                    line
                                }
                                None => String::new(),
                            };
                            let section = power_section(project, page, map, &w.from, &w.to);
                            let mm2_line = match section {
                                Some(mm2) => {
                                    if let Some((tag, _)) = &cable_tag {
                                        let e = cable_mm2.entry(tag.clone()).or_insert(mm2);
                                        *e = e.max(mm2);
                                    }
                                    format!("mm2 = {mm2}\n")
                                }
                                None => String::new(),
                            };
                            let _ = writeln!(
                                wiring,
                                "[[wire]]\npage = {}\nfrom = {}\nto = {}\n{mm2_line}{cable_line}{potential_line}",
                                q(&pg),
                                q(&fa),
                                q(&fb)
                            );
                        }
                        _ => out
                            .skipped_wires
                            .push(format!("page {}: {} -> {}", page.number, w.from, w.to)),
                    }
                }
            }
        }
        for (elid, handle, copy_no, symbol, device_pass) in &pass_targets {
            let Some(entry) = map.0.get(symbol) else {
                continue;
            };
            let key = format!("{handle}#{copy_no}");
            let used = pins_used(page, handle, *copy_no);
            let name_of = |pin: &str| -> Option<String> {
                if entry.pool {
                    st.pooled
                        .get(&(key.clone(), pin.to_owned()))
                        .map(ToString::to_string)
                } else {
                    Some(entry.pins.get(pin).map_or(pin, String::as_str).to_owned())
                }
            };
            let mut groups: Vec<Vec<String>> = Vec::new();
            for g in entry.pass.iter().chain(device_pass) {
                let g: Vec<&String> = g.iter().filter(|p| used.contains(*p)).collect();
                if g.len() >= 2 {
                    groups.push(g.into_iter().cloned().collect());
                }
            }
            for [a, b] in &entry.pass_suffixes {
                for p in used.iter().filter(|p| p.ends_with(a.as_str())) {
                    let other = format!("{}{b}", &p[..p.len() - a.len()]);
                    if used.contains(&other) {
                        groups.push(vec![p.clone(), other]);
                    }
                }
            }
            if entry.pass_feed {
                for f in used.iter().filter(|p| !p.contains('_')) {
                    let outlets: Vec<String> = used
                        .iter()
                        .filter(|o| {
                            o.strip_prefix(f.as_str())
                                .is_some_and(|r| r.starts_with('_'))
                        })
                        .cloned()
                        .collect();
                    if !outlets.is_empty() {
                        let mut g = vec![f.clone()];
                        g.extend(outlets);
                        groups.push(g);
                    }
                }
            }
            let named: Vec<String> = groups
                .iter()
                .filter_map(|g| {
                    let names: Vec<String> = g.iter().filter_map(|p| name_of(p)).collect();
                    (names.len() >= 2).then(|| {
                        let q: Vec<String> = names.iter().map(|n| format!("{n:?}")).collect();
                        format!("[{}]", q.join(", "))
                    })
                })
                .collect();
            let text = if named.is_empty() {
                String::new()
            } else {
                format!("pass = [{}]", named.join(", "))
            };
            drawing = drawing.replace(&format!("@@PASS:{elid}@@"), &text);
        }
        let top = y_of("", profile) - 8.0;
        // Feeds and interruption points stand in one row; more than the sheet's columns close the
        // pitch up so none leaves the frame.
        let slots = st.rails.len() + st.ips.len();
        let right = profile.frame.origin_mm
            + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm
            - 20.0;
        let pitch =
            if slots as f64 * profile.frame.column_width_mm > right - profile.frame.origin_mm {
                ((right - profile.frame.origin_mm) / slots as f64).max(10.0)
            } else {
                profile.frame.column_width_mm
            };
        out.bad_pins.extend(st.bad_pins.iter().cloned());
        // Left to right in the order of the pins they are wired to; the rest follow by name.
        let along = |key: String| {
            st.partners
                .get(&key)
                .map_or(f64::MAX, |x| x.iter().sum::<f64>() / x.len() as f64)
        };
        let mut rails: Vec<&String> = st.rails.iter().collect();
        rails.sort_by(|a, b| along(format!("rail:{a}")).total_cmp(&along(format!("rail:{b}"))));
        let mut ips: Vec<&String> = st.ips.iter().collect();
        ips.sort_by(|a, b| along(format!("ip:{a}")).total_cmp(&along(format!("ip:{b}"))));
        let sheet_right = profile.frame.origin_mm
            + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm
            - 8.0;
        spread_feed_terminals(
            &mut st.term_elems,
            &feed_terms,
            &mut below,
            profile.frame.origin_mm,
            // The last feed symbol and its name stay inside the frame.
            sheet_right - 8.0,
        );
        stagger_feeds(&mut below);
        for (i, r) in rails.iter().copied().enumerate() {
            let potential = potential_name(page.crane, r);
            all_rails.insert(potential.clone());
            let pe = r == "PE";
            if let Some((x, y)) = below.get(r) {
                // Pin at the top of the upside-down feed, under the pins it serves.
                let _ = writeln!(
                    drawing,
                    "[[element]]\nkind = \"feed\"\npage = {}\nid = {}\npotential = {}\nat = [{:?}, {:?}]\npe = {pe}\ndown = true\n",
                    q(&pg),
                    q(&format!("p{}_rail_{r}_dn", page.number)),
                    q(&potential),
                    x + 2.0,
                    y
                );
            }
            if below.contains_key(r) && !not_below.contains(r) {
                continue;
            }
            let _ = writeln!(
                drawing,
                "[[element]]\nkind = \"feed\"\npage = {}\nid = {}\npotential = {}\nat = [{:?}, {:?}]\npe = {pe}\n",
                q(&pg),
                q(&format!("p{}_rail_{r}", page.number)),
                q(&potential),
                // Off the device columns and the 4 mm terminal pitch, so a feed faces no pin or terminal below it.
                profile.frame.origin_mm + i as f64 * pitch + 2.0,
                top
            );
        }
        // Several points with few rails along the top stand in a column of their own at the left:
        // spread over the top, their long names are crossed by each other's wires.
        let top_rails = rails
            .iter()
            .filter(|r| !(below.contains_key(**r) && !not_below.contains(**r)))
            .count();
        let ip_column =
            ips.len() >= 3 && top_rails <= 2 && ips.iter().all(|n| !st.ip_under.contains_key(*n));
        let ip_name = |n: &String| {
            ipnames
                .get(&(page.number, n.clone()))
                .cloned()
                .unwrap_or_else(|| format!("{}{}-{n}", page.function, page.location))
        };
        // A name written to the right of its point must end inside the frame.
        let edge = profile.frame.origin_mm
            + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm
            - 12.0;
        for (i, n) in ips.iter().copied().enumerate() {
            let under = st
                .ip_under
                .get(n)
                .filter(|r| !(below.contains_key(*r) && !not_below.contains(*r)))
                .and_then(|r| rails.iter().position(|x| *x == r));
            // A point in the row of its own takes its wire straight down: its pin is below and
            // its name to the right. Points in a column or under a feed keep the pin on top.
            let down = !ip_column && under.is_none();
            let x = if ip_column {
                profile.frame.origin_mm + IP_COLUMN_MM
            } else if let Some(at) = under {
                profile.frame.origin_mm + at as f64 * pitch + 2.0
            } else {
                let slot = profile.frame.origin_mm + (i + st.rails.len()) as f64 * pitch + 4.0;
                let name = ip_name(n).chars().count() as f64 * 1.6 + 5.0;
                slot.min(edge - name - 8.0 * (ips.len() - 1 - i) as f64)
                    .max(profile.frame.origin_mm + 4.0)
            };
            // Neighbouring names are longer than the pitch, so they step down in three rows.
            let step = if ip_column { i } else { i % 3 };
            let _ = writeln!(
                drawing,
                "[[element]]\nkind = \"interruption\"\npage = {}\nid = {}\nname = {}\nat = [{x:?}, {:?}]\nleaves_down = {down}\n",
                q(&pg),
                q(&format!("p{}_ip_{n}", page.number)),
                q(&ip_name(n)),
                top + 16.0 + 10.0 * step as f64
            );
        }
        line_up_terminals(&mut st, sheet_right);
        for (id, (strip, name, x, y)) in &st.term_elems {
            // A strip stands on the plate of the crane's main panel.
            let tag = format!(
                "{}{}P1{strip}",
                info.plant,
                crane_location(page.crane, profile)
            );
            *strip_blocks.entry(tag.clone()).or_insert(0usize) += 1;
            panels.insert(location_of(&tag).to_owned());
            term_keys.insert(id.clone(), format!("{tag}:{name}"));
            // A turned terminal is placed from its lower pin, so both pins stay where they were.
            let (y, turned) = if st.turned.contains(id) {
                (*y + 8.0, "turned = true\n")
            } else {
                (*y, "")
            };
            let _ = writeln!(
                drawing,
                "[[element]]\nkind = \"terminal\"\npage = {}\nid = {}\nstrip = {}\nname = {}\nsymbol = \"terminal\"\nat = [{:?}, {:?}]\n{turned}",
                q(&pg),
                q(id),
                q(&tag),
                q(name),
                x,
                y
            );
        }
    }
    let base = |name: &str| match name.split_once('.') {
        Some((crane, rest)) if several && crane.starts_with('C') => rest.to_owned(),
        _ => name.to_owned(),
    };
    for r in &all_rails {
        let kind = match base(r).as_str() {
            "PE" => "protective_earth",
            "N" => "neutral",
            _ => "signal",
        };
        let _ = writeln!(
            example,
            "[[potential]]\nname = {}\nkind = {}\n",
            q(r),
            q(kind)
        );
    }
    for name in wire_potentials.difference(&all_rails) {
        let kind = match base(name).as_str() {
            "DC_LINK_P" => "dc_positive",
            "DC_LINK_N" => "dc_negative",
            _ => "signal",
        };
        let _ = writeln!(
            example,
            "[[potential]]\nname = {}\nkind = {}\n",
            q(name),
            q(kind)
        );
    }
    for (tag, blocks) in &strip_blocks {
        let _ = writeln!(example, "[[strip]]\ntag = {}\nblocks = {blocks}\n", q(tag));
    }
    // The open points page: what the engineer must look at. With nothing to settle there is none
    // (it would sit ahead of the circuits saying "None.").
    if !project.problems.is_empty() {
        let _ = writeln!(
            example,
            "[[page]]\nname = \"OP\"\ntitle = \"Open points\"\nstructure = {}\n{}\n",
            q(&format!("{}@OPEN_POINTS@", info.plant)),
            page_facts(profile)
        );
        let _ = writeln!(
            drawing,
            "[[element]]\nkind = \"text\"\npage = \"OP\"\nid = \"op_text\"\ntext = {}\nat = [{:?}, 24.0]\n",
            q(&project.problems.join("\n")),
            profile.frame.origin_mm
        );
        furniture(
            &mut drawing,
            "OP",
            "Points the generator could not settle; each needs a decision or a template change.",
            profile,
        );
    }
    // Generic planning articles by slot: no maker part is chosen here.
    for slot in &slots {
        let _ = writeln!(
            articles,
            "[[article]]\nid = {}\ndescription = {}\nsize = [45.0, 90.0, 60.0]\nloss_w = 2.0\ngeneric = true\nreason = \"planning article from the part slot, replace by a catalogue part\"\n",
            q(&format!("GEN-{slot}")),
            q(&format!("Planning article for slot {slot}"))
        );
    }
    devices = format!("{articles}{devices}");
    let pe_cores = protective_cores(&wiring, &term_keys);
    // The cables that have cores: one core per wire, length to be confirmed.
    for (tag, (cores, descr)) in &used_cables {
        let pe = pe_cores.get(tag);
        // The first protective wire takes the green-yellow core; any further one stays numbered.
        let names: Vec<String> = (1..=*cores)
            .map(|i| match pe.and_then(|v| v.first()) {
                Some(&k) if k + 1 == i => q("GNYE"),
                _ => q(&i.to_string()),
            })
            .collect();
        let _ = writeln!(
            wiring,
            "[[cable]]\ntag = {}\ncores = [{}]\nmm2 = {}\nlength_m = 0.0\ndescription = {}\n",
            q(tag),
            names.join(", "),
            cable_mm2.get(tag).copied().unwrap_or(1.5),
            q(&format!("{descr}; length to be confirmed"))
        );
    }
    // The example's cabinet is the first panel; every further panel is its own enclosure.
    let panels = panel_order(&panels);
    let main = panels.first().unwrap_or(&info.cabinet);
    example = example
        .replacen("@CABINET@", &q(main), 1)
        .replace("@OPEN_POINTS@", main);
    // The room in front is a planning assumption: a wide door (the biggest stock sizes) swings
    // through more than the default 800 mm.
    let mut cabinet =
        "free_space = 0.2\nduct_allowance = 0.2\nauto_entries = false\nfront_clearance_mm = 1600.0\nducted_only = true\n"
            .to_owned();
    for location in panels.iter().skip(1) {
        let _ = writeln!(
            cabinet,
            "\n[[section]]\nlocation = {}\nstandalone = true",
            q(location)
        );
    }
    out.texts = Some(SpecTexts {
        example,
        devices,
        drawing,
        wiring,
        cabinet,
    });
    out
}

/// The height index guides the crane checks require, and the profile guide role each one is.
const GUIDE_NAMES: [(&str, &str); 7] = [
    ("supply_rails", "power-in"),
    ("first_component_row", "protection"),
    ("terminal_height", "terminals"),
    ("cable", "cable-external"),
    ("plug", "plug-external"),
    ("relay_plc_input_row", "relay-or-plc-in"),
    ("function_text", "function-text"),
];

/// The longest line of an explanation: wider would run into the title block or off the sheet.
const EXPLAIN_COLUMNS: usize = 150;

/// The page properties the crane checks read: the height index guides the profile places and the
/// column titles. They are facts about the sheet, not drawing, so nothing of them is drawn.
fn page_facts(profile: &StandardProfile) -> String {
    let guides: Vec<&str> = GUIDE_NAMES
        .iter()
        .filter(|(_, role)| profile.frame.guides.iter().any(|(r, _)| r == role))
        .map(|(name, _)| *name)
        .collect();
    format!(
        "properties = {{ \"crane.guides\" = {}, \"crane.column_titles\" = true }}\n",
        q(&guides.join(" "))
    )
}

/// `text` in lines of at most `columns` characters, broken between words.
fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= columns => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// The explanation text of a sheet, wrapped, in the function-text band.
fn furniture(drawing: &mut String, pg: &str, explain: &str, profile: &StandardProfile) {
    let lines = wrap(explain, EXPLAIN_COLUMNS);
    if lines.is_empty() {
        return;
    }
    // Further lines move the block up, so its last line stays where one line would sit.
    let y = y_of("function-text", profile) + 6.0 - 4.0 * (lines.len() - 1) as f64;
    let _ = writeln!(
        drawing,
        "[[element]]\nkind = \"text\"\npage = {}\ntext = {}\nat = [{:?}, {:?}]\nproperties = {{ \"crane.explanation\" = true }}\n",
        q(pg),
        q(&lines.join("\n")),
        profile.frame.origin_mm,
        y
    );
}

/// The full, explicit name of every interruption point: function, location and name of the first
/// page of its pair, so both ends carry the same name and a move of one page keeps the pair.
fn interruption_names(project: &CraneProject) -> BTreeMap<(u32, String), String> {
    use super::pairing::{Point, pair_scoped};
    let mut points = Vec::new();
    let mut at = Vec::new();
    let mut scope_of = Vec::new();
    for (pi, page) in project.pages.iter().enumerate() {
        for name in &page.points {
            scope_of.push((page.crane, page.unit));
            points.push(Point {
                name: name.clone(),
                page: page.number,
            });
            at.push(pi);
        }
    }
    let full = |i: usize| {
        let page = &project.pages[at[i]];
        format!("{}{}-{}", page.function, page.location, points[i].name)
    };
    // Collecting lines are never paired: they are named below.
    let paired: Vec<usize> = (0..points.len())
        .filter(|&i| !points[i].name.starts_with(BUS_PREFIX))
        .collect();
    let (pairs, left) = pair_scoped(
        &paired
            .iter()
            .map(|&i| points[i].clone())
            .collect::<Vec<_>>(),
        &paired.iter().map(|&i| scope_of[i]).collect::<Vec<_>>(),
    );
    let pairs: Vec<[usize; 2]> = pairs
        .iter()
        .map(|[a, b]| [paired[*a], paired[*b]])
        .collect();
    let left: Vec<usize> = left.iter().map(|&i| paired[i]).collect();
    let mut out = BTreeMap::new();
    for [a, b] in pairs {
        let name = full(a);
        out.insert((points[a].page, points[a].name.clone()), name.clone());
        out.entry((points[b].page, points[b].name.clone()))
            .or_insert(name);
    }
    for i in left {
        out.insert((points[i].page, points[i].name.clone()), full(i));
    }
    // All points of one collecting line of one crane carry the name of its first page.
    for i in (0..points.len()).filter(|&i| points[i].name.starts_with(BUS_PREFIX)) {
        let crane = scope_of[i].0;
        let first = (0..points.len())
            .find(|&j| scope_of[j].0 == crane && points[j].name == points[i].name)
            .unwrap_or(i);
        out.insert((points[i].page, points[i].name.clone()), full(first));
    }
    out
}

fn end_text(e: &End, page: &Page) -> Option<String> {
    match e {
        End::Pin { id, pin } => Some(format!("{id}:{pin}")),
        End::Rail(r) => Some(format!("p{}_rail_{r}:#0", page.number)),
        End::Interruption(n) => Some(format!("p{}_ip_{n}:#0", page.number)),
        End::Unsupported => None,
    }
}

fn crane_location(crane: u32, profile: &StandardProfile) -> String {
    super::naming::location(crane, 0, profile).unwrap_or_default()
}

/// The location (`+A1P1`) of a full tag (`=WSUP+A1P1-Q01b`).
fn location_of(tag: &str) -> &str {
    let from = tag.find('+').unwrap_or(tag.len());
    let rest = &tag[from..];
    &rest[..rest.find('-').unwrap_or(rest.len())]
}

/// Whether a location is a control panel (`+A1P1`, `+A1H1P1`) and not an operator box (`+A1OP1`),
/// a hoist unit or the crane itself.
fn is_panel(location: &str) -> bool {
    let head = location.trim_end_matches(|c: char| c.is_ascii_digit());
    head.len() < location.len() && head.ends_with('P') && !head.ends_with("OP")
}

/// Part slots that are machine parts wired to the panel, whatever location the drawing gives them.
fn is_field_slot(slot: &str) -> bool {
    [
        "limit.",
        "motor",
        "brake",
        "ptc_chain",
        "horn",
        "plug.",
        "blackbox_",
    ]
    .iter()
    .any(|p| slot.starts_with(p))
}

/// The crane's main panel first, then crab cabinets and further panels.
fn panel_order(panels: &BTreeSet<String>) -> Vec<String> {
    let mut all: Vec<String> = panels.iter().cloned().collect();
    all.sort_by_key(|l| (l.contains('H'), l.clone()));
    all
}

/// The terminal rows of one page with their allocated numbers, in page order.
fn terminals_of(project: &CraneProject, page: &Page) -> Vec<(String, String, u32)> {
    project
        .terminals
        .iter()
        .filter(|t| t.page == page.number)
        .map(|t| (t.strip.clone(), t.func.clone(), t.number))
        .collect()
}

/// Per cable, the positions (in wire order) of the wires that sit on protective earth: a wire is on
/// earth when it reaches a `PE` feed, directly or through terminals (both pins of a terminal, and the
/// terminals of one strip with the same name on other pages, are one node).
fn protective_cores(
    wiring: &str,
    term_keys: &BTreeMap<String, String>,
) -> BTreeMap<String, Vec<usize>> {
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    let mut ids: BTreeMap<String, usize> = BTreeMap::new();
    let mut parent: Vec<usize> = Vec::new();
    let mut node = |name: String, parent: &mut Vec<usize>| -> usize {
        *ids.entry(name).or_insert_with(|| {
            parent.push(parent.len());
            parent.len() - 1
        })
    };
    // Terminal pins join by strip and name; every pin of one terminal is one node.
    let key_of = |end: &str| -> String {
        let (id, pin) = end.split_once(':').unwrap_or((end, ""));
        match term_keys.get(id) {
            Some(k) => k.clone(),
            None if id.contains("_rail_PE") => "RAIL:PE".to_owned(),
            None => format!("{id}:{pin}"),
        }
    };
    let mut wires: Vec<(String, usize)> = Vec::new();
    for block in wiring.split("[[wire]]").skip(1) {
        let field = |k: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{k} = \"")))
                .and_then(|v| v.strip_suffix('"'))
                .map(str::to_owned)
        };
        let (Some(from), Some(to)) = (field("from"), field("to")) else {
            continue;
        };
        let a = node(key_of(&from), &mut parent);
        let b = node(key_of(&to), &mut parent);
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        parent[ra] = rb;
        if let Some(cable) = field("cable") {
            wires.push((cable, a));
        }
    }
    let pe = node("RAIL:PE".to_owned(), &mut parent);
    let pe_root = find(&mut parent, pe);
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for (cable, a) in wires {
        let i = count.entry(cable.clone()).or_insert(0);
        if find(&mut parent, a) == pe_root {
            out.entry(cable).or_default().push(*i);
        }
        *i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_names_under_a_crowded_strip_get_room_and_stay_on_the_sheet() {
        let mut terms = std::collections::BTreeMap::new();
        let mut feeds = std::collections::BTreeMap::new();
        let mut below = std::collections::BTreeMap::new();
        for (i, name) in ["M_CRB01_U1", "M_CRB01_V1", "M_CRB01_W1"]
            .iter()
            .enumerate()
        {
            let x = 380.0 + 8.0 * i as f64;
            let id = format!("t{i}");
            terms.insert(
                id.clone(),
                ("-T3".to_owned(), (i + 1).to_string(), x, 176.0),
            );
            feeds.insert((*name).to_owned(), [id].into());
            below.insert((*name).to_owned(), (x, 192.0));
        }
        super::spread_feed_terminals(&mut terms, &feeds, &mut below, 24.0, 400.0);
        let xs: Vec<f64> = terms.values().map(|t| t.2).collect();
        // 20 mm apart: wide enough for the names, close enough for one strip tag.
        assert_eq!(xs, [360.0, 380.0, 400.0]);
        assert_eq!(below["M_CRB01_V1"], (380.0, 228.0));
    }

    use super::*;
    use crate::crane_profile::assemble::{Answers, CraneAnswers, generate};
    use crate::crane_profile::condition::Context;
    use crate::crane_profile::module_set::ModuleSet;
    use novo_drive::sizing::drive_design::{Catalogue, RuleSet};

    const PROFILE: &str = include_str!("data/neutral-crane-basic.standard.toml");
    const FIXTURE: &str = include_str!("data/fixture.module-set.toml");
    const MAP: &str = r#"
[switch]
symbol = "iec/switches/switch_disconnector_3p"
[breaker]
symbol = "iec/protection/motor_protection_breaker"
[contactor]
symbol = "iec/contactors/main_3p"
[motor]
symbol = "iec/motors/motor_3ph"
[limit]
symbol = "iec/contacts/nc"
"#;

    fn info() -> EmitInfo {
        EmitInfo {
            id: "test-crane".into(),
            name: "Test crane".into(),
            description: "Synthetic".into(),
            plant: "=CRN".into(),
            cabinet: "+A1".into(),
            supply_v: 400.0,
            properties: Default::default(),
        }
    }

    fn project() -> (CraneProject, StandardProfile) {
        let set = ModuleSet::parse(FIXTURE).unwrap();
        let profile = StandardProfile::parse(PROFILE).unwrap();
        let rules = RuleSet::default();
        let answers = Answers {
            values: Context::new(),
            first_crane: 0,
            cranes: vec![CraneAnswers::default()],
        };
        let p = generate(
            &set,
            &profile,
            &rules,
            &Catalogue::from_ladders(&rules),
            &answers,
        )
        .unwrap();
        (p, profile)
    }

    #[test]
    fn the_emitted_texts_parse_as_a_spec_and_unknown_kinds_are_reported() {
        let (p, profile) = project();
        let map = SymbolMap::parse(MAP).unwrap();
        let e = emit(&p, &profile, &map, &info());
        let t = e.texts.expect("texts");
        assert!(t.example.contains("[[page]]"));
        assert!(t.drawing.contains("kind = \"symbol\""));
        assert!(e.unmapped.contains("button"), "{:?}", e.unmapped);
        let spec = t.parse().expect("the emitted texts parse");
        assert_eq!(spec.example.pages.len(), p.pages.len() + 1);
    }

    #[test]
    fn a_missing_symbol_map_entry_draws_nothing_for_that_device() {
        let (p, profile) = project();
        let e = emit(&p, &profile, &SymbolMap::default(), &info());
        let t = e.texts.unwrap();
        assert!(!t.drawing.contains("kind = \"symbol\""));
        assert!(t.wiring.is_empty());
        assert!(!e.skipped_wires.is_empty());
    }

    #[test]
    fn terminals_stand_under_their_pins_clear_of_each_other_and_of_fixed_ones() {
        // Far apart: each under its pin, on the grid, moved off a terminal that stays.
        assert_eq!(
            under_partners(&[40.0, 101.0, 102.0, 200.0], &[40.0], 400.0),
            Some(vec![48.0, 100.0, 108.0, 200.0])
        );
        // Pins closer together than the row: the places are only dealt out again.
        assert_eq!(under_partners(&[40.0, 42.0, 44.0], &[], 400.0), None);
        // It would leave the sheet.
        assert_eq!(under_partners(&[0.0, 399.0, 399.0], &[], 400.0), None);
    }
}
