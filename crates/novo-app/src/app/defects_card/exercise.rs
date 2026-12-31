//! Fault exercises: the defects now in the plant saved to a small file that someone else opens,
//! where they are planted hidden and found the way a lesson's faults are (name what is wrong,
//! press Repair). The file is for the same drawing; a fault that names a device or wire the
//! open drawing does not have is refused.

use std::path::Path;

use novo_core::Project;
use novo_sim::inject::{Defect, DefectSet};
use serde::{Deserialize, Serialize};

use super::DefectsLive;

/// The extension of an exercise file.
pub(in crate::app) const EXTENSION: &str = "kcfaults";
pub(super) const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct Exercise {
    /// The file format.
    pub format: u32,
    pub name: String,
    /// What the person solving it is told, in the words of whoever made it.
    #[serde(default)]
    pub brief: String,
    pub defects: Vec<Defect>,
    /// Those of `defects` that come and go.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loose: Vec<Defect>,
}

/// The exercise being solved.
#[derive(Debug, Clone, Default)]
pub(super) struct Running {
    pub name: String,
    pub brief: String,
    /// Names typed that were not faulty.
    pub wrong: u32,
    /// Hints asked for in the whole exercise: the solve says how many.
    pub hints: u8,
    /// Hints shown for the fault being looked for, up to two.
    pub shown: u8,
    started: Option<std::time::Instant>,
    /// Seconds it took, set once the fault is gone.
    took: Option<u64>,
    /// A practice fault, which is scored on how it was searched: how many faults it planted.
    pub practice: Option<usize>,
    /// Meter readings taken while it was unsolved.
    pub readings: usize,
}

impl Running {
    /// The seconds from opening to the first frame that found the plant repaired.
    pub(super) fn solved_after(&mut self) -> u64 {
        *self
            .took
            .get_or_insert_with(|| self.started.map_or(0, |t| t.elapsed().as_secs()))
    }

    /// "Solved in 42 s, with no wrong guess and 1 hint."
    pub(super) fn solved_line(&mut self) -> String {
        let took = self.solved_after();
        let time = if took < 60 {
            format!("{took} s")
        } else {
            format!("{} min {:02} s", took / 60, took % 60)
        };
        let wrong = match self.wrong {
            0 => "no wrong guess".to_owned(),
            1 => "1 wrong guess".to_owned(),
            n => format!("{n} wrong guesses"),
        };
        let hints = match self.hints {
            0 => String::new(),
            1 => " and 1 hint".to_owned(),
            n => format!(" and {n} hints"),
        };
        format!("Solved in {time}, with {wrong}{hints}.")
    }
}

/// What the first hint (`which` 1) or the second (2) says about a hidden defect: what kind of
/// thing is broken, then the page it is drawn on.
pub(super) fn hint(project: &Project, defect: &Defect, which: u8) -> String {
    if which < 2 {
        let what = match defect {
            Defect::CoilOpen { .. } | Defect::CoilStuckOn { .. } => "a coil",
            Defect::ContactWelded { .. } => "a contact that will not open",
            Defect::ContactStuckOpen { .. } => "a contact that will not close",
            Defect::WireBroken { .. } => "a broken wire",
            Defect::ConductorOpen { .. } => "a broken connection at a pin",
            Defect::PhaseLost { .. } => "a supply",
            Defect::Tripped { .. } => "a protective device",
            Defect::PhasesSwapped { .. } => "two swapped phases",
            Defect::Overload { .. } => "a load that draws too much",
            Defect::PlcOutputDead { .. }
            | Defect::PlcOutputStuckOn { .. }
            | Defect::PlcInputDead { .. }
            | Defect::PlcInputStuckOn { .. } => "a PLC channel",
            Defect::EarthFault { .. } | Defect::EarthLeak { .. } => "a leak to earth",
            Defect::ShortTo { .. } => "a short circuit",
        };
        return format!("Hint: it is {what}.");
    }
    let page = match defect {
        Defect::WireBroken { number } => project
            .wires()
            .find(|w| w.number.as_deref().map(str::trim) == Some(number.trim()))
            .map(|w| w.page),
        _ => defect
            .sits_on_device()
            .and_then(|text| novo_sim::inject::device_by_text(project, text).ok())
            .and_then(|id| {
                let of_device = || project.symbols().filter(move |s| s.device() == Some(id));
                // A coil fault is looked for at the coil and a contact fault at the contact,
                // which are often on other pages than the device's first symbol.
                of_device()
                    .find(|s| match defect {
                        Defect::CoilOpen { .. } | Defect::CoilStuckOn { .. } => {
                            novo_sim::is_coil(s)
                        }
                        Defect::ContactWelded { pin, .. }
                        | Defect::ContactStuckOpen { pin, .. } => {
                            !novo_sim::is_coil(s)
                                && pin
                                    .as_ref()
                                    .is_none_or(|pin| s.pins.iter().any(|p| &p.name == pin))
                        }
                        _ => true,
                    })
                    .or_else(|| of_device().next())
            })
            .map(|s| s.page),
    };
    match page.and_then(|p| project.page(p)) {
        Some(p) => format!("Hint: look on page {} {}.", p.name, p.title),
        None => "Hint: it is not on one page of the drawing.".to_owned(),
    }
}

impl DefectsLive {
    /// The defects in the plant now, as an exercise. `None` with nothing to save, or while
    /// something is hidden (saving would be a way to read the answer).
    pub(super) fn as_exercise(&self, name: &str, brief: &str) -> Option<Exercise> {
        (!self.set.is_empty() && !self.any_masked()).then(|| Exercise {
            format: VERSION,
            name: name.to_owned(),
            brief: brief.to_owned(),
            defects: self.set.defects().to_vec(),
            loose: self
                .set
                .defects()
                .iter()
                .filter(|d| self.loose.has(d))
                .cloned()
                .collect(),
        })
    }

    /// Takes the plant's defects out and plants the exercise's, hidden. Nothing changes when
    /// one of them does not fit this drawing.
    pub(super) fn open_exercise(
        &mut self,
        project: &Project,
        exercise: Exercise,
    ) -> Result<(), String> {
        if exercise.format > VERSION {
            return Err("it was saved by a newer KoperCAD".to_owned());
        }
        if exercise.defects.is_empty() {
            return Err("it holds no faults".to_owned());
        }
        let mut trial = DefectSet::default();
        for defect in &exercise.defects {
            trial.inject(defect.clone());
        }
        if let Some(problem) = trial.prepare(project).problems.first() {
            return Err(format!("it does not fit this drawing: {problem}"));
        }
        self.repair_all();
        self.revealed.clear();
        self.missed = None;
        self.guess.clear();
        for defect in exercise.loose {
            self.loose.add(defect);
        }
        for defect in exercise.defects {
            if !self.masked.contains(&defect) {
                self.masked.push(defect.clone());
            }
            self.set.inject(defect);
        }
        self.exercise = Some(Running {
            name: exercise.name,
            brief: exercise.brief,
            wrong: 0,
            hints: 0,
            shown: 0,
            started: Some(std::time::Instant::now()),
            took: None,
            practice: None,
            readings: 0,
        });
        self.bump();
        Ok(())
    }
}

pub(in crate::app) fn read(path: &Path) -> Result<Exercise, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|_| "it is not a fault exercise".to_owned())
}

pub(in crate::app) fn write(path: &Path, exercise: &Exercise) -> Result<(), String> {
    let text = serde_json::to_string_pretty(exercise).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise(at: &str) -> Exercise {
        Exercise {
            format: VERSION,
            name: "One".to_owned(),
            brief: "The pump will not start".to_owned(),
            defects: vec![Defect::CoilOpen {
                device: at.to_owned(),
            }],
            loose: Vec::new(),
        }
    }

    #[test]
    fn an_exercise_is_written_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("one.kcfaults");
        write(&path, &exercise("-K1")).unwrap();
        assert_eq!(read(&path).unwrap(), exercise("-K1"));
        std::fs::write(&path, "{}").unwrap();
        assert!(read(&path).unwrap_err().contains("not a fault exercise"));
    }

    #[test]
    fn a_fault_that_does_not_fit_the_drawing_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.start_lesson("fault-start-dead");
        for _ in 0..3 {
            d.frame();
        }
        let project = d.app.document().expect("open").project().clone();
        let defects = &mut d.app.wb.live.defects;
        let refused = defects.open_exercise(&project, exercise("-K99"));
        assert!(refused.unwrap_err().contains("does not fit"));
        assert_eq!(defects.count(), 0);
        defects.open_exercise(&project, exercise("-K1")).unwrap();
        assert_eq!(defects.count(), 1);
        assert!(defects.any_masked(), "planted hidden");
        assert!(
            defects.as_exercise("copy", "").is_none(),
            "no reading the answer by saving"
        );
    }

    #[test]
    fn the_hints_say_the_kind_then_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.start_lesson("fault-start-dead");
        for _ in 0..3 {
            d.frame();
        }
        let project = d.app.document().expect("open").project().clone();
        let coil = Defect::CoilOpen {
            device: "-K1".to_owned(),
        };
        assert_eq!(hint(&project, &coil, 1), "Hint: it is a coil.");
        // The coil's page, not that of the contactor's first symbol.
        assert!(
            hint(&project, &coil, 2).starts_with("Hint: look on page 2 "),
            "{}",
            hint(&project, &coil, 2)
        );
        let overload = Defect::Overload {
            device: "-M1".to_owned(),
            percent: 200,
        };
        assert_eq!(
            hint(&project, &overload, 1),
            "Hint: it is a load that draws too much."
        );

        // What comes and goes still does so after being saved and opened.
        let defects = &mut d.app.wb.live.defects;
        defects.repair_all();
        defects.set.inject(coil.clone());
        defects.loose.add(coil.clone());
        let saved = defects.as_exercise("loose", "").unwrap();
        assert_eq!(saved.loose, std::slice::from_ref(&coil));
        defects.open_exercise(&project, saved).unwrap();
        assert!(defects.loose.has(&coil));
    }
}
