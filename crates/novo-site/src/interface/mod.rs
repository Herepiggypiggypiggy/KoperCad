//! The `module_interface` schema: what a machine module declares so the site can connect it to others.

pub mod descriptor;
pub mod ids;
pub mod port;

pub use descriptor::{
    AttachKind, AttachPoint, DocsHooks, Domain, Identity, ModuleDescriptor, Physical,
    SCHEMA_VERSION, SimInterface, Variant,
};
pub use ids::{ModuleId, PortId, valid_id};
pub use port::*;
