//! Command table: Terminals, interruptions, autopilot and wire numbering.
//!
//! A contiguous slice of the table; `super::COMMANDS` joins the slices in
//! order, so the order of the command field and the menus is unchanged.

use super::{CommandInfo, Needs, cmd, verb, with_arguments};

pub(super) const ENTRIES: &[CommandInfo] = &[
    // Terminals
    cmd(
        "terminal.connect",
        "Connect terminals",
        "Edit",
        &["jumper", "bridge", "cross connect"],
        Needs::Selection,
    ),
    verb(
        cmd(
            "terminal.toggle_pe",
            "Toggle PE terminal",
            "Edit",
            &[
                "pe",
                "protective earth",
                "earth terminal",
                "ground terminal",
            ],
            Needs::Selection,
        ),
        &["pe"],
    ),
    cmd(
        "terminal.disconnect",
        "Disconnect terminals",
        "Edit",
        &["jumper", "bridge", "unbridge"],
        Needs::Selection,
    ),
    cmd(
        "terminal.reset_pe",
        "Reset PE override",
        "Edit",
        &["protective earth", "automatic pe"],
        Needs::Selection,
    ),
    cmd(
        "terminal.strip_up",
        "Terminal strip number up",
        "Edit",
        &["rename strip", "x number", "next strip"],
        Needs::Selection,
    ),
    cmd(
        "terminal.strip_down",
        "Terminal strip number down",
        "Edit",
        &["rename strip", "x number", "previous strip"],
        Needs::Selection,
    ),
    cmd(
        "terminal.strip_lowest",
        "Terminal strip lowest free number",
        "Edit",
        &["rename strip", "x number", "free strip"],
        Needs::Selection,
    ),
    verb(
        cmd(
            "terminal.add_spares",
            "Add spare terminals",
            "Edit",
            &["spare", "strip", "extra terminals"],
            Needs::Project,
        ),
        &["spares"],
    ),
    cmd(
        "terminal.rename",
        "Rename terminals (find and replace)",
        "Edit",
        &["strip", "find", "replace", "terminal name"],
        Needs::Project,
    ),
    cmd(
        "terminal.renumber",
        "Renumber terminals",
        "Edit",
        &["strip", "1 2 3", "close gaps", "terminal number"],
        Needs::Project,
    ),
    cmd(
        "terminal.join_duplicates",
        "Join duplicate terminals",
        "Edit",
        &["strip", "merge", "same name", "duplicate"],
        Needs::Project,
    ),
    with_arguments(
        cmd(
            "terminal.set_kind",
            "Set terminal kind",
            "Edit",
            &[
                "strip",
                "pe",
                "neutral",
                "fuse",
                "disconnect",
                "feed-through",
            ],
            Needs::Project,
        ),
        &["feed-through", "PE", "N", "fuse", "disconnect"],
    ),
    with_arguments(
        cmd(
            "terminal.set_level",
            "Set terminal level",
            "Edit",
            &["strip", "multi-level", "level", "tier", "deck"],
            Needs::Project,
        ),
        &["1", "2", "3", "4"],
    ),
    cmd(
        "terminal.set_block",
        "Set terminal block",
        "Edit",
        &[
            "strip",
            "block",
            "comb",
            "stack",
            "chain",
            "positions",
            "multi-position",
            "bar",
        ],
        Needs::Project,
    ),
    with_arguments(
        cmd(
            "terminal.set_jumper",
            "Set terminal jumper number",
            "Edit",
            &["strip", "bridge", "jumper", "link"],
            Needs::Project,
        ),
        &["next", "none"],
    ),
    cmd(
        "terminal.order_up",
        "Move terminal up in strip",
        "Edit",
        &["strip", "reorder", "sort"],
        Needs::Project,
    ),
    cmd(
        "terminal.order_down",
        "Move terminal down in strip",
        "Edit",
        &["strip", "reorder", "sort"],
        Needs::Project,
    ),
    cmd(
        "terminal.order_potential",
        "Order terminals by potential",
        "Edit",
        &[
            "strip",
            "reorder",
            "sort",
            "potential",
            "24V",
            "0V",
            "PE",
            "group",
        ],
        Needs::Project,
    ),
    cmd(
        "terminal.order_wire",
        "Order terminals by wire number",
        "Edit",
        &["strip", "reorder", "sort", "wire", "number", "sequential"],
        Needs::Project,
    ),
    cmd(
        "terminal.rename_strip",
        "Rename terminal strip",
        "Edit",
        &[
            "strip",
            "tag",
            "location",
            "function",
            "move",
            "designation",
        ],
        Needs::Project,
    ),
    cmd(
        "terminal.style",
        "Terminal strip style",
        "Edit",
        &["strip", "symbol", "terminal look", "override"],
        Needs::Project,
    ),
    cmd(
        "terminal.restore_declined",
        "Restore declined terminal proposals",
        "Edit",
        &["undo decline", "proposal", "terminals", "declined"],
        Needs::Project,
    ),
    cmd(
        "interruption.renumber",
        "Number interruption points automatically",
        "Edit",
        &["jump", "renumber", "continuation", "off page"],
        Needs::Project,
    ),
    cmd(
        "feeds.number",
        "Number feeds automatically",
        "Edit",
        &["feed", "potential", "supply", "L1", "L2", "L3", "PE", "N"],
        Needs::Project,
    ),
    // Autopilot (novo_reports::autopilot): proposes sizes, colours and wire
    // numbers with a reason each, for review.
    verb(
        cmd(
            "wires.autopilot",
            "Autopilot: complete the wires",
            "Edit",
            &[
                "autopilot",
                "complete",
                "fill in",
                "wire size",
                "cross-section",
                "colour",
                "ready to build",
                "propose",
            ],
            Needs::Project,
        ),
        &["autopilot", "complete the wires"],
    ),
    // Wire numbering (novo-numbering). `wires.number` fills what has no
    // number; the window shows the scheme, a preview and the conflicts.
    cmd(
        "wires.number",
        "Number wires",
        "Edit",
        &["wire number", "numbering", "potential", "automatic", "fill"],
        Needs::Project,
    ),
    verb(
        cmd(
            "wires.numbering",
            "Wire numbering",
            "Edit",
            &["scheme", "wire number", "numbering", "preview"],
            Needs::Project,
        ),
        &["wire numbering"],
    ),
    verb(
        cmd(
            "wires.renumber",
            "Renumber wires",
            "Edit",
            &["wire number", "numbering", "start over"],
            Needs::Project,
        ),
        &["renumber wires"],
    ),
    cmd(
        "wires.check_numbers",
        "Check wire numbers",
        "Edit",
        &["duplicate", "conflict", "wire number", "numbering"],
        Needs::Project,
    ),
    verb(
        cmd(
            "wires.set_number",
            "Set wire number",
            "Edit",
            &["type", "manual", "lock", "wire number"],
            Needs::Selection,
        ),
        &["number wire"],
    ),
    cmd(
        "wires.unlock_number",
        "Unlock wire number",
        "Edit",
        &["manual", "lock", "wire number"],
        Needs::Selection,
    ),
];
