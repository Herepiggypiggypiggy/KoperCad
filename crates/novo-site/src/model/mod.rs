//! The site data model (lane S3): areas, machine instances, links, ownership marks,
//! regeneration and site-level safety. See `handoff/kits/factory-builder-plan.md` section 3.

pub mod check;
pub mod regen;
pub mod safety;
pub mod site;
pub mod store;

pub use check::validate;
pub use regen::{
    Accept, Action, ApplyReport, ConflictKind, Desired, Entry, Generator, Mark, Owner, Ownership,
    Plan, Resolution,
};
pub use safety::{
    Actuation, ControllerId, Finding, FunctionId, FunctionKind, Logic, Muting, PerformanceLevel,
    ResetKind, SafeAction, SafetyFunction, SafetyModel, Severity, StopCategory, StopMatrix,
    ValidationState, ZoneId,
};
pub use site::{
    Area, AreaId, AreaKind, Basis, DescriptorSnapshot, Earthing, Economics, HazardousArea,
    Instance, InstanceId, Link, LinkId, LinkKind, NewInstance, Placement, PortKind, PortMigration,
    PortRef, PortSnapshot, Quantity, Rect, Site, SiteError, SiteResult, Supply, TagConvention,
    Variant as SiteVariant,
};
