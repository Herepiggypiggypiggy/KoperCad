//! Reads the parts XML files some makers publish for parts management
//! programs (the "Data Portal" family): one file per part plus companion files
//! for its connection points, its drilling data and its accessories.
//!
//! What the format looks like, as far as this reader relies on it:
//! - the root element is `partsmanagement` and its values are attributes;
//! - a file is one of several kinds, told by its element names or by the
//!   file name `MAKER.ARTICLE.kind.xml`: `part`, `connectionpoints`,
//!   `construction`, `accessorylist`, `accessoryplacementlist`,
//!   `manufacturer`, `propertydefinition`;
//! - text in several languages is `en_US@Contactor;nl_NL@Contactor;`;
//! - electrical values may carry their unit and a decimal comma
//!   (`6,0 mm2`, `41,0 A`), geometry is plain numbers in `length-unit`.
//!
//! The reader was written from those format notes and tested on invented
//! files, not on a maker's file, and attribute names differ between makers
//! and versions. So it never guesses silently: an attribute is matched by
//! what its name says (`wirecount`, `torquemax`, `crosssectionmin`), the
//! ones it cannot place are kept as written (`eplan.<name>`, or the terminal's
//! `extra`) and counted in [`PortalRead::unrecognised`], and everything it
//! assumed is listed in [`PortalRead::assumed`] for the screen to show.
//!
//! Positions of connection points and holes are kept in the maker's own
//! frame as written. The corner they are measured from is not the same in
//! every file, so they are not turned into `position_mm`, which wire routing
//! trusts.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use novo_core::Value;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

use crate::catalog::{CatalogPart, Dimensions, PartKey};
use crate::describe::keys;
use crate::recipes::{Dim, parse_quantity, recipe_for};
use crate::schema::{
    Accessory, ConnectionKind, DataSource, DrillHole, DrillRepeat, PartRef, PartTerminal,
    Provenance, eng,
};
use crate::search::normalize_code;

mod build;
mod fields;
mod model;
mod read;
mod values;
mod xml;

pub use model::*;
pub use read::read_portal;
pub(crate) use values::multilingual;

use fields::*;
use read::*;
use values::*;
use xml::*;

#[cfg(test)]
mod tests;
