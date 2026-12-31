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
    /// Short text of at most `max_len` characters (a project number, a catalogue pick).
    Text {
        max_len: usize,
        default: &'static str,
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
    /// True when the Factory builder can run this generator for a machine on the site: its
    /// output in an empty project is appended under the machine's structure
    /// (`novo_workflow::append`). The generator needs no change for that.
    pub into_site: bool,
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
        into_site: false,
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
        id: "generate.crane_std",
        makes: "A crane project from the kit's standard profile: the kind of project, drives, hoists, controller and options (every answer is kept in the project)",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "cabinet.size",
                kind: ParamKind::Choice {
                    values: &[
                        "auto",
                        "Steel 400 x 600 x 200",
                        "Steel 450 x 600 x 200",
                        "Steel 600 x 600 x 250",
                        "Steel 600 x 800 x 250",
                        "Steel 600 x 1000 x 300",
                        "Steel 800 x 1000 x 300",
                        "Steel 800 x 1200 x 300",
                        "Steel 1000 x 1200 x 300",
                        "Steel 600 x 1800 x 400",
                        "Steel 800 x 1800 x 400",
                        "Steel 1200 x 2000 x 500",
                        "Steel 1300 x 2000 x 500",
                    ],
                    default: "auto",
                },
            },
            ParamSpec {
                name: "cabinet.allow_small",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "doc.report_set",
                kind: ParamKind::Choice {
                    values: &["full", "minimal"],
                    default: "full",
                },
            },
            ParamSpec {
                name: "doc.parts_grouping",
                kind: ParamKind::Choice {
                    values: &["function_description", "article"],
                    default: "function_description",
                },
            },
            ParamSpec {
                name: "doc.order_list",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "doc.cabinet_layout",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "doc.install_overview",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "doc.layout_any",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "doc.stamp_generated",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "doc.language",
                kind: ParamKind::Text {
                    max_len: 8,
                    default: "en",
                },
            },
            ParamSpec {
                name: "crane.kind",
                kind: ParamKind::Choice {
                    values: &[
                        "single",
                        "two_cranes",
                        "tandem",
                        "addon",
                        "tandem_addon",
                        "extension",
                        "slewing",
                        "safety_plc",
                    ],
                    default: "single",
                },
            },
            ParamSpec {
                name: "tandem.technique",
                kind: ParamKind::Choice {
                    values: &["relay_interface", "radio_linked", "none"],
                    default: "relay_interface",
                },
            },
            ParamSpec {
                name: "tandem.project_split",
                kind: ParamKind::Choice {
                    values: &["both_cranes_one_project", "one_project_per_crane"],
                    default: "both_cranes_one_project",
                },
            },
            ParamSpec {
                name: "profile",
                kind: ParamKind::Text {
                    max_len: 40,
                    default: "",
                },
            },
            ParamSpec {
                name: "name",
                kind: ParamKind::Text {
                    max_len: 60,
                    default: "",
                },
            },
            ParamSpec {
                name: "control_voltage",
                kind: ParamKind::Choice {
                    values: &["48V_AC", "24V_AC", "230V_AC"],
                    default: "48V_AC",
                },
            },
            ParamSpec {
                name: "supply.phases",
                kind: ParamKind::Choice {
                    values: &["3P", "3PN"],
                    default: "3P",
                },
            },
            ParamSpec {
                name: "supply_v",
                kind: ParamKind::Number {
                    min: 100.0,
                    max: 1000.0,
                    default: 400.0,
                },
            },
            ParamSpec {
                name: "stop_category",
                kind: ParamKind::Choice {
                    values: &["0", "1"],
                    default: "0",
                },
            },
            ParamSpec {
                name: "supply.main_switch_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "supply.main_protection_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "door.estop",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "dc24.present",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "slew.drive_kind",
                kind: ParamKind::Choice {
                    values: &["1speed", "2speed", "vfd"],
                    default: "2speed",
                },
            },
            ParamSpec {
                name: "slew.motors",
                kind: ParamKind::Int {
                    min: 1,
                    max: 2,
                    default: 1,
                },
            },
            ParamSpec {
                name: "slew.enclosure",
                kind: ParamKind::Choice {
                    values: &["indoor", "outdoor"],
                    default: "indoor",
                },
            },
            ParamSpec {
                name: "slew.limiter",
                kind: ParamKind::Choice {
                    values: &["included", "supplied_separately"],
                    default: "included",
                },
            },
            ParamSpec {
                name: "slew.main_switch",
                kind: ParamKind::Choice {
                    values: &["included", "supplied_separately"],
                    default: "included",
                },
            },
            ParamSpec {
                name: "slew.signals_group",
                kind: ParamKind::Choice {
                    values: &["bridge", "crab"],
                    default: "bridge",
                },
            },
            ParamSpec {
                name: "drive.bridge.kind",
                kind: ParamKind::Choice {
                    values: &["1speed", "2speed", "vfd"],
                    default: "2speed",
                },
            },
            ParamSpec {
                name: "supply.cable_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "bridge.cable_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "crab.cable_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "hoist.lift_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motors.bridge.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 2,
                },
            },
            ParamSpec {
                name: "motors.bridge.current_fast_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motors.bridge.current_slow_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motor.bridge.winding",
                kind: ParamKind::Choice {
                    values: &["separate", "single"],
                    default: "separate",
                },
            },
            ParamSpec {
                name: "motor.bridge.brake",
                kind: ParamKind::Choice {
                    values: &["none", "mains", "cabinet"],
                    default: "mains",
                },
            },
            ParamSpec {
                name: "drive.bridge.energy",
                kind: ParamKind::Choice {
                    values: &["resistor", "recovery"],
                    default: "resistor",
                },
            },
            ParamSpec {
                name: "drives.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "limits.bridge.fwd.end_fast",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "limits.bridge.fwd.end_stop",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "limits.bridge.fwd.anti_collision",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "limits.bridge.bwd.end_fast",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "limits.bridge.bwd.end_stop",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "limits.bridge.bwd.anti_collision",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "drive.crab.kind",
                kind: ParamKind::Choice {
                    values: &["1speed", "2speed", "vfd"],
                    default: "2speed",
                },
            },
            ParamSpec {
                name: "motors.crab.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "motors.crab.current_fast_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motors.crab.current_slow_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motor.crab.winding",
                kind: ParamKind::Choice {
                    values: &["separate", "single"],
                    default: "separate",
                },
            },
            ParamSpec {
                name: "motor.crab.brake",
                kind: ParamKind::Choice {
                    values: &["none", "mains", "cabinet"],
                    default: "mains",
                },
            },
            ParamSpec {
                name: "drive.crab.energy",
                kind: ParamKind::Choice {
                    values: &["resistor", "recovery"],
                    default: "resistor",
                },
            },
            ParamSpec {
                name: "drives.crab.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "limits.crab.lft.end_fast",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "limits.crab.lft.end_stop",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "limits.crab.rgt.end_fast",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "limits.crab.rgt.end_stop",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "hoist_units",
                kind: ParamKind::Int {
                    min: 1,
                    max: 2,
                    default: 1,
                },
            },
            ParamSpec {
                name: "drive.hoist.kind",
                kind: ParamKind::Choice {
                    values: &["2speed", "main_fine", "vfd", "feed_only"],
                    default: "2speed",
                },
            },
            ParamSpec {
                name: "motors.hoist.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 2,
                    default: 1,
                },
            },
            ParamSpec {
                name: "motors.hoist.current_fast_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "motors.hoist.current_slow_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "hoist.loop",
                kind: ParamKind::Choice {
                    values: &["open", "closed"],
                    default: "open",
                },
            },
            ParamSpec {
                name: "hoist.rotor",
                kind: ParamKind::Choice {
                    values: &["conical", "cylindrical"],
                    default: "conical",
                },
            },
            ParamSpec {
                name: "drive.hoist.energy",
                kind: ParamKind::Choice {
                    values: &["resistor", "recovery"],
                    default: "resistor",
                },
            },
            ParamSpec {
                name: "drives.hoist.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "hoist.brake_rect",
                kind: ParamKind::Choice {
                    values: &["motor", "cabinet"],
                    default: "motor",
                },
            },
            ParamSpec {
                name: "hoist.monitoring",
                kind: ParamKind::Choice {
                    values: &["relay", "inside"],
                    default: "relay",
                },
            },
            ParamSpec {
                name: "motor.temp_sensor",
                kind: ParamKind::Choice {
                    values: &["ptc", "thermal_contact"],
                    default: "ptc",
                },
            },
            ParamSpec {
                name: "drive.inputs",
                kind: ParamKind::Choice {
                    values: &["drive_24v", "control_voltage"],
                    default: "drive_24v",
                },
            },
            ParamSpec {
                name: "hoist.overload",
                kind: ParamKind::Choice {
                    values: &["load_cell", "in_hoist", "none"],
                    default: "load_cell",
                },
            },
            ParamSpec {
                name: "hoist.ultimate_limit",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "hoist.pairing",
                kind: ParamKind::Choice {
                    values: &["selectable", "together"],
                    default: "selectable",
                },
            },
            ParamSpec {
                name: "unit2.same_as_unit1",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "controller.kind",
                kind: ParamKind::Choice {
                    values: &["pendant", "radio", "none"],
                    default: "pendant",
                },
            },
            ParamSpec {
                name: "pendant.crane_side",
                kind: ParamKind::Choice {
                    values: &["plug", "strip"],
                    default: "plug",
                },
            },
            ParamSpec {
                name: "pendant.horn",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "pendant.lamp",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "pendant.selector",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "radio.profile",
                kind: ParamKind::Choice {
                    values: &[
                        "radio_6x2",
                        "radio_10",
                        "radio_4x1",
                        "radio_multi_hoist",
                        "radio_digital_in",
                        "radio_interposing",
                    ],
                    default: "radio_6x2",
                },
            },
            ParamSpec {
                name: "radio.crane_side",
                kind: ParamKind::Choice {
                    values: &["plug", "strip"],
                    default: "strip",
                },
            },
            ParamSpec {
                name: "radio.antenna",
                kind: ParamKind::Choice {
                    values: &["internal", "external"],
                    default: "internal",
                },
            },
            ParamSpec {
                name: "radio.fast_release",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "tandem.crab_interface",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "tandem.mode_input",
                kind: ParamKind::Choice {
                    values: &["estop_ok", "solo_tandem_key"],
                    default: "estop_ok",
                },
            },
            ParamSpec {
                name: "tandem.distance_sensor",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "tandem.lamp",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "safety.input_cards",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "safety.sto",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "safety.hoist_stop",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "safety.stop_per_direction",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "safety.feedback_contactors",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "safety.feedback_overload",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "lighting.kind",
                kind: ParamKind::Choice {
                    values: &["none", "floodlight_400", "group_230"],
                    default: "none",
                },
            },
            ParamSpec {
                name: "lighting.power_kw",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 50.0,
                    default: 1.0,
                },
            },
            ParamSpec {
                name: "lighting.feed",
                kind: ParamKind::Choice {
                    values: &["before_main", "after_main"],
                    default: "after_main",
                },
            },
            ParamSpec {
                name: "lighting.switch",
                kind: ParamKind::Choice {
                    values: &["door", "controller_spare"],
                    default: "door",
                },
            },
            ParamSpec {
                name: "lighting.groups",
                kind: ParamKind::Int {
                    min: 1,
                    max: 2,
                    default: 1,
                },
            },
            ParamSpec {
                name: "lighting.rcd",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "plc.sensors",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "plc.anticol_2step",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "plc.bypass_travel",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "position.bridge",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "position.hoist",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "aux.crane.kind",
                kind: ParamKind::Choice {
                    values: &["none", "motor_1dir", "motor_rev", "zone_lights"],
                    default: "none",
                },
            },
            ParamSpec {
                name: "aux.crab.kind",
                kind: ParamKind::Choice {
                    values: &["none", "motor_1dir", "motor_rev"],
                    default: "none",
                },
            },
            ParamSpec {
                name: "display.load",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "display.load.tare",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "hmi.panel",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "status.lamp.bridge",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "status.lamp.crab",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "status.lamp.hoist",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "status.lamp.flasher",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.end_limits",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.anticollision",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.photocells",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.photocell.count",
                kind: ParamKind::Int {
                    min: 1,
                    max: 4,
                    default: 1,
                },
            },
            ParamSpec {
                name: "addon.lamps",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.radio",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.cable_reel",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.cable_reel.cores",
                kind: ParamKind::Int {
                    min: 4,
                    max: 24,
                    default: 7,
                },
            },
            ParamSpec {
                name: "addon.estop_adapt",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.load_display",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.plc",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.controller",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.tandem_reel",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.anticollision",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.safety",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.tandem",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.radio",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.external_supply",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.estop_adapt",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extension.travel_bypass",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "addon.existing_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("item", ColumnKind::Text),
                        ("value", ColumnKind::Text),
                        ("where", ColumnKind::Text),
                    ],
                    max_rows: 40,
                },
            },
            ParamSpec {
                name: "extension.supplied_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("item", ColumnKind::Text),
                        ("value", ColumnKind::Text),
                        ("page", ColumnKind::Text),
                    ],
                    max_rows: 40,
                },
            },
            ParamSpec {
                name: "extension.points_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("supplied_page", ColumnKind::Text),
                        ("supplied_wire", ColumnKind::Text),
                    ],
                    max_rows: 20,
                },
            },
            ParamSpec {
                name: "extension.undrawn_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("part", ColumnKind::Text),
                        ("kind", ColumnKind::Text),
                        ("connects_to", ColumnKind::Text),
                    ],
                    max_rows: 8,
                },
            },
            ParamSpec {
                name: "extension.links_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("from", ColumnKind::Text),
                        ("to", ColumnKind::Text),
                        ("page", ColumnKind::Text),
                        ("function", ColumnKind::Text),
                    ],
                    max_rows: 8,
                },
            },
            ParamSpec {
                name: "safety.cable_rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("function", ColumnKind::Text),
                        ("channel", ColumnKind::Text),
                        ("cable", ColumnKind::Text),
                        ("moving", ColumnKind::Text),
                        ("plug", ColumnKind::Text),
                        ("pin", ColumnKind::Text),
                    ],
                    max_rows: 40,
                },
            },
            ParamSpec {
                name: "extension.first_page",
                kind: ParamKind::Int {
                    min: 1,
                    max: 999,
                    default: 1,
                },
            },
            ParamSpec {
                name: "ext.rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("kind", ColumnKind::Text),
                        ("count", ColumnKind::Number),
                        ("crane", ColumnKind::Text),
                        ("power_kw", ColumnKind::Number),
                        ("feed", ColumnKind::Text),
                        ("unit", ColumnKind::Number),
                        ("panel", ColumnKind::Text),
                        ("rcd", ColumnKind::Text),
                    ],
                    max_rows: 4,
                },
            },
            ParamSpec {
                name: "panel.crab_cabinet",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "estop.reset_remote",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "feedback.contacts",
                kind: ParamKind::Bool { default: false },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_configured",
        makes: "A new overhead crane project sized from the answers (rope, motors, brake, wheel loads, duty group)",
        opens_project: true,
        into_site: true,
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
        into_site: false,
        params: &[ParamSpec {
            name: "document",
            kind: ParamKind::Choice {
                values: &["all", "data_sheet", "checklist", "class_table"],
                default: "all",
            },
        }],
    },
    GeneratorSpec {
        id: "generate.crane_cable_run",
        makes: "A cable length and voltage drop check of a festoon or cable reel run, from typed answers (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "carrier",
                kind: ParamKind::Choice {
                    values: &["festoon", "reel"],
                    default: "festoon",
                },
            },
            ParamSpec {
                name: "travel_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 1000.0,
                    default: 30.0,
                },
            },
            ParamSpec {
                name: "fixed_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 500.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "current_a",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 1000.0,
                    default: 16.0,
                },
            },
            ParamSpec {
                name: "starting_a",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "section_mm2",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 300.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_brake_cycle",
        makes: "A brake heat check over a working cycle of a crane hoist, from typed answers (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "load_kg",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 200000.0,
                    default: 5000.0,
                },
            },
            ParamSpec {
                name: "speed_m_s",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 2.0,
                    default: 0.13,
                },
            },
            ParamSpec {
                name: "stop_distance_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    default: 0.05,
                },
            },
            ParamSpec {
                name: "lowering_share",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "rotor_inertia_kg_m2",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 50.0,
                    default: 0.02,
                },
            },
            ParamSpec {
                name: "shaft_rpm",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 6000.0,
                    default: 1500.0,
                },
            },
            ParamSpec {
                name: "stops_per_hour",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 3600.0,
                    default: 60.0,
                },
            },
            ParamSpec {
                name: "brake_mass_kg",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "rating_w",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 50000.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_inspection_book",
        makes: "An inspection book report of a crane: what is due or overdue from typed parts and intervals (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "warn_days",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 365.0,
                    default: 30.0,
                },
            },
            ParamSpec {
                name: "rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("part", ColumnKind::Text),
                        ("interval", ColumnKind::Number),
                        ("since", ColumnKind::Number),
                        ("note", ColumnKind::Text),
                    ],
                    max_rows: 60,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_load_spectrum",
        makes: "A load spectrum sheet of a crane hoist: mean-cube load factor of typed lifts (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "rated_kg",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 500000.0,
                    default: 5000.0,
                },
            },
            ParamSpec {
                name: "rows",
                kind: ParamKind::Rows {
                    columns: &[("load", ColumnKind::Number), ("count", ColumnKind::Number)],
                    max_rows: 30,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_runway_clearance",
        makes: "A runway end clearance check of a crane travel after its limit switch, from typed answers (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "speed_m_s",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 5.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "delay_s",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5.0,
                    default: 0.2,
                },
            },
            ParamSpec {
                name: "deceleration_m_s2",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 10.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "limit_to_stop_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 50.0,
                    default: 1.0,
                },
            },
            ParamSpec {
                name: "buffer_stroke_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_anti_collision",
        makes: "An anti-collision distance check of two cranes on one runway, from typed answers (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "speed1_m_s",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "delay1_s",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5.0,
                    default: 0.2,
                },
            },
            ParamSpec {
                name: "decel1_m_s2",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 10.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "speed2_m_s",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "delay2_s",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5.0,
                    default: 0.2,
                },
            },
            ParamSpec {
                name: "decel2_m_s2",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 10.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "sensor_distance_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 1.5,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.crane_duty_check",
        makes: "A duty class and motor check report of a crane hoist, from the open crane project or from typed answers (no new project)",
        opens_project: false,
        into_site: false,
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
        into_site: false,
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
        id: "generate.pump_station",
        makes: "A new pump station or booster set project: feeders, float or pressure-switch control, pump alternation with standby, pages and a sized cabinet",
        opens_project: true,
        into_site: true,
        params: &[
            ParamSpec {
                name: "pumps",
                kind: ParamKind::Int {
                    min: 2,
                    max: 4,
                    default: 2,
                },
            },
            ParamSpec {
                name: "duty",
                kind: ParamKind::Choice {
                    values: &["duty-standby", "n-plus-1", "all-duty"],
                    default: "duty-standby",
                },
            },
            ParamSpec {
                name: "drive",
                kind: ParamKind::Choice {
                    values: &["dol", "vfd"],
                    default: "dol",
                },
            },
            ParamSpec {
                name: "medium",
                kind: ParamKind::Choice {
                    values: &["water", "seed-oil"],
                    default: "water",
                },
            },
            ParamSpec {
                name: "control",
                kind: ParamKind::Choice {
                    values: &["level", "pressure"],
                    default: "level",
                },
            },
            ParamSpec {
                name: "cut_in_bar",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 15.0,
                    default: 3.0,
                },
            },
            ParamSpec {
                name: "cut_out_bar",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 16.0,
                    default: 4.5,
                },
            },
            ParamSpec {
                name: "flow_m3h",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 2000.0,
                    default: 36.0,
                },
            },
            ParamSpec {
                name: "static_head_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "pipe_length_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5000.0,
                    default: 120.0,
                },
            },
            ParamSpec {
                name: "pipe_diameter_mm",
                kind: ParamKind::Number {
                    min: 15.0,
                    max: 1200.0,
                    default: 100.0,
                },
            },
            ParamSpec {
                name: "pipe_material",
                kind: ParamKind::Choice {
                    values: &["steel", "plastic", "cast-iron"],
                    default: "steel",
                },
            },
            ParamSpec {
                name: "fittings_k",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 8.0,
                },
            },
            ParamSpec {
                name: "temperature_c",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 95.0,
                    default: 15.0,
                },
            },
            ParamSpec {
                name: "efficiency",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 0.9,
                    default: 0.65,
                },
            },
            ParamSpec {
                name: "starts_per_hour",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 60.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "cable_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 500.0,
                    default: 30.0,
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "suction_level_m",
                kind: ParamKind::Number {
                    min: -8.0,
                    max: 20.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "suction_loss_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 20.0,
                    default: 0.3,
                },
            },
            ParamSpec {
                name: "npsh_required_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 20.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup",
        makes: "A new motor control centre project drawn from a feeder list: protection, contactors, drives, cables, pages and a sized cabinet",
        opens_project: true,
        into_site: false,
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
        id: "generate.board_from_room_list",
        makes: "A new distribution board project drawn from a room and load list: main switch, residual current device groups, breakers, cables, phases, pages and a sized cabinet",
        opens_project: true,
        into_site: true,
        params: &[
            ParamSpec {
                name: "phases",
                kind: ParamKind::Choice {
                    values: &["1", "3"],
                    default: "1",
                },
            },
            ParamSpec {
                name: "earthing",
                kind: ParamKind::Choice {
                    values: &["tn-s", "tn-c-s", "tt"],
                    default: "tn-c-s",
                },
            },
            ParamSpec {
                name: "main_a",
                kind: ParamKind::Number {
                    min: 10.0,
                    max: 125.0,
                    default: 35.0,
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 25.0,
                    default: 6.0,
                },
            },
            ParamSpec {
                name: "ze_ohm",
                kind: ParamKind::Number {
                    min: 0.05,
                    max: 5.0,
                    default: 0.35,
                },
            },
            ParamSpec {
                name: "electrode_ohm",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 500.0,
                    default: 30.0,
                },
            },
            ParamSpec {
                name: "rcd_policy",
                kind: ParamKind::Choice {
                    values: &["group", "rcbo", "mixed"],
                    default: "group",
                },
            },
            ParamSpec {
                name: "spare_share",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 0.9,
                    default: 0.25,
                },
            },
            ParamSpec {
                name: "dwelling",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "rooms",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("kind", ColumnKind::Text),
                        ("power_w", ColumnKind::Number),
                        ("count", ColumnKind::Number),
                        ("length_m", ColumnKind::Number),
                        ("spare", ColumnKind::Bool),
                    ],
                    max_rows: 40,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_analog_loops",
        makes: "A new project with every analog loop of a list drawn (terminals, screened cable, isolator, AI channel) and a report of its loop resistance, burden and voltage budget (estimate)",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "card",
                kind: ParamKind::Choice {
                    values: &["generic", "siemens_ai8_hf", "siemens_ai8_rtd_tc"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "isolator",
                kind: ParamKind::Choice {
                    values: &["generic", "phoenix_rpss"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "supply_v",
                kind: ParamKind::Number {
                    min: 12.0,
                    max: 30.0,
                    default: 24.0,
                },
            },
            ParamSpec {
                name: "tolerance_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 30.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "ambient_c",
                kind: ParamKind::Number {
                    min: -25.0,
                    max: 70.0,
                    default: 35.0,
                },
            },
            ParamSpec {
                name: "tx_min_v",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 24.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "loop_max_ma",
                kind: ParamKind::Number {
                    min: 3.8,
                    max: 25.0,
                    default: 22.0,
                },
            },
            ParamSpec {
                name: "wire_break_ma",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 4.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "shield",
                kind: ParamKind::Choice {
                    values: &["one_end", "both_ends"],
                    default: "one_end",
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "sensor_error_k",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10.0,
                    default: 1.5,
                },
            },
            ParamSpec {
                name: "rtd_mismatch_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 20.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "tc_reference",
                kind: ParamKind::Choice {
                    values: &["internal", "external"],
                    default: "internal",
                },
            },
            ParamSpec {
                name: "loops",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                        ("wiring", ColumnKind::Text),
                        ("isolated", ColumnKind::Bool),
                        ("length_m", ColumnKind::Number),
                        ("mm2", ColumnKind::Number),
                        ("low", ColumnKind::Number),
                        ("high", ColumnKind::Number),
                        ("unit", ColumnKind::Text),
                    ],
                    max_rows: 32,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_instruments",
        makes: "A new project from an instrument list: list pages, a data sheet per instrument and the loop diagrams, with each loop's burden and voltage budget (estimate) and a CSV of the list",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "card",
                kind: ParamKind::Choice {
                    values: &["generic", "siemens_ai8_hf", "siemens_ai8_rtd_tc"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "isolator",
                kind: ParamKind::Choice {
                    values: &["generic", "phoenix_rpss"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "supply_v",
                kind: ParamKind::Number {
                    min: 12.0,
                    max: 30.0,
                    default: 24.0,
                },
            },
            ParamSpec {
                name: "tolerance_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 30.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "ambient_c",
                kind: ParamKind::Number {
                    min: -25.0,
                    max: 70.0,
                    default: 35.0,
                },
            },
            ParamSpec {
                name: "tx_min_v",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 24.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "loop_max_ma",
                kind: ParamKind::Number {
                    min: 3.8,
                    max: 25.0,
                    default: 22.0,
                },
            },
            ParamSpec {
                name: "wire_break_ma",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 4.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "shield",
                kind: ParamKind::Choice {
                    values: &["one_end", "both_ends"],
                    default: "one_end",
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "sensor_error_k",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10.0,
                    default: 1.5,
                },
            },
            ParamSpec {
                name: "rtd_mismatch_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 20.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "tc_reference",
                kind: ParamKind::Choice {
                    values: &["internal", "external"],
                    default: "internal",
                },
            },
            ParamSpec {
                name: "instruments",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("service", ColumnKind::Text),
                        ("measured", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                        ("wiring", ColumnKind::Text),
                        ("isolated", ColumnKind::Bool),
                        ("hart", ColumnKind::Bool),
                        ("length_m", ColumnKind::Number),
                        ("mm2", ColumnKind::Number),
                        ("low", ColumnKind::Number),
                        ("high", ColumnKind::Number),
                        ("unit", ColumnKind::Text),
                    ],
                    max_rows: 32,
                },
            },
            ParamSpec {
                name: "parts",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("maker", ColumnKind::Text),
                        ("model", ColumnKind::Text),
                        ("source", ColumnKind::Text),
                        ("accuracy_pct", ColumnKind::Number),
                        ("tx_min_v", ColumnKind::Number),
                    ],
                    max_rows: 32,
                },
            },
            ParamSpec {
                name: "scaling",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("sensor_low", ColumnKind::Text),
                        ("sensor_high", ColumnKind::Text),
                        ("plc_low", ColumnKind::Text),
                        ("plc_high", ColumnKind::Text),
                        ("normal", ColumnKind::Text),
                        ("alarm_low", ColumnKind::Text),
                        ("alarm_high", ColumnKind::Text),
                    ],
                    max_rows: 32,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_station",
        makes: "A new PLC cabinet project drawn from a signal list: incoming supply, 24 V budget, CPU, I/O cards sized from the signals and a spare share, every channel drawn to its field device, and a sized cabinet",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "spare_percent",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "di_per_card",
                kind: ParamKind::Choice {
                    values: &["8", "16", "32"],
                    default: "16",
                },
            },
            ParamSpec {
                name: "dq_per_card",
                kind: ParamKind::Choice {
                    values: &["8", "16", "32"],
                    default: "8",
                },
            },
            ParamSpec {
                name: "ai_per_card",
                kind: ParamKind::Choice {
                    values: &["2", "4", "8"],
                    default: "4",
                },
            },
            ParamSpec {
                name: "ao_per_card",
                kind: ParamKind::Choice {
                    values: &["2", "4"],
                    default: "2",
                },
            },
            ParamSpec {
                name: "remote_cable_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "signals",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("kind", ColumnKind::Text),
                        ("count", ColumnKind::Number),
                        ("node", ColumnKind::Text),
                    ],
                    max_rows: 60,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_power_check",
        makes: "A report of the open project's 24 V budget: estimated load per branch, the breaker and power supply that carry it (estimate, no new project)",
        opens_project: false,
        into_site: false,
        params: &[ParamSpec {
            name: "margin_percent",
            kind: ParamKind::Number {
                min: 0.0,
                max: 100.0,
                default: 25.0,
            },
        }],
    },
    GeneratorSpec {
        id: "generate.board_add_circuit",
        makes: "Circuits added to the open board (a board from the board wizard) in place, as one undo step: a new sheet, the least loaded phase, an own residual current device or a group device with room, a place in the cabinet; everything that is drawn stays where it is",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "added",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("kind", ColumnKind::Text),
                        ("power_w", ColumnKind::Number),
                        ("count", ColumnKind::Number),
                        ("length_m", ColumnKind::Number),
                        ("spare", ColumnKind::Bool),
                    ],
                    max_rows: 20,
                },
            },
            ParamSpec {
                name: "join",
                kind: ParamKind::Choice {
                    values: &["own", "group"],
                    default: "own",
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.board_check",
        makes: "A check report of the open distribution board: demand against the main fuse, phase balance, short circuit against the breaker rating and the 30 mA rules (estimate, no new project)",
        opens_project: false,
        into_site: false,
        params: &[ParamSpec {
            name: "diversity",
            kind: ParamKind::Number {
                min: 0.0,
                max: 1.0,
                default: 0.0,
            },
        }],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup_check",
        makes: "A check report of the open motor control centre lineup: demand against the incoming switch and each section against its busbar (estimate, no new project)",
        opens_project: false,
        into_site: false,
        params: &[ParamSpec {
            name: "diversity",
            kind: ParamKind::Number {
                min: 0.0,
                max: 1.0,
                default: 0.0,
            },
        }],
    },
    GeneratorSpec {
        id: "generate.conveyor_section",
        makes: "One belt conveyor section for a site: a sized motor feeder, line stop and start, an emergency stop, optional end-of-belt sensor, pages and a cabinet, drawn to be added to the open project by the Factory builder",
        opens_project: true,
        into_site: true,
        params: &[
            ParamSpec {
                name: "length_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 60.0,
                    default: 6.0,
                },
            },
            ParamSpec {
                name: "width_mm",
                kind: ParamKind::Number {
                    min: 200.0,
                    max: 1600.0,
                    default: 500.0,
                },
            },
            ParamSpec {
                name: "speed_m_s",
                kind: ParamKind::Number {
                    min: 0.05,
                    max: 3.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "load_kg_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 400.0,
                    default: 15.0,
                },
            },
            ParamSpec {
                name: "incline_deg",
                kind: ParamKind::Number {
                    min: -15.0,
                    max: 20.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "support",
                kind: ParamKind::Choice {
                    values: &["rollers", "slider"],
                    default: "rollers",
                },
            },
            ParamSpec {
                name: "drive",
                kind: ParamKind::Choice {
                    values: &["auto", "dol", "drive"],
                    default: "auto",
                },
            },
            ParamSpec {
                name: "item",
                kind: ParamKind::Choice {
                    values: &["bottle-1l", "carton", "drum-200l", "ibc-1000l", "pallet"],
                    default: "bottle-1l",
                },
            },
            ParamSpec {
                name: "sensor",
                kind: ParamKind::Bool { default: false },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.conveyor_plan",
        makes: "A line planning report of one conveyor belt: sizing with its reasons, why a drive or not, energy per day by idle strategy, a sorter layout check and zero-pressure accumulation (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "length_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "width_mm",
                kind: ParamKind::Number {
                    min: 200.0,
                    max: 1600.0,
                    default: 600.0,
                },
            },
            ParamSpec {
                name: "speed_m_s",
                kind: ParamKind::Number {
                    min: 0.05,
                    max: 3.0,
                    default: 0.8,
                },
            },
            ParamSpec {
                name: "load_kg_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 400.0,
                    default: 15.0,
                },
            },
            ParamSpec {
                name: "incline_deg",
                kind: ParamKind::Number {
                    min: -15.0,
                    max: 20.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "support",
                kind: ParamKind::Choice {
                    values: &["rollers", "slider"],
                    default: "rollers",
                },
            },
            ParamSpec {
                name: "item_mm",
                kind: ParamKind::Number {
                    min: 50.0,
                    max: 2000.0,
                    default: 400.0,
                },
            },
            ParamSpec {
                name: "gap_mm",
                kind: ParamKind::Number {
                    min: 20.0,
                    max: 3000.0,
                    default: 600.0,
                },
            },
            ParamSpec {
                name: "loaded_h",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 24.0,
                    default: 6.0,
                },
            },
            ParamSpec {
                name: "empty_h",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 24.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "diverters",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 12.0,
                    default: 3.0,
                },
            },
            ParamSpec {
                name: "diverter_kind",
                kind: ParamKind::Choice {
                    values: &["pusher", "paddle", "popup"],
                    default: "pusher",
                },
            },
            ParamSpec {
                name: "first_diverter_m",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 20.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "diverter_pitch_m",
                kind: ParamKind::Number {
                    min: 0.3,
                    max: 10.0,
                    default: 1.5,
                },
            },
            ParamSpec {
                name: "scan_s",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 1.0,
                    default: 0.1,
                },
            },
            ParamSpec {
                name: "plc_s",
                kind: ParamKind::Number {
                    min: 0.005,
                    max: 0.5,
                    default: 0.05,
                },
            },
            ParamSpec {
                name: "zones",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 30.0,
                    default: 6.0,
                },
            },
            ParamSpec {
                name: "item_kg",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 2000.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "lift_height_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "turntable_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 3.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.conveyor_zones",
        makes: "A safety zone plan of a conveyor line: which belts a stop in each zone stops, pull cords per zone and the run-on distance of every belt (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "belts",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("length_m", ColumnKind::Number),
                        ("speed_m_s", ColumnKind::Number),
                        ("accessible", ColumnKind::Bool),
                    ],
                    max_rows: 12,
                },
            },
            ParamSpec {
                name: "cord_span_m",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 100.0,
                    default: 25.0,
                },
            },
            ParamSpec {
                name: "max_belts_per_zone",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 12.0,
                    default: 3.0,
                },
            },
            ParamSpec {
                name: "react_s",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 1.0,
                    default: 0.1,
                },
            },
            ParamSpec {
                name: "stop_decel_m_s2",
                kind: ParamKind::Number {
                    min: 0.2,
                    max: 10.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "max_run_on_m",
                kind: ParamKind::Number {
                    min: 0.05,
                    max: 2.0,
                    default: 0.3,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.packaging_cell",
        makes: "A packaging cell plan: the row rate and the machine that limits it, efficiency with and without buffer belts, and the buffer each belt needs (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "machines",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("rate_per_min", ColumnKind::Number),
                        ("availability_pct", ColumnKind::Number),
                        ("mttr_min", ColumnKind::Number),
                    ],
                    max_rows: 12,
                },
            },
            ParamSpec {
                name: "target_per_min",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 2000.0,
                    default: 100.0,
                },
            },
            ParamSpec {
                name: "pitch_mm",
                kind: ParamKind::Number {
                    min: 20.0,
                    max: 3000.0,
                    default: 100.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.conveyor_line",
        makes: "A new conveyor line project drawn from a belt table: every belt sized (force, power, motor), feeders, end-of-belt sensors, emergency stop, a start sequence from the discharge end, pages and a sized cabinet",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "start_delay_s",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 30.0,
                    default: 3.0,
                },
            },
            ParamSpec {
                name: "belts",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("length_m", ColumnKind::Number),
                        ("width_mm", ColumnKind::Number),
                        ("speed_m_s", ColumnKind::Number),
                        ("load_kg_m", ColumnKind::Number),
                        ("incline_deg", ColumnKind::Number),
                        ("support", ColumnKind::Text),
                        ("drive", ColumnKind::Text),
                        ("motor_kw", ColumnKind::Number),
                        ("sensor", ColumnKind::Bool),
                        ("cable_m", ColumnKind::Number),
                    ],
                    max_rows: 12,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_calibration",
        makes: "A calibration check of one instrument: expected output and limits at five points and the judgement of the readings (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "tag",
                kind: ParamKind::Text {
                    max_len: 40,
                    default: "",
                },
            },
            ParamSpec {
                name: "signal",
                kind: ParamKind::Choice {
                    values: &["ma", "v", "pt100"],
                    default: "ma",
                },
            },
            ParamSpec {
                name: "low",
                kind: ParamKind::Number {
                    min: -100000.0,
                    max: 100000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "high",
                kind: ParamKind::Number {
                    min: -100000.0,
                    max: 100000.0,
                    default: 100.0,
                },
            },
            ParamSpec {
                name: "unit",
                kind: ParamKind::Text {
                    max_len: 12,
                    default: "%",
                },
            },
            ParamSpec {
                name: "tolerance_pct",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 20.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "readings",
                kind: ParamKind::Rows {
                    columns: &[
                        ("percent", ColumnKind::Text),
                        ("up", ColumnKind::Text),
                        ("down", ColumnKind::Text),
                    ],
                    max_rows: 20,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_iolink_ports",
        makes: "A check of every IO-Link port: cable length and cross section, supply current and voltage at the device (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "supply_v",
                kind: ParamKind::Number {
                    min: 12.0,
                    max: 30.0,
                    default: 24.0,
                },
            },
            ParamSpec {
                name: "tolerance_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 30.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "devices",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("cable_m", ColumnKind::Number),
                        ("mm2", ColumnKind::Number),
                        ("current_ma", ColumnKind::Number),
                        ("min_v", ColumnKind::Number),
                        ("class_b", ColumnKind::Bool),
                    ],
                    max_rows: 64,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_setpoints",
        makes: "An alarm and trip setpoint list with raw values, reset points and checks, added as pages to the open project",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "ranges",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("low", ColumnKind::Number),
                        ("high", ColumnKind::Number),
                        ("unit", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                        ("accuracy_pct", ColumnKind::Number),
                    ],
                    max_rows: 64,
                },
            },
            ParamSpec {
                name: "setpoints",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("limit", ColumnKind::Text),
                        ("value", ColumnKind::Number),
                        ("hysteresis", ColumnKind::Number),
                        ("delay_s", ColumnKind::Number),
                        ("trip", ColumnKind::Bool),
                    ],
                    max_rows: 256,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_valve_outputs",
        makes: "A check of analog outputs to valve positioners: load, raw values and what each valve does without a signal, added as pages to the open project",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "max_load_ohm",
                kind: ParamKind::Number {
                    min: 50.0,
                    max: 2000.0,
                    default: 500.0,
                },
            },
            ParamSpec {
                name: "min_load_ohm",
                kind: ParamKind::Number {
                    min: 100.0,
                    max: 100000.0,
                    default: 1000.0,
                },
            },
            ParamSpec {
                name: "valves",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                        ("pos_v", ColumnKind::Number),
                        ("pos_ohm", ColumnKind::Number),
                        ("cable_m", ColumnKind::Number),
                        ("mm2", ColumnKind::Number),
                        ("fail", ColumnKind::Text),
                        ("wanted", ColumnKind::Text),
                        ("stop", ColumnKind::Text),
                        ("range_low", ColumnKind::Number),
                        ("range_high", ColumnKind::Number),
                    ],
                    max_rows: 64,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_junction_boxes",
        makes: "A junction box and multipair cable schedule with pairs, terminals and spare pairs, added as pages to the open project",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "pairs",
                kind: ParamKind::Int {
                    min: 2,
                    max: 48,
                    default: 8,
                },
            },
            ParamSpec {
                name: "spare_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 75.0,
                    default: 25.0,
                },
            },
            ParamSpec {
                name: "boxes",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", ColumnKind::Text),
                        ("trunk_m", ColumnKind::Number),
                        ("mm2", ColumnKind::Number),
                    ],
                    max_rows: 32,
                },
            },
            ParamSpec {
                name: "devices",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("box", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                        ("wires", ColumnKind::Number),
                        ("drop_m", ColumnKind::Number),
                    ],
                    max_rows: 256,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_loop_checks",
        makes: "A loop check sheet per instrument for commissioning: signals to apply, readings to expect, setpoint and wire break tests, added as pages to the open project",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "card",
                kind: ParamKind::Choice {
                    values: &["generic", "siemens_ai8_hf", "siemens_ai8_rtd_tc"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "ranges",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("low", ColumnKind::Number),
                        ("high", ColumnKind::Number),
                        ("unit", ColumnKind::Text),
                        ("signal", ColumnKind::Text),
                    ],
                    max_rows: 64,
                },
            },
            ParamSpec {
                name: "setpoints",
                kind: ParamKind::Rows {
                    columns: &[
                        ("tag", ColumnKind::Text),
                        ("limit", ColumnKind::Text),
                        ("value", ColumnKind::Number),
                        ("delay_s", ColumnKind::Number),
                        ("trip", ColumnKind::Bool),
                    ],
                    max_rows: 256,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_barrier_loop",
        makes: "A check of a 2-wire transmitter behind a zener barrier: voltage left and the entity figures you enter (a calculation aid, no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "tag",
                kind: ParamKind::Text {
                    max_len: 40,
                    default: "",
                },
            },
            ParamSpec {
                name: "barrier",
                kind: ParamKind::Choice {
                    values: &["higher_ohm", "lower_ohm"],
                    default: "higher_ohm",
                },
            },
            ParamSpec {
                name: "supply_v",
                kind: ParamKind::Number {
                    min: 12.0,
                    max: 30.0,
                    default: 24.0,
                },
            },
            ParamSpec {
                name: "tolerance_pct",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 30.0,
                    default: 5.0,
                },
            },
            ParamSpec {
                name: "loop_max_ma",
                kind: ParamKind::Number {
                    min: 3.8,
                    max: 25.0,
                    default: 22.0,
                },
            },
            ParamSpec {
                name: "tx_min_v",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 30.0,
                    default: 12.0,
                },
            },
            ParamSpec {
                name: "length_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5000.0,
                    default: 100.0,
                },
            },
            ParamSpec {
                name: "mm2",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 2.5,
                    default: 0.75,
                },
            },
            ParamSpec {
                name: "card_ohm",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 500.0,
                    default: 67.0,
                },
            },
            ParamSpec {
                name: "cable_pf_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 200.0,
                },
            },
            ParamSpec {
                name: "cable_uh_m",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10.0,
                    default: 1.0,
                },
            },
            ParamSpec {
                name: "co_nf",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "lo_uh",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "ui_v",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 100.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "ii_ma",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 2000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "pi_mw",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "ci_nf",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "li_uh",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 10000.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_loops",
        makes: "Opens the list of the project's instrument loops, to read and edit them (no new project)",
        opens_project: false,
        into_site: false,
        params: &[],
    },
    GeneratorSpec {
        id: "generate.plc_injector",
        makes: "Opens a window that injects a current or voltage into a loop and shows the raw value, the program value and the state (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "tag",
                kind: ParamKind::Text {
                    max_len: 40,
                    default: "",
                },
            },
            ParamSpec {
                name: "signal",
                kind: ParamKind::Choice {
                    values: &["ma", "v"],
                    default: "ma",
                },
            },
            ParamSpec {
                name: "card",
                kind: ParamKind::Choice {
                    values: &["generic", "siemens_ai8_hf", "siemens_ai8_rtd_tc"],
                    default: "generic",
                },
            },
            ParamSpec {
                name: "low",
                kind: ParamKind::Number {
                    min: -100000.0,
                    max: 100000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "high",
                kind: ParamKind::Number {
                    min: -100000.0,
                    max: 100000.0,
                    default: 100.0,
                },
            },
            ParamSpec {
                name: "unit",
                kind: ParamKind::Text {
                    max_len: 12,
                    default: "%",
                },
            },
            ParamSpec {
                name: "alarm_low",
                kind: ParamKind::Text {
                    max_len: 16,
                    default: "",
                },
            },
            ParamSpec {
                name: "alarm_high",
                kind: ParamKind::Text {
                    max_len: 16,
                    default: "",
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.plc_bus_check",
        makes: "A report of a fieldbus line from a list of devices: segments, repeaters, addresses and the cable limits it breaks (estimate, no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "bus",
                kind: ParamKind::Choice {
                    values: &[
                        "profinet",
                        "ethercat",
                        "modbus_rtu",
                        "profibus_dp",
                        "io_link",
                    ],
                    default: "profinet",
                },
            },
            ParamSpec {
                name: "baud_kbit",
                kind: ParamKind::Choice {
                    values: &[
                        "9.6", "19.2", "38.4", "57.6", "93.75", "115.2", "187.5", "500", "1500",
                        "6000", "12000",
                    ],
                    default: "19.2",
                },
            },
            ParamSpec {
                name: "devices",
                kind: ParamKind::Rows {
                    columns: &[("name", ColumnKind::Text), ("cable_m", ColumnKind::Number)],
                    max_rows: 126,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.board_charging_points",
        makes: "Vehicle charging points added to the open board in place, sharing what the main fuse leaves after the other circuits (static load balancing; the charger limit to set is named; estimate)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "points",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 12.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "kw",
                kind: ParamKind::Number {
                    min: 1.4,
                    max: 22.0,
                    default: 11.0,
                },
            },
            ParamSpec {
                name: "length_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 200.0,
                    default: 15.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.board_inspection",
        makes: "The inspection report of the open board as one Excel workbook: measured insulation, loop impedance and residual current trip per way next to the values the program calculated; limits only where you enter them (no new project)",
        opens_project: false,
        into_site: false,
        params: &[
            ParamSpec {
                name: "measured",
                kind: ParamKind::Rows {
                    columns: &[
                        ("way", ColumnKind::Number),
                        ("insulation_mohm", ColumnKind::Number),
                        ("zs_ohm", ColumnKind::Number),
                        ("rcd_trip_ma", ColumnKind::Number),
                        ("rcd_trip_ms", ColumnKind::Number),
                    ],
                    max_rows: 60,
                },
            },
            ParamSpec {
                name: "insulation_min_mohm",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 0.0,
                },
            },
            ParamSpec {
                name: "rcd_max_ms",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 5000.0,
                    default: 0.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.board_documents",
        makes: "The documents of the open distribution board as one Excel workbook: circuit schedule, schedule per room, group devices and the user card for the board door (no new project)",
        opens_project: false,
        into_site: false,
        params: &[],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup_documents",
        makes: "The documents of the open motor control centre lineup as one Excel workbook: feeder schedule, section schedule and nameplates (no new project)",
        opens_project: false,
        into_site: false,
        params: &[],
    },
    GeneratorSpec {
        id: "generate.ventilation_unit",
        makes: "A new ventilation unit project: fans, dampers, fire damper and frost release, airflow proof, filter alarms, heater and a sized cabinet",
        opens_project: true,
        into_site: true,
        params: &[
            ParamSpec {
                name: "flow_m3h",
                kind: ParamKind::Number {
                    min: 100.0,
                    max: 60000.0,
                    default: 3000.0,
                },
            },
            ParamSpec {
                name: "extract_share",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1.5,
                    default: 1.0,
                },
            },
            ParamSpec {
                name: "external_pa",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 200.0,
                },
            },
            ParamSpec {
                name: "internal_pa",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 1000.0,
                    default: 250.0,
                },
            },
            ParamSpec {
                name: "filter_final_pa",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 500.0,
                    default: 200.0,
                },
            },
            ParamSpec {
                name: "drive",
                kind: ParamKind::Choice {
                    values: &["vfd", "dol"],
                    default: "vfd",
                },
            },
            ParamSpec {
                name: "fan_efficiency",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 0.9,
                    default: 0.55,
                },
            },
            ParamSpec {
                name: "heater",
                kind: ParamKind::Choice {
                    values: &["water-coil", "electric", "none"],
                    default: "water-coil",
                },
            },
            ParamSpec {
                name: "heater_stages",
                kind: ParamKind::Int {
                    min: 1,
                    max: 3,
                    default: 2,
                },
            },
            ParamSpec {
                name: "outdoor_c",
                kind: ParamKind::Number {
                    min: -40.0,
                    max: 20.0,
                    default: -10.0,
                },
            },
            ParamSpec {
                name: "supply_c",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 45.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "extract_c",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 45.0,
                    default: 21.0,
                },
            },
            ParamSpec {
                name: "recovery",
                kind: ParamKind::Number {
                    min: 0.0,
                    max: 0.95,
                    default: 0.7,
                },
            },
            ParamSpec {
                name: "cable_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 500.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.water_treatment",
        makes: "A new water treatment project: filter with a backwash sequence, dosing pumps, UV reactor and a sized cabinet",
        opens_project: true,
        into_site: true,
        params: &[
            ParamSpec {
                name: "flow_m3h",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 500.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "filter_rate_mh",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 50.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "backwash_rate_mh",
                kind: ParamKind::Number {
                    min: 5.0,
                    max: 100.0,
                    default: 40.0,
                },
            },
            ParamSpec {
                name: "backwash_min",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 30.0,
                    default: 3.0,
                },
            },
            ParamSpec {
                name: "rinse_min",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 30.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "backwash_head_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 60.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "efficiency",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 0.9,
                    default: 0.65,
                },
            },
            ParamSpec {
                name: "dosing_pumps",
                kind: ParamKind::Int {
                    min: 0,
                    max: 2,
                    default: 2,
                },
            },
            ParamSpec {
                name: "dose_1_mg_l",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 200.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "solution_1_g_l",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 1000.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "dose_2_mg_l",
                kind: ParamKind::Number {
                    min: 0.01,
                    max: 200.0,
                    default: 2.0,
                },
            },
            ParamSpec {
                name: "solution_2_g_l",
                kind: ParamKind::Number {
                    min: 0.1,
                    max: 1000.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "uv",
                kind: ParamKind::Bool { default: true },
            },
            ParamSpec {
                name: "uv_kw",
                kind: ParamKind::Number {
                    min: 0.05,
                    max: 5.0,
                    default: 0.5,
                },
            },
            ParamSpec {
                name: "uv_volume_l",
                kind: ParamKind::Number {
                    min: 0.5,
                    max: 1000.0,
                    default: 20.0,
                },
            },
            ParamSpec {
                name: "cable_m",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 500.0,
                    default: 10.0,
                },
            },
            ParamSpec {
                name: "short_circuit_ka",
                kind: ParamKind::Number {
                    min: 1.0,
                    max: 100.0,
                    default: 10.0,
                },
            },
        ],
    },
    GeneratorSpec {
        id: "generate.pump_station_documents",
        makes: "The documents of the open pump station as one Excel workbook: pump schedule, instrument list and duty point (no new project)",
        opens_project: false,
        into_site: false,
        params: &[],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup_import",
        makes: "A new motor control centre project drawn from a feeder schedule file (the Excel workbook the lineup documents write, or a CSV table with the same headers)",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "file",
                kind: ParamKind::Text {
                    max_len: 400,
                    default: "",
                },
            },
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
        ],
    },
    GeneratorSpec {
        id: "generate.mcc_lineup_rebalance",
        makes: "A proposal that spreads the feeders of the open lineup evenly over its sections (connected kW), as a report and a feeder schedule workbook that creates the rebalanced lineup (no new project)",
        opens_project: false,
        into_site: false,
        params: &[],
    },
];

/// The project property prefix under which the project made by this generator keeps its
/// parameters (`<prefix>.<param>`, each a JSON text), so the wizard can start from them when
/// that project is open again. `None`: the generator keeps nothing.
pub fn kept_prefix(generator_id: &str) -> Option<&'static str> {
    match generator_id {
        "generate.crane_std" => Some("crane.std"),
        _ => None,
    }
}

pub fn generator(id: &str) -> Option<&'static GeneratorSpec> {
    GENERATORS.iter().find(|g| g.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_ids_are_listed_once() {
        let mut seen = std::collections::BTreeSet::new();
        for spec in GENERATORS {
            assert!(seen.insert(spec.id), "{} is listed twice", spec.id);
        }
    }
}
