//! Command table: Edit: editing, links, nets.
//!
//! A contiguous slice of the table; `super::COMMANDS` joins the slices in
//! order, so the order of the command field and the menus is unchanged.

use super::{CommandInfo, Needs, cmd, verb, with_arguments};

pub(super) const ENTRIES: &[CommandInfo] = &[
    // Edit
    cmd("edit.undo", "Undo", "Edit", &[], Needs::Undo),
    cmd("edit.redo", "Redo", "Edit", &[], Needs::Redo),
    cmd("edit.copy", "Copy", "Edit", &[], Needs::Selection),
    cmd("edit.cut", "Cut", "Edit", &[], Needs::Selection),
    cmd(
        "edit.paste",
        "Paste",
        "Edit",
        &["smart", "next free tags"],
        Needs::Clipboard,
    ),
    cmd(
        "edit.paste_keep_tags",
        "Paste, keep the original tags",
        "Edit",
        &[],
        Needs::Clipboard,
    ),
    cmd(
        "edit.paste_in_place",
        "Paste in place",
        "Edit",
        &["same position"],
        Needs::Clipboard,
    ),
    cmd(
        "edit.snap_to_grid",
        "Snap to grid",
        "Edit",
        &[
            "align",
            "off grid",
            "repair",
            "straighten",
            "dog leg",
            "misaligned",
        ],
        Needs::Page,
    ),
    cmd(
        "edit.align_left",
        "Align left",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.align_centre",
        "Align centres across",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.align_right",
        "Align right",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.align_top",
        "Align top",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.align_middle",
        "Align middles",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.align_bottom",
        "Align bottom",
        "Edit",
        &["align", "line up", "arrange"],
        Needs::Selection,
    ),
    cmd(
        "edit.distribute_across",
        "Space evenly across",
        "Edit",
        &["align", "line up", "distribute"],
        Needs::Selection,
    ),
    cmd(
        "edit.distribute_down",
        "Space evenly down",
        "Edit",
        &["align", "line up", "distribute"],
        Needs::Selection,
    ),
    cmd(
        "edit.find_replace",
        "Find and replace…",
        "Edit",
        &["search and replace", "change text", "rename everywhere"],
        Needs::Project,
    ),
    cmd(
        "edit.duplicate",
        "Duplicate",
        "Edit",
        &["copy", "clone"],
        Needs::Selection,
    ),
    verb(
        cmd(
            "macro.save",
            "Save selection as macro",
            "Edit",
            &["macro", "block", "reuse", "template", "library"],
            Needs::Selection,
        ),
        &["save macro"],
    ),
    verb(
        cmd(
            "macro.place",
            "Place macro",
            "Edit",
            &["macro", "block", "insert", "starter", "library"],
            Needs::Page,
        ),
        &["place macro", "macro"],
    ),
    verb(
        cmd(
            "macro.edit",
            "Edit macro parameters",
            "Edit",
            &[
                "macro",
                "block",
                "parameter",
                "default",
                "author",
                "library",
            ],
            Needs::Nothing,
        ),
        &["edit macro"],
    ),
    cmd(
        "edit.select_all",
        "Select all on page",
        "Edit",
        &[],
        Needs::Page,
    ),
    cmd(
        "edit.delete",
        "Delete",
        "Edit",
        &["remove"],
        Needs::Selection,
    ),
    cmd(
        "edit.shared_properties",
        "Properties of the selection",
        "Edit",
        &[
            "property sheet",
            "bulk edit",
            "multiple",
            "shared",
            "inspector",
            "fields",
            "edit all",
        ],
        Needs::Selection,
    ),
    cmd(
        "edit.rename",
        "Rename",
        "Edit",
        &["tag", "edit tag"],
        Needs::Device,
    ),
    verb(
        cmd(
            "parts.auto_assign",
            "Assign parts to all devices",
            "Edit",
            &["auto assign", "propose", "catalog", "part", "fill"],
            Needs::Project,
        ),
        &["assign parts", "auto assign parts"],
    ),
    cmd(
        "parts.clear",
        "Remove parts from selected devices",
        "Edit",
        &["clear part", "unassign", "article"],
        Needs::Selection,
    ),
    cmd(
        "parts.describe",
        "Describe devices from parts",
        "Edit",
        &["description", "recipe", "text", "label", "bom"],
        Needs::Project,
    ),
    cmd(
        "parts.remove_unused",
        "Remove unused parts",
        "Edit",
        &["unused", "clean up", "purge", "article"],
        Needs::Project,
    ),
    verb(
        cmd(
            "parts.table",
            "Device table",
            "Edit",
            &[
                "spreadsheet",
                "excel",
                "bulk edit",
                "paste",
                "copy table",
                "devices",
            ],
            Needs::Project,
        ),
        &["device table", "edit devices as table"],
    ),
    cmd(
        "edit.parts_centre",
        "Part tools...",
        "Edit",
        &["parts", "catalog", "assign parts", "articles"],
        Needs::Project,
    ),
    cmd(
        "edit.numbering_centre",
        "Numbering...",
        "Edit",
        &["numbering centre", "wire numbers", "tags", "potentials"],
        Needs::Project,
    ),
    with_arguments(
        verb(
            cmd(
                "edit.renumber",
                "Renumber devices",
                "Edit",
                &["numbering", "number"],
                Needs::Project,
            ),
            &["renumber"],
        ),
        &["page", "selection", "project"],
    ),
    verb(
        cmd(
            "plc.renumber_io",
            "Renumber I/O",
            "Edit",
            &["plc", "addresses", "i/o"],
            Needs::Project,
        ),
        &["renumber io", "renumber plc", "renumber plc io"],
    ),
    // Bare `link` asks for the contact, then the coil (LINK_PICK_CONTACT,
    // LINK_PICK_COIL), previews and runs on Enter; `link -K3 -K1` names the
    // devices (see `palette::link_tags`). The app shell runs it through
    // novo-xref, which also gives the refusal text.
    verb(
        cmd(
            "xref.link",
            "Link cross reference",
            "Edit",
            &["contact", "coil", "join contact"],
            Needs::Page,
        ),
        &["link"],
    ),
    // The whole net of the selected wire, junction or part: select it on this
    // page, or list the devices and pages it reaches.
    cmd(
        "net.select",
        "Select net",
        "Edit",
        &["whole net", "connected wires"],
        Needs::Selection,
    ),
    cmd(
        "net.trace",
        "Pages and devices on this net",
        "Edit",
        &["where does this go", "net devices", "net pages"],
        Needs::Selection,
    ),
    cmd("edit.escape", "Cancel", "Edit", &["escape"], Needs::Nothing),
];
