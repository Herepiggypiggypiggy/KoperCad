//! The generators the program exposes to add-on wizards and templates.
//!
//! A wizard never carries code that edits a project. It collects answers and hands them to one
//! of the generators named here; the program owns the generator and checks every answer against
//! the parameter table below before it runs. A kit written now therefore keeps working when the
//! generator behind an id gets better, and a kit can never ask for something the program does not
//! offer. This table is data only: the app maps each id to the builder it runs (a test there
//! fails when a row has no builder).
//!
//! Adding a parameter later is additive (it has a default); renaming or removing one is not.

/// How a column of a table parameter is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Number,
    Text,
    /// A switch: the generator reads true or false.
    Bool,
}

/// What a parameter accepts, and what it is when the wizard does not say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamKind {
    /// A whole number in `min..=max`.
    Int {
        min: i64,
        max: i64,
        default: i64,
    },
    /// A real number in `min..=max`.
    Number {
        min: f64,
        max: f64,
        default: f64,
    },
    /// One of the listed words.
    Choice {
        values: &'static [&'static str],
        default: &'static str,
    },
    Bool {
        default: bool,
    },
    /// Repeating rows with these columns (id and kind), at most `max_rows`; empty by default.
    Rows {
        columns: &'static [(&'static str, ColumnKind)],
        max_rows: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    pub name: &'static str,
    pub kind: ParamKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeneratorSpec {
    /// `generate.<name>`.
    pub id: &'static str,
    /// What it makes, in a few words (shown in the add-on's details).
    pub makes: &'static str,
    /// False for a generator that only shows a report (a check) and opens no project.
    pub opens_project: bool,
    pub params: &'static [ParamSpec],
}

impl GeneratorSpec {
    pub fn param(&self, name: &str) -> Option<&ParamSpec> {
        self.params.iter().find(|p| p.name == name)
    }
}

const DRIVES: &[&str] = &["two_speed", "frequency"];

/// The generators of this program version.
pub const GENERATORS: &[GeneratorSpec] = &[
    GeneratorSpec {
        id: "generate.crane_project",
        makes: "A new overhead crane project: structure, pages and circuits",
        opens_project: true,
        params: &[
            ParamSpec {
                name: "hoist_units",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "hoist_drive",
                kind: ParamKind::Choice {
                    values: DRIVES,
                    default: "two_speed",
                },
            },
            ParamSpec {
                name: "travel_drive",
                kind: ParamKind::Choice {
                    values: DRIVES,
                    default: "two_speed",
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_configured",
        makes: "A new overhead crane project sized from the answers (rope, motors, brake, wheel loads, duty group)",
        opens_project: true,
        params: &[
            ParamSpec {
                name: "capacity_kg",
                kind: ParamKind::Number {
                    min: 50.0,
                    max: 200000.0,
                    default: 5000.0,
                },
            },
            ParamSpec {
                name: "hoist_height_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 80.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "hoist_speed_m_min",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 60.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "falls",
                kind: ParamKind::Choice {
                    values: &["2", "4", "6", "8"],
                    default: "4",
                },
            },
            ParamSpec {
                name: "span_m",
                kind: ParamKind::Number {
                    min: 2.0,
                    max: 60.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "runway_m",
                kind: ParamKind::Number {
                    min: 4.0,
                    max: 300.0,
                    default: 30.0,
                },
            },
            ParamSpec {
                name: "trolley_speed_m_min",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 80.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "bridge_speed_m_min",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 150.0,
                    default: 40.0,
                },
            },
            ParamSpec {
                name: "spectrum",
                kind: ParamKind::Choice {
                    values: &["light", "moderate", "heavy", "very_heavy"],
                    default: "moderate",
                },
            },
            ParamSpec {
                name: "lifts_per_hour",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 300.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "hours_per_day",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 24.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "years",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 60.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "hoist_drive",
                kind: ParamKind::Choice {
                    values: DRIVES,
                    default: "two_speed",
                },
            },
            ParamSpec {
                name: "travel_drive",
                kind: ParamKind::Choice {
                    values: DRIVES,
                    default: "frequency",
                },
            },
            ParamSpec {
                name: "hoist_units",
                kind: ParamKind::Choice {
                    values: &["1", "2", "3", "4"],
                    default: "1",
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_handover",
        makes: "The handover documents of the open crane project: data sheet, test and inspection checklist, class table (no new project)",
        opens_project: false,
        params: &[ParamSpec {
            name: "document",
            kind: ParamKind::Choice {
                values: &["all", "data_sheet", "checklist", "class_table"],
                default: "all",
            },
        }],
    },
    GeneratorSpec {
        id: "generate.crane_duty_check",
        makes: "A duty class and motor check report of a crane hoist, from the open crane project or from typed answers (no new project)",
        opens_project: false,
        params: &[
            ParamSpec {
                name: "from_project",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "capacity_kg",
                kind: ParamKind::Number {
                    min: 50.0,
                    max: 200000.0,
                    default: 5000.0,
                },
            },
            ParamSpec {
                name: "hoist_height_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 80.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "hoist_speed_m_min",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 60.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "falls",
                kind: ParamKind::Choice {
                    values: &["2", "4", "6", "8"],
                    default: "4",
                },
            },
            ParamSpec {
                name: "spectrum",
                kind: ParamKind::Choice {
                    values: &["light", "moderate", "heavy", "very_heavy"],
                    default: "moderate",
                },
            },
            ParamSpec {
                name: "lifts_per_hour",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 120.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "hours_per_day",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 24.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "years",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 60.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "motor_kw",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 200.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plant_project",
        makes: "A new pump station or motor control centre project",
        opens_project: true,
        params: &[
            ParamSpec {
                name: "plant",
                kind: ParamKind::Choice {
                    values: &["pump_station", "control_centre"],
                    default: "pump_station",
                },
            },
            ParamSpec {
                name: "count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 8,
                    default: 2,
                },
            },
            ParamSpec {
                name: "frequency",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extra",
                kind: ParamKind::Bool { default: false },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup",
        makes: "A new motor control centre project drawn from a feeder list: protection, contactors, drives, cables, pages and a sized cabinet",
        opens_project: true,
        params: &[
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 25.0,
                },
            },
            ParamSpec {
                name: "diversity",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 1.0,
                    default: 0.7,
                },
            },
            ParamSpec {
                name: "feeders",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("count", ColumnKind::Number),
                        ("power_kw", ColumnKind::Number),
                        ("starter", ColumnKind::Text),
                        ("control", ColumnKind::Text),
                        ("length_m", ColumnKind::Number),
                        ("heater", ColumnKind::Bool),
                        ("spare", ColumnKind::Bool),
                        ("section", ColumnKind::Text),
                    ],
                    max_rows: 40,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup_check",
        makes: "A check report of the open motor control centre lineup: demand against the incoming switch and each section against its busbar (estimate, no new project)",
        opens_project: false,
        params: &[ParamSpec {
            name: "diversity",
            kind: ParamKind::Number {
                min: 0.0,
                max: 1.0,
                default: 0.0,
            },
        }],
    },
];

pub fn generator(id: &str) -> Option<&'static GeneratorSpec> {
    GENERATORS.iter().find(|g| g.id == id)
}
