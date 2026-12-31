//! Page templates: the `page.templates` command. A page that is drawn once (a motor starter with its
//! control, an emergency stop, a cover page) is kept under a name, and put into any project later,
//! with its devices, wires, texts and title. A template is a small project file in the person's own
//! folder, so it can be copied to a colleague and opened like any project.
//!
//! Where the user finds it: File > Import..., section Projects; the right-click menu of a page in
//! the Pages list; or Ctrl+K "page templates".

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::{PageId, PageKind, Project};
use novo_workflow::insert_pages::{Options, extract, offered};

use super::insert_pages::{carry_out, summary};
use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

const EXTENSION: &str = "kopercad";

/// The Page templates window while it is open.
pub(crate) struct PageTemplates {
    folder: PathBuf,
    /// The name and file of every template, by name.
    pub(super) list: Vec<(String, PathBuf)>,
    chosen: Option<usize>,
    /// The chosen template, read, or why it cannot be.
    read: Option<Result<Project, String>>,
    picture: PagePicture,
    /// The name to keep the page on screen under.
    pub(super) name: String,
}

/// Where the templates are kept: `KoperCAD\Pages` beside the person's macros.
fn folder() -> Option<PathBuf> {
    let macros = novo_parts::user_macros_dir()?;
    Some(macros.parent()?.join("Pages"))
}

/// The templates in `folder`, by name.
fn list(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<(String, PathBuf)> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
        .collect();
    out.sort_by_key(|(name, _)| name.to_lowercase());
    out
}

impl PageTemplates {
    fn at(folder: PathBuf, name: String) -> Self {
        PageTemplates {
            list: list(&folder),
            folder,
            chosen: None,
            read: None,
            picture: PagePicture::new(),
            name,
        }
    }

    /// Picks the template at `index` and reads it.
    pub(super) fn choose(&mut self, index: Option<usize>, app: &NovoApp) {
        self.chosen = index.filter(|&i| i < self.list.len());
        self.read = self
            .chosen
            .map(|i| novo_storage::ProjectFile::read(&self.list[i].1).map_err(|e| e.to_string()));
        if let Some(Ok(project)) = &self.read
            && let Some(page) = offered(project).first()
        {
            let scene = scene_of(project, *page, app.library()).into_scene();
            self.picture.set(scene, true);
        }
    }
}

impl NovoApp {
    pub(super) fn toggle_page_templates(&mut self) {
        if self.wb.engineering.page_templates.take().is_some() {
            return;
        }
        match folder() {
            Some(folder) => self.open_page_templates(folder),
            None => self.refuse(
                Level::Error,
                "Could not find your profile folder".to_owned(),
            ),
        }
    }

    /// Opens the window on the templates in `folder`.
    pub(super) fn open_page_templates(&mut self, folder: PathBuf) {
        let name = self
            .current_page
            .and_then(|p| self.backend.document()?.project().page(p))
            .map(|p| match p.title.trim() {
                "" => format!("Page {}", p.name),
                title => title.to_owned(),
            })
            .unwrap_or_default();
        let mut win = PageTemplates::at(folder, name);
        if !win.list.is_empty() {
            win.choose(Some(0), self);
        }
        self.wb.engineering.page_templates = Some(win);
    }

    /// Keeps `page` in the folder under the window's name. A name that is in use is refused: a
    /// template goes only when the person removes it.
    pub(super) fn keep_page(&mut self, win: &mut PageTemplates, page: PageId) {
        let name = super::workshop::clean(win.name.trim());
        let path = win.folder.join(format!("{name}.{EXTENSION}"));
        let result = (|| {
            if name.is_empty() {
                return Err("give the template a name".to_owned());
            }
            if path.exists() {
                return Err(format!("there is a template called {name} already"));
            }
            let project = self
                .backend
                .document()
                .ok_or("no project is open")?
                .project();
            let alone = extract(project, &name, &[page]).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&win.folder).map_err(|e| e.to_string())?;
            // Closed at once: a file that is open here cannot be read for its picture.
            let file = novo_storage::ProjectFile::create(&path, &alone);
            file.map(drop).map_err(|e| e.to_string())
        })();
        match result {
            Ok(()) => {
                win.list = list(&win.folder);
                let at = win.list.iter().position(|(_, p)| *p == path);
                win.choose(at, self);
                self.message(Level::Info, format!("{name} is kept as a page template"));
            }
            Err(e) => self.refuse(Level::Error, format!("Page template: {e}")),
        }
    }

    /// Puts the pages of `from` into the project as one undo step.
    pub(super) fn insert_template(&mut self, from: &Project, name: &str) {
        let pages = offered(from);
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        // A template is a circuit by itself: its links do not join those of the project.
        let options = Options::default();
        match doc.transact("Insert page template", |tx| {
            carry_out(tx, from, &pages, options)
        }) {
            Ok((done, changes)) => {
                self.changed_outside_canvas(&changes);
                if let Some(first) = done.pages.first() {
                    self.show_page(*first);
                }
                self.message(Level::Info, summary(&done, name));
            }
            Err(e) => self.refuse(Level::Error, format!("Page template: {e}")),
        }
    }

    pub(super) fn page_templates_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.page_templates.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let here = self
            .current_page
            .and_then(|p| project.page(p))
            .map(|p| (p.id, p.name.clone(), p.kind.clone()));
        let drawn = here
            .as_ref()
            .is_some_and(|(_, _, kind)| !matches!(kind, PageKind::Generated { .. }));
        let mut open = true;
        let (mut keep, mut insert, mut remove) = (false, false, false);
        let mut choose = None;
        super::panel::dialog(ctx, "Page templates", [860.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Keeps a page you drew under a name and puts it into any project later. \
Tags that are in use there get the next free number; wire numbers are given again. A template is a \
small project file in your own KoperCAD folder: open it like any project to change it.",
                );
                ui.horizontal(|ui| {
                    let page = here.as_ref().map_or("", |(_, name, _)| name.as_str());
                    ui.label(format!("Keep page {page} as"));
                    ui.add(egui::TextEdit::singleline(&mut win.name).desired_width(260.0));
                    let ready = drawn && !win.name.trim().is_empty();
                    keep = ui
                        .add_enabled(ready, egui::Button::new("Keep as template"))
                        .on_disabled_hover_text("Open a drawn page and give the template a name")
                        .clicked();
                });
                ui.separator();
                if win.list.is_empty() {
                    ui.weak("No templates yet. Keep the page on screen to make the first one.");
                    return;
                }
                let height = (ui.available_height() - 44.0).max(240.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(260.0);
                        egui::ScrollArea::vertical()
                            .max_height(height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (i, (name, _)) in win.list.iter().enumerate() {
                                    let on = win.chosen == Some(i);
                                    let row = egui::Button::selectable(on, name).truncate();
                                    if ui.add(row).clicked() {
                                        choose = Some(i);
                                    }
                                }
                            });
                    });
                    match &win.read {
                        Some(Err(why)) => {
                            let why =
                                egui::RichText::new(format!("This file cannot be read: {why}"));
                            ui.add(egui::Label::new(why.weak()).wrap());
                        }
                        Some(Ok(_)) => win.picture.show(ui, height),
                        None => {
                            ui.weak("Pick a template to see it");
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let readable = matches!(win.read, Some(Ok(_)));
                    insert = ui
                        .add_enabled_ui(readable, |ui| {
                            novo_theme::widgets::primary_button(ui, "Insert as new page")
                        })
                        .inner
                        .on_hover_text("One undo step")
                        .clicked();
                    remove = ui
                        .add_enabled(win.chosen.is_some(), egui::Button::new("Remove"))
                        .on_hover_text("Moves the file to the .trash folder beside the templates")
                        .clicked();
                });
            });
        if let Some(i) = choose {
            win.choose(Some(i), self);
        }
        if keep && let Some((page, ..)) = here {
            self.keep_page(&mut win, page);
        }
        if remove && let Some(i) = win.chosen {
            self.remove_template(&mut win, i);
        }
        if insert && let (Some(i), Some(Ok(from))) = (win.chosen, &win.read) {
            let name = win.list[i].0.clone();
            self.insert_template(from, &name);
            return;
        }
        if open {
            self.wb.engineering.page_templates = Some(win);
        }
    }

    pub(super) fn remove_template(&mut self, win: &mut PageTemplates, index: usize) {
        let Some((name, path)) = win.list.get(index).cloned() else {
            return;
        };
        let trash = win.folder.join(".trash");
        let free = (1..)
            .map(|n| match n {
                1 => format!("{name}.{EXTENSION}"),
                n => format!("{name} {n}.{EXTENSION}"),
            })
            .map(|file| trash.join(file))
            .find(|p| !p.exists());
        let moved = std::fs::create_dir_all(&trash).and_then(|()| match free {
            Some(to) => std::fs::rename(&path, to),
            None => Ok(()),
        });
        match moved {
            Ok(()) => self.message(Level::Info, format!("Template {name} removed")),
            Err(e) => self.refuse(Level::Error, format!("Template {name}: {e}")),
        }
        win.list = list(&win.folder);
        let next = index.min(win.list.len().saturating_sub(1));
        win.choose(Some(next), self);
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_page_is_kept_put_in_another_project_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let pages = dir.path().join("Pages");
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        d.frame();
        assert!(crate::app::workbench::app_runs("page.templates"));
        d.app.open_page_templates(pages.clone());
        d.frame();
        let page = d.app.current_page.unwrap();
        let mut win = d.app.wb.engineering.page_templates.take().unwrap();
        assert!(win.list.is_empty());
        win.name = "Pump: main/control".into();
        d.app.keep_page(&mut win, page);
        assert_eq!(win.list.len(), 1, "the name is made fit for a file");
        d.app.keep_page(&mut win, page);
        assert_eq!(win.list.len(), 1, "a template is not written over");

        let from = win.read.take().unwrap().unwrap();
        let before = d.doc().project().pages().count();
        d.app.insert_template(&from, "Pump");
        d.frame();
        assert_eq!(d.doc().project().pages().count(), before + 1);
        assert_eq!(d.doc().project().devices().count(), 2);
        d.app.run(&ctx, Action::Undo);
        assert_eq!(d.doc().project().pages().count(), before);

        d.app.remove_template(&mut win, 0);
        assert!(win.list.is_empty());
        assert_eq!(std::fs::read_dir(pages.join(".trash")).unwrap().count(), 1);
    }
}
