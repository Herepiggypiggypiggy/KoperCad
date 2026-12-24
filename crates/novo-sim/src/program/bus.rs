//! Bus timing for the simulated PLC: how long one pass over the devices of a fieldbus takes, how
//! busy the line is, and whether the program's scan time makes the bus the slow part. The numbers
//! are textbook frame arithmetic with stated defaults, an estimate and not a measurement.
//!
//! ```text
//! BUS "Line 1" PROFIBUS 1500 kbit        (* kinds: MODBUS, PROFIBUS, CANOPEN, ASI, ETHERCAT, PROFINET *)
//!     DEVICE "ET200 rack" IN 8 OUT 8     (* process data in bytes (to the PLC) and out *)
//!     DEVICE "Drive"      IN 6 OUT 6
//! ```
//!
//! Models (one device, one update; bits on the wire at the line rate):
//! - Modbus RTU: request 8 bytes plus a response of 5 + IN bytes, 11 bits a byte, 3.5 character
//!   silence before each frame and 2 ms for the device to answer.
//! - PROFIBUS DP: request 9 + OUT bytes, response 9 + IN bytes, 11 bits a byte, 100 bit times
//!   for the idle time and the slave's reply delay.
//! - CANopen: one frame per direction with data (47 bits of overhead plus 8 per byte, stuffing
//!   adds a fifth at worst), a device that has no data in one direction sends no frame.
//! - AS-Interface: 5 ms for a full line of up to 31 devices, 10 ms for 32 to 62 (commonly quoted figures, an
//!   estimate; the AS-Interface specification is not held, so they are not checked against it).
//! - EtherCAT: one frame for every device: (44 bytes + all data) at the line rate plus 1 us per
//!   device. Profinet RT: the cycle is set, 1 ms by default; the load is the frame bits per cycle.

const MAX_DEVICES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusKind {
    Modbus,
    Profibus,
    CanOpen,
    Asi,
    EtherCat,
    Profinet,
}

impl BusKind {
    fn parse(w: &str) -> Option<BusKind> {
        Some(match w.to_ascii_uppercase().as_str() {
            "MODBUS" => BusKind::Modbus,
            "PROFIBUS" => BusKind::Profibus,
            "CANOPEN" => BusKind::CanOpen,
            "ASI" => BusKind::Asi,
            "ETHERCAT" => BusKind::EtherCat,
            "PROFINET" => BusKind::Profinet,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            BusKind::Modbus => "Modbus RTU",
            BusKind::Profibus => "PROFIBUS DP",
            BusKind::CanOpen => "CANopen",
            BusKind::Asi => "AS-Interface",
            BusKind::EtherCat => "EtherCAT",
            BusKind::Profinet => "PROFINET RT",
        }
    }

    /// The most devices a line is commonly quoted to take (an estimate; the standards are not held).
    pub fn max_devices(self) -> usize {
        match self {
            BusKind::Modbus => 247,
            BusKind::Profibus => 125,
            BusKind::CanOpen => 127,
            BusKind::Asi => 62,
            BusKind::EtherCat | BusKind::Profinet => MAX_DEVICES,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusDevice {
    pub name: String,
    pub bytes_in: u32,
    pub bytes_out: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bus {
    pub name: String,
    pub kind: BusKind,
    pub kbit: f64,
    pub devices: Vec<BusDevice>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceTiming {
    pub name: String,
    /// Time on the wire for this device in one pass.
    pub us: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusTiming {
    pub name: String,
    pub kind: BusKind,
    /// One pass over all devices: the time between two updates of one device (estimate).
    pub cycle_us: f64,
    pub per_device: Vec<DeviceTiming>,
    /// Frame bits per second over the line rate while the bus is polled back to back, 0..1.
    pub load: f64,
    pub findings: Vec<String>,
}

fn per_device_us(kind: BusKind, kbit: f64, d: &BusDevice) -> f64 {
    let bit = 1_000.0 / kbit; // microseconds per bit
    match kind {
        BusKind::Modbus => {
            let bits = (8.0 + 5.0 + f64::from(d.bytes_in)) * 11.0 + 2.0 * 3.5 * 11.0;
            bits * bit + 2_000.0
        }
        BusKind::Profibus => {
            let bits = (9.0 + f64::from(d.bytes_out) + 9.0 + f64::from(d.bytes_in)) * 11.0 + 100.0;
            bits * bit
        }
        BusKind::CanOpen => {
            let frame = |n: u32| (47.0 + 8.0 * f64::from(n.min(8))) * 1.2;
            let mut bits = 0.0;
            if d.bytes_in > 0 {
                bits += frame(d.bytes_in);
            }
            if d.bytes_out > 0 {
                bits += frame(d.bytes_out);
            }
            bits * bit
        }
        BusKind::Asi | BusKind::EtherCat | BusKind::Profinet => 0.0,
    }
}

impl Bus {
    pub fn timing(&self) -> BusTiming {
        let n = self.devices.len();
        let mut findings = Vec::new();
        if n > self.kind.max_devices() {
            findings.push(format!(
                "{} devices on a {} line; the commonly quoted limit is {} (estimate)",
                n,
                self.kind.label(),
                self.kind.max_devices()
            ));
        }
        let mut per_device: Vec<DeviceTiming> = self
            .devices
            .iter()
            .map(|d| DeviceTiming {
                name: d.name.clone(),
                us: per_device_us(self.kind, self.kbit, d),
            })
            .collect();
        let data: f64 = self
            .devices
            .iter()
            .map(|d| f64::from(d.bytes_in + d.bytes_out))
            .sum();
        let (cycle_us, load) = match self.kind {
            BusKind::Asi => {
                let c = if n > 31 { 10_000.0 } else { 5_000.0 };
                (c, if n == 0 { 0.0 } else { 1.0 })
            }
            BusKind::EtherCat => {
                let c = (44.0 + data) * 8.0 * 1_000.0 / self.kbit + n as f64;
                for d in &mut per_device {
                    d.us = c / (n.max(1) as f64);
                }
                (c, 1.0)
            }
            BusKind::Profinet => {
                let cycle = 1_000.0;
                let bits: f64 = self
                    .devices
                    .iter()
                    .map(|d| {
                        (f64::from(d.bytes_in.max(40))
                            + 28.0
                            + f64::from(d.bytes_out.max(40))
                            + 28.0)
                            * 8.0
                    })
                    .sum();
                let time_us = bits * 1_000.0 / self.kbit;
                for (d, dev) in per_device.iter_mut().zip(&self.devices) {
                    d.us = (f64::from(dev.bytes_in.max(40) + dev.bytes_out.max(40)) + 56.0)
                        * 8.0
                        * 1_000.0
                        / self.kbit;
                }
                (cycle, (time_us / cycle).min(9.99))
            }
            _ => {
                let sum: f64 = per_device.iter().map(|d| d.us).sum();
                (sum, if n == 0 { 0.0 } else { 1.0 })
            }
        };
        if self.kind == BusKind::Profinet && load > 0.5 {
            findings.push(format!(
                "the frames take {:.0} % of a 1 ms cycle at this line rate; keep it under 50 %",
                load * 100.0
            ));
        }
        BusTiming {
            name: self.name.clone(),
            kind: self.kind,
            cycle_us,
            per_device,
            load,
            findings,
        }
    }

    /// Findings for a program scanning every `scan_us`: the bus is slower than the scan when
    /// the inputs of a device change less often than the program looks at them.
    pub fn against_scan(&self, scan_us: f64) -> Vec<String> {
        let t = self.timing();
        let mut v = t.findings.clone();
        if t.cycle_us > scan_us {
            v.push(format!(
                "{}: a bus pass takes about {:.1} ms (estimate), longer than the {:.1} ms scan; \
                 the program sees each input value on {:.1} scans in a row",
                self.name,
                t.cycle_us / 1000.0,
                scan_us / 1000.0,
                (t.cycle_us / scan_us).ceil()
            ));
        }
        v
    }
}

/// Reads the script.
pub fn parse(text: &str) -> Result<Vec<Bus>, String> {
    let mut buses: Vec<Bus> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw
            .split("//")
            .next()
            .unwrap_or("")
            .split(" #")
            .next()
            .unwrap_or("");
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("(*") {
            continue;
        }
        let at = |e: &str| format!("line {}: {e}", n + 1);
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let q = |s: &str| -> Option<(String, String)> {
            let s = s.trim_start().strip_prefix('"')?;
            let end = s.find('"')?;
            Some((s[..end].to_owned(), s[end + 1..].trim().to_owned()))
        };
        match word.to_ascii_uppercase().as_str() {
            "BUS" => {
                let (name, rest) = q(rest).ok_or_else(|| at("BUS needs a \"name\""))?;
                let mut w = rest.split_whitespace();
                let kind = w.next().and_then(BusKind::parse).ok_or_else(|| {
                    at("the kind is MODBUS, PROFIBUS, CANOPEN, ASI, ETHERCAT or PROFINET")
                })?;
                let kbit = match w.next() {
                    Some(v) => v
                        .parse::<f64>()
                        .map_err(|_| at("the line rate is a number in kbit"))?,
                    None => default_kbit(kind),
                };
                if !(1.0..=10_000_000.0).contains(&kbit) {
                    return Err(at("the line rate must be 1 to 10 000 000 kbit"));
                }
                buses.push(Bus {
                    name,
                    kind,
                    kbit,
                    devices: Vec::new(),
                });
            }
            "DEVICE" => {
                let bus = buses
                    .last_mut()
                    .ok_or_else(|| at("DEVICE comes after a BUS line"))?;
                if bus.devices.len() >= MAX_DEVICES {
                    return Err(at("too many devices"));
                }
                let (name, rest) = q(rest).ok_or_else(|| at("DEVICE needs a \"name\""))?;
                let mut d = BusDevice {
                    name,
                    bytes_in: 0,
                    bytes_out: 0,
                };
                let mut w = rest.split_whitespace();
                while let Some(k) = w.next() {
                    let v: u32 = w
                        .next()
                        .and_then(|v| v.parse().ok())
                        .filter(|v| *v <= 1_500)
                        .ok_or_else(|| at("IN and OUT take a byte count up to 1500"))?;
                    match k.to_ascii_uppercase().as_str() {
                        "IN" => d.bytes_in = v,
                        "OUT" => d.bytes_out = v,
                        _ => return Err(at("a device has IN and OUT byte counts")),
                    }
                }
                bus.devices.push(d);
            }
            _ => return Err(at("a line starts with BUS or DEVICE")),
        }
    }
    Ok(buses)
}

fn default_kbit(kind: BusKind) -> f64 {
    match kind {
        BusKind::Modbus => 19.2,
        BusKind::Profibus => 1_500.0,
        BusKind::CanOpen => 500.0,
        BusKind::Asi => 167.0,
        BusKind::EtherCat | BusKind::Profinet => 100_000.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Bus {
        parse(text).unwrap().remove(0)
    }

    #[test]
    fn profibus_at_1_5_mbit_takes_about_a_millisecond_for_a_few_devices() {
        // 4 devices, 8 bytes each way: (9+8+9+8)*11+100 = 474 bit * 0.667 us = 316 us each.
        let b = one(
            "BUS \"L\" PROFIBUS 1500\n DEVICE \"a\" IN 8 OUT 8\n DEVICE \"b\" IN 8 OUT 8\n DEVICE \"c\" IN 8 OUT 8\n DEVICE \"d\" IN 8 OUT 8",
        );
        let t = b.timing();
        assert!((t.cycle_us - 4.0 * 316.0).abs() < 2.0, "{}", t.cycle_us);
    }

    #[test]
    fn modbus_at_19200_is_slow_and_longer_than_a_10_ms_scan() {
        let b = one("BUS \"M\" MODBUS 19.2\n DEVICE \"meter\" IN 16\n DEVICE \"drive\" IN 4");
        let t = b.timing();
        // 16 bytes: (13+16)*11 + 77 = 396 bit = 20.6 ms + 2 ms
        assert!(t.per_device[0].us > 22_000.0 && t.per_device[0].us < 23_500.0);
        let f = b.against_scan(10_000.0);
        assert_eq!(f.len(), 1);
        assert!(f[0].contains("estimate"));
    }

    #[test]
    fn asi_cycles_use_the_commonly_quoted_figures() {
        let few = one("BUS \"A\" ASI\n DEVICE \"x\" IN 1");
        assert_eq!(few.timing().cycle_us, 5_000.0);
        let mut many = few.clone();
        many.devices = (0..40)
            .map(|i| BusDevice {
                name: format!("d{i}"),
                bytes_in: 1,
                bytes_out: 0,
            })
            .collect();
        assert_eq!(many.timing().cycle_us, 10_000.0);
    }

    #[test]
    fn ethercat_is_one_frame_and_far_faster_than_a_scan() {
        let b = one("BUS \"E\" ETHERCAT\n DEVICE \"a\" IN 16 OUT 16\n DEVICE \"b\" IN 16 OUT 16");
        let t = b.timing();
        // (44+64)*8 bits at 100 Mbit = 8.64 us + 2 us
        assert!((t.cycle_us - 10.64).abs() < 0.01, "{}", t.cycle_us);
        assert!(b.against_scan(1_000.0).is_empty());
    }

    #[test]
    fn too_many_devices_is_a_finding_and_mistakes_name_the_line() {
        let mut text = String::from("BUS \"A\" ASI\n");
        for i in 0..63 {
            text.push_str(&format!(" DEVICE \"d{i}\" IN 1\n"));
        }
        assert!(one(&text).timing().findings[0].contains("limit is 62"));
        let e = parse("DEVICE \"x\"").unwrap_err();
        assert!(e.starts_with("line 1"), "{e}");
        assert!(parse("BUS \"x\" TOKENRING").is_err());
    }
}
