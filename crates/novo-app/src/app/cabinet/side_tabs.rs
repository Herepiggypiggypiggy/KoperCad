//! The right-hand panel of the Cabinet workspace: Routes, Size enclosure and
//! Cut list are tabs of one panel, not three windows and a panel that fight
//! for the plate's room (readiness plan 4.5 item 3). The open flags that the
//! toolbar buttons, commands and lessons already set stay the truth; this
//! module keeps them to one at a time and draws the panel for the open one.

use eframe::egui;
use novo_core::{MountingPlate, Project, StructureId};
use novo_layout::sizing::SizingDevice;

use super::{
    self as cabinet, Ask, CabinetState, bar as cabinet_bar, routes as cabinet_routes,
    rules as cabinet_rules,
};
use crate::app::sizing::SizingState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SideTab {
    Routes,
    Size,
    Cut,
    Entries,
}

impl SideTab {
    const ALL: [SideTab; 4] = [
        SideTab::Routes,
        SideTab::Size,
        SideTab::Cut,
        SideTab::Entries,
    ];

    fn label(self) -> &'static str {
        match self {
            SideTab::Routes => "Routes",
            SideTab::Size => "Size",
            SideTab::Cut => "Cut list",
            SideTab::Entries => "Entries",
        }
    }

    /// The name lessons and the QA harness know the panel by.
    fn anchor(self) -> Option<(&'static str, &'static str)> {
        match self {
            SideTab::Routes => Some(("cabinet.routes_panel", "Routes")),
            SideTab::Size => Some(("cabinet.sizing", "Size enclosure")),
            // The toolbar's own anchor, "cabinet.cutlist", already stands for it.
            SideTab::Cut => None,
            SideTab::Entries => Some(("cabinet.entries_panel", "Entries")),
        }
    }
}

fn is_open(cabinet: &CabinetState, sizing: &SizingState, tab: SideTab) -> bool {
    match tab {
        SideTab::Routes => cabinet.routes,
        SideTab::Size => sizing.panel_open,
        SideTab::Cut => cabinet.rules.cut_open,
        SideTab::Entries => cabinet.entries_open,
    }
}

/// Opens `tab` and closes the other two, or closes all of them.
pub(in crate::app) fn set(
    cabinet: &mut CabinetState,
    sizing: &mut SizingState,
    tab: Option<SideTab>,
) {
    cabinet.routes = tab == Some(SideTab::Routes);
    sizing.panel_open = tab == Some(SideTab::Size);
    cabinet.rules.cut_open = tab == Some(SideTab::Cut);
    cabinet.entries_open = tab == Some(SideTab::Entries);
    cabinet.side_prev = tab;
}

/// The tab that is open. When several flags are set (a button, command or
/// lesson opened one more), the one that is new wins and the others close.
pub(in crate::app) fn current(
    cabinet: &mut CabinetState,
    sizing: &mut SizingState,
) -> Option<SideTab> {
    let on: Vec<SideTab> = SideTab::ALL
        .into_iter()
        .filter(|t| is_open(cabinet, sizing, *t))
        .collect();
    let keep = match on.as_slice() {
        [] => None,
        [one] => Some(*one),
        many => many
            .iter()
            .find(|t| Some(**t) != cabinet.side_prev)
            .or(many.first())
            .copied(),
    };
    if on.len() > 1 || keep != cabinet.side_prev {
        set(cabinet, sizing, keep);
    }
    keep
}

/// What the plate's other panels know that the Size tab needs.
pub(in crate::app) struct SizeInput<'a> {
    pub devices: &'a [SizingDevice],
    pub plate: Option<MountingPlate>,
    pub fit: Option<MountingPlate>,
    pub chip: Option<&'a (String, String)>,
    pub missing_loss: &'a [(u64, String)],
}

pub(in crate::app) struct SideOut {
    pub ask: Option<Ask>,
    /// A lesson the Size tab's chip asked to start.
    pub lesson: Option<String>,
}

/// Draws the panel for the open tab, with the tab row and a close button.
pub(in crate::app) fn show(
    ui: &mut egui::Ui,
    cabinet: &mut CabinetState,
    sizing: &mut SizingState,
    project: &Project,
    structure: Option<StructureId>,
    size: SizeInput<'_>,
) -> SideOut {
    let mut out = SideOut {
        ask: None,
        lesson: None,
    };
    let Some(tab) = current(cabinet, sizing) else {
        return out;
    };
    let mut choose = None;
    let mut close = false;
    let panel = egui::Panel::right("cabinet_side")
        .default_size(340.0)
        .size_range(260.0..=ui.available_width() * 0.6)
        .resizable(true)
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for t in SideTab::ALL {
                    if ui.selectable_label(t == tab, t.label()).clicked() {
                        choose = Some(t);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if novo_theme::widgets::icon_button(ui, novo_theme::icons::X, "Hide this panel")
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| match tab {
                    SideTab::Routes => match structure {
                        Some(s) => {
                            let overlay = cabinet.routes_cache.get(project, s);
                            out.ask = cabinet_routes::tab_body(ui, overlay, s);
                        }
                        None => {
                            ui.weak("No panel is shown");
                        }
                    },
                    SideTab::Size => {
                        out.lesson = crate::app::sizing::show_tab(
                            ui,
                            sizing,
                            size.devices,
                            size.plate,
                            size.fit,
                            size.chip,
                            size.missing_loss,
                        );
                    }
                    SideTab::Entries => match structure {
                        Some(s) => {
                            if let Some(view) = cabinet::entries::EntriesView::of(project, s) {
                                out.ask =
                                    cabinet::entries::tab_body(ui, &view, &mut cabinet.entries, s);
                                let loops = cabinet::hinge_loops::door_loops(project, s);
                                let door = cabinet::hinge_loops::has_door_devices(project, s);
                                if let Some(a) = cabinet::hinge_loops::section(ui, &loops, door, s)
                                {
                                    out.ask = Some(a);
                                }
                            } else {
                                ui.weak("The enclosure has no mounting plate yet");
                            }
                        }
                        None => {
                            ui.weak("No panel is shown");
                        }
                    },
                    SideTab::Cut => {
                        let lists = structure.and_then(|s| cabinet_rules::cut_lists(project, s));
                        if let Some(a) = cabinet_rules::show_cut_tab(ui, lists.as_ref()) {
                            out.ask = Some(a);
                        }
                    }
                });
        });
    if let Some((id, label)) = tab.anchor() {
        cabinet_bar::note_rect_in(ui, id, label, panel.response.rect, false);
    }
    if close {
        set(cabinet, sizing, None);
    } else if let Some(t) = choose.filter(|t| *t != tab) {
        set(cabinet, sizing, Some(t));
    }
    out
}
