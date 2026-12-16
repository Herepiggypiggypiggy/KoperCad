//! Generic stand-in machines (lane S4, plan section 6.2).
//!
//! When the kit that owns a machine is missing, a site still runs: the machine is replaced by a
//! stand-in with the same ports and a small, deterministic, honestly simple behaviour. Everything
//! here is a planning model. The placeholder says so wherever it is shown.
//!
//! All stand-ins implement [`Standin`] and talk over [`Signals`]. The site world in `world` steps
//! them on one fixed clock and copies linked ports between steps, so a value crosses a link in
//! exactly one step. The same trait is what the domain solvers of the site world (lane M1) adapt.

pub mod belt;
pub mod estop;
pub mod mini;
pub mod motor;
pub mod plc;
pub mod signals;
pub mod source;
pub mod tank;
pub mod world;

pub use belt::{Belt, BeltParams};
pub use estop::EStopChain;
pub use motor::{MotorLoad, MotorParams};
pub use plc::{PlcStandin, Rule};
pub use signals::{Dir, PortInfo, Signals};
pub use source::Source;
pub use tank::{Tank, TankParams};
pub use world::{Link, LinkError, SiteWorld};

/// A generic machine that can be stepped.
pub trait Standin {
    /// The instance name, the first part of every signal name.
    fn name(&self) -> &str;
    /// A short kind id: `motor-load`, `tank`, `belt`, `e-stop`, `plc`, `source`.
    fn kind(&self) -> &'static str;
    /// The ports the stand-in declares (empty when they are data, as for the PLC).
    fn ports(&self) -> Vec<PortInfo>;
    /// Advances by `dt_s` seconds: reads its inputs from `sig`, writes its outputs to `sig`.
    fn step(&mut self, dt_s: f64, sig: &mut Signals);
}
