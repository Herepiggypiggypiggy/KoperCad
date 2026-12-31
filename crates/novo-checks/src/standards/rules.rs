//! The rule table: one entry per rule, with its id, standard, clause pointer,
//! plain-words requirement and what it needs to be evaluated.
//!
//! The wording of every requirement is our own paraphrase, short and
//! practical. It is not the text of the standard and is no substitute for it:
//! the engineer reads the clause in their own licensed copy. Clause numbers
//! are pointers to where the requirement lives in the edition named on the
//! set; numbering shifts between editions, so check it against your copy.

use crate::Severity;

use super::StandardSet;

/// One rule of a standard.
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    /// Stable id, also the name its waivers are stored under:
    /// `<set>.<name>`, e.g. `iec60204.pe-colour`.
    pub id: &'static str,
    pub set: StandardSet,
    /// Where to read the requirement in the edition named by the set.
    pub clause: &'static str,
    /// A few words.
    pub title: &'static str,
    /// What the rule asks of the design, in our own words.
    pub requirement: &'static str,
    /// How serious a failure is.
    pub severity: Severity,
    /// What the rule reads from the project: shown when it cannot be
    /// evaluated, so the user knows what to fill in.
    pub inputs: &'static str,
    /// Limits or table values the rule uses that depend on the edition: the
    /// engineer confirms them in their licensed copy, and each can be
    /// overridden per project. `None` when the rule has no such number.
    pub verify: Option<&'static str>,
}

macro_rules! rules {
    ($($konst:ident = $id:literal, $set:ident, $clause:literal, $title:literal, $sev:ident,
        $req:literal, $inputs:literal, $verify:expr;)*) => {
        $(pub(crate) const $konst: &str = $id;)*
        /// Every rule, grouped by standard.
        pub static RULES: &[Rule] = &[
            $(Rule {
                id: $id,
                set: StandardSet::$set,
                clause: $clause,
                title: $title,
                requirement: $req,
                severity: Severity::$sev,
                inputs: $inputs,
                verify: $verify,
            },)*
        ];
    };
}

rules! {
    // ----- IEC 60204-1 ---------------------------------------------------
    IEC_SUPPLY_DISCONNECT = "iec60204.supply-disconnect", Iec60204, "5.3",
        "Supply disconnecting device", Error,
        "Every incoming supply is switched through a disconnecting device that isolates it, before any power load can be reached.",
        "A supply feed (Line potential) and the devices between it and the loads. A circuit breaker counts when its part or device states the property “isolating” as true.",
        None;
    IEC_DISCONNECT_LOCKABLE = "iec60204.disconnect-lockable", Iec60204, "5.3.3",
        "Disconnecting device lockable in OFF", Warning,
        "The supply disconnecting device can be locked in the OFF position.",
        "The property “lockable” (true or false) on the disconnecting device or its part.",
        None;
    IEC_PE_CONNECTION = "iec60204.pe-connection", Iec60204, "8.2",
        "Protective bonding of motors", Error,
        "Every motor has its protective conductor connected, and to a protective-earth net.",
        "Motor symbols with a PE connection point and the potentials on the nets.",
        None;
    IEC_PE_SIZE = "iec60204.pe-size", Iec60204, "8.2.2",
        "Protective conductor cross-section", Error,
        "A protective conductor is at least as large as the phase conductors it accompanies, up to 16 mm², then 16 mm², then half the phase size above 35 mm² (Table 1).",
        "Cross-sections on the wires (or cable cores) at a device's phase and PE connections.",
        Some("The size steps (16 mm² and 35 mm²) are the usual ones for copper; confirm them for your edition and conductor material.");
    IEC_CONDUCTOR_AMPACITY = "iec60204.conductor-ampacity", Iec60204, "12.4",
        "Conductor current-carrying capacity", Error,
        "A conductor can carry the current of the device that protects it, and a motor's conductors its full-load current, for the installation method, ambient temperature and grouping.",
        "Cross-sections on wires, rated currents of protective devices, motor full-load currents, and the installation method (set on the wire or cable, or for the whole project under “Wires with no installation method” in the Standards check).",
        Some("Ampacities are the IEC 60364-5-52 table values for copper, PVC or XLPE, methods B1, B2 and C, entered without the licensed text (see the basis table); ambient defaults to 40 degrees C (“Ambient” in the Standards check).");
    IEC_PE_COLOUR = "iec60204.pe-colour", Iec60204, "13.2.2",
        "Protective conductor identification", Error,
        "A protective conductor is green-yellow, and green-yellow is used for nothing else.",
        "Wire colours (or cable core names) on protective-earth nets.",
        None;
    IEC_NEUTRAL_COLOUR = "iec60204.neutral-colour", Iec60204, "13.2.3",
        "Neutral conductor identification", Warning,
        "A neutral conductor is blue.",
        "Wire colours on neutral nets.",
        None;
    IEC_CONDUCTOR_COLOUR = "iec60204.conductor-colour", Iec60204, "13.2.4",
        "Conductor colours by circuit", Warning,
        "Power circuits are black, ac control circuits red, dc control circuits blue; circuits that stay live with the supply off are orange.",
        "Wire colours and which circuit each wire is in (power or control, from the devices on its net).",
        Some("Colour choices as the edition names them; a project can override the table.");
    IEC_CONTROL_VOLTAGE = "iec60204.control-voltage", Iec60204, "9.1.2",
        "Control circuit voltage", Warning,
        "Control circuit voltage is preferably no higher than 230 V ac at 50 Hz, 277 V ac at 60 Hz and 220 V dc.",
        "The voltage on the potentials of control circuits, and “Frequency” in Check > Electrical inputs (50 Hz when not stated).",
        Some("Preferred limits of the 2018 edition: 230 V ac at 50 Hz, 277 V ac at 60 Hz, 220 V dc; a project can change both under “Limits of the standard” in the Standards check, with a reason.");
    IEC_CONTROL_SUPPLY = "iec60204.control-supply", Iec60204, "9.1.1",
        "Control circuit supply", Warning,
        "AC control circuits are fed from their own source (a control transformer), not straight from the power supply potentials.",
        "Potentials of control circuits and where else they are used.",
        None;
    IEC_CONTROL_PROTECTION = "iec60204.control-protection", Iec60204, "7.2.4",
        "Control circuit overcurrent protection", Warning,
        "Control circuits are protected against overcurrent by a fuse or breaker between the source and the control devices.",
        "A supply feed and the devices between it and the control devices.",
        None;
    IEC_SHORT_CIRCUIT_PROTECTION = "iec60204.short-circuit-protection", Iec60204, "7.2.3",
        "Short-circuit protection of power circuits", Error,
        "Every power load is reached from the supply only through a fuse or breaker.",
        "A supply feed and the devices between it and each motor, drive or heater.",
        None;
    IEC_MOTOR_OVERLOAD = "iec60204.motor-overload", Iec60204, "7.3.1",
        "Motor overload protection", Error,
        "Every motor above 0.5 kW is protected against overheating: an overload relay, a motor protection breaker, a drive, or a thermal sensor in the motor.",
        "A supply feed, the devices between it and each motor, or the motor property “thermal protection”; a motor stating a power of 0.5 kW or less is exempt.",
        None;
    IEC_ESTOP_PRESENT = "iec60204.estop-present", Iec60204, "9.2.3.4.2",
        "Emergency stop device present", Error,
        "The machine has an emergency stop device, unless the project states that none is required.",
        "An emergency stop or pull-cord symbol, or “Emergency stop required: no” in Check > Electrical inputs.",
        None;
    IEC_ESTOP_CONTACT = "iec60204.estop-contact", Iec60204, "10.7.2",
        "Emergency stop has a break contact", Error,
        "An emergency stop device opens a normally closed contact, so a broken wire stops the machine.",
        "The library symbol of each emergency stop device.",
        None;
    IEC_ESTOP_COLOUR = "iec60204.estop-colour", Iec60204, "10.2.1",
        "Emergency stop colours", Warning,
        "The actuator is red on a yellow background.",
        "The properties “actuator colour” and “background colour” of the device or its part.",
        None;
    IEC_STOP_CATEGORY = "iec60204.stop-category", Iec60204, "9.2.3.4.2",
        "Emergency stop category", Error,
        "An emergency stop works as stop category 0 or 1, never 2.",
        "The property “stop category” (0, 1 or 2) of the device or its part.",
        None;
    IEC_ESTOP_RESET = "iec60204.estop-reset", Iec60204, "9.2.3.4.2",
        "Emergency stop latches and resets by hand", Error,
        "An emergency stop device stays stopped until it is reset by hand, and resetting it alone does not restart the machine (ISO 13850).",
        "The properties “latching” (true or false) and, when it has a reset, “reset” (manual or auto) of the device or its part.",
        None;
    IEC_ESTOP_STATION = "iec60204.estop-station", Iec60204, "9.2.3.4.2",
        "Emergency stop at every operating station", Error,
        "Every operator station, pendant or control desk with operating devices has an emergency stop device, unless the risk assessment leaves it out (ISO 13850, 2006 edition, 4.4.2).",
        "“Station” in the Inspector of operating devices, and “Stations without emergency stop” in Check > Electrical inputs.",
        None;
    IEC_ESTOP_LABEL = "iec60204.estop-label", Iec60204, "9.2.3.4.2",
        "Emergency stop label symbol", Warning,
        "The label of an emergency stop device carries the symbol IEC 60417-5638 (ISO 13850, 2006 edition, 4.4.6).",
        "“Label symbol” in the Inspector.",
        None;
    IEC_ESTOP_PRIORITY = "iec60204.estop-priority", Iec60204, "9.2.3.4.2",
        "Emergency stop is not bypassed", Error,
        "An emergency stop takes precedence over every other function: no other contact, button or emergency stop device sits across its contact and so overrides it (ISO 13850, 2006 edition, 4.1.1).",
        "The nets on both sides of each two-terminal emergency stop contact and the switching elements wired to both.",
        None;
    IEC_COIL_RETURN = "iec60204.coil-return", Iec60204, "9.4.3.1.2",
        "Coils return on the reference conductor", Warning,
        "One side of every coil is on the reference conductor (0 V or neutral) and the other is switched, so a single earth fault cannot start the machine or lose a stop. Contacts of a protective device directly on the contactor, with a very short link in the same enclosure, may sit in the return leg.",
        "The potentials on the nets of each coil: the supply (L, +24 V) and the reference (N, 0 V).",
        None;
    IEC_PUSHBUTTON_COLOUR = "iec60204.pushbutton-colour", Iec60204, "10.2.1",
        "Push-button colours", Warning,
        "A push-button's colour fits its function: start/on green, stop/off red, reset blue, with black, grey and white for neutral use.",
        "The properties “function” and “actuator colour” of the device or its part.",
        None;
    IEC_INDICATOR_COLOUR = "iec60204.indicator-colour", Iec60204, "10.3.2",
        "Indicator light colours", Warning,
        "A pilot lamp's colour fits what it says: red for danger, yellow for abnormal, green for normal, blue for action required, white for neutral.",
        "The property “function” of the lamp, and its coloured lamp symbol or the property “lens colour”.",
        None;
    IEC_NAMEPLATE = "iec60204.nameplate", Iec60204, "16.4",
        "Equipment marking data", Warning,
        "The data the equipment nameplate carries is stated: the supplier, and the rated voltage, phases, frequency and full-load current. Type, serial number and main document number are entered too and shown on the cover pages.",
        "Rated supply voltage, phases, frequency and full-load current in Check > Electrical inputs, and the supplier in Project settings > Project information.",
        None;

    IEC_INSTALLATION_DATA = "iec60204.installation-data", Iec60204, "17.2",
        "Installation information", Warning,
        "The documentation states what the installer needs about each incoming supply: its available short-circuit current and the system type (TN-S, TN-C-S, TN-C, TT or IT), next to the voltage, phases, frequency and full-load current of the equipment marking.",
        "“Short-circuit current Ik (max)” and “Earthing system” in Check > Electrical inputs.",
        None;
    IEC_MAIN_DOCUMENT = "iec60204.main-document", Iec60204, "17.2",
        "Main document", Warning,
        "When the documentation has more than one document, a main document lists the others. KoperCAD's main document is the contents page.",
        "A generated contents page when the project has two or more pages (Reports > Add generated page > Contents).",
        None;
    IEC_DOCUMENT_LIST = "iec60204.document-list", Iec60204, "17.3",
        "Documents listed with number and title", Warning,
        "The main document lists each document with its number and title, so a reader can find the others. KoperCAD's documents are the pages, listed on the contents page.",
        "A title on every drawn page (Page properties, or the page row in the Navigator).",
        None;

    IEC_PHASE_SEQUENCE = "iec60204.phase-sequence", Iec60204, "7.8",
        "Phase sequence protection", Warning,
        "Where a wrong phase sequence of the supply can be dangerous or damage the machine, a phase sequence protection is fitted.",
        "“Phases” (3) and “Wrong phase sequence is a risk” in Check > Electrical inputs, and a device or part with the property “phase sequence monitor”.",
        None;
    IEC_EARTH_FAULT = "iec60204.earth-fault-protection", Iec60204, "7.7",
        "Earth-fault protection", Warning,
        "Where additional earth-fault protection is wanted it is present, and it is a type B residual-current device when drives can put a dc component into the fault current.",
        "“Earth-fault protection wanted” in Check > Electrical inputs; residual-current devices drawn (by symbol, or the property “earth fault protection”) and their “RCD type” (AC, A, F, B).",
        None;
    IEC_CONTROL_INSULATION_FAULT = "iec60204.control-insulation-fault", Iec60204, "9.4.3.1",
        "Insulation faults in control circuits", Warning,
        "Control circuits are arranged so that an insulation fault cannot cause unintended starting, a dangerous movement or a machine that cannot be stopped: one of the four methods a) to d) is chosen, and the marks of that method are present.",
        "“Control circuit insulation fault method” in Check > Electrical inputs (a, b, c or d); for a) the 0 V, L- or neutral potential of the control devices connected to protective earth, for b) a device or part with the property “insulation monitor” and the common conductor not on protective earth, for c) a transformer pin named CT, MID or CENTRE on protective earth.",
        None;
    IEC_SUPPLY_MARKING = "iec60204.supply-terminal-marking", Iec60204, "5.1",
        "Incoming supply terminal marking", Warning,
        "Terminals for the incoming supply are clearly marked with the letter code of the conductor they take: L1, L2, L3, N and PE.",
        "Terminals that feed a supply potential (the terminal's feed) and the kind of that potential.",
        Some("Clause 5.1 asks for marking per IEC 60445; the letter codes used (L1 L2 L3 N PE; L+, L- or M for dc) are the usual ones, as the 60445 table itself is not on file.");
    IEC_PE_MARKING = "iec60204.pe-terminal-marking", Iec60204, "5.2",
        "Protective-earth terminal marking", Warning,
        "The terminal for the external protective conductor is marked with the letters PE, and a terminal marked PE is a protective-earth terminal.",
        "Terminal names and kinds on the terminal strips.",
        None;
    IEC_PE_PRESENT = "iec60204.pe-terminal-present", Iec60204, "5.2",
        "External PE terminal per incoming supply", Error,
        "Each incoming supply has an external terminal for the protective conductor in the same terminal strip, able to take the protective conductor the phase conductors call for (up to 16 mm² the phase size, then 16 mm², then half above 35 mm²).",
        "Terminal strips with terminals that feed a line potential, their PE terminals, the cross-sections of the wires on the supply terminals and the conductor range of the PE terminal's part.",
        None;
    IEC_MIN_SECTION = "iec60204.min-section", Iec60204, "12.2",
        "Smallest conductor cross-section", Error,
        "No copper conductor is smaller than the smallest section for its use: main and control circuits, single conductors and cable cores, inside and outside enclosures each have a floor.",
        "Cross-sections on wires (or cable cores), the circuit each wire is in (main or control, from the devices on its net) and the location tag of the devices at its ends (both ends at one location means inside an enclosure).",
        Some("Floors used, mm²: inside an enclosure 0.75 main and 0.2 control; outside 1.0 main (solid conductors need 1.5, not told apart here) and 1.0 control; cores of a multicore cable 0.75 main and 0.2 control. Copper only; aluminium needs 16 mm². A project can change each floor under “Limits of the standard” in the Standards check, with a reason.");
    IEC_VOLTAGE_DROP = "iec60204.voltage-drop", Iec60204, "12.5",
        "Voltage drop in the machine wiring", Error,
        "In the main circuits, the voltage drop from the supply to each load stays within 5 % of the nominal voltage in normal operation; this machine limit is used instead of the building limit.",
        "Lengths, cross-sections and load currents of the power wires in the single-line model; the supply voltage.",
        Some("Limit 5 % of the nominal voltage, as read in the 2018 edition; a project can change it under “Limits of the standard” in the Standards check, with a reason. The calculation counts the running current: starting is not covered for main circuits, and control circuits are judged against the devices' own minimum voltage, not by this rule.");

    // ----- NFPA 79 -------------------------------------------------------
    NFPA_SUPPLY_DISCONNECT = "nfpa79.supply-disconnect", Nfpa79, "5.3",
        "Supply disconnecting means", Error,
        "Every incoming supply is switched through a disconnecting means before any power load can be reached.",
        "A supply feed (Line potential) and the devices between it and the loads. A circuit breaker counts when its part or device states the property “isolating” as true.",
        None;
    NFPA_DISCONNECT_LOCKABLE = "nfpa79.disconnect-lockable", Nfpa79, "5.3.3",
        "Disconnecting means lockable in OFF", Warning,
        "The disconnecting means can be locked in the OFF position.",
        "The property “lockable” (true or false) on the disconnecting means or its part.",
        None;
    NFPA_PE_CONNECTION = "nfpa79.pe-connection", Nfpa79, "8.2",
        "Equipment grounding of motors", Error,
        "Every motor has its equipment grounding conductor connected, and to a protective-earth net.",
        "Motor symbols with a PE connection point and the potentials on the nets.",
        None;
    NFPA_GROUND_SIZE = "nfpa79.ground-size", Nfpa79, "8.2.2",
        "Equipment grounding conductor size", Error,
        "A motor's grounding conductor is sized for the rating of the overcurrent device that protects its branch.",
        "The rated current of the nearest overcurrent device upstream of the motor and the cross-section of its PE wire.",
        Some("Sizes follow the usual copper table for equipment grounding conductors (NEC 250.122 values); confirm them in your copy of NFPA 79.");
    NFPA_PE_COLOUR = "nfpa79.pe-colour", Nfpa79, "13.2",
        "Grounding conductor identification", Error,
        "A grounding conductor is green or green with a yellow stripe.",
        "Wire colours on protective-earth nets.",
        None;
    NFPA_NEUTRAL_COLOUR = "nfpa79.neutral-colour", Nfpa79, "13.2",
        "Grounded conductor identification", Warning,
        "A grounded (neutral) conductor is white or natural grey.",
        "Wire colours on neutral nets.",
        None;
    NFPA_CONDUCTOR_COLOUR = "nfpa79.conductor-colour", Nfpa79, "13.2",
        "Conductor colours by circuit", Warning,
        "Ungrounded power conductors are black (dc power blue), ac control red, dc control blue; interlock circuits fed from another source are yellow.",
        "Wire colours and which circuit each wire is in.",
        Some("Colour choices as understood for the edition; a project can override the table.");
    NFPA_CONDUCTOR_AMPACITY = "nfpa79.conductor-ampacity", Nfpa79, "12.5",
        "Conductor ampacity", Error,
        "A conductor can carry the current of the device that protects it, and a motor's conductors 125 % of its full-load current.",
        "Cross-sections on wires, rated currents of protective devices, motor full-load currents.",
        Some("Ampacities are the usual copper table values at 60 °C terminations (75 °C terminations can be chosen under “Limits of the standard”); confirm them in your copy.");
    NFPA_CONTROL_VOLTAGE = "nfpa79.control-voltage", Nfpa79, "9.1.1",
        "Control circuit voltage", Error,
        "AC control circuit voltage stays below the limit.",
        "The voltage on the potentials of control circuits.",
        Some("Limit: 120 V ac as understood for the edition; a project can change it under “Limits of the standard” in the Standards check, with a reason.");
    NFPA_CONTROL_PROTECTION = "nfpa79.control-protection", Nfpa79, "7.2",
        "Control circuit overcurrent protection", Warning,
        "Control circuits are protected against overcurrent between the source and the control devices.",
        "A supply feed and the devices between it and the control devices.",
        None;
    NFPA_SHORT_CIRCUIT_PROTECTION = "nfpa79.short-circuit-protection", Nfpa79, "7.2",
        "Short-circuit protection of power circuits", Error,
        "Every power load is reached from the supply only through an overcurrent protective device.",
        "A supply feed and the devices between it and each motor, drive or heater.",
        None;
    NFPA_MOTOR_OVERLOAD = "nfpa79.motor-overload", Nfpa79, "7.3",
        "Motor overload protection", Error,
        "Every motor is protected against overload.",
        "A supply feed, the devices between it and each motor, or the motor property “thermal protection”.",
        None;
    NFPA_MOTOR_BRANCH_SIZE = "nfpa79.motor-branch-size", Nfpa79, "7.2",
        "Motor branch-circuit protective device size", Error,
        "A motor's branch protective device is no larger than its type allows as a percentage of the motor's full-load current.",
        "The motor's full-load current, and the protective device's rated current and its “protection kind”.",
        Some("Percentages (300 % non-time-delay fuse, 175 % time-delay fuse, 250 % inverse-time breaker, 800 % instantaneous-trip breaker) follow the usual NEC 430.52 values; confirm them in your copy.");
    NFPA_ESTOP_PRESENT = "nfpa79.estop-present", Nfpa79, "9.2.5.4",
        "Emergency stop device present", Error,
        "The machine has an emergency stop device, unless the project states that none is required.",
        "An emergency stop or pull-cord symbol, or “Emergency stop required: no” in Check > Electrical inputs.",
        None;
    NFPA_ESTOP_CONTACT = "nfpa79.estop-contact", Nfpa79, "10.7",
        "Emergency stop has a break contact", Error,
        "An emergency stop device opens a normally closed contact.",
        "The library symbol of each emergency stop device.",
        None;
    NFPA_ESTOP_COLOUR = "nfpa79.estop-colour", Nfpa79, "10.7",
        "Emergency stop colours", Warning,
        "The actuator is red on a yellow background.",
        "The properties “actuator colour” and “background colour” of the device or its part.",
        None;
    NFPA_STOP_CATEGORY = "nfpa79.stop-category", Nfpa79, "9.2.2",
        "Emergency stop category", Error,
        "An emergency stop works as stop category 0 or 1, never 2.",
        "The property “stop category” of the device or its part.",
        None;
    NFPA_PUSHBUTTON_COLOUR = "nfpa79.pushbutton-colour", Nfpa79, "10.2",
        "Push-button colours", Warning,
        "A push-button's colour fits its function.",
        "The properties “function” and “actuator colour” of the device or its part.",
        None;
    NFPA_INDICATOR_COLOUR = "nfpa79.indicator-colour", Nfpa79, "10.3",
        "Indicator light colours", Warning,
        "A pilot lamp's colour fits what it says.",
        "The property “function” of the lamp, and its symbol or the property “lens colour”.",
        None;
    NFPA_SCCR = "nfpa79.sccr", Nfpa79, "7.2.10",
        "Short-circuit current rating", Error,
        "The short-circuit current rating of the control panel is determined and is not below the available fault current at the supply.",
        "“Short-circuit current Ik (max)” in Check > Electrical inputs and the ratings of the power components (see UL 508A).",
        None;
    NFPA_NAMEPLATE = "nfpa79.nameplate", Nfpa79, "16.5",
        "Machine nameplate data", Warning,
        "The machine nameplate data is stated: supply voltage, phases, frequency, full-load current and short-circuit current rating.",
        "Rated supply voltage, phases, frequency, full-load current and “Panel SCCR (marked)” in Check > Electrical inputs.",
        None;

    // ----- UL 508A -------------------------------------------------------
    UL_SCCR_COMPONENTS = "ul508a.sccr-components", Ul508a, "SB",
        "Component short-circuit ratings known", Warning,
        "Every power-circuit component has a short-circuit rating: marked on the part, or taken from the unmarked-component table of your copy.",
        "“SCCR” on the device (Inspector), or the property “SCCR kA” of its part (for protective devices the breaking capacity counts), or a default the project enters for that type.",
        Some("Unmarked-component defaults are not built in: enter the values from your own copy of UL 508A Supplement SB.");
    UL_SCCR_ADEQUATE = "ul508a.sccr-adequate", Ul508a, "SB",
        "Panel short-circuit rating covers the available fault current", Error,
        "The panel's short-circuit current rating, the lowest rating in the power circuit after any current-limiting protection, is at least the available fault current.",
        "“Short-circuit current Ik (max)” in Check > Electrical inputs and the ratings of all power-circuit components.",
        Some("The calculation is the simplified Supplement SB method (lowest rating, raised by an upstream current-limiting device whose let-through is within the component's rating); combination ratings and transformer secondaries are not modelled.");
    UL_SCCR_MARKING = "ul508a.sccr-marking", Ul508a, "SB",
        "Marked short-circuit rating matches the calculation", Warning,
        "The rating marked on the panel (“Panel SCCR (marked)”) is stated and does not exceed the calculated rating.",
        "“Panel SCCR (marked)” in Check > Electrical inputs.",
        None;
    UL_MOTOR_BRANCH_SIZE = "ul508a.motor-branch-size", Ul508a, "31",
        "Motor branch-circuit protective device size", Error,
        "A motor's branch protective device is no larger than its type allows as a percentage of the motor's full-load current.",
        "The motor's full-load current, and the protective device's rated current and its “protection kind”.",
        Some("Percentages as for NFPA 79 (usual NEC 430.52 values); confirm them in your copy.");
    UL_OVERLOAD_SETTING = "ul508a.overload-setting", Ul508a, "30",
        "Motor overload setting", Error,
        "An overload relay is set no higher than 125 % of the motor's full-load current (115 % for motors without a 1.15 service factor or 40 °C rise marking).",
        "The motor's full-load current and “service factor”, and the overload device's “setting A”.",
        Some("Percentages follow the usual NEC 430.32 values; confirm them in your copy.");
    UL_CONDUCTOR_AMPACITY = "ul508a.conductor-ampacity", Ul508a, "28",
        "Conductor ampacity", Error,
        "A conductor can carry the current of the device that protects it, and a motor's conductors 125 % of its full-load current.",
        "Cross-sections on wires, rated currents of protective devices, motor full-load currents.",
        Some("Ampacities are the usual copper table values at 60 °C terminations (75 °C terminations can be chosen under “Limits of the standard”); confirm them in your copy.");
    UL_GROUND_SIZE = "ul508a.ground-size", Ul508a, "29",
        "Bonding conductor size", Error,
        "A motor's grounding conductor is sized for the rating of the overcurrent device that protects its branch.",
        "The rated current of the nearest overcurrent device upstream of the motor and the cross-section of its PE wire.",
        Some("Sizes follow the usual copper table for equipment grounding conductors (NEC 250.122 values); confirm them in your copy.");
    UL_NAMEPLATE = "ul508a.nameplate", Ul508a, "Marking",
        "Panel nameplate data", Warning,
        "The panel nameplate data is stated: supply voltage, phases, frequency, full-load current and short-circuit current rating.",
        "Rated supply voltage, phases, frequency, full-load current and “Panel SCCR (marked)” in Check > Electrical inputs.",
        None;
}

/// The rule with this id.
pub fn rule(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id == id)
}

/// The rules of one standard, in table order.
pub fn rules_of(set: StandardSet) -> impl Iterator<Item = &'static Rule> {
    RULES.iter().filter(move |r| r.set == set)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_prefixed_by_their_set() {
        let mut ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "duplicate rule id");
        for r in RULES {
            assert!(
                r.id.starts_with(&format!("{}.", r.set.id())),
                "{} is not in set {}",
                r.id,
                r.set.id()
            );
            assert!(!r.clause.is_empty() && !r.title.is_empty());
            assert!(r.requirement.ends_with('.'), "{}", r.id);
        }
    }

    #[test]
    fn every_set_has_rules() {
        for set in StandardSet::ALL {
            assert!(rules_of(set).count() >= 7, "{set:?}");
        }
    }
}
