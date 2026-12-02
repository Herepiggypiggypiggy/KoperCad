//! Which part is this CAD file for?
//!
//! A maker's download is often not named after the article: Schneider calls
//! its files `MCADPP0003371_3D-simplified.stp`, and the model inside calls
//! itself `LC1D09-18-DC`, a family of contactors. Filing such a file under
//! whatever part happens to be selected (what the Parts window used to do)
//! puts the wrong 3D model on a part without a word. This module reads what
//! the file says about itself and decides, with its reasons:
//!
//! - **names**: the file name, the names inside a STEP file (`FILE_NAME`
//!   and `PRODUCT` entities), the comment lines of a DXF, the members of a
//!   ZIP. The order number in any of them is the strongest evidence; a
//!   family range such as `LC1D09-18` covers `LC1D09BD`, `LC1D12BD` and
//!   `LC1D18BD`; a type number counts too.
//! - **document id**: files of one download set share a prefix
//!   (`MCADPP0003371_3D...`, `MCADPP0003371_2D...`). Once one is matched
//!   to a part ([`CadLinks`]), the others follow without naming it.
//! - **size**: the size of the model against the part's dimensions, with
//!   the same sorted-axes comparison for a model and a data sheet. A size
//!   taken from all points of a STEP file is only a lower bound for the
//!   solid (it can be far too large), so it can speak against a part but
//!   never for it ([`SizeMeasure::exact`]).
//!
//! Nothing here reads a file from disk or touches the network: the caller
//! hands over bytes and gets a [`Candidate`] with a verdict and reasons in
//! plain words. A size or a family match never turns into a certainty:
//! [`Verdict::Verified`] needs the order number itself.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, CatalogPart, PartKey};
use crate::import::read_zip;
use crate::library::FileKind;
use crate::recipes::recipe_for;
use crate::search::normalize_code;

mod assess;
mod family;
mod identity;
mod links;
mod ranking;
mod step;

pub use assess::*;
pub use identity::*;
pub use links::*;
pub use ranking::*;

use family::*;
use step::*;

#[cfg(test)]
mod tests;
