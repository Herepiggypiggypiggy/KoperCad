//! Checks (design §5): the predicate that ticks a step.
//!
//! Two families. **Events** say what the person did (a command ran, an
//! anchor was clicked or opened); the runner latches them from the moment
//! the step opens. **Facts and state** say how things are now: the tool in
//! hand, the page shown, the selection, and what the document holds. State
//! is read from the project, so it does not care how the person got there
//! and it survives undo and redo.

use std::collections::BTreeSet;

use novo_core::{DeviceTag, Netlist, PinRef, PotentialKind, Project, SymbolRole, Value};
use serde::Deserialize;

/// Something the person did, reported by the application.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    /// `run_command(id)` ran: a key, the palette, the wheel or a menu.
    Command(String),
    /// A control with this anchor id was clicked.
    Clicked(String),
    /// A panel, drawer or menu with this anchor id became visible.
    Opened(String),
    /// The application raised a named signal for something that does not
    /// pass through a command: the place wheel opened, Tab or Enter took a
    /// proposal. The names are in the registry the lint compares against.
    Signal(String),
}

/// How things are now, supplied by the application on each update.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// The tool in hand: `select`, `place`, `wire`, `cable` or `text`.
    pub tool: String,
    /// Name of the page shown.
    pub page: Option<String>,
    /// Title of the page shown; a `page` check matches the name or the title.
    pub page_title: Option<String>,
    /// Tags of the selected devices.
    pub selection: Vec<String>,
    /// The wires picked on the drawing: selected whole, or by a click on one of their runs.
    pub picked_wires: Vec<novo_core::WireId>,
    /// The wire whose new number was refused in the open step, when one was.
    pub refused_wire: Option<novo_core::WireId>,
    /// View zoom, 1.0 at fit.
    pub zoom: f64,
    /// Ids of design checks that currently report something.
    pub problems: BTreeSet<String>,
    /// The wiring mode setting: `corners` or `lines`.
    pub wiring_mode: String,
    /// Whether the live view is on.
    pub live: bool,
    /// Ids of the view layers on screen (see [`Check::Showing`]).
    pub showing: BTreeSet<String>,
    /// Tags of the devices whose coil is energized in the live view.
    pub live_coils: BTreeSet<String>,
    /// Tags of the devices whose program (cog) runs in the live view.
    pub live_cogs: BTreeSet<String>,
    /// Pin designations (`-K1:A1`) that carry voltage in the live view.
    pub live_pins: BTreeSet<String>,
    /// Tags of the devices with a pole closed in the live view.
    pub live_closed: BTreeSet<String>,
    /// The learner has answered the open step's prediction question.
    pub predicted: bool,
    /// That answer is the right one.
    pub predicted_right: bool,
    /// The names (device tags, pins, wire numbers, supplies) the faults in the live circuit
    /// sit on (`FaultSpec::names`).
    pub faults: BTreeSet<String>,
    /// How many faults sit in the live circuit (a lesson with two faults counts them down).
    pub fault_count: usize,
    /// Readings the learner took with the Measure tool since the lesson opened, oldest first.
    pub readings: Vec<Taken>,
    /// The incoming supply is switched off in the live circuit.
    pub supply_off: bool,
    /// The id of the lesson log the log pane shows, if it is open.
    pub log_open: Option<String>,
    /// Rows the learner marked in the log pane, as `log/row`.
    pub log_marked: BTreeSet<String>,
    /// Tags of the protective devices that are tripped in the live circuit (breakers, overload
    /// relays, residual current devices, fuses).
    pub tripped: BTreeSet<String>,
    /// Inside depth in mm of the enclosure stored for the cabinet shown, if
    /// one is stored (Inside and door, Apply).
    pub enclosure_depth: Option<f64>,
    /// How the open project grades on each engine gate (`checks`, `safety`,
    /// `cabinet`, `heat`, `calcs`; see [`crate::grade::GATES`]). The
    /// application fills it only while a lesson that grades is open; a gate
    /// that was not measured is absent and counts as not met.
    pub gates: std::collections::BTreeMap<String, bool>,
    /// The score (0 to 100) of the last grading in the Design review window,
    /// by defect project id (`motor-starter`). A project not graded yet is
    /// absent and counts as 0.
    pub reviews: std::collections::BTreeMap<String, u32>,
    /// The computed rating of each stored safety function (Check > Safety functions); the
    /// application fills it while the project holds functions. Empty means nothing rated.
    pub safety_ratings: Vec<SafetyRatingFact>,
    /// How many findings each EMC rule (`EMC-01`) reports on the open project. The application
    /// fills it only while the open lesson has an `emc` check; a project not measured has no
    /// entries and every `emc` check on it is false.
    pub emc: std::collections::BTreeMap<String, usize>,
    /// Whether `emc` was measured for the open project (an absent rule then means no finding).
    pub emc_measured: bool,
    /// How many vents and fans the cabinet shown has in its Vents and fans list (the stored heat
    /// setup), if the project has a cabinet.
    pub openings: Option<usize>,
}

/// The computed rating of one stored safety function, as `safety` checks read it
/// (`achieved_pl`, `required_pl`, `achieved_sil`, `required_sil`, `met`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SafetyRatingFact {
    pub name: String,
    /// Letter `a` to `e`, or `none` below PL a or while not rated.
    pub achieved_pl: String,
    pub required_pl: String,
    pub achieved_sil: u8,
    pub required_sil: u8,
    /// `None` while the function cannot be rated yet.
    pub met: Option<bool>,
}

/// A check, as written in a lesson file (`expect = { ... }`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    Command(String),
    /// A variant of this name is saved in the project (`kc.variants`).
    Variant(String),
    /// An option of this id or label is defined in the project (Project options and variants).
    /// Lessons may write it as `option_defined` or `option`.
    #[serde(rename = "option", alias = "option_defined")]
    OptionDefined(String),
    Tool(String),
    Opened(String),
    Clicked(String),
    Signal(String),
    Page(String),
    Selected(String),
    SelectedCount(usize),
    /// The wire between these two pins is picked on the drawing. For a step that names one wire:
    /// a card or a command that works on any wire must not tick it (walk PC2-277).
    PickedWire(WireCheck),
    /// A wire number was refused, in this step, on the wire between these two pins. The signal
    /// alone would keep a refusal on another wire and tick on a later click.
    RefusedWire(WireCheck),
    ZoomAtLeast(f64),
    WiringMode(String),
    Live(bool),
    /// This view layer is on screen now (`cabinet.emc`). For a step that asks to switch a layer on:
    /// unlike `clicked`, a click that switches it off does not tick it.
    Showing(String),
    CoilOn(String),
    /// The device with this tag runs its program (cog) in the live view. A program that came with
    /// the project runs once the person has allowed it, also when that was in an earlier session.
    CogRuns(String),
    /// A fault sits on this device, pin, wire number or supply; `"*"` is any fault.
    Fault(String),
    /// Exactly this many faults still sit in the live circuit (`0`: all repaired).
    FaultsLeft(usize),
    /// This protective device has tripped in the live circuit (`"*"`: any of them). Use
    /// `{ not = { tripped = "-F2" } }` for a device that has been reset.
    Tripped(String),
    /// The open step's prediction question has an answer (`predict`).
    Predicted(bool),
    /// The open step's prediction question is answered with its right option. For a question
    /// that finds a fault: a wrong name must not let the learner go on to repair it.
    PredictedRight(bool),
    /// The cabinet's stored enclosure has this inside depth in mm. For a step
    /// whose button is greyed out once its work is done (Apply): the state
    /// ticks the step when the click can no longer happen.
    EnclosureDepth(f64),
    Lit(String),
    PoleClosed(String),
    Potential(PotentialCheck),
    Terminal(TerminalCheck),
    PotentialKind(PotentialKindCheck),
    Wire(WireCheck),
    Device(DeviceCheck),
    Count(CountCheck),
    Field(FieldCheck),
    /// A value of the wires that end at a pin (`length`, `section`, `load`, ...).
    WireField(WireFieldCheck),
    ProjectField(ProjectFieldCheck),
    /// A safety function stored in the project (Check > Safety functions) has this field.
    Safety(SafetyCheck),
    /// A test of a safety function has a recorded result (Check > Safety functions > Validation plan).
    Validation(ValidationCheck),
    Cable(CableCheck),
    /// The learner took a reading with the Measure tool at these pins and it was in range.
    Measured(MeasuredCheck),
    /// The incoming supply is off (`true`) or on (`false`) now.
    SupplyOff(bool),
    /// A dead test with the meter proved before and after it.
    ProvedDead(ProvedDeadCheck),
    /// The log pane shows the lesson log with this id.
    LogOpen(String),
    /// The learner marked this row of a lesson log.
    LogMarked(LogMarkCheck),
    /// At least this many revisions have been issued (the project keeps them).
    Revisions(usize),
    /// The page of this name (or title) is locked with an issued revision.
    PageLocked(String),
    /// The yes/no option with this id is switched on in the project's current choice.
    OptionOn(String),
    /// At least this many variants are saved.
    Variants(usize),
    /// The device of this tag has a condition: it appears only with some choice of the options.
    Conditioned(String),
    ProblemFree(String),
    /// The open project meets this engine gate (capstones and self-checks;
    /// [`crate::grade::GATES`]).
    Gate(String),
    /// The learner's findings in the Design review window score at least
    /// this much on the named defect project (found percent less 10 per
    /// false finding). Skip never passes it: findings are not a command.
    Review(ReviewCheck),
    /// The EMC rule reports at most this many findings on the open project (`0`: none), as the
    /// EMC check window counts them. A state check, so it survives undo and redo.
    Emc(EmcCheck),
    /// The cabinet's Vents and fans list holds a number of openings in this range.
    Openings(RangeCheck),
    All(Vec<Check>),
    Any(Vec<Check>),
    Not(Box<Check>),
}

/// An EMC rule reports at most `at_most` findings (`rule = "EMC-01"`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmcCheck {
    pub rule: String,
    pub at_most: usize,
}

/// A count between `at_least` and `at_most`; a bound left out is open.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeCheck {
    #[serde(default)]
    pub at_least: Option<usize>,
    #[serde(default)]
    pub at_most: Option<usize>,
}

/// A design review of a defect project is scored at least `score`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewCheck {
    /// The defect project id, as `kopercad-cli example defects` lists it.
    pub example: String,
    /// The score needed, 1 to 100.
    pub score: u32,
}

/// The pin `wire` (written `tag:pin`) is on a net that carries the named
/// potential, such as `L1`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotentialCheck {
    pub wire: PinOrPair,
    pub is: String,
}

/// A pin written `tag:pin`, or two pins that are on one net (a wire by its
/// ends).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum PinOrPair {
    One(String),
    Two([String; 2]),
}

impl PinOrPair {
    pub fn pins(&self) -> Vec<&str> {
        match self {
            PinOrPair::One(a) => vec![a.as_str()],
            PinOrPair::Two([a, b]) => vec![a.as_str(), b.as_str()],
        }
    }
}

/// A terminal with this name exists on the strip (`-X1`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalCheck {
    pub strip: String,
    pub name: String,
}

/// Some wire (on this page, when given) is on a net whose potential is of
/// this kind: `line`, `neutral`, `protective_earth`, `pen`, `dc_positive`,
/// `dc_negative`, ...
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotentialKindCheck {
    pub kind: PotentialKind,
    #[serde(default)]
    pub page: Option<String>,
}

/// Two pins, written `tag:pin` as the inspector shows them, are on one net.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireCheck {
    pub from: String,
    pub to: String,
}

/// Devices exist: with this tag, with a symbol of this key, or both. Give
/// `symbol` alone when the tag is assigned by the program (auto tags); then
/// `at_least` counts the devices.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceCheck {
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub symbol: Option<String>,
    #[serde(default = "one")]
    pub at_least: usize,
}

fn one() -> usize {
    1
}

/// Which kind of thing a count check counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountKind {
    Symbol,
    Wire,
    Device,
    Page,
    Cable,
    Text,
    Junction,
    /// Potential feeds: feed symbols and pins that define a potential.
    Feed,
}

/// At least this many of a kind exist, optionally on one page or of one
/// symbol key.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountCheck {
    pub kind: CountKind,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub symbol: Option<String>,
    pub at_least: usize,
}

/// A property of a device is set, or equals a value. `description` and
/// `part` (a part is assigned) are built in; any other name is a property.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldCheck {
    pub device: String,
    pub name: String,
    #[serde(default)]
    pub is_set: Option<bool>,
    #[serde(default, deserialize_with = "scalar_text")]
    pub equals: Option<String>,
}

/// The wires that end at pin `at` (`tag:pin`) carry this value in a wire panel field. It holds when
/// at least one wire ends there and every one of them has it; numbers compare as numbers (`2.5`
/// equals `2.50`). `is_set = false` holds when none of them has the field set.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireFieldCheck {
    pub at: String,
    /// One of [`crate::lesson::WIRE_FIELDS`].
    pub name: String,
    #[serde(default)]
    pub is_set: Option<bool>,
    #[serde(default, deserialize_with = "scalar_text")]
    pub equals: Option<String>,
}

/// A project property (Check > Electrical inputs: `plant.earthing`, `plant.zone`, `plant.ip_min`)
/// has this value. `is_set = false` holds while it is not stated. Compared as text without
/// regard to case; numbers compare as numbers.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFieldCheck {
    /// One of [`crate::lesson::PROJECT_FIELDS`].
    pub name: String,
    #[serde(default)]
    pub is_set: Option<bool>,
    #[serde(default, deserialize_with = "scalar_text")]
    pub equals: Option<String>,
}

/// A TOML string, integer, float or boolean, read as the text a property
/// shows (`equals = 8` is the same as `equals = "8"`).
fn scalar_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scalar {
        Text(String),
        Int(i64),
        Float(f64),
        Bool(bool),
    }
    Ok(Option::<Scalar>::deserialize(d)?.map(|v| match v {
        Scalar::Text(t) => t,
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
        Scalar::Bool(b) => b.to_string(),
    }))
}

/// A cable with this tag exists, optionally with this many cores.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableCheck {
    pub name: String,
    #[serde(default)]
    pub cores_at_least: usize,
}

/// What a check reads.
/// One reading taken with the Measure tool, as the check sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    /// `voltage`, `resistance` or `current`.
    pub kind: String,
    /// The first probe, as `tag:pin`; the only one for a current.
    pub a: String,
    pub b: Option<String>,
    /// Volts (unsigned for AC, signed for DC), ohms (infinite when open) or amperes.
    pub value: f64,
    /// The meter showed `OL`: no continuity.
    pub open: bool,
    /// The incoming supply was switched off when the reading was taken.
    pub isolated: bool,
}

/// "Proved dead between A and B" (`proved_dead`): the supply is off, and the learner tested the
/// meter on the proving unit, then read at most [`DEAD_VOLTS`] between these pins with the supply
/// off, then tested the meter on the proving unit again.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvedDeadCheck {
    pub between: [String; 2],
}

/// The most a meter may read on a conductor that is proved dead, volts.
pub const DEAD_VOLTS: f64 = 5.0;

/// "Measured X between A and B" (`measured`): the learner took a reading of this kind at these
/// pins, in either order, and it was in range.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredCheck {
    /// `voltage`, `resistance`, `continuity` or `current`.
    pub kind: String,
    #[serde(default)]
    pub between: Vec<String>,
    #[serde(default)]
    pub at: Option<String>,
    /// The reading's size is at least this (volts, ohms, amperes).
    #[serde(default)]
    pub at_least: Option<f64>,
    /// The reading's size is at most this.
    #[serde(default)]
    pub at_most: Option<f64>,
    /// For a resistance: `true` needs a reading of `OL`, `false` one that is not open.
    #[serde(default)]
    pub open: Option<bool>,
    /// The reading was taken with the incoming supply off (`true`) or on (`false`).
    #[serde(default)]
    pub supply_off: Option<bool>,
}

/// A row of a lesson log is marked in the log pane.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogMarkCheck {
    pub log: String,
    pub row: String,
}

pub struct Context<'a> {
    pub project: &'a Project,
    pub netlist: &'a Netlist,
    pub facts: &'a Facts,
    pub events: &'a BTreeSet<Event>,
}

impl Check {
    /// Whether the check holds now.
    pub fn eval(&self, cx: &Context<'_>) -> bool {
        match self {
            Check::Command(id) => cx.events.contains(&Event::Command(id.clone())),
            Check::Clicked(id) => cx.events.contains(&Event::Clicked(id.clone())),
            Check::Opened(id) => cx.events.contains(&Event::Opened(id.clone())),
            Check::Signal(id) => cx.events.contains(&Event::Signal(id.clone())),
            Check::Tool(tool) => cx.facts.tool == *tool,
            Check::Page(name) => {
                cx.facts.page.as_deref() == Some(name.as_str())
                    || cx.facts.page_title.as_deref() == Some(name.as_str())
            }
            Check::Selected(tag) => {
                cx.facts.selection.len() == 1 && tag_matches_text(&cx.facts.selection[0], tag)
            }
            Check::SelectedCount(n) => cx.facts.selection.len() == *n,
            Check::PickedWire(w) => wire_among(cx.project, &cx.facts.picked_wires, w),
            Check::RefusedWire(w) => wire_among(cx.project, cx.facts.refused_wire.as_slice(), w),
            Check::ZoomAtLeast(z) => cx.facts.zoom >= *z,
            Check::WiringMode(mode) => cx.facts.wiring_mode == *mode,
            Check::Variant(name) => variant_saved(cx.project, name),
            Check::OptionDefined(name) => option_defined(cx.project, name),
            Check::Live(on) => cx.facts.live == *on,
            Check::Showing(id) => cx.facts.showing.contains(id),
            Check::Predicted(want) => cx.facts.predicted == *want,
            Check::PredictedRight(want) => cx.facts.predicted_right == *want,
            Check::EnclosureDepth(mm) => cx
                .facts
                .enclosure_depth
                .is_some_and(|have| (have - mm).abs() < 0.5),
            Check::CoilOn(tag) => cx
                .facts
                .live_coils
                .iter()
                .any(|have| tag_matches_text(have, tag)),
            Check::CogRuns(tag) => cx
                .facts
                .live_cogs
                .iter()
                .any(|have| tag_matches_text(have, tag)),
            Check::Fault(name) => {
                if name == "*" {
                    !cx.facts.faults.is_empty()
                } else {
                    cx.facts
                        .faults
                        .iter()
                        .any(|have| have == name || fault_name_matches(have, name))
                }
            }
            Check::FaultsLeft(n) => cx.facts.fault_count == *n,
            Check::Tripped(tag) => {
                if tag == "*" {
                    !cx.facts.tripped.is_empty()
                } else {
                    cx.facts
                        .tripped
                        .iter()
                        .any(|have| have == tag || tag_matches_text(have, tag))
                }
            }
            Check::PoleClosed(tag) => cx.facts.live_closed.iter().any(|have| {
                if tag.contains(':') {
                    same_pin(have, tag)
                } else {
                    tag_matches_text(have, tag)
                }
            }),
            Check::PotentialKind(p) => potential_kind_holds(cx, p),
            Check::Lit(pin) => cx.facts.live_pins.iter().any(|have| same_pin(have, pin)),
            Check::Potential(p) => potential_holds(cx, p),
            Check::Terminal(t) => terminal_exists(cx.project, t),
            Check::Wire(w) => wire_joined(cx, &w.from, &w.to),
            Check::Device(d) => device_present(cx.project, d),
            Check::Count(c) => count(cx.project, c) >= c.at_least,
            Check::Field(f) => field_holds(cx.project, f),
            Check::WireField(f) => wire_field_holds(cx.project, f),
            Check::ProjectField(f) => project_field_holds(cx.project, f),
            Check::Safety(c) => safety_holds(cx.project, cx.facts, c),
            Check::Validation(c) => validation_holds(cx.project, c),
            Check::Cable(c) => cx.project.cables().any(|cable| {
                tag_matches(&cable.tag, &c.name) && cable.cores.len() >= c.cores_at_least
            }),
            Check::Measured(m) => measured_holds(cx.facts, m),
            Check::SupplyOff(off) => cx.facts.supply_off == *off,
            Check::ProvedDead(p) => proved_dead(cx.facts, p),
            Check::LogOpen(id) => cx.facts.log_open.as_deref() == Some(id.as_str()),
            Check::LogMarked(m) => cx
                .facts
                .log_marked
                .contains(&format!("{}/{}", m.log, m.row)),
            Check::Revisions(n) => cx.project.revisions().count() >= *n,
            Check::OptionOn(id) => matches!(
                cx.project.info().properties.get(&format!("kc.option.{id}")),
                Some(Value::Bool(true))
            ),
            Check::Variants(n) => options_json(cx.project, "kc.variants").len() >= *n,
            Check::Conditioned(tag) => cx.project.devices().any(|d| {
                tag_matches(&d.tag, tag)
                    && cx.project.record(d.id.into()).is_some_and(|r| {
                        matches!(
                            r.properties().get("kc.when"),
                            Some(Value::Text(t)) if !t.trim().is_empty()
                        )
                    })
            }),
            Check::PageLocked(name) => cx
                .project
                .pages()
                .any(|p| (p.name == *name || p.title == *name) && p.locked.is_some()),
            Check::ProblemFree(id) => !cx.facts.problems.contains(id),
            Check::Gate(name) => cx.facts.gates.get(name).copied().unwrap_or(false),
            Check::Emc(e) => {
                cx.facts.emc_measured
                    && cx.facts.emc.get(&e.rule).copied().unwrap_or(0) <= e.at_most
            }
            Check::Openings(r) => cx.facts.openings.is_some_and(|n| {
                r.at_least.is_none_or(|lo| n >= lo) && r.at_most.is_none_or(|hi| n <= hi)
            }),
            Check::Review(r) => cx.facts.reviews.get(&r.example).copied().unwrap_or(0) >= r.score,
            Check::All(all) => all.iter().all(|c| c.eval(cx)),
            Check::Any(any) => any.iter().any(|c| c.eval(cx)),
            Check::Not(c) => !c.eval(cx),
        }
    }

    /// True when selecting a device is part of what ticks the step.
    pub fn asks_to_select(&self) -> bool {
        match self {
            Check::Selected(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::asks_to_select),
            _ => false,
        }
    }

    /// The coils this check waits to see pulled in (not the ones it wants dropped).
    pub fn coils_wanted_on<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Check::CoilOn(tag) => out.push(tag),
            Check::All(v) | Check::Any(v) => v.iter().for_each(|c| c.coils_wanted_on(out)),
            _ => {}
        }
    }

    /// Whether the check asks for a meter reading somewhere in it.
    pub fn has_measured(&self) -> bool {
        match self {
            Check::Measured(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::has_measured),
            Check::Not(c) => c.has_measured(),
            _ => false,
        }
    }

    /// Whether the check holds because something is absent (it has a `not`).
    pub fn has_negation(&self) -> bool {
        match self {
            Check::Not(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::has_negation),
            _ => false,
        }
    }

    /// Whether the check reads the live view or a fault put into it. None of that is kept
    /// with the drawing, so a lesson resumed later has lost it.
    pub fn reads_live_state(&self) -> bool {
        match self {
            Check::Live(on) => *on,
            Check::CogRuns(_)
            | Check::CoilOn(_)
            | Check::Lit(_)
            | Check::PoleClosed(_)
            | Check::Fault(_)
            | Check::FaultsLeft(_)
            | Check::Tripped(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::reads_live_state),
            Check::Not(c) => c.reads_live_state(),
            _ => false,
        }
    }

    /// Whether the check can only become true through something the person
    /// does (it reads latched events), so it is false when a step opens.
    pub fn reads_events(&self) -> bool {
        match self {
            Check::Command(_)
            | Check::Clicked(_)
            | Check::Opened(_)
            | Check::Signal(_)
            | Check::RefusedWire(_)
            | Check::Predicted(_)
            | Check::PredictedRight(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::reads_events),
            Check::Not(c) => c.reads_events(),
            _ => false,
        }
    }

    /// Whether the check reads something that passes by itself (a held button, a lit lamp, the
    /// selection, the open page). Such a tick stays: the card waits for Next, and the person must
    /// not find the step open again by the time they press it. Checks on the drawing do reopen
    /// when the work is undone.
    pub fn is_momentary(&self) -> bool {
        match self {
            Check::Tool(_)
            | Check::Page(_)
            | Check::Selected(_)
            | Check::SelectedCount(_)
            | Check::PickedWire(_)
            | Check::ZoomAtLeast(_)
            | Check::WiringMode(_)
            | Check::Live(_)
            | Check::CoilOn(_)
            | Check::Lit(_)
            | Check::PoleClosed(_)
            | Check::Fault(_)
            | Check::FaultsLeft(_)
            | Check::Tripped(_)
            | Check::LogOpen(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::is_momentary),
            Check::Not(c) => c.is_momentary(),
            _ => false,
        }
    }

    /// Shape rules a lesson parse cannot express.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Check::Device(d) if d.tag.is_none() && d.symbol.is_none() => {
                Err("a device check needs a tag, a symbol or both".to_owned())
            }
            Check::Device(d) if d.at_least == 0 => Err("at_least starts at 1".to_owned()),
            Check::Gate(name) if !crate::grade::is_gate(name) => Err(format!(
                "`{name}` is not a gate; the gates are {}",
                crate::grade::GATES.join(", ")
            )),
            Check::Emc(e) if !is_emc_rule(&e.rule) => Err(format!(
                "`{}` is not an EMC rule id; write it as EMC-01",
                e.rule
            )),
            Check::Openings(r) if r.at_least.is_none() && r.at_most.is_none() => {
                Err("an openings check needs at_least, at_most or both".to_owned())
            }
            Check::ProjectField(f) if !crate::lesson::PROJECT_FIELDS.contains(&f.name.as_str()) => {
                Err(format!(
                    "`{}` is not a project field a lesson can read; the fields are {}",
                    f.name,
                    crate::lesson::PROJECT_FIELDS.join(", ")
                ))
            }
            Check::ProjectField(f) if f.is_set.is_none() && f.equals.is_none() => {
                Err("a project_field check needs `equals` or `is_set`".to_owned())
            }
            Check::WireField(f) if !crate::lesson::WIRE_FIELDS.contains(&f.name.as_str()) => {
                Err(format!(
                    "`{}` is not a wire panel field; the fields are {}",
                    f.name,
                    crate::lesson::WIRE_FIELDS.join(", ")
                ))
            }
            Check::Measured(m) => measured_problem(m),
            Check::Safety(c) if c.field.is_none() && c.equals.is_some() => {
                Err("a safety check with `equals` needs a `field`".to_owned())
            }
            Check::Safety(c) if c.block.is_some() && c.field.is_none() => {
                Err("a safety check with `block` needs a `field`".to_owned())
            }
            Check::Safety(c) if c.at_least == Some(0) => Err("at_least starts at 1".to_owned()),
            Check::Validation(c) if c.at_least == Some(0) => Err("at_least starts at 1".to_owned()),
            Check::Validation(c)
                if c.outcome
                    .as_deref()
                    .is_some_and(|o| !VALIDATION_OUTCOMES.contains(&o)) =>
            {
                Err(format!(
                    "`{}` is not a result; the results are {}",
                    c.outcome.as_deref().unwrap_or_default(),
                    VALIDATION_OUTCOMES.join(", ")
                ))
            }
            Check::Review(r) if r.score == 0 || r.score > 100 => {
                Err("a review score is 1 to 100".to_owned())
            }
            Check::All(v) | Check::Any(v) => v.iter().try_for_each(Check::validate),
            Check::Not(c) => c.validate(),
            _ => Ok(()),
        }
    }

    /// Whether the check reads the EMC findings, so the application measures them.
    pub fn uses_emc(&self) -> bool {
        match self {
            Check::Emc(_) => true,
            Check::All(v) | Check::Any(v) => v.iter().any(Check::uses_emc),
            Check::Not(c) => c.uses_emc(),
            _ => false,
        }
    }

    /// Every command id the check names, for the lint.
    pub fn commands<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Check::Command(id) => out.push(id),
            Check::All(v) | Check::Any(v) => v.iter().for_each(|c| c.commands(out)),
            Check::Not(c) => c.commands(out),
            _ => {}
        }
    }

    /// Every signal name the check names, for the lint.
    pub fn signals<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Check::Signal(id) => out.push(id),
            Check::All(v) | Check::Any(v) => v.iter().for_each(|c| c.signals(out)),
            Check::Not(c) => c.signals(out),
            _ => {}
        }
    }

    /// Every anchor id the check names, for the lint.
    pub fn anchors<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Check::Opened(id) | Check::Clicked(id) => out.push(id),
            Check::All(v) | Check::Any(v) => v.iter().for_each(|c| c.anchors(out)),
            Check::Not(c) => c.anchors(out),
            _ => {}
        }
    }
}

/// `EMC-` and two digits.
fn is_emc_rule(rule: &str) -> bool {
    rule.strip_prefix("EMC-")
        .is_some_and(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a lesson's tag text names a device tag. A tag written with only a
/// product level (`-K1`) matches the same product in any function or
/// location (`=A1+CAB1-K1`); a fuller tag must match exactly.
/// The JSON list the options module keeps in a project property (`kc.options`, `kc.variants`).
fn options_json(project: &Project, key: &str) -> Vec<serde_json::Value> {
    match project.info().properties.get(key) {
        Some(Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub fn tag_matches(tag: &DeviceTag, text: &str) -> bool {
    let Ok(wanted) = DeviceTag::parse(text) else {
        return false;
    };
    if wanted.function.is_empty() && wanted.location.is_empty() {
        tag.product == wanted.product
    } else {
        *tag == wanted
    }
}

/// A fault name as the lesson writes it (`-B6:+`) against the one the Defects card records
/// (`=PLC+FLD-B6:+`, the full tag and the pin): a pin name carries a `:pin` the tag parser does not take.
fn fault_name_matches(have: &str, text: &str) -> bool {
    match (have.rsplit_once(':'), text.rsplit_once(':')) {
        (Some((ht, hp)), Some((tt, tp))) => hp == tp && tag_matches_text(ht, tt),
        (None, None) => tag_matches_text(have, text),
        _ => false,
    }
}

fn tag_matches_text(have: &str, text: &str) -> bool {
    DeviceTag::parse(have).is_ok_and(|tag| tag_matches(&tag, text))
}

/// Every pin whose designation (`-K1:13`, `-X1:3`) is `text`.
pub fn pins_named(project: &Project, text: &str) -> Vec<PinRef> {
    let Some((tag, pin)) = text.rsplit_once(':') else {
        return Vec::new();
    };
    if tag == "feed" {
        return feed_pins(project, pin);
    }
    let mut found = Vec::new();
    for symbol in project.symbols() {
        for index in 0..symbol.pins.len() {
            let Ok(index) = u16::try_from(index) else {
                continue;
            };
            let pin_ref = PinRef::new(symbol.id, index);
            let Some(designation) = project.pin_designation(pin_ref) else {
                continue;
            };
            if let Some((have_tag, have_pin)) = designation.rsplit_once(':')
                && have_pin == pin
                && tag_matches_text(have_tag, tag)
            {
                found.push(pin_ref);
            }
        }
    }
    found
}

/// The pins of every potential feed that supplies `name` (written `feed:+24V`):
/// a feed has no device tag to name it by.
fn feed_pins(project: &Project, name: &str) -> Vec<PinRef> {
    project
        .symbols()
        .filter(|symbol| {
            matches!(&symbol.role, SymbolRole::PotentialFeed { potential }
                if project.potential(*potential).is_some_and(|p| p.name == name))
        })
        .map(|symbol| PinRef::new(symbol.id, 0))
        .collect()
}

fn measured_args(m: &MeasuredCheck) -> crate::lesson::MeasureArgs {
    crate::lesson::MeasureArgs {
        kind: m.kind.clone(),
        between: m.between.clone(),
        at: m.at.clone(),
    }
}

fn measured_problem(m: &MeasuredCheck) -> Result<(), String> {
    if let Some(why) = measured_args(m).problem() {
        return Err(why);
    }
    if m.open.is_some() && crate::lesson::measure_kind(&m.kind) != Some("resistance") {
        return Err("`open` belongs to a resistance or continuity reading".to_owned());
    }
    Ok(())
}

/// Whether a reading in `facts` is of this kind, at these pins and in range.
fn measured_holds(facts: &Facts, m: &MeasuredCheck) -> bool {
    let Some(kind) = crate::lesson::measure_kind(&m.kind) else {
        return false;
    };
    facts.readings.iter().any(|r| {
        if r.kind != kind {
            return false;
        }
        let pins_ok = if kind == "current" {
            m.at.as_deref().is_some_and(|at| same_pin(&r.a, at))
        } else {
            let (Some(rb), [x, y]) = (r.b.as_deref(), m.between.as_slice()) else {
                return false;
            };
            (same_pin(&r.a, x) && same_pin(rb, y)) || (same_pin(&r.a, y) && same_pin(rb, x))
        };
        let size = r.value.abs();
        pins_ok
            && m.at_least.is_none_or(|v| size >= v)
            && m.at_most.is_none_or(|v| size <= v)
            && m.open.is_none_or(|o| r.open == o)
            && m.supply_off.is_none_or(|o| r.isolated == o)
    })
}

fn proved_dead(facts: &Facts, p: &ProvedDeadCheck) -> bool {
    if !facts.supply_off {
        return false;
    }
    let [x, y] = &p.between;
    let mut proved = false;
    let mut dead = false;
    let mut done = false;
    for r in &facts.readings {
        if r.kind == "supply_on" {
            (proved, dead, done) = (false, false, false);
            continue;
        }
        if r.kind == "proving" {
            done |= dead;
            proved = true;
            continue;
        }
        let Some(b) = r.b.as_deref() else { continue };
        let on_pins =
            (same_pin(&r.a, x) && same_pin(b, y)) || (same_pin(&r.a, y) && same_pin(b, x));
        if r.kind == "voltage" && on_pins {
            // A later live reading on the same pins undoes an earlier dead one.
            dead = proved && r.isolated && r.value.abs() <= DEAD_VOLTS;
        }
    }
    done
}

/// Whether two `tag:pin` texts name the same pin.
fn same_pin(have: &str, want: &str) -> bool {
    match (have.rsplit_once(':'), want.rsplit_once(':')) {
        (Some((ht, hp)), Some((wt, wp))) => hp == wp && tag_matches_text(ht, wt),
        // A bare tag (`-P1`) means any pin of that device: a lamp is lit when it carries voltage.
        (Some((ht, _)), None) => tag_matches_text(ht, want),
        _ => false,
    }
}

fn potential_kind_holds(cx: &Context<'_>, check: &PotentialKindCheck) -> bool {
    cx.project
        .wires()
        .filter(|w| {
            check
                .page
                .as_ref()
                .is_none_or(|name| page_matches(cx.project, w.page, name))
        })
        .filter_map(|w| cx.netlist.net_of_wire(w))
        .filter_map(|net| cx.netlist.net(net).potential())
        .filter_map(|id| cx.project.potential(id))
        .any(|p| p.kind == check.kind)
}

fn potential_holds(cx: &Context<'_>, check: &PotentialCheck) -> bool {
    let pins = check.wire.pins();
    let carries = |pin| {
        cx.netlist
            .potential_of(pin)
            .and_then(|id| cx.project.potential(id))
            .is_some_and(|p| p.name == check.is)
    };
    match pins.as_slice() {
        [one] => pins_named(cx.project, one).into_iter().any(carries),
        [a, b] => wire_joined(cx, a, b) && pins_named(cx.project, a).into_iter().any(carries),
        _ => false,
    }
}

fn terminal_exists(project: &Project, check: &TerminalCheck) -> bool {
    project.terminals().any(|t| {
        t.name == check.name
            && project
                .device(t.strip)
                .is_some_and(|strip| tag_matches(&strip.tag, &check.strip))
    })
}

fn wire_joined(cx: &Context<'_>, from: &str, to: &str) -> bool {
    let a = pins_named(cx.project, from);
    let b = pins_named(cx.project, to);
    a.iter()
        .any(|&x| b.iter().any(|&y| x != y && cx.netlist.connected(x, y)))
}

fn device_present(project: &Project, check: &DeviceCheck) -> bool {
    project
        .devices()
        .filter(|device| {
            check
                .tag
                .as_ref()
                .is_none_or(|tag| tag_matches(&device.tag, tag))
                && check.symbol.as_ref().is_none_or(|key| {
                    project
                        .symbols_of_device(device.id)
                        .iter()
                        .any(|s| s.symbol.0 == *key)
                })
        })
        .count()
        >= check.at_least
}

/// Whether a page is named by a lesson's text: by its name or its title.
pub fn page_matches(project: &Project, page: novo_core::PageId, text: &str) -> bool {
    project
        .page(page)
        .is_some_and(|p| p.name == text || p.title == text)
}

fn count(project: &Project, check: &CountCheck) -> usize {
    let on_page = |page| {
        check
            .page
            .as_ref()
            .is_none_or(|name| page_matches(project, page, name))
    };
    match check.kind {
        CountKind::Symbol => project
            .symbols()
            .filter(|s| on_page(s.page))
            .filter(|s| check.symbol.as_ref().is_none_or(|k| s.symbol.0 == *k))
            .count(),
        CountKind::Wire => project.wires().filter(|w| on_page(w.page)).count(),
        CountKind::Text => project.texts().filter(|t| on_page(t.page)).count(),
        CountKind::Junction => project.junctions().filter(|j| on_page(j.page)).count(),
        CountKind::Feed => {
            project
                .symbols()
                .filter(|s| on_page(s.page))
                .filter(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. }))
                .count()
                + project
                    .symbols()
                    .filter(|s| on_page(s.page))
                    .map(|s| s.feeds.len())
                    .sum::<usize>()
        }
        CountKind::Page => project.pages().count(),
        CountKind::Device => project.devices().count(),
        CountKind::Cable => project.cables().count(),
    }
}

/// What a wire shows in a panel field, as text.
pub fn wire_field_text(wire: &novo_core::Wire, name: &str) -> Option<String> {
    let property = |key: &str| {
        wire.properties.get(key).map(|v| match v {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Text(t) => t.clone(),
        })
    };
    match name {
        "length" => property("length_m"),
        "section" => wire.cross_section_mm2.map(|s| s.to_string()),
        "load" => property("load_current_a"),
        "method" => property("installation_method"),
        "insulation" => property("insulation"),
        "grouped" => property("grouped_circuits"),
        "emc_class" => property("emc.class"),
        "number" => wire.number.clone(),
        "number_locked" => property("wirenum.locked"),
        _ => None,
    }
}

fn same_value(have: &str, want: &str) -> bool {
    match (
        have.trim().replace(',', ".").parse::<f64>(),
        want.trim().replace(',', ".").parse::<f64>(),
    ) {
        (Ok(a), Ok(b)) => (a - b).abs() < 1e-9,
        _ => have.trim().eq_ignore_ascii_case(want.trim()),
    }
}

/// Whether the project holds a saved variant of this name (the JSON list the options module
/// writes into the project info), ignoring case.
fn variant_saved(project: &Project, name: &str) -> bool {
    let Some(Value::Text(json)) = project.info().properties.get("kc.variants") else {
        return false;
    };
    serde_json::from_str::<Vec<serde_json::Value>>(json).is_ok_and(|all| {
        all.iter().any(|v| {
            v.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.trim().eq_ignore_ascii_case(name.trim()))
        })
    })
}

/// Whether the project defines an option whose id or label is `name` (the JSON list the options
/// module writes into the project info as `kc.options`), ignoring case and spaces.
fn option_defined(project: &Project, name: &str) -> bool {
    let Some(Value::Text(json)) = project.info().properties.get("kc.options") else {
        return false;
    };
    let norm = |t: &str| t.split_whitespace().collect::<String>().to_lowercase();
    let wanted = norm(name);
    serde_json::from_str::<Vec<serde_json::Value>>(json).is_ok_and(|all| {
        all.iter().any(|o| {
            let id = o.get("id").and_then(|v| v.as_str());
            let label = o
                .get("spec")
                .and_then(|s| s.get("label"))
                .and_then(|v| v.as_str());
            id.into_iter().chain(label).any(|t| norm(t) == wanted)
        })
    })
}

fn project_field_holds(project: &Project, check: &ProjectFieldCheck) -> bool {
    let have = match project.info().properties.get(&check.name) {
        Some(novo_core::Value::Text(t)) if !t.trim().is_empty() => Some(t.clone()),
        // A statement of the Electrical inputs window (yes or no) is stored as a flag.
        Some(novo_core::Value::Bool(b)) => Some(if *b { "yes" } else { "no" }.to_owned()),
        // A numeric entry of the window (the diversity factor at the supply) reads as the number shown.
        Some(novo_core::Value::Float(n)) => Some(n.to_string()),
        Some(novo_core::Value::Int(n)) => Some(n.to_string()),
        _ => None,
    };
    check.is_set.is_none_or(|want| have.is_some() == want)
        && check
            .equals
            .as_ref()
            .is_none_or(|want| have.as_deref().is_some_and(|h| same_value(h, want)))
}

/// One of `wires` runs from one of the two pins to the other.
fn wire_among(project: &Project, wires: &[novo_core::WireId], check: &WireCheck) -> bool {
    let (from, to) = (
        pins_named(project, &check.from),
        pins_named(project, &check.to),
    );
    wires.iter().any(|id| {
        project.wire(*id).is_some_and(|w| {
            from.iter().any(|f| project.wires_at(*f).any(|x| x == w.id))
                && to.iter().any(|t| project.wires_at(*t).any(|x| x == w.id))
        })
    })
}

fn wire_field_holds(project: &Project, check: &WireFieldCheck) -> bool {
    let wires: Vec<_> = pins_named(project, &check.at)
        .into_iter()
        .flat_map(|pin| project.wires_at(pin))
        .filter_map(|id| project.wire(id))
        .collect();
    if wires.is_empty() {
        return false;
    }
    let texts: Vec<Option<String>> = wires
        .iter()
        .map(|w| wire_field_text(w, &check.name))
        .collect();
    let set_ok = match check.is_set {
        None => true,
        Some(true) => texts.iter().all(Option::is_some),
        Some(false) => texts.iter().all(Option::is_none),
    };
    set_ok
        && check.equals.as_ref().is_none_or(|want| {
            texts
                .iter()
                .all(|t| t.as_deref().is_some_and(|have| same_value(have, want)))
        })
}

/// The stored safety functions the lesson can read: `function` picks them by a part of the name
/// (any case; none: every function), then `field` names a key of the stored function
/// (`severity`, `frequency`, `avoidance`, `route`, `kind`, `stop_category`, `reset`, `latching`,
/// `restart_on_reset`, `feedback`, `contact_set`, `series_devices`, `blocks`, ...). With `equals`
/// the value must read the same (`S2`, `true`, `1`); with `at_least` a number must reach it, or a
/// list must be that long. With no `field` the check counts the functions picked.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SafetyCheck {
    #[serde(default)]
    pub function: Option<String>,
    /// Reads `field` of the block with this role (`sensor`, `logic`, `actuator`) instead of
    /// the function itself.
    #[serde(default)]
    pub block: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default, deserialize_with = "scalar_text")]
    pub equals: Option<String>,
    #[serde(default)]
    pub at_least: Option<usize>,
}

/// A recorded result of a safety function's validation plan. With no `outcome` any recorded result
/// counts (the test is no longer open); `test` is the start of the test id (`trigger`, `reset`,
/// `response`, `fault`); `at_least` is how many tests must match (default 1).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationCheck {
    #[serde(default)]
    pub function: Option<String>,
    #[serde(default)]
    pub test: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    /// `true`: only records with a written note count (the reason of a Not applicable).
    #[serde(default)]
    pub with_note: Option<bool>,
    /// `true`: only records with a name in By count.
    #[serde(default)]
    pub with_by: Option<bool>,
    /// `true`: only records with a Measured value count.
    #[serde(default)]
    pub with_measured: Option<bool>,
    #[serde(default)]
    pub at_least: Option<usize>,
}

/// The results a validation check can ask for (the stored names of `novo_checks::validation::Outcome`).
pub const VALIDATION_OUTCOMES: [&str; 3] = ["pass", "fail", "not_applicable"];

/// The key the application stores the records under (`novo_checks::validation::VALIDATION_KEY`).
const SAFETY_VALIDATION_KEY: &str = "safety.validation";

fn validation_holds(project: &Project, check: &ValidationCheck) -> bool {
    let Some(Value::Text(text)) = project.info().properties.get(SAFETY_VALIDATION_KEY) else {
        return false;
    };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(text) else {
        return false;
    };
    let wanted = check.function.as_ref().map(|f| f.to_lowercase());
    let records = list
        .iter()
        .filter(|v| {
            wanted.as_ref().is_none_or(|w| {
                v.get("function")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| n.to_lowercase().contains(w))
            })
        })
        .filter_map(|v| v.get("records").and_then(|r| r.as_array()))
        .flatten()
        .filter(|r| {
            let id = r.get("id").and_then(|i| i.as_str()).unwrap_or_default();
            let outcome = r
                .get("outcome")
                .and_then(|o| o.as_str())
                .unwrap_or("pending");
            let filled = |key: &str| {
                r.get(key)
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| !n.trim().is_empty())
            };
            let noted = filled("note");
            check.test.as_deref().is_none_or(|t| id.starts_with(t))
                && check.with_note.is_none_or(|w| w == noted)
                && check.with_by.is_none_or(|w| w == filled("by"))
                && check.with_measured.is_none_or(|w| w == filled("measured"))
                && match check.outcome.as_deref() {
                    Some(want) => outcome == want,
                    None => outcome != "pending",
                }
        })
        .count();
    records >= check.at_least.unwrap_or(1)
}

/// The key the application stores the functions under (`novo_checks::safety::FUNCTIONS_KEY`).
const SAFETY_FUNCTIONS_KEY: &str = "safety.functions";

fn safety_holds(project: &Project, facts: &Facts, check: &SafetyCheck) -> bool {
    let Some(Value::Text(text)) = project.info().properties.get(SAFETY_FUNCTIONS_KEY) else {
        return false;
    };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(text) else {
        return false;
    };
    let wanted = check.function.as_ref().map(|f| f.to_lowercase());
    let picked: Vec<&serde_json::Value> = list
        .iter()
        .filter(|f| {
            wanted.as_ref().is_none_or(|w| {
                f.get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| n.to_lowercase().contains(w))
            })
        })
        .collect();
    let Some(field) = &check.field else {
        return picked.len() >= check.at_least.unwrap_or(1);
    };
    let computed = matches!(
        field.as_str(),
        "achieved_pl" | "required_pl" | "achieved_sil" | "required_sil" | "met"
    );
    picked.iter().any(|f| {
        let owned;
        let value = if computed {
            let name = f.get("name").and_then(|n| n.as_str()).unwrap_or_default();
            let Some(r) = facts.safety_ratings.iter().find(|r| r.name == name) else {
                return false;
            };
            owned = match field.as_str() {
                "achieved_pl" => serde_json::Value::String(r.achieved_pl.clone()),
                "required_pl" => serde_json::Value::String(r.required_pl.clone()),
                "achieved_sil" => serde_json::Value::from(r.achieved_sil),
                "required_sil" => serde_json::Value::from(r.required_sil),
                _ => match r.met {
                    Some(m) => serde_json::Value::Bool(m),
                    None => return false,
                },
            };
            &owned
        } else if let Some(role) = &check.block {
            let role = role.to_lowercase();
            let Some(block) = f.get("blocks").and_then(|b| b.as_array()).and_then(|bs| {
                bs.iter().find(|b| {
                    b.get("role")
                        .and_then(|r| r.as_str())
                        .is_some_and(|r| r.to_lowercase() == role)
                })
            }) else {
                return false;
            };
            let Some(v) = block.get(field) else {
                return false;
            };
            v
        } else {
            let Some(v) = f.get(field) else {
                return false;
            };
            v
        };
        let shown = match value {
            serde_json::Value::String(t) => Some(t.clone()),
            serde_json::Value::Bool(b) => Some(b.to_string()),
            serde_json::Value::Number(n) => Some(
                n.as_f64()
                    .filter(|v| v.fract() == 0.0)
                    .map_or_else(|| n.to_string(), |v| format!("{v}")),
            ),
            _ => None,
        };
        let size = match value {
            serde_json::Value::Array(a) => Some(a.len() as f64),
            serde_json::Value::Number(n) => n.as_f64(),
            _ => None,
        };
        check
            .equals
            .as_ref()
            .is_none_or(|e| shown.as_deref() == Some(e.as_str()))
            && check
                .at_least
                .is_none_or(|n| size.is_some_and(|s| s >= n as f64))
    })
}

fn field_holds(project: &Project, check: &FieldCheck) -> bool {
    let Some(device) = project
        .devices()
        .find(|d| tag_matches(&d.tag, &check.device))
    else {
        return false;
    };
    let text = match check.name.as_str() {
        "description" => Some(device.description.clone()).filter(|d| !d.is_empty()),
        "part" => device
            .parts
            .first()
            .and_then(|p| project.part(*p))
            .map(|p| p.order_number.clone()),
        name => device.properties.get(name).map(|v| match v {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Text(t) => t.clone(),
        }),
    };
    let is_set = text.is_some();
    check.is_set.is_none_or(|want| want == is_set)
        && check
            .equals
            .as_ref()
            .is_none_or(|want| text.as_deref() == Some(want.as_str()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fault_named_by_pin_matches_the_full_tag_the_card_records() {
        assert!(fault_name_matches("=PLC+FLD-B6:+", "-B6:+"));
        assert!(fault_name_matches("-B6:+", "-B6:+"));
        assert!(!fault_name_matches("=PLC+FLD-B6:-", "-B6:+"));
        assert!(!fault_name_matches("=PLC+FLD-B6", "-B6:+"));
        assert!(fault_name_matches("=PLC+FLD-B6", "-B6"));
    }

    use novo_core::Document;

    use super::*;

    fn check(text: &str) -> Check {
        #[derive(Deserialize)]
        struct Holder {
            expect: Check,
        }
        toml::from_str::<Holder>(&format!("expect = {text}"))
            .unwrap()
            .expect
    }

    fn starter() -> Document {
        let mut doc = Document::new(novo_core::Project::new("T"));
        novo_tests::motor_starter(&mut doc).unwrap();
        doc
    }

    fn holds(check: &Check, doc: &Document, facts: &Facts, events: &[Event]) -> bool {
        let netlist = doc.project().netlist();
        let events: BTreeSet<Event> = events.iter().cloned().collect();
        check.eval(&Context {
            project: doc.project(),
            netlist: &netlist,
            facts,
            events: &events,
        })
    }

    #[test]
    fn a_project_field_check_reads_a_number_the_electrical_inputs_box_stored() {
        let c =
            check(r#"{ project_field = { name = "supply.diversity_factor", equals = "0.4" } }"#);
        let mut doc = starter();
        let facts = Facts::default();
        assert!(!holds(&c, &doc, &facts, &[]), "not stated yet");
        doc.transact("Set factor", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    "supply.diversity_factor".into(),
                    novo_core::Value::Float(0.4),
                );
            })
        })
        .unwrap();
        assert!(holds(&c, &doc, &facts, &[]));
        doc.transact("Set factor", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    "supply.diversity_factor".into(),
                    novo_core::Value::Float(0.8),
                );
            })
        })
        .unwrap();
        assert!(!holds(&c, &doc, &facts, &[]), "another value");
    }

    #[test]
    fn a_review_check_needs_the_score_on_that_project() {
        let c = check(r#"{ review = { example = "motor-starter", score = 80 } }"#);
        let doc = starter();
        let mut facts = Facts::default();
        assert!(!holds(&c, &doc, &facts, &[]), "nothing graded yet");
        facts.reviews.insert("pump-station".into(), 100);
        assert!(!holds(&c, &doc, &facts, &[]), "another project");
        facts.reviews.insert("motor-starter".into(), 79);
        assert!(!holds(&c, &doc, &facts, &[]));
        facts.reviews.insert("motor-starter".into(), 80);
        assert!(holds(&c, &doc, &facts, &[]));
        assert!(!c.reads_events(), "a score is state, not an event");
        assert!(c.validate().is_ok());
        assert!(
            check(r#"{ review = { example = "x", score = 0 } }"#)
                .validate()
                .is_err()
        );
        assert!(
            check(r#"{ review = { example = "x", score = 101 } }"#)
                .validate()
                .is_err()
        );
    }

    #[test]
    fn an_emc_check_counts_the_findings_of_one_rule_and_needs_them_measured() {
        let c = check(r#"{ emc = { rule = "EMC-01", at_most = 2 } }"#);
        let doc = starter();
        let mut facts = Facts::default();
        assert!(!holds(&c, &doc, &facts, &[]), "not measured is not met");
        facts.emc_measured = true;
        assert!(
            holds(&c, &doc, &facts, &[]),
            "a rule with no entry has no finding"
        );
        facts.emc.insert("EMC-01".into(), 3);
        assert!(!holds(&c, &doc, &facts, &[]));
        facts.emc.insert("EMC-01".into(), 2);
        assert!(holds(&c, &doc, &facts, &[]));
        facts.emc.insert("EMC-01".into(), 0);
        facts.emc.insert("EMC-04".into(), 5);
        assert!(holds(&c, &doc, &facts, &[]), "another rule does not count");
        assert!(!c.reads_events(), "findings are state, not an event");
        assert!(c.uses_emc());
        assert!(c.validate().is_ok());
        assert!(
            check(r#"{ emc = { rule = "EMC-1", at_most = 0 } }"#)
                .validate()
                .is_err()
        );
        assert!(
            check(r#"{ emc = { rule = "XMC-01", at_most = 0 } }"#)
                .validate()
                .is_err()
        );
        let all = check(
            r#"{ all = [ { page = "x" }, { not = { emc = { rule = "EMC-04", at_most = 0 } } } ] }"#,
        );
        assert!(all.uses_emc(), "found through all and not");
        assert!(!check(r#"{ page = "x" }"#).uses_emc());
    }

    #[test]
    fn an_openings_check_reads_the_vents_and_fans_count() {
        let doc = starter();
        let none = check(r#"{ openings = { at_most = 0 } }"#);
        let some = check(r#"{ openings = { at_least = 1 } }"#);
        let two = check(r#"{ openings = { at_least = 2, at_most = 2 } }"#);
        let mut facts = Facts::default();
        assert!(!holds(&none, &doc, &facts, &[]), "no cabinet, no answer");
        facts.openings = Some(0);
        assert!(holds(&none, &doc, &facts, &[]));
        assert!(!holds(&some, &doc, &facts, &[]));
        facts.openings = Some(2);
        assert!(!holds(&none, &doc, &facts, &[]));
        assert!(holds(&some, &doc, &facts, &[]));
        assert!(holds(&two, &doc, &facts, &[]));
        facts.openings = Some(3);
        assert!(!holds(&two, &doc, &facts, &[]));
        assert!(check("{ openings = {} }").validate().is_err());
    }

    #[test]
    fn an_applied_enclosure_ticks_the_step_whose_button_is_then_greyed() {
        // Apply is greyed out once the values are stored, so the click can
        // no longer come: the state ticks the step instead.
        let c = check(
            r#"{ any = [ { clicked = "cabinet.door.apply" }, { enclosure_depth = 250.0 } ] }"#,
        );
        let doc = starter();
        let mut facts = Facts::default();
        assert!(!holds(&c, &doc, &facts, &[]), "nothing stored, no click");
        facts.enclosure_depth = Some(250.0);
        assert!(holds(&c, &doc, &facts, &[]), "already applied");
        facts.enclosure_depth = Some(100.0);
        assert!(!holds(&c, &doc, &facts, &[]), "another depth is stored");
        let click = [Event::Clicked("cabinet.door.apply".into())];
        assert!(holds(&c, &doc, &facts, &click), "the click still works");
    }

    #[test]
    fn scalar_equals_pairs_of_pins_and_terminals_parse() {
        let c = check(r#"{ field = { device = "-K1", name = "plc.start.i", equals = 8 } }"#);
        let Check::Field(f) = c else { panic!() };
        assert_eq!(f.equals.as_deref(), Some("8"));
        let c = check(r#"{ potential = { wire = ["-X1:4", "-B1:+"], is = "+24 V" } }"#);
        let Check::Potential(p) = c else { panic!() };
        assert_eq!(p.wire.pins(), ["-X1:4", "-B1:+"]);
        let c = check(r#"{ terminal = { strip = "-X1", name = "11" } }"#);
        assert!(matches!(c, Check::Terminal(_)));
    }

    #[test]
    fn a_wire_field_check_reads_the_wires_at_a_pin() {
        let mut doc = starter();
        let (pin, ids) = {
            let p = doc.project();
            let (pin, _) = p
                .wires()
                .find_map(|w| match w.from {
                    novo_core::Endpoint::Pin { symbol, pin } => {
                        let r = novo_core::PinRef::new(symbol, pin);
                        p.pin_designation(r)
                            .filter(|d| d.contains(':'))
                            .map(|d| (d, r))
                    }
                    _ => None,
                })
                .expect("the starter has a wire on a pin");
            let ids: Vec<_> = pins_named(p, &pin)
                .into_iter()
                .flat_map(|r| p.wires_at(r))
                .collect();
            (pin, ids)
        };
        let ok = |name: &str, equals: &str| {
            check(&format!(
                r#"{{ wire_field = {{ at = "{pin}", name = "{name}", equals = {equals} }} }}"#
            ))
        };
        let none = Facts::default();
        assert!(
            !holds(&ok("length", "30"), &doc, &none, &[]),
            "nothing stated yet"
        );
        doc.transact("t", |tx| {
            for id in &ids {
                tx.update::<novo_core::Wire>(*id, |w| {
                    w.properties.insert("length_m".into(), Value::Float(30.0));
                    w.cross_section_mm2 = Some(2.5);
                })?;
            }
            Ok(())
        })
        .unwrap();
        assert!(holds(&ok("length", "30"), &doc, &none, &[]));
        assert!(
            holds(&ok("length", "\"30.0\""), &doc, &none, &[]),
            "numbers compare as numbers"
        );
        assert!(!holds(&ok("length", "31"), &doc, &none, &[]));
        assert!(holds(&ok("section", "2.5"), &doc, &none, &[]));
        assert!(!holds(&ok("load", "16"), &doc, &none, &[]));
        let bad = check(r#"{ wire_field = { at = "-F1:2", name = "colour" } }"#);
        assert!(
            bad.validate().is_err(),
            "a field the panel setter does not know"
        );
    }

    #[test]
    fn a_terminal_check_reads_the_model() {
        let doc = starter();
        let project = doc.project();
        let netlist = project.netlist();
        let facts = Facts::default();
        let events = BTreeSet::new();
        let cx = Context {
            project,
            netlist: &netlist,
            facts: &facts,
            events: &events,
        };
        let first = project
            .terminals()
            .next()
            .expect("the starter has terminals");
        let strip = project.device(first.strip).unwrap().tag.to_string();
        let holds = |name: &str| {
            Check::Terminal(TerminalCheck {
                strip: strip.clone(),
                name: name.to_owned(),
            })
            .eval(&cx)
        };
        assert!(holds(&first.name));
        assert!(!holds("no-such-terminal"));
    }

    #[test]
    fn events_facts_and_signals() {
        let doc = starter();
        let facts = Facts {
            tool: "wire".into(),
            page: Some("Main circuit".into()),
            selection: vec!["=A1+CAB-K1".into()],
            zoom: 2.0,
            wiring_mode: "lines".into(),
            live: true,
            live_coils: ["=A1+CAB-K1".to_owned()].into(),
            live_cogs: ["=A1+CAB-A1".to_owned()].into(),
            live_pins: ["=A1+CAB-K1:A1".to_owned()].into(),
            ..Facts::default()
        };
        let yes = |text: &str, events: &[Event]| holds(&check(text), &doc, &facts, events);
        assert!(yes("{ tool = \"wire\" }", &[]));
        assert!(!yes("{ tool = \"cable\" }", &[]));
        assert!(yes("{ page = \"Main circuit\" }", &[]));
        assert!(yes("{ selected = \"-K1\" }", &[]));
        assert!(!yes("{ selected = \"-F1\" }", &[]));
        assert!(yes("{ selected_count = 1 }", &[]));
        assert!(!yes("{ fault = \"*\" }", &[]));
        let faulted = Facts {
            faults: ["=A1+CAB-K1".to_owned(), "=A1+CAB-K1:13".to_owned()].into(),
            fault_count: 2,
            ..Facts::default()
        };
        let fault = |text: &str| holds(&check(text), &doc, &faulted, &[]);
        assert!(fault("{ fault = \"*\" }"));
        assert!(fault("{ fault = \"-K1\" }"));
        assert!(fault("{ fault = \"=A1+CAB-K1:13\" }"));
        assert!(!fault("{ fault = \"-F1\" }"));
        assert!(fault("{ not = { fault = \"-F1\" } }"));
        assert!(fault("{ faults_left = 2 }"));
        assert!(!fault("{ faults_left = 1 }"));
        assert!(yes("{ faults_left = 0 }", &[]));
        assert!(yes("{ zoom_at_least = 1.5 }", &[]));
        assert!(yes("{ wiring_mode = \"lines\" }", &[]));
        assert!(yes("{ live = true }", &[]));
        assert!(yes("{ coil_on = \"-K1\" }", &[]));
        assert!(!yes("{ coil_on = \"-K2\" }", &[]));
        assert!(yes("{ cog_runs = \"-A1\" }", &[]));
        assert!(!yes("{ cog_runs = \"-A2\" }", &[]));
        assert!(yes("{ lit = \"-K1:A1\" }", &[]));
        assert!(!yes("{ lit = \"-K1:A2\" }", &[]));
        assert!(yes("{ lit = \"-K1\" }", &[]), "a bare tag means any pin");
        assert!(!yes("{ lit = \"-K2\" }", &[]));
        assert!(!yes("{ signal = \"wheel_opened\" }", &[]));
        assert!(yes(
            "{ signal = \"wheel_opened\" }",
            &[Event::Signal("wheel_opened".into())]
        ));
        assert!(yes(
            "{ any = [ { command = \"x\" }, { clicked = \"y\" } ] }",
            &[Event::Clicked("y".into())]
        ));
        assert!(yes("{ not = { command = \"x\" } }", &[]));
        assert!(check("{ signal = \"s\" }").reads_events());
        assert!(!check("{ live = true }").reads_events());
        let shown = Facts {
            showing: ["cabinet.emc".to_owned()].into(),
            ..Facts::default()
        };
        let layer = check("{ showing = \"cabinet.emc\" }");
        assert!(holds(&layer, &doc, &shown, &[]));
        assert!(!yes("{ showing = \"cabinet.emc\" }", &[]));
        assert!(!layer.reads_events());
    }

    #[test]
    fn state_reads_the_document() {
        let doc = starter();
        let facts = Facts::default();
        let yes = |text: &str| holds(&check(text), &doc, &facts, &[]);
        assert!(yes("{ wire = { from = \"-F1:2\", to = \"-K1:1\" } }"));
        assert!(!yes("{ wire = { from = \"-F1:1\", to = \"-K1:6\" } }"));
        assert!(yes("{ device = { tag = \"-K1\" } }"));
        assert!(yes("{ device = { tag = \"=A1+CAB-K1\" } }"));
        assert!(!yes("{ device = { tag = \"=A2-K1\" } }"));
        assert!(!yes("{ device = { tag = \"-K9\" } }"));
        assert!(yes("{ count = { kind = \"page\", at_least = 2 } }"));
        assert!(!yes("{ count = { kind = \"page\", at_least = 3 } }"));
        assert!(yes(
            "{ count = { kind = \"symbol\", page = \"Control circuit\", at_least = 5 } }"
        ));
        assert!(yes("{ cable = { name = \"-W1\", cores_at_least = 4 } }"));
        assert!(!yes("{ cable = { name = \"-W2\" } }"));
        assert!(yes(
            "{ field = { device = \"-K1\", name = \"description\", is_set = true } }"
        ));
        assert!(!yes(
            "{ field = { device = \"-K1\", name = \"nothing\", is_set = true } }"
        ));
        assert!(yes(
            "{ field = { device = \"-K1\", name = \"nothing\", is_set = false } }"
        ));
        assert!(yes("{ problem_free = \"wire.overlap\" }"));
        let mut facts = Facts::default();
        facts.problems.insert("wire.overlap".into());
        assert!(!holds(
            &check("{ problem_free = \"wire.overlap\" }"),
            &doc,
            &facts,
            &[]
        ));
    }

    #[test]
    fn a_potential_is_read_from_the_net() {
        let doc = starter();
        let net = doc.project().netlist();
        let named: Vec<_> = doc
            .project()
            .potentials()
            .filter(|p| p.name == "L1")
            .map(|p| p.id)
            .collect();
        assert_eq!(named.len(), 1);
        // Some pin of -F1 sits on a net that carries exactly L1.
        let on_l1 = pins_named(doc.project(), "-F1:2")
            .into_iter()
            .chain(pins_named(doc.project(), "-F1:1"))
            .any(|pin| net.potential_of(pin) == Some(named[0]));
        let facts = Facts::default();
        let by_check = ["-F1:1", "-F1:2"].iter().any(|pin| {
            holds(
                &check(&format!(
                    "{{ potential = {{ wire = \"{pin}\", is = \"L1\" }} }}"
                )),
                &doc,
                &facts,
                &[],
            )
        });
        assert_eq!(on_l1, by_check);
        assert!(!holds(
            &check("{ potential = { wire = \"-F1:1\", is = \"NOPE\" } }"),
            &doc,
            &facts,
            &[]
        ));
    }

    #[test]
    fn devices_by_symbol_alone_and_counted() {
        let doc = starter();
        let facts = Facts::default();
        let any_symbol = doc
            .project()
            .symbols_of_device(doc.project().devices().next().unwrap().id)
            .first()
            .map(|s| s.symbol.0.clone())
            .unwrap();
        let yes = |text: &str| holds(&check(text), &doc, &facts, &[]);
        assert!(yes(&format!(
            "{{ device = {{ symbol = \"{any_symbol}\" }} }}"
        )));
        assert!(!yes("{ device = { symbol = \"iec/none/nothing\" } }"));
        let many = doc.project().devices().count();
        assert!(yes("{ device = { tag = \"-K1\", at_least = 1 } }"));
        assert!(!holds(
            &check(&format!(
                "{{ device = {{ symbol = \"{any_symbol}\", at_least = {} }} }}",
                many + 1
            )),
            &doc,
            &facts,
            &[]
        ));
        assert!(check("{ device = { symbol = \"x\" } }").validate().is_ok());
        assert!(check("{ device = { at_least = 2 } }").validate().is_err());
        assert!(
            check("{ all = [ { device = { at_least = 1 } } ] }")
                .validate()
                .is_err()
        );
    }

    #[test]
    fn revision_and_page_lock_checks_read_the_project() {
        let doc = starter();
        let no = holds(&check("{ revisions = 1 }"), &doc, &Facts::default(), &[]);
        assert!(!no, "a fresh project has no issued revision");
        let page = doc.project().pages().next().expect("a page").name.clone();
        let locked = format!("{{ page_locked = \"{page}\" }}");
        assert!(!holds(&check(&locked), &doc, &Facts::default(), &[]));
        assert!(holds(
            &check("{ revisions = 0 }"),
            &doc,
            &Facts::default(),
            &[]
        ));
    }

    #[test]
    fn a_feed_is_named_by_the_potential_it_supplies() {
        let doc = starter();
        let feed = doc
            .project()
            .symbols()
            .find_map(|s| match &s.role {
                novo_core::SymbolRole::PotentialFeed { potential } => {
                    Some((s.id, doc.project().potential(*potential)?.name.clone()))
                }
                _ => None,
            })
            .expect("the starter has a potential feed");
        let named = pins_named(doc.project(), &format!("feed:{}", feed.1));
        assert!(named.iter().any(|p| p.symbol == feed.0 && p.pin == 0));
        assert!(pins_named(doc.project(), "feed:no-such-potential").is_empty());
    }

    #[test]
    fn feeds_potential_kinds_and_closed_poles() {
        let doc = starter();
        let mut facts = Facts::default();
        facts.live_closed.insert("=A1+CAB-K1".into());
        let yes = |text: &str, facts: &Facts| holds(&check(text), &doc, facts, &[]);
        assert!(yes("{ pole_closed = \"-K1\" }", &facts));
        assert!(!yes("{ pole_closed = \"-F1\" }", &facts));
        // One pole of a button by its pin: the other pole being closed does not count.
        facts.live_closed.insert("=A1+CAB-S2".into());
        facts.live_closed.insert("=A1+CAB-S2:11".into());
        assert!(yes("{ pole_closed = \"-S2:11\" }", &facts));
        assert!(!yes("{ pole_closed = \"-S2:13\" }", &facts));
        // Feed symbols plus pins that define a potential.
        let feeds: usize = doc
            .project()
            .symbols()
            .map(|s| {
                usize::from(matches!(
                    s.role,
                    novo_core::SymbolRole::PotentialFeed { .. }
                )) + s.feeds.len()
            })
            .sum();
        assert!(yes(
            &format!("{{ count = {{ kind = \"feed\", at_least = {feeds} }} }}"),
            &facts
        ));
        assert!(!yes(
            &format!(
                "{{ count = {{ kind = \"feed\", at_least = {} }} }}",
                feeds + 1
            ),
            &facts
        ));
        assert!(!yes(
            "{ count = { kind = \"feed\", at_least = 9999 } }",
            &facts
        ));
        let any_kind = doc
            .project()
            .wires()
            .filter_map(|w| {
                doc.project()
                    .netlist()
                    .net_of_wire(w)
                    .and_then(|n| doc.project().netlist().net(n).potential())
            })
            .filter_map(|id| doc.project().potential(id))
            .map(|p| p.kind)
            .next();
        if let Some(kind) = any_kind {
            let name = serde_json::to_string(&kind).unwrap();
            assert!(yes(
                &format!("{{ potential_kind = {{ kind = {name} }} }}"),
                &facts
            ));
        }
        assert!(!yes(
            "{ potential_kind = { kind = \"dc_negative\", page = \"nowhere\" } }",
            &facts
        ));
    }

    #[test]
    fn typos_and_new_kinds_do_not_parse() {
        #[derive(Deserialize)]
        struct Holder {
            #[allow(dead_code)]
            expect: Check,
        }
        assert!(toml::from_str::<Holder>("expect = { comand = \"x\" }").is_err());
        assert!(
            toml::from_str::<Holder>(
                "expect = { wire = { from = \"a:1\", to = \"b:1\", via = 3 } }"
            )
            .is_err()
        );
    }

    #[test]
    fn tags_match_by_product_or_in_full() {
        let full = DeviceTag::parse("=A1+CAB-K1").unwrap();
        assert!(tag_matches(&full, "-K1"));
        assert!(tag_matches(&full, "=A1+CAB-K1"));
        assert!(!tag_matches(&full, "=A2-K1"));
        assert!(!tag_matches(&full, "-K2"));
        assert!(!tag_matches(&full, "not a tag"));
    }

    #[test]
    fn a_safety_check_reads_one_block_and_the_computed_rating() {
        let mut doc = starter();
        let stored = r#"[{"name":"Guard door","blocks":[{"role":"sensor","category":"1","dc_percent":0.0,"ccf":50},{"role":"logic","category":"3","dc_percent":90.0,"ccf":65}]}]"#;
        doc.transact("Store", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("safety.functions".to_owned(), Value::Text(stored.into()));
            })
        })
        .unwrap();
        let mut facts = Facts::default();
        let yes = |text: &str, facts: &Facts| holds(&check(text), &doc, facts, &[]);
        let c1 = r#"{ safety = { block = "sensor", field = "category", equals = 1 } }"#;
        assert!(yes(c1, &facts));
        assert!(!yes(
            r#"{ safety = { block = "logic", field = "category", equals = 1 } }"#,
            &facts
        ));
        assert!(yes(
            r#"{ safety = { block = "logic", field = "dc_percent", at_least = 90 } }"#,
            &facts
        ));
        let met = r#"{ safety = { function = "guard", field = "met", equals = true } }"#;
        assert!(!yes(met, &facts), "nothing rated yet");
        facts.safety_ratings.push(SafetyRatingFact {
            name: "Guard door".into(),
            achieved_pl: "c".into(),
            required_pl: "d".into(),
            achieved_sil: 1,
            required_sil: 2,
            met: Some(false),
        });
        assert!(!yes(met, &facts));
        assert!(yes(
            r#"{ safety = { function = "guard", field = "achieved_pl", equals = "c" } }"#,
            &facts
        ));
        assert!(yes(
            r#"{ safety = { field = "required_sil", at_least = 2 } }"#,
            &facts
        ));
        assert!(yes(
            r#"{ safety = { field = "met", equals = false } }"#,
            &facts
        ));
        facts.safety_ratings[0].met = Some(true);
        assert!(yes(met, &facts));
    }

    #[test]
    fn a_safety_check_reads_the_stored_functions() {
        let mut doc = starter();
        let stored = r#"[{"name":"Door stop","severity":"S2","frequency":"F1","latching":true,"stop_category":1,"blocks":[{},{}]}]"#;
        let yes = |text: &str, doc: &Document| holds(&check(text), doc, &Facts::default(), &[]);
        assert!(!yes("{ safety = {} }", &doc), "no function stored yet");
        doc.transact("Store", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("safety.functions".to_owned(), Value::Text(stored.into()));
            })
        })
        .unwrap();
        assert!(yes(
            r#"{ safety = { field = "severity", equals = "S2" } }"#,
            &doc
        ));
        assert!(!yes(
            r#"{ safety = { field = "severity", equals = "S1" } }"#,
            &doc
        ));
        assert!(yes(
            r#"{ safety = { function = "DOOR", field = "stop_category", equals = 1 } }"#,
            &doc
        ));
        assert!(yes(
            r#"{ safety = { field = "latching", equals = true } }"#,
            &doc
        ));
        assert!(yes(
            r#"{ safety = { field = "blocks", at_least = 2 } }"#,
            &doc
        ));
        assert!(!yes(
            r#"{ safety = { field = "blocks", at_least = 3 } }"#,
            &doc
        ));
        assert!(!yes(r#"{ safety = { function = "estop" } }"#, &doc));
        assert!(yes("{ safety = {} }", &doc));
        assert!(
            check(r#"{ safety = { equals = "S2" } }"#)
                .validate()
                .is_err()
        );
    }

    #[test]
    fn a_measured_check_matches_the_pins_in_either_order_and_the_size() {
        let c = check(
            r#"{ measured = { kind = "voltage", between = ["-K1:A1", "-K1:A2"], at_least = 200.0 } }"#,
        );
        let doc = starter();
        let mut facts = Facts::default();
        assert!(!holds(&c, &doc, &facts, &[]), "nothing measured yet");
        let taken = |a: &str, b: &str, v: f64| Taken {
            isolated: false,
            kind: "voltage".into(),
            a: a.into(),
            b: Some(b.into()),
            value: v,
            open: false,
        };
        facts.readings.push(taken("-K1:A1", "-K1:A2", 12.0));
        assert!(!holds(&c, &doc, &facts, &[]), "too small a reading");
        facts.readings.push(taken("-K1:A2", "-K1:A1", 230.0));
        assert!(holds(&c, &doc, &facts, &[]), "the leads can be swapped");
        assert!(c.validate().is_ok());
        assert!(
            check(r#"{ measured = { kind = "current", between = ["-K1:1", "-K1:2"] } }"#)
                .validate()
                .is_err(),
            "a current is read at one pin"
        );
    }

    #[test]
    fn log_checks_follow_the_facts() {
        let doc = starter();
        let mut facts = Facts::default();
        let open = check(r#"{ log_open = "faults" }"#);
        let marked = check(r#"{ log_marked = { log = "faults", row = "r2" } }"#);
        assert!(!holds(&open, &doc, &facts, &[]));
        facts.log_open = Some("faults".into());
        assert!(holds(&open, &doc, &facts, &[]));
        assert!(!holds(&marked, &doc, &facts, &[]));
        facts.log_marked.insert("faults/r2".into());
        assert!(holds(&marked, &doc, &facts, &[]));
    }

    #[test]
    fn a_step_that_takes_either_of_two_devices_asks_to_select() {
        let one = |t: &str| Check::Selected(t.to_owned());
        assert!(one("-S1").asks_to_select());
        assert!(Check::Any(vec![one("-S1"), one("-S0")]).asks_to_select());
        assert!(!Check::Not(Box::new(one("-S1"))).asks_to_select());
        assert!(!Check::SelectedCount(1).asks_to_select());
    }

    #[test]
    fn proved_dead_needs_the_meter_proved_before_and_after_an_isolated_reading() {
        let read = |kind: &str, v: f64, isolated: bool| Taken {
            kind: kind.to_owned(),
            a: "=A1+CAB-F3:1".to_owned(),
            b: Some("=A1+CAB-K1:A2".to_owned()),
            value: v,
            open: false,
            isolated,
        };
        let proving = |isolated| Taken {
            b: None,
            a: String::new(),
            ..read("proving", 230.0, isolated)
        };
        let check = ProvedDeadCheck {
            between: ["-F3:1".to_owned(), "-K1:A2".to_owned()],
        };
        let holds = |off: bool, readings: Vec<Taken>| {
            let facts = Facts {
                supply_off: off,
                readings,
                ..Facts::default()
            };
            proved_dead(&facts, &check)
        };
        let dead = read("voltage", 0.0, true);
        assert!(holds(
            true,
            vec![proving(false), dead.clone(), proving(true)]
        ));
        // The supply was on again since: the proof has to be done again.
        let on = Taken {
            b: None,
            a: String::new(),
            ..read("supply_on", 0.0, false)
        };
        assert!(!holds(
            true,
            vec![proving(false), dead.clone(), proving(true), on]
        ));
        assert!(!holds(
            false,
            vec![proving(false), dead.clone(), proving(true)]
        ));
        assert!(
            !holds(true, vec![dead.clone(), proving(true)]),
            "not proved before"
        );
        assert!(
            !holds(true, vec![proving(true), dead.clone()]),
            "not proved after"
        );
        assert!(
            !holds(
                true,
                vec![proving(false), read("voltage", 0.0, false), proving(false)]
            ),
            "0 V with the supply on proves nothing"
        );
        assert!(!holds(
            true,
            vec![
                proving(false),
                dead,
                read("voltage", 230.0, false),
                proving(true)
            ]
        ));
    }
}
