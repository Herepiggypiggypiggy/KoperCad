//! Add-ons: the Manage add-ons window (File > Add-ons..., Ctrl+K "Add-ons"), the rows add-ons
//! add to the menus and the command search, and the panels they declare.
//!
//! The rules are in `docs/design/visual-redesign-addons.md`: an add-on adds rows to tables the
//! program owns and never a surface of its own. This file draws the manager and hosts declared
//! panels with the program's widgets and `panel.rs`; everything about packages, trust and
//! installing is `novo-addons`, which is pure and tested without a window.
//!
//! Nothing here knows any particular add-on. With none installed the program shows one extra
//! command ("Add-ons") and nothing else.

use super::flags::shell::inline_flag;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use novo_addons::layout::{PanelLayout, Role, Widget};
use novo_addons::manifest::Slot;
use novo_addons::store::{Change, Compat};
use novo_addons::{
    AddonSet, AppInfo, Entry, ExtCommand, Extensions, Inspection, InstallOptions, Status, Store,
    Trust, Version,
};
use novo_addons::{CallError, Done, EngineWorker, HostLimits};
use novo_theme::widgets::{self, EmptySize, Level as Tone};
use novo_theme::{icons, space};
use novo_workflow::keymap::Chord;
use novo_workflow::palette::AddonEntry;
use serde_json::{Value, json};

use super::{Level, NovoApp};

mod adds;
mod board_documents;
mod catalogue_net;
pub(super) mod content;
mod crane_configs;
mod crane_run;
mod crane_workspace;
mod injector;
pub(in crate::app) mod look;
mod loops;
mod mcc_documents;
mod panel_widgets;
pub(in crate::app) mod process_units;
pub(in crate::app) mod pump_station;
mod wizard_window;

/// A cog an add-on carries: the model and its program, as the add-on package holds them.
#[derive(Clone)]
pub(in crate::app) struct AddonCog {
    /// The add-on's name, as people read it.
    pub(in crate::app) addon_name: String,
    /// File name of the model (`name.cog.toml`), as the cogs folder would hold it.
    pub(in crate::app) file: String,
    pub(in crate::app) toml: String,
    pub(in crate::app) st: String,
}

/// Everything the program keeps about add-ons while it runs.
#[derive(Default)]
pub(super) struct AddonsState {
    /// `None` when there is no profile folder to keep add-ons in (and in unit tests).
    pub(super) store: Option<Store>,
    /// What was installed and its checks, as of the last scan.
    pub(super) set: AddonSet,
    /// What the running add-ons add to the program's tables.
    pub(super) ext: Extensions,
    /// Cogs of the running add-ons (kind `cogs-library`), read and checked.
    pub(in crate::app) cogs: Vec<AddonCog>,
    /// Safety function sets of the running add-ons (kind `safety-function-set`).
    pub(super) safety_sets: Vec<novo_checks::safety_set::SafetySet>,
    /// The templates, wizards and parts files of the running add-ons.
    pub(super) content: novo_addons::Content,
    /// A template somebody asked for (a card or Ctrl K); opened on the next frame.
    pub(super) pending_template: Option<String>,
    /// An add-on example asked for on a Start centre card, as (add-on id, example id).
    pub(super) pending_example: Option<(String, String)>,
    /// The wizard that is open.
    pub(super) wizard: Option<wizard_window::WizardWindow>,
    /// The last error said, so that a wizard whose answers were refused can stay open.
    pub(in crate::app) refusal: Option<String>,
    /// Crane projects a run made beyond the first (one project per crane), waiting to be opened.
    pub(in crate::app) crane_next: std::collections::VecDeque<crane_run::CraneJob>,
    /// The first sizing a configurator made, shown in a window until it is closed.
    pub(in crate::app) sizing_report: Option<String>,
    /// The window title of that report; none means "Crane sizing".
    pub(in crate::app) sizing_title: Option<&'static str>,
    /// The loop signal injector window while it is open.
    pub(in crate::app) injector: Option<injector::Injector>,
    /// The instrument loops workspace while it is open.
    pub(in crate::app) loops: Option<loops::Loops>,
    pub(super) manager: Option<Manager>,
    /// The examples running add-ons carry (kind `example`, add-on API 3), and why others could not
    /// be read.
    pub(super) examples: Vec<novo_examples::external::ExternalExample>,
    pub(super) example_errors: Vec<novo_examples::external::ExternalError>,
    /// Floating panels the person opened, by `addon.<id>.<panel>`.
    pub(super) open_panels: BTreeSet<String>,
    /// Live view cards the person closed this run.
    pub(super) closed_cards: BTreeSet<String>,
    /// Engines that are running, by add-on id (started when first needed).
    engines: BTreeMap<String, EngineWorker>,
    /// What each request in flight was for, by add-on id and ticket.
    pub(super) in_flight: BTreeMap<(String, u64), Origin>,
    /// The window, so an engine thread can ask for a frame when it has answered.
    wake: Option<egui::Context>,
    /// Add-ons whose engine stopped or would not start this run, with the reason in words. They
    /// add nothing until the person turns them off and on again.
    pub(super) stopped: BTreeMap<String, String>,
    /// What engines last said about lamps: add-on id and lamp id to its state.
    pub(super) lamps: BTreeMap<(String, String), (Option<Role>, Option<bool>)>,
    /// What engines last said about bars (meters): add-on id and bar id to its value.
    pub(super) bars: BTreeMap<(String, String), f64>,
}

/// What a request to an engine was for: where its answer goes when it arrives.
#[derive(Clone, Copy)]
pub(super) enum Origin {
    Command,
    Button,
    /// A test waiting for the reply itself.
    #[cfg(test)]
    Test,
}

/// The manager window's own state.
#[derive(Default)]
pub(super) struct Manager {
    selected: Option<String>,
    /// An add-on somebody asked for that may not be installed, as (id, name).
    wanted: Option<(String, String)>,
    filter: String,
    pub(super) prompt: Option<Prompt>,
    confirm_remove: Option<String>,
    /// The add-on whose data in the open project is waiting for a second click to be removed.
    confirm_data: Option<String>,
    pub(super) notice: Option<(Tone, String)>,
    catalogue: Shelf,
    /// Catalogue add-ons ticked for "Install selected".
    ticked: std::collections::BTreeSet<String>,
    /// Downloads still to do for "Install selected", in install order (requirements first).
    queue: std::collections::VecDeque<novo_addons::catalogue::Entry>,
    /// Add-on ids the catalogue offered that a download is running for.
    downloading: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
    fetching: Option<Box<novo_addons::catalogue::Entry>>,
    /// A failed download: the message shown, and the entry its Retry button asks for again.
    retry: Option<(String, Box<novo_addons::catalogue::Entry>)>,
}

/// What the catalogue (the "Available" list) holds. Nothing is fetched until Refresh is pressed.
#[derive(Default)]
enum Shelf {
    #[default]
    Idle,
    Loading(std::sync::mpsc::Receiver<Result<novo_addons::catalogue::Catalogue, String>>),
    Ready(novo_addons::catalogue::Catalogue),
    Failed(String),
}

/// The install prompt: what the file is and what it asks for.
pub(super) struct Prompt {
    path: PathBuf,
    pub(super) inspection: Inspection,
    tick: bool,
}

/// The folder add-ons live in: `%LOCALAPPDATA%\KoperCAD\addons`.
pub(crate) fn addons_dir() -> Option<PathBuf> {
    novo_storage::profile::data_local_dir().map(|d| d.join(crate::DATA_DIR_NAME).join("addons"))
}

/// The palette id of "Open next crane project".
pub(in crate::app) const CRANE_NEXT_ID: &str = "addon-crane-next";

/// The palette id of an example an add-on carries. It cannot clash with a command id, which starts
/// with `addon.`.
pub(in crate::app) fn addon_example_id(addon: &str, example: &str) -> String {
    format!("addon-example:{addon}:{example}")
}

/// The add-on id and example id of a palette id made by [`addon_example_id`].
pub(in crate::app) fn addon_example_key(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix("addon-example:")?;
    let (addon, example) = rest.split_once(':')?;
    Some((addon.to_owned(), example.to_owned()))
}

/// The program as add-ons see it.
fn app_info() -> AppInfo {
    AppInfo {
        version: Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default(),
        api_version: novo_addons::API_VERSION,
    }
}

/// The lesson packs of the running add-ons, as the Learn window reads them.
fn lesson_packs(set: &AddonSet) -> Vec<novo_learn::Pack> {
    let content = set.content("lesson-pack");
    for note in &content.notes {
        log::warn!("add-ons: {note}");
    }
    content
        .items
        .into_iter()
        .map(|item| novo_learn::Pack {
            addon_id: item.addon_id.clone(),
            addon_name: item.addon_name.clone(),
            files: item.files.into_iter().map(|f| (f.rel, f.text)).collect(),
        })
        .collect()
}

/// The safety function sets of the running add-ons. A set that cannot be read is left out and
/// logged, so one bad file never hides the others.
fn safety_sets(set: &AddonSet) -> Vec<novo_checks::safety_set::SafetySet> {
    let content = set.content("safety-function-set");
    for note in &content.notes {
        log::warn!("add-ons: {note}");
    }
    let mut out = Vec::new();
    for item in content.items {
        for file in &item.files {
            match novo_checks::safety_set::parse(&file.text, &item.addon_id, &item.addon_name) {
                Ok(s) => out.push(s),
                Err(why) => log::warn!(
                    "add-ons: {}: {}: safety function set left out: {why}",
                    item.addon_id,
                    file.path
                ),
            }
        }
    }
    out
}

impl AddonsState {
    /// Palette rows for the running add-ons' commands.
    pub(super) fn palette_entries(&self) -> Vec<AddonEntry> {
        let mut rows = self.template_palette_entries();
        rows.extend(self.ext.commands.iter().map(|c| AddonEntry {
            id: c.id.clone(),
            addon: c.addon_name.clone(),
            label: c.label.clone(),
            description: c.description.clone(),
            words: c.keywords.join(" ").to_lowercase(),
        }));
        if let Some(next) = self.crane_next.front() {
            rows.push(AddonEntry {
                id: CRANE_NEXT_ID.to_owned(),
                addon: "Crane kit".to_owned(),
                label: format!("Open next crane project: {}", next.name),
                description: "The next project of the crane run you made".to_owned(),
                words: "open next crane project tandem".to_owned(),
            });
        }
        rows.extend(self.examples.iter().map(|e| {
            AddonEntry {
                id: addon_example_id(&e.addon, &e.id),
                addon: self
                    .set
                    .get(&e.addon)
                    .and_then(|a| a.manifest.as_ref())
                    .map_or_else(|| e.addon.clone(), |m| m.addon.name.clone()),
                label: format!("Open example: {}", e.name),
                description: e.description.clone(),
                words: format!("example open {} {}", e.id, e.name).to_lowercase(),
            }
        }));
        rows
    }
}

impl NovoApp {
    /// Reads the add-on folder of this profile. Called once at start.
    pub(super) fn init_addons(&mut self) {
        if let Some(root) = addons_dir() {
            self.init_addons_at(root);
        }
    }

    /// The same with a folder of the caller's choice (tests and scripts).
    pub fn init_addons_at(&mut self, root: PathBuf) {
        self.wb.addons.store = Some(Store::new(root, app_info()));
        self.refresh_addons();
    }

    /// Scans the folder again and rebuilds what add-ons add to the tables.
    pub(super) fn refresh_addons(&mut self) {
        let Some(store) = &self.wb.addons.store else {
            return;
        };
        let set = store.scan();
        let keymap = &self.wb.keymap;
        let in_use = |key: &str| {
            Chord::parse(key).is_some_and(|c| keymap.bindings().iter().any(|b| b.chord == c))
        };
        let stopped = &self.wb.addons.stopped;
        let ext = Extensions::build_excluding(&set, &in_use, &|id| stopped.contains_key(id));
        // Their icons and short labels join the tables the rail, menus and Ctrl K read.
        look::sync(&ext);
        for warning in &set.warnings {
            log::warn!("add-ons: {warning}");
        }
        let mut packs = lesson_packs(&set);
        packs.retain(|p| !stopped.contains_key(&p.addon_id));
        let mut safety_sets = safety_sets(&set);
        safety_sets.retain(|s| !stopped.contains_key(&s.addon_id));
        let mut content = novo_addons::Content::load(&set);
        // An add-on whose engine stopped contributes nothing, content included.
        content
            .templates
            .retain(|t| !stopped.contains_key(&t.addon_id));
        content
            .wizards
            .retain(|w| !stopped.contains_key(&w.addon_id));
        content.parts.retain(|p| !stopped.contains_key(&p.addon_id));
        content.problems.extend(content::apply_parts(&content));
        for note in &content.problems {
            log::warn!("add-ons: {note}");
        }
        self.wb.addons.content = content;
        let (examples, example_errors) =
            novo_examples::external::load_all(&set.contributions("example"), &|addon, path| {
                set.read_file(addon, path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
            });
        for e in &example_errors {
            log::warn!("add-ons: example {e}");
        }
        let (mut examples, mut example_errors) = (examples, example_errors);
        examples.retain(|e| !stopped.contains_key(&e.addon));
        example_errors.retain(|e| !stopped.contains_key(&e.addon));
        self.wb.addons.examples = examples;
        self.wb.addons.example_errors = example_errors;
        self.wb.addons.cogs = read_addon_cogs(&set, stopped);
        self.wb.addons.set = set;
        self.wb.addons.ext = ext;
        self.wb.addons.safety_sets = safety_sets;
        self.learn.set_packs(packs);
        // Engines start again, from the files as they are now, the next time they are needed.
        self.wb
            .addons
            .engines
            .retain(|id, _| self.wb.addons.set.is_enabled(id));
        let engines = &self.wb.addons.engines;
        self.wb
            .addons
            .in_flight
            .retain(|(id, _), _| engines.contains_key(id));
        // A panel of an add-on that is gone is not open any more.
        let ext = &self.wb.addons.ext;
        self.wb
            .addons
            .open_panels
            .retain(|p| ext.panel(p).is_some());
    }

    /// Queues one request for the engine of add-on `id` on its own thread, starting the thread
    /// first when needed, and returns at once; the answer is applied by [`Self::poll_engines`]
    /// on a later frame. `None` when the add-on has no engine. A start that fails stops the
    /// add-on for this run and says why in Details.
    pub(super) fn addon_engine_send(
        &mut self,
        id: &str,
        op: &str,
        data: &Value,
        origin: Origin,
    ) -> Option<Result<u64, String>> {
        if let Some(why) = self.wb.addons.stopped.get(id) {
            return Some(Err(why.clone()));
        }
        if !self.wb.addons.engines.contains_key(id) {
            match self.wb.addons.set.engine_wasm(id) {
                Ok(None) => return None,
                Ok(Some(wasm)) => {
                    let ctx = self.wb.addons.wake.clone();
                    let worker = EngineWorker::start(wasm, HostLimits::default(), move || {
                        if let Some(ctx) = &ctx {
                            ctx.request_repaint();
                        }
                    });
                    self.wb.addons.engines.insert(id.to_owned(), worker);
                }
                Err(e) => {
                    self.stop_addon(id, e.to_string());
                    return Some(Err(e.to_string()));
                }
            }
        }
        let worker = self.wb.addons.engines.get_mut(id)?;
        let ticket = worker.submit(op, data);
        self.wb
            .addons
            .in_flight
            .insert((id.to_owned(), ticket), origin);
        Some(Ok(ticket))
    }

    /// Applies the answers engine threads have sent since the last frame. Never waits.
    pub(super) fn poll_engines(&mut self) {
        let ids: Vec<String> = self.wb.addons.engines.keys().cloned().collect();
        for id in ids {
            while let Some(done) = self
                .wb
                .addons
                .engines
                .get_mut(&id)
                .and_then(EngineWorker::try_next)
            {
                self.engine_answered(&id, done);
            }
        }
    }

    /// One answer: a stop is shown, a refusal is the engine's own words, data is applied.
    fn engine_answered(&mut self, id: &str, done: Done) -> Option<Result<Value, String>> {
        let origin = self
            .wb
            .addons
            .in_flight
            .remove(&(id.to_owned(), done.ticket));
        let result = match done.result {
            Ok(v) => Ok(v),
            Err(CallError::Refused(why)) => Err(why),
            Err(CallError::Stopped(why)) => {
                // Answers queued behind a stop find the add-on already stopped.
                if !self.wb.addons.stopped.contains_key(id) {
                    self.stop_addon(id, why.clone());
                }
                Err(why)
            }
        };
        match (&origin, &result) {
            (Some(Origin::Command | Origin::Button), Ok(reply)) => {
                self.apply_engine_reply(id, reply);
            }
            // A refusal is the engine's own words; a stop was already shown.
            (Some(Origin::Command | Origin::Button), Err(why))
                if !self.wb.addons.stopped.contains_key(id) =>
            {
                self.message(Level::Info, why.clone());
            }
            _ => {}
        }
        Some(result)
    }

    /// Sends one request and waits for its answer, applying the answers before it on the way.
    /// For tests and scripts that need the reply in hand; the window never calls it.
    #[cfg(test)]
    pub(super) fn addon_engine_call(
        &mut self,
        id: &str,
        op: &str,
        data: &Value,
    ) -> Option<Result<Value, String>> {
        let wanted = match self.addon_engine_send(id, op, data, Origin::Test)? {
            Ok(ticket) => ticket,
            Err(why) => return Some(Err(why)),
        };
        loop {
            let done = self.wb.addons.engines.get_mut(id)?.wait_next()?;
            let last = done.ticket == wanted;
            let result = self.engine_answered(id, done);
            if last {
                return result;
            }
        }
    }

    fn stop_addon(&mut self, id: &str, why: String) {
        log::warn!("add-on {id} stopped: {why}");
        let name = self.addon_name(id);
        self.wb.addons.engines.remove(id);
        self.wb.addons.in_flight.retain(|(i, _), _| i != id);
        self.wb.addons.stopped.insert(id.to_owned(), why.clone());
        self.refresh_addons();
        self.job_flag(
            &format!("addon.stopped.{id}"),
            false,
            "Add-on stopped",
            format!("{name} stopped: {why}.\nTurn it off and on in Add-ons to start it again."),
            Some("addons.manage"),
        );
    }

    /// Applies what an engine answered: lamp states and a notice.
    pub(super) fn apply_engine_reply(&mut self, id: &str, reply: &Value) {
        let lamps = reply.get("lamps").and_then(Value::as_object);
        let bars = reply.get("bars").and_then(Value::as_object);
        if lamps.is_some() || bars.is_some() {
            // Only lamps and bars one of the add-on's own panels declares are kept, so an engine
            // cannot grow the table with ids nothing shows.
            let mut declared: Vec<String> = Vec::new();
            let mut declared_bars: Vec<String> = Vec::new();
            for panel in self
                .wb
                .addons
                .ext
                .panels
                .iter()
                .filter(|p| p.addon_id == id)
            {
                if let Ok(layout) = self
                    .wb
                    .addons
                    .set
                    .read_file(id, &panel.file)
                    .map_err(|e| e.to_string())
                    .and_then(|b| PanelLayout::parse(&b).map_err(|e| e.to_string()))
                {
                    declared.extend(layout.ids().into_iter().map(str::to_owned));
                    declared_bars.extend(layout.bar_ids().into_iter().map(str::to_owned));
                }
            }
            for (lamp, v) in lamps
                .into_iter()
                .flatten()
                .filter(|(l, _)| declared.contains(l))
                .take(200)
            {
                let state = v
                    .get("state")
                    .and_then(|s| serde_json::from_value::<Role>(s.clone()).ok());
                let lit = v.get("lit").and_then(Value::as_bool);
                self.wb
                    .addons
                    .lamps
                    .insert((id.to_owned(), lamp.clone()), (state, lit));
            }
            for (bar, v) in bars
                .into_iter()
                .flatten()
                .filter(|(b, _)| declared_bars.contains(b))
                .take(200)
            {
                // A bar's value is a plain number; anything else (or not finite) is ignored.
                if let Some(value) = v.as_f64().filter(|x| x.is_finite()) {
                    self.wb
                        .addons
                        .bars
                        .insert((id.to_owned(), bar.clone()), value);
                }
            }
        }
        if let Some(text) = reply.get("notice").and_then(Value::as_str) {
            self.message(Level::Info, text.chars().take(200).collect::<String>());
        }
    }

    /// Whether add-on `id` is installed, intact, compatible and on. The gate the rest of the
    /// program asks before it offers anything that belongs to an add-on.
    pub fn addon_enabled(&self, id: &str) -> bool {
        self.wb.addons.set.is_enabled(id)
    }

    /// What each running engine has used so far, for Details.
    pub(super) fn engine_load(&self) -> EngineLoad {
        self.wb
            .addons
            .engines
            .iter()
            .filter_map(|(id, w)| {
                let s = w.stats()?;
                Some((id.clone(), (s.calls, s.peak_fuel, s.fuel_budget)))
            })
            .collect()
    }

    /// Opens the manager (File > Add-ons..., Ctrl+K).
    pub(super) fn open_addons(&mut self) {
        self.dismiss_toasts();
        let selected = self.wb.addons.set.entries.first().map(|e| e.id.clone());
        self.wb.addons.manager.get_or_insert_with(|| Manager {
            selected,
            ..Manager::default()
        });
    }

    /// Opens the manager at one add-on. One that is not installed says so in the details pane.
    pub(super) fn open_addons_for(&mut self, id: &str, name: &str) {
        self.open_addons();
        if let Some(manager) = &mut self.wb.addons.manager {
            manager.selected = Some(id.to_owned());
            manager.wanted = Some((id.to_owned(), name.to_owned()));
            manager.filter.clear();
        }
    }

    /// Opens an example an add-on carries as a new project, built like the shipped ones.
    pub(in crate::app) fn open_addon_example(&mut self, addon: &str, id: &str) {
        let Some(example) = self
            .wb
            .addons
            .examples
            .iter()
            .find(|e| e.addon == addon && e.id == id)
            .cloned()
        else {
            self.message(Level::Info, "That example is not available any more");
            return;
        };
        let name = example.name.clone();
        self.open_addon_built_in_background(
            &name,
            move |doc| {
                novo_examples::build::build_spec(doc, &example.spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Add-on example".into(),
                        reason: e.to_string(),
                    })
            },
            "This is an example. Edit freely; Ctrl+S keeps your own copy.",
        );
    }

    /// Runs a command an add-on added: opens its panel, or hands it to the add-on's engine.
    pub(super) fn run_addon_command(&mut self, id: &str) {
        if self.wb.addons.content.template(id).is_some() {
            self.wb.addons.pending_template = Some(id.to_owned());
            return;
        }
        let Some(cmd) = self.wb.addons.ext.command(id).cloned() else {
            self.message(Level::Info, "That add-on command is not available any more");
            return;
        };
        match &cmd.opens {
            Some(panel) => {
                if self.wb.addons.ext.panel(panel).is_some() {
                    let live =
                        self.wb.addons.ext.panel(panel).map(|p| p.slot) == Some(Slot::LiveViewCard);
                    if live {
                        self.wb.addons.closed_cards.remove(panel);
                        if !self.wb.live.on {
                            let text = format!("{} shows in the live view", cmd.label);
                            let text = self.with_key(&text, "sim.live");
                            self.message(Level::Info, text);
                        }
                    } else if !self.wb.addons.open_panels.remove(panel) {
                        self.wb.addons.open_panels.insert(panel.clone());
                    }
                }
            }
            None => {
                let local = cmd
                    .id
                    .strip_prefix(&format!("addon.{}.", cmd.addon_id))
                    .unwrap_or(&cmd.id)
                    .to_owned();
                let sent = self.addon_engine_send(
                    &cmd.addon_id,
                    "command",
                    &json!({ "id": local }),
                    Origin::Command,
                );
                match sent {
                    Some(Ok(_)) => {}
                    Some(Err(why)) => {
                        // The add-on is stopped already; Details says why.
                        if !self.wb.addons.stopped.contains_key(&cmd.addon_id) {
                            self.message(Level::Info, why);
                        }
                    }
                    None => self.message(
                        Level::Info,
                        format!("{} has no engine to run this command", cmd.addon_name),
                    ),
                }
            }
        }
    }

    /// The rows at the foot of a menu area, under the label "Add-ons".
    pub(super) fn addon_menu_rows(&mut self, ui: &mut egui::Ui, area: &str) {
        let rows: Vec<ExtCommand> = self
            .wb
            .addons
            .ext
            .menu_rows(area)
            .into_iter()
            .cloned()
            .collect();
        if rows.is_empty() {
            return;
        }
        ui.separator();
        widgets::section_label(ui, "Add-ons");
        for cmd in rows {
            let icon = self.addon_icon_text(&cmd);
            let mut button = egui::Button::new(format!("{icon}  {}", cmd.label));
            if let Some(key) = cmd.key.as_deref().filter(|_| !cmd.key_conflict) {
                button = button.shortcut_text(key);
            }
            let response = ui.add(button);
            let response = if cmd.description.is_empty() {
                response
            } else {
                response.on_hover_text(&cmd.description)
            };
            if response.clicked() {
                self.run_addon_command(&cmd.id);
                ui.close();
            }
        }
    }

    /// The glyph for an add-on command: the add-on glyph until the drawn icon engine (lane V0)
    /// can paint add-on shapes.
    fn addon_icon_text(&self, _cmd: &ExtCommand) -> String {
        icons::ADDON_ICON.to_owned()
    }

    // ------------------------------------------------------------------
    // The window

    /// Draws the manager and the panels add-ons declared. Called every frame.
    pub(super) fn addons_windows(&mut self, ctx: &egui::Context) {
        self.wb.addons.wake.get_or_insert_with(|| ctx.clone());
        self.poll_engines();
        self.addon_panels(ctx);
        self.addon_content_windows(ctx);
        if self.wb.addons.manager.is_none() {
            return;
        }
        // A .kcaddon dropped on the window starts the install, wherever it lands.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("kcaddon"))
                })
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            self.begin_install(path);
        }

        self.poll_catalogue(ctx);
        let mut manager = self.wb.addons.manager.take().expect("checked above");
        let mut open = true;
        let mut actions: Vec<Act> = Vec::new();
        let set = self.wb.addons.set.clone();
        let root = self
            .wb
            .addons
            .store
            .as_ref()
            .map(|s| s.root().to_path_buf());
        let can_store = self.wb.addons.store.is_some();
        let stopped = self.wb.addons.stopped.clone();
        let load = self.engine_load();
        let kept = self
            .backend
            .document()
            .map(|d| kept_in(d.project(), &set))
            .unwrap_or_default();
        super::panel::dialog(
            ctx,
            format!("{} Add-ons", icons::ADDON_ICON),
            [960.0, 640.0],
        )
        .id(super::panel::id("addons"))
        .open(super::panel::esc(ctx, &mut open))
        .show(ctx, |ui| {
            manager_ui(
                ui,
                &mut manager,
                &set,
                root.as_deref(),
                can_store,
                &Engines {
                    stopped: &stopped,
                    load: &load,
                    kept: &kept,
                },
                &mut actions,
            );
        });
        self.prompt_ui(ctx, &mut manager, &mut actions);
        if !open && manager.prompt.is_none() {
            // closed with the window's x or Escape
        } else if !open {
            open = true;
        }
        if open {
            self.wb.addons.manager = Some(manager);
        }
        for act in actions {
            self.addons_act(act);
        }
    }

    pub(super) fn addons_act(&mut self, act: Act) {
        if let Act::RemoveProjectData(id) = &act {
            self.remove_project_data(id);
            return;
        }
        let Some(store) = self.wb.addons.store.clone() else {
            return;
        };
        // The add-on a successful install should show in the details pane.
        let mut shown: Option<String> = None;
        let result: Result<String, String> = match act {
            Act::Pick(update_of) => {
                if let Some(path) = pick_package() {
                    self.begin_install_for(path, update_of);
                }
                return;
            }
            Act::Refresh => {
                if let Some(m) = &mut self.wb.addons.manager {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(catalogue_net::fetch_index());
                    });
                    m.catalogue = Shelf::Loading(rx);
                    m.notice = None;
                }
                return;
            }
            Act::Fetch(entry) => {
                if let Some(m) = &mut self.wb.addons.manager {
                    let (tx, rx) = std::sync::mpsc::channel();
                    m.fetching = Some(entry.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(catalogue_net::download(&entry));
                    });
                    m.downloading = Some(rx);
                    m.notice = None;
                }
                return;
            }
            Act::Tick(id, on) => {
                if let Some(m) = &mut self.wb.addons.manager {
                    if on {
                        m.ticked.insert(id);
                    } else {
                        m.ticked.remove(&id);
                    }
                }
                return;
            }
            Act::InstallSelected => {
                let running = novo_addons::deps::running(&self.wb.addons.set.entries);
                if let Some(m) = &mut self.wb.addons.manager
                    && let Shelf::Ready(c) = &m.catalogue
                {
                    let app = Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default();
                    let ids: Vec<String> = m.ticked.iter().cloned().collect();
                    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                    let plan = c.install_plan(&ids, app, &running);
                    let steps: Vec<_> = plan.steps.iter().map(|s| s.entry.clone()).collect();
                    m.notice = plan
                        .blocked
                        .first()
                        .map(|why| (Tone::Warning, format!("Not installed: {why}")));
                    m.ticked.clear();
                    m.queue = steps.into();
                }
                self.next_queued();
                return;
            }
            Act::Select(id) => {
                if let Some(m) = &mut self.wb.addons.manager {
                    m.selected = Some(id);
                    m.notice = None;
                }
                return;
            }
            Act::Install { path, accept } => {
                let options = InstallOptions {
                    accept_unsigned: accept,
                    enable: true,
                };
                let installed = store.install_file(&path, options);
                remove_download(&path);
                installed
                    .map(|i| {
                        let m = &i.package.manifest.addon;
                        shown = Some(m.id.clone());
                        match i.change {
                            Change::Update { from } => {
                                format!("{} updated from {from} to {}", m.name, m.version)
                            }
                            Change::Repair => format!("{} {} repaired", m.name, m.version),
                            _ => format!("{} {} installed and turned on", m.name, m.version),
                        }
                    })
                    .map_err(|e| e.to_string())
            }
            Act::Enable(id, on) => store
                .set_enabled(&id, on)
                .map(|()| {
                    let name = self.addon_name(&id);
                    format!("{name} turned {}", if on { "on" } else { "off" })
                })
                .map_err(|e| e.to_string()),
            Act::Remove(id) => {
                let name = self.addon_name(&id);
                store
                    .remove(&id)
                    .map(|()| format!("{name} removed. Projects keep the data they stored for it (File > Add-ons > Data in this project)."))
                    .map_err(|e| e.to_string())
            }
            Act::RemoveProjectData(_) => return,
            Act::RollBack(id) => {
                let name = self.addon_name(&id);
                store
                    .roll_back(&id)
                    .map(|v| format!("{name} is back at {v}"))
                    .map_err(|e| e.to_string())
            }
            Act::OpenFolder => {
                if let Some(dir) = store.root().to_str() {
                    let _ = std::fs::create_dir_all(dir);
                    let _ = open_folder(store.root());
                }
                return;
            }
        };
        // Any change in the manager is a fresh start for engines that stopped.
        self.wb.addons.stopped.clear();
        self.wb.addons.lamps.clear();
        self.wb.addons.bars.clear();
        self.refresh_addons();
        let installed_now = shown.is_some() && result.is_ok();
        if let Some(m) = &mut self.wb.addons.manager {
            m.prompt = None;
            m.confirm_remove = None;
            if shown.is_some() {
                m.selected = shown;
            }
            match result {
                Ok(text) => m.notice = Some((Tone::Success, text)),
                Err(text) => {
                    m.queue.clear();
                    m.notice = Some((Tone::Error, text));
                }
            }
        }
        if installed_now {
            self.learn_signal("addon_installed");
        }
        self.next_queued();
    }

    /// Starts the download of the next add-on of "Install selected", if any.
    fn next_queued(&mut self) {
        let Some(m) = &mut self.wb.addons.manager else {
            return;
        };
        if m.downloading.is_some() || m.prompt.is_some() {
            return;
        }
        if let Some(entry) = m.queue.pop_front() {
            let (tx, rx) = std::sync::mpsc::channel();
            m.fetching = Some(Box::new(entry.clone()));
            std::thread::spawn(move || {
                let _ = tx.send(catalogue_net::download(&entry));
            });
            m.downloading = Some(rx);
        }
    }

    /// Removes what an add-on stored in the open project, as one undo step.
    pub(super) fn remove_project_data(&mut self, id: &str) {
        let name = self.addon_name(id);
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = doc.transact("Remove add-on data", |tx| tx.remove_addon_data(id));
        let notice = match result {
            Ok((count, changes)) => {
                self.changed_outside_canvas(&changes);
                Ok(format!(
                    "Removed {count} block(s) of {name} data from this project. Undo brings it back."
                ))
            }
            Err(e) => Err(format!("Could not remove the data: {e}")),
        };
        if let Some(m) = &mut self.wb.addons.manager {
            m.confirm_data = None;
            m.notice = Some(match notice {
                Ok(t) => (Tone::Success, t),
                Err(t) => (Tone::Error, t),
            });
        }
    }

    fn addon_name(&self, id: &str) -> String {
        self.wb
            .addons
            .set
            .get(id)
            .map_or_else(|| id.to_owned(), |e| e.display_name().to_owned())
    }

    /// Collects the answers of the catalogue threads; a finished download goes to the install
    /// prompt like a file the person picked.
    fn poll_catalogue(&mut self, ctx: &egui::Context) {
        let mut downloaded: Option<Vec<u8>> = None;
        let Some(m) = &mut self.wb.addons.manager else {
            return;
        };
        if let Shelf::Loading(rx) = &m.catalogue {
            match rx.try_recv() {
                Ok(Ok(c)) => m.catalogue = Shelf::Ready(c),
                Ok(Err(e)) => m.catalogue = Shelf::Failed(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150))
                }
                Err(_) => m.catalogue = Shelf::Failed("The catalogue check stopped".into()),
            }
        }
        if let Some(rx) = &m.downloading {
            match rx.try_recv() {
                Ok(Ok(bytes)) => {
                    downloaded = Some(bytes);
                    m.downloading = None;
                    m.fetching = None;
                }
                Ok(Err(e)) => {
                    let entry = m.fetching.take();
                    let what = entry.as_ref().map_or("The add-on", |f| f.name.as_str());
                    let text = format!(
                        "{what} could not be downloaded. Check the connection and press Retry. {e}"
                    );
                    m.retry = entry.map(|f| (text.clone(), f));
                    m.notice = Some((Tone::Error, text));
                    m.downloading = None;
                    m.queue.clear();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150))
                }
                Err(_) => {
                    m.notice = Some((Tone::Error, "The download stopped".into()));
                    m.downloading = None;
                }
            }
        }
        if let Some(bytes) = downloaded {
            // Kept under the add-on folder's sibling so a failed install leaves nothing in it.
            let dir = addons_dir()
                .and_then(|d| d.parent().map(|p| p.join("downloads")))
                .unwrap_or_else(std::env::temp_dir);
            let name = format!("catalogue-{}.kcaddon", std::process::id());
            let path = dir.join(name);
            match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, &bytes)) {
                Ok(()) => {
                    self.begin_install_for(path.clone(), None);
                    if self
                        .wb
                        .addons
                        .manager
                        .as_ref()
                        .is_none_or(|m| m.prompt.is_none())
                    {
                        remove_download(&path);
                    }
                }
                Err(e) => {
                    if let Some(m) = &mut self.wb.addons.manager {
                        m.notice =
                            Some((Tone::Error, format!("The download could not be saved: {e}")));
                    }
                }
            }
        }
    }

    /// Reads a package and shows the install prompt.
    pub fn begin_install(&mut self, path: PathBuf) {
        self.begin_install_for(path, None);
    }

    fn begin_install_for(&mut self, path: PathBuf, update_of: Option<String>) {
        let Some(store) = self.wb.addons.store.clone() else {
            return;
        };
        self.open_addons();
        let outcome = store.inspect_file(&path);
        let Some(manager) = &mut self.wb.addons.manager else {
            return;
        };
        match outcome {
            Err(e) => manager.notice = Some((Tone::Error, e.to_string())),
            Ok(inspection) => {
                if let Some(want) = update_of
                    && inspection.package.manifest.addon.id != want
                {
                    manager.notice = Some((
                        Tone::Error,
                        format!(
                            "That file is {}, not an update of {want}",
                            inspection.package.manifest.addon.name
                        ),
                    ));
                    return;
                }
                if let Some(why) = inspection.blocked() {
                    // A revoked key can never be installed: that is an error, not a "not now".
                    let tone = if inspection.package.trust.is_refused() {
                        Tone::Error
                    } else {
                        Tone::Warning
                    };
                    manager.notice = Some((tone, why));
                    return;
                }
                manager.notice = None;
                manager.prompt = Some(Prompt {
                    path,
                    inspection,
                    tick: false,
                });
            }
        }
    }

    fn prompt_ui(&mut self, ctx: &egui::Context, manager: &mut Manager, actions: &mut Vec<Act>) {
        let Some(prompt) = &mut manager.prompt else {
            return;
        };
        let mut cancel = false;
        let mut go = false;
        let title = install_prompt_title(prompt);
        // Escape and a click outside answer nothing: only the buttons do.
        let _ = super::panel::modal(
            ctx,
            "addon_install_prompt",
            title,
            [novo_theme::dialog_width::MEDIUM, 0.0],
            |ui| install_prompt_ui(ui, prompt, &mut cancel, &mut go),
        );
        if cancel {
            if let Some(p) = manager.prompt.take() {
                remove_download(&p.path);
            }
            manager.queue.clear();
        } else if go {
            actions.push(Act::Install {
                path: prompt.path.clone(),
                accept: prompt.tick,
            });
        }
    }

    // ------------------------------------------------------------------
    // Declared panels

    fn addon_panels(&mut self, ctx: &egui::Context) {
        let panels: Vec<_> = self.wb.addons.ext.panels.clone();
        for panel in panels {
            let shown = match panel.slot {
                Slot::Floating => self.wb.addons.open_panels.contains(&panel.id),
                Slot::LiveViewCard => {
                    self.wb.live.on && !self.wb.addons.closed_cards.contains(&panel.id)
                }
            };
            if !shown {
                continue;
            }
            let layout = self
                .wb
                .addons
                .set
                .read_file(&panel.addon_id, &panel.file)
                .map_err(|e| e.to_string())
                .and_then(|b| PanelLayout::parse(&b).map_err(|e| e.to_string()));
            let mut open = true;
            let title = format!("{} {}", icons::ADDON_ICON, panel.title);
            let env = PanelEnv {
                has_engine: self
                    .wb
                    .addons
                    .set
                    .get(&panel.addon_id)
                    .and_then(|e| e.manifest.as_ref())
                    .is_some_and(|m| m.engine.is_some()),
                lamps: self
                    .wb
                    .addons
                    .lamps
                    .iter()
                    .filter(|((id, _), _)| id == &panel.addon_id)
                    .map(|((_, lamp), v)| (lamp.clone(), *v))
                    .collect(),
                bars: self
                    .wb
                    .addons
                    .bars
                    .iter()
                    .filter(|((id, _), _)| id == &panel.addon_id)
                    .map(|((_, bar), v)| (bar.clone(), *v))
                    .collect(),
                panel: panel.id.clone(),
            };
            // A controller add-on's panel talks to its own engine only, so it says so itself:
            // installed packs do not, and nothing in the drawing would move (PW-B-102).
            let standalone = self
                .wb
                .addons
                .set
                .get(&panel.addon_id)
                .and_then(|e| e.manifest.as_ref())
                .is_some_and(|m| {
                    m.contributions
                        .iter()
                        .any(|c| c.kind == "controller-profile")
                });
            let mut clicked: Vec<String> = Vec::new();
            super::panel::dialog(ctx, title, [320.0, 0.0])
                .id(super::panel::id(&panel.id))
                .open(&mut open)
                .show(ctx, |ui| match &layout {
                    Ok(layout) => {
                        if standalone {
                            ui.label(STANDALONE_PANEL_NOTE);
                            ui.add_space(space::S);
                        }
                        for w in &layout.widgets {
                            widget_ui(ui, w, &env, &mut clicked);
                        }
                        ui.add_space(space::S);
                        ui.weak(format!("From the add-on {}", panel.addon_name));
                    }
                    Err(why) => {
                        inline_flag(ui, true, false, "Panel did not draw", why);
                    }
                });
            let local = panel
                .id
                .strip_prefix(&format!("addon.{}.", panel.addon_id))
                .unwrap_or(&panel.id)
                .to_owned();
            for button in clicked {
                let sent = json!({ "panel": local, "id": button });
                if let Some(Err(why)) =
                    self.addon_engine_send(&panel.addon_id, "button", &sent, Origin::Button)
                    && !self.wb.addons.stopped.contains_key(&panel.addon_id)
                {
                    self.message(Level::Info, why);
                }
            }
            if !open {
                self.wb.addons.open_panels.remove(&panel.id);
                self.wb.addons.closed_cards.insert(panel.id.clone());
            }
        }
    }
}

const STANDALONE_PANEL_NOTE: &str = "This panel only simulates by itself: it does not drive \
    your drawing. To drive the drawing, start the live view and press Controller… on the Live \
    potentials card.";

/// What a panel needs to know about its add-on to draw: whether an engine can answer the
/// buttons, and the lamp states the engine last set.
pub(super) struct PanelEnv {
    pub(super) has_engine: bool,
    pub(super) lamps: BTreeMap<String, (Option<Role>, Option<bool>)>,
    pub(super) bars: BTreeMap<String, f64>,
    /// The panel's registry id, to keep what a widget remembers (a tab, a selector) apart.
    pub(super) panel: String,
}

// ----------------------------------------------------------------------
// Drawing

pub(super) enum Act {
    /// Choose a file; `Some(id)` when it must be an update of that add-on.
    Pick(Option<String>),
    Select(String),
    /// Ask the catalogue for its list.
    Refresh,
    /// Download this catalogue add-on, then show the install prompt.
    Fetch(Box<novo_addons::catalogue::Entry>),
    /// Install every ticked catalogue add-on, requirements first, one prompt each.
    InstallSelected,
    /// Tick or untick a catalogue add-on.
    Tick(String, bool),
    Install {
        path: PathBuf,
        accept: bool,
    },
    Enable(String, bool),
    Remove(String),
    /// Take everything this add-on stored in the open project out of it.
    RemoveProjectData(String),
    RollBack(String),
    OpenFolder,
}

/// Deletes a package the catalogue downloaded (`downloads/catalogue-*.kcaddon`) once it is installed
/// or cancelled. A file the person picked is never touched.
fn remove_download(path: &std::path::Path) {
    let ours = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("catalogue-") && n.ends_with(".kcaddon"))
        && path
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|d| d == "downloads");
    if ours {
        let _ = std::fs::remove_file(path);
    }
}

fn pick_package() -> Option<PathBuf> {
    crate::dialogs::FileDialog::new()
        .set_title("Choose an add-on file")
        .add_filter("KoperCAD add-on", &["kcaddon"])
        .pick_file()
}

/// Opens a folder in the file manager of the platform, without elevation.
fn open_folder(path: &std::path::Path) -> std::io::Result<()> {
    crate::app::system_open::open_path(path)
}

/// The state shown on a row and in the details: a pill text, a tone and an icon.
fn status_look(status: &Status) -> (&'static str, Tone, &'static str) {
    match status {
        Status::Enabled => ("On", Tone::Success, icons::addon::ON),
        Status::Disabled => ("Off", Tone::Info, icons::addon::OFF),
        Status::Incompatible(why) if novo_addons::deps::is_companion_reason(why) => {
            ("Needs another add-on", Tone::Warning, icons::addon::BLOCKED)
        }
        Status::Incompatible(_) => (
            "Needs another version",
            Tone::Warning,
            icons::addon::BLOCKED,
        ),
        Status::Failed(_) => ("Failed", Tone::Error, icons::addon::FAILED),
    }
}

/// How a package's signature shows: the words (the state is always spelled out, so the glyph and
/// the colour only repeat it), the colour family and the mark. Five states, five different words
/// and marks: signed, unsigned, unknown key, revoked key, signature does not match.
pub(super) fn trust_look(trust: &Trust, accepted: bool) -> (String, Tone, &'static str) {
    let words = match trust {
        Trust::Unsigned { note } if accepted => {
            format!("Unsigned (you accepted it): {note}")
        }
        Trust::UnknownKey { .. } if accepted => {
            format!("{} (you accepted it)", trust.sentence())
        }
        other => other.sentence(),
    };
    match trust {
        Trust::Signed { .. } => (words, Tone::Success, icons::addon::SIGNED),
        Trust::Unsigned { .. } => (words, Tone::Warning, icons::addon::UNSIGNED),
        Trust::UnknownKey { .. } => (words, Tone::Warning, icons::addon::UNKNOWN_KEY),
        Trust::Revoked { .. } => (words, Tone::Error, icons::addon::BLOCKED),
        Trust::Tampered { .. } => (words, Tone::Error, icons::addon::FAILED),
    }
}

/// The warning above the "I trust this file" tick, which differs for a file with no signature
/// and one signed by a key this PC does not know. `None` for the states that never get a tick.
pub(super) fn tick_warning(trust: &Trust) -> Option<String> {
    match trust {
        Trust::Unsigned { .. } => Some(
            "Nobody you trust signed this file. Install it only if you know where it came from."
                .to_owned(),
        ),
        Trust::UnknownKey { key_id } => Some(format!(
            "This file is signed with the key {key_id}, which this PC does not know, so it could be anyone. \
             Install it only if you know where it came from."
        )),
        _ => None,
    }
}

/// Per running engine: calls so far, most steps one call used, steps one call may use.
type EngineLoad = BTreeMap<String, (u64, u64, u64)>;

/// What the open project holds for one add-on id.
pub(super) struct Kept {
    pub(super) id: String,
    /// The add-on's name when it is installed, `None` when the project holds data for one that
    /// is not here (the data is kept untouched either way).
    pub(super) installed: Option<String>,
    pub(super) blocks: usize,
    pub(super) bytes: usize,
}

pub(super) fn kept_in(project: &novo_core::Project, set: &AddonSet) -> Vec<Kept> {
    let data = &project.info().addon_data;
    data.addons()
        // The lesson's own mark is not an add-on's data.
        .filter(|id| *id != crate::app::learn::LESSON_MARK)
        .map(|id| Kept {
            id: id.to_owned(),
            installed: set.get(id).map(|e| e.display_name().to_owned()),
            blocks: data.blocks(id).count(),
            bytes: data.blocks(id).map(|(_, b)| b.text.len()).sum(),
        })
        .collect()
}

/// What the running engines look like to Details: why one stopped, and what each has used.
struct Engines<'a> {
    stopped: &'a BTreeMap<String, String>,
    load: &'a EngineLoad,
    /// What the open project stores for add-ons.
    kept: &'a [Kept],
}

/// Id of the controller add-on (`addons/controllers`): the controller import wizard needs it.
pub(super) const CONTROLLERS_ADDON: &str = "controllers";

/// Why File > Import... > Controller profile is greyed while the add-on is not on.
pub(super) const CONTROLLERS_NEEDED: &str =
    "Needs the Controllers add-on: install and turn it on in File > Add-ons...";

fn manager_ui(
    ui: &mut egui::Ui,
    m: &mut Manager,
    set: &AddonSet,
    root: Option<&std::path::Path>,
    can_store: bool,
    engines: &Engines,
    actions: &mut Vec<Act>,
) {
    let kept = engines.kept;
    let p = crate::theme::ui_palette();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Add-ons")
                .heading()
                .color(p.text_primary),
        );
        super::window_help::note(
            ui,
            "Extra features. Install one from the catalogue (Refresh, then Install), from a .kcaddon file with the button, or drop the file on this window. Nothing is installed for you. The program contacts the catalogue only when you press Refresh or Install. Without a profile folder add-ons cannot be kept.",
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(can_store, |ui| {
                if widgets::primary_button(
                    ui,
                    &format!("{} Install from file...", icons::addon::INSTALL),
                )
                .clicked()
                {
                    actions.push(Act::Pick(None));
                }
            });
        });
    });
    for warning in &set.warnings {
        inline_flag(ui, false, false, "Add-on list", warning);
    }
    if let Some((tone, text)) = &m.notice {
        let text = text.clone();
        match tone {
            Tone::Error => {
                inline_flag(ui, true, false, "Add-on action failed", &text);
                // What was refused and why is the answer to the button just pressed: it is
                // read without opening the flag (PW-A-003).
                ui.label(&text);
                if let Some((_, entry)) = m.retry.as_ref().filter(|(said, _)| *said == text)
                    && ui.button("Retry").clicked()
                {
                    actions.push(Act::Fetch(entry.clone()));
                }
            }
            Tone::Warning => {
                inline_flag(ui, false, false, "Add-on notice", &text);
                ui.label(&text);
            }
            _ => {
                widgets::banner(ui, *tone, &text, |_| {});
            }
        }
    }
    ui.add_space(space::S);
    if !can_store {
        widgets::empty_state(
            ui,
            EmptySize::Panel,
            icons::ADDON_ICON,
            "Add-ons are not available here",
            "This session has no profile folder to keep them in.",
            |_| {},
        );
        return;
    }
    let full = ui.available_size();
    let left_width = 300.0_f32.min(full.x * 0.4);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left_width, full.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| list_ui(ui, m, set, kept, actions),
        );
        ui.separator();
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), full.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| match m.selected.as_ref().and_then(|id| set.get(id)) {
                Some(entry) => details_ui(
                    ui,
                    m,
                    set,
                    entry,
                    root,
                    engines.stopped.get(&entry.id).map(String::as_str),
                    engines.load.get(&entry.id).copied(),
                    actions,
                ),
                None if m.wanted.as_ref().map(|w| &w.0) == m.selected.as_ref()
                    && m.wanted.is_some() =>
                {
                    let name = m.wanted.as_ref().map_or("", |w| w.1.as_str());
                    widgets::empty_state(
                        ui,
                        EmptySize::Panel,
                        icons::ADDON_ICON,
                        &format!("The add-on \"{name}\" is not installed"),
                        "Press Refresh under Available to look for it, or install its .kcaddon file.",
                        |ui| {
                            if widgets::primary_button(ui, "Install from file...").clicked() {
                                actions.push(Act::Pick(None));
                            }
                        },
                    )
                }
                None if set.entries.is_empty() => widgets::empty_state(
                    ui,
                    EmptySize::Panel,
                    icons::ADDON_ICON,
                    "No add-ons installed",
                    "Install a .kcaddon file to add features.",
                    |ui| {
                        if widgets::primary_button(ui, "Install from file...").clicked() {
                            actions.push(Act::Pick(None));
                        }
                    },
                ),
                None => {
                    ui.weak("Choose an add-on on the left.");
                }
            },
        );
    });
}

fn list_ui(
    ui: &mut egui::Ui,
    m: &mut Manager,
    set: &AddonSet,
    kept: &[Kept],
    actions: &mut Vec<Act>,
) {
    let p = crate::theme::ui_palette();
    ui.add(
        egui::TextEdit::singleline(&mut m.filter)
            .hint_text("Find an add-on")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(space::S);
    let needle = m.filter.trim().to_lowercase();
    egui::ScrollArea::vertical()
        .id_salt("addon_list")
        .auto_shrink([false, false])
        .max_height((ui.available_height() - 64.0 - kept_height(kept)).max(80.0))
        .show(ui, |ui| {
            for entry in set.entries.iter().filter(|e| {
                needle.is_empty()
                    || e.display_name().to_lowercase().contains(&needle)
                    || e.id.contains(&needle)
            }) {
                let selected = m.selected.as_deref() == Some(entry.id.as_str());
                let (pill, tone, glyph) = status_look(&entry.status);
                let name = entry.display_name().to_owned();
                let response = widgets::row(ui, selected, |ui| {
                    ui.label(egui::RichText::new(icons::ADDON_ICON).color(p.text_secondary));
                    // From the right first, so a long name is cut short and the version
                    // never runs under the status.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{glyph} {pill}")).color(tone.color(p)),
                        );
                        ui.label(
                            egui::RichText::new(entry.active.to_string()).color(p.text_tertiary),
                        );
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let text = egui::RichText::new(&name).color(p.text_primary);
                            ui.add(egui::Label::new(text).truncate());
                        });
                    });
                });
                if response.clicked() {
                    actions.push(Act::Select(entry.id.clone()));
                }
            }
            // Inside the scroll area, so a long catalogue and its "Install selected" stay reachable.
            ui.add_space(space::S);
            available_ui(ui, m, set, actions);
        });
    ui.add_space(space::S);
    kept_ui(ui, m, kept, actions);
}

/// "Available": the catalogue's add-ons that are not installed. Nothing is fetched until the
/// person presses Refresh.
fn available_ui(ui: &mut egui::Ui, m: &Manager, set: &AddonSet, actions: &mut Vec<Act>) {
    let p = crate::theme::ui_palette();
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Available").color(p.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let busy = matches!(m.catalogue, Shelf::Loading(_));
            ui.add_enabled_ui(!busy, |ui| {
                if ui.button("Refresh").clicked() {
                    actions.push(Act::Refresh);
                }
            });
        });
    });
    match &m.catalogue {
        Shelf::Idle => {}
        Shelf::Loading(_) => {
            ui.spinner();
        }
        Shelf::Failed(e) => {
            ui.colored_label(p.text_secondary, e);
        }
        Shelf::Ready(c) => {
            let app = Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default();
            let offers: Vec<_> = c
                .offers(app)
                .into_iter()
                .filter(|e| set.get(&e.id).is_none())
                .collect();
            let running = novo_addons::deps::running(&set.entries);
            for e in offers {
                let missing: Vec<String> = e
                    .all_requires()
                    .iter()
                    .filter(|d| !running.contains_key(&d.id))
                    .map(|d| d.id.clone())
                    .collect();
                let better: Vec<&str> = e
                    .recommends
                    .iter()
                    .filter(|d| !running.contains_key(&d.id))
                    .map(|d| d.id.as_str())
                    .collect();
                ui.horizontal(|ui| {
                    let mut on = m.ticked.contains(&e.id);
                    if ui
                        .checkbox(&mut on, "")
                        .on_hover_text("Tick to install with Install selected")
                        .changed()
                    {
                        actions.push(Act::Tick(e.id.clone(), on));
                    }
                    ui.label(egui::RichText::new(icons::ADDON_ICON).color(p.text_secondary));
                    ui.label(
                        egui::RichText::new(format!("{} {}", e.name, e.version))
                            .color(p.text_primary),
                    )
                    .on_hover_text(&e.description);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let busy = m.downloading.is_some() || !m.queue.is_empty();
                        ui.add_enabled_ui(!busy, |ui| {
                            let r = ui.button("Install");
                            let r = if missing.is_empty() {
                                r
                            } else {
                                r.on_hover_text(format!("Also needs: {}", missing.join(", ")))
                            };
                            if r.clicked() {
                                actions.push(Act::Fetch(Box::new(e.clone())));
                            }
                        });
                    });
                });
                if !missing.is_empty() {
                    ui.weak(format!(
                        "      Needs {} (Install selected adds it first)",
                        missing.join(", ")
                    ));
                }
                if !better.is_empty() {
                    ui.weak(format!("      Better with {}", better.join(", ")));
                }
            }
            if !m.ticked.is_empty() || !m.queue.is_empty() {
                let busy = m.downloading.is_some() || m.prompt.is_some() || !m.queue.is_empty();
                ui.add_enabled_ui(!busy, |ui| {
                    if widgets::primary_button(
                        ui,
                        &format!("Install selected ({})", m.ticked.len()),
                    )
                    .clicked()
                    {
                        actions.push(Act::InstallSelected);
                    }
                });
                ui.weak("One add-on at a time, each with its own prompt. Nothing is bundled.");
            }
            for s in c.skipped.iter().take(2) {
                ui.weak(format!("Left out: {s}"));
            }
        }
    }
    ui.add_space(space::S);
}

fn kept_height(kept: &[Kept]) -> f32 {
    if kept.is_empty() {
        0.0
    } else {
        40.0 + 52.0 * kept.len().min(2) as f32
    }
}

/// "Data in this project": what add-ons stored in the open project, including for add-ons that
/// are not installed. The data stays in the file untouched; removing it is the person's choice.
fn kept_ui(ui: &mut egui::Ui, m: &mut Manager, kept: &[Kept], actions: &mut Vec<Act>) {
    if kept.is_empty() {
        return;
    }
    let p = crate::theme::ui_palette();
    ui.add_space(space::S);
    ui.separator();
    ui.label(egui::RichText::new("Data in this project").color(p.text_primary));
    egui::ScrollArea::vertical()
        .id_salt("addon_kept")
        .max_height(52.0 * 2.0)
        .show(ui, |ui| {
            for k in kept {
                ui.horizontal(|ui| {
                    let name = k.installed.as_deref().unwrap_or(k.id.as_str());
                    ui.label(egui::RichText::new(name).color(p.text_primary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if m.confirm_data.as_deref() == Some(k.id.as_str()) {
                            if widgets::danger_button(ui, "Remove data").clicked() {
                                actions.push(Act::RemoveProjectData(k.id.clone()));
                            }
                            if ui.button("Keep it").clicked() {
                                m.confirm_data = None;
                            }
                        } else if widgets::ghost_button(ui, "Remove...").clicked() {
                            m.confirm_data = Some(k.id.clone());
                        }
                    });
                });
                let what = match &k.installed {
                    Some(_) => format!("{} (installed)", size_text(k)),
                    None => format!("{}, add-on not installed: kept as it is", size_text(k)),
                };
                ui.add(egui::Label::new(egui::RichText::new(what).color(p.text_tertiary)).wrap());
            }
        });
}

fn size_text(k: &Kept) -> String {
    let blocks = if k.blocks == 1 { "block" } else { "blocks" };
    format!("{} {blocks}, {} KB", k.blocks, k.bytes.div_ceil(1024))
}

#[allow(clippy::too_many_arguments)]
fn details_ui(
    ui: &mut egui::Ui,
    m: &mut Manager,
    set: &AddonSet,
    entry: &Entry,
    root: Option<&std::path::Path>,
    stopped: Option<&str>,
    load: Option<(u64, u64, u64)>,
    actions: &mut Vec<Act>,
) {
    let p = crate::theme::ui_palette();
    // The buttons under the details: one row, and a second while removing is being confirmed.
    let footer = if m.confirm_remove.as_deref() == Some(entry.id.as_str()) {
        80.0
    } else {
        44.0
    };
    egui::ScrollArea::vertical()
        .id_salt("addon_details")
        .auto_shrink([false, false])
        .max_height((ui.available_height() - footer).max(80.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(entry.display_name())
                        .heading()
                        .color(p.text_primary),
                );
                ui.label(egui::RichText::new(entry.active.to_string()).color(p.text_secondary));
                let on = entry.status.is_enabled();
                let can_toggle = matches!(entry.status, Status::Enabled | Status::Disabled);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Room for the scroll bar, so the label is never clipped at the minimum width.
                    ui.add_space(space::L);
                    ui.add_enabled_ui(can_toggle, |ui| {
                        let mut value = on;
                        if ui.checkbox(&mut value, "On").changed() {
                            actions.push(Act::Enable(entry.id.clone(), value));
                        }
                    });
                });
            });
            if let Some(manifest) = &entry.manifest {
                let a = &manifest.addon;
                ui.label(
                    egui::RichText::new(publisher_line(&a.publisher, entry.trust.is_signed()))
                        .color(p.text_secondary),
                );
                if !a.description.is_empty() {
                    ui.add_space(space::S);
                    ui.label(&a.description);
                }
            }
            ui.add_space(space::M);
            if let Some(why) = stopped {
                inline_flag(
                    ui,
                    true,
                    false,
                    "Stopped",
                    &format!("It stopped: {why}. Turn it off and on again to start it."),
                );
            }
            // A running engine: how much of its step budget its busiest call used, and a warning
            // when one slightly heavier call would stop it.
            if let (Some((calls, peak, budget)), None) = (load, stopped) {
                let (text, near) = novo_addons::budget_note(calls, peak, budget);
                if near {
                    inline_flag(ui, false, false, "Near its step budget", &text);
                } else {
                    ui.weak(text);
                }
            }
            match &entry.status {
                Status::Incompatible(why) => {
                    inline_flag(ui, false, false, "Installed but off", &format!("It is installed but off: {why}."));
                }
                Status::Failed(why) => {
                    inline_flag(ui, true, false, "Did not load", &format!("It did not load: {why}."));
                }
                _ => {}
            }
            let (trust_text, tone, glyph) = trust_look(&entry.trust, entry.accepted_unsigned);
            ui.label(egui::RichText::new(format!("{glyph} {trust_text}")).color(tone.color(p)));
            if let Some(manifest) = &entry.manifest {
                companions_ui(ui, manifest, set);
            }

            if let Some(manifest) = &entry.manifest {
                ui.add_space(space::M);
                widgets::section_label(ui, "What it may do");
                if manifest.addon.permissions.is_empty() {
                    ui.weak("No permissions");
                }
                for perm in &manifest.addon.permissions {
                    ui.label(format!("•  {}", perm.describe()));
                }
                if manifest.engine.is_some() {
                    super::dialog_ui::explained(ui, "Runs in a sandbox", "It carries a program (engine.wasm). It runs in a sandbox: it cannot use files, the network or the clock.");
                }

                ui.add_space(space::M);
                widgets::section_label(ui, "What it adds");
                let mut any = false;
                for c in &manifest.commands {
                    any = true;
                    let home = match (c.home, c.menu.as_deref()) {
                        (novo_addons::manifest::HomeKind::Menu, Some(area)) => format!("{area} menu"),
                        (novo_addons::manifest::HomeKind::Rail, _) => {
                            format!("{} rail", c.workspaces.join(", "))
                        }
                        _ => "command search only".to_owned(),
                    };
                    let key = c
                        .key
                        .as_deref()
                        .map_or(String::new(), |k| format!(", key {k}"));
                    ui.label(format!("•  {}  ({home}{key})", c.label));
                }
                for panel in &manifest.panels {
                    any = true;
                    ui.label(format!("•  Panel: {}", panel.title));
                }
                for line in adds::lines(manifest, |file| set.read_file(&entry.id, file).ok()) {
                    any = true;
                    ui.label(format!("•  {line}"));
                }
                if !entry.icons.is_empty() {
                    any = true;
                    ui.label(format!("•  {} icon(s) of its own", entry.icons.len()));
                }
                if !any {
                    ui.weak("Nothing yet.");
                }

                ui.add_space(space::M);
                widgets::section_label(ui, "Files, checked at every start");
                fingerprint_row(ui, "Fingerprint", &entry.fingerprint);
                for (path, hash) in &manifest.files {
                    let ok = entry.verified.get(path).copied().unwrap_or(false);
                    ui.horizontal(|ui| {
                        let (mark, color) = if ok {
                            (icons::status::OK, p.success)
                        } else {
                            (icons::status::ERROR, p.error)
                        };
                        ui.label(egui::RichText::new(mark).color(color));
                        ui.label(path);
                        ui.label(egui::RichText::new(hash.chars().take(12).collect::<String>() + "…").color(p.text_tertiary));
                    });
                }
            }
            if let Some(root) = root {
                ui.add_space(space::M);
                ui.weak(format!("Installed in {}", root.display()));
            }
        });
    ui.add_space(space::S);
    // The confirm takes a row of its own: beside the other buttons it covered "Show folder".
    let confirming = m.confirm_remove.as_deref() == Some(entry.id.as_str());
    ui.horizontal(|ui| {
        if ui.button("Update from file...").clicked() {
            actions.push(Act::Pick(Some(entry.id.clone())));
        }
        if let Some(prev) = entry.previous
            && ui.button(format!("Roll back to {prev}")).clicked()
        {
            actions.push(Act::RollBack(entry.id.clone()));
        }
        if ui.button("Show folder").clicked() {
            actions.push(Act::OpenFolder);
        }
        if !confirming {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::ghost_button(ui, "Remove").clicked() {
                    m.confirm_remove = Some(entry.id.clone());
                }
            });
        }
    });
    if confirming {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::danger_button(ui, "Remove for good").clicked() {
                actions.push(Act::Remove(entry.id.clone()));
            }
            if ui.button("Keep it").clicked() {
                m.confirm_remove = None;
            }
        });
    }
}

/// "Works with": the add-ons this one needs (it stays off without them) and the ones it is better
/// with (it works without them). Each row says whether it is running.
fn companions_ui(ui: &mut egui::Ui, manifest: &novo_addons::Manifest, set: &AddonSet) {
    if manifest.dependencies.is_empty() {
        return;
    }
    let p = crate::theme::ui_palette();
    let report = novo_addons::deps::check(manifest, &set.entries);
    ui.add_space(space::M);
    widgets::section_label(ui, "Works with");
    for (rows, heading) in [
        (&report.requires, "Needs"),
        (&report.recommends, "Better with"),
    ] {
        for row in rows {
            let (mark, color, text) = match &row.state {
                novo_addons::DepState::Met { version } => (
                    icons::status::OK,
                    p.success,
                    format!("running, version {version}"),
                ),
                other => {
                    let why = match other {
                        novo_addons::DepState::Missing => "not installed".to_owned(),
                        novo_addons::DepState::NotRunning { why, .. } => why.clone(),
                        novo_addons::DepState::WrongVersion { have, .. } => {
                            format!("version {have} is installed")
                        }
                        novo_addons::DepState::Met { .. } => String::new(),
                    };
                    let range = if row.dep.version == "*" {
                        String::new()
                    } else {
                        format!("{}, ", row.dep.version)
                    };
                    (
                        icons::status::ERROR,
                        if heading == "Needs" {
                            p.error
                        } else {
                            p.text_secondary
                        },
                        format!("{range}{why}"),
                    )
                }
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(mark).color(color));
                ui.label(format!("{heading}: {}", row.dep.id));
                ui.label(egui::RichText::new(text).color(p.text_secondary));
            });
        }
    }
}

fn short(hash: &str) -> String {
    hash.chars().take(16).collect::<String>() + "…"
}

/// The publisher is the add-on's own claim unless a trusted key signed the package.
fn publisher_line(publisher: &str, signed: bool) -> String {
    if signed {
        format!("by {publisher}")
    } else {
        format!("claims to be from {publisher}")
    }
}

/// A hash as its first 16 characters and a Copy button for the whole of it, so it never wraps.
fn fingerprint_row(ui: &mut egui::Ui, label: &str, hash: &str) {
    ui.horizontal(|ui| {
        ui.weak(format!("{label} {}", short(hash)));
        if widgets::ghost_button(ui, "Copy")
            .on_hover_text("Copy the whole value")
            .clicked()
        {
            ui.ctx().copy_text(hash.to_owned());
        }
    });
}

/// The title of the install prompt: what is about to happen to which add-on.
fn install_prompt_title(prompt: &Prompt) -> String {
    let a = &prompt.inspection.package.manifest.addon;
    match &prompt.inspection.change {
        Change::Update { from } => format!("Update {} from {from} to {}", a.name, a.version),
        Change::Repair => format!("Repair {} {}", a.name, a.version),
        _ => format!("Install {} {}", a.name, a.version),
    }
}

fn install_prompt_ui(ui: &mut egui::Ui, prompt: &mut Prompt, cancel: &mut bool, go: &mut bool) {
    let p = crate::theme::ui_palette();
    let package = &prompt.inspection.package;
    let a = &package.manifest.addon;
    ui.label(
        egui::RichText::new(publisher_line(
            &a.publisher,
            prompt.inspection.package.trust.is_signed(),
        ))
        .color(p.text_secondary),
    );
    if !a.description.is_empty() {
        ui.add_space(space::S);
        ui.label(&a.description);
    }
    ui.add_space(space::M);
    let (trust_text, tone, glyph) = trust_look(&package.trust, false);
    ui.label(egui::RichText::new(format!("{glyph} {trust_text}")).color(tone.color(p)));
    if let Compat::No(why) = &prompt.inspection.compat {
        inline_flag(ui, false, false, "Does not fit this version", why);
    }
    ui.add_space(space::S);
    widgets::section_label(ui, "It asks to");
    if a.permissions.is_empty() {
        ui.weak("Nothing: it asks for no permissions.");
    }
    for perm in &a.permissions {
        ui.label(format!("•  {}", perm.describe()));
    }
    if package.manifest.engine.is_some() {
        super::dialog_ui::explained(
            ui,
            "Runs in a sandbox",
            "It carries a program (engine.wasm). It runs in a sandbox: it cannot use files, the network or the clock.",
        );
    }
    ui.add_space(space::S);
    fingerprint_row(ui, "Fingerprint", &package.fingerprint);
    fingerprint_row(ui, "File", &package.file_sha256);
    let needs_tick = prompt.inspection.needs_trust_tick();
    if needs_tick {
        ui.add_space(space::M);
        if let Some(text) = tick_warning(&package.trust) {
            inline_flag(ui, false, false, "Signer not known", &text);
        }
        ui.checkbox(&mut prompt.tick, "I trust this file");
    }
    ui.add_space(space::L);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!needs_tick || prompt.tick, |ui| {
                if widgets::primary_button(ui, "Install").clicked() {
                    *go = true;
                }
            });
            if ui.button("Cancel").clicked() {
                *cancel = true;
            }
        });
    });
}

/// One widget of a declared panel, in the program's own look.
pub(super) fn widget_ui(ui: &mut egui::Ui, w: &Widget, env: &PanelEnv, clicked: &mut Vec<String>) {
    let p = crate::theme::ui_palette();
    match w {
        Widget::Heading { text } => {
            ui.label(egui::RichText::new(text).heading().color(p.text_primary));
        }
        Widget::Label { text, weak } => {
            if *weak {
                ui.weak(text);
            } else {
                ui.label(text);
            }
        }
        Widget::Separator => {
            ui.separator();
        }
        Widget::Button { id, text, hint } => {
            // Without an engine nothing answers a press; say so instead of doing nothing.
            let response = ui.add_enabled(env.has_engine, egui::Button::new(text));
            let tip = if !env.has_engine {
                "This add-on has no engine to answer this button".to_owned()
            } else if hint.is_empty() {
                text.clone()
            } else {
                hint.clone()
            };
            if response.on_hover_text(tip).clicked() {
                clicked.push(id.clone());
            }
        }
        Widget::Lamp {
            id,
            text,
            state,
            lit,
        } => {
            let (set_state, set_lit) = env.lamps.get(id).copied().unwrap_or((None, None));
            let state = &set_state.unwrap_or(*state);
            let lit = &set_lit.unwrap_or(*lit);
            let color = match state {
                Role::Neutral => p.text_secondary,
                Role::Accent => p.accent,
                Role::Ok => p.success,
                Role::Warn => p.warning,
                Role::Error => p.error,
                Role::Info => p.info,
            };
            // Filled when lit, hollow when not, and the text always: never colour alone.
            let mark = if *lit { "●" } else { "○" };
            ui.label(egui::RichText::new(format!("{mark} {text}")).color(color));
        }
        Widget::Row { widgets } => {
            ui.horizontal_wrapped(|ui| {
                for child in widgets {
                    widget_ui(ui, child, env, clicked);
                }
            });
        }
        // Add-on API 2: drawn in `addons_widgets.rs` with the Controller card's own painters.
        other => panel_widgets::new_widget_ui(ui, other, env, clicked),
    }
}

/// Reads the cogs of the running add-ons (kind `cogs-library`): each `.cog.toml` with the program
/// it names, from the same folder of the package. One that cannot be read or does not load is
/// logged and left out.
fn read_addon_cogs(set: &AddonSet, stopped: &BTreeMap<String, String>) -> Vec<AddonCog> {
    let mut out = Vec::new();
    for (addon, path) in set.contributions("cogs-library") {
        if stopped.contains_key(&addon) {
            continue;
        }
        let read = |p: &str| -> Result<String, String> {
            set.read_file(&addon, p)
                .map_err(|e| e.to_string())
                .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
        };
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let loaded = read(&path).and_then(|toml| {
            let spec = novo_sim::cog::CogSpec::parse(&toml).map_err(|e| e.to_string())?;
            let program = if dir.is_empty() {
                spec.program.clone()
            } else {
                format!("{dir}/{}", spec.program)
            };
            let st = read(&program)?;
            novo_sim::cog::Cog::from_texts(file, &toml, &st).map_err(|e| e.to_string())?;
            Ok((toml, st))
        });
        match loaded {
            Ok((toml, st)) => out.push(AddonCog {
                addon_name: set
                    .get(&addon)
                    .and_then(|a| a.manifest.as_ref())
                    .map_or_else(|| addon.clone(), |m| m.addon.name.clone()),
                file: file.to_owned(),
                toml,
                st,
            }),
            Err(e) => log::warn!("add-ons: cog {path} of {addon}: {e}"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    mod content;
    mod examples;
    mod generator_starts;
    mod kit_lessons;
    mod look;
    mod manager;
    mod packs;
    mod trust;
    mod wizard_window;
}
