//! Where a command can be found (docs/design/visual-redesign.md section 5.2).
//!
//! The old invariant was "every command is in a menu or says why not". The
//! redesign moves commands out of menus onto the tool rail, into the Import
//! and Export centres and onto the drawer toolbars, so the invariant widens:
//! **every command has a home**, one of [`Home`]. Every command is also
//! findable with Ctrl K whatever its home; a home says where a person who
//! does not search will look for it.
//!
//! The menu home is read from [`crate::menus`]; the other homes are tables
//! here ([`RELOCATED`]) that the build lanes fill when they move a command:
//! V2c for menu trimming, V3 for the rails, V4 for the centres. The test at
//! the bottom lists any command without a home, so a moved command cannot be
//! lost.

use crate::commands::{COMMANDS, CommandInfo};
use crate::menus::{self, MenuPlace};

/// One place a command is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// A row in the app menu (or the menu bar), under this menu.
    Menu(MenuPlace),
    /// A tool, assist or panel toggle on the tool rail, or in one of its
    /// flyouts.
    Rail,
    /// The Import centre, the Export centre or Settings.
    Centre,
    /// The toolbar of a drawer (terminals, cables).
    DrawerToolbar,
    /// A button or context menu of a panel (the Pages list, the lesson
    /// card); the text names the panel.
    Panel(&'static str),
    /// A key or pointer gesture, or a design reference: only the command
    /// field lists it. The text says why.
    PaletteOnly(&'static str),
}

impl Home {
    /// The kind, for counting and for tests.
    pub fn kind(&self) -> HomeKind {
        match self {
            Home::Menu(_) => HomeKind::Menu,
            Home::Rail => HomeKind::Rail,
            Home::Centre => HomeKind::Centre,
            Home::DrawerToolbar => HomeKind::DrawerToolbar,
            Home::Panel(_) => HomeKind::Panel,
            Home::PaletteOnly(_) => HomeKind::PaletteOnly,
        }
    }
}

/// The five kinds of [`Home`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomeKind {
    Menu,
    Rail,
    Centre,
    DrawerToolbar,
    Panel,
    PaletteOnly,
}

impl HomeKind {
    pub const ALL: [HomeKind; 6] = [
        HomeKind::Menu,
        HomeKind::Rail,
        HomeKind::Centre,
        HomeKind::DrawerToolbar,
        HomeKind::Panel,
        HomeKind::PaletteOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HomeKind::Menu => "menu",
            HomeKind::Rail => "rail",
            HomeKind::Centre => "centre",
            HomeKind::DrawerToolbar => "drawer toolbar",
            HomeKind::Panel => "panel",
            HomeKind::PaletteOnly => "palette only",
        }
    }
}

/// Homes other than a menu row or "palette only", by command id. A command
/// may be listed more than once (a rail tool that also has a menu row is
/// found by its menu row; one listed here gets that home in addition).
///
/// The tool rails of the five workspaces are built (lane V3): every command a
/// rail carries is listed here, in addition to its menu row when it keeps one
/// and instead of it when [`menus::MOVED`] names it. The centres (V4) and the
/// drawer toolbars add theirs in the pull request that builds them. The test
/// in `novo-app` (`rail_homes`) keeps this list equal to what the rails draw.
pub const RELOCATED: &[(&str, Home)] = &[
    // Schematic rail
    ("tool.place", Home::Rail),
    ("tool.connect", Home::Rail),
    ("tool.cable", Home::Rail),
    ("draw.text", Home::Rail),
    ("wires.autopilot", Home::Rail),
    ("proposal.accept_all", Home::Rail),
    ("draw.tidy", Home::Rail),
    ("xref.link", Home::Rail),
    ("macro.place", Home::Rail),
    ("check.problems", Home::Rail),
    ("view.terminals_drawer", Home::Rail),
    ("view.cables_drawer", Home::Rail),
    ("view.devices_drawer", Home::Rail),
    // 3D rail
    ("view.3d_move", Home::Rail),
    ("view.3d_place", Home::Rail),
    ("view.3d_measure", Home::Rail),
    ("view.3d_section", Home::Rail),
    ("view.3d_save_view", Home::Rail),
    ("view.3d_assembly", Home::Rail),
    ("view.3d_shell", Home::Rail),
    ("view.3d_door_layer", Home::Rail),
    ("view.3d_wires", Home::Rail),
    ("view.3d_device_shapes", Home::Rail),
    ("view.3d_slotted_ducts", Home::Rail),
    ("view.3d_surfaces", Home::Rail),
    ("view.3d_duct_fill", Home::Rail),
    ("view.3d_lineup", Home::Rail),
    ("view.3d_pins", Home::Rail),
    ("view.3d_ground_grid", Home::Rail),
    ("view.3d_flag_markers", Home::Rail),
    ("app.preferences_3d", Home::Rail),
    ("view.3d_shadows", Home::Rail),
    ("view.3d_finish", Home::Rail),
    ("view.3d_ssao", Home::Rail),
    ("view.3d_missing_data", Home::Rail),
    ("view.3d_dimensions", Home::Rail),
    ("view.3d_wire_it", Home::Rail),
    ("view.3d_trackpad_pans", Home::Rail),
    ("view.3d_select_devices", Home::Rail),
    ("view.3d_select_rails", Home::Rail),
    ("view.3d_select_ducts", Home::Rail),
    ("heat.toggle", Home::Rail),
    ("view.emc", Home::Rail),
    ("view.3d_position", Home::Rail),
    ("view.3d_stats", Home::Rail),
    ("view.3d_align_left", Home::Rail),
    ("view.3d_align_hcentre", Home::Rail),
    ("view.3d_align_right", Home::Rail),
    ("view.3d_align_top", Home::Rail),
    ("view.3d_align_vcentre", Home::Rail),
    ("view.3d_align_bottom", Home::Rail),
    ("view.3d_spread_h", Home::Rail),
    ("view.3d_spread_v", Home::Rail),
    ("view.3d_hide", Home::Rail),
    ("view.3d_isolate", Home::Rail),
    ("view.3d_show_all", Home::Rail),
    // Cabinet rail
    ("cabinet.place-all", Home::Rail),
    ("cabinet.rails", Home::Rail),
    ("cabinet.plate", Home::Rail),
    ("cabinet.surface", Home::Rail),
    ("cabinet.size-enclosure", Home::Rail),
    ("cabinet.routes", Home::Rail),
    ("cabinet.rules", Home::Rail),
    ("cabinet.emc", Home::Rail),
    ("cabinet.cutlist", Home::Rail),
    ("cabinet.entries", Home::Rail),
    ("cabinet.arrange_all", Home::Rail),
    ("cabinet.arrange_onto_rail", Home::Rail),
    ("cabinet.arrange_rails", Home::Rail),
    ("cabinet.arrange_ducts", Home::Rail),
    ("cabinet.arrange_group", Home::Rail),
    ("cabinet.arrange_group_wiring", Home::Rail),
    ("cabinet.arrange_group_heat", Home::Rail),
    ("cabinet.arrange_group_both", Home::Rail),
    ("cabinet.arrange_tight", Home::Rail),
    ("cabinet.arrange_even", Home::Rail),
    ("heat.vents", Home::Rail),
    ("view.cabinet_table", Home::Rail),
    // Reports and Commissioning rail
    ("report.add_page", Home::Rail),
    ("report.designer", Home::Rail),
    ("export.labels", Home::Rail),
    ("view.bench", Home::Rail),
    ("view.build", Home::Rail),
    ("export.print_preview", Home::Rail),
    ("export.reports", Home::Rail),
    ("export.report_pdf", Home::Rail),
    ("export.bom", Home::Rail),
    ("export.pdf", Home::Rail),
    ("export.commissioning", Home::Rail),
    ("export.punch_list", Home::Rail),
];

/// The commands whose menu row moved to the buttons or context menu of a
/// panel, by panel: the Pages list (its `+ New` button and the right-click
/// menu of a page), the lesson card (Back, Next, Start over, Close) and the
/// right-click menu of a selected terminal on the schematic (Connect, Disconnect,
/// the PE rows and the strip number; Up and Down also have keys).
pub const PANEL_BUTTONS: &[(&str, &[&str])] = &[
    (
        "Pages list",
        &[
            "page.new",
            "page.rename",
            "page.duplicate",
            "page.delete",
            "page.move_up",
            "page.move_down",
            "page.function_row",
        ],
    ),
    (
        "Text right-click menu",
        &["draw.text_settings", "draw.repeat"],
    ),
    (
        "Symbol right-click menu",
        &[
            "plc.to_plc",
            "macro.save",
            "edit.take_out",
            "edit.select_like",
            "edit.contact",
            "edit.series",
            "edit.flip_contact",
            "edit.across_coil",
            "edit.step_back",
            "edit.step_on",
            "edit.interlock",
            "edit.parallel",
            "edit.circuit_left",
            "edit.circuit_right",
            "edit.location_frame",
            "wire.cut",
            "wire.row",
            "wire.supply",
            "wire.terminals",
            "wire.swap_ends",
            "wire.join",
            "view.zoom_selection",
        ],
    ),
    ("Select the same window", &["edit.pick_only"]),
    ("Page table window", &["page.copy_group"]),
    ("Another contact window", &["edit.contacts_order"]),
    (
        "Terminal right-click menu",
        &[
            "terminal.connect",
            "terminal.disconnect",
            "terminal.toggle_pe",
            "terminal.reset_pe",
            "terminal.strip_up",
            "terminal.strip_down",
            "terminal.strip_lowest",
        ],
    ),
    (
        "Macros window",
        &["macro.import", "macro.export_pack", "macro.edit"],
    ),
    ("Compare revisions window", &["revision.matrix"]),
    // Every report has its row there.
    ("Reports list", &["report.symbols"]),
    ("Learn window", &["help.design_review"]),
    (
        "Lesson card",
        &["learn.next", "learn.back", "learn.restart", "learn.close"],
    ),
];

/// The panel whose buttons carry `id`.
pub fn panel_of(id: &str) -> Option<&'static str> {
    PANEL_BUTTONS
        .iter()
        .find(|(_, ids)| ids.contains(&id))
        .map(|(panel, _)| *panel)
}

/// The commands whose menu row moved to the toolbar (or the row menu) of a
/// drawer, by the command that opens the drawer. The Terminals drawer's
/// toolbar and row menu carry every `terminal.*` strip edit; the Cables
/// drawer has the cable's name field, type picker, Delete cable and
/// Restore declined. While the drawer is shut a lesson points at the rail
/// button that opens it.
pub const DRAWER_TOOLBARS: &[(&str, &[&str])] = &[
    (
        "view.terminals_drawer",
        &[
            "terminal.add_spares",
            "terminal.rename",
            "terminal.renumber",
            "terminal.join_duplicates",
            "terminal.set_kind",
            "terminal.set_level",
            "terminal.set_block",
            "terminal.set_jumper",
            "terminal.order_up",
            "terminal.order_down",
            "terminal.order_potential",
            "terminal.order_wire",
            "terminal.rename_strip",
            "terminal.style",
            "terminal.restore_declined",
        ],
    ),
    (
        "view.cables_drawer",
        &[
            "cable.rename",
            "cable.delete",
            "cable.retype",
            "cable.restore_proposals",
        ],
    ),
];

/// The command that opens the drawer whose toolbar carries `id`.
pub fn drawer_of(id: &str) -> Option<&'static str> {
    DRAWER_TOOLBARS
        .iter()
        .find(|(_, ids)| ids.contains(&id))
        .map(|(drawer, _)| *drawer)
}

/// Every home of the command `id`, menu first. Empty only for a command that
/// has none, which the test below does not allow.
pub fn homes(id: &str) -> Vec<Home> {
    let mut out = Vec::new();
    if let Some(info) = COMMANDS.iter().find(|c| c.id == id) {
        out.extend(menus::place(info).map(Home::Menu));
    }
    out.extend(RELOCATED.iter().filter(|(i, _)| *i == id).map(|(_, h)| *h));
    if crate::centres::in_centre(id) {
        out.push(Home::Centre);
    }
    if drawer_of(id).is_some() {
        out.push(Home::DrawerToolbar);
    }
    if let Some(panel) = panel_of(id) {
        out.push(Home::Panel(panel));
    }
    if let Some(reason) = menus::palette_only_reason(id) {
        out.push(Home::PaletteOnly(reason));
    }
    out
}

/// The commands with no home at all.
pub fn homeless() -> Vec<&'static CommandInfo> {
    COMMANDS.iter().filter(|c| homes(c.id).is_empty()).collect()
}

/// How many commands have a home of each kind (a command with two homes is
/// counted under both).
pub fn census() -> Vec<(HomeKind, usize)> {
    HomeKind::ALL
        .iter()
        .map(|&kind| {
            let n = COMMANDS
                .iter()
                .filter(|c| homes(c.id).iter().any(|h| h.kind() == kind))
                .count();
            (kind, n)
        })
        .collect()
}

/// The information-architecture map as Markdown: every command, its home,
/// its shortcut and its palette name. `docs/design/information-architecture.md`
/// is this text; the test `the_map_document_is_current` fails on out-of-date rows.
pub fn ia_map() -> String {
    let keys = crate::keymap::Keymap::default();
    let mut out = String::from(
        "# Information architecture map\n\n\
         Generated from the command registry (`cargo test -p novo-workflow ia_map` with \
         `UPDATE_IA_MAP=1` rewrites it). Each command has one home; Undo, Redo and the \
         schematic drawing tools keep a menu row beside their rail or top bar entry because \
         the row names the key. Every command is also found with Ctrl K by its palette name.\n\n",
    );
    out.push_str("| Home | Count |\n| --- | --- |\n");
    for (kind, n) in census() {
        out.push_str(&format!("| {} | {n} |\n", kind.label()));
    }
    out.push_str("\n| Command | Palette name | Home | Shortcut |\n| --- | --- | --- | --- |\n");
    let mut rows: Vec<_> = COMMANDS.iter().collect();
    rows.sort_by_key(|c| (c.group, c.id));
    for c in rows {
        let home = crate::palette::where_it_lives(c);
        let key = keys.shortcut_text(c.id).unwrap_or_default();
        out.push_str(&format!("| `{}` | {} | {home} | {key} |\n", c.id, c.label));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_command_has_a_home() {
        let lost: Vec<_> = homeless().iter().map(|c| c.id).collect();
        assert!(
            lost.is_empty(),
            "commands without a home (menu row, rail, centre, drawer toolbar or PALETTE_ONLY with a reason): {lost:?}"
        );
    }

    #[test]
    fn the_panel_buttons_list_real_commands_once_and_no_menu_row_is_left() {
        let mut seen = HashSet::new();
        for (panel, ids) in PANEL_BUTTONS {
            assert!(!panel.is_empty());
            for id in *ids {
                let info = crate::commands::get(id).unwrap_or_else(|| panic!("{id}"));
                assert!(seen.insert(*id), "{id} is on two panels");
                assert!(menus::place(info).is_none(), "{id} still has a menu row");
                assert!(matches!(homes(id).as_slice(), [Home::Panel(_)]), "{id}");
            }
        }
    }

    #[test]
    fn the_drawer_toolbars_list_real_commands_once_and_no_menu_row_is_left() {
        let mut seen = HashSet::new();
        for (drawer, ids) in DRAWER_TOOLBARS {
            assert!(crate::commands::get(drawer).is_some(), "{drawer}");
            for id in *ids {
                assert!(crate::commands::get(id).is_some(), "{id} is not a command");
                assert!(seen.insert(*id), "{id} is in two drawers");
                let info = crate::commands::get(id).unwrap();
                assert!(menus::place(info).is_none(), "{id} still has a menu row");
                assert!(homes(id).contains(&Home::DrawerToolbar), "{id}");
            }
        }
    }

    #[test]
    fn palette_only_is_the_only_home_and_has_a_reason() {
        for c in COMMANDS {
            let h = homes(c.id);
            if let Some(Home::PaletteOnly(reason)) =
                h.iter().find(|h| h.kind() == HomeKind::PaletteOnly)
            {
                assert_eq!(
                    h.len(),
                    1,
                    "{} is palette-only and also elsewhere: {h:?}",
                    c.id
                );
                assert!(!reason.is_empty(), "{}: say why", c.id);
            }
        }
    }

    #[test]
    fn relocated_rows_name_real_commands_and_real_other_homes() {
        let ids: HashSet<_> = COMMANDS.iter().map(|c| c.id).collect();
        for (id, home) in RELOCATED {
            assert!(ids.contains(id), "{id} is not a command");
            assert!(
                matches!(
                    home.kind(),
                    HomeKind::Rail | HomeKind::Centre | HomeKind::DrawerToolbar
                ),
                "{id}: RELOCATED is for rail, centre and drawer toolbar homes; menus come from menus.rs"
            );
        }
        let pairs: HashSet<_> = RELOCATED.iter().map(|(i, h)| (*i, h.kind())).collect();
        assert_eq!(pairs.len(), RELOCATED.len(), "a home is listed twice");
    }

    /// A command whose menu row moved must have another home to go to.
    /// The map document may lag behind commands that other pull requests
    /// add (it would make every merge fail), but it must never hold a row
    /// that is out of date. `UPDATE_IA_MAP=1 cargo test -p novo-workflow
    /// the_map_document` rewrites it.
    #[test]
    fn the_map_document_is_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/design/information-architecture.md"
        );
        let text = ia_map();
        if std::env::var_os("UPDATE_IA_MAP").is_some() {
            std::fs::write(path, &text).unwrap();
        }
        let on_disk = std::fs::read_to_string(path).unwrap_or_default();
        let fresh: HashSet<&str> = text.lines().filter(|l| l.starts_with("| `")).collect();
        let stale: Vec<&str> = on_disk
            .lines()
            .filter(|l| l.starts_with("| `") && !fresh.contains(l))
            .collect();
        assert!(
            stale.is_empty(),
            "docs/design/information-architecture.md has out-of-date rows; run \
             `UPDATE_IA_MAP=1 cargo test -p novo-workflow the_map_document` and commit it: {stale:?}"
        );
    }

    /// One home per command (readiness plan T3): a rail, centre, drawer or
    /// panel entry replaces the menu row. The exceptions are the schematic
    /// drawing tools, undo and redo and the Reports workspace rows: their menu row
    /// names the key, and the rail or top bar is only a shortcut to it.
    #[test]
    fn no_command_has_a_menu_row_and_a_second_home() {
        let allowed = [
            "edit.undo",
            "edit.redo",
            "tool.place",
            "tool.connect",
            "tool.cable",
            "draw.text",
            "proposal.accept_all",
            "draw.tidy",
            "xref.link",
            "wires.autopilot",
            "check.problems",
            "export.print_preview",
            "report.add_page",
            "view.bench",
            "view.build",
            "report.designer",
        ];
        let doubles: Vec<_> = COMMANDS
            .iter()
            .filter(|c| !allowed.contains(&c.id))
            .filter(|c| {
                let h = homes(c.id);
                h.iter().any(|x| x.kind() == HomeKind::Menu)
                    && h.iter().any(|x| !matches!(x.kind(), HomeKind::Menu))
            })
            .map(|c| c.id)
            .collect();
        assert!(doubles.is_empty(), "two homes: {doubles:?}");
    }

    #[test]
    fn a_command_moved_out_of_the_menus_has_a_home_elsewhere() {
        for id in menus::MOVED {
            assert!(
                RELOCATED.iter().any(|(i, _)| i == id),
                "{id} left the menus but no rail, centre or drawer toolbar lists it in RELOCATED"
            );
        }
    }

    #[test]
    fn the_census_counts_every_command_once_or_more() {
        let census = census();
        let total: usize = census.iter().map(|(_, n)| n).sum();
        assert!(total >= COMMANDS.len());
        let menu = census
            .iter()
            .find(|(k, _)| *k == HomeKind::Menu)
            .map(|(_, n)| *n);
        // The floor follows the menu budget (`menus::tests::menu_rows_stay_inside_the_budget`):
        // the design target is about 152 rows, so a count under 140 means the census lost the menus.
        assert!(menu.is_some_and(|n| n >= 140), "{census:?}");
    }
}
