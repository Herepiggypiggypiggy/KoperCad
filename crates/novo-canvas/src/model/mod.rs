//! Adapter from the `novo-core` data model to a canvas [`Scene`] (feature
//! `model`). This is the only part of the crate that knows the model; the
//! rest of the canvas stays model-agnostic.
//!
//! A [`PageScene`] mirrors one page: every symbol, wire, junction and text
//! record becomes an item whose [`ItemId`] is the model's raw id (ids are
//! unique across the project), so canvas picks and selections map straight
//! back to model ids.
//! After each edit, pass the edit's [`ChangeSet`] to [`PageScene::apply`] and
//! only the affected items are rebuilt.
//!
//! Symbol artwork comes from a [`SymbolArt`] provider. WS-05 owns the real
//! IEC 60617 artwork; until then [`PlaceholderArt`] draws a box with pin
//! stubs so every symbol is visible and connectable.

use crate::note_table;
pub use crate::note_table::{NoteDensity, NoteGlyph, NoteRow};
use crate::scene::{Handle, Hit, Item, ItemId, Layer, LayerId, Scene, Sheet, SnapPoint};
use crate::shape::{Placement, Primitive, Shape};
use crate::style::{Color, Stroke};
use crate::text::{Anchor, Label};
use glam::Vec2;
use novo_core::{
    AnyId, ChangeSet, DeviceTag, Endpoint, JunctionId, PageId, PageKind, Point, Project, Rotation,
    SymbolId, SymbolInstance, SymbolKey, SymbolRole, TextAnchor, TextContent, TextId, WireId,
};
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::FRAC_PI_2;

mod demo;
mod drawing_look;
mod fills;
mod function_row;
mod glyphs;
mod hit;
mod hops;
mod labels;
mod language;
mod notes;
mod overlay;
mod part_text;
mod scene;
mod sheet;
mod strips;
mod style;
mod wire_key;
mod wire_text;
mod wires;

pub use demo::*;
pub use drawing_look::*;
pub use function_row::*;
pub use glyphs::*;
pub use hit::*;
pub use labels::*;
pub use language::*;
pub use notes::*;
pub use overlay::*;
pub use part_text::*;
pub use scene::*;
pub use sheet::*;
use strips::*;
pub use style::*;
pub use wire_key::*;
pub use wire_text::*;
use wires::*;

/// The symbol that carries the bridge dot.
#[cfg(test)]
const BRIDGED_SYMBOL: &str = "iec/terminals/terminal_bridged";

/// The one-ended variant: the same dot on its single lead.
#[cfg(test)]
const END_BRIDGED_SYMBOL: &str = "iec/terminals/terminal_end_bridged";

#[cfg(test)]
mod nfpa_keys_test;

#[cfg(test)]
mod tag_text_test;

/// Whether a symbol key is one of the two terminals that carry the bridge
/// dot, in any pack.
#[cfg(test)]
fn is_bridged(key: &str) -> bool {
    matches!(
        novo_symbols::Pack::path_of(key),
        "terminals/terminal_bridged" | "terminals/terminal_end_bridged"
    )
}

#[cfg(test)]
mod tests;
