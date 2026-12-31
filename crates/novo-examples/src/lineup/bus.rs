//! Fieldbus lines: devices in order along a line in, segments, addresses and the limits they
//! break out. Pure calculation, no drawing.
//!
//! The limits are planning values from the bus families' published installation rules (cable
//! length per segment or hop, stations per segment). The maker's manual of the devices and cable
//! used decides; every report says so.

use super::LineupError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusKind {
    Profinet,
    Ethercat,
    EthernetIp,
    /// Plain Ethernet: a station whose family names no real-time protocol.
    Ethernet,
    ModbusRtu,
    ProfibusDp,
    IoLink,
}

impl BusKind {
    pub fn word(self) -> &'static str {
        match self {
            BusKind::Profinet => "profinet",
            BusKind::Ethercat => "ethercat",
            BusKind::EthernetIp => "ethernet_ip",
            BusKind::Ethernet => "ethernet",
            BusKind::ModbusRtu => "modbus_rtu",
            BusKind::ProfibusDp => "profibus_dp",
            BusKind::IoLink => "io_link",
        }
    }

    pub fn from_word(word: &str) -> Option<BusKind> {
        [
            BusKind::Profinet,
            BusKind::Ethercat,
            BusKind::EthernetIp,
            BusKind::Ethernet,
            BusKind::ModbusRtu,
            BusKind::ProfibusDp,
            BusKind::IoLink,
        ]
        .into_iter()
        .find(|k| k.word() == word)
    }

    pub fn title(self) -> &'static str {
        match self {
            BusKind::Profinet => "PROFINET",
            BusKind::Ethercat => "EtherCAT",
            BusKind::EthernetIp => "EtherNet/IP",
            BusKind::Ethernet => "Ethernet",
            BusKind::ModbusRtu => "Modbus RTU (RS-485)",
            BusKind::ProfibusDp => "PROFIBUS DP",
            BusKind::IoLink => "IO-Link",
        }
    }

    /// Whether the baud rate is chosen by the user (the others run at a fixed rate).
    pub fn has_baud(self) -> bool {
        matches!(self, BusKind::ModbusRtu | BusKind::ProfibusDp)
    }
}

/// One device on the line, with the cable from the device before it (the first: from the
/// controller). For IO-Link every device hangs on its own master port and the length is its own.
#[derive(Debug, Clone, PartialEq)]
pub struct BusDevice {
    pub name: String,
    pub cable_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusLine {
    pub kind: BusKind,
    /// kbit/s, for RS-485 based buses.
    pub baud_kbit: f64,
    pub devices: Vec<BusDevice>,
}

/// A device with the address it gets and the segment it sits on (0 first).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedDevice {
    pub name: String,
    pub address: String,
    pub segment: usize,
    pub cable_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusPlan {
    pub devices: Vec<PlacedDevice>,
    /// Length of cable per segment, m.
    pub segment_m: Vec<f64>,
    /// Repeaters needed between segments (IO-Link: masters needed).
    pub repeaters: usize,
    pub total_m: f64,
    pub notes: Vec<String>,
}

/// PROFIBUS DP segment length by baud rate (copper type A cable), kbit/s and m.
const PROFIBUS_LENGTHS: [(f64, f64); 8] = [
    (9.6, 1200.0),
    (19.2, 1200.0),
    (93.75, 1200.0),
    (187.5, 1000.0),
    (500.0, 400.0),
    (1500.0, 200.0),
    (6000.0, 100.0),
    (12000.0, 100.0),
];

/// Modbus RTU baud rates offered.
const MODBUS_BAUDS: [f64; 5] = [9.6, 19.2, 38.4, 57.6, 115.2];

/// Stations one RS-485 segment takes, controller and repeaters included.
const RS485_STATIONS: usize = 32;

/// Copper hop between two Ethernet devices, m.
const ETHERNET_HOP_M: f64 = 100.0;

const IO_LINK_CABLE_M: f64 = 20.0;
const IO_LINK_PORTS: usize = 8;

impl BusLine {
    /// The longest cable to one device this bus takes, m; `None` when the baud rate is not one
    /// the bus has.
    pub fn cable_limit_m(&self) -> Option<f64> {
        match self.kind {
            BusKind::IoLink => Some(IO_LINK_CABLE_M),
            _ => self.segment_limit().ok(),
        }
    }

    fn check(&self) -> Result<(), LineupError> {
        if self.devices.is_empty() {
            return Err(LineupError("a bus line needs at least one device".into()));
        }
        if self.devices.len() > 126 {
            return Err(LineupError(
                "a bus line takes at most 126 devices here".into(),
            ));
        }
        if let Some(d) = self
            .devices
            .iter()
            .find(|d| !(d.cable_m > 0.0 && d.cable_m <= 2000.0))
        {
            return Err(LineupError(format!(
                "{}: the cable length must be more than 0 and at most 2000 m",
                d.name
            )));
        }
        Ok(())
    }

    /// Longest segment (RS-485) the chosen baud rate allows.
    fn segment_limit(&self) -> Result<f64, LineupError> {
        match self.kind {
            BusKind::ProfibusDp => PROFIBUS_LENGTHS
                .iter()
                .find(|(b, _)| (*b - self.baud_kbit).abs() < 1e-6)
                .map(|(_, m)| *m)
                .ok_or_else(|| {
                    LineupError(format!(
                        "PROFIBUS DP has no {} kbit/s rate; use 9.6, 19.2, 93.75, 187.5, 500, 1500, 6000 or 12000",
                        self.baud_kbit
                    ))
                }),
            BusKind::ModbusRtu => {
                if !MODBUS_BAUDS.iter().any(|b| (*b - self.baud_kbit).abs() < 1e-6) {
                    return Err(LineupError(format!(
                        "Modbus RTU here runs at 9.6, 19.2, 38.4, 57.6 or 115.2 kbit/s, not {}",
                        self.baud_kbit
                    )));
                }
                Ok(if self.baud_kbit <= 19.2 { 1200.0 } else { 600.0 })
            }
            _ => Ok(ETHERNET_HOP_M),
        }
    }

    pub fn plan(&self) -> Result<BusPlan, LineupError> {
        self.check()?;
        let total_m = self.devices.iter().map(|d| d.cable_m).sum();
        let mut notes = Vec::new();
        let mut devices = Vec::new();
        let mut segment_m = vec![0.0];
        let mut repeaters = 0;
        match self.kind {
            BusKind::Profinet | BusKind::Ethercat | BusKind::EthernetIp | BusKind::Ethernet => {
                for (i, d) in self.devices.iter().enumerate() {
                    if d.cable_m > ETHERNET_HOP_M {
                        return Err(LineupError(format!(
                            "{}: {} m of copper to the device before it, more than {ETHERNET_HOP_M} m; add a switch or use fibre",
                            d.name, d.cable_m
                        )));
                    }
                    let address = if self.kind == BusKind::Ethercat {
                        // auto-increment position, the usual fixed address of a scanned slave
                        format!("{}", 1001 + i)
                    } else {
                        format!("192.168.0.{}", 11 + i)
                    };
                    devices.push(PlacedDevice {
                        name: d.name.clone(),
                        address,
                        segment: 0,
                        cable_m: d.cable_m,
                    });
                }
                segment_m[0] = total_m;
                if self.kind == BusKind::Profinet {
                    notes.push("Controller 192.168.0.10; give each device its PROFINET name before start-up".into());
                } else if self.kind == BusKind::Ethercat {
                    notes.push(
                        "Addresses follow the position in the line; no terminators to set".into(),
                    );
                } else {
                    notes.push("Controller 192.168.0.10; give each device its fixed IP address before start-up".into());
                }
            }
            BusKind::ModbusRtu | BusKind::ProfibusDp => {
                let limit = self.segment_limit()?;
                // the controller is a station of the first segment
                let mut stations = 1;
                for (i, d) in self.devices.iter().enumerate() {
                    if d.cable_m > limit {
                        return Err(LineupError(format!(
                            "{}: {} m of cable to the device before it, longer than a whole segment ({limit} m at {} kbit/s); lower the rate",
                            d.name, d.cable_m, self.baud_kbit
                        )));
                    }
                    let seg = segment_m.len() - 1;
                    // one station is kept free for the repeater that may follow
                    if stations + 1 > RS485_STATIONS - 1 || segment_m[seg] + d.cable_m > limit {
                        repeaters += 1;
                        segment_m.push(0.0);
                        stations = 1; // the repeater
                    }
                    let seg = segment_m.len() - 1;
                    segment_m[seg] += d.cable_m;
                    stations += 1;
                    devices.push(PlacedDevice {
                        name: d.name.clone(),
                        address: if self.kind == BusKind::ProfibusDp {
                            format!("{}", 3 + i)
                        } else {
                            format!("{}", 1 + i)
                        },
                        segment: seg,
                        cable_m: d.cable_m,
                    });
                }
                if self.kind == BusKind::ProfibusDp && repeaters > 9 {
                    return Err(LineupError(
                        "more than 9 repeaters in one PROFIBUS line; split it".into(),
                    ));
                }
                notes.push(format!(
                    "Terminate both ends of each of the {} segment(s); segment length limit {limit} m at {} kbit/s",
                    segment_m.len(),
                    self.baud_kbit
                ));
            }
            BusKind::IoLink => {
                for (i, d) in self.devices.iter().enumerate() {
                    if d.cable_m > IO_LINK_CABLE_M {
                        return Err(LineupError(format!(
                            "{}: {} m, more than the {IO_LINK_CABLE_M} m of an IO-Link port cable",
                            d.name, d.cable_m
                        )));
                    }
                    devices.push(PlacedDevice {
                        name: d.name.clone(),
                        address: format!(
                            "master {} port {}",
                            i / IO_LINK_PORTS + 1,
                            i % IO_LINK_PORTS + 1
                        ),
                        segment: i / IO_LINK_PORTS,
                        cable_m: d.cable_m,
                    });
                }
                let masters = self.devices.len().div_ceil(IO_LINK_PORTS);
                segment_m = (0..masters)
                    .map(|m| {
                        devices
                            .iter()
                            .filter(|d| d.segment == m)
                            .map(|d| d.cable_m)
                            .sum()
                    })
                    .collect();
                repeaters = masters;
                notes.push(format!(
                    "{masters} IO-Link master(s) of {IO_LINK_PORTS} ports"
                ));
            }
        }
        notes.push(
            "Planning limits; the maker's manual of the devices and cable used decides".into(),
        );
        Ok(BusPlan {
            devices,
            segment_m,
            repeaters,
            total_m,
            notes,
        })
    }
}

impl BusPlan {
    /// The report the wizard shows: the line, then each device with its segment and address.
    pub fn report(&self, line: &BusLine) -> String {
        let mut out = vec![format!(
            "{}: {} devices, {:.0} m of cable",
            line.kind.title(),
            self.devices.len(),
            self.total_m
        )];
        for (i, m) in self.segment_m.iter().enumerate() {
            let what = if line.kind == BusKind::IoLink {
                "Master"
            } else {
                "Segment"
            };
            out.push(format!("{what} {}: {m:.0} m", i + 1));
        }
        let from = if line.kind == BusKind::IoLink {
            "of port cable"
        } else {
            "from the device before it"
        };
        for d in &self.devices {
            out.push(format!(
                "{}: address {}, {:.0} m {from}",
                d.name, d.address, d.cable_m
            ));
        }
        out.extend(self.notes.iter().cloned());
        out.join("\n")
    }
}
