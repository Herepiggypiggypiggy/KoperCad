//! Part of the former single-file `single_line.rs`; no behaviour change.

use super::*;

/// Device property: a diversity (simultaneity) factor, 0.1 to 1, applied to
/// the sum of the currents of what hangs below the device.
pub const DIVERSITY_FACTOR: &str = "diversity_factor";
/// Project property: the same factor for the sum at the supply.
pub const SUPPLY_DIVERSITY_FACTOR: &str = "supply.diversity_factor";

/// A stated factor, `Ok(None)` when none is stated, `Err` when it is not a
/// number from 0.1 to 1 (a factor above 1 or near zero is a typing slip, not
/// a diversity).
pub(super) fn diversity(raw: Option<f64>) -> Result<Option<f64>, ()> {
    match raw {
        None => Ok(None),
        Some(f) if (0.1..=1.0).contains(&f) => Ok(Some(f)),
        Some(_) => Err(()),
    }
}

/// How a number came to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Entered by somebody: a property, a cross-section, a rating.
    Stated,
    /// Worked out from stated inputs by a formula.
    Calculated,
    /// Suggested by the Autopilot for a wire that has none; not applied.
    Proposed,
    /// A default, because the drawing does not say.
    Assumed,
    /// Not known.
    Missing,
}

impl Origin {
    /// The word printed beside a number.
    pub fn label(self) -> &'static str {
        match self {
            Origin::Stated => "stated",
            Origin::Calculated => "calculated",
            Origin::Proposed => "proposed",
            Origin::Assumed => "assumed",
            Origin::Missing => "missing",
        }
    }
}

/// A number and where it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub value: Option<f64>,
    pub origin: Origin,
}

impl Figure {
    pub const MISSING: Figure = Figure {
        value: None,
        origin: Origin::Missing,
    };

    pub fn new(value: f64, origin: Origin) -> Figure {
        Figure {
            value: Some(value),
            origin,
        }
    }

    pub fn stated(value: f64) -> Figure {
        Figure::new(value, Origin::Stated)
    }

    pub fn calculated(value: f64) -> Figure {
        Figure::new(value, Origin::Calculated)
    }

    pub fn is_missing(&self) -> bool {
        self.value.is_none()
    }
}

/// What a box on the diagram is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Supply,
    Disconnector,
    FuseSwitch,
    Breaker,
    Fuse,
    MotorProtection,
    MotorCircuitProtector,
    Rcd,
    Contactor,
    OverloadRelay,
    Motor,
    Drive,
    SoftStarter,
    Heater,
    Lamp,
    Sounder,
    Transformer,
    PowerSupply,
    /// A generic consumer (`iec/loads/...`): a socket group, a hob, a charger.
    Load,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Supply => "Supply",
            Kind::Disconnector => "Disconnector",
            Kind::FuseSwitch => "Fuse switch",
            Kind::Breaker => "Circuit breaker",
            Kind::Fuse => "Fuse",
            Kind::MotorProtection => "Motor protection breaker",
            Kind::MotorCircuitProtector => "Motor circuit protector",
            Kind::Rcd => "RCD",
            Kind::Contactor => "Contactor",
            Kind::OverloadRelay => "Overload relay",
            Kind::Motor => "Motor",
            Kind::Drive => "Drive",
            Kind::SoftStarter => "Soft starter",
            Kind::Heater => "Heater",
            Kind::Lamp => "Lamp",
            Kind::Sounder => "Sounder",
            Kind::Transformer => "Transformer",
            Kind::PowerSupply => "Power supply",
            Kind::Load => "Load",
        }
    }

    /// A short name for a box on the drawing.
    pub fn short_label(self) -> &'static str {
        match self {
            Kind::Breaker => "Breaker",
            Kind::MotorProtection => "Motor breaker",
            Kind::MotorCircuitProtector => "Motor protector",
            other => other.label(),
        }
    }

    /// Devices that interrupt a short circuit: the ones a cable is
    /// protected by.
    pub fn is_protective(self) -> bool {
        matches!(
            self,
            Kind::FuseSwitch
                | Kind::Breaker
                | Kind::Fuse
                | Kind::MotorProtection
                | Kind::MotorCircuitProtector
        )
    }

    /// Ends a branch: draws power and turns it into work or another supply.
    pub fn is_load(self) -> bool {
        matches!(
            self,
            Kind::Motor
                | Kind::Drive
                | Kind::SoftStarter
                | Kind::Heater
                | Kind::Lamp
                | Kind::Sounder
                | Kind::Transformer
                | Kind::PowerSupply
                | Kind::Load
        )
    }

    /// Signal devices, drawn only where they hang on a mains-level net (see
    /// [`mains_signal_nets`]).
    pub(super) fn is_signal(self) -> bool {
        matches!(self, Kind::Lamp | Kind::Sounder)
    }

    /// A load that also feeds what is wired to its output.
    pub(super) fn is_converter(self) -> bool {
        matches!(
            self,
            Kind::Drive | Kind::SoftStarter | Kind::Transformer | Kind::PowerSupply
        )
    }

    pub(super) fn of_switching(class: Class) -> Option<Kind> {
        Some(match class {
            Class::Disconnector => Kind::Disconnector,
            Class::FuseSwitch => Kind::FuseSwitch,
            Class::Breaker => Kind::Breaker,
            Class::Fuse => Kind::Fuse,
            Class::MotorProtectionBreaker => Kind::MotorProtection,
            Class::MotorCircuitProtector => Kind::MotorCircuitProtector,
            Class::Rcd => Kind::Rcd,
            Class::Contactor => Kind::Contactor,
            Class::OverloadRelay => Kind::OverloadRelay,
            _ => return None,
        })
    }

    /// What a load symbol is on the diagram: by its class, or a generic consumer by its key.
    pub(super) fn of_load_symbol(class: Class, key: &str) -> Option<Kind> {
        Kind::of_load(class).or_else(|| key.contains("/loads/load_").then_some(Kind::Load))
    }

    pub(super) fn of_load(class: Class) -> Option<Kind> {
        Some(match class {
            Class::Motor => Kind::Motor,
            Class::Drive => Kind::Drive,
            Class::SoftStarter => Kind::SoftStarter,
            Class::Heater => Kind::Heater,
            Class::Lamp => Kind::Lamp,
            Class::Sounder => Kind::Sounder,
            Class::Transformer => Kind::Transformer,
            Class::PowerSupply => Kind::PowerSupply,
            _ => return None,
        })
    }
}

/// One wire of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub wire: WireId,
    /// `wire 12`, or `unnumbered wire`.
    pub label: String,
    /// The cable the wire is a core of (`=A1+FLD-W1`).
    pub cable: Option<String>,
    pub section_mm2: Figure,
    pub length_m: Figure,
    pub insulation: Insulation,
    /// The drop over this wire at the run's current, percent of the nominal
    /// voltage. Missing while the length or the cross-section is.
    pub drop_percent: Figure,
}

/// The cable between a box and its parent.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub segments: Vec<Segment>,
    /// Conductors in parallel that carry the load (3 for a three-phase run).
    pub poles: usize,
    /// The nets of the run carry a potential voltage.
    pub voltage_v: Figure,
    pub three_phase: bool,
    /// Sum of the stated lengths of the segments, m.
    pub length_m: Figure,
    /// The thinnest segment's cross-section, mm².
    pub section_mm2: Figure,
    pub insulation: Insulation,
    pub method: Method,
    pub method_origin: Origin,
    /// What `Iz` assumed because the wire does not state it: the
    /// installation method, the ambient temperature, the grouping.
    pub iz_defaults: Vec<&'static str>,
    /// The voltage drop used power factor 1 because no wire of the run
    /// states one.
    pub drop_pf_assumed: bool,
    /// Current the run carries, A (the child's current).
    pub current_a: Figure,
    pub power_factor: Figure,
    /// Drop over the whole run, percent of the nominal voltage. Segments
    /// without data are left out and [`Link::complete`] is false.
    pub drop_percent: Figure,
    /// Drop from the supply to the end of this run, percent.
    pub drop_total_percent: Figure,
    /// Whether every run from the supply to here is complete.
    pub total_complete: bool,
    /// Current-carrying capacity `Iz` of the weakest wire in these
    /// conditions, A.
    pub iz_a: Figure,
    /// The protective device above this run and its rating, A.
    pub protected_by: Option<(String, f64)>,
    /// Whether every wire of the run has a length and a cross-section.
    pub complete: bool,
    /// `false` when no path between the two boxes could be followed and
    /// every wire of the net is listed instead.
    pub traced: bool,
    /// Devices wired into the run (an overload relay drawn with bridges).
    pub inline: Vec<String>,
    /// Overload verdict `Ib ≤ In ≤ Iz` and the drop limit.
    pub status: Status,
    /// Why the status is what it is, one sentence each.
    pub reasons: Vec<String>,
    /// The failing checks in a few characters each (`Ib > Iz`), for the
    /// drawing.
    pub fail_codes: Vec<&'static str>,
}

/// What the Calculations window says about a protective device.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub status: Status,
    /// Titles of the rows that fail.
    pub failing: Vec<String>,
    /// `status` without the "Breaking capacity" row.
    pub status_without_breaking: Status,
    /// The Calculations sheet fails Icu against the level at the device
    /// from the supply data alone. Where the diagram has an Ik along the run
    /// it judges Icu against that instead (`icu_status`) and the row is
    /// taken out of `status` and `failing`.
    pub breaking_row_failed: bool,
    /// Maximum three-phase short-circuit current at the device, kA.
    pub ik_max_ka: Option<f64>,
    /// Inputs the calculation lacks, named by property.
    pub missing: Vec<String>,
}

/// One box of the diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: usize,
    pub kind: Kind,
    pub device: Option<DeviceId>,
    /// `=A1+CAB-F1`, or the supply's name.
    pub tag: String,
    pub description: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Rated current `In` of a protective device (or the top of an
    /// adjustable range), the nameplate current of a load, A.
    pub rated_a: Figure,
    /// Trip characteristic (`C`, `gG`); the origin says whether it is
    /// stated or the library's usual fuse class.
    pub characteristic: Option<(String, Origin)>,
    pub breaking_ka: Figure,
    /// Rated power of a load, kW.
    pub power_kw: Figure,
    /// The current through the box: stated on the incoming wire or on the
    /// load, calculated from power, or the sum of what hangs below it, A.
    pub current_a: Figure,
    /// What the current rests on, one phrase.
    pub current_basis: String,
    /// Loads below this box without a current (their current is left out of
    /// the sum).
    pub loads_without_current: usize,
    pub link: Option<Link>,
    pub verdict: Option<Verdict>,
    /// The diversity factor applied to the sum of the currents below this
    /// box, as stated on the device (the supply: in the project).
    pub diversity: Option<f64>,
    /// Maximum three-phase short-circuit current at the box's incoming
    /// terminals, kA: the supply's fault level through the cables of every
    /// run on the way (IEC 60909-0, low-voltage simplification, resistance at
    /// 20 °C). Missing past a transformer or power supply and on runs that are
    /// not three-phase.
    pub ik_ka: Figure,
    /// Whether every run from the supply has a length and a cross-section.
    /// When false, `ik_ka` is a ceiling: the cable impedance of the runs
    /// without data is left out.
    pub ik_exact: bool,
    /// The box cannot break the current there: `Fail` when the figure is
    /// exact and above the rated breaking capacity, `Warning` when only the
    /// ceiling is above it.
    pub icu_status: Status,
    /// Hops from the supply.
    pub depth: usize,
}

impl Node {
    /// Whether the box or the run into it fails a check.
    pub fn fails(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.status == Status::Fail)
            || self
                .verdict
                .as_ref()
                .is_some_and(|v| v.status == Status::Fail)
            || self.icu_status == Status::Fail
    }
}

/// The whole diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleLine {
    /// Box 0 is the supply; the rest follow depth first, siblings in tag
    /// order.
    pub nodes: Vec<Node>,
    pub voltage_v: f64,
    /// Fault level at the supply, kA, and where it came from.
    pub supply_ik_ka: Figure,
    pub drop_limit_percent: f64,
    pub drop_limit_stated: bool,
    /// One line on the supply (`400 V, 10.0 kA ...`).
    pub supply_text: Option<String>,
    /// What the diagram leaves out or could not place, one sentence each.
    pub notes: Vec<String>,
    /// Inputs that are missing, named by property.
    pub missing: Vec<String>,
    /// Devices with power poles that no supply reaches.
    pub unfed: Vec<String>,
    pub tables: String,
    pub planning_values: bool,
}

impl SingleLine {
    /// The boxes under `node`, in order.
    pub fn children(&self, node: usize) -> &[usize] {
        &self.nodes[node].children
    }

    /// Boxes that end a branch.
    pub fn leaves(&self) -> usize {
        self.nodes.iter().filter(|n| n.children.is_empty()).count()
    }

    /// The deepest level (the supply is level 0).
    pub fn depth(&self) -> usize {
        self.nodes.iter().map(|n| n.depth).max().unwrap_or(0)
    }

    /// Boxes or runs that fail.
    pub fn failing(&self) -> usize {
        self.nodes.iter().filter(|n| n.fails()).count()
    }

    /// Whether there is anything below the supply.
    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }
}

// ---------------------------------------------------------------------------
// Building the tree
