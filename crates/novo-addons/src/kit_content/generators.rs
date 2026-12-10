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
        id: "generate.plant_project",
        makes: "A new pump station or motor control centre project",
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
];

pub fn generator(id: &str) -> Option<&'static GeneratorSpec> {
    GENERATORS.iter().find(|g| g.id == id)
}
