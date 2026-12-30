//! The inspector (DESIGN.md §3): an overlay that appears with a selection
//! and slides away when it clears. It opens on the side away from the
//! selection so it never hides what was selected. Relations come first
//! (where the device is drawn: its main function and contacts), then the
//! part, then a search over every other property. The tag and the
//! description are edited in place, each edit one undo step.

use eframe::egui;
use novo_canvas::model::SymbolArt;
use novo_core::{AnyId, DeviceId, DeviceKind, DeviceTag, Project, SymbolRole, Value};
use novo_theme::{icons, widgets};
use novo_xref::{Place, XrefIndex};

use super::part_picker::{Candidate, PartPicker, device_candidates, picker_ui};
use super::symbol_preview::{self, SymbolPreview, symbol_preview};
use super::xref::xref_of;
use super::{Level, NovoApp};

/// The inspector's width.
pub(super) const INSPECTOR_WIDTH: f32 = 320.0;
/// Its distance from the canvas edges; the top clears the outline toggle
/// and the HUD.
const MARGIN: f32 = 12.0;

/// What the inspector shows for one device.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DeviceInfo {
    pub device: DeviceId,
    pub tag: String,
    pub description: String,
    /// `Manufacturer order-number`, empty without a part.
    pub part: String,
    /// Whether the part is written on the drawing (a part number text sits on
    /// its symbol); `None` without a part or a symbol to carry it.
    pub part_on_drawing: Option<bool>,
    /// Where the device is drawn: its main function, then the rest in
    /// reading order.
    pub relations: Vec<Relation>,
    /// The floor plan side of the device: its breaker, or the points it feeds.
    pub plan: super::floor_plan::links::PlanLinks,
    pub properties: Vec<(String, String)>,
    /// For a property the device sets differently from its part: the
    /// part's own value, which the reset arrow goes back to.
    pub part_values: Vec<(String, String)>,
    /// The set time in seconds, for a device with a timer contact.
    pub delay: Option<f64>,
    /// For a soft starter or drive: ramp time in seconds and, for a soft starter, the start
    /// voltage in percent.
    pub soft: Option<(f64, Option<f64>)>,
    /// For a plug or socket: the tag of its other half (`plug.mate`),
    /// empty when none is named. `None` for any other device.
    pub mate: Option<String>,
    /// For a PLC card: whether it is marked as a safety card (`plc.safe`). `None` for any
    /// other device.
    pub safe: Option<bool>,
    /// For a contactor: whether a mechanical interlock is stated on it (`mechanical_interlock`).
    /// `None` for any other device.
    pub interlock: Option<bool>,
    /// For a timer with an on-delay contact: what it does with it. `None` for any other device.
    pub timer_mode: Option<novo_sim::TimerMode>,
    /// The calculation inputs ([`DEVICE_INPUTS`]) as the checks read them:
    /// the device's own value, else its part's. `(value, from the part)`.
    pub calc_inputs: Vec<(String, bool)>,
    /// A symbol of the device is a protective device (the symbol library's
    /// `/protection/` group, how the protection study tells them apart),
    /// whatever its tag letter is.
    pub protective: bool,
    /// An operating device (push button, selector, emergency stop): the
    /// operator position it belongs to, and for an emergency stop also the
    /// label symbol (`None` for other operating devices).
    pub operator: Option<OperatorInfo>,
    /// The taps of a single-phase transformer, for the Taps section.
    pub taps: Option<novo_editor::taps::Taps>,
}

/// The operator checks' data of an operating device (ISO 13850 4.4.2, 4.4.6).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OperatorInfo {
    pub station: String,
    pub label_symbol: Option<String>,
}

/// One entry of [`DEVICE_INPUTS`]: key, label, unit, typical entry.
type DeviceInput = (&'static str, &'static str, &'static str, &'static str);
/// What an input shows: the value and whether it comes from the part.
type InputValue = (String, bool);

/// The numbers a device states for the calculations: property key, label,
/// unit and what a typical entry looks like. `trip_curve` is a letter.
/// A calculation note as a person reads it: property keys such as `load_inertia_kgm2` become the
/// names the Inspector gives those fields (PC2-262).
pub(super) fn with_field_names(note: &str) -> String {
    note.split_inclusive(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(|piece| {
            let word = piece.trim_end_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
            let name = word
                .contains('_')
                .then(|| DEVICE_INPUTS.iter().find(|(key, ..)| *key == word))
                .flatten();
            match name {
                Some((_, label, ..)) => format!("{label}{}", &piece[word.len()..]),
                None => piece.to_owned(),
            }
        })
        .collect()
}

pub(super) const DEVICE_INPUTS: [(&str, &str, &str, &str); 59] = [
    ("rated_current_a", "Rated current", "A", "16"),
    ("loop_supply_v", "Loop supply voltage", "V", "24"),
    ("loop_min_v", "Minimum terminal voltage", "V", "12"),
    ("loop_max_ma", "Largest loop current", "mA", "22"),
    ("loop_series_ohm", "Other loop resistance", "ohm", "250"),
    ("breaking_capacity_ka", "Breaking capacity", "kA", "10"),
    ("trip_curve", "Trip curve", "B C D", "C"),
    ("sccr_ka", "SCCR", "kA", "10"),
    (
        "let_through_i2t",
        "Let-through I\u{b2}t",
        "A\u{b2}s",
        "30000",
    ),
    (
        "let_through_i2t_source",
        "Let-through I\u{b2}t source",
        "",
        "maker or estimated",
    ),
    ("setting_min_a", "Relay setting min", "A", "6"),
    ("setting_max_a", "Relay setting max", "A", "10"),
    ("ac3_current_a", "AC-3 current", "A", "25"),
    ("flc_a", "Full-load current", "A", "40"),
    ("power_w", "Power", "W", "1500"),
    // Energy (Check > Calculations > Energy reads them), near the top so they are easy to find.
    ("efficiency_pct", "Efficiency at the plate load", "%", "91"),
    (
        "power_factor",
        "Power factor at the plate load",
        "cos",
        "0.82",
    ),
    (
        "load_profile",
        "Load profile",
        "hours@% per year",
        "4000@100, 2000@60",
    ),
    ("standby_w", "Standby power (machine stopped)", "W", "12"),
    ("distance_m", "Distance from supply", "m", "400"),
    ("network", "Voltage network", "name", "Drive"),
    // Hazardous area (Check > the plant data lines read them).
    ("zone", "Hazardous zone", "0 1 2 20 21 22", "1"),
    (
        "ex_marking",
        "Ex marking",
        "as on the plate",
        "II 2G Ex eb IIC T3",
    ),
    ("ip_required", "IP code the place needs", "IP", "IP65"),
    ("output_voltage_v", "Output voltage", "V", "24"),
    ("secondary_voltage_v", "Secondary voltage", "V", "48"),
    ("rated_power_va", "Rated power", "VA", "160"),
    ("uk_percent", "Short-circuit voltage uk", "%", "6"),
    ("ukr_percent", "Resistive part ukr", "%", "3"),
    ("vector_group", "Vector group", "Dyn11", "Dyn11"),
    ("inrush_ratio", "Inrush ratio", "x I1n", "12"),
    ("inrush_tau_s", "Inrush time constant", "s", "0.2"),
    (
        "start_method",
        "Starting method",
        "dol star-delta soft drive",
        "soft",
    ),
    ("locked_current_ratio", "Locked-rotor current", "x In", "7"),
    ("locked_torque_ratio", "Locked-rotor torque", "x Mn", "2"),
    ("load_torque_ratio", "Load torque at start", "x Mn", "0.5"),
    ("load_inertia_kgm2", "Load inertia", "kg m2", "0.5"),
    ("changeover_ms", "Star-delta changeover time", "ms", "80"),
    (
        "changeover_type",
        "Star-delta transition",
        "open closed",
        "closed",
    ),
    (
        "transition_resistor_pu",
        "Transition resistors",
        "x Z locked",
        "0.5",
    ),
    ("starts_per_hour", "Starts per hour", "1/h", "10"),
    (
        "cyclic_duration_pct",
        "Running share of the cycle",
        "%",
        "50",
    ),
    ("thermal_class", "Insulation thermal class", "B F H", "F"),
    (
        "max_starts_per_hour",
        "Starts per hour allowed (plate)",
        "1/h",
        "20",
    ),
    // The maker's pair tables and the settings of an electronic trip unit
    // (Check > Protection > Map reads them).
    ("selectivity_pairs", "Selectivity table", "", "NSX100=6"),
    ("backup_pairs", "Back-up table", "", "NSX100=25"),
    (
        "coordination_pairs",
        "Starter coordination",
        "",
        "3RV2021=2@50",
    ),
    ("trip_unit", "Trip unit", "", "electronic"),
    ("setting_a", "Setting Ir", "A", "63"),
    ("tr_s", "Long-time delay tr", "s at 6 Ir", "12"),
    ("isd", "Short-time pickup Isd", "x Ir", "8"),
    ("tsd_s", "Short-time delay tsd", "s", "0.3"),
    ("ii", "Instantaneous pickup Ii", "x Ir", "12"),
    ("icw_ka", "Short-time withstand Icw", "kA", "20"),
    // Earth faults: residual current protection and the circuit's reach.
    ("rcd_ma", "RCD residual current IΔn", "mA", "30"),
    ("rcd_type", "RCD type", "AC A F B", "A"),
    ("rcd_selective", "RCD selective (S)", "yes", "yes"),
    (
        "circuit_length_m",
        "Circuit length to farthest point",
        "m",
        "25",
    ),
    ("leakage_ma", "Earth leakage in normal use", "mA", "1.5"),
];

/// The settings that only an electronic trip unit has: shown once the
/// device states `trip_unit`, or when one of them already holds a value.
const ELECTRONIC_KEYS: [&str; 6] = ["setting_a", "tr_s", "isd", "tsd_s", "ii", "icw_ka"];

/// Whether a calculation input makes sense for a device with this letter
/// code. Only a contactor or relay (IEC 81346 class K: `K`, `KM`, `KA`) with
/// no protective symbol (an overload relay tagged `-K3` has one) has rows hidden, the ones that belong to protective devices: it has no trip
/// curve, breaking capacity, let-through energy or overload setting. Every
/// other code, a two-letter one like `QF` or `FR` and an unknown one
/// included, shows everything, so a value can always be typed. A hidden row
/// that holds a value is shown anyway, see [`visible_inputs`].
pub(super) fn input_applies(key: &str, letter: &str, protective: bool) -> bool {
    let contactor = letter.starts_with('K') && !protective;
    // A signal lamp or horn (class H) breaks nothing: it has no trip curve, breaking
    // capacity, SCCR, let-through energy or relay setting (lesson walk F9-6).
    let signal = letter.starts_with('H') && !protective;
    // A push button or selector (class S) switches a control circuit: it protects nothing
    // and carries no load of its own (finding L8-11).
    let control = letter.starts_with('S') && !protective;
    // A transmitter or sensor breaks no fault current and has no relay setting.
    let sensor = letter.starts_with('B') && !protective;
    // A motor (class M) is protected by others: no trip curve or breaking capacity of its own
    // (walk batch 33).
    let motor = letter.starts_with('M') && !protective;
    match key {
        "breaking_capacity_ka"
        | "trip_curve"
        | "let_through_i2t"
        | "let_through_i2t_source"
        | "setting_min_a"
        | "setting_max_a"
        | "selectivity_pairs"
        | "backup_pairs"
        | "trip_unit"
        | "ac3_current_a"
            if sensor =>
        {
            false
        }
        "sccr_ka"
        | "setting_min_a"
        | "setting_max_a"
        | "let_through_i2t"
        | "let_through_i2t_source"
        | "trip_curve"
        | "breaking_capacity_ka"
        | "selectivity_pairs"
        | "backup_pairs"
        | "trip_unit"
        | "ac3_current_a"
        | "flc_a"
        | "power_w"
            if control =>
        {
            false
        }
        "sccr_ka"
        | "setting_min_a"
        | "setting_max_a"
        | "let_through_i2t"
        | "let_through_i2t_source"
        | "trip_curve"
        | "breaking_capacity_ka"
        | "selectivity_pairs"
        | "backup_pairs"
        | "trip_unit"
        | "ac3_current_a"
        | "flc_a"
            if signal =>
        {
            false
        }
        "breaking_capacity_ka"
        | "trip_curve"
        | "let_through_i2t"
        | "let_through_i2t_source"
        | "setting_min_a"
        | "setting_max_a"
        | "selectivity_pairs"
        | "backup_pairs"
        | "trip_unit" => !(contactor || motor),
        // The 4-20 mA loop budget is stated on a transmitter or sensor (class B).
        "loop_supply_v" | "loop_min_v" | "loop_max_ma" | "loop_series_ohm" => {
            letter.starts_with('B')
        }
        // Only a contactor or starter has a coordination row of its own.
        "coordination_pairs" => contactor,
        // What a power supply or transformer (class T) gives out; its output
        // nets carry it.
        "output_voltage_v"
        | "secondary_voltage_v"
        | "rated_power_va"
        | "uk_percent"
        | "ukr_percent"
        | "vector_group"
        | "inrush_ratio"
        | "inrush_tau_s" => letter.starts_with('T'),
        // How a motor starts and what the start asks of the supply.
        "start_method"
        | "locked_current_ratio"
        | "locked_torque_ratio"
        | "load_torque_ratio"
        | "load_inertia_kgm2"
        | "changeover_ms"
        | "changeover_type"
        | "transition_resistor_pu"
        | "starts_per_hour"
        | "cyclic_duration_pct"
        | "thermal_class"
        | "max_starts_per_hour"
        | "efficiency_pct"
        | "power_factor"
        | "load_profile" => letter.starts_with('M'),
        "rcd_ma" | "rcd_type" | "rcd_selective" | "circuit_length_m" => protective && !contactor,
        // Loads that leak to earth: sockets, heating, and drives with their filters.
        "leakage_ma" => ['X', 'E', 'T', 'U'].iter().any(|c| letter.starts_with(*c)),
        _ => true,
    }
}

/// The input rows to show for a device: those that apply to its letter
/// code, and any other that holds a value, whether the device's own or its
/// part's. A value the checks read is therefore never hidden: the person can
/// see it, and clear it when it is their own. A contactor with nothing
/// entered simply has no empty protective rows.
fn visible_inputs<'a>(
    info: &'a DeviceInfo,
    letter: &str,
) -> Vec<(&'static DeviceInput, &'a InputValue)> {
    let electronic = DEVICE_INPUTS
        .iter()
        .zip(&info.calc_inputs)
        .any(|((key, ..), (shown, _))| *key == "trip_unit" && !shown.is_empty());
    DEVICE_INPUTS
        .iter()
        .zip(&info.calc_inputs)
        .filter(|((key, ..), (shown, _))| {
            if ELECTRONIC_KEYS.contains(key) && !electronic && shown.is_empty() {
                return false;
            }
            input_applies(key, letter, info.protective) || !shown.is_empty()
        })
        .collect()
}

/// The faded text in an empty box. Always "e.g.": a bare `C` or `Dyn11` looked
/// like a value that was already filled in.
fn input_hint(typical: &str) -> String {
    format!("e.g. {typical}")
}

/// Reads an entry for a calculation input: empty clears it, `trip_curve`
/// takes B, C or D, every other input a positive number.
pub(super) fn parse_device_input(key: &str, text: &str) -> Result<Option<Value>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if key == "network" || key == "ex_marking" {
        return Ok(Some(Value::Text(text.to_owned())));
    }
    if key == "zone" {
        let zones = novo_checks::plant::ZONES;
        if let Some(zone) = zones.iter().find(|z| **z == text) {
            return Ok(Some(Value::Text((*zone).to_owned())));
        }
        if text.eq_ignore_ascii_case("safe") {
            return Ok(Some(Value::Text("safe".to_owned())));
        }
        return Err(format!(
            "\"{text}\" is not a zone: use 0, 1, 2, 20, 21, 22 or safe"
        ));
    }
    if key == "ip_required" {
        return match novo_checks::plant::parse_ip(text) {
            Some((solids, water)) => Ok(Some(Value::Text(format!("IP{solids}{water}")))),
            None => Err(format!(
                "\"{text}\" is not an IP code: use for example IP65"
            )),
        };
    }
    if key == "vector_group" {
        return match novo_sim::transformer::VectorGroup::parse(text) {
            Some(g) => Ok(Some(Value::Text(g.label()))),
            None => Err(format!(
                "\"{text}\" is not a vector group: use for example Dyn11, YNyn0, Yzn5 or Dd0"
            )),
        };
    }
    if key == "start_method" {
        return match novo_checks::calc::start::Method::parse(text) {
            Some(m) => Ok(Some(Value::Text(m.key().to_owned()))),
            None => Err(format!(
                "\"{text}\" is not a starting method: use dol, star-delta, autotransformer, soft or drive"
            )),
        };
    }
    if key == "thermal_class" {
        return match novo_checks::calc::start_heat::ThermalClass::parse(text) {
            Some(c) => Ok(Some(Value::Text(c.label().to_owned()))),
            None => Err(format!("\"{text}\" is not a thermal class: use B, F or H")),
        };
    }
    if key == "selectivity_pairs" || key == "backup_pairs" {
        return novo_checks::protection::pairs::parse_limits(text)
            .map(|_| Some(Value::Text(text.to_owned())));
    }
    if key == "coordination_pairs" {
        return novo_checks::protection::pairs::parse_coordination(text)
            .map(|_| Some(Value::Text(text.to_owned())));
    }
    if key == "trip_unit" {
        return match text.to_ascii_lowercase().as_str() {
            "electronic" | "lsi" => Ok(Some(Value::Text("electronic".to_owned()))),
            _ => Err(format!(
                "\"{text}\" is not a trip unit: type electronic for an electronic unit, or leave it empty"
            )),
        };
    }
    if key == "rcd_type" {
        return match novo_checks::protection::live::RcdType::parse(text) {
            Some(t) => Ok(Some(Value::Text(t.label().to_owned()))),
            None => Err(format!("\"{text}\" is not an RCD type: use AC, A, F or B")),
        };
    }
    if key == "rcd_selective" {
        return match text.to_ascii_lowercase().as_str() {
            "s" | "yes" | "ja" => Ok(Some(Value::Text("yes".to_owned()))),
            "no" | "nee" => Ok(None),
            _ => Err(format!(
                "\"{text}\": type yes for a selective type, or leave it empty"
            )),
        };
    }
    if key == "load_profile" {
        return novo_checks::energy::parse_profile(text)
            .map(|_| Some(Value::Text(text.to_owned())));
    }
    if key == "efficiency_pct" || key == "power_factor" {
        let max = if key == "power_factor" { 1.0 } else { 100.0 };
        return match text.replace(',', ".").parse::<f64>() {
            Ok(v) if v.is_finite() && v > 0.0 && v <= max => Ok(Some(Value::Float(v))),
            _ => Err(format!(
                "\"{text}\" is not a number above 0 and up to {max}"
            )),
        };
    }
    if key == "trip_curve" {
        return match text.to_ascii_uppercase().as_str() {
            c @ ("B" | "C" | "D") => Ok(Some(Value::Text(c.to_owned()))),
            _ => Err(format!("\"{text}\" is not a trip curve: use B, C or D")),
        };
    }
    if key == "let_through_i2t_source" {
        return match text.to_ascii_lowercase().as_str() {
            w @ ("maker" | "estimated") => Ok(Some(Value::Text(w.to_owned()))),
            _ => Err(format!(
                "\"{text}\" is not a source: use maker or estimated"
            )),
        };
    }
    match text.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(Some(Value::Float(v))),
        _ => Err(format!("\"{text}\" is not a positive number")),
    }
}

/// One place the device is drawn: `NO 13-14 2.6`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Relation {
    pub row: String,
    pub place: Place,
    /// The main function (a contactor's coil).
    pub main: bool,
    /// What it is, `Coil`, `NO contact`, `Main contacts`.
    pub what: String,
    /// Its connection designations, `13-14`; empty for a coil.
    pub pins: String,
    /// Where: `Page 3 Control circuit, column 4`.
    pub page: String,
    /// A picture of the symbol as drawn there.
    pub preview: Option<SymbolPreview>,
}

/// The inspector's fields while they are edited.
#[derive(Debug, Default)]
pub(super) struct InspectorState {
    pub(super) device: Option<DeviceId>,
    tag: String,
    description: String,
    /// What the two boxes above were last filled with: only a box that differs from it was
    /// typed in, whatever changed the project in the meantime.
    filled: (String, String),
    delay: String,
    ramp: String,
    start: String,
    mate: String,
    /// Why the tag just typed was not taken, under the field until the next edit.
    tag_error: Option<String>,
    pub(super) filter: String,
    /// The pin: a pinned inspector stays where it is with nothing selected
    /// and shows the page (DESIGN.md §3).
    pub(super) pinned: bool,
    /// What placing left selected, until it is clicked or the selection moves on.
    just_placed: Vec<AnyId>,
    /// The device a click in the live view switched: it stays selected without the card
    /// opening over the Live card and moving the view (PW-B-021).
    pub(super) live_switched: Option<novo_core::SymbolId>,
    /// The Part row's search list.
    picker: PartPicker,
    /// What was shown last, drawn while the panel slides away.
    leaving: Option<(DeviceInfo, bool)>,
}

impl InspectorState {
    /// Another project is open: an open part search would still list the old one's matches.
    pub(super) fn close_picker(&mut self) {
        self.picker.close();
    }
}

/// The property the source interlock check reads (`novo_checks`, `source_interlock`).
const INTERLOCK_KEY: &str = "mechanical_interlock";

/// What an inspector click or edit asks for.
enum InspectorAction {
    Go(Place),
    /// The pointer rests on a relation: light it on the drawing.
    Preview(Place),
    Rename(String),
    Describe(String),
    SetDelay(f64),
    SetTimerMode(novo_sim::TimerMode),
    /// A soft starter's property (`ramp_s` or `start_percent`).
    SetSoft(&'static str, f64),
    /// The tag of a plug's other half; empty clears it.
    SetMate(String),
    /// A PLC card marked, or unmarked, as a safety card.
    SetSafe(bool),
    /// States (or withdraws) a mechanical interlock on a contactor.
    SetInterlock(bool),
    /// The reset arrow of an overridden property: back to the part's value.
    ResetProperty(String),
    Pin(bool),
    /// The close button: unpin and clear the selection, so the panel slides away.
    Close,
    /// The Part row's "Write on the drawing" switch.
    ShowPartNumber(bool),
    /// A part picked in the Part row.
    AssignPart(novo_parts::PartKey),
    /// A calculation input edited: property key and the text typed.
    SetInput(&'static str, String),
    /// A mechanical load entry (`mech_*`): property key and the text typed.
    SetMech(&'static str, String),
    /// An operator field (`station`, `label_symbol`): property key and the text typed; empty clears it.
    SetOperator(&'static str, String),
    /// The taps of a transformer edited in the Taps section.
    SetTaps(novo_editor::taps::Taps),
}

/// The one device the selection draws, if it draws exactly one.
pub(super) fn selected_device(project: &Project, selection: &[AnyId]) -> Option<DeviceId> {
    let mut devices = selection.iter().filter_map(|id| match id {
        AnyId::Device(d) => Some(*d),
        AnyId::Symbol(s) => match project.symbol(*s)?.role {
            SymbolRole::Device { device, .. } => Some(device),
            _ => None,
        },
        _ => None,
    });
    let first = devices.next()?;
    devices.all(|d| d == first).then_some(first)
}

/// What a device's own row in Relations is called: `Coil` for a coil, else
/// the symbol's name (a breaker is not a coil).
fn main_function_name(project: &Project, symbol: novo_core::SymbolId) -> String {
    let Some(key) = project.symbol(symbol).map(|s| s.symbol.0.as_str()) else {
        return "Device".to_owned();
    };
    if key.contains("/coils/") {
        return "Coil".to_owned();
    }
    novo_symbols::Pack::ALL
        .iter()
        .find_map(|&p| novo_symbols::Library::shared(p).get(key))
        .map_or_else(|| "Device".to_owned(), |s| s.name.clone())
}

pub(super) fn device_info(
    project: &Project,
    index: Option<&XrefIndex>,
    art: Option<&dyn SymbolArt>,
    device: DeviceId,
) -> Option<DeviceInfo> {
    let d = project.device(device)?;
    let part = d
        .parts
        .first()
        .and_then(|&p| project.part(p))
        .map(|p| format!("{} {}", p.manufacturer, p.order_number))
        .unwrap_or_default();
    let relations: Vec<_> = index
        .map(|index| {
            index
                .device_references(device)
                .into_iter()
                .map(|r| {
                    let title = project
                        .page(r.location.page)
                        .map(|p| p.title.as_str())
                        .unwrap_or_default();
                    let at = page_line(&r.location, title);
                    let what = match (r.main, r.kind.label()) {
                        (true, _) => main_function_name(project, r.symbol),
                        (false, "main") => "Main contacts".to_owned(),
                        (false, "") => "Symbol".to_owned(),
                        (false, k) => format!("{k} contact"),
                    };
                    let preview = art.and_then(|art| symbol_preview(project, art, r.symbol));
                    (
                        r.row(),
                        Place::of(r),
                        r.main,
                        what,
                        r.pins.clone(),
                        at,
                        preview,
                    )
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // The main function first (a contactor's coil), then the rest in
    // reading order.
    let mut relations: Vec<Relation> = relations
        .into_iter()
        .map(|(row, place, main, what, pins, page, preview)| Relation {
            row,
            place,
            main,
            what,
            pins,
            page,
            preview,
        })
        .collect();
    relations.sort_by_key(|r| !r.main);
    let properties = d
        .properties
        .iter()
        .map(|(k, v)| (k.clone(), value_text(v)))
        .collect();
    let part_values = d
        .parts
        .first()
        .and_then(|&p| project.part(p))
        .map(|p| {
            d.properties
                .iter()
                .filter_map(|(k, v)| {
                    let own = p.properties.get(k)?;
                    (own != v).then(|| (k.clone(), value_text(own)))
                })
                .collect()
        })
        .unwrap_or_default();
    let part_props = d.parts.first().and_then(|&p| project.part(p));
    let calc_inputs = DEVICE_INPUTS
        .iter()
        .map(|(key, ..)| match d.properties.get(*key) {
            Some(v) => (value_text(v), false),
            None => part_props
                .and_then(|p| p.properties.get(*key))
                .map_or((String::new(), false), |v| (value_text(v), true)),
        })
        .collect();
    let timed = project
        .symbols()
        .filter(|s| s.device() == Some(device))
        .any(novo_sim::is_timer_contact);
    let delay = timed.then(|| novo_sim::delay_seconds(project, device));
    let soft = project
        .symbols()
        .find(|s| {
            s.device() == Some(device)
                && (s.symbol.0.ends_with("/drives/soft_starter")
                    || s.symbol.0.ends_with("/drives/frequency_converter"))
        })
        .map(|s| {
            let set = novo_sim::softstart::SoftStart::of(project, s.id);
            let start = s
                .symbol
                .0
                .ends_with("/drives/soft_starter")
                .then_some((set.start * 1000.0).round() / 10.0);
            (set.ramp_s, start)
        });
    Some(DeviceInfo {
        device,
        tag: d.tag.to_string(),
        description: d.description.clone(),
        part,
        part_on_drawing: super::part_number::on_drawing(project, device, true),
        relations,
        plan: super::floor_plan::links::plan_links(project, device),
        properties,
        part_values,
        delay,
        timer_mode: (timed
            && project
                .symbols()
                .any(|s| s.device() == Some(device) && s.symbol.0.ends_with("_delay_on")))
        .then(|| novo_sim::timer_mode(project, device)),
        soft,
        mate: (d.kind == DeviceKind::Connector).then(|| match d.properties.get("plug.mate") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        }),
        safe: (d.kind == DeviceKind::Plc).then(|| novo_plc::card::is_safe(project, d)),
        interlock: project
            .symbols()
            .filter(|s| s.device() == Some(device))
            .any(|s| s.symbol.0.contains("/contactors/"))
            .then(|| {
                d.properties.get(INTERLOCK_KEY).is_some_and(|v| {
                    !matches!(
                        value_text(v).trim().to_lowercase().as_str(),
                        "" | "no" | "false" | "0"
                    )
                })
            }),
        calc_inputs,
        protective: project
            .symbols()
            .filter(|s| s.device() == Some(device))
            .any(|s| s.symbol.0.contains("/protection/")),
        taps: novo_editor::taps::Taps::of_placed(project, device),
        operator: {
            let (operating, estop) = novo_parts::operator_roles(project, device);
            let text = |key: &str| match d.properties.get(key) {
                Some(v) => value_text(v),
                None => String::new(),
            };
            operating.then(|| OperatorInfo {
                station: text(novo_parts::STATION_KEY),
                label_symbol: estop.then(|| text(novo_parts::LABEL_SYMBOL_KEY)),
            })
        },
    })
}

fn value_text(value: &Value) -> String {
    match value {
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Text(t) => t.clone(),
    }
}

impl NovoApp {
    /// The inspector over the canvas, while the selection draws one device.
    pub(super) fn inspector(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        self.inspector_inner(ctx, canvas);
        // The field rows noted where they drew (W-ANCH).
        self.flush_field_anchors(ctx);
    }

    fn inspector_inner(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        // The rectangle panels keep clear of is only published below for a selected device: a
        // deselect (or a closed project) must not leave the old one behind, or an unmoved panel
        // such as the Live card keeps stepping aside from a symbol that is no longer selected.
        super::window2::selection::clear(ctx);
        if !self.is_open() {
            return;
        }
        let selection = self.selection();
        // While a symbol is being placed the one just dropped is selected, and
        // a card opening over the sheet after every click would sit on the
        // spot of the next one: it waits for the Select tool.
        let placing = self.canvas.schematic_ref().is_some_and(|v| {
            matches!(
                v.editor.tool(),
                novo_editor::tool::Tool::Place(_) | novo_editor::tool::Tool::Paste(_)
            )
        });
        // During a lesson the symbol just placed does not bring the card up either, unless the
        // step points at it: it covered the next spot and its labels (R2B41-4). A click on the
        // sheet or another selection shows it as always.
        if placing {
            self.wb.inspector.just_placed = selection.clone();
        } else if selection != self.wb.inspector.just_placed
            || ctx.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| canvas.contains(p))
            })
        {
            self.wb.inspector.just_placed.clear();
        }
        let quiet = !self.wb.inspector.just_placed.is_empty() && self.learn_wants_quiet_inspector();
        // Wires picked together with devices or texts are a mixed selection: the card
        // says what is selected instead of showing one kind's fields (PW-A-018).
        let has_wire = selection.iter().any(|id| matches!(id, AnyId::Wire(_)));
        let mixed = has_wire
            && selection
                .iter()
                .any(|id| !matches!(id, AnyId::Wire(_) | AnyId::Junction(_)));
        // A click on the sheet or another selection shows the card again.
        if let Some(switched) = self.wb.inspector.live_switched
            && (!self.wb.live.on
                || selection != [AnyId::Symbol(switched)]
                || ctx.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer.interact_pos().is_some_and(|p| canvas.contains(p))
                }))
        {
            self.wb.inspector.live_switched = None;
        }
        let switched = self.wb.inspector.live_switched.is_some() && !self.wb.inspector.pinned;
        let device = self
            .backend
            .document()
            .filter(|_| !placing && !quiet && !mixed && !switched)
            .and_then(|doc| selected_device(doc.project(), &selection));
        // An edit not yet committed (the field still has the cursor) is kept
        // when the selection moves off the device, or clears.
        if let Some(editing) = self.wb.inspector.device
            && device != Some(editing)
        {
            self.commit_inspector_edit(editing);
        }
        // Another device starts at its tag, not where the last one was scrolled to
        // (PC2-349).
        if device.is_some() && self.wb.inspector.device != device {
            super::panel_dock::scroll_to_top(ctx, "inspector");
        }
        let slide = ctx.animate_bool_with_time(
            egui::Id::new("inspector_slide"),
            device.is_some() || self.wb.inspector.pinned,
            0.15,
        );
        // The card floats over the sheet: tell the canvas how much of its
        // edge it takes so a view of the whole sheet is fitted beside it.
        let card = INSPECTOR_WIDTH + 2.0 * MARGIN;
        let room = match device {
            Some(_) if self.selection_under_inspector(canvas, &selection) => [card, 0.0],
            Some(_) => [0.0, card],
            None if self.wb.inspector.pinned => [0.0, card],
            None => [0.0, 0.0],
        };
        // Docked, the card takes its own column; split, it is beside the panes or
        // belongs to none of them (a narrow pane would shrink to a stamp). Either
        // way the drawing gives up no room for it, so a click does not rezoom it
        // under the pointer (PC2-68).
        // Floated by the person it sits where they put it, not at the right edge: making room
        // there fitted the page into a sliver (PC2-300).
        let room = if self.split.active()
            || super::panel::stands_docked(ctx, "inspector")
            || super::panel_dock::was_floated(ctx, "inspector")
        {
            [0.0, 0.0]
        } else {
            room
        };
        if let Some(view) = self.canvas.schematic() {
            view.canvas.card_room = room;
        }
        if placing && !self.wb.inspector.pinned {
            if let Some(view) = self.canvas.schematic() {
                view.canvas.card_room = [0.0, 0.0];
            }
            return;
        }
        if device.is_none() && !mixed && self.wire_panel(ctx, canvas) {
            return;
        }
        if device.is_none() && !quiet && self.feed_panel(ctx, canvas) {
            self.wb.inspector.leaving = None;
            return;
        }
        if device.is_none() {
            let devices = self.multi_selected_devices();
            if (devices.len() >= 2 || mixed) && self.multi_inspector(ctx, canvas, &devices) {
                self.wb.inspector.leaving = None;
                return;
            }
        }
        let Some(device) = device else {
            self.inspector_without_device(ctx, canvas, slide);
            return;
        };
        self.preview_art_ready();
        let info = {
            let index = xref_of(&*self.backend, &*self.canvas, &mut self.wb.xref);
            let Some(doc) = self.backend.document() else {
                return;
            };
            let art = self.wb.preview_art.as_ref().map(|a| a as &dyn SymbolArt);
            device_info(doc.project(), index, art, device)
        };
        let Some(mut info) = info else {
            return;
        };
        if info.part_on_drawing.is_some() {
            info.part_on_drawing = self.backend.document().and_then(|d| {
                super::part_number::on_drawing(d.project(), device, self.part_numbers_default())
            });
        }
        let left = self.selection_under_inspector(canvas, &selection);
        self.publish_selection_rect(ctx, canvas, &selection);
        let candidates = self.inspector_candidates(device);

        self.sync_inspector_fields(ctx, device, &info);

        let mut actions = Vec::new();
        let state = &mut self.wb.inspector;
        state.leaving = Some((info.clone(), left));
        let mut shown = std::mem::take(state);
        self.inspector_area(
            ctx,
            canvas,
            left,
            (&info, &candidates),
            &mut shown,
            &mut actions,
        );
        self.wb.inspector = shown;

        self.run_inspector_actions(device, actions);
    }

    /// Nothing is selected: forget the edit state, show the pinned page card, or
    /// slide the panel away with what it last showed.
    fn inspector_without_device(&mut self, ctx: &egui::Context, canvas: egui::Rect, slide: f32) {
        let pinned = self.wb.inspector.pinned;
        let leaving = self.wb.inspector.leaving.take();
        self.wb.inspector = InspectorState {
            pinned,
            just_placed: std::mem::take(&mut self.wb.inspector.just_placed),
            live_switched: self.wb.inspector.live_switched,
            ..InspectorState::default()
        };
        if pinned {
            self.page_inspector(ctx, canvas);
        } else if slide > 0.0
            && let Some((info, left)) = leaving
        {
            // The panel slides away with what it last showed.
            let mut state = InspectorState::default();
            let mut actions = Vec::new();
            self.inspector_area(ctx, canvas, left, (&info, &[]), &mut state, &mut actions);
            self.wb.inspector.leaving = Some((info, left));
        }
    }

    /// Makes sure the symbol art for the preview in the card exists.
    fn preview_art_ready(&mut self) {
        if self.wb.preview_art.is_none()
            && let Some(library) = self.library()
        {
            let art =
                novo_editor::art::LibraryArt::new(library, crate::theme::model_style().symbol);
            self.wb.preview_art = Some(art);
        }
    }

    /// The part rows for the picker, when it is open.
    fn inspector_candidates(&mut self, device: DeviceId) -> Vec<Candidate> {
        if self.wb.inspector.picker.open
            && let Some(problem) = self.wb.parts_ui.catalog.ensure()
        {
            self.refuse(Level::Error, problem);
        }
        match (
            self.wb.parts_ui.catalog.get(),
            self.backend.document(),
            self.wb.inspector.picker.open,
        ) {
            (Some(catalog), Some(doc), true) => {
                // The match reads the circuit (coil voltage), so any edit,
                // undo or redo makes the rows stale.
                let scope = format!(
                    "{device:?}{}/{}/{:?}/{}",
                    doc.project()
                        .device(device)
                        .map_or(String::new(), |d| d.tag.to_string()),
                    doc.undo_depth(),
                    doc.undo_label(),
                    doc.can_redo()
                );
                self.wb.inspector.picker.rows(&scope, |query| {
                    device_candidates(catalog, doc.project(), device, query)
                })
            }
            _ => Vec::new(),
        }
    }

    /// The fields follow the model unless they are being edited.
    fn sync_inspector_fields(&mut self, ctx: &egui::Context, device: DeviceId, info: &DeviceInfo) {
        let tag_id = egui::Id::new("inspector_tag");
        let description_id = egui::Id::new("inspector_description");
        let state = &mut self.wb.inspector;
        // Another device: every box is filled afresh, whatever was in it.
        let fresh = state.device != Some(device);
        if fresh {
            // Clicking a part opens the Inspector in full, even if it was folded to its header.
            super::panel_dock::set_folded(ctx, "inspector", false);
            *state = InspectorState {
                device: Some(device),
                pinned: state.pinned,
                just_placed: std::mem::take(&mut state.just_placed),
                ..InspectorState::default()
            };
        }
        if fresh || !still_typing(ctx, tag_id) {
            state.tag.clone_from(&info.tag);
            state.filled.0.clone_from(&info.tag);
        }
        if fresh || !still_typing(ctx, description_id) {
            state.description.clone_from(&info.description);
            state.filled.1.clone_from(&info.description);
        }
        let soft = info.soft.unwrap_or_default();
        if fresh || !still_typing(ctx, egui::Id::new("inspector_ramp")) {
            state.ramp = soft.0.to_string();
        }
        if fresh || !still_typing(ctx, egui::Id::new("inspector_start")) {
            state.start = soft.1.unwrap_or_default().to_string();
        }
        if fresh || !still_typing(ctx, egui::Id::new("inspector_delay")) {
            state.delay = info.delay.map(|d| d.to_string()).unwrap_or_default();
        }

        if fresh || !still_typing(ctx, egui::Id::new("inspector_mate")) {
            state.mate = info.mate.clone().unwrap_or_default();
        }
    }

    /// Carries out what the card asked for this frame.
    fn run_inspector_actions(&mut self, device: DeviceId, actions: Vec<InspectorAction>) {
        for action in actions {
            match action {
                InspectorAction::Go(place) => self.jump(place, true),
                InspectorAction::Preview(place) => {
                    if let Some(symbol) = place
                        .symbol
                        .filter(|_| Some(place.page) == self.current_page)
                    {
                        self.wb.pointer.hover_preview = vec![AnyId::Symbol(symbol)];
                    }
                }
                InspectorAction::Rename(tag) => {
                    let result = self.with_editor(|editor, doc| editor.rename(doc, device, &tag));
                    // The reason sits under the field: no flag on the drawing.
                    if let Some(Err(reason)) = result {
                        self.log_only(Level::Warning, format!("Could not rename: {reason}"));
                        self.wb.inspector.tag_error = Some(reason);
                    }
                }
                InspectorAction::Describe(text) => self.describe(device, text),
                InspectorAction::SetDelay(seconds) => self.set_delay(device, seconds),
                InspectorAction::SetTimerMode(mode) => self.set_timer_mode(device, mode),
                InspectorAction::SetSoft(key, v) => self.set_soft(device, key, v),
                InspectorAction::SetMate(tag) => self.set_mate(device, &tag),
                InspectorAction::SetSafe(on) => self.set_safety_card(device, on),
                InspectorAction::SetInterlock(on) => self.set_interlock(device, on),
                InspectorAction::ResetProperty(key) => self.reset_property(device, &key),
                InspectorAction::Pin(on) => self.wb.inspector.pinned = on,
                InspectorAction::Close => {
                    self.wb.inspector.pinned = false;
                    if let Some(view) = self.canvas.schematic() {
                        view.select_ids(&[]);
                    }
                }
                InspectorAction::AssignPart(key) => self.assign_device_part(device, &key),
                InspectorAction::ShowPartNumber(on) => self.set_part_numbers(&[device], on),
                InspectorAction::SetInput(key, text) => self.set_device_input(device, key, &text),
                InspectorAction::SetMech(key, text) => self.set_mech_input(device, key, &text),
                InspectorAction::SetOperator(key, text) => {
                    self.set_operator_field(device, key, &text)
                }
                InspectorAction::SetTaps(taps) => self.set_taps(device, &taps),
            }
        }
    }

    /// Draws the inspector panel on the side away from the selection, until
    /// the person drags it somewhere else.
    #[allow(clippy::too_many_arguments)]
    fn inspector_area(
        &self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        left: bool,
        (info, candidates): (&DeviceInfo, &[Candidate]),
        state: &mut InspectorState,
        actions: &mut Vec<InspectorAction>,
    ) {
        let tag_id = egui::Id::new("inspector_tag");
        let description_id = egui::Id::new("inspector_description");
        let side = if left {
            super::panel::Side::Left
        } else {
            super::panel::Side::Right
        };
        super::panel::Panel::new("inspector", "Inspector", canvas, side, INSPECTOR_WIDTH)
            .above_card()
            .dockable()
            .dock_by_default()
            .fixed_open()
            .closable()
            .height(560.0)
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Where the selected device is drawn, its part, and every other property. \
Tag and description are edited in place, each edit one undo step.",
                );
                inspector_body(ui, info, candidates, state, tag_id, description_id, actions);
            });
        if super::panel::take_closed(ctx, "inspector") {
            actions.push(InspectorAction::Close);
        }
    }

    /// The pinned inspector with nothing selected: it shows the page.
    fn page_inspector(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let page = self.current_page().and_then(|id| {
            let project = self.backend.document()?.project();
            let page = project.page(id)?;
            Some((page.name.clone(), page.title.clone()))
        });
        let mut unpin = false;
        super::panel::Panel::new(
            "inspector",
            "Inspector",
            canvas,
            super::panel::Side::Right,
            INSPECTOR_WIDTH,
        )
        .above_card()
        .dockable()
        .dock_by_default()
        .fixed_open()
        .show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "With nothing selected the inspector shows the open page. Select a device \
to see where it is drawn, its part and its properties.",
            );
            ui.horizontal(|ui| {
                let heading = match &page {
                    Some((name, _)) => format!("Page {name}"),
                    None => "No page open".to_owned(),
                };
                ui.add(egui::Label::new(egui::RichText::new(heading).heading()).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::icon_toggle(
                        ui,
                        icons::action::PIN,
                        true,
                        "Unpin: the inspector slides away with the selection",
                    )
                    .clicked()
                    {
                        unpin = true;
                    }
                });
            });
            if let Some((_, title)) = &page
                && !title.is_empty()
            {
                ui.label(title);
            }
            ui.add_space(6.0);
            ui.weak("Nothing selected");
        });
        if unpin {
            self.wb.inspector.pinned = false;
        }
    }

    /// Writes a calculation input on the device: one undo step.
    pub(super) fn set_device_input(&mut self, device: DeviceId, key: &str, text: &str) {
        let value = match parse_device_input(key, text) {
            Ok(v) => v,
            Err(why) => {
                self.refuse(Level::Warning, why);
                return;
            }
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set {key} of {}", old.tag);
        match doc.transact(label, |tx| {
            // A value the user sets (or clears) is no longer the planner's estimate.
            tx.set_property(device, format!("{key}_basis"), None)?;
            tx.set_property(device, key, value)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Saves the taps of a transformer and redraws it: one undo step. The
    /// output nets follow (`sources`).
    pub(super) fn set_taps(&mut self, device: DeviceId, taps: &novo_editor::taps::Taps) {
        let catalog = novo_editor::Catalog::builtin();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Edit taps of {}", old.tag);
        let result = doc.transact(label, |tx| {
            novo_editor::taps::apply(tx, device, taps)?;
            novo_editor::sources::declare_all(tx, &catalog)?;
            novo_editor::sources::refresh(tx, &catalog)?;
            Ok(())
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Warning, format!("Could not change the taps: {e}")),
        }
    }

    /// Writes a mechanical load entry (`mech_*`) on the motor: one undo step. Empty clears it.
    pub(super) fn set_mech_input(&mut self, device: DeviceId, key: &str, text: &str) {
        let text = text.trim();
        let is_text = novo_machine::spec::KEYS
            .iter()
            .chain(novo_machine::travel_spec::KEYS)
            .chain(novo_machine::travel_spec::SLEW_KEYS)
            .chain(novo_machine::drive_hoist_spec::KEYS)
            .chain(novo_machine::cl_winch_spec::KEYS)
            .chain(novo_machine::cl_winch_spec::PAIR_KEYS)
            .any(|k| k.key == key && k.text);
        let value = if text.is_empty() {
            None
        } else if is_text {
            Some(Value::Text(text.to_owned()))
        } else {
            match text.replace(',', ".").parse::<f64>() {
                Ok(v) if v.is_finite() => Some(Value::Float(v)),
                _ => {
                    self.refuse(Level::Warning, format!("\"{text}\" is not a number"));
                    return;
                }
            }
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set {key} of {}", old.tag);
        match doc.transact(label, |tx| {
            // A value the user sets (or clears) is no longer the planner's estimate.
            tx.set_property(device, format!("{key}_basis"), None)?;
            tx.set_property(device, key, value)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Writes `station` or `label_symbol` on an operating device: one undo step. Empty clears it.
    pub(super) fn set_operator_field(&mut self, device: DeviceId, key: &str, text: &str) {
        let text = text.trim();
        let value = (!text.is_empty()).then(|| Value::Text(text.to_owned()));
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set {key} of {}", old.tag);
        match doc.transact(label, |tx| {
            // A value the user sets (or clears) is no longer the planner's estimate.
            tx.set_property(device, format!("{key}_basis"), None)?;
            tx.set_property(device, key, value)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// The reset arrow of an overridden property: the device goes back to
    /// its part's value, as one undo step.
    fn reset_property(&mut self, device: DeviceId, key: &str) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Reset {key} of {}", old.tag);
        match doc.transact(label, |tx| {
            // A value the user sets (or clears) is no longer the planner's estimate.
            tx.set_property(device, format!("{key}_basis"), None)?;
            tx.set_property(device, key, None)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Commits the tag and description typed for `device`, if any. A box that still holds
    /// what it was filled with is not written back: the value may have been changed
    /// elsewhere since, as in Edit > Properties of the selection.
    fn commit_inspector_edit(&mut self, device: DeviceId) {
        let InspectorState {
            tag,
            description,
            filled,
            ..
        } = std::mem::take(&mut self.wb.inspector);
        let Some(old) = self
            .backend
            .document()
            .and_then(|d| d.project().device(device))
            .map(|d| (d.tag.to_string(), d.description.clone()))
        else {
            return;
        };
        if tag != filled.0 && tag != old.0 {
            let result = self.with_editor(|editor, doc| editor.rename(doc, device, &tag));
            if let Some(Err(reason)) = result {
                self.refuse_titled(Level::Warning, "Could not rename", reason);
            }
        }
        if description != filled.1 && description != old.1 {
            self.describe(device, description);
        }
    }

    /// Gives a device the catalog part `key`, as one undo step.
    pub(super) fn assign_device_part(&mut self, device: DeviceId, key: &novo_parts::PartKey) {
        let Some((command, title)) = self.backend.document().and_then(|d| {
            let catalog = self.wb.parts_ui.catalog.get()?;
            let command =
                super::part_picker::assign_device_command(d.project(), catalog, device, key)?;
            let part = catalog.get(key)?;
            Some((
                command,
                format!("{} {}", part.manufacturer, part.order_number),
            ))
        }) else {
            return;
        };
        match self.execute(command) {
            Some(Ok(_)) => {
                self.message(Level::Info, format!("Part set: {title}"));
                self.remember_part(&[device], key);
                self.offer_part_terminals(device);
            }
            Some(Err(e)) => self.refuse(Level::Error, format!("Could not set the part: {e}")),
            None => {}
        }
    }

    /// Sets the time of a coil or timer device, as one undo step.
    pub(super) fn set_delay(&mut self, device: DeviceId, seconds: f64) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set the time of {}", old.tag);
        let value = Value::Text(format!("{seconds} s"));
        match doc.transact(label, |tx| tx.set_property(device, "delay", Some(value))) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Sets what an on-delay timer does with its contacts, as one undo step.
    pub(super) fn set_timer_mode(&mut self, device: DeviceId, mode: novo_sim::TimerMode) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set how {} works", old.tag);
        let value = mode.property().map(|t| Value::Text(t.to_owned()));
        match doc.transact(label, |tx| tx.set_property(device, "timer", value)) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Sets a soft starter's ramp time or start voltage, as one undo step.
    pub(super) fn set_soft(&mut self, device: DeviceId, key: &str, value: f64) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let what = if key == "start_percent" {
            "start voltage"
        } else {
            "ramp time"
        };
        let label = format!("Set the {what} of {}", old.tag);
        match doc.transact(label, |tx| {
            tx.set_property(device, key, Some(Value::Float(value)))
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Names the other half of a plug or socket (`plug.mate`), as one undo
    /// step; empty clears it. Design checks compare the wiring of the two
    /// halves.
    pub(super) fn set_mate(&mut self, device: DeviceId, tag: &str) {
        let tag = tag.trim();
        let value = if tag.is_empty() {
            None
        } else if DeviceTag::parse(tag).is_ok() {
            Some(Value::Text(tag.to_owned()))
        } else {
            self.refuse(Level::Warning, format!("\"{tag}\" is not a device tag"));
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set the other half of {}", old.tag);
        match doc.transact(label, |tx| tx.set_property(device, "plug.mate", value)) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Marks a PLC card as a safety card, or takes the mark off, as one undo step.
    pub(super) fn set_safety_card(&mut self, device: DeviceId, on: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Mark {} as a safety card", old.tag);
        // Stored either way, so a card whose part is a safety module can be unmarked.
        let value = Some(Value::Bool(on));
        match doc.transact(label, |tx| {
            tx.set_property(device, novo_plc::card::SAFE, value)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// States a mechanical interlock on a contactor, or takes the statement away, as one undo
    /// step.
    pub(super) fn set_interlock(&mut self, device: DeviceId, on: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        let label = format!("Set the mechanical interlock of {}", old.tag);
        let value = on.then_some(Value::Bool(true));
        match doc.transact(label, |tx| tx.set_property(device, INTERLOCK_KEY, value)) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Sets a device's description, as one undo step.
    pub(super) fn describe(&mut self, device: DeviceId, text: String) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(old) = doc.project().device(device) else {
            return;
        };
        if old.description == text {
            return;
        }
        let label = format!("Describe {}", old.tag);
        match doc.transact(label, |tx| {
            tx.update::<novo_core::Device>(device, |d| d.description = text)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Could not change it: {e}")),
        }
    }

    /// Whether the selection sits where the inspector would open on the
    /// right, so it opens on the left instead.
    /// Tells the window framework where the selected symbols are on screen, so a
    /// floating panel keeps clear of them.
    fn publish_selection_rect(&self, ctx: &egui::Context, canvas: egui::Rect, selection: &[AnyId]) {
        super::window2::selection::clear(ctx);
        let (Some(view), Some(doc)) = (self.canvas.schematic_ref(), self.backend.document()) else {
            return;
        };
        let viewport = &view.canvas.viewport;
        let mut bounds: Option<egui::Rect> = None;
        for id in selection {
            let AnyId::Symbol(s) = id else { continue };
            let Some(s) = doc.project().symbol(*s) else {
                continue;
            };
            let o = s.placement.origin;
            let p = viewport.world_to_screen(novo_canvas::Vec2::new(o.x as f32, o.y as f32));
            let at = canvas.min + egui::vec2(p.x, p.y);
            let r = egui::Rect::from_center_size(at, egui::vec2(40.0, 40.0));
            bounds = Some(bounds.map_or(r, |b| b.union(r)));
        }
        if let Some(b) = bounds {
            super::window2::selection::set(ctx, b);
        }
    }

    fn selection_under_inspector(&self, canvas: egui::Rect, selection: &[AnyId]) -> bool {
        let (Some(view), Some(doc)) = (self.canvas.schematic_ref(), self.backend.document()) else {
            return false;
        };
        let right = egui::Rect::from_min_max(
            egui::pos2(
                canvas.right() - INSPECTOR_WIDTH - 2.0 * MARGIN,
                canvas.top(),
            ),
            canvas.right_bottom(),
        );
        let viewport = &view.canvas.viewport;
        selection.iter().any(|id| {
            let AnyId::Symbol(s) = id else {
                return false;
            };
            doc.project().symbol(*s).is_some_and(|s| {
                let o = s.placement.origin;
                let p = viewport.world_to_screen(novo_canvas::Vec2::new(o.x as f32, o.y as f32));
                right.contains(canvas.min + egui::vec2(p.x, p.y))
            })
        })
    }
}

fn inspector_body(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    candidates: &[Candidate],
    state: &mut InspectorState,
    tag_id: egui::Id,
    description_id: egui::Id,
    actions: &mut Vec<InspectorAction>,
) {
    inspector_header(ui, info, state, tag_id, description_id, actions);
    // Behaviour fields that only some devices have come first: they are what
    // the person usually came to change.
    behaviour_fields(ui, info, state, actions);
    // Part: one line, name left, the action right.
    part_row(ui, info, candidates, state, actions);
    relations_section(ui, info, actions);
    floor_plan_section(ui, info, actions);
    operator_section(ui, info, actions);
    taps_section(ui, info, actions);
    calc_inputs_section(ui, info, actions);
    mech_load_section(ui, info, actions);
    travel_drive_section(ui, info, actions);
    slew_section(ui, info, actions);
    drive_hoist_section(ui, info, actions);
    closed_winch_section(ui, info, actions);
    closed_pair_section(ui, info, actions);
    // The rest of the device's properties are the advanced part: closed
    // until opened, and absent when there are none.
    properties_section(ui, info, state, actions);
}

/// The tag as the title with the pin at its right, the reason a rename was
/// refused and the description.
fn inspector_header(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    state: &mut InspectorState,
    tag_id: egui::Id,
    description_id: egui::Id,
    actions: &mut Vec<InspectorAction>,
) {
    // Header: the tag is the title, the pin an icon at the right.
    let tag_height = 24.0;
    // `Sides` gives the pin what it needs and the tag the rest, so the row is
    // never wider than the panel.
    let mut rename = None;
    let mut pin = None;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            let tag = ui.add_sized(
                [ui.available_width(), tag_height],
                egui::TextEdit::singleline(&mut state.tag)
                    .id(tag_id)
                    .font(egui::TextStyle::Heading),
            );
            select_all_if_asked(ui, &tag, &state.tag);
            if tag.changed() {
                state.tag_error = None;
            }
            if committed(ui, &tag) && state.tag.trim() != info.tag {
                rename = Some(state.tag.trim().to_owned());
            }
        },
        |ui| {
            let tip = if state.pinned {
                "Unpin: the inspector slides away with the selection"
            } else {
                "Pin: keep the inspector open, showing the page when nothing is selected"
            };
            if widgets::icon_toggle(ui, icons::action::PIN, state.pinned, tip).clicked() {
                pin = Some(!state.pinned);
            }
        },
    );
    actions.extend(rename.map(InspectorAction::Rename));
    actions.extend(pin.map(InspectorAction::Pin));
    if let Some(reason) = &state.tag_error {
        ui.colored_label(ui.visuals().warn_fg_color, reason);
    }
    let description = ui.add(
        egui::TextEdit::singleline(&mut state.description)
            .id(description_id)
            .hint_text("Description")
            .desired_width(f32::INFINITY),
    );
    super::field_anchors::note(ui.ctx(), "inspector.description", description.rect);
    if committed(ui, &description) && state.description != info.description {
        actions.push(InspectorAction::Describe(state.description.clone()));
    }
}

fn timer_mode_words(mode: novo_sim::TimerMode) -> &'static str {
    match mode {
        novo_sim::TimerMode::Delay => "On-delay",
        novo_sim::TimerMode::Interval => "Interval: on at once, then off",
        novo_sim::TimerMode::Flasher => "Flasher: off and on in turn",
    }
}

/// Behaviour fields that only some devices have: the time and the other half.
fn behaviour_fields(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    state: &mut InspectorState,
    actions: &mut Vec<InspectorAction>,
) {
    if info.delay.is_some() {
        ui.add_space(6.0);
        let delay = labelled_edit(ui, "Time", "s", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.delay)
                    .id(egui::Id::new("inspector_delay"))
                    .hint_text("Seconds")
                    .desired_width(f32::INFINITY),
            )
        });
        select_whole_value(ui, &delay, &state.delay);
        if committed(ui, &delay)
            && let Ok(seconds) = state.delay.trim().parse::<f64>()
            && seconds >= 0.0
            && Some(seconds) != info.delay
        {
            actions.push(InspectorAction::SetDelay(seconds));
        }
    }
    if let Some(mode) = info.timer_mode {
        ui.add_space(6.0);
        let mut chosen = mode;
        labelled_edit(ui, "Works as", "", |ui| {
            egui::ComboBox::from_id_salt("inspector_timer_mode")
                .selected_text(timer_mode_words(mode))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for m in novo_sim::TimerMode::ALL {
                        ui.selectable_value(&mut chosen, m, timer_mode_words(m));
                    }
                })
                .response
        });
        if chosen != mode {
            actions.push(InspectorAction::SetTimerMode(chosen));
        }
    }
    if let Some((ramp, start)) = info.soft {
        ui.add_space(6.0);
        let mut fields = vec![("Ramp time", "s", "ramp_s", "inspector_ramp", ramp)];
        if let Some(start) = start {
            fields.push((
                "Start voltage",
                "%",
                "start_percent",
                "inspector_start",
                start,
            ));
        }
        for (label, unit, key, id, now) in fields {
            let text = if key == "ramp_s" {
                &mut state.ramp
            } else {
                &mut state.start
            };
            let edit = labelled_edit(ui, label, unit, |ui| {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(egui::Id::new(id))
                        .desired_width(f32::INFINITY),
                )
            });
            if committed(ui, &edit)
                && let Ok(v) = text.trim().replace(',', ".").parse::<f64>()
                && v.is_finite()
                && v >= 0.0
                && (key != "start_percent" || v <= 100.0)
                && v != now
            {
                actions.push(InspectorAction::SetSoft(key, v));
            }
        }
    }
    if info.mate.is_some() {
        ui.add_space(6.0);
        let mate = labelled_edit(ui, "Other half", "", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.mate)
                    .id(egui::Id::new("inspector_mate"))
                    .hint_text("Tag of the plug or socket")
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("Design checks report a pin wired on one half and not the other.")
        });
        if committed(ui, &mate) && Some(state.mate.trim()) != info.mate.as_deref() {
            actions.push(InspectorAction::SetMate(state.mate.clone()));
        }
    }
    if let Some(mut safe) = info.safe {
        ui.add_space(6.0);
        if ui
            .checkbox(&mut safe, "Safety card")
            .on_hover_text("Its channels are marked as safety channels in the I/O list.")
            .changed()
        {
            actions.push(InspectorAction::SetSafe(safe));
        }
    }
    if let Some(mut stated) = info.interlock {
        ui.add_space(6.0);
        if ui
            .checkbox(&mut stated, "Mechanical interlock")
            .on_hover_text(
                "States an interlock the drawing cannot show. The design check then takes your word \
for it; test the real one on the machine.",
            )
            .changed()
        {
            actions.push(InspectorAction::SetInterlock(stated));
        }
    }
}

/// The part: one line, name left, the action right, and the picker under it.
fn part_row(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    candidates: &[Candidate],
    state: &mut InspectorState,
    actions: &mut Vec<InspectorAction>,
) {
    ui.add_space(6.0);
    widgets::section_label(ui, "Part");
    ui.horizontal(|ui| {
        let label = match (state.picker.open, info.part.is_empty()) {
            (true, _) => "Close",
            (false, true) => "Choose...",
            (false, false) => "Change...",
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = widgets::ghost_button(ui, label).on_hover_text(format!(
                "Pick this device's part from the catalog (Parts window: {}, Parts)",
                super::tips::key_or(ui.ctx(), "view.command_palette", "search")
            ));
            super::field_anchors::note(ui.ctx(), "inspector.part", button.rect);
            if label == "Change..." {
                super::field_anchors::note(ui.ctx(), "inspector.part_change", button.rect);
            }
            if button.clicked() {
                state.picker.toggle();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if info.part.is_empty() {
                    ui.weak("No part assigned");
                } else {
                    ui.add(egui::Label::new(&info.part).truncate())
                        .on_hover_text(&info.part);
                }
            });
        });
    });
    if let Some(mut on) = info.part_on_drawing
        && ui
            .checkbox(&mut on, "Write on the drawing")
            .on_hover_text(
                "Writes the maker and type next to the tag, so the panel builder sees the part on the schematic and in the PDF. Select the text and press Delete to remove it, or switch it back on here.",
            )
            .changed()
    {
        actions.push(InspectorAction::ShowPartNumber(on));
    }
    if state.picker.open
        && let Some(key) = picker_ui(
            ui,
            &mut state.picker,
            candidates,
            "No part in the catalog matches. Open the Parts window to import one.",
        )
    {
        actions.push(InspectorAction::AssignPart(key));
        state.picker.close();
    }
}

/// The cards of the other places this device is drawn.
fn relations_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    widgets::collapsing_section(
        ui,
        "inspector_relations",
        "Relations",
        &info.relations.len().to_string(),
        true,
        |ui| {
            if info.relations.is_empty() {
                ui.weak("Not drawn yet");
            }
            for relation in &info.relations {
                let card = relation_card(ui, relation);
                if card.hovered() {
                    actions.push(InspectorAction::Preview(relation.place));
                }
                if card.clicked() {
                    actions.push(InspectorAction::Go(relation.place));
                }
            }
        },
    );
}

/// Where the device meets the floor plan: the breaker that feeds a point, or
/// the points and cable of a breaker. Absent for everything else.
fn floor_plan_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    if info.plan.is_empty() {
        return;
    }
    widgets::collapsing_section(
        ui,
        "inspector_floor_plan",
        "Floor plan",
        &info
            .plan
            .feeds
            .len()
            .max(info.plan.fed_by.len())
            .to_string(),
        true,
        |ui| {
            for link in &info.plan.fed_by {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fed by");
                    if ui.link(&link.text).clicked() {
                        actions.push(InspectorAction::Go(link.place));
                    }
                });
            }
            if let Some(cable) = &info.plan.cable {
                ui.label(cable);
            }
            for link in &info.plan.feeds {
                let row = ui.link(&link.text);
                if row.hovered() {
                    actions.push(InspectorAction::Preview(link.place));
                }
                if row.clicked() {
                    actions.push(InspectorAction::Go(link.place));
                }
            }
        },
    );
}

/// The rest of the device's properties are the advanced part: closed until
/// opened, and absent when there are none.
fn properties_section(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    state: &mut InspectorState,
    actions: &mut Vec<InspectorAction>,
) {
    if info.properties.is_empty() {
        return;
    }
    let many = info.properties.len() > 6;
    widgets::collapsing_section(
        ui,
        "inspector_properties",
        "All properties",
        &info.properties.len().to_string(),
        true,
        |ui| {
            if many {
                ui.add(
                    egui::TextEdit::singleline(&mut state.filter)
                        .hint_text("Search properties")
                        .desired_width(f32::INFINITY),
                );
            }
            let filter = state.filter.to_lowercase();
            for (key, value) in &info.properties {
                if filter.is_empty()
                    || key.to_lowercase().contains(&filter)
                    || value.to_lowercase().contains(&filter)
                {
                    let part_value = info
                        .part_values
                        .iter()
                        .find(|(k, _)| k == key)
                        .map(|(_, v)| v);
                    ui.horizontal(|ui| {
                        widgets::field(ui, property_name(key), value);
                        if let Some(part_value) = part_value
                            && widgets::icon_button(
                                ui,
                                icons::action::RESET,
                                &format!("Back to the part's value: {part_value}"),
                            )
                            .clicked()
                        {
                            actions.push(InspectorAction::ResetProperty(key.clone()));
                        }
                    });
                }
            }
        },
    );
}

/// The name a property is listed under. Internal keys the program writes itself read in words.
fn property_name(key: &str) -> &str {
    match key {
        k if k == novo_workflow::options::CONDITION_KEY => "Only present when",
        _ => key,
    }
}

/// A label in a fixed column, the field filling the rest of the row and an
/// optional unit after it; returns the field's response.
fn labelled_edit(
    ui: &mut egui::Ui,
    label: &str,
    unit: &str,
    field: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.add_sized(
            [LABEL_WIDTH, 22.0],
            egui::Label::new(egui::RichText::new(label).color(ui.visuals().weak_text_color())),
        );
        if !unit.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(unit);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), field)
                    .inner
            })
            .inner
        } else {
            field(ui)
        }
    })
    .inner
}

/// Width of the label column of the inspector's rows.
const LABEL_WIDTH: f32 = 104.0;

/// Where a symbol is drawn, for a relation card: `Page 3 · Control circuit
/// · column 4`, with the page structure in front when it has one.
fn page_line(location: &novo_core::Location, title: &str) -> String {
    let mut parts = vec![format!(
        "Page {}{}",
        structure_prefix(location),
        location.page_name
    )];
    if !title.trim().is_empty() {
        parts.push(title.trim().to_owned());
    }
    parts.push(format!("column {}", location.column));
    parts.join(" · ")
}

fn structure_prefix(location: &novo_core::Location) -> String {
    let s = location.structure.to_string();
    if s.is_empty() { s } else { format!("{s}/") }
}

/// Height of a relation's picture and of its card.
const CARD_HEIGHT: f32 = 56.0;

/// One place the device is drawn: a picture of the symbol as drawn there,
/// what it is with its tag and pins, and the page. The whole card is the
/// click target that jumps there.
fn relation_card(ui: &mut egui::Ui, relation: &Relation) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, CARD_HEIGHT), egui::Sense::click());
    // The card cuts long lines short; the tooltip has them whole (FW-61).
    let hint = if relation.main {
        "Main function · show on the drawing"
    } else {
        "Show on the drawing"
    };
    let full = [&relation.what, &relation.pins, &relation.page]
        .into_iter()
        .filter(|line| !line.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let response = response.on_hover_text(format!("{full}\n{hint}"));
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let picture = egui::Rect::from_min_size(rect.min, egui::vec2(CARD_HEIGHT, CARD_HEIGHT));
    match &relation.preview {
        Some(preview) => symbol_preview::paint(ui, picture, preview, relation.main),
        None => {
            ui.painter().rect_stroke(
                picture,
                4.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
    let x = picture.right() + 8.0;
    let room = rect.right() - x;
    let visuals = ui.visuals();
    let painter = ui.painter_at(rect);
    let ellipsis = widgets::paint_text_ellipsis;
    let mut y = rect.top() + 6.0;
    let title = ellipsis(
        &painter,
        egui::pos2(x, y + 7.0),
        &relation.what,
        egui::FontId::proportional(13.0),
        visuals.strong_text_color(),
        room,
    );
    y = title.bottom() + 2.0;
    if !relation.pins.is_empty() {
        let pins = ellipsis(
            &painter,
            egui::pos2(x, y + 7.0),
            &relation.pins,
            egui::FontId::monospace(12.0),
            visuals.text_color(),
            room,
        );
        y = pins.bottom() + 2.0;
    }
    ellipsis(
        &painter,
        egui::pos2(x, y + 6.0),
        &relation.page,
        egui::FontId::proportional(11.0),
        visuals.weak_text_color(),
        room,
    );
    response
}

/// Puts the cursor range over the whole of `text` in the edit `id`, so typing
/// replaces it (a field that opens focused with a name in it: rename, new
/// cabinet). Call after the edit was added this frame.
pub(super) fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(text.chars().count()),
        );
        state.cursor.set_char_range(Some(all));
        state.store(ctx, id);
    }
}

/// A double or triple click in a number field takes the whole value, so that typing replaces it.
/// egui takes only the digits up to the decimal point on a double click, and a slow third click
/// counts as a double one: typing 4 over 2.5 then gave 2.4 (walk build 8).
pub(super) fn select_whole_value(ui: &egui::Ui, response: &egui::Response, text: &str) {
    if response.double_clicked() || response.triple_clicked() {
        select_all(ui.ctx(), response.id, text);
    }
}

/// Asks the edit `id` to select all of its text when it next has focus
/// (focus requested from outside, as F2 does for the inspector's tag).
pub(super) fn select_all_when_focused(ctx: &egui::Context, id: egui::Id) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("select_all_when_focused", id)), frame));
}

/// Completes [`select_all_when_focused`] once the edit has the focus.
pub(super) fn select_all_if_asked(ui: &egui::Ui, response: &egui::Response, text: &str) {
    let flag = egui::Id::new(("select_all_when_focused", response.id));
    let Some(asked) = ui.data_mut(|d| d.get_temp::<u64>(flag)) else {
        return;
    };
    // The focus arrives within a frame or two; a request the field never
    // answered (the inspector is hidden) must not select on a later click.
    let now = ui.ctx().cumulative_frame_nr();
    if response.has_focus() {
        ui.data_mut(|d| d.remove_temp::<u64>(flag));
        if now.saturating_sub(asked) <= 3 {
            select_all(ui.ctx(), response.id, text);
        }
    } else if now.saturating_sub(asked) > 3 {
        ui.data_mut(|d| d.remove_temp::<u64>(flag));
    }
}

/// egui reports a field's lost focus on two passes in a row after Enter.
/// True when `last` (the pass the loss was last reported on) is the pass
/// right before `now`: that report repeats the one already handled.
fn repeats_last_loss(last: Option<u64>, now: u64) -> bool {
    last.is_some_and(|l| l.saturating_add(1) == now)
}

/// Whether this field's lost focus is new, not the repeat of the pass before.
/// A refused edit would otherwise be sent, and refused, twice.
pub(super) fn lost_focus_once(ui: &egui::Ui, response: &egui::Response) -> bool {
    if !response.lost_focus() {
        return false;
    }
    let key = response.id.with("lost_focus_pass");
    let now = ui.ctx().cumulative_pass_nr();
    let last = ui.data(|d| d.get_temp::<u64>(key));
    ui.data_mut(|d| d.insert_temp(key, now));
    !repeats_last_loss(last, now)
}

/// Whether the box `id` still holds what was typed in it: it has the focus, or has only just lost
/// it. A click in another box moves the focus before this one has handed its text over, so a box
/// that refills itself from the saved value whenever it is not focused throws the entry away
/// (CHW-89). Ask this before refilling.
pub(super) fn still_typing(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.memory(|m| m.has_focus(id)) || ctx.read_response(id).is_some_and(|r| r.lost_focus())
}

/// Enter, or leaving the field after a change, commits it.
pub(super) fn committed(ui: &egui::Ui, response: &egui::Response) -> bool {
    lost_focus_once(ui, response) && !ui.input(|i| i.key_pressed(egui::Key::Escape))
}

/// The "Calculation inputs" rows: the numbers the cable, short-circuit and
/// starter calculations read from the device. A value the part supplies is
/// shown dimmed with a hint; typing overrides it on this device only.
/// The "Mechanical load" section of a motor: the numbers of a hoist (hook load, gearbox,
/// two-speed winding, brake, limit switches) for the Simulate > Hoist run. Setting the hook load
/// makes the motor a hoist; blank rows use the generic values shown as hints.
fn mech_load_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_mech_load",
            title: "Mechanical load",
            keys: novo_machine::spec::KEYS,
            marker: novo_machine::spec::HOIST_KEY,
            summary: "hoist",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Hook load turns the motor into a hoist. Blank rows use generic values, \
                   not a manufacturer's data. Run it: Simulate > Hoist run.",
        },
    );
}

/// The "Travel drive" section of a motor: the numbers of a trolley or bridge axis (moving mass,
/// wheel and gearbox, motor plate, drive steps, input devices, end limits) for Simulate > Drive
/// run.
fn travel_drive_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_travel_drive",
            title: "Travel drive",
            keys: novo_machine::travel_spec::KEYS,
            marker: novo_machine::travel_spec::TRAVEL_KEY,
            summary: "travel",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Moving mass turns the motor into a travel axis behind a frequency drive. \
                   Blank rows use generic values, not a manufacturer's data. Run it: \
                   Simulate > Drive run.",
        },
    );
}

/// The "Slew drive" section of a motor: the rotational numbers of a jib or column crane (inertia
/// about the slew axis, ring radius, bearing friction, wind torque, end limits as angles). The
/// drive, motor, brake and input rows are the Travel drive rows above; they turn the load into the
/// equivalent travel axis at the slew ring, see `novo_machine::travel_spec::slew_overlay`.
fn slew_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_slew_drive",
            title: "Slew drive",
            keys: novo_machine::travel_spec::SLEW_KEYS,
            marker: novo_machine::travel_spec::SLEW_KEY,
            summary: "slew",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Slewing inertia turns the motor into a slewing axis: the Travel drive rows give \
                   the drive, motor and brake (gearbox ratio motor to pinion, wheel radius is the \
                   pinion pitch radius). Run it: Simulate > Drive run.",
        },
    );
}

/// The "Drive hoist" section of a motor: an open-loop hoist behind a frequency drive with brake
/// logic (hook load, motor plate, speed steps, brake sequence and brake, load sensing, the drawing
/// devices it is wired to) for Simulate > Drive run.
fn drive_hoist_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_drive_hoist",
            title: "Drive hoist",
            keys: novo_machine::drive_hoist_spec::KEYS,
            marker: novo_machine::drive_hoist_spec::DRIVE_HOIST_KEY,
            summary: "drive hoist",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Hook load turns the motor into an open-loop hoist behind a frequency drive \
                   whose brake relay is a contact in the drawing. Blank rows use generic \
                   values, not a manufacturer's data. Run it: Simulate > Drive run.",
        },
    );
}

/// The "Closed-loop winch" section of a motor: a hoist behind an encoder drive that holds torque
/// at zero speed and opens the brake only after proving it (hook load, motor plate, encoder, brake,
/// the drawing devices for the commands, the two STO channels and the encoder signal) for
/// Simulate > Drive run.
fn closed_winch_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_closed_winch",
            title: "Closed-loop winch",
            keys: novo_machine::cl_winch_spec::KEYS,
            marker: novo_machine::cl_winch_spec::CLOSED_WINCH_KEY,
            summary: "closed-loop winch",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Hook load turns the motor into a winch behind an encoder drive. The STO \
                   channels and the encoder signal are devices of the drawing, so a defect \
                   injected on them (Simulate > Defects and walk-throughs) reaches the drive. \
                   Blank rows use generic values, not a manufacturer's data. The rated load \
                   and overload rows are a simulation of the behaviour, not a validated \
                   overload protection and no substitute for a rated capacity limiter to the \
                   applicable standard. Run it: Simulate > Drive run.",
        },
    );
}

/// The "Two winches on one beam" section of a motor: the second winch, the beam, the ropes and
/// the synchronisation of a pair of closed-loop winches, for Simulate > Drive run.
fn closed_pair_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    spec_section(
        ui,
        info,
        actions,
        SpecSection {
            id: "inspector_closed_pair",
            title: "Two winches on one beam",
            keys: novo_machine::cl_winch_spec::PAIR_KEYS,
            marker: novo_machine::cl_winch_spec::PAIR_PARTNER_KEY,
            summary: "pair",
            comma_note: "A comma is a decimal comma: 1,5 means 1.5. A comma before three digits (5,000) is refused: type 5000.",
            help: "Enter the second winch's motor tag here, on the first winch. Both motors need \
                   their Closed-loop winch rows (the second one's command devices are not used: \
                   the first winch commands the pair). STO, encoder and brake devices are read \
                   per winch, so a defect on one reaches only that winch. Run it: Simulate > \
                   Drive run.",
        },
    );
}

struct SpecSection {
    id: &'static str,
    title: &'static str,
    keys: &'static [novo_machine::spec::SpecKey],
    marker: &'static str,
    summary: &'static str,
    help: &'static str,
    comma_note: &'static str,
}

fn spec_section(
    ui: &mut egui::Ui,
    info: &DeviceInfo,
    actions: &mut Vec<InspectorAction>,
    section: SpecSection,
) {
    let motor = DeviceTag::parse(&info.tag).is_ok_and(|t| t.letter_code() == "M");
    if !motor {
        return;
    }
    let value_of = |key: &str| {
        info.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let set = section
        .keys
        .iter()
        .filter(|k| !value_of(k.key).is_empty())
        .count();
    let summary = if value_of(section.marker).is_empty() {
        String::new()
    } else {
        section.summary.to_owned()
    };
    widgets::collapsing_section(ui, section.id, section.title, &summary, set > 0, |ui| {
        for k in section.keys {
            let shown = value_of(k.key);
            let id = egui::Id::new(("inspector_mech", k.key));
            // Kept per device: what was typed for one is never written to another.
            let typed = id.with(info.device);
            let mut text = if still_typing(ui.ctx(), id) {
                ui.data(|d| d.get_temp::<String>(typed))
                    .unwrap_or_else(|| shown.clone())
            } else {
                shown.clone()
            };
            let hint = if k.default.is_empty() {
                String::new()
            } else {
                format!("generic {}", k.default)
            };
            let (short, aside) = split_aside(k.label);
            let r = labelled_edit(ui, short, k.unit, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .id(id)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                )
                .on_hover_text(if aside.is_empty() {
                    k.key.to_owned()
                } else {
                    format!("{aside}\n{}", k.key)
                })
            });
            select_whole_value(ui, &r, &text);
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(typed, text.clone()));
            }
            if lost_focus_once(ui, &r) {
                ui.data_mut(|d| d.remove::<String>(typed));
                if text.trim() != shown.trim() {
                    actions.push(InspectorAction::SetMech(k.key, text.clone()));
                }
            }
        }
        novo_theme::widgets::help_mark(ui, &format!("{}\n\n{}", section.comma_note, section.help));
    });
}

/// "Ground level (m above the hook start)" -> ("Ground level", "m above the hook start"):
/// a label stays a name, its explanation moves to the hover text.
fn split_aside(label: &str) -> (&str, &str) {
    match label.split_once(" (") {
        Some((short, rest)) => (short, rest.trim_end_matches(')')),
        None => (label, ""),
    }
}

/// Operating devices: the operator position they sit at and, for an
/// emergency stop, its label symbol. The standards check reads both.
fn operator_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    let Some(operator) = &info.operator else {
        return;
    };
    let mut rows: Vec<(&'static str, &str, &str, &str)> = vec![(
        novo_parts::STATION_KEY,
        "Station",
        &operator.station,
        "Panel, pendant, desk",
    )];
    if let Some(label) = &operator.label_symbol {
        rows.push((
            novo_parts::LABEL_SYMBOL_KEY,
            "Label symbol",
            label,
            "IEC 60417-5638",
        ));
    }
    let set = rows.iter().filter(|r| !r.2.is_empty()).count();
    widgets::collapsing_section(
        ui,
        "inspector_operator",
        "Operator",
        &if set == 0 {
            String::new()
        } else {
            format!("{set} set")
        },
        true,
        |ui| {
            for (key, label, shown, hint) in rows {
                let id = egui::Id::new(("inspector_operator", key));
                let typed = id.with(info.device);
                let mut text = if still_typing(ui.ctx(), id) {
                    ui.data(|d| d.get_temp::<String>(typed))
                        .unwrap_or_else(|| shown.to_owned())
                } else {
                    shown.to_owned()
                };
                let r = labelled_edit(ui, label, "", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .id(id)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    )
                    // Words, never the property's internal name (R2B52-1).
                    .on_hover_text(if hint.is_empty() {
                        label.to_owned()
                    } else {
                        format!("{label}, for example {hint}")
                    })
                });
                if r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(typed, text.clone()));
                }
                if lost_focus_once(ui, &r) {
                    ui.data_mut(|d| d.remove::<String>(typed));
                    if text.trim() != shown.trim() {
                        actions.push(InspectorAction::SetOperator(key, text.clone()));
                    }
                }
            }
        },
    );
}

fn taps_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    if let Some(taps) = &info.taps
        && let Some(new) = super::inspector_taps::section(ui, info.device, taps)
    {
        actions.push(InspectorAction::SetTaps(new));
    }
}

/// The line under Rated current when the value cannot be set on the part.
fn outside_range(rated: &str, min: Option<&str>, max: Option<&str>) -> Option<String> {
    let number = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
    let (value, low, high) = (number(rated)?, number(min?)?, number(max?)?);
    (low <= high && (value < low - 1e-9 || value > high + 1e-9))
        .then(|| format!("Outside the setting range of {low} to {high} A"))
}

fn calc_inputs_section(ui: &mut egui::Ui, info: &DeviceInfo, actions: &mut Vec<InspectorAction>) {
    let letter = DeviceTag::parse(&info.tag)
        .map(|t| t.letter_code().to_owned())
        .unwrap_or_default();
    let rows = visible_inputs(info, &letter);
    let set = rows.iter().filter(|(_, (v, _))| !v.is_empty()).count();
    let summary = if set == 0 {
        String::new()
    } else {
        format!("{set} set")
    };
    // A lesson step that points at one of these rows opens the section and brings the row into
    // view, once per step and device: the section may have been left folded by an earlier step.
    let target: Option<(String, String)> = ui
        .ctx()
        .data(|d| d.get_temp(egui::Id::new("learn_inputs_target")))
        .flatten();
    let reveal = target.and_then(|(step, row)| {
        let row = match row.as_str() {
            "rated_current" => "rated_current_a".to_owned(),
            _ => row,
        };
        let done = egui::Id::new(("learn_inputs_revealed", step, info.device));
        let frames = ui.data(|d| d.get_temp::<u8>(done)).unwrap_or(0);
        if frames == 0 && rows.iter().any(|((key, ..), _)| *key == row) {
            let id = ui.make_persistent_id("inspector_calc_inputs");
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                true,
            );
            state.set_open(true);
            state.store(ui.ctx());
        }
        // The section opens over a few frames, so keep scrolling until it has settled.
        (frames < 30).then(|| {
            ui.data_mut(|d| d.insert_temp(done, frames + 1));
            ui.ctx().request_repaint();
            row
        })
    });
    widgets::collapsing_section(
        ui,
        "inspector_calc_inputs",
        "Calculation inputs",
        &summary,
        // Folded while a lesson card is open and its step does not point here (RW-57).
        !ui.ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new("learn_folds_calc_inputs")))
            .unwrap_or(false),
        |ui| {
            for ((key, label, unit, hint), (shown, from_part)) in rows.iter().copied() {
                let id = egui::Id::new(("inspector_input", *key));
                let typed = id.with(info.device);
                // A refused entry stays in the box to be corrected, not wiped (PC2-297), until
                // the value behind it changes.
                let refused_id = egui::Id::new(("inspector_refused", info.device, *key));
                let mut text = if still_typing(ui.ctx(), id) {
                    ui.data(|d| d.get_temp::<String>(typed))
                } else {
                    None
                }
                .or_else(|| {
                    ui.data(|d| d.get_temp::<(String, String)>(refused_id))
                        .filter(|(model, _)| model == shown)
                        .map(|(_, typed)| typed)
                })
                .unwrap_or_else(|| shown.clone());
                let r = labelled_edit(ui, label, unit, |ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .id(id)
                            .hint_text(input_hint(hint))
                            .desired_width(f32::INFINITY),
                    );
                    // Named so that a walk finds the row wherever the pane has scrolled it.
                    let anchor = match *key {
                        "rated_current_a" => Some("inspector.rated_current"),
                        "zone" => Some("inspector.zone"),
                        "ex_marking" => Some("inspector.ex_marking"),
                        "efficiency_pct" => Some("inspector.efficiency_pct"),
                        "power_factor" => Some("inspector.power_factor"),
                        "load_profile" => Some("inspector.load_profile"),
                        "standby_w" => Some("inspector.standby_w"),
                        "start_method" => Some("inspector.start_method"),
                        _ => None,
                    };
                    if let Some(anchor) = anchor {
                        super::field_anchors::note(ui.ctx(), anchor, field.rect);
                    }
                    if reveal.as_deref() == Some(*key) {
                        field.scroll_to_me(Some(egui::Align::Center));
                    }
                    select_whole_value(ui, &field, &text);
                    field.on_hover_text(if *from_part {
                        format!("{label}: from the part. Type to override on this device.")
                    } else {
                        (*label).to_owned()
                    })
                });
                if r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(typed, text.clone()));
                }
                if lost_focus_once(ui, &r) {
                    ui.data_mut(|d| d.remove::<String>(typed));
                    let changed = text.trim() != shown.trim();
                    if changed {
                        actions.push(InspectorAction::SetInput(key, text.clone()));
                    }
                    if changed && parse_device_input(key, &text).is_err() {
                        ui.data_mut(|d| d.insert_temp(refused_id, (shown.clone(), text.clone())));
                    } else {
                        ui.data_mut(|d| d.remove::<(String, String)>(refused_id));
                    }
                }
                if *key == "rated_current_a" {
                    let shown_of = |wanted: &str| {
                        rows.iter()
                            .find(|((k, ..), _)| *k == wanted)
                            .map(|(_, (v, _))| v.as_str())
                    };
                    if let Some(warning) =
                        outside_range(shown, shown_of("setting_min_a"), shown_of("setting_max_a"))
                    {
                        ui.colored_label(ui.visuals().error_fg_color, warning);
                    }
                }
            }
            super::window_help::note(
                ui,
                "Blank is unknown: the checks stay silent, nothing is guessed. Results: Check > Calculations.",
            );
        },
    );
}

#[cfg(test)]
mod lost_focus_tests {
    use super::{committed, repeats_last_loss};
    use eframe::egui;

    /// Runs one pass of a single text field and says whether it committed.
    fn pass(ctx: &egui::Context, text: &mut String, events: Vec<egui::Event>) -> bool {
        let mut done = false;
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let id = egui::Id::new("field");
            let r = ui.add(egui::TextEdit::singleline(text).id(id));
            done = committed(ui, &r);
        });
        out.textures_delta.clear();
        done
    }

    fn enter(pressed: bool) -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: Some(egui::Key::Enter),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn enter_commits_once_and_a_later_loss_is_not_swallowed() {
        let ctx = egui::Context::default();
        let mut text = String::from("a");
        let id = egui::Id::new("field");
        // The first pass draws it, the next one has the focus.
        pass(&ctx, &mut text, vec![]);
        ctx.memory_mut(|m| m.request_focus(id));
        pass(&ctx, &mut text, vec![]);
        pass(&ctx, &mut text, vec![]);
        // Enter, then a few quiet passes: one commit, however egui reports the loss.
        let mut commits = 0;
        for events in [vec![enter(true), enter(false)], vec![], vec![], vec![]] {
            commits += usize::from(pass(&ctx, &mut text, events));
        }
        assert_eq!(commits, 1, "the loss after Enter is handled once");

        // Focused again and Enter again, several passes later: a new commit.
        ctx.memory_mut(|m| m.request_focus(id));
        for _ in 0..3 {
            pass(&ctx, &mut text, vec![]);
        }
        let mut commits = 0;
        for events in [vec![enter(true), enter(false)], vec![], vec![]] {
            commits += usize::from(pass(&ctx, &mut text, events));
        }
        assert_eq!(commits, 1, "a real second loss is not swallowed");
    }

    #[test]
    fn the_pass_after_a_reported_loss_is_its_repeat() {
        assert!(!repeats_last_loss(None, 175));
        assert!(repeats_last_loss(Some(175), 176));
        // A later loss, after the field was used again, is a new one.
        assert!(!repeats_last_loss(Some(175), 190));
        assert!(!repeats_last_loss(Some(175), 175));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::DeviceTag;

    #[test]
    fn a_hidden_row_that_holds_a_value_is_still_shown() {
        let mut project = Project::new("Plant");
        let (device, _) = project
            .transact("Add", |tx| {
                tx.add_device(DeviceTag::parse("=A1-KM1").unwrap(), "")
            })
            .unwrap();
        let mut info = DeviceInfo {
            device,
            tag: "=A1-KM1".into(),
            description: String::new(),
            part: String::new(),
            part_on_drawing: None,
            relations: Vec::new(),
            plan: Default::default(),
            properties: Vec::new(),
            part_values: Vec::new(),
            delay: None,
            timer_mode: None,
            soft: None,
            mate: None,
            safe: None,
            interlock: None,
            calc_inputs: DEVICE_INPUTS
                .iter()
                .map(|_| (String::new(), false))
                .collect(),
            protective: false,
            operator: None,
            taps: None,
        };
        let keys = |info: &DeviceInfo| -> Vec<&str> {
            visible_inputs(info, "KM")
                .iter()
                .map(|((k, ..), _)| *k)
                .collect()
        };
        assert!(!keys(&info).contains(&"breaking_capacity_ka"));
        assert!(!keys(&info).contains(&"trip_curve"));
        // A part supplies a breaking capacity: the checks read it, so the
        // row is shown.
        let at = DEVICE_INPUTS
            .iter()
            .position(|(k, ..)| *k == "breaking_capacity_ka")
            .unwrap();
        info.calc_inputs[at] = ("6".into(), true);
        assert!(keys(&info).contains(&"breaking_capacity_ka"));
        assert!(!keys(&info).contains(&"trip_curve"));
    }

    #[test]
    fn maker_pair_entries_are_checked_when_typed() {
        let ok = parse_device_input("selectivity_pairs", "NSX100=6; NG125=T").unwrap();
        assert_eq!(ok, Some(Value::Text("NSX100=6; NG125=T".into())));
        assert!(parse_device_input("selectivity_pairs", "NSX100").is_err());
        assert!(parse_device_input("backup_pairs", "NSX100=six").is_err());
        assert!(parse_device_input("coordination_pairs", "3RV=2@50").is_ok());
        assert!(parse_device_input("coordination_pairs", "3RV=3").is_err());
        assert!(
            parse_device_input("selectivity_pairs", "")
                .unwrap()
                .is_none()
        );
        assert_eq!(
            parse_device_input("trip_unit", "LSI").unwrap(),
            Some(Value::Text("electronic".into()))
        );
        assert!(parse_device_input("trip_unit", "thermal").is_err());
        let text = |v: &str| Some(Value::Text(v.to_owned()));
        assert_eq!(parse_device_input("zone", " 1 ").unwrap(), text("1"));
        assert_eq!(parse_device_input("zone", "Safe").unwrap(), text("safe"));
        assert!(parse_device_input("zone", "3").is_err());
        assert_eq!(
            parse_device_input("ex_marking", "II 2G Ex eb").unwrap(),
            text("II 2G Ex eb")
        );
        assert_eq!(
            parse_device_input("ip_required", "ip 65").unwrap(),
            text("IP65")
        );
        assert!(parse_device_input("ip_required", "wet").is_err());
        for letter in ["M", "B", "Q", "K"] {
            assert!(input_applies("zone", letter, false), "{letter}");
        }
    }

    #[test]
    fn trip_unit_settings_show_once_the_unit_is_electronic() {
        let mut project = Project::new("Plant");
        let (device, _) = project
            .transact("Add", |tx| {
                tx.add_device(DeviceTag::parse("=A1-QF1").unwrap(), "")
            })
            .unwrap();
        let mut info = DeviceInfo {
            device,
            tag: "=A1-QF1".into(),
            description: String::new(),
            part: String::new(),
            part_on_drawing: None,
            relations: Vec::new(),
            plan: Default::default(),
            properties: Vec::new(),
            part_values: Vec::new(),
            delay: None,
            timer_mode: None,
            soft: None,
            mate: None,
            safe: None,
            interlock: None,
            calc_inputs: DEVICE_INPUTS
                .iter()
                .map(|_| (String::new(), false))
                .collect(),
            protective: true,
            operator: None,
            taps: None,
        };
        let keys = |info: &DeviceInfo| -> Vec<&str> {
            visible_inputs(info, "QF")
                .iter()
                .map(|((k, ..), _)| *k)
                .collect()
        };
        for k in ["selectivity_pairs", "backup_pairs", "trip_unit"] {
            assert!(keys(&info).contains(&k), "{k}");
        }
        assert!(!keys(&info).contains(&"tsd_s"));
        assert!(!keys(&info).contains(&"coordination_pairs"));
        let at = DEVICE_INPUTS
            .iter()
            .position(|(k, ..)| *k == "trip_unit")
            .unwrap();
        info.calc_inputs[at] = ("electronic".into(), false);
        for k in ["setting_a", "tr_s", "isd", "tsd_s", "ii", "icw_ka"] {
            assert!(keys(&info).contains(&k), "{k}");
        }
    }

    #[test]
    fn a_contactor_has_no_protective_rows_but_other_codes_keep_every_row() {
        let protective = [
            "trip_curve",
            "breaking_capacity_ka",
            "let_through_i2t",
            "setting_min_a",
            "setting_max_a",
        ];
        for key in protective {
            assert!(!input_applies(key, "K", false), "{key} on a contactor");
            assert!(
                !input_applies(key, "KM", false),
                "{key} on a motor contactor"
            );
            for code in ["Q", "QF", "F", "FU", "FR", "X", ""] {
                assert!(input_applies(key, code, false), "{key} on {code:?}");
            }
        }
        // A motor is protected by others (walk batch 33), but keeps its power and current.
        for key in protective {
            assert!(!input_applies(key, "M", false), "{key} on a motor");
        }
        assert!(input_applies("power_w", "M", false) && input_applies("flc_a", "M", false));
        // An overload relay drawn with a K tag is still a protective device.
        for key in protective {
            assert!(input_applies(key, "K", true), "{key} on a K-tagged relay");
        }
        // A signal lamp has none of them either (F9-6), unless it is a protective device.
        for key in protective.iter().chain(&["sccr_ka"]) {
            assert!(!input_applies(key, "H", false), "{key} on a lamp");
            assert!(!input_applies(key, "HL", false), "{key} on a signal lamp");
            assert!(input_applies(key, "H", true), "{key} on a protective H");
        }
        // A push button has none of them, nor the motor numbers (L8-11).
        for key in protective
            .iter()
            .chain(&["sccr_ka", "ac3_current_a", "flc_a", "power_w"])
        {
            assert!(!input_applies(key, "S", false), "{key} on a push button");
        }
        assert!(input_applies("rated_current_a", "S", false));
        assert!(input_applies("rated_current_a", "H", false));
        assert!(input_applies("power_w", "H", false));
        assert!(!input_applies("ac3_current_a", "H", false) && !input_applies("flc_a", "H", false));
        for code in ["K", "KM", "QF", "M"] {
            assert!(input_applies("rated_current_a", code, false));
            assert!(input_applies("ac3_current_a", code, false));
            assert!(input_applies("sccr_ka", code, false));
        }
    }

    #[test]
    fn one_device_however_many_of_its_symbols() {
        let mut project = Project::new("Plant");
        let ((k1, k2), _) = project
            .transact("Add", |tx| {
                Ok((
                    tx.add_device(DeviceTag::parse("-K1").unwrap(), "Pump")?,
                    tx.add_device(DeviceTag::parse("-K2").unwrap(), "")?,
                ))
            })
            .unwrap();
        assert_eq!(selected_device(&project, &[]), None);
        assert_eq!(selected_device(&project, &[AnyId::Device(k1)]), Some(k1));
        assert_eq!(
            selected_device(&project, &[AnyId::Device(k1), AnyId::Device(k1)]),
            Some(k1)
        );
        assert_eq!(
            selected_device(&project, &[AnyId::Device(k1), AnyId::Device(k2)]),
            None
        );
        let info = device_info(&project, None, None, k1).unwrap();
        assert_eq!(info.tag, "-K1");
        assert_eq!(info.description, "Pump");
        assert!(info.part.is_empty() && info.relations.is_empty());
        assert_eq!(info.delay, None, "no coil, no time field");
        assert_eq!(info.mate, None, "only plugs name another half");
    }

    #[test]
    fn a_plug_names_its_other_half() {
        let mut project = Project::new("Plant");
        let ((plug, other), _) = project
            .transact("setup", |tx| {
                let plug = tx.add_device_of_kind(
                    DeviceTag::parse("-XM1").unwrap(),
                    "",
                    DeviceKind::Connector,
                )?;
                let other = tx.add_device_of_kind(
                    DeviceTag::parse("-XF1").unwrap(),
                    "",
                    DeviceKind::Connector,
                )?;
                tx.set_property(plug, "plug.mate", Some(Value::Text("-XF1".into())))?;
                Ok((plug, other))
            })
            .unwrap();
        assert_eq!(
            device_info(&project, None, None, plug)
                .unwrap()
                .mate
                .as_deref(),
            Some("-XF1")
        );
        assert_eq!(
            device_info(&project, None, None, other)
                .unwrap()
                .mate
                .as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_property_set_differently_from_its_part_offers_the_parts_value() {
        let mut project = Project::new("Plant");
        let ((k1, part), _) = project
            .transact("Add", |tx| {
                let k1 = tx.add_device(DeviceTag::parse("-Q1").unwrap(), "")?;
                let part = tx.add_part("ABB", "S201")?;
                tx.assign_part(k1, part)?;
                tx.set_property(part, "rated_current", Some(Value::Text("16 A".into())))?;
                tx.set_property(part, "poles", Some(Value::Text("1".into())))?;
                tx.set_property(k1, "rated_current", Some(Value::Text("10 A".into())))?;
                tx.set_property(k1, "poles", Some(Value::Text("1".into())))?;
                tx.set_property(k1, "note", Some(Value::Text("by hand".into())))?;
                Ok((k1, part))
            })
            .unwrap();
        let info = device_info(&project, None, None, k1).unwrap();
        // Only the property that differs is an override; one that equals the
        // part's, or that the part does not have, is not.
        assert_eq!(
            info.part_values,
            vec![("rated_current".to_owned(), "16 A".to_owned())]
        );
        // The reset arrow removes the device's own value.
        project
            .transact("Reset", |tx| tx.set_property(k1, "rated_current", None))
            .unwrap();
        let info = device_info(&project, None, None, k1).unwrap();
        assert!(info.part_values.is_empty());
        assert!(project.part(part).is_some());
    }

    /// The class is the tag's, but the checks tell protective devices by
    /// their symbol: an overload relay drawn as `-K3` keeps its rows.
    #[test]
    fn a_k_tagged_overload_relay_keeps_its_protective_rows() {
        use novo_core::{Document, Pin, Placement, Point};
        let mut doc = Document::default();
        let (relay, contactor) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let mut place = |tag: &str, symbol: &str| -> novo_core::Result<DeviceId> {
                    let device = tx.add_device(DeviceTag::parse(tag)?, "")?;
                    tx.place_symbol(
                        page,
                        symbol,
                        Placement::at(Point::new(40.0, 40.0)),
                        vec![Pin::new("1", 0.0, -8.0), Pin::new("2", 0.0, 8.0)],
                        SymbolRole::Device { device, main: true },
                    )?;
                    Ok(device)
                };
                Ok((
                    place("-K3", "iec/protection/overload_relay")?,
                    place("-K1", "iec/contactors/main_3p")?,
                ))
            })
            .unwrap()
            .0;
        let info = |device| device_info(doc.project(), None, None, device).unwrap();
        let keys = |info: &DeviceInfo, letter: &str| -> Vec<&str> {
            visible_inputs(info, letter)
                .iter()
                .map(|((k, ..), _)| *k)
                .collect()
        };
        let relay = info(relay);
        assert!(relay.protective);
        let relay_rows = keys(&relay, "K");
        for key in ["setting_min_a", "setting_max_a", "trip_curve"] {
            assert!(relay_rows.contains(&key), "{key} on a K-tagged relay");
        }
        let contactor = info(contactor);
        assert!(!contactor.protective);
        let contactor_rows = keys(&contactor, "K");
        assert!(!contactor_rows.contains(&"trip_curve"));
        assert!(contactor_rows.contains(&"ac3_current_a"));
    }

    #[test]
    fn a_breakers_own_relation_row_is_not_called_a_coil() {
        use novo_core::{Document, Pin, Placement, Point};
        let mut doc = Document::default();
        let f1 = doc
            .transact("Draw", |tx| {
                let p1 = tx.add_page("1")?;
                let f1 = tx.add_device(DeviceTag::parse("-F1")?, "")?;
                tx.place_symbol(
                    p1,
                    "iec/protection/fuse_3p",
                    Placement::at(Point::new(40.0, 40.0)),
                    vec![Pin::new("1", 0.0, -8.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Device {
                        device: f1,
                        main: true,
                    },
                )?;
                Ok(f1)
            })
            .unwrap()
            .0;
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let index = XrefIndex::build(doc.project(), library);
        let info = device_info(doc.project(), Some(&index), None, f1).unwrap();
        let own = &info.relations[0];
        assert!(own.main);
        assert_eq!(
            own.what,
            library.get("iec/protection/fuse_3p").unwrap().name
        );
        assert_ne!(own.what, "Coil");
    }

    #[test]
    fn relations_describe_each_place_with_a_picture_of_its_symbol() {
        use novo_core::{Document, Pin, Placement, Point};
        let mut doc = Document::default();
        let k1 = doc
            .transact("Draw", |tx| {
                let p1 = tx.add_page("1")?;
                let p2 = tx.add_page("2")?;
                let k1 = tx.add_device(DeviceTag::parse("-K1")?, "")?;
                tx.place_symbol(
                    p2,
                    "iec/contacts/no",
                    Placement::at(Point::new(140.0, 100.0)),
                    vec![Pin::new("13", 0.0, -8.0), Pin::new("14", 0.0, 8.0)],
                    SymbolRole::Device {
                        device: k1,
                        main: false,
                    },
                )?;
                tx.place_symbol(
                    p1,
                    "iec/coils/relay",
                    Placement::at(Point::new(190.0, 100.0)),
                    vec![Pin::new("A1", 0.0, -8.0), Pin::new("A2", 0.0, 8.0)],
                    SymbolRole::Device {
                        device: k1,
                        main: true,
                    },
                )?;
                Ok(k1)
            })
            .unwrap()
            .0;
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let index = XrefIndex::build(doc.project(), library);
        let art = novo_editor::art::LibraryArt::new(
            library,
            novo_canvas::Stroke::world(0.35, novo_canvas::Color::BLACK),
        );
        let info = device_info(doc.project(), Some(&index), Some(&art), k1).unwrap();
        assert_eq!(info.relations.len(), 2);
        let (coil, contact) = (&info.relations[0], &info.relations[1]);
        assert!(coil.main && coil.what == "Coil");
        assert_eq!(contact.what, "NO contact");
        assert_eq!(contact.pins, "13-14");
        assert_eq!(contact.page, "Page 2 · column 4");
        for r in &info.relations {
            let preview = r.preview.as_ref().expect("a picture of every symbol");
            assert!(!preview.shapes.is_empty() && preview.pins.len() == 2);
        }
    }

    #[test]
    fn page_line_names_structure_title_and_column() {
        use novo_core::{DeviceTag, Location};
        let at = |structure: &str, column| Location {
            page: novo_core::PageId(1),
            page_name: "3".into(),
            structure: DeviceTag::parse(structure).unwrap_or_default(),
            column,
        };
        assert_eq!(page_line(&at("", 4), ""), "Page 3 · column 4");
        assert_eq!(
            page_line(&at("=A2", 1), " Control "),
            "Page =A2/3 · Control · column 1"
        );
    }
}

#[cfg(test)]
mod start_input_tests {
    use super::*;

    #[test]
    fn a_motor_shows_its_starting_inputs_and_other_codes_do_not() {
        for key in [
            "start_method",
            "locked_current_ratio",
            "load_torque_ratio",
            "load_inertia_kgm2",
            "changeover_ms",
            "changeover_type",
            "transition_resistor_pu",
            "starts_per_hour",
            "cyclic_duration_pct",
            "thermal_class",
            "max_starts_per_hour",
        ] {
            assert!(input_applies(key, "M", false), "{key}");
            assert!(!input_applies(key, "Q", true), "{key}");
        }
    }

    #[test]
    fn the_starting_method_is_read_by_name() {
        assert_eq!(
            parse_device_input("start_method", "Star Delta"),
            Ok(Some(Value::Text("star-delta".into())))
        );
        assert!(parse_device_input("start_method", "nonsense").is_err());
        assert_eq!(
            parse_device_input("load_torque_ratio", "0,5"),
            Ok(Some(Value::Float(0.5)))
        );
    }

    #[test]
    fn a_double_or_triple_click_in_a_number_field_replaces_the_whole_value() {
        for clicks in [2, 3] {
            let ctx = egui::Context::default();
            let mut text = "2.5".to_owned();
            let mut rect = egui::Rect::NOTHING;
            let mut time = 0.0;
            let mut run = |events: Vec<egui::Event>, text: &mut String, rect: &mut egui::Rect| {
                time += 0.05;
                let input = egui::RawInput {
                    events,
                    time: Some(time),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(text));
                    super::select_whole_value(ui, &r, text);
                    *rect = r.rect;
                });
                out.textures_delta.clear();
            };
            run(Vec::new(), &mut text, &mut rect);
            let pos = rect.left_center() + egui::vec2(8.0, 0.0);
            run(vec![egui::Event::PointerMoved(pos)], &mut text, &mut rect);
            for _ in 0..clicks {
                for pressed in [true, false] {
                    run(
                        vec![egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        &mut text,
                        &mut rect,
                    );
                }
            }
            run(vec![egui::Event::Text("4".into())], &mut text, &mut rect);
            assert_eq!(text, "4", "{clicks} clicks");
        }
    }
}

#[cfg(test)]
mod plant_row_tests {
    use super::input_applies;

    #[test]
    fn a_transmitter_or_sensor_has_no_breaker_rows() {
        for letter in ["B", "BT"] {
            for key in [
                "trip_curve",
                "breaking_capacity_ka",
                "setting_min_a",
                "ac3_current_a",
            ] {
                assert!(!input_applies(key, letter, false), "{letter} {key}");
            }
            assert!(input_applies("rated_current_a", letter, false));
        }
        assert!(input_applies("flc_a", "M", false));
        assert!(input_applies("trip_curve", "Q", true));
    }

    #[test]
    fn leakage_is_offered_on_drives_too() {
        for letter in ["X", "E", "T", "U"] {
            assert!(input_applies("leakage_ma", letter, false), "{letter}");
        }
        assert!(!input_applies("leakage_ma", "S", false));
    }
}

#[cfg(test)]
mod field_name_tests {
    #[test]
    fn a_note_names_fields_as_the_inspector_does() {
        assert_eq!(
            super::with_field_names(
                "load inertia not stated (load_inertia_kgm2): taken (estimate)"
            ),
            "load inertia not stated (Load inertia): taken (estimate)"
        );
        assert_eq!(
            super::with_field_names("some_other_key, ok"),
            "some_other_key, ok"
        );
    }
}

#[cfg(test)]
mod floated_card_tests {
    use crate::app::gate1_tests::Drive;
    use novo_core::SymbolRole;

    /// PC2-300: a floated Inspector sits where the person put it, so selecting a device
    /// gives up no room for it and the view is not rezoomed.
    #[test]
    fn a_floated_inspector_takes_no_room_from_the_drawing() {
        for floated in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut d = Drive::new(dir.path());
            d.app.open_example();
            if floated {
                crate::app::panel_dock::set(&d.ctx, "inspector", None);
            }
            d.frame();
            let (page, symbol) = d
                .app
                .backend
                .document()
                .unwrap()
                .project()
                .symbols()
                .find(|s| matches!(s.role, SymbolRole::Device { .. }))
                .map(|s| (s.page, s.id))
                .expect("the example draws devices");
            d.app.jump(
                novo_xref::Place {
                    page,
                    symbol: Some(symbol),
                },
                true,
            );
            for _ in 0..3 {
                d.frame();
            }
            let room = d.app.canvas.schematic().unwrap().canvas.card_room;
            assert_eq!(room == [0.0, 0.0], floated, "floated {floated}: {room:?}");
        }
    }
}

#[cfg(test)]
mod setting_range_tests {
    use super::outside_range;

    #[test]
    fn a_setting_outside_the_part_range_is_named() {
        let range = (Some("3.5"), Some("5"));
        assert_eq!(
            outside_range("10", range.0, range.1).as_deref(),
            Some("Outside the setting range of 3.5 to 5 A")
        );
        assert_eq!(outside_range("4,5", range.0, range.1), None);
        assert_eq!(outside_range("5", range.0, range.1), None);
        assert_eq!(outside_range("10", None, range.1), None);
    }
}
