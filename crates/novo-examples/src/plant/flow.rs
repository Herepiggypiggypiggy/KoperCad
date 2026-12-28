//! Product flow on conveyors (T21): a one-dimensional transport model.
//!
//! A [`Line`] is a straight path `0..length` made of [`Section`]s with their own belt speed.
//! Products are rigid bodies with a length that ride the section under their centre, queue
//! without overlap behind the product ahead (zero gap is the closest), stop against an extended
//! [`Stopper`], jam at a section too small for them, get pushed off by an active [`Diverter`] and
//! leave at a sink end or pile up at a hard end.
//!
//! The model is deliberately simple physics: belt speed is the section's speed, a held product
//! slips on the moving belt (no friction force is computed), and positions advance exactly by
//! `v * dt`, so results do not depend on the step size except at the instants of events. All
//! results are replayable: there is no randomness and no clock.
//!
//! [`FlowEl`] binds a line to channel addresses as a [`super::Element`]: motor outputs in,
//! sensors and counters out, with the same field faults as every other sensor.

use super::actuator::Motor;
use super::bench::Element;
use super::fault::FieldFault;
use super::io::{IoImage, IoValue};
use super::sensor::DigitalSensor;

const EPS: f64 = 1e-9;

/// A product on the line. Position is that of the leading edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Product {
    pub id: u32,
    pub length_m: f64,
    pub mass_kg: f64,
    /// Batch or lot number, counted per sensor in reports.
    pub lot: u32,
    front_m: f64,
}

impl Product {
    pub fn front_m(&self) -> f64 {
        self.front_m
    }

    pub fn rear_m(&self) -> f64 {
        self.front_m - self.length_m
    }

    pub fn centre_m(&self) -> f64 {
        self.front_m - self.length_m / 2.0
    }
}

/// A belt or roller section.
#[derive(Clone, Debug)]
pub struct Section {
    pub start_m: f64,
    pub end_m: f64,
    /// Present belt speed in m/s (set from the drive each step); products on it follow it.
    pub speed_m_s: f64,
    /// Products longer than this jam at the start of the section.
    pub max_product_m: Option<f64>,
    /// How far the belt surface has run, m (drives the moving cleats in the picture).
    pub travelled_m: f64,
    /// Time in each state and the products that crossed its two ends.
    pub counters: SectionCounters,
}

/// What a section is doing right now, for a report or a status lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionState {
    /// The belt is not running.
    Stopped,
    /// The belt runs and no product is on it.
    Empty,
    /// The belt runs and a product on it moves.
    Moving,
    /// The belt runs and every product on it is held (stopper, jam, queue, end stop).
    Blocked,
}

/// Per-section counters. A product counts when its centre crosses an end of the section; the
/// times add up to the time the line has run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionCounters {
    pub entered: u32,
    pub passed: u32,
    pub stopped_s: f64,
    pub empty_s: f64,
    pub moving_s: f64,
    pub blocked_s: f64,
}

/// A stopper (blocking cylinder) at a position: while extended no leading edge passes it.
#[derive(Clone, Debug)]
pub struct Stopper {
    pub x_m: f64,
    pub extended: bool,
}

/// A pusher or gate that removes the product whose centre passes its position while active.
#[derive(Clone, Debug)]
pub struct Diverter {
    pub x_m: f64,
    pub active: bool,
    pub diverted: u32,
    /// How far the pusher has moved out, `0.0` home to `1.0` out (takes 0.3 s each way).
    pub extension: f64,
}

impl Diverter {
    pub fn new(x_m: f64) -> Self {
        Self {
            x_m,
            active: false,
            diverted: 0,
            extension: 0.0,
        }
    }
}

/// What the end of the line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Products drive off and are counted.
    Sink,
    /// Hard end stop: products pile up against it.
    Stop,
}

/// Counters for throughput and a simple OEE-style time split.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counters {
    pub spawned: u32,
    pub consumed: u32,
    pub diverted: u32,
    pub removed_jams: u32,
    /// Ids of the products the diverters took, in order.
    pub diverted_ids: Vec<u32>,
    pub jam_events: u32,
    /// Seconds with at least one product moving.
    pub moving_s: f64,
    /// Seconds with a product held (stopper, jam, end stop, queue) while its belt runs.
    pub blocked_s: f64,
    /// Seconds with no product on the line.
    pub starved_s: f64,
}

impl Counters {
    /// Products that left the end of the line (the good ones on a sorting line).
    pub fn good(&self) -> u32 {
        self.consumed
    }

    /// Products a diverter took off the line.
    pub fn rejected(&self) -> u32 {
        self.diverted
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub sections: Vec<Section>,
    pub stoppers: Vec<Stopper>,
    pub diverters: Vec<Diverter>,
    pub end: End,
    /// Leading product first.
    products: Vec<Product>,
    jammed: Vec<u32>,
    /// `(product id, moved in the last step)`.
    moved: Vec<(u32, bool)>,
    next_id: u32,
    pub counters: Counters,
}

impl Line {
    /// `sections` are `(length_m)` in order from the start; speeds start at 0.
    pub fn new(section_lengths_m: &[f64], end: End) -> Self {
        let mut x = 0.0;
        let sections = section_lengths_m
            .iter()
            .map(|len| {
                let s = Section {
                    start_m: x,
                    end_m: x + len,
                    speed_m_s: 0.0,
                    max_product_m: None,
                    travelled_m: 0.0,
                    counters: SectionCounters::default(),
                };
                x += len;
                s
            })
            .collect();
        Self {
            sections,
            stoppers: Vec::new(),
            diverters: Vec::new(),
            end,
            products: Vec::new(),
            jammed: Vec::new(),
            moved: Vec::new(),
            next_id: 1,
            counters: Counters::default(),
        }
    }

    pub fn length_m(&self) -> f64 {
        self.sections.last().map_or(0.0, |s| s.end_m)
    }

    pub fn products(&self) -> &[Product] {
        &self.products
    }

    /// Ids of products held by a jam right now.
    pub fn jammed(&self) -> &[u32] {
        &self.jammed
    }

    /// Put a product on the start of the line if there is room behind the previous one
    /// (`min_gap_m` between them). Returns the id.
    pub fn try_spawn(
        &mut self,
        length_m: f64,
        mass_kg: f64,
        lot: u32,
        min_gap_m: f64,
    ) -> Option<u32> {
        if let Some(last) = self.products.last()
            && last.rear_m() < min_gap_m - EPS
        {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.products.push(Product {
            id,
            length_m,
            mass_kg,
            lot,
            front_m: 0.0,
        });
        self.counters.spawned += 1;
        Some(id)
    }

    /// True while any product covers `x` (a photo-eye beam or inductive sensor at `x`).
    pub fn occupied(&self, x_m: f64) -> bool {
        self.products
            .iter()
            .any(|p| p.rear_m() - EPS <= x_m && x_m <= p.front_m + EPS && p.front_m > 0.0)
    }

    /// Clear a jam: the operator takes the blocking product off the line.
    pub fn clear_jam(&mut self) -> bool {
        if let Some(id) = self.jammed.first().copied() {
            self.products.retain(|p| p.id != id);
            self.jammed.retain(|j| *j != id);
            self.counters.removed_jams += 1;
            true
        } else {
            false
        }
    }

    /// The state of section `index` at the last step.
    pub fn section_state(&self, index: usize) -> Option<SectionState> {
        let s = self.sections.get(index)?;
        let on_it = self
            .products
            .iter()
            .filter(|p| self.section_index_at(p.centre_m()) == Some(index));
        Some(if s.speed_m_s <= 0.0 {
            SectionState::Stopped
        } else if on_it.clone().next().is_none() {
            SectionState::Empty
        } else if self.moved.iter().any(|(id, moved)| {
            *moved
                && self
                    .products
                    .iter()
                    .any(|p| p.id == *id && self.section_index_at(p.centre_m()) == Some(index))
        }) {
            SectionState::Moving
        } else {
            SectionState::Blocked
        })
    }

    fn section_index_at(&self, x_m: f64) -> Option<usize> {
        let x = x_m.clamp(0.0, self.length_m());
        self.sections
            .iter()
            .position(|s| x >= s.start_m - EPS && x < s.end_m)
            .or(self.sections.len().checked_sub(1))
    }

    fn section_at(&self, x_m: f64) -> Option<&Section> {
        let x = x_m.clamp(0.0, self.length_m());
        self.sections
            .iter()
            .find(|s| x >= s.start_m - EPS && x < s.end_m)
            .or(self.sections.last())
    }

    pub fn step(&mut self, dt_s: f64) {
        let mut any_moving = false;
        let mut any_blocked = false;
        let length = self.length_m();
        for s in &mut self.sections {
            s.travelled_m += s.speed_m_s * dt_s;
        }
        for d in &mut self.diverters {
            let step = dt_s / 0.3;
            d.extension = if d.active {
                (d.extension + step).min(1.0)
            } else {
                (d.extension - step).max(0.0)
            };
        }
        let mut ahead_rear: Option<f64> = None;
        let mut crossings: Vec<(usize, bool)> = Vec::new(); // (section, true = entered)
        self.moved.clear();
        let mut diverted_now: Vec<(usize, usize)> = Vec::new();

        for i in 0..self.products.len() {
            let (front, len, id) = {
                let p = &self.products[i];
                (p.front_m, p.length_m, p.id)
            };
            let centre = front - len / 2.0;
            let speed = self.section_at(centre).map_or(0.0, |s| s.speed_m_s);
            let mut target = front + speed * dt_s;
            let mut held = false;

            // Product ahead: closest allowed is rear-to-front contact.
            if let Some(limit) = ahead_rear
                && target > limit
            {
                target = limit.max(front);
                held = true;
            }
            // Stoppers hold any leading edge that has not passed them yet.
            for s in &self.stoppers {
                if s.extended && front <= s.x_m + EPS && target > s.x_m {
                    target = s.x_m.max(front);
                    held = true;
                }
            }
            // A section too short for the product jams it at the section start.
            for s in &self.sections {
                if let Some(max) = s.max_product_m
                    && len > max + EPS
                    && front <= s.start_m + EPS
                    && target > s.start_m
                {
                    target = s.start_m.max(front);
                    held = true;
                    if !self.jammed.contains(&id) {
                        self.jammed.push(id);
                        self.counters.jam_events += 1;
                    }
                }
            }
            if self.end == End::Stop && target > length {
                target = length.max(front);
                held = true;
            }

            let moved = target - front;
            if moved > EPS {
                any_moving = true;
            }
            if held && speed > 0.0 && moved <= EPS {
                any_blocked = true;
            }
            self.products[i].front_m = target;
            self.moved.push((id, moved > EPS));
            for (n, sec) in self.sections.iter().enumerate() {
                let now = target - len / 2.0;
                if centre < sec.start_m && now >= sec.start_m {
                    crossings.push((n, true));
                }
                if centre < sec.end_m && now >= sec.end_m {
                    crossings.push((n, false));
                }
            }

            // Diverters take the product whose centre crosses them.
            let new_centre = target - len / 2.0;
            for (d, dv) in self.diverters.iter().enumerate() {
                if dv.active && centre < dv.x_m && new_centre >= dv.x_m - EPS {
                    diverted_now.push((i, d));
                }
            }
            // A diverted product no longer blocks the one behind it.
            if !diverted_now.iter().any(|(pi, _)| *pi == i) {
                ahead_rear = Some(self.products[i].rear_m());
            }
        }

        for (i, d) in diverted_now.iter().rev() {
            self.diverters[*d].diverted += 1;
            self.counters.diverted += 1;
            self.counters.diverted_ids.push(self.products[*i].id);
            self.products.remove(*i);
        }
        if self.end == End::Sink {
            let before = self.products.len();
            self.products.retain(|p| p.rear_m() < length - EPS);
            self.counters.consumed += (before - self.products.len()) as u32;
        }
        let live: Vec<u32> = self.products.iter().map(|p| p.id).collect();
        self.jammed.retain(|id| live.contains(id));
        for (n, entered) in crossings {
            let c = &mut self.sections[n].counters;
            if entered {
                c.entered += 1;
            } else {
                c.passed += 1;
            }
        }
        for n in 0..self.sections.len() {
            let state = self.section_state(n).expect("section exists");
            let c = &mut self.sections[n].counters;
            match state {
                SectionState::Stopped => c.stopped_s += dt_s,
                SectionState::Empty => c.empty_s += dt_s,
                SectionState::Moving => c.moving_s += dt_s,
                SectionState::Blocked => c.blocked_s += dt_s,
            }
        }

        if self.products.is_empty() {
            self.counters.starved_s += dt_s;
        } else if any_moving {
            self.counters.moving_s += dt_s;
        } else if any_blocked {
            self.counters.blocked_s += dt_s;
        }
    }
}

/// A periodic infeed: every `period_s` one product of the given size is put on the line, if
/// there is room (otherwise it waits and is put on at the first free moment).
#[derive(Clone, Debug)]
pub struct Source {
    pub period_s: f64,
    pub length_m: f64,
    pub mass_kg: f64,
    pub min_gap_m: f64,
    /// Address that enables the infeed; `None` = always on.
    pub enable: Option<String>,
    /// Every second product has this length instead (a mixed infeed to sort).
    pub every_other_length_m: Option<f64>,
    timer_s: f64,
    made: u32,
}

impl Source {
    pub fn new(period_s: f64, length_m: f64, mass_kg: f64, min_gap_m: f64) -> Self {
        Self {
            period_s,
            length_m,
            mass_kg,
            min_gap_m,
            enable: None,
            every_other_length_m: None,
            made: 0,
            timer_s: period_s,
        }
    }
}

struct Drive {
    run: String,
    motor: Motor,
    nominal_m_s: f64,
    /// Input bit that is TRUE while the belt runs (the drive's run feedback).
    feedback: Option<String>,
}

/// A [`Line`] bound to channel addresses: one motor per section (`run` output), stopper and
/// diverter outputs, beam sensors as inputs (with faults), consumed and diverted counts as words.
pub struct FlowEl {
    pub name: String,
    pub line: Line,
    start: Line,
    drives: Vec<Drive>,
    stopper_q: Vec<String>,
    diverter_q: Vec<String>,
    beams: Vec<(f64, String, DigitalSensor)>,
    source: Option<(Source, Source)>,
    consumed_word: Option<String>,
}

impl FlowEl {
    pub fn new(name: &str, line: Line) -> Self {
        Self {
            name: name.into(),
            start: line.clone(),
            line,
            drives: Vec::new(),
            stopper_q: Vec::new(),
            diverter_q: Vec::new(),
            beams: Vec::new(),
            source: None,
            consumed_word: None,
        }
    }

    /// Drive for the next section in order: output address, belt speed at full speed in m/s,
    /// run-up and run-down time of the drive in seconds.
    pub fn drive(mut self, run_q: &str, nominal_m_s: f64, run_up_s: f64, run_down_s: f64) -> Self {
        self.drives.push(Drive {
            run: run_q.into(),
            motor: Motor::new(run_up_s, run_down_s),
            nominal_m_s,
            feedback: None,
        });
        self
    }

    /// The run feedback of the drive added last: this input bit is TRUE while its belt runs and
    /// FALSE once it has stopped.
    pub fn running_feedback(mut self, input: &str) -> Self {
        if let Some(d) = self.drives.last_mut() {
            d.feedback = Some(input.into());
        }
        self
    }

    /// Stopper `n` (in the order of `line.stoppers`) driven by this output.
    pub fn stopper(mut self, q: &str) -> Self {
        self.stopper_q.push(q.into());
        self
    }

    pub fn diverter(mut self, q: &str) -> Self {
        self.diverter_q.push(q.into());
        self
    }

    pub fn beam(mut self, x_m: f64, input: &str) -> Self {
        self.beams.push((x_m, input.into(), DigitalSensor::new()));
        self
    }

    pub fn source(mut self, source: Source) -> Self {
        self.source = Some((source.clone(), source));
        self
    }

    /// Count of products that left the line, as an integer word.
    pub fn consumed_count(mut self, word: &str) -> Self {
        self.consumed_word = Some(word.into());
        self
    }
}

/// The tags and addresses of one belt, named so that a drawing, a report and the plant agree:
/// belt `n` (counted from 1) is motor `-M{10+n}`, contactor `-Q{10+n}` and relay `-K{10+n}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeltIds {
    pub number: usize,
    pub motor: String,
    pub contactor: String,
    pub relay: String,
    /// The output that runs the belt.
    pub run_address: String,
    /// The input that says it runs, when the plant has one.
    pub feedback_address: Option<String>,
}

/// One beam sensor: sensor `n` (counted from 1) is `FLD-B{n}` and its relay is `-K{50+n}`.
#[derive(Clone, Debug, PartialEq)]
pub struct SensorIds {
    pub number: usize,
    pub tag: String,
    pub relay: String,
    pub address: String,
    pub x_m: f64,
}

impl FlowEl {
    /// The names of the belts in section order.
    pub fn belt_ids(&self) -> Vec<BeltIds> {
        self.drives
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let n = i + 1;
                BeltIds {
                    number: n,
                    motor: format!("-M{}", 10 + n),
                    contactor: format!("-Q{}", 10 + n),
                    relay: format!("-K{}", 10 + n),
                    run_address: d.run.clone(),
                    feedback_address: d.feedback.clone(),
                }
            })
            .collect()
    }

    /// The names of the beam sensors in the order they were added.
    pub fn sensor_ids(&self) -> Vec<SensorIds> {
        self.beams
            .iter()
            .enumerate()
            .map(|(i, (x, address, _))| SensorIds {
                number: i + 1,
                tag: format!("FLD-B{}", i + 1),
                relay: format!("-K{}", 51 + i),
                address: address.clone(),
                x_m: *x,
            })
            .collect()
    }
}

impl Element for FlowEl {
    fn name(&self) -> &str {
        &self.name
    }

    fn step(&mut self, dt_s: f64, out: &IoImage, inp: &mut IoImage) {
        for (i, d) in self.drives.iter_mut().enumerate() {
            d.motor.step(dt_s, out.bool_at(&d.run));
            if let Some(s) = self.line.sections.get_mut(i) {
                s.speed_m_s = d.nominal_m_s * d.motor.speed();
            }
        }
        for (s, q) in self.line.stoppers.iter_mut().zip(&self.stopper_q) {
            s.extended = out.bool_at(q);
        }
        for (d, q) in self.line.diverters.iter_mut().zip(&self.diverter_q) {
            d.active = out.bool_at(q);
        }
        if let Some((src, _)) = &mut self.source {
            let enabled = src.enable.as_deref().is_none_or(|a| out.bool_at(a));
            if enabled {
                src.timer_s += dt_s;
                let length = match src.every_other_length_m {
                    Some(l) if src.made % 2 == 1 => l,
                    _ => src.length_m,
                };
                if src.timer_s >= src.period_s
                    && self
                        .line
                        .try_spawn(length, src.mass_kg, 1, src.min_gap_m)
                        .is_some()
                {
                    src.timer_s -= src.period_s;
                    src.made += 1;
                }
            }
        }
        self.line.step(dt_s);
        for (x, addr, sensor) in &mut self.beams {
            let seen = sensor.read(dt_s, self.line.occupied(*x));
            inp.set_bool(addr, seen);
        }
        for d in &self.drives {
            if let Some(a) = &d.feedback {
                inp.set_bool(a, d.motor.speed() > 0.0);
            }
        }
        if let Some(w) = &self.consumed_word {
            inp.set(w, IoValue::Int(i64::from(self.line.counters.consumed)));
        }
    }

    fn reset(&mut self) {
        self.line = self.start.clone();
        for d in &mut self.drives {
            d.motor.reset();
        }
        if let Some((src, initial)) = &mut self.source {
            *src = initial.clone();
        }
    }

    /// Signals: `beam0`, `beam1`, ... by order added.
    fn inject(&mut self, signal: &str, fault: FieldFault) -> bool {
        let Some(n) = signal
            .strip_prefix("beam")
            .and_then(|n| n.parse::<usize>().ok())
        else {
            return false;
        };
        match self.beams.get_mut(n) {
            Some((_, _, s)) => {
                s.inject(fault);
                true
            }
            None => false,
        }
    }

    fn clear_faults(&mut self) {
        for (_, _, s) in &mut self.beams {
            s.clear_fault();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn belt(len: f64, speed: f64, end: End) -> Line {
        let mut l = Line::new(&[len], end);
        l.sections[0].speed_m_s = speed;
        l
    }

    #[test]
    fn a_lone_product_rides_at_belt_speed() {
        let mut l = belt(10.0, 0.5, End::Stop);
        l.try_spawn(0.2, 1.0, 1, 0.0).unwrap();
        for _ in 0..400 {
            l.step(0.01);
        }
        // 4 s at 0.5 m/s: leading edge at 2.0 m.
        assert!((l.products()[0].front_m() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn serial_line_throughput_matches_the_analytic_rate() {
        // 5 m belt at 0.5 m/s, a product (0.2 m) every 1 s. Transit of the whole product past the
        // end: (5 + 0.2) / 0.5 = 10.4 s. Product i enters at t = i, so by t = 60.5 s the products
        // 0..=50 have left: 51.
        let mut l = belt(5.0, 0.5, End::Sink);
        let dt = 0.01;
        for step in 0..6050 {
            if step % 100 == 0 {
                assert!(l.try_spawn(0.2, 1.0, 1, 0.0).is_some());
            }
            l.step(dt);
        }
        assert_eq!(l.counters.spawned, 61);
        assert_eq!(l.counters.consumed, 51);
        // Steady-state rate: pitch 0.5 m on 0.5 m/s = 1 per second.
    }

    #[test]
    fn products_queue_against_an_extended_stopper_with_zero_gap() {
        let mut l = belt(10.0, 0.5, End::Stop);
        l.stoppers.push(Stopper {
            x_m: 4.0,
            extended: true,
        });
        let dt = 0.01;
        for step in 0..3000 {
            if step % 60 == 0 {
                l.try_spawn(0.2, 1.0, 1, 0.0);
            }
            l.step(dt);
        }
        // Leading product's front at the stopper; each next one 0.2 m behind it.
        let fronts: Vec<f64> = l.products().iter().map(Product::front_m).take(5).collect();
        for (k, f) in fronts.iter().enumerate() {
            assert!((f - (4.0 - 0.2 * k as f64)).abs() < 1e-9, "{k}: {f}");
        }
        assert!(l.counters.blocked_s > 0.0);
    }

    #[test]
    fn releasing_the_stopper_sends_the_queue_off_together_at_belt_speed() {
        let mut l = belt(10.0, 0.5, End::Stop);
        l.stoppers.push(Stopper {
            x_m: 4.0,
            extended: true,
        });
        for step in 0..2000 {
            if step % 60 == 0 {
                l.try_spawn(0.2, 1.0, 1, 0.0);
            }
            l.step(0.01);
        }
        l.stoppers[0].extended = false;
        for _ in 0..200 {
            l.step(0.01);
        }
        // 2 s later: 1.0 m further for the first, and the second 0.2 m behind it.
        let p = l.products();
        assert!((p[0].front_m() - 5.0).abs() < 1e-9);
        assert!((p[1].front_m() - 4.8).abs() < 1e-9);
    }

    #[test]
    fn a_stopped_zone_holds_the_product_whose_centre_is_in_it() {
        // Three 1 m zones; zone 3 (x 2..3) is stopped. A 0.4 m product comes along zone 1 and 2
        // and stops when its centre reaches x = 2.0, i.e. its front is at 2.2.
        let mut l = Line::new(&[1.0, 1.0, 1.0], End::Stop);
        l.sections[0].speed_m_s = 0.5;
        l.sections[1].speed_m_s = 0.5;
        l.sections[2].speed_m_s = 0.0;
        l.try_spawn(0.4, 1.0, 1, 0.0).unwrap();
        for _ in 0..2000 {
            l.step(0.01);
        }
        assert!(
            (l.products()[0].front_m() - 2.2).abs() < 0.0051,
            "{}",
            l.products()[0].front_m()
        );
        // Start zone 3: it leaves.
        l.sections[2].speed_m_s = 0.5;
        for _ in 0..200 {
            l.step(0.01);
        }
        // 2 s at 0.5 m/s in zone 3: front 3.2 (a Stop end is at 3.0, so it waits at the end).
        assert!((l.products()[0].front_m() - 3.0).abs() < 1e-9);
    }

    #[test]
    fn an_oversize_product_jams_at_the_narrow_section_and_blocks_the_ones_behind() {
        let mut l = Line::new(&[2.0, 2.0], End::Sink);
        l.sections[0].speed_m_s = 0.5;
        l.sections[1].speed_m_s = 0.5;
        l.sections[1].max_product_m = Some(0.3);
        let big = l.try_spawn(0.5, 2.0, 1, 0.0).unwrap();
        for step in 0..1000 {
            if step == 200 {
                l.try_spawn(0.2, 1.0, 1, 0.0);
            }
            l.step(0.01);
        }
        assert_eq!(l.jammed(), &[big]);
        assert_eq!(l.counters.jam_events, 1);
        assert!((l.products()[0].front_m() - 2.0).abs() < 1e-9);
        // The small one queues behind it: its front is at 2.0 - 0.5.
        assert!((l.products()[1].front_m() - 1.5).abs() < 1e-9);
        // Operator clears the jam; the small product then drives through and off.
        assert!(l.clear_jam());
        assert_eq!(l.counters.removed_jams, 1);
        for _ in 0..1000 {
            l.step(0.01);
        }
        assert_eq!(l.counters.consumed, 1);
        assert!(l.jammed().is_empty());
    }

    #[test]
    fn a_diverter_takes_one_product_and_lets_the_rest_pass() {
        let mut l = belt(6.0, 0.5, End::Sink);
        l.diverters.push(Diverter::new(3.0));
        for step in 0..3000 {
            if step % 100 == 0 && step < 1000 {
                l.try_spawn(0.2, 1.0, 1, 0.0);
            }
            // Activate only for the 4th product (spawned at t = 3 s, centre reaches 3 m at
            // 3 + (3 + 0.1)/0.5 = 9.2 s).
            l.diverters[0].active = (910..930).contains(&step);
            l.step(0.01);
        }
        assert_eq!(l.counters.diverted, 1);
        assert_eq!(l.counters.spawned, 10);
        assert_eq!(l.counters.consumed, 9);
    }

    #[test]
    fn beam_sensor_sees_a_product_for_its_length_over_speed() {
        // 0.2 m product at 0.5 m/s: the beam is blocked for (0.2) / 0.5 = 0.4 s.
        let mut l = belt(5.0, 0.5, End::Sink);
        l.try_spawn(0.2, 1.0, 1, 0.0);
        let mut blocked_steps = 0;
        for _ in 0..2000 {
            l.step(0.01);
            if l.occupied(2.0) {
                blocked_steps += 1;
            }
        }
        assert!(
            (blocked_steps as f64 * 0.01 - 0.4).abs() < 0.021,
            "{blocked_steps}"
        );
    }

    #[test]
    fn spawn_is_refused_while_the_infeed_is_occupied() {
        let mut l = belt(5.0, 0.0, End::Stop);
        assert!(l.try_spawn(0.3, 1.0, 1, 0.1).is_some());
        assert!(
            l.try_spawn(0.3, 1.0, 1, 0.1).is_none(),
            "belt not moving: no room"
        );
    }

    #[test]
    fn empty_and_blocked_time_are_counted() {
        let mut l = belt(5.0, 0.5, End::Stop);
        for _ in 0..100 {
            l.step(0.01);
        }
        assert!((l.counters.starved_s - 1.0).abs() < 1e-9);
        l.try_spawn(0.2, 1.0, 1, 0.0);
        for _ in 0..2000 {
            l.step(0.01); // reaches the end stop at 5 m after 10 s, then stays there
        }
        assert!(
            (l.counters.moving_s - 10.0).abs() < 0.02,
            "{}",
            l.counters.moving_s
        );
        assert!(
            (l.counters.blocked_s - 10.0).abs() < 0.02,
            "{}",
            l.counters.blocked_s
        );
    }

    #[test]
    fn the_run_is_deterministic() {
        let run = || {
            let mut l = belt(5.0, 0.5, End::Sink);
            for step in 0..3000 {
                if step % 70 == 0 {
                    l.try_spawn(0.2, 1.0, 1, 0.05);
                }
                l.step(0.013);
            }
            (l.counters.clone(), l.products().to_vec())
        };
        assert_eq!(run(), run());
    }

    use crate::plant::bench::Bench;
    use crate::plant::io::Plant;

    #[test]
    fn motor_stopped_by_the_photo_eye_leaves_the_product_a_run_down_past_the_eye() {
        // 0.5 m/s belt, drive run-up 1 s, run-down 1 s, eye at 3.0 m. The program (here: a line of
        // Rust) cuts the motor when the eye sees the product. Run-down is linear: it still covers
        // 0.5 * v * t = 0.25 m after the cut. One step of reaction delay adds v * dt = 0.005 m.
        let mut line = Line::new(&[6.0], End::Stop);
        line.sections[0].speed_m_s = 0.0;
        let el = FlowEl::new("belt", line)
            .drive("%Q0.0", 0.5, 1.0, 1.0)
            .beam(3.0, "%I0.0")
            .source(Source::new(1000.0, 0.2, 1.0, 0.0));
        let mut el = el;
        let mut q = IoImage::new();
        q.set_bool("%Q0.0", true);
        let mut cut = false;
        for _ in 0..3000 {
            let mut inp = IoImage::new();
            el.step(0.01, &q, &mut inp);
            if !cut && inp.bool_at("%I0.0") {
                q.set_bool("%Q0.0", false);
                cut = true;
            }
        }
        assert!(cut);
        let front = el.line.products()[0].front_m();
        // The eye trips on the step the front reaches 3.0 (at most one step of travel, 0.005 m,
        // later); the run-down then adds 0.25 m.
        assert!((3.249..=3.26).contains(&front), "{front}");
    }

    #[test]
    fn a_wire_broken_beam_never_sees_the_product() {
        let mut line = Line::new(&[3.0], End::Sink);
        line.sections[0].speed_m_s = 0.0;
        let el = FlowEl::new("belt", line)
            .drive("%Q0.0", 1.0, 0.01, 0.01)
            .beam(1.5, "%I0.0")
            .consumed_count("%MW0")
            .source(Source::new(1000.0, 0.2, 1.0, 0.0));
        let mut bench = Bench::new().with(el);
        assert!(bench.inject("belt", "beam0", FieldFault::WireBreak));
        assert!(!bench.inject("belt", "beam7", FieldFault::WireBreak));
        let mut q = IoImage::new();
        q.set_bool("%Q0.0", true);
        let mut ever = false;
        let mut last = IoImage::new();
        for _ in 0..500 {
            last = bench.step(0.01, &q);
            ever |= last.bool_at("%I0.0");
        }
        assert!(!ever);
        assert_eq!(
            last.get("%MW0"),
            Some(IoValue::Int(1)),
            "the product still left the line"
        );
    }

    #[test]
    fn section_counters_follow_hand_calculated_times() {
        // Two 2 m sections at 0.5 m/s; one 0.2 m product put on at t = 0. Its centre starts at
        // -0.1 m, so it enters section 1 at 0.1/0.5 = 0.2 s, section 2 at 4.1/... (2.1 m) 4.2 s
        // and leaves it (centre at 4 m) at 8.2 s. Run 10 s in 10 ms steps.
        let mut l = Line::new(&[2.0, 2.0], End::Sink);
        l.sections[0].speed_m_s = 0.5;
        l.sections[1].speed_m_s = 0.5;
        l.try_spawn(0.2, 1.0, 1, 0.0).unwrap();
        for _ in 0..1000 {
            l.step(0.01);
        }
        let (a, b) = (&l.sections[0].counters, &l.sections[1].counters);
        assert_eq!((a.entered, a.passed, b.entered, b.passed), (1, 1, 1, 1));
        // Section 1 is occupied from the first step until the centre reaches 2 m (4.2 s), then
        // empty; section 2 is empty for 4.2 s, then moving until the product has left the end (rear at 4 m, centre at 4.1 m, 8.4 s),
        // 4.2 s; it crosses the end of the section (centre at 4 m) at 8.2 s.
        assert!((a.moving_s - 4.2).abs() < 0.03, "{}", a.moving_s);
        assert!((a.empty_s - 5.8).abs() < 0.03, "{}", a.empty_s);
        assert!((b.empty_s - 5.8).abs() < 0.03, "{}", b.empty_s);
        assert!((b.moving_s - 4.2).abs() < 0.03, "{}", b.moving_s);
        assert_eq!(a.stopped_s + b.stopped_s + a.blocked_s + b.blocked_s, 0.0);
        assert_eq!((l.counters.good(), l.counters.rejected()), (1, 0));
    }

    #[test]
    fn a_stopped_belt_and_a_held_product_are_told_apart() {
        let mut l = Line::new(&[2.0], End::Stop);
        l.stoppers.push(Stopper {
            x_m: 1.0,
            extended: true,
        });
        l.sections[0].speed_m_s = 0.5;
        l.try_spawn(0.2, 1.0, 1, 0.0).unwrap();
        for _ in 0..1000 {
            l.step(0.01);
        }
        assert_eq!(l.section_state(0), Some(SectionState::Blocked));
        l.sections[0].speed_m_s = 0.0;
        l.step(0.01);
        assert_eq!(l.section_state(0), Some(SectionState::Stopped));
        assert_eq!(l.section_state(1), None);
    }

    #[test]
    fn the_run_feedback_and_the_names_of_belts_and_sensors() {
        let mut el = FlowEl::new("line", Line::new(&[2.0, 2.0], End::Sink))
            .drive("%QX0.0", 0.5, 0.0, 0.0)
            .running_feedback("%IX1.0")
            .drive("%QX0.1", 0.5, 0.0, 0.0)
            .beam(1.0, "%IX0.0")
            .beam(3.0, "%IX0.1");
        let mut inp = IoImage::new();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        el.step(0.1, &out, &mut inp);
        assert!(inp.bool_at("%IX1.0"));
        out.set_bool("%QX0.0", false);
        el.step(0.1, &out, &mut inp);
        assert!(!inp.bool_at("%IX1.0"));
        let belts = el.belt_ids();
        assert_eq!(belts[0].motor, "-M11");
        assert_eq!(belts[1].contactor, "-Q12");
        assert_eq!(belts[1].relay, "-K12");
        assert_eq!(belts[0].feedback_address.as_deref(), Some("%IX1.0"));
        assert_eq!(belts[1].feedback_address, None);
        let sensors = el.sensor_ids();
        assert_eq!(
            (sensors[0].tag.as_str(), sensors[1].tag.as_str()),
            ("FLD-B1", "FLD-B2")
        );
        assert_eq!(sensors[1].address, "%IX0.1");
        assert_eq!(sensors[1].relay, "-K52");
    }
}
