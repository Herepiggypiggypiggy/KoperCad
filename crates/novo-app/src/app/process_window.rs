//! The windows that run the process of a machine beside the live view (Pump pit, Air unit, Filter
//! plant): finding the plants of a project, running them all, and the frame around each window. A
//! module brings its own [`Process`]: the plant bound to the drawing, its picture and its controls.
//!
//! A project property says that a plant exists and how big it is, such as `process.pit`. When the
//! Factory builder puts a machine under a structure, the property goes along as
//! `process.pit@=C1+A1`: that plant then owns the devices below `=C1+A1`, and the one without a
//! place owns the rest.

use eframe::egui;
use novo_core::{Device, DeviceTag, Project};
use novo_sim::recorder::Recorder;
use novo_theme::kit::{SimRunState, SimSection, sim_run_bar, sim_section};

use super::live::LiveView;
use super::process_sim::{self, ProcessClock, text};
use super::state::NovoApp;
use super::workbench::SimWindows;

/// The controls of a window a lesson can point at: id, response and label.
pub(super) type Marks = Vec<(&'static str, egui::Response, &'static str)>;

/// The words around a process window.
pub(super) struct Words {
    pub title: &'static str,
    /// The id of its folds.
    pub id: &'static str,
    pub help: &'static str,
    /// Shown when the project has no such plant.
    pub missing: &'static str,
    /// What runs: "water" or "air".
    pub what: &'static str,
    /// Beside the Stop button: "Water runs".
    pub runs: &'static str,
    /// The time button lessons point at, 10× or 60×: its anchor and its words.
    pub fast: Option<(&'static str, &'static str)>,
    /// The window at its first opening, in points.
    pub size: [f32; 2],
}

/// A plant bound to the devices of a drawing.
pub(super) trait Process: Sized {
    /// The project property with its sizes.
    const KEY: &'static str;
    const WORDS: Words;

    fn bind(scope: &Scope, spec: &str) -> Result<Self, String>;
    /// Takes over how the plant stood before the project changed, if it is still the same plant.
    fn carry_on(&mut self, old: Self);
    /// At rest again, with what the person set kept.
    fn restart(&mut self);
    /// One step on the last solution of the circuit; sets the switches for the next one.
    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64);
    fn picture(&self, ui: &mut egui::Ui);
    fn controls(&mut self, ui: &mut egui::Ui, marks: &mut Marks);
    fn results(&self, ui: &mut egui::Ui);
    /// A fold with what can break, for a plant that has it.
    fn faults(&mut self, _ui: &mut egui::Ui) {}
    /// What the signal recorder draws of this plant: name, unit and the value now.
    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        Vec::new()
    }
    /// The process stopped: takes back what it changed in the live view, beside its switches.
    fn stopped(&mut self, _live: &mut LiveView) {}
}

/// The part of a project that belongs to one plant.
pub(super) struct Scope<'a> {
    pub project: &'a Project,
    place: DeviceTag,
    /// The places of the other plants of the same kind.
    others: Vec<DeviceTag>,
}

/// Whether `tag` lies at or below the structure `place`.
fn below(tag: &DeviceTag, place: &DeviceTag) -> bool {
    tag.function.starts_with(&place.function) && tag.location.starts_with(&place.location)
}

fn depth(place: &DeviceTag) -> usize {
    place.function.len() + place.location.len()
}

impl<'a> Scope<'a> {
    /// Where the plant stands (`=C1+A1`); empty for the one of the whole project.
    pub fn place(&self) -> String {
        self.place.to_string()
    }

    pub fn devices(&self) -> impl Iterator<Item = &'a Device> + '_ {
        self.project.devices().filter(|d| {
            below(&d.tag, &self.place)
                && !self
                    .others
                    .iter()
                    .any(|o| depth(o) > depth(&self.place) && below(&d.tag, o))
        })
    }
}

/// The places of the plants of one kind, with their sizes. The one without a place comes first.
fn places<'a>(project: &'a Project, key: &str) -> Vec<(DeviceTag, &'a str)> {
    let properties = &project.info().properties;
    properties
        .keys()
        .filter_map(|k| {
            let place = match k.strip_prefix(key)? {
                "" => DeviceTag::default(),
                rest => DeviceTag::parse(rest.strip_prefix('@')?).ok()?,
            };
            Some((place, text(properties, k)?))
        })
        .collect()
}

pub(super) struct Plant<P> {
    /// Where it stands (`=C1+A1`); empty for the plant of the whole project.
    pub place: String,
    pub process: P,
}

/// The plants of one kind: the property of each, its devices and its sizes.
pub(super) fn plants_of<'a>(project: &'a Project, kind: &str) -> Vec<(String, Scope<'a>, &'a str)> {
    let places = places(project, kind);
    let all: Vec<DeviceTag> = places.iter().map(|p| p.0.clone()).collect();
    places
        .into_iter()
        .map(|(place, spec)| {
            let scope = Scope {
                project,
                place,
                others: all.clone(),
            };
            (property(kind, &scope.place()), scope, spec)
        })
        .collect()
}

fn property(kind: &str, place: &str) -> String {
    match place {
        "" => kind.to_owned(),
        place => format!("{kind}@{place}"),
    }
}

/// The plants of the project, and why one of them was left out while the others run.
fn bind<P: Process>(project: &Project) -> (Result<Vec<Plant<P>>, String>, Option<String>) {
    let found = plants_of(project, P::KEY);
    if found.is_empty() {
        return (Err(P::WORDS.missing.into()), None);
    }
    let (mut out, mut why) = (Vec::new(), None);
    for (_, scope, spec) in found {
        match P::bind(&scope, spec) {
            Ok(process) => out.push(Plant {
                place: scope.place(),
                process,
            }),
            // A machine whose drawings are gone leaves its property behind: the others still run.
            Err(e) => why = why.or(Some(e)),
        }
    }
    match why {
        Some(why) if out.is_empty() => (Err(why), None),
        left_out => (Ok(out), left_out),
    }
}

/// What a process window remembers.
pub(crate) struct ProcessWindow<P> {
    pub(super) open: bool,
    pub(super) running: bool,
    revision: u64,
    pub(super) bound: Option<Result<Vec<Plant<P>>, String>>,
    /// The plant in view, of several.
    pub(super) shown: usize,
    /// Why a machine of the drawing is not in the window, while the others run.
    left_out: Option<String>,
}

impl<P> Default for ProcessWindow<P> {
    fn default() -> Self {
        ProcessWindow {
            open: false,
            running: false,
            revision: 0,
            bound: None,
            shown: 0,
            left_out: None,
        }
    }
}

impl<P: Process> ProcessWindow<P> {
    pub fn runs(&self) -> bool {
        self.open && self.running
    }

    /// Binds to the project when it changed. A plant that is still the same goes on where it was.
    fn sync(&mut self, project: &Project, mut live: Option<&mut LiveView>) {
        if matches!(self.bound, Some(Ok(_))) && self.revision == project.revision() {
            return;
        }
        let (mut new, left_out) = bind::<P>(project);
        self.left_out = left_out;
        let old = match self.bound.take() {
            Some(Ok(old)) => old,
            _ => Vec::new(),
        };
        for mut was in old {
            // What the old plant changed in the live view is taken back: a plant that is carried on puts its
            // overloads back at its next step, one that is not carried on (or not bound any more) must not leave them.
            if let Some(live) = live.as_deref_mut() {
                was.process.stopped(live);
            }
            if let Ok(new) = &mut new
                && let Some(now) = new.iter_mut().find(|p| p.place == was.place)
            {
                now.process.carry_on(was.process);
            }
        }
        self.revision = project.revision();
        self.bound = Some(new);
    }

    fn plants(&mut self) -> &mut [Plant<P>] {
        match &mut self.bound {
            Some(Ok(plants)) => plants,
            _ => &mut [],
        }
    }

    /// Lets every plant run for `dt` seconds: what has voltage in the last solution moves, and the
    /// switches take the position the process gives them, for the next solution. True while it runs.
    pub fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) -> bool {
        if !(self.runs() && live.on) {
            return false;
        }
        self.sync(project, Some(live));
        for plant in self.plants() {
            plant.process.advance(live, project, dt);
        }
        matches!(self.bound, Some(Ok(_)))
    }

    /// Gives the values of every running plant to the recorder.
    pub fn record(&self, recorder: &mut Recorder) {
        let Some(Ok(plants)) = &self.bound else {
            return;
        };
        if !self.runs() {
            return;
        }
        for plant in plants {
            for (name, unit, v) in plant.process.values() {
                let name = match plant.place.as_str() {
                    "" => name.to_owned(),
                    place => format!("{place} {name}"),
                };
                recorder.value(&name, unit, v);
            }
        }
    }

    /// The plant a project property describes, while this window runs.
    pub fn running_plant(&self, property_key: &str) -> Option<&P> {
        let plants = match &self.bound {
            Some(Ok(plants)) if self.runs() => plants,
            _ => return None,
        };
        plants
            .iter()
            .find(|p| property(P::KEY, &p.place) == property_key)
            .map(|p| &p.process)
    }

    /// The process of the plant in view.
    #[cfg(test)]
    pub fn shown_for_test(&mut self) -> &mut P {
        let shown = self.shown;
        match &mut self.bound {
            Some(Ok(plants)) => &mut plants[shown].process,
            Some(Err(why)) => panic!("{why}"),
            None => panic!("not bound"),
        }
    }

    /// Draws the window. True when the person started or stopped the process.
    fn show(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        live_on: bool,
        waits: bool,
        clock: &mut ProcessClock,
        marks: &mut Marks,
    ) -> bool {
        self.sync(project, None);
        let words = P::WORDS;
        let running = self.running && live_on;
        let (mut open, mut toggle) = (true, false);
        process_sim::window(ctx, words.title, words.size, &mut open).show(ctx, |ui| {
            super::window_help::add(ui.ctx(), words.help);
            if waits {
                process_sim::start_note(ui);
            }
            let plants = match self.bound.as_mut() {
                Some(Ok(plants)) => plants,
                Some(Err(why)) => {
                    ui.label(why.as_str());
                    return;
                }
                None => return,
            };
            self.shown = self.shown.min(plants.len() - 1);
            if let Some(why) = &self.left_out {
                ui.label(format!("One machine is left out: {why}"));
            }
            if plants.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Machine");
                    for (i, plant) in plants.iter().enumerate() {
                        let name = match plant.place.as_str() {
                            "" => "This project",
                            place => place,
                        };
                        ui.selectable_value(&mut self.shown, i, name);
                    }
                });
            }
            let process = &mut plants[self.shown].process;
            process.picture(ui);
            sim_section(ui, words.id, SimSection::Run, true, |ui| {
                let run = if running {
                    SimRunState::Continuous {
                        caption: words.runs,
                    }
                } else {
                    SimRunState::Idle
                };
                let out = sim_run_bar(ui, "Run", None, None, run);
                toggle = out.run || out.cancel;
                process.controls(ui, marks);
                let times = process_sim::factor_row(ui, words.what, clock);
                if let Some((id, label)) = words.fast
                    && let Some((_, button)) = times.into_iter().find(|(l, _)| l == label)
                {
                    marks.push((id, button, label));
                }
            });
            sim_section(ui, words.id, SimSection::Result, true, |ui| {
                process.results(ui);
            });
            process.faults(ui);
        });
        if toggle {
            if !running && !self.running {
                for plant in self.plants() {
                    plant.process.restart();
                }
            }
            self.running = !running;
        }
        if !open {
            self.open = false;
            self.running = false;
        }
        toggle
    }
}

impl NovoApp {
    /// Opens a process window with the process running, and the live view with it; or closes it.
    pub(super) fn toggle_process<P: Process>(
        &mut self,
        window: fn(&mut SimWindows) -> &mut ProcessWindow<P>,
    ) {
        let state = window(&mut self.wb.sim_windows);
        state.open ^= true;
        if !state.open {
            state.running = false;
            for plant in state.plants() {
                plant.process.stopped(&mut self.wb.live);
            }
            return;
        }
        if let Some(doc) = self.backend.document() {
            state.sync(doc.project(), None);
        }
        state.running = matches!(state.bound, Some(Ok(_)));
        if state.running && !self.wb.live.on {
            self.toggle_live();
        }
    }

    pub(super) fn process_window<P: Process>(
        &mut self,
        ctx: &egui::Context,
        window: fn(&mut SimWindows) -> &mut ProcessWindow<P>,
    ) {
        if !window(&mut self.wb.sim_windows).open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let live_on = self.wb.live.on;
        let waits = process_sim::waits_for_start(&self.wb.live, doc.project());
        let mut clock = std::mem::take(&mut self.wb.sim_windows.process);
        let state = window(&mut self.wb.sim_windows);
        let mut marks = Marks::new();
        let toggled = state.show(ctx, doc.project(), live_on, waits, &mut clock, &mut marks);
        let running = state.running;
        if !running {
            for plant in state.plants() {
                plant.process.stopped(&mut self.wb.live);
            }
        }
        self.wb.sim_windows.process = clock;
        if toggled && running && !live_on {
            self.toggle_live();
        }
        for (id, response, label) in marks {
            self.anchor_response(id, &response, label);
        }
        if running && live_on {
            ctx.request_repaint_after(super::motion::frame_spacing(ctx));
        }
    }
}
