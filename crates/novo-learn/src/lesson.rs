//! The lesson file (`lesson.toml`, design §2): parsing and shape checks.
//!
//! Parsing is strict. Unknown keys are errors so a typo cannot silently
//! disable a check, and a file with a newer `format` is reported as such
//! before its keys are read.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::check::Check;
use crate::demo::DemoOp;
use crate::markup::{self, MarkupError};

/// The lesson format this build reads.
pub const FORMAT: u32 = 1;
/// Most steps in one lesson (design: 6 to 12 is the aim).
pub const MAX_STEPS: usize = 40;
/// Longest step text in characters (about three lines on the card).
pub const MAX_TEXT_CHARS: usize = 500;
/// Most notes on one step.
pub const MAX_NOTES: usize = 3;
/// Instruction lines on one step's card.
pub const MAX_HOW: usize = 8;

/// The language of the text to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Nl,
}

/// Why a lesson file was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LessonError {
    #[error("not valid lesson TOML: {0}")]
    Syntax(String),
    #[error("lesson format {0} needs a newer KoperCAD")]
    NeedsNewer(u32),
    /// A check or script operation this build does not know, from a newer
    /// KoperCAD (or a typo; the lint says which).
    #[error("needs a newer KoperCAD, or has a typo: {0}")]
    UnknownKind(String),
    #[error("{place}: {why}")]
    Invalid { place: String, why: String },
}

fn invalid(place: impl Into<String>, why: impl Into<String>) -> LessonError {
    LessonError::Invalid {
        place: place.into(),
        why: why.into(),
    }
}

/// Whether a lesson is shown to everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Ready,
    /// Shown to everyone with an "Early access" badge: the lesson runs, but
    /// its steps may still be rough or name controls that are not finished.
    /// Lints as a draft until it is promoted to `ready`.
    Early,
    /// Hidden unless drafts are shown; may name commands or anchors this
    /// build does not have yet.
    Draft,
    /// Withdrawn: never listed, never offered, never replayed. The folder stays
    /// so progress on it is not lost and `replaced_by` can point at the new
    /// lesson (docs/learning/PIPELINE.md, "Retiring a lesson").
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    #[default]
    Beginner,
    Intermediate,
    Advanced,
}

/// What kind of lesson this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Steps to follow.
    #[default]
    Lesson,
    /// A planted fault and a goal: each step names what must be true, and
    /// its `hints` help in three levels instead of telling the way.
    Challenge,
    /// The last lesson of a programme: the learner builds or repairs a whole
    /// project and the engine grades it against the gates in `grade`. Passed
    /// only when every step ticks by its own check; Skip never passes it.
    Capstone,
    /// An unhinted challenge scored as a plain list of the gates in `grade`
    /// that are met. No hints; Skip never passes it.
    Selfcheck,
}

impl Kind {
    /// Capstones and self-checks are graded by the engine.
    pub fn is_graded(self) -> bool {
        matches!(self, Kind::Capstone | Kind::Selfcheck)
    }
}

/// One lesson.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub format: u32,
    pub id: String,
    pub version: u32,
    #[serde(default)]
    pub status: Status,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub summary_nl: Option<String>,
    pub track: String,
    #[serde(default = "default_order")]
    pub order: i32,
    #[serde(default)]
    pub level: Level,
    #[serde(default)]
    pub kind: Kind,
    /// What was wrong and why, shown when a challenge ends.
    #[serde(default)]
    pub explain: String,
    /// For a retired lesson: the lesson that took its place.
    #[serde(default)]
    pub replaced_by: Option<String>,
    /// For a retired lesson: why it was withdrawn, one line, for the scorecard.
    #[serde(default)]
    pub retired_reason: Option<String>,
    #[serde(default)]
    pub explain_nl: Option<String>,
    #[serde(default)]
    pub minutes: u32,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub next: Vec<String>,
    /// `project.json`, a relative path, `@example`, `@example:<id>` (a spec-built
    /// shipped example, for instance `@example:roller-door`) or `@blank`.
    #[serde(default = "default_project")]
    pub project: String,
    /// The same drawing at the end of the lesson, for "Open finished
    /// version to compare": a relative path like `project`.
    #[serde(default)]
    pub finished: Option<String>,
    /// `false` for a lesson that reads, checks or writes documents and leaves the drawing as it
    /// was: there is no finished drawing to compare with, and the scorecard says `n/a`.
    #[serde(default = "yes")]
    pub drawing: bool,
    /// Name or title of the page shown on open.
    #[serde(default)]
    pub page: Option<String>,
    /// The lesson is about the design checks: the issue pill, the marks on
    /// symbols and the Issues list stay on. Otherwise they are quiet while
    /// the lesson runs, so the sample project's own warnings are not shown
    /// to a learner as if they were theirs.
    #[serde(default)]
    pub show_problems: bool,
    /// A lesson that teaches metering: while its planted fault is unrepaired the live view
    /// shows no wire colours and draws contacts as their coils command, so the drawing does not
    /// give the answer away. Lessons that teach reading the colours leave this off.
    #[serde(default)]
    pub hide_live_colours: bool,
    /// For a capstone or a self-check: the engine gates the project is graded
    /// by ([`crate::grade::GATES`]).
    #[serde(default)]
    pub grade: Vec<String>,
    /// Logs the lesson hands the learner: a fault history, a PLC or drive event list. A step
    /// opens one with `show_log`; the log pane shows it as a table.
    #[serde(default, rename = "log")]
    pub logs: Vec<LogSpec>,
    /// The learning paths this lesson is in, each with its place in that path. Membership lives
    /// here, in the lesson's own folder, so adding a lesson never edits a shared list
    /// (`paths = [{ id = "first-hour", order = 30 }]`; a path's own title is `paths/<id>.toml`).
    #[serde(default)]
    pub paths: Vec<PathSlot>,
    /// For a capstone or a self-check: the programme it closes (`tin`). The programme's capstone
    /// and self-check lists are built from these, not written in a shared file.
    #[serde(default)]
    pub programme: Option<String>,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
}

/// One lesson's place in one learning path: lessons of a path run in `order`, then by id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSlot {
    pub id: String,
    pub order: i32,
}

fn default_order() -> i32 {
    100
}

fn yes() -> bool {
    true
}

fn default_project() -> String {
    "project.json".to_owned()
}

/// One step of a lesson.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    pub text: String,
    #[serde(default)]
    pub text_nl: Option<String>,
    /// The instructions, one line each, numbered on the card: the keys and
    /// clicks and why. Same markup as `text` (`{key:..}`, `{ui:..}`).
    #[serde(default)]
    pub how: Vec<String>,
    /// The Dutch lines; as many as `how`, or none.
    #[serde(default)]
    pub how_nl: Vec<String>,
    #[serde(default)]
    pub point: Option<Target>,
    #[serde(default)]
    pub note: Vec<Note>,
    /// Hints from vague to specific, shown one at a time on request.
    #[serde(default)]
    pub hints: Vec<String>,
    /// The Dutch hints; as many as `hints`, or none.
    #[serde(default)]
    pub hints_nl: Vec<String>,
    /// What ticks the step. None is a reading step with a Next button.
    #[serde(default)]
    pub expect: Option<Check>,
    /// Wait for Next even after the check holds (read, then act).
    #[serde(default)]
    pub pause: bool,
    /// The step done by script: how CI replays the lesson, and what a later
    /// "Do it for me" runs.
    #[serde(default)]
    pub solve: Vec<SolveOp>,
    /// Why the step has no `solve`: a file dialog, a drag no script can
    /// make. The replay lists the step as "not scripted" with this reason
    /// instead of leaving a silent gap.
    #[serde(default)]
    pub manual: Option<String>,
    /// A question to answer before the learner sees the result: the card
    /// shows the options, the step ticks (`expect = { predicted = true }`)
    /// once one is chosen, and says whether the guess was right.
    #[serde(default)]
    pub predict: Option<Predict>,
    /// What "Show me how" plays (`demo`): key caps, typing, a moving pointer. A step
    /// that gives none gets one derived from its check, `solve` and `point`.
    #[serde(default)]
    pub demo: Vec<DemoOp>,
    /// Faults put into the live circuit when the step opens, without saying which
    /// (fault-finding lessons). Planting the same fault again changes nothing.
    #[serde(default)]
    pub plant: Vec<FaultSpec>,
    /// The id of a `[[log]]` of the lesson to show in the log pane when the step opens.
    #[serde(default)]
    pub show_log: Option<String>,
    /// Closes the drawer below the drawing when the step opens: an earlier step had the learner
    /// open it, and left open it takes the height the lesson card needs.
    #[serde(default)]
    pub close_drawer: bool,
    /// The goal is how things stand, not a change the person must make: a check with a `not`
    /// counts even when it already holds as the step opens (an output that is to be off).
    #[serde(default)]
    pub state_goal: bool,
    /// Devices pushed off the grid when the step opens, so the tidy and snap tools have
    /// something to do (the learner sees what they repair). Applied once per lesson run.
    #[serde(default)]
    pub untidy: Vec<UntidySpec>,
}

/// A device nudged off the grid by `dx`, `dy` millimetres (every symbol of it on the page the
/// lesson shows). Wires that end on it follow and get a dog leg.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UntidySpec {
    pub device: String,
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
}

/// A log the lesson attaches (`[[log]]`): rows of time, source, code and text, as the fault
/// history of a drive or the event list of a PLC shows them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_nl: Option<String>,
    /// What device the log comes from: `faults`, `plc`, `drive` or `events`. Sets the
    /// heading words of the pane and nothing else.
    #[serde(default = "default_log_kind")]
    pub kind: String,
    #[serde(rename = "row")]
    pub rows: Vec<LogRow>,
}

fn default_log_kind() -> String {
    "events".to_owned()
}

/// The kinds of log a lesson may attach.
pub const LOG_KINDS: [&str; 4] = ["faults", "plc", "drive", "events"];

/// One line of a log.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogRow {
    /// A name a `log_marked` check can use; the row's position when absent.
    #[serde(default)]
    pub id: Option<String>,
    /// As the device prints it: `2026-03-02 14:07:31`, `00:04:12.350`, `+3.2 s`.
    pub time: String,
    /// Who wrote the line: a device, task or module (`-A1`, `Drive 2`, `PLC`).
    #[serde(default)]
    pub source: String,
    /// The event or fault code as printed (`F0021`, `W113`, `EVT 17`).
    #[serde(default)]
    pub code: String,
    pub text: String,
    #[serde(default)]
    pub text_nl: Option<String>,
    /// `info`, `warning` or `fault`: colours the row.
    #[serde(default = "default_log_level")]
    pub level: String,
}

fn default_log_level() -> String {
    "info".to_owned()
}

/// The levels a log row may have.
pub const LOG_LEVELS: [&str; 3] = ["info", "warning", "fault"];

impl LogRow {
    /// The name a `log_marked` check and the pane use for this row of `rows` at `index`.
    pub fn key(&self, index: usize) -> String {
        self.id.clone().unwrap_or_else(|| index.to_string())
    }

    pub fn text(&self, lang: Lang) -> &str {
        pick(&self.text, self.text_nl.as_deref(), lang)
    }
}

impl LogSpec {
    pub fn title(&self, lang: Lang) -> &str {
        pick(&self.title, self.title_nl.as_deref(), lang)
    }
}

/// The options of a prediction step, and which one is right.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Predict {
    pub options: Vec<String>,
    #[serde(default)]
    pub options_nl: Vec<String>,
    /// Index of the right option.
    pub answer: usize,
    /// Why, shown after any answer.
    pub why: String,
    #[serde(default)]
    pub why_nl: Option<String>,
    /// Why each wrong option is wrong, one per option and empty for the right one; shown
    /// before `why` to the learner who picked it (walk PC2-37).
    #[serde(default)]
    pub wrong: Vec<String>,
    #[serde(default)]
    pub wrong_nl: Vec<String>,
}

impl Predict {
    pub fn options(&self, lang: Lang) -> &[String] {
        if lang == Lang::Nl && self.options_nl.len() == self.options.len() {
            &self.options_nl
        } else {
            &self.options
        }
    }

    pub fn why(&self, lang: Lang) -> &str {
        pick(&self.why, self.why_nl.as_deref(), lang)
    }

    /// What is wrong with this option, when the lesson says it.
    pub fn wrong_note(&self, option: usize, lang: Lang) -> Option<&str> {
        let notes = if lang == Lang::Nl && self.wrong_nl.len() == self.options.len() {
            &self.wrong_nl
        } else {
            &self.wrong
        };
        notes
            .get(option)
            .map(String::as_str)
            .filter(|n| !n.is_empty() && option != self.answer)
    }
}

/// A small callout next to a target. (Unknown keys are refused by
/// [`Target`], which receives every key that is not `text` or `text_nl`.)
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Note {
    #[serde(flatten)]
    pub target: Target,
    pub text: String,
    #[serde(default)]
    pub text_nl: Option<String>,
}

/// Where a pointer or note goes: one of `ui`, `at` or `area`.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    #[serde(default)]
    pub ui: Option<UiPath>,
    #[serde(default)]
    pub at: Option<At>,
    #[serde(default)]
    pub area: Option<Area>,
    #[serde(default)]
    pub view: View,
}

/// One anchor id, or a path of ids from outer to inner (a menu, then an item).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum UiPath {
    One(String),
    Path(Vec<String>),
}

impl UiPath {
    pub fn ids(&self) -> Vec<&str> {
        match self {
            UiPath::One(id) => vec![id.as_str()],
            UiPath::Path(ids) => ids.iter().map(String::as_str).collect(),
        }
    }
}

/// A spot on the drawing, by tag and pin name, never by entity id.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct At {
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// A wire by its two ends, `tag:pin`.
    #[serde(default)]
    pub wire: Option<[String; 2]>,
    /// A potential feed by the name of its potential (`L1`). Use it for a
    /// feed the person drew themselves, which lands wherever they dropped
    /// it, never a coordinate.
    #[serde(default)]
    pub feed: Option<String>,
}

/// A rectangle on a page, in millimetres.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub page: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Whether a canvas target moves the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// Move the view only when the target is off screen.
    #[default]
    Reveal,
    Keep,
}

/// One operation of a `solve` script.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum SolveOp {
    Command(CommandOp),
    Place(PlaceOp),
    Wire(WireOp),
    Tee(TeeOp),
    FeedRow(FeedRowOp),
    Select(SelectOp),
    Choose(ChooseOp),
    Page(PageOp),
    Cable(CableOp),
    IssueRevision(IssueRevisionOp),
    Options(OptionsOp),
    AssignPart(AssignPartOp),
    Key(KeySolveOp),
    LivePole(LivePoleOp),
    LiveCoil(LiveCoilOp),
    SetPotential(SetPotentialOp),
    SetSafety(SetSafetyOp),
    Rename(RenameOp),
    SetProperty(SetPropertyOp),
    SetWire(SetWireOp),
    SetProjectField(SetProjectFieldOp),
    UiClick(UiClickOp),
    ListRow(ListRowOp),
    TypeText(TypeTextOp),
    CabinetPlace(CabinetPlaceOp),
    CabinetRotate(CabinetRotateOp),
    CabinetRemove(CabinetRemoveOp),
    Cabinet(CabinetOp),
    Fault(FaultOp),
    Repair(RepairOp),
    Measure(MeasureOp),
    Supply(SupplyOp),
    Proving(ProvingOp),
    MarkLogRow(MarkLogRowOp),
    ShowWhere(ShowWhereOp),
    LiveProcess(LiveProcessOp),
}

/// A fault put into the live circuit (fault-finding lessons): what is wrong, in
/// the words of the simulator's defect list (`novo_sim::inject::Defect`), by the
/// printed names of the drawing. Nothing is stored in the project; the live view
/// solves the circuit with the fault in it, and leaving the live view repairs it.
///
/// `defect` is one of [`FAULT_KINDS`]; the other keys are the ones that kind
/// needs (`device` and optional `pin` for the contact and coil kinds, `at` for a
/// conductor or pin, `number` for a wire number, `potential` for a supply).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultSpec {
    pub defect: String,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub potential: Option<String>,
    /// For `safety_test`: the name of the safety function (Check > Safety functions).
    #[serde(default)]
    pub function: Option<String>,
    /// For `safety_test`: the id of one fault test of that function's validation plan
    /// (`fault:weld:-K1`, `fault:open:-S0`, ...).
    #[serde(default)]
    pub test: Option<String>,
    /// A welded make contact keeps the device's break contacts open (mirror contacts).
    #[serde(default)]
    pub mirror: bool,
    /// For `earth_leak`: the resistance of the leak to earth, ohm.
    #[serde(default)]
    pub ohms: Option<u32>,
    /// For `overload`: the current the motor draws, percent of its rated current.
    #[serde(default)]
    pub percent: Option<u32>,
}

/// The fault kinds a lesson can plant, with the keys each one needs.
pub const FAULT_KINDS: &[(&str, &[&str])] = &[
    ("contact_welded", &["device"]),
    ("contact_stuck_open", &["device"]),
    ("tripped", &["device"]),
    ("coil_open", &["device"]),
    ("coil_stuck_on", &["device"]),
    ("conductor_open", &["at"]),
    ("wire_broken", &["number"]),
    ("phase_lost", &["potential"]),
    ("phases_swapped", &["device"]),
    ("earth_fault", &["at"]),
    ("earth_leak", &["at", "ohms"]),
    ("overload", &["device", "percent"]),
    ("short_to", &["at", "potential"]),
    ("safety_test", &["function", "test"]),
    ("plc_output_dead", &["at"]),
    ("plc_output_stuck_on", &["at"]),
    ("plc_input_dead", &["at"]),
    ("plc_input_stuck_on", &["at"]),
];

impl FaultSpec {
    /// What is missing or wrong in this fault, if anything.
    pub fn problem(&self) -> Option<String> {
        let Some((_, needs)) = FAULT_KINDS.iter().find(|(k, _)| *k == self.defect) else {
            let all: Vec<&str> = FAULT_KINDS.iter().map(|(k, _)| *k).collect();
            return Some(format!(
                "no fault kind `{}` (one of {})",
                self.defect,
                all.join(", ")
            ));
        };
        for key in *needs {
            let have = match *key {
                "device" => &self.device,
                "at" => &self.at,
                "number" => &self.number,
                "function" => &self.function,
                "test" => &self.test,
                "ohms" => {
                    if self.ohms.is_none_or(|n| n == 0) {
                        return Some(format!("fault `{}` needs `{key}` above 0", self.defect));
                    }
                    continue;
                }
                "percent" => {
                    if self.percent.is_none_or(|n| n == 0) {
                        return Some(format!("fault `{}` needs `{key}` above 0", self.defect));
                    }
                    continue;
                }
                _ => &self.potential,
            };
            if have.as_deref().is_none_or(|v| v.trim().is_empty()) {
                return Some(format!("fault `{}` needs `{key}`", self.defect));
            }
        }
        None
    }

    /// The names of the drawing this fault sits on: device tags, pins (`-K1:13`), wire
    /// numbers and supplies. What a `fault` check matches against.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(d) = &self.device {
            out.push(d.clone());
            if let Some(p) = &self.pin {
                out.push(format!("{d}:{p}"));
            }
        }
        for v in [&self.at, &self.number, &self.potential]
            .into_iter()
            .flatten()
        {
            out.push(v.clone());
            if let Some((tag, _)) = v.rsplit_once(':') {
                out.push(tag.to_owned());
            }
        }
        out
    }
}

/// Puts a fault into the live circuit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultOp {
    pub fault: FaultSpec,
}

/// Repairs the faults on a device, pin, wire number or supply (what the Repair button of
/// the Defects card does), or every fault with `"*"`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairOp {
    pub repair: String,
}

/// The measurement kinds, as a lesson file writes them. `continuity` is a resistance reading
/// that beeps below 30 ohms.
pub const MEASURE_KINDS: [&str; 3] = ["voltage", "resistance", "current"];

/// The kind a lesson's word names (`continuity` is a resistance), or `None`.
pub fn measure_kind(word: &str) -> Option<&'static str> {
    match word.trim().to_ascii_lowercase().as_str() {
        "voltage" => Some("voltage"),
        "resistance" | "continuity" => Some("resistance"),
        "current" => Some("current"),
        _ => None,
    }
}

/// Takes a reading with the Measure tool of the live view, as the learner does with its two
/// probes: a voltage or resistance `between` two pins (`-K1:A1`, `-X1:3`), a current `at` one pin.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasureOp {
    pub measure: MeasureArgs,
}

/// Switches the incoming supply off or on, as the button on the Measure card does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyOp {
    pub supply_off: bool,
}

/// Tests the meter on the proving unit, as the button on the Measure card does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvingOp {
    pub test_meter: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasureArgs {
    /// `voltage`, `resistance`, `continuity` or `current`.
    pub kind: String,
    #[serde(default)]
    pub between: Vec<String>,
    #[serde(default)]
    pub at: Option<String>,
}

impl MeasureArgs {
    /// What is wrong with this measurement, if anything.
    pub fn problem(&self) -> Option<String> {
        let Some(kind) = measure_kind(&self.kind) else {
            return Some(format!(
                "no measurement `{}` (one of voltage, resistance, continuity, current)",
                self.kind
            ));
        };
        if kind == "current" {
            if self.at.as_deref().is_none_or(|a| a.trim().is_empty()) || !self.between.is_empty() {
                return Some("a current is read `at` one pin, with no `between`".to_owned());
            }
        } else if self.between.len() != 2 || self.at.is_some() {
            return Some(format!("a {kind} is read `between` exactly two pins"));
        }
        None
    }
}

/// Lights what carries the potential of a feed on the current page, as
/// right-click on the feed, Show where it goes does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowWhereOp {
    pub show_where: String,
}

/// Lets the process of an open window (Pump pit, Air unit, Filter plant) run on for this many
/// seconds of its own time, as waiting beside it does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveProcessOp {
    pub live_process: f64,
}

/// Marks a row of a lesson log, as a click on the row does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkLogRowOp {
    pub mark_log_row: MarkLogRowArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkLogRowArgs {
    pub log: String,
    pub row: String,
}

/// A pointer click on the middle of an anchored control, as a person's
/// click: what a step that says "press the Apply button" does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiClickOp {
    pub ui_click: String,
}

/// A click on one row of a list (`issues.list`), by the row's text (a part
/// of it is enough), then, for a right click, on an entry of the menu that
/// opens.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListRowOp {
    pub list_row: ListRowArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListRowArgs {
    /// The anchor of the list.
    pub list: String,
    /// The row's text, or a part of it.
    pub row: String,
    /// Click with the right button, which opens the row's menu.
    #[serde(default)]
    pub right: bool,
    /// The menu entry to click after a right click.
    #[serde(default)]
    pub choose: Option<String>,
}

/// Text typed into the field that has the keyboard focus.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeTextOp {
    pub type_text: String,
}

/// A drop on the Cabinet plate: the device (by tag) with its top left corner
/// at `x`, `y` millimetres on the plate, as dragging it there does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetPlaceOp {
    pub cabinet_place: CabinetPlaceArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetPlaceArgs {
    pub device: String,
    pub x: f64,
    pub y: f64,
}

/// A device on the plate turned a quarter (the R key in the Cabinet).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetRotateOp {
    pub cabinet_rotate: String,
}

/// A device taken off the plate (Delete in the Cabinet).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetRemoveOp {
    pub cabinet_remove: String,
}

/// The Place all preview: `place_all` shows it, `accept` takes it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetOp {
    pub cabinet: CabinetStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CabinetStep {
    PlaceAll,
    Accept,
}

/// Renames what a label names, as the rename box does: a device tag
/// (`-K1`), a terminal by designation (`-X1:4`), an interruption point
/// (`IP2`) or a feed's potential.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameOp {
    pub rename: RenameArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameArgs {
    pub target: String,
    pub to: String,
}

/// Sets a property of a device as typing it in the Inspector does (`rated_current_a`,
/// `trip_curve`, `breaking_capacity_ka`, ...): the same parsing, one undo step. A value the
/// Inspector refuses is refused here, and the step reports it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPropertyOp {
    pub set_property: SetPropertyArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPropertyArgs {
    /// The device tag as the drawing prints it (`-F1`).
    pub device: String,
    pub name: String,
    #[serde(deserialize_with = "text_or_number")]
    pub value: String,
}

/// Sets what the Wire panel sets on the wires that end at one pin (`-F1:2`): run length in
/// metres, cross-section in mm², design current in amperes, installation method, insulation
/// and the number of grouped circuits. Give at least one; the values are parsed as the panel
/// parses them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetWireOp {
    pub set_wire: SetWireArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetWireArgs {
    pub at: String,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub length: Option<String>,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub section: Option<String>,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub load: Option<String>,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub method: Option<String>,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub insulation: Option<String>,
    #[serde(default, deserialize_with = "opt_text_or_number")]
    pub grouped: Option<String>,
}

impl SetWireArgs {
    /// The (field, value) pairs given, in panel order.
    pub fn fields(&self) -> Vec<(&'static str, &str)> {
        [
            ("length", &self.length),
            ("section", &self.section),
            ("load", &self.load),
            ("method", &self.method),
            ("insulation", &self.insulation),
            ("grouped", &self.grouped),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.as_deref().map(|v| (k, v)))
        .collect()
    }
}

/// Sets one project property the Electrical inputs window (Check menu) holds, as its drop-down
/// does: `plant.earthing` (TN-S, TN-C-S, TN-C, TT, IT), `plant.zone` (0, 1, 2, 20, 21, 22) or
/// `plant.ip_min` (IP54) or `machine.phase_sequence_risk` (yes, no). An empty `value` clears it back to "not stated". `supply.diversity_factor`
/// (the Distribution box) can be read by a `project_field` check but not set by a solve op.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetProjectFieldOp {
    pub set_project_field: SetProjectFieldArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetProjectFieldArgs {
    pub name: String,
    #[serde(deserialize_with = "text_or_number")]
    pub value: String,
}

/// The project properties a `set_project_field` op and a `project_field` check may name.
/// `machine.phase_sequence_risk` is a statement: `yes` or `no`.
pub const PROJECT_FIELDS: [&str; 7] = [
    "plant.earthing",
    "plant.earth_electrode_ohm",
    "plant.it_first_fault_ma",
    "plant.zone",
    "plant.ip_min",
    "machine.phase_sequence_risk",
    "supply.diversity_factor",
];

/// Fields of `PROJECT_FIELDS` that a `project_field` check can read but a solve op cannot set
/// (typed into a box the replay has no operation for).
pub const READ_ONLY_PROJECT_FIELDS: [&str; 1] = ["supply.diversity_factor"];

/// The wire panel fields a `set_wire` op and a `wire_field` check may name.
pub const WIRE_FIELDS: [&str; 9] = [
    "length",
    "section",
    "load",
    "method",
    "insulation",
    "grouped",
    // Set in the Show net classes card, not in the wire panel: a check reads it, `set_wire` cannot.
    "emc_class",
    // Set with the wire number commands: a check reads them, `set_wire` cannot.
    "number",
    "number_locked",
];

/// A TOML string or number, read as the text a field shows (`value = 16` is `"16"`).
fn text_or_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scalar {
        Text(String),
        Int(i64),
        Float(f64),
    }
    Ok(match Scalar::deserialize(d)? {
        Scalar::Text(t) => t,
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
    })
}

fn opt_text_or_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scalar {
        Text(String),
        Int(i64),
        Float(f64),
    }
    Ok(Option::<Scalar>::deserialize(d)?.map(|v| match v {
        Scalar::Text(t) => t,
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
    }))
}

/// A click on a pole badge of the live view (Shift+click: this pole only).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LivePoleOp {
    pub live_pole: LivePoleArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LivePoleArgs {
    pub device: String,
    #[serde(default)]
    pub shift: bool,
}

/// A click on a coil badge of the live view; `output` for a PLC output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveCoilOp {
    pub live_coil: LiveCoilArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveCoilArgs {
    pub device: String,
    #[serde(default)]
    pub output: bool,
}

/// The right-click chip of a feed: the feed at a spot takes the potential
/// the chip names (`PE`, `L1`, `+24 V`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPotentialOp {
    pub set_potential: SetPotentialArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPotentialArgs {
    /// Where the feed's symbol is, in millimetres.
    pub feed_at: [f64; 2],
    /// Its page; the page shown when missing.
    #[serde(default)]
    pub page: Option<String>,
    pub chip: String,
}

/// A value typed or chosen in the Safety functions window, without the window: sets `field`
/// of the stored function (picked by a part of its name), or of its block with the given role
/// (`sensor`, `logic`, `actuator`). The value takes the field's type (`"S2"`, `90`, `true`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSafetyOp {
    pub set_safety: SetSafetyArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSafetyArgs {
    pub function: String,
    #[serde(default)]
    pub block: Option<String>,
    pub field: String,
    pub value: serde_json::Value,
}

/// A key pressed on the keyboard, by name (`Enter`, `Escape`, `Tab`, `Y`):
/// what takes a preview or a dialog.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeySolveOp {
    pub key: String,
    /// Hold the key down this many seconds, then let go (a hold opens the
    /// wheel); a plain press otherwise.
    #[serde(default)]
    pub hold: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandOp {
    pub command: String,
    #[serde(default)]
    pub arg: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceOp {
    pub place: PlaceArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceArgs {
    pub symbol: String,
    pub page: String,
    pub x: f64,
    pub y: f64,
    /// Place it as another function of this existing device (a contact
    /// image of `-K1`) instead of a new device.
    #[serde(default)]
    pub parent: Option<String>,
    /// Quarter turns, as the R key gives them.
    #[serde(default)]
    pub turns: u8,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireOp {
    pub wire: [String; 2],
    /// Bend points the person clicks on the way, in millimetres.
    #[serde(default)]
    pub via: Vec<[f64; 2]>,
    /// `corners` or `lines`; the wiring mode the wire is drawn in.
    #[serde(default)]
    pub mode: Option<String>,
}

/// A wire from a pin to a pin that starts with a T on `onto`'s wire at a
/// point, as dragging a wire onto another one does.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeeOp {
    pub tee: TeeArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeeArgs {
    pub from: String,
    pub onto: String,
    pub at: [f64; 2],
}

/// A row of potential feeds, one per name, side by side from a point.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedRowOp {
    pub feed_row: FeedRowArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedRowArgs {
    pub names: Vec<String>,
    pub page: String,
    pub x: f64,
    pub y: f64,
}

/// Answers the step's prediction question with this option (0 is the first).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChooseOp {
    pub choose: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectOp {
    pub select: String,
    /// Add to the selection instead of replacing it (Shift+click).
    #[serde(default)]
    pub add: bool,
    /// With `a~b` (a wire by its two pins): pick the wire as a single click on
    /// it does, which opens the panels that read a picked wire, instead of
    /// selecting it, which opens the Inspector.
    #[serde(default)]
    pub pick: bool,
}

/// A cable over the wires that join these pairs of pins.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableOp {
    pub cable: CableArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableArgs {
    pub name: String,
    pub wires: Vec<[String; 2]>,
}

/// A step of the Project options and variants window, as its buttons do it: `define` adds a yes/no
/// option of that name (its id is the name in lower case with `_`), `tie` makes a device appear
/// only while an option is on or off, `set` switches an option, `save` saves the current choice
/// as a variant of that name. One key per op.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsOp {
    pub options: OptionsArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsArgs {
    #[serde(default)]
    pub define: Option<String>,
    #[serde(default)]
    pub tie: Option<OptionTie>,
    #[serde(default)]
    pub set: Option<OptionSet>,
    #[serde(default)]
    pub save: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionTie {
    pub device: String,
    pub option: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionSet {
    pub option: String,
    pub on: bool,
}

/// Issues a revision of the project.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueRevisionOp {
    pub issue_revision: IssueRevisionArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueRevisionArgs {
    pub description: String,
}

/// Assigns a catalog part, by maker and order number, to a device.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignPartOp {
    pub assign_part: AssignPartArgs,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignPartArgs {
    pub device: String,
    pub manufacturer: String,
    pub order_number: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageOp {
    pub page: String,
}

impl Lesson {
    /// Whether a step checks EMC findings, so the application measures them while it is open.
    pub fn needs_emc(&self) -> bool {
        self.steps
            .iter()
            .any(|s| s.expect.as_ref().is_some_and(Check::uses_emc))
    }

    /// Parses and shape-checks a `lesson.toml`.
    pub fn parse(text: &str) -> Result<Lesson, LessonError> {
        #[derive(Deserialize)]
        struct Head {
            format: u32,
        }
        let head: Head = toml::from_str(text).map_err(|e| LessonError::Syntax(e.to_string()))?;
        if head.format != FORMAT {
            return Err(LessonError::NeedsNewer(head.format));
        }
        let lesson: Lesson = toml::from_str(text).map_err(|e| {
            let message = e.to_string();
            if message.contains("unknown variant") {
                LessonError::UnknownKind(message)
            } else {
                LessonError::Syntax(message)
            }
        })?;
        lesson.validate()?;
        Ok(lesson)
    }

    /// The title in a language, English when there is no twin.
    pub fn title(&self, lang: Lang) -> &str {
        pick(&self.title, self.title_nl.as_deref(), lang)
    }

    pub fn summary(&self, lang: Lang) -> &str {
        pick(&self.summary, self.summary_nl.as_deref(), lang)
    }

    pub fn explain(&self, lang: Lang) -> &str {
        pick(&self.explain, self.explain_nl.as_deref(), lang)
    }

    /// Position of the step with this id.
    pub fn step_index(&self, id: &str) -> Option<usize> {
        self.steps.iter().position(|s| s.id == id)
    }

    fn validate(&self) -> Result<(), LessonError> {
        if !is_id(&self.id) {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                "ids use lowercase letters, digits and hyphens",
            ));
        }
        let at = |step: &str| format!("lesson `{}`, step `{step}`", self.id);
        if self.version == 0 {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                "version starts at 1",
            ));
        }
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                format!("needs 1 to {MAX_STEPS} steps"),
            ));
        }
        // Paths stay inside the lessons folder: `catalog` resolves them
        // against it and refuses a climb out, so only absolute and drive
        // forms need rejecting here.
        let plain_path = |path: &str| {
            !(path.is_empty()
                || path.starts_with('/')
                || path.contains('\\')
                || path.contains(':')
                || path.starts_with('@'))
        };
        let gallery = self.project.strip_prefix("@example:").is_some_and(is_id);
        if self.project != "@example"
            && self.project != "@blank"
            && !gallery
            && !plain_path(&self.project)
        {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                "project is a relative path, @example, @example:<id> or @blank",
            ));
        }
        if let Some(finished) = &self.finished
            && !plain_path(finished)
        {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                "finished is a relative path",
            ));
        }
        if self.kind.is_graded() {
            if self.grade.is_empty() {
                return Err(invalid(
                    format!("lesson `{}`", self.id),
                    "a capstone or self-check lists the gates it grades in `grade`",
                ));
            }
            if let Some(bad) = self.grade.iter().find(|g| !crate::grade::is_gate(g)) {
                return Err(invalid(
                    format!("lesson `{}`", self.id),
                    format!(
                        "`{bad}` is not a gate; the gates are {}",
                        crate::grade::GATES.join(", ")
                    ),
                ));
            }
        } else if !self.grade.is_empty() {
            return Err(invalid(
                format!("lesson `{}`", self.id),
                "`grade` is only for capstones and self-checks",
            ));
        }
        if self.kind == Kind::Selfcheck
            && let Some(step) = self.steps.iter().find(|s| !s.hints.is_empty())
        {
            return Err(invalid(at(&step.id), "a self-check gives no hints"));
        }
        let mut seen = BTreeSet::new();
        for step in &self.steps {
            if !is_id(&step.id) {
                return Err(invalid(
                    at(&step.id),
                    "ids use lowercase letters, digits and hyphens",
                ));
            }
            if !seen.insert(step.id.as_str()) {
                return Err(invalid(at(&step.id), "this id is used twice"));
            }
            if step.text.chars().count() > MAX_TEXT_CHARS {
                return Err(invalid(
                    at(&step.id),
                    format!("text is longer than {MAX_TEXT_CHARS} characters; split the step"),
                ));
            }
            if step.note.len() > MAX_NOTES {
                return Err(invalid(at(&step.id), format!("at most {MAX_NOTES} notes")));
            }
            let markup_fail = |e: MarkupError| invalid(at(&step.id), e.to_string());
            markup::parse_markup(&step.title).map_err(markup_fail)?;
            markup::parse_markup(&step.text).map_err(markup_fail)?;
            if let Some(nl) = &step.text_nl {
                markup::parse_markup(nl).map_err(markup_fail)?;
            }
            if step.how.len() > MAX_HOW {
                return Err(invalid(
                    at(&step.id),
                    format!("at most {MAX_HOW} `how` lines"),
                ));
            }
            if !step.how_nl.is_empty() && step.how_nl.len() != step.how.len() {
                return Err(invalid(
                    at(&step.id),
                    "`how_nl` needs as many lines as `how`, or none",
                ));
            }
            for line in step.how.iter().chain(&step.how_nl) {
                markup::parse_markup(line).map_err(markup_fail)?;
            }
            if let Some(point) = &step.point {
                point.validate().map_err(|why| invalid(at(&step.id), why))?;
            }
            for note in &step.note {
                note.target
                    .validate()
                    .map_err(|why| invalid(at(&step.id), why))?;
                markup::parse_markup(&note.text).map_err(markup_fail)?;
            }
            if let Some(check) = &step.expect {
                check.validate().map_err(|why| invalid(at(&step.id), why))?;
            }
            for op in &step.demo {
                let targets: Vec<&Target> = match op {
                    DemoOp::Move(m) => vec![&m.to],
                    DemoOp::Drag(d) => vec![&d.drag.from, &d.drag.to],
                    _ => Vec::new(),
                };
                for target in targets {
                    target
                        .validate()
                        .map_err(|why| invalid(at(&step.id), why))?;
                }
            }
            if step.expect.is_none() && !step.solve.is_empty() {
                return Err(invalid(at(&step.id), "a reading step has nothing to solve"));
            }
        }
        Ok(())
    }
}

impl Step {
    pub fn title(&self, lang: Lang) -> &str {
        pick(&self.title, self.title_nl.as_deref(), lang)
    }

    pub fn text(&self, lang: Lang) -> &str {
        pick(&self.text, self.text_nl.as_deref(), lang)
    }

    /// The instruction lines in the language, English when there is no
    /// Dutch twin.
    pub fn how(&self, lang: Lang) -> &[String] {
        match lang {
            Lang::Nl if !self.how_nl.is_empty() => &self.how_nl,
            _ => &self.how,
        }
    }

    /// The hints in the language, English when there is no Dutch twin.
    pub fn hints(&self, lang: Lang) -> &[String] {
        match lang {
            Lang::Nl if !self.hints_nl.is_empty() => &self.hints_nl,
            _ => &self.hints,
        }
    }

    /// Whether the test driver may press Next on its own once the check holds (the product never
    /// moves a card by itself). A step the person does by an
    /// event (a command ran, a control was clicked) and that gives three or more instructions
    /// waits for Next: the event usually comes first and the card would move on over the rest
    /// (walk 2: R1-3, R3-3, R6-3). A prediction is a step to read: its explanation shows after
    /// the answer, so the card waits for Next there (B5-12, RW-91).
    pub fn auto_advances(&self) -> bool {
        let several_instructions = self.how.len() >= 3;
        self.expect
            .as_ref()
            .is_some_and(|check| !(several_instructions && check.reads_events()))
            && !self.pause
            && self.predict.is_none()
    }
}

impl Note {
    pub fn text(&self, lang: Lang) -> &str {
        pick(&self.text, self.text_nl.as_deref(), lang)
    }
}

impl Target {
    /// Exactly one of `ui`, `at` and `area`, each well formed.
    fn validate(&self) -> Result<(), String> {
        let given = [self.ui.is_some(), self.at.is_some(), self.area.is_some()]
            .iter()
            .filter(|g| **g)
            .count();
        if given != 1 {
            return Err("a target has exactly one of ui, at and area".to_owned());
        }
        if let Some(ui) = &self.ui {
            let ids = ui.ids();
            if ids.is_empty() || ids.iter().any(|id| id.is_empty()) {
                return Err("a ui target needs anchor ids".to_owned());
            }
        }
        if let Some(at) = &self.at {
            let device = at.device.is_some();
            let spot = at.page.is_some() && at.x.is_some() && at.y.is_some();
            let wire = at.wire.is_some();
            let feed = at.feed.is_some();
            // A pin on its own is written whole, `-K1:A1`.
            let pin = at.pin.as_ref().is_some_and(|p| !device && p.contains(':'));
            if [device, spot, wire, feed, pin]
                .iter()
                .filter(|g| **g)
                .count()
                != 1
            {
                return Err(
                    "`at` is a device (with an optional pin), a pin (`-K1:A1`), a feed (by potential name), a page spot (page, x, y) or a wire"
                        .to_owned(),
                );
            }
            if at.pin.is_some() && !device && !pin {
                return Err("`pin` goes with `device`, or is a whole `-K1:A1`".to_owned());
            }
        }
        Ok(())
    }
}

fn pick<'a>(en: &'a str, nl: Option<&'a str>, lang: Lang) -> &'a str {
    match lang {
        Lang::Nl => nl.unwrap_or(en),
        Lang::En => en,
    }
}

/// Lowercase letters, digits and hyphens, starting with a letter.
pub fn is_id(id: &str) -> bool {
    id.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.ends_with('-')
        && !id.contains("--")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabinet_solve_ops_parse() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             expect = {{ signal = \"cabinet_dropped\" }}\n\
             solve = [ {{ cabinet_place = {{ device = \"-F1\", x = 20, y = 20 }} }}, \
             {{ cabinet_rotate = \"-F1\" }}, {{ cabinet_remove = \"-F1\" }}, \
             {{ cabinet = \"place_all\" }}, {{ cabinet = \"accept\" }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let solve = &lesson.steps.last().unwrap().solve;
        assert!(matches!(&solve[0], SolveOp::CabinetPlace(p) if p.cabinet_place.x == 20.0));
        assert!(matches!(&solve[1], SolveOp::CabinetRotate(_)));
        assert!(matches!(&solve[2], SolveOp::CabinetRemove(_)));
        assert!(matches!(&solve[3], SolveOp::Cabinet(c) if c.cabinet == CabinetStep::PlaceAll));
        assert!(matches!(&solve[4], SolveOp::Cabinet(c) if c.cabinet == CabinetStep::Accept));
        let bad = text.replace("place_all", "everything");
        assert!(Lesson::parse(&bad).is_err());
    }

    #[test]
    fn set_property_and_set_wire_parse_numbers_and_text() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             expect = {{ wire_field = {{ at = \"-F1:2\", name = \"length\", equals = 30 }} }}\n\
             solve = [ {{ set_property = {{ device = \"-F1\", name = \"rated_current_a\", value = 16 }} }}, \
             {{ set_wire = {{ at = \"-F1:2\", length = 30, section = \"2.5\", load = 13.5 }} }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let step = lesson.steps.last().unwrap();
        assert!(matches!(&step.solve[0], SolveOp::SetProperty(p) if p.set_property.value == "16"));
        let SolveOp::SetWire(w) = &step.solve[1] else {
            panic!("not a set_wire")
        };
        assert_eq!(
            w.set_wire.fields(),
            [("length", "30"), ("section", "2.5"), ("load", "13.5")]
        );
        let bad = text.replace("length = 30", "lenght = 30");
        assert!(Lesson::parse(&bad).is_err(), "an unknown key is refused");
    }

    #[test]
    fn project_field_check_and_op_parse_and_refuse_an_unknown_field() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             expect = {{ project_field = {{ name = \"plant.earthing\", equals = \"TN-S\" }} }}\n\
             solve = [ {{ set_project_field = {{ name = \"plant.earthing\", value = \"TN-S\" }} }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let step = lesson.steps.last().unwrap();
        assert!(matches!(
            &step.solve[0],
            SolveOp::SetProjectField(f) if f.set_project_field.value == "TN-S"
        ));
        let bad = text.replace("plant.earthing", "plant.colour");
        let err = Lesson::parse(&bad).unwrap_err().to_string();
        assert!(err.contains("plant.colour"), "{err}");
    }

    #[test]
    fn fault_ops_and_plants_parse_and_name_what_is_wrong_with_a_bad_one() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             plant = [ {{ defect = \"conductor_open\", at = \"-K1:A1\" }} ]\n\
             expect = {{ not = {{ fault = \"*\" }} }}\n\
             solve = [ {{ fault = {{ defect = \"contact_welded\", device = \"-K1\", pin = \"1\" }} }}, \
             {{ repair = \"-K1\" }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let step = lesson.steps.last().unwrap();
        assert_eq!(step.plant.len(), 1);
        assert!(step.plant[0].problem().is_none());
        assert_eq!(step.plant[0].names(), ["-K1:A1", "-K1"]);
        assert!(
            matches!(&step.solve[0], SolveOp::Fault(f) if f.fault.names().contains(&"-K1:1".to_owned()))
        );
        assert!(matches!(&step.solve[1], SolveOp::Repair(r) if r.repair == "-K1"));
        let fault = |t: &str| Lesson::parse(&text.replace("conductor_open", t)).unwrap();
        assert!(
            fault("gremlins").steps.last().unwrap().plant[0]
                .problem()
                .is_some_and(|p| p.contains("no fault kind"))
        );
        assert!(
            fault("contact_welded").steps.last().unwrap().plant[0]
                .problem()
                .is_some_and(|p| p.contains("needs `device`"))
        );
        assert!(Lesson::parse(&text.replace("at = ", "where = ")).is_err());
    }

    #[test]
    fn a_safety_test_fault_names_the_function_and_the_test() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             plant = [ {{ defect = \"safety_test\", function = \"Stop\", test = \"fault:weld:-K1\" }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        assert!(lesson.steps.last().unwrap().plant[0].problem().is_none());
        let bad = text.replace(", test = \"fault:weld:-K1\"", "");
        assert!(
            Lesson::parse(&bad).unwrap().steps.last().unwrap().plant[0]
                .problem()
                .is_some_and(|p| p.contains("needs `test`"))
        );
    }

    #[test]
    fn plc_channel_faults_are_planted_by_the_pin_of_the_channel() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             plant = [ {{ defect = \"plc_input_dead\", at = \"-A1:I0.1\" }}, \
             {{ defect = \"plc_output_stuck_on\", at = \"-A1:Q0.0\" }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let plant = &lesson.steps.last().unwrap().plant;
        assert!(plant.iter().all(|f| f.problem().is_none()));
        assert_eq!(plant[0].names(), ["-A1:I0.1", "-A1"]);
        let bad = text.replace("at = \"-A1:I0.1\"", "device = \"-A1\"");
        assert!(
            Lesson::parse(&bad).unwrap().steps.last().unwrap().plant[0]
                .problem()
                .is_some_and(|p| p.contains("needs `at`"))
        );
    }

    #[test]
    fn click_and_typing_solve_ops_parse() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             expect = {{ signal = \"problem_waived\" }}\n\
             solve = [ {{ ui_click = \"issues.waive\" }}, \
             {{ list_row = {{ list = \"issues.list\", row = \"-S1\", right = true, choose = \"Waive\" }} }}, \
             {{ type_text = \"Quote still open\" }} ]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let solve = &lesson.steps.last().unwrap().solve;
        assert!(matches!(&solve[0], SolveOp::UiClick(u) if u.ui_click == "issues.waive"));
        assert!(
            matches!(&solve[1], SolveOp::ListRow(l) if l.list_row.right && l.list_row.choose.is_some())
        );
        assert!(matches!(&solve[2], SolveOp::TypeText(t) if t.type_text.starts_with("Quote")));
        let bad = text.replace("right = true", "left = true");
        assert!(Lesson::parse(&bad).is_err());
    }

    #[test]
    fn how_lines_come_in_both_languages_with_markup() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\n\
             how = [\"Press {{key:tool.place}}\", \"Type a name\"]\n\
             how_nl = [\"Druk op {{key:tool.place}}\", \"Typ een naam\"]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let step = lesson.steps.last().unwrap();
        assert_eq!(step.how(Lang::En).len(), 2);
        assert_eq!(step.how(Lang::Nl)[1], "Typ een naam");
        // Without a Dutch twin the English lines show.
        let text = text.replace("how_nl", "x_nl");
        assert!(Lesson::parse(&text).is_err(), "unknown field is refused");
    }

    #[test]
    fn how_nl_must_match_how() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\nhow = [\"a\", \"b\"]\nhow_nl = [\"a\"]\n"
        );
        let err = Lesson::parse(&text).unwrap_err().to_string();
        assert!(err.contains("how_nl"), "{err}");
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\nhow = [\"{{key:\"]\n"
        );
        assert!(Lesson::parse(&text).is_err(), "bad markup in how");
    }

    #[test]
    fn newer_solve_ops_parse() {
        let text = format!(
            "{GOOD}\n[[step]]\nid = \"x\"\ntitle = \"X\"\ntext = \"x\"\nexpect = {{ tool = \"select\" }}\nsolve = [\n\
             {{ place = {{ symbol = \"s\", page = \"1\", x = 1, y = 2, turns = 2 }} }},\n\
             {{ select = \"-X1:7\", add = true }},\n\
             {{ cable = {{ name = \"-W1\", wires = [[\"-X1:4\", \"-B1:+\"]] }} }},\n\
             {{ issue_revision = {{ description = \"First issue\" }} }},\n\
             {{ assign_part = {{ device = \"-P1\", manufacturer = \"M\", order_number = \"1\" }} }},\n]\n"
        );
        let lesson = Lesson::parse(&text).unwrap();
        let ops = &lesson.steps.last().unwrap().solve;
        assert_eq!(ops.len(), 5);
        assert!(matches!(&ops[0], SolveOp::Place(p) if p.place.turns == 2));
        assert!(matches!(&ops[1], SolveOp::Select(s) if s.add));
    }

    const GOOD: &str = r#"
format = 1
id = "wiring-modes"
version = 1
title = "Corners and Lines"
title_nl = "Hoeken en lijnen"
summary = "Draw the same wire two ways."
track = "drawing"
order = 20
level = "beginner"
minutes = 6
topics = ["wiring"]
needs = ["fast-keys"]
project = "project.json"
page = "Main circuit"

[[step]]
id = "pick-tool"
title = "Pick the wire tool"
text = "Press {key:tool.connect}, or click **Connect**."
point = { ui = "dock.connect" }
expect = { tool = "wire" }

[[step]]
id = "first-wire"
title = "Wire it"
text = "Click the {tip:pin} **-F1:2**, then **-K1:1**."
point = { at = { device = "-F1", pin = "2" } }
note = [ { at = { device = "-K1", pin = "1" }, text = "Finish here" } ]
expect = { wire = { from = "-F1:2", to = "-K1:1" } }
solve = [ { wire = ["-F1:2", "-K1:1"] }, { command = "edit.escape" } ]

[[step]]
id = "done"
title = "Done"
text = "That is all of it."
"#;

    #[test]
    fn an_event_step_with_several_instructions_waits_for_next() {
        let text = r#"
format = 1
id = "w"
version = 1
title = "W"
summary = "S"
track = "x"
[[step]]
id = "event"
title = "T"
text = "T"
how = ["a", "b", "c"]
expect = { command = "view.shortcuts" }
[[step]]
id = "event-short"
title = "T"
text = "T"
how = ["a"]
expect = { command = "view.shortcuts" }
[[step]]
id = "state"
title = "T"
text = "T"
how = ["a", "b", "c"]
expect = { tool = "wire" }
"#;
        let lesson = Lesson::parse(text).unwrap();
        assert!(
            !lesson.steps[0].auto_advances(),
            "event and three instructions"
        );
        assert!(lesson.steps[1].auto_advances());
        assert!(
            lesson.steps[2].auto_advances(),
            "a state check is the last thing done"
        );
    }

    #[test]
    fn a_good_lesson_parses() {
        let lesson = Lesson::parse(GOOD).unwrap();
        assert_eq!(lesson.steps.len(), 3);
        assert_eq!(lesson.title(Lang::En), "Corners and Lines");
        assert_eq!(lesson.title(Lang::Nl), "Hoeken en lijnen");
        assert_eq!(lesson.summary(Lang::Nl), "Draw the same wire two ways.");
        assert!(lesson.steps[0].auto_advances());
        assert!(!lesson.steps[2].auto_advances());
        assert_eq!(lesson.steps[1].solve.len(), 2);
        assert_eq!(lesson.step_index("done"), Some(2));
    }

    #[test]
    fn unknown_keys_are_errors() {
        let bad = GOOD.replace("minutes = 6", "minutes = 6\nminuts = 3");
        assert!(matches!(Lesson::parse(&bad), Err(LessonError::Syntax(_))));
        let bad = GOOD.replace(
            "expect = { tool = \"wire\" }",
            "expect = { tooll = \"wire\" }",
        );
        assert!(matches!(
            Lesson::parse(&bad),
            Err(LessonError::UnknownKind(_))
        ));
    }

    #[test]
    fn solve_operations_parse() {
        let text = GOOD.replace(
            "solve = [ { wire = [\"-F1:2\", \"-K1:1\"] }, { command = \"edit.escape\" } ]",
            "solve = [ { wire = [\"-F1:2\", \"-K1:1\"], via = [[40, 8], [40, 16]], mode = \"lines\" }, { tee = { from = \"-K1:13\", onto = \"-S2:13\", at = [80, 96] } }, { feed_row = { names = [\"L1\", \"L2\"], page = \"1\", x = 80, y = 20 } }, { place = { symbol = \"iec/contacts/no\", parent = \"-K1\", page = \"1\", x = 1, y = 2 } }, { select = \"-K1\" }, { page = \"1\" } ]",
        );
        let lesson = Lesson::parse(&text).unwrap();
        let ops = &lesson.steps[1].solve;
        assert!(
            matches!(&ops[0], SolveOp::Wire(w) if w.via.len() == 2 && w.mode.as_deref() == Some("lines"))
        );
        assert!(matches!(&ops[1], SolveOp::Tee(_)));
        assert!(matches!(&ops[2], SolveOp::FeedRow(f) if f.feed_row.names.len() == 2));
        assert!(matches!(&ops[3], SolveOp::Place(p) if p.place.parent.as_deref() == Some("-K1")));
        assert!(matches!(&ops[4], SolveOp::Select(_)));
        assert!(matches!(&ops[5], SolveOp::Page(_)));
    }

    #[test]
    fn an_unknown_check_kind_is_listed_as_needing_a_newer_build() {
        let bad = GOOD.replace(
            "expect = { tool = \"wire\" }",
            "expect = { hologram = \"on\" }",
        );
        assert!(matches!(
            Lesson::parse(&bad),
            Err(LessonError::UnknownKind(_))
        ));
    }

    #[test]
    fn a_newer_format_is_reported_before_its_keys() {
        let newer = "format = 2\nsomething_new = true\n";
        assert_eq!(Lesson::parse(newer), Err(LessonError::NeedsNewer(2)));
    }

    #[test]
    fn shape_rules() {
        let cases = [
            (GOOD.replace("id = \"wiring-modes\"", "id = \"Wiring Modes\""), "ids use"),
            (GOOD.replace("id = \"done\"", "id = \"pick-tool\""), "used twice"),
            (GOOD.replace("version = 1", "version = 0"), "version"),
            (
                GOOD.replace("Press {key:tool.connect}", "Press {key:tool.connect"),
                "not closed",
            ),
            (
                GOOD.replace("point = { ui = \"dock.connect\" }", "point = { ui = \"a\", area = { page = \"1\", x = 0.0, y = 0.0, w = 1.0, h = 1.0 } }"),
                "exactly one",
            ),
            (
                GOOD.replace("point = { at = { device = \"-F1\", pin = \"2\" } }", "point = { at = { pin = \"2\" } }"),
                "device",
            ),
            (
                GOOD.replace("project = \"project.json\"", "project = \"/etc/passwd\""),
                "project",
            ),
        ];
        for (text, needle) in cases {
            match Lesson::parse(&text) {
                Err(LessonError::Invalid { why, .. }) => {
                    assert!(why.contains(needle), "{why} should mention {needle}");
                }
                other => panic!("expected `{needle}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_reading_step_has_nothing_to_solve() {
        let bad = GOOD.replace(
            "text = \"That is all of it.\"",
            "text = \"That is all of it.\"\nsolve = [ { page = \"1\" } ]",
        );
        assert!(matches!(
            Lesson::parse(&bad),
            Err(LessonError::Invalid { .. })
        ));
    }

    #[test]
    fn ui_targets_take_one_id_or_a_path() {
        let one = "ui = \"dock.connect\"";
        let path = "ui = [\"mark.menu\", \"mark.menu.save\"]";
        for target in [one, path] {
            let text = GOOD.replace("ui = \"dock.connect\"", target);
            Lesson::parse(&text).unwrap();
        }
    }

    #[test]
    fn id_rules() {
        for ok in ["a", "fast-keys", "k1-2"] {
            assert!(is_id(ok), "{ok}");
        }
        for bad in ["", "1a", "A", "a--b", "a-", "a b", "a_b"] {
            assert!(!is_id(bad), "{bad}");
        }
    }
}

#[cfg(test)]
mod wrong_note_tests {
    use super::{Lang, Predict};

    #[test]
    fn only_a_wrong_option_with_a_note_says_what_is_wrong() {
        let p: Predict = toml::from_str(
            "options = [\"a\", \"b\", \"c\"]\nanswer = 1\nwhy = \"w\"\nwrong = [\"not a\", \"x\", \"\"]\n",
        )
        .unwrap();
        assert_eq!(p.wrong_note(0, Lang::En), Some("not a"));
        assert_eq!(p.wrong_note(1, Lang::En), None);
        assert_eq!(p.wrong_note(2, Lang::Nl), None);
    }
}
