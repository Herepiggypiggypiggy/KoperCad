//! Rules-based `place all` (Pro Panel gap analysis, R7): where each kind of
//! device goes on the plate, set by a rule set the user can edit.
//!
//! The first-fit planner in [`crate::plan`] fills rails in letter-code order
//! and knows nothing about heat, drives or terminals. This planner reads a
//! [`RuleSet`]: per device kind (the letter code of its tag) a **zone** of
//! the plate (top, middle or bottom), whether the kind gets a **rail of its
//! own** or shares rails with the other devices in its zone, and the **gaps**
//! it wants. Parts can ask for more through their own clearances ([`Gaps`]),
//! and a device with a high power loss can be sent to another zone (`hot`).
//! The result is the same [`Plan`] as `place_all`, so previews, `apply_plan`
//! and the one-undo-step rule are unchanged.
//!
//! Spacing, all in millimetres:
//! - Along a rail, two neighbours are as far apart as the larger of the left
//!   one's right need and the right one's left need. A side's need is the
//!   part's own figure, else the kind's `gap`, else the rule set's `gap`.
//! - Between two rails, the space is the larger of the rule set's `row_gap`
//!   (room for a duct) and the biggest below-need of the upper row and
//!   above-need of the lower row. Needs here default to 0, so `row_gap`
//!   rules unless a part asks for more.
//!
//! Zones: top rows flow from the top of the plate (or from below the devices
//! already placed), bottom rows sit against the bottom edge, and middle rows
//! take what is between. When the plate is too small the bottom rows are
//! kept before the middle rows, so the terminals stay by the cable entry;
//! whatever does not fit comes back in [`Plan::unplaced`], never silently
//! dropped.
//!
//! The rule set is plain text, like the keymap file ([`RuleSet::parse`] and
//! [`RuleSet::to_text`]); where the file lives is the app's business.
//!
//! ```text
//! # kopercad place rules
//! gap 10
//! row_gap 40
//! hot 40 bottom
//! rule Q F G zone=top rail=shared
//! rule A K   zone=middle
//! rule X     zone=bottom gap=5
//! rule *     zone=middle rail=shared
//! ```

use std::fmt;

use crate::heat::{self, HeatPlace, HeatWhy, Tweaks};
use crate::plan::{Candidate, Plan, PlannedDuct, Proposed, ROW_GAP_MM};
use crate::{DEFAULT_CLEARANCE_MM, Plate, RAIL_BAND_MM, Rail, Rect, Size};

/// Where on the plate a kind of device goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Zone {
    Top,
    Middle,
    Bottom,
}

impl Zone {
    pub fn as_str(self) -> &'static str {
        match self {
            Zone::Top => "top",
            Zone::Middle => "middle",
            Zone::Bottom => "bottom",
        }
    }

    pub fn parse(text: &str) -> Option<Zone> {
        match text.trim().to_ascii_lowercase().as_str() {
            "top" | "high" => Some(Zone::Top),
            "middle" | "mid" => Some(Zone::Middle),
            "bottom" | "low" => Some(Zone::Bottom),
            _ => None,
        }
    }
}

/// Whether a kind gets rails of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailUse {
    /// Its devices never share a rail with another kind.
    Own,
    /// Its devices share rails with the other shared kinds of the zone, in
    /// the order the rules list them.
    Shared,
}

impl RailUse {
    pub fn as_str(self) -> &'static str {
        match self {
            RailUse::Own => "own",
            RailUse::Shared => "shared",
        }
    }
}

/// What a kind of device carries, which decides which wiring duct serves its
/// row. Power and signal ducts are kept apart (see [`RuleSet::separation`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub enum Class {
    /// Mains, motor and other load current.
    Power,
    /// Control, sensor and bus wiring.
    Signal,
    /// Carries both (terminals) or is not said; fits next to either.
    #[default]
    Mixed,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Class::Power => "power",
            Class::Signal => "signal",
            Class::Mixed => "mixed",
        }
    }

    pub fn parse(text: &str) -> Option<Class> {
        match text.trim().to_ascii_lowercase().as_str() {
            "power" => Some(Class::Power),
            "signal" | "control" => Some(Class::Signal),
            "mixed" | "any" => Some(Class::Mixed),
            _ => None,
        }
    }

    /// True when the two must not share a duct or lie close together.
    pub fn conflicts(self, other: Class) -> bool {
        matches!(
            (self, other),
            (Class::Power, Class::Signal) | (Class::Signal, Class::Power)
        )
    }
}

/// What the rule set says about some kinds of device.
#[derive(Debug, Clone, PartialEq)]
pub struct KindRule {
    /// Letter codes this rule is for (`Q`, `K`, `QA`); `*` is the fallback.
    /// A device matches the longest code its own letter code starts with.
    pub codes: Vec<String>,
    pub zone: Zone,
    pub rail: RailUse,
    /// Gap to the neighbours along the rail, if not the rule set's default.
    pub gap: Option<f64>,
    /// Room wanted above and below the row, if more than `row_gap`.
    pub above: Option<f64>,
    pub below: Option<f64>,
    /// What the kind carries; decides the duct next to its row.
    pub class: Class,
}

impl KindRule {
    fn new(codes: &[&str], zone: Zone, rail: RailUse) -> KindRule {
        KindRule {
            codes: codes.iter().map(|c| (*c).to_owned()).collect(),
            zone,
            rail,
            gap: None,
            above: None,
            below: None,
            class: Class::Mixed,
        }
    }

    fn with(mut self, class: Class, gap: Option<f64>, around: Option<f64>) -> KindRule {
        self.class = class;
        self.gap = gap;
        self.above = around;
        self.below = around;
        self
    }
}

/// Room kept between a duct and the rail rows beside it, for wires to fan out.
pub const DUCT_CLEAR_MM: f64 = 10.0;
/// Room kept between a duct and the edge of a rail's band (the rail's own
/// 35 mm are not wire space, but a duct may sit close to them).
pub const RAIL_DUCT_CLEAR_MM: f64 = 5.0;
/// The largest duct side a rule may name (the Rules panel offers the same).
pub const MAX_DUCT_MM: f64 = 200.0;
/// Standard duct cross-section (width x height) in millimetres.
pub const DUCT_WIDTH_MM: f64 = 25.0;
pub const DUCT_HEIGHT_MM: f64 = 60.0;
/// Standard distance kept between a power duct and a signal duct.
pub const SEPARATION_MM: f64 = 40.0;
/// Standard extra gap on each side of a hot device.
pub const HOT_GAP_MM: f64 = 20.0;

/// Devices at or above `min_loss_w` go to `zone`, whatever their kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotRule {
    pub min_loss_w: f64,
    pub zone: Zone,
}

/// The editable rule set.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    /// Short rows may share a rail band before a device is left off (see [`Tweaks::join`]). Off
    /// gives the one-band-per-group layout with the separation relaxed as the last resort.
    pub share_rows: bool,
    /// Default gap between neighbours along a rail.
    pub gap: f64,
    /// Smallest space between two rails (room for a wiring duct).
    pub row_gap: f64,
    pub hot: Option<HotRule>,
    /// Extra gap on each side of a hot device, so it does not heat its
    /// neighbours along the rail.
    pub hot_gap: f64,
    /// Distance kept between a power duct and a signal duct; 0 turns the
    /// separation off.
    pub separation: f64,
    /// Cross-section of the ducts the planner draws.
    pub duct_width: f64,
    pub duct_height: f64,
    /// Cross-section (width, height) of the trunk duct when the wires it has to carry need more
    /// than the rule set's duct: set by the planner from the project's wires, never by a rules
    /// file. `None` draws the trunk like every other duct.
    pub trunk: Option<(f64, f64)>,
    pub rules: Vec<KindRule>,
    /// Heat-aware placement (see [`crate::heat`]); `None` places by the
    /// rules alone.
    pub heat: Option<HeatPlace>,
}

impl Default for RuleSet {
    /// The standard rule set, a common panel layout: protection and supplies
    /// at the top, controllers and relays in the middle, heavy and hot parts
    /// and the terminals at the bottom. A starting point, edited per user.
    fn default() -> Self {
        RuleSet::standard()
    }
}

impl RuleSet {
    /// Width of the trunk duct: its own when the planner sized it for the wires, else the rule
    /// set's duct width.
    pub fn trunk_width(&self) -> f64 {
        self.trunk.map_or(self.duct_width, |t| t.0)
    }

    pub fn standard() -> RuleSet {
        RuleSet {
            share_rows: true,
            gap: DEFAULT_CLEARANCE_MM,
            row_gap: ROW_GAP_MM,
            hot: Some(HotRule {
                min_loss_w: 25.0,
                zone: Zone::Middle,
            }),
            hot_gap: HOT_GAP_MM,
            separation: SEPARATION_MM,
            duct_width: DUCT_WIDTH_MM,
            duct_height: DUCT_HEIGHT_MM,
            trunk: None,
            rules: vec![
                KindRule::new(&["Q", "F", "G"], Zone::Top, RailUse::Shared).with(
                    Class::Power,
                    None,
                    None,
                ),
                KindRule::new(&["A", "K"], Zone::Middle, RailUse::Own).with(
                    Class::Signal,
                    None,
                    None,
                ),
                // Drives and transformers: room to breathe on every side.
                KindRule::new(&["T"], Zone::Bottom, RailUse::Own).with(
                    Class::Power,
                    Some(20.0),
                    Some(80.0),
                ),
                KindRule::new(&["U"], Zone::Bottom, RailUse::Own).with(Class::Signal, None, None),
                KindRule::new(&["X"], Zone::Bottom, RailUse::Own),
                KindRule::new(&["*"], Zone::Middle, RailUse::Shared),
            ],
            heat: Some(HeatPlace::default()),
        }
    }

    /// The rule for a device kind: the longest listed code that the kind's
    /// letter code starts with, else the `*` rule, else a middle-zone shared
    /// default. Returns the rule with its index and the code's position in it.
    fn rule_for(&self, kind: &str) -> (usize, usize, KindRule) {
        let kind = kind.to_ascii_uppercase();
        let mut best: Option<(usize, usize, usize)> = None;
        let mut fallback = None;
        for (i, rule) in self.rules.iter().enumerate() {
            for (j, code) in rule.codes.iter().enumerate() {
                if code == "*" {
                    fallback.get_or_insert((i, j));
                } else if !code.is_empty()
                    && kind.starts_with(code.as_str())
                    && best.is_none_or(|(_, _, len)| code.len() > len)
                {
                    best = Some((i, j, code.len()));
                }
            }
        }
        if let Some((i, j, _)) = best {
            return (i, j, self.rules[i].clone());
        }
        if let Some((i, j)) = fallback {
            return (i, j, self.rules[i].clone());
        }
        (
            usize::MAX,
            0,
            KindRule::new(&["*"], Zone::Middle, RailUse::Shared),
        )
    }

    /// The rule for a device kind and its index in [`RuleSet::rules`];
    /// `None` when no rule matched and the built-in default applies.
    pub fn rule_for_kind(&self, kind: &str) -> (Option<usize>, KindRule) {
        let (index, _, rule) = self.rule_for(kind);
        ((index != usize::MAX).then_some(index), rule)
    }

    /// Reads a rule set from text. Blank lines and `#` comments are ignored.
    /// A line that is not understood is an error naming its number.
    pub fn parse(text: &str) -> Result<RuleSet, ParseError> {
        let blank = RuleSet {
            share_rows: true,
            gap: DEFAULT_CLEARANCE_MM,
            row_gap: ROW_GAP_MM,
            hot: None,
            hot_gap: 0.0,
            separation: 0.0,
            duct_width: DUCT_WIDTH_MM,
            duct_height: DUCT_HEIGHT_MM,
            trunk: None,
            rules: Vec::new(),
            // A file without a `heat` line gets heat-aware placement, like
            // the standard set; `heat off` turns it off.
            heat: Some(HeatPlace::default()),
        };
        Self::parse_from(blank, text, false)
    }

    /// Reads text that may name only some settings, over `base`: a setting the
    /// text does not mention keeps its value from `base`, and the rules are
    /// replaced only when the text has at least one `rule` line. Used by the
    /// "Edit as text" box, where half-typed or empty text must not reset the
    /// rest of the rules.
    pub fn parse_over(base: &RuleSet, text: &str) -> Result<RuleSet, ParseError> {
        Self::parse_from(base.clone(), text, true)
    }

    fn parse_from(
        mut set: RuleSet,
        text: &str,
        replace_rules_on_first: bool,
    ) -> Result<RuleSet, ParseError> {
        let mut replaced = !replace_rules_on_first;
        for (n, raw) in text.lines().enumerate() {
            let line_no = n + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |message: String| ParseError {
                line: line_no,
                message,
            };
            let mut words = line.split_whitespace();
            let keyword = words.next().unwrap_or("").to_ascii_lowercase();
            let rest: Vec<&str> = words.collect();
            match keyword.as_str() {
                "gap" | "row_gap" | "hot_gap" | "separate" => {
                    let [value] = rest.as_slice() else {
                        return Err(err(format!("`{keyword}` takes one number of millimetres")));
                    };
                    let v = mm(value).ok_or_else(|| err(format!("`{value}` is not a distance")))?;
                    match keyword.as_str() {
                        "gap" => set.gap = v,
                        "row_gap" => set.row_gap = v,
                        "hot_gap" => set.hot_gap = v,
                        _ => set.separation = v,
                    }
                }
                "duct" => {
                    let [w, h] = rest.as_slice() else {
                        return Err(err("`duct` takes width and height: `duct 25 40`".into()));
                    };
                    let width = mm(w).ok_or_else(|| err(format!("`{w}` is not a distance")))?;
                    let height = mm(h).ok_or_else(|| err(format!("`{h}` is not a distance")))?;
                    if width <= 0.0 || height <= 0.0 {
                        return Err(err("a duct needs a width and height above 0".into()));
                    }
                    if width > MAX_DUCT_MM || height > MAX_DUCT_MM {
                        return Err(err(format!(
                            "a duct is at most {MAX_DUCT_MM} mm wide and deep, not {w} x {h}"
                        )));
                    }
                    set.duct_width = width;
                    set.duct_height = height;
                }
                "hot" => {
                    let [watts, zone] = rest.as_slice() else {
                        return Err(err("`hot` takes watts and a zone: `hot 40 bottom`".into()));
                    };
                    let min_loss_w =
                        mm(watts).ok_or_else(|| err(format!("`{watts}` is not a power")))?;
                    let zone = Zone::parse(zone).ok_or_else(|| {
                        err(format!("`{zone}` is not a zone (top, middle, bottom)"))
                    })?;
                    set.hot = Some(HotRule { min_loss_w, zone });
                }
                "heat" => set.heat = parse_heat(&rest).map_err(err)?,
                "rule" => {
                    let rule = parse_rule(&rest).map_err(err)?;
                    if !replaced {
                        set.rules.clear();
                        replaced = true;
                    }
                    set.rules.push(rule);
                }
                other => return Err(err(format!("unknown keyword `{other}`"))),
            }
        }
        Ok(set)
    }

    /// One rule as it is written in the file, without the leading `rule`.
    pub fn rule_text(&self, index: usize) -> String {
        let Some(r) = self.rules.get(index) else {
            return String::new();
        };
        let mut out = format!(
            "{} zone={} rail={}",
            r.codes.join(" "),
            r.zone.as_str(),
            r.rail.as_str()
        );
        if r.class != Class::Mixed {
            out.push_str(&format!(" class={}", r.class.as_str()));
        }
        for (key, v) in [("gap", r.gap), ("above", r.above), ("below", r.below)] {
            if let Some(v) = v {
                out.push_str(&format!(" {key}={v}"));
            }
        }
        out
    }

    /// The rule set as text that [`RuleSet::parse`] reads back.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# KoperCAD place rules: where Place all puts each kind\n");
        out.push_str(&format!("gap {}\nrow_gap {}\n", self.gap, self.row_gap));
        out.push_str(&format!(
            "separate {}\nduct {} {}\n",
            self.separation, self.duct_width, self.duct_height
        ));
        if let Some(h) = self.hot {
            out.push_str(&format!("hot {} {}\n", h.min_loss_w, h.zone.as_str()));
        }
        out.push_str(&format!("hot_gap {}\n", self.hot_gap));
        match self.heat {
            Some(h) => out.push_str(&format!(
                "heat on ambient={} limit={} margin={} min_source={}\n",
                h.ambient_c, h.assumed_limit_c, h.sensitive_margin_k, h.min_source_w
            )),
            None => out.push_str("heat off\n"),
        }
        for i in 0..self.rules.len() {
            out.push_str("rule ");
            out.push_str(&self.rule_text(i));
            out.push('\n');
        }
        out
    }
}

fn mm(text: &str) -> Option<f64> {
    text.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

fn parse_heat(words: &[&str]) -> Result<Option<HeatPlace>, String> {
    let mut heat = HeatPlace::default();
    let mut words = words.iter();
    match words.next().map(|w| w.to_ascii_lowercase()).as_deref() {
        Some("off") => return Ok(None),
        Some("on") => {}
        _ => return Err("`heat` takes `on` or `off`: `heat on ambient=35`".into()),
    }
    for word in words {
        let Some((key, value)) = word.split_once('=') else {
            return Err(format!("`{word}` should look like `ambient=35`"));
        };
        let v = value
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("`{value}` is not a number"))?;
        match key.to_ascii_lowercase().as_str() {
            "ambient" => heat.ambient_c = v,
            "limit" => heat.assumed_limit_c = v,
            "margin" => heat.sensitive_margin_k = v.max(0.0),
            "min_source" => heat.min_source_w = v.max(0.0),
            other => return Err(format!("unknown setting `{other}`")),
        }
    }
    Ok(Some(heat))
}

fn parse_rule(words: &[&str]) -> Result<KindRule, String> {
    let mut rule = KindRule::new(&[], Zone::Middle, RailUse::Own);
    for word in words {
        match word.split_once('=') {
            None => rule.codes.push(word.to_ascii_uppercase()),
            Some((key, value)) => match key.to_ascii_lowercase().as_str() {
                "zone" => {
                    rule.zone = Zone::parse(value)
                        .ok_or_else(|| format!("`{value}` is not a zone (top, middle, bottom)"))?;
                }
                "rail" => {
                    rule.rail = match value.to_ascii_lowercase().as_str() {
                        "own" => RailUse::Own,
                        "shared" => RailUse::Shared,
                        _ => return Err(format!("`{value}` is not a rail use (own, shared)")),
                    };
                }
                "class" => {
                    rule.class = Class::parse(value).ok_or_else(|| {
                        format!("`{value}` is not a class (power, signal, mixed)")
                    })?;
                }
                "gap" | "above" | "below" => {
                    let v = mm(value).ok_or_else(|| format!("`{value}` is not a distance"))?;
                    match key.to_ascii_lowercase().as_str() {
                        "gap" => rule.gap = Some(v),
                        "above" => rule.above = Some(v),
                        _ => rule.below = Some(v),
                    }
                }
                other => return Err(format!("unknown setting `{other}`")),
            },
        }
    }
    if rule.codes.is_empty() {
        return Err("a rule needs at least one letter code, or `*`".into());
    }
    Ok(rule)
}

/// A line of a rule file that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line number.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Free space a part asks for on each side of an upright device (the keys
/// `clearance_*_mm` of the part data); `None` is no request.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gaps {
    pub above: Option<f64>,
    pub below: Option<f64>,
    pub left: Option<f64>,
    pub right: Option<f64>,
}

/// A device to place with what the rules need to know about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub id: u64,
    pub size: Size,
    /// Order within a rail: letter code, then device number.
    pub sort_key: String,
    /// The letter code of the device's tag (`K`, `QA`); may be empty.
    pub kind: String,
    pub gaps: Gaps,
    /// Effective power loss in W, when known.
    pub loss_w: Option<f64>,
    /// Highest air temperature around the device the maker allows, in
    /// degrees C, when known (`max_ambient_c`).
    pub limit_c: Option<f64>,
    /// The surface the device itself asks for (`mounting_site`: `plate` or
    /// `door`); it wins over the surface rules. `None` leaves it to them.
    pub surface: Option<String>,
    /// A module of a PLC rack (controller, interface or I/O card): it plugs into its neighbour.
    pub rack: bool,
}

impl Spec {
    /// A spec with no part data: the kind is the letters at the start of the
    /// candidate's sort key.
    pub fn from_candidate(c: &Candidate) -> Spec {
        Spec {
            id: c.id,
            size: c.size,
            sort_key: c.sort_key.clone(),
            kind: kind_of(&c.sort_key),
            gaps: Gaps::default(),
            loss_w: None,
            limit_c: None,
            surface: None,
            rack: false,
        }
    }
}

/// The letter code at the start of a sort key (`K000012` gives `K`).
pub fn kind_of(sort_key: &str) -> String {
    sort_key
        .chars()
        .take_while(|c| c.is_alphabetic())
        .collect::<String>()
}

/// One row of devices on its own rail.
struct Row {
    items: Vec<(usize, f64)>,
    height: f64,
    above: f64,
    below: f64,
    /// Which of the part clearances set `above` and `below`.
    above_from: Option<u64>,
    below_from: Option<u64>,
    class: Class,
}

impl Row {
    /// How far the rail's band sticks out above and below the row's devices.
    /// The rail runs through the middle of the row, so only a row lower than
    /// the band (35 mm) has any of it showing.
    fn band_out(&self) -> f64 {
        (RAIL_BAND_MM - self.height).max(0.0) / 2.0
    }
}

struct Group {
    zone: Zone,
    order: (usize, usize),
    name: String,
    class: Class,
    members: Vec<usize>,
}

/// Where a gap along a rail comes from, for the explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapSource {
    /// First device of its row: nothing to its left.
    Start,
    /// The rule set's default `gap`.
    RuleSet,
    /// The `gap` of the kind's rule.
    Kind,
    /// A clearance the part asks for.
    Part,
    /// The extra room around a hot device (`hot_gap`).
    Hot,
    /// Room added by the heat-aware step, to keep a device off a hot one.
    Heat,
}

/// Why the room between two rails is what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowGapCause {
    /// The rule set's `row_gap`.
    RowGap,
    /// A part (the device id) asks for more room.
    Part(u64),
    /// A power row beside a signal row: two ducts, kept `separate` apart.
    Separation,
    /// The rail's band (35 mm across, centred on the rail line) plus a duct
    /// and its clearances need more than `row_gap`.
    RailBand,
}

/// Why one device is where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub id: u64,
    /// Index in [`RuleSet::rules`] of the rule that applied; `None` when no
    /// rule matched and the built-in middle-zone default was used.
    pub rule: Option<usize>,
    pub zone: Zone,
    /// The zone came from the `hot` rule, not from the kind's rule.
    pub hot: bool,
    pub class: Class,
    /// The rail (plan id) the device is on; `None` when it was not placed.
    pub rail: Option<u64>,
    /// Gap to the left neighbour along the rail, and what set it.
    pub gap_before: f64,
    pub gap_source: GapSource,
    /// What the heat-aware step did with the device, if anything.
    pub heat: Option<HeatWhy>,
}

/// Why a device was left off the plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnplacedWhy {
    /// Wider or higher than the usable plate.
    TooLarge,
    /// Its row does not fit on the plate any more.
    NoRoom,
}

impl UnplacedWhy {
    /// The reason, for a message after a device's name.
    pub fn text(self) -> &'static str {
        match self {
            UnplacedWhy::TooLarge => "larger than the usable plate",
            UnplacedWhy::NoRoom => "no room left on the plate",
        }
    }
}

/// Why a rail is where it is, relative to the rail above it.
#[derive(Debug, Clone, PartialEq)]
pub struct RowNote {
    pub rail: u64,
    pub zone: Zone,
    pub class: Class,
    /// Space between this row and the one above, `None` for the first row.
    pub space_above: Option<f64>,
    pub cause: Option<RowGapCause>,
}

/// Everything the planner decided and why: every placement names the rule
/// that put it there.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Explanation {
    pub decisions: Vec<Decision>,
    pub rows: Vec<RowNote>,
    pub unplaced: Vec<(u64, UnplacedWhy)>,
    /// The plate was too small to keep power and signal rows apart, so the
    /// separation was given up to fit every device.
    pub separation_relaxed: bool,
    /// The plan has a trunk duct joining the ducts between the rows.
    pub trunk: bool,
    /// A trunk was left out because the narrower plate would not hold every
    /// device; the rows' ducts are then not joined.
    pub trunk_dropped: bool,
    /// Short rows share a rail band in this plan: the plain one-band-per-group plan did not place
    /// every device, so the plate is used more densely than the rules' usual layout.
    pub shared_rows: bool,
    /// What the heat-aware step found and changed; `None` when it did not run.
    pub heat: Option<heat::HeatSummary>,
}

impl Explanation {
    pub fn decision(&self, id: u64) -> Option<&Decision> {
        self.decisions.iter().find(|d| d.id == id)
    }

    /// One sentence for a device, for a tooltip or the inspector.
    pub fn describe(&self, id: u64, rules: &RuleSet) -> String {
        if let Some((_, why)) = self.unplaced.iter().find(|(u, _)| *u == id) {
            return match why {
                UnplacedWhy::TooLarge => "Not placed: it is larger than the usable plate.".into(),
                UnplacedWhy::NoRoom => "Not placed: no room left on the plate.".into(),
            };
        }
        let Some(d) = self.decision(id) else {
            return "Not part of this plan.".into();
        };
        let mut out = match d.rule {
            Some(i) => format!("Rule \"{}\"", rules.rule_text(i)),
            None => "No rule matched, so the middle zone".to_owned(),
        };
        out.push_str(&format!(" puts it in the {} zone", d.zone.as_str()));
        if d.hot {
            out.push_str(" (it is hot: the hot rule moved it)");
        }
        if d.class != Class::Mixed {
            out.push_str(&format!(", on the {} side", d.class.as_str()));
        }
        match d.gap_source {
            GapSource::Start => {}
            GapSource::RuleSet => {
                out.push_str(&format!("; {} mm from its neighbour (gap)", d.gap_before))
            }
            GapSource::Kind => out.push_str(&format!(
                "; {} mm from its neighbour (the rule's gap)",
                d.gap_before
            )),
            GapSource::Part => out.push_str(&format!(
                "; {} mm from its neighbour (its part asks for it)",
                d.gap_before
            )),
            GapSource::Hot => out.push_str(&format!(
                "; {} mm from its neighbour (hot device)",
                d.gap_before
            )),
            GapSource::Heat => out.push_str(&format!(
                "; {:.0} mm from its neighbour (moved along the rail to keep clear of heat)",
                d.gap_before
            )),
        }
        if let Some(why) = d.heat {
            out.push_str("; ");
            out.push_str(why.text());
            out.push_str(" (planning model, not measured heat)");
        }
        out.push('.');
        out
    }
}

/// Fills rails by the rules; see the module documentation. Rail ids count up
/// from `first_rail_id` in plate order, top to bottom. The first rail starts
/// at `top` or lower, so a plan can sit below devices already placed.
pub fn place_all_rules(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
) -> Plan {
    place_all_explained(plate, specs, rules, first_rail_id, top).0
}

/// [`place_all_rules`] with the reason for every decision. When the plate is
/// too small to keep power and signal rows apart, the separation is given up
/// before a device is left off, and [`Explanation::separation_relaxed`] says so.
pub fn place_all_explained(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
) -> (Plan, Explanation) {
    place_all_around(plate, specs, rules, first_rail_id, top, &[])
}

/// [`place_all_explained`] on a plate that already has ducts: nothing is
/// planned over a `blocked` area (a duct's footprint), nor within
/// [`DUCT_CLEAR_MM`] of it. The usable plate is cut around the blocked areas
/// into free regions, biggest first; each region is filled by the rules and
/// what it could not take goes to the next. The zone order therefore holds
/// inside a region, not across a duct. With nothing blocked the result is
/// that of [`place_all_explained`].
pub fn place_all_around(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
    blocked: &[Rect],
) -> (Plan, Explanation) {
    if let Some(found) = heat::optimise(plate, specs, rules, first_rail_id, top, blocked) {
        return found;
    }
    plan_around(
        plate,
        specs,
        rules,
        first_rail_id,
        top,
        blocked,
        &Tweaks::default(),
    )
}

/// [`place_all_around`] by the rules, with the heat step's `tweaks` applied.
pub(crate) fn plan_around(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
    blocked: &[Rect],
    tw: &Tweaks,
) -> (Plan, Explanation) {
    let regions = free_regions(plate.usable(), blocked);
    let mut plan = Plan::default();
    let mut why = Explanation::default();
    let mut left: Vec<Spec> = specs.to_vec();
    let zone_of = |s: &Spec| -> Zone {
        let (_, _, rule) = rules.rule_for(&s.kind);
        let hot = matches!(rules.hot, Some(h) if s.loss_w.is_some_and(|w| w >= h.min_loss_w));
        let zone = match rules.hot {
            Some(h) if hot => h.zone,
            _ => rule.zone,
        };
        tw.zone.get(&s.id).copied().unwrap_or(zone)
    };
    // One free region (the usual case): its own zones decide. Several regions
    // (ducts or devices already on the plate cut it up): the zones hold over
    // the whole plate, so top devices fill the upper regions first, bottom
    // devices the lower ones from the bottom, and the middle ones what is left.
    // Each region is planned alone, so without this a top device landed in
    // whichever region was biggest, even the one at the bottom of the plate.
    type Pass = (Option<Zone>, bool);
    let (passes, mut avail): (Vec<Pass>, Vec<Rect>) = if regions.len() > 1 {
        let mut by_y = regions.clone();
        by_y.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        (
            vec![
                (Some(Zone::Top), false),
                (Some(Zone::Bottom), true),
                (Some(Zone::Middle), false),
            ],
            by_y,
        )
    } else {
        (vec![(None, false)], regions.clone())
    };
    let mut used_regions = 0;
    for (zone, from_bottom) in passes {
        let mut order: Vec<usize> = (0..avail.len()).collect();
        if from_bottom {
            order.reverse();
        }
        for n in order {
            let region = avail[n];
            let cands: Vec<Spec> = left
                .iter()
                .filter(|s| zone.is_none_or(|z| zone_of(s) == z))
                .cloned()
                .collect();
            if cands.is_empty() {
                break;
            }
            if left.is_empty() && used_regions > 0 {
                break;
            }
            used_regions += 1;
            let first = first_rail_id + plan.rails.len() as u64;
            let (p, w) = plan_region(region, plate.usable(), &cands, rules, first, top, tw);
            let unplaced = p.unplaced.clone();
            // What the region took is taken off the free area: the rest of the
            // region is for the zones that come next.
            if zone.is_some() && !p.placements.is_empty() {
                let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                for r in &p.rails {
                    lo = lo.min(r.y - RAIL_BAND_MM / 2.0);
                    hi = hi.max(r.y + RAIL_BAND_MM / 2.0);
                }
                for pl in &p.placements {
                    let h = cands
                        .iter()
                        .find(|s| s.id == pl.id)
                        .map_or(0.0, |s| s.size.height);
                    lo = lo.min(pl.y);
                    hi = hi.max(pl.y + h);
                }
                for d in &p.ducts {
                    let (dy, dh) = if d.vertical {
                        (d.y, d.length)
                    } else {
                        (d.y - d.width / 2.0, d.width)
                    };
                    lo = lo.min(dy);
                    hi = hi.max(dy + dh);
                }
                let r = &mut avail[n];
                if from_bottom {
                    r.h = (lo - ROW_GAP_MM - r.y).max(0.0);
                } else {
                    let bottom = r.y + r.h;
                    r.y = (hi + ROW_GAP_MM).min(bottom);
                    r.h = bottom - r.y;
                }
                if r.h < 20.0 {
                    r.h = 0.0;
                }
            }
            plan.rails.extend(p.rails);
            plan.ducts.extend(p.ducts);
            plan.placements.extend(p.placements);
            why.decisions.extend(w.decisions);
            why.rows.extend(w.rows);
            why.separation_relaxed |= w.separation_relaxed;
            why.trunk |= w.trunk;
            why.trunk_dropped |= w.trunk_dropped;
            why.shared_rows |= w.shared_rows;
            // Only what no region takes is unplaced. A device that fitted a
            // region by size but found it full is "no room", never "too
            // large": the smallest region tried last must not name the reason.
            left.retain(|s| !cands.iter().any(|c| c.id == s.id) || unplaced.contains(&s.id));
            let mut merged: Vec<(u64, UnplacedWhy)> = Vec::new();
            for (id, reason) in why.unplaced.drain(..).chain(w.unplaced) {
                match merged.iter_mut().find(|(m, _)| *m == id) {
                    Some((_, kept)) => {
                        if reason == UnplacedWhy::NoRoom {
                            *kept = UnplacedWhy::NoRoom;
                        }
                    }
                    None => merged.push((id, reason)),
                }
            }
            why.unplaced = merged;
        }
    }
    plan.unplaced = left.iter().map(|s| s.id).collect();
    if regions.is_empty() {
        why.unplaced = left.iter().map(|s| (s.id, UnplacedWhy::NoRoom)).collect();
    }
    why.unplaced.retain(|(id, _)| plan.unplaced.contains(id));
    (plan, why)
}

/// The usable area cut around `blocked` (each grown by [`DUCT_CLEAR_MM`]),
/// biggest region first, ties top-left first. Without blockers it is the
/// area itself. Slivers under 20 mm either way are dropped.
fn free_regions(area: Rect, blocked: &[Rect]) -> Vec<Rect> {
    const MIN_MM: f64 = 20.0;
    let mut regions = vec![area];
    for b in blocked {
        let b = Rect {
            x: b.x - DUCT_CLEAR_MM,
            y: b.y - DUCT_CLEAR_MM,
            w: b.w + 2.0 * DUCT_CLEAR_MM,
            h: b.h + 2.0 * DUCT_CLEAR_MM,
        };
        let mut next = Vec::new();
        for r in regions {
            if !r.overlaps(&b) {
                next.push(r);
                continue;
            }
            // Left and right take the full height; above and below only the
            // blocker's columns.
            let (cx0, cx1) = (b.x.max(r.x), b.right().min(r.right()));
            let parts = [
                Rect {
                    x: r.x,
                    y: r.y,
                    w: b.x - r.x,
                    h: r.h,
                },
                Rect {
                    x: b.right(),
                    y: r.y,
                    w: r.right() - b.right(),
                    h: r.h,
                },
                Rect {
                    x: cx0,
                    y: r.y,
                    w: cx1 - cx0,
                    h: b.y - r.y,
                },
                Rect {
                    x: cx0,
                    y: b.bottom(),
                    w: cx1 - cx0,
                    h: r.bottom() - b.bottom(),
                },
            ];
            next.extend(parts.into_iter().filter(|p| p.w >= MIN_MM && p.h >= MIN_MM));
        }
        regions = next;
    }
    regions.sort_by(|a, b| {
        b.area()
            .total_cmp(&a.area())
            .then(a.y.total_cmp(&b.y))
            .then(a.x.total_cmp(&b.x))
    });
    regions
}

/// One region: the rules' plan, with the separation given up before a device
/// is left off (see [`place_all_explained`]).
fn plan_region(
    area: Rect,
    outer: Rect,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
    tw: &Tweaks,
) -> (Plan, Explanation) {
    let (mut plan, mut why) = plan_with_trunk(area, outer, specs, rules, first_rail_id, top, tw);
    if plan.unplaced.is_empty() {
        return (plan, why);
    }
    // Short rows that do not fill the plate's width share a rail band before a device is left off
    // (first inside a zone, then across zones), and only then the separation is given up.
    let relaxed = RuleSet {
        separation: 0.0,
        ..rules.clone()
    };
    for join in [1u8, 2].into_iter().filter(|_| rules.share_rows) {
        let joined = Tweaks { join, ..tw.clone() };
        let (p, w) = plan_with_trunk(area, outer, specs, rules, first_rail_id, top, &joined);
        if p.unplaced.len() < plan.unplaced.len() {
            (plan, why) = (p, w);
            why.shared_rows = true;
        }
        if plan.unplaced.is_empty() {
            return (plan, why);
        }
    }
    // Keeping a group on one rail takes room: it is split before anything else is given up.
    for join in [0u8, 1, 2]
        .into_iter()
        .filter(|j| *j == 0 || rules.share_rows)
    {
        let split = Tweaks {
            split_groups: true,
            join,
            ..tw.clone()
        };
        let (p, w) = plan_with_trunk(area, outer, specs, rules, first_rail_id, top, &split);
        if p.unplaced.len() < plan.unplaced.len() {
            (plan, why) = (p, w);
            why.shared_rows = join > 0;
        }
        if plan.unplaced.is_empty() {
            return (plan, why);
        }
    }
    if rules.separation <= 0.0 {
        return (plan, why);
    }
    let (plan2, mut why2) = plan_with_trunk(area, outer, specs, &relaxed, first_rail_id, top, tw);
    if plan2.unplaced.len() < plan.unplaced.len() {
        why2.separation_relaxed = true;
        (plan2, why2)
    } else {
        (plan, why)
    }
}

/// Plans the rows, and when there are two or more adds a trunk duct that
/// joins their ducts. Without it the horizontal ducts between rows never
/// meet, and no wire can leave its own row's duct for another's. The trunk
/// is a vertical duct at the left edge of the usable plate, so a strip of
/// the plate is kept free for it and the rows are packed again narrower. A
/// router that bridged the runs instead would route wires across a gap no
/// duct covers, which the cabinet cannot build; the trunk is a part on the
/// cut list. Its cross-section is the rule set's duct size: the planner
/// knows devices, not wires, so the fill is checked by Route all.
///
/// The trunk is class `mixed` (a divided duct): ducts of both classes meet
/// in it, as they do at the terminals, and it does not trip the separation
/// check. If the narrower plate loses a device the plan without a trunk is
/// kept and [`Explanation::trunk_dropped`] says so.
fn plan_with_trunk(
    area: Rect,
    outer: Rect,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
    tw: &Tweaks,
) -> (Plan, Explanation) {
    let (plan, why) = plan_once(area, outer, specs, rules, first_rail_id, top, false, tw);
    if plan.rails.len() < 2 {
        return (plan, why);
    }
    let (with, mut why_with) = plan_once(area, outer, specs, rules, first_rail_id, top, true, tw);
    if with.unplaced.len() <= plan.unplaced.len() {
        (with, why_with)
    } else {
        let mut why = why;
        why_with.trunk_dropped = true;
        why.trunk_dropped = true;
        (plan, why)
    }
}

/// What the stages of the planner share: the specs, rules, tweaks and the
/// plate's areas, none of which a stage changes.
#[derive(Clone, Copy)]
struct Cx<'a> {
    specs: &'a [Spec],
    rules: &'a RuleSet,
    tw: &'a Tweaks,
    usable: Rect,
    /// How far a row's rail may run past the usable area on the left and the right (mm).
    room: (f64, f64),
    /// Whether this area is narrower than the plate (beside a duct or a trunk).
    sub: bool,
    full: Rect,
    strip: f64,
    trunk: bool,
    first_rail_id: u64,
    top: f64,
}

/// The gap before each device and what set it, by device index.
type GapBefore = Vec<(f64, GapSource)>;

/// What the rules decided for each device, and the groups they fall into.
struct Resolved {
    groups: Vec<Group>,
    resolved: Vec<(usize, KindRule)>,
    hot_flags: Vec<bool>,
    zones: Vec<Zone>,
    rule_ids: Vec<Option<usize>>,
}

#[allow(clippy::too_many_arguments)] // the region, the whole plate and the plan's inputs
fn plan_once(
    area: Rect,
    outer: Rect,
    specs: &[Spec],
    rules: &RuleSet,
    first_rail_id: u64,
    top: f64,
    trunk: bool,
    tw: &Tweaks,
) -> (Plan, Explanation) {
    let full = area;
    let mut usable = full;
    // The strip kept free along the left edge for the trunk duct.
    let strip = rules.trunk_width() + 2.0 * DUCT_CLEAR_MM;
    if trunk {
        usable.x += strip;
        usable.w -= strip;
    }
    let mut plan = Plan::default();
    let mut why = Explanation::default();
    // A rail may run into the clearance a duct keeps around its region, up to the rail's own
    // clearance to the duct; at the plate's edge it may not.
    let into_duct = DUCT_CLEAR_MM - RAIL_DUCT_CLEAR_MM;
    let room = (
        if usable.x > outer.x + 1e-6 {
            into_duct
        } else {
            0.0
        },
        if usable.right() < outer.right() - 1e-6 {
            into_duct
        } else {
            0.0
        },
    );
    let cx = Cx {
        specs,
        rules,
        tw,
        usable,
        room,
        sub: usable.w + room.0 + room.1 < outer.w - 1e-6,
        full,
        strip,
        trunk,
        first_rail_id,
        top,
    };
    let mut res = resolve(&cx);
    let (rows, gap_before_of) = build_rows(&cx, &mut res, &mut plan, &mut why);
    let (placed, skipped) = place_rows(&cx, &rows);
    emit(
        &cx,
        &res,
        &gap_before_of,
        placed,
        skipped,
        &mut plan,
        &mut why,
    );
    (plan, why)
}

/// Which rule, and so which zone and group, each device falls under.
fn resolve(cx: &Cx) -> Resolved {
    let Cx {
        specs, rules, tw, ..
    } = *cx;
    let mut groups: Vec<Group> = Vec::new();
    let mut resolved: Vec<(usize, KindRule)> = Vec::with_capacity(specs.len());
    let mut hot_flags: Vec<bool> = Vec::with_capacity(specs.len());
    let mut zones: Vec<Zone> = Vec::with_capacity(specs.len());
    let mut rule_ids: Vec<Option<usize>> = Vec::with_capacity(specs.len());
    for (i, spec) in specs.iter().enumerate() {
        let (rule_index, code_index, rule) = rules.rule_for(&spec.kind);
        let hot = matches!(
            rules.hot,
            Some(h) if spec.loss_w.is_some_and(|w| w >= h.min_loss_w)
        );
        let zone = match rules.hot {
            Some(h) if hot => h.zone,
            _ => rule.zone,
        };
        let zone = tw.zone.get(&spec.id).copied().unwrap_or(zone);
        // A shared rail never mixes power and signal wiring.
        let name = match rule.rail {
            RailUse::Own => spec.kind.to_ascii_uppercase(),
            RailUse::Shared => format!("~{}", rule.class.as_str()),
        };
        let order = (rule_index, code_index);
        match groups.iter_mut().find(|g| g.zone == zone && g.name == name) {
            Some(g) => {
                g.order = g.order.min(order);
                g.members.push(i);
            }
            None => groups.push(Group {
                zone,
                order,
                name,
                class: rule.class,
                members: vec![i],
            }),
        }
        hot_flags.push(hot);
        zones.push(zone);
        rule_ids.push((rule_index != usize::MAX).then_some(rule_index));
        resolved.push((rule_index, rule));
    }
    // With heat-aware placement a zone may put the rows that hold heat sources
    // first, so their plume rises away from the rows below.
    let heat_class = |g: &Group| -> u8 {
        if !tw.hot_first {
            return 1;
        }
        // Sources that mind heat themselves (a drive with a 40 C limit) sit with
        // the sensitive rows, low, where the air is coolest.
        if g.members
            .iter()
            .any(|&i| tw.sensitive.contains(&specs[i].id))
        {
            2
        } else if g.members.iter().any(|&i| hot_flags[i]) {
            0
        } else {
            1
        }
    };
    groups.sort_by(|a, b| {
        (a.zone, heat_class(a), a.order, &a.name).cmp(&(b.zone, heat_class(b), b.order, &b.name))
    });

    Resolved {
        groups,
        resolved,
        hot_flags,
        zones,
        rule_ids,
    }
}

/// Rows of each group, left to right inside the usable width.
fn build_rows(
    cx: &Cx,
    res: &mut Resolved,
    plan: &mut Plan,
    why: &mut Explanation,
) -> (Vec<(Zone, Row)>, GapBefore) {
    let Cx {
        specs,
        rules,
        tw,
        usable,
        room,
        sub,
        ..
    } = *cx;
    let hot_flags = &res.hot_flags;
    let resolved = &res.resolved;
    let groups = &mut res.groups;
    let need =
        |i: usize, side: fn(&Gaps) -> Option<f64>, rule_side: Option<f64>| -> (f64, GapSource) {
            let base = if let Some(v) = side(&specs[i].gaps) {
                (v, GapSource::Part)
            } else if let Some(v) = rule_side {
                (v, GapSource::Kind)
            } else {
                (rules.gap, GapSource::RuleSet)
            };
            if hot_flags[i] && rules.hot_gap > base.0 {
                (rules.hot_gap, GapSource::Hot)
            } else {
                (base.0.max(0.0), base.1)
            }
        };
    let mut rows: Vec<(Zone, Row)> = Vec::new();
    let mut open: Option<(Zone, Row)> = None;
    let mut x = 0.0;
    let mut row_zone = Zone::Middle;
    // Gap before each device and what set it (device index to gap).
    let mut gap_before_of: Vec<(f64, GapSource)> = vec![(0.0, GapSource::Start); specs.len()];
    for group in groups.iter_mut() {
        group.members.sort_by(|&a, &b| {
            let key = |i: usize| (resolved[i].0, &specs[i].sort_key, specs[i].id);
            let (ra, rb) = (key(a), key(b));
            // Within a shared group the rules' order comes first, so Q sits
            // left of F when the rule lists Q first.
            let pos = |i: usize| {
                resolved[i]
                    .1
                    .codes
                    .iter()
                    .position(|c| {
                        c == "*" || specs[i].kind.to_ascii_uppercase().starts_with(c.as_str())
                    })
                    .unwrap_or(0)
            };
            let rank = |i: usize| tw.rank.get(&specs[i].id).copied().unwrap_or(0);
            (ra.0, pos(a), rank(a), ra.1, ra.2).cmp(&(rb.0, pos(b), rank(b), rb.1, rb.2))
        });
        // The row left open by the group before, when this one may share it.
        let joins = tw.join > 0
            && open.as_ref().is_some_and(|(zone, row)| {
                // Across zones only a group of terminals and other parts that carry both kinds
                // of wiring joins: a power device's wires leave it downwards and a control
                // device's come in from above, so one band of both would run them through the
                // devices.
                !row.items.is_empty()
                    && (*zone == group.zone || (tw.join > 1 && group.class == Class::Mixed))
            });
        let mut current: Option<Row> = None;
        let mut first_in_row = true;
        if joins {
            let (zone, row) = open.take().expect("an open row");
            row_zone = zone;
            current = Some(row);
            first_in_row = false;
        } else if let Some((zone, row)) = open.take() {
            rows.push((zone, row));
            x = 0.0;
        }
        if !joins {
            x = 0.0;
        }
        for (n, &i) in group.members.iter().enumerate() {
            let (w, h) = (specs[i].size.width, specs[i].size.height);
            // Beside a duct a device must leave its rail the end allowance too: a narrower
            // region than the plate does not take it (another region or the plate does).
            let ends = crate::stock::RAIL_END_MM * 2.0 - room.0 - room.1;
            if w > usable.w || h > usable.h || (sub && w + ends > usable.w) {
                plan.unplaced.push(specs[i].id);
                why.unplaced.push((specs[i].id, UnplacedWhy::TooLarge));
                continue;
            }
            let rule = &resolved[i].1;
            // The heat step may slide a device along its rail.
            let pad = tw.pad.get(&specs[i].id).copied().unwrap_or(0.0);
            let (left, left_src) = need(i, |g| g.left, rule.gap);
            let mut gap_before = (0.0, GapSource::Start);
            // A device that heads a group (`layout.group`) goes to the next row when the row
            // has room for it but not for the devices that follow it, so they stay together.
            let following = if tw.split_groups {
                0.0
            } else {
                let prefix = format!("{}|", specs[i].sort_key);
                let mut prev = i;
                group.members[n + 1..]
                    .iter()
                    .take_while(|&&m| specs[m].sort_key.starts_with(&prefix))
                    .map(|&m| {
                        let gap = need(prev, |g| g.right, resolved[prev].1.gap)
                            .0
                            .max(need(m, |g| g.left, resolved[m].1.gap).0);
                        prev = m;
                        gap + tw.pad.get(&specs[m].id).copied().unwrap_or(0.0) + specs[m].size.width
                    })
                    .sum::<f64>()
            };
            if let Some(row) = &current {
                let (prev, _) = row.items.last().copied().unwrap_or((i, 0.0));
                let prev_rule = &resolved[prev].1;
                let (right, right_src) = need(prev, |g| g.right, prev_rule.gap);
                gap_before = if right >= left {
                    (right, right_src)
                } else {
                    (left, left_src)
                };
                // A group that joins the row of another class stays the separation away.
                if !first_in_row
                    && rules.separation > gap_before.0
                    && row.class != group.class
                    && row.class != Class::Mixed
                    && group.class != Class::Mixed
                {
                    gap_before = (rules.separation, GapSource::RuleSet);
                }
                first_in_row = true;
                // The row's rail reaches RAIL_END_MM past the first and the last device, so the
                // devices stop that far short of the plate edge.
                let limit = usable.w + room.1 - crate::stock::RAIL_END_MM;
                // Only when a new row would hold them all: a longer group is split anyway.
                let starts_group = following > 0.0
                    && x + gap_before.0 + pad + w + following > limit
                    && (crate::stock::RAIL_END_MM - room.0).max(0.0) + w + following <= limit;
                if starts_group || x + gap_before.0 + pad + w > limit {
                    rows.push((row_zone, current.take().expect("row is open")));
                }
            }
            let row = current.get_or_insert_with(|| {
                row_zone = group.zone;
                // A row starts RAIL_END_MM in, where its rail starts (less when the device is
                // nearly as wide as the plate).
                x = (crate::stock::RAIL_END_MM - room.0)
                    .max(0.0)
                    .min((usable.w - w).max(0.0));
                gap_before = (0.0, GapSource::Start);
                Row {
                    items: Vec::new(),
                    height: 0.0,
                    above: 0.0,
                    below: 0.0,
                    above_from: None,
                    below_from: None,
                    class: group.class,
                }
            });
            let pad = pad.min(
                (usable.w + room.1 - crate::stock::RAIL_END_MM - x - gap_before.0 - w).max(0.0),
            );
            if pad > 0.5 {
                gap_before = (gap_before.0 + pad, GapSource::Heat);
            }
            let at = x + gap_before.0;
            gap_before_of[i] = gap_before;
            if row.class != group.class && !row.items.is_empty() {
                row.class = Class::Mixed;
            }
            row.items.push((i, at));
            x = at + w;
            row.height = row.height.max(h);
            let above = specs[i].gaps.above.or(rule.above).unwrap_or(0.0);
            if above > row.above {
                row.above = above;
                row.above_from = specs[i].gaps.above.map(|_| specs[i].id);
            }
            let below = specs[i].gaps.below.or(rule.below).unwrap_or(0.0);
            if below > row.below {
                row.below = below;
                row.below_from = specs[i].gaps.below.map(|_| specs[i].id);
            }
        }
        open = current.map(|row| (row_zone, row));
        if tw.join == 0
            && let Some((zone, row)) = open.take()
        {
            rows.push((zone, row));
        }
    }
    if let Some((zone, row)) = open.take() {
        rows.push((zone, row));
    }
    (rows, gap_before_of)
}

/// The space between two neighbouring rows and what sets it.
fn between_with(rules: &RuleSet, upper: &Row, lower: &Row) -> (f64, RowGapCause) {
    let separated = rules.separation > 0.0;
    // The rail runs through the middle of its row, so a row lower than the
    // band has the band sticking out into the space between the rows. A
    // duct has to fit between the devices above, the band below and the
    // clearances of both.
    let band = upper.band_out() + lower.band_out();
    let mut best = (rules.row_gap, RowGapCause::RowGap);
    let duct_room = rules.duct_width + DUCT_CLEAR_MM + RAIL_DUCT_CLEAR_MM + band;
    if duct_room > best.0 {
        best = (duct_room, RowGapCause::RailBand);
    }
    if upper.below > best.0 {
        best = (
            upper.below,
            upper
                .below_from
                .map_or(RowGapCause::RowGap, RowGapCause::Part),
        );
    }
    if lower.above > best.0 {
        best = (
            lower.above,
            lower
                .above_from
                .map_or(RowGapCause::RowGap, RowGapCause::Part),
        );
    }
    if separated && upper.class.conflicts(lower.class) {
        let both = 2.0 * rules.duct_width + rules.separation + 2.0 * DUCT_CLEAR_MM + band;
        if both > best.0 {
            best = (both, RowGapCause::Separation);
        }
    }
    best
}

/// Vertical placement by zone. Between a power row and a signal row the
/// space holds two ducts and the separation between them.
fn place_rows<'a>(cx: &Cx, rows: &'a [(Zone, Row)]) -> (Vec<(f64, &'a Row, Zone)>, Vec<&'a Row>) {
    let Cx {
        rules, usable, top, ..
    } = *cx;
    let between = |upper: &Row, lower: &Row| between_with(rules, upper, lower).0;
    let in_zone = |zone: Zone| -> Vec<&Row> {
        rows.iter()
            .filter(|(z, _)| *z == zone)
            .map(|(_, r)| r)
            .collect()
    };
    let (tops, middles, bottoms) = (
        in_zone(Zone::Top),
        in_zone(Zone::Middle),
        in_zone(Zone::Bottom),
    );
    // A last row lower than its rail's band ends above the plate's edge.
    let last_out = bottoms
        .last()
        .or(middles.last())
        .or(tops.last())
        .map_or(0.0, |r| r.band_out());
    let limit = usable.y + usable.h - last_out;
    let mut placed: Vec<(f64, &Row, Zone)> = Vec::new();
    let mut skipped: Vec<&Row> = Vec::new();

    // Top rows flow down from the start.
    // A first row lower than its rail's band starts below the plate's edge.
    let first_out = tops
        .first()
        .or(middles.first())
        .or(bottoms.first())
        .map_or(0.0, |r| r.band_out());
    let mut cursor = usable.y.max(top) + first_out;
    let mut last: Option<&Row> = None;
    for row in &tops {
        let y = last.map_or(cursor, |l| cursor + between(l, row));
        if y + row.height > limit {
            skipped.push(row);
            continue;
        }
        placed.push((y, row, Zone::Top));
        cursor = y + row.height;
        last = Some(row);
    }
    let top_end = cursor;
    let top_last = last;

    // Bottom rows: as many as fit under the top rows, kept against the bottom edge.
    let mut kept: Vec<&Row> = Vec::new();
    let mut height = 0.0;
    for row in &bottoms {
        let add = kept
            .last()
            .map_or(row.height, |l| between(l, row) + row.height);
        // The gap under the top rows belongs to the whole block, so it counts
        // for every row, measured to the block's first row.
        let lead = top_last.map_or(0.0, |l| between(l, kept.first().copied().unwrap_or(row)));
        if top_end + lead + height + add > limit {
            skipped.push(row);
        } else {
            height += add;
            kept.push(row);
        }
    }
    let mut bottom_start = limit - height;
    if let (Some(first), Some(l)) = (kept.first(), top_last) {
        bottom_start = bottom_start.max(top_end + between(l, first));
    }
    let mut y = bottom_start;
    for (n, row) in kept.iter().enumerate() {
        if n > 0 {
            y += between(kept[n - 1], row);
        }
        placed.push((y, row, Zone::Bottom));
        y += row.height;
    }

    // Middle rows fill what is between.
    let ceiling = kept.first().map_or(limit, |_| bottom_start);
    let ceiling_gap = |row: &Row| kept.first().map_or(0.0, |f| between(row, f));
    let mut cursor = top_end;
    let mut last = top_last;
    for row in &middles {
        let y = last.map_or(cursor, |l| cursor + between(l, row));
        if y + row.height + ceiling_gap(row) > ceiling {
            skipped.push(row);
            continue;
        }
        placed.push((y, row, Zone::Middle));
        cursor = y + row.height;
        last = Some(row);
    }
    (placed, skipped)
}

/// The rails, placements, decisions and ducts of the rows that fit.
/// How far a duct runs past the last device of the rows it serves, mm.
const DUCT_END_MM: f64 = 20.0;

fn emit(
    cx: &Cx,
    res: &Resolved,
    gap_before_of: &[(f64, GapSource)],
    mut placed: Vec<(f64, &Row, Zone)>,
    skipped: Vec<&Row>,
    plan: &mut Plan,
    why: &mut Explanation,
) {
    let Cx {
        specs,
        rules,
        tw,
        usable,
        full,
        strip,
        trunk,
        first_rail_id,
        ..
    } = *cx;
    let Resolved {
        zones,
        hot_flags,
        rule_ids,
        ..
    } = res;
    for row in skipped {
        for (i, _) in &row.items {
            plan.unplaced.push(specs[*i].id);
            why.unplaced.push((specs[*i].id, UnplacedWhy::NoRoom));
        }
    }
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut previous: Option<(f64, &Row)> = None;
    for (n, (y, row, zone)) in placed.iter().enumerate() {
        let rail = first_rail_id + n as u64;
        // The rail runs through the middle of the row, behind its devices,
        // which are centred on it.
        // The rail is cut to what its devices use plus the end allowance at
        // both ends (what the cut list would buy), not run the full width of
        // the plate for two devices. A device dropped past its end makes it
        // longer (`mount::snap_to_rail_extending`).
        //
        // It also starts where its first device does (less the end
        // allowance), not at the plate edge: a row whose devices sit to the
        // right would otherwise get a bar as long as the plate for one
        // small device.
        let first = row
            .items
            .iter()
            .map(|(_, at)| *at)
            .fold(f64::INFINITY, f64::min);
        let start = if first.is_finite() {
            (first - crate::stock::RAIL_END_MM).max(-cx.room.0)
        } else {
            0.0
        };
        let used = row
            .items
            .iter()
            .map(|(i, at)| at + specs[*i].size.width)
            .fold(0.0, f64::max);
        let first = if first.is_finite() { first } else { 0.0 };
        let length = crate::stock::round_up(used - first + 2.0 * crate::stock::RAIL_END_MM)
            .min(usable.w + cx.room.1 - start);
        plan.rails.push(Rail {
            id: rail,
            x: usable.x + start,
            y: *y + row.height / 2.0,
            length,
            vertical: false,
        });
        for (i, at) in &row.items {
            plan.placements.push(Proposed {
                id: specs[*i].id,
                x: usable.x + at,
                y: *y + (row.height - specs[*i].size.height) / 2.0,
                rail,
            });
            why.decisions.push(Decision {
                id: specs[*i].id,
                rule: rule_ids[*i],
                zone: zones[*i],
                hot: hot_flags[*i],
                class: row.class,
                rail: Some(rail),
                gap_before: gap_before_of[*i].0,
                gap_source: gap_before_of[*i].1,
                heat: tw.why.get(&specs[*i].id).copied(),
            });
        }
        why.rows.push(RowNote {
            rail,
            zone: *zone,
            class: row.class,
            space_above: previous.map(|(py, p)| y - (py + p.height)),
            cause: previous.map(|(_, p)| between_with(rules, p, row).1),
        });
        if let Some((py, p)) = previous {
            // Ducts end against the trunk's side, a T junction: they never
            // run through it.
            let left = |r: &Row| {
                r.items
                    .iter()
                    .map(|(_, at)| usable.x + at)
                    .fold(f64::INFINITY, f64::min)
            };
            let duct_x = if trunk {
                full.x + strip / 2.0 + rules.trunk_width() / 2.0
            } else {
                // From just left of the first device of the two rows it
                // serves, not from the plate edge.
                let first = left(row).min(left(p));
                if first.is_finite() {
                    (first - DUCT_END_MM).max(usable.x)
                } else {
                    usable.x
                }
            };
            // The ducts reach as far as the devices of the two rows they
            // serve (and a little past), not to the far edge of the plate.
            let reach = |r: &Row| {
                r.items
                    .iter()
                    .map(|(i, at)| usable.x + at + specs[*i].size.width)
                    .fold(0.0, f64::max)
            };
            let right = (reach(row).max(reach(p)) + DUCT_END_MM).min(usable.x + usable.w);
            plan_ducts(
                &mut plan.ducts,
                rules,
                duct_x,
                (right - duct_x).max(rules.duct_width),
                (py + p.height + p.band_out(), p.class),
                (*y - row.band_out(), row.class),
            );
        }
        previous = Some((*y, row));
    }
    if trunk && let (Some(first), Some(last)) = (placed.first(), placed.last()) {
        let start = first.0;
        plan.ducts.push(PlannedDuct {
            x: full.x + strip / 2.0,
            y: start,
            length: last.0 + last.1.height - start,
            vertical: true,
            width: rules.trunk_width(),
            height: rules.trunk.map_or(rules.duct_height, |t| t.1),
            class: Class::Mixed,
        });
        why.trunk = true;
    }
}

/// The duct class that serves a row next to a neighbour: a mixed row takes
/// the neighbour's class (signal when both are mixed).
fn duct_class(row: Class, other: Class) -> Class {
    match (row, other) {
        (Class::Mixed, Class::Mixed) => Class::Signal,
        (Class::Mixed, c) => c,
        (c, _) => c,
    }
}

/// Wiring ducts for the space between two rows. `upper` is where the row
/// above ends and `lower` where the row below starts, each including its
/// rail's band (35 mm across, centred on the rail line, which runs through
/// the middle of the row's devices, so only a row lower than the band shows
/// any of it): the ducts stay clear of both.
fn plan_ducts(
    out: &mut Vec<PlannedDuct>,
    rules: &RuleSet,
    x: f64,
    length: f64,
    upper: (f64, Class),
    lower: (f64, Class),
) {
    let space = lower.0 - upper.0;
    let w = rules.duct_width;
    let duct = |centre: f64, class: Class| PlannedDuct {
        x,
        y: centre,
        length,
        vertical: false,
        width: w,
        height: rules.duct_height,
        class,
    };
    // Two ducts each hugging its row need room for both and the gap between.
    if rules.separation > 0.0 && upper.1.conflicts(lower.1) && space >= 2.0 * (w + DUCT_CLEAR_MM) {
        // Two ducts, each hugging the row it serves, kept apart.
        out.push(duct(upper.0 + DUCT_CLEAR_MM + w / 2.0, upper.1));
        out.push(duct(lower.0 - DUCT_CLEAR_MM - w / 2.0, lower.1));
    } else if space >= w {
        // One duct between the rows, also when two kept-apart ducts do not
        // fit: ducts never overlap.
        let class = match (upper.1, lower.1) {
            (a, b) if a == b => duct_class(a, b),
            (Class::Mixed, b) => b,
            (a, _) => a,
        };
        out.push(duct(upper.0 + space / 2.0, class));
    }
}

pub mod model {
    //! Reads what the rules need from a project: the devices at an
    //! enclosure's location with their kind, their parts' clearances and
    //! their power loss.

    use novo_core::{Device, DeviceId, DeviceKind, Part, Project, StructureId, Value};

    use super::{Gaps, Spec, kind_of};
    use crate::model::candidates;

    // Part property keys, the same as `novo_parts::keys` (the layout crate
    // does not depend on novo-parts).
    const ABOVE: &str = "clearance_above_mm";
    const BELOW: &str = "clearance_below_mm";
    const LEFT: &str = "clearance_left_mm";
    const RIGHT: &str = "clearance_right_mm";
    const LOSS: &str = "power_loss_w";
    const LOAD_FACTOR: &str = "load_factor";
    const MAX_AMBIENT: &str = "max_ambient_c";

    fn number(value: &Value) -> Option<f64> {
        match value {
            Value::Float(v) => Some(*v),
            Value::Int(v) => Some(*v as f64),
            _ => None,
        }
        .filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// A property of the device, else of the first of its parts that has it.
    fn property(project: &Project, device: &Device, key: &str) -> Option<f64> {
        device.properties.get(key).and_then(number).or_else(|| {
            device.parts.iter().find_map(|part| {
                project
                    .get::<Part>(*part)?
                    .properties
                    .get(key)
                    .and_then(number)
            })
        })
    }

    /// Device property that keeps the PLC modules of its enclosure side by side in their order.
    pub const KEEP_ORDER: &str = "rail.keep_order";

    /// Specs for the devices that belong in an enclosure (the same devices
    /// and order as [`candidates`]). Missing data stays `None`, never 0.
    pub fn specs(project: &Project, id: StructureId) -> Vec<Spec> {
        let found = candidates(project, id);
        // only where a device asks for it (the PLC station wizard marks its controller and
        // interface module): other layouts stay free to move a lone PLC device
        let keep_order = found.iter().any(|c| {
            project
                .get::<Device>(DeviceId::from(c.id))
                .is_some_and(|d| d.properties.contains_key(KEEP_ORDER))
        });
        found
            .into_iter()
            .map(|c| {
                let mut spec = Spec::from_candidate(&c);
                if let Some(device) = project.get::<Device>(DeviceId::from(c.id)) {
                    spec.kind = match device.tag.letter_code() {
                        "" => kind_of(&c.sort_key),
                        code => code.to_owned(),
                    };
                    spec.gaps = Gaps {
                        above: property(project, device, ABOVE),
                        below: property(project, device, BELOW),
                        left: property(project, device, LEFT),
                        right: property(project, device, RIGHT),
                    };
                    spec.rack = keep_order && device.kind == DeviceKind::Plc;
                    spec.limit_c = property(project, device, MAX_AMBIENT);
                    spec.surface = match crate::site::stated_site(project, device) {
                        Some(crate::site::Site::Door) => Some("door".to_owned()),
                        Some(crate::site::Site::Plate) => {
                            Some(crate::surfaces::MAIN_PLATE.to_owned())
                        }
                        _ => None,
                    };
                    spec.loss_w = property(project, device, LOSS).map(|w| {
                        w * property(project, device, LOAD_FACTOR)
                            .unwrap_or(1.0)
                            .min(1.0)
                    });
                }
                spec
            })
            .collect()
    }

    /// The surface rules of an enclosure (`surface_rules` property) and the
    /// sentences for lines that could not be read.
    pub fn surface_rules(
        project: &Project,
        id: StructureId,
    ) -> (crate::surface_rules::SurfaceRules, Vec<String>) {
        match project
            .get::<novo_core::Structure>(id)
            .and_then(|s| s.properties.get(crate::surface_rules::SURFACE_RULES_KEY))
        {
            Some(Value::Text(t)) => crate::surface_rules::SurfaceRules::parse(t),
            Some(_) => (
                Default::default(),
                vec![format!(
                    "The '{}' property should be text such as 'door: H S P'.",
                    crate::surface_rules::SURFACE_RULES_KEY
                )],
            ),
            None => (crate::surface_rules::SurfaceRules::standard(), Vec::new()),
        }
    }

    /// The rule violations of an enclosure's placed devices and ducts;
    /// empty when it has no plate.
    pub fn violations(
        project: &Project,
        id: StructureId,
        rules: &super::RuleSet,
    ) -> Vec<crate::check::Violation> {
        let Some(layout) = crate::model::load(project, id) else {
            return Vec::new();
        };
        crate::check::check(
            &layout.placements,
            &crate::model::ducts(project, id),
            &specs(project, id),
            rules,
        )
    }
}
