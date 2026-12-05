//! Window framework v2 (readiness plan section 5.3, thread T2).
//!
//! Four window classes, one header, one rule book. This module is the new
//! foundation and sits *behind* the old UI: `panel.rs` and `panel_dock.rs` keep
//! running every existing window until the sweep (M3) moves them over. Nothing
//! here is called by the app yet, so there is no screen to point at; the first
//! user-visible entry is the migration PR that moves the Inspector.
//!
//! * [`class`]: the four classes ([`WindowClass`]), a window's declaration
//!   ([`WindowSpec`]) and the workspaces layouts are remembered for.
//! * [`rules`]: pure geometry for the rule book (keep on screen, never cover the
//!   selection, canvas minimum, which docks fold to an icon strip first).
//! * [`layout`]: the layout memory per workspace, Reset layout and recovery when
//!   the screen got smaller; saved as JSON text.
//! * [`toast`]: at most one toast visible, the rest collapse into a counter.
//! * [`header`]: the one header component (icon, left title, `?`, actions).
//! * [`dialog`]: the Enter and Esc rules and the pinned button row of a dialog.
//!
//! Interfaces shared with the UI kit thread (T1, `novo-theme`): [`header`] only
//! needs a title, an optional icon glyph and a help text. When the kit's header
//! lands, `header::show` becomes a thin call into it; callers do not change.

#![allow(dead_code)] // The framework lands before its first caller (M1, merged behind the old UI).

pub(super) mod class;
pub(super) mod dialog;
pub(super) mod header;
pub(super) mod layout;
pub(super) mod rules;
pub(super) mod toast;

#[allow(unused_imports)]
pub(super) use class::{WindowClass, WindowSpec, Workspace};
