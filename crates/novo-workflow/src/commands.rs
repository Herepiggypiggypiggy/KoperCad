//! Every user command, as data. The keymap and the command field list
//! commands from here; with an empty query the command field lists them all
//! by group, which is the menu (there is no menu bar). Ids match the app
//! shell's action ids (`file.new`, ...).

use crate::keymap::{FAVOURITE_COMMANDS, Keymap};

/// One command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandInfo {
    /// Stable id, used by the keymap, recents and scripts.
    pub id: &'static str,
    pub label: &'static str,
    /// One of [`GROUPS`]; the empty command field lists commands by group.
    pub group: &'static str,
    /// Extra words the search matches ("renumber" also finds "numbering").
    pub keywords: &'static [&'static str],
    /// Phrases that make this command the verb of a typed command
    /// (`renumber page`, `export pdf`). Matched as whole words at the start
    /// of the query; what follows is the command's argument.
    pub verbs: &'static [&'static str],
    /// Values the command field offers as chips after the verb, so the
    /// command can be built by picking rows instead of typing.
    pub arguments: &'static [&'static str],
    /// What it needs before it can run.
    pub needs: Needs,
}

/// What a command needs to be available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    Project,
    Page,
    Selection,
    /// One selected device (rename, partner, references).
    Device,
    /// At least one selected device, in whichever view is showing (Show in ...).
    Devices,
    Undo,
    Redo,
    Clipboard,
    History(Direction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Back,
    Forward,
}

/// The state availability is decided on. The app fills it once per frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Context {
    pub has_project: bool,
    pub has_page: bool,
    pub selection: usize,
    /// Exactly one device is selected (or under the pointer for G).
    pub has_device: bool,
    /// One or more devices are selected in the view on screen.
    pub has_devices: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub clipboard: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Id prefix of the commands of the workspace on screen (`cabinet.`,
    /// `view.3d`): a match among them ranks first. Empty: no preference.
    pub workspace_prefix: &'static str,
    /// A lesson is running: its own commands (`learn.`) rank first among equal matches.
    pub lesson_running: bool,
}

/// Whether a command can run now; the error is the reason shown greyed in
/// menus and the palette.
pub fn availability(command: &CommandInfo, ctx: &Context) -> Result<(), &'static str> {
    let check = |ok: bool, reason| if ok { Ok(()) } else { Err(reason) };
    match command.needs {
        Needs::Nothing => Ok(()),
        Needs::Project => check(ctx.has_project, "No project is open"),
        Needs::Page => check(ctx.has_page, "No page is open"),
        Needs::Selection => check(ctx.selection > 0, "Nothing is selected"),
        Needs::Device => check(ctx.has_device, "Select one device first"),
        Needs::Devices => check(ctx.has_devices, "Select a device first"),
        Needs::Undo => check(ctx.can_undo, "Nothing to undo"),
        Needs::Redo => check(ctx.can_redo, "Nothing to redo"),
        Needs::Clipboard => check(ctx.clipboard, "The clipboard is empty"),
        Needs::History(Direction::Back) => check(ctx.can_go_back, "No earlier jump"),
        Needs::History(Direction::Forward) => check(ctx.can_go_forward, "No later jump"),
    }
}

/// Command groups, in the order the empty command field lists them.
pub const GROUPS: [&str; 7] = [
    "Project", "Draw", "Edit", "Navigate", "View", "Check", "Export",
];

const fn cmd(
    id: &'static str,
    label: &'static str,
    group: &'static str,
    keywords: &'static [&'static str],
    needs: Needs,
) -> CommandInfo {
    CommandInfo {
        id,
        label,
        group,
        keywords,
        verbs: &[],
        arguments: &[],
        needs,
    }
}

const fn with_arguments(mut info: CommandInfo, arguments: &'static [&'static str]) -> CommandInfo {
    info.arguments = arguments;
    info
}

const fn verb(mut info: CommandInfo, verbs: &'static [&'static str]) -> CommandInfo {
    info.verbs = verbs;
    info
}

mod cabinet_heat;
mod check;
mod draw;
mod edit;
mod export;
mod help_learn;
mod navigate;
mod project;
mod sim;
mod terminals;
mod view;

const AREAS: [&[CommandInfo]; 11] = [
    project::ENTRIES,
    draw::ENTRIES,
    edit::ENTRIES,
    terminals::ENTRIES,
    navigate::ENTRIES,
    view::ENTRIES,
    cabinet_heat::ENTRIES,
    sim::ENTRIES,
    help_learn::ENTRIES,
    check::ENTRIES,
    export::ENTRIES,
];

const TOTAL: usize = {
    let mut total = 0;
    let mut a = 0;
    while a < AREAS.len() {
        total += AREAS[a].len();
        a += 1;
    }
    total
};

/// Joins the area tables in order into one array.
const fn merge() -> [CommandInfo; TOTAL] {
    let mut all = [AREAS[0][0]; TOTAL];
    let mut n = 0;
    let mut a = 0;
    while a < AREAS.len() {
        let mut i = 0;
        while i < AREAS[a].len() {
            all[n] = AREAS[a][i];
            n += 1;
            i += 1;
        }
        a += 1;
    }
    all
}

/// Every command, by group (the tables of `commands/*.rs`, in order).
pub const COMMANDS: &[CommandInfo] = &merge();

/// The command with this id.
pub fn get(id: &str) -> Option<&'static CommandInfo> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Whether an id names a command, including the favourite slots, which are
/// keymap-only (the insert search shows them as its favourites row).
pub fn is_known(id: &str) -> bool {
    get(id).is_some() || FAVOURITE_COMMANDS.contains(&id)
}

/// Every keymap command that is not in [`COMMANDS`]; empty when the two
/// agree.
pub fn unknown_bindings(keymap: &Keymap) -> Vec<&'static str> {
    let mut out: Vec<_> = keymap
        .bindings()
        .iter()
        .map(|b| b.command)
        .filter(|id| !is_known(id))
        .collect();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_in_commands_need_a_selected_device() {
        let nothing = Context {
            has_project: true,
            has_page: true,
            ..Context::default()
        };
        let with_device = Context {
            has_devices: true,
            ..nothing
        };
        for id in ["nav.show_schematic", "nav.show_cabinet", "nav.show_3d"] {
            let info = COMMANDS.iter().find(|c| c.id == id).unwrap();
            assert_eq!(availability(info, &nothing), Err("Select a device first"));
            assert_eq!(availability(info, &with_device), Ok(()));
        }
    }

    #[test]
    fn ids_are_unique() {
        for (i, a) in COMMANDS.iter().enumerate() {
            assert!(
                COMMANDS[i + 1..].iter().all(|b| b.id != a.id),
                "duplicate {}",
                a.id
            );
        }
    }

    #[test]
    fn every_binding_names_a_command() {
        assert!(unknown_bindings(&Keymap::workflow()).is_empty());
    }

    #[test]
    fn groups_are_known_and_in_order() {
        let mut last = 0;
        for c in COMMANDS {
            let g = GROUPS.iter().position(|g| *g == c.group).expect(c.id);
            assert!(g >= last, "{} is out of group order", c.id);
            last = g;
        }
    }

    #[test]
    fn every_key_row_has_a_shortcut() {
        let map = Keymap::workflow();
        for id in [
            "view.command_palette",
            "edit.duplicate",
            "nav.all_references",
            "nav.back",
            "proposal.next",
            "check.next_problem",
            "view.devices_drawer",
            "view.focus",
        ] {
            assert!(map.shortcut_text(id).is_some(), "{id}");
        }
    }

    #[test]
    fn unavailable_commands_give_a_reason() {
        let undo = get("edit.undo").unwrap();
        assert_eq!(
            availability(undo, &Context::default()),
            Err("Nothing to undo")
        );
        let ctx = Context {
            can_undo: true,
            ..Context::default()
        };
        assert_eq!(availability(undo, &ctx), Ok(()));
    }
}
