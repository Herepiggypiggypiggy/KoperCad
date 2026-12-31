//! Copy a group of pages: the `page.copy_group` command. The drawn pages of one function or
//! location come once more under another name, such as `=A2` after `=A1` for a second, equal
//! machine. The work is `novo_workflow::copy_group`.
//!
//! Where the user finds it: the Page table window > Copy a group..., or Ctrl+K "copy group".

use eframe::egui;
use novo_core::DeviceTag;
use novo_workflow::copy_group::{Group, copy_group, free_name, groups, problem};
use novo_workflow::insert_pages::Options;

use super::{Level, NovoApp};

/// The window while it is open.
#[derive(Default)]
pub(crate) struct CopyGroup {
    /// The group that is copied, by its name.
    from: Option<DeviceTag>,
    /// The name of the copy as typed.
    pub(super) name: String,
    join_links: bool,
}

fn count(n: usize) -> String {
    match n {
        1 => "1 page".to_owned(),
        n => format!("{n} pages"),
    }
}

impl NovoApp {
    fn page_groups(&self) -> Vec<Group> {
        self.backend
            .document()
            .map(|d| groups(d.project()))
            .unwrap_or_default()
    }

    /// Opens the window with the group of the page in sight.
    pub(super) fn open_copy_group(&mut self) {
        let all = self.page_groups();
        if all.is_empty() {
            self.message(
                Level::Info,
                "No page has a function or location yet, such as =A1. The Page table gives them one",
            );
            return;
        }
        let here = self.current_page.and_then(|id| {
            let page = self.backend.document()?.project().page(id)?;
            all.iter().find(|g| g.structure == page.structure)
        });
        let mut win = CopyGroup::default();
        self.choose_group(&mut win, here.unwrap_or(&all[0]));
        self.wb.engineering.copy_group = Some(win);
    }

    fn choose_group(&self, win: &mut CopyGroup, group: &Group) {
        if let Some(doc) = self.backend.document() {
            win.name = free_name(doc.project(), &group.structure).to_string();
        }
        win.from = Some(group.structure.clone());
    }

    /// Copies `group` as `name`. Says whether it did.
    pub(super) fn copy_page_group(&mut self, group: &Group, name: &str, join_links: bool) -> bool {
        let to = match DeviceTag::parse(name.trim()) {
            Ok(to) => to,
            Err(e) => {
                self.message(Level::Info, format!("{name}: {e}"));
                return false;
            }
        };
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let done = doc.transact("Copy a group of pages", |tx| {
            novo_examples::filing::ensure_nodes(tx, &to)?;
            copy_group(tx, group, &to, Options { join_links })
        });
        match done {
            Ok((done, changes)) => {
                self.changed_outside_canvas(&changes);
                if let Some(&first) = done.pages.first() {
                    self.show_page(first);
                }
                let mut text = format!(
                    "{} of {} copied as {to}, with {} devices",
                    count(done.pages.len()),
                    group.structure,
                    done.devices
                );
                if !done.links_renamed.is_empty() {
                    let links: Vec<String> = done
                        .links_renamed
                        .iter()
                        .map(|(a, b)| format!("{a} is {b} there"))
                        .collect();
                    text.push_str(&format!(". Links: {}", links.join(", ")));
                }
                self.message(Level::Info, text);
                true
            }
            Err(e) => {
                self.refuse(Level::Error, e.to_string());
                false
            }
        }
    }

    pub(super) fn copy_group_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.copy_group.take() else {
            return;
        };
        let all = self.page_groups();
        let from = all
            .iter()
            .find(|g| Some(&g.structure) == win.from.as_ref())
            .cloned();
        let trouble = match (&from, DeviceTag::parse(win.name.trim())) {
            (None, _) => Some("Choose the group".to_owned()),
            (_, Err(e)) => Some(e.to_string()),
            (Some(from), Ok(to)) => {
                let doc = self.backend.document();
                doc.and_then(|d| problem(d.project(), &from.structure, &to))
            }
        };
        let mut open = true;
        let mut choose = None;
        let mut copy = false;
        super::panel::dialog(ctx, "Copy a group of pages", [340.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Draws the pages of a function or location once more under another name. The \
devices keep their numbers: =A1-K1 becomes =A2-K1. Cables, wire numbers and the cabinet are not copied.",
                );
                ui.strong("Pages of");
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (i, group) in all.iter().enumerate() {
                            let button = egui::Button::new(group.structure.to_string())
                                .shortcut_text(count(group.pages.len()))
                                .selected(Some(&group.structure) == win.from.as_ref())
                                .min_size(egui::vec2(ui.available_width(), 28.0));
                            if ui.add(button).clicked() {
                                choose = Some(i);
                            }
                        }
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong("Copy as");
                    ui.add(egui::TextEdit::singleline(&mut win.name).desired_width(160.0));
                });
                ui.checkbox(
                    &mut win.join_links,
                    "Connect its links to those of the original",
                )
                .on_hover_text(
                    "Off: a link gets a name of its own in the copy. On: it is the same connection, \
such as one supply for both",
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    copy = ui
                        .add_enabled_ui(trouble.is_none(), |ui| {
                            novo_theme::widgets::primary_button(ui, "Copy the pages")
                        })
                        .inner
                        .clicked();
                    if let Some(why) = &trouble {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(why).color(ui.visuals().warn_fg_color),
                            )
                            .wrap(),
                        );
                    }
                });
            });
        if let Some(i) = choose {
            self.choose_group(&mut win, &all[i]);
        }
        if copy
            && let Some(from) = &from
            && self.copy_page_group(from, &win.name, win.join_links)
        {
            open = false;
        }
        if open {
            self.wb.engineering.copy_group = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_starter_example_gets_a_second_machine() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(crate::app::workbench::app_runs("page.copy_group"));
        d.app.run_command(&ctx, "page.copy_group", None);
        d.frame();
        let name = d
            .app
            .wb
            .engineering
            .copy_group
            .as_ref()
            .unwrap()
            .name
            .clone();
        assert_eq!(name, "=A2+CAB");
        let before = d.app.page_groups();
        assert!(d.app.copy_page_group(&before[0], &name, false));
        d.frame();
        let after = d.app.page_groups();
        assert_eq!(after.len(), before.len() + 1);
        let project = d.app.backend.document().unwrap().project();
        let motors = project
            .devices()
            .filter(|d| d.tag.to_string().ends_with("-M1"))
            .count();
        assert_eq!(motors, 2);
    }
}
