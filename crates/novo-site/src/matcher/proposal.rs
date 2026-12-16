//! Result types of the matcher.

use crate::interface::{PortKind, Severity};
use serde::{Deserialize, Serialize};

/// Machine-readable reason, so a UI can translate it and a test can assert on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    KindMismatch,
    DirectionConflict,
    Incomplete,
    // power
    CurrentKind,
    PhaseCount,
    Frequency,
    Voltage,
    Capacity,
    HighUtilisation,
    PeakCurrent,
    FeederKind,
    Earthing,
    // signal
    SignalForm,
    SignalRole,
    SignalLogic,
    SignalLevel,
    SignalRange,
    SignalResponse,
    // interlock
    InterlockRole,
    // safety
    SafetyFunction,
    SafetyCategory,
    SafetyChannels,
    SafetyState,
    SafetyReset,
    CrossZone,
    // bus
    BusProtocol,
    BusRoles,
    BusUpdateTime,
    // process
    Medium,
    Pressure,
    Flow,
    Temperature,
    ItemKind,
    ItemSize,
    ItemMass,
    LiftCapacity,
    HeatLoad,
    // group
    ManyToMany,
    MixedKinds,
    FanOut,
    FanIn,
    ParallelSources,
    TooManyNodes,
    AddressOverlap,
    RateExceeded,
    NoMembers,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub code: Code,
    pub detail: String,
}

impl Finding {
    pub(crate) fn error(code: Code, detail: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code,
            detail: detail.into(),
        }
    }
    pub(crate) fn warn(code: Code, detail: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            detail: detail.into(),
        }
    }
}

/// A part that has to sit between two ports for them to work together. The wiring generator turns each into real parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "converter", rename_all = "snake_case")]
pub enum Converter {
    /// Relay whose coil is driven by one side and whose contact switches the other circuit.
    InterposingRelay {
        coil_v: f64,
        contact_v: f64,
    },
    /// Galvanic isolator or loop converter between analog ranges.
    SignalIsolator {
        from: String,
        to: String,
    },
    /// Digital level converter between DC levels.
    LevelConverter {
        from_v: f64,
        to_v: f64,
    },
    Transformer {
        primary_v: f64,
        secondary_v: f64,
        phases: u8,
    },
    /// Rectifier supply from AC to DC.
    PowerSupply {
        ac_v: f64,
        dc_v: f64,
    },
    DcDcConverter {
        from_v: f64,
        to_v: f64,
    },
    /// Pipe reducer between nominal diameters.
    Reducer {
        from_dn_mm: f64,
        to_dn_mm: f64,
    },
    /// Accumulation buffer between a faster and a slower machine.
    Buffer {
        offered_per_min: f64,
        accepted_per_min: f64,
    },
    /// Ramp, lift or step between transfer heights (positive: the receiver is higher).
    HeightAdapter {
        delta_mm: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Connects as it stands.
    Direct,
    /// Connects with the listed converters in between.
    Converter,
    /// Cannot be connected; see the errors.
    Mismatch,
}

/// Answer for one pair of ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub verdict: Verdict,
    pub converters: Vec<Converter>,
    pub findings: Vec<Finding>,
}

impl Proposal {
    pub(crate) fn new(converters: Vec<Converter>, findings: Vec<Finding>) -> Self {
        let verdict = if findings.iter().any(|f| f.severity == Severity::Error) {
            Verdict::Mismatch
        } else if converters.is_empty() {
            Verdict::Direct
        } else {
            Verdict::Converter
        };
        // A rejected pair proposes nothing: the converters would only be a guess.
        let converters = if verdict == Verdict::Mismatch {
            Vec::new()
        } else {
            converters
        };
        Self {
            verdict,
            converters,
            findings,
        }
    }

    pub fn is_ok(&self) -> bool {
        self.verdict != Verdict::Mismatch
    }

    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Warning)
    }

    pub fn has(&self, code: Code) -> bool {
        self.findings.iter().any(|f| f.code == code)
    }

    pub(crate) fn mismatch(code: Code, detail: impl Into<String>) -> Self {
        Self::new(Vec::new(), vec![Finding::error(code, detail)])
    }
}

/// How several signals meeting at one port are combined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    /// Any one is enough (trips, faults wired in series NC or in parallel NO).
    Or,
    /// All must hold (permits, ready, safety chains in series).
    And,
    /// Flows and loads add up.
    Sum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairIndex {
    /// Index into the first list given to `connect_group`.
    pub a: usize,
    /// Index into the second list.
    pub b: usize,
}

/// Answer for a group: one-to-many, many-to-one or a bus with its devices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupProposal {
    pub verdict: Verdict,
    pub kind: Option<PortKind>,
    pub combine: Option<Combine>,
    pub pairs: Vec<(PairIndex, Proposal)>,
    /// Findings about the group as a whole (limits that only show with all members).
    pub findings: Vec<Finding>,
}

impl GroupProposal {
    pub fn is_ok(&self) -> bool {
        self.verdict != Verdict::Mismatch
    }
    pub fn has(&self, code: Code) -> bool {
        self.findings.iter().any(|f| f.code == code) || self.pairs.iter().any(|(_, p)| p.has(code))
    }
}
