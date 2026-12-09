//! The validation tests of a safety function, generated from what the
//! function states, and the status of their records.
//!
//! The list is a plan to work through on the real machine: nominal action,
//! response time, reset and restart, and one fault per block. It follows
//! what is entered (a latching e-stop gets the reset test, a block with two
//! channels gets a one-channel-fault test). It is a starting list in
//! KoperCAD's own words, not the fault list of any standard; add what the
//! hazard analysis asks for in the note of the record.

use super::model::{SafetyDoc, Srs, TestRecord};
use crate::assembly::verification::Outcome;
use crate::safety::{Role, SafetyFunction};

/// One test to run. `title` and `expected` are fixed program text (so a
/// printed sheet can be translated); what belongs to the project goes in
/// `detail`.
#[derive(Debug, Clone, PartialEq)]
pub struct Test {
    /// Stable id in the records: `nominal`, `response`, `fault.1`.
    pub id: String,
    pub title: &'static str,
    /// The project's own words for this test: the trigger, the block, the budget.
    pub detail: String,
    /// What a pass looks like.
    pub expected: &'static str,
    /// The record carries a measured value (response time in ms).
    pub measured: bool,
}

fn test(id: &str, title: &'static str, detail: String, expected: &'static str, m: bool) -> Test {
    Test {
        id: id.into(),
        title,
        detail,
        expected,
        measured: m,
    }
}

/// Every fixed title and expectation [`tests_for`] can produce, for the
/// translation tables.
pub const FIXED_TEXTS: &[&str] = &[
    "Trigger the function",
    "The machine shows the stated reaction",
    "Measure the response time from trigger to the end of the reaction",
    "The measured value in ms is within the stated response time",
    "Check the stop category performed",
    "The machine stops as stated; a category 1 stop keeps power until standstill",
    "Reset the function, with and without a start command",
    "The reset behaviour is as stated and its risk is accepted in the assessment",
    "Resetting does not start the machine; a separate start command is needed",
    "Switch the supply off and on while the function is triggered and while it is not",
    "The machine does not restart by itself and the function is still effective after power returns",
    "Open one channel of the sensor, then short the two channels",
    "The fault is detected or the function still works; the machine does not start",
    "Operate the sensor at both ends of its travel and with a wire broken",
    "A broken wire gives the safe state",
    "Disconnect one channel, then one feedback loop of the logic",
    "The logic goes to the safe state or refuses to start",
    "Simulate a welded or stuck output contact (block it closed)",
    "The feedback prevents the next start and the other channel still stops the machine",
    "Check the function in each stated mode",
    "The function is active exactly in the stated modes",
];

/// The tests of a function, in the order they are run.
pub fn tests_for(f: &SafetyFunction, srs: &Srs) -> Vec<Test> {
    let mut v = Vec::new();
    let trigger = srs.trigger.trim();
    let reaction = srs.reaction.trim();
    v.push(test(
        "nominal",
        "Trigger the function",
        match (trigger.is_empty(), reaction.is_empty()) {
            (false, false) => format!("{trigger} \u{2192} {reaction}"),
            (false, true) => trigger.to_owned(),
            (true, false) => format!("\u{2192} {reaction}"),
            (true, true) => String::new(),
        },
        "The machine shows the stated reaction",
        false,
    ));
    v.push(test(
        "response",
        "Measure the response time from trigger to the end of the reaction",
        srs.response_ms
            .filter(|ms| *ms > 0.0)
            .map_or(String::new(), |ms| format!("\u{2264} {ms} ms")),
        "The measured value in ms is within the stated response time",
        true,
    ));
    if f.stop_category.is_some() || f.kind != "other" {
        v.push(test(
            "stop",
            "Check the stop category performed",
            f.stop_category
                .map_or(String::new(), |c| format!("category {c}")),
            "The machine stops as stated; a category 1 stop keeps power until standstill",
            false,
        ));
        v.push(test(
            "reset",
            "Reset the function, with and without a start command",
            String::new(),
            if f.restart_on_reset || f.reset == "auto" {
                "The reset behaviour is as stated and its risk is accepted in the assessment"
            } else {
                "Resetting does not start the machine; a separate start command is needed"
            },
            false,
        ));
    }
    v.push(test(
        "powerloss",
        "Switch the supply off and on while the function is triggered and while it is not",
        String::new(),
        "The machine does not restart by itself and the function is still effective after power returns",
        false,
    ));
    for (i, b) in f.blocks.iter().enumerate() {
        let n = i + 1;
        let (what, expected) = match b.role {
            Role::Sensor if !b.channel2.is_empty() => (
                "Open one channel of the sensor, then short the two channels",
                "The fault is detected or the function still works; the machine does not start",
            ),
            Role::Sensor => (
                "Operate the sensor at both ends of its travel and with a wire broken",
                "A broken wire gives the safe state",
            ),
            Role::Logic => (
                "Disconnect one channel, then one feedback loop of the logic",
                "The logic goes to the safe state or refuses to start",
            ),
            Role::Actuator => (
                "Simulate a welded or stuck output contact (block it closed)",
                "The feedback prevents the next start and the other channel still stops the machine",
            ),
        };
        v.push(test(
            &format!("fault.{n}"),
            what,
            format!("{} {n}, {}", b.role.label(), b.name),
            expected,
            false,
        ));
    }
    if !srs.modes.trim().is_empty() {
        v.push(test(
            "modes",
            "Check the function in each stated mode",
            srs.modes.trim().to_owned(),
            "The function is active exactly in the stated modes",
            false,
        ));
    }
    v
}

/// FNV-1a over a string: the fingerprint stored with a record. Stable
/// across versions, unlike `DefaultHasher`.
fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// What the function looked like when a record was made: the function, as
/// stored, and its requirements. The bound devices' own data are not
/// included (they change in the catalogue, not in the function).
pub fn fingerprint(f: &SafetyFunction, srs: &Srs) -> String {
    let a = serde_json::to_string(f).unwrap_or_default();
    let b = serde_json::to_string(srs).unwrap_or_default();
    fnv(&format!("{a}\n{b}"))
}

/// The state of one test.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Open,
    Passed,
    Failed,
    NotApplicable,
    /// A record exists but the function changed since.
    Stale(Outcome),
    /// Recorded as passed but who, when or the measured value is missing or over budget.
    Incomplete(Vec<String>),
}

impl State {
    pub fn label(&self) -> &'static str {
        match self {
            State::Open => "Open",
            State::Passed => "Passed",
            State::Failed => "Failed",
            State::NotApplicable => "Not applicable",
            State::Stale(_) => "Stale: function changed",
            State::Incomplete(_) => "Incomplete: name, date or measured value missing",
        }
    }

    /// Counts as done for the function's status.
    pub fn done(&self) -> bool {
        matches!(self, State::Passed | State::NotApplicable)
    }
}

/// The state of a test given its record, the function's fingerprint now and
/// the response budget.
pub fn state_of(t: &Test, r: Option<&TestRecord>, now: &str, srs: &Srs) -> State {
    let Some(r) = r else { return State::Open };
    let Some(outcome) = r.outcome() else {
        return State::Open;
    };
    if outcome == Outcome::NotApplicable {
        return if r.note.trim().is_empty() {
            State::Incomplete(vec!["reason in the note".into()])
        } else {
            State::NotApplicable
        };
    }
    if !r.fingerprint.is_empty() && r.fingerprint != now {
        return State::Stale(outcome);
    }
    if outcome == Outcome::Fail {
        return State::Failed;
    }
    let mut gaps = Vec::new();
    if r.by.trim().is_empty() {
        gaps.push("name".to_owned());
    }
    if r.date.trim().is_empty() {
        gaps.push("date".to_owned());
    }
    if t.measured {
        match r.value.trim().replace(',', ".").parse::<f64>() {
            Err(_) => gaps.push("measured value in ms".to_owned()),
            Ok(ms) => {
                if let Some(budget) = srs.response_ms.filter(|b| *b > 0.0)
                    && ms > budget
                {
                    return State::Failed;
                }
            }
        }
    }
    if gaps.is_empty() {
        State::Passed
    } else {
        State::Incomplete(gaps)
    }
}

/// Where a function stands in validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotStarted,
    InProgress,
    Failed,
    Validated,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::NotStarted => "Not started",
            Status::InProgress => "In progress",
            Status::Failed => "Failed",
            Status::Validated => "Validated",
        }
    }
}

/// The tests of a function with their states and the overall status.
pub fn evaluate(
    doc: &SafetyDoc,
    f: &SafetyFunction,
) -> (Vec<(Test, Option<TestRecord>, State)>, Status) {
    let srs = doc.srs_of(&f.name);
    let now = fingerprint(f, &srs);
    let recs = doc.records.get(&f.name);
    let rows: Vec<_> = tests_for(f, &srs)
        .into_iter()
        .map(|t| {
            let r = recs.and_then(|m| m.get(&t.id)).cloned();
            let s = state_of(&t, r.as_ref(), &now, &srs);
            (t, r, s)
        })
        .collect();
    let status = if rows.iter().any(|(_, _, s)| matches!(s, State::Failed)) {
        Status::Failed
    } else if rows.iter().all(|(_, _, s)| s.done()) {
        Status::Validated
    } else if rows.iter().all(|(_, r, _)| r.is_none()) {
        Status::NotStarted
    } else {
        Status::InProgress
    };
    (rows, status)
}
