//! Cogs: device behaviour for the live view (`sim.cogs`, Simulate > Cogs).
//!
//! A cog is a `.cog.toml` file and a Structured Text program that say how a
//! device behaves: which terminals it senses, which contacts it switches,
//! which terminal it drives. Devices that share behaviour share one file.
//! The engine is `novo_sim::cog`; this module is the window (the library
//! folder, assigning a cog to the selected device, a monitor of what each
//! cog senses and does) and the glue that lets the live view run them.
//!
//! Cog files are shared between people, so they are untrusted: the engine
//! runs them in the sandboxed interpreter with a tight watchdog and refuses
//! anything outside the cog's own folder. The project keeps a copy of every
//! cog it uses (project properties `cog:<file>` and `cog:<file>:st`), so a
//! project opens and runs on another computer without the library folder.
//! Credit: the idea of cogs came from the GitHub user thetooth.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::{DeviceId, Project, Value};
use novo_sim::cog::{
    COG_KEY, Cog, CogBench, CogError, clean, embedded, list_cogs, load_cog, st_key, toml_key,
};

use super::{Level, NovoApp};
use novo_theme::kit::{SimRunState, SimSection, sim_run_bar, sim_section, switch};

/// The cogs that ship with the program, as `(file, program file, texts)`.
const EXAMPLES: [(&str, &str, &str, &str); 5] = [
    (
        "safety-relay-2ch.cog.toml",
        "safety-relay-2ch.st",
        include_str!("../../../assets/cogs/safety-relay-2ch.cog.toml"),
        include_str!("../../../assets/cogs/safety-relay-2ch.st"),
    ),
    (
        "pnoz-x3p.cog.toml",
        "pnoz-x3p.st",
        include_str!("../../../assets/cogs/pnoz-x3p.cog.toml"),
        include_str!("../../../assets/cogs/pnoz-x3p.st"),
    ),
    (
        "on-delay-relay.cog.toml",
        "on-delay-relay.st",
        include_str!("../../../assets/cogs/on-delay-relay.cog.toml"),
        include_str!("../../../assets/cogs/on-delay-relay.st"),
    ),
    (
        "phase-monitor-relay.cog.toml",
        "phase-monitor-relay.st",
        include_str!("../../../assets/cogs/phase-monitor-relay.cog.toml"),
        include_str!("../../../assets/cogs/phase-monitor-relay.st"),
    ),
    (
        "ats-3p.cog.toml",
        "ats-3p.st",
        include_str!("../../../assets/cogs/ats-3p.cog.toml"),
        include_str!("../../../assets/cogs/ats-3p.st"),
    ),
];

/// The folder the person's own cogs live in.
#[cfg(not(test))]
pub(in crate::app) fn cog_folder() -> Option<PathBuf> {
    novo_storage::profile::data_dir().map(|d| d.join("KoperCAD").join("cogs"))
}

/// In a test: a folder of its own (each test runs on its own thread), so a test neither reads what
/// the person allowed nor writes an allowance or a cog into their profile.
#[cfg(test)]
pub(in crate::app) fn cog_folder() -> Option<PathBuf> {
    let name = format!(
        "kopercad-test-cogs-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    Some(std::env::temp_dir().join(name.replace(['(', ')'], "")))
}

/// True when the copy is byte for byte one of the cogs that ship with the program (the shipped
/// examples carry these), so it needs no allowance. Any other text, however similar, does.
fn is_shipped(cog: &Cog) -> bool {
    use sha2::{Digest, Sha256};
    // Line ends do not matter: a Windows checkout may turn the shipped texts into CRLF.
    let id = |toml: &str, st: &str| -> String {
        let mut h = Sha256::new();
        h.update(toml.replace("\r\n", "\n").as_bytes());
        h.update([0u8]);
        h.update(st.replace("\r\n", "\n").as_bytes());
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    };
    let this = id(&cog.toml, &cog.st);
    EXAMPLES.iter().any(|(_, _, toml, st)| id(toml, st) == this)
}

/// A copy runs when it is the one in the person's own cogs folder, it ships with the program,
/// or they allowed it.
fn trusted(
    library: &[(String, Result<Cog, CogError>)],
    allowed: &std::collections::BTreeSet<String>,
    file: &str,
    cog: &Cog,
) -> bool {
    allowed.contains(&trust_id(cog))
        || is_shipped(cog)
        || library
            .iter()
            .any(|(n, r)| n == file && r.as_ref().is_ok_and(|c| trust_id(c) == trust_id(cog)))
}

/// Finds the cog a device names: the project's own copy when it is allowed, else the cogs folder.
fn resolve(
    library: &[(String, Result<Cog, CogError>)],
    allowed: &std::collections::BTreeSet<String>,
    project: &Project,
    file: &str,
) -> Result<Cog, String> {
    if let Some(copy) = embedded(project, file) {
        return match copy {
            Ok(cog) if trusted(library, allowed, file, &cog) => Ok(cog),
            Ok(_) => Err("came with the project: allow it in Cogs first".into()),
            Err(e) => Err(e.to_string()),
        };
    }
    match library.iter().find(|(n, _)| n == file) {
        Some((_, Ok(cog))) => Ok(cog.clone()),
        Some((_, Err(e))) => Err(e.to_string()),
        None => Err("not found in the project or the cogs folder".into()),
    }
}

/// The cogs a walkthrough run may use: the same rule as the live view (the project's copy runs
/// only when allowed or identical to the one in the cogs folder), read from disk now.
pub(crate) fn walkthrough_cogs(project: &Project) -> impl Fn(&str) -> Result<Cog, String> + '_ {
    let folder = cog_folder();
    let library = folder.as_deref().map(list_cogs).unwrap_or_default();
    let allowed = folder.as_deref().map(read_allowed).unwrap_or_default();
    move |file| resolve(&library, &allowed, project, file)
}

/// What the live view keeps about cogs.
#[derive(Default)]
pub(crate) struct CogsLive {
    pub(super) window: bool,
    /// The window opened by itself to ask about a program: it closes once that is answered.
    asked: bool,
    bench: CogBench,
    folder: Option<PathBuf>,
    library: Vec<(String, Result<Cog, CogError>)>,
    loaded: bool,
    /// The project revision the bench was bound for.
    synced: Option<u64>,
    /// The digest of the copy each cog has in the open project.
    copies: std::collections::BTreeMap<String, u64>,
    /// What the last import or example write said.
    note: String,
    /// Digests of embedded copies the person has allowed (kept in `trusted.txt` of the cogs folder).
    allowed: std::collections::BTreeSet<String>,
    /// Cogs that came with the open project and have not been allowed yet: file, digest, summary.
    pending: Vec<(String, String, String)>,
    /// Display section: hide the variables line under each running cog.
    hide_variables: bool,
}

/// The file in the cogs folder that remembers which embedded copies were allowed.
const TRUST_FILE: &str = "trusted.txt";

fn read_allowed(folder: &std::path::Path) -> std::collections::BTreeSet<String> {
    std::fs::read_to_string(folder.join(TRUST_FILE))
        .unwrap_or_default()
        .lines()
        .take(4096)
        .map(|l| l.trim().to_owned())
        .filter(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit()))
        .collect()
}

/// SHA-256 of the two texts: what "allowed" means, so a lookalike cannot borrow an allowance.
fn trust_id(cog: &Cog) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(cog.toml.as_bytes());
    h.update([0u8]);
    h.update(cog.st.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// One line for the confirmation row: what the cog binds and how big its program is.
fn summary(cog: &Cog) -> String {
    format!(
        "{} in, {} out, program {} bytes",
        cog.spec.inputs.len(),
        cog.spec.outputs.len(),
        cog.st.len()
    )
}

impl CogsLive {
    /// Reads the library folder again.
    pub(super) fn reload(&mut self) {
        self.folder = cog_folder();
        self.library = self.folder.as_deref().map(list_cogs).unwrap_or_default();
        self.allowed = self.folder.as_deref().map(read_allowed).unwrap_or_default();
        self.loaded = true;
        // Devices that name a library cog bind to the new text.
        self.synced = None;
    }

    /// Binds the bench to the project when it changed. True when any device
    /// runs a cog.
    pub(crate) fn sync(&mut self, project: &Project) -> bool {
        if !self.loaded {
            self.reload();
        }
        if self.synced != Some(project.revision()) {
            let library = &self.library;
            let allowed = &self.allowed;
            let mut pending: Vec<(String, String, String)> = Vec::new();
            self.bench
                .sync(project, &|file| resolve(library, allowed, project, file));
            for device in project.devices() {
                let Some(Value::Text(t)) = device.properties.get(COG_KEY) else {
                    continue;
                };
                let file = t.trim().to_owned();
                if let Some(Ok(cog)) = embedded(project, &file)
                    && !trusted(library, allowed, &file, &cog)
                    && !pending
                        .iter()
                        .any(|(f, d, _)| *f == file && *d == trust_id(&cog))
                    && pending.len() < 16
                {
                    pending.push((file, trust_id(&cog), summary(&cog)));
                }
            }
            if !pending.is_empty() && pending != self.pending {
                self.asked = !self.window;
                self.window = true;
            } else if pending.is_empty() && std::mem::take(&mut self.asked) {
                self.window = false;
            }
            self.pending = pending;
            self.copies = self
                .bench
                .devices()
                .filter_map(|d| match project.device(d)?.properties.get(COG_KEY) {
                    Some(Value::Text(t)) => Some(t.trim().to_owned()),
                    _ => None,
                })
                .filter_map(|file| {
                    let cog = embedded(project, &file)?.ok()?;
                    Some((file, cog.digest))
                })
                .collect();
            self.synced = Some(project.revision());
        }
        !self.bench.is_empty()
    }

    /// Says so when the project runs its own copy of a cog that differs from the one in your
    /// cogs folder (a project from someone else can carry a cog of a familiar name).
    fn provenance(&self, file: &str) -> Option<&'static str> {
        let copy = self.copies.get(file)?;
        let library = self.library.iter().find(|(n, _)| n == file)?;
        match &library.1 {
            Ok(cog) if cog.digest != *copy => {
                Some("The project's copy differs from your cogs folder")
            }
            _ => None,
        }
    }

    /// Allows one embedded copy to run, now and in later sessions.
    pub(super) fn allow(&mut self, id: &str) {
        self.allowed.insert(id.to_owned());
        if let Some(folder) = &self.folder {
            let _ = std::fs::create_dir_all(folder);
            let text: String = self.allowed.iter().map(|d| format!("{d}\n")).collect();
            let _ = std::fs::write(folder.join(TRUST_FILE), text);
        }
        self.synced = None;
    }

    /// Test helper: allows every embedded cog that waits for it, without writing a trust file.
    #[cfg(test)]
    pub(crate) fn allow_pending_for_test(&mut self) {
        self.folder = None;
        let ids: Vec<String> = self.pending.iter().map(|p| p.1.clone()).collect();
        for id in ids {
            self.allow(&id);
        }
    }

    /// Tags of the devices whose program runs.
    pub(crate) fn running_tags(&self, project: &Project) -> std::collections::BTreeSet<String> {
        self.bench
            .devices()
            .filter_map(|d| Some(project.device(d)?.tag.to_string()))
            .collect()
    }

    /// Puts the outputs the device models have now into `faults` (see [`CogBench::overlay`]).
    pub(crate) fn overlay(
        &self,
        faults: &mut novo_sim::Faults,
        settled: Option<(&novo_core::Netlist, &novo_sim::Settled)>,
    ) {
        self.bench.overlay(faults, settled);
    }

    pub(crate) fn bench_mut(&mut self) -> &mut CogBench {
        &mut self.bench
    }

    /// Back to rest: program state and outputs cleared.
    pub(crate) fn reset(&mut self) {
        self.bench.reset();
    }

    /// Whether any device runs a cog (the live view then keeps repainting).
    pub(crate) fn running(&self) -> bool {
        !self.bench.is_empty()
    }
}

/// The device the selection belongs to.
fn selected_device(app: &NovoApp) -> Option<DeviceId> {
    let symbol = app.selected_symbol()?;
    app.backend.document()?.project().symbol(symbol)?.device()
}

/// Writes a cog (and its program) into `folder`. Never replaces a file: a cog or a program
/// that is already there is left as it is and the cog is refused, so an imported cog cannot
/// swap the program of one you trust.
fn write_cog(folder: &Path, cog: &Cog) -> Result<(), String> {
    use std::io::Write;
    // One cog, one program: `<name>.cog.toml` takes `<name>.st`, never another cog's file.
    let stem = cog.name.strip_suffix(".cog.toml").unwrap_or(&cog.name);
    if !cog.spec.program.eq_ignore_ascii_case(&format!("{stem}.st")) {
        return Err(format!("the program must be called {stem}.st"));
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let create = |name: &str, text: &str| -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(name))
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    format!("{name} is already in the cogs folder")
                } else {
                    e.to_string()
                }
            })?;
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    create(&cog.spec.program, &cog.st)?;
    if let Err(e) = create(&cog.name, &cog.toml) {
        let _ = std::fs::remove_file(folder.join(&cog.spec.program));
        return Err(e);
    }
    Ok(())
}

impl NovoApp {
    /// `sim.cogs`: the window opens; the live view starts when a cog is run.
    pub(in crate::app) fn open_cogs(&mut self) {
        let cogs = &mut self.wb.live.cogs;
        cogs.reload();
        cogs.window = true;
    }

    /// Adds the cogs that ship with the program to the library folder.
    fn cogs_add_examples(&mut self) {
        let Some(folder) = cog_folder() else {
            self.wb.live.cogs.note = "No folder for cogs on this computer".into();
            return;
        };
        let mut written = 0;
        let mut kept = 0;
        for (file, _, toml, st) in EXAMPLES {
            if folder.join(file).exists() {
                // Yours may have been edited: it stays.
                kept += 1;
            } else if let Ok(cog) = Cog::from_texts(file, toml, st) {
                match write_cog(&folder, &cog) {
                    Ok(()) => written += 1,
                    Err(e) => {
                        self.wb.live.cogs.note = clean(&format!("{file}: {e}"));
                        return;
                    }
                }
            }
        }
        self.wb.live.cogs.note = if kept == 0 {
            format!("{written} example cogs added")
        } else {
            format!("{written} example cogs added, {kept} already there")
        };
        self.wb.live.cogs.reload();
        self.learn_signal("cogs_examples_added");
    }

    /// Adds the cogs of the running add-ons to the library folder. A cog that is already there
    /// stays as it is. They come with the usual Allow step, like any cog that is not shipped.
    fn cogs_add_from_addons(&mut self) {
        let Some(folder) = cog_folder() else {
            self.wb.live.cogs.note = "No folder for cogs on this computer".into();
            return;
        };
        let (mut written, mut kept) = (0, 0);
        let mut names: Vec<String> = Vec::new();
        let mut already: Vec<String> = Vec::new();
        for c in self.wb.addons.cogs.clone() {
            if folder.join(&c.file).exists() {
                if !already.contains(&c.addon_name) {
                    already.push(c.addon_name.clone());
                }
                kept += 1;
            } else if let Ok(cog) = Cog::from_texts(&c.file, &c.toml, &c.st) {
                match write_cog(&folder, &cog) {
                    Ok(()) => {
                        written += 1;
                        if !names.contains(&c.addon_name) {
                            names.push(c.addon_name.clone());
                        }
                    }
                    Err(e) => {
                        self.wb.live.cogs.note = clean(&format!("{}: {e}", c.file));
                        return;
                    }
                }
            }
        }
        self.wb.live.cogs.note = added_note(written, kept, &names, &already);
        self.wb.live.cogs.reload();
    }

    /// Picks a `.cog.toml` and copies it with its program into the library.
    fn cogs_import(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("Cog", &["toml"])
            .pick_file()
        else {
            return;
        };
        let (Some(folder), Some(file)) = (
            path.parent(),
            path.file_name().map(|n| n.to_string_lossy().into_owned()),
        ) else {
            return;
        };
        let mut added = false;
        let note = match load_cog(folder, &file) {
            Ok(cog) => match cog_folder().map(|lib| write_cog(&lib, &cog)) {
                Some(Ok(())) => {
                    added = true;
                    format!("{file} added")
                }
                Some(Err(e)) => format!("{file}: {e}"),
                None => "No folder for cogs on this computer".into(),
            },
            Err(e) => format!("{file}: {e}"),
        };
        let note = clean(&note);
        let cogs = &mut self.wb.live.cogs;
        cogs.note = note;
        cogs.reload();
        if added {
            self.learn_signal("cog_imported");
        }
    }

    /// Gives `device` the cog `file`, or none. The project keeps a copy.
    pub(in crate::app) fn assign_cog(&mut self, device: DeviceId, file: Option<&str>) {
        let copy = file.and_then(|f| {
            let project = self.backend.document()?.project();
            embedded(project, f).and_then(Result::ok).or_else(|| {
                self.wb
                    .live
                    .cogs
                    .library
                    .iter()
                    .find(|(n, _)| n == f)
                    .and_then(|(_, r)| r.clone().ok())
            })
        });
        if file.is_some() && copy.is_none() {
            self.message(Level::Warning, "That cog cannot be used");
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let label = match file {
            Some(_) => "Assign cog",
            None => "Remove cog",
        };
        let name = file.map(str::to_owned);
        let result = doc.transact(label.to_owned(), |tx| {
            if let Some(cog) = &copy {
                tx.set_info(|i| {
                    i.properties
                        .insert(toml_key(&cog.name), Value::Text(cog.toml.clone()));
                    i.properties
                        .insert(st_key(&cog.name), Value::Text(cog.st.clone()));
                })?;
            }
            tx.set_property(device, COG_KEY, name.map(Value::Text))
        });
        match result {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                self.wb.live.invalidate();
            }
            Err(e) => self.message(Level::Error, e.to_string()),
        }
    }

    /// The Cogs window.
    pub(in crate::app) fn cogs_window(&mut self, ctx: &egui::Context) {
        if !self.wb.live.cogs.window {
            return;
        }
        let selected = selected_device(self);
        let (tag_of, current_of) = match self.backend.document() {
            Some(doc) => {
                let project = doc.project();
                let tag = selected
                    .and_then(|d| project.device(d))
                    .map(|d| d.tag.to_string());
                let current = selected.and_then(|d| project.device(d)).and_then(|d| {
                    match d.properties.get(COG_KEY) {
                        Some(Value::Text(t)) => Some(t.clone()),
                        _ => None,
                    }
                });
                (tag, current)
            }
            None => (None, None),
        };
        let tags: std::collections::BTreeMap<DeviceId, String> = self
            .backend
            .document()
            .map(|doc| {
                doc.project()
                    .devices()
                    .map(|d| (d.id, d.tag.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let live_on = self.wb.live.on;
        let mut open = true;
        let mut do_examples = false;
        let mut do_addon_cogs = false;
        let addon_cog_count = self.wb.addons.cogs.len();
        let mut do_import = false;
        let mut marks: Vec<(&str, egui::Rect, &str)> = Vec::new();
        let mut do_folder = false;
        let mut do_live = false;
        let mut assign: Option<Option<String>> = None;
        // The Use buttons, for a lesson that names a cog by its row.
        let mut use_rows: Vec<(String, egui::Rect)> = Vec::new();
        // At 1366x768 the list shows three rows: it is scrolled, once, to the cog the lesson names.
        let wanted_cog = self.learn_wanted_row("cogs.list");
        let mut allow: Option<String> = None;
        let mut hide_variables = self.wb.live.cogs.hide_variables;
        let cogs = &self.wb.live.cogs;
        let folder_text = cogs
            .folder
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        super::panel::dialog(ctx, "Cogs", [620.0, 600.0])
            .id(super::panel::keep_id(ctx, egui::Id::new("cogs_window")))
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "A cog says how a device behaves in the live view: a .cog.toml file binds its terminals to a Structured Text program. Devices that share behaviour share one file. Select a device, press Use on a cog, then run live.",
                );
                // The question stands above the folds: with live on, Setup is folded, and the program
                // waits for this answer.
                for (n, (file, id, what)) in cogs.pending.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("Came with this project: {} ({what})", cog_title(file)),
                        );
                        let button = ui.button("Allow");
                        if n == 0 {
                            marks.push(("cogs.allow", button.rect, "Allow"));
                        }
                        if button.clicked() {
                            allow = Some(id.clone());
                        }
                    });
                }
                // While live runs, Setup starts folded (its own fold state) so the monitor in Result is in
                // view in the docked window; it can be opened by hand.
                let fold = if live_on { "cogs_live" } else { "cogs" };
                sim_section(ui, fold, SimSection::Setup, !live_on, |ui| {
                    ui.horizontal(|ui| {
                        let import = ui.button("Import…");
                        marks.push(("cogs.import", import.rect, "Import…"));
                        if import.clicked() {
                            do_import = true;
                        }
                        let examples = ui.button("Add examples");
                        marks.push(("cogs.add_examples", examples.rect, "Add examples"));
                        if examples.clicked() {
                            do_examples = true;
                        }
                        if addon_cog_count > 0
                            && ui
                                .button("Add from add-ons")
                                .on_hover_text("Copies the cogs of your add-ons into the library")
                                .clicked()
                        {
                            do_addon_cogs = true;
                        }
                        if ui
                            .button("Open folder")
                            .on_hover_text(&folder_text)
                            .clicked()
                        {
                            do_folder = true;
                        }
                    });
                    if !cogs.note.is_empty() {
                        ui.label(&cogs.note);
                    }
                    ui.separator();
                    match (&tag_of, &current_of) {
                        (Some(tag), Some(file)) => {
                            ui.horizontal(|ui| {
                                ui.label(format!("{tag}: Cog: {}", cog_title(file)));
                                if ui.button("Remove").clicked() {
                                    assign = Some(None);
                                }
                            });
                            if let Some(warning) = cogs.provenance(file) {
                                ui.colored_label(ui.visuals().warn_fg_color, warning);
                            }
                        }
                        (Some(tag), None) => {
                            ui.label(format!("{tag}: no cog"));
                        }
                        _ => {
                            ui.weak("Select a device");
                        }
                    }
                    ui.add_space(4.0);
                    // Open while the selected device has no cog (the next step is to pick one),
                    // folded once it has, so Run stays in reach in a docked window.
                    let assigned = current_of.is_some();
                    let mut list = |ui: &mut egui::Ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("cogs_library")
                            .max_height(170.0)
                            .show(ui, |ui| {
                                if cogs.library.is_empty() {
                                    ui.weak("No cogs yet: Add examples or Import");
                                }
                                for (file, result) in &cogs.library {
                                    ui.horizontal(|ui| {
                                        ui.label(cog_title(file));
                                        match result {
                                            Ok(_) => {
                                                let use_it = ui.add_enabled(
                                                    selected.is_some(),
                                                    egui::Button::new("Use"),
                                                );
                                                use_rows.push((cog_title(file).to_owned(), use_it.rect));
                                                let seen = egui::Id::new(("cogs_scrolled_to", file));
                                                if wanted_cog.as_deref() == Some(cog_title(file))
                                                    && !ui.data(|d| d.get_temp(seen).unwrap_or(false))
                                                {
                                                    use_it.scroll_to_me(Some(egui::Align::Center));
                                                    ui.data_mut(|d| d.insert_temp(seen, true));
                                                }
                                                if use_it.clicked() {
                                                    assign = Some(Some(file.clone()));
                                                }
                                            }
                                            Err(e) => {
                                                ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                                            }
                                        }
                                    });
                                }
                            });
                    };
                    if assigned {
                        egui::CollapsingHeader::new("Library")
                            .id_salt(("cogs_library_fold", fold))
                            .default_open(false)
                            .show(ui, list);
                    } else {
                        list(ui);
                    }
                });
                sim_section(ui, fold, SimSection::Run, true, |ui| {
                    let state = if live_on {
                        SimRunState::Continuous { caption: "Live is on" }
                    } else {
                        SimRunState::Idle
                    };
                    let out = sim_run_bar(ui, "Run live", None, None, state);
                    do_live |= out.run || out.cancel;
                });
                sim_section(ui, fold, SimSection::Result, true, |ui| {
                    monitor(ui, cogs, &tags, hide_variables);
                });
                sim_section(ui, fold, SimSection::Display, true, |ui| {
                    let mut variables = !hide_variables;
                    switch(ui, &mut variables, "Variables under each cog");
                    hide_variables = !variables;
                });
            });
        self.wb.live.cogs.hide_variables = hide_variables;
        if !open {
            self.wb.live.cogs.window = false;
        }
        if let Some(id) = allow {
            self.wb.live.cogs.allow(&id);
        }
        for (id, rect, label) in marks {
            self.anchor(id, rect, label);
        }
        for (cog, rect) in use_rows {
            self.learn_row("cogs.list", &cog, rect);
        }
        if do_examples {
            self.learn_event(novo_learn::Event::Clicked("cogs.add_examples".to_owned()));
            self.cogs_add_examples();
        }
        if do_addon_cogs {
            self.cogs_add_from_addons();
        }
        if do_import {
            self.cogs_import();
        }
        if do_folder && let Some(folder) = cog_folder() {
            let _ = std::fs::create_dir_all(&folder);
            let _ = open_folder(&folder);
        }
        if do_live {
            self.toggle_live();
        }
        if let (Some(change), Some(device)) = (assign, selected) {
            self.assign_cog(device, change.as_deref());
            if change.is_some() {
                self.learn_signal("cog_assigned");
            }
        }
    }
}

/// `pnoz-x3p.cog.toml` shown as `pnoz-x3p`.
fn cog_title(file: &str) -> &str {
    file.strip_suffix(".cog.toml").unwrap_or(file)
}

/// Opens the folder in the system's file manager.
fn open_folder(path: &Path) -> std::io::Result<()> {
    super::system_open::open_path(path)
}

/// What every running cog senses and does, and what is wrong with it.
fn monitor(
    ui: &mut egui::Ui,
    cogs: &CogsLive,
    tags: &std::collections::BTreeMap<DeviceId, String>,
    hide_variables: bool,
) {
    let bench = &cogs.bench;
    let issues = bench.issues();
    for issue in &issues {
        let tag = tags.get(&issue.device).map(String::as_str).unwrap_or("?");
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("{tag}: {}", issue.text),
        );
    }
    let devices: Vec<DeviceId> = bench.devices().collect();
    if devices.is_empty() && issues.is_empty() {
        ui.weak("No device runs a cog");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("cogs_monitor")
        .show(ui, |ui| {
            for device in devices {
                let Some(m) = bench.monitor(device) else {
                    continue;
                };
                let tag = tags.get(&device).map(String::as_str).unwrap_or("?");
                ui.label(
                    egui::RichText::new(format!("{tag}  Cog: {}", cog_title(&m.model))).strong(),
                );
                let bits = |list: &[(novo_sim::program::Address, bool)]| {
                    list.iter()
                        .map(|(a, v)| format!("{a} {}", if *v { "1" } else { "0" }))
                        .collect::<Vec<_>>()
                        .join("   ")
                };
                ui.label(format!("in   {}", bits(&m.inputs)));
                ui.label(format!("out  {}", bits(&m.outputs)));
                if !hide_variables && !m.variables.is_empty() {
                    ui.weak(
                        m.variables
                            .iter()
                            .map(|(n, v)| format!("{n} = {v}"))
                            .collect::<Vec<_>>()
                            .join("   "),
                    );
                }
                ui.add_space(4.0);
            }
        });
}

/// What "Add from add-ons" did. Only an add-on that brought a new cog is named as its source.
fn added_note(written: usize, kept: usize, names: &[String], already: &[String]) -> String {
    let noun = |n: usize| if n == 1 { "cog" } else { "cogs" };
    match (written, kept) {
        (0, 0) => "No running add-on brings a cog".to_owned(),
        (0, _) => format!(
            "Nothing new: {kept} {} from {} already there",
            noun(kept),
            already.join(", ")
        ),
        (_, 0) => format!(
            "{written} {} added from {}",
            noun(written),
            names.join(", ")
        ),
        _ => format!(
            "{written} {} added from {}, {kept} already there",
            noun(written),
            names.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod added_note_tests {
    use super::added_note;

    #[test]
    fn only_add_ons_that_brought_a_new_cog_are_named() {
        let new = ["Slow pickup kit".to_owned()];
        let old = ["Crane kit".to_owned()];
        assert_eq!(
            added_note(1, 2, &new, &old),
            "1 cog added from Slow pickup kit, 2 already there"
        );
        assert_eq!(
            added_note(0, 2, &[], &old),
            "Nothing new: 2 cogs from Crane kit already there"
        );
    }
}
