//! The module descriptor (`module_interface` schema 1): identity, physical data, ports, behaviour, documentation.

use super::ids::{ModuleId, PortId};
use super::port::{Port, PortKind};
use serde::{Deserialize, Serialize};

/// Version of the descriptor schema this crate reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Domain {
    Crane,
    PumpStation,
    Conveyor,
    Packaging,
    Mcc,
    Plc,
    Building,
    Generic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Identity {
    pub id: ModuleId,
    pub name: String,
    /// Id of the kit (add-on) that ships the module; `core` for stand-ins.
    pub kit: String,
    pub kit_version: String,
    pub domain: Domain,
    #[serde(default)]
    pub variants: Vec<Variant>,
    /// Name of the exposed generator that makes the machine, for example `generate.pump_station`.
    #[serde(default)]
    pub generator: Option<String>,
    /// Defaults for the generator's wizard fields.
    #[serde(default)]
    pub wizard_defaults: toml::Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttachKind {
    CableEntry,
    PipeFlange,
    TransferEdge,
    RunwayEnd,
    Door,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttachPoint {
    pub id: String,
    pub kind: AttachKind,
    /// The port that connects here, if any.
    #[serde(default)]
    pub port: Option<PortId>,
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default)]
    pub z_mm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Physical {
    /// Width (x) and depth (y) on the site plan.
    pub footprint_mm: [f64; 2],
    pub height_mm: f64,
    /// Origin of the footprint relative to its lower-left corner.
    #[serde(default)]
    pub origin_mm: [f64; 2],
    /// Allowed rotations in degrees; all four by default.
    #[serde(default = "all_rotations")]
    pub rotation_steps_deg: Vec<u16>,
    #[serde(default)]
    pub service_clearance_mm: f64,
    #[serde(default)]
    pub floor_load_kg_m2: Option<f64>,
    #[serde(default)]
    pub attach: Vec<AttachPoint>,
    /// Id of the 3D scene shape.
    #[serde(default)]
    pub scene: Option<String>,
}

fn all_rotations() -> Vec<u16> {
    vec![0, 90, 180, 270]
}

/// What the simulation may rely on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimInterface {
    /// Id of the solver (domain model) that drives the machine; absent means a stand-in decides.
    #[serde(default)]
    pub solver: Option<String>,
    /// Id of the core stand-in that can replace the machine.
    #[serde(default)]
    pub stand_in: Option<String>,
    #[serde(default = "default_step_ms")]
    pub step_ms: u32,
    /// Lower starts earlier; shutdown runs in reverse.
    #[serde(default = "default_order")]
    pub startup_order: u32,
    /// Free parameters for the solver or stand-in.
    #[serde(default)]
    pub params: toml::Table,
}

fn default_step_ms() -> u32 {
    10
}
fn default_order() -> u32 {
    50
}

impl Default for SimInterface {
    fn default() -> Self {
        Self {
            solver: None,
            stand_in: None,
            step_ms: default_step_ms(),
            startup_order: default_order(),
            params: toml::Table::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DocsHooks {
    /// Tag prefix of the module's devices (IEC 81346 letter code or short name).
    #[serde(default)]
    pub tag_prefix: String,
    #[serde(default)]
    pub numbering: Option<String>,
    /// Page types the module contributes.
    #[serde(default)]
    pub pages: Vec<String>,
}

/// One machine type a kit can place on a site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleDescriptor {
    pub schema: u32,
    pub module: Identity,
    #[serde(default)]
    pub physical: Option<Physical>,
    #[serde(default, rename = "port")]
    pub ports: Vec<Port>,
    #[serde(default)]
    pub sim: SimInterface,
    #[serde(default)]
    pub docs: DocsHooks,
}

impl ModuleDescriptor {
    pub fn id(&self) -> &ModuleId {
        &self.module.id
    }

    pub fn port(&self, id: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.id.as_str() == id)
    }

    pub fn ports_of_kind(&self, kind: PortKind) -> impl Iterator<Item = &Port> {
        self.ports.iter().filter(move |p| p.kind() == kind)
    }
}
