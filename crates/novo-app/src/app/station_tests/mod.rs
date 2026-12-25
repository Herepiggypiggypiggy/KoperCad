//! The Station tests window (`sim.station_tests`, Simulate > Site > Station tests): the function
//! tests of a pump station (`novo_examples::pumping::site_test`), tried on the drawing in one press
//! and written as a workbook for the site.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::booster::BOOSTER_KEY;
use novo_examples::pumping::cooling::COOLING_KEY;
use novo_examples::pumping::pit::PIT_KEY;
use novo_examples::pumping::site_test::{self, Kind, Outcome, SiteTest, Station};

use super::NovoApp;
use super::process_window::plants_of;

#[cfg(test)]
mod tests;

/// One station of the project, and how its tests went.
struct Bench {
    name: String,
    station: Station,
    tests: Vec<(SiteTest, Option<Outcome>)>,
}

impl Bench {
    /// How many tests pass and how many were tried.
    fn score(&self) -> (usize, usize) {
        let tried = self.tests.iter().filter_map(|t| t.1.as_ref());
        (
            tried.clone().filter(|o| **o == Outcome::Pass).count(),
            tried.count(),
        )
    }
}

/// The window and the tests of the project at one revision.
#[derive(Default)]
pub(crate) struct StationTests {
    open: bool,
    shown: usize,
    revision: Option<u64>,
    benches: Vec<Bench>,
    /// The tests that run now on a thread of their own: which station, and its results as they come.
    running: Option<(usize, Receiver<Outcome>)>,
}

fn benches(project: &Project) -> Vec<Bench> {
    let mut out = Vec::new();
    for key in [PIT_KEY, BOOSTER_KEY, COOLING_KEY] {
        let Some(kind) = Kind::of(key) else { continue };
        for (_, scope, _) in plants_of(project, key) {
            let devices: Vec<_> = scope.devices().collect();
            if let Some(station) = Station::find(kind, &devices) {
                out.push(Bench {
                    name: format!("{} {}", kind.name(), scope.place())
                        .trim()
                        .to_owned(),
                    tests: station.tests().into_iter().map(|t| (t, None)).collect(),
                    station,
                });
            }
        }
    }
    out
}

impl StationTests {
    /// Reads the stations again when the drawing changed: a result holds for the drawing it was
    /// tried on.
    fn sync(&mut self, project: &Project) {
        if self.revision != Some(project.revision()) {
            self.revision = Some(project.revision());
            self.benches = benches(project);
            self.shown = self.shown.min(self.benches.len().saturating_sub(1));
            self.running = None;
        }
    }

    /// Tries all tests of the station in view.
    fn start(&mut self, project: &Project) {
        let Some(bench) = self.benches.get_mut(self.shown) else {
            return;
        };
        bench.tests.iter_mut().for_each(|t| t.1 = None);
        let tests: Vec<SiteTest> = bench.tests.iter().map(|t| t.0.clone()).collect();
        let project = project.clone();
        let (send, results) = channel();
        std::thread::spawn(move || {
            for test in &tests {
                // The window closed or the drawing changed: nobody waits for the rest.
                if send.send(site_test::run(&project, test)).is_err() {
                    return;
                }
            }
        });
        self.running = Some((self.shown, results));
    }

    /// Takes in the results that are there.
    fn collect(&mut self) {
        let Some((at, results)) = &self.running else {
            return;
        };
        loop {
            match results.try_recv() {
                Ok(outcome) => {
                    if let Some(open) = self.benches[*at].tests.iter_mut().find(|t| t.1.is_none()) {
                        open.1 = Some(outcome);
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        self.running = None;
    }
}

impl NovoApp {
    /// `sim.station_tests`: opens or closes the window.
    pub(in crate::app) fn toggle_station_tests(&mut self) {
        self.wb.sim_windows.station_tests.open ^= true;
    }

    pub(in crate::app) fn station_tests_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.station_tests.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let state = &mut self.wb.sim_windows.station_tests;
        state.sync(doc.project());
        state.collect();
        if state.running.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let (mut open, mut start, mut save) = (true, None, false);
        super::panel::dialog(ctx, "Station tests", [620.0, 520.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "The tests to work through when the station is built. Trying them on the drawing \
moves its switches and selectors in the live circuit, with the program of its controller, and looks at the \
motors. That proves the drawn control, not the wires and parts on site, so the workbook keeps a column for \
the result there.",
                );
                start = header(ui, state, &mut save);
                if let Some(bench) = state.benches.get(state.shown) {
                    let running = state.running.as_ref().is_some_and(|r| r.0 == state.shown);
                    list(ui, bench, running);
                }
            });
        state.open = open;
        let run = start.as_ref().is_some_and(egui::Response::clicked);
        if run {
            state.start(doc.project());
        }
        let sheets = save
            .then(|| state.benches.get(state.shown))
            .flatten()
            .map(|b| site_test::sheets(doc.project(), &b.station, &b.tests));
        if let Some(response) = start {
            self.anchor_response("station_tests.run", &response, "Try them on the drawing");
        }
        if let Some(sheets) = sheets {
            self.write_documents(&sheets, "commissioning");
        }
    }
}

/// The stations, how it went and the buttons; the response is the one of the first button.
fn header(ui: &mut egui::Ui, state: &mut StationTests, save: &mut bool) -> Option<egui::Response> {
    if state.benches.is_empty() {
        ui.weak(
            "This project has no pump station. The pump station configurator of the Process and \
pumping kit draws one with floats, pressure or temperature switches.",
        );
        return None;
    }
    if state.benches.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label("Station");
            for (i, bench) in state.benches.iter().enumerate() {
                ui.selectable_value(&mut state.shown, i, &bench.name);
            }
        });
    }
    let pal = crate::theme::ui_palette();
    let bench = &state.benches[state.shown];
    let (pass, tried) = bench.score();
    let count = bench.tests.len();
    ui.horizontal_wrapped(|ui| {
        let run = ui.add_enabled(
            state.running.is_none(),
            egui::Button::new("Try them on the drawing"),
        );
        *save = ui
            .button("Save for the site")
            .on_hover_text(
                "Writes the tests as a workbook beside the project, with room for the results on site",
            )
            .clicked();
        if state.running.is_some() {
            ui.spinner();
            ui.label(format!("{tried} of {count}"));
        } else if tried == count && pass == count {
            ui.colored_label(pal.success, format!("All {count} tests work"));
        } else if tried == count {
            ui.colored_label(pal.error, format!("{} of {count} tests fail", count - pass));
        } else {
            ui.weak(format!("{count} tests, not tried yet"));
        }
        run
    })
    .inner
    .into()
}

fn list(ui: &mut egui::Ui, bench: &Bench, running: bool) {
    let pal = crate::theme::ui_palette();
    let mut waiting = running;
    for (i, (test, outcome)) in bench.tests.iter().enumerate() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{}. {}", i + 1, test.name));
            match outcome {
                Some(Outcome::Pass) => ui.colored_label(pal.success, "Works"),
                Some(other) => ui.colored_label(pal.error, other.text()),
                None if waiting => {
                    waiting = false;
                    ui.weak("Trying...")
                }
                None => ui.weak(""),
            };
        });
        ui.add(egui::Label::new(format!("{}.", test.steps.join(". "))).wrap());
        ui.add(egui::Label::new(egui::RichText::new(&test.expect).weak()).wrap());
    }
}
