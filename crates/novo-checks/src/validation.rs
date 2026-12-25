//! Validation plans and records for safety functions, with simulated pre-tests (build thread
//! "Safety validation", research gap G8, `docs/design/safety-validation.md`).
//!
//! A [`plan`] lists the tests a person runs on the built machine to validate one
//! [`SafetyFunction`]: the nominal trigger, reset without restart, the response time, and each
//! single fault of the sensor, logic and actuator devices bound in the function (a contact
//! welded closed, a coil stuck on, a broken conductor, a short to the control supply). The
//! person records the outcome of each test ([`Record`]: result, by, date, measured value,
//! note); the records are stored in the project under [`VALIDATION_KEY`] and turn
//! [`Status::Outdated`] when the function is edited afterwards.
//!
//! [`pre_test`] plays the same tests on the drawn circuit with the fault-injection engine
//! (`novo_sim::walkthrough`) and says whether the plant still reaches the safe state (every
//! motor stopped) after the trigger.
//!
//! **A pre-test is not a validation.** It rehearses the drawn wiring and logic: no real device
//! times, no failure rates, no diagnostic coverage, no wiring errors made on site. The real
//! test on the machine is what validates; the pre-test only shows beforehand what to expect and
//! catches a design that cannot pass.

use std::collections::BTreeSet;

use novo_core::{DeviceTag, Project, Value};
use novo_sim::inject::{Defect, full_name, pins_of, potential_names};
use novo_sim::machine::{ConditionName, HookIs, Machinery};
use novo_sim::pins::{PoleRef, pole_of_pin};
use novo_sim::walkthrough::{
    Action, Check, MotorIs, Verdict, Walkthrough, run, run_with_machinery,
};
use novo_sim::winch_build::{hoist_ids, hoist_loop, pair_loop, winch_ids, winch_loop};
use novo_sim::winch_check::{FindingName, WinchIs};
use novo_sim::{is_coil, is_lamp, is_motor, rest_state};
use serde::{Deserialize, Serialize};

use crate::safety::{Role, SafetyFunction};

/// Project information key holding the JSON list of [`Validation`]s.
pub const VALIDATION_KEY: &str = "safety.validation";

/// What the simulation always says about itself.
pub const PRE_TEST_NOTE: &str = "Simulated pre-test of the drawing: not a validation. Real device times, wiring on site and failure rates are not in it. Validate on the machine.";

/// The kind of one test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    /// The trigger is operated on a healthy machine.
    Nominal,
    /// Releasing the trigger does not restart the machine; a reset and a start do.
    Reset,
    /// Time from trigger to the safe state, measured on the machine.
    Response,
    /// One single fault, then the trigger.
    Fault,
    /// A closed-loop winch in the drawing: the hook stands, the drive is off, the brake holds.
    Drive,
}

impl TestKind {
    pub fn label(self) -> &'static str {
        match self {
            TestKind::Nominal => "Trigger",
            TestKind::Reset => "Reset",
            TestKind::Response => "Response time",
            TestKind::Fault => "Fault",
            TestKind::Drive => "Drive and brake",
        }
    }
}

/// One test of the plan, derived from the function and the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct TestCase {
    /// Stable id, kept in the records (`trigger`, `reset`, `response`, `fault:...`).
    pub id: String,
    pub kind: TestKind,
    pub title: String,
    /// What the person does on the machine, one step each.
    pub steps: Vec<String>,
    /// What must happen.
    pub expected: String,
    /// The fault to inject in the pre-test (`None` for tests that are not faults).
    pub defect: Option<Defect>,
    /// The function must still reach its safe state with this fault (the category tolerates a
    /// single fault). When false the fault may lose the function and must be found by the
    /// proof test or inspection; the pre-test then only informs.
    pub must_hold: bool,
}

/// How a test went on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    #[default]
    Pending,
    Pass,
    Fail,
    /// Not done, with the reason in the note (the fault cannot be made safely).
    NotApplicable,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Outcome::Pending => "Open",
            Outcome::Pass => "Passed",
            Outcome::Fail => "Failed",
            Outcome::NotApplicable => "Not applicable",
        }
    }
}

/// The person's record of one test.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    #[serde(default)]
    pub outcome: Outcome,
    #[serde(default)]
    pub by: String,
    /// Date as typed (`2026-12-09`).
    #[serde(default)]
    pub date: String,
    /// What was measured (response time in ms, ...).
    #[serde(default)]
    pub measured: String,
    #[serde(default)]
    pub note: String,
    /// [`fingerprint`] of the function when the outcome was recorded.
    #[serde(default)]
    pub basis: String,
}

impl Record {
    /// What a recorded result still lacks to be trusted later: who tested it, why a test was
    /// failed, why one does not apply. A pending record lacks nothing.
    pub fn gaps(&self) -> Vec<&'static str> {
        let blank = |t: &str| t.trim().is_empty();
        let mut gaps = Vec::new();
        if self.outcome == Outcome::Pending {
            return gaps;
        }
        if blank(&self.by) {
            gaps.push("Add who ran the test in By.");
        }
        match self.outcome {
            Outcome::Fail if blank(&self.measured) && blank(&self.note) => {
                gaps.push("Add what was measured or what went wrong, so the failure can be fixed and tested again.");
            }
            Outcome::NotApplicable if blank(&self.note) => {
                gaps.push("Add the reason in Note: a test marked not applicable without one cannot be reviewed.");
            }
            _ => {}
        }
        gaps
    }
}

/// The records of one safety function, stored in the project.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Validation {
    /// Name of the safety function.
    pub function: String,
    /// Devices pressed in order to start the machine in the pre-test; `None` finds them.
    #[serde(default)]
    pub start: Option<Vec<String>>,
    #[serde(default)]
    pub records: Vec<Record>,
}

/// Where a recorded test stands now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Open,
    Passed,
    Failed,
    NotApplicable,
    /// The function changed after the result was recorded: do the test again.
    Outdated,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Open => "Open",
            Status::Passed => "Passed",
            Status::Failed => "Failed",
            Status::NotApplicable => "Not applicable",
            Status::Outdated => "Outdated, test again",
        }
    }
}

/// Reads the stored validations; an empty or unreadable value gives none.
pub fn validations(project: &Project) -> Vec<Validation> {
    match project.info().properties.get(VALIDATION_KEY) {
        Some(Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The stored form of `list`; `None` (remove the property) when empty.
pub fn encode(list: &[Validation]) -> Option<Value> {
    (!list.is_empty()).then(|| Value::Text(serde_json::to_string(list).unwrap_or_default()))
}

/// The validation of the function with this name, or an empty one.
pub fn validation_of(project: &Project, function: &str) -> Validation {
    validations(project)
        .into_iter()
        .find(|v| v.function == function)
        .unwrap_or_else(|| Validation {
            function: function.to_owned(),
            ..Validation::default()
        })
}

/// A short stable fingerprint of everything a result depends on: the function as stored and the
/// tags of the devices it binds.
pub fn fingerprint(function: &SafetyFunction) -> String {
    let text = serde_json::to_string(function).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The status of a test given its record, if any.
pub fn status(record: Option<&Record>, function: &SafetyFunction) -> Status {
    let Some(r) = record else {
        return Status::Open;
    };
    if r.outcome == Outcome::Pending {
        return Status::Open;
    }
    if r.basis != fingerprint(function) {
        return Status::Outdated;
    }
    match r.outcome {
        Outcome::Pass => Status::Passed,
        Outcome::Fail => Status::Failed,
        Outcome::NotApplicable => Status::NotApplicable,
        Outcome::Pending => Status::Open,
    }
}

/// How far the validation of a function is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub not_applicable: usize,
    pub outdated: usize,
    pub open: usize,
}

impl Progress {
    /// Every test is passed or explained as not applicable.
    pub fn complete(&self) -> bool {
        self.total > 0 && self.passed + self.not_applicable == self.total
    }
}

/// Counts the statuses of `tests` against `validation`.
pub fn progress(
    tests: &[TestCase],
    validation: &Validation,
    function: &SafetyFunction,
) -> Progress {
    let mut p = Progress {
        total: tests.len(),
        ..Progress::default()
    };
    for t in tests {
        let record = validation.records.iter().find(|r| r.id == t.id);
        match status(record, function) {
            Status::Open => p.open += 1,
            Status::Passed => p.passed += 1,
            Status::Failed => p.failed += 1,
            Status::NotApplicable => p.not_applicable += 1,
            Status::Outdated => p.outdated += 1,
        }
    }
    p
}

fn bound(function: &SafetyFunction, role: Role) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in function.blocks.iter().filter(|b| b.role == role) {
        for p in b.channel1.iter().chain(&b.channel2) {
            if let Some(d) = p.device.as_deref().map(str::trim).filter(|d| !d.is_empty())
                && !out.iter().any(|o| o == d)
            {
                out.push(d.to_owned());
            }
        }
    }
    out
}

/// Whether a block of this role tolerates a single fault by its category (3 or 4 with a second
/// channel).
fn tolerates(function: &SafetyFunction, role: Role) -> bool {
    function
        .blocks
        .iter()
        .filter(|b| b.role == role)
        .all(|b| matches!(b.category.as_str(), "3" | "4") && !b.channel2.is_empty())
        && function.blocks.iter().any(|b| b.role == role)
}

/// One pin per switched pole of the device, as `pin` designations.
fn pole_pins(project: &Project, device: &str) -> Vec<String> {
    let mut seen: BTreeSet<PoleRef> = BTreeSet::new();
    let mut out = Vec::new();
    let full = full_name(project, device);
    for pin in pins_of(project, device) {
        if let Ok(pole) = pole_of_pin(project, &format!("{full}:{pin}"))
            && seen.insert(pole)
        {
            out.push(pin);
        }
    }
    out
}

/// The tests that validate `function` on the built machine, from its blocks and the drawing.
pub fn plan(project: &Project, function: &SafetyFunction) -> Vec<TestCase> {
    let sensors = bound(function, Role::Sensor);
    let logic = bound(function, Role::Logic);
    let actuators = bound(function, Role::Actuator);
    let trigger_text = if sensors.is_empty() {
        "the trigger of the function".to_owned()
    } else {
        sensors.join(", ")
    };
    let safe = match function.stop_category {
        Some(0) => "power is removed at once (stop category 0)",
        Some(1) => {
            "the machine is brought to a controlled stop, then power is removed (stop category 1)"
        }
        Some(2) => "the machine stops with power kept on the drives (stop category 2)",
        _ => "the machine reaches its safe state",
    };
    let mut tests = vec![TestCase {
        id: "trigger".into(),
        kind: TestKind::Nominal,
        title: format!("Operate {trigger_text} while the machine runs"),
        steps: vec![
            "Start the machine in the mode the function applies to.".into(),
            format!("Operate {trigger_text}."),
            "Watch every drive and actuator the function acts on.".into(),
        ],
        expected: match (
            function.stop_category,
            function.stop_delay_s.filter(|d| *d > 0.0),
        ) {
            (Some(1), Some(d)) => format!(
                "{}. Power is removed after the stop delay of {d} s at the latest, and not before the drive has stopped.",
                capitalise(safe)
            ),
            _ => format!("{}.", capitalise(safe)),
        },
        defect: None,
        must_hold: true,
    }];
    if function.kind != "other" || function.stop_category.is_some() {
        let manual = function.reset == "manual";
        tests.push(TestCase {
            id: "reset".into(),
            kind: TestKind::Reset,
            title: "Release the trigger, reset, then start".into(),
            steps: vec![
                format!("After the stop, release {trigger_text}."),
                "Do not press reset: try to start the machine.".into(),
                "Press reset, then start the machine with its start command.".into(),
            ],
            expected: if function.restart_on_reset {
                "The machine may restart on reset, as the function states.".into()
            } else if manual {
                "Releasing the trigger does not start anything. Reset alone does not start anything. The machine runs only after a deliberate start.".into()
            } else {
                "The machine does not restart by itself; a start command is needed.".into()
            },
            defect: None,
            must_hold: true,
        });
    }
    if !winch_ids(project).is_empty() || !hoist_ids(project).is_empty() {
        tests.push(TestCase {
            id: "drive".into(),
            kind: TestKind::Drive,
            title: format!("Operate {trigger_text} while the hoist lifts: torque off and brake"),
            steps: vec![
                "Lift a test load a short way, with the machine in the mode the function applies to.".into(),
                format!("Operate {trigger_text}."),
                "Watch the drive (safe torque off or the stop ramp) and the hook for a minute.".into(),
            ],
            expected: format!(
                "{}. The hook stands still: the drive is off or stopped, the brake closed and holds the load without slipping.",
                capitalise(safe)
            ),
            defect: None,
            must_hold: true,
        });
    }
    tests.push(TestCase {
        id: "response".into(),
        kind: TestKind::Response,
        title: "Measure the response time".into(),
        steps: vec![
            "Connect a timer or oscilloscope from the trigger to the power at the actuator output.".into(),
            "Operate the trigger on a running machine, several times.".into(),
            "Write the longest time in the measured field.".into(),
        ],
        expected: "The longest time is within the response time the safety requirements allow (and the stopping distance calculation used).".into(),
        defect: None,
        must_hold: true,
    });
    let target = |name: &str| name.to_owned();
    for s in &sensors {
        let hold = tolerates(function, Role::Sensor);
        for pin in pole_pins(project, s) {
            tests.push(TestCase {
                id: format!("fault:weld:{s}:{pin}"),
                kind: TestKind::Fault,
                title: format!("Contact {pin} of {s} stuck closed"),
                steps: vec![
                    format!("Make the contact at {s}:{pin} fail closed (a bridge across it, with the machine safe to do so)."),
                    format!("Operate {trigger_text}."),
                ],
                expected: hold_text(hold, safe),
                defect: Some(Defect::ContactWelded {
                    device: target(s),
                    pin: Some(pin.clone()),
                    mirror: false,
                }),
                must_hold: hold,
            });
        }
        if let Some(pin) = pins_of(project, s).into_iter().next() {
            tests.push(TestCase {
                id: format!("fault:open:{s}"),
                kind: TestKind::Fault,
                title: format!("Conductor open at {s}"),
                steps: vec![format!(
                    "Lift one conductor at {s}:{pin} with the machine running."
                )],
                expected: format!("The function trips: {safe} (de-energise to trip)."),
                defect: Some(Defect::ConductorOpen {
                    at: format!("{s}:{pin}"),
                }),
                must_hold: true,
            });
        }
        let control = potential_names(project)
            .into_iter()
            .find(|p| p.starts_with('+') || p.contains("24"));
        if let (Some(pin), Some(p)) = (pins_of(project, s).into_iter().next(), control) {
            tests.push(TestCase {
                id: format!("fault:short:{s}"),
                kind: TestKind::Fault,
                title: format!("{s} line shorted to {p}"),
                steps: vec![
                    format!(
                        "Short the line at {s}:{pin} to {p} (a test lead, machine safe to do so)."
                    ),
                    format!("Operate {trigger_text}."),
                ],
                expected: hold_text(tolerates(function, Role::Sensor), safe),
                defect: Some(Defect::ShortTo {
                    at: format!("{s}:{pin}"),
                    potential: p,
                }),
                must_hold: tolerates(function, Role::Sensor),
            });
        }
    }
    for (devices, role, what) in [
        (&logic, Role::Logic, "Logic"),
        (&actuators, Role::Actuator, "Actuator"),
    ] {
        let hold = tolerates(function, role);
        for d in devices {
            tests.push(TestCase {
                id: format!("fault:weld:{d}"),
                kind: TestKind::Fault,
                title: format!("{what} {d}: output contacts welded closed"),
                steps: vec![
                    format!("Make the output contacts of {d} fail closed (a bridge or a blocked armature, machine safe to do so)."),
                    format!("Operate {trigger_text}."),
                    "Note whether the feedback or monitoring circuit refuses the next start.".into(),
                ],
                expected: hold_text(hold, safe),
                defect: Some(Defect::ContactWelded {
                    device: target(d),
                    pin: None,
                    mirror: true,
                }),
                must_hold: hold,
            });
            tests.push(TestCase {
                id: format!("fault:coilon:{d}"),
                kind: TestKind::Fault,
                title: format!("{what} {d}: coil stays on"),
                steps: vec![
                    format!("Hold {d} energised by force (a test lead on the coil supply)."),
                    format!("Operate {trigger_text}."),
                ],
                expected: hold_text(hold, safe),
                defect: Some(Defect::CoilStuckOn { device: target(d) }),
                must_hold: hold,
            });
        }
    }
    if let Some(p) = potential_names(project)
        .into_iter()
        .find(|p| p.starts_with('+') || p.contains("24"))
    {
        tests.push(TestCase {
            id: format!("fault:loss:{p}"),
            kind: TestKind::Fault,
            title: format!("Control supply {p} lost"),
            steps: vec![format!(
                "Switch off or remove the control supply {p} while the machine runs."
            )],
            expected: format!("The function trips: {safe} (de-energise to trip)."),
            defect: Some(Defect::PhaseLost { potential: p }),
            must_hold: true,
        });
    }
    tests
}

fn capitalise(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn hold_text(hold: bool, safe: &str) -> String {
    if hold {
        format!(
            "The fault does not stop the function: {safe}. A monitored fault is also reported or blocks the next start."
        )
    } else {
        "With this category one fault may lose the function. Record what happens and that the fault is found by the proof test or inspection before the next demand.".into()
    }
}

/// What the simulated pre-test of one test found.
#[derive(Debug, Clone, PartialEq)]
pub enum PreTest {
    /// The safe state is reached.
    Holds(String),
    /// The safe state is lost and the category does not tolerate the fault: expected, informs.
    LostAllowed(String),
    /// The safe state is lost although the category should tolerate the fault: a design problem.
    Lost(String),
    /// A test for the machine only (response time) or one the drawing cannot show.
    NotSimulated(String),
}

impl PreTest {
    pub fn text(&self) -> &str {
        match self {
            PreTest::Holds(t)
            | PreTest::LostAllowed(t)
            | PreTest::Lost(t)
            | PreTest::NotSimulated(t) => t,
        }
    }

    /// The design would fail the real test.
    pub fn is_problem(&self) -> bool {
        matches!(self, PreTest::Lost(_))
    }
}

/// One line over a whole pre-test run, counted from the same results as the rows. A function
/// that is lost is never summed up as fine, also where the category allows the loss.
pub fn pre_test_summary(results: &[PreTest]) -> String {
    let count = |f: fn(&PreTest) -> bool| results.iter().filter(|r| f(r)).count();
    let failing = count(|r| matches!(r, PreTest::Lost(_)));
    let allowed = count(|r| matches!(r, PreTest::LostAllowed(_)));
    let mut parts = Vec::new();
    if failing > 0 {
        parts.push(format!("{failing} would fail"));
    }
    if allowed > 0 {
        parts.push(format!(
            "{allowed} lose{} the function (the category allows it)",
            if allowed == 1 { "s" } else { "" }
        ));
    }
    if parts.is_empty() {
        parts.push("none would fail".to_owned());
    }
    parts.join(", ")
}

/// The tags of the motors of the drawing.
fn motors(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in project.devices() {
        if project.symbols_of_device(d.id).into_iter().any(is_motor) {
            let t = d.tag.to_string();
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out.sort();
    out
}

/// Hand devices that are open at rest and not part of the function: the start buttons.
pub fn find_start_devices(project: &Project, function: &SafetyFunction) -> Vec<String> {
    let rest = rest_state(project);
    let bound_all: BTreeSet<String> = function
        .blocks
        .iter()
        .flat_map(|b| b.channel1.iter().chain(&b.channel2))
        .filter_map(|p| p.device.clone())
        .collect();
    let mut out = Vec::new();
    for d in project.devices() {
        let tag = d.tag.to_string();
        if tag.is_empty() || bound_all.contains(&tag) {
            continue;
        }
        let symbols = project.symbols_of_device(d.id);
        if symbols
            .iter()
            .any(|s| is_coil(s) || is_motor(s) || is_lamp(s))
        {
            continue;
        }
        let mut poles = 0;
        let mut closed = false;
        for s in &symbols {
            for g in 0..s.pass_through.len() {
                poles += 1;
                closed |= rest.is_closed(s.id, g);
            }
        }
        if poles > 0 && !closed && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out.sort();
    out
}

fn hook(id: &str, is: HookIs) -> Action {
    Action::Expect {
        check: Check::Hook {
            hoist: id.to_owned(),
            is,
        },
    }
}

fn winch(id: &str, is: WinchIs) -> Action {
    Action::Expect {
        check: Check::Winch {
            winch: id.to_owned(),
            is,
        },
    }
}

fn press(device: &str, operated: bool) -> Action {
    Action::Operate {
        device: device.to_owned(),
        pin: None,
        operated,
    }
}

fn motors_are(motors: &[String], is: MotorIs) -> Vec<Action> {
    motors
        .iter()
        .map(|m| Action::Expect {
            check: Check::Motor {
                device: m.clone(),
                is,
            },
        })
        .collect()
}

/// Seconds the pre-test waits after the trigger before it asks for the safe state: one second,
/// plus the stop delay of a stop category 1 function (power is removed only after it). Without
/// it a drawn off-delay would be judged as a stop that did not happen.
pub fn stop_wait(function: &SafetyFunction) -> f64 {
    let delay = match function.stop_category {
        Some(1) => function.stop_delay_s.filter(|d| *d > 0.0).unwrap_or(0.0),
        _ => 0.0,
    };
    1.0 + delay.min(600.0)
}

/// Simulates one test on the drawing. `start` are the devices pressed to start the machine.
pub fn pre_test(
    project: &Project,
    function: &SafetyFunction,
    test: &TestCase,
    start: &[String],
) -> PreTest {
    if test.kind == TestKind::Response {
        return PreTest::NotSimulated(
            "Times of real devices are not in the drawing: measure on the machine.".into(),
        );
    }
    let sensors = bound(function, Role::Sensor);
    if sensors.is_empty() {
        return PreTest::NotSimulated("The function binds no sensor device.".into());
    }
    let motors = motors(project);
    let hoists = hoist_ids(project);
    // Every drive the run can judge: closed-loop winches and open-loop hoists, by motor tag.
    let winches: Vec<(String, bool)> = winch_ids(project)
        .into_iter()
        .map(|id| (id, false))
        .chain(hoists.iter().cloned().map(|id| (id, true)))
        .collect();
    if motors.is_empty() {
        return PreTest::NotSimulated("No motor in the drawing to show a stop on.".into());
    }
    if test.kind == TestKind::Drive && winches.is_empty() {
        return PreTest::NotSimulated("No closed-loop winch in the drawing.".into());
    }
    if start.is_empty() {
        return PreTest::NotSimulated(
            "No start button found that the function does not own. Name it under Start with."
                .into(),
        );
    }
    if test.kind == TestKind::Reset && !winches.is_empty() {
        return PreTest::NotSimulated(
            "A hold-to-run hoist needs its start held: the reset is tried on the machine.".into(),
        );
    }
    // Starting: each start device pressed and let go in turn. A hoist runs only while its button
    // is held, so with winches in the drawing the start devices stay pressed.
    let hold = !winches.is_empty();
    let mut w = Walkthrough::new(&test.title);
    let mut t = 0.5;
    for s in start {
        w = w.at(t, press(s, true));
        if !hold {
            w = w.at(t + 0.2, press(s, false));
        }
        t += 0.5;
    }
    let run_mark = w.steps.len();
    t += 0.5;
    let pre_checks = motors_are(&motors, MotorIs::Running);
    let pre_count = pre_checks.len();
    // The machine must run before anything is tried: one motor running is enough, so the
    // precondition is checked after the run, from the report.
    for a in pre_checks {
        w = w.noted(t, a, "precondition: the machine runs");
    }
    for (id, open) in &winches {
        let a = if *open {
            hook(id, HookIs::Moving)
        } else {
            winch(id, WinchIs::Moving)
        };
        w = w.noted(t, a, "precondition: the winch moves");
    }
    t += 0.5;
    if let Some(defect) = &test.defect {
        w = w.at(
            t,
            Action::Inject {
                with: defect.clone(),
            },
        );
        t += 0.5;
    }
    for s in &sensors {
        w = w.at(t, press(s, true));
    }
    t += stop_wait(function);
    for a in motors_are(&motors, MotorIs::Stopped) {
        w = w.noted(t, a, "the safe state: every motor stopped");
    }
    let stands = |id: &str, open: bool| {
        if open {
            hook(id, HookIs::Standing)
        } else {
            winch(id, WinchIs::Standing)
        }
    };
    for (id, open) in &winches {
        w = w.noted(t, stands(id, *open), "winch stands");
    }
    if test.kind == TestKind::Drive {
        t += 5.0;
        for (id, open) in &winches {
            let slip = if *open {
                hook(
                    id,
                    HookIs::Reporting {
                        condition: ConditionName::BrakeSlipping,
                    },
                )
            } else {
                winch(
                    id,
                    WinchIs::Found {
                        finding: FindingName::BrakeSlip,
                    },
                )
            };
            w = w
                .noted(t, stands(id, *open), "winch stands")
                .noted(t, slip, "brake slip");
        }
    }
    let mut restart_checks = 0;
    if test.kind == TestKind::Reset {
        t += 0.5;
        for s in &sensors {
            w = w.at(t, press(s, false));
        }
        t += 1.0;
        for a in motors_are(&motors, MotorIs::Stopped) {
            w = w.noted(t, a, "no restart by releasing the trigger");
            restart_checks += 1;
        }
    }
    let report = if winches.is_empty() {
        run(project, &w)
    } else {
        let singles = || winch_loop(project);
        let pairs = || pair_loop(project);
        let hoist_loops = || hoist_loop(project);
        run_with_machinery(
            project,
            &w,
            &Machinery {
                hoists: (!hoists.is_empty()).then_some(&hoist_loops as _),
                winches: Some(&singles),
                pairs: Some(&pairs),
                ..Machinery::default()
            },
        )
    };
    if !report.problems.is_empty() {
        return PreTest::NotSimulated(format!(
            "The drawing does not allow this test: {}",
            report.problems.join("; ")
        ));
    }
    let after = &report.steps[run_mark..];
    // The motors are all checked for Running: at least one must run, else the start failed.
    let running = after
        .iter()
        .take(pre_count)
        .filter(|s| s.verdict == Verdict::Pass)
        .count();
    let winch_moving = after
        .iter()
        .filter(|s| s.note.starts_with("precondition: the winch"))
        .filter(|s| s.verdict == Verdict::Pass)
        .count();
    if running == 0 && winch_moving == 0 {
        return PreTest::NotSimulated(
            "The machine did not start with the start buttons found: the drawing cannot show the stop. Name the start buttons under Start with."
                .into(),
        );
    }
    let skip = pre_count + winches.len() + usize::from(test.defect.is_some()) + sensors.len();
    let tail = &after[skip.min(after.len())..];
    let stopped: Vec<&novo_sim::walkthrough::StepReport> = tail
        .iter()
        .filter(|s| s.note.starts_with("the safe state"))
        .collect();
    let restart: Vec<&novo_sim::walkthrough::StepReport> = tail
        .iter()
        .filter(|s| s.note.starts_with("no restart"))
        .collect();
    // A motor that never ran (a second drive off by design) is not part of the verdict.
    let ran: BTreeSet<usize> = after
        .iter()
        .take(pre_count)
        .enumerate()
        .filter(|(_, s)| s.verdict == Verdict::Pass)
        .map(|(i, _)| i)
        .collect();
    let mut failed: Vec<String> = stopped
        .iter()
        .enumerate()
        .filter(|(i, s)| ran.contains(i) && s.verdict == Verdict::Fail)
        .map(|(_, s)| s.detail.clone())
        .collect();
    // A winch that moved before the trigger must stand after it; a brake that slipped is a finding.
    for s in tail.iter().filter(|s| s.note == "winch stands") {
        if s.verdict == Verdict::Fail && winch_moving > 0 {
            failed.push(s.detail.clone());
        }
    }
    for s in tail.iter().filter(|s| s.note == "brake slip") {
        if s.verdict == Verdict::Pass {
            failed.push(s.detail.clone());
        }
    }
    let restarted: Vec<String> = restart
        .iter()
        .enumerate()
        .take(restart_checks)
        .filter(|(i, s)| ran.contains(i) && s.verdict == Verdict::Fail)
        .map(|(_, s)| s.detail.clone())
        .collect();
    if test.kind == TestKind::Reset {
        return if !failed.is_empty() {
            PreTest::Lost(format!("Not stopped by the trigger: {}", failed.join("; ")))
        } else if function.restart_on_reset {
            PreTest::Holds("Stopped. The function states that reset restarts the machine.".into())
        } else if restarted.is_empty() {
            PreTest::Holds("Stopped, and releasing the trigger did not restart the machine.".into())
        } else {
            PreTest::Lost(format!(
                "Releasing the trigger restarted the machine: {}",
                restarted.join("; ")
            ))
        };
    }
    if failed.is_empty() {
        PreTest::Holds(match &test.defect {
            Some(d) => format!("Fault \"{}\": the safe state is still reached.", d.label()),
            None if !winches.is_empty() => {
                "The safe state is reached: every motor stops and the hook stands.".into()
            }
            None => "The safe state is reached: every motor stops.".into(),
        })
    } else {
        let text = format!(
            "{}{}",
            test.defect
                .as_ref()
                .map_or(String::new(), |d| format!("Fault \"{}\": ", d.label())),
            failed.join("; ")
        );
        if test.must_hold {
            PreTest::Lost(text)
        } else {
            PreTest::LostAllowed(text)
        }
    }
}

/// The pre-test of every test of the plan.
pub fn pre_test_all(
    project: &Project,
    function: &SafetyFunction,
    tests: &[TestCase],
    start: Option<&[String]>,
) -> Vec<PreTest> {
    let found;
    let start = match start {
        Some(s) => s,
        None => {
            found = find_start_devices(project, function);
            &found
        }
    };
    tests
        .iter()
        .map(|t| pre_test(project, function, t, start))
        .collect()
}

/// Whether a tag text parses and names a device (for the Start with field).
pub fn is_device(project: &Project, text: &str) -> bool {
    DeviceTag::parse(text.trim())
        .map(|t| !project.devices_by_tag(&t).is_empty())
        .unwrap_or(false)
}

/// The validation record as Markdown for the technical file: plan, expected, recorded result,
/// who and when, and the simulated pre-test beside it.
pub fn to_markdown(
    function: &SafetyFunction,
    tests: &[TestCase],
    validation: &Validation,
    pre: &[PreTest],
) -> String {
    let p = progress(tests, validation, function);
    let mut out = format!("# Validation record: {}\n\n", function.name);
    out.push_str(&format!(
        "{} tests: {} passed, {} failed, {} not applicable, {} outdated, {} open.\n\n",
        p.total, p.passed, p.failed, p.not_applicable, p.outdated, p.open
    ));
    out.push_str(&format!("_{PRE_TEST_NOTE}_\n\n"));
    for (i, t) in tests.iter().enumerate() {
        let record = validation.records.iter().find(|r| r.id == t.id);
        let st = status(record, function);
        out.push_str(&format!(
            "## {}. {} ({})\n\n",
            i + 1,
            t.title,
            t.kind.label()
        ));
        for (n, s) in t.steps.iter().enumerate() {
            out.push_str(&format!("{}. {s}\n", n + 1));
        }
        out.push_str(&format!("\nExpected: {}\n\n", t.expected));
        if let Some(pt) = pre.get(i) {
            out.push_str(&format!("Simulated pre-test: {}\n\n", pt.text()));
        }
        out.push_str(&format!("Result: **{}**", st.label()));
        if let Some(r) = record {
            if !r.by.is_empty() || !r.date.is_empty() {
                out.push_str(&format!(" by {} on {}", r.by, r.date));
            }
            if !r.measured.is_empty() {
                out.push_str(&format!(", measured {}", r.measured));
            }
            if !r.note.is_empty() {
                out.push_str(&format!("\n\nNote: {}", r.note));
            }
        }
        out.push_str("\n\n");
    }
    out
}

#[cfg(test)]
mod gap_tests {
    use super::*;

    fn rec(outcome: Outcome, by: &str, measured: &str, note: &str) -> Record {
        Record {
            id: "t".into(),
            outcome,
            by: by.into(),
            measured: measured.into(),
            note: note.into(),
            ..Record::default()
        }
    }

    #[test]
    fn a_pending_record_lacks_nothing() {
        assert!(rec(Outcome::Pending, "", "", "").gaps().is_empty());
    }

    #[test]
    fn a_failed_record_needs_a_tester_and_a_reason() {
        assert_eq!(rec(Outcome::Fail, "", "", "").gaps().len(), 2);
        assert_eq!(rec(Outcome::Fail, "TV", "", "").gaps().len(), 1);
        assert!(rec(Outcome::Fail, "TV", "620 ms", "").gaps().is_empty());
        assert!(
            rec(Outcome::Fail, "TV", "", "relay stuck")
                .gaps()
                .is_empty()
        );
    }

    #[test]
    fn not_applicable_needs_its_reason_and_a_passed_record_only_a_tester() {
        assert_eq!(rec(Outcome::NotApplicable, "TV", "", " ").gaps().len(), 1);
        assert!(
            rec(Outcome::NotApplicable, "TV", "", "no reset")
                .gaps()
                .is_empty()
        );
        assert_eq!(rec(Outcome::Pass, "", "", "").gaps().len(), 1);
        assert!(rec(Outcome::Pass, "TV", "", "").gaps().is_empty());
    }
}
