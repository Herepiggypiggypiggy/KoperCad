//! Sorting line planning: one scanner reads each item, diverters along the belt push it off into
//! its chute.
//!
//! A pure model with a deterministic pass over a stream of items. It answers the questions a
//! sorting line stands or falls on: is the first diverter far enough from the scanner for the
//! decision to arrive in time, how close may two items follow each other before a diverter is
//! still busy with the previous one, and what happens to an item whose diverter missed it (it
//! runs on to the end of the belt, the reject chute).
//!
//! Every time and distance is a planning value (estimate): the latencies and the actuator cycle
//! times come from the data sheets of the parts that are finally chosen, and the result says so.
//!
//! ```text
//! decision ready   t_d = t_scan + t_plc          (scanner read time + controller cycle and transfer)
//! lead distance    s_min = v * (t_d + t_act_lead) (the diverter must see the decision at least
//!                                                  an actuator lead time before the item arrives)
//! diverter cycle   T_cycle = t_extend + t_retract
//! max item rate    n_max = 60 / max(T_cycle, (L + gap_min) / v)   per minute and diverter
//! ```

/// How a diverter moves the item off the belt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiverterKind {
    /// A pneumatic or electric pusher that pushes across the belt.
    Pusher,
    /// A swivelling arm that guides the item along the belt to the side.
    Paddle,
    /// A pop-up wheel or roller set that turns the item off.
    PopUpWheels,
}

impl DiverterKind {
    pub fn parse(word: &str) -> Option<DiverterKind> {
        match word.trim() {
            "" | "pusher" => Some(DiverterKind::Pusher),
            "paddle" => Some(DiverterKind::Paddle),
            "popup" | "pop-up" => Some(DiverterKind::PopUpWheels),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            DiverterKind::Pusher => "pusher",
            DiverterKind::Paddle => "paddle",
            DiverterKind::PopUpWheels => "popup",
        }
    }

    /// Typical extend and retract times in s (planning values).
    pub fn typical_cycle_s(self) -> (f64, f64) {
        match self {
            DiverterKind::Pusher => (0.25, 0.30),
            DiverterKind::Paddle => (0.15, 0.20),
            DiverterKind::PopUpWheels => (0.10, 0.10),
        }
    }
}

/// One diverter along the belt.
#[derive(Debug, Clone, PartialEq)]
pub struct Diverter {
    pub kind: DiverterKind,
    /// Distance from the scanner along the belt to the diverter's centre line, m.
    pub position_m: f64,
    /// The destination code this diverter takes (1 and up).
    pub destination: u32,
    pub extend_s: f64,
    pub retract_s: f64,
    /// Time from the command to the first movement, s (valve and wiring delay).
    pub lead_s: f64,
}

impl Diverter {
    pub fn new(kind: DiverterKind, position_m: f64, destination: u32) -> Self {
        let (extend_s, retract_s) = kind.typical_cycle_s();
        Diverter {
            kind,
            position_m,
            destination,
            extend_s,
            retract_s,
            lead_s: 0.05,
        }
    }

    /// The time one push takes from command to ready again, s.
    pub fn cycle_s(&self) -> f64 {
        self.lead_s + self.extend_s + self.retract_s
    }
}

/// The sorter: belt speed, the scanner and the diverters.
#[derive(Debug, Clone, PartialEq)]
pub struct Sorter {
    pub speed_m_s: f64,
    /// Time the scanner needs to read a code once the item front is in view, s.
    pub scan_s: f64,
    /// Controller cycle plus transfer of the result to the diverter output, s.
    pub plc_s: f64,
    pub diverters: Vec<Diverter>,
}

/// One item on the belt.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u32,
    /// Item length along the belt, mm.
    pub length_mm: f64,
    /// When the front of the item reaches the scanner, s.
    pub arrival_s: f64,
    /// The destination code the scanner reads; `None` when the code is unreadable.
    pub destination: Option<u32>,
}

/// What happened to one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Pushed off at the diverter with this destination.
    Sorted(u32),
    /// The scanner could not read the code: to the reject chute at the end of the belt.
    Unreadable,
    /// No diverter takes this destination.
    NoDiverter,
    /// Its diverter was still busy with the item before.
    Missed(u32),
}

/// A finding about the layout, not about one item.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutFinding {
    pub diverter: usize,
    pub text: String,
}

/// The result of a pass.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub outcomes: Vec<(u32, Outcome)>,
    /// Pushes done per diverter.
    pub pushes: Vec<u32>,
}

impl Pass {
    pub fn count(&self, f: impl Fn(&Outcome) -> bool) -> usize {
        self.outcomes.iter().filter(|(_, o)| f(o)).count()
    }

    /// Items that ended at the reject chute at the end of the belt.
    pub fn rejected(&self) -> usize {
        self.count(|o| !matches!(o, Outcome::Sorted(_)))
    }
}

impl Sorter {
    /// The time the decision for an item is ready after its front reaches the scanner, s.
    pub fn decision_s(&self) -> f64 {
        self.scan_s + self.plc_s
    }

    /// The nearest a diverter may sit to the scanner, m. The decision must be there before the
    /// item front reaches the point where the diverter has to start (its lead time earlier).
    pub fn min_distance_m(&self, d: &Diverter) -> f64 {
        self.speed_m_s * (self.decision_s() + d.lead_s)
    }

    /// Findings on the layout: diverters too close to the scanner, or two diverters so close that
    /// they would push the same item.
    pub fn check_layout(&self) -> Vec<LayoutFinding> {
        let mut out = Vec::new();
        for (i, d) in self.diverters.iter().enumerate() {
            let need = self.min_distance_m(d);
            if d.position_m < need {
                out.push(LayoutFinding {
                    diverter: i,
                    text: format!(
                        "diverter {} sits {:.2} m from the scanner; the decision needs {:.2} m at {:.2} m/s (estimate)",
                        i + 1,
                        d.position_m,
                        need,
                        self.speed_m_s
                    ),
                });
            }
        }
        let mut seen: Vec<(usize, u32)> = Vec::new();
        for (i, d) in self.diverters.iter().enumerate() {
            if let Some((j, _)) = seen.iter().find(|(_, dest)| *dest == d.destination) {
                out.push(LayoutFinding {
                    diverter: i,
                    text: format!(
                        "diverters {} and {} both take destination {}",
                        j + 1,
                        i + 1,
                        d.destination
                    ),
                });
            }
            seen.push((i, d.destination));
        }
        out
    }

    /// The most items per minute one diverter can handle for items of this length with this
    /// gap in front of each: limited by the actuator cycle and by the belt pitch.
    pub fn max_items_per_min(&self, d: &Diverter, item_mm: f64, gap_mm: f64) -> f64 {
        let pitch_s = (item_mm + gap_mm) / 1000.0 / self.speed_m_s;
        60.0 / d.cycle_s().max(pitch_s)
    }

    /// The smallest gap between two items in a row for the same diverter, mm: the belt must
    /// move one item length plus this gap in at least one actuator cycle.
    pub fn min_gap_mm(&self, d: &Diverter, item_mm: f64) -> f64 {
        (self.speed_m_s * d.cycle_s() * 1000.0 - item_mm).max(0.0)
    }

    /// Run the items past the diverters. Items must be in arrival order.
    pub fn pass(&self, items: &[Item]) -> Pass {
        let mut busy_until = vec![f64::NEG_INFINITY; self.diverters.len()];
        let mut pushes = vec![0u32; self.diverters.len()];
        let mut outcomes = Vec::with_capacity(items.len());
        for item in items {
            let outcome = match item.destination {
                None => Outcome::Unreadable,
                Some(dest) => match self.diverters.iter().position(|d| d.destination == dest) {
                    None => Outcome::NoDiverter,
                    Some(i) => {
                        let d = &self.diverters[i];
                        // The command goes out when the item centre is `lead_s` of belt travel
                        // short of the diverter centre line.
                        let centre_m = item.length_mm / 2000.0;
                        let reach_s = item.arrival_s + (d.position_m + centre_m) / self.speed_m_s;
                        let command_s = reach_s - d.lead_s;
                        let ready_s = item.arrival_s + self.decision_s();
                        if ready_s > command_s + 1e-9 || command_s < busy_until[i] - 1e-9 {
                            Outcome::Missed(dest)
                        } else {
                            busy_until[i] = command_s + d.cycle_s();
                            pushes[i] += 1;
                            Outcome::Sorted(dest)
                        }
                    }
                },
            };
            outcomes.push((item.id, outcome));
        }
        Pass { outcomes, pushes }
    }
}

/// A steady stream of items at equal pitch, destinations from a repeating list.
pub fn stream(count: u32, length_mm: f64, pitch_s: f64, destinations: &[Option<u32>]) -> Vec<Item> {
    (0..count)
        .map(|n| Item {
            id: n + 1,
            length_mm,
            arrival_s: f64::from(n) * pitch_s,
            destination: destinations[n as usize % destinations.len()],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorter() -> Sorter {
        Sorter {
            speed_m_s: 1.0,
            scan_s: 0.10,
            plc_s: 0.05,
            diverters: vec![
                Diverter::new(DiverterKind::Pusher, 2.0, 1),
                Diverter::new(DiverterKind::Pusher, 3.5, 2),
            ],
        }
    }

    #[test]
    fn the_decision_distance_is_speed_times_decision_and_lead() {
        let s = sorter();
        // 1.0 m/s * (0.15 s + 0.05 s) = 0.20 m
        assert!((s.min_distance_m(&s.diverters[0]) - 0.20).abs() < 1e-9);
    }

    #[test]
    fn a_diverter_too_close_to_the_scanner_is_found() {
        let mut s = sorter();
        s.diverters[0].position_m = 0.1;
        let f = s.check_layout();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].diverter, 0);
        assert!(f[0].text.contains("estimate"));
    }

    #[test]
    fn a_clean_layout_has_no_findings() {
        assert!(sorter().check_layout().is_empty());
    }

    #[test]
    fn two_diverters_with_one_destination_are_found() {
        let mut s = sorter();
        s.diverters[1].destination = 1;
        let f = s.check_layout();
        assert_eq!(f.len(), 1);
        assert!(f[0].text.contains("both take destination 1"));
    }

    #[test]
    fn the_rate_is_limited_by_the_actuator_cycle_for_short_pitch() {
        let s = sorter();
        let d = &s.diverters[0];
        // cycle 0.05 + 0.25 + 0.30 = 0.60 s; 200 mm item with 100 mm gap at 1 m/s = 0.3 s pitch
        assert!((s.max_items_per_min(d, 200.0, 100.0) - 100.0).abs() < 1e-9);
        // long pitch: 700 mm + 500 mm = 1.2 s
        assert!((s.max_items_per_min(d, 700.0, 500.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn the_minimum_gap_is_what_the_belt_moves_in_one_cycle() {
        let s = sorter();
        // 1 m/s * 0.6 s = 600 mm, minus a 200 mm item
        assert!((s.min_gap_mm(&s.diverters[0], 200.0) - 400.0).abs() < 1e-9);
        // an item longer than the travel needs no gap
        assert_eq!(s.min_gap_mm(&s.diverters[0], 900.0), 0.0);
    }

    #[test]
    fn items_with_room_are_all_sorted() {
        let s = sorter();
        let items = stream(8, 200.0, 1.0, &[Some(1), Some(2)]);
        let p = s.pass(&items);
        assert_eq!(p.rejected(), 0);
        assert_eq!(p.pushes, vec![4, 4]);
    }

    #[test]
    fn items_too_close_for_one_diverter_are_missed() {
        let s = sorter();
        // all for destination 1, 0.3 s apart: the pusher needs 0.6 s per push
        let items = stream(6, 200.0, 0.3, &[Some(1)]);
        let p = s.pass(&items);
        assert_eq!(p.pushes[0], 3);
        assert_eq!(p.count(|o| matches!(o, Outcome::Missed(1))), 3);
    }

    #[test]
    fn different_diverters_do_not_block_each_other() {
        let s = sorter();
        let items = stream(6, 200.0, 0.3, &[Some(1), Some(2)]);
        let p = s.pass(&items);
        // each diverter sees an item every 0.6 s, exactly its cycle
        assert_eq!(p.rejected(), 0);
    }

    #[test]
    fn unreadable_and_unknown_codes_go_to_the_reject_chute() {
        let s = sorter();
        let items = stream(3, 200.0, 2.0, &[None, Some(9), Some(1)]);
        let p = s.pass(&items);
        assert_eq!(p.outcomes[0].1, Outcome::Unreadable);
        assert_eq!(p.outcomes[1].1, Outcome::NoDiverter);
        assert_eq!(p.outcomes[2].1, Outcome::Sorted(1));
        assert_eq!(p.rejected(), 2);
    }

    #[test]
    fn a_decision_that_arrives_late_misses_the_item() {
        let mut s = sorter();
        s.diverters[0].position_m = 0.05;
        let p = s.pass(&stream(1, 200.0, 1.0, &[Some(1)]));
        assert_eq!(p.outcomes[0].1, Outcome::Missed(1));
    }

    #[test]
    fn the_parts_say_their_kind() {
        for k in [
            DiverterKind::Pusher,
            DiverterKind::Paddle,
            DiverterKind::PopUpWheels,
        ] {
            assert_eq!(DiverterKind::parse(k.word()), Some(k));
        }
        assert_eq!(DiverterKind::parse("magic"), None);
    }
}
