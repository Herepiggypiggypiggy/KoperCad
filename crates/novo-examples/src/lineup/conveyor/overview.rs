//! The state model behind the line overview screen: every belt of a line as one status card, the
//! line as one summary, and the running totals (time in each state, items passed, availability).
//!
//! The model takes plain samples (what each belt reports) and has no screen in it, so the same
//! cards drive the overview in the program, a live view of the plant flow model and the tests.
//!
//! A belt is *blocked* when its end sensor sees it full and the belt ahead is not taking items
//! (it stops itself), *starved* when it runs empty, and a *fault* when the motor protection
//! tripped. The line's bottleneck is the first blocked belt counted from the discharge end whose
//! downstream belt is running: it is the one that limits what the rest can deliver.

/// What a belt reports in one sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    /// The motor contactor is pulled in.
    pub running: bool,
    /// The motor protection has tripped.
    pub tripped: bool,
    /// The end sensor sees the belt full.
    pub full: bool,
    /// Nothing on the belt (no item seen for the starve time).
    pub empty: bool,
    /// Motor current as a fraction of its rated current (0 when stopped).
    pub load: f64,
}

/// The status of a belt as a person reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Blocked,
    Starved,
    Stopped,
    Fault,
    EmergencyStop,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Running => "running",
            Status::Blocked => "blocked (full)",
            Status::Starved => "starved (empty)",
            Status::Stopped => "stopped",
            Status::Fault => "fault",
            Status::EmergencyStop => "emergency stop",
        }
    }

    /// Whether this state counts as available time for the availability figure.
    pub fn available(self) -> bool {
        matches!(self, Status::Running | Status::Blocked | Status::Starved)
    }
}

/// One card of the overview.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub name: String,
    pub status: Status,
    pub load: f64,
    /// A short line for the card: why it is in this state.
    pub why: String,
}

/// The overview of a line at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    pub cards: Vec<Card>,
    /// Index of the bottleneck belt, when there is one.
    pub bottleneck: Option<usize>,
    pub summary: String,
}

/// The status of one sample. `estop` is the line's emergency stop state.
pub fn status(s: &Sample, estop: bool) -> Status {
    if estop {
        Status::EmergencyStop
    } else if s.tripped {
        Status::Fault
    } else if !s.running {
        Status::Stopped
    } else if s.full {
        Status::Blocked
    } else if s.empty {
        Status::Starved
    } else {
        Status::Running
    }
}

fn why(s: &Sample, st: Status, downstream: Option<&Sample>) -> String {
    match st {
        Status::EmergencyStop => "the emergency stop is pressed".into(),
        Status::Fault => "the motor protection tripped; reset it at the breaker".into(),
        Status::Stopped => match downstream {
            Some(d) if d.tripped => format!("stopped because {} downstream has a fault", d.name),
            Some(d) if !d.running => format!("held by {} downstream, which is stopped", d.name),
            _ => "not started".into(),
        },
        Status::Blocked => "full: the sensor at the end of the belt sees items piled up".into(),
        Status::Starved => "empty: nothing arrives from the belt before it".into(),
        Status::Running => format!("running at {:.0} % of rated current", s.load * 100.0),
    }
}

/// Build the overview from the samples, infeed first.
pub fn overview(samples: &[Sample], estop: bool) -> Overview {
    let statuses: Vec<Status> = samples.iter().map(|s| status(s, estop)).collect();
    let cards: Vec<Card> = samples
        .iter()
        .enumerate()
        .map(|(k, s)| Card {
            name: s.name.clone(),
            status: statuses[k],
            load: s.load,
            why: why(s, statuses[k], samples.get(k + 1)),
        })
        .collect();
    // from the discharge end: the first blocked belt whose downstream belt runs or is the end
    let bottleneck = (0..samples.len()).rev().find(|k| {
        statuses[*k] == Status::Blocked
            && statuses
                .get(k + 1)
                .is_none_or(|d| matches!(d, Status::Running | Status::Starved))
    });
    let count = |st: Status| statuses.iter().filter(|s| **s == st).count();
    let summary = if statuses.iter().any(|s| *s == Status::EmergencyStop) {
        "Emergency stop: every belt is stopped".to_owned()
    } else if count(Status::Fault) > 0 {
        let first = statuses.iter().position(|s| *s == Status::Fault).unwrap();
        format!(
            "Fault on {}: the belts before it are stopped, the belts after it run on",
            samples[first].name
        )
    } else if let Some(b) = bottleneck {
        format!(
            "{} of {} belts running; the line is held up at {}",
            count(Status::Running),
            samples.len(),
            samples[b].name
        )
    } else if count(Status::Stopped) == samples.len() {
        "The line is stopped".to_owned()
    } else {
        format!(
            "{} of {} belts running",
            count(Status::Running) + count(Status::Starved) + count(Status::Blocked),
            samples.len()
        )
    };
    Overview {
        cards,
        bottleneck,
        summary,
    }
}

/// Time in each state per belt, and the items passed, over a stretch of live running.
#[derive(Debug, Clone, PartialEq)]
pub struct Totals {
    pub names: Vec<String>,
    /// Seconds per belt in each status, in [`Status`] declaration order.
    pub seconds: Vec<[f64; 6]>,
    pub items: u32,
    pub time_s: f64,
}

fn slot(s: Status) -> usize {
    match s {
        Status::Running => 0,
        Status::Blocked => 1,
        Status::Starved => 2,
        Status::Stopped => 3,
        Status::Fault => 4,
        Status::EmergencyStop => 5,
    }
}

impl Totals {
    pub fn new(names: Vec<String>) -> Self {
        let n = names.len();
        Totals {
            names,
            seconds: vec![[0.0; 6]; n],
            items: 0,
            time_s: 0.0,
        }
    }

    /// Add `dt` seconds in the states of this overview, and `items` newly passed items.
    pub fn record(&mut self, o: &Overview, dt: f64, items: u32) {
        for (k, c) in o.cards.iter().enumerate() {
            if let Some(row) = self.seconds.get_mut(k) {
                row[slot(c.status)] += dt;
            }
        }
        self.items += items;
        self.time_s += dt;
    }

    /// Share of the time a belt was available (running, blocked or starved), 0 to 1.
    pub fn availability(&self, belt: usize) -> f64 {
        let row = &self.seconds[belt];
        let total: f64 = row.iter().sum();
        if total <= 0.0 {
            return 0.0;
        }
        (row[0] + row[1] + row[2]) / total
    }

    /// Items per minute over the whole recording.
    pub fn items_per_min(&self) -> f64 {
        if self.time_s <= 0.0 {
            0.0
        } else {
            f64::from(self.items) / self.time_s * 60.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(name: &str, running: bool, tripped: bool, full: bool, empty: bool) -> Sample {
        Sample {
            name: name.into(),
            running,
            tripped,
            full,
            empty,
            load: if running { 0.6 } else { 0.0 },
        }
    }

    fn healthy() -> Vec<Sample> {
        vec![
            s("B1", true, false, false, false),
            s("B2", true, false, false, false),
            s("B3", true, false, false, false),
        ]
    }

    #[test]
    fn a_healthy_line_is_all_running() {
        let o = overview(&healthy(), false);
        assert!(o.cards.iter().all(|c| c.status == Status::Running));
        assert_eq!(o.bottleneck, None);
        assert_eq!(o.summary, "3 of 3 belts running");
    }

    #[test]
    fn the_emergency_stop_beats_every_other_state() {
        let mut v = healthy();
        v[1].tripped = true;
        let o = overview(&v, true);
        assert!(o.cards.iter().all(|c| c.status == Status::EmergencyStop));
        assert!(o.summary.starts_with("Emergency stop"));
    }

    #[test]
    fn a_tripped_belt_is_a_fault_and_the_belts_before_it_say_why_they_stopped() {
        let v = vec![
            s("B1", false, false, false, false),
            s("B2", false, false, false, false),
            s("B3", false, true, false, false),
        ];
        let o = overview(&v, false);
        assert_eq!(o.cards[2].status, Status::Fault);
        assert!(
            o.cards[1].why.contains("B3 downstream has a fault"),
            "{}",
            o.cards[1].why
        );
        assert!(o.cards[0].why.contains("held by B2"));
        assert!(o.summary.starts_with("Fault on B3"));
    }

    #[test]
    fn the_bottleneck_is_the_first_full_belt_from_the_discharge_end_that_is_not_held_by_a_stop() {
        let v = vec![
            s("B1", true, false, true, false),
            s("B2", true, false, true, false),
            s("B3", true, false, false, false),
        ];
        let o = overview(&v, false);
        assert_eq!(o.bottleneck, Some(1));
        assert!(o.summary.contains("held up at B2"), "{}", o.summary);
    }

    #[test]
    fn a_belt_that_runs_empty_is_starved_not_a_bottleneck() {
        let mut v = healthy();
        v[2].empty = true;
        let o = overview(&v, false);
        assert_eq!(o.cards[2].status, Status::Starved);
        assert_eq!(o.bottleneck, None);
    }

    #[test]
    fn a_stopped_line_says_so() {
        let v = vec![
            s("B1", false, false, false, false),
            s("B2", false, false, false, false),
        ];
        assert_eq!(overview(&v, false).summary, "The line is stopped");
    }

    #[test]
    fn totals_add_time_per_state_and_give_availability() {
        let mut t = Totals::new(vec!["B1".into(), "B2".into(), "B3".into()]);
        let run = overview(&healthy(), false);
        let mut fault = healthy();
        fault[1].tripped = true;
        let fault = overview(&fault, false);
        t.record(&run, 60.0, 30);
        t.record(&fault, 20.0, 0);
        assert!((t.availability(0) - 1.0).abs() < 1e-9);
        assert!((t.availability(1) - 60.0 / 80.0).abs() < 1e-9);
        assert!((t.items_per_min() - 30.0 / 80.0 * 60.0).abs() < 1e-9);
    }

    #[test]
    fn totals_with_no_time_say_zero_not_nan() {
        let t = Totals::new(vec!["B1".into()]);
        assert_eq!(t.availability(0), 0.0);
        assert_eq!(t.items_per_min(), 0.0);
    }
}
