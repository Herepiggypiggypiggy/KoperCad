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
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct Exercise {
    /// The file format.
    pub format: u32,
    pub name: String,
    /// What the person solving it is told, in the words of whoever made it.
    #[serde(default)]
    pub brief: String,
    pub defects: Vec<Defect>,
}

impl Exercise {
    pub(super) fn of(name: &str, defects: Vec<Defect>) -> Exercise {
        Exercise {
            format: VERSION,
            name: name.to_owned(),
            brief: "One fault is hidden. Find it.".to_owned(),
            defects,
        }
    }
}

/// The exercise being solved.
#[derive(Debug, Clone, Default)]
pub(super) struct Running {
    pub name: String,
    pub brief: String,
    /// Names typed that were not faulty.
    pub wrong: u32,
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
    fn a_practice_fault_fits_and_is_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.start_lesson("fault-start-dead");
        for _ in 0..3 {
            d.frame();
        }
        let project = d.app.document().expect("open").project().clone();
        for seed in 0..5 {
            let defect = novo_sim::practice::pick(&project, seed).expect("something to plant");
            let defects = &mut d.app.wb.live.defects;
            defects
                .open_exercise(&project, Exercise::of("Practice", vec![defect]))
                .unwrap();
            assert!(defects.any_masked());
        }
    }
}
