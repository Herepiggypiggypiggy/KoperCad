//! The example spec: one folder of TOML files per example (`examples/<id>/`), the single source of
//! truth the generic builder turns into a project (design `docs/examples/PIPELINE.md`).
//!
//! This module is pure data: types, parsing and the skeleton `example new` writes. It checks nothing
//! about the model (see [`crate::spec_validate`]) and draws nothing (the builder lives next to the
//! drawing kit in `novo-app`).
//!
//! Files in a spec folder:
//!
//! - `example.toml`: identity, supply, potentials, pages and terminal strips ([`ExampleFile`])
//! - `devices.toml`: device data and the generic articles ([`DevicesFile`])
//! - `drawing.toml`: what is drawn on each page ([`DrawingFile`])
//! - `wiring.toml`: wires and cables ([`WiringFile`])
//! - `cabinet.toml`: the cabinet intent; its size is derived from the parts ([`CabinetFile`])

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The schema version this build reads. A change to the format bumps it and adds a migration note
/// to `docs/examples/PIPELINE.md`.
pub const SCHEMA: u32 = 1;

/// A spec that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError {
    /// The file the problem is in (`example.toml`).
    pub file: &'static str,
    pub message: String,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for SpecError {}

/// `example.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExampleFile {
    pub schema: u32,
    /// Folder name and CLI id (`door`).
    pub id: String,
    /// The project name.
    pub name: String,
    pub description: String,
    /// The plant tag every device and cable of the example sits under (`=DOR`).
    pub plant: String,
    /// The cabinet location (`+CAB`); also the structure the enclosure is made on.
    pub cabinet: String,
    /// Supply voltage, V, stated in the project (illustrative unless the description says otherwise).
    pub supply_v: f64,
    pub short_circuit_ka: f64,
    /// Cross-section given to every wire that states none, mm2.
    #[serde(default)]
    pub default_mm2: Option<f64>,
    #[serde(default, rename = "potential")]
    pub potentials: Vec<PotentialSpec>,
    #[serde(rename = "page")]
    pub pages: Vec<PageSpec>,
    #[serde(default, rename = "strip")]
    pub strips: Vec<StripSpec>,
    /// Safety functions stated in the project (ISO 13849-1 or IEC 62061 data), exactly as the
    /// safety window keeps them.
    #[serde(default, rename = "safety_function")]
    pub safety_functions: Vec<novo_checks::safety::SafetyFunction>,
    /// Further project properties (the crane picture's `crane3d.*`), keyed as the project info keeps
    /// them. The supply values and the safety functions have their own fields.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub properties: std::collections::BTreeMap<String, novo_core::Value>,
    /// Add the generated report pages the project should have (contents, parts list, terminal and
    /// cable diagrams, ...) after the drawn pages.
    #[serde(default)]
    pub reports: bool,
    /// Wires that leave one pin together are split into a T (a junction where they part), so no
    /// two wires share a stretch. Generated examples set it; hand-drawn ones place their junctions.
    #[serde(default)]
    pub split_fanouts: bool,
    /// Wires between pins in line, whose straight wire is taken, may go round by a Z or around the
    /// body (squarer than the editor's fallback). Opt-in, for examples that need it.
    #[serde(default)]
    pub route_detours: bool,
    /// Add-on data kept in the project (the controllers and their bindings), as the add-on wrote it.
    #[serde(default, rename = "addon_block")]
    pub addon_blocks: Vec<AddonBlockSpec>,
}

/// One block of add-on data kept in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddonBlockSpec {
    pub addon: String,
    pub block: String,
    #[serde(default)]
    pub format: u32,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PotentialKind {
    Line,
    Neutral,
    ProtectiveEarth,
    DcPositive,
    DcNegative,
    /// A control or signal net named for what it carries (`U1:DI1`).
    Signal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotentialSpec {
    pub name: String,
    pub kind: PotentialKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSpec {
    /// The page name (`1`).
    pub name: String,
    pub title: String,
    /// Where the page is filed (`=DOR+CAB`).
    pub structure: String,
    /// Facts about the page itself, kept as page properties and not drawn (the crane checks read
    /// `crane.guides` and `crane.column_titles`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub properties: std::collections::BTreeMap<String, novo_core::Value>,
}

/// A terminal strip (`=DOR+CAB-X1`) of `blocks` blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripSpec {
    pub tag: String,
    pub blocks: usize,
    /// No terminal block holds the cable of this strip: it lands on the device, so the strip gets
    /// no block part (the Problems list then says so, rather than a block that is too small).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct: bool,
    /// The largest conductor landing on the strip; above 2.5 mm² it picks bigger blocks
    /// than the usual UT 2,5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductor_mm2: Option<f64>,
}

/// `devices.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevicesFile {
    #[serde(default, rename = "article")]
    pub articles: Vec<ArticleSpec>,
    #[serde(default, rename = "device")]
    pub devices: Vec<DeviceSpec>,
    /// The article of a cable, by cable tag (also the cables a block draws).
    #[serde(default, rename = "cable_part")]
    pub cable_parts: Vec<CablePartSpec>,
    /// PLC cards (`[[card]]`): each is a device of kind PLC with its station, slot and addresses
    /// from the card layout; its channels are `kind = "channel"` elements of `drawing.toml`.
    #[serde(default, rename = "card")]
    pub cards: Vec<CardSpec>,
}

/// A PLC card of the example. The part is a planning article (`Generic`), made here because the
/// channel layout (`plc.channels`) is part data the editor reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSpec {
    pub tag: String,
    pub description: String,
    /// The channel layout (`DI16`, `DQ8`, `AI4`, or a mix such as `DI8 DQ8`).
    pub channels: String,
    /// The order number of the card's part.
    pub order: String,
    #[serde(default)]
    pub part_description: String,
    #[serde(default)]
    pub loss_w: f64,
    #[serde(default)]
    pub station: String,
    #[serde(default)]
    pub slot: Option<u16>,
    /// First input and output byte, for a card whose addresses do not follow the other cards of
    /// its station (a remote node shares the CPU's address space).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_input: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_output: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CablePartSpec {
    pub tag: String,
    /// A generic article of this file.
    #[serde(default)]
    pub article: Option<String>,
    /// A starter-catalogue article: `[maker, order number]`.
    #[serde(default)]
    pub catalog: Option<[String; 2]>,
}

/// Where a PLC card sits and where its addresses start. The channel layout comes from the card's
/// article (`plc.channels` in its `text_props`) unless `channels` states one for this device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlcCardSpec {
    /// The rack or station the card is in (empty is the project's one unnamed station).
    #[serde(default)]
    pub station: String,
    /// The slot in the rack.
    #[serde(default)]
    pub slot: Option<i64>,
    /// First byte of the card in the input space (its I/O address).
    #[serde(default)]
    pub start_i: Option<i64>,
    /// First byte of the card in the output space.
    #[serde(default)]
    pub start_q: Option<i64>,
    /// Channel layout for this device, such as `AI4`.
    #[serde(default)]
    pub channels: Option<String>,
}

/// A generic article with planning values, used where no real catalogue part is named. The spec
/// says so (`generic = true`) and the project marks the loss as estimated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleSpec {
    /// The order number, also the id devices refer to.
    pub id: String,
    pub description: String,
    /// Width, height, depth in mm; all zero for cable and other non-mounted articles.
    #[serde(default)]
    pub size: [f64; 3],
    #[serde(default)]
    pub loss_w: f64,
    #[serde(default)]
    pub props: std::collections::BTreeMap<String, f64>,
    /// Text properties, such as a PLC card's channel layout (`plc.channels = "AI4"`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub text_props: std::collections::BTreeMap<String, String>,
    /// Must be true: a planning article is never mistaken for a maker part.
    #[serde(default)]
    pub generic: bool,
    /// Why no catalogue article is used.
    #[serde(default)]
    pub reason: String,
}

/// Device data. The device itself is made by the symbol that carries its tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceSpec {
    pub tag: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub props: std::collections::BTreeMap<String, f64>,
    /// Text properties (`trav_in_fwd = "=CRN+CAB-K23"`: a machine model's links to other devices).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub text_props: std::collections::BTreeMap<String, String>,
    /// Yes/no properties.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub flag_props: std::collections::BTreeMap<String, bool>,
    /// An article of this file.
    #[serde(default)]
    pub article: Option<String>,
    /// A starter-catalogue article: `[maker, order number]`.
    #[serde(default)]
    pub catalog: Option<[String; 2]>,
    /// Makes the device a PLC card (its channel symbols get addresses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plc: Option<PlcCardSpec>,
    /// A plug or socket: listed on the plug overview.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub connector: bool,
}

/// `drawing.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawingFile {
    #[serde(default, rename = "element")]
    pub elements: Vec<Element>,
    #[serde(default, rename = "rung")]
    pub rungs: Vec<Rung>,
    #[serde(default, rename = "block")]
    pub blocks: Vec<Block>,
}

/// One thing drawn on a page, by millimetre position. Elements with an `id` can be wired.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Element {
    /// A library symbol of the device `tag`; the pin 0 is at `at`.
    Symbol {
        page: String,
        #[serde(default)]
        id: String,
        symbol: String,
        at: [f64; 2],
        #[serde(default)]
        tag: String,
        /// Pin names that replace the library's (a receiver module whose outputs are `M1`, `E1`).
        /// When given, the symbol is a further, not the main, function of the device.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pins: Vec<String>,
        /// For a PLC channel symbol: the channel it draws, type and number (`AI 0`, `DI 3`).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        channel: String,
        /// For a PLC channel symbol: the signal text.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        signal: String,
        /// Pins of the placed symbol that may stay unconnected (spare contacts); the design
        /// checks do not report them as open.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        optional_pins: Vec<String>,
        /// Groups of pins (by name) that hand a potential on to each other without joining their
        /// nets: the rows of a distribution block, where one feed has several outlets. The
        /// potential of the feed reaches the outlets; the netlist keeps them apart.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pass: Vec<Vec<String>>,
    },
    /// A potential feed. `down` draws it upside down (pin at the top); `pe` uses the earth feed.
    Feed {
        page: String,
        #[serde(default)]
        id: String,
        potential: String,
        at: [f64; 2],
        #[serde(default)]
        down: bool,
        #[serde(default)]
        pe: bool,
    },
    /// A terminal of `strip` named `name`.
    Terminal {
        page: String,
        #[serde(default)]
        id: String,
        strip: String,
        name: String,
        /// `terminal`, `terminal_pe` or `terminal_n`.
        #[serde(default = "default_terminal")]
        symbol: String,
        at: [f64; 2],
        /// Order number of the Phoenix Contact block this terminal is made of, where it differs
        /// from the strip's (a larger cable needs a larger block).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    Junction {
        page: String,
        id: String,
        at: [f64; 2],
    },
    /// An interruption point called `name` with its pin at `at`: every point of that name is one
    /// electrical node and none of them is a source (unlike a feed). `leaves_down` turns it so the
    /// wire leaves downward (the start of a rung); otherwise the wire arrives from above.
    Interruption {
        page: String,
        #[serde(default)]
        id: String,
        name: String,
        at: [f64; 2],
        #[serde(default)]
        leaves_down: bool,
    },
    /// A text on the page at `at`, with project properties on the text (the crane checks read
    /// `crane.guide`, `crane.column_titles` and `crane.explanation` from them).
    Text {
        page: String,
        #[serde(default)]
        id: String,
        text: String,
        at: [f64; 2],
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        properties: std::collections::BTreeMap<String, novo_core::Value>,
    },
    /// A channel symbol of the PLC card `card` (`DI 3`): the pin 0 is at `at`, turned by
    /// `rotation` degrees. The wire to the signal is an ordinary wire of `wiring.toml`.
    Channel {
        page: String,
        #[serde(default)]
        id: String,
        card: String,
        channel: String,
        symbol: String,
        at: [f64; 2],
        #[serde(default)]
        rotation: u16,
        /// The signal text of the channel (the I/O list's name for it); empty takes the name of
        /// what is wired to it.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        signal: String,
        /// The page shows the signal's name with the channel's address beside the box.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        labelled: bool,
    },
}

fn default_terminal() -> String {
    "terminal".into()
}

impl Element {
    pub fn page(&self) -> &str {
        match self {
            Element::Symbol { page, .. }
            | Element::Feed { page, .. }
            | Element::Terminal { page, .. }
            | Element::Junction { page, .. }
            | Element::Interruption { page, .. }
            | Element::Text { page, .. }
            | Element::Channel { page, .. } => page,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Element::Symbol { id, .. }
            | Element::Feed { id, .. }
            | Element::Terminal { id, .. }
            | Element::Junction { id, .. }
            | Element::Interruption { id, .. }
            | Element::Text { id, .. }
            | Element::Channel { id, .. } => id,
        }
    }
}

/// A control rung: a column of two-pin elements hanging from a potential feed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rung {
    pub page: String,
    /// The potential the rung hangs from, or (with `from_interruption`) the interruption point.
    pub from: String,
    /// Start the rung at an interruption point of that name instead of a potential feed.
    #[serde(default)]
    pub from_interruption: bool,
    pub x: f64,
    pub to: String,
    #[serde(rename = "item")]
    pub items: Vec<RungItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RungItem {
    /// One two-pin symbol in series.
    Series { symbol: String, tag: String },
    /// A start button in parallel with the holding contact of `contactor`.
    Hold {
        symbol: String,
        tag: String,
        contactor: String,
    },
    /// Two symbols in parallel.
    Either {
        a_symbol: String,
        a_tag: String,
        b_symbol: String,
        b_tag: String,
    },
}

/// A named recipe block with its parameters (a supply page, a motor feeder).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    /// The incoming supply page: terminals, main switch, control breaker and 24 V supply.
    Supply {
        page: String,
        strip: String,
        mm2: f64,
        /// The section (`+CAB2`) the supply sits in; the example's own cabinet when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<String>,
        /// Rating in A of the main switch behind the terminals. When given, the supply terminals
        /// are the block that holds the cable and this current (`novo_parts::pick_terminal`),
        /// not the strip's standard block.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        protection_a: Option<f64>,
        /// How many cables run in parallel to carry the supply (the page draws one line for all of
        /// them: `mm2` is the cross-section of one cable, the cable's and the phase wires'
        /// `parallel` property and the description state the count; the length stays that of one run). Absent for a single cable; `0` means busbar trunking (no cable cores,
        /// the wires carry no cross-section).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parallel: Option<u32>,
    },
    /// A direct-on-line motor feeder in a column of a page: motor protection breaker `Q{n}`,
    /// contactor `K{n}`, motor terminals `{n}U..{n}PE` on `strip`, the motor `M{n}` in the field and
    /// its 4 core cable `{plant}-W{n}`.
    Dol {
        page: String,
        strip: String,
        /// Device number: `Q{n}`, `K{n}`, `M{n}`.
        n: u32,
        /// Left edge of the column on the sheet, mm.
        x: f64,
        /// What the motor drives (`Pump 1`).
        what: String,
        kw: f64,
        /// Motor cable length, m.
        cable_m: f64,
        /// Cross-section of the power wires and the motor cable, mm2; 1.5 when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mm2: Option<f64>,
        /// The section (`+CAB2`) the feeder sits in; the example's own cabinet when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<String>,
        /// The field location of the motor (`+FLD`); defaults to `+FLD`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        /// Page for the feeder's start release relay `K{n}8`: with it the feeder has a start button
        /// `S{100+n}` and takes it only after the button has been up, so a button kept pressed or
        /// stuck starts nothing after a trip or a lost supply.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        release_page: Option<String>,
        /// Left edge of the release relay's column on that page, mm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        release_x: Option<f64>,
    },
}

impl Block {
    /// The page the block is drawn on.
    pub fn page(&self) -> &str {
        match self {
            Block::Supply { page, .. } | Block::Dol { page, .. } => page,
        }
    }
    /// The terminal strip the block uses.
    pub fn strip(&self) -> &str {
        match self {
            Block::Supply { strip, .. } | Block::Dol { strip, .. } => strip,
        }
    }
}

/// `wiring.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WiringFile {
    #[serde(default, rename = "wire")]
    pub wires: Vec<WireSpec>,
    #[serde(default, rename = "cable")]
    pub cables: Vec<CableSpec>,
}

/// A wire between two ends, `id:pin` for a pin (the pin by name, or `#0` for the first) and `id`
/// alone for a junction. Wires are drawn in the order listed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireSpec {
    pub page: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub mm2: Option<f64>,
    /// Corners the wire runs through, mm.
    #[serde(default)]
    pub via: Vec<[f64; 2]>,
    /// The cable this wire is a core of, in the order the wires are listed.
    #[serde(default)]
    pub cable: Option<String>,
    /// The potential this wire defines on its net (a name from `[[potential]]`): the output of a
    /// device that makes a voltage of its own, such as a brake rectifier.
    #[serde(default)]
    pub potential: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableSpec {
    pub tag: String,
    pub cores: Vec<String>,
    pub mm2: f64,
    pub length_m: f64,
    pub description: String,
    /// Cores that are the cable's screen, by core name.
    #[serde(default)]
    pub shields: Vec<String>,
}

/// `cabinet.toml`: the intent. The enclosure is not typed; it is the smallest listed size that holds
/// the placed parts with the headroom below (`novo_layout::sizing::recommend`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CabinetFile {
    /// Share of the plate kept free for later additions (0.2 is 20 %).
    #[serde(default = "default_free_space")]
    pub free_space: f64,
    /// Share of the plate the ducts take.
    #[serde(default = "default_duct")]
    pub duct_allowance: f64,
    /// Highest ambient outside the enclosure, degrees C.
    #[serde(default = "default_ambient")]
    pub ambient_max_c: f64,
    #[serde(default = "default_inside")]
    pub inside_max_c: f64,
    /// Distance in front of the cabinet kept free, mm.
    #[serde(default = "default_front")]
    pub front_clearance_mm: f64,
    /// Why the cabinet gate's warnings stay: shown on the scorecard cell beside the numbers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Give the enclosure one named entry per cable that leaves it, proposed from the cables'
    /// diameters and assigned (the Entries tab's Propose and Assign), when `entry` lists none.
    #[serde(default)]
    pub auto_entries: bool,
    /// Named cable entries (glands and holes), placed on the plate edge once the size is derived.
    #[serde(default, rename = "entry", skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<EntrySpec>,
    /// The first section's enclosure chosen by name from the standard sizes (an own choice);
    /// empty means the smallest size that fits.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub size: String,
    /// With `size`: keep the chosen size even when it is too small for the parts. The parts that
    /// do not fit stay unplaced and the build reports it, instead of refusing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_small: bool,
    /// Prefer a size in which every wire runs in the ducts (a cabinet written by a generator).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ducted_only: bool,
    /// The sections after the first (`+CAB2`, `+CAB3`, ...) of a cabinet that is several bays
    /// bolted together. Each is its own enclosure, sized and placed on its own parts; the first
    /// section is the example's `cabinet` and takes the settings above.
    #[serde(default, rename = "section", skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<SectionSpec>,
}

/// One more section (bay) of a multi-section cabinet. Parts belong to it by the location of their
/// tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionSpec {
    /// The section's location (`+CAB2`).
    pub location: String,
    /// A separate enclosure elsewhere (a remote I/O box), not bolted to the others.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standalone: bool,
    /// What the section holds, for the description of its structure.
    #[serde(default)]
    pub description: String,
    /// Share of the plate kept free; the cabinet's own value when absent.
    #[serde(default)]
    pub free_space: Option<f64>,
    /// Gives the section one named entry per cable that reaches it.
    #[serde(default)]
    pub auto_entries: bool,
    #[serde(default, rename = "entry", skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<EntrySpec>,
    /// A main busbar across the section's plate, rated in amperes (copper bars, one per phase).
    /// Sections that name one share the bar: it is the inter-section busbar.
    #[serde(default)]
    pub busbar_a: Option<f64>,
    /// The section's enclosure chosen by name from the standard sizes; empty means the smallest
    /// size that fits.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub size: String,
}

/// One cable entry of the enclosure. Its position is a share along the wall, so it follows the
/// derived plate size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntrySpec {
    /// The entry's name (`e1`); stored as the structure property `entry.<name>`.
    pub name: String,
    /// bottom, top, left, right, roof or floor.
    pub wall: String,
    /// Position along the wall, 0.0 (left or top end) to 1.0.
    pub along: f64,
    /// A gland name (`M32`) or `hole D` for a plain hole of D mm.
    pub size: String,
    /// Order number of the gland, for the parts list.
    #[serde(default)]
    pub part: Option<String>,
    /// An EMC gland with 360 degree contact to the cable screen.
    #[serde(default)]
    pub shield: bool,
    /// Cable tags this entry takes; empty lets the assignment choose.
    #[serde(default)]
    pub cables: Vec<String>,
}

impl EntrySpec {
    /// The property text of the entry for a plate of `width` x `height` mm (the form
    /// `novo_layout::entries::Entry::parse` reads).
    pub fn text(&self, width: f64, height: f64) -> String {
        let a = self.along.clamp(0.0, 1.0);
        let (x, y) = match self.wall.as_str() {
            "top" | "roof" => (a * width, 0.0),
            "left" => (0.0, a * height),
            "right" => (width, a * height),
            _ => (a * width, height),
        };
        let mut t = format!("{} {:.0} {:.0} {}", self.wall, x, y, self.size);
        if let Some(p) = &self.part {
            t += &format!(" part {p}");
        }
        if self.shield {
            t += " shield";
        }
        if !self.cables.is_empty() {
            t += &format!(" cables {}", self.cables.join(","));
        }
        t
    }
}

fn default_free_space() -> f64 {
    0.2
}
fn default_duct() -> f64 {
    0.2
}
fn default_ambient() -> f64 {
    35.0
}
fn default_inside() -> f64 {
    40.0
}
fn default_front() -> f64 {
    1000.0
}

impl Default for CabinetFile {
    fn default() -> Self {
        CabinetFile {
            free_space: default_free_space(),
            duct_allowance: default_duct(),
            ambient_max_c: default_ambient(),
            inside_max_c: default_inside(),
            front_clearance_mm: default_front(),
            note: String::new(),
            auto_entries: false,
            entries: Vec::new(),
            size: String::new(),
            allow_small: false,
            ducted_only: false,
            sections: Vec::new(),
        }
    }
}

/// The five file texts of a spec, as read from a folder or embedded in the program.
#[derive(Debug, Clone, Copy)]
pub struct SpecSources<'a> {
    pub example: &'a str,
    pub devices: &'a str,
    pub drawing: &'a str,
    pub wiring: &'a str,
    pub cabinet: &'a str,
}

/// A parsed spec.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub example: ExampleFile,
    pub devices: DevicesFile,
    pub drawing: DrawingFile,
    pub wiring: WiringFile,
    pub cabinet: CabinetFile,
}

fn parse<T: for<'de> Deserialize<'de>>(file: &'static str, text: &str) -> Result<T, SpecError> {
    toml::from_str(text).map_err(|e| SpecError {
        file,
        message: e.to_string().trim().to_owned(),
    })
}

impl Spec {
    /// Parses the five files. Unknown keys are errors, and so is a schema version this build does
    /// not read.
    pub fn parse(src: &SpecSources<'_>) -> Result<Spec, SpecError> {
        let example: ExampleFile = parse("example.toml", src.example)?;
        if example.schema != SCHEMA {
            return Err(SpecError {
                file: "example.toml",
                message: format!(
                    "schema {} is not readable here (this build reads schema {SCHEMA})",
                    example.schema
                ),
            });
        }
        Ok(Spec {
            example,
            devices: parse("devices.toml", src.devices)?,
            drawing: parse("drawing.toml", src.drawing)?,
            wiring: parse("wiring.toml", src.wiring)?,
            cabinet: parse("cabinet.toml", src.cabinet)?,
        })
    }

    /// Reads a spec folder (`examples/door`). A missing `cabinet.toml`, `wiring.toml`,
    /// `drawing.toml` or `devices.toml` is an error: a skeleton has all of them.
    pub fn load(dir: &Path) -> Result<Spec, SpecError> {
        let read = |file: &'static str| {
            std::fs::read_to_string(dir.join(file)).map_err(|e| SpecError {
                file,
                message: format!("cannot read {}: {e}", dir.join(file).display()),
            })
        };
        let (example, devices, drawing, wiring, cabinet) = (
            read("example.toml")?,
            read("devices.toml")?,
            read("drawing.toml")?,
            read("wiring.toml")?,
            read("cabinet.toml")?,
        );
        Spec::parse(&SpecSources {
            example: &example,
            devices: &devices,
            drawing: &drawing,
            wiring: &wiring,
            cabinet: &cabinet,
        })
    }
}

/// The files `kopercad-cli example new <id>` writes: a spec that parses, validates and builds an
/// empty project with one page.
pub fn skeleton(id: &str) -> Vec<(&'static str, String)> {
    let plant: String = id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(3)
        .collect::<String>()
        .to_uppercase();
    let plant = if plant.is_empty() {
        "EXA".into()
    } else {
        plant
    };
    vec![
        (
            "example.toml",
            format!(
                "schema = {SCHEMA}\nid = \"{id}\"\nname = \"{id} (example)\"\n\
                 description = \"What this example shows. Illustration only: sizes and ratings are planning values.\"\n\
                 plant = \"={plant}\"\ncabinet = \"+CAB\"\nsupply_v = 400.0\nshort_circuit_ka = 10.0\n\
                 default_mm2 = 0.75\n\n\
                 [[potential]]\nname = \"L1\"\nkind = \"line\"\n\n\
                 [[potential]]\nname = \"PE\"\nkind = \"protective_earth\"\n\n\
                 [[page]]\nname = \"1\"\ntitle = \"First page\"\nstructure = \"={plant}+CAB\"\n"
            ),
        ),
        (
            "devices.toml",
            "# [[article]] generic planning articles (generic = true, with a reason);\n\
             # [[device]] description, props and the article of each device tag.\n"
                .into(),
        ),
        (
            "drawing.toml",
            "# [[element]] symbols, feeds, terminals and junctions by page and position;\n\
             # [[rung]] control rungs; [[block]] recipe blocks.\n"
                .into(),
        ),
        (
            "wiring.toml",
            "# [[wire]] page, from = \"id:pin\", to = \"id:pin\", mm2; [[cable]] tag, cores, mm2, length_m.\n"
                .into(),
        ),
        (
            "cabinet.toml",
            "# The enclosure size is computed from the parts. Defaults: 20 % free plate, 20 % ducts.\n\
             free_space = 0.2\nduct_allowance = 0.2\n"
                .into(),
        ),
        (
            "README.md",
            format!(
                "# {id}\n\nWhat it shows, who it is for, where to find it in the app (Start centre, \
                 gallery), and the honest limits.\n"
            ),
        ),
    ]
}

/// Specs shipped inside the program (the files of `examples/<id>/`, embedded at build time).
pub mod embedded {
    use super::{Spec, SpecSources};

    /// The roller door example.
    pub fn roller_door() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/roller-door/example.toml"),
            devices: include_str!("../../../examples/roller-door/devices.toml"),
            drawing: include_str!("../../../examples/roller-door/drawing.toml"),
            wiring: include_str!("../../../examples/roller-door/wiring.toml"),
            cabinet: include_str!("../../../examples/roller-door/cabinet.toml"),
        })
        .expect("the embedded roller door spec parses (checked by a test)")
    }

    /// The live demo example: a clean one-sheet motor starter for the live view.
    pub fn motor_starter_live() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/motor-starter-live/example.toml"),
            devices: include_str!("../../../examples/motor-starter-live/devices.toml"),
            drawing: include_str!("../../../examples/motor-starter-live/drawing.toml"),
            wiring: include_str!("../../../examples/motor-starter-live/wiring.toml"),
            cabinet: include_str!("../../../examples/motor-starter-live/cabinet.toml"),
        })
        .expect("the embedded live demo spec parses (checked by a test)")
    }

    /// The safety machine example: a two-channel emergency stop on a safety relay.
    pub fn estop_machine() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/estop-machine/example.toml"),
            devices: include_str!("../../../examples/estop-machine/devices.toml"),
            drawing: include_str!("../../../examples/estop-machine/drawing.toml"),
            wiring: include_str!("../../../examples/estop-machine/wiring.toml"),
            cabinet: include_str!("../../../examples/estop-machine/cabinet.toml"),
        })
        .expect("the embedded safety machine spec parses (checked by a test)")
    }

    /// The basic hoist example.
    pub fn hoist_basic() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/hoist-basic/example.toml"),
            devices: include_str!("../../../examples/hoist-basic/devices.toml"),
            drawing: include_str!("../../../examples/hoist-basic/drawing.toml"),
            wiring: include_str!("../../../examples/hoist-basic/wiring.toml"),
            cabinet: include_str!("../../../examples/hoist-basic/cabinet.toml"),
        })
        .expect("the embedded hoist spec parses (checked by a test)")
    }

    /// The pump station example.
    pub fn pump_station() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/pump-station/example.toml"),
            devices: include_str!("../../../examples/pump-station/devices.toml"),
            drawing: include_str!("../../../examples/pump-station/drawing.toml"),
            wiring: include_str!("../../../examples/pump-station/wiring.toml"),
            cabinet: include_str!("../../../examples/pump-station/cabinet.toml"),
        })
        .expect("the embedded pump station spec parses (checked by a test)")
    }

    /// The site cabinet example: seven sections, 36 motors.
    pub fn site_plant() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/site-plant/example.toml"),
            devices: include_str!("../../../examples/site-plant/devices.toml"),
            drawing: include_str!("../../../examples/site-plant/drawing.toml"),
            wiring: include_str!("../../../examples/site-plant/wiring.toml"),
            cabinet: include_str!("../../../examples/site-plant/cabinet.toml"),
        })
        .expect("the embedded site cabinet spec parses (checked by a test)")
    }

    /// The process site example: eleven sections, 51 motors, PLC, safety relays, 24 on drives.
    pub fn process_site() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/process-site/example.toml"),
            devices: include_str!("../../../examples/process-site/devices.toml"),
            drawing: include_str!("../../../examples/process-site/drawing.toml"),
            wiring: include_str!("../../../examples/process-site/wiring.toml"),
            cabinet: include_str!("../../../examples/process-site/cabinet.toml"),
        })
        .expect("the embedded process site spec parses (checked by a test)")
    }

    /// The conveyor line example.
    pub fn conveyor_line() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/conveyor-line/example.toml"),
            devices: include_str!("../../../examples/conveyor-line/devices.toml"),
            drawing: include_str!("../../../examples/conveyor-line/drawing.toml"),
            wiring: include_str!("../../../examples/conveyor-line/wiring.toml"),
            cabinet: include_str!("../../../examples/conveyor-line/cabinet.toml"),
        })
        .expect("the embedded conveyor line spec parses (checked by a test)")
    }

    /// The bottle filling line example.
    pub fn bottle_filling_line() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/bottle-filling-line/example.toml"),
            devices: include_str!("../../../examples/bottle-filling-line/devices.toml"),
            drawing: include_str!("../../../examples/bottle-filling-line/drawing.toml"),
            wiring: include_str!("../../../examples/bottle-filling-line/wiring.toml"),
            cabinet: include_str!("../../../examples/bottle-filling-line/cabinet.toml"),
        })
        .expect("the embedded bottle filling line spec parses (checked by a test)")
    }

    /// The PLC cabinet example.
    pub fn plc_cabinet() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/plc-cabinet/example.toml"),
            devices: include_str!("../../../examples/plc-cabinet/devices.toml"),
            drawing: include_str!("../../../examples/plc-cabinet/drawing.toml"),
            wiring: include_str!("../../../examples/plc-cabinet/wiring.toml"),
            cabinet: include_str!("../../../examples/plc-cabinet/cabinet.toml"),
        })
        .expect("the embedded PLC cabinet spec parses (checked by a test)")
    }

    /// The motor control centre example.
    pub fn motor_control_centre() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/motor-control-centre/example.toml"),
            devices: include_str!("../../../examples/motor-control-centre/devices.toml"),
            drawing: include_str!("../../../examples/motor-control-centre/drawing.toml"),
            wiring: include_str!("../../../examples/motor-control-centre/wiring.toml"),
            cabinet: include_str!("../../../examples/motor-control-centre/cabinet.toml"),
        })
        .expect("the embedded motor control centre spec parses (checked by a test)")
    }

    /// The EMC example.
    pub fn emc() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/emc/example.toml"),
            devices: include_str!("../../../examples/emc/devices.toml"),
            drawing: include_str!("../../../examples/emc/drawing.toml"),
            wiring: include_str!("../../../examples/emc/wiring.toml"),
            cabinet: include_str!("../../../examples/emc/cabinet.toml"),
        })
        .expect("the embedded EMC spec parses (checked by a test)")
    }

    /// The ventilation unit example.
    pub fn ventilation_unit() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/ventilation-unit/example.toml"),
            devices: include_str!("../../../examples/ventilation-unit/devices.toml"),
            drawing: include_str!("../../../examples/ventilation-unit/drawing.toml"),
            wiring: include_str!("../../../examples/ventilation-unit/wiring.toml"),
            cabinet: include_str!("../../../examples/ventilation-unit/cabinet.toml"),
        })
        .expect("the embedded ventilation unit spec parses (checked by a test)")
    }

    /// The water treatment plant example.
    pub fn water_treatment_plant() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/water-treatment-plant/example.toml"),
            devices: include_str!("../../../examples/water-treatment-plant/devices.toml"),
            drawing: include_str!("../../../examples/water-treatment-plant/drawing.toml"),
            wiring: include_str!("../../../examples/water-treatment-plant/wiring.toml"),
            cabinet: include_str!("../../../examples/water-treatment-plant/cabinet.toml"),
        })
        .expect("the embedded water treatment plant spec parses (checked by a test)")
    }

    /// The production hall MCC example.
    pub fn production_hall_mcc() -> Spec {
        Spec::parse(&SpecSources {
            example: include_str!("../../../examples/production-hall-mcc/example.toml"),
            devices: include_str!("../../../examples/production-hall-mcc/devices.toml"),
            drawing: include_str!("../../../examples/production-hall-mcc/drawing.toml"),
            wiring: include_str!("../../../examples/production-hall-mcc/wiring.toml"),
            cabinet: include_str!("../../../examples/production-hall-mcc/cabinet.toml"),
        })
        .expect("the embedded production hall MCC spec parses (checked by a test)")
    }
}
