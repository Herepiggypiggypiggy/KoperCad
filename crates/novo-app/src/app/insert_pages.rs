//! Insert pages from another project: the `file.import_pages` command. Pick a project file, tick
//! the pages, look at them, and Insert puts them in this project as one undo step, with their
//! devices, wires, terminals and texts. The work is `novo_workflow::insert_pages`; the other file
//! is only read.
//!
//! Where the user finds it: File > Import..., section Projects, or Ctrl+K "insert pages".

use std::path::Path;

use eframe::egui;
use novo_core::{PageId, Project, Tx};
use novo_workflow::insert_pages::{Inserted, Options, insert_pages, offered};

use super::learn::files::FileWork;
use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// The Insert pages window while it is open.
pub(crate) struct InsertPages {
    file: String,
    from: Project,
    /// The pages of the other project, and whether each is wanted.
    pub(super) pages: Vec<(PageId, String, bool)>,
    /// The page in the picture, and the one it was drawn for.
    look: Option<PageId>,
    drawn: Option<PageId>,
    pub(super) options: Options,
    picture: PagePicture,
}

pub(super) fn carry_out(
    tx: &mut Tx<'_>,
    from: &Project,
    pages: &[PageId],
    options: Options,
) -> novo_core::Result<Inserted> {
    for page in pages.iter().filter_map(|p| from.page(*p)) {
        novo_examples::filing::ensure_nodes(tx, &page.structure)?;
    }
    insert_pages(tx, from, pages, options)
}

fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// The outcome in one line, with what got another name.
pub(super) fn summary(done: &Inserted, file: &str) -> String {
    let mut text = format!(
        "{} from {file} inserted, with {}",
        count(done.pages.len(), "page", "pages"),
        count(done.devices, "device", "devices")
    );
    let some = |list: Vec<String>| {
        let more = list.len().saturating_sub(4);
        let mut shown = list.into_iter().take(4).collect::<Vec<_>>().join(", ");
        if more > 0 {
            shown.push_str(&format!(" and {more} more"));
        }
        shown
    };
    if !done.renamed.is_empty() {
        let list = done
            .renamed
            .iter()
            .map(|(a, b)| format!("{a} is now {b}"))
            .collect();
        text.push_str(&format!(". Tags in use here: {}", some(list)));
    }
    if !done.links_renamed.is_empty() {
        let list = done
            .links_renamed
            .iter()
            .map(|(a, b)| format!("{a} is now {b}"))
            .collect();
        text.push_str(&format!(". Links in use here: {}", some(list)));
    }
    text
}

impl NovoApp {
    /// Asks for the other project.
    pub(super) fn insert_pages(&mut self) {
        if let Some(path) = self.pick_project("Insert pages from another project") {
            self.insert_pages_from(&path);
        }
    }

    /// Reads the project at `path` and opens the window on its pages.
    pub fn insert_pages_from(&mut self, path: &Path) -> bool {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let from = match novo_storage::ProjectFile::read(path) {
            Ok(from) => from,
            Err(e) => {
                self.refuse(Level::Error, format!("{file} cannot be read: {e}"));
                return false;
            }
        };
        let pages: Vec<(PageId, String, bool)> = offered(&from)
            .into_iter()
            .filter_map(|id| {
                let page = from.page(id)?;
                let mut name = format!("{}{}", page.structure, page.name);
                if !page.structure.is_empty() {
                    name = format!("{}/{}", page.structure, page.name);
                }
                if !page.title.is_empty() {
                    name.push_str(&format!("  {}", page.title));
                }
                Some((id, name, false))
            })
            .collect();
        if pages.is_empty() {
            self.message(Level::Info, format!("{file} has no drawn pages"));
            return false;
        }
        self.wb.engineering.insert_pages = Some(InsertPages {
            file,
            look: pages.first().map(|p| p.0),
            from,
            pages,
            drawn: None,
            options: Options::default(),
            picture: PagePicture::new(),
        });
        true
    }

    fn apply_insert_pages(&mut self, win: &InsertPages) {
        let wanted: Vec<PageId> = win.pages.iter().filter(|p| p.2).map(|p| p.0).collect();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Insert pages", |tx| {
            carry_out(tx, &win.from, &wanted, win.options)
        }) {
            Ok((done, changes)) => {
                self.changed_outside_canvas(&changes);
                if let Some(first) = done.pages.first() {
                    self.show_page(*first);
                }
                self.learn_file(FileWork::Read, "file.import_pages");
                self.message(Level::Info, summary(&done, &win.file));
            }
            Err(e) => self.refuse(Level::Error, e.to_string()),
        }
    }

    pub(super) fn insert_pages_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.insert_pages.take() else {
            return;
        };
        if self.backend.document().is_none() {
            return;
        }
        if win.drawn != win.look
            && let Some(page) = win.look
        {
            let scene = scene_of(&win.from, page, self.library()).into_scene();
            win.picture.set(scene, true);
            win.drawn = win.look;
        }
        let mut open = true;
        let mut apply = false;
        super::panel::dialog(ctx, "Insert pages", [860.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Copies pages of another project into this one, with their devices, parts, \
wires, terminals and texts. A tag or page number that is in use here gets the next free one. A \
device drawn on several of the chosen pages stays one device. Cables, the cabinet and wire numbers \
stay behind.",
                );
                ui.horizontal(|ui| {
                    ui.label("From");
                    ui.strong(&win.file);
                    let all = win.pages.iter().all(|p| p.2);
                    let word = if all { "None" } else { "All" };
                    if ui.button(word).clicked() {
                        win.pages.iter_mut().for_each(|p| p.2 = !all);
                    }
                });
                ui.add_space(4.0);
                let height = (ui.available_height() - 70.0).max(240.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        egui::ScrollArea::vertical()
                            .max_height(height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (id, name, wanted) in &mut win.pages {
                                    ui.horizontal(|ui| {
                                        if ui.checkbox(wanted, "").changed() {
                                            win.look = Some(*id);
                                        }
                                        let on = win.look == Some(*id);
                                        let label = egui::Button::selectable(on, &*name).truncate();
                                        if ui.add(label).clicked() {
                                            win.look = Some(*id);
                                        }
                                    });
                                }
                            });
                    });
                    win.picture.show(ui, height);
                });
                ui.add_space(4.0);
                ui.checkbox(
                    &mut win.options.join_links,
                    "Connect interruption points that have the same name here",
                )
                .on_hover_text(
                    "Off: an interruption point whose name is in use here gets another name, so \
                     no circuit is connected by accident",
                );
                ui.add_space(4.0);
                let n = win.pages.iter().filter(|p| p.2).count();
                let word = match n {
                    0 => "Insert".to_owned(),
                    n => format!("Insert {}", count(n, "page", "pages")),
                };
                apply = ui
                    .add_enabled_ui(n > 0, |ui| novo_theme::widgets::primary_button(ui, &word))
                    .inner
                    .on_hover_text("One undo step")
                    .on_disabled_hover_text("Tick the pages to insert first")
                    .clicked();
            });
        if apply {
            self.apply_insert_pages(&win);
            return;
        }
        if open {
            self.wb.engineering.insert_pages = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_page_of_a_saved_project_comes_in_with_a_free_tag() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        d.frame();
        let project = d.app.backend.document().unwrap().project().clone();
        let path = dir.path().join("other.kopercad");
        novo_storage::ProjectFile::create(&path, &project).unwrap();

        assert!(crate::app::workbench::app_runs("file.import_pages"));
        assert!(d.app.insert_pages_from(&path));
        d.frame();
        let mut win = d.app.wb.engineering.insert_pages.take().unwrap();
        assert!(win.pages.iter().all(|p| !p.2), "nothing is ticked at first");
        win.pages[0].2 = true;
        d.app.apply_insert_pages(&win);
        d.frame();
        let now = d.app.backend.document().unwrap().project();
        assert_eq!(now.pages().count(), project.pages().count() + 1);
        let mut tags: Vec<String> = now.devices().map(|d| d.tag.to_string()).collect();
        tags.sort();
        tags.dedup();
        assert_eq!(tags.len(), 2, "{tags:?}");
        d.app.run(&ctx, Action::Undo);
        d.frame();
        let now = d.app.backend.document().unwrap().project();
        assert_eq!(now.pages().count(), project.pages().count());
    }

    #[test]
    fn a_file_that_is_no_project_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        let path = dir.path().join("notes.kopercad");
        std::fs::write(&path, "no project").unwrap();
        assert!(!d.app.insert_pages_from(&path));
        assert!(d.app.wb.engineering.insert_pages.is_none());
    }
}
