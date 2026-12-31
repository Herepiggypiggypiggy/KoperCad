//! The Faults fold of the process windows with pumps (Pump pit, Booster set): break a pump or let a
//! float or pressure switch hang, and see what the drawn station does about it. "Break something for
//! me" picks one fault, hides it and asks for the answer.
//!
//! A jammed pump draws its starting current: it goes into the live view as an overload on its motor,
//! so the drawn motor protection trips by itself.

use eframe::egui;
use novo_examples::pumping::pump_run::{PumpRun, Trouble};
use novo_sim::inject::Defect;
use novo_theme::kit::{dropdown, dropdown_of};

use super::live::LiveView;
use super::process_sim::{Pump, short};

/// Current of a motor that cannot turn, percent of its rated current (planning; five to eight times
/// is usual for a standard motor).
const LOCKED_PERCENT: u32 = 600;

/// What a station has that can break.
pub(super) struct Plant<'a> {
    pub pumps: &'a [Pump],
    pub runs: &'a mut [PumpRun],
    /// The pumps have a thermostat and a leak sensor: only then their faults show.
    pub monitored: bool,
    /// The floats or pressure switches: place in `stuck` and name.
    pub switches: Vec<(usize, String)>,
    pub stuck: &'a mut [Option<bool>; 4],
    /// Switches that hang where they are as long as nothing else goes wrong: a hidden fault there
    /// shows nothing.
    pub silent: [(usize, bool); 2],
    /// How a switch that hangs is called, with and without its water or pressure.
    pub hangs: [&'static str; 2],
}

/// One thing that is broken.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    Pump(usize, Trouble),
    Switch(usize, bool),
}

/// A hidden fault to find.
struct Hunt {
    fault: Fault,
    /// Index into the choices; 0 asks.
    guess: usize,
    missed: Option<String>,
    found: bool,
}

/// What the fold remembers.
#[derive(Default)]
pub(super) struct Faults {
    hunt: Option<Hunt>,
    /// The overloads this window put on motors.
    overloads: Vec<Defect>,
}

impl Plant<'_> {
    fn repair_all(&mut self) {
        self.runs.iter_mut().for_each(|r| r.trouble = Trouble::None);
        *self.stuck = [None; 4];
    }

    fn any(&self) -> bool {
        self.runs.iter().any(|r| r.trouble != Trouble::None)
            || self.stuck.iter().any(|s| s.is_some())
    }

    fn put(&mut self, fault: Fault) {
        match fault {
            Fault::Pump(i, trouble) => self.runs[i].trouble = trouble,
            Fault::Switch(i, held) => self.stuck[i] = Some(held),
        }
    }

    /// What can be wrong with a pump of this station.
    fn troubles(&self) -> Vec<Trouble> {
        let mut all = Trouble::ALL.to_vec();
        all.retain(|t| self.monitored || !t.needs_monitoring());
        all
    }

    fn possible(&self) -> Vec<Fault> {
        let troubles = self.troubles();
        let pumps = (0..self.pumps.len()).flat_map(|i| {
            troubles
                .iter()
                .filter(|t| **t != Trouble::None)
                .map(move |t| Fault::Pump(i, *t))
        });
        let switches = self
            .switches
            .iter()
            .flat_map(|(i, _)| [Fault::Switch(*i, true), Fault::Switch(*i, false)]);
        pumps.chain(switches).collect()
    }

    fn hang(&self, held: bool) -> &'static str {
        self.hangs[usize::from(!held)]
    }

    fn name(&self, fault: Fault) -> String {
        match fault {
            Fault::Pump(i, t) => format!("{}: {}", short(&self.pumps[i].tag), lower(t.name())),
            Fault::Switch(i, held) => {
                let name = self.switches.iter().find(|s| s.0 == i).map_or("", |s| &s.1);
                format!("{name}: {}", lower(self.hang(held)))
            }
        }
    }

    fn signs(&self, fault: Fault) -> &'static str {
        match fault {
            Fault::Pump(_, t) => t.signs(),
            Fault::Switch(..) => {
                "The switch keeps saying the same, whatever the water does: compare it with the level \
or pressure in the picture."
            }
        }
    }
}

fn lower(words: &str) -> String {
    words.to_lowercase()
}

impl Faults {
    /// Draws the fold.
    pub fn show(&mut self, ui: &mut egui::Ui, id: &str, plant: &mut Plant) {
        egui::CollapsingHeader::new("Faults")
            .id_salt((id, "faults"))
            .show(ui, |ui| match &self.hunt {
                Some(_) => self.hunt(ui, id, plant),
                None => self.bench(ui, id, plant),
            });
    }

    /// Everything that can break, for a person who breaks it themselves.
    fn bench(&mut self, ui: &mut egui::Ui, id: &str, plant: &mut Plant) {
        egui::Grid::new((id, "breakable"))
            .num_columns(2)
            .show(ui, |ui| {
                let choices: Vec<(Trouble, &str)> = plant
                    .troubles()
                    .into_iter()
                    .map(|t| (t, t.name()))
                    .collect();
                for (pump, run) in plant.pumps.iter().zip(plant.runs.iter_mut()) {
                    ui.label(short(&pump.tag)).on_hover_text(&pump.tag);
                    dropdown_of(ui, (id, &pump.tag), &mut run.trouble, &choices);
                    ui.end_row();
                }
                let hangs = [
                    (None, "Works"),
                    (Some(true), plant.hangs[0]),
                    (Some(false), plant.hangs[1]),
                ];
                for (i, name) in &plant.switches {
                    ui.label(name);
                    dropdown_of(ui, (id, "switch", i), &mut plant.stuck[*i], &hangs);
                    ui.end_row();
                }
            });
        for run in plant.runs.iter().filter(|r| r.trouble != Trouble::None) {
            ui.weak(run.trouble.signs());
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Break something for me")
                .on_hover_text("One hidden fault for you to find")
                .clicked()
            {
                self.hide_one(plant, seed());
            }
            if ui
                .add_enabled(plant.any(), egui::Button::new("Repair all"))
                .clicked()
            {
                plant.repair_all();
            }
        });
    }

    /// Repairs everything and breaks the thing `pick` lands on.
    fn hide_one(&mut self, plant: &mut Plant, pick: usize) {
        plant.repair_all();
        let mut possible = plant.possible();
        possible.retain(
            |f| !matches!(f, Fault::Switch(i, held) if plant.silent.contains(&(*i, *held))),
        );
        let Some(fault) = possible.get(pick % possible.len().max(1)).copied() else {
            return;
        };
        plant.put(fault);
        self.hunt = Some(Hunt {
            fault,
            guess: 0,
            missed: None,
            found: false,
        });
    }

    fn hunt(&mut self, ui: &mut egui::Ui, id: &str, plant: &mut Plant) {
        let pal = crate::theme::ui_palette();
        let Some(hunt) = &mut self.hunt else {
            return;
        };
        if hunt.found {
            ui.colored_label(pal.success, format!("It is {}", plant.name(hunt.fault)));
            ui.label(plant.signs(hunt.fault));
            if ui.button("Repair it").clicked() {
                plant.repair_all();
                self.hunt = None;
            }
            return;
        }
        ui.label("One thing is broken. Watch the water, the pumps and the drawing. What is it?");
        let possible = plant.possible();
        let names: Vec<String> = std::iter::once("Choose...".to_owned())
            .chain(possible.iter().map(|f| plant.name(*f)))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        ui.horizontal_wrapped(|ui| {
            if dropdown(ui, (id, "guess"), &mut hunt.guess, &names) {
                hunt.missed = None;
            }
            if ui
                .add_enabled(hunt.guess > 0, egui::Button::new("That is it"))
                .clicked()
            {
                if possible.get(hunt.guess - 1) == Some(&hunt.fault) {
                    hunt.found = true;
                } else {
                    hunt.missed = Some(names[hunt.guess].to_owned());
                }
            }
            if ui.button("Show me").clicked() {
                hunt.found = true;
            }
        });
        if let Some(name) = &hunt.missed {
            ui.colored_label(pal.error, format!("Not {name}. Look further."));
        }
    }

    /// Puts the starting current of the jammed pumps on their motors, and takes it off the ones that
    /// turn again. A hidden fault stays hidden in the Defects card too.
    pub fn load_motors(&mut self, live: &mut LiveView, pumps: &[Pump], runs: &[PumpRun]) {
        let wanted: Vec<Defect> = pumps
            .iter()
            .zip(runs)
            .filter(|(_, r)| r.trouble == Trouble::Jammed)
            .map(|(p, _)| Defect::Overload {
                device: p.tag.clone(),
                percent: LOCKED_PERCENT,
            })
            .collect();
        if wanted == self.overloads {
            return;
        }
        for gone in self.overloads.iter().filter(|d| !wanted.contains(d)) {
            live.defects.withdraw(gone);
        }
        for new in wanted.iter().filter(|d| !self.overloads.contains(d)) {
            if self.hunt.is_some() {
                live.defects.inject_hidden(new.clone());
            } else {
                live.defects.inject(new.clone());
            }
        }
        self.overloads = wanted;
    }

    /// Takes the starting currents off when the process stops; they come back with it.
    pub fn unload_motors(&mut self, live: &mut LiveView) {
        for gone in self.overloads.drain(..) {
            live.defects.withdraw(&gone);
        }
    }

    #[cfg(test)]
    pub fn hide_for_test(&mut self, plant: &mut Plant, pick: usize) -> String {
        self.hide_one(plant, pick);
        plant.name(self.hunt.as_ref().expect("a fault").fault)
    }
}

/// A number that differs from one press to the next.
fn seed() -> usize {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.subsec_micros() as usize)
}
