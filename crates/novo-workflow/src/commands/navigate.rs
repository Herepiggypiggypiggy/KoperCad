//! Command table: Navigate.
//!
//! A contiguous slice of the table; `super::COMMANDS` joins the slices in
//! order, so the order of the command field and the menus is unchanged.

use super::{CommandInfo, Direction, Needs, cmd};

pub(super) const ENTRIES: &[CommandInfo] = &[
    // Navigate
    cmd(
        "nav.partner",
        "Go to partner",
        "Navigate",
        &["cross reference", "coil", "contact"],
        Needs::Device,
    ),
    cmd(
        "nav.show_schematic",
        "Show in schematic",
        "Navigate",
        &["cross probe", "find in drawing", "main symbol"],
        Needs::Devices,
    ),
    cmd(
        "nav.show_cabinet",
        "Show in Cabinet",
        "Navigate",
        &["cross probe", "find on plate", "layout"],
        Needs::Devices,
    ),
    cmd(
        "nav.show_3d",
        "Show in 3D",
        "Navigate",
        &["cross probe", "find in cabinet", "zoom to device"],
        Needs::Devices,
    ),
    cmd(
        "nav.all_references",
        "Every occurrence",
        "Navigate",
        &["cross reference", "references", "where used"],
        Needs::Device,
    ),
    cmd(
        "nav.back",
        "Back",
        "Navigate",
        &[],
        Needs::History(Direction::Back),
    ),
    cmd(
        "nav.forward",
        "Forward",
        "Navigate",
        &[],
        Needs::History(Direction::Forward),
    ),
    cmd(
        "nav.previous_page",
        "Previous page",
        "Navigate",
        &[],
        Needs::Page,
    ),
    cmd("nav.next_page", "Next page", "Navigate", &[], Needs::Page),
];
