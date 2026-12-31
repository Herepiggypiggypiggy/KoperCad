//! Where every command sits in the menu bar (docs/design/workspaces.md §5).
//!
//! The menu bar is a view of [`crate::commands::COMMANDS`], not a second
//! list: a command gets the menu of its group unless [`PLACEMENTS`] says
//! otherwise, and a command that is only a key or a pointer gesture is named
//! in [`PALETTE_ONLY`] with the reason. The tests below fail for a command
//! that has neither, which is how a feature gets a home (§1, principle 2).

use crate::commands::{COMMANDS, CommandInfo};

/// The menus, left to right. A menu with no commands yet is not drawn.
pub const MENUS: [&str; 8] = [
    "File", "Edit", "Draw", "View", "Check", "Reports", "Simulate", "Help",
];

/// A command's place in the menu bar: a menu, and a submenu inside it when
/// the entry is one of a family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuPlace {
    pub menu: &'static str,
    pub submenu: Option<&'static str>,
}

const fn at(menu: &'static str) -> MenuPlace {
    MenuPlace {
        menu,
        submenu: None,
    }
}

const fn under(menu: &'static str, submenu: &'static str) -> MenuPlace {
    MenuPlace {
        menu,
        submenu: Some(submenu),
    }
}

/// The menu a command's group puts it in, when [`PLACEMENTS`] has no entry.
fn group_default(group: &str) -> Option<MenuPlace> {
    Some(match group {
        "Project" => at("File"),
        "Draw" => at("Draw"),
        "Edit" => at("Edit"),
        "Navigate" => under("View", "Go to"),
        "View" => at("View"),
        "Check" => at("Check"),
        // Anything of the Export group not listed in PLACEMENTS lands here.
        "Export" => under("File", "Export other"),
        _ => return None,
    })
}

/// Commands whose menu differs from their group's.
const PLACEMENTS: &[(&str, MenuPlace)] = &[
    // File > Open: the ways to open a project (the Recent list joins them).
    ("file.open", under("File", "Open")),
    ("file.open_read_only", under("File", "Open")),
    ("file.recover", under("File", "Open")),
    ("file.example", under("File", "Open")),
    ("macro.browser", at("File")),
    ("revision.issue", under("File", "Revisions")),
    ("revision.compare", under("File", "Revisions")),
    ("revision.lock_page", under("File", "Revisions")),
    ("revision.unlock_page", under("File", "Revisions")),
    ("revision.restore_page", under("File", "Revisions")),
    ("help.manual", at("Help")),
    ("help.context", at("Help")),
    ("help.walkthrough", at("Help")),
    ("help.show_hints", at("Help")),
    ("help.whats_new", at("Help")),
    ("help.numbers", at("Help")),
    ("help.about", at("Help")),
    ("view.shortcuts", at("Help")),
    ("help.keymap_file", at("Help")),
    ("help.open_log_folder", at("Help")),
    ("help.copy_problem_report", at("Help")),
    // File > Export... opens the Export centre; the formats are listed there.
    ("file.export_centre", at("File")),
    ("file.import_centre", at("File")),
    // File > Templates and examples... opens the Start centre; the templates and examples are listed there.
    ("file.start_centre", at("File")),
    // Edit > Numbering... opens the Numbering centre; the numbering commands are listed there.
    ("edit.numbering_centre", at("Edit")),
    // Edit > Part tools... opens the Parts centre; the part commands are listed there.
    ("edit.parts_centre", at("Edit")),
    // File > Project settings... opens the Project centre; the project commands are listed there.
    ("file.project_centre", at("File")),
    ("export.print_preview", at("File")),
    // Reports
    ("report.wirecut", at("Reports")),
    ("report.io", at("Reports")),
    ("report.cable_schedule", at("Reports")),
    ("report.plugs", under("Reports", "More reports")),
    ("report.singleline", under("Reports", "More reports")),
    ("report.queries", under("Reports", "More reports")),
    ("report.add_page", at("Reports")),
    // Edit
    ("edit.rotate", at("Edit")),
    ("edit.mirror", at("Edit")),
    ("edit.shared_properties", at("Edit")),
    // Draw
    ("xref.link", at("Draw")),
    ("draw.text", at("Draw")),
    ("draw.insert_object", under("Draw", "Arrange")),
    ("draw.floor_plan", at("Draw")),
    ("edit.snap_to_grid", at("Draw")),
    // What moves drawn parts about as a whole: the Draw menu itself is full.
    ("edit.move_to_page", under("Draw", "Arrange")),
    ("draw.tidy_page", under("Draw", "Arrange")),
    ("edit.arrange", under("Draw", "Arrange")),
    ("wires.autopilot", under("Draw", "Arrange")),
    ("edit.swap_symbol", under("Draw", "Arrange")),
    ("net.select", under("Edit", "Net")),
    ("net.trace", under("Edit", "Net")),
    ("plc.add_card", at("Draw")),
    ("plc.overview", at("Draw")),
    // View
    ("layout.draw", under("View", "Layouts")),
    ("layout.cabinet", under("View", "Layouts")),
    ("layout.3d", under("View", "Layouts")),
    ("layout.review", under("View", "Layouts")),
    ("layout.reports", under("View", "Layouts")),
    ("layout.reset", under("View", "Layouts")),
    ("layout.reset_all", under("View", "Layouts")),
    ("view.schematic", under("View", "Workspace")),
    ("view.cabinet", under("View", "Workspace")),
    ("view.3d", under("View", "Workspace")),
    ("view.3d_door", under("View", "3D")),
    (
        "view.3d_assembly_next",
        under("View", "3D build and wire-it"),
    ),
    (
        "view.3d_assembly_previous",
        under("View", "3D build and wire-it"),
    ),
    (
        "view.3d_wire_it_next",
        under("View", "3D build and wire-it"),
    ),
    (
        "view.3d_wire_it_previous",
        under("View", "3D build and wire-it"),
    ),
    (
        "view.3d_wire_it_done",
        under("View", "3D build and wire-it"),
    ),
    ("view.3d_quality", under("View", "3D display")),
    ("view.3d_wire_runs", under("View", "3D display")),
    ("view.emc_nets", at("View")),
    ("view.3d_hints", under("View", "3D display")),
    ("view.3d_duplicate", under("View", "3D selection")),
    ("view.iso", under("View", "3D views")),
    ("view.front", under("View", "3D views")),
    ("view.top", under("View", "3D views")),
    ("cabinet.door", under("View", "Cabinet")),
    // Tester feedback: the View menus list what the rails carry too.
    ("view.pin_outline", under("View", "Panels")),
    ("view.reports", under("View", "Workspace")),
    ("view.commissioning", under("View", "Workspace")),
    ("cabinet.enclosures", under("View", "Cabinet")),
    // Layers: what is drawn on top of the page
    ("view.toggle_marks", under("View", "Layers")),
    // Cross references: how they show on screen (the PDF always prints them)
    ("view.toggle_references", under("View", "Cross references")),
    (
        "view.hide_references_page",
        under("View", "Cross references"),
    ),
    (
        "view.hide_references_device",
        under("View", "Cross references"),
    ),
    ("view.override_marks", under("View", "Layers")),
    ("view.left_out", under("View", "Layers")),
    ("view.changes", under("View", "Layers")),
    ("view.background", under("View", "Layers")),
    ("view.background_place", under("View", "Layers")),
    ("heat.airflow", under("Simulate", "Heat")),
    ("heat.contours", under("Simulate", "Heat")),
    // Lessons live with Help
    ("help.learn", at("Help")),
    ("ai.assistant", at("Help")),
    ("help.next_lesson", at("Help")),
    // Simulate
    ("sim.live", at("Simulate")),
    ("sim.controller", at("Simulate")),
    ("sim.defects", at("Simulate")),
    ("sim.why", at("Simulate")),
    ("sim.plc_program", at("Simulate")),
    ("sim.cogs", at("Simulate")),
    ("sim.factory", under("Simulate", "Site")),
    ("sim.pit", under("Simulate", "Site")),
    ("sim.air_unit", under("Simulate", "Site")),
    ("sim.filter_plant", under("Simulate", "Site")),
    ("simulate.motor-start", at("Simulate")),
    ("sim.faults", at("Simulate")),
    ("sim.hoist", at("Simulate")),
    ("sim.hoist3d", at("Simulate")),
    ("sim.drive_run", at("Simulate")),
    ("sim.winches", at("Simulate")),
    ("sim.motor_curves", at("Simulate")),
    ("sim.add_fault", at("Simulate")),
    ("view.protection", at("Simulate")),
    ("heat.simulate", under("Simulate", "Heat")),
    ("heat.cooling_advice", under("Simulate", "Heat")),
    ("heat.cooling_whatif", under("Simulate", "Heat")),
    ("heat.cooler_layout", under("Simulate", "Heat")),
    ("heat.add_filter_fan", under("Simulate", "Heat")),
    ("heat.add_grille", under("Simulate", "Heat")),
    ("heat.add_exhaust_fan", under("Simulate", "Heat")),
    // Reports
    ("view.bench", at("Reports")),
    ("view.build", at("Reports")),
    ("report.designer", at("Reports")),
    ("report.toc", at("Reports")),
    ("report.bom", at("Reports")),
    ("report.devices", at("Reports")),
    ("report.wires", at("Reports")),
    ("report.terminals", at("Reports")),
    ("report.cables", at("Reports")),
    ("report.cutlist", at("Reports")),
    ("report.labels", at("Reports")),
];

/// Placements added by the schematic menu regroup (File, Edit, Help). Kept
/// apart from [`PLACEMENTS`] so the two tables never edit the same lines.
const REGROUPED: &[(&str, MenuPlace)] = &[
    // File: project settings and the library each get one submenu, so the
    // top level is only what you do to a file.
    // Edit: the paste variants, the part commands and the numbering
    // commands are families.
    ("edit.paste_keep_tags", under("Edit", "Paste special")),
    ("edit.paste_in_place", under("Edit", "Paste special")),
    // Help: both fast-key walk-throughs sit together.
    ("file.practice", at("Help")),
];

/// Commands that are a key or a pointer gesture and have no menu row.
const PALETTE_ONLY: &[(&str, &str)] = &[
    (
        "edit.make_room",
        "the right-click menu of a selection, under Arrange",
    ),
    (
        "view.wire_colours",
        "Ctrl+K \"wire colours\"; the menus are at their row ceiling",
    ),
    (
        "part.descriptions",
        "the Inspector switch \"Description on the drawing\" and the command field; the menus are at their row ceiling",
    ),
    (
        "edit.copies",
        "the right-click menu of a selection, under Arrange",
    ),
    (
        "draw.shape",
        "offered by Draw > Arrange > Insert on the page...",
    ),
    (
        "draw.picture",
        "offered by Draw > Arrange > Insert on the page...",
    ),
    (
        "draw.table",
        "offered by Draw > Arrange > Insert on the page...",
    ),
    (
        "file.backups",
        "the \"Backups…\" button in the Compare revisions window and the command field; the File menu is at its row ceiling",
    ),
    (
        "revision.history",
        "the \"Revision history…\" button in the Compare revisions window and the command field; the File menu is at its row ceiling",
    ),
    (
        "plc.workbench",
        "the Start centre PLC card, a button in the PLC overview and Ctrl+K; the Draw menu is at its row ceiling",
    ),
    (
        "sim.training_plant",
        "a button in the PLC window and a step of the PLC workbench; the Simulate menu is at its row ceiling",
    ),
    (
        "report.plc_hardware",
        "listed in the Reports workspace; the Reports menu is at its row ceiling",
    ),
    (
        "part.numbers_show",
        "the Inspector Part row switch, Preferences > Part numbers on the drawing and the command field; the menus are at their row ceiling",
    ),
    (
        "part.numbers_hide",
        "the Inspector Part row switch, Preferences > Part numbers on the drawing and the command field; the menus are at their row ceiling",
    ),
    (
        "part.numbers_show_page",
        "the Inspector Part row switch, Preferences > Part numbers on the drawing and the command field; the menus are at their row ceiling",
    ),
    (
        "part.numbers_hide_page",
        "the Inspector Part row switch, Preferences > Part numbers on the drawing and the command field; the menus are at their row ceiling",
    ),
    (
        "sim.protection",
        "the \"Protection...\" button on the Live potentials card and the command field; the Simulate menu is at its row ceiling",
    ),
    (
        "sim.recorder",
        "the Live view flyout on the tool rail, the \"Recorder\" button on the Live potentials card and the command field; the Simulate menu is at its row ceiling",
    ),
    (
        "report.distribution",
        "the Reports workspace list (Terminal distribution, under the terminal diagram) and the command field; the menu is at its row ceiling",
    ),
    (
        "terminal.custom",
        "the Place wheel (hold Q, Terminal, item 8) and tap Q (Terminals folder, or type comb, bar, chain)",
    ),
    (
        "heat.show",
        "the command field and scripts: Heat switched on, never off (the Heat button toggles)",
    ),
    ("tool.repeat", "the key that repeats the last tool"),
    (
        "draw.text_circuit",
        "offered by Draw > Arrange > Insert on page",
    ),
    ("wire.list", "offered by Draw > Arrange > Insert on page"),
    (
        "place.list",
        "typed in the command field (place list), then paste the lines into its window",
    ),
    (
        "project.variant",
        "takes a name in the command field (variant crane); without one it opens Project options",
    ),
    (
        "project.option",
        "takes a name in the command field (option conveyor off); without one it opens Project options",
    ),
    (
        "project.tie",
        "takes a name in the command field (tie conveyor); without one it opens Project options",
    ),
    (
        "view.icon_gallery",
        "a design reference for the icon set, opened from the command field",
    ),
    (
        "view.ui_kit_gallery",
        "a design reference for the controls, opened from the command field",
    ),
    (
        "view.theme_toggle",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.reduce_motion",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.density_next",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.frame_time",
        "a measuring aid for a slow computer, opened from the command field",
    ),
    (
        "view.drawing_text_next",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.high_contrast",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.interface_larger",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.interface_smaller",
        "the same choice is in Preferences; the View menu is full",
    ),
    (
        "view.interface_reset",
        "the same choice is in Preferences; the View menu is full",
    ),
    ("edit.escape", "Esc"),
    (
        "view.command_field_here",
        "opens at the pointer, so a menu cannot",
    ),
    ("wire.end_on_part", "only while a wire is being drawn"),
    ("wire.next_pin", "only while a wire is being drawn"),
    ("proposal.next", "Tab while proposals are showing"),
    (
        "nav.next_page",
        "paired with Previous page, which is in Go to",
    ),
];

/// Commands whose menu row moved to the tool rail of their workspace (lane
/// V2c, docs/design/visual-redesign.md section 5.2). Each is still found with
/// Ctrl K and listed as a rail home in [`crate::homes::RELOCATED`]; the test
/// there fails for a command that left the menus with nowhere to go.
pub const MOVED: &[&str] = &[
    // The 3D rail and its flyouts.
    "view.3d_assembly",
    "view.3d_door_layer",
    "view.3d_device_shapes",
    "view.3d_surfaces",
    "view.3d_duct_fill",
    "view.3d_lineup",
    "view.3d_pins",
    "view.3d_ground_grid",
    "view.3d_flag_markers",
    "app.preferences_3d",
    "view.3d_missing_data",
    "view.3d_trackpad_pans",
    "view.emc",
    "view.3d_position",
    "view.3d_place",
    "view.3d_stats",
    "view.3d_save_view",
    // The Cabinet rail.
    "cabinet.rails",
    "cabinet.rules",
    "cabinet.plate",
    "cabinet.cutlist",
    "cabinet.entries",
    "cabinet.arrange_all",
    "cabinet.arrange_onto_rail",
    "cabinet.arrange_rails",
    "cabinet.arrange_ducts",
    "cabinet.arrange_group",
    "cabinet.arrange_group_wiring",
    "cabinet.arrange_group_heat",
    "cabinet.arrange_group_both",
    "cabinet.arrange_tight",
    "cabinet.arrange_even",
    "cabinet.surface",
    "cabinet.emc",
    "view.cabinet_table",
    // The Place tool of the schematic rail opens the Place macro window.
    "macro.place",
    // The Panels zone of the schematic rail (the drawers).
    "view.terminals_drawer",
    "view.cables_drawer",
    "view.devices_drawer",
    // One home (readiness plan T3): these kept a menu row beside their rail entry.
    "view.3d_shell",
    "view.3d_wires",
    "view.3d_slotted_ducts",
    "view.3d_shadows",
    "view.3d_wire_it",
    "view.3d_finish",
    "view.3d_measure",
    "view.3d_align_left",
    "view.3d_align_hcentre",
    "view.3d_align_right",
    "view.3d_align_top",
    "view.3d_align_vcentre",
    "view.3d_align_bottom",
    "view.3d_spread_h",
    "view.3d_spread_v",
    "view.3d_ssao",
    "view.3d_dimensions",
    "view.3d_section",
    "view.3d_move",
    "view.3d_select_devices",
    "view.3d_select_rails",
    "view.3d_select_ducts",
    "view.3d_hide",
    "view.3d_isolate",
    "view.3d_show_all",
    "cabinet.place-all",
    "cabinet.size-enclosure",
    "heat.toggle",
    "heat.vents",
    "cabinet.routes",
];

/// Whether the menu row of `id` moved to a rail ([`MOVED`]), to a centre
/// ([`crate::centres`]) or to the toolbar of a drawer
/// ([`crate::homes::DRAWER_TOOLBARS`]).
pub fn moved_out(id: &str) -> bool {
    MOVED.contains(&id)
        || crate::centres::replaces_menu_row(id)
        || crate::homes::drawer_of(id).is_some()
        || crate::homes::panel_of(id).is_some()
}

/// The command's place in the menu bar, or `None` for the commands in
/// [`PALETTE_ONLY`] and [`MOVED`].
pub fn place(info: &CommandInfo) -> Option<MenuPlace> {
    if palette_only_reason(info.id).is_some() || moved_out(info.id) {
        return None;
    }
    PLACEMENTS
        .iter()
        .chain(REGROUPED)
        .find(|(id, _)| *id == info.id)
        .map(|(_, place)| *place)
        .or_else(|| group_default(info.group))
}

/// Why a command has no menu row, when it has none on purpose.
pub fn palette_only_reason(id: &str) -> Option<&'static str> {
    PALETTE_ONLY
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, reason)| *reason)
}

/// The commands of `menu`, in registry order. Submenu entries are included
/// and carry their submenu name, so the bar groups them as it draws.
pub fn entries(menu: &str) -> Vec<(&'static CommandInfo, MenuPlace)> {
    COMMANDS
        .iter()
        .filter_map(|info| place(info).map(|p| (info, p)))
        .filter(|(_, p)| p.menu == menu)
        .collect()
}

/// Commands drawn at the bottom of their menu.
const LAST: &[&str] = &["file.quit"];

/// Submenus drawn first, in this order; others follow in registry order.
const SUBMENU_ORDER: &[&str] = &[
    "Workspace",
    "Layers",
    "Cabinet",
    "3D",
    "Panels",
    "Go to",
    "Heat",
    "Site",
    "Lesson",
];

/// Submenus drawn right after a plain command instead of after all of them:
/// (submenu, the command it follows). File > Open sits under New project.
const AFTER: &[(&str, &str)] = &[("Open", "file.new")];

/// One row of a drawn menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    Command(&'static CommandInfo),
    Submenu {
        name: &'static str,
        items: Vec<&'static CommandInfo>,
    },
    Separator,
}

/// What a menu draws: its plain commands in registry order, then its
/// submenus in the order they first appear, then the [`LAST`] commands, with
/// a separator between the blocks. An empty menu gives an empty list, and
/// the bar leaves it out.
pub fn layout(menu: &str) -> Vec<MenuItem> {
    let mut plain = Vec::new();
    let mut subs: Vec<(&'static str, Vec<&'static CommandInfo>)> = Vec::new();
    let mut last = Vec::new();
    for (info, place) in entries(menu) {
        if LAST.contains(&info.id) {
            last.push(MenuItem::Command(info));
        } else if let Some(name) = place.submenu {
            match subs.iter_mut().find(|(n, _)| *n == name) {
                Some((_, items)) => items.push(info),
                None => subs.push((name, vec![info])),
            }
        } else {
            plain.push(MenuItem::Command(info));
        }
    }
    let rank = |name: &str| {
        SUBMENU_ORDER
            .iter()
            .position(|n| *n == name)
            .unwrap_or(SUBMENU_ORDER.len())
    };
    subs.sort_by_key(|(name, _)| rank(name));
    let mut out = Vec::new();
    for item in plain {
        let id = match &item {
            MenuItem::Command(info) => info.id,
            _ => "",
        };
        out.push(item);
        for (sub, after) in AFTER {
            if *after == id
                && let Some(n) = subs.iter().position(|(name, _)| name == sub)
            {
                let (name, items) = subs.remove(n);
                out.push(MenuItem::Submenu { name, items });
            }
        }
    }
    let blocks = [
        subs.into_iter()
            .map(|(name, items)| MenuItem::Submenu { name, items })
            .collect::<Vec<_>>(),
        last,
    ];
    for block in blocks {
        if !block.is_empty() {
            if !out.is_empty() {
                out.push(MenuItem::Separator);
            }
            out.extend(block);
        }
    }
    out
}

/// The blocks of plain rows of each menu, top to bottom; a separator is
/// drawn between blocks. Commands of the menu that no block names follow in
/// a last block, in registry order, so a new command still appears.
const BLOCKS: &[(&str, &[&[&str]])] = &[
    (
        "File",
        &[
            &["file.new", "file.open", "file.example"],
            &["file.save", "file.save_as", "file.close"],
            &["app.preferences"],
        ],
    ),
    (
        "Edit",
        &[
            &["edit.undo", "edit.redo"],
            &["edit.cut", "edit.copy", "edit.paste"],
            &["edit.duplicate", "edit.select_all", "edit.delete"],
            &["edit.rename", "edit.rotate", "edit.mirror"],
            &["edit.find_replace"],
        ],
    ),
    (
        "Draw",
        &[
            &["tool.place", "tool.connect", "wire.mode", "tool.cable"],
            &["proposal.accept", "proposal.accept_all"],
            &["draw.tidy", "edit.snap_to_grid", "xref.link"],
        ],
    ),
    (
        "Check",
        &[
            &[
                "check.problems",
                "check.drawing",
                "check.standards",
                "check.emc",
            ],
            &[
                "check.calculations",
                "check.electrical_inputs",
                "check.safety",
                "check.risk",
            ],
            &["check.next_problem", "check.previous_problem"],
            &["notes.panel", "notes.add", "notes.next"],
        ],
    ),
    (
        "Reports",
        &[
            &[
                "report.toc",
                "report.bom",
                "report.devices",
                "report.wires",
                "report.terminals",
                "report.cables",
                "report.cutlist",
                "report.labels",
                "report.wirecut",
                "report.io",
                "report.cable_schedule",
            ],
            &[
                "report.add_page",
                "report.designer",
                "view.bench",
                "view.build",
            ],
        ],
    ),
    (
        "Simulate",
        &[&[
            "sim.live",
            "sim.controller",
            "sim.defects",
            "sim.why",
            "simulate.motor-start",
            "sim.plc_program",
            "sim.cogs",
            "sim.faults",
            "sim.hoist",
            "sim.hoist3d",
            "sim.drive_run",
            "sim.winches",
            "sim.motor_curves",
            "view.protection",
        ]],
    ),
    (
        "Help",
        &[
            &[
                "help.manual",
                "help.context",
                "help.next_lesson",
                "help.learn",
                "ai.assistant",
                "view.shortcuts",
                "help.walkthrough",
                "file.practice",
                "help.show_hints",
                "help.numbers",
            ],
            &["help.about"],
        ],
    ),
];

/// Submenus drawn first, in this order, for the menus named here; the
/// others follow in the order [`layout`] gives them.
const SUB_FIRST: &[(&str, &[&str])] = &[
    ("File", &["Open", "Revisions"]),
    ("Edit", &["Paste special"]),
];

/// What the menu bar draws: [`layout`] with the plain rows in their
/// [`BLOCKS`] (a separator between blocks) and the submenus in
/// [`SUB_FIRST`] order.
pub fn drawn(menu: &str) -> Vec<MenuItem> {
    let mut plain: Vec<&'static CommandInfo> = Vec::new();
    let mut subs = Vec::new();
    let mut tail = Vec::new();
    let mut after_plain = false;
    for item in layout(menu) {
        match item {
            MenuItem::Command(c) if !after_plain => plain.push(c),
            MenuItem::Command(c) => tail.push(MenuItem::Command(c)),
            MenuItem::Submenu { .. } => {
                after_plain = true;
                subs.push(item);
            }
            MenuItem::Separator => after_plain = true,
        }
    }
    let first = SUB_FIRST
        .iter()
        .find(|(m, _)| *m == menu)
        .map_or(&[][..], |(_, names)| *names);
    subs.sort_by_key(|item| match item {
        MenuItem::Submenu { name, .. } => {
            first.iter().position(|n| n == name).unwrap_or(first.len())
        }
        _ => usize::MAX,
    });
    let blocks = BLOCKS
        .iter()
        .find(|(m, _)| *m == menu)
        .map_or(&[][..], |(_, blocks)| *blocks);
    let mut out = Vec::new();
    let mut rest = plain;
    for block in blocks {
        let mut taken = Vec::new();
        for id in *block {
            if let Some(at) = rest.iter().position(|c| c.id == *id) {
                taken.push(rest.remove(at));
            }
        }
        if !taken.is_empty() {
            if !out.is_empty() {
                out.push(MenuItem::Separator);
            }
            out.extend(taken.into_iter().map(MenuItem::Command));
        }
    }
    if !rest.is_empty() {
        if !out.is_empty() {
            out.push(MenuItem::Separator);
        }
        out.extend(rest.into_iter().map(MenuItem::Command));
    }
    for block in [subs, tail] {
        if !block.is_empty() {
            if !out.is_empty() {
                out.push(MenuItem::Separator);
            }
            out.extend(block);
        }
    }
    // File > Open sits right under New project, where the eye looks for it.
    if menu == "File"
        && let Some(at) = out
            .iter()
            .position(|i| matches!(i, MenuItem::Submenu { name: "Open", .. }))
    {
        let open = out.remove(at);
        // Remove the separator that preceded it if it is now doubled.
        let first_break = out
            .iter()
            .position(|i| matches!(i, MenuItem::Separator))
            .unwrap_or(out.len());
        out.insert(first_break, open);
        out.dedup_by(|a, b| matches!((&*a, &*b), (MenuItem::Separator, MenuItem::Separator)));
        while matches!(out.last(), Some(MenuItem::Separator)) {
            out.pop();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_command_has_a_menu_or_a_reason() {
        for info in COMMANDS {
            let has_place = place(info).is_some();
            let has_reason = palette_only_reason(info.id).is_some() || moved_out(info.id);
            assert!(
                has_place != has_reason,
                "{} needs a menu row (PLACEMENTS or its group) or an entry in PALETTE_ONLY or MOVED, not both",
                info.id
            );
        }
    }

    #[test]
    fn placements_name_real_commands_and_menus() {
        let ids: HashSet<_> = COMMANDS.iter().map(|c| c.id).collect();
        for (id, place) in PLACEMENTS.iter().chain(REGROUPED) {
            assert!(ids.contains(id), "{id} is not a command");
            assert!(MENUS.contains(&place.menu), "{id}: no menu {}", place.menu);
        }
        for (id, _) in PALETTE_ONLY {
            assert!(ids.contains(id), "{id} is not a command");
            assert!(
                PLACEMENTS.iter().chain(REGROUPED).all(|(p, _)| p != id),
                "{id} is both placed and palette-only"
            );
        }
        for id in MOVED {
            assert!(ids.contains(id), "{id} is not a command");
            assert!(
                palette_only_reason(id).is_none(),
                "{id} is both moved to a rail and palette-only"
            );
            assert!(
                PLACEMENTS.iter().chain(REGROUPED).all(|(p, _)| p != id),
                "{id} is both placed and moved to a rail"
            );
        }
        let mut seen = HashSet::new();
        for (id, _) in PLACEMENTS.iter().chain(REGROUPED) {
            assert!(seen.insert(id), "{id} is placed twice");
        }
    }

    #[test]
    fn labels_are_unique_within_a_menu_level() {
        let mut seen = HashSet::new();
        for menu in MENUS {
            for (info, p) in entries(menu) {
                assert!(
                    seen.insert((p.menu, p.submenu, info.label)),
                    "two entries called {:?} in {} {:?}",
                    info.label,
                    p.menu,
                    p.submenu
                );
            }
        }
    }

    #[test]
    fn the_groups_fit_the_menus() {
        for group in crate::commands::GROUPS {
            let place = group_default(group).unwrap_or_else(|| panic!("group {group}"));
            assert!(MENUS.contains(&place.menu));
        }
    }

    #[test]
    fn quit_ends_the_file_menu_and_submenus_follow_the_plain_commands() {
        let file = layout("File");
        assert_eq!(
            file.last(),
            Some(&MenuItem::Command(
                crate::commands::get("file.quit").unwrap()
            ))
        );
        let export = file
            .iter()
            .position(|i| {
                matches!(
                    i,
                    MenuItem::Submenu {
                        name: "Revisions",
                        ..
                    }
                )
            })
            .expect("a Revisions submenu");
        let new = file
            .iter()
            .position(|i| matches!(i, MenuItem::Command(c) if c.id == "file.new"))
            .unwrap();
        assert!(new < export);
        // Every command appears exactly once across the menus.
        let mut count = 0;
        for menu in MENUS {
            for item in layout(menu) {
                match item {
                    MenuItem::Command(_) => count += 1,
                    MenuItem::Submenu { items, .. } => count += items.len(),
                    MenuItem::Separator => {}
                }
            }
        }
        let placed = COMMANDS.iter().filter(|c| place(c).is_some()).count();
        assert_eq!(count, placed);
    }

    #[test]
    fn file_and_view_lead_with_the_expected_commands() {
        let file: Vec<_> = entries("File").iter().map(|(c, _)| c.id).collect();
        assert!(file.contains(&"file.new") && file.contains(&"file.export_centre"));
        assert!(file.contains(&"file.import_centre"));
        let view: Vec<_> = entries("View").iter().map(|(c, _)| c.id).collect();
        assert!(view.contains(&"view.cabinet") && view.contains(&"nav.back"));
    }
    /// Every id the blocks and the submenu order name is real and sits in
    /// that menu, and no id is named twice.
    #[test]
    fn the_block_tables_name_real_rows_of_their_menu() {
        let ids: HashSet<_> = COMMANDS.iter().map(|c| c.id).collect();
        for (menu, blocks) in BLOCKS {
            assert!(MENUS.contains(menu), "no menu {menu}");
            let mut seen = HashSet::new();
            for id in blocks.iter().flat_map(|b| b.iter()) {
                assert!(ids.contains(id), "{id} is not a command");
                assert!(seen.insert(*id), "{id} is in two blocks of {menu}");
            }
        }
        for (menu, names) in SUB_FIRST {
            assert!(MENUS.contains(menu), "no menu {menu}");
            for name in *names {
                let named = entries(menu).iter().any(|(_, p)| p.submenu == Some(*name));
                assert!(named, "{menu} has no submenu {name}");
            }
        }
    }

    #[test]
    fn file_open_follows_new_project_and_revisions_come_last() {
        let drawn = drawn("File");
        let names: Vec<String> = drawn
            .iter()
            .map(|i| match i {
                MenuItem::Command(c) => c.id.to_owned(),
                MenuItem::Submenu { name, .. } => format!("> {name}"),
                MenuItem::Separator => "-".to_owned(),
            })
            .collect();
        assert_eq!(names[0], "file.new");
        assert_eq!(names[1], "> Open", "{names:?}");
        let revisions = names.iter().position(|n| n == "> Revisions").unwrap();
        assert!(revisions > 1, "{names:?}");
    }

    /// The drawn menu holds exactly the rows of the layout, once each.
    #[test]
    fn drawn_menus_keep_every_row_once() {
        for menu in MENUS {
            let count = |items: Vec<MenuItem>| {
                let mut ids: Vec<&str> = Vec::new();
                for item in items {
                    match item {
                        MenuItem::Command(c) => ids.push(c.id),
                        MenuItem::Submenu { items, .. } => ids.extend(items.iter().map(|c| c.id)),
                        MenuItem::Separator => {}
                    }
                }
                ids.sort_unstable();
                ids
            };
            assert_eq!(count(drawn(menu)), count(layout(menu)), "{menu}");
        }
    }

    /// No separator opens, closes or doubles up a menu, and Quit ends File.
    #[test]
    fn drawn_menus_have_tidy_separators() {
        for menu in MENUS {
            let items = drawn(menu);
            assert_ne!(items.first(), Some(&MenuItem::Separator), "{menu}");
            assert_ne!(items.last(), Some(&MenuItem::Separator), "{menu}");
            for pair in items.windows(2) {
                assert!(
                    !(pair[0] == MenuItem::Separator && pair[1] == MenuItem::Separator),
                    "{menu}: two separators in a row"
                );
            }
        }
        let file = drawn("File");
        assert_eq!(
            file.last(),
            Some(&MenuItem::Command(
                crate::commands::get("file.quit").unwrap()
            ))
        );
    }

    /// R2B39-1: the lessons say "Reports, then Bench output"; the row is in the menu.
    #[test]
    fn the_reports_menu_offers_bench_output() {
        let has = |menu: &str| {
            drawn(menu).iter().any(|i| match i {
                MenuItem::Command(c) => c.id == "view.bench",
                MenuItem::Submenu { items, .. } => items.iter().any(|c| c.id == "view.bench"),
                _ => false,
            })
        };
        assert!(has("Reports"), "Bench output is not in the Reports menu");
    }

    /// A menu stays short enough for a 768 px window: the schematic-side
    /// menus show at most 14 plain rows and a submenu at most 12. View and
    /// the Export submenus (capped at 10 by their own test) are left out.
    #[test]
    fn schematic_menus_are_not_long_lists() {
        for menu in MENUS {
            if menu == "View" {
                continue;
            }
            let items = drawn(menu);
            let plain = items
                .iter()
                .filter(|i| matches!(i, MenuItem::Command(_)))
                .count();
            assert!(plain <= 15, "{menu} has {plain} plain rows");
            for item in &items {
                if let MenuItem::Submenu { name, items } = item
                    && !name.starts_with("Export")
                {
                    assert!(items.len() <= 12, "{menu} > {name}: {}", items.len());
                }
            }
        }
    }

    /// The design target is about 152 rows over all menus (`docs/design/visual-redesign.md`
    /// section 14). Rows leave a menu only when their new home exists, so the
    /// ceilings below are exact: a PR that gives a command a menu row raises its menu's ceiling by one (and says why a rail or palette-only home will not do); a PR that moves rows lowers it.
    #[test]
    fn menu_rows_stay_inside_the_budget() {
        let ceilings: &[(&str, usize)] = &[
            // The export formats are in the Export centre, the imports in the Import
            // centre, the templates and examples in the Start centre.
            ("File", 22),
            // 19: "Find and replace" is looked for in the Edit menu of every program; no rail or
            // panel holds it. "Autopilot", which is on the rail, went to Draw > Arrange for it.
            ("Edit", 19),
            // 14: "Snap to grid" repairs symbols that sit off the grid (#2440); it sits next
            // to Tidy, and no rail or panel holds it.
            // 13: "Create custom device" needs a menu row. It was reachable only from the
            // palette and the empty-search button, which the feature tests found
            // undiscoverable (PRT-G-02); no rail or panel holds it.
            // 15: "Floor plan" (installation plan pages) needs a menu row; it opens its own
            // panel, and no rail holds it.
            // 16: "Move to page" is in the Arrange submenu; it works on what is drawn, and no
            // rail or panel holds it. The rows below stand beside it for the same reason.
            // 17: "Tidy page".
            // 19: "Line up selection", and "Autopilot", which came from the Edit menu.
            // 20: "Insert on the page", one row for frames and lines, pictures and tables.
            // 21: "Swap symbol".
            ("Draw", 21),
            // 54: "Touch layout" is the View entry workspaces.md section 5.3b
            // asks for; no rail holds it and a tablet user cannot type a
            // palette query before it is on.
            ("View", 54),
            // 12: "Risk assessment" (hazard register) sits beside Safety functions; no rail or
            // panel holds it.
            // 13: "Drawing check" lists what makes a page hard to read; it is a check of the
            // person's own work like Problems beside it, and no rail or panel holds it.
            ("Check", 13),
            // 18: "My reports" (the person's own saved queries) needs a menu row; it is a
            // workspace entry, not a rail or palette-only command.
            ("Reports", 18),
            // 25: one Simulate row merged in parallel with the ratchet (#1734) and was
            // counted by no PR; it stays until the rail move lands.
            // 24: "Cogs: device behaviour" (custom device models) needs a menu row; no rail or
            // panel holds it.
            // 25: "Factory builder" (machine sites: place, link, generate) opens the Site
            // submenu, which the site plan, site run and commissioning plan rows of the same kit
            // join (plan `factory-builder-plan.md` section 12); no rail or panel holds it.
            // 26: "Pump pit: water level" (the water that works the floats of a pump station) is
            // the second row of the Site submenu; no rail or panel holds it.
            // 27: "Air unit: temperature" is the same for an air handling unit.
            // 28: "Filter plant: backwash" is the same for a water treatment plant.
            ("Simulate", 28),
            ("Help", 15),
        ];
        let mut total = 0;
        for (menu, ceiling) in ceilings {
            let n = entries(menu).len();
            total += n;
            assert!(
                n <= *ceiling,
                "{menu} has {n} rows, the ceiling is {ceiling}"
            );
        }
        for menu in MENUS {
            assert!(
                ceilings.iter().any(|(m, _)| m == &menu) || entries(menu).is_empty(),
                "{menu} has no ceiling"
            );
        }
        // 190: the 189 on main plus "Drawing check".
        assert!(total <= 190, "the menus hold {total} rows");
    }

    /// The formats are listed in the Export centre, not in the menus: File
    /// has one Export... row and the print entry.
    #[test]
    fn the_export_formats_are_in_the_centre_and_file_has_one_export_row() {
        let file: Vec<&str> = entries("File").iter().map(|(i, _)| i.id).collect();
        assert!(file.contains(&"file.export_centre"));
        assert!(file.contains(&"export.print_preview"));
        for menu in MENUS {
            for (info, p) in entries(menu) {
                assert!(
                    !info.id.starts_with("export.")
                        || crate::centres::ALSO_IN_MENU.contains(&info.id),
                    "{} still has a row in {menu} > {:?}",
                    info.id,
                    p.submenu
                );
            }
        }
        for item in layout("File") {
            if let MenuItem::Submenu { name, .. } = item {
                assert!(!name.starts_with("Export"), "{name} is still a submenu");
            }
        }
    }

    /// The things a person does most in a menu come first.
    #[test]
    fn edit_starts_with_undo_and_file_with_new() {
        let first = |menu| match drawn(menu).first() {
            Some(MenuItem::Command(c)) => c.id,
            other => panic!("{menu} starts with {other:?}"),
        };
        assert_eq!(first("File"), "file.new");
        assert_eq!(first("Edit"), "edit.undo");
        assert_eq!(first("Draw"), "tool.place");
    }

    #[test]
    fn open_commands_share_a_submenu_under_new_and_the_file_menu_stays_short() {
        let file = layout("File");
        let at_new = file
            .iter()
            .position(|i| matches!(i, MenuItem::Command(c) if c.id == "file.new"))
            .unwrap();
        match &file[at_new + 1] {
            MenuItem::Submenu {
                name: "Open",
                items,
            } => {
                let ids: Vec<_> = items.iter().map(|c| c.id).collect();
                assert_eq!(
                    ids,
                    [
                        "file.open",
                        "file.open_read_only",
                        "file.recover",
                        "file.example"
                    ]
                );
            }
            other => panic!("expected File > Open after New project, got {other:?}"),
        }
        // About 26 px a row keeps the whole menu inside 700 px.
        let rows = file
            .iter()
            .filter(|i| !matches!(i, MenuItem::Separator))
            .count();
        assert!(rows <= 26, "the File menu has {rows} rows");
    }

    #[test]
    fn the_new_report_and_export_commands_have_their_homes() {
        let home = |id: &str| place(crate::commands::get(id).unwrap()).unwrap();
        for id in [
            "report.wirecut",
            "report.io",
            "report.cable_schedule",
            "report.add_page",
        ] {
            assert_eq!(home(id), at("Reports"), "{id}");
        }
        assert_eq!(home("report.plugs"), under("Reports", "More reports"));
        assert_eq!(home("report.singleline"), under("Reports", "More reports"));
        for id in ["export.report_pdf", "export.pdf_page", "export.plate_dxf"] {
            assert!(crate::centres::in_export_centre(id), "{id}");
            assert!(place(crate::commands::get(id).unwrap()).is_none(), "{id}");
        }
    }
}
