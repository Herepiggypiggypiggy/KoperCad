//! The site: supply, areas, machine instances and links between their ports.
//!
//! Modules and ports are named by plain strings here. The descriptor schema and the
//! matcher (`interface`, `matcher`) decide whether two ports *fit*; this model only
//! records what the user placed and linked, and refuses what is structurally
//! impossible (a port that does not exist, a power output wired to a signal input).

use std::collections::BTreeMap;
use std::fmt;

use novo_core::AnyId;
use serde::{Deserialize, Serialize};

use super::regen::Ownership;
use super::safety::SafetyModel;

/// How well a number is known. Every site number says so (decision 10 of the plan:
/// no real supply data yet, typical values are labelled).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Typed in by the engineer from a source they hold (nameplate, utility letter).
    Entered,
    /// Computed by an engine from entered data.
    Computed,
    /// A planning default; replace it with real data.
    Typical,
    /// A guess to be confirmed.
    Estimate,
}

impl Basis {
    /// True for values that are not backed by data the engineer entered or an engine computed.
    pub fn is_assumed(self) -> bool {
        matches!(self, Basis::Typical | Basis::Estimate)
    }
}

/// A number with the basis it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub basis: Basis,
}

impl Quantity {
    pub fn new(value: f64, basis: Basis) -> Self {
        Self { value, basis }
    }
    pub fn typical(value: f64) -> Self {
        Self::new(value, Basis::Typical)
    }
    pub fn entered(value: f64) -> Self {
        Self::new(value, Basis::Entered)
    }
    pub fn estimate(value: f64) -> Self {
        Self::new(value, Basis::Estimate)
    }
}

macro_rules! site_id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

site_id!(
    /// An area of the site (a room, a hall, a yard).
    AreaId
);
site_id!(
    /// A machine module placed on the site.
    InstanceId
);
site_id!(
    /// A link between two ports of two instances.
    LinkId
);

/// Why the site model refused an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiteError {
    NotFound(String),
    Invalid(String),
    InUse(String),
}

impl fmt::Display for SiteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SiteError::NotFound(s) | SiteError::Invalid(s) | SiteError::InUse(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for SiteError {}

pub type SiteResult<T> = Result<T, SiteError>;

/// Earthing system of the site supply (IEC 60364 letters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Earthing {
    #[serde(rename = "TN-S")]
    TnS,
    #[serde(rename = "TN-C-S")]
    TnCs,
    #[serde(rename = "TT")]
    Tt,
    #[serde(rename = "IT")]
    It,
}

/// The supply at the point of connection of the site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Supply {
    pub voltage_v: Quantity,
    pub phases: u8,
    pub frequency_hz: Quantity,
    pub earthing: Earthing,
    /// Prospective short-circuit current at the point of supply (kA).
    pub short_circuit_ka: Quantity,
    pub transformer_kva: Option<Quantity>,
}

impl Default for Supply {
    /// Typical values of a small industrial site on a 400 V network. All labelled
    /// `Typical`: the owner has no real supply data yet.
    fn default() -> Self {
        Self {
            voltage_v: Quantity::typical(400.0),
            phases: 3,
            frequency_hz: Quantity::typical(50.0),
            earthing: Earthing::TnS,
            short_circuit_ka: Quantity::typical(20.0),
            transformer_kva: Some(Quantity::typical(1000.0)),
        }
    }
}

/// The site-wide tag convention (IEC 81346: `=plant +location -device`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagConvention {
    /// The `=plant` code of the whole site.
    pub plant: String,
}

impl Default for TagConvention {
    fn default() -> Self {
        Self {
            plant: "SITE".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AreaKind {
    ControlRoom,
    MccRoom,
    ProcessHall,
    Yard,
    CraneBay,
    Warehouse,
    Other,
}

/// Hazardous-area classification of an area (the data is kept; the first release does not
/// design Ex equipment, it only records and checks that the area is declared).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HazardousArea {
    /// Zone, for example `1` or `2` for gas, `21` or `22` for dust.
    pub zone: String,
    pub note: String,
}

/// An axis-aligned rectangle in millimetres, `x`/`y` is the lower-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    /// True when the interiors overlap (touching edges do not count).
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
    pub fn contains(&self, inner: &Rect) -> bool {
        const EPS: f64 = 1e-6;
        inner.x >= self.x - EPS
            && inner.y >= self.y - EPS
            && inner.x + inner.w <= self.x + self.w + EPS
            && inner.y + inner.h <= self.y + self.h + EPS
    }
}

/// An area of the site. Maps to an IEC 81346 `+location` level (and so to a `novo-tree` location).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub id: AreaId,
    pub name: String,
    /// The `+LOCATION` code, unique across the site.
    pub code: String,
    pub kind: AreaKind,
    pub parent: Option<AreaId>,
    /// Outline on the site plan (mm). `None` while the plan is not drawn.
    pub outline: Option<Rect>,
    pub hazardous: Option<HazardousArea>,
}

/// What a port is. Mirrors the port kinds of plan section 2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortKind {
    PowerIn,
    PowerOut,
    SignalIn,
    SignalOut,
    Interlock,
    Safety,
    Bus,
    ProcessIn,
    ProcessOut,
}

/// What a link carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Power,
    Signal,
    Interlock,
    Safety,
    Bus,
    Process,
}

impl PortKind {
    /// The kind as a person reads it.
    pub fn word(self) -> &'static str {
        match self {
            PortKind::PowerIn => "power in",
            PortKind::PowerOut => "power out",
            PortKind::SignalIn => "signal in",
            PortKind::SignalOut => "signal out",
            PortKind::Interlock => "interlock",
            PortKind::Safety => "safety",
            PortKind::Bus => "bus",
            PortKind::ProcessIn => "process in",
            PortKind::ProcessOut => "process out",
        }
    }

    /// The link kind this port takes part in.
    pub fn link_kind(self) -> LinkKind {
        match self {
            PortKind::PowerIn | PortKind::PowerOut => LinkKind::Power,
            PortKind::SignalIn | PortKind::SignalOut => LinkKind::Signal,
            PortKind::Interlock => LinkKind::Interlock,
            PortKind::Safety => LinkKind::Safety,
            PortKind::Bus => LinkKind::Bus,
            PortKind::ProcessIn | PortKind::ProcessOut => LinkKind::Process,
        }
    }
    /// True for ports that take exactly one source (a power input has one feeder).
    pub fn single_source(self) -> bool {
        matches!(
            self,
            PortKind::PowerIn | PortKind::SignalIn | PortKind::ProcessIn
        )
    }
    fn is_output(self) -> bool {
        matches!(
            self,
            PortKind::PowerOut | PortKind::SignalOut | PortKind::ProcessOut
        )
    }
    fn is_input(self) -> bool {
        matches!(
            self,
            PortKind::PowerIn | PortKind::SignalIn | PortKind::ProcessIn
        )
    }
}

/// A port as it was when the instance was made (from the kit's descriptor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortSnapshot {
    pub id: String,
    pub kind: PortKind,
    /// Semantic role tag (`run_cmd`, `fault`, `permit_run`, ...); empty when none.
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub label: String,
}

impl PortSnapshot {
    /// The port's name as a person reads it.
    pub fn shown(&self) -> &str {
        if self.label.is_empty() {
            &self.id
        } else {
            &self.label
        }
    }
}

impl PortSnapshot {
    pub fn new(id: &str, kind: PortKind) -> Self {
        Self {
            id: id.into(),
            kind,
            role: String::new(),
            label: String::new(),
        }
    }
    pub fn role(mut self, role: &str) -> Self {
        self.role = role.into();
        self
    }
}

/// What the site keeps of the kit's descriptor, so the site opens and shows its interfaces
/// when the kit is not installed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescriptorSnapshot {
    pub module_id: String,
    /// Kit that made the machine and its version, for example `crane-kit` `0.3.0`.
    pub kit_id: String,
    pub kit_version: String,
    /// Schema version of the descriptor this snapshot came from.
    pub schema: u32,
    /// Footprint on the plan (mm), before rotation.
    pub width_mm: f64,
    pub depth_mm: f64,
    pub height_mm: f64,
    pub ports: Vec<PortSnapshot>,
    /// True when the instance is a generic stand-in for a kit that is not installed.
    #[serde(default)]
    pub stub: bool,
}

impl DescriptorSnapshot {
    pub fn port(&self, id: &str) -> Option<&PortSnapshot> {
        self.ports.iter().find(|p| p.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub x_mm: f64,
    pub y_mm: f64,
    /// 0, 90, 180 or 270.
    pub rotation_deg: u16,
}

impl Placement {
    pub fn at(x_mm: f64, y_mm: f64) -> Self {
        Self {
            x_mm,
            y_mm,
            rotation_deg: 0,
        }
    }
}

/// A machine module placed on the site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: InstanceId,
    pub name: String,
    /// Tag prefix of everything this instance generates (`-P1`, `-CV2`); unique across the site.
    pub tag_prefix: String,
    pub area: Option<AreaId>,
    pub placement: Placement,
    /// Wizard values the generator was run with.
    #[serde(default)]
    pub wizard: BTreeMap<String, String>,
    pub snapshot: DescriptorSnapshot,
    /// Project objects the generator made for this instance (so regeneration knows what it owns).
    #[serde(default)]
    pub generated: Vec<AnyId>,
    /// Whether an emergency stop must reach this machine. Defaults on; switch off only for
    /// machines with no hazardous energy (a passive tank).
    #[serde(default = "yes")]
    pub needs_estop: bool,
    /// The one board where the site's own mains comes in: its incoming supply needs no feeder.
    #[serde(default)]
    pub fed_by_mains: bool,
}

fn yes() -> bool {
    true
}

impl Instance {
    /// Footprint on the plan after rotation.
    pub fn footprint(&self) -> Rect {
        let (w, d) = (self.snapshot.width_mm, self.snapshot.depth_mm);
        let (w, h) = if self.placement.rotation_deg % 180 == 90 {
            (d, w)
        } else {
            (w, d)
        };
        Rect::new(self.placement.x_mm, self.placement.y_mm, w, h)
    }
}

/// One end of a link.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PortRef {
    pub instance: InstanceId,
    pub port: String,
}

impl PortRef {
    pub fn new(instance: InstanceId, port: &str) -> Self {
        Self {
            instance,
            port: port.into(),
        }
    }
}

/// A link between two ports. `from` is the source for directed kinds (an output, or a
/// bus master); for interlock, safety and bus links the order is only the order the user drew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: LinkId,
    pub from: PortRef,
    pub to: PortRef,
    pub kind: LinkKind,
    /// Real route length (m) once routed on the site plan.
    pub length_m: Option<Quantity>,
    /// Converter parts proposed to make two compatible ports meet (interposing relay, isolator).
    #[serde(default)]
    pub converters: Vec<String>,
    /// Cables, wires and terminals the generator made for this link.
    #[serde(default)]
    pub generated: Vec<AnyId>,
}

/// Input for `Site::add_instance`.
#[derive(Debug, Clone)]
pub struct NewInstance {
    pub name: String,
    pub tag_prefix: String,
    pub area: Option<AreaId>,
    pub placement: Placement,
    pub wizard: BTreeMap<String, String>,
    pub snapshot: DescriptorSnapshot,
}

/// Ports gained and lost when a module's descriptor changes (version skew). Shown as a
/// proposal; the site is never rewired automatically.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PortMigration {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Ports whose kind changed.
    pub changed: Vec<String>,
    /// Links that would break (they touch a removed or changed port).
    pub broken_links: Vec<LinkId>,
}

impl PortMigration {
    pub fn is_clean(&self) -> bool {
        self.removed.is_empty() && self.changed.is_empty()
    }
}

/// The key figures of the site as it was when the user kept them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub name: String,
    /// Figure name to value, see `report::compare`.
    pub figures: std::collections::BTreeMap<String, f64>,
}

/// The working time and money the site reports count with. Every figure is a planning default
/// until the engineer types their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Economics {
    pub hours_per_day: f64,
    pub days_per_year: f64,
    pub price_per_kwh: f64,
    pub currency: String,
    /// Cost rates the engineer changed, by the key in `report::cost`.
    pub rates: BTreeMap<String, f64>,
}

impl Default for Economics {
    fn default() -> Self {
        Self {
            hours_per_day: 16.0,
            days_per_year: 250.0,
            price_per_kwh: 0.25,
            currency: "EUR".into(),
            rates: BTreeMap::new(),
        }
    }
}

/// The whole site. Stored in the project (see [`super::store`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub format: u32,
    pub name: String,
    pub tags: TagConvention,
    pub supply: Supply,
    pub areas: BTreeMap<AreaId, Area>,
    pub instances: BTreeMap<InstanceId, Instance>,
    pub links: BTreeMap<LinkId, Link>,
    #[serde(default)]
    pub ownership: Ownership,
    #[serde(default)]
    pub safety: SafetyModel,
    #[serde(default)]
    pub economics: Economics,
    /// Commissioning checks ticked off, by their stable key.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub commissioned: std::collections::BTreeSet<String>,
    /// Figures kept from earlier states of the site, to compare the present one with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    next_id: u32,
}

/// Format number of the stored site block.
pub const SITE_FORMAT: u32 = 1;

impl Site {
    pub fn new(name: &str) -> Self {
        Self {
            format: SITE_FORMAT,
            name: name.into(),
            tags: TagConvention::default(),
            supply: Supply::default(),
            areas: BTreeMap::new(),
            instances: BTreeMap::new(),
            links: BTreeMap::new(),
            ownership: Ownership::default(),
            safety: SafetyModel::default(),
            economics: Economics::default(),
            commissioned: Default::default(),
            variants: Vec::new(),
            next_id: 1,
        }
    }

    pub(crate) fn alloc(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Adds an area. The code is the `+LOCATION` code and must be unique.
    pub fn add_area(
        &mut self,
        name: &str,
        code: &str,
        kind: AreaKind,
        parent: Option<AreaId>,
        outline: Option<Rect>,
    ) -> SiteResult<AreaId> {
        if name.trim().is_empty() {
            return Err(SiteError::Invalid("An area needs a name".into()));
        }
        valid_code(code, "Area code")?;
        if self.areas.values().any(|a| a.code == code) {
            return Err(SiteError::Invalid(format!(
                "Area code +{code} is already used"
            )));
        }
        if let Some(p) = parent
            && !self.areas.contains_key(&p)
        {
            return Err(SiteError::NotFound(format!(
                "Parent area {p} does not exist"
            )));
        }
        if let Some(o) = outline
            && !(o.w > 0.0 && o.h > 0.0 && o.x.is_finite() && o.y.is_finite())
        {
            return Err(SiteError::Invalid(
                "An area outline needs a positive size".into(),
            ));
        }
        let id = AreaId(self.alloc());
        self.areas.insert(
            id,
            Area {
                id,
                name: name.into(),
                code: code.into(),
                kind,
                parent,
                outline,
                hazardous: None,
            },
        );
        Ok(id)
    }

    /// Removes an area that nothing sits in.
    pub fn remove_area(&mut self, id: AreaId) -> SiteResult<()> {
        if !self.areas.contains_key(&id) {
            return Err(SiteError::NotFound(format!("Area {id} does not exist")));
        }
        if let Some(i) = self.instances.values().find(|i| i.area == Some(id)) {
            return Err(SiteError::InUse(format!(
                "Area {id} still holds {}; move it out first",
                i.name
            )));
        }
        if self.areas.values().any(|a| a.parent == Some(id)) {
            return Err(SiteError::InUse(format!("Area {id} has sub-areas")));
        }
        self.areas.remove(&id);
        Ok(())
    }

    pub fn set_hazardous(&mut self, id: AreaId, zone: Option<HazardousArea>) -> SiteResult<()> {
        let a = self
            .areas
            .get_mut(&id)
            .ok_or_else(|| SiteError::NotFound(format!("Area {id} does not exist")))?;
        a.hazardous = zone;
        Ok(())
    }

    pub fn add_instance(&mut self, new: NewInstance) -> SiteResult<InstanceId> {
        if new.name.trim().is_empty() {
            return Err(SiteError::Invalid("A machine needs a name".into()));
        }
        valid_code(new.tag_prefix.trim_start_matches('-'), "Tag prefix")?;
        let prefix = if new.tag_prefix.starts_with('-') {
            new.tag_prefix.clone()
        } else {
            format!("-{}", new.tag_prefix)
        };
        if let Some(other) = self.instances.values().find(|i| i.tag_prefix == prefix) {
            return Err(SiteError::Invalid(format!(
                "Tag prefix {prefix} is already used by {}",
                other.name
            )));
        }
        if let Some(a) = new.area
            && !self.areas.contains_key(&a)
        {
            return Err(SiteError::NotFound(format!("Area {a} does not exist")));
        }
        check_placement(&new.placement)?;
        check_snapshot(&new.snapshot)?;
        let id = InstanceId(self.alloc());
        self.instances.insert(
            id,
            Instance {
                id,
                name: new.name,
                tag_prefix: prefix,
                area: new.area,
                placement: new.placement,
                wizard: new.wizard,
                snapshot: new.snapshot,
                generated: Vec::new(),
                needs_estop: true,
                fed_by_mains: false,
            },
        );
        Ok(id)
    }

    pub fn move_instance(&mut self, id: InstanceId, placement: Placement) -> SiteResult<()> {
        check_placement(&placement)?;
        self.instance_mut(id)?.placement = placement;
        Ok(())
    }

    pub fn set_instance_area(&mut self, id: InstanceId, area: Option<AreaId>) -> SiteResult<()> {
        if let Some(a) = area
            && !self.areas.contains_key(&a)
        {
            return Err(SiteError::NotFound(format!("Area {a} does not exist")));
        }
        self.instance_mut(id)?.area = area;
        Ok(())
    }

    /// Removes an instance with its links and ownership marks. Refused while a safety
    /// function senses or acts on it: dropping a stop path silently is not acceptable.
    pub fn remove_instance(&mut self, id: InstanceId) -> SiteResult<()> {
        let name = self.instance(id)?.name.clone();
        if let Some(why) = self.safety.references(id) {
            return Err(SiteError::InUse(format!(
                "{name} is used by safety function {why}; change the function first"
            )));
        }
        self.links
            .retain(|_, l| l.from.instance != id && l.to.instance != id);
        self.ownership
            .forget_owner(super::regen::Owner::Instance(id));
        self.safety.drop_instance(id);
        self.instances.remove(&id);
        Ok(())
    }

    pub fn instance(&self, id: InstanceId) -> SiteResult<&Instance> {
        self.instances
            .get(&id)
            .ok_or_else(|| SiteError::NotFound(format!("Machine {id} does not exist")))
    }

    pub fn instance_mut(&mut self, id: InstanceId) -> SiteResult<&mut Instance> {
        self.instances
            .get_mut(&id)
            .ok_or_else(|| SiteError::NotFound(format!("Machine {id} does not exist")))
    }

    /// The port a reference names, with the instance that owns it.
    pub fn port(&self, r: &PortRef) -> SiteResult<(&Instance, &PortSnapshot)> {
        let inst = self.instance(r.instance)?;
        let port = inst.snapshot.port(&r.port).ok_or_else(|| {
            SiteError::NotFound(format!("{} has no port `{}`", inst.name, r.port))
        })?;
        Ok((inst, port))
    }

    /// Links two ports. Refuses ports that do not exist, kinds that do not pair (power out to
    /// power in, signal out to signal in, process out to process in; interlock, safety and bus
    /// pair with their own kind), a machine linked to itself, a second source on an input and
    /// a duplicate. Whether the electrical or process *values* fit is the matcher's job.
    pub fn add_link(&mut self, from: PortRef, to: PortRef) -> SiteResult<LinkId> {
        let (fi, fp) = self.port(&from)?;
        let (ti, tp) = self.port(&to)?;
        let (fk, tk) = (fp.kind, tp.kind);
        let (fname, tname) = (
            format!("{} {}", fi.name, fp.shown()),
            format!("{} {}", ti.name, tp.shown()),
        );
        if from.instance == to.instance {
            return Err(SiteError::Invalid(format!(
                "{fname} and {tname} are on the same machine"
            )));
        }
        let kind = fk.link_kind();
        let pairs = match kind {
            LinkKind::Power | LinkKind::Signal | LinkKind::Process => {
                fk.is_output() && tk.is_input() && tk.link_kind() == kind
            }
            LinkKind::Interlock | LinkKind::Safety | LinkKind::Bus => tk == fk,
        };
        if !pairs {
            return Err(SiteError::Invalid(format!(
                "{fname} ({}) cannot be linked to {tname} ({})",
                fk.word(),
                tk.word()
            )));
        }
        if self.links.values().any(|l| {
            (l.from == from && l.to == to)
                || (l.from == to && l.to == from && kind != LinkKind::Power)
        }) {
            return Err(SiteError::Invalid(format!(
                "{fname} is already linked to {tname}"
            )));
        }
        if tk.single_source()
            && let Some(l) = self.links.values().find(|l| l.to == to)
        {
            let src = self
                .port(&l.from)
                .map(|(i, p)| format!("{} {}", i.name, p.shown()))
                .unwrap_or_default();
            return Err(SiteError::InUse(format!(
                "{tname} already has a source ({src})"
            )));
        }
        let id = LinkId(self.alloc());
        self.links.insert(
            id,
            Link {
                id,
                from,
                to,
                kind,
                length_m: None,
                converters: Vec::new(),
                generated: Vec::new(),
            },
        );
        Ok(id)
    }

    pub fn remove_link(&mut self, id: LinkId) -> SiteResult<()> {
        if self.links.remove(&id).is_none() {
            return Err(SiteError::NotFound(format!("Link {id} does not exist")));
        }
        self.ownership.forget_owner(super::regen::Owner::Link(id));
        Ok(())
    }

    /// Links that touch an instance.
    pub fn links_of(&self, id: InstanceId) -> impl Iterator<Item = &Link> {
        self.links
            .values()
            .filter(move |l| l.from.instance == id || l.to.instance == id)
    }

    /// What changes in the ports if the instance moves to `new` (a newer module version).
    /// Nothing is rewired: the caller shows this and lets the user decide.
    pub fn migration_proposal(
        &self,
        id: InstanceId,
        new: &DescriptorSnapshot,
    ) -> SiteResult<PortMigration> {
        let old = &self.instance(id)?.snapshot;
        let mut m = PortMigration::default();
        for p in &new.ports {
            match old.port(&p.id) {
                None => m.added.push(p.id.clone()),
                Some(o) if o.kind != p.kind => m.changed.push(p.id.clone()),
                Some(_) => {}
            }
        }
        for o in &old.ports {
            if new.port(&o.id).is_none() {
                m.removed.push(o.id.clone());
            }
        }
        for l in self.links_of(id) {
            for r in [&l.from, &l.to] {
                if r.instance == id && (m.removed.contains(&r.port) || m.changed.contains(&r.port))
                {
                    m.broken_links.push(l.id);
                }
            }
        }
        m.broken_links.sort();
        m.broken_links.dedup();
        Ok(m)
    }

    /// Replaces the descriptor snapshot (a kit installed, or a newer module version). Refused
    /// when links would break: resolve those first. Ports may be added freely.
    pub fn replace_snapshot(
        &mut self,
        id: InstanceId,
        new: DescriptorSnapshot,
    ) -> SiteResult<PortMigration> {
        check_snapshot(&new)?;
        let m = self.migration_proposal(id, &new)?;
        if !m.broken_links.is_empty() {
            return Err(SiteError::InUse(format!(
                "{} link(s) use ports that the new version removes or changes",
                m.broken_links.len()
            )));
        }
        self.instance_mut(id)?.snapshot = new;
        Ok(m)
    }
}

fn valid_code(code: &str, what: &str) -> SiteResult<()> {
    let ok = !code.is_empty()
        && code.len() <= 24
        && code.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    if ok {
        Ok(())
    } else {
        Err(SiteError::Invalid(format!(
            "{what} `{code}` must be 1 to 24 letters, digits or `_`"
        )))
    }
}

fn check_placement(p: &Placement) -> SiteResult<()> {
    if !(p.x_mm.is_finite() && p.y_mm.is_finite()) {
        return Err(SiteError::Invalid(
            "Placement must be a finite position".into(),
        ));
    }
    if !matches!(p.rotation_deg, 0 | 90 | 180 | 270) {
        return Err(SiteError::Invalid(
            "Rotation must be 0, 90, 180 or 270 degrees".into(),
        ));
    }
    Ok(())
}

fn check_snapshot(s: &DescriptorSnapshot) -> SiteResult<()> {
    if !(s.width_mm > 0.0 && s.depth_mm > 0.0 && s.width_mm.is_finite() && s.depth_mm.is_finite()) {
        return Err(SiteError::Invalid(format!(
            "Module {} needs a positive footprint",
            s.module_id
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &s.ports {
        if p.id.is_empty() || !seen.insert(p.id.as_str()) {
            return Err(SiteError::Invalid(format!(
                "Module {} has an empty or repeated port id `{}`",
                s.module_id, p.id
            )));
        }
    }
    Ok(())
}
