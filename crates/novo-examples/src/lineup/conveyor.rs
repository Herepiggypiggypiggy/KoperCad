//! The conveyor line generator of the Conveyor and packaging kit: a table of belts (length, width,
//! speed, load, incline, support) in, the five spec files of a complete project out.
//!
//! Every belt is sized with [`belt::size`] (or takes the motor size the person typed), gets a
//! motor protection breaker, a contactor, a frequency drive when it needs one, a screened or plain
//! motor cable and an end-of-belt photoelectric sensor. The control is relay logic: emergency stop,
//! line stop and start, and a start sequence from the discharge end (each belt starts a set time
//! after the belt it feeds is running, so it never loads a stopped belt). A belt that stops, by a
//! motor protection trip or by its sensor seeing the belt full, stops every belt upstream of it.
//!
//! The output is ordinary spec text, parsed and built by the same path as every shipped example
//! (`spec::Spec::parse`, `build::build_spec`). Illustrative: sizes and ratings are planning values
//! (estimate), not a verified design.

pub mod accumulation;
pub mod belt;
pub mod cell;
pub mod energy;
pub mod merge;
pub mod overview;
pub mod plan;
pub mod sorting;
pub mod transfer;
pub mod zones;

use super::field::{self, Pins};
use super::{
    Block, CabinetIntent, CableRow, Catalog, Draft, Lineup, LineupError, Part, PlcLink, SpecTexts,
    Starter, cat, hall, plc_page, power_column,
};
use belt::{BeltLoad, BeltSizing, Support, motor_current_a};

/// Most belts one line takes (one enclosure; longer lines are two lines).
pub const MAX_BELTS: usize = 12;
/// Belts per power page and per control page.
const PER_PAGE: usize = 3;
/// Sensors per sensor page.
const SENSORS_PER_PAGE: usize = 5;

/// One row of the belt table.
#[derive(Debug, Clone, PartialEq)]
pub struct BeltRow {
    pub name: String,
    pub length_m: f64,
    pub width_mm: f64,
    pub speed_m_s: f64,
    /// Load on the carrying strand in kg per metre.
    pub load_kg_per_m: f64,
    pub incline_deg: f64,
    /// `rollers` or `slider`.
    pub support: String,
    /// `auto`, `dol` or `drive`.
    pub drive: String,
    /// A motor size in kW from the catalogue; 0 or less lets the sizing choose.
    pub motor_kw: f64,
    /// An end-of-belt photoelectric sensor that stops the belt when it is full.
    pub sensor: bool,
    /// Motor cable length in m.
    pub cable_m: f64,
}

/// The supply side and the start sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct LineInput {
    pub id: String,
    pub name: String,
    /// The plant tag with its equals sign (`=CNV`).
    pub plant: String,
    pub short_circuit_ka: f64,
    /// Seconds between one belt running and the next belt upstream starting.
    pub start_delay_s: f64,
}

/// A belt after the sizing.
#[derive(Debug, Clone, PartialEq)]
pub struct Belt {
    pub name: String,
    pub motor_kw: f64,
    pub current_a: f64,
    pub starter: Starter,
    pub sensor: bool,
    pub cable_m: f64,
    /// The sizing steps; `None` when the person gave the motor size.
    pub sizing: Option<BeltSizing>,
}

/// A sized line, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct ConveyorLine {
    pub id: String,
    pub name: String,
    pub plant: String,
    pub short_circuit_ka: f64,
    pub start_delay_s: f64,
    /// Where a controller starts the line and reads it back; only a line of one belt has this.
    pub plc: PlcLink,
    /// Infeed first, discharge last.
    pub belts: Vec<Belt>,
}

/// The line and what was decided, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct FromBelts {
    pub line: ConveyorLine,
    /// Rated current of the incoming switch in A.
    pub incomer_a: f64,
    /// One line per belt (sizing) and the choices that were made for the person.
    pub notes: Vec<String>,
}

fn tag_ok(plant: &str) -> bool {
    plant.len() >= 2
        && plant.starts_with('=')
        && plant[1..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// The number in the tags of belt `n` (1 based): Q11, K11, M11 for the first, so the line's own
/// devices (Q10 control breaker, K10 line run relay) keep their numbers.
fn tag_no(n: usize) -> usize {
    10 + n
}

fn kw_text(kw: f64) -> String {
    format!("{kw}")
}

/// Turns the belt table into a sized line.
pub fn conveyor_from_rows(rows: &[BeltRow], input: &LineInput) -> Result<FromBelts, LineupError> {
    if !tag_ok(&input.plant) {
        return Err(LineupError(format!(
            "the plant tag {} must look like =PLANT (capitals and digits)",
            input.plant
        )));
    }
    if rows.is_empty() {
        return Err(LineupError("a line needs at least one belt".into()));
    }
    if rows.len() > MAX_BELTS {
        return Err(LineupError(format!(
            "{} belts is more than one control cabinet takes ({MAX_BELTS} at most): make two lines",
            rows.len()
        )));
    }
    if !(0.5..=30.0).contains(&input.start_delay_s) {
        return Err(LineupError(
            "the start delay is between 0.5 and 30 s (the range of the time relay)".into(),
        ));
    }
    let mut notes = Vec::new();
    let mut belts = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let at = format!("belt {} ({})", i + 1, r.name);
        if r.name.trim().is_empty() {
            return Err(LineupError(format!("belt {} has no name", i + 1)));
        }
        if !(r.cable_m.is_finite() && r.cable_m > 0.0) {
            return Err(LineupError(format!(
                "{at}: the motor cable length must be above 0 m"
            )));
        }
        let support = Support::parse(&r.support).ok_or_else(|| {
            LineupError(format!(
                "{at}: the support is rollers or slider, not {}",
                r.support
            ))
        })?;
        let load = BeltLoad {
            length_m: r.length_m,
            width_mm: r.width_mm,
            speed_m_s: r.speed_m_s,
            load_kg_per_m: r.load_kg_per_m,
            incline_deg: r.incline_deg,
            support,
        };
        let (motor_kw, given, sizing) = if r.motor_kw > 0.0 {
            if motor_current_a(r.motor_kw).is_none() {
                let sizes: Vec<String> = belt::MOTORS.iter().map(|(k, _)| kw_text(*k)).collect();
                return Err(LineupError(format!(
                    "{at}: no planning motor of {} kW (sizes: {} kW)",
                    r.motor_kw,
                    sizes.join(", ")
                )));
            }
            // The typed size is used, but only when it can carry the belt.
            let need = belt::demand(&load).map_err(|e| LineupError(format!("{at}: {e}")))?;
            if r.motor_kw + 1e-9 < need.required_kw {
                let largest = belt::MOTORS[belt::MOTORS.len() - 1].0;
                let advice = if r.motor_kw >= largest {
                    "Split the belt into sections or lighten it"
                } else {
                    "Type a larger motor, leave the motor empty, or lighten the belt"
                };
                return Err(LineupError(format!(
                    "{at}: a {} kW motor is too small: this belt needs about {:.1} kW to run and start (estimate). {advice}",
                    kw_text(r.motor_kw),
                    need.required_kw
                )));
            }
            (r.motor_kw, true, need)
        } else {
            let z = belt::size(&load).map_err(|e| LineupError(format!("{at}: {e}")))?;
            (z.motor_kw, false, z)
        };
        let starter = match r.drive.trim() {
            "dol" => Starter::Dol,
            "drive" => Starter::Drive,
            "" | "auto" => {
                if motor_kw > 4.0 {
                    Starter::Drive
                } else {
                    Starter::Dol
                }
            }
            other => {
                return Err(LineupError(format!(
                    "{at}: the drive is auto, dol or drive, not {other}"
                )));
            }
        };
        let current_a = motor_current_a(motor_kw).unwrap_or(0.0);
        if sizing.running_force_n < 0.0 {
            notes.push(format!(
                "{at}: the load drives this belt downhill (force {:.0} N). The motor will run regenerative and the belt needs a brake or a drive with a braking resistor; the motor size here only covers starting (estimate).",
                sizing.running_force_n
            ));
        }
        let starts = if starter == Starter::Drive {
            "frequency drive"
        } else {
            "direct-on-line"
        };
        notes.push(if given {
            format!(
                "{at}: {motor_kw} kW motor as typed, {starts}. The belt needs about {:.1} kW (estimate).",
                sizing.required_kw
            )
        } else {
            format!(
                "{at}: pulling force {:.0} N, {:.2} kW at the motor while running, {:.2} kW needed with the start: {motor_kw} kW motor, {starts} (estimate).",
                sizing.running_force_n, sizing.motor_running_kw, sizing.required_kw
            )
        });
        belts.push(Belt {
            name: r.name.trim().to_owned(),
            motor_kw,
            current_a,
            starter,
            sensor: r.sensor,
            cable_m: r.cable_m,
            sizing: if given { None } else { Some(sizing) },
        });
    }
    let demand: f64 = belts.iter().map(|b| b.current_a).sum::<f64>() + CONTROL_A;
    let incomer = incomer_for(demand).ok_or_else(|| {
        LineupError(format!(
            "the belts draw about {demand:.0} A together, more than the 125 A of the largest incoming switch here: \
split the line or use the MCC kit for the supply"
        ))
    })?;
    notes.push(format!(
        "Incoming switch {} A for about {demand:.0} A when every belt runs (estimate).",
        incomer.rated_a
    ));
    if belts.iter().any(|b| b.sensor) {
        notes.push(
            "Each belt with a sensor stops when its end of belt is full; every belt upstream stops with it."
                .into(),
        );
    }
    notes.push(
        "The emergency stop here opens the control circuit only. Pull cords, guards and the stop category of a real line come from a risk assessment (Check > Risk assessment)."
            .into(),
    );
    Ok(FromBelts {
        incomer_a: incomer.rated_a,
        notes,
        line: ConveyorLine {
            id: input.id.clone(),
            name: input.name.clone(),
            plant: input.plant.clone(),
            short_circuit_ka: input.short_circuit_ka,
            start_delay_s: input.start_delay_s,
            plc: PlcLink::default(),
            belts,
        },
    })
}

/// Control and 24 V supply current added to the motors, A (planning value).
const CONTROL_A: f64 = 1.5;

struct Incomer {
    rated_a: f64,
    article: &'static str,
    description: &'static str,
    size: (f64, f64, f64),
    loss_w: f64,
    supply_mm2: f64,
    cable: &'static str,
    cable_description: &'static str,
}

fn incomer_for(demand_a: f64) -> Option<Incomer> {
    const SWITCHES: &[Incomer] = &[
        Incomer {
            rated_a: 16.0,
            article: "SD-3P-16A",
            description: "Switch-disconnector 3 pole, 16 A, lockable handle",
            size: (54.0, 90.0, 70.0),
            loss_w: 3.0,
            supply_mm2: 2.5,
            cable: "CABLE-5G2.5",
            cable_description: "Power cable 5G2.5 mm\u{b2}",
        },
        Incomer {
            rated_a: 32.0,
            article: "SD-3P-32A",
            description: "Switch-disconnector 3 pole, 32 A, lockable handle",
            size: (54.0, 90.0, 70.0),
            loss_w: 5.0,
            supply_mm2: 6.0,
            cable: "CABLE-5G6",
            cable_description: "Power cable 5G6 mm\u{b2}",
        },
        Incomer {
            rated_a: 63.0,
            article: "SD-3P-63A",
            description: "Switch-disconnector 3 pole, 63 A, lockable handle",
            size: (54.0, 90.0, 70.0),
            loss_w: 9.0,
            supply_mm2: 16.0,
            cable: "CABLE-5G16",
            cable_description: "Power cable 5G16 mm\u{b2}",
        },
        Incomer {
            rated_a: 125.0,
            article: "SD-3P-125A",
            description: "Switch-disconnector 3 pole, 125 A, lockable handle",
            size: (90.0, 150.0, 100.0),
            loss_w: 25.0,
            supply_mm2: 50.0,
            cable: "CABLE-5G50",
            cable_description: "Power cable 5G50 mm\u{b2}",
        },
    ];
    SWITCHES
        .iter()
        .find(|s| s.rated_a >= demand_a)
        .map(|s| Incomer {
            rated_a: s.rated_a,
            article: s.article,
            description: s.description,
            size: s.size,
            loss_w: s.loss_w,
            supply_mm2: s.supply_mm2,
            cable: s.cable,
            cable_description: s.cable_description,
        })
}

/// Motor protection breaker ranges, A (lower, upper).
const MPCB_RANGES: &[(f64, f64)] = &[
    (0.63, 1.0),
    (1.0, 1.6),
    (1.6, 2.5),
    (2.5, 4.0),
    (4.0, 6.3),
    (6.3, 10.0),
    (10.0, 16.0),
];

/// The generic protector's own breaking capacity, stated only where the supply is within it.
fn stated_ka(supply_ka: f64) -> Option<(&'static str, f64)> {
    (supply_ka <= super::CONTROL_BREAKER_KA)
        .then_some(("breaking_capacity_ka", super::CONTROL_BREAKER_KA))
}

fn mpcb_range(current_a: f64) -> (f64, f64) {
    MPCB_RANGES
        .iter()
        .copied()
        .find(|(lo, hi)| current_a >= *lo && current_a <= *hi)
        .unwrap_or(MPCB_RANGES[MPCB_RANGES.len() - 1])
}

fn motor_article_id(kw: f64) -> String {
    format!("MOTOR-{}KW-4P-IE3", kw_text(kw))
}

fn drive_article_id(kw: f64) -> String {
    format!("VFD-{}KW-400V", kw_text(kw))
}

fn mpcb_article_id(current_a: f64) -> String {
    let (lo, hi) = mpcb_range(current_a);
    format!("MPCB-{}-{}A", kw_text(lo), kw_text(hi))
}

/// Article id of the cable and the conductor size for a motor, per starter.
fn cable_for(kw: f64, starter: Starter) -> (&'static str, f64) {
    match (kw <= 4.0, starter == Starter::Drive) {
        (true, false) => ("CABLE-4G1.5", 1.5),
        (false, false) => ("CABLE-4G2.5", 2.5),
        (true, true) => ("CABLE-4G1.5-SCREENED", 1.5),
        (false, true) => ("CABLE-4G2.5-SCREENED", 2.5),
    }
}

fn articles(s: &mut Draft, line: &ConveyorLine, incomer: &Incomer) {
    let ambient = ("max_ambient_c", 60.0);
    s.article(
        incomer.article,
        incomer.description,
        incomer.size,
        incomer.loss_w,
        &[
            ambient,
            ("poles", 3.0),
            ("rated_current_a", incomer.rated_a),
        ],
    );
    s.article(
        incomer.cable,
        incomer.cable_description,
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
    s.article(
        super::control_breaker(line.short_circuit_ka).0,
        &super::control_breaker(line.short_circuit_ka).1,
        (36.0, 90.0, 70.0),
        3.0,
        &[ambient, ("poles", 2.0), ("rated_current_a", 6.0)]
            .into_iter()
            .chain(stated_ka(line.short_circuit_ka))
            .collect::<Vec<_>>(),
    );
    s.article(
        "PHOTO-RET-24VDC",
        "Photoelectric sensor, retro-reflective, 24 V DC, normally open output (planning article)",
        (20.0, 32.0, 12.0),
        0.1,
        &[ambient],
    );
    s.article(
        "ESTOP-22MM-2NC",
        "Emergency stop mushroom 22 mm, twist release, 2 NC",
        (40.0, 60.0, 60.0),
        0.0,
        &[ambient],
    );
    s.article(
        "RELAY-1CO-24VDC",
        "Interface relay 1 changeover, 24 V DC coil",
        (15.0, 78.0, 70.0),
        0.5,
        &[ambient],
    );
    s.article(
        "RELAY-4CO-24VDC",
        "Interface relay 4 changeover, 24 V DC coil",
        (27.0, 78.0, 70.0),
        1.0,
        &[ambient],
    );
    s.article(
        "TIMER-ON-24VDC",
        "Time relay, on-delay 0.5 to 30 s, 24 V DC, 1 changeover",
        (22.5, 78.0, 100.0),
        1.0,
        &[ambient],
    );
    s.article(
        "LAMP-22MM-GN-24V",
        "Pilot light 22 mm, green, LED, 24 V",
        (30.0, 30.0, 40.0),
        0.1,
        &[ambient],
    );
    s.article(
        "CABLE-2X0.75",
        "Sensor cable 2x0.75 mm\u{b2}",
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
    let mut cables: Vec<&'static str> = Vec::new();
    let mut mpcbs: Vec<f64> = Vec::new();
    let mut motors: Vec<f64> = Vec::new();
    let mut drives: Vec<f64> = Vec::new();
    let (mut c9, mut c18) = (false, false);
    for b in &line.belts {
        let (c, _) = cable_for(b.motor_kw, b.starter);
        if !cables.contains(&c) {
            cables.push(c);
        }
        let (_, hi) = mpcb_range(b.current_a);
        if !mpcbs.contains(&hi) {
            mpcbs.push(hi);
        }
        if !motors.contains(&b.motor_kw) {
            motors.push(b.motor_kw);
        }
        if b.starter == Starter::Drive && !drives.contains(&b.motor_kw) {
            drives.push(b.motor_kw);
        }
        if b.motor_kw <= 4.0 {
            c9 = true;
        } else {
            c18 = true;
        }
    }
    for c in cables {
        let screened = c.ends_with("SCREENED");
        let mm2 = if c.contains("4G1.5") { "1.5" } else { "2.5" };
        s.article(
            c,
            &format!(
                "Motor cable 4G{mm2} mm\u{b2}{}",
                if screened {
                    ", screened, for frequency drives"
                } else {
                    ""
                }
            ),
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
    }
    // The generic protector breaks 10 kA. On a stronger supply none is stated, so the check asks
    // for a real type instead of passing an invented one.
    let rating = if line.short_circuit_ka <= super::CONTROL_BREAKER_KA {
        format!("{} kA planning value", super::CONTROL_BREAKER_KA)
    } else {
        "high breaking capacity type to be chosen".to_owned()
    };
    for hi in mpcbs {
        let (lo, hi) = mpcb_range(hi);
        s.article(
            &mpcb_article_id(hi),
            // "planning value": the class of device, not read from a maker's sheet.
            &format!(
                "Motor protection circuit breaker, {lo} to {hi} A, with trip contact, {rating}"
            ),
            (45.0, 97.0, 97.0),
            3.0 + hi * 0.4,
            &[ambient, ("poles", 3.0), ("rated_current_a", hi)]
                .into_iter()
                .chain(stated_ka(line.short_circuit_ka))
                .collect::<Vec<_>>(),
        );
    }
    if c9 {
        s.article(
            "CONT-3P-9A-24VDC",
            "Contactor 3 pole, AC-3 9 A / 4 kW at 400 V, coil 24 V DC",
            (45.0, 85.0, 93.0),
            2.5,
            &[
                ambient,
                ("ac3_current_a", 9.0),
                ("poles", 3.0),
                ("rated_power_kw", 4.0),
            ],
        );
    }
    if c18 {
        s.article(
            "CONT-3P-18A-24VDC",
            "Contactor 3 pole, AC-3 18 A / 7.5 kW at 400 V, coil 24 V DC",
            (45.0, 85.0, 93.0),
            4.0,
            &[
                ambient,
                ("ac3_current_a", 18.0),
                ("poles", 3.0),
                ("rated_power_kw", 7.5),
            ],
        );
    }
    for kw in motors {
        let a = motor_current_a(kw).unwrap_or(0.0);
        let scale = 1.0 + kw / 4.0;
        s.article(
            &motor_article_id(kw),
            &format!(
                "Three phase induction motor {} kW, 4 pole, IE3, geared",
                kw_text(kw)
            ),
            (
                160.0 * scale.sqrt(),
                140.0 * scale.sqrt(),
                300.0 * scale.sqrt(),
            ),
            0.0,
            &[("rated_current_a", a), ("rated_power_kw", kw)],
        );
    }
    for kw in drives {
        let a = motor_current_a(kw).unwrap_or(0.0);
        s.article(
            &drive_article_id(kw),
            &format!(
                "Frequency drive {} kW, 400 V, IP20 (planning article)",
                kw_text(kw)
            ),
            (90.0, 200.0, 170.0),
            kw * 30.0,
            &[
                ambient,
                ("rated_current_a", (a * 1.1 * 10.0).round() / 10.0),
                ("rated_power_kw", kw),
            ],
        );
    }
}

impl ConveyorLine {
    /// Writes the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        let demand: f64 = self.belts.iter().map(|b| b.current_a).sum::<f64>() + CONTROL_A;
        let incomer = incomer_for(demand).ok_or_else(|| {
            LineupError(format!(
                "the belts draw about {demand:.0} A, too much for one line"
            ))
        })?;
        let n_belts = self.belts.len();
        if n_belts == 0 || n_belts > MAX_BELTS {
            return Err(LineupError(format!(
                "a line has 1 to {MAX_BELTS} belts, not {n_belts}"
            )));
        }
        let cur = format!("{}+CAB", self.plant);
        let mut s = Draft::new(self.plant.clone(), cur);
        articles(&mut s, self, &incomer);

        // Page 1: the supply block draws the main switch, the control breaker and the 24 V supply.
        let x0 = s.strip(0);
        if let Some(row) = s.strips.iter_mut().find(|(t, _)| *t == x0) {
            row.1 = 5;
        }
        let page = s.page("Incoming supply and 24 V");
        s.blocks.push(Block {
            page,
            strip: x0,
            mm2: incomer.supply_mm2,
            protection_a: None,
        });
        s.device(
            s.tag("Q0"),
            format!("Main switch {} A", incomer.rated_a),
            Part::Article(incomer.article.into()),
        );
        s.device(
            s.tag("Q10"),
            "Control supply breaker".into(),
            Part::Article(super::control_breaker(self.short_circuit_ka).0.into()),
        );
        s.device(
            s.tag("G1"),
            "24 V DC power supply".into(),
            Part::Catalog(("Phoenix Contact", "2904601") as Catalog),
        );
        s.cable_parts.push((
            format!("{}-W0", self.plant),
            Part::Article(incomer.cable.into()),
        ));

        self.power_pages(&mut s)?;
        self.sensor_pages(&mut s);
        self.control_pages(&mut s)?;
        self.controller_signals(&mut s);
        // Stop, start, emergency stop and the run lamp are door devices, not plate devices.
        field::pilots_on_the_door(&mut s);

        let shell = Lineup {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description(),
            plant: self.plant.clone(),
            short_circuit_ka: self.short_circuit_ka,
            cabinet: CabinetIntent::default(),
            groups: Vec::new(),
            sections: Vec::new(),
            ..hall()
        };
        Ok(SpecTexts {
            example: shell.example_text(&s, "+CAB"),
            devices: super::devices_text(&s),
            drawing: super::drawing_text(&s),
            wiring: super::wiring_text(&s),
            cabinet: shell.cabinet_text(),
        })
    }

    fn description(&self) -> String {
        let kw: f64 = self.belts.iter().map(|b| b.motor_kw).sum();
        format!(
            "Conveyor line of {} belts ({kw:.2} kW motors in all) drawn by the conveyor line configurator: motor feeders, end-of-belt sensors, \
emergency stop, line start and stop, and a start sequence from the discharge end with {} s between belts, 24 V DC relay control, a laid-out cabinet with heat and parts list. \
Sizes and ratings are planning values (estimate), not a verified design.",
            self.belts.len(),
            self.start_delay_s
        )
    }

    fn power_pages(&self, s: &mut Draft) -> Result<(), LineupError> {
        let x1 = s.strip(1);
        for (ci, chunk) in self.belts.chunks(PER_PAGE).enumerate() {
            let first = ci * PER_PAGE;
            let page = s.page(&super::feeders_title(
                "Belt motor feeder",
                first + 1,
                chunk.len(),
            ));
            for (j, b) in chunk.iter().enumerate() {
                let n = tag_no(first + j + 1);
                let (cable_article, motor_mm2) = cable_for(b.motor_kw, b.starter);
                let (cable, cores, shields) = power_column(
                    s,
                    &page,
                    40.0 + 110.0 * j as f64,
                    n,
                    &x1,
                    b.starter,
                    2.5,
                    motor_mm2,
                );
                s.cables.push(CableRow {
                    tag: cable.clone(),
                    cores,
                    mm2: motor_mm2,
                    length_m: b.cable_m,
                    description: format!("{} motor cable", b.name),
                    shields,
                });
                s.cable_parts
                    .push((cable, Part::Article(cable_article.into())));
                self.belt_devices(s, n, b);
            }
        }
        Ok(())
    }

    fn belt_devices(&self, s: &mut Draft, n: usize, b: &Belt) {
        s.device(
            s.tag(&format!("Q{n}")),
            format!("{} motor protection", b.name),
            Part::Article(mpcb_article_id(b.current_a)),
        );
        let contactor = if b.motor_kw <= 4.0 {
            "CONT-3P-9A-24VDC"
        } else {
            "CONT-3P-18A-24VDC"
        };
        s.device(
            s.tag(&format!("K{n}")),
            format!("{} contactor", b.name),
            Part::Article(contactor.into()),
        );
        if b.starter == Starter::Drive {
            s.device(
                s.tag(&format!("U{n}")),
                format!("{} frequency drive", b.name),
                Part::Article(drive_article_id(b.motor_kw)),
            );
        }
        s.device_num(
            format!("{}+FLD-M{n}", s.plant),
            format!("{} {} kW", b.name, kw_text(b.motor_kw)),
            Part::Article(motor_article_id(b.motor_kw)),
            &[("power_kw", b.motor_kw)],
        );
    }

    /// The end-of-belt sensors: field wiring to terminals, then the sensor relay coil.
    fn sensor_pages(&self, s: &mut Draft) {
        let with: Vec<usize> = (0..self.belts.len())
            .filter(|i| self.belts[*i].sensor)
            .collect();
        if with.is_empty() {
            return;
        }
        let x2 = s.strip(2);
        for (ci, chunk) in with.chunks(SENSORS_PER_PAGE).enumerate() {
            let page = s.page(&if ci == 0 && with.len() <= SENSORS_PER_PAGE {
                "Photoelectric sensors".to_owned()
            } else {
                format!("Photoelectric sensors {}", ci + 1)
            });
            for (j, &i) in chunk.iter().enumerate() {
                let n = i + 1;
                let x = 40.0 + 70.0 * j as f64;
                let cable = format!("{}-W{}", self.plant, 50 + n);
                let f = s.feed(&page, "+24V", (x, 24.0), false);
                let t1 = s.term(&page, &x2, &format!("B{n}+"), (x, 56.0), false);
                let b = s.sym(
                    &page,
                    "iec/sensors/proximity_no",
                    (x, 92.0),
                    format!("{}+FLD-B{n}", s.plant),
                );
                let t2 = s.term(&page, &x2, &format!("B{n}S"), (x + 8.0, 130.0), false);
                let coil = s.sym(
                    &page,
                    "iec/coils/relay",
                    (x + 8.0, 150.0),
                    s.tag(&format!("K{}", 50 + n)),
                );
                let f0 = s.feed_dir(&page, "0V", (x + 8.0, 170.0), false, true);
                let w = |s: &mut Draft, a: String, b: String, cable: Option<&str>| {
                    s.wire(&page, &a, &b, 0.75, &[], cable)
                };
                w(s, format!("{f}:1"), format!("{t1}:1"), None);
                w(s, format!("{t1}:2"), format!("{b}:13"), Some(&cable));
                w(s, format!("{b}:14"), format!("{t2}:1"), Some(&cable));
                w(s, format!("{t2}:2"), format!("{coil}:A1"), None);
                w(s, format!("{coil}:A2"), format!("{f0}:1"), None);
                s.cables.push(CableRow {
                    tag: cable.clone(),
                    cores: vec!["BN", "BK"],
                    mm2: 0.75,
                    length_m: self.belts[i].cable_m.max(5.0),
                    description: format!("{} sensor cable", self.belts[i].name),
                    shields: vec![],
                });
                s.cable_parts
                    .push((cable, Part::Article("CABLE-2X0.75".into())));
                s.device(
                    format!("{}+FLD-B{n}", s.plant),
                    format!("{} full", self.belts[i].name),
                    Part::Article("PHOTO-RET-24VDC".into()),
                );
                s.device(
                    s.tag(&format!("K{}", 50 + n)),
                    format!("{} full relay", self.belts[i].name),
                    Part::Article("RELAY-1CO-24VDC".into()),
                );
            }
        }
    }

    /// The page that joins the line to its controller.
    fn controller_signals(&self, s: &mut Draft) {
        if self.plc.is_empty() || self.belts.len() != 1 {
            return;
        }
        // The belt's contactor gives the feedback; one belt leaves its 13-14 free.
        let contacts = [(
            format!("K{}", tag_no(1)),
            ("13".to_owned(), "14".to_owned()),
        )];
        let mut note = if self.plc.run.is_some() {
            "Auto: the controller starts and stops the belt. After a stop, an emergency stop or the return of the supply, and after the selector is turned to Auto, the run command has to drop before the belt can start from it: the auto enabled relay K6 holds that back. In Hand the Start button works whatever the command is; if the selector is turned from Auto to Hand while the belt runs, it keeps running until Stop. The restart lock reads the controller's output: after the controller itself lost its supply, holding the command off while it starts is the controller program's job.".to_owned()
        } else {
            "The controller only reads the belt's running feedback; it does not start or stop the belt.".to_owned()
        };
        if self.belts[0].starter == Starter::Drive {
            note.push_str(&format!(
                " The feedback is the line contactor K{}: it is closed while the drive is in fault too, so it does not say that the belt turns.",
                tag_no(1)
            ));
        }
        plc_page(s, &self.plc, "K7", &contacts, &note);
    }

    /// Stop, start and line run on the first control page, the belt sequence on the next ones.
    fn control_pages(&self, s: &mut Draft) -> Result<(), LineupError> {
        let n_belts = self.belts.len();
        let mut pins = Pins::default();
        let page = s.page("Control: stop, start and line run");
        let p = page.as_str();
        s.device(
            s.tag("S0"),
            "Emergency stop".into(),
            Part::Article("ESTOP-22MM-2NC".into()),
        );
        s.device(s.tag("S1"), "Line stop".into(), Part::Catalog(cat("stop")?));
        s.device(
            s.tag("S2"),
            "Line start".into(),
            Part::Catalog(cat("start")?),
        );
        s.device(
            s.tag("K8"),
            "Start release relay".into(),
            Part::Article("RELAY-4CO-24VDC".into()),
        );
        s.device(
            s.tag("K9"),
            "Motor protection healthy relay".into(),
            Part::Article("RELAY-1CO-24VDC".into()),
        );
        s.device(
            s.tag("K10"),
            "Line run relay".into(),
            Part::Article("RELAY-4CO-24VDC".into()),
        );
        s.device(
            s.tag("H1"),
            "Line running".into(),
            Part::Article("LAMP-22MM-GN-24V".into()),
        );

        let auto = self.plc.run.is_some() && n_belts == 1;
        if auto {
            s.article(
                "SEL-22MM-HAND-AUTO",
                "Selector switch 22 mm, 2 position, 1 make and 1 break contact",
                (40.0, 60.0, 60.0),
                0.0,
                &[],
            );
            s.device(
                s.tag("S3"),
                "Hand or auto".into(),
                Part::Article("SEL-22MM-HAND-AUTO".into()),
            );
            s.device(
                s.tag("K7"),
                "Controller run command relay".into(),
                Part::Article("RELAY-4CO-24VDC".into()),
            );
            s.device(
                s.tag("K6"),
                "Auto enabled relay".into(),
                Part::Article("RELAY-4CO-24VDC".into()),
            );
        }
        // Room for the controller's contacts in both rungs.
        let dy = if auto { 24.0 } else { 0.0 };
        let lamp_x = if auto { 200.0 } else { 130.0 };

        // Start release relay K8: it comes in only while the stop circuit is healthy (emergency
        // stop, stop, every motor breaker on) AND the Start button is up. The run relay K10 can
        // only be started through K8, so a Start that is held or stuck during an emergency stop
        // reset, a breaker switched back on or the return of the supply starts nothing; the
        // button has to be released first.
        let f24 = s.feed(p, "+24V", (30.0, 24.0), false);
        let s0 = s.sym(p, "iec/operators/emergency_stop", (30.0, 40.0), s.tag("S0"));
        let s1 = s.sym(p, "iec/operators/pushbutton_nc", (30.0, 64.0), s.tag("S1"));
        let (k91, k92) = pins.no("K9");
        let trip = s.sym(p, "iec/contacts/no", (30.0, 88.0), s.tag("K9"));
        let j1 = s.junction(p, (30.0, 112.0));
        let (s2o1, s2o2) = pins.no("S2");
        let s2 = s.sym(
            p,
            "iec/operators/pushbutton_no",
            (80.0, 72.0 + dy),
            s.tag("S2"),
        );
        // The second half of the same 1 make + 1 break Start button.
        let (s2n1, s2n2) = pins.nc("S2");
        let s2nc = s.sym(p, "iec/contacts/nc", (30.0, 120.0), s.tag("S2"));
        let (r1, r2) = pins.no("K8");
        let rhold = s.sym(p, "iec/contacts/no", (46.0, 120.0), s.tag("K8"));
        let j2 = s.junction(p, (30.0, 144.0));
        let rcoil = s.sym(p, "iec/coils/relay", (30.0, 160.0), s.tag("K8"));
        let rf0 = s.feed_dir(p, "0V", (30.0, 180.0), false, true);
        // Run rung: K8 in, then Start (make) or the run relay's own contact, to the run relay.
        // With the Auto branch the run rung starts 8 mm higher, so its branch junction lies between the
        // contact pins and not on one.
        let up = if auto { 8.0 } else { 0.0 };
        let f24b = s.feed(p, "+24V", (80.0, 24.0 - up), false);
        let (r3, r4) = pins.no("K8");
        let rrun = s.sym(p, "iec/contacts/no", (80.0, 40.0 - up), s.tag("K8"));
        let j3y = 64.0 + dy + if auto { 4.0 } else { 0.0 };
        let j3 = s.junction(p, (80.0, j3y));
        let hold = s.sym(p, "iec/contacts/no", (96.0, 72.0 + dy), s.tag("K10"));
        let j4 = s.junction(p, (80.0, 96.0 + dy));
        let coil = s.sym(p, "iec/coils/relay", (80.0, 112.0 + dy), s.tag("K10"));
        let f0 = s.feed_dir(p, "0V", (80.0, 132.0 + dy), false, true);
        let l24 = s.feed(p, "+24V", (lamp_x, 24.0), false);
        let lk = s.sym(p, "iec/contacts/no", (lamp_x, 40.0), s.tag("K10"));
        let lamp = s.sym(p, "iec/signalling/lamp_green", (lamp_x, 64.0), s.tag("H1"));
        let l0 = s.feed_dir(p, "0V", (lamp_x, 84.0), false, true);
        let j5_name = if auto {
            s.junction(p, (96.0, 96.0 + dy))
        } else {
            String::new()
        };
        let w = |s: &mut Draft, a: String, b: String, via: &[(f64, f64)]| {
            s.wire(p, &a, &b, 0.75, via, None)
        };
        w(s, format!("{f24}:1"), format!("{s0}:11"), &[]);
        w(s, format!("{s0}:12"), format!("{s1}:11"), &[]);
        w(s, format!("{s1}:12"), format!("{trip}:{k91}"), &[]);
        w(s, format!("{trip}:{k92}"), j1.clone(), &[]);
        w(s, j1.clone(), format!("{s2nc}:{s2n1}"), &[]);
        w(s, j1, format!("{rhold}:{r1}"), &[(46.0, 112.0)]);
        w(s, format!("{s2nc}:{s2n2}"), j2.clone(), &[]);
        w(s, format!("{rhold}:{r2}"), j2.clone(), &[(46.0, 144.0)]);
        w(s, j2, format!("{rcoil}:A1"), &[]);
        w(s, format!("{rcoil}:A2"), format!("{rf0}:1"), &[]);
        w(s, format!("{f24b}:1"), format!("{rrun}:{r3}"), &[]);
        if auto {
            // Hand: Start and the seal-in. Auto: the controller's contact behind the auto-enabled
            // relay K6, which comes in only after the command was released (below).
            let split = s.junction(p, (80.0, 52.0));
            let (h1, h2) = pins.nc("S3");
            let hand = s.sym(p, "iec/contacts/nc", (80.0, 72.0), s.tag("S3"));
            let (c1, c2) = pins.no("K7");
            let call = s.sym(p, "iec/contacts/no", (160.0, 72.0), s.tag("K7"));
            let (e1, e2) = pins.no("K6");
            let enabled = s.sym(p, "iec/contacts/no", (160.0, 96.0), s.tag("K6"));
            w(s, format!("{rrun}:{r4}"), split.clone(), &[]);
            w(s, split.clone(), format!("{hand}:{h1}"), &[]);
            w(s, format!("{hand}:{h2}"), j3.clone(), &[]);
            w(s, split, format!("{call}:{c1}"), &[(160.0, 52.0)]);
            w(s, format!("{call}:{c2}"), format!("{enabled}:{e1}"), &[]);
            // The call branch joins the run relay's seal-in contact at a junction of its own, so
            // that no two wires share the stretch into the rung's junction.
            let j5 = j5_name.clone();
            w(
                s,
                format!("{enabled}:{e2}"),
                j5.clone(),
                &[(160.0, 96.0 + dy)],
            );
            w(s, j5, j4.clone(), &[]);

            // Auto enabled relay K6: behind K8 and the selector on Auto it comes in only while the
            // run command is released, then holds itself. Turning the selector to Auto, a
            // reset or the return of the supply with the command already on starts nothing; the
            // command has to drop first.
            let f24c = s.feed(p, "+24V", (250.0, 24.0), false);
            let (k8a, k8b) = pins.no("K8");
            let k8c = s.sym(p, "iec/contacts/no", (250.0, 40.0), s.tag("K8"));
            let sel = s.sym(p, "iec/operators/selector_no", (250.0, 64.0), s.tag("S3"));
            let ja = s.junction(p, (250.0, 96.0));
            let (n1, n2) = pins.nc("K7");
            let off = s.sym(p, "iec/contacts/nc", (250.0, 112.0), s.tag("K7"));
            let (g1, g2) = pins.no("K6");
            let keep = s.sym(p, "iec/contacts/no", (266.0, 112.0), s.tag("K6"));
            let jb = s.junction(p, (250.0, 144.0));
            let kcoil = s.sym(p, "iec/coils/relay", (250.0, 160.0), s.tag("K6"));
            let k0 = s.feed_dir(p, "0V", (250.0, 180.0), false, true);
            w(s, format!("{f24c}:1"), format!("{k8c}:{k8a}"), &[]);
            w(s, format!("{k8c}:{k8b}"), format!("{sel}:13"), &[]);
            w(s, format!("{sel}:14"), ja.clone(), &[]);
            w(s, ja.clone(), format!("{off}:{n1}"), &[]);
            w(s, ja, format!("{keep}:{g1}"), &[(266.0, 104.0)]);
            w(s, format!("{off}:{n2}"), jb.clone(), &[]);
            w(s, format!("{keep}:{g2}"), jb.clone(), &[(266.0, 144.0)]);
            w(s, jb, format!("{kcoil}:A1"), &[]);
            w(s, format!("{kcoil}:A2"), format!("{k0}:1"), &[]);
        } else {
            w(s, format!("{rrun}:{r4}"), j3.clone(), &[]);
        }
        w(s, j3.clone(), format!("{s2}:{s2o1}"), &[]);
        w(s, j3, format!("{hold}:13"), &[(96.0, j3y)]);
        w(s, format!("{s2}:{s2o2}"), j4.clone(), &[]);
        if auto {
            w(s, format!("{hold}:14"), j5_name.clone(), &[]);
        } else {
            w(s, format!("{hold}:14"), j4.clone(), &[(96.0, 96.0 + dy)]);
        }
        w(s, j4, format!("{coil}:A1"), &[]);
        w(s, format!("{coil}:A2"), format!("{f0}:1"), &[]);
        w(s, format!("{l24}:1"), format!("{lk}:23"), &[]);
        w(s, format!("{lk}:24"), format!("{lamp}:X1"), &[]);
        w(s, format!("{lamp}:X2"), format!("{l0}:1"), &[]);

        // The 11-12 contacts of every motor protection breaker in series feed relay K9: it is
        // energised while every breaker is on and drops when one trips or is switched off. Six
        // contacts to a column, the second column runs upwards to the coil.
        let page = s.page("Control: motor protection");
        let p = page.as_str();
        let per_col = 6usize;
        let q_at = |i: usize| {
            let col = i / per_col;
            let row = if col % 2 == 1 {
                per_col - 1 - i % per_col
            } else {
                i % per_col
            };
            (30.0 + 36.0 * col as f64, 40.0 + 24.0 * row as f64)
        };
        let mut prev: Option<String> = None;
        let feed = s.feed(p, "+24V", (30.0, 24.0), false);
        for i in 0..n_belts {
            let qtag = format!("Q{}", tag_no(i + 1));
            let (a, b2) = pins.nc(&qtag);
            let q = s.sym(p, "iec/contacts/nc", q_at(i), s.tag(&qtag));
            let up = (i / per_col) % 2 == 1;
            let (enter, exit) = if up {
                (b2.clone(), a.clone())
            } else {
                (a.clone(), b2.clone())
            };
            match &prev {
                None => s.wire(
                    p,
                    &format!("{feed}:1"),
                    &format!("{q}:{enter}"),
                    0.75,
                    &[],
                    None,
                ),
                Some(from) => s.wire(p, from, &format!("{q}:{enter}"), 0.75, &[], None),
            }
            prev = Some(format!("{q}:{exit}"));
        }
        // The coil sits under the last contact of a single column, beside the second column's last.
        let coil_at = if n_belts <= per_col {
            (30.0, 40.0 + 24.0 * n_belts as f64)
        } else {
            (30.0 + 36.0 * 2.0, q_at(n_belts - 1).1)
        };
        let k9 = s.sym(p, "iec/coils/relay", coil_at, s.tag("K9"));
        let k9z = s.feed_dir(p, "0V", (coil_at.0, coil_at.1 + 20.0), false, true);
        if let Some(last) = prev {
            s.wire(p, &last, &format!("{k9}:A1"), 0.75, &[], None);
        }
        s.wire(p, &format!("{k9}:A2"), &format!("{k9z}:1"), 0.75, &[], None);

        // The belts, discharge belt last in the table and first in the sequence.
        for (ci, chunk) in self.belts.chunks(PER_PAGE).enumerate() {
            let first = ci * PER_PAGE;
            let page = s.page(&format!(
                "Control: belts {} to {}",
                first + 1,
                first + chunk.len()
            ));
            let p = page.as_str();
            for (j, b) in chunk.iter().enumerate() {
                let n = first + j + 1;
                let xt = 30.0 + 130.0 * j as f64;
                let xc = xt + 50.0;
                let last = n == n_belts;
                let w = |s: &mut Draft, a: String, b: String| s.wire(p, &a, &b, 0.75, &[], None);
                // The contact that lets this belt's coil path start: line run for the discharge
                // belt, the on-delay timer of the belt before it otherwise.
                let (gate_tag, gate_pin, gate_symbol) = if last {
                    ("K10".to_owned(), ("33", "34"), "iec/contacts/no")
                } else {
                    let t = 30 + n;
                    let td = format!("K{t}");
                    s.device_num(
                        s.tag(&td),
                        format!("{} start delay", b.name),
                        Part::Article("TIMER-ON-24VDC".into()),
                        &[("delay", self.start_delay_s)],
                    );
                    let f = s.feed(p, "+24V", (xt, 24.0), false);
                    let run = s.sym(
                        p,
                        "iec/contacts/no",
                        (xt, 40.0),
                        s.tag(&format!("K{}", tag_no(n + 1))),
                    );
                    let timer = s.sym(p, "iec/coils/timer_on_delay", (xt, 64.0), s.tag(&td));
                    let f0 = s.feed_dir(p, "0V", (xt, 84.0), false, true);
                    w(s, format!("{f}:1"), format!("{run}:13"));
                    w(s, format!("{run}:14"), format!("{timer}:A1"));
                    w(s, format!("{timer}:A2"), format!("{f0}:1"));
                    (td, ("17", "18"), "iec/contacts/no_delay_on")
                };
                let f = s.feed(p, "+24V", (xc, 24.0), false);
                let gate = s.sym(p, gate_symbol, (xc, 40.0), s.tag(&gate_tag));
                w(s, format!("{f}:1"), format!("{gate}:{}", gate_pin.0));
                let mut y = 64.0;
                let mut from = format!("{gate}:{}", gate_pin.1);
                if b.sensor {
                    let full = s.sym(
                        p,
                        "iec/contacts/nc",
                        (xc, y),
                        s.tag(&format!("K{}", 50 + n)),
                    );
                    w(s, from, format!("{full}:11"));
                    from = format!("{full}:12");
                    y += 24.0;
                }
                // The motor protection breaker's trip contact opens this belt's coil path, so a
                // trip drops the contactor and (through the belt-ahead gates) the belts upstream.
                let trip = format!("Q{}", tag_no(n));
                let (q1, q2) = pins.nc(&trip);
                let qa = s.sym(p, "iec/contacts/nc", (xc, y), s.tag(&trip));
                w(s, from, format!("{qa}:{q1}"));
                from = format!("{qa}:{q2}");
                y += 24.0;
                let kc = s.sym(
                    p,
                    "iec/coils/contactor",
                    (xc, y),
                    s.tag(&format!("K{}", tag_no(n))),
                );
                let f0 = s.feed_dir(p, "0V", (xc, y + 20.0), false, true);
                w(s, from, format!("{kc}:A1"));
                w(s, format!("{kc}:A2"), format!("{f0}:1"));
            }
        }
        Ok(())
    }

    /// Generates and parses in one step.
    pub fn build_spec(&self) -> Result<crate::spec::Spec, LineupError> {
        let texts = self.generate()?;
        texts
            .parse()
            .map_err(|e| LineupError(format!("generated spec does not parse: {e}")))
    }
}
