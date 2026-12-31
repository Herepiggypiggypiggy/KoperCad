//! Saved crane configurations: the answers of the Crane project wizard under a name, kept in the
//! user's own data folder, to load again or to compare with the answers on screen. A
//! configuration is the generator's parameters as JSON, so loading it goes the same way a
//! project's kept answers do.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use novo_theme::widgets;
use serde_json::Value;

use super::crane_run::{Preview, crane_preview};
use super::wizard_window::WizardWindow;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::Answers;

/// One saved configuration.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SavedConfig {
    pub name: String,
    pub params: BTreeMap<String, Value>,
}

/// One line that differs between the answers on screen and a saved configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Difference {
    pub what: String,
    pub now: String,
    pub saved: String,
}

/// The folder of saved configurations: per user, never a system location.
pub(super) fn folder() -> Option<PathBuf> {
    novo_storage::profile::data_dir().map(|d| d.join("KoperCAD").join("crane-configurations"))
}

/// The file name of a configuration: the name with anything a file system may refuse replaced.
fn file_name(name: &str) -> Option<String> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| format!("{clean}.json"))
}

/// Writes the configuration; a configuration of the same name is replaced.
pub(super) fn save(dir: &Path, config: &SavedConfig) -> Result<(), String> {
    let file = file_name(&config.name).ok_or("Give the configuration a name")?;
    let body = serde_json::json!({ "name": config.name.trim(), "params": config.params });
    let text = serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(file), text).map_err(|e| e.to_string())
}

pub(super) fn delete(dir: &Path, name: &str) -> Result<(), String> {
    let file = file_name(name).ok_or("No such configuration")?;
    std::fs::remove_file(dir.join(file)).map_err(|e| e.to_string())
}

/// Every configuration that can be read, by name. A file that cannot be read is left out.
pub(super) fn list(dir: &Path) -> Vec<SavedConfig> {
    let mut out: Vec<SavedConfig> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| {
            let v: Value = serde_json::from_str(&text).ok()?;
            let name = v.get("name")?.as_str()?.to_owned();
            let params = v
                .get("params")?
                .as_object()?
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            Some(SavedConfig { name, params })
        })
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// The answers that differ, as the person reads them: `(label, value)` lines of both sides. A
/// question shown on one side only reads "-" on the other.
pub(super) fn answer_differences(
    now: &[(String, String)],
    saved: &[(String, String)],
) -> Vec<Difference> {
    let other: BTreeMap<&str, &str> = saved
        .iter()
        .map(|(l, v)| (l.as_str(), v.as_str()))
        .collect();
    let mine: BTreeMap<&str, &str> = now.iter().map(|(l, v)| (l.as_str(), v.as_str())).collect();
    let mut out = Vec::new();
    for (label, value) in now {
        let theirs = other.get(label.as_str()).copied().unwrap_or("-");
        if theirs != value {
            out.push(Difference {
                what: label.clone(),
                now: value.clone(),
                saved: theirs.to_owned(),
            });
        }
    }
    for (label, value) in saved {
        if !mine.contains_key(label.as_str()) {
            out.push(Difference {
                what: label.clone(),
                now: "-".to_owned(),
                saved: value.clone(),
            });
        }
    }
    out
}

/// The designed values that differ, and the page count.
pub(super) fn design_differences(now: &Preview, saved: &Preview) -> Vec<Difference> {
    let values = |p: &Preview| -> BTreeMap<String, String> {
        p.items
            .iter()
            .map(|i| {
                (
                    format!(
                        "Crane {}, {}, {}",
                        i.crane,
                        i.motion,
                        i.key.replace('_', " ")
                    ),
                    i.text.clone(),
                )
            })
            .collect()
    };
    let (mine, theirs) = (values(now), values(saved));
    let mut keys: Vec<&String> = mine.keys().chain(theirs.keys()).collect();
    keys.sort();
    keys.dedup();
    let dash = "-".to_owned();
    let mut out: Vec<Difference> = keys
        .into_iter()
        .filter(|k| mine.get(*k) != theirs.get(*k))
        .map(|k| Difference {
            what: k.clone(),
            now: mine.get(k).unwrap_or(&dash).clone(),
            saved: theirs.get(k).unwrap_or(&dash).clone(),
        })
        .collect();
    if now.pages.len() != saved.pages.len() {
        out.insert(
            0,
            Difference {
                what: "Pages".to_owned(),
                now: now.pages.len().to_string(),
                saved: saved.pages.len().to_string(),
            },
        );
    }
    out
}

/// What the "Saved" tab of the workspace remembers while the window is open.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The name typed for the next save.
    name: String,
    /// What the last action said.
    message: String,
    /// The configuration being compared, with what differs in the answers and in the design.
    compared: Option<Compared>,
}

#[derive(Debug)]
struct Compared {
    name: String,
    answers: Vec<Difference>,
    design: Vec<Difference>,
}

/// The answers of `window` with `params` loaded into the defaults.
fn answers_of(window: &WizardWindow, params: &BTreeMap<String, Value>) -> Answers {
    let picks = window.picks();
    let mut answers = window.wizard.defaults(GENERATORS);
    window.wizard.reconcile(&mut answers, GENERATORS, &picks);
    window.wizard.prefill(&mut answers, params, &picks);
    window.wizard.reconcile(&mut answers, GENERATORS, &picks);
    answers
}

fn lines(window: &WizardWindow, answers: &Answers) -> Vec<(String, String)> {
    window
        .wizard
        .review(answers, &window.picks())
        .into_iter()
        .map(|l| (l.label, l.value))
        .collect()
}

fn compare(
    window: &WizardWindow,
    preview: &Result<Preview, String>,
    content: &novo_addons::Content,
    config: &SavedConfig,
) -> Compared {
    let theirs = answers_of(window, &config.params);
    let answers = answer_differences(&lines(window, &window.answers), &lines(window, &theirs));
    let params = window.wizard.params_unchecked(&theirs, GENERATORS);
    let design = match (preview, crane_preview(content, &params)) {
        (Ok(now), Ok(saved)) => design_differences(now, &saved),
        _ => Vec::new(),
    };
    Compared {
        name: config.name.clone(),
        answers,
        design,
    }
}

/// The "Saved" tab: save the answers under a name, load one, or compare one with them.
pub(super) fn pane(
    ui: &mut egui::Ui,
    window: &mut WizardWindow,
    state: &mut State,
    preview: &Result<Preview, String>,
    content: &novo_addons::Content,
) {
    let pal = crate::theme::ui_palette();
    let Some(dir) = folder() else {
        ui.label("There is no folder of your own to keep configurations in.");
        return;
    };
    ui.label(
        egui::RichText::new("Keep these answers under a name, to use again or to compare.")
            .small()
            .color(pal.text_secondary),
    );
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .hint_text("Name")
                .desired_width((ui.available_width() - 70.0).max(80.0)),
        );
        if widgets::ghost_button(ui, "Save").clicked() {
            let config = SavedConfig {
                name: state.name.clone(),
                params: window.current_params(),
            };
            state.message = match save(&dir, &config) {
                Ok(()) => format!("Saved \"{}\"", config.name.trim()),
                Err(why) => why,
            };
        }
    });
    if !state.message.is_empty() {
        ui.label(
            egui::RichText::new(&state.message)
                .small()
                .color(pal.text_secondary),
        );
    }
    let mut load = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for config in list(&dir) {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&config.name).strong());
                ui.horizontal(|ui| {
                    if widgets::ghost_button(ui, "Load").clicked() {
                        load = Some(config.clone());
                    }
                    if widgets::ghost_button(ui, "Compare").clicked() {
                        state.compared = Some(compare(window, preview, content, &config));
                    }
                    if widgets::ghost_button(ui, "Delete").clicked() {
                        state.message = delete(&dir, &config.name)
                            .err()
                            .unwrap_or_else(|| format!("Deleted \"{}\"", config.name));
                        state.compared = None;
                    }
                });
            }
            if let Some(c) = &state.compared {
                ui.add_space(8.0);
                widgets::section_label(ui, &format!("Compared with {}", c.name));
                if c.answers.is_empty() && c.design.is_empty() {
                    ui.label("Nothing differs.");
                }
                for (title, rows) in [("Answers", &c.answers), ("Design values", &c.design)] {
                    if rows.is_empty() {
                        continue;
                    }
                    ui.label(egui::RichText::new(title).strong());
                    for d in rows {
                        ui.label(&d.what);
                        ui.label(
                            egui::RichText::new(format!("{}  (saved: {})", d.now, d.saved))
                                .small()
                                .color(pal.text_secondary),
                        );
                    }
                }
            }
        });
    if let Some(config) = load {
        window.answers = answers_of(window, &config.params);
        window.after_edit("");
        window.restore_estimates(&config.params);
        state.compared = None;
        state.message = format!("Loaded \"{}\"", config.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(name: &str, kg: u32) -> SavedConfig {
        SavedConfig {
            name: name.to_owned(),
            params: [("capacity".to_owned(), Value::from(kg))].into(),
        }
    }

    #[test]
    fn a_saved_configuration_reads_back_and_the_same_name_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &config("Hall 2: 5 t", 5000)).unwrap();
        save(dir.path(), &config("Hall 2: 5 t", 8000)).unwrap();
        save(dir.path(), &config("another", 100)).unwrap();
        let all = list(dir.path());
        assert_eq!(
            all,
            vec![config("another", 100), config("Hall 2: 5 t", 8000)]
        );
        delete(dir.path(), "another").unwrap();
        assert_eq!(list(dir.path()).len(), 1);
    }

    #[test]
    fn a_blank_name_is_refused_and_a_path_stays_inside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(save(dir.path(), &config("  ", 1)).is_err());
        save(dir.path(), &config("../../x", 1)).unwrap();
        assert_eq!(list(dir.path()).len(), 1);
    }

    #[test]
    fn only_the_answers_that_differ_are_listed() {
        let line = |l: &str, v: &str| (l.to_owned(), v.to_owned());
        let now = [line("Falls", "4"), line("Span", "12"), line("Radio", "On")];
        let saved = [line("Falls", "4"), line("Span", "18"), line("Lamp", "Off")];
        let d = answer_differences(&now, &saved);
        let what: Vec<&str> = d.iter().map(|d| d.what.as_str()).collect();
        assert_eq!(what, ["Span", "Radio", "Lamp"]);
        assert_eq!((d[1].saved.as_str(), d[2].now.as_str()), ("-", "-"));
    }
}
