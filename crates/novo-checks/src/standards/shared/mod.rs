//! Rule logic the three standards share. Each function takes the rule ids it
//! reports under, so IEC 60204-1, NFPA 79 and UL 508A call the same code with
//! their own ids, clauses and limits.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, DeviceId, Endpoint, NetId, PotentialKind, SymbolId, SymbolInstance, SymbolRole, Value,
    WireId,
};

use super::ampacity::{self, covers, grounding_conductor, next_standard_rating};
use super::netclass::{Circuit, Current};
use super::symbols::{Class, Colour, class_of, is_break_contact, lamp_colour};
use super::{Env, Sink, StandardSet, as_bool, as_f64, device_property, keys};
use crate::calc::Insulation;
use crate::calc::cable::{Circuit as CableCircuit, Loaded, Method};

// ----- small readers -----------------------------------------------------

/// A wire's cross-section: its own, else its cable core's.
pub(super) fn wire_section(e: &Env<'_>, wire: WireId) -> Option<f64> {
    let project = e.project;
    let w = project.wire(wire)?;
    w.cross_section_mm2.filter(|s| *s > 0.0).or_else(|| {
        let (cable, core) = project.core_of_wire(wire)?;
        project
            .cable(cable)?
            .cores
            .get(core)?
            .cross_section_mm2
            .filter(|s| *s > 0.0)
    })
}

/// What the colour of a wire says.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Read {
    Unset,
    Unreadable(String),
    Known(Colour),
}

/// A wire's colour: its own, else the name of its cable core when that is a
/// colour code.
pub(super) fn wire_colour(e: &Env<'_>, wire: WireId) -> Read {
    let project = e.project;
    let Some(w) = project.wire(wire) else {
        return Read::Unset;
    };
    if let Some(text) = w.color.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        return Colour::parse(text).map_or_else(|| Read::Unreadable(text.to_owned()), Read::Known);
    }
    if let Some((cable, core)) = project.core_of_wire(wire)
        && let Some(core) = project.cable(cable).and_then(|c| c.cores.get(core))
        && let Some(colour) = Colour::parse(&core.name)
    {
        return Read::Known(colour);
    }
    Read::Unset
}

mod basics;
mod conductors;
mod control;
mod machine;
mod machine_safety;
mod motor;
mod nameplate;
mod operator;
mod protection;
mod supply;
mod wire_rating;

pub(super) use basics::*;
pub(super) use conductors::*;
pub(super) use control::*;
pub(super) use machine::*;
pub(super) use machine_safety::*;
pub(super) use motor::*;
pub(super) use nameplate::*;
pub(super) use operator::*;
pub(super) use protection::*;
pub(super) use supply::*;
pub(super) use wire_rating::*;
