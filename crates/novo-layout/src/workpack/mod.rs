//! Workshop pack: the build order of a cabinet as work cards for people who
//! cut wires and drill holes by hand.
//!
//! One card per rail, duct and device step of `assembly::steps`, one card per
//! chunk of wires of a cut group, one card per chunk of labels. A card names
//! the tools, lists the holes as distances from the nearest plate edges, and
//! carries the geometry of a hand template (the part's footprint or the rail
//! strip with the holes and cut-out marked) that the PDF draws at true size
//! where it fits a half page, and at a stated smaller scale where it does not.
//!
//! Nothing here knows PDF or the project model. The caller hands in the
//! layout, the device features, the wire cut groups and the device names; the
//! pack is a function of those, so the same cabinet always gives the same
//! cards. Positions are the layout's, not measured on a plate.

use std::collections::BTreeMap;

use crate::assembly::{Phase, WireJob, steps};
use crate::drill::{
    CutoutShape, DeviceFeatures, DrillTable, Surface, drill_table, mm, rail_holes, surface_size,
};
use crate::state::CabinetLayout;
use crate::{Placement, RAIL_BAND_MM};

mod build;
mod duct_fixings;
mod helpers;
mod model;
mod opening_cards;

pub use build::*;
pub use duct_fixings::*;
pub use helpers::*;
pub use model::*;
pub use opening_cards::*;
