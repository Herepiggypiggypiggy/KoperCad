//! The safety documentation pack: the data the pack sheets print, read from
//! the safety functions, and the CSV exchange format.
//!
//! **Calculation aid and record keeping, not a certification.** This module
//! owns no data of its own. Risk assessment (ISO 12100), the requirements
//! per function and the validation records belong to their own lanes and
//! are added to the pack as those land: [`pack::Pack`] is the one place
//! to extend.
//!
//! * [`pack`]: what the sheets print, read from the project.
//! * [`exchange`]: the CSV exchange format (export, import, parts data).

pub mod exchange;
pub mod pack;
