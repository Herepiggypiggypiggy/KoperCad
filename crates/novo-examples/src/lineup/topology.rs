//! The fieldbus topology of a project: named lines, each with its bus and its devices in cable
//! order, with the process data every device exchanges. It is kept in the project as rows (the
//! property [`PROPERTY`], JSON), so the wizard starts from them and other tools (the PLC
//! simulation's bus timing) read the same model through [`Topology::read`].

use serde_json::{Value, json};

use super::{BusDevice, BusKind, BusLine, BusPlan, LineupError, StationPlan};

/// The project property that holds the topology rows.
pub const PROPERTY: &str = "plc.topology.devices";

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyDevice {
    pub name: String,
    /// Cable from the device before it (the first: from the controller), m.
    pub cable_m: f64,
    /// Process data the device sends to the controller each cycle, bytes.
    pub in_bytes: u32,
    /// Process data the controller sends to the device each cycle, bytes.
    pub out_bytes: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyLine {
    pub name: String,
    pub kind: BusKind,
    /// kbit/s, for RS-485 based buses.
    pub baud_kbit: f64,
    pub devices: Vec<TopologyDevice>,
}

impl TopologyLine {
    /// The line as the line check takes it.
    pub fn bus_line(&self) -> BusLine {
        BusLine {
            kind: self.kind,
            baud_kbit: self.baud_kbit,
            devices: self
                .devices
                .iter()
                .map(|d| BusDevice {
                    name: d.name.clone(),
                    cable_m: d.cable_m,
                })
                .collect(),
        }
    }

    /// Addresses, segments and limits; the error says which limit the line breaks.
    pub fn plan(&self) -> Result<BusPlan, LineupError> {
        self.bus_line().plan()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Topology {
    pub lines: Vec<TopologyLine>,
}

fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

fn bytes(row: &Value, key: &str) -> u32 {
    let n = row.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    n.clamp(0.0, 1440.0).round() as u32
}

impl Topology {
    /// Rows `line, bus, baud_kbit, name, cable_m, in_bytes, out_bytes`. Rows of one line name
    /// form one line, in table order; its first row names the bus and the rate.
    pub fn from_rows(rows: &[Value]) -> Result<Topology, LineupError> {
        let mut lines: Vec<TopologyLine> = Vec::new();
        for row in rows {
            let line = match text(row, "line") {
                "" => "Line 1",
                l => l,
            };
            let at = match lines.iter().position(|l| l.name == line) {
                Some(at) => at,
                None => {
                    let word = match text(row, "bus") {
                        "" => "profinet",
                        w => w,
                    };
                    let kind = BusKind::from_word(word)
                        .ok_or_else(|| LineupError(format!("{line}: \"{word}\" is not a bus")))?;
                    let baud_kbit = row.get("baud_kbit").and_then(Value::as_f64).unwrap_or(19.2);
                    lines.push(TopologyLine {
                        name: line.to_owned(),
                        kind,
                        baud_kbit,
                        devices: Vec::new(),
                    });
                    lines.len() - 1
                }
            };
            let name = match text(row, "name") {
                "" => format!("Device {}", lines[at].devices.len() + 1),
                n => n.to_owned(),
            };
            lines[at].devices.push(TopologyDevice {
                name,
                cable_m: row.get("cable_m").and_then(Value::as_f64).unwrap_or(0.0),
                in_bytes: bytes(row, "in_bytes"),
                out_bytes: bytes(row, "out_bytes"),
            });
        }
        if lines.is_empty() {
            return Err(LineupError("the topology has no devices".into()));
        }
        Ok(Topology { lines })
    }

    pub fn rows(&self) -> Vec<Value> {
        self.lines
            .iter()
            .flat_map(|l| {
                l.devices.iter().map(move |d| {
                    json!({
                        "line": l.name,
                        "bus": l.kind.word(),
                        "baud_kbit": l.baud_kbit,
                        "name": d.name,
                        "cable_m": d.cable_m,
                        "in_bytes": d.in_bytes,
                        "out_bytes": d.out_bytes,
                    })
                })
            })
            .collect()
    }

    /// The text kept under [`PROPERTY`].
    pub fn to_property(&self) -> String {
        Value::Array(self.rows()).to_string()
    }

    pub fn from_property(text: &str) -> Result<Topology, LineupError> {
        match serde_json::from_str(text) {
            Ok(Value::Array(rows)) => Topology::from_rows(&rows),
            _ => Err(LineupError("the kept topology cannot be read".into())),
        }
    }

    /// The topology the project keeps; `None` when it keeps none.
    pub fn read(project: &novo_core::Project) -> Option<Result<Topology, LineupError>> {
        match project.info().properties.get(PROPERTY)? {
            novo_core::Value::Text(text) => Some(Topology::from_property(text)),
            _ => Some(Err(LineupError("the kept topology cannot be read".into()))),
        }
    }
}

/// Process data of a card layout such as `DI16` or `AI4`: bytes in, bytes out (one bit per
/// digital channel, two bytes per analog channel).
fn card_bytes(layout: &str) -> (u32, u32) {
    let (code, count) = layout.split_at(layout.len().min(2));
    let n: u32 = count.parse().unwrap_or(0);
    match code {
        "DI" => (n.div_ceil(8), 0),
        "DQ" => (0, n.div_ceil(8)),
        "AI" => (2 * n, 0),
        "AO" => (0, 2 * n),
        _ => (0, 0),
    }
}

impl StationPlan {
    /// The line of the station's remote nodes; `None` for a station without any.
    pub fn topology(&self) -> Option<Topology> {
        let kind = match self.bus {
            "PROFINET" => BusKind::Profinet,
            "EtherCAT" => BusKind::Ethercat,
            "EtherNet/IP" => BusKind::EthernetIp,
            _ => BusKind::Ethernet,
        };
        let devices: Vec<TopologyDevice> = self
            .remotes
            .iter()
            .map(|r| {
                let (in_bytes, out_bytes) = r
                    .cards
                    .iter()
                    .map(|c| card_bytes(&c.layout))
                    .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
                TopologyDevice {
                    name: r.name.clone(),
                    cable_m: self.bus_hop_m,
                    in_bytes,
                    out_bytes,
                }
            })
            .collect();
        (!devices.is_empty()).then(|| Topology {
            lines: vec![TopologyLine {
                name: "Fieldbus".into(),
                kind,
                baud_kbit: 19.2,
                devices,
            }],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(line: &str, bus: &str, name: &str, m: f64) -> Value {
        json!({"line": line, "bus": bus, "name": name, "cable_m": m, "in_bytes": 4, "out_bytes": 2})
    }

    #[test]
    fn rows_group_into_lines_and_come_back_the_same() {
        let rows = [
            row("A", "profinet", "Press", 12.0),
            row("B", "modbus_rtu", "Meter", 40.0),
            row("A", "", "Saw", 8.0),
        ];
        let t = Topology::from_rows(&rows).unwrap();
        assert_eq!(t.lines.len(), 2);
        assert_eq!(t.lines[0].devices.len(), 2);
        assert_eq!(t.lines[0].kind, BusKind::Profinet);
        assert_eq!(t.lines[1].kind, BusKind::ModbusRtu);
        assert_eq!(Topology::from_property(&t.to_property()).unwrap(), t);
        assert_eq!(
            t.lines[0].plan().unwrap().devices[1].address,
            "192.168.0.12"
        );
    }

    #[test]
    fn mistakes_are_refused_in_words() {
        assert!(Topology::from_rows(&[]).is_err());
        let e = Topology::from_rows(&[row("A", "canbus", "x", 1.0)]).unwrap_err();
        assert!(e.0.contains("canbus"), "{}", e.0);
        let long = Topology::from_rows(&[row("A", "profinet", "x", 140.0)]).unwrap();
        assert!(long.lines[0].plan().is_err());
    }

    #[test]
    fn a_card_exchanges_its_channels() {
        assert_eq!(card_bytes("DI16"), (2, 0));
        assert_eq!(card_bytes("DQ8"), (0, 1));
        assert_eq!(card_bytes("AI4"), (8, 0));
        assert_eq!(card_bytes("AO2"), (0, 4));
    }
}
