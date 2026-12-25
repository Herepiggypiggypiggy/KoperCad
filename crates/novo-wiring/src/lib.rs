//! Wiring editor core: the headless editing logic of the schematic editor,
//! split out of `novo-editor` so that crates which only draw wires or place
//! devices (novo-plc, scripts, the AI assistant) do not depend on the tool
//! state machine, the artwork or the egui view.
//!
//! - [`catalog`]: symbol search and classification.
//! - [`naming`]: automatic tags and contact numbers.
//! - [`geometry`]: orthogonal routes and hit testing.
//! - [`overlap`], [`lines`]: overlap planning and refusals, line editing.
//! - [`edit`]: the edits, each run inside a `novo_core::Tx`.
//! - [`potential`], [`potential_menu`], [`feed_name`]: potential sources.
//! - [`pages`], [`pinkind`], [`row`]: page helpers, pin kinds, device rows.
//! - [`relocate`]: a circuit to another page, its cut wires linked by name.
//! - [`taps`]: transformer taps, edited per device, each a potential.
//! - [`tidy_page`]: straightens and spaces a page, as a plan to look at first.
//!
//! `novo-editor` re-exports every module, so `novo_editor::edit::place` and
//! `novo_wiring::edit::place` are the same function.

pub mod arrange;
pub mod catalog;
pub mod chain;
pub mod circuit_order;
pub mod clash;
pub mod connect_list;
pub mod edit;
pub mod feed_name;
pub mod flip_contact;
pub mod geometry;
pub mod interlock;
pub mod lines;
pub mod link_wire;
pub mod location_frame;
pub mod look_check;
pub mod make_room;
pub mod naming;
pub mod overlap;
pub mod pages;
pub mod parallel;
pub mod pinkind;
pub mod poles;
pub mod potential;
pub mod potential_menu;
pub mod relocate;
pub mod repeat;
pub mod row;
pub mod select_like;
pub mod series;
pub mod sources;
pub mod step;
pub mod supply;
pub mod suppress;
pub mod swap_ends;
pub mod take_out;
pub mod taps;
pub mod text_circuit;
pub mod tidy_page;
pub mod wire_terminals;

pub use catalog::Catalog;
