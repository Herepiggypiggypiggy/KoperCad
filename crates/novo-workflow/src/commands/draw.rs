//! Command table: Draw: tools, cables, wires, PLC and I/O.
//!
//! A contiguous slice of the table; `super::COMMANDS` joins the slices in
//! order, so the order of the command field and the menus is unchanged.

use super::{CommandInfo, Needs, cmd, verb, with_arguments};

pub(super) const ENTRIES: &[CommandInfo] = &[
    // Draw
    verb(
        cmd(
            "file.import_centre",
            "Import...",
            "Project",
            &["import centre", "import center", "bring in"],
            Needs::Nothing,
        ),
        &["import", "import centre"],
    ),
    verb(
        cmd(
            "file.start_centre",
            "Templates and examples...",
            "Project",
            &[
                "templates",
                "examples",
                "new from template",
                "start from",
                "sample",
            ],
            Needs::Nothing,
        ),
        &["templates", "examples", "start from"],
    ),
    verb(
        cmd(
            "file.project_centre",
            "Project settings...",
            "Project",
            &[
                "project settings",
                "standard",
                "rules",
                "options",
                "variants",
                "languages",
            ],
            Needs::Project,
        ),
        &["project settings", "settings"],
    ),
    verb(
        cmd(
            "import.spreadsheet",
            "Import spreadsheet",
            "Project",
            &["excel", "csv", "xlsx", "device list"],
            Needs::Project,
        ),
        &["import spreadsheet", "import sheet", "import excel"],
    ),
    cmd(
        "tool.repeat",
        "Repeat last tool",
        "Draw",
        &["again"],
        Needs::Page,
    ),
    cmd(
        "tool.place",
        "Place symbol",
        "Draw",
        &["insert", "device", "component"],
        Needs::Page,
    ),
    // Floor plan pages: place sockets, lights and switches and say which
    // circuit of the board feeds them.
    verb(
        cmd(
            "draw.floor_plan",
            "Floor plan",
            "Draw",
            &[
                "installation plan",
                "socket",
                "light",
                "switch",
                "building",
                "house",
                "room",
                "circuit",
                "wcd",
            ],
            Needs::Project,
        ),
        &["floor plan", "installation plan"],
    ),
    // Opens the custom device creator; the argument is the name typed in a
    // search that found nothing.
    verb(
        cmd(
            "device.create",
            "Create custom device",
            "Draw",
            &[
                "custom", "own", "symbol", "device", "new", "make", "busbar", "charger", "pins",
                "library", "part",
            ],
            Needs::Nothing,
        ),
        &[
            "custom device",
            "create device",
            "new device",
            "make device",
        ],
    ),
    // Opens the custom terminal configurator: bar, chain, comb or stack, and
    // the saved blocks. Reached from the Place wheel (Terminal, item 8) and Q.
    verb(
        cmd(
            "terminal.custom",
            "Custom terminal",
            "Draw",
            &[
                "terminal",
                "block",
                "comb",
                "bar",
                "chain",
                "stack",
                "distribution",
                "bridge",
                "levels",
                "potential",
                "multi",
            ],
            Needs::Nothing,
        ),
        &["custom terminal", "terminal block", "comb terminal"],
    ),
    cmd(
        "tool.connect",
        "Connect",
        "Draw",
        &["wire", "chain"],
        Needs::Page,
    ),
    // Shift+W with no argument switches; the argument names the mode. The
    // mode is a user preference, so no project or page is needed.
    with_arguments(
        verb(
            cmd(
                "wire.mode",
                "Wiring mode",
                "Draw",
                &[
                    "mode", "corners", "lines", "eplan", "autocad", "draw", "wire", "route",
                ],
                Needs::Nothing,
            ),
            &["wiring mode"],
        ),
        &["corners", "lines"],
    ),
    // C: draw a line; every wire it touches becomes a core of one cable.
    cmd(
        "tool.cable",
        "Draw cable",
        "Draw",
        &["cable", "cores", "bundle"],
        Needs::Page,
    ),
    // Shift+T: a click on the page, then the words of a free note.
    cmd(
        "draw.text",
        "Add text",
        "Draw",
        &["note", "annotation", "comment"],
        Needs::Page,
    ),
    // A frame, line, arrow or ellipse: two clicks on the page.
    verb(
        cmd(
            "draw.picture",
            "Insert picture...",
            "Draw",
            &["photo", "logo", "image", "png", "jpeg", "jpg"],
            Needs::Page,
        ),
        &["picture"],
    ),
    verb(
        cmd(
            "draw.text_settings",
            "Text settings...",
            "Draw",
            &[
                "text size",
                "font size",
                "text colour",
                "rotate text",
                "align text",
                "insert field",
            ],
            Needs::Page,
        ),
        &["text settings"],
    ),
    verb(
        cmd(
            "draw.repeat",
            "Repeat on other pages...",
            "Draw",
            &[
                "every page",
                "all pages",
                "general note",
                "same text on pages",
            ],
            Needs::Page,
        ),
        &["repeat on pages"],
    ),
    verb(
        cmd(
            "wire.swap_ends",
            "Swap connections",
            "Draw",
            &[
                "swap wires",
                "swap phases",
                "turn motor direction",
                "exchange wires",
                "phase order",
            ],
            Needs::Selection,
        ),
        &["swap connections"],
    ),
    verb(
        cmd(
            "wire.cut",
            "Cut wire into two links",
            "Draw",
            &["long wire", "interruption", "off page", "split wire"],
            Needs::Selection,
        ),
        &["cut wire"],
    ),
    verb(
        cmd(
            "wire.join",
            "Join links into one wire",
            "Draw",
            &["interruption", "merge", "undo cut"],
            Needs::Selection,
        ),
        &["join links"],
    ),
    verb(
        cmd(
            "draw.insert_object",
            "Insert on the page...",
            "Draw",
            &["frame", "line", "picture", "table", "logo"],
            Needs::Page,
        ),
        &["insert"],
    ),
    verb(
        cmd(
            "draw.table",
            "Table on the page...",
            "Draw",
            &["grid", "cells", "from excel", "paste cells", "motor list"],
            Needs::Page,
        ),
        &["draw table"],
    ),
    with_arguments(
        verb(
            cmd(
                "draw.shape",
                "Draw frame or line",
                "Draw",
                &[
                    "rectangle",
                    "box",
                    "border",
                    "arrow",
                    "ellipse",
                    "circle",
                    "outline",
                    "qr code",
                    "dimension",
                ],
                Needs::Page,
            ),
            &["shape", "frame"],
        ),
        &["frame", "line", "arrow", "ellipse", "qr", "dimension"],
    ),
    // Cables that exist: the Cables drawer (Ctrl+4) shows the one they act on.
    verb(
        cmd(
            "cable.rename",
            "Rename cable",
            "Draw",
            &["cable tag", "-W1"],
            Needs::Project,
        ),
        &["rename cable"],
    ),
    cmd(
        "cable.delete",
        "Delete cable",
        "Draw",
        &["remove cable", "cores"],
        Needs::Project,
    ),
    verb(
        cmd(
            "cable.retype",
            "Change cable type",
            "Draw",
            &["cores", "4G1.5", "shielded", "section"],
            Needs::Project,
        ),
        &["cable type"],
    ),
    cmd(
        "cable.restore_proposals",
        "Restore declined cable proposals",
        "Draw",
        &["declined", "undo decline", "propose again"],
        Needs::Project,
    ),
    // Only while a wire is being drawn (Keymap::resolve_while_wiring).
    cmd(
        "wire.end_on_part",
        "End wire on part",
        "Draw",
        &["terminate", "end wire", "finish on part"],
        Needs::Page,
    ),
    cmd(
        "wire.next_pin",
        "Next connection point",
        "Draw",
        &["cycle pin", "next pin", "next connection"],
        Needs::Page,
    ),
    cmd("edit.rotate", "Rotate", "Draw", &["turn"], Needs::Selection),
    cmd(
        "edit.reset_note",
        "Reset note position",
        "Draw",
        &["note", "cross reference", "contact image", "label"],
        Needs::Selection,
    ),
    cmd("edit.mirror", "Mirror", "Draw", &["flip"], Needs::Selection),
    // PLC and I/O (docs/design/plc.md section 4): the command surface only
    // names them; the app shell runs them through novo-plc.
    verb(
        cmd(
            "plc.add_card",
            "Add PLC card",
            "Draw",
            &[
                "plc",
                "card",
                "module",
                "i/o",
                "address style",
                "siemens",
                "rockwell",
            ],
            Needs::Page,
        ),
        &["add card"],
    ),
    cmd(
        "plc.workbench",
        "PLC workbench",
        "Draw",
        &[
            "plc",
            "plc cabinet",
            "new plc",
            "i/o wizard",
            "signals",
            "preset",
        ],
        Needs::Nothing,
    ),
    cmd(
        "plc.overview",
        "PLC overview (cards, channels, addresses)",
        "Draw",
        &[
            "plc",
            "cards",
            "channels",
            "addresses",
            "i/o",
            "address plan",
        ],
        Needs::Project,
    ),
    verb(
        cmd(
            "plc.to_plc",
            "Send signal to PLC",
            "Draw",
            &["plc", "channel", "input", "output", "i/o"],
            Needs::Selection,
        ),
        &["to plc"],
    ),
    verb(
        cmd(
            "proposal.accept",
            "Accept proposal",
            "Draw",
            &[],
            Needs::Page,
        ),
        &["accept"],
    ),
    verb(
        cmd(
            "proposal.accept_all",
            "Accept all proposals",
            "Draw",
            &[],
            Needs::Page,
        ),
        &["accept all"],
    ),
    cmd("proposal.next", "Next proposal", "Draw", &[], Needs::Page),
    verb(
        cmd(
            "wire.terminals",
            "Terminals in wires...",
            "Draw",
            &["terminal row", "insert terminals", "terminals in selection"],
            Needs::Selection,
        ),
        &["terminals in wires"],
    ),
    verb(
        cmd(
            "wire.supply",
            "Supply at each device...",
            "Draw",
            &[
                "power symbol at each",
                "0 V at each",
                "earth each device",
                "feed each",
            ],
            Needs::Selection,
        ),
        &["supply at each"],
    ),
    verb(
        cmd(
            "wire.row",
            "Connect in a row...",
            "Draw",
            &[
                "daisy chain",
                "loop through",
                "common wire",
                "connect all",
                "bridge devices",
            ],
            Needs::Selection,
        ),
        &["connect in a row"],
    ),
    verb(
        cmd(
            "draw.text_circuit",
            "Circuit from text...",
            "Draw",
            &["type a circuit", "write a rung", "one line circuit"],
            Needs::Page,
        ),
        &["circuit from text"],
    ),
    verb(
        cmd(
            "wire.list",
            "Connections from a pasted list...",
            "Draw",
            &[
                "connect from list",
                "wire list in",
                "netlist",
                "wires from excel",
            ],
            Needs::Page,
        ),
        &["connection list"],
    ),
    verb(
        cmd(
            "place.list",
            "Place devices from a pasted list...",
            "Draw",
            &[
                "paste list",
                "parts list",
                "bill of materials in",
                "from excel",
                "place many",
                "bulk place",
            ],
            Needs::Page,
        ),
        &["place list", "paste list"],
    ),
    verb(
        cmd(
            "draw.tidy",
            "Tidy routes",
            "Draw",
            &["reroute"],
            Needs::Selection,
        ),
        &["tidy"],
    ),
    verb(
        cmd(
            "draw.tidy_page",
            "Tidy page...",
            "Draw",
            &[
                "straighten",
                "line up",
                "align",
                "even spacing",
                "clean up drawing",
            ],
            Needs::Page,
        ),
        &["tidy page"],
    ),
    verb(
        cmd(
            "edit.move_to_page",
            "Move to page...",
            "Draw",
            &[
                "move circuit",
                "to another page",
                "split page",
                "interruption",
            ],
            Needs::Selection,
        ),
        &["move to page"],
    ),
];
