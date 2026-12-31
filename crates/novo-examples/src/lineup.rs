//! The MCC lineup generator: plain data in (a supply and a list of motor feeders), the five spec
//! files out (`example.toml`, `devices.toml`, `drawing.toml`, `wiring.toml`, `cabinet.toml`).
//!
//! The output is ordinary spec text, parsed and built by the same path as every shipped example
//! (`spec::Spec::parse`, `build::build_spec`), so every gate that runs on examples also runs on a
//! generated lineup. This is the Rust form of `scripts/examples/gen_feeder_plant.py` for one
//! enclosure; a test proves that [`hall`] reproduces `examples/production-hall-mcc` byte for byte.
//!
//! Scope today: one enclosure, direct-on-line and frequency-drive feeders, one emergency stop per
//! bay of three feeders. Star-delta feeders, sections and a PLC section are the script's other
//! presets and come next. Illustrative: sizes and ratings are planning values, not a verified
//! design.

use crate::spec::{Spec, SpecError, SpecSources};

mod bus;
pub mod conveyor;
mod docs;
mod field;
mod import;
mod plc;
mod pump_station;
mod rebalance;
mod reversing;
mod rows;
mod safety;
pub mod sizing;
mod star_delta;
mod station;
mod treatment;
mod ventilation;

pub use bus::{BusDevice, BusKind, BusLine, BusPlan, PlacedDevice};
pub use conveyor::{
    BeltRow, ConveyorLine, FromBelts, LineInput, MAX_BELTS, belt, conveyor_from_rows,
};
pub use docs::{busbar_schedule, documents, kept_config};
pub use import::feeder_rows_from_table;
pub use pump_station::{
    Control, PumpStation, PumpStationInput, PumpStationReport, pump_station, pump_station_with,
};
pub use rebalance::{Rebalanced, SECTION_FEEDERS, SectionLoad, rebalance};
pub use rows::{
    BUSBAR_REFERENCES, FeederRow, FromRows, INCOMER_REFERENCES, LineupConfig, Reference,
    SupplyInput, lineup_from_rows,
};
pub use station::{PlcStation, SignalGroup, SignalKind, StationPlan};
pub use treatment::{
    Dosing, WaterTreatment, WaterTreatmentInput, WaterTreatmentReport, water_treatment,
};
pub use ventilation::{
    Heater, VentilationInput, VentilationReport, VentilationUnit, ventilation_unit,
};

/// How a feeder starts its motor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starter {
    /// Direct on line: breaker, contactor, motor.
    Dol,
    /// Frequency drive behind the line contactor, screened motor cable.
    Drive,
    /// Reversing starter: a forward and a reverse contactor, interlocked. It takes a power page
    /// and a control page of its own.
    Reversing,
    /// Soft starter behind the line contactor: voltage ramp, unscreened motor cable. The unit is
    /// kept in [`FeederKind::drive`] (the article of the device that sits between the contactor
    /// and the motor).
    Soft,
    /// Star-delta starter: mains, star and delta contactors with a changeover timer, six motor
    /// terminals. It takes a power page and a control page of its own.
    StarDelta,
}

/// A catalogue entry: maker and order number.
pub type Catalog = (&'static str, &'static str);

/// What a feeder is made of. The keys of [`parts`] name the catalogue rows.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederKind {
    pub starter: Starter,
    /// Motor protection breaker (a catalogue key, or `mpcb25` for the planning article).
    pub mpcb: &'static str,
    pub contactor: &'static str,
    pub motor: &'static str,
    pub cable: &'static str,
    pub drive: Option<&'static str>,
    /// Motor side conductor size in mm2.
    pub motor_mm2: f64,
}

/// `count` identical feeders named `name 1`, `name 2` (just `name` when there is one).
#[derive(Debug, Clone, PartialEq)]
pub struct FeederGroup {
    pub count: usize,
    pub name: String,
    pub kind: FeederKind,
    pub cable_length_m: f64,
}

/// Sizes and breaker setting of one feeder group, by the group's name, where
/// the shipped example states them: what the wire sizing asks for once the
/// circuits sharing a duct are counted. A group with none is drawn at the
/// planning sizes of its motor.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederPlan {
    pub group: &'static str,
    /// Wires up to the contactor or drive (and to the terminals of a direct start), mm2.
    pub supply_mm2: f64,
    /// Wires to the motor and the motor cable, mm2.
    pub motor_mm2: f64,
    /// The planning cable article and its description, where it is not the kind's own.
    pub cable: Option<(&'static str, &'static str)>,
    /// What the motor protection breaker is set to, A.
    pub setting_a: Option<f64>,
}

/// Which incoming switch the lineup has.
#[derive(Debug, Clone, PartialEq)]
pub struct Incomer {
    /// The planning article id (`SD-3P-125A`).
    pub article: &'static str,
    pub rated_a: u32,
    pub supply_mm2: f64,
    /// The planning cable article (`CABLE-5G35`).
    pub cable: &'static str,
}

/// The cabinet intent (`cabinet.toml`).
#[derive(Debug, Clone, PartialEq)]
pub struct CabinetIntent {
    pub free_space: f64,
    pub duct_allowance: f64,
    pub ambient_max_c: f64,
    pub inside_max_c: f64,
    pub front_clearance_mm: f64,
}

impl Default for CabinetIntent {
    fn default() -> Self {
        CabinetIntent {
            free_space: 0.2,
            duct_allowance: 0.2,
            ambient_max_c: 35.0,
            inside_max_c: 40.0,
            front_clearance_mm: 1000.0,
        }
    }
}

/// The breaking capacity of the generic control supply breaker, kA. It belongs to the part, so
/// it does not follow the supply.
const CONTROL_BREAKER_KA: f64 = 10.0;

/// The control supply breaker's article number and description. On a supply above what the
/// generic breaker breaks, a different article is drawn that states no rating: the check then
/// says it is not known, until a real breaker is chosen (PW-B-041).
fn control_breaker(supply_ka: f64) -> (&'static str, String) {
    if supply_ka <= CONTROL_BREAKER_KA {
        let ka = CONTROL_BREAKER_KA;
        (
            "MCB-2P-C6",
            format!("Miniature circuit breaker 2 pole, C 6 A, {ka} kA"),
        )
    } else {
        (
            "MCB-2P-C6-HBC",
            "Miniature circuit breaker 2 pole, C 6 A, high breaking capacity type to be chosen"
                .to_owned(),
        )
    }
}

/// A whole one-enclosure lineup.
#[derive(Debug, Clone, PartialEq)]
pub struct Lineup {
    /// The folder / example id (`production-hall-mcc`).
    pub id: String,
    pub name: String,
    pub description: String,
    /// The plant tag (`=PHM`).
    pub plant: String,
    pub short_circuit_ka: f64,
    pub incomer: Incomer,
    /// The 24 V supply catalogue entry; `None` takes the starter catalogue's Phoenix Contact one.
    pub psu: Option<Catalog>,
    pub cabinet: CabinetIntent,
    /// The feeders of a one-enclosure lineup (empty when `sections` is used).
    pub groups: Vec<FeederGroup>,
    /// A lineup of several enclosures: `+CAB1` holds the incomer, every section here is one more
    /// enclosure. When this is not empty it replaces `groups`.
    pub sections: Vec<SectionDef>,
    /// Busbar rating of each feeder section in A (sections only).
    pub busbar_a: f64,
    /// Feeders per power page (one-enclosure lineups).
    pub power_per_page: usize,
    /// Stated sizes and breaker settings by feeder group.
    pub plan: Vec<FeederPlan>,
    /// Reserved feeder places of a one-enclosure lineup, drawn as blank modules.
    pub spares: usize,
    /// Feeders a controller elsewhere starts or reads.
    pub remote: Vec<RemoteFeeder>,
}

/// The signals between one feeder and a controller, each named for the continuation points
/// that carry it to the controller's pages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RemoteFeeder {
    /// The feeder's name.
    pub feeder: String,
    /// The controller's run command: an interface relay starts the feeder on Auto.
    pub run: Option<String>,
    /// The contactor's feedback contact to the controller.
    pub feedback: Option<String>,
}

/// The continuation points that join one machine's own control circuit to a controller's pages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlcLink {
    /// The controller's run command.
    pub run: Option<String>,
    /// The running feedback to the controller.
    pub feedback: Option<String>,
}

impl PlcLink {
    pub fn is_empty(&self) -> bool {
        self.run.is_none() && self.feedback.is_none()
    }
}

/// The page where a machine meets its controller: the run command comes in to the interface relay
/// `relay`, and the `contacts` (tag and pins), any one of them closed, go back as feedback.
fn plc_page(
    s: &mut Draft,
    plc: &PlcLink,
    relay: &str,
    contacts: &[(String, (String, String))],
    note: &str,
) {
    let page = s.page("Controller signals");
    let page = page.as_str();
    let w = |s: &mut Draft, a: String, b: String, via: &[(f64, f64)]| {
        s.wire(page, &a, &b, 0.75, via, None)
    };
    if let Some(run) = &plc.run {
        let from = station::link(s, page, (40.0, 32.0), run, true);
        let coil = s.sym(page, "iec/coils/relay", (40.0, 72.0), s.tag(relay));
        let zero = s.feed_dir(page, "0V", (40.0, 112.0), false, true);
        w(s, format!("{from}:1"), format!("{coil}:A1"), &[]);
        w(s, format!("{coil}:A2"), format!("{zero}:1"), &[]);
    }
    if let Some(feedback) = &plc.feedback {
        let feed = s.feed(page, "+24V", (100.0, 32.0), false);
        let to = station::link(s, page, (100.0, 128.0), feedback, false);
        // Parallel contacts: a rail above and, for more than one, a rail below.
        let n = contacts.len();
        let mut top = format!("{feed}:1");
        let mut low: Option<String> = None;
        let mut first_low: Option<String> = None;
        for (i, (tag, (a, b))) in contacts.iter().enumerate() {
            let x = 100.0 + 24.0 * i as f64;
            if i + 1 < n {
                let j = s.junction(page, (x, 48.0));
                w(s, top, j.clone(), &[]);
                top = j;
            }
            let c = s.sym(page, "iec/contacts/no", (x, 72.0), s.tag(tag));
            w(s, top.clone(), format!("{c}:{a}"), &[(x, 48.0)]);
            if n == 1 {
                w(s, format!("{c}:{b}"), format!("{to}:1"), &[]);
            } else {
                let j = s.junction(page, (x, 104.0));
                w(s, format!("{c}:{b}"), j.clone(), &[]);
                first_low.get_or_insert_with(|| j.clone());
                if let Some(prev) = low.replace(j.clone()) {
                    w(s, prev, j, &[]);
                }
            }
        }
        // The feedback leaves from the first junction of the lower rail, straight down, so no wire
        // runs back over the rail.
        if let Some(first) = first_low {
            w(s, first, format!("{to}:1"), &[]);
        }
    }
    s.text(page, &wrap_words(note, NOTE_COLUMNS), (40.0, 160.0));
}

/// Characters to a line of a page note: 100 columns of 2.5 mm text take 150 mm, well inside the
/// sheet from the note's left edge.
const NOTE_COLUMNS: usize = 100;

/// `text` broken at spaces into lines of at most `columns` characters (a longer word keeps its
/// own line).
fn wrap_words(text: &str, columns: usize) -> String {
    let mut out = String::new();
    let mut line = 0;
    for word in text.split_whitespace() {
        let len = word.chars().count();
        if line > 0 && line + 1 + len > columns {
            out.push('\n');
            line = 0;
        }
        if line > 0 {
            out.push(' ');
            line += 1;
        }
        out.push_str(word);
        line += len;
    }
    out
}

/// One enclosure of a lineup.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionDef {
    /// The location tag (`+CAB2`).
    pub location: String,
    pub title: String,
    pub content: SectionContent,
    /// The plant area whose control supply this section draws (`AREA<n>.24V`), switched by the
    /// area's safety relay; `None` takes the plain 24 V of the incoming section.
    pub area: Option<u8>,
    /// Reserved feeder places drawn as blank modules (they take room in the cabinet, no wires).
    pub spares: usize,
}

/// What a section holds.
#[derive(Debug, Clone, PartialEq)]
pub enum SectionContent {
    Feeders(Vec<FeederGroup>),
    /// CPU, input and output cards with the field devices of a small process plant. Its running
    /// feedback inputs read the first 16 drive feeders of the sections before it.
    Plc,
    /// One safety relay chain per plant area (two emergency stops, monitored reset, two redundant
    /// contactors) whose contacts switch the area control supply of the feeder sections.
    Safety(Vec<SafetyArea>),
}

/// One plant area of a safety section: the area number and what it is called on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct SafetyArea {
    pub area: u8,
    pub title: String,
}

/// A problem with the input, named for the person who typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineupError(pub String);

impl std::fmt::Display for LineupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LineupError {}

/// The five spec files as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecTexts {
    pub example: String,
    pub devices: String,
    pub drawing: String,
    pub wiring: String,
    pub cabinet: String,
}

impl SpecTexts {
    /// Parses the texts the way the app parses a shipped example.
    pub fn parse(&self) -> Result<Spec, SpecError> {
        Spec::parse(&SpecSources {
            example: &self.example,
            devices: &self.devices,
            drawing: &self.drawing,
            wiring: &self.wiring,
            cabinet: &self.cabinet,
        })
    }
}

/// Catalogue rows by key (maker, order number).
pub fn parts(key: &str) -> Option<Catalog> {
    Some(match key {
        "mpcb_5" => ("Siemens", "3RV2011-1FA10"),
        "mpcb_10" => ("Siemens", "3RV2011-1JA10"),
        "k_4kw" => ("Siemens", "3RT2016-1BB41"),
        "m_22" => ("Siemens", "1LE1003-0EB42-2AA4"),
        "m_4" => ("Generic", "GEN-MOT-4K0"),
        "m_75" => ("Generic", "GEN-MOT-7K5"),
        "stop" => ("Siemens", "3SU1100-0AB20-1CA0"),
        "start" => ("Siemens", "3SU1100-0AB40-1BA0"),
        "lamp" => ("Generic", "GEN-LAMP-22-G"),
        "cable_4g15" => ("Lapp", "1119304"),
        "vfd_22" => ("Generic", "GEN-VFD-2K2"),
        "vfd_75" => ("Generic", "GEN-VFD-7K5"),
        _ => return None,
    })
}

/// A 2.2 kW direct-on-line feeder kind.
pub fn dol_22() -> FeederKind {
    FeederKind {
        starter: Starter::Dol,
        mpcb: "mpcb_5",
        contactor: "k_4kw",
        motor: "m_22",
        cable: "cable_4g15",
        drive: None,
        motor_mm2: 1.5,
    }
}

/// A 4 kW direct-on-line feeder kind.
pub fn dol_4() -> FeederKind {
    FeederKind {
        mpcb: "mpcb_10",
        motor: "m_4",
        ..dol_22()
    }
}

/// A 2.2 kW feeder on a frequency drive.
pub fn drive_22() -> FeederKind {
    FeederKind {
        starter: Starter::Drive,
        cable: "cable_4g15s",
        drive: Some("vfd_22"),
        ..dol_22()
    }
}

/// A 7.5 kW feeder on a frequency drive (25 A planning breaker and contactor).
pub fn drive_75() -> FeederKind {
    FeederKind {
        starter: Starter::Drive,
        mpcb: "mpcb25",
        contactor: "k25",
        motor: "m_75",
        cable: "cable_5g4s",
        drive: Some("vfd_75"),
        motor_mm2: 6.0,
    }
}

/// An 11 kW star-delta feeder (25 A planning breaker and contactors, 6-terminal motor).
pub fn star_delta_11() -> FeederKind {
    FeederKind {
        starter: Starter::StarDelta,
        mpcb: "mpcb25",
        contactor: "k25",
        motor: "m_11",
        cable: "cable_7g6",
        drive: None,
        motor_mm2: 6.0,
    }
}

fn group(count: usize, name: &str, kind: FeederKind, cable_length_m: f64) -> FeederGroup {
    FeederGroup {
        count,
        name: name.to_owned(),
        kind,
        cable_length_m,
    }
}

/// The production hall MCC: 21 feeders, 125 A incomer, 25 kA.
pub fn hall() -> Lineup {
    Lineup {
        remote: Vec::new(),
        id: "production-hall-mcc".into(),
        name: "Production hall MCC (example)".into(),
        description: "Production hall motor control centre in four enclosures (an incoming section and three feeder sections): 125 A incoming switch, 24 V DC control, 21 motor \
feeders (11 direct-on-line, 10 on frequency drives with screened motor cables), one emergency stop per bay of three \
feeders, power and control pages for every three feeders, laid-out cabinets with heat and parts list. Maker parts are from \
the starter catalogue; parts marked generic have planning values only. The 400 V / 25 kA supply, ratings and cable \
lengths are planning values to replace with your own. Illustration only, not a verified design."
            .into(),
        plant: "=PHM".into(),
        short_circuit_ka: 25.0,
        incomer: Incomer {
            article: "SD-3P-125A",
            rated_a: 125,
            supply_mm2: 35.0,
            cable: "CABLE-5G35",
        },
        psu: Some(("Generic", "GEN-PSU-24V20A")),
        cabinet: CabinetIntent {
            duct_allowance: 0.3,
            front_clearance_mm: 1800.0,
            ..CabinetIntent::default()
        },
        groups: Vec::new(),
        sections: vec![
            feeders_section("+CAB2", "Conveyors", vec![group(7, "Conveyor", dol_22(), 30.0)]),
            feeders_section(
                "+CAB3",
                "Fans and blowers",
                vec![group(4, "Blower", drive_75(), 45.0), group(4, "Extraction fan", dol_4(), 40.0)],
            ),
            feeders_section("+CAB4", "Process pumps", vec![group(6, "Process pump", drive_22(), 35.0)]),
        ],
        busbar_a: 250.0,
        power_per_page: 3,
        plan: vec![
            FeederPlan {
                group: "Conveyor",
                supply_mm2: 4.0,
                motor_mm2: 4.0,
                cable: Some(("CABLE-4G4", "Motor cable 4G4 mm\u{b2}")),
                setting_a: None,
            },
            FeederPlan {
                group: "Extraction fan",
                supply_mm2: 2.5,
                motor_mm2: 2.5,
                cable: Some(("CABLE-4G2.5", "Motor cable 4G2.5 mm\u{b2}")),
                setting_a: Some(8.5),
            },
            FeederPlan {
                group: "Process pump",
                supply_mm2: 4.0,
                motor_mm2: 1.5,
                cable: None,
                setting_a: None,
            },
            FeederPlan {
                group: "Blower",
                supply_mm2: 10.0,
                motor_mm2: 10.0,
                cable: Some((
                    "CABLE-4G10-SCREENED",
                    "Motor cable 4G10 mm\u{b2} plus screen, for frequency drives",
                )),
                setting_a: None,
            },
        ],
        spares: 0,
    }
}

impl SectionDef {
    fn in_area(mut self, area: u8) -> Self {
        self.area = Some(area);
        self
    }
}

fn feeders_section(location: &str, title: &str, groups: Vec<FeederGroup>) -> SectionDef {
    SectionDef {
        location: location.to_owned(),
        title: title.to_owned(),
        content: SectionContent::Feeders(groups),
        area: None,
        spares: 0,
    }
}

/// The process site: ten enclosures, 51 motors (24 on drives), PLC section, 400 A incomer, 50 kA.
pub fn process_site() -> Lineup {
    Lineup {
        remote: Vec::new(),
        id: "process-site".into(),
        name: "Process site (example)".into(),
        description: r#"A whole process site in one cabinet lineup: an incoming section with the 400 A main switch and the 24 V supply, and seven feeder sections of eight motors (four in each blower hall) and a ninth section of three 11 kW compressors on star-delta starters, 51 motors in all, and a PLC section (CPU, 16 running-feedback inputs, 8 field inputs, 8 outputs, 4 analog inputs) and a safety relay section (one two-channel emergency stop chain per plant area, a manual reset and two redundant contactors that drop the area's control supply) (raw water and process pumps and blowers on frequency drives with screened motor cables, mixers, conveyors and fans direct-on-line). Each section is its own enclosure (+CAB1 to +CAB11), sized from its parts, heat-checked and given its own cable entries and busbar; one emergency stop per bay of three feeders drops the control circuits of that bay. Maker parts are from the starter catalogue; parts marked generic have planning values only. The 400 V / 50 kA supply, ratings and cable lengths are planning values to replace with your own. Illustration, not a safety design."#
            .into(),
        plant: "=PRS".into(),
        short_circuit_ka: 50.0,
        incomer: Incomer {
            article: "SD-3P-400A",
            rated_a: 400,
            supply_mm2: 120.0,
            cable: "CABLE-5G120",
        },
        psu: Some(("Generic", "GEN-PSU-24V20A")),
        cabinet: CabinetIntent {
            duct_allowance: 0.3,
            front_clearance_mm: 1800.0,
            ..CabinetIntent::default()
        },
        groups: Vec::new(),
        sections: vec![
            feeders_section("+CAB2", "Raw water pumps", vec![group(8, "Raw water pump", drive_22(), 48.0)]).in_area(1),
            feeders_section("+CAB3", "Process pumps", vec![group(8, "Process pump", drive_22(), 36.0)]).in_area(2),
            feeders_section("+CAB4", "Blowers hall A", vec![group(4, "Blower", drive_75(), 28.0)]).in_area(3),
            feeders_section("+CAB5", "Blowers hall B", vec![group(4, "Blower", drive_75(), 28.0)]).in_area(3),
            feeders_section("+CAB6", "Mixers and scrapers", vec![group(8, "Mixer", dol_4(), 40.0)]).in_area(4),
            feeders_section("+CAB7", "Conveyors", vec![group(8, "Conveyor", dol_22(), 52.0)]).in_area(4),
            feeders_section(
                "+CAB8",
                "Fans and utilities",
                vec![group(4, "Extraction fan", dol_4(), 32.0), group(4, "Utility drive", dol_22(), 24.0)],
            )
            .in_area(4),
            feeders_section(
                "+CAB9",
                "Large motors, star-delta",
                vec![group(3, "Compressor", star_delta_11(), 26.0)],
            )
            .in_area(4),
            SectionDef {
                location: "+CAB10".into(),
                title: "PLC and I/O".into(),
                content: SectionContent::Plc,
                area: None,
                spares: 0,
            },
            SectionDef {
                location: "+CAB11".into(),
                title: "Safety relays".into(),
                content: SectionContent::Safety(
                    [
                        (1, "raw water pumps"),
                        (2, "process pumps"),
                        (3, "blower halls"),
                        (4, "mixers, conveyors and utilities"),
                    ]
                    .iter()
                    .map(|(area, title)| SafetyArea {
                        area: *area,
                        title: (*title).to_owned(),
                    })
                    .collect(),
                ),
                area: None,
                spares: 0,
            },
        ],
        busbar_a: 250.0,
        power_per_page: 3,
        plan: Vec::new(),
        spares: 0,
    }
}

// -- text helpers ---------------------------------------------------------------------------

fn q(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    )
}

/// A float the way the shipped files write it (`40.0`, `0.75`).
fn num(v: f64) -> String {
    format!("{v:?}")
}

const REASON: &str = "no maker part chosen; planning values only (the starter catalogue holds no article of this rating)";

#[derive(Clone)]
struct Elem {
    kind: &'static str,
    page: String,
    id: String,
    symbol: Option<String>,
    potential: Option<String>,
    strip: Option<String>,
    name: Option<String>,
    tag: Option<String>,
    card: Option<String>,
    channel: Option<String>,
    signal: Option<String>,
    /// Order number of the terminal block where it is not the strip's.
    part: Option<String>,
    /// The words of a `text` element.
    text: Option<String>,
    at: (f64, f64),
    down: bool,
    leaves_down: bool,
    pe: bool,
}

struct Wire {
    page: String,
    a: String,
    b: String,
    mm2: Option<f64>,
    via: Vec<(f64, f64)>,
    cable: Option<String>,
}

struct Article {
    id: String,
    description: String,
    size: (f64, f64, f64),
    loss_w: f64,
    props: Vec<(&'static str, f64)>,
}

enum Part {
    Article(String),
    Catalog(Catalog),
}

struct Device {
    tag: String,
    description: String,
    part: Part,
    text_props: Vec<(&'static str, &'static str)>,
    /// Numeric device properties (`[device.props]`: `power_kw`, `delay`).
    num_props: Vec<(&'static str, f64)>,
}

struct CableRow {
    tag: String,
    cores: Vec<&'static str>,
    mm2: f64,
    length_m: f64,
    description: String,
    shields: Vec<&'static str>,
}

struct Card {
    tag: String,
    /// The I/O station the card sits in; empty for the rack of the CPU.
    station: String,
    description: String,
    channels: &'static str,
    order: &'static str,
    part_description: &'static str,
    loss_w: f64,
    slot: usize,
    /// First input and output byte where the generator sets them (remote nodes).
    start: [Option<u32>; 2],
}

struct Block {
    page: String,
    strip: String,
    mm2: f64,
    /// Rating of the main switch behind the supply terminals, A.
    protection_a: Option<f64>,
}

/// The drawing state: what the Python `Spec` helper holds.
struct Draft {
    plant: String,
    /// The enclosure whose tags, pages and strips are being drawn.
    cur: String,
    n: usize,
    potentials: Vec<(String, String)>,
    /// Page name, title, the enclosure it is filed under.
    pages: Vec<(String, String, String)>,
    cards: Vec<Card>,
    strips: Vec<(String, u32)>,
    /// Strips whose cable no terminal block holds: it lands on the device.
    direct_strips: Vec<String>,
    /// The rating of the protection in front of the feeder being drawn, A.
    feeder_a: Option<f64>,
    /// The largest conductor on a strip, where it needs more than the usual block.
    strip_mm2: std::collections::BTreeMap<String, f64>,
    elements: Vec<Elem>,
    wires: Vec<Wire>,
    cables: Vec<CableRow>,
    articles: Vec<Article>,
    devices: Vec<Device>,
    cable_parts: Vec<(String, Part)>,
    blocks: Vec<Block>,
    /// The `[properties]` table of example.toml (cog texts).
    properties: Vec<(String, String)>,
}

impl Draft {
    /// An empty drawing of the enclosure `cur` of `plant`, with the potentials every project has.
    fn new(plant: String, cur: String) -> Draft {
        Draft {
            plant,
            cur,
            n: 0,
            potentials: [
                ("L1", "line"),
                ("L2", "line"),
                ("L3", "line"),
                ("N", "neutral"),
                ("PE", "protective_earth"),
                ("+24V", "dc_positive"),
                ("0V", "dc_negative"),
            ]
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
            pages: Vec::new(),
            cards: Vec::new(),
            strips: Vec::new(),
            direct_strips: Vec::new(),
            feeder_a: None,
            strip_mm2: std::collections::BTreeMap::new(),
            elements: Vec::new(),
            wires: Vec::new(),
            cables: Vec::new(),
            articles: Vec::new(),
            devices: Vec::new(),
            cable_parts: Vec::new(),
            blocks: Vec::new(),
            properties: Vec::new(),
        }
    }

    fn eid(&mut self, prefix: char) -> String {
        self.n += 1;
        format!("{prefix}{}", self.n)
    }

    fn tag(&self, s: &str) -> String {
        format!("{}-{s}", self.cur)
    }

    fn page(&mut self, title: &str) -> String {
        let name = (self.pages.len() + 1).to_string();
        self.pages
            .push((name.clone(), title.to_owned(), self.cur.clone()));
        name
    }

    fn potential(&mut self, name: &str, kind: &str) {
        if self.potentials.iter().all(|(n, _)| n != name) {
            self.potentials.push((name.to_owned(), kind.to_owned()));
        }
    }

    fn strip(&mut self, number: u32) -> String {
        let tag = format!("{}-X{number}", self.cur);
        if self.strips.iter().all(|(t, _)| *t != tag) {
            self.strips.push((tag.clone(), 0));
        }
        tag
    }

    /// Notes that conductors of `mm2` land on `strip`.
    fn strip_takes(&mut self, strip: &str, mm2: f64) {
        let max = self.strip_mm2.entry(strip.to_owned()).or_insert(mm2);
        *max = max.max(mm2);
    }

    fn base(&mut self, kind: &'static str, prefix: char, page: &str, at: (f64, f64)) -> Elem {
        Elem {
            kind,
            page: page.to_owned(),
            id: self.eid(prefix),
            symbol: None,
            potential: None,
            strip: None,
            name: None,
            tag: None,
            card: None,
            channel: None,
            signal: None,
            part: None,
            text: None,
            at,
            down: false,
            leaves_down: false,
            pe: false,
        }
    }

    fn sym(&mut self, page: &str, symbol: &str, at: (f64, f64), tag: String) -> String {
        let mut e = self.base("symbol", 's', page, at);
        e.symbol = Some(symbol.to_owned());
        e.tag = Some(tag);
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    fn feed(&mut self, page: &str, pot: &str, at: (f64, f64), pe: bool) -> String {
        self.feed_dir(page, pot, at, pe, false)
    }

    fn feed_dir(&mut self, page: &str, pot: &str, at: (f64, f64), pe: bool, down: bool) -> String {
        let mut e = self.base("feed", 'f', page, at);
        e.potential = Some(pot.to_owned());
        e.pe = pe;
        e.down = down;
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    fn term(&mut self, page: &str, strip: &str, name: &str, at: (f64, f64), pe: bool) -> String {
        let mut e = self.base("terminal", 't', page, at);
        if let Some(row) = self.strips.iter_mut().find(|(t, _)| t == strip) {
            row.1 += 1;
        }
        e.strip = Some(strip.to_owned());
        e.name = Some(name.to_owned());
        if pe {
            e.symbol = Some("terminal_pe".to_owned());
        }
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    /// [`Draft::term`] for a terminal of the feeder being drawn: the block that holds the
    /// conductor `mm2` and the rating of its protection (`novo_parts::pick_terminal`), where that
    /// is not the strip's standard UT 2,5.
    fn term_sized(
        &mut self,
        page: &str,
        strip: &str,
        name: &str,
        at: (f64, f64),
        pe: bool,
        mm2: f64,
    ) -> String {
        let id = self.term(page, strip, name, at, pe);
        if self.feeder_a.is_none() {
            return id;
        }
        let kind = if pe {
            novo_core::TerminalKind::ProtectiveEarth
        } else {
            novo_core::TerminalKind::Feedthrough
        };
        // A PE terminal is sized by its conductor alone.
        let amps = if pe { None } else { self.feeder_a };
        if let Some(size) = novo_parts::pick_terminal(mm2, amps)
            && size.type_number != "UT 2,5"
            && let Some(order) = size.order_number(kind)
            && let Some(e) = self.elements.last_mut()
        {
            e.part = Some(order.to_owned());
        }
        id
    }

    /// A PLC channel symbol (`DI 3`) of a card declared with `plc_card`.
    fn channel(
        &mut self,
        page: &str,
        card: &str,
        channel: &str,
        symbol: &str,
        at: (f64, f64),
    ) -> String {
        let mut e = self.base("channel", 's', page, at);
        e.card = Some(card.to_owned());
        e.channel = Some(channel.to_owned());
        e.symbol = Some(symbol.to_owned());
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    /// Gives the channel drawn as `id` its signal name, shown on the page with its address.
    fn name_channel(&mut self, id: &str, signal: &str) {
        if let Some(e) = self.elements.iter_mut().find(|e| e.id == id) {
            e.signal = Some(signal.to_owned());
        }
    }

    /// A free line of text on the page.
    fn text(&mut self, page: &str, words: &str, at: (f64, f64)) {
        let mut e = self.base("text", 'x', page, at);
        e.text = Some(words.to_owned());
        self.elements.push(e);
    }

    fn junction(&mut self, page: &str, at: (f64, f64)) -> String {
        let e = self.base("junction", 'j', page, at);
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    fn wire(
        &mut self,
        page: &str,
        a: &str,
        b: &str,
        mm2: f64,
        via: &[(f64, f64)],
        cable: Option<&str>,
    ) {
        self.wires.push(Wire {
            page: page.to_owned(),
            a: a.to_owned(),
            b: b.to_owned(),
            mm2: Some(mm2),
            via: via.to_vec(),
            cable: cable.map(str::to_owned),
        });
    }

    /// The start release relay article, registered the first time a feeder uses it.
    fn release_relay(&mut self, tag: String, n: usize) {
        if self.articles.iter().all(|a| a.id != "RELAY-4CO-24VDC") {
            self.article(
                "RELAY-4CO-24VDC",
                "Interface relay 4 changeover, 24 V DC coil",
                (27.0, 78.0, 70.0),
                1.0,
                &[("max_ambient_c", 60.0)],
            );
        }
        self.device(
            tag,
            format!("Feeder {n} start release relay"),
            Part::Article("RELAY-4CO-24VDC".into()),
        );
    }

    fn article(
        &mut self,
        id: &str,
        description: &str,
        size: (f64, f64, f64),
        loss_w: f64,
        props: &[(&'static str, f64)],
    ) {
        self.articles.push(Article {
            id: id.to_owned(),
            description: description.to_owned(),
            size,
            loss_w,
            props: props.to_vec(),
        });
    }

    /// A device at `+FLD` is out on the machine. Motors and actuators are
    /// read so from their letter code; a switch or a reactor there has to say
    /// it, or it is listed and placed as a part of the cabinet. Pilot devices
    /// (S, H, P) are left to the door rules.
    fn field_devices_stay_in_the_field(&mut self) {
        for d in &mut self.devices {
            let code = d.tag.rsplit('-').next().unwrap_or("");
            if d.tag.contains("+FLD-")
                && !code.starts_with(['M', 'Y', 'S', 'H', 'P'])
                && !d.text_props.iter().any(|(k, _)| *k == "mounting_site")
            {
                d.text_props.push(("mounting_site", "field"));
            }
        }
    }

    fn device(&mut self, tag: String, description: String, part: Part) {
        self.devices.push(Device {
            tag,
            description,
            part,
            text_props: Vec::new(),
            num_props: Vec::new(),
        });
    }

    /// A device that carries text properties (`sim.cog`).
    fn device_with(
        &mut self,
        tag: String,
        description: String,
        part: Part,
        text_props: &[(&'static str, &'static str)],
    ) {
        self.devices.push(Device {
            tag,
            description,
            part,
            text_props: text_props.to_vec(),
            num_props: Vec::new(),
        });
    }

    /// A device that carries numeric properties (`power_kw`, a timer's `delay`).
    fn device_num(
        &mut self,
        tag: String,
        description: String,
        part: Part,
        num_props: &[(&'static str, f64)],
    ) {
        self.devices.push(Device {
            tag,
            description,
            part,
            text_props: Vec::new(),
            num_props: num_props.to_vec(),
        });
    }

    /// The control supply of a feeder page: a 24 V feed, or for a plant area (`AREA<n>.24V`) an
    /// interruption point. The safety relay of the area leaves it by name and it is no source, so
    /// the feeders of the area are live only while both safety contactors are closed.
    fn supply(&mut self, page: &str, pot: &str, at: (f64, f64), down: bool) -> String {
        if !(pot.starts_with("AREA") || pot.ends_with(".24V")) {
            return self.feed_dir(page, pot, at, false, down);
        }
        let mut e = self.base("interruption", 'f', page, at);
        e.name = Some(pot.to_owned());
        e.leaves_down = !down;
        let id = e.id.clone();
        self.elements.push(e);
        id
    }
}

pub(super) fn cat(key: &str) -> Result<Catalog, LineupError> {
    parts(key).ok_or_else(|| LineupError(format!("unknown catalogue part {key}")))
}

/// Blank modules for reserved feeder places: a motor protection breaker and a contactor of room,
/// no wires, so the cabinet is sized and planned with the places the user asked to keep free.
fn spare_places(s: &mut Draft, count: usize, first_no: usize) {
    if count == 0 {
        return;
    }
    if s.articles.iter().all(|a| a.id != "SPARE-FEEDER") {
        s.article(
            "SPARE-FEEDER",
            "Reserved feeder place: blank module of the size of a motor starter (planning)",
            (90.0, 200.0, 120.0),
            0.0,
            &[("max_ambient_c", 60.0)],
        );
    }
    for k in 0..count {
        s.device_with(
            s.tag(&format!("A{}", first_no + k)),
            format!("Spare feeder place {}", k + 1),
            Part::Article("SPARE-FEEDER".into()),
            &[("reserved", "yes")],
        );
    }
}

fn planning_articles(s: &mut Draft) {
    s.article(
        "ESTOP-22MM-2NC",
        "Emergency stop mushroom 22 mm, twist release, 2 NC",
        (40.0, 60.0, 60.0),
        0.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "MPCB-20-25A",
        "Motor protection circuit breaker, 20 to 25 A",
        (55.0, 97.0, 97.0),
        12.0,
        &[
            ("max_ambient_c", 60.0),
            ("poles", 3.0),
            ("rated_current_a", 25.0),
        ],
    );
    s.article(
        "CONT-3P-25A-24VDC",
        "Contactor 3 pole, AC-3 25 A / 11 kW at 400 V, coil 24 V DC",
        (45.0, 85.0, 93.0),
        5.5,
        &[
            ("max_ambient_c", 60.0),
            ("ac3_current_a", 25.0),
            ("poles", 3.0),
            ("rated_power_kw", 11.0),
        ],
    );
    s.article(
        "TIMER-ON-24VDC",
        "Time relay, on-delay 0.5 to 30 s, 24 V DC, 1 changeover",
        (22.5, 78.0, 100.0),
        1.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "MOTOR-11KW-4P-IE3",
        "Three phase induction motor 11 kW, 4 pole, IE3, 400/690 V, 6 terminals",
        (260.0, 220.0, 400.0),
        0.0,
        &[("rated_current_a", 21.5), ("rated_power_kw", 11.0)],
    );
    s.article(
        "CABLE-7G6",
        "Motor cable 7G6 mm\u{b2} (6 cores and PE for star-delta)",
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
    s.article(
        "CABLE-4G1.5-SCREENED",
        "Motor cable 4G1.5 mm\u{b2}, screened, for frequency drives",
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
    s.article(
        "CABLE-4G6-SCREENED",
        "Motor cable 4G6 mm\u{b2} plus screen, for frequency drives",
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
}

/// Breaker, contactor, (drive), terminals and motor of one feeder on a power page. Returns the
/// cable tag, its cores and its shield cores.
#[allow(clippy::too_many_arguments)]
fn power_column(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    strip: &str,
    starter: Starter,
    mm2_in: f64,
    mm2_motor: f64,
) -> (String, Vec<&'static str>, Vec<&'static str>) {
    let l: Vec<String> = ["L1", "L2", "L3"]
        .iter()
        .enumerate()
        .map(|(i, p)| s.feed(page, p, (x0 + 8.0 * i as f64, 24.0), false))
        .collect();
    let qq = s.sym(
        page,
        "iec/protection/motor_protection_breaker",
        (x0, 48.0),
        s.tag(&format!("Q{n}")),
    );
    let k = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0, 84.0),
        s.tag(&format!("K{n}")),
    );
    for (i, pin) in ["1", "3", "5"].iter().enumerate() {
        s.wire(
            page,
            &format!("{}:1", l[i]),
            &format!("{qq}:{pin}"),
            mm2_in,
            &[],
            None,
        );
    }
    for i in 0..3 {
        s.wire(
            page,
            &format!("{qq}:{}", 2 * i + 2),
            &format!("{k}:{}", 2 * i + 1),
            mm2_in,
            &[],
            None,
        );
    }
    let cable = format!("{}-W{n}", s.plant);
    let motor_tag = format!("{}+FLD-M{n}", s.plant);
    if starter == Starter::Dol {
        let fpe = s.feed(page, "PE", (x0 + 24.0, 24.0), true);
        let ty = 124.0;
        let mut t: Vec<String> = "UVW"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                s.term_sized(
                    page,
                    strip,
                    &format!("{n}{c}"),
                    (x0 + 8.0 * i as f64, ty),
                    false,
                    mm2_motor,
                )
            })
            .collect();
        t.push(s.term_sized(
            page,
            strip,
            &format!("{n}PE"),
            (x0 + 24.0, ty),
            true,
            mm2_motor,
        ));
        let m = s.sym(page, "iec/motors/motor_3ph", (x0, 160.0), motor_tag);
        for (i, term) in t.iter().take(3).enumerate() {
            s.wire(
                page,
                &format!("{k}:{}", 2 * i + 2),
                &format!("{term}:1"),
                mm2_in,
                &[],
                None,
            );
        }
        s.wire(
            page,
            &format!("{fpe}:1"),
            &format!("{}:1", t[3]),
            mm2_in,
            &[],
            None,
        );
        for (i, pin) in ["U1", "V1", "W1", "PE"].iter().enumerate() {
            s.wire(
                page,
                &format!("{}:2", t[i]),
                &format!("{m}:{pin}"),
                mm2_motor,
                &[],
                Some(&cable),
            );
        }
        (cable, vec!["BK", "BN", "GY", "GNYE"], vec![])
    } else if starter == Starter::Soft {
        let u = s.sym(
            page,
            "iec/drives/soft_starter",
            (x0, 120.0),
            s.tag(&format!("U{n}")),
        );
        for (i, pin) in ["1L1", "3L2", "5L3"].iter().enumerate() {
            s.wire(
                page,
                &format!("{k}:{}", 2 * i + 2),
                &format!("{u}:{pin}"),
                mm2_in,
                &[],
                None,
            );
        }
        let fpe = s.feed(page, "PE", (x0 + 24.0, 100.0), true);
        let ty = 168.0;
        let mut t: Vec<String> = "UVW"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                s.term_sized(
                    page,
                    strip,
                    &format!("{n}{c}"),
                    (x0 + 8.0 * i as f64, ty),
                    false,
                    mm2_motor,
                )
            })
            .collect();
        t.push(s.term_sized(
            page,
            strip,
            &format!("{n}PE"),
            (x0 + 24.0, ty),
            true,
            mm2_motor,
        ));
        let m = s.sym(page, "iec/motors/motor_3ph", (x0, 224.0), motor_tag);
        for (i, pin) in ["2T1", "4T2", "6T3"].iter().enumerate() {
            s.wire(
                page,
                &format!("{u}:{pin}"),
                &format!("{}:1", t[i]),
                mm2_motor,
                &[],
                None,
            );
        }
        s.wire(
            page,
            &format!("{fpe}:1"),
            &format!("{}:1", t[3]),
            mm2_motor,
            &[(x0 + 24.0, 140.0)],
            None,
        );
        for (i, pin) in ["U1", "V1", "W1", "PE"].iter().enumerate() {
            s.wire(
                page,
                &format!("{}:2", t[i]),
                &format!("{m}:{pin}"),
                mm2_motor,
                &[],
                Some(&cable),
            );
        }
        (cable, vec!["BK", "BN", "GY", "GNYE"], vec![])
    } else {
        let u = s.sym(
            page,
            "iec/drives/frequency_converter",
            (x0, 120.0),
            s.tag(&format!("U{n}")),
        );
        for i in 0..3 {
            s.wire(
                page,
                &format!("{k}:{}", 2 * i + 2),
                &format!("{u}:L{}", i + 1),
                mm2_in,
                &[],
                None,
            );
        }
        let fp2 = s.feed(page, "PE", (x0 + 24.0, 100.0), true);
        s.wire(
            page,
            &format!("{fp2}:1"),
            &format!("{u}:PE"),
            mm2_in,
            &[],
            None,
        );
        let ty = 168.0;
        let mut t: Vec<String> = "UVW"
            .chars()
            .enumerate()
            .map(|(i, c)| {
                s.term_sized(
                    page,
                    strip,
                    &format!("{n}{c}"),
                    (x0 + 8.0 * i as f64, ty),
                    false,
                    mm2_motor,
                )
            })
            .collect();
        t.push(s.term_sized(
            page,
            strip,
            &format!("{n}PE"),
            (x0 + 24.0, ty),
            true,
            mm2_motor,
        ));
        let tsh = s.term_sized(
            page,
            strip,
            &format!("{n}SH"),
            (x0 + 32.0, ty),
            true,
            mm2_motor,
        );
        let fsh = s.feed(page, "PE", (x0 + 32.0, 148.0), true);
        let m = s.sym(page, "iec/motors/motor_3ph", (x0, 224.0), motor_tag);
        for (i, pin) in ["U", "V", "W"].iter().enumerate() {
            s.wire(
                page,
                &format!("{u}:{pin}"),
                &format!("{}:1", t[i]),
                mm2_motor,
                &[],
                None,
            );
        }
        s.wire(
            page,
            &format!("{u}:PE2"),
            &format!("{}:1", t[3]),
            mm2_motor,
            &[],
            None,
        );
        for (i, pin) in ["U1", "V1", "W1", "PE"].iter().enumerate() {
            s.wire(
                page,
                &format!("{}:2", t[i]),
                &format!("{m}:{pin}"),
                mm2_motor,
                &[],
                Some(&cable),
            );
        }
        s.wire(
            page,
            &format!("{fsh}:1"),
            &format!("{tsh}:1"),
            mm2_motor,
            &[],
            None,
        );
        s.wire(
            page,
            &format!("{tsh}:2"),
            &format!("{m}:PE"),
            mm2_motor,
            &[(x0 + 32.0, 224.0)],
            Some(&cable),
        );
        (cable, vec!["U", "V", "W", "GNYE", "SH"], vec!["SH"])
    }
}

/// Stop chain, start release relay `K<n>8`, start with hold contact, coil and running lamp of
/// feeder `n`. The relay comes in only through the stop chain (emergency stop, stop, breaker
/// contact) and the break half of the Start button, then holds itself; the contactor can only be
/// started through the relay's make contact. A Start that is held or stuck while the emergency
/// stop is reset, the breaker is switched back on or the supply returns therefore starts nothing:
/// the button has to be released first.
#[allow(clippy::too_many_arguments)]
fn control_column(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    first_on_page: bool,
    zone: &str,
    s0_pins: (&str, &str),
    pot: &str,
    auto: bool,
) {
    let rel = format!("K{n}8");
    s.release_relay(s.tag(&rel), n);
    let f24 = s.supply(page, pot, (x0, 24.0), false);
    let s0 = if first_on_page {
        s.sym(
            page,
            "iec/operators/emergency_stop",
            (x0, 40.0),
            s.tag(zone),
        )
    } else {
        s.sym(page, "iec/contacts/nc", (x0, 40.0), s.tag(zone))
    };
    let stop = s.sym(
        page,
        "iec/operators/pushbutton_nc",
        (x0, 64.0),
        s.tag(&format!("S{n}1")),
    );
    let qa = s.sym(page, "iec/contacts/nc", (x0, 88.0), s.tag(&format!("Q{n}")));
    let j1 = s.junction(page, (x0, 112.0));
    // The break half of the Start button (one make and one break contact), and the relay's own
    // contact in parallel with it.
    let start_nc = s.sym(
        page,
        "iec/contacts/nc",
        (x0, 120.0),
        s.tag(&format!("S{n}2")),
    );
    let rhold = s.sym(page, "iec/contacts/no", (x0 + 16.0, 120.0), s.tag(&rel));
    let j2 = s.junction(page, (x0, 144.0));
    let rcoil = s.sym(page, "iec/coils/relay", (x0, 160.0), s.tag(&rel));
    let rf0 = s.feed_dir(page, "0V", (x0, 180.0), false, true);

    // Run rung: the release relay's make contact, then Start or the contactor's own contact.
    let xr = x0 + 44.0;
    let f24b = s.supply(page, pot, (xr, 24.0), false);
    let rrun = s.sym(page, "iec/contacts/no", (xr, 40.0), s.tag(&rel));
    let j3 = s.junction(page, (xr, 64.0));
    let start = s.sym(
        page,
        "iec/operators/pushbutton_no",
        (xr, 72.0),
        s.tag(&format!("S{n}2")),
    );
    // With a controller, the selector's break contact keeps the hold contact out on Auto, so
    // the controller's relay both starts and stops the motor.
    let below = if auto { 24.0 } else { 0.0 };
    let hand = auto.then(|| {
        s.sym(
            page,
            "iec/contacts/nc",
            (xr + 16.0, 72.0),
            s.tag(&format!("S{n}3")),
        )
    });
    let hold = s.sym(
        page,
        "iec/contacts/no",
        (xr + 16.0, 72.0 + below),
        s.tag(&format!("K{n}")),
    );
    let plc = auto.then(|| {
        let on = s.sym(
            page,
            "iec/contacts/no",
            (xr + 36.0, 72.0),
            s.tag(&format!("S{n}3")),
        );
        let relay = s.sym(
            page,
            "iec/contacts/no",
            (xr + 36.0, 96.0),
            s.tag(&format!("K{n}9")),
        );
        (on, relay)
    });
    let j4 = s.junction(page, (xr, 96.0 + below));
    let coil = s.sym(
        page,
        "iec/coils/contactor",
        (xr, 112.0 + below),
        s.tag(&format!("K{n}")),
    );
    let f0 = s.feed_dir(page, "0V", (xr, 132.0 + below), false, true);

    let xl = x0 + if auto { 104.0 } else { 84.0 };
    let l24 = s.feed(page, "+24V", (xl, 24.0), false);
    let lk = s.sym(page, "iec/contacts/no", (xl, 40.0), s.tag(&format!("K{n}")));
    let lamp = s.sym(
        page,
        "iec/signalling/lamp_green",
        (xl, 64.0),
        s.tag(&format!("H{n}")),
    );
    let l0 = s.feed_dir(page, "0V", (xl, 84.0), false, true);

    let w = |s: &mut Draft, a: String, b: String, via: &[(f64, f64)]| {
        s.wire(page, &a, &b, 0.75, via, None)
    };
    w(s, format!("{f24}:1"), format!("{s0}:{}", s0_pins.0), &[]);
    w(s, format!("{s0}:{}", s0_pins.1), format!("{stop}:11"), &[]);
    w(s, format!("{stop}:12"), format!("{qa}:11"), &[]);
    w(s, format!("{qa}:12"), j1.clone(), &[]);
    w(s, j1.clone(), format!("{start_nc}:11"), &[]);
    w(s, j1, format!("{rhold}:13"), &[(x0 + 16.0, 112.0)]);
    w(s, format!("{start_nc}:12"), j2.clone(), &[]);
    w(s, format!("{rhold}:14"), j2.clone(), &[(x0 + 16.0, 144.0)]);
    w(s, j2, format!("{rcoil}:A1"), &[]);
    w(s, format!("{rcoil}:A2"), format!("{rf0}:1"), &[]);
    w(s, format!("{f24b}:1"), format!("{rrun}:23"), &[]);
    w(s, format!("{rrun}:24"), j3.clone(), &[]);
    w(s, j3.clone(), format!("{start}:13"), &[]);
    match (hand, plc) {
        (Some(hand), Some((on, relay))) => {
            let j5 = s.junction(page, (xr + 16.0, 64.0));
            let j6 = s.junction(page, (xr + 16.0, 120.0));
            w(s, j3, j5.clone(), &[]);
            w(s, j5.clone(), format!("{hand}:11"), &[]);
            w(s, format!("{hand}:12"), format!("{hold}:13"), &[]);
            w(s, format!("{hold}:14"), j6.clone(), &[]);
            w(s, j5, format!("{on}:23"), &[(xr + 36.0, 64.0)]);
            w(s, format!("{on}:24"), format!("{relay}:13"), &[]);
            w(s, format!("{relay}:14"), j6.clone(), &[(xr + 36.0, 120.0)]);
            w(s, j6, j4.clone(), &[]);
            w(s, format!("{start}:14"), j4.clone(), &[]);
        }
        // The wire order of a feeder with local control only is part of the shipped examples.
        _ => {
            w(s, j3, format!("{hold}:13"), &[(xr + 16.0, 64.0)]);
            w(s, format!("{start}:14"), j4.clone(), &[]);
            w(s, format!("{hold}:14"), j4.clone(), &[(xr + 16.0, 96.0)]);
        }
    }
    w(s, j4, format!("{coil}:A1"), &[]);
    w(s, format!("{coil}:A2"), format!("{f0}:1"), &[]);
    w(s, format!("{l24}:1"), format!("{lk}:23"), &[]);
    w(s, format!("{lk}:24"), format!("{lamp}:X1"), &[]);
    w(s, format!("{lamp}:X2"), format!("{l0}:1"), &[]);
}

fn feeder_devices(
    s: &mut Draft,
    n: usize,
    k: &FeederKind,
    name: &str,
    setting_a: Option<f64>,
) -> Result<(), LineupError> {
    let part = |key: &str| match sizing::article_id(key) {
        Some(id) => Ok(Part::Article(id.to_owned())),
        None => cat(key).map(Part::Catalog),
    };
    if k.mpcb == "mpcb25" {
        s.device(
            s.tag(&format!("Q{n}")),
            format!("{name} motor protection"),
            Part::Article("MPCB-20-25A".into()),
        );
        s.device(
            s.tag(&format!("K{n}")),
            format!("{name} contactor"),
            Part::Article("CONT-3P-25A-24VDC".into()),
        );
    } else {
        s.device(
            s.tag(&format!("Q{n}")),
            format!("{name} motor protection"),
            part(k.mpcb)?,
        );
        s.device(
            s.tag(&format!("K{n}")),
            format!("{name} contactor"),
            part(k.contactor)?,
        );
    }
    // The breaker that was just added is set where the plan says so.
    if let Some(a) = setting_a
        && let Some(q) = s
            .devices
            .iter_mut()
            .rev()
            .find(|d| d.tag.ends_with(&format!("-Q{n}")))
    {
        q.description = format!("{}, set to {} A", q.description, num(a));
        q.num_props.push(("setting_a", a));
    }
    if let Some(d) = k.drive {
        s.device(
            s.tag(&format!("U{n}")),
            format!(
                "{name} {}",
                if k.starter == Starter::Soft {
                    "soft starter"
                } else {
                    "frequency drive"
                }
            ),
            part(d)?,
        );
    }
    s.device(
        format!("{}+FLD-M{n}", s.plant),
        name.to_owned(),
        part(k.motor)?,
    );
    for (t, d, key) in [
        (format!("S{n}1"), "stop", "stop"),
        (format!("S{n}2"), "start", "start"),
        (format!("H{n}"), "running", "lamp"),
    ] {
        s.device(s.tag(&t), format!("{name} {d}"), part(key)?);
    }
    Ok(())
}

fn zone_tag(bay: usize) -> String {
    if bay < 10 {
        format!("S0{bay}")
    } else {
        format!("S{bay}")
    }
}

/// One direct-on-line or drive feeder on a power page: drawing, motor cable and devices.
/// The rating in A of the motor protection breaker a planning key names (`MPCB-32A`,
/// `mpcb_10`, `mpcb25`).
fn breaker_a(key: &str) -> Option<f64> {
    let id = sizing::article_id(key).unwrap_or(key);
    let digits: String = id
        .trim_end_matches(['A', 'a'])
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}

fn power_feeder(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    strip: &str,
    f: &Feeder,
    plan: Option<&FeederPlan>,
) -> Result<(), LineupError> {
    let mm2_in = if f.kind.motor_mm2 < 4.0 {
        2.5
    } else if f.kind.motor_mm2 <= 6.0 {
        6.0
    } else {
        f.kind.motor_mm2
    };
    let mm2_in = plan.map_or(mm2_in, |p| p.supply_mm2);
    let motor_mm2 = plan.map_or(f.kind.motor_mm2, |p| p.motor_mm2);
    s.feeder_a = breaker_a(f.kind.mpcb);
    let (cable, cores, shields) =
        power_column(s, page, x0, n, strip, f.kind.starter, mm2_in, motor_mm2);
    s.feeder_a = None;
    let part = match f.kind.cable {
        key if sizing::article_id(key).is_some() => {
            Part::Article(sizing::article_id(key).unwrap_or_default().to_owned())
        }
        "cable_4g15" => Part::Catalog(cat("cable_4g15")?),
        "cable_4g15s" => Part::Article("CABLE-4G1.5-SCREENED".into()),
        _ => Part::Article("CABLE-4G6-SCREENED".into()),
    };
    let part = match plan.and_then(|p| p.cable) {
        Some((id, description)) => {
            if !s.articles.iter().any(|a| a.id == id) {
                s.article(id, description, (0.0, 0.0, 0.0), 0.0, &[]);
            }
            Part::Article(id.into())
        }
        None => part,
    };
    s.cables.push(CableRow {
        tag: cable.clone(),
        cores,
        mm2: motor_mm2,
        length_m: f.length_m,
        description: format!("{} motor cable", f.name),
        shields,
    });
    s.cable_parts.push((cable, part));
    feeder_devices(s, n, &f.kind, &f.name, plan.and_then(|p| p.setting_a))
}

/// The control column of feeder `n`, the `j`-th on its control page.
fn control_feeder(
    s: &mut Draft,
    page: &str,
    j: usize,
    n: usize,
    zone: &str,
    pot: &str,
    auto: bool,
) {
    let pins = if j == 0 {
        ("11".to_owned(), "12".to_owned())
    } else {
        (format!("{}1", j + 1), format!("{}2", j + 1))
    };
    control_column(
        s,
        page,
        40.0 + 120.0 * j as f64,
        n,
        j == 0,
        zone,
        (&pins.0, &pins.1),
        pot,
        auto,
    );
}

/// The signals between the feeders and their controller, three feeders to a page: the run
/// command comes in to an interface relay, the contactor's contact goes back as feedback.
fn controller_pages(s: &mut Draft, title: &str, list: &[(usize, &RemoteFeeder)]) {
    const HAND_AUTO: &str = "SEL-22MM-HAND-AUTO";
    if list.iter().any(|(_, r)| r.run.is_some()) && s.articles.iter().all(|a| a.id != HAND_AUTO) {
        s.article(
            HAND_AUTO,
            "Selector switch 22 mm, 2 position, 1 make and 1 break contact",
            (40.0, 60.0, 60.0),
            0.0,
            &[],
        );
    }
    for (pi, chunk) in list.chunks(3).enumerate() {
        let page = s.page(&format!("{title}: {}", pi + 1));
        for (j, (n, r)) in chunk.iter().enumerate() {
            let x = 40.0 + 120.0 * j as f64;
            let w = |s: &mut Draft, a: String, b: String| s.wire(&page, &a, &b, 0.75, &[], None);
            if let Some(run) = &r.run {
                let from = station::link(s, &page, (x, 32.0), run, true);
                let tag = s.tag(&format!("K{n}9"));
                let coil = s.sym(&page, "iec/coils/relay", (x, 72.0), tag.clone());
                let zero = s.feed_dir(&page, "0V", (x, 112.0), false, true);
                w(s, format!("{from}:1"), format!("{coil}:A1"));
                w(s, format!("{coil}:A2"), format!("{zero}:1"));
                // The relay is the article of the release relay, listed with every feeder.
                s.device(
                    tag,
                    format!("{} run command relay", r.feeder),
                    Part::Article("RELAY-4CO-24VDC".into()),
                );
                s.device(
                    s.tag(&format!("S{n}3")),
                    format!("{} hand or auto", r.feeder),
                    Part::Article(HAND_AUTO.into()),
                );
            }
            if let Some(feedback) = &r.feedback {
                let from = s.feed(&page, "+24V", (x + 48.0, 32.0), false);
                let contact = s.sym(
                    &page,
                    "iec/contacts/no",
                    (x + 48.0, 72.0),
                    s.tag(&format!("K{n}")),
                );
                let to = station::link(s, &page, (x + 48.0, 112.0), feedback, false);
                w(s, format!("{from}:1"), format!("{contact}:33"));
                w(s, format!("{contact}:34"), format!("{to}:1"));
            }
        }
        if chunk.iter().any(|(_, r)| r.run.is_some()) {
            s.text(
                &page,
                "Auto: the controller starts and stops the motor. Its program must drop the run command after a stop.",
                (40.0, 140.0),
            );
        }
    }
}

struct Feeder {
    name: String,
    kind: FeederKind,
    length_m: f64,
    plan: Option<FeederPlan>,
}

impl Lineup {
    /// A section numbers its feeders, a group of one included (`Pump 1` for the group `Pump`).
    fn remote_of(&self, feeder: &str) -> Option<&RemoteFeeder> {
        self.remote.iter().find(|r| r.feeder == feeder).or_else(|| {
            let group = feeder.strip_suffix(" 1")?;
            self.remote.iter().find(|r| r.feeder == group)
        })
    }

    fn runs(&self, feeder: &str) -> bool {
        self.remote_of(feeder).is_some_and(|r| r.run.is_some())
    }

    fn sectioned(&self) -> bool {
        !self.sections.is_empty()
    }

    fn all_groups(&self) -> Vec<&FeederGroup> {
        let mut out: Vec<&FeederGroup> = self.groups.iter().collect();
        for sec in &self.sections {
            if let SectionContent::Feeders(g) = &sec.content {
                out.extend(g.iter());
            }
        }
        out
    }

    /// Checks the input and says what is wrong in plain words.
    pub fn check(&self) -> Result<(), LineupError> {
        let groups = self.all_groups();
        if groups.iter().all(|g| g.count == 0) {
            return Err(LineupError("a lineup needs at least one feeder".into()));
        }
        if self.sectioned() && !self.groups.is_empty() {
            return Err(LineupError(
                "a lineup with sections keeps its feeders in the sections".into(),
            ));
        }
        if self.power_per_page == 0 {
            return Err(LineupError("a power page holds at least one feeder".into()));
        }
        if self.sectioned() {
            let known = rows::MAIN_SWITCH_A
                .iter()
                .flat_map(|a| {
                    // At 0 kA the switch, above its withstand current the breaker.
                    [0.0, f64::MAX]
                        .into_iter()
                        .filter_map(move |ik| rows::main_incomer_at(0.8 * f64::from(*a), ik))
                })
                .chain(rows::small_section_incomer())
                .filter(|m| m.rated_a == self.incomer.rated_a)
                .find(|m| m.article == self.incomer.article);
            let Some(known) = known else {
                return Err(LineupError(format!(
                    "no planning article for incomer {}",
                    self.incomer.article
                )));
            };
            if known.cable != self.incomer.cable {
                return Err(LineupError(format!(
                    "no planning article for supply cable {}",
                    self.incomer.cable
                )));
            }
        } else {
            let (switches, cables): (&[&str], &[&str]) = (
                &["SD-3P-40A", "SD-3P-63A", "SD-3P-125A"],
                &["CABLE-5G35", "CABLE-5G10", "CABLE-5G16"],
            );
            if !switches.contains(&self.incomer.article) {
                return Err(LineupError(format!(
                    "no planning article for incomer {}",
                    self.incomer.article
                )));
            }
            if !cables.contains(&self.incomer.cable) {
                return Err(LineupError(format!(
                    "no planning article for supply cable {}",
                    self.incomer.cable
                )));
            }
        }
        if self.sectioned() && self.psu.is_none() {
            return Err(LineupError(
                "a lineup with sections names its 24 V supply".into(),
            ));
        }
        for g in groups {
            let planning = g.kind.starter == Starter::StarDelta; // fixed planning articles
            for key in [g.kind.mpcb, g.kind.contactor, g.kind.motor] {
                if planning {
                    break;
                }
                if sizing::article_id(key).is_some() {
                    sizing::check_key(key, "part", &g.name)?;
                } else if !matches!(key, "mpcb25" | "k25") && parts(key).is_none() {
                    return Err(LineupError(format!(
                        "unknown catalogue part {key} in {}",
                        g.name
                    )));
                }
            }
            if let Some(d) = g.kind.drive
                && sizing::article_id(d).is_some()
            {
                sizing::check_key(d, "drive", &g.name)?;
            } else if let Some(d) = g.kind.drive
                && parts(d).is_none()
            {
                return Err(LineupError(format!("unknown drive {d} in {}", g.name)));
            }
            if matches!(g.kind.starter, Starter::Drive | Starter::Soft) && g.kind.drive.is_none() {
                return Err(LineupError(format!(
                    "{} is on a drive or soft starter but names none",
                    g.name
                )));
            }
            if matches!(g.kind.starter, Starter::StarDelta | Starter::Reversing)
                && !self.sectioned()
            {
                return Err(LineupError(format!(
                    "{} is star-delta or reversing: those feeders go in a lineup with sections",
                    g.name
                )));
            }
            if sizing::article_id(g.kind.cable).is_some() {
                sizing::check_key(g.kind.cable, "motor cable", &g.name)?;
            } else if !matches!(
                g.kind.cable,
                "cable_4g15" | "cable_4g15s" | "cable_5g4s" | "cable_7g6"
            ) {
                return Err(LineupError(format!(
                    "unknown motor cable {} in {}",
                    g.kind.cable, g.name
                )));
            }
        }
        Ok(())
    }

    /// Writes the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        let sectioned = self.sectioned();
        self.generate_with(|s| {
            if sectioned {
                self.draw_sections(s)?;
            } else {
                self.draw_single(s)?;
            }
            // Operator buttons and emergency stops are reached without opening the cabinet.
            field::every_cabinet_pilot_on_the_door(s);
            Ok(())
        })
    }

    /// [`Lineup::generate`] with the feeder pages drawn by `draw` (the supply page and the files
    /// are written here), for a machine with its own control logic such as a pump station.
    fn generate_with(
        &self,
        draw: impl FnOnce(&mut Draft) -> Result<(), LineupError>,
    ) -> Result<SpecTexts, LineupError> {
        self.check()?;
        let sectioned = self.sectioned();
        let cabinet_loc = if sectioned { "+CAB1" } else { "+CAB" };
        let cab = format!("{}{cabinet_loc}", self.plant);
        let mut s = Draft::new(self.plant.clone(), cab);
        if sectioned {
            let a = f64::from(self.incomer.rated_a);
            let (size, loss) = if self.incomer.rated_a <= 125 {
                ((90.0, 150.0, 100.0), 25.0)
            } else if self.incomer.rated_a <= 400 {
                ((180.0, 260.0, 140.0), 60.0)
            } else if self.incomer.rated_a <= 1250 {
                ((320.0, 420.0, 200.0), 60.0 * (a / 400.0).powi(2))
            } else {
                ((420.0, 600.0, 260.0), 60.0 * (a / 400.0).powi(2))
            };
            s.article(
                self.incomer.article,
                &format!(
                    "{} 3 pole, {} A, lockable handle",
                    if self.incomer.article.starts_with("MCCB") {
                        "Molded-case circuit breaker"
                    } else {
                        "Switch-disconnector"
                    },
                    self.incomer.rated_a
                ),
                size,
                loss,
                &[
                    ("max_ambient_c", 60.0),
                    ("poles", 3.0),
                    ("rated_current_a", a),
                ],
            );
            s.article(
                control_breaker(self.short_circuit_ka).0,
                &control_breaker(self.short_circuit_ka).1,
                (36.0, 90.0, 70.0),
                3.0,
                &[
                    ("max_ambient_c", 60.0),
                    ("poles", 2.0),
                    ("rated_current_a", 6.0),
                ],
            );
            let cable_text = if self.incomer.cable == "CABLE-5G35" {
                "Power cable 5G35 mm\u{b2}".to_owned()
            } else if self.incomer.cable == "CABLE-5G120" {
                "Power cable 5G120 mm\u{b2}".to_owned()
            } else {
                "Power cable 5G150 mm\u{b2}, run in parallel above 400 A (planning, to be checked)"
                    .to_owned()
            };
            s.article(self.incomer.cable, &cable_text, (0.0, 0.0, 0.0), 0.0, &[]);
        } else {
            for (id, desc, size, loss, amps) in [
                (
                    "SD-3P-40A",
                    "Switch-disconnector 3 pole, 40 A, lockable handle",
                    (54.0, 90.0, 70.0),
                    6.0,
                    40.0,
                ),
                (
                    "SD-3P-63A",
                    "Switch-disconnector 3 pole, 63 A, lockable handle",
                    (54.0, 90.0, 70.0),
                    9.0,
                    63.0,
                ),
            ] {
                s.article(
                    id,
                    desc,
                    size,
                    loss,
                    &[
                        ("max_ambient_c", 60.0),
                        ("poles", 3.0),
                        ("rated_current_a", amps),
                    ],
                );
            }
            s.article(
                control_breaker(self.short_circuit_ka).0,
                &control_breaker(self.short_circuit_ka).1,
                (36.0, 90.0, 70.0),
                3.0,
                &[
                    ("max_ambient_c", 60.0),
                    ("poles", 2.0),
                    ("rated_current_a", 6.0),
                ],
            );
            s.article(
                "SD-3P-125A",
                "Switch-disconnector 3 pole, 125 A, lockable handle",
                (90.0, 150.0, 100.0),
                25.0,
                &[
                    ("max_ambient_c", 60.0),
                    ("poles", 3.0),
                    ("rated_current_a", 125.0),
                ],
            );
            for (id, desc) in [
                ("CABLE-5G35", "Power cable 5G35 mm\u{b2}"),
                ("CABLE-5G10", "Power cable 5G10 mm\u{b2}"),
                ("CABLE-5G16", "Power cable 5G16 mm\u{b2}"),
            ] {
                s.article(id, desc, (0.0, 0.0, 0.0), 0.0, &[]);
            }
        }
        planning_articles(&mut s);
        let kinds: Vec<&FeederKind> = self.all_groups().iter().map(|g| &g.kind).collect();
        sizing::register(&mut s, &kinds);

        let x0s = s.strip(0);
        if let Some(row) = s.strips.iter_mut().find(|(t, _)| *t == x0s) {
            row.1 = 5;
        }
        let page = s.page("Incoming supply and 24 V");
        let rated = f64::from(self.incomer.rated_a);
        if novo_parts::pick_terminal(self.incomer.supply_mm2, Some(rated)).is_none() {
            s.direct_strips.push(x0s.clone());
        }
        s.blocks.push(Block {
            page,
            strip: x0s,
            mm2: self.incomer.supply_mm2,
            protection_a: Some(rated),
        });
        s.device(
            s.tag("Q0"),
            format!("Main switch {} A", self.incomer.rated_a),
            Part::Article(self.incomer.article.into()),
        );
        s.device(
            s.tag("Q10"),
            "Control supply breaker".into(),
            Part::Article(control_breaker(self.short_circuit_ka).0.into()),
        );
        s.device(
            s.tag("G1"),
            "24 V DC power supply".into(),
            Part::Catalog(self.psu.unwrap_or(("Phoenix Contact", "2904601"))),
        );
        // The supply block draws the cable itself.
        s.cable_parts.push((
            format!("{}-W0", self.plant),
            Part::Article(self.incomer.cable.into()),
        ));

        draw(&mut s)?;
        s.field_devices_stay_in_the_field();

        Ok(SpecTexts {
            example: self.example_text(&s, cabinet_loc),
            devices: devices_text(&s),
            drawing: drawing_text(&s),
            wiring: wiring_text(&s),
            cabinet: self.cabinet_text(),
        })
    }

    /// Every feeder in one enclosure: pages of three, one emergency stop per bay.
    fn draw_single(&self, s: &mut Draft) -> Result<(), LineupError> {
        let x1 = s.strip(1);
        let mut feeders = Vec::new();
        for g in &self.groups {
            for i in 0..g.count {
                feeders.push(Feeder {
                    name: if g.count > 1 {
                        format!("{} {}", g.name, i + 1)
                    } else {
                        g.name.clone()
                    },
                    kind: g.kind.clone(),
                    plan: self.plan.iter().find(|p| p.group == g.name).cloned(),
                    length_m: g.cable_length_m,
                });
            }
        }

        let per = self.power_per_page;
        for (ci, chunk) in feeders.chunks(per).enumerate() {
            let first = ci * per;
            let page = s.page(&feeders_title("Power: feeder", first + 11, chunk.len()));
            for (j, f) in chunk.iter().enumerate() {
                power_feeder(
                    s,
                    &page,
                    40.0 + 110.0 * j as f64,
                    first + j + 11,
                    &x1,
                    f,
                    f.plan.as_ref(),
                )?;
            }
        }

        for (ci, chunk) in feeders.chunks(3).enumerate() {
            let first = ci * 3;
            let page = s.page(&feeders_title("Control: feeder", first + 11, chunk.len()));
            let bay = ci + 1;
            let zone = zone_tag(bay);
            s.device(
                s.tag(&zone),
                format!("Emergency stop bay {bay}"),
                Part::Article("ESTOP-22MM-2NC".into()),
            );
            for (j, f) in chunk.iter().enumerate() {
                let auto = self.runs(&f.name);
                control_feeder(s, &page, j, first + j + 11, &zone, "+24V", auto);
            }
        }
        let remote: Vec<(usize, &RemoteFeeder)> = feeders
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i + 11, self.remote_of(&f.name)?)))
            .collect();
        controller_pages(s, "Controller signals", &remote);
        spare_places(s, self.spares, feeders.len() + 11);
        Ok(())
    }

    /// A lineup: the incomer in `+CAB1`, one enclosure per section.
    fn draw_sections(&self, s: &mut Draft) -> Result<(), LineupError> {
        let mut n = 11;
        let mut bay = 0;
        let mut ktags: Vec<String> = Vec::new(); // line contactors of the drive feeders
        for sec in &self.sections {
            s.cur = format!("{}{}", self.plant, sec.location);
            let groups = match &sec.content {
                SectionContent::Plc => {
                    plc::plc_articles(s);
                    let fb: Vec<String> = ktags.iter().take(16).cloned().collect();
                    plc::plc_section(s, &fb);
                    continue;
                }
                SectionContent::Safety(areas) => {
                    for a in areas {
                        safety::safety_area(s, a.area, &a.title);
                    }
                    s.properties.push((
                        "cog:safety-relay-2ch.cog.toml".into(),
                        include_str!("lineup/safety-relay-2ch.cog.toml").into(),
                    ));
                    s.properties.push((
                        "cog:safety-relay-2ch.cog.toml:st".into(),
                        include_str!("lineup/safety-relay-2ch.cog.st").into(),
                    ));
                    continue;
                }
                SectionContent::Feeders(g) => g,
            };
            let pot = match sec.area {
                Some(a) => format!("AREA{a}.24V"),
                None => "+24V".to_owned(),
            };
            let x1 = s.strip(1);
            let mut mine = Vec::new();
            for g in groups {
                for i in 0..g.count {
                    mine.push(Feeder {
                        name: format!("{} {}", g.name, i + 1),
                        kind: g.kind.clone(),
                        length_m: g.cable_length_m,
                        plan: self.plan.iter().find(|p| p.group == g.name).cloned(),
                    });
                }
            }
            // A star-delta starter takes a power page and a control page of its own.
            let mut pages: Vec<Vec<usize>> = Vec::new();
            for k in 0..mine.len() {
                let own = |k: usize| {
                    matches!(
                        mine[k].kind.starter,
                        Starter::StarDelta | Starter::Reversing
                    )
                };
                let start_new = own(k)
                    || pages
                        .last()
                        .is_none_or(|last| own(last[0]) || last.len() == 3);
                if start_new {
                    pages.push(Vec::new());
                }
                if let Some(last) = pages.last_mut() {
                    last.push(k);
                }
            }
            for (pi, group) in pages.iter().enumerate() {
                let page = s.page(&format!("{}: power {}", sec.title, pi + 1));
                for (j, &k) in group.iter().enumerate() {
                    let f = &mine[k];
                    let m = n + k;
                    if f.kind.starter == Starter::Drive {
                        ktags.push(s.tag(&format!("K{m}")));
                    }
                    if f.kind.starter == Starter::StarDelta {
                        let (cable, cores, shields) =
                            star_delta::power(s, &page, 40.0, m, &x1, f.kind.motor_mm2);
                        s.cables.push(CableRow {
                            tag: cable.clone(),
                            cores,
                            mm2: f.kind.motor_mm2,
                            length_m: f.length_m,
                            description: format!("{} motor cable", f.name),
                            shields,
                        });
                        let cable_article = sizing::article_id(f.kind.cable)
                            .map_or_else(|| "CABLE-7G6".to_owned(), str::to_owned);
                        s.cable_parts.push((cable, Part::Article(cable_article)));
                        star_delta::devices(s, m, &f.name, &f.kind)?;
                        continue;
                    }
                    if f.kind.starter == Starter::Reversing {
                        let mm2_in = if f.kind.motor_mm2 < 4.0 {
                            2.5
                        } else if f.kind.motor_mm2 <= 6.0 {
                            6.0
                        } else {
                            f.kind.motor_mm2
                        };
                        let (cable, cores, shields) =
                            reversing::power(s, &page, 40.0, m, &x1, mm2_in, f.kind.motor_mm2);
                        s.cables.push(CableRow {
                            tag: cable.clone(),
                            cores,
                            mm2: f.kind.motor_mm2,
                            length_m: f.length_m,
                            description: format!("{} motor cable", f.name),
                            shields,
                        });
                        let part = Part::Article(
                            sizing::article_id(f.kind.cable)
                                .unwrap_or_default()
                                .to_owned(),
                        );
                        s.cable_parts.push((cable, part));
                        reversing::devices(s, m, &f.name, &f.kind)?;
                        continue;
                    }
                    power_feeder(
                        s,
                        &page,
                        40.0 + 110.0 * j as f64,
                        m,
                        &x1,
                        f,
                        f.plan.as_ref(),
                    )?;
                }
            }
            for (pi, group) in pages.iter().enumerate() {
                let page = s.page(&format!("{}: control {}", sec.title, pi + 1));
                bay += 1;
                let zone = zone_tag(bay);
                s.device(
                    s.tag(&zone),
                    format!("Emergency stop bay {bay}"),
                    Part::Article("ESTOP-22MM-2NC".into()),
                );
                for (j, &k) in group.iter().enumerate() {
                    if mine[k].kind.starter == Starter::StarDelta {
                        star_delta::control(s, &page, 40.0, n + k, &zone, &pot);
                    } else if mine[k].kind.starter == Starter::Reversing {
                        reversing::control(s, &page, 40.0, n + k, &zone, &pot);
                    } else {
                        let auto = self.runs(&mine[k].name);
                        control_feeder(s, &page, j, n + k, &zone, &pot, auto);
                    }
                }
            }
            let remote: Vec<(usize, &RemoteFeeder)> = mine
                .iter()
                .enumerate()
                .filter_map(|(k, f)| Some((n + k, self.remote_of(&f.name)?)))
                .collect();
            controller_pages(s, &format!("{}: controller signals", sec.title), &remote);
            spare_places(s, sec.spares, n);
            n += mine.len();
        }
        Ok(())
    }

    /// Generates and parses in one step.
    pub fn build_spec(&self) -> Result<Spec, LineupError> {
        let texts = self.generate()?;
        texts
            .parse()
            .map_err(|e| LineupError(format!("generated spec does not parse: {e}")))
    }

    fn cabinet_text(&self) -> String {
        let c = &self.cabinet;
        let mut text = format!(
            "free_space = {}\nduct_allowance = {}\nambient_max_c = {}\ninside_max_c = {}\nfront_clearance_mm = {}\nauto_entries = true\n",
            num(c.free_space),
            num(c.duct_allowance),
            num(c.ambient_max_c),
            num(c.inside_max_c),
            num(c.front_clearance_mm)
        );
        for sec in &self.sections {
            text.push_str(&format!(
                "\n[[section]]\nlocation = {}\ndescription = {}\nauto_entries = true\n",
                q(&sec.location),
                q(&sec.title)
            ));
            if matches!(sec.content, SectionContent::Feeders(_)) {
                text.push_str(&format!("busbar_a = {}\n", num(self.busbar_a)));
            }
        }
        text
    }

    fn example_text(&self, s: &Draft, cabinet_loc: &str) -> String {
        example_text(
            s,
            &ExampleHead {
                id: &self.id,
                name: &self.name,
                description: &self.description,
                plant: &self.plant,
                cabinet_loc,
                supply_v: 400.0,
                short_circuit_ka: self.short_circuit_ka,
            },
        )
    }
}

/// What `example.toml` says before the lists.
struct ExampleHead<'a> {
    id: &'a str,
    name: &'a str,
    description: &'a str,
    plant: &'a str,
    cabinet_loc: &'a str,
    supply_v: f64,
    short_circuit_ka: f64,
}

fn example_text(s: &Draft, h: &ExampleHead<'_>) -> String {
    {
        let mut out: Vec<String> = vec![
            "schema = 1".into(),
            format!("id = {}", q(h.id)),
            format!("name = {}", q(h.name)),
            format!("description = {}", q(h.description)),
            format!("plant = {}", q(h.plant)),
            format!("cabinet = {}", q(h.cabinet_loc)),
            format!("supply_v = {}", num(h.supply_v)),
            format!("short_circuit_ka = {}", num(h.short_circuit_ka)),
            format!("default_mm2 = {}", num(0.75)),
            String::new(),
        ];
        for (name, kind) in &s.potentials {
            out.extend([
                "[[potential]]".into(),
                format!("name = {}", q(name)),
                format!("kind = {}", q(kind)),
                String::new(),
            ]);
        }
        for (name, title, structure) in &s.pages {
            out.extend([
                "[[page]]".into(),
                format!("name = {}", q(name)),
                format!("title = {}", q(title)),
                format!("structure = {}", q(structure)),
                String::new(),
            ]);
        }
        for (tag, blocks) in &s.strips {
            out.extend([
                "[[strip]]".into(),
                format!("tag = {}", q(tag)),
                format!("blocks = {blocks}"),
            ]);
            if let Some(mm2) = s.strip_mm2.get(tag) {
                out.push(format!("conductor_mm2 = {mm2:?}"));
            }
            if s.direct_strips.contains(tag) {
                out.push("direct = true".into());
            }
            out.push(String::new());
        }
        if !s.properties.is_empty() {
            out.push("[properties]".into());
            for (k, v) in &s.properties {
                out.push(format!("{} = '''{v}'''", q(k)));
            }
            out.push(String::new());
        }
        out.join("\n")
    }
}

fn part_line(part: &Part) -> String {
    match part {
        Part::Article(a) => format!("article = {}", q(a)),
        Part::Catalog((maker, order)) => format!("catalog = [{}, {}]", q(maker), q(order)),
    }
}

fn devices_text(s: &Draft) -> String {
    let mut out: Vec<String> = Vec::new();
    for a in &s.articles {
        out.extend([
            "[[article]]".into(),
            format!("id = {}", q(&a.id)),
            format!("description = {}", q(&a.description)),
            format!(
                "size = [{}, {}, {}]",
                num(a.size.0),
                num(a.size.1),
                num(a.size.2)
            ),
            format!("loss_w = {}", num(a.loss_w)),
            "generic = true".into(),
            format!("reason = {}", q(REASON)),
            String::new(),
        ]);
        if !a.props.is_empty() {
            out.push("[article.props]".into());
            out.extend(a.props.iter().map(|(k, v)| format!("{k} = {}", num(*v))));
            out.push(String::new());
        }
    }
    for d in &s.devices {
        out.extend([
            "[[device]]".into(),
            format!("tag = {}", q(&d.tag)),
            format!("description = {}", q(&d.description)),
            part_line(&d.part),
        ]);
        if !d.num_props.is_empty() {
            out.push("[device.props]".into());
            out.extend(
                d.num_props
                    .iter()
                    .map(|(k, v)| format!("{k} = {}", num(*v))),
            );
        }
        if !d.text_props.is_empty() {
            out.push("[device.text_props]".into());
            out.extend(
                d.text_props
                    .iter()
                    .map(|(k, v)| format!("{} = {}", q(k), q(v))),
            );
        }
        out.push(String::new());
    }
    for c in &s.cards {
        out.extend([
            "[[card]]".into(),
            format!("tag = {}", q(&c.tag)),
            format!("description = {}", q(&c.description)),
            format!("channels = {}", q(c.channels)),
            format!("order = {}", q(c.order)),
            format!("part_description = {}", q(c.part_description)),
            format!("loss_w = {}", num(c.loss_w)),
            format!("station = {}", q(&c.station)),
            format!("slot = {}", c.slot),
        ]);
        for (key, start) in ["start_input", "start_output"].iter().zip(c.start) {
            if let Some(start) = start {
                out.push(format!("{key} = {start}"));
            }
        }
        out.push(String::new());
    }
    for (tag, part) in &s.cable_parts {
        out.extend([
            "[[cable_part]]".into(),
            format!("tag = {}", q(tag)),
            part_line(part),
            String::new(),
        ]);
    }
    out.join("\n")
}

fn drawing_text(s: &Draft) -> String {
    let mut out: Vec<String> = Vec::new();
    for b in &s.blocks {
        out.extend([
            "[[block]]".into(),
            "kind = \"supply\"".into(),
            format!("page = {}", q(&b.page)),
            format!("strip = {}", q(&b.strip)),
            format!("mm2 = {}", num(b.mm2)),
        ]);
        if let Some(a) = b.protection_a {
            out.push(format!("protection_a = {}", num(a)));
        }
        out.push(String::new());
    }
    for e in &s.elements {
        out.push("[[element]]".into());
        out.push(format!("kind = {}", q(e.kind)));
        out.push(format!("page = {}", q(&e.page)));
        out.push(format!("id = {}", q(&e.id)));
        if let Some(v) = &e.card {
            out.push(format!("card = {}", q(v)));
        }
        if let Some(v) = &e.channel {
            out.push(format!("channel = {}", q(v)));
        }
        if let Some(v) = &e.text {
            out.push(format!("text = {}", q(v)));
        }
        if let Some(v) = &e.signal {
            out.push(format!("signal = {}", q(v)));
            out.push("labelled = true".into());
        }
        if let Some(v) = &e.symbol {
            out.push(format!("symbol = {}", q(v)));
        }
        if let Some(v) = &e.potential {
            out.push(format!("potential = {}", q(v)));
        }
        if let Some(v) = &e.strip {
            out.push(format!("strip = {}", q(v)));
        }
        if let Some(v) = &e.name {
            out.push(format!("name = {}", q(v)));
        }
        if let Some(v) = &e.part {
            out.push(format!("part = {}", q(v)));
        }
        if let Some(v) = &e.tag {
            out.push(format!("tag = {}", q(v)));
        }
        out.push(format!("at = [{}, {}]", num(e.at.0), num(e.at.1)));
        if e.kind == "channel" {
            out.push("rotation = 0".into());
        }
        if e.leaves_down {
            out.push("leaves_down = true".into());
        }
        if e.down {
            out.push("down = true".into());
        }
        if e.pe {
            out.push("pe = true".into());
        }
        out.push(String::new());
    }
    out.join("\n")
}

fn wiring_text(s: &Draft) -> String {
    let mut out: Vec<String> = Vec::new();
    for w in &s.wires {
        out.extend([
            "[[wire]]".into(),
            format!("page = {}", q(&w.page)),
            format!("from = {}", q(&w.a)),
            format!("to = {}", q(&w.b)),
        ]);
        if let Some(m) = w.mm2 {
            out.push(format!("mm2 = {}", num(m)));
        }
        if !w.via.is_empty() {
            let pts: Vec<String> = w
                .via
                .iter()
                .map(|(x, y)| format!("[{}, {}]", num(*x), num(*y)))
                .collect();
            out.push(format!("via = [{}]", pts.join(", ")));
        }
        if let Some(c) = &w.cable {
            out.push(format!("cable = {}", q(c)));
        }
        out.push(String::new());
    }
    for c in &s.cables {
        let cores: Vec<String> = c.cores.iter().map(|x| q(x)).collect();
        out.extend([
            "[[cable]]".into(),
            format!("tag = {}", q(&c.tag)),
            format!("cores = [{}]", cores.join(", ")),
            format!("mm2 = {}", num(c.mm2)),
            format!("length_m = {}", num(c.length_m)),
            format!("description = {}", q(&c.description)),
        ]);
        if !c.shields.is_empty() {
            let sh: Vec<String> = c.shields.iter().map(|x| q(x)).collect();
            out.push(format!("shields = [{}]", sh.join(", ")));
        }
        out.push(String::new());
    }
    out.join("\n")
}

/// The title of a page of feeders: "Power: feeders 11 to 13", or "Power: feeder 11"
/// when the page holds one.
fn feeders_title(one: &str, first: usize, count: usize) -> String {
    if count == 1 {
        format!("{one} {first}")
    } else {
        format!("{one}s {first} to {}", first + count - 1)
    }
}

#[cfg(test)]
mod title_tests {
    #[test]
    fn a_page_with_one_feeder_names_the_one() {
        assert_eq!(
            super::feeders_title("Power: feeder", 11, 1),
            "Power: feeder 11"
        );
        assert_eq!(
            super::feeders_title("Power: feeder", 11, 3),
            "Power: feeders 11 to 13"
        );
    }
}
