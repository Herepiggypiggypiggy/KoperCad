//! Tips and hints (docs/design/discoverability.md layers 3 and 4).
//!
//! [`tip_text`] gives a control its tooltip with the key read from the
//! live keymap, so a remapped key reads right and no key is typed by hand.
//! Hints teach once: each has an id, a command that follows it, and a
//! counter in `Settings::hints_seen`; after [`HINT_LIMIT`] follows it stops
//! showing. Help > Show hints again clears the counters.

use eframe::egui;
use novo_theme::kit::Tooltip;
use novo_workflow::keymap::Keymap;

use super::NovoApp;
use crate::settings::{HINT_LIMIT, Settings};

/// A hint that teaches a command and fades once it has been used.
pub(super) struct Hint {
    /// Stable key in `Settings::hints_seen`.
    pub id: &'static str,
    /// The command that follows the hint; running it counts one use.
    pub command: &'static str,
    /// The text, with `{key}` for the command's key.
    pub text: &'static str,
}

/// Every hint, declared next to its text so a new hint is one line.
pub(super) const HINTS: &[Hint] = &[
    Hint {
        id: "empty_page",
        command: "tool.place",
        text: "Press {key} to place a symbol · {keys} for keys",
    },
    Hint {
        id: "first_wire",
        command: "tool.connect",
        text: "Press {key} to connect pins · click one pin, then another",
    },
    Hint {
        id: "empty_3d",
        command: "cabinet.place-all",
        text: "Nothing is on the plate yet · {key} places all devices",
    },
];

/// `Label · Key`, or just the label when the command has no key.
#[cfg(test)]
pub(crate) fn tip_text(keymap: &Keymap, label: &str, command: &str) -> String {
    match keymap.shortcut_text(command) {
        Some(key) => format!("{label} · {key}"),
        None => label.to_owned(),
    }
}

/// The rich tooltip of a control that runs `command`: its name, the live key
/// and, when the command's own name says more than `label`, that line.
pub(super) fn rich(keymap: &Keymap, label: &str, command: &str) -> Tooltip {
    let line = novo_workflow::commands::get(command)
        .map(|c| c.label)
        .filter(|l| !l.eq_ignore_ascii_case(label))
        .unwrap_or_default();
    Tooltip::new(label)
        .key(keymap.shortcut_text(command).as_deref())
        .line(line)
}

/// Commands whose tooltips are drawn where the keymap is out of reach (a
/// free function with only the `Ui`); [`publish_keys`] puts their keys in
/// the egui context each frame and [`hover`] reads them back.
pub(super) const TIP_COMMANDS: &[&str] = &[
    "view.3d_door",
    "heat.toggle",
    "view.cabinet_table",
    "sim.live",
    "cabinet.rails",
    "view.command_palette",
    "edit.undo",
    "edit.rotate",
    "edit.escape",
];

type TipKeys = std::sync::Arc<std::collections::BTreeMap<&'static str, String>>;

fn tip_keys_id() -> egui::Id {
    egui::Id::new("tip_keys")
}

/// The live keys of [`TIP_COMMANDS`], for [`hover`].
pub(super) fn publish_keys(ctx: &egui::Context, keymap: &Keymap) {
    let keys: std::collections::BTreeMap<_, _> = TIP_COMMANDS
        .iter()
        .filter_map(|c| keymap.shortcut_text(c).map(|k| (*c, k)))
        .collect();
    ctx.data_mut(|d| d.insert_temp(tip_keys_id(), TipKeys::new(keys)));
}

/// The live key of a [`TIP_COMMANDS`] command, or `fallback` when it has none.
pub(super) fn key_or(ctx: &egui::Context, command: &str, fallback: &str) -> String {
    debug_assert!(
        TIP_COMMANDS.contains(&command),
        "add `{command}` to TIP_COMMANDS"
    );
    ctx.data(|d| d.get_temp::<TipKeys>(tip_keys_id()))
        .and_then(|keys| keys.get(command).cloned())
        .unwrap_or_else(|| fallback.to_owned())
}

/// `Label · Key` for a [`TIP_COMMANDS`] command, from any drawing code
/// that has the context. Never type a key into a tooltip: add the command
/// to the list and call this.
pub(super) fn hover(ctx: &egui::Context, label: &str, command: &str) -> String {
    debug_assert!(
        TIP_COMMANDS.contains(&command),
        "add `{command}` to TIP_COMMANDS"
    );
    let key = ctx
        .data(|d| d.get_temp::<TipKeys>(tip_keys_id()))
        .and_then(|keys| keys.get(command).cloned());
    match key {
        Some(key) => format!("{label} · {key}"),
        None => label.to_owned(),
    }
}

/// A hint's text with its key filled in.
pub(super) fn hint_text(keymap: &Keymap, hint: &Hint) -> String {
    let key = keymap
        .shortcut_text(hint.command)
        .unwrap_or_else(|| "Ctrl+K".to_owned());
    let sheet = keymap
        .shortcut_text("view.shortcuts")
        .unwrap_or_else(|| "Ctrl+K".to_owned());
    hint.text.replace("{key}", &key).replace("{keys}", &sheet)
}

/// Whether a hint still shows.
pub(super) fn hint_due(settings: &Settings, id: &str) -> bool {
    settings.hints_seen.get(id).copied().unwrap_or(0) < HINT_LIMIT
}

/// From this many texts a page without symbols counts as written, not empty.
const TEXT_PAGE: usize = 5;

/// What a page still needs said (see [`NovoApp::empty_page_hint`]).
pub(super) fn page_hint(
    settings: &Settings,
    keymap: &Keymap,
    project: &novo_core::Project,
    page: novo_core::PageId,
) -> Option<String> {
    // A generated page is a table the program draws; nothing is placed on it.
    if project
        .page(page)
        .is_some_and(|p| matches!(p.kind, novo_core::PageKind::Generated { .. }))
    {
        return None;
    }
    // Nor on a page the Factory builder wrote: its text is the content.
    if project
        .texts()
        .any(|t| t.page == page && t.properties.contains_key("site.text"))
    {
        return None;
    }
    let symbols = project.symbols().filter(|s| s.page == page).count();
    // A page of text (a list, a data sheet) is not waiting for its first symbol.
    if symbols == 0 && project.texts().filter(|t| t.page == page).count() >= TEXT_PAGE {
        return None;
    }
    // Nothing on a floor plan is wired pin to pin, and its first move is
    // not the general one.
    if project
        .page(page)
        .is_some_and(|p| novo_checks::plan::scale_of(p).is_some())
    {
        return (symbols == 0).then(|| {
            "Import a drawing and place sockets and lights with the Floor plan panel".to_owned()
        });
    }
    let id = match symbols {
        0 => "empty_page",
        1 => return None,
        _ if project.wires().any(|w| w.page == page) => return None,
        _ => "first_wire",
    };
    let hint = HINTS.iter().find(|h| h.id == id)?;
    hint_due(settings, id).then(|| hint_text(keymap, hint))
}

/// The hint for a 3D view whose plate holds no devices, while it is due.
pub(super) fn empty_3d_hint(
    settings: &Settings,
    keymap: &Keymap,
    project: &novo_core::Project,
    enclosure: novo_core::StructureId,
) -> Option<String> {
    let hint = HINTS.iter().find(|h| h.id == "empty_3d")?;
    if !hint_due(settings, hint.id) {
        return None;
    }
    let layout = novo_layout::model::load(project, enclosure)?;
    layout
        .placements
        .is_empty()
        .then(|| hint_text(keymap, hint))
}

impl NovoApp {
    /// A control's tooltip and its lesson anchor in one call: the tooltip
    /// reads `Label · Key` from the live keymap, and `anchor` (an id in
    /// the Learn anchor list) lets a lesson point at the control. Every
    /// new control with a command goes through this, so its key and its
    /// findability are never typed by hand.
    pub(super) fn tip(
        &mut self,
        response: egui::Response,
        anchor: &str,
        label: &str,
        command: &str,
    ) -> egui::Response {
        self.anchor_response(anchor, &response, label);
        rich(&self.wb.keymap, label, command).show(response)
    }

    /// A command ran: counts a use for the hint that teaches it.
    pub(super) fn hint_command_run(&mut self, command: &str) {
        for hint in HINTS.iter().filter(|h| h.command == command) {
            let n = self
                .settings
                .hints_seen
                .entry(hint.id.to_owned())
                .or_insert(0);
            *n = (*n + 1).min(HINT_LIMIT);
        }
    }

    /// The hint for the page being drawn, while it is still due: the first
    /// move on an empty page, the first wire once two symbols sit there.
    pub(super) fn empty_page_hint(&self) -> Option<String> {
        let page = self.current_page()?;
        let project = self.backend.document()?.project();
        page_hint(&self.settings, &self.wb.keymap, project, page)
    }

    /// A quiet line in the middle of an empty sheet naming the first move,
    /// gone with the first symbol. It is only text on the canvas: no
    /// control, no click.
    pub(super) fn empty_sheet_ghost(&self, ctx: &egui::Context, canvas: egui::Rect) {
        let Some(hint) = self.empty_page_hint() else {
            return;
        };
        let Some(page) = self.current_page() else {
            return;
        };
        let Some(document) = self.backend.document() else {
            return;
        };
        // Not beside a lesson: its card says what to do, and the line crossed
        // the box the lesson draws on the sheet (FW-28).
        if self.learn.running().is_some() {
            return;
        }
        // Only a bare sheet: a hint for the first wire belongs in the bar.
        if document.project().symbols().any(|s| s.page == page) {
            return;
        }
        // Not while a tool is in hand (a symbol on the pointer is drawn over
        // this text, and the hint has been followed).
        if self
            .canvas
            .schematic_ref()
            .is_some_and(|v| v.editor.tool_active())
        {
            return;
        }
        // A lesson says what to do itself, and its frame would cross this text
        // (PW-C-086).
        if self.learn.running().is_some() {
            return;
        }
        // The Export or Import centre lies over the sheet: its tiles keep
        // their room.
        if self.wb.shell.centre.is_some() {
            return;
        }
        let palette = crate::theme::ui_palette();
        let second = "Or press Ctrl+K and type: motor starter";
        // Behind windows and popups: the Parts window and the like cover it.
        egui::Area::new(egui::Id::new("empty_sheet_ghost"))
            .order(egui::Order::Background)
            .interactable(false)
            .fixed_pos(canvas.center())
            .pivot(egui::Align2::CENTER_CENTER)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(hint)
                            .size(18.0)
                            .color(palette.text_secondary),
                    );
                    ui.label(egui::RichText::new(second).color(palette.text_secondary));
                });
            });
    }

    /// `help.show_hints`: every hint shows again.
    pub(super) fn show_hints_again(&mut self) {
        self.settings.hints_seen.clear();
        self.message(
            super::Level::Info,
            "Hints will show again until you have used them",
        );
    }
}

#[cfg(test)]
mod tests;
