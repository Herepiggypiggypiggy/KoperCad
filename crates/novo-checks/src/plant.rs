//! The plant a project is drawn for: its voltage networks, frequency,
//! earthing system, hazardous-area zone, the protection class its field
//! devices need, and how far each device sits from its supply.
//!
//! One project often holds several voltages: a 3.3 kV feed, a 1 kV drive
//! side, 440 V at 60 Hz on a ship, 24 V control, or a 12 V battery system.
//! The project's own `supply.voltage_v` stays the main network. Further
//! networks are named in one project property and a device says which one it
//! sits on. Nothing is guessed: a device that names no network uses the
//! voltages of the potentials it is wired to, and a check with no data says
//! nothing (the sizing check says so out loud).
//!
//! | Key | On | Meaning |
//! | --- | --- | --- |
//! | `plant.networks` | project | one network per line: `name; volts; hertz; phases` (hertz `DC` or `0` for direct current) |
//! | `plant.earthing` | project | `TN-S`, `TN-C-S`, `TN-C`, `TT` or `IT` |
//! | `plant.zone` | project | highest hazardous-area zone on site: `0`, `1`, `2`, `20`, `21` or `22` |
//! | `plant.ip_min` | project | smallest IP code the field devices need, e.g. `IP54` |
//! | `supply.voltage_v`, `machine.frequency_hz`, `machine.phases`, `machine.ambient_c` | project | the main network and the ambient temperature, as before |
//! | `network` | device | the name of its network |
//! | `distance_m` | device | cable distance from its supply panel, m (a remote pump house) |
//! | `zone` | device | hazardous-area zone the device sits in |
//! | `ip_required` | device | the IP code its place needs (else `plant.ip_min` for devices with a distance) |
//! | `rated_voltage_v`, `frequency_hz`, `phases` | part | what the part is made for |
//! | `ex_marking` | part | its ATEX/IECEx marking |
//! | `ip_rating` | part | its IP code |
//!
//! The checks end in one [`ProblemKind::PlantData`]; the numbers behind a
//! remote run are in [`remote_runs`].

use std::collections::BTreeSet;

use novo_core::{AnyId, DeviceId, Endpoint, Netlist, PotentialKind, Project, SymbolRole, Wire};

use crate::calc::drop::{Run, Supply};
use crate::calc_checks::{
    LOAD_CURRENT_A, device_number, device_text, number, supply_voltage, text, wire_insulation,
    wire_section,
};
use crate::standards::keys;
use crate::{Context, Problem, ProblemKind, Severity};

pub const NETWORKS: &str = "plant.networks";
pub const EARTHING: &str = "plant.earthing";
pub const ZONE: &str = "plant.zone";
pub const IP_MIN: &str = "plant.ip_min";
pub const DEVICE_NETWORK: &str = "network";
pub const DEVICE_DISTANCE_M: &str = "distance_m";
pub const DEVICE_ZONE: &str = "zone";
pub const DEVICE_IP_REQUIRED: &str = "ip_required";
const PART_RATED_VOLTAGE_V: &str = "rated_voltage_v";
const PART_FREQUENCY_HZ: &str = "frequency_hz";
const PART_PHASES: &str = "phases";

/// Earthing systems of IEC 60364-1.
pub const EARTHING_SYSTEMS: [&str; 5] = ["TN-S", "TN-C-S", "TN-C", "TT", "IT"];
/// Zones of IEC 60079-10-1 (gas) and -10-2 (dust).
pub const ZONES: [&str; 6] = ["0", "1", "2", "20", "21", "22"];

/// One voltage network of the plant.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub name: String,
    pub volts: f64,
    /// Hertz; 0 for direct current.
    pub hertz: f64,
    /// Conductors that carry current: 3 for a three-phase AC network, 1 for
    /// single-phase AC or a two-wire DC network.
    pub phases: u8,
    /// Whether the project states it (the main network may be the 400 V,
    /// 50 Hz, 3-phase default).
    pub stated: bool,
}

impl Network {
    pub fn is_dc(&self) -> bool {
        self.hertz == 0.0
    }

    /// `440 V 60 Hz 3~`, `12 V DC`.
    pub fn describe(&self) -> String {
        let volts = if self.volts >= 1000.0 && self.volts.fract() == 0.0 {
            format!("{} kV", self.volts / 1000.0)
        } else {
            format!("{} V", self.volts)
        };
        if self.is_dc() {
            format!("{volts} DC")
        } else {
            format!(
                "{volts} {} Hz {}",
                self.hertz,
                if self.phases == 3 { "3~" } else { "1~" }
            )
        }
    }
}

/// The lines of `plant.networks`, and what is wrong with each line that is
/// not one.
pub fn parse_networks(text: &str) -> (Vec<Network>, Vec<String>) {
    let mut networks = Vec::new();
    let mut errors = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split([';', '|']).map(str::trim).collect();
        let number = |s: &str| s.replace(',', ".").parse::<f64>().ok();
        let name = parts.first().copied().unwrap_or_default();
        let volts = parts.get(1).and_then(|s| number(s));
        let hertz = match parts.get(2) {
            None => Some(50.0),
            Some(s) if s.eq_ignore_ascii_case("dc") => Some(0.0),
            Some(s) => number(s),
        };
        let dc = hertz == Some(0.0);
        let phases = match parts.get(3) {
            None => Some(if dc { 1 } else { 3 }),
            Some(s) => s.trim_end_matches('~').parse::<u8>().ok(),
        };
        match (volts, hertz, phases) {
            (Some(v), Some(h), Some(p))
                if !name.is_empty() && v > 0.0 && h >= 0.0 && (p == 1 || p == 3) =>
            {
                if networks.iter().any(|n: &Network| n.name == name) {
                    errors.push(format!("network \"{name}\" is listed twice"));
                } else {
                    networks.push(Network {
                        name: name.to_owned(),
                        volts: v,
                        hertz: h,
                        phases: p,
                        stated: true,
                    });
                }
            }
            _ => errors.push(format!(
                "\"{line}\" is not a network: write name; volts; hertz (or DC); phases (1 or 3)"
            )),
        }
    }
    (networks, errors)
}

/// The project's main network: `supply.voltage_v` (else the machine's rated
/// voltage, else 400 V), `machine.frequency_hz` (50) and `machine.phases` (3).
pub fn main_network(project: &Project) -> Network {
    let props = &project.info().properties;
    let stated_v = number(props, crate::calc_checks::SUPPLY_VOLTAGE_V)
        .or_else(|| number(props, keys::RATED_VOLTAGE_V))
        .filter(|v| *v > 0.0);
    let hertz = number(props, keys::FREQUENCY_HZ).filter(|h| *h >= 0.0);
    let phases = number(props, keys::PHASES).map(|p| p as i64);
    Network {
        name: "Main".to_owned(),
        volts: stated_v.unwrap_or_else(|| supply_voltage(project)),
        hertz: hertz.unwrap_or(50.0),
        phases: match phases {
            Some(1) => 1,
            _ => 3,
        },
        stated: stated_v.is_some() || hertz.is_some() || phases.is_some(),
    }
}

/// The main network, then the named ones.
pub fn networks(project: &Project) -> Vec<Network> {
    let mut all = vec![main_network(project)];
    if let Some(text) = text(&project.info().properties, NETWORKS) {
        all.extend(parse_networks(text).0);
    }
    all
}

/// How a device's network was found.
#[derive(Debug, Clone, PartialEq)]
pub enum NetworkOf {
    /// The device names it.
    Named(Network),
    /// The device names one the project does not define.
    Unknown(String),
    /// The device names none.
    None,
}

pub fn network_of(project: &Project, device: DeviceId) -> NetworkOf {
    let Some(name) = device_text(project, device, DEVICE_NETWORK)
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
    else {
        return NetworkOf::None;
    };
    match networks(project)
        .into_iter()
        .find(|n| n.name.eq_ignore_ascii_case(&name))
    {
        Some(n) => NetworkOf::Named(n),
        None => NetworkOf::Unknown(name),
    }
}

/// The distance a device states from its supply, m.
pub fn device_distance_m(project: &Project, device: DeviceId) -> Option<f64> {
    device_number(project, device, DEVICE_DISTANCE_M).filter(|d| d.is_finite() && *d > 0.0)
}

/// The device a wire end sits on.
pub fn endpoint_device(project: &Project, end: Endpoint) -> Option<DeviceId> {
    let Endpoint::Pin { symbol, .. } = end else {
        return None;
    };
    match project.symbol(symbol)?.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

/// The longest stated distance of the devices at the two ends of a wire, m:
/// a wire to a pump house 400 m away is 400 m long however close the symbols
/// are on the page.
pub fn wire_distance_m(project: &Project, wire: &Wire) -> Option<f64> {
    [wire.from, wire.to]
        .into_iter()
        .filter_map(|e| endpoint_device(project, e))
        .filter_map(|d| device_distance_m(project, d))
        .max_by(f64::total_cmp)
}

/// Parses `IP54`, `ip 65` or `IP66/IP67` into the first digit and second
/// digit of the lowest code named.
pub fn parse_ip(text: &str) -> Option<(u8, u8)> {
    let text = text.trim();
    let first = text.split(['/', ',']).find(|s| !s.trim().is_empty())?;
    let digits: String = first
        .trim_start_matches(|c: char| c.eq_ignore_ascii_case(&'i') || c.eq_ignore_ascii_case(&'p'))
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let mut d = digits.chars().filter_map(|c| c.to_digit(10));
    Some((d.next()? as u8, d.next()? as u8))
}

fn frequencies(text_value: &str) -> Vec<f64> {
    text_value
        .split(['/', ',', ' '])
        .filter_map(|s| s.trim().replace(',', ".").parse::<f64>().ok())
        .collect()
}

fn device_frequencies(project: &Project, device: DeviceId) -> Vec<f64> {
    if let Some(f) = device_number(project, device, PART_FREQUENCY_HZ) {
        return vec![f];
    }
    device_text(project, device, PART_FREQUENCY_HZ)
        .map(|t| frequencies(&t))
        .unwrap_or_default()
}

fn marks(cx: &Context<'_>, device: DeviceId) -> Vec<AnyId> {
    let at: Vec<AnyId> = cx
        .by_device
        .get(&device)
        .map(|s| s.iter().map(|s| AnyId::Symbol(s.id)).collect())
        .unwrap_or_default();
    if at.is_empty() {
        vec![AnyId::Device(device)]
    } else {
        at
    }
}

fn problem(severity: Severity, at: Vec<AnyId>, message: String) -> Problem {
    let mut p = Problem::new(ProblemKind::PlantData, at, message);
    p.severity = severity;
    p
}

/// The nominal voltages a device is wired to: its stated network, else the
/// alternating-current line potentials of its nets, and whether it is also
/// wired to a neutral (so a phase-to-neutral part is right).
fn supplied_at(
    cx: &Context<'_>,
    netlist: &Netlist,
    device: DeviceId,
) -> (Vec<(String, f64)>, bool) {
    let project = cx.project;
    if let NetworkOf::Named(n) = network_of(project, device) {
        return (vec![(n.describe(), n.volts)], n.phases == 3);
    }
    let mut volts: Vec<f64> = Vec::new();
    let mut neutral = false;
    for symbol in cx.by_device.get(&device).into_iter().flatten() {
        for index in 0..symbol.pins.len() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            let Some(net) = netlist.net_of(Endpoint::pin(symbol.id, index)) else {
                continue;
            };
            let Some(p) = netlist
                .net(net)
                .potential()
                .and_then(|p| project.potential(p))
            else {
                continue;
            };
            match p.kind {
                PotentialKind::Neutral => neutral = true,
                PotentialKind::Line => {
                    if let Some(v) = p.voltage.filter(|v| *v > 0.0)
                        && !volts.contains(&v)
                    {
                        volts.push(v);
                    }
                }
                _ => {}
            }
        }
    }
    volts.sort_by(f64::total_cmp);
    (
        volts.into_iter().map(|v| (format!("{v} V"), v)).collect(),
        neutral,
    )
}

/// Why a motor's stated power deserves a second look. `power_w` is the watts field of
/// earlier versions: below 1 kW it may have been typed as kW. Above 1000 kW the value was
/// most likely typed in watts.
fn doubtful_power(props: &novo_core::Properties) -> Option<String> {
    let kw = novo_util::power::stated_kw(|key| number(props, key))?;
    let old_watts = number(props, "power_w").filter(|w| *w > 0.0 && *w < 1000.0);
    if let Some(w) = old_watts {
        return Some(format!(
            "power stored as {w} W (the old watts field) is read as {kw} kW; check it and type it again in Power (kW)"
        ));
    }
    (kw > 1000.0).then(|| format!("power is {kw} kW; check the unit, Power is in kW"))
}

/// The checks of the plant data: networks, parts against their supply,
/// frequency, hazardous areas, protection class and missing load data.
pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let props = &project.info().properties;

    if let Some(t) = text(props, NETWORKS) {
        for why in parse_networks(t).1 {
            out.push(problem(
                Severity::Warning,
                Vec::new(),
                format!("Plant networks: {why}"),
            ));
        }
    }
    if let Some(e) = text(props, EARTHING)
        && !EARTHING_SYSTEMS.iter().any(|s| s.eq_ignore_ascii_case(e))
    {
        out.push(problem(
            Severity::Warning,
            Vec::new(),
            format!("Earthing system \"{e}\" is not TN-S, TN-C-S, TN-C, TT or IT"),
        ));
    }

    let site_zone = text(props, ZONE).map(str::to_owned);
    let mut zoned = false;
    let ip_min = text(props, IP_MIN).and_then(parse_ip);

    for device in project.devices() {
        if !cx.by_device.contains_key(&device.id) {
            continue;
        }
        let at = || marks(cx, device.id);
        let tag = &device.tag;

        if let NetworkOf::Unknown(name) = network_of(project, device.id) {
            out.push(problem(
                Severity::Warning,
                at(),
                format!("{tag}: network \"{name}\" is not defined in the plant networks"),
            ));
        }

        // The part against the voltage, frequency and phases it is wired to.
        let (supplied, neutral) = supplied_at(cx, netlist, device.id);
        if let Some(rated) = device_number(project, device.id, PART_RATED_VOLTAGE_V) {
            for (what, volts) in &supplied {
                let phase_ok = neutral && (rated - volts / 3f64.sqrt()).abs() <= 0.1 * rated;
                if rated < volts * 0.9 && !phase_ok {
                    out.push(problem(
                        Severity::Error,
                        at(),
                        format!(
                            "{tag}: the part is made for {rated} V but it is on {what}; it is not rated for the supply"
                        ),
                    ));
                }
            }
        }
        let net = match network_of(project, device.id) {
            NetworkOf::Named(n) => Some(n),
            _ => None,
        };
        if let Some(net) = net {
            if let Some(phases) = device_number(project, device.id, PART_PHASES)
                && phases as u8 == 3
                && net.phases == 1
            {
                out.push(problem(
                    Severity::Error,
                    at(),
                    format!("{tag}: a three-phase part on {}", net.describe()),
                ));
            }
            let freqs = device_frequencies(project, device.id);
            if !freqs.is_empty() {
                let fits = freqs.iter().any(|f| (*f - net.hertz).abs() < 0.5);
                if !fits {
                    let list: Vec<String> = freqs
                        .iter()
                        .map(|f| {
                            if *f == 0.0 {
                                "DC".to_owned()
                            } else {
                                format!("{f} Hz")
                            }
                        })
                        .collect();
                    out.push(problem(
                        Severity::Warning,
                        at(),
                        format!(
                            "{tag}: the part is made for {} but it is on {}",
                            list.join(" / "),
                            net.describe()
                        ),
                    ));
                }
            }
        }

        // Hazardous area.
        if let Some(zone) = text(&device.properties, DEVICE_ZONE).filter(|z| !z.is_empty()) {
            zoned = true;
            let marked =
                device_text(project, device.id, "ex_marking").is_some_and(|m| !m.trim().is_empty());
            if !marked && !zone.eq_ignore_ascii_case("safe") {
                out.push(problem(
                    Severity::Warning,
                    at(),
                    format!("{tag}: in zone {zone} but no Ex marking is stated on its part"),
                ));
            }
        }

        // Protection class of a place.
        let required = text(&device.properties, DEVICE_IP_REQUIRED)
            .and_then(parse_ip)
            .or_else(|| device_distance_m(project, device.id).and(ip_min));
        if let (Some((r1, r2)), Some(have)) = (
            required,
            device_text(project, device.id, "ip_rating").and_then(|t| parse_ip(&t)),
        ) && (have.0 < r1 || have.1 < r2)
        {
            out.push(problem(
                Severity::Warning,
                at(),
                format!(
                    "{tag}: the part is IP{}{} but its place needs IP{r1}{r2}",
                    have.0, have.1
                ),
            ));
        }

        // A cable shorter than the distance the device states.
        if let Some(distance) = device_distance_m(project, device.id) {
            let short = project
                .wires()
                .filter(|w| {
                    [w.from, w.to]
                        .into_iter()
                        .any(|e| endpoint_device(project, e) == Some(device.id))
                })
                .filter_map(|w| project.core_of_wire(w.id))
                .filter_map(|(cable, _)| project.cable(cable))
                .find(|c| c.length_m.is_some_and(|l| l > 0.0 && l < 0.9 * distance));
            if let Some(cable) = short {
                out.push(problem(
                    Severity::Warning,
                    at(),
                    format!(
                        "{tag}: sits {distance} m away but cable {} states {} m",
                        cable.tag,
                        cable.length_m.unwrap_or_default()
                    ),
                ));
            }
        }

        // A motor power whose unit looks wrong. The unit comes from the field it was
        // saved in, never from its size.
        if tag.letter_code().starts_with('M')
            && let Some(doubt) = doubtful_power(&device.properties)
        {
            out.push(problem(Severity::Warning, at(), format!("{tag}: {doubt}")));
        }

        // A remote load without its current cannot be sized.
        let letter = tag.letter_code();
        if matches!(letter, "M" | "E" | "R")
            && device_distance_m(project, device.id).is_some()
            && crate::calc_checks::rating_a(project, device.id).is_none()
            && ["flc_a", "load_current_a", "power_kw"]
                .iter()
                .all(|k| device_number(project, device.id, k).is_none())
        {
            out.push(problem(
                Severity::Info,
                at(),
                format!(
                    "{tag}: no current or power is stated, so its cable cannot be sized or its voltage drop calculated; type its Full-load current, Rated current or Power in the Inspector"
                ),
            ));
        }
    }

    if let Some(zone) = site_zone
        && !zoned
    {
        out.push(problem(
            Severity::Info,
            Vec::new(),
            format!(
                "The plant has zone {zone} but no device says it sits in one: give those devices a zone"
            ),
        ));
    }
}

/// One remote run: a device with a stated distance and what the cable to it
/// drops.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteRun {
    pub device: DeviceId,
    pub tag: String,
    pub network: String,
    pub distance_m: f64,
    /// The section of the first wire to the device that has one, mm².
    pub section_mm2: Option<f64>,
    /// Current and where it comes from.
    pub current_a: Option<(f64, &'static str)>,
    pub drop_percent: Option<f64>,
    pub limit_percent: f64,
    /// What is missing, or empty.
    pub missing: Vec<&'static str>,
}

/// The voltage drop to every device with a stated distance. The figure is a
/// model (copper at the conductor's working temperature, planning
/// reactance); every input is said where it comes from.
pub fn remote_runs(project: &Project) -> Vec<RemoteRun> {
    let limit = number(
        &project.info().properties,
        crate::calc_checks::VOLTAGE_DROP_PCT,
    )
    .filter(|l| *l > 0.0)
    .unwrap_or(crate::calc::drop::DEFAULT_LIMIT_PERCENT);
    let all = networks(project);
    let netlist = project.netlist();
    let feeds = crate::feeding::Feeds::new(project, &netlist);
    let mut runs = Vec::new();
    for device in project.devices() {
        let Some(distance) = device_distance_m(project, device.id) else {
            continue;
        };
        let net = match network_of(project, device.id) {
            NetworkOf::Named(n) => n,
            _ => all[0].clone(),
        };
        let wire = project.wires().find(|w| {
            [w.from, w.to]
                .into_iter()
                .any(|e| endpoint_device(project, e) == Some(device.id))
                && wire_section(project, w).is_some()
        });
        let section = wire.and_then(|w| wire_section(project, w));
        let (supply, volts) = if net.is_dc() || net.phases == 1 {
            (Supply::TwoWire, net.volts)
        } else {
            let lines = wire.and_then(|w| feeds.lines(w)).unwrap_or(3);
            crate::feeding::drop_basis(lines, net.volts)
        };
        let current = wire
            .and_then(|w| number(&w.properties, LOAD_CURRENT_A))
            .map(|a| (a, "load_current_a on the wire"))
            .or_else(|| {
                let motor = device.tag.letter_code().starts_with('M');
                crate::calc_checks::motor_current_on(
                    project,
                    device.id,
                    volts,
                    supply == Supply::ThreePhase,
                )
                // Another load's power is turned into amperes below, without motor losses.
                .filter(|(_, source)| motor || source.is_current())
                .map(|(a, source)| {
                    let what = match source {
                        crate::CurrentSource::Typed if device.properties.contains_key("flc_a") => {
                            "full-load current"
                        }
                        crate::CurrentSource::Typed | crate::CurrentSource::Part => "rated current",
                        _ => "from the motor's power",
                    };
                    (a, what)
                })
            })
            .or_else(|| {
                device_number(project, device.id, "power_kw").map(|kw| {
                    let w = kw * 1000.0;
                    let amps = match supply {
                        Supply::TwoWire => w / volts,
                        Supply::ThreePhase => w / (3f64.sqrt() * volts * 0.85),
                    };
                    (amps, "from power at power factor 0.85")
                })
            });
        let mut missing = Vec::new();
        if section.is_none() {
            missing.push("a wire or cable section");
        }
        if current.is_none() {
            missing.push("a current or power");
        }
        let drop_percent = section.zip(current).and_then(|(s, (a, _))| {
            let mut run = Run::new(distance, s, a, supply, volts);
            if let Some(w) = wire {
                run.temperature_c = wire_insulation(project, w).max_temperature();
            }
            run.drop_percent()
        });
        runs.push(RemoteRun {
            device: device.id,
            tag: device.tag.to_string(),
            network: net.describe(),
            distance_m: distance,
            section_mm2: section,
            current_a: current,
            drop_percent,
            limit_percent: limit,
            missing,
        });
    }
    runs
}

/// The names of the networks a device could name, for a picker.
pub fn network_names(project: &Project) -> BTreeSet<String> {
    networks(project).into_iter().map(|n| n.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks_are_read_with_their_defaults() {
        let (n, e) =
            parse_networks("Drive; 1000; 50; 3\nShip 440 V; 440; 60\n# comment\nBattery; 12; DC\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(n.len(), 3);
        assert_eq!(n[0].describe(), "1 kV 50 Hz 3~");
        assert_eq!(n[1].describe(), "440 V 60 Hz 3~");
        assert_eq!(n[2].describe(), "12 V DC");
        assert_eq!(n[2].phases, 1);
    }

    #[test]
    fn bad_lines_are_named_not_dropped_silently() {
        let (n, e) = parse_networks("x; abc\nA; 24; 0; 2\nB; 230; 50; 1\nB; 230; 50; 1");
        assert_eq!(n.len(), 1);
        assert_eq!(e.len(), 3, "{e:?}");
        assert!(e[2].contains("listed twice"));
    }

    #[test]
    fn ip_codes_are_read_loosely() {
        assert_eq!(parse_ip("IP54"), Some((5, 4)));
        assert_eq!(parse_ip("ip 65"), Some((6, 5)));
        assert_eq!(parse_ip("IP66/IP67"), Some((6, 6)));
        assert_eq!(parse_ip("wet"), None);
    }

    #[test]
    fn frequencies_split_on_slashes() {
        assert_eq!(frequencies("50/60"), vec![50.0, 60.0]);
        assert_eq!(frequencies("60"), vec![60.0]);
    }
}
