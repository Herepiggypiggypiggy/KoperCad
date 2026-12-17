//! Typed ports: what a machine module offers to, and needs from, the rest of the site.
//!
//! Direction convention: a port described `out` provides the thing, a port described `in` consumes it. For
//! numeric fields that exist on both sides the meaning follows the direction and is stated per field.

use super::ids::PortId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    In,
    Out,
    /// Bus ports only: a bus link has no direction.
    Both,
}

impl Direction {
    pub fn flipped(self) -> Self {
        match self {
            Direction::In => Direction::Out,
            Direction::Out => Direction::In,
            Direction::Both => Direction::Both,
        }
    }
}

/// How sure a number is. The product says which of its figures are estimates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Basis {
    /// Read from a maker data sheet or fixed by a standard.
    Exact,
    /// Typical value or planning figure.
    #[default]
    Estimate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CurrentKind {
    #[default]
    Ac,
    Dc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Earthing {
    Tn,
    Tt,
    It,
}

/// How a power-in is fed and how a power-out is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FeederKind {
    /// Direct on line, no switching device in the feeder.
    Direct,
    /// Breaker plus contactor (motor starter).
    BreakerContactor,
    /// Frequency drive.
    Drive,
    SoftStarter,
    /// In a list: accepts or offers every kind.
    Any,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerSpec {
    /// Line-to-line voltage for three phases, otherwise the voltage across the supplied conductors.
    pub voltage_v: f64,
    /// 1 or 3. DC ports use 1.
    #[serde(default = "one_phase")]
    pub phases: u8,
    #[serde(default)]
    pub current: CurrentKind,
    /// AC only; 50 Hz when absent.
    #[serde(default)]
    pub frequency_hz: Option<f64>,
    #[serde(default)]
    pub earthing: Option<Earthing>,
    /// out: what the feeder may carry. in: running current of the load.
    pub rated_current_a: f64,
    /// out: overload current the source can give for a start. in: peak current when the load starts.
    #[serde(default)]
    pub peak_current_a: Option<f64>,
    /// in only: share of the time this load runs together with the others, 0 to 1. Default 1.
    #[serde(default = "one")]
    pub simultaneity: f64,
    /// out: feeder kinds offered. in: feeder kinds the load accepts. Empty means any.
    #[serde(default)]
    pub feeders: Vec<FeederKind>,
}

fn one_phase() -> u8 {
    1
}
fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignalForm {
    Digital,
    Analog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DigitalLogic {
    /// Sourcing output / sinking input.
    Pnp,
    /// Sinking output / sourcing input.
    Npn,
    /// Potential-free contact; `level_v` is the contact's switching voltage (out) or the circuit voltage (in).
    Contact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalogRange {
    #[serde(rename = "4-20mA")]
    Current4To20Ma,
    #[serde(rename = "0-20mA")]
    Current0To20Ma,
    #[serde(rename = "0-10V")]
    Voltage0To10V,
    #[serde(rename = "-10-10V")]
    VoltageSym10V,
}

/// Fixed vocabulary of signal roles. Two signal ports pair when their roles are equal; `generic` on an input takes
/// any role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalRole {
    RunCmd,
    RunFb,
    Fault,
    Ready,
    RemoteSelect,
    LevelHi,
    LevelLo,
    /// Analog level of a tank.
    LevelPv,
    FlowPv,
    SpeedSp,
    ZoneFull,
    ProductPresent,
    Generic,
}

/// Speed class of a signal; used for a warning when a slow output feeds a fast need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResponseClass {
    Fast,
    Normal,
    Slow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalSpec {
    pub form: SignalForm,
    pub role: SignalRole,
    /// Digital: voltage of the signal. out contact: switching voltage rating.
    #[serde(default)]
    pub level_v: Option<f64>,
    /// Digital only.
    #[serde(default)]
    pub logic: Option<DigitalLogic>,
    /// Digital only; DC when absent.
    #[serde(default)]
    pub current: CurrentKind,
    /// Analog only.
    #[serde(default)]
    pub range: Option<AnalogRange>,
    /// out: how fast the signal is. in: how fast it must be.
    #[serde(default)]
    pub response: Option<ResponseClass>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterlockRole {
    /// This machine may run only if the condition holds.
    PermitRun,
    /// A trip that must stop the other machine.
    TripRequest,
    DemandStop,
    BlockedDownstream,
    StarvedUpstream,
    CraneInZone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterlockSpec {
    pub role: InterlockRole,
    /// Named condition in words, for the cause-and-effect matrix.
    #[serde(default)]
    pub condition: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SafetyFunction {
    EStop,
    GuardDoor,
    LightCurtain,
    ZoneStop,
    Enable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResetKind {
    Manual,
    Automatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SafeState {
    /// Safe torque off.
    Sto,
    /// Safe stop 1.
    Ss1,
    /// Safe stop 2.
    Ss2,
    /// Safely limited speed.
    Sls,
    /// Safe operating stop.
    Sos,
    /// Energy removed from the machine.
    PowerOff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetySpec {
    pub function: SafetyFunction,
    /// ISO 13849-1 category as a number: 0 is B, 1 to 4 are categories 1 to 4. out: provided. in: required.
    pub category: u8,
    /// Dual-channel (2) or single-channel (1).
    #[serde(default = "one_channel")]
    pub channels: u8,
    #[serde(default)]
    pub zone: String,
    pub reset: ResetKind,
    pub safe_state: SafeState,
}

fn one_channel() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BusProtocol {
    Profinet,
    Profibus,
    Ethercat,
    EthernetIp,
    ModbusTcp,
    ModbusRtu,
    Canopen,
    IoLink,
    Other(String),
}

impl BusProtocol {
    /// Protocols whose devices pass the line on, so a node can connect to another node.
    pub fn chains(&self) -> bool {
        matches!(
            self,
            BusProtocol::Profinet
                | BusProtocol::Ethercat
                | BusProtocol::EthernetIp
                | BusProtocol::ModbusTcp
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BusRole {
    Master,
    Slave,
    /// Passes the line on (switch, coupler, remote I/O head).
    Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusSpec {
    pub protocol: BusProtocol,
    pub role: BusRole,
    #[serde(default)]
    pub address_start: Option<u32>,
    #[serde(default)]
    pub address_count: u32,
    /// master: its cycle time. slave: the longest cycle it accepts before it faults.
    #[serde(default)]
    pub update_ms: Option<f64>,
    /// master and node: how many devices it can serve.
    #[serde(default)]
    pub max_nodes: Option<u32>,
}

/// Fluid or air crossing the boundary. For air the medium is usually `air`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FluidSpec {
    pub medium: String,
    pub dn_mm: f64,
    /// out: pressure delivered. in: minimum pressure needed.
    #[serde(default)]
    pub pressure_bar: Option<f64>,
    /// in: highest pressure the receiver is rated for.
    #[serde(default)]
    pub max_pressure_bar: Option<f64>,
    /// out: flow that can be delivered. in: flow wanted.
    #[serde(default)]
    pub flow_m3h: Option<f64>,
    /// out: temperature of the medium.
    #[serde(default)]
    pub temp_c: Option<f64>,
    /// in: highest temperature accepted.
    #[serde(default)]
    pub max_temp_c: Option<f64>,
}

/// Items crossing the boundary on a belt, chute or hand-over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProductSpec {
    /// Kind of item, for example `bottle-1l`. An input with `any` takes every kind.
    pub item: String,
    /// out: size of one item. in: largest item accepted. Length, width, height.
    pub size_mm: [f64; 3],
    /// out: mass of one item. in: heaviest item accepted.
    pub mass_kg: f64,
    /// out: items per minute offered. in: items per minute it can take.
    pub rate_per_min: f64,
    /// Height of the transfer surface above the floor.
    pub height_mm: f64,
    /// in: several upstream machines may feed this port.
    #[serde(default)]
    pub merge: bool,
    /// out: the flow may be divided over several downstream machines.
    #[serde(default)]
    pub split: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftZoneSpec {
    /// out (crane): load it can lift in this zone.
    #[serde(default)]
    pub capacity_kg: Option<f64>,
    /// in (pick or drop point): load to be lifted.
    #[serde(default)]
    pub load_kg: Option<f64>,
    #[serde(default)]
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatSpec {
    /// out: heat given off. in: heat the room or medium can take away.
    pub power_w: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PortSpec {
    Power(PowerSpec),
    Signal(SignalSpec),
    Interlock(InterlockSpec),
    Safety(SafetySpec),
    Bus(BusSpec),
    Fluid(FluidSpec),
    Air(FluidSpec),
    Product(ProductSpec),
    LiftZone(LiftZoneSpec),
    Heat(HeatSpec),
}

/// Kind of a port, without its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortKind {
    Power,
    Signal,
    Interlock,
    Safety,
    Bus,
    Fluid,
    Air,
    Product,
    LiftZone,
    Heat,
}

impl PortSpec {
    pub fn kind(&self) -> PortKind {
        match self {
            PortSpec::Power(_) => PortKind::Power,
            PortSpec::Signal(_) => PortKind::Signal,
            PortSpec::Interlock(_) => PortKind::Interlock,
            PortSpec::Safety(_) => PortKind::Safety,
            PortSpec::Bus(_) => PortKind::Bus,
            PortSpec::Fluid(_) => PortKind::Fluid,
            PortSpec::Air(_) => PortKind::Air,
            PortSpec::Product(_) => PortKind::Product,
            PortSpec::LiftZone(_) => PortKind::LiftZone,
            PortSpec::Heat(_) => PortKind::Heat,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailureMode {
    Trip,
    Stuck,
    Slow,
    Lost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub id: PortId,
    pub name: String,
    pub direction: Direction,
    #[serde(flatten)]
    pub spec: PortSpec,
    /// One line on how the port behaves, for example `run_cmd -> motor runs after contactor delay 80 ms`.
    #[serde(default)]
    pub behaviour: String,
    #[serde(default)]
    pub failure_modes: Vec<FailureMode>,
    /// Whether the numbers of this port are exact or estimates.
    #[serde(default)]
    pub basis: Basis,
    /// Where the numbers come from (data sheet, standard, typical value).
    #[serde(default)]
    pub source: Option<String>,
}

impl Port {
    pub fn kind(&self) -> PortKind {
        self.spec.kind()
    }
}
