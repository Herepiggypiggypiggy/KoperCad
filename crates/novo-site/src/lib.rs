//! Site core for the Factory builder kit (plan `handoff/kits/factory-builder-plan.md`).
//!
//! Pure and headless: no UI, no GPU, no add-on code. Kits meet through the
//! data schema in [`interface`], never through each other; [`matcher`] decides
//! whether two ports may be connected and what has to sit between them.
//! [`model`] is the site data model, [`standin`] the generic stand-in machines
//! and the core mini-site.
//! Schema reference: `docs/design/site-modules.md`.

pub mod interface;
pub mod matcher;
pub mod model;
pub mod standin;
