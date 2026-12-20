//! Plain-data input of the crane checks. An adapter fills it from a project; the checks only read it.
//!
//! Currents are in A, powers in VA, cross-sections in mm2. A field that is `None` is unknown: the
//! checks that need it say so (info) and never guess a value.

/// What a motion unit is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Bridge,
    Crab,
    Hoist,
    Other,
}

/// One motor.
#[derive(Debug, Clone, PartialEq)]
pub struct Motor {
    pub tag: String,
    /// The motion unit (one breaker, one temperature relay) the motor belongs to.
    pub unit: String,
    pub role: Role,
    /// Nameplate current of the fast (or only) winding.
    pub fast_a: Option<f64>,
    /// Nameplate current of the slow winding of a pole-changing motor.
    pub slow_a: Option<f64>,
    pub rpm: Option<f64>,
    pub ed_percent: Option<f64>,
    /// Type written on the motor symbol and on the nameplate.
    pub symbol_type: String,
    pub nameplate_type: String,
}

impl Motor {
    /// Current the breaker and the main contacts must carry: the larger winding.
    pub fn rated_a(&self) -> Option<f64> {
        match (self.fast_a, self.slow_a) {
            (Some(f), Some(s)) => Some(f.max(s)),
            (Some(f), None) => Some(f),
            (None, Some(s)) => Some(s),
            (None, None) => None,
        }
    }
}

/// A frequency converter feeding the motors of one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Inverter {
    pub tag: String,
    pub unit: String,
    pub output_a: f64,
    pub input_a: f64,
}

/// What a breaker protects.
#[derive(Debug, Clone, PartialEq)]
pub enum Protects {
    /// The feeder of a motion unit (motors direct, or the inverter of the unit).
    Unit(String),
    /// A control transformer (checked by D08, not by the setting ratio).
    Transformer(String),
    /// Any other load with a known current.
    Load(f64),
    Unspecified,
}

/// A motor protection breaker or a feeder breaker.
#[derive(Debug, Clone, PartialEq)]
pub struct Breaker {
    pub tag: String,
    pub rated_a: f64,
    /// Setting range of an adjustable breaker; `None` for a fixed one.
    pub range_a: Option<(f64, f64)>,
    pub setting_a: Option<f64>,
    /// The setting is printed next to the symbol.
    pub shows_setting: bool,
    pub protects: Protects,
    /// Tag of the breaker upstream.
    pub upstream: Option<String>,
}

impl Breaker {
    /// The current the breaker is set to: the setting, or the rated current of a fixed breaker.
    pub fn effective_a(&self) -> f64 {
        self.setting_a.unwrap_or(self.rated_a)
    }
}

/// What a contactor does in its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContactorFunction {
    /// Reversing pair, switches whichever winding runs.
    Direction,
    Slow,
    Fast,
    /// Hoist, fast winding.
    Large,
    /// Hoist, slow winding.
    Small,
    /// In front of a frequency converter.
    Line,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contactor {
    pub tag: String,
    pub unit: String,
    pub function: ContactorFunction,
    pub ac3_a: f64,
}

/// A cable and the breaker in front of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Cable {
    pub tag: String,
    pub cross_section_mm2: Option<f64>,
    pub protected_by: Option<String>,
}

/// One relay coil's load on a control transformer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoilLoad {
    pub pull_in_va: f64,
    pub hold_va: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlTransformer {
    pub tag: String,
    pub rated_va: f64,
    pub primary_rated_a: f64,
    pub coils: Vec<CoilLoad>,
}

/// Position in units of 0.01 mm (integers: positions compare exactly).
pub type Pos = (i64, i64);

/// Axis-aligned box in the same units; `x0 <= x1`, `y0 <= y1`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

impl Rect {
    pub fn contains(&self, o: &Rect) -> bool {
        o.x0 >= self.x0 && o.x1 <= self.x1 && o.y0 >= self.y0 && o.y1 <= self.y1
    }

    pub fn contains_pos(&self, p: Pos) -> bool {
        p.0 >= self.x0 && p.0 <= self.x1 && p.1 >= self.y0 && p.1 <= self.y1
    }
}

// ------------------------------------------------------------------ group A: exchange file

/// What kind of object an exchange-file id belongs to. All kinds share one id space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Device,
    Core,
    Junction,
    InterruptionPoint,
    Symbol,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportObject {
    pub id: u64,
    pub kind: ObjectKind,
    pub page: Option<u32>,
    pub at: Option<Pos>,
    /// Library symbol name, for objects drawn as a symbol.
    pub symbol: Option<String>,
}

/// One language-tagged text of an object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportText {
    pub owner: u64,
    pub lang: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportPage {
    pub number: u32,
    pub title: String,
    /// Page size; objects outside it are reported.
    pub size: Option<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectField {
    pub name: String,
    pub value: String,
}

/// The exchange file about to be handed to the target program.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportFile {
    pub file_name: String,
    pub objects: Vec<ExportObject>,
    pub texts: Vec<ExportText>,
    /// Symbols the target library knows; `None` when the library is not available to check against.
    pub library_symbols: Option<std::collections::BTreeSet<String>>,
    pub pages: Vec<ExportPage>,
    pub project_fields: Vec<ProjectField>,
    pub revision_line: String,
}

// ------------------------------------------------------------------ group B: drawing rules

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageKind {
    #[default]
    Schematic,
    Report,
    Cover,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedText {
    pub text: String,
    pub rect: Rect,
}

/// One page of the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub number: u32,
    pub title: String,
    pub kind: PageKind,
    /// Function code of the page; symbols of another code show their code in the tag.
    pub function_code: String,
    /// Guide texts present in the height index at the right of the frame (names as in the rules file).
    pub height_guides: Vec<String>,
    pub frame: Option<Rect>,
    pub texts: Vec<PlacedText>,
    /// The page has column titles on its ruler.
    pub has_column_titles: bool,
    /// The page has an explanation text block.
    pub has_explanation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JunctionShape {
    Corner,
    Tee,
    Cross,
}

impl JunctionShape {
    pub fn sides(self) -> usize {
        match self {
            JunctionShape::Corner => 2,
            JunctionShape::Tee => 3,
            JunctionShape::Cross => 4,
        }
    }
}

/// What a used side of a junction meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meets {
    Nothing,
    Junction,
    Symbol,
    /// An interruption point on the same line.
    InterruptionPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Junction {
    pub id: u64,
    pub page: u32,
    pub shape: JunctionShape,
    /// One entry per used side (2 for a corner, 3 for a T, 4 for a cross).
    pub sides: Vec<Meets>,
    /// A line runs straight through this spot on the side the junction does not use.
    pub line_continues: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// A connection point with its facing direction and whether a drawn wire starts there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacingPoint {
    pub id: u64,
    /// Where the point is, for the finding (`-K1:A1`); empty when unknown.
    pub label: String,
    pub page: u32,
    pub at: Pos,
    pub dir: Dir,
    pub wired: bool,
}

/// Something that stops auto-connect between two facing points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    pub page: u32,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackedTerminals {
    pub strip: String,
    pub upper: String,
    pub lower: String,
    pub page: u32,
    /// Nothing drawn between the two (their field sides then connect).
    pub nothing_between: bool,
    /// The field device is drawn on another page, with its cores.
    pub field_device_cores_drawn: bool,
}

/// A tag text shown on a symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayedTag {
    pub page: u32,
    pub device_tag: String,
    /// Function code of the device (empty = follows the page).
    pub device_function: String,
    pub displayed: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterruptionPoint {
    pub id: u64,
    pub page: u32,
    pub function: String,
    pub location: String,
    pub name: String,
    /// A wire is drawn to it on its page.
    pub connected: bool,
}

impl InterruptionPoint {
    /// Pairing name: function + location + name.
    pub fn full_name(&self) -> String {
        format!("{}{}-{}", self.function, self.location, self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crossing {
    pub page: u32,
    pub a: String,
    pub b: String,
    pub junction: bool,
}

// ------------------------------------------------------------------ group C: connections

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinKind {
    Device,
    Terminal,
    PlugPin,
}

/// A connection point and whether any wire reaches it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub owner: String,
    pub pin: String,
    pub kind: PinKind,
    pub page: u32,
    pub wired: bool,
}

/// A wire end and whether it ends on a connection point that faces it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireEnd {
    pub wire: String,
    pub page: u32,
    pub ends_on_facing_point: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    No,
    Nc,
    Changeover,
    /// Power poles of a contactor: not numbered like auxiliary contacts.
    Main,
}

/// One drawn contact of a relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactUse {
    /// Pin numbers, e.g. `13-14`, `21-22`, `11-12-14`.
    pub number: String,
    pub kind: ContactKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Relay {
    pub tag: String,
    pub coil_drawn: bool,
    pub contacts: Vec<ContactUse>,
    /// Contact numbers the relay type offers; `None` if the type is unknown.
    pub type_contacts: Option<Vec<String>>,
    /// Contact count of the relay type and of every size of the family; empty = unknown.
    pub type_size: Option<usize>,
    pub family_sizes: Vec<usize>,
}

/// A conductor net and what drives it.
#[derive(Debug, Clone, PartialEq)]
pub struct NetUse {
    pub name: String,
    pub page: u32,
    /// Devices that feed the net.
    pub sources: Vec<String>,
    pub voltages: Vec<String>,
    pub function_code: String,
    pub class: VoltageClass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoltageClass {
    Supply,
    Control,
    Other,
}

/// Function codes of the active standard profile that carry the supply and the control voltage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCodes {
    pub supply: String,
    pub control: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConductorKind {
    Pe,
    N,
}

/// A PE or N conductor and the places where it is broken by something that is not a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conductor {
    pub kind: ConductorKind,
    pub name: String,
    pub breaks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreUse {
    pub name: String,
    pub size_mm2: Option<f64>,
    pub used: bool,
    /// What the core carries; empty when not stated.
    pub use_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CableCores {
    pub tag: String,
    pub declared_cores: usize,
    pub cross_section_mm2: Option<f64>,
    pub cores: Vec<CoreUse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRef {
    pub id: u64,
    pub strip: String,
    pub number: String,
    pub page: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    L1,
    L2,
    L3,
}

/// The three winding connections of one motor winding and the phase each is wired to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotorWinding {
    pub motor: String,
    pub winding: String,
    pub phases: [Option<Phase>; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoilSide {
    Control,
    Zero,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoilSupply {
    pub tag: String,
    pub sides: [CoilSide; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeutralDevice {
    Supply,
    External,
    /// A terminal, plug or earth link that only carries the neutral on.
    Carrier,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeutralUse {
    pub device: String,
    pub kind: NeutralDevice,
}

/// One pin of one half of a plug connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlugPin {
    pub plug: String,
    pub pin: String,
    pub half: PlugHalf,
    pub wired: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlugHalf {
    Plug,
    Socket,
}

// ------------------------------------------------------------------ group E: safety functions

/// One contactor in a motor's supply path and the ways its coil can be energised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplyContactor {
    pub tag: String,
    /// Parallel alternatives, each the devices whose contacts are in series with the coil.
    pub enable_paths: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotorSupply {
    pub motor: String,
    /// Contactors in series in the motor's supply.
    pub contactors: Vec<SupplyContactor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoistFault {
    pub hoist: String,
    pub fault: String,
    pub blocks_hoisting: bool,
    pub blocks_lowering: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LampCoverage {
    pub lamp: String,
    pub required: Vec<String>,
    pub defined: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitUse {
    pub tag: String,
    pub cuts: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplySide {
    /// Before the drive contactors (the supply side).
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtcRelay {
    pub tag: String,
    pub supplied: SupplySide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    A,
    B,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyChannel {
    pub function: String,
    pub channel: Channel,
    pub cable: String,
    pub moving: bool,
    /// A plug definition forces the sharing and the deviation is recorded.
    pub deviation_recorded: bool,
}

// ------------------------------------------------------------------ groups F, G, H

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    Device,
    /// Terminal strips, cables and interruption points follow their own naming and are exempt from F01.
    TerminalStrip,
    Cable,
    InterruptionPoint,
}

/// A named device with the facts the naming and parts checks need.
#[derive(Debug, Clone, PartialEq)]
pub struct Tagged {
    pub tag: String,
    pub class: DeviceClass,
    /// Letters of the device class in its tag (the profile's device letters).
    pub letters: String,
    pub page: u32,
    /// Ruler column (1-based) of the main symbol.
    pub column: u32,
    /// Function code the device sits under (empty = the page's).
    pub function_code: String,
    /// The tag text drawn on its symbols, without function or location code.
    pub displayed_tag: Option<String>,
    pub type_text: String,
    pub article: Option<String>,
    pub in_cabinet: bool,
    /// The part's own type text, if a part is assigned.
    pub part_type: Option<String>,
    pub part_preferred: Option<bool>,
    /// Coil voltage written on the part and the control voltage of the circuit.
    pub part_coil_voltage: Option<f64>,
    pub control_voltage: Option<f64>,
}

impl Tagged {
    /// The tag without function and location code: what follows the last dash.
    pub fn short_tag(&self) -> &str {
        self.tag.rsplit('-').next().unwrap_or(&self.tag)
    }
}

/// One half pair of a plug connection and the numbers its halves carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlugNumbers {
    pub connection: String,
    pub plug: String,
    pub socket: String,
}

/// The standard codes in use against the profile list and the project's structure table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructureUse {
    pub standard: Vec<String>,
    pub table: Vec<String>,
    pub used: Vec<String>,
}

/// What the project carries besides the schematic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Documentation {
    pub open_points_page: bool,
    /// The "automatically generated" stamp is still on a page.
    pub generated_stamp_left: bool,
    /// Names of report pages present (matched case-insensitively against the rules file).
    pub report_pages: Vec<String>,
    /// The design report and the lists sit next to the project.
    pub design_report_present: bool,
    pub lists_present: bool,
}

/// Everything the checks read. Fields start empty; a group with no data reports nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub export: Option<ExportFile>,
    pub pages: Vec<Page>,
    pub junctions: Vec<Junction>,
    pub facing_points: Vec<FacingPoint>,
    pub blockers: Vec<Blocker>,
    pub stacked_terminals: Vec<StackedTerminals>,
    pub displayed_tags: Vec<DisplayedTag>,
    pub interruption_points: Vec<InterruptionPoint>,
    pub crossings: Vec<Crossing>,
    pub pins: Vec<Pin>,
    pub wire_ends: Vec<WireEnd>,
    pub relays: Vec<Relay>,
    pub nets: Vec<NetUse>,
    pub codes: Option<FunctionCodes>,
    pub conductors: Vec<Conductor>,
    pub cable_cores: Vec<CableCores>,
    pub terminals: Vec<TerminalRef>,
    pub windings: Vec<MotorWinding>,
    pub coil_supplies: Vec<CoilSupply>,
    pub neutral_uses: Vec<NeutralUse>,
    pub plug_pins: Vec<PlugPin>,
    pub safety_relays: Vec<String>,
    pub motor_supplies: Vec<MotorSupply>,
    pub hoist_faults: Vec<HoistFault>,
    /// Motors with thermal monitoring; `None` = not known.
    pub monitored_motors: Option<Vec<String>>,
    pub lamps: Vec<LampCoverage>,
    pub limits: Vec<LimitUse>,
    pub ptc_relays: Vec<PtcRelay>,
    pub safety_channels: Vec<SafetyChannel>,
    pub tagged: Vec<Tagged>,
    pub plug_numbers: Vec<PlugNumbers>,
    pub cable_names: Vec<String>,
    pub strip_names: Vec<String>,
    pub structure: Option<StructureUse>,
    pub documentation: Option<Documentation>,
    pub motors: Vec<Motor>,
    pub inverters: Vec<Inverter>,
    pub breakers: Vec<Breaker>,
    pub contactors: Vec<Contactor>,
    pub cables: Vec<Cable>,
    pub transformers: Vec<ControlTransformer>,
}
