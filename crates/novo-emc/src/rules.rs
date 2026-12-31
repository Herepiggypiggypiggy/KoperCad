//! The rule catalogue and the engine that runs it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::class::{EmcClass, Termination};
use crate::geometry::{self, Piece};
use crate::input::{Device, FilterState, Finish, Input, Origin, P, Role, Run};
use crate::report::*;

/// One rule of the catalogue (`docs/EMC.md` section 5).
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub title: &'static str,
    pub level: Level,
    /// What the rule asks of the design, in our own words.
    pub requirement: &'static str,
    /// Where the practice is written down. Unverified: nobody has read a
    /// licensed copy; check before quoting.
    pub source: &'static str,
    /// The clause or table numbers behind `source` are still to be verified
    /// by a person with the licensed text.
    pub verify: bool,
    /// What it reads.
    pub inputs: &'static str,
}

pub static RULES: &[Rule] = &[
    Rule {
        id: "EMC-01",
        title: "Classes apart in ducts and cables",
        level: Level::Fact,
        requirement: "Power or motor wires and signal wires do not share a duct or a cable.",
        source: "Cabling practice (IEC 61000-5-2, EN 50174-2); clause numbers not verified",
        verify: true,
        inputs: "Routed paths and wire classes; cable cores",
    },
    Rule {
        id: "EMC-02",
        title: "Distance along parallel runs",
        level: Level::Index,
        requirement: "Where an aggressor and a victim run parallel they keep the planning distance for their classes, less credit for shields and twisting.",
        source: "Cabling practice; planning values, not verified",
        verify: true,
        inputs: "Routed paths, wire classes, shields",
    },
    Rule {
        id: "EMC-04",
        title: "Motor cable shielded and terminated",
        level: Level::Fact,
        requirement: "The motor cable of a drive is shielded, the shield bonded all round at both ends.",
        source: "Drive makers' installation guides; EN 61800-3 context, not verified",
        verify: true,
        inputs: "Motor wires, cable shield, shield ends (`emc.shield_a`, `emc.shield_b`)",
    },
    Rule {
        id: "EMC-05",
        title: "Shield pigtail short",
        level: Level::Estimate,
        requirement: "A shield is led away on a pigtail shorter than the limit; the impedance at the stated frequency is shown.",
        source: "Wire inductance formula of Rosa and Grover (high frequency), textbook; the old rule of thumb was 10 nH per cm; not verified against a measurement",
        verify: true,
        inputs: "Shield ends (`emc.shield_a`, `emc.shield_b`: `360`, `pigtail:<mm>`, `open`)",
    },
    Rule {
        id: "EMC-07",
        title: "Drive input filter",
        level: Level::Index,
        requirement: "A drive has a mains filter (built in, or drawn, wired and fitted close by on the same plate). A filter counts as wired when two of its pins carry a wire; whether it is in series with the drive is not checked. A filter that is only in the device list does not count.",
        source: "Drive makers' guides; EN 61800-3 context, not verified",
        verify: true,
        inputs: "Drive devices, filter devices and their positions, `emc.filter` on the drive or its part",
    },
    Rule {
        id: "EMC-09",
        title: "Loop area",
        level: Level::Index,
        requirement: "Go and return of a circuit run together: the area between them stays under the limit.",
        source: "Cabling practice; house value, not verified",
        verify: true,
        inputs: "Paths of both conductors between the same two devices",
    },
    Rule {
        id: "EMC-11",
        title: "Plate bonding",
        level: Level::Fact,
        requirement: "Drives and filters sit on a bare, bonded surface: not on paint.",
        source: "Drive and filter makers' guides; not verified",
        verify: true,
        inputs: "`emc.finish` on the enclosure (`galvanised`, `bare`, `painted`), `emc.bonded` on the device",
    },
    Rule {
        id: "EMC-12",
        title: "Door and hinge crossings",
        level: Level::Fact,
        requirement: "A door that carries devices is bonded to the frame with a short strap; no drive or noisy device sits on the door; wires of classes that need separation do not cross the hinge in one bundle, and signal wires cross it shielded.",
        source: "Cabling practice; not verified (IEC 60204-1 and IEC 61000-4-2 context)",
        verify: true,
        inputs: "Devices on the door (the Surface of a device), `emc.door_bonded` on the enclosure, the wires between door devices and the plate",
    },
    Rule {
        id: "EMC-14",
        title: "Signal cables leaving the cabinet",
        level: Level::Fact,
        requirement: "Analog and fieldbus wiring that leaves the cabinet is shielded.",
        source: "Cabling practice; not verified",
        verify: true,
        inputs: "Wires with an end outside the enclosure, cable shields",
    },
    Rule {
        id: "EMC-17",
        title: "Sensitive device away from a drive",
        level: Level::Index,
        requirement: "A PLC or analog module keeps the planning distance from a drive or other noisy device.",
        source: "House value; not verified",
        verify: true,
        inputs: "Device positions on the plate",
    },
    Rule {
        id: "EMC-19",
        title: "Magnetic field at a sensitive device",
        level: Level::Estimate,
        requirement: "The low-frequency magnetic field of the drawn currents stays under the planning value where a PLC or analog module sits (Biot-Savart on the routed wires, order of magnitude).",
        source: "Yardstick: the power-frequency magnetic field immunity test levels (IEC 61000-4-8, 10 and 30 A/m); the planning value is a house value, levels not verified",
        verify: true,
        inputs: "Currents (`emc.current_a`, or the rated current of a device at an end), routed paths, sensitive devices",
    },
    Rule {
        id: "EMC-20",
        title: "Voltage induced in a sensitive run",
        level: Level::Estimate,
        requirement: "A signal wire beside current-carrying wires picks up less than the planning value, at the line frequency and on a current step (Faraday on the Biot-Savart flux through its loop).",
        source: "Faraday's law on the field model; the planning value is a house value, not verified",
        verify: true,
        inputs: "Currents, routed paths of aggressors and signal wires, go and return of a pair, twisting (`emc.twisted`)",
    },
    Rule {
        id: "EMC-21",
        title: "Motor cable capacitance to earth and leakage current",
        level: Level::Estimate,
        requirement: "The shielded motor cable's capacitance core to shield is worked out from its length and the maker's pF per metre (else a coaxial formula with assumed insulation), with the leakage current to earth at mains frequency that an RCD sees, and the charging current per kV/us of output edge. Warns above 15 mA, half of a 30 mA RCD.",
        source: "Coaxial capacitance 2 pi eps / ln(D/d) (textbook); I = 2 pi f C V; the half-of-30-mA yardstick is a common rule of thumb for RCD no-trip, not checked against the standard text; not a measurement",
        verify: true,
        inputs: "Motor cables with a shield, cable length set on the cable, maker capacitance per metre (cable property “emc.cable_pf_per_m”)",
    },
    Rule {
        id: "EMC-22",
        title: "Enclosure shell: lowest cavity resonance",
        level: Level::Estimate,
        requirement: "The empty box of the chosen enclosure resonates first (TM110 of a rectangular cavity, from its inside size) above the resonance limit when a drive or noisy device sits in it; a chosen enclosure with no inside size is flagged instead of being given a default.",
        source: "Closed form f = c / 2 * sqrt(1/a^2 + 1/b^2) for the two longest inside sides; the limit is a house value, not verified",
        verify: true,
        inputs: "The enclosure record (`encl.` properties of the structure: outside size, wall), drives and noisy devices",
    },
];

pub fn rule(id: &str) -> &'static Rule {
    RULES.iter().find(|r| r.id == id).expect("known rule")
}

struct Ctx<'a> {
    input: &'a Input,
    names: HashMap<u64, &'a str>,
    devices: HashMap<u64, &'a Device>,
    plates: HashMap<u64, &'a str>,
}

impl<'a> Ctx<'a> {
    fn run(&self, id: u64) -> String {
        self.names.get(&id).map_or_else(
            || format!("wire {id}"),
            // A bare wire number reads as a count in a sentence (walk PC2-24).
            |n| {
                if n.chars().all(|c| c.is_ascii_digit()) {
                    format!("wire {n}")
                } else {
                    (*n).to_owned()
                }
            },
        )
    }
    fn dev(&self, id: u64) -> String {
        self.devices
            .get(&id)
            .map_or_else(|| format!("device {id}"), |d| d.tag.clone())
    }
    /// "the motor cable -W3 of -T1", so two cables of one drive read apart.
    fn motor_cable(&self, cable: Option<u64>, drive: &str) -> String {
        match cable
            .and_then(|id| self.input.cables.iter().find(|c| c.id == id))
            .map(|c| c.tag.as_str())
            .filter(|t| !t.is_empty())
        {
            Some(tag) => format!("The motor cable {tag} of {drive}"),
            None => format!("The motor cable of {drive}"),
        }
    }
    fn plate(&self, id: u64) -> String {
        self.plates
            .get(&id)
            .map_or_else(|| "a plate".to_owned(), |p| (*p).to_owned())
    }
}

fn mm(v: f64) -> String {
    format!("{} mm", v.round() as i64)
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// Runs every rule.
pub fn analyse(input: &Input) -> Report {
    analyse_with_field(input, None)
}

/// Runs every rule, and with the currents of `field` also the magnetic field
/// rules EMC-19 and EMC-20.
pub fn analyse_with_field(input: &Input, field: Option<&crate::field::FieldSetup>) -> Report {
    let cx = Ctx {
        input,
        names: input.runs.iter().map(|r| (r.id, r.name.as_str())).collect(),
        devices: input.devices.iter().map(|d| (d.id, d)).collect(),
        plates: input
            .plates
            .iter()
            .map(|p| (p.id, p.tag.as_str()))
            .collect(),
    };
    let mut findings = Vec::new();
    let mut status: Vec<RuleStatus> = Vec::new();
    let note = |status: &mut Vec<RuleStatus>,
                rule: &'static str,
                found: usize,
                applies: bool,
                text: &str,
                missing: bool| {
        let (st, note) = if !applies {
            (Status::NotApplicable, text.to_owned())
        } else if missing {
            (Status::NotEvaluated, text.to_owned())
        } else if found > 0 {
            (Status::Finding, text.to_owned())
        } else {
            (Status::NoFinding, text.to_owned())
        };
        status.push(RuleStatus {
            rule,
            status: st,
            findings: found,
            note,
        });
    };

    let before = findings.len();
    let routed = input.runs.iter().filter(|r| r.path.len() >= 2).count();
    segregation(&cx, &mut findings);
    let seg1 = findings.iter().filter(|f| f.rule == "EMC-01").count();
    let seg2 = findings.iter().filter(|f| f.rule == "EMC-02").count();
    let classes: BTreeSet<EmcClass> = input.runs.iter().map(|r| r.class).collect();
    let mixed_classes = classes.iter().any(|a| {
        classes
            .iter()
            .any(|b| input.params.distance_mm(*a, *b) > 0.0)
    });
    let _ = before;
    note(
        &mut status,
        "EMC-01",
        seg1,
        mixed_classes,
        if routed == 0 {
            "No wire has a route on a plate yet: cable mixing was checked, duct sharing was not"
        } else {
            "Duct sharing and cable mixing"
        },
        false,
    );
    note(
        &mut status,
        "EMC-02",
        seg2,
        mixed_classes,
        if routed == 0 {
            "No wire has a route on a plate yet"
        } else {
            "Parallel stretches of different classes"
        },
        routed == 0 && mixed_classes,
    );

    let n = findings.len();
    motor_cables(&cx, &mut findings);
    let motor = input.runs.iter().any(|r| r.class == EmcClass::Motor);
    note(
        &mut status,
        "EMC-04",
        findings.len() - n,
        motor,
        "Motor wires and their cables",
        false,
    );

    let n = findings.len();
    let leak_missing = motor_cable_leakage(&cx, &mut findings);
    note(
        &mut status,
        "EMC-21",
        findings.len() - n,
        input
            .runs
            .iter()
            .any(|r| r.class == EmcClass::Motor && r.shield.is_some()),
        if leak_missing {
            "Some motor cables have no length stated (length on the cable)"
        } else {
            "Shielded motor cables with a stated length"
        },
        leak_missing && findings.len() == n,
    );

    let n = findings.len();
    pigtails(&cx, &mut findings);
    let shielded = input.runs.iter().any(|r| r.shield.is_some());
    let unknown_ends = input
        .runs
        .iter()
        .filter_map(|r| r.shield)
        .any(|s| s.a == Termination::Unknown || s.b == Termination::Unknown);
    note(
        &mut status,
        "EMC-05",
        findings.len() - n,
        shielded,
        if input.params.frequency_hz > BAND_HZ.1 {
            "No model above 30 MHz: the estimate is not given"
        } else if unknown_ends {
            "Some shield ends are not stated (emc.shield_a / emc.shield_b)"
        } else {
            "Shield ends"
        },
        (unknown_ends && findings.len() == n) || input.params.frequency_hz > BAND_HZ.1,
    );

    let n = findings.len();
    drive_filters(&cx, &mut findings);
    let drives = input.devices.iter().any(|d| d.role == Role::Drive);
    note(
        &mut status,
        "EMC-07",
        findings.len() - n,
        drives,
        "Drives and filters",
        false,
    );

    let n = findings.len();
    loops(&cx, &mut findings);
    note(
        &mut status,
        "EMC-09",
        findings.len() - n,
        routed > 0,
        "Go and return pairs between the same two devices",
        false,
    );

    let n = findings.len();
    bonding(&cx, &mut findings);
    let plate_unknown = input.devices.iter().any(|d| {
        matches!(d.role, Role::Drive | Role::Filter)
            && d.plate
                .is_some_and(|p| input.plates.iter().any(|q| q.id == p && q.finish.is_none()))
    });
    note(
        &mut status,
        "EMC-11",
        findings.len() - n,
        input
            .devices
            .iter()
            .any(|d| matches!(d.role, Role::Drive | Role::Filter)),
        if plate_unknown {
            "The plate finish is not stated (emc.finish)"
        } else {
            "Plate finish under drives and filters"
        },
        plate_unknown && findings.len() == n,
    );

    let n = findings.len();
    door(&cx, &mut findings);
    note(
        &mut status,
        "EMC-12",
        findings.len() - n,
        input.devices.iter().any(|d| d.on_door),
        "Devices on the door and the wires across the hinge",
        false,
    );

    let n = findings.len();
    leaving(&cx, &mut findings);
    note(
        &mut status,
        "EMC-14",
        findings.len() - n,
        input.runs.iter().any(|r| r.leaves_cabinet),
        "Wires leaving the cabinet",
        false,
    );

    let n = findings.len();
    sensitive(&cx, &mut findings);
    note(
        &mut status,
        "EMC-17",
        findings.len() - n,
        input.devices.iter().any(|d| d.role == Role::Sensitive),
        "Sensitive devices against drives",
        false,
    );

    let n = findings.len();
    shell(&cx, &mut findings);
    note(
        &mut status,
        "EMC-22",
        findings.len() - n,
        input.plates.iter().any(|p| p.shell.is_some()),
        "Lowest cavity resonance of the chosen enclosure",
        false,
    );

    let mut field_summary = None;
    if let Some(setup) = field {
        let outcome = crate::field::evaluate(input, setup);
        findings.extend(outcome.findings);
        status.extend(outcome.status);
        field_summary = Some(outcome.summary);
    } else {
        for rule in ["EMC-19", "EMC-20"] {
            status.push(RuleStatus {
                rule,
                status: Status::NotEvaluated,
                findings: 0,
                note: "No currents were handed to the engine".to_owned(),
            });
        }
    }

    // A fixed order: the worst first, then by rule and subject.
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then(
                b.points
                    .iter()
                    .map(|p| p.1)
                    .max()
                    .cmp(&a.points.iter().map(|p| p.1).max()),
            )
            .then(a.rule.cmp(b.rule))
            .then(a.subjects.cmp(&b.subjects))
    });

    let mut report = Report {
        findings,
        rules: status,
        field: field_summary,
        ..Report::default()
    };
    scores(&cx, &mut report);
    report.assumptions = assumptions(input);
    if let Some(setup) = field {
        report
            .assumptions
            .extend(crate::field::assumptions(input, setup));
    }
    report
}

fn assumptions(input: &Input) -> Vec<Assumption> {
    let p = &input.params;
    let a = |name: &'static str, property: &'static str, value: String| Assumption {
        name,
        value,
        user_set: p.user_set.contains(&property.trim_start_matches("emc.")),
        property,
    };
    let mut list = vec![
        a(
            "Shortest parallel stretch reported",
            "emc.min_parallel_mm",
            mm(p.min_parallel_mm),
        ),
        a(
            "Height of the wires above the plate (the plate carries the return)",
            "emc.wire_height_mm",
            mm(p.wire_height_mm),
        ),
        a(
            "Current step assumed in an aggressor",
            "emc.didt_a_per_us",
            format!("{} A/µs", p.didt_a_per_us),
        ),
        a(
            "Frequency of the shield pigtail impedance",
            "emc.frequency_hz",
            format!(
                "{} MHz (estimates hold up to {} MHz)",
                p.frequency_hz / 1.0e6,
                BAND_HZ.1 / 1.0e6
            ),
        ),
        a(
            "Largest loop between go and return",
            "emc.max_loop_cm2",
            format!("{} cm2", p.max_loop_cm2),
        ),
        a("Filter within", "emc.filter_max_mm", mm(p.filter_max_mm)),
        a(
            "Sensitive device away from a drive",
            "emc.sensitive_min_mm",
            mm(p.sensitive_min_mm),
        ),
        a(
            "Longest shield pigtail",
            "emc.pigtail_max_mm",
            mm(p.pigtail_max_mm),
        ),
    ];
    // Fixed in the program, so no property to set.
    list.push(Assumption {
        name: "Distance counted across a duct divider (metal wall, not measured)",
        value: mm(DIVIDER_ASSUMED_DISTANCE_MM),
        user_set: false,
        property: "",
    });
    list
}

// ---- EMC-01 and EMC-02 -----------------------------------------------------

fn victim_first(a: &Run, b: &Run) -> (usize, usize) {
    // Returns indices (aggressor, victim) into [a, b].
    if a.class.aggression() >= b.class.aggression() {
        (0, 1)
    } else {
        (1, 0)
    }
}

/// Assumed spacing across a duct divider: the metal wall counts as this much
/// separation, not a measured distance (reported as an assumption).
const DIVIDER_ASSUMED_DISTANCE_MM: f64 = 50.0;

fn shield_factor(r: &Run, pigtail_max_mm: f64) -> f64 {
    let s = r.shield.map_or(1.0, |s| s.factor(pigtail_max_mm));
    if r.twisted { s * 0.8 } else { s }
}

fn segregation(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let input = cx.input;
    let p = &input.params;

    // Runs sharing a cable.
    let mut by_cable: BTreeMap<u64, Vec<&Run>> = BTreeMap::new();
    for r in &input.runs {
        if let Some(c) = r.cable {
            by_cable.entry(c).or_default().push(r);
        }
    }
    for (cable, runs) in &by_cable {
        let mut worst: Option<(f64, &Run, &Run)> = None;
        for (i, a) in runs.iter().enumerate() {
            for b in &runs[i + 1..] {
                let need = p.distance_mm(a.class, b.class);
                if a.class != b.class && need > 0.0 && worst.is_none_or(|w| need > w.0) {
                    worst = Some((need, a, b));
                }
            }
        }
        let Some((_, a, b)) = worst else { continue };
        let (ia, iv) = victim_first(a, b);
        let pair = [a, b];
        let (agg, vic) = (pair[ia], pair[iv]);
        let safety = (agg.class.is_aggressor() && vic.class == EmcClass::Safety)
            || (vic.class.is_aggressor() && agg.class == EmcClass::Safety);
        let w = (agg.class.aggression() * vic.class.sensitivity()).sqrt();
        let pts = (60.0 + 40.0 * w).round() as u32;
        out.push(Finding {
            rule: "EMC-01",
            level: Level::Fact,
            severity: if safety { Severity::Error } else { Severity::Warning },
            subjects: vec![Subject::Cable(*cable), Subject::Run(vic.id), Subject::Run(agg.id)],
            points: vec![(Subject::Run(vic.id), pts), (Subject::Run(agg.id), pts / 2)],
            message: format!(
                "{} ({}) and {} ({}) share one cable: classes that need {} between them cannot be in the same sheath.",
                cx.run(vic.id),
                vic.class.label(),
                cx.run(agg.id),
                agg.class.label(),
                mm(p.distance_mm(a.class, b.class))
            ),
            metrics: Vec::new(),
            fixes: vec![Fix::SeparateRuns { a: agg.id, b: vic.id, to_mm: p.distance_mm(a.class, b.class) }],
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: None,
        });
    }

    // Parallel stretches on the plate.
    let mut by_plate: BTreeMap<u64, Vec<&Run>> = BTreeMap::new();
    for r in input.runs.iter().filter(|r| r.path.len() >= 2) {
        if let Some(pl) = r.plate {
            by_plate.entry(pl).or_default().push(r);
        }
    }
    for (plate, runs) in by_plate {
        let cache: Vec<Vec<Piece>> = runs
            .iter()
            .map(|r| geometry::pieces(r, &input.ducts))
            .collect();
        for i in 0..runs.len() {
            for j in i + 1..runs.len() {
                let (a, b) = (runs[i], runs[j]);
                if a.class == b.class || (a.cable.is_some() && a.cable == b.cable) {
                    continue;
                }
                let base = p.distance_mm(a.class, b.class);
                if base <= 0.0 {
                    continue;
                }
                let need =
                    base * shield_factor(a, p.pigtail_max_mm) * shield_factor(b, p.pigtail_max_mm);
                let stretches = geometry::parallel(&cache[i], &cache[j], &input.ducts, need);
                let mut duct: Vec<geometry::Stretch> = Vec::new();
                let mut near: Vec<geometry::Stretch> = Vec::new();
                for mut s in stretches {
                    if s.divider {
                        s.distance_mm = DIVIDER_ASSUMED_DISTANCE_MM;
                    }
                    if s.distance_mm >= need {
                        continue;
                    }
                    if s.duct.is_some() && !s.divider {
                        duct.push(s);
                    } else {
                        near.push(s);
                    }
                }
                for (group, rule_id) in [(duct, "EMC-01"), (near, "EMC-02")] {
                    let length: f64 = group.iter().map(|s| s.length_mm).sum();
                    if group.is_empty() || length < p.min_parallel_mm {
                        continue;
                    }
                    let mean_d = group
                        .iter()
                        .map(|s| s.distance_mm * s.length_mm)
                        .sum::<f64>()
                        / length;
                    let min_d = group.iter().map(|s| s.distance_mm).fold(f64::MAX, f64::min);
                    let (ia, iv) = victim_first(a, b);
                    let pair = [a, b];
                    let (agg, vic) = (pair[ia], pair[iv]);
                    let w = (agg.class.aggression() * vic.class.sensitivity()).sqrt();
                    let s_short = clamp01((need - mean_d) / need);
                    let lf = clamp01(length / 1000.0);
                    let pts =
                        (100.0 * w * (0.25 + 0.75 * s_short) * (0.3 + 0.7 * lf)).round() as u32;
                    if pts == 0 {
                        continue;
                    }
                    let mut band_hz = None;
                    let mut metrics = vec![
                        Metric {
                            label: "Parallel length",
                            value: mm(length),
                            level: Level::Index,
                        },
                        Metric {
                            label: "Closest distance",
                            value: mm(min_d),
                            level: Level::Index,
                        },
                        Metric {
                            label: "Planning distance",
                            value: mm(need),
                            level: Level::Index,
                        },
                    ];
                    // Level 2: induced voltage into the victim over the stretch.
                    if agg.class.is_aggressor() {
                        let volts: f64 = group
                            .iter()
                            .map(|s| {
                                geometry::mutual_per_m(
                                    p.wire_height_mm,
                                    s.centre_mm,
                                    vic.diameter_mm.max(agg.diameter_mm),
                                ) * (s.length_mm / 1000.0)
                                    * p.didt_a_per_us
                                    * 1.0e6
                            })
                            .sum();
                        metrics.push(Metric {
                            label: "Induced voltage",
                            value: format!(
                                "about {volts:.1} V (wire height and {} A/µs assumed; order of magnitude only, not measured)",
                                p.didt_a_per_us
                            ),
                            level: Level::Estimate,
                        });
                        band_hz = Some(BAND_HZ);
                    }
                    let ribbons: Vec<Ribbon> = group
                        .iter()
                        .map(|s| Ribbon {
                            a: s.on_a,
                            b: s.on_b,
                            length_mm: s.length_mm,
                            distance_mm: s.distance_mm,
                        })
                        .collect();
                    let in_duct = group.first().and_then(|s| s.duct);
                    let message = match (rule_id, in_duct) {
                        ("EMC-01", Some(_)) => format!(
                            "{} ({}) runs in the same duct as {} ({}) for {}: these classes need {} between them.",
                            cx.run(vic.id),
                            vic.class.label(),
                            cx.run(agg.id),
                            agg.class.label(),
                            mm(length),
                            mm(need)
                        ),
                        _ => format!(
                            "{} ({}) runs parallel to {} ({}) for {} at {} (mean {}); the planning distance is {}.",
                            cx.run(vic.id),
                            vic.class.label(),
                            cx.run(agg.id),
                            agg.class.label(),
                            mm(length),
                            mm(min_d),
                            mm(mean_d),
                            mm(need)
                        ),
                    };
                    let mut fixes = vec![Fix::SeparateRuns {
                        a: agg.id,
                        b: vic.id,
                        to_mm: need.ceil(),
                    }];
                    if let (Some(d), "EMC-01") = (in_duct, rule_id) {
                        fixes.push(Fix::AvoidDuct {
                            wire: vic.id,
                            duct: d,
                        });
                    }
                    fixes.push(Fix::KeepClear {
                        wire: vic.id,
                        other: agg.id,
                        to_mm: need.ceil(),
                    });
                    if let (Some(c), None) = (vic.cable, vic.shield) {
                        fixes.push(Fix::AddShield { cable: c });
                    }
                    for r in [vic, agg] {
                        if r.origin == Origin::Guessed {
                            fixes.push(Fix::DeclareClass {
                                wire: r.id,
                                class: r.class,
                            });
                        }
                    }
                    let spot = group.first().map(|_| plate);
                    out.push(Finding {
                        rule: rule_id,
                        level: rule(rule_id).level,
                        severity: if pts >= 25 {
                            Severity::Warning
                        } else {
                            Severity::Info
                        },
                        subjects: vec![Subject::Run(vic.id), Subject::Run(agg.id)],
                        points: vec![(Subject::Run(vic.id), pts), (Subject::Run(agg.id), pts / 2)],
                        message,
                        metrics,
                        fixes,
                        at: spot.and_then(|pl| vic.path.first().map(|p| (pl, *p))),
                        ribbons,
                        loop_polygon: Vec::new(),
                        band_hz,
                    });
                }
            }
        }
    }
}

// ---- EMC-04 ----------------------------------------------------------------

fn motor_cables(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let mut done: BTreeSet<(u8, u64)> = BTreeSet::new();
    for r in cx.input.runs.iter().filter(|r| r.class == EmcClass::Motor) {
        let key = match (r.cable, r.drive) {
            (Some(c), _) => (0, c),
            (None, Some(d)) => (1, d),
            (None, None) => (2, r.id),
        };
        if !done.insert(key) {
            continue;
        }
        let drive = r.drive.map_or_else(|| "a drive".to_owned(), |d| cx.dev(d));
        let subject = r.cable.map_or(Subject::Run(r.id), Subject::Cable);
        let mut subjects = vec![subject];
        if let Some(d) = r.drive {
            subjects.push(Subject::Device(d));
        }
        match (r.cable, r.shield) {
            (_, None) => {
                let mut fixes = Vec::new();
                if let Some(c) = r.cable {
                    fixes.push(Fix::AddShield { cable: c });
                }
                out.push(Finding {
                    rule: "EMC-04",
                    level: Level::Fact,
                    severity: Severity::Warning,
                    subjects,
                    points: vec![(Subject::Run(r.id), 50)],
                    message: if r.cable.is_some() {
                        format!("{} has no shield: its steep edges leave the cabinet as noise.", cx.motor_cable(r.cable, &drive))
                    } else {
                        format!("The motor wires of {drive} are single wires, not a shielded cable: put them in a shielded motor cable.")
                    },
                    metrics: Vec::new(),
                    fixes,
                    at: None,
                    ribbons: Vec::new(),
                    loop_polygon: Vec::new(),
                    band_hz: None,
                });
            }
            (Some(c), Some(s)) if !s.is_full() => {
                let open = matches!(s.a, Termination::Open) || matches!(s.b, Termination::Open);
                let pig = matches!(s.a, Termination::Pigtail(_))
                    || matches!(s.b, Termination::Pigtail(_));
                let unknown =
                    matches!(s.a, Termination::Unknown) || matches!(s.b, Termination::Unknown);
                let (sev, pts, why) = if open {
                    (Severity::Warning, 35, "a shield end is not connected")
                } else if pig {
                    (
                        Severity::Warning,
                        25,
                        "a shield end is a pigtail, not all round",
                    )
                } else if unknown {
                    (Severity::Info, 10, "the shield ends are not stated")
                } else {
                    (
                        Severity::Warning,
                        25,
                        "the shield is not bonded all round at both ends",
                    )
                };
                out.push(Finding {
                    rule: "EMC-04",
                    level: Level::Fact,
                    severity: sev,
                    subjects,
                    points: vec![(Subject::Run(r.id), pts)],
                    message: format!("{}: {why}. A shield only works carrying current, from drive to motor frame.", cx.motor_cable(Some(c), &drive)),
                    metrics: Vec::new(),
                    fixes: vec![Fix::Terminate360 { cable: c }],
                    at: None,
                    ribbons: Vec::new(),
                    loop_polygon: Vec::new(),
                    band_hz: None,
                });
            }
            _ => {}
        }
    }
}

// ---- EMC-21 ----------------------------------------------------------------

/// Phase-to-earth voltage assumed for the leakage current (V rms): a 400 V
/// three-phase supply.
pub const LEAK_PHASE_V: f64 = 230.0;
/// Frequency of the leakage current (Hz): the output fundamental is not
/// known here, mains frequency is what an RCD on the supply side sees.
pub const LEAK_HZ: f64 = 50.0;
/// Leakage above this (mA) is a warning: half of the 30 mA RCD rating.
pub const LEAK_WARN_MA: f64 = 15.0;
/// Core-to-shield ratio D/d and relative permittivity assumed for a motor
/// cable when the maker's pF per metre is not stated (PVC or XLPE insulation
/// of a typical power core).
pub const ASSUMED_D_OVER_D: f64 = 2.2;
pub const ASSUMED_EPS_R: f64 = 3.0;

/// Returns true when a shielded motor cable has no stated length.
fn motor_cable_leakage(cx: &Ctx<'_>, out: &mut Vec<Finding>) -> bool {
    let mut missing = false;
    let mut done: BTreeSet<u64> = BTreeSet::new();
    for r in cx.input.runs.iter().filter(|r| r.class == EmcClass::Motor) {
        let (Some(c), Some(_)) = (r.cable, r.shield) else {
            continue;
        };
        if !done.insert(c) {
            continue;
        }
        let data = cx.input.cables.iter().find(|d| d.id == c);
        let Some(len_m) = data.and_then(|d| d.length_m) else {
            missing = true;
            continue;
        };
        let cores = cx
            .input
            .runs
            .iter()
            .filter(|x| x.cable == Some(c) && x.class == EmcClass::Motor)
            .count()
            .max(1) as f64;
        let (per_m, from_maker) = match data.and_then(|d| d.core_shield_pf_per_m) {
            Some(v) => (v, true),
            None => (
                geometry::coax_pf_per_m(ASSUMED_D_OVER_D, ASSUMED_EPS_R),
                false,
            ),
        };
        let total_pf = per_m * len_m * cores;
        let ma = geometry::leakage_ma(total_pf, LEAK_PHASE_V, LEAK_HZ);
        let pulse = geometry::charging_current_a(total_pf, 1.0);
        let source = if from_maker {
            "maker data"
        } else {
            "assumed D/d 2.2, eps 3"
        };
        let warn = ma > LEAK_WARN_MA;
        out.push(Finding {
            rule: "EMC-21",
            level: Level::Estimate,
            severity: if warn { Severity::Warning } else { Severity::Info },
            subjects: vec![Subject::Cable(c), Subject::Run(r.id)],
            points: vec![(Subject::Run(r.id), if warn { 20 } else { 5 })],
            message: format!(
                "The shielded motor cable of {} ({len_m:.0} m, {cores:.0} {}) has about {:.1} nF to earth ({source}): {ma:.1} mA leakage at {LEAK_HZ:.0} Hz and {LEAK_PHASE_V:.0} V{}.",
                cx.run(r.id),
                if cores > 1.5 { "cores" } else { "core" },
                total_pf / 1000.0,
                if warn {
                    ", over half of what a 30 mA RCD tolerates: use a drive-rated RCD (type B) or a shorter cable"
                } else {
                    ""
                }
            ),
            metrics: vec![
                Metric { label: "Capacitance per core", value: format!("{per_m:.0} pF/m ({source})"), level: if from_maker { Level::Fact } else { Level::Estimate } },
                Metric { label: "Capacitance, all cores", value: format!("{:.2} nF", total_pf / 1000.0), level: Level::Estimate },
                Metric { label: "Leakage to earth", value: format!("{ma:.1} mA at {LEAK_HZ:.0} Hz, {LEAK_PHASE_V:.0} V"), level: Level::Estimate },
                Metric { label: "Charging current per kV/us", value: format!("{pulse:.1} A"), level: Level::Estimate },
            ],
            fixes: Vec::new(),
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: None,
        });
    }
    missing
}

// ---- EMC-05 ----------------------------------------------------------------

fn pigtails(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let p = &cx.input.params;
    if p.frequency_hz > BAND_HZ.1 {
        return; // No number outside the band.
    }
    let mut done: BTreeSet<u64> = BTreeSet::new();
    for r in cx.input.runs.iter() {
        let (Some(shield), Some(cable)) = (r.shield, r.cable) else {
            continue;
        };
        if !done.insert(cable) {
            continue;
        }
        for (end, t) in [("first", shield.a), ("second", shield.b)] {
            let Termination::Pigtail(len) = t else {
                continue;
            };
            if len <= p.pigtail_max_mm {
                continue;
            }
            let z = geometry::pigtail_ohm(len, p.frequency_hz);
            out.push(Finding {
                rule: "EMC-05",
                level: Level::Estimate,
                severity: Severity::Warning,
                subjects: vec![Subject::Cable(cable), Subject::Run(r.id)],
                points: vec![(Subject::Run(r.id), (15.0 + (len / p.pigtail_max_mm).min(4.0) * 5.0).round() as u32)],
                message: format!(
                    "The shield of the cable of {} ends in a {} pigtail at its {end} end: about {} nH, {z:.1} ohm at {} MHz, so most of the shield is lost there.",
                    cx.run(r.id),
                    mm(len),
                    geometry::pigtail_nh(len).round() as i64,
                    p.frequency_hz / 1.0e6
                ),
                metrics: vec![
                    Metric { label: "Pigtail", value: mm(len), level: Level::Index },
                    Metric { label: "Impedance (estimate)", value: format!("{z:.1} ohm at {} MHz, computed from a {} mm wire", p.frequency_hz / 1.0e6, geometry::PIGTAIL_WIRE_MM), level: Level::Estimate },
                ],
                fixes: vec![Fix::Terminate360 { cable }, Fix::ShortenPigtail { cable, to_mm: p.pigtail_max_mm }],
                at: None,
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: Some(BAND_HZ),
            });
        }
    }
}

// ---- EMC-07 ----------------------------------------------------------------

fn drive_filters(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let p = &cx.input.params;
    for d in cx.input.devices.iter().filter(|d| d.role == Role::Drive) {
        if d.filter == FilterState::Built || d.filter == FilterState::Declared {
            continue;
        }
        let listed: Vec<&Device> = cx
            .input
            .devices
            .iter()
            .filter(|f| {
                f.role == Role::Filter
                    && (f.filter_for.as_deref() == Some(d.tag.as_str())
                        || (f.filter_for.is_none() && f.plate == d.plate))
            })
            .collect();
        // Only a filter that is wired into the circuit filters anything.
        let filters: Vec<&Device> = listed.iter().copied().filter(|f| f.wired).collect();
        if filters.is_empty() && !listed.is_empty() {
            let names: Vec<String> = listed.iter().map(|f| cx.dev(f.id)).collect();
            out.push(Finding {
                rule: "EMC-07",
                level: Level::Fact,
                severity: Severity::Warning,
                // The drive only, as for "no filter": the preview then shows
                // the same finding staying, not one cleared and one brought.
                subjects: vec![Subject::Device(d.id)],
                points: vec![(Subject::Device(d.id), 30)],
                message: format!(
                    "{} has a filter in the device list ({}) but it is not drawn and wired: draw it on a page and wire it in series between the supply and the drive. Until then nothing is filtered.",
                    cx.dev(d.id),
                    names.join(", ")
                ),
                metrics: Vec::new(),
                fixes: Vec::new(),
                at: d.plate.zip(d.rect).map(|(pl, r)| (pl, (r.0, r.1))),
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: None,
            });
            continue;
        }
        if filters.is_empty() {
            out.push(Finding {
                rule: "EMC-07",
                level: Level::Fact,
                severity: Severity::Warning,
                subjects: vec![Subject::Device(d.id)],
                points: vec![(Subject::Device(d.id), 30)],
                message: format!(
                    "{} has no mains filter. If its part has one built in, say so (emc.filter = built-in).",
                    cx.dev(d.id)
                ),
                metrics: Vec::new(),
                fixes: vec![Fix::AddFilter { drive: d.id }],
                at: d.plate.zip(d.rect).map(|(pl, r)| (pl, (r.0, r.1))),
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: None,
            });
            continue;
        }
        let best = filters
            .iter()
            .filter_map(|f| Some((f, geometry::gap_mm(d.rect?, f.rect?))))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((f, gap)) = best
            && gap > p.filter_max_mm
        {
            out.push(Finding {
                rule: "EMC-07",
                level: Level::Index,
                severity: Severity::Warning,
                subjects: vec![Subject::Device(d.id), Subject::Device(f.id)],
                points: vec![(Subject::Device(d.id), 20), (Subject::Device(f.id), 10)],
                message: format!(
                    "The filter {} sits {} from {}: the unfiltered wire between them radiates; keep it under {}.",
                    cx.dev(f.id),
                    mm(gap),
                    cx.dev(d.id),
                    mm(p.filter_max_mm)
                ),
                metrics: vec![Metric { label: "Filter to drive", value: mm(gap), level: Level::Index }],
                fixes: vec![Fix::MoveCloser { device: f.id, to: d.id, max_mm: p.filter_max_mm }],
                at: d.plate.zip(f.rect).map(|(pl, r)| (pl, (r.0, r.1))),
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: None,
            });
        }
    }
}

// ---- EMC-09 ----------------------------------------------------------------

fn loops(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let p = &cx.input.params;
    let mut groups: BTreeMap<(EmcClass, u64, u64), Vec<&Run>> = BTreeMap::new();
    for r in cx.input.runs.iter().filter(|r| r.path.len() >= 2) {
        if !matches!(
            r.class,
            EmcClass::Control | EmcClass::Analog | EmcClass::Fieldbus | EmcClass::Safety
        ) {
            continue;
        }
        let (Some(a), Some(b)) = (r.from, r.to) else {
            continue;
        };
        if a == b {
            continue;
        }
        groups
            .entry((r.class, a.min(b), a.max(b)))
            .or_default()
            .push(r);
    }
    for ((class, ..), runs) in groups {
        let [a, b] = runs[..] else { continue };
        if a.plate != b.plate || (a.cable.is_some() && a.cable == b.cable) {
            continue;
        }
        let area = geometry::loop_area_cm2(&a.path, &b.path);
        if area <= p.max_loop_cm2 {
            continue;
        }
        let pts = (40.0 * (area / (2.0 * p.max_loop_cm2)).min(1.0))
            .round()
            .max(10.0) as u32;
        out.push(Finding {
            rule: "EMC-09",
            level: Level::Index,
            severity: Severity::Warning,
            subjects: vec![Subject::Run(a.id), Subject::Run(b.id)],
            points: vec![(Subject::Run(a.id), pts), (Subject::Run(b.id), pts)],
            message: format!(
                "{} and {} ({}) enclose {area:.0} cm2 between their two ends: the loop picks up and radiates; run go and return together or in one twisted cable (limit {:.0} cm2).",
                cx.run(a.id),
                cx.run(b.id),
                class.label(),
                p.max_loop_cm2
            ),
            metrics: vec![Metric { label: "Loop area", value: format!("{area:.0} cm2"), level: Level::Index }],
            fixes: vec![Fix::SeparateRuns { a: a.id, b: b.id, to_mm: 0.0 }],
            at: a.plate.zip(a.path.first().copied()),
            ribbons: Vec::new(),
            loop_polygon: loop_polygon(&a.path, &b.path),
            band_hz: None,
        });
    }
}

fn loop_polygon(go: &[P], back: &[P]) -> Vec<P> {
    let d = |p: P, q: P| ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
    let (Some(g0), Some(g1), Some(b0), Some(b1)) =
        (go.first(), go.last(), back.first(), back.last())
    else {
        return Vec::new();
    };
    let flip = d(*g0, *b0) + d(*g1, *b1) > d(*g0, *b1) + d(*g1, *b0);
    let mut poly = go.to_vec();
    if flip {
        poly.extend(back.iter().copied());
    } else {
        poly.extend(back.iter().rev().copied());
    }
    poly
}

// ---- EMC-11 ----------------------------------------------------------------

fn bonding(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    for d in cx
        .input
        .devices
        .iter()
        .filter(|d| matches!(d.role, Role::Drive | Role::Filter))
    {
        let Some(plate) = d.plate else { continue };
        let finish = cx
            .input
            .plates
            .iter()
            .find(|p| p.id == plate)
            .and_then(|p| p.finish);
        let painted = finish == Some(Finish::Painted);
        if painted || d.bonded == Some(false) {
            out.push(Finding {
                rule: "EMC-11",
                level: Level::Fact,
                severity: Severity::Warning,
                subjects: vec![Subject::Device(d.id), Subject::Plate(plate)],
                points: vec![(Subject::Device(d.id), 40), (Subject::Plate(plate), 20)],
                message: if painted {
                    format!("{} sits on a painted plate ({}): the case does not bond to it at high frequency; scrape the mounting area bare or use a galvanised plate.", cx.dev(d.id), cx.plate(plate))
                } else {
                    format!("{} is stated as not bonded to the plate: a filter or drive case must make metal contact over its area.", cx.dev(d.id))
                },
                metrics: Vec::new(),
                fixes: {
                    let mut fixes = Vec::new();
                    if painted {
                        fixes.push(Fix::BarePlate { plate });
                    }
                    if d.bonded == Some(false) {
                        fixes.push(Fix::BondDevice { device: d.id });
                    }
                    fixes
                },
                at: d.rect.map(|r| (plate, (r.0, r.1))),
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: None,
            });
        }
    }
}

// ---- EMC-22 ----------------------------------------------------------------

/// The speed of light, m/s.
const C0: f64 = 299_792_458.0;
/// A resonance below this is flagged when a drive or noisy device is in the
/// box (house value: drive edges carry energy up to about this frequency).
pub const CAVITY_LIMIT_HZ: f64 = 300.0e6;

/// Lowest resonance of an empty rectangular box with inside sides in mm: the
/// TM110 mode over the two longest sides. Devices and wiring lower it.
pub fn lowest_cavity_hz(inside: (f64, f64, f64)) -> f64 {
    let mut s = [inside.0, inside.1, inside.2];
    s.sort_by(|a, b| b.total_cmp(a));
    let (a, b) = (s[0] / 1000.0, s[1] / 1000.0);
    C0 / 2.0 * (1.0 / (a * a) + 1.0 / (b * b)).sqrt()
}

fn shell(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    for plate in cx.input.plates.iter() {
        let Some(shell) = &plate.shell else { continue };
        let sources = cx
            .input
            .devices
            .iter()
            .filter(|d| d.plate == Some(plate.id) && matches!(d.role, Role::Drive | Role::Noisy))
            .count();
        if sources == 0 {
            continue;
        }
        let notice = shell.notice.map_or_else(String::new, |n| format!(" {n}"));
        let (message, severity, metrics) = match &shell.inside {
            Err(why) => (
                format!(
                    "{} ({}) has no usable inside size, so its shielding was not estimated. {why}",
                    cx.plate(plate.id),
                    shell.article
                ) + &notice,
                Severity::Warning,
                Vec::new(),
            ),
            Ok(inside) => {
                let f = lowest_cavity_hz(*inside);
                if f >= CAVITY_LIMIT_HZ {
                    continue;
                }
                (
                    format!(
                        "The empty box of {} resonates first at about {:.0} MHz ({:.0} x {:.0} x {:.0} mm inside, {}): drive edges carry energy there; devices and wiring lower it further. Keep the door and plate bonded and the seams short, and check by measurement.{}",
                        cx.plate(plate.id),
                        f / 1.0e6,
                        inside.0,
                        inside.1,
                        inside.2,
                        shell.source,
                        notice
                    ),
                    Severity::Info,
                    vec![Metric {
                        label: "Lowest cavity resonance",
                        value: format!("{:.0} MHz", f / 1.0e6),
                        level: Level::Estimate,
                    }],
                )
            }
        };
        out.push(Finding {
            rule: "EMC-22",
            level: Level::Estimate,
            severity,
            subjects: vec![Subject::Plate(plate.id)],
            points: vec![(Subject::Plate(plate.id), 10)],
            message,
            metrics,
            fixes: Vec::new(),
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: Some((CAVITY_LIMIT_HZ / 10.0, 1.0e9)),
        });
    }
}

// ---- EMC-12 ----------------------------------------------------------------

/// Classes that need separation, judged per hinge loop and between loops. A wire that is in no
/// loop (the door has none, or it was not routed through one) is judged with the others like it,
/// as one bundle.
fn hinge_loops(cx: &Ctx<'_>, plate: u64, crossing: &[&crate::input::Run], out: &mut Vec<Finding>) {
    let loops: Vec<&crate::input::HingeLoop> =
        cx.input.loops.iter().filter(|l| l.plate == plate).collect();
    let mut groups: Vec<(Option<usize>, Vec<&crate::input::Run>)> = Vec::new();
    for r in crossing {
        let at = loops.iter().position(|l| l.wires.contains(&r.id));
        match groups.iter_mut().find(|(g, _)| *g == at) {
            Some((_, runs)) => runs.push(r),
            None => groups.push((at, vec![r])),
        }
    }
    groups.sort_by_key(|(g, _)| *g);
    let classes = |runs: &[&crate::input::Run]| -> BTreeSet<EmcClass> {
        runs.iter().map(|r| r.class).collect()
    };
    let finding = |message: String, runs: Vec<&crate::input::Run>, fix: Option<EmcClass>| {
        let mut subjects: Vec<Subject> = runs.iter().map(|r| Subject::Run(r.id)).collect();
        subjects.push(Subject::Plate(plate));
        Finding {
            rule: "EMC-12",
            level: Level::Fact,
            severity: Severity::Warning,
            subjects,
            points: runs.iter().map(|r| (Subject::Run(r.id), 15)).collect(),
            message,
            metrics: Vec::new(),
            fixes: fix
                .map(|class| vec![Fix::AddHingeLoop { plate, class }])
                .unwrap_or_default(),
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: None,
        }
    };
    fn of<'a>(
        runs: &[&'a crate::input::Run],
        a: EmcClass,
        b: EmcClass,
    ) -> Vec<&'a crate::input::Run> {
        runs.iter()
            .copied()
            .filter(|r| r.class == a || r.class == b)
            .collect()
    }

    // Inside one loop.
    for (at, runs) in &groups {
        let here = classes(runs);
        for a in &here {
            for b in here.iter().filter(|b| *b > a) {
                let need = cx.input.params.distance_mm(*a, *b);
                if need <= 0.0 {
                    continue;
                }
                // The more easily disturbed class is the one to give its own loop.
                let moved = if b.sensitivity() >= a.sensitivity() {
                    *b
                } else {
                    *a
                };
                let loop_name = match at {
                    Some(i) if loops.len() > 1 => format!("the hinge loop {}", loops[*i].name),
                    _ => "the same hinge loop".to_owned(),
                };
                out.push(finding(
                    format!(
                        "{} and {} wires both cross the hinge of {} in {loop_name}, where the planning distance of {} mm may not be kept. Add a second hinge loop for the {} wires, or bring the signal wires to the door through a separate terminal block.",
                        a.label(),
                        b.label(),
                        cx.plate(plate),
                        need.round() as i64,
                        moved.label()
                    ),
                    of(runs, *a, *b),
                    (!loops.is_empty()).then_some(moved),
                ));
            }
        }
    }

    // Between two loops that lie against each other.
    for (i, (at, runs)) in groups.iter().enumerate() {
        for (other_at, other) in groups.iter().skip(i + 1) {
            let (Some(p), Some(q)) = (at, other_at) else {
                continue;
            };
            let gap = loops[*p].gap_mm(loops[*q]);
            let worst = classes(runs)
                .into_iter()
                .flat_map(|a| classes(other).into_iter().map(move |b| (a, b)))
                .map(|(a, b)| (cx.input.params.distance_mm(a, b), a, b))
                .filter(|(need, ..)| *need > gap)
                .max_by(|x, y| x.0.total_cmp(&y.0));
            let Some((need, a, b)) = worst else {
                continue;
            };
            let both: Vec<&crate::input::Run> = runs
                .iter()
                .filter(|r| r.class == a)
                .chain(other.iter().filter(|r| r.class == b))
                .copied()
                .collect();
            out.push(finding(
                format!(
                    "The hinge loops {} and {} of {} are {} mm apart, and {} and {} wires need {} mm: move one of the openings.",
                    loops[*p].name,
                    loops[*q].name,
                    cx.plate(plate),
                    gap.round() as i64,
                    a.label(),
                    b.label(),
                    need.round() as i64
                ),
                both,
                None,
            ));
        }
    }
}

fn door(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    for plate in cx.input.plates.iter() {
        let on_door: Vec<&crate::input::Device> = cx
            .input
            .devices
            .iter()
            .filter(|d| d.on_door && d.plate == Some(plate.id))
            .collect();
        if on_door.is_empty() {
            continue;
        }
        let tags = on_door
            .iter()
            .map(|d| d.tag.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let find = |severity, message: String, subjects: Vec<Subject>, points, fixes| Finding {
            rule: "EMC-12",
            level: Level::Fact,
            severity,
            subjects,
            points,
            message,
            metrics: Vec::new(),
            fixes,
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: None,
        };

        // The strap between door and frame.
        if plate.door_bonded != Some(true) {
            let stated_not = plate.door_bonded == Some(false);
            out.push(find(
                if stated_not { Severity::Warning } else { Severity::Info },
                format!(
                    "The door of {} carries {} ({}) and {}: a short strap (flat braid) from door to frame gives shield and ESD currents a path that does not run through the hinge or the devices.",
                    cx.plate(plate.id),
                    if on_door.len() == 1 { "a device".to_owned() } else { format!("{} devices", on_door.len()) },
                    tags,
                    if stated_not { "is stated as not bonded" } else { "its bonding to the frame is not stated (emc.door_bonded)" },
                ),
                std::iter::once(Subject::Plate(plate.id))
                    .chain(on_door.iter().map(|d| Subject::Device(d.id)))
                    .collect(),
                vec![(Subject::Plate(plate.id), if stated_not { 25 } else { 5 })],
                vec![Fix::BondDoor { plate: plate.id }],
            ));
        }

        // Drives and noisy devices have fast edges: not on the door.
        for d in on_door
            .iter()
            .filter(|d| matches!(d.role, Role::Drive | Role::Noisy))
        {
            out.push(find(
                Severity::Warning,
                format!(
                    "{} ({}) sits on the door: its fast edges ride on the door and the hinge wires. Mount it on the plate and bring only the display or keypad to the door on a shielded cable.",
                    cx.dev(d.id),
                    if d.role == Role::Drive { "drive" } else { "noisy device" },
                ),
                vec![Subject::Device(d.id), Subject::Plate(plate.id)],
                vec![(Subject::Device(d.id), 30)],
                Vec::new(),
            ));
        }

        // The wires that cross the hinge.
        let door_ids: Vec<u64> = on_door.iter().map(|d| d.id).collect();
        let crossing: Vec<&crate::input::Run> = cx
            .input
            .runs
            .iter()
            .filter(|r| match (r.from, r.to) {
                // Exactly one end on the door: the wire goes over the hinge.
                // Door to door stays on the door. An end with no device (None)
                // is unknown, so the run is not counted: no finding is made
                // for a wire whose path is not known.
                (Some(a), Some(b)) => door_ids.contains(&a) != door_ids.contains(&b),
                _ => false,
            })
            .collect();
        hinge_loops(cx, plate.id, &crossing, out);
        let mut done: BTreeSet<(u8, u64)> = BTreeSet::new();
        for r in crossing
            .iter()
            .filter(|r| {
                matches!(
                    r.class,
                    EmcClass::Analog | EmcClass::Fieldbus | EmcClass::Safety
                )
            })
            .filter(|r| r.shield.is_none())
        {
            let key = r.cable.map_or((1, r.id), |c| (0, c));
            if !done.insert(key) {
                continue;
            }
            out.push(find(
                Severity::Info,
                format!(
                    "{} ({}) crosses the hinge of {} without a shield: use a shielded cable, bond the shield all round on the plate side, and leave a loop long enough that the door can open without pulling on the wire.",
                    cx.run(r.id),
                    r.class.label(),
                    cx.plate(plate.id)
                ),
                vec![r.cable.map_or(Subject::Run(r.id), Subject::Cable), Subject::Run(r.id)],
                vec![(Subject::Run(r.id), 10)],
                r.cable.map(|c| Fix::AddShield { cable: c }).into_iter().collect(),
            ));
        }
    }
}

// ---- EMC-14 ----------------------------------------------------------------

fn leaving(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let mut done: BTreeSet<(u8, u64)> = BTreeSet::new();
    for r in
        cx.input.runs.iter().filter(|r| {
            r.leaves_cabinet && matches!(r.class, EmcClass::Analog | EmcClass::Fieldbus)
        })
    {
        if r.shield.is_some() {
            continue;
        }
        let key = r.cable.map_or((1, r.id), |c| (0, c));
        if !done.insert(key) {
            continue;
        }
        out.push(Finding {
            rule: "EMC-14",
            level: Level::Fact,
            severity: Severity::Warning,
            subjects: vec![r.cable.map_or(Subject::Run(r.id), Subject::Cable), Subject::Run(r.id)],
            points: vec![(Subject::Run(r.id), 35)],
            message: format!("{} ({}) leaves the cabinet without a shield: it carries the field outside in and the cabinet's noise out.", cx.run(r.id), r.class.label()),
            metrics: Vec::new(),
            fixes: r.cable.map(|c| Fix::AddShield { cable: c }).into_iter().collect(),
            at: None,
            ribbons: Vec::new(),
            loop_polygon: Vec::new(),
            band_hz: None,
        });
    }
}

// ---- EMC-17 ----------------------------------------------------------------

fn sensitive(cx: &Ctx<'_>, out: &mut Vec<Finding>) {
    let p = &cx.input.params;
    for s in cx
        .input
        .devices
        .iter()
        .filter(|d| d.role == Role::Sensitive)
    {
        for n in cx
            .input
            .devices
            .iter()
            .filter(|d| matches!(d.role, Role::Drive | Role::Noisy))
        {
            if s.plate.is_none() || s.plate != n.plate {
                continue;
            }
            let (Some(a), Some(b)) = (s.rect, n.rect) else {
                continue;
            };
            let gap = geometry::gap_mm(a, b);
            if gap >= p.sensitive_min_mm {
                continue;
            }
            let pts = (30.0 + 20.0 * clamp01((p.sensitive_min_mm - gap) / p.sensitive_min_mm))
                .round() as u32;
            out.push(Finding {
                rule: "EMC-17",
                level: Level::Index,
                severity: Severity::Warning,
                subjects: vec![Subject::Device(s.id), Subject::Device(n.id)],
                points: vec![
                    (Subject::Device(s.id), pts),
                    (Subject::Device(n.id), pts / 2),
                ],
                message: format!(
                    "{} sits {} from {}: keep sensitive devices at least {} away from a drive.",
                    cx.dev(s.id),
                    mm(gap),
                    cx.dev(n.id),
                    mm(p.sensitive_min_mm)
                ),
                metrics: vec![Metric {
                    label: "Gap",
                    value: mm(gap),
                    level: Level::Index,
                }],
                fixes: vec![Fix::MoveAway {
                    device: s.id,
                    from: n.id,
                    min_mm: p.sensitive_min_mm,
                }],
                at: s.plate.map(|pl| (pl, (a.0, a.1))),
                ribbons: Vec::new(),
                loop_polygon: Vec::new(),
                band_hz: None,
            });
        }
    }
}

// ---- scores ----------------------------------------------------------------

fn scores(cx: &Ctx<'_>, report: &mut Report) {
    let mut by: BTreeMap<Subject, Vec<Reason>> = BTreeMap::new();
    for f in &report.findings {
        for (subject, pts) in &f.points {
            if *pts > 0 {
                by.entry(*subject).or_default().push(Reason {
                    rule: f.rule,
                    points: *pts,
                    text: f.message.clone(),
                });
            }
        }
    }
    let make = |subject: Subject, reasons: Vec<Reason>| {
        let sum: u32 = reasons.iter().map(|r| r.points).sum();
        let points = sum.min(100);
        Score {
            subject,
            points,
            band: Band::of(points),
            reasons,
        }
    };
    // Every run and device gets a score, so a clean one reads "No findings".
    let mut runs = Vec::new();
    for r in &cx.input.runs {
        let s = Subject::Run(r.id);
        runs.push(make(s, by.remove(&s).unwrap_or_default()));
    }
    let mut devices = Vec::new();
    for d in &cx.input.devices {
        if matches!(d.role, Role::Other) {
            continue;
        }
        let s = Subject::Device(d.id);
        devices.push(make(s, by.remove(&s).unwrap_or_default()));
    }
    let mut plates = Vec::new();
    for p in &cx.input.plates {
        let s = Subject::Plate(p.id);
        plates.push(make(s, by.remove(&s).unwrap_or_default()));
    }
    let mut nets: BTreeMap<u32, Score> = BTreeMap::new();
    for (r, sc) in cx.input.runs.iter().zip(&runs) {
        if let Some(n) = r.net {
            let e = nets.entry(n).or_insert_with(|| sc.clone());
            if sc.points > e.points {
                *e = sc.clone();
            }
        }
    }
    report.runs = runs;
    report.devices = devices;
    report.plates = plates;
    report.nets = nets.into_iter().collect();
}
