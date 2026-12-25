//! What a drawing reports to the people beside the machine: its alarm lamps, horns and trip contacts,
//! with the devices that set each of them off ([`alarm_points`]), and the log of when they came, went
//! and were seen while the live view runs ([`AlarmLog`]).
//!
//! The devices behind an alarm are read from the circuit: every contact between the lamp and its
//! supply, and for the contact of a relay those before its coil. So the list is right for a drawing
//! made by hand as well as for a generated one, and nobody has to type it.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{DeviceId, Endpoint, NetId, Netlist, Project, SymbolId, SymbolInstance};
use novo_sim::{PoleState, is_coil, is_lamp, lamp_color};

/// How serious a signal is, by its colour or kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A red lamp or a horn: something stopped or has to stop.
    Alarm,
    /// The trip contact of a motor breaker or overload relay.
    Trip,
    /// A yellow or amber lamp: something wants attention.
    Warning,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Alarm => "Alarm",
            Class::Trip => "Trip",
            Class::Warning => "Warning",
        }
    }
}

/// A device that sets an alarm off.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cause {
    pub tag: String,
    pub text: String,
    /// Its contact is closed at rest, so a broken wire sets it off too.
    pub break_contact: bool,
}

/// One thing the drawing reports.
#[derive(Debug, Clone, PartialEq)]
pub struct AlarmPoint {
    pub device: DeviceId,
    /// The lamp, or the trip contact.
    pub symbol: SymbolId,
    pub tag: String,
    pub text: String,
    pub class: Class,
    pub causes: Vec<Cause>,
    /// Relays between the causes and the lamp.
    pub through: Vec<String>,
}

fn path(symbol: &SymbolInstance) -> &str {
    let id = symbol.symbol.0.as_str();
    id.split_once('/').map_or(id, |(_, rest)| rest)
}

fn class_of(project: &Project, symbol: &SymbolInstance) -> Option<Class> {
    if is_lamp(symbol) {
        return match lamp_color(project, symbol)?.as_str() {
            "red" => Some(Class::Alarm),
            "amber" | "yellow" | "orange" => Some(Class::Warning),
            _ => None,
        };
    }
    match path(symbol) {
        "signalling/horn" | "signalling/bell" | "signalling/buzzer" | "signalling/beacon" => {
            Some(Class::Alarm)
        }
        "contacts/thermal_no" => Some(Class::Trip),
        _ => None,
    }
}

/// The circuit seen from a net: which contacts lead away from it and what defines it.
struct Paths<'a> {
    project: &'a Project,
    netlist: &'a Netlist,
    rest: PoleState,
    /// Contact groups at a net: the symbol, its group and the net on the other side.
    contacts: BTreeMap<NetId, Vec<(SymbolId, usize, NetId)>>,
}

impl<'a> Paths<'a> {
    fn new(project: &'a Project, netlist: &'a Netlist) -> Paths<'a> {
        let mut contacts: BTreeMap<NetId, Vec<(SymbolId, usize, NetId)>> = BTreeMap::new();
        for s in project.symbols() {
            for (g, group) in s.pass_through.iter().enumerate() {
                let nets: Vec<NetId> = group
                    .iter()
                    .filter_map(|p| netlist.net_of(Endpoint::pin(s.id, *p)))
                    .collect();
                for a in &nets {
                    for b in nets.iter().filter(|b| *b != a) {
                        contacts.entry(*a).or_default().push((s.id, g, *b));
                    }
                }
            }
        }
        Paths {
            project,
            netlist,
            rest: novo_sim::rest_state(project),
            contacts,
        }
    }

    /// Whether a source feeds this net: the search ends there.
    fn is_supply(&self, net: NetId) -> bool {
        !self.netlist.net(net).defined.is_empty()
    }

    /// The contacts between a load and its supply, on either side of it: those on a way from the
    /// load to a supply, and not those of another load that hangs on the same line.
    fn contacts_before(&self, load: &SymbolInstance) -> BTreeSet<(SymbolId, usize)> {
        let starts: Vec<NetId> = (0..load.pins.len())
            .filter_map(|p| self.netlist.net_of(Endpoint::pin(load.id, p as u16)))
            .filter(|n| !self.is_supply(*n))
            .collect();
        // Every contact that can be reached, with the nets on both sides.
        let mut edges: Vec<((SymbolId, usize), NetId, NetId)> = Vec::new();
        let (reached, _) = self.reach(&starts, None);
        for net in &reached {
            for (symbol, group, other) in self.contacts.get(net).into_iter().flatten() {
                edges.push(((*symbol, *group), *net, *other));
            }
        }
        // A part that hangs on one net is cut off from both the load and the supply without it.
        let mut found: BTreeSet<(SymbolId, usize)> = edges.iter().map(|e| e.0).collect();
        for cut in reached.iter().filter(|n| !starts.contains(n)) {
            let (mut held, supplied) = self.reach(&starts, Some(*cut));
            // From the supplies back: what they still reach is not cut off.
            let mut back: Vec<NetId> = edges
                .iter()
                .filter(|(_, a, b)| self.is_supply(*b) && a != cut)
                .map(|(_, a, _)| *a)
                .collect();
            back.extend(supplied);
            held.extend(self.reach(&back, Some(*cut)).0);
            let kept = |n: &NetId| n == cut || held.contains(n) || self.is_supply(*n);
            for (contact, a, b) in &edges {
                if !(kept(a) && kept(b)) {
                    found.remove(contact);
                }
            }
        }
        found
    }

    /// The nets that closed contacts could join to these without passing a supply or `cut`, and
    /// the last nets before a supply.
    fn reach(&self, from: &[NetId], cut: Option<NetId>) -> (BTreeSet<NetId>, Vec<NetId>) {
        let mut open = from.to_vec();
        let mut seen: BTreeSet<NetId> = from.iter().copied().collect();
        let mut last = Vec::new();
        while let Some(net) = open.pop() {
            for (_, _, other) in self.contacts.get(&net).into_iter().flatten() {
                if self.is_supply(*other) {
                    last.push(net);
                } else if Some(*other) != cut && seen.insert(*other) {
                    open.push(*other);
                }
            }
        }
        (seen, last)
    }

    /// Follows the contacts before `load`; a relay's contact leads on to what is before its coil.
    fn trace(
        &self,
        load: &SymbolInstance,
        relays: &mut BTreeSet<DeviceId>,
        causes: &mut BTreeSet<Cause>,
    ) {
        for (symbol, group) in self.contacts_before(load) {
            let Some(contact) = self.project.symbol(symbol) else {
                continue;
            };
            let Some(device) = contact.device().and_then(|d| self.project.device(d)) else {
                continue;
            };
            let coils: Vec<_> = self
                .project
                .symbols_of_device(device.id)
                .into_iter()
                .filter(|s| is_coil(s))
                .collect();
            if coils.is_empty() {
                causes.insert(Cause {
                    tag: device.tag.to_string(),
                    text: device.description.clone(),
                    break_contact: self.rest.is_closed(symbol, group),
                });
            } else if relays.insert(device.id) {
                for coil in coils {
                    self.trace(coil, relays, causes);
                }
            }
        }
    }
}

/// Everything the drawing reports, the serious ones first and then by tag.
pub fn alarm_points(project: &Project) -> Vec<AlarmPoint> {
    let netlist = project.netlist();
    let paths = Paths::new(project, &netlist);
    let mut out: Vec<AlarmPoint> = Vec::new();
    for symbol in project.symbols() {
        let Some(class) = class_of(project, symbol) else {
            continue;
        };
        let Some(device) = symbol.device().and_then(|d| project.device(d)) else {
            continue;
        };
        if out.iter().any(|p| p.device == device.id) {
            continue;
        }
        let (mut relays, mut causes) = (BTreeSet::new(), BTreeSet::new());
        if class != Class::Trip {
            paths.trace(symbol, &mut relays, &mut causes);
        }
        let mut through: Vec<String> = relays
            .iter()
            .filter_map(|d| project.device(*d))
            .map(|d| d.tag.to_string())
            .collect();
        through.sort();
        out.push(AlarmPoint {
            device: device.id,
            symbol: symbol.id,
            tag: device.tag.to_string(),
            text: device.description.clone(),
            class,
            causes: causes.into_iter().collect(),
            through,
        });
    }
    out.sort_by(|a, b| (a.class, &a.tag).cmp(&(b.class, &b.tag)));
    out
}

/// One coming and going of an alarm.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub symbol: SymbolId,
    pub tag: String,
    pub text: String,
    pub class: Class,
    /// Seconds since the log began.
    pub came_s: f64,
    pub went_s: Option<f64>,
    pub seen_s: Option<f64>,
    /// It came while no other one stood: the one to look at first.
    pub first: bool,
    /// How often it came: more than once for a flashing lamp or a contact that chatters.
    pub times: u32,
}

impl Entry {
    pub fn stands(&self) -> bool {
        self.went_s.is_none()
    }
}

/// The log keeps this many entries; the oldest that went and were seen go first.
const KEPT: usize = 500;
/// An alarm that comes back this soon is the same one, so a flashing lamp is one line, seconds.
const SAME_WITHIN_S: f64 = 3.0;

/// The alarms of a running plant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlarmLog {
    now_s: f64,
    entries: Vec<Entry>,
}

impl AlarmLog {
    /// Seconds since the log began.
    pub fn now_s(&self) -> f64 {
        self.now_s
    }

    /// The entries, the newest last.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Alarms that stand, and those not seen yet.
    pub fn counts(&self) -> (usize, usize) {
        let stands = self.entries.iter().filter(|e| e.stands()).count();
        let unseen = self.entries.iter().filter(|e| e.seen_s.is_none()).count();
        (stands, unseen)
    }

    /// Lets `dt_s` pass and takes over which points are on. A warning does not make a later alarm
    /// a consequence: only alarms and trips count for which came first.
    pub fn step(&mut self, dt_s: f64, points: &[AlarmPoint], on: impl Fn(&AlarmPoint) -> bool) {
        self.now_s += dt_s.max(0.0);
        let now = self.now_s;
        let serious = |c: Class| c != Class::Warning;
        let stood = self.entries.iter().any(|e| e.stands() && serious(e.class));
        // Of those that come in one step, the cause is before its consequence: a trip before the
        // lamp it lights.
        let mut taken = stood;
        let mut new: Vec<&AlarmPoint> = Vec::new();
        for p in points {
            let last = self.entries.iter_mut().rev().find(|e| e.symbol == p.symbol);
            match (on(p), last) {
                (true, Some(entry)) => match entry.went_s {
                    Some(went) if now - went < SAME_WITHIN_S => {
                        entry.went_s = None;
                        entry.times += 1;
                    }
                    Some(_) => new.push(p),
                    None => {}
                },
                (true, None) => new.push(p),
                (false, Some(entry)) if entry.went_s.is_none() => entry.went_s = Some(now),
                _ => {}
            }
        }
        new.sort_by_key(|p| p.class != Class::Trip);
        for p in new {
            let first = serious(p.class) && !taken;
            taken |= serious(p.class);
            self.entries.push(Entry {
                symbol: p.symbol,
                tag: p.tag.clone(),
                text: p.text.clone(),
                class: p.class,
                came_s: now,
                went_s: None,
                seen_s: None,
                first,
                times: 1,
            });
        }
        // A point that left the drawing cannot stand any more.
        for e in self.entries.iter_mut().filter(|e| e.went_s.is_none()) {
            if points.iter().all(|p| p.symbol != e.symbol) {
                e.went_s = Some(now);
            }
        }
        while self.entries.len() > KEPT {
            let old = self
                .entries
                .iter()
                .position(|e| !e.stands() && e.seen_s.is_some())
                .unwrap_or(0);
            self.entries.remove(old);
        }
    }

    /// The person has seen everything there is.
    pub fn see_all(&mut self) {
        for e in &mut self.entries {
            e.seen_s.get_or_insert(self.now_s);
        }
    }

    /// Forgets what is over and seen.
    pub fn clear_past(&mut self) {
        self.entries.retain(|e| e.stands() || e.seen_s.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(symbol: u64, class: Class) -> AlarmPoint {
        AlarmPoint {
            device: DeviceId::from(symbol),
            symbol: SymbolId::from(symbol),
            tag: format!("-H{symbol}"),
            text: String::new(),
            class,
            causes: Vec::new(),
            through: Vec::new(),
        }
    }

    #[test]
    fn the_log_says_what_came_first_and_what_nobody_saw() {
        let points = [
            point(1, Class::Alarm),
            point(2, Class::Trip),
            point(3, Class::Warning),
        ];
        let id = |p: &AlarmPoint| p.symbol.raw();
        let mut log = AlarmLog::default();
        log.step(1.0, &points, |p| id(p) == 3);
        // The trip and the lamp it lights come in one step: the trip is the first.
        log.step(1.0, &points, |_| true);
        let firsts: Vec<_> = log.entries().iter().filter(|e| e.first).collect();
        assert_eq!(firsts.len(), 1);
        assert_eq!((firsts[0].tag.as_str(), firsts[0].came_s), ("-H2", 2.0));
        assert_eq!(log.counts(), (3, 3));
        log.see_all();
        log.step(1.0, &points, |p| id(p) == 1);
        assert_eq!(log.counts(), (1, 0));
        // Coming again later is a new entry, and it is no first one while another still stands.
        log.step(10.0, &points, |p| id(p) != 3);
        let last = log.entries().last().unwrap();
        assert_eq!(
            (last.tag.as_str(), last.first, last.came_s),
            ("-H2", false, 13.0)
        );
        log.clear_past();
        assert_eq!(log.entries().len(), 2);
        // A lamp that was deleted does not stand for ever.
        log.step(1.0, &points[1..], |_| true);
        assert!(log.entries().iter().all(|e| e.tag != "-H1" || !e.stands()));
    }

    #[test]
    fn the_log_keeps_to_its_size() {
        let points = [point(1, Class::Alarm)];
        let mut log = AlarmLog::default();
        for i in 0..2000 {
            log.step(5.0, &points, |_| i % 2 == 0);
        }
        assert_eq!(log.entries().len(), KEPT);
        assert_eq!(log.entries().last().unwrap().came_s, 9995.0);
    }

    #[test]
    fn a_flashing_lamp_is_one_line() {
        let points = [point(1, Class::Warning)];
        let mut log = AlarmLog::default();
        for i in 0..20 {
            log.step(0.5, &points, |_| i % 2 == 0);
        }
        assert_eq!(log.entries().len(), 1);
        assert_eq!(log.entries()[0].times, 10);
    }
}
