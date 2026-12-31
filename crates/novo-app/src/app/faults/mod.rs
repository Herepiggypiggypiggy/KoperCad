//! The Fault scenarios window (`sim.faults`, Simulate menu or the palette):
//! pick a scenario, run it, and read what the protection did. It shows the
//! timeline in words, one line per fault with the clearing device and whether
//! the selectivity held, and a timing diagram of fault, breakers and currents
//! that can be zoomed from the whole run down to milliseconds around the
//! fault, where the asymmetrical short-circuit current and the arc
//! interruption at a current zero are visible.
//!
//! The study (network, device curves, scenarios) is the file
//! `<project>.faults.json` next to the project file. Faults are added from
//! the drawing: right-click a wire, device or terminal (or a selection) >
//! Add fault, or Simulate > Add fault to selection (`sim.add_fault`). They
//! are stored in that same file (a `faults` list; no change to the project
//! file format) and listed in this window, each run as a scenario of its
//! own. The built-in Example study shows only when the project has no
//! study file. Exports (SVG, CSV, VCD) go next to it. All numbers are
//! calculation values from the curves in the study.

use std::path::PathBuf;

use eframe::egui;
use novo_core::{AnyId, Netlist, Project, SymbolRole};
use novo_sim::fault::FaultKind;
use novo_sim::inject::Defect;
use novo_sim::protection::Band;
use novo_sim::scenario::{EventKind, ScenarioResult};
use novo_sim::study::{FaultWhat, Prepared, Study};
use novo_sim::timing::format_time;

use super::{Level, NovoApp};

mod from_drawing;

/// Which band of the curves the run uses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BandChoice {
    AsStudied,
    Fastest,
    Typical,
    Slowest,
}

impl BandChoice {
    fn label(self) -> &'static str {
        match self {
            BandChoice::AsStudied => "As in the study",
            BandChoice::Fastest => "Fastest trip",
            BandChoice::Typical => "Typical trip",
            BandChoice::Slowest => "Slowest trip",
        }
    }
}

pub(crate) struct FaultsWindow {
    /// The study as stored in the file.
    study: Study,
    /// The study with the project's faults as scenarios; what runs.
    prepared: Prepared,
    /// Where the study is saved; `None` for a project without a file yet.
    path: Option<PathBuf>,
    selected: usize,
    band: BandChoice,
    result: Option<Result<ScenarioResult, String>>,
    /// Time window of the diagram in seconds, `None` for the whole run.
    view: Option<(f64, f64)>,
    /// A run is needed (scenario, band or study changed).
    stale: bool,
    /// The built-in example study is showing: no `<project>.faults.json`
    /// exists, and the numbers are not from the drawing.
    example: bool,
}

#[cfg(test)]
impl FaultsWindow {
    pub(super) fn is_example(&self) -> bool {
        self.example
    }

    pub(super) fn fault_count(&self) -> usize {
        self.study.faults.len()
    }

    pub(super) fn selected_name(&self) -> String {
        self.prepared
            .study
            .scenarios
            .get(self.selected)
            .map_or_else(String::new, |s| s.name.clone())
    }
}

#[cfg(test)]
impl AddFault {
    pub(super) fn targets(&self) -> &[String] {
        &self.targets
    }
}

impl NovoApp {
    pub(super) fn toggle_faults(&mut self) {
        if self.wb.sim_windows.faults.take().is_some() {
            return;
        }
        self.open_faults(None);
    }

    /// Opens the window (again), on the scenario of fault `select` if given.
    fn open_faults(&mut self, select: Option<&str>) {
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let path = file.map(|f| f.with_extension("faults.json"));
        let example = !path.as_deref().is_some_and(|p| p.exists());
        let study = match path.as_deref().filter(|p| p.exists()) {
            Some(p) => match std::fs::read_to_string(p)
                .map_err(|e| e.to_string())
                .and_then(|t| Study::from_json(&t))
            {
                Ok(s) => {
                    self.job_ok("faults.read");
                    s
                }
                Err(why) => {
                    self.job_fail(
                        "faults.read",
                        "Study not read",
                        Level::Error,
                        format!("Could not read the study: {why}"),
                    );
                    return;
                }
            },
            None => Study::example(),
        };
        let prepared = study.prepared();
        let selected = select
            .and_then(|id| {
                prepared
                    .study
                    .scenarios
                    .iter()
                    .position(|s| s.name.starts_with(&format!("{id}:")))
            })
            .unwrap_or(0);
        self.wb.sim_windows.faults = Some(FaultsWindow {
            study,
            prepared,
            path,
            selected,
            band: BandChoice::AsStudied,
            result: None,
            view: None,
            stale: true,
            example,
        });
    }

    pub(super) fn faults_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sim_windows.faults.take() else {
            return;
        };
        if win.stale {
            win.result = Some(run_selected(&win));
            win.view = None;
            win.stale = false;
        }
        let mut open = true;
        let mut note: Option<Note> = None;
        super::panel::dialog(ctx, "Fault scenarios", [760.0, 640.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                header(ui, &mut win, &mut note);
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| match &win.result {
                    Some(Ok(result)) => {
                        let result = result.clone();
                        body(ui, &mut win, &result);
                    }
                    Some(Err(why)) => {
                        novo_theme::widgets::banner(
                            ui,
                            novo_theme::widgets::Level::Error,
                            why,
                            |_| {},
                        );
                    }
                    None => {}
                });
            });
        match note {
            Some(Note::Done(job, text, file)) => {
                self.job_ok(job);
                match file {
                    Some(file) => self.message_file(text, &file),
                    None => self.message(Level::Info, text),
                }
            }
            Some(Note::Failed(job, title, text)) => {
                self.job_fail(job, title, Level::Error, text);
            }
            None => {}
        }
        if open {
            self.wb.sim_windows.faults = Some(win);
        }
    }
}

/// What a button in the window did: the job, and its words.
enum Note {
    /// The job, the message, and the file it wrote (the message offers its folder).
    Done(&'static str, String, Option<std::path::PathBuf>),
    Failed(&'static str, &'static str, String),
}

fn run_selected(win: &FaultsWindow) -> Result<ScenarioResult, String> {
    let mut study = win.prepared.study.clone();
    let band = match win.band {
        BandChoice::AsStudied => None,
        BandChoice::Fastest => Some(Band::Fastest),
        BandChoice::Typical => Some(Band::Typical),
        BandChoice::Slowest => Some(Band::Slowest),
    };
    if let Some(band) = band {
        for d in &mut study.devices {
            d.band = band;
        }
    }
    study.run(win.selected)
}

fn header(ui: &mut egui::Ui, win: &mut FaultsWindow, note: &mut Option<Note>) {
    ui.horizontal(|ui| {
        ui.label("Scenario");
        let names: Vec<&str> = win
            .prepared
            .study
            .scenarios
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        if !names.is_empty()
            && novo_theme::kit::dropdown_sized(
                ui,
                "fault_scenario",
                &mut win.selected,
                &names,
                240.0,
            )
            .1
        {
            win.stale = true;
        }
        ui.label("Trip");
        const BANDS: [BandChoice; 4] = [
            BandChoice::AsStudied,
            BandChoice::Fastest,
            BandChoice::Typical,
            BandChoice::Slowest,
        ];
        let labels: Vec<&str> = BANDS.iter().map(|b| b.label()).collect();
        let mut band_ix = BANDS.iter().position(|b| *b == win.band).unwrap_or(0);
        let (band_response, band_changed) =
            novo_theme::kit::dropdown_sized(ui, "fault_band", &mut band_ix, &labels, 160.0);
        band_response.on_hover_text(
            "Every curve is a band. Fastest asks whether a start trips something it must \
             not; slowest whether the cable is still protected.",
        );
        if band_changed {
            win.band = BANDS[band_ix];
            win.stale = true;
        }
    });
    super::window_help::add(
        ui.ctx(),
        "A fault is a scenario. The program applies it to the network of the study, finds the \
         current through each protective device, and plays out which device trips and when. Add \
         faults by right-clicking a wire, device or terminal in the drawing > Add fault.",
    );
    if win.example {
        novo_theme::widgets::banner(
            ui,
            novo_theme::widgets::Level::Warning,
            "Example study, not your drawing",
            |_| {},
        );
        super::window_help::add(
            ui.ctx(),
            "The example study is a built-in pump feeder. It shows until you add a fault of your \
             own (right-click in the drawing > Add fault). Save study writes it next to the \
             project to edit by hand.",
        );
    }
    for w in &win.prepared.warnings {
        ui.colored_label(crate::theme::ui_palette().warning, w);
    }
    project_faults(ui, win, note);
    if win.prepared.study.scenarios.is_empty() {
        ui.weak("This study has no scenarios yet.");
    }
    if let Some(s) = win.prepared.study.scenarios.get(win.selected)
        && !s.description.is_empty()
    {
        ui.weak(&s.description);
    }
    // The reason the buttons are off has its own line above them.
    if win.path.is_none() {
        ui.weak("Save the project first: the study and exports go next to it.");
    }
    ui.horizontal(|ui| {
        let can_save = win.path.is_some();
        if ui
            .add_enabled_ui(can_save, |ui| {
                novo_theme::widgets::primary_button(ui, "Save study")
            })
            .inner
            .on_disabled_hover_text("Save the project first; the study is saved next to it")
            .on_hover_text("Writes the study file next to the project")
            .clicked()
            && let Some(path) = &win.path
        {
            *note = Some(
                match super::pdf::write_replacing(path, win.study.to_json().as_bytes()) {
                    Ok(()) => {
                        win.example = false;
                        Note::Done(
                            "faults.save",
                            format!("Saved {}", path.display()),
                            Some(path.clone()),
                        )
                    }
                    Err(e) => Note::Failed(
                        "faults.save",
                        "Study not saved",
                        format!("Could not save the study: {e}"),
                    ),
                },
            );
        }
        let exportable = matches!(win.result, Some(Ok(_))) && win.path.is_some();
        for (label, ext) in [
            ("Export SVG", "svg"),
            ("Export CSV", "csv"),
            ("Export VCD", "vcd"),
        ] {
            if ui
                .add_enabled(exportable, egui::Button::new(label))
                .on_disabled_hover_text("Save the project first; exports go next to it")
                .clicked()
                && let (Some(Ok(result)), Some(path)) = (&win.result, &win.path)
            {
                *note = Some(export(win, result, path, ext));
            }
        }
    });
}

/// The faults added from the drawing, each with Run and Remove.
fn project_faults(ui: &mut egui::Ui, win: &mut FaultsWindow, note: &mut Option<Note>) {
    if win.study.faults.is_empty() {
        return;
    }
    ui.add_space(2.0);
    ui.strong(format!(
        "Faults of this project ({})",
        win.study.faults.len()
    ));
    let mut run: Option<String> = None;
    let mut remove: Option<String> = None;
    for f in &win.study.faults {
        ui.horizontal(|ui| {
            ui.monospace(&f.id);
            ui.label(format!("{} at {}", f.what.label(), f.target));
            if ui.small_button("Run").clicked() {
                run = Some(f.id.clone());
            }
            if ui
                .small_button("Remove")
                .on_hover_text("Takes the fault out of the study file")
                .clicked()
            {
                remove = Some(f.id.clone());
            }
        });
    }
    if let Some(id) = run
        && let Some(i) = win
            .prepared
            .study
            .scenarios
            .iter()
            .position(|s| s.name.starts_with(&format!("{id}:")))
    {
        win.selected = i;
        win.stale = true;
    }
    if let Some(id) = remove {
        win.study.remove_fault(&id);
        win.prepared = win.study.prepared();
        win.selected = 0;
        win.stale = true;
        if let Some(path) = &win.path {
            *note = Some(
                match super::pdf::write_replacing(path, win.study.to_json().as_bytes()) {
                    Ok(()) => Note::Done("faults.save", format!("Removed fault {id}"), None),
                    Err(e) => Note::Failed(
                        "faults.save",
                        "Study not saved",
                        format!("Could not save the study: {e}"),
                    ),
                },
            );
        }
    }
}

fn export(
    win: &FaultsWindow,
    result: &ScenarioResult,
    study_path: &std::path::Path,
    ext: &str,
) -> Note {
    let stem = study_path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".faults.json"))
        .unwrap_or("study");
    let scenario = super::workshop::clean(
        win.prepared
            .study
            .scenarios
            .get(win.selected)
            .map_or("scenario", |s| s.name.as_str()),
    );
    let path = study_path.with_file_name(format!("{stem} {scenario}.{ext}"));
    let text = match ext {
        "svg" => result.diagram().to_svg(1100.0, win.view),
        "csv" => result.traces.to_csv(),
        _ => result.timing.to_vcd(),
    };
    match super::pdf::write_replacing(&path, text.as_bytes()) {
        Ok(()) => Note::Done(
            "faults.export",
            format!("Exported {}", path.display()),
            Some(path.clone()),
        ),
        Err(e) => Note::Failed(
            "faults.export",
            "Not exported",
            format!("Could not export: {e}"),
        ),
    }
}

fn body(ui: &mut egui::Ui, win: &mut FaultsWindow, r: &ScenarioResult) {
    for w in &r.warnings {
        ui.colored_label(crate::theme::ui_palette().warning, w);
    }
    for f in &r.faults {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Fault {} at {}", f.fault, f.node));
            ui.label(format!("Ik'' {:.0} A · peak {:.0} A", f.ik, f.peak));
            match (f.cleared_at, f.cleared_by.as_deref()) {
                (Some(t), Some(by)) => {
                    ui.label(format!(
                        "cleared at {} by {}",
                        format_time(t),
                        label(&win.study, by)
                    ));
                }
                (Some(t), None) => {
                    ui.label(format!("removed at {}", format_time(t)));
                }
                _ if f.ik > 0.0 => {
                    ui.colored_label(crate::theme::ui_palette().error, "never cleared");
                }
                _ => {}
            }
            if let Some(i2t) = f.let_through_i2t {
                ui.label(format!("let-through {:.2e} A²s", i2t));
            }
        });
        if f.ik > 0.0 {
            let (text, color) = match (&f.expected, f.selective, f.cleared_at) {
                (_, _, None) => (
                    "Not cleared: no device reached its trip curve",
                    crate::theme::ui_palette().error,
                ),
                (Some(_), true, _) => (
                    "Selective: only the device nearest the fault tripped",
                    crate::theme::ui_palette().success,
                ),
                (Some(e), false, _) => {
                    let by = f.cleared_by.as_deref().unwrap_or("?");
                    let _ = e;
                    let _ = by;
                    (
                        "Not selective: more than the nearest device tripped, or a different one",
                        crate::theme::ui_palette().warning,
                    )
                }
                (None, _, _) => (
                    "No protective device upstream of this fault",
                    crate::theme::ui_palette().error,
                ),
            };
            ui.colored_label(color, text);
        }
    }
    if !r.faults.is_empty() {
        ui.add_space(4.0);
    }
    ui.strong("What happened");
    for e in &r.events {
        let color = match e.kind {
            EventKind::TripShortCircuit | EventKind::TripOverload => {
                crate::theme::ui_palette().warning
            }
            EventKind::FaultStart => crate::theme::ui_palette().error,
            EventKind::FaultCleared | EventKind::Closed => crate::theme::ui_palette().success,
            _ => crate::theme::ui_palette().text_primary,
        };
        ui.horizontal(|ui| {
            ui.monospace(format!("{:>10}", format_time(e.t)));
            ui.colored_label(color, &e.text);
        });
    }
    if r.events.is_empty() {
        ui.weak("Nothing happens in this scenario: no device reached its curve.");
    }
    ui.add_space(6.0);
    ui.strong("Timing");
    ui.horizontal(|ui| {
        if ui.button("Whole run").clicked() {
            win.view = None;
        }
        if let Some(f) = r.faults.iter().find(|f| f.ik > 0.0)
            && ui
                .button("Around the first fault")
                .on_hover_text("Zooms to the first cycles: the DC offset and the interruption at a current zero")
                .clicked()
        {
            let end = f.cleared_at.unwrap_or(f.t_start + 0.1);
            win.view = Some((f.t_start - 0.005, end + 0.02));
        }
        let (mut a, mut b) = win.view.unwrap_or((0.0, r.duration));
        let mut changed = false;
        ui.label("from");
        changed |= ui
            .add(novo_theme::kit::NumberField::new(&mut a).step(0.001).unit("s").range(0.0..=r.duration))
            .changed();
        ui.label("to");
        changed |= ui
            .add(novo_theme::kit::NumberField::new(&mut b).step(0.001).unit("s").range(0.0..=r.duration))
            .changed();
        if changed && b > a {
            win.view = Some((a, b));
        }
    });
    super::timing_chart::draw(
        ui,
        &r.diagram(),
        win.view,
        170.0,
        &super::timing_chart::Marks::default(),
        egui::Sense::hover(),
    );
}

fn label(study: &Study, key: &str) -> String {
    study
        .devices
        .iter()
        .find(|d| d.key == key)
        .map_or_else(|| key.to_owned(), |d| d.label.clone())
}

// ---- Add fault: from the drawing --------------------------------------

/// The names a selection offers as the place of a fault: device tags,
/// terminals as `-X1:3`, wires by the potential or number of their net.
pub(super) fn fault_targets(
    project: &Project,
    netlist: &Netlist,
    selection: &[AnyId],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    };
    for &id in selection {
        match id {
            AnyId::Symbol(s) => {
                let Some(symbol) = project.symbol(s) else {
                    continue;
                };
                match &symbol.role {
                    SymbolRole::Device { device, .. } => {
                        if let Some(d) = project.device(*device) {
                            add(d.tag.to_string());
                        }
                    }
                    SymbolRole::Terminal { terminals } => {
                        for t in terminals.iter().filter_map(|&t| project.terminal(t)) {
                            let strip = project
                                .device(t.strip)
                                .map_or_else(String::new, |d| d.tag.to_string());
                            add(format!("{strip}:{}", t.name));
                        }
                    }
                    _ => {}
                }
            }
            AnyId::Wire(w) => {
                let Some(wire) = project.wire(w) else {
                    continue;
                };
                let net = netlist.net_of_wire(wire);
                let potential = net.and_then(|n| {
                    netlist
                        .net(n)
                        .potentials
                        .iter()
                        .find_map(|&p| project.potential(p).map(|p| p.name.clone()))
                });
                add(potential
                    .or_else(|| wire.number.clone())
                    .unwrap_or_else(|| "Wire without number".to_owned()));
            }
            _ => {}
        }
    }
    out
}

/// What the Add fault window can set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FaultChoice {
    Short(FaultKind),
    DeviceOpens,
    DeviceCloses,
}

impl FaultChoice {
    pub(super) const ALL: [FaultChoice; 7] = [
        FaultChoice::Short(FaultKind::ThreePhase),
        FaultChoice::Short(FaultKind::PhasePhase),
        FaultChoice::Short(FaultKind::PhaseNeutral),
        FaultChoice::Short(FaultKind::PhaseEarth),
        FaultChoice::Short(FaultKind::OpenPhase),
        FaultChoice::DeviceOpens,
        FaultChoice::DeviceCloses,
    ];

    pub(super) fn what(self) -> FaultWhat {
        match self {
            FaultChoice::Short(kind) => FaultWhat::Short { kind },
            FaultChoice::DeviceOpens => FaultWhat::DeviceOpens,
            FaultChoice::DeviceCloses => FaultWhat::DeviceCloses,
        }
    }

    fn label(self) -> String {
        match self {
            FaultChoice::Short(FaultKind::PhaseEarth) => "Short to earth (phase to PE)".into(),
            FaultChoice::Short(FaultKind::PhasePhase) => {
                "Short to another potential (phase to phase)".into()
            }
            FaultChoice::Short(FaultKind::PhaseNeutral) => "Short to neutral".into(),
            FaultChoice::Short(FaultKind::OpenPhase) => "Open circuit (one phase opens)".into(),
            FaultChoice::DeviceOpens => "Contact stuck open (device drops out)".into(),
            FaultChoice::DeviceCloses => "Contact stuck closed (device closes by itself)".into(),
            other => other.what().label(),
        }
    }
}

/// The Add fault window, while it is open.
pub(crate) struct AddFault {
    targets: Vec<String>,
    target: usize,
    choice: FaultChoice,
    fault_ohm: f64,
    at_s: f64,
}

/// Whether a library symbol is a protective device the fault study runs.
fn is_switchgear(path: &str) -> bool {
    path.rsplit_once("/protection/").is_some_and(|(_, name)| {
        [
            "fuse",
            "mcb",
            "rcd",
            "rcbo",
            "mv_breaker",
            "motor_",
            "overload",
        ]
        .iter()
        .any(|kind| name.starts_with(kind))
    })
}

/// Adds a fault to the study file at `path` (made from `first` if missing).
/// Returns the new fault's id.
pub(super) fn store_fault(
    path: &std::path::Path,
    first: impl FnOnce() -> Study,
    target: &str,
    what: FaultWhat,
    fault_ohm: f64,
    at_s: f64,
) -> Result<String, String> {
    let mut study = if path.exists() {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Study::from_json(&text)?
    } else {
        first()
    };
    let id = study.add_fault(target, what, fault_ohm, at_s)?;
    super::pdf::write_replacing(path, study.to_json().as_bytes()).map_err(|e| e.to_string())?;
    Ok(id)
}

impl NovoApp {
    /// `sim.add_fault`: opens the window that adds a fault at the selection.
    pub(super) fn begin_add_fault(&mut self) {
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let targets = fault_targets(project, &project.netlist(), &self.selection());
        if targets.is_empty() {
            self.message(
                Level::Info,
                "Select a wire, a device or a terminal first, then Add fault",
            );
            return;
        }
        // A sensor or a contactor cannot short three phases: offer what its contacts can do.
        let choice = if self
            .contact_defect(&targets[0], &FaultWhat::DeviceOpens)
            .is_some()
        {
            FaultChoice::DeviceOpens
        } else {
            FaultChoice::Short(FaultKind::ThreePhase)
        };
        self.wb.sim_windows.add_fault = Some(AddFault {
            targets,
            target: 0,
            choice,
            fault_ohm: 0.0,
            at_s: 0.1,
        });
    }

    pub(super) fn add_fault_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sim_windows.add_fault.take() else {
            return;
        };
        let mut open = true;
        let mut add = false;
        let mut save = false;
        let live = self
            .contact_defect(&win.targets[win.target], &win.choice.what())
            .is_some();
        // A stored fault goes next to the project file, so there has to be one.
        let unsaved = !live
            && self
                .backend
                .file()
                .filter(|_| !self.backend.is_untitled())
                .is_none();
        super::panel::dialog(ctx, "Add fault", [380.0, 0.0])
            .id(super::panel::keep_id(ctx, egui::Id::new("add_fault")))
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ctx,
                    "Adds a fault to this project's fault list; Simulate > Fault scenarios runs it. \
                     A stuck contact of a switch, sensor or contactor acts in the live view straight \
                     away instead; repair it on the Defects card.",
                );
                egui::Grid::new("add_fault_form")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Where");
                        let targets: Vec<&str> = win.targets.iter().map(String::as_str).collect();
                        novo_theme::kit::dropdown(ui, "add_fault_where", &mut win.target, &targets);
                        ui.end_row();
                        ui.label("What");
                        let owned: Vec<String> = FaultChoice::ALL.iter().map(|c| c.label()).collect();
                        let labels: Vec<&str> = owned.iter().map(String::as_str).collect();
                        let mut at = FaultChoice::ALL
                            .iter()
                            .position(|c| *c == win.choice)
                            .unwrap_or(0);
                        if novo_theme::kit::dropdown_sized(ui, "add_fault_what", &mut at, &labels, 260.0).1 {
                            win.choice = FaultChoice::ALL[at];
                        }
                        ui.end_row();
                    });
                if matches!(win.choice, FaultChoice::Short(k) if k != FaultKind::OpenPhase) {
                    ui.add(
                        novo_theme::kit::NumberField::new(&mut win.fault_ohm)
                            .range(0.0..=100.0)
                            .step(0.001)
                            .unit("ohm in the fault itself"),
                    );
                }
                if live {
                    // A stuck contact acts at once: there is no time in a study to set.
                    ui.weak("Acts in the live view at once.");
                } else {
                    ui.add(
                        novo_theme::kit::NumberField::new(&mut win.at_s)
                            .range(0.0..=3600.0)
                            .step(0.01)
                            .unit("s after the start"),
                    );
                }
                if unsaved {
                    ui.label("Save the project first; faults are stored next to it.");
                    save = ui.button("Save project…").clicked();
                }
                if ui
                    .add_enabled(
                        !unsaved && !win.targets[win.target].trim().is_empty(),
                        egui::Button::new("Add fault"),
                    )
                    .clicked()
                {
                    add = true;
                }
            });
        if save {
            self.save_as();
        }
        if add {
            let target = win.targets[win.target].clone();
            self.add_fault_stored(&target, win.choice.what(), win.fault_ohm, win.at_s);
            open = false;
        }
        if open {
            self.wb.sim_windows.add_fault = Some(win);
        }
    }

    /// The live defect for a stuck contact of `target`, when the fault study cannot run it:
    /// the study only opens and closes its own protective devices.
    fn contact_defect(&self, target: &str, what: &FaultWhat) -> Option<Defect> {
        if !matches!(what, FaultWhat::DeviceOpens | FaultWhat::DeviceCloses) {
            return None;
        }
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let in_study = file
            .and_then(|f| std::fs::read_to_string(f.with_extension("faults.json")).ok())
            .and_then(|text| Study::from_json(&text).ok())
            .is_some_and(|study| study.protects(target));
        if in_study {
            return None;
        }
        let project = self.backend.document()?.project();
        let device = project.devices().find(|d| d.tag.to_string() == target)?;
        let symbols = project.symbols_of_device(device.id);
        // A breaker or a fuse belongs to the study whether or not one is saved yet: the
        // first fault builds it from the drawing.
        if symbols.iter().any(|s| is_switchgear(&s.symbol.0)) {
            return None;
        }
        let contacts: Vec<_> = symbols
            .into_iter()
            .filter(|s| !s.pass_through.is_empty())
            .collect();
        let first = contacts.first()?;
        let device = target.to_owned();
        Some(if *what == FaultWhat::DeviceOpens {
            Defect::ContactStuckOpen { device, pin: None }
        } else {
            // Without a pin only make contacts weld: a device with break contacts only (a
            // level switch wired closed) names its pole.
            let rest = novo_sim::rest_state(project);
            let only_breaks = contacts
                .iter()
                .all(|s| (0..s.pass_through.len()).all(|g| rest.is_closed(s.id, g)));
            Defect::ContactWelded {
                device,
                pin: only_breaks.then(|| first.pins[0].name.clone()),
                mirror: false,
            }
        })
    }

    /// Stores a fault next to the project and shows the window on it.
    pub(super) fn add_fault_stored(
        &mut self,
        target: &str,
        what: FaultWhat,
        fault_ohm: f64,
        at_s: f64,
    ) {
        if let Some(defect) = self.contact_defect(target, &what) {
            if !self.wb.live.on {
                self.toggle_live();
            }
            let label = defect.label();
            self.wb.live.defects.inject(defect);
            self.message(
                Level::Info,
                format!("{label} is in the live view now. Repair it on the Defects card."),
            );
            return;
        }
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = file.map(|f| f.with_extension("faults.json")) else {
            self.message(
                Level::Info,
                "Save the project first; faults are stored next to it",
            );
            return;
        };
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".faults.json"))
            .unwrap_or("Project")
            .to_owned();
        let drawn = (!path.exists())
            .then(|| self.backend.document())
            .flatten()
            .and_then(|doc| {
                let project = doc.project();
                from_drawing::study_from_project(project, &project.netlist(), &name)
            });
        let (drawn, notes) = drawn.map_or((None, Vec::new()), |(s, n)| (Some(s), n));
        let first = || drawn.unwrap_or_else(|| Study::empty(&name));
        match store_fault(&path, first, target, what, fault_ohm, at_s) {
            Ok(id) => {
                self.job_ok("faults.store");
                self.message(
                    Level::Info,
                    format!("Added fault {id} at {target} (Simulate > Fault scenarios)"),
                );
                if !notes.is_empty() {
                    self.message(
                        Level::Info,
                        format!("Study built from the drawing; {}", notes.join("; ")),
                    );
                }
                self.wb.sim_windows.faults = None;
                self.open_faults(Some(&id));
            }
            Err(e) => self.job_fail(
                "faults.store",
                "Fault not stored",
                Level::Error,
                format!("Could not store the fault: {e}"),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
