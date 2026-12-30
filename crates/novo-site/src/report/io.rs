//! The I/O list and the network layout of the whole site.
//!
//! Every digital and analog channel of every controller and remote I/O station, with the address
//! it would get and what it is wired to, and every station on every bus with its station number.
//! Addresses follow the usual byte.bit layout of one controller image: a proposal to start from,
//! not an export of a controller project.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::cables::Schedule;
use super::{Ratings, csv_field, port_of, tag};
use crate::interface::{BusProtocol, BusRole, Direction, Domain, PortSpec, SignalForm};
use crate::model::{InstanceId, LinkKind, Site};

/// First address of the analog words, the usual start above the digital image.
const ANALOG_START: u32 = 64;

/// What a channel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    DigitalIn,
    DigitalOut,
    AnalogIn,
    AnalogOut,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Channel::DigitalIn => "DI",
            Channel::DigitalOut => "DO",
            Channel::AnalogIn => "AI",
            Channel::AnalogOut => "AO",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub station: InstanceId,
    pub station_tag: String,
    pub port: String,
    pub channel: Channel,
    /// `%I0.0`, `%Q1.3`, `%IW64`, `%QW66`.
    pub address: String,
    /// What the channel is wired to; `None` for a spare.
    pub wired_to: Option<(InstanceId, String)>,
    /// `=A-P1 Run command`, or empty for a spare.
    pub signal: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    pub master: bool,
    pub protocol: Option<BusProtocol>,
    /// Station number on its network, 0 for the master.
    pub number: u32,
    /// Proposed address for Ethernet protocols.
    pub ip: Option<String>,
    /// The station this one hangs on, with the cable length in metres when known.
    pub from: Option<(InstanceId, Option<f64>)>,
    /// The tag of the master of its network.
    pub network: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IoReport {
    pub points: Vec<Point>,
    pub stations: Vec<Station>,
    pub notes: Vec<String>,
}

impl IoReport {
    /// Channels wired and channels in total, per kind.
    pub fn totals(&self) -> BTreeMap<Channel, (usize, usize)> {
        let mut t: BTreeMap<Channel, (usize, usize)> = BTreeMap::new();
        for p in &self.points {
            let e = t.entry(p.channel).or_default();
            e.0 += usize::from(p.wired_to.is_some());
            e.1 += 1;
        }
        t
    }
}

fn ethernet(p: &BusProtocol) -> bool {
    matches!(
        p,
        BusProtocol::Profinet
            | BusProtocol::Ethercat
            | BusProtocol::EthernetIp
            | BusProtocol::ModbusTcp
    )
}

/// The bus ports of a machine: (protocol, role, most stations).
fn bus_of(
    site: &Site,
    ratings: &Ratings,
    id: InstanceId,
) -> Option<(BusProtocol, BusRole, Option<u32>)> {
    let inst = site.instances.get(&id)?;
    ratings
        .get(&inst.snapshot.module_id)?
        .ports
        .iter()
        .find_map(|p| match &p.spec {
            PortSpec::Bus(b) => Some((b.protocol.clone(), b.role, b.max_nodes)),
            _ => None,
        })
}

fn stations(
    site: &Site,
    ratings: &Ratings,
    cables: &Schedule,
    notes: &mut Vec<String>,
) -> Vec<Station> {
    let mut near: BTreeMap<InstanceId, Vec<(InstanceId, Option<f64>)>> = BTreeMap::new();
    for l in site.links.values().filter(|l| l.kind == LinkKind::Bus) {
        let length = cables
            .cables
            .iter()
            .find(|c| c.links.contains(&l.id))
            .and_then(|c| c.length_m);
        near.entry(l.from.instance)
            .or_default()
            .push((l.to.instance, length));
        near.entry(l.to.instance)
            .or_default()
            .push((l.from.instance, length));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut masters = 0;
    for inst in site.instances.values() {
        let Some((protocol, BusRole::Master, max)) = bus_of(site, ratings, inst.id) else {
            continue;
        };
        if !seen.insert(inst.id) {
            continue;
        }
        let network = tag(site, inst.id);
        masters += 1;
        let subnet = masters - 1;
        let mut number = 0;
        let mut queue = VecDeque::from([(inst.id, None)]);
        while let Some((id, from)) = queue.pop_front() {
            let name = site
                .instances
                .get(&id)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            out.push(Station {
                instance: id,
                tag: tag(site, id),
                name,
                master: number == 0,
                protocol: Some(protocol.clone()),
                number,
                ip: ethernet(&protocol).then(|| format!("192.168.{subnet}.{}", 10 + number)),
                from,
                network: network.clone(),
            });
            number += 1;
            for &(next, length) in near.get(&id).into_iter().flatten() {
                if seen.insert(next) {
                    queue.push_back((next, Some((id, length))));
                }
            }
        }
        if let Some(max) = max
            && number > max + 1
        {
            notes.push(format!(
                "{network} serves {} stations; its limit is {max}.",
                number - 1
            ));
        }
    }
    for inst in site.instances.values() {
        if bus_of(site, ratings, inst.id).is_some() && !seen.contains(&inst.id) {
            notes.push(format!(
                "{} has a bus port that no master reaches.",
                tag(site, inst.id)
            ));
        }
    }
    out
}

/// The address counters of one controller image.
#[derive(Default)]
struct Image {
    di: u32,
    d_o: u32,
    ai: u32,
    ao: u32,
}

impl Image {
    fn next(&mut self, c: Channel) -> String {
        let (n, text) = match c {
            Channel::DigitalIn => (&mut self.di, 'I'),
            Channel::DigitalOut => (&mut self.d_o, 'Q'),
            Channel::AnalogIn => (&mut self.ai, 'I'),
            Channel::AnalogOut => (&mut self.ao, 'Q'),
        };
        let at = *n;
        *n += 1;
        match c {
            Channel::DigitalIn | Channel::DigitalOut => format!("%{text}{}.{}", at / 8, at % 8),
            Channel::AnalogIn | Channel::AnalogOut => format!("%{text}W{}", ANALOG_START + 2 * at),
        }
    }

    /// A new station starts on a fresh byte.
    fn align(&mut self) {
        self.di = self.di.next_multiple_of(8);
        self.d_o = self.d_o.next_multiple_of(8);
    }
}

/// The I/O list and network layout of the site.
pub fn io_report(site: &Site, ratings: &Ratings, cables: &Schedule) -> IoReport {
    let mut notes = Vec::new();
    let stations = stations(site, ratings, cables, &mut notes);
    let controller = |id: InstanceId| {
        site.instances.get(&id).is_some_and(|i| {
            ratings.get(&i.snapshot.module_id).is_some_and(|d| {
                d.module.domain == Domain::Plc
                    && d.ports
                        .iter()
                        .any(|p| matches!(p.spec, PortSpec::Signal(_)))
            })
        })
    };
    // Stations of a network share the master's image, in station order; the rest have their own.
    let mut order: Vec<(String, InstanceId)> = stations
        .iter()
        .filter(|s| controller(s.instance))
        .map(|s| (s.network.clone(), s.instance))
        .collect();
    for i in site.instances.values() {
        if controller(i.id) && !order.iter().any(|(_, id)| *id == i.id) {
            order.push((tag(site, i.id), i.id));
        }
    }
    let mut images: BTreeMap<String, Image> = BTreeMap::new();
    let mut points = Vec::new();
    for (network, id) in order {
        let Some(inst) = site.instances.get(&id) else {
            continue;
        };
        let Some(d) = ratings.get(&inst.snapshot.module_id) else {
            continue;
        };
        let image = images.entry(network).or_default();
        image.align();
        for port in &d.ports {
            let PortSpec::Signal(s) = &port.spec else {
                continue;
            };
            let out = port.direction == Direction::Out;
            let channel = match (s.form, out) {
                (SignalForm::Digital, false) => Channel::DigitalIn,
                (SignalForm::Digital, true) => Channel::DigitalOut,
                (SignalForm::Analog, false) => Channel::AnalogIn,
                (SignalForm::Analog, true) => Channel::AnalogOut,
            };
            let name = port.id.as_str();
            let wired_to = site.links.values().find_map(|l| {
                if l.from.instance == id && l.from.port == name {
                    Some((l.to.instance, l.to.port.clone()))
                } else if l.to.instance == id && l.to.port == name {
                    Some((l.from.instance, l.from.port.clone()))
                } else {
                    None
                }
            });
            let signal = wired_to
                .as_ref()
                .map(|(other, p)| {
                    let what = site
                        .instances
                        .get(other)
                        .and_then(|i| port_of(ratings, i, p))
                        .map_or(p.as_str(), |p| p.name.as_str());
                    format!("{} {what}", tag(site, *other))
                })
                .unwrap_or_default();
            points.push(Point {
                station: id,
                station_tag: tag(site, id),
                port: name.to_string(),
                channel,
                address: image.next(channel),
                wired_to,
                signal,
            });
        }
    }
    IoReport {
        points,
        stations,
        notes,
    }
}

/// The I/O list as CSV.
pub fn io_csv(r: &IoReport) -> String {
    let mut out = String::from("station,channel,type,address,signal\n");
    for p in &r.points {
        let signal = if p.wired_to.is_some() {
            p.signal.as_str()
        } else {
            "spare"
        };
        let row = [
            &p.station_tag,
            &p.port,
            p.channel.label(),
            &p.address,
            signal,
        ];
        out.push_str(&row.map(csv_field).join(","));
        out.push('\n');
    }
    out
}

/// The network layout as CSV.
pub fn network_csv(r: &IoReport) -> String {
    let mut out = String::from("network,station,tag,name,protocol,ip,connected_to,cable_m\n");
    for s in &r.stations {
        let from = s
            .from
            .and_then(|(id, _)| r.stations.iter().find(|x| x.instance == id))
            .map(|x| x.tag.clone())
            .unwrap_or_default();
        let length = s
            .from
            .and_then(|(_, m)| m)
            .map(|m| format!("{m:.1}"))
            .unwrap_or_default();
        let row = [
            s.network.clone(),
            s.number.to_string(),
            s.tag.clone(),
            s.name.clone(),
            s.protocol
                .as_ref()
                .map(|p| format!("{p:?}"))
                .unwrap_or_default(),
            s.ip.clone().unwrap_or_default(),
            from,
            length,
        ];
        out.push_str(&row.map(|f| csv_field(&f)).join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanData;
    use crate::report::cables::schedule;
    use crate::report::load::load_balance;
    use crate::report::testing::{add, connect, ratings};

    fn report(site: &Site) -> IoReport {
        let r = ratings();
        let balance = load_balance(site, &r);
        io_report(
            site,
            &r,
            &schedule(site, &PlanData::default(), &r, &balance),
        )
    }

    #[test]
    fn a_remote_station_continues_the_masters_image_on_a_fresh_byte() {
        let mut site = Site::new("io");
        let plc = add(&mut site, "core.plc", "PLC", 0.0);
        let rio = add(&mut site, "core.remote-io", "RIO", 3000.0);
        let pump = add(&mut site, "core.pump", "P1", 6000.0);
        connect(&mut site, plc, "net", rio, "net");
        connect(&mut site, plc, "do0", pump, "run_cmd");
        let r = report(&site);
        let first = |s: InstanceId, c: Channel| {
            r.points
                .iter()
                .find(|p| p.station == s && p.channel == c)
                .map(|p| p.address.clone())
        };
        assert_eq!(first(plc, Channel::DigitalIn).as_deref(), Some("%I0.0"));
        assert_eq!(first(rio, Channel::DigitalIn).as_deref(), Some("%I1.0"));
        assert_eq!(first(plc, Channel::AnalogIn).as_deref(), Some("%IW64"));
        let q0 = r
            .points
            .iter()
            .find(|p| p.station == plc && p.port == "do0");
        let q0 = q0.expect("do0");
        assert_eq!(q0.address, "%Q0.0");
        assert!(q0.signal.starts_with("-P1 "), "{}", q0.signal);
        assert_eq!(r.stations.len(), 2);
        assert_eq!(r.stations[0].ip.as_deref(), Some("192.168.0.10"));
        assert_eq!(r.stations[1].number, 1);
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        assert!(io_csv(&r).contains("spare"));
        assert_eq!(network_csv(&r).lines().count(), 3);
    }

    #[test]
    fn a_station_no_master_reaches_is_reported() {
        let mut site = Site::new("io");
        add(&mut site, "core.remote-io", "RIO", 0.0);
        let r = report(&site);
        assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
        assert!(!r.points.is_empty(), "its channels are still listed");
    }
}
