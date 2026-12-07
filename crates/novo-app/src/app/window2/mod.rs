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
//! * [`selection`]: the selection rectangle on screen that floating panels keep clear of.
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

// Used by panels today: `rules` (keep on screen, avoid the selection) and `selection`.
// The rest waits for its callers (layout memory, centre class, toasts, kit header);
// the allows below come off one by one as each is wired.
#[allow(dead_code)]
pub(super) mod class;
#[allow(dead_code)]
pub(super) mod dialog;
#[allow(dead_code)]
pub(super) mod header;
#[allow(dead_code)]
pub(super) mod layout;
pub(super) mod rules;
pub(super) mod selection;
#[allow(dead_code)]
pub(super) mod toast;

#[allow(unused_imports)]
pub(super) use class::{WindowClass, WindowSpec, Workspace};
