//! A loose connection: a defect that comes and goes. The plant is good for a while, then the
//! defect is there for a moment, and again. The rhythm is fixed so that it can be studied and
//! tested; a real loose terminal is irregular.

use novo_sim::inject::{Defect, DefectSet};

/// Seconds the plant is good between two appearances.
const GOOD_S: f64 = 4.0;
/// Seconds the defect stays.
const BAD_S: f64 = 1.5;

pub(super) const CHOICE: &str = "Comes and goes";
pub(super) const CHOICE_HELP: &str = "As a loose terminal does: good for 4 s, broken for 1.5 s, \
     over and over. The rhythm is made up; a real one is irregular";

/// Which defects come and go, and where in the rhythm the bench is.
#[derive(Default)]
pub(super) struct Intermittent {
    /// The next defect injected from the form comes and goes.
    pub(super) next: bool,
    which: Vec<Defect>,
    t: f64,
}

impl Intermittent {
    pub(super) fn any(&self) -> bool {
        !self.which.is_empty()
    }

    pub(super) fn has(&self, defect: &Defect) -> bool {
        self.which.contains(defect)
    }

    pub(super) fn add(&mut self, defect: Defect) {
        if !self.has(&defect) {
            // The rhythm starts with the good part, so the symptom is seen to begin.
            if self.which.is_empty() {
                self.t = 0.0;
            }
            self.which.push(defect);
        }
    }

    pub(super) fn remove(&mut self, defect: &Defect) {
        self.which.retain(|d| d != defect);
    }

    pub(super) fn clear(&mut self) {
        self.which.clear();
    }

    fn present(&self) -> bool {
        self.t % (GOOD_S + BAD_S) >= GOOD_S
    }

    /// Time passes. True when the defects just appeared or went away.
    pub(super) fn tick(&mut self, dt: f64) -> bool {
        if self.which.is_empty() {
            return false;
        }
        let before = self.present();
        self.t += dt;
        before != self.present()
    }

    /// The defects of `set` that are in the plant at this moment.
    pub(super) fn now(&self, set: &DefectSet) -> DefectSet {
        let mut out = DefectSet::new();
        for d in set.defects() {
            if self.present() || !self.has(d) {
                out.inject(d.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defect(number: &str) -> Defect {
        Defect::WireBroken {
            number: number.to_owned(),
        }
    }

    #[test]
    fn it_is_good_first_then_there_for_a_moment_then_good_again() {
        let mut set = DefectSet::new();
        set.inject(defect("1"));
        set.inject(defect("2"));
        let mut loose = Intermittent::default();
        loose.add(defect("2"));
        assert_eq!(loose.now(&set).defects().len(), 1);
        assert!(!loose.tick(3.9));
        assert!(loose.tick(0.2), "it appears after four seconds");
        assert_eq!(loose.now(&set).defects().len(), 2);
        assert!(loose.tick(1.5), "and goes again");
        assert_eq!(loose.now(&set).defects().len(), 1);
    }

    #[test]
    fn repairing_it_stops_the_rhythm() {
        let mut loose = Intermittent::default();
        loose.add(defect("1"));
        loose.remove(&defect("1"));
        assert!(!loose.any());
        assert!(!loose.tick(10.0));
    }
}
