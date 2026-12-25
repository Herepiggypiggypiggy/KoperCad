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
    cmd(
        "edit.copy_picture",
        "Copy page as picture",
        "Edit",
        &["image", "word", "mail", "clipboard", "screenshot"],
        Needs::Page,
    ),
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
    verb(
        cmd(
            "edit.location_frame",
            "Location frames...",
            "Edit",
            &[
                "location box",
                "structure box",
                "change location",
                "dashed frame",
                "field devices",
            ],
            Needs::Page,
        ),
        &["location frame"],
    ),
    verb(
        with_arguments(
            cmd(
                "edit.pick_only",
                "Pick only...",
                "Edit",
                &[
                    "selection filter",
                    "select only wires",
                    "select only texts",
                    "ignore wires",
                ],
                Needs::Page,
            ),
            &["everything", "symbols", "wires", "texts"],
        ),
        &["pick only", "selection filter"],
    ),
    verb(
        with_arguments(
            cmd(
                "edit.select_like",
                "Select the same...",
                "Edit",
                &[
                    "select similar",
                    "all like this",
                    "whole circuit",
                    "same symbol",
                    "same part",
                ],
                Needs::Selection,
            ),
            &["symbol", "part", "device", "circuit", "wire", "text"],
        ),
        &["select the same", "select same", "select similar"],
    ),
    verb(
        with_arguments(
            cmd(
                "edit.arrange",
                "Line up selection",
                "Edit",
                &["align", "arrange", "distribute", "spread", "even spacing"],
                Needs::Selection,
            ),
            &[
                "column", "row", "across", "down", "left", "centre", "right", "top", "middle",
                "bottom",
            ],
        ),
        &["line up", "align"],
    ),
    verb(
        cmd(
            "edit.swap_symbol",
            "Swap symbol...",
            "Edit",
            &[
                "replace symbol",
                "change symbol",
                "other symbol",
                "exchange",
            ],
            Needs::Selection,
        ),
        &["swap"],
    ),
    verb(
        cmd(
            "edit.find_replace",
            "Find and replace...",
            "Edit",
            &["search", "change text", "rename all", "find text"],
            Needs::Project,
        ),
        &["find", "replace"],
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
            "edit.copies",
            "Copies in a row...",
            "Edit",
            &[
                "repeat circuit",
                "array",
                "multiple copies",
                "duplicate many",
            ],
            Needs::Selection,
        ),
        &["copies"],
    ),
    verb(
        cmd(
            "edit.make_room",
            "Make room...",
            "Edit",
            &[
                "insert space",
                "push aside",
                "close a gap",
                "shift the rest",
                "spread",
            ],
            Needs::Selection,
        ),
        &["make room"],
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
    verb(
        cmd(
            "edit.circuit_left",
            "Circuit to the left",
            "Edit",
            &[
                "swap circuits left",
                "move circuit left",
                "order of circuits left",
            ],
            Needs::Selection,
        ),
        &["circuit left"],
    ),
    verb(
        cmd(
            "edit.circuit_right",
            "Circuit to the right",
            "Edit",
            &[
                "swap circuits right",
                "move circuit right",
                "order of circuits right",
            ],
            Needs::Selection,
        ),
        &["circuit right"],
    ),
    verb(
        cmd(
            "edit.series",
            "Contact in series...",
            "Edit",
            &[
                "interlock contact",
                "and contact",
                "insert contact",
                "contact in wire",
            ],
            Needs::Selection,
        ),
        &["contact in series"],
    ),
    verb(
        cmd(
            "edit.across_coil",
            "Part across the coil...",
            "Edit",
            &[
                "suppressor",
                "varistor each",
                "freewheeling diode",
                "coil lamp",
            ],
            Needs::Selection,
        ),
        &["across the coil"],
    ),
    verb(
        cmd(
            "edit.step_back",
            "One place up in its line",
            "Edit",
            &[
                "swap with the one above",
                "contact up",
                "order in the circuit",
            ],
            Needs::Selection,
        ),
        &["one place up"],
    ),
    verb(
        cmd(
            "edit.step_on",
            "One place down in its line",
            "Edit",
            &["swap with the one below", "contact down", "series order"],
            Needs::Selection,
        ),
        &["one place down"],
    ),
    verb(
        cmd(
            "edit.interlock",
            "Interlock two coils",
            "Edit",
            &[
                "reversing",
                "lock each other out",
                "break contact of the other",
            ],
            Needs::Selection,
        ),
        &["interlock"],
    ),
    verb(
        cmd(
            "edit.parallel",
            "Contact in parallel...",
            "Edit",
            &[
                "seal-in contact",
                "holding contact",
                "latch contact",
                "or contact",
                "branch",
            ],
            Needs::Selection,
        ),
        &["contact in parallel", "seal in"],
    ),
    verb(
        cmd(
            "edit.flip_contact",
            "Make or break contact",
            "Edit",
            &[
                "normally open",
                "normally closed",
                "NO NC",
                "invert contact",
                "toggle contact",
            ],
            Needs::Selection,
        ),
        &["make or break contact"],
    ),
    verb(
        cmd(
            "edit.contacts_order",
            "Contacts in reading order",
            "Edit",
            &[
                "renumber contacts",
                "sort contacts",
                "contact numbers in order",
            ],
            Needs::Selection,
        ),
        &["contacts in order"],
    ),
    verb(
        cmd(
            "edit.contact",
            "Another contact...",
            "Edit",
            &[
                "swap contacts",
                "free contact",
                "spare contact",
                "contact numbers",
                "other contact",
            ],
            Needs::Selection,
        ),
        &["another contact", "use contact"],
    ),
    verb(
        cmd(
            "edit.take_out",
            "Take out, join wires",
            "Edit",
            &["remove and join", "bypass", "delete and connect", "bridge"],
            Needs::Selection,
        ),
        &["take out"],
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
