//! The EPLAN area: the EPLAN data import (project, with its languages), the EPLAN export and
//! the EPLAN parts import (portal export or text file) with its report window.
//!
//! Where the user finds it: File > Import (EPLAN), Export > EPLAN, Parts > Import EPLAN parts,
//! and File > EPLAN export script.

pub(in crate::app) mod export;
pub(in crate::app) mod import;
pub(in crate::app) mod parts;

#[cfg(test)]
mod tests {
    mod ui;
}
