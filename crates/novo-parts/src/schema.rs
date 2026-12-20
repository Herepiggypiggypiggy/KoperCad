//! Catalog schema version 2: the structured part data that sizing, routing,
//! ordering and the 3D view read (design: `docs/PARTS-LIBRARY-DESIGN.md`
//! section 5).
//!
//! Every field is optional and defaults to "unknown". Unknown stays unknown:
//! nothing here fills in a guess, so a report can list exactly what is missing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Classification codes only. The texts come from the ETIM model file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Classification {
    /// ETIM class, `EC000897`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etim: Option<String>,
    /// ECLASS code, `27-14-11-01`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eclass: Option<String>,
}

impl Classification {
    pub fn is_empty(&self) -> bool {
        self.etim.is_none() && self.eclass.is_none()
    }
}

/// How a conductor is connected at a terminal of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Screw,
    PushIn,
    Spring,
    Screwless,
    Lug,
    Pin,
    Faston,
    SolderPin,
    #[default]
    #[serde(other)]
    Unknown,
}

/// What the maker says about a ferrule on the conductor of a connection point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FerruleRule {
    /// The conductor must have a ferrule (fine-stranded wire in a push-in
    /// point, say).
    Required,
    /// A ferrule is allowed but not needed.
    Optional,
    /// A ferrule must not be used.
    Forbidden,
}

/// Side of the part a terminal faces when it is mounted in its normal
/// position (rail up, plate behind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
    Front,
    #[default]
    #[serde(other)]
    Unknown,
}

/// One connection point of a part.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PartTerminal {
    /// Marking on the part: `1`, `A1`, `13`.
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: ConnectionKind,
    /// Smallest and largest conductor cross-section in mm².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_mm2: Option<(f64, f64)>,
    /// Whether the maker wants a ferrule on the conductor. `None` when the
    /// data does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferrule: Option<FerruleRule>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub side: Side,
    /// Position of the entry point in the part's own frame in mm (origin at
    /// the back-left-bottom corner of the outline). Unknown until the part's
    /// geometry has been read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_mm: Option<[f64; 3]>,
    /// Number of conductors the terminal takes at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_wires: Option<u8>,
    /// Conductor range in AWG (smallest and largest cross-section as AWG
    /// numbers, as the maker prints them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awg: Option<(f64, f64)>,
    /// Length of insulation to strip, in mm, as the maker states it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_mm: Option<f64>,
    /// Smallest and largest tightening torque in N·m (screw terminals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torque_nm: Option<(f64, f64)>,
    /// Where the maker's file puts the entry point, in the maker's own frame
    /// in mm, exactly as written. Which corner of the part it is measured
    /// from is not known, so nothing routes to it; `position_mm` stays empty
    /// until the frame is confirmed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker_position_mm: Option<[f64; 3]>,
    /// The direction the conductor enters, as the maker's file gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<[f64; 3]>,
    /// Attributes of the maker's file that have no field here (screwdriver,
    /// twin sleeve), kept as written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

/// One drilled or tapped hole in the mounting plate for a part, from the
/// maker's construction data.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DrillHole {
    /// Position in mm in the maker's frame, as written. The reference point
    /// the maker measures from is not stated in every file.
    pub x_mm: f64,
    pub y_mm: f64,
    /// Drill diameter in mm; unknown when the file gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    /// What the maker calls the hole (`drill`, `thread M5`), as written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// The hole repeated at a fixed spacing: total count including this
    /// hole, and the step in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<DrillRepeat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrillRepeat {
    pub count: u32,
    pub dx_mm: f64,
    pub dy_mm: f64,
}

impl DrillHole {
    /// Every hole this entry stands for: the hole itself and its repeats.
    pub fn positions(&self) -> Vec<[f64; 2]> {
        let n = self.repeat.map_or(1, |r| r.count.clamp(1, 1000));
        (0..n)
            .map(|i| {
                let (dx, dy) = self.repeat.map_or((0.0, 0.0), |r| (r.dx_mm, r.dy_mm));
                [self.x_mm + f64::from(i) * dx, self.y_mm + f64::from(i) * dy]
            })
            .collect()
    }
}

/// A part that goes with another (end plate, jumper, marker).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Accessory {
    pub part: PartRef,
    /// How many per part; unknown when the file says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    /// Where it sits relative to the part in mm, when the maker gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_mm: Option<[f64; 3]>,
}

/// Where the part stands in its maker's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    Active,
    PhasingOut,
    Discontinued,
    /// The maker's data says nothing.
    #[default]
    #[serde(other)]
    Unknown,
}

/// A catalog price. The price is the maker's list price as imported, not an
/// offer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub amount: f64,
    /// ISO 4217 code, `EUR`.
    pub currency: String,
    /// Quantity the price is for (price per 100 pieces is `100`).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub per: u32,
    /// Date of the price list, `2026-10-15`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// What the quantity counts when it is not pieces: `m` for a cable
    /// priced per 1000 m, `pair`, `kg`. Empty means pieces.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
}

impl Price {
    /// A price for `per` pieces.
    pub fn new(
        amount: f64,
        currency: impl Into<String>,
        per: u32,
        date: impl Into<String>,
    ) -> Self {
        Self {
            amount,
            currency: currency.into(),
            per: per.max(1),
            date: date.into(),
            unit: String::new(),
        }
    }

    /// Price of a single piece, or of a single metre (or other unit) when
    /// the price is not for pieces.
    pub fn each(&self) -> f64 {
        self.amount / f64::from(self.per.max(1))
    }

    /// What the amount is for, as shown after it: empty for one piece,
    /// `per 100`, `per m`, `per 1000 m`.
    pub fn per_label(&self) -> String {
        match (self.per > 1, self.unit.is_empty()) {
            (false, true) => String::new(),
            (true, true) => format!("per {}", self.per),
            (false, false) => format!("per {}", self.unit),
            (true, false) => format!("per {} {}", self.per, self.unit),
        }
    }
}

/// Another part, by maker and order number.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PartRef {
    pub manufacturer: String,
    pub order_number: String,
}

/// What kind of local file an [`Asset`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Step,
    Dxf2d,
    Mesh,
    Datasheet,
    Image,
    #[default]
    #[serde(other)]
    Other,
}

/// A file kept in the user's local library (never shipped, never shared).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Asset {
    pub kind: AssetKind,
    /// Path relative to the library root, `Sources/wago/2002-1201.stp`.
    pub path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
}

/// Where a part came from. Anything not `authored` is excluded from export
/// bundles by the caller.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Provenance {
    /// `authored`, `import:bmecat`, `import:csv`, `import:step`, `import:edz`.
    pub source: String,
    /// File the data was read from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Import date, `2026-10-15`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub imported: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence_note: String,
}

impl Provenance {
    /// Whether the part may go into a shared bundle (we wrote it ourselves).
    pub fn redistributable(&self) -> bool {
        self.source == "authored"
    }
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn one() -> u32 {
    1
}

fn is_one(value: &u32) -> bool {
    *value == 1
}

/// Where a numeric value in a part's `data` came from. A key without an
/// entry in `CatalogPart::sources` has an unknown source, and calculations
/// show it as such.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSource {
    /// Read from the maker's datasheet or catalog file.
    MakerDatasheet,
    /// Typed in by a person.
    Typed,
    /// Estimated by KoperCAD or the user; not from the maker.
    Estimated,
    #[default]
    #[serde(other)]
    Unknown,
}

/// One point of a protective device's let-through table at a prospective
/// short-circuit current.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LetThroughPoint {
    /// Prospective short-circuit current in kA.
    pub ik_ka: f64,
    /// Let-through energy in A²s.
    pub i2t_a2s: f64,
    /// Peak let-through current in kA.
    pub ip_ka: f64,
}

/// Stable `data` keys for protection and cable engineering (read by the
/// calculation and coordination code). Values are SI units as the suffix
/// says; text keys are noted. Missing key means unknown.
pub mod eng {
    // Protective devices
    pub const RATED_CURRENT_A: &str = "rated_current_a";
    pub const ICU_KA: &str = "breaking_capacity_icu_ka";
    pub const ICS_KA: &str = "breaking_capacity_ics_ka";
    pub const BREAKING_TEST_VOLTAGE_V: &str = "breaking_test_voltage_v";
    /// Text: `B`, `C`, `D`, `K`, `Z` or a maker curve id.
    pub const TRIP_CURVE: &str = "trip_curve";
    pub const MAGNETIC_TRIP_LOW_X_IN: &str = "magnetic_trip_low_x_in";
    pub const MAGNETIC_TRIP_HIGH_X_IN: &str = "magnetic_trip_high_x_in";
    pub const IR_MIN_A: &str = "ir_min_a";
    pub const IR_MAX_A: &str = "ir_max_a";
    pub const ISD_MIN_A: &str = "isd_min_a";
    pub const ISD_MAX_A: &str = "isd_max_a";
    pub const II_MIN_A: &str = "ii_min_a";
    pub const II_MAX_A: &str = "ii_max_a";
    /// Text: `gG`, `aM`, `gR`.
    pub const FUSE_CLASS: &str = "fuse_class";
    pub const POLES: &str = "poles";
    pub const SCCR_KA: &str = "sccr_ka";
    /// Text: the max upstream fuse class of a tested SCCR combination.
    pub const SCCR_UPSTREAM_FUSE_CLASS: &str = "sccr_upstream_fuse_class";
    pub const POWER_LOSS_W: &str = "power_loss_w";
    /// Text on the downstream device: `NSX100=T; NG125=6.0` (upstream type =
    /// selectivity limit in kA, or `T` for total). The maker's table, read by
    /// `novo_checks::protection::pairs`.
    pub const SELECTIVITY_PAIRS: &str = "selectivity_pairs";
    /// Text on the downstream device, same shape: back-up (cascading) limit.
    pub const BACKUP_PAIRS: &str = "backup_pairs";
    /// Text on a contactor or starter: `3RV2021=2@50; NSX100=1` (protective
    /// device = coordination type, `@` tested kA).
    pub const COORDINATION_PAIRS: &str = "coordination_pairs";
    /// Text: the type designation the pair tables know the device by.
    pub const TYPE_DESIGNATION: &str = "type_designation";
    // Contactors
    pub const AC3_CURRENT_A: &str = "ac3_current_a";
    pub const AC1_CURRENT_A: &str = "ac1_current_a";
    pub const MAX_SCPD_TYPE1_A: &str = "max_scpd_type1_a";
    pub const MAX_SCPD_TYPE2_A: &str = "max_scpd_type2_a";
    pub const COIL_VOLTAGE_V: &str = "coil_voltage_v";
    // Overload relays
    pub const SETTING_MIN_A: &str = "setting_min_a";
    pub const SETTING_MAX_A: &str = "setting_max_a";
    /// Text: `10A`, `10`, `20`, `30`.
    pub const TRIP_CLASS: &str = "trip_class";
    // Motors
    pub const RATED_POWER_KW: &str = "rated_power_kw";
    pub const EFFICIENCY: &str = "efficiency";
    pub const COS_PHI: &str = "cos_phi";
    /// Ia / In.
    pub const LOCKED_ROTOR_RATIO: &str = "locked_rotor_ratio";
    /// Text: `dol`, `star_delta`, `soft_starter`, `vfd`.
    pub const STARTING_METHOD: &str = "starting_method";
    // Cables and wires
    pub const SECTION_MM2: &str = "section_mm2";
    /// Text: `cu`, `al`.
    pub const CONDUCTOR_MATERIAL: &str = "conductor_material";
    /// Text: `pvc`, `xlpe`, `epr`, `halogen_free`.
    pub const INSULATION: &str = "insulation";
    pub const CORE_COUNT: &str = "core_count";
    pub const R20_OHM_PER_KM: &str = "r20_ohm_per_km";
    pub const X_OHM_PER_KM: &str = "x_ohm_per_km";
    pub const MAX_TEMP_C: &str = "max_temp_c";
    pub const OUTER_DIAMETER_MM: &str = "outer_diameter_mm";
    // Terminals, busbars, distribution blocks use RATED_CURRENT_A and SCCR_KA.
    // Transformers, UPS, power supplies
    pub const SN_KVA: &str = "sn_kva";
    pub const UK_PERCENT: &str = "uk_percent";
    pub const PK_W: &str = "pk_w";
    /// Text: `Dyn11`.
    pub const VECTOR_GROUP: &str = "vector_group";
}
