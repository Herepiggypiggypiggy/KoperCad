//! Does a catalog part carry what the device has to carry?
//!
//! The kind of a part is settled in [`crate::fit`]; this is the size. A
//! device states how much it has to carry as a current (`current_a`,
//! `load_current_a`, `flc_a`) or, for the devices of a motor feeder, as the
//! motor's power (`power_kw`), which is turned into a full-load current.
//! The part states what it can carry as a setting range (overload relays,
//! motor protection breakers) or a rated current (breakers, fuse holders,
//! contactors, supplies).
//!
//! A part that is too small is ruled out, never offered as a match: an
//! overload relay set 7 to 10 A for a 30 kW motor is not a worse choice, it
//! is a wrong one. A size that cannot be compared (the device states
//! nothing, or the part states no rating) is said so, and never counts as
//! certain.

use novo_core::{Device, Value};

use crate::catalog::CatalogPart;
use crate::fit::Role;

/// A current estimated from power is good to about this factor.
const ESTIMATE_TOLERANCE: f64 = 1.1;

/// What a device has to carry, in amperes, and where that came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Demand {
    pub amps: f64,
    /// Worked out from power, not stated.
    pub estimated: bool,
}

/// What a part can carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// A setting range (overload relay, motor protection breaker): the
    /// current has to lie inside it.
    Range(f64, f64),
    /// A rated current: the current may not exceed it.
    Upto(f64),
}

/// How a part's size stands against a device's demand.
#[derive(Debug, Clone, PartialEq)]
pub enum Sizing {
    /// Size compared and it fits; the text says how.
    Fits(String),
    /// Size compared and the part is too small (or its range misses).
    TooSmall(String),
    /// Nothing to compare: the device states no demand, the part states no
    /// rating, or neither does.
    Unchecked(String),
}

/// The roles whose parts are chosen by the current they carry.
pub fn is_rated(role: Option<Role>) -> bool {
    matches!(
        role,
        Some(
            Role::Overload
                | Role::Mpcb
                | Role::Mcb
                | Role::FuseHolder
                | Role::Contactor
                | Role::Disconnector
                | Role::Drive
                | Role::SoftStarter
                | Role::PowerSupply
        )
    )
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

fn first_number(device: &Device, keys: &[&str]) -> Option<f64> {
    if keys.contains(&"power_kw") {
        let typed = |key: &str| device.properties.get(key).and_then(number);
        if typed("power_w").is_some_and(|w| w > 0.0) {
            return novo_util::power::stated_kw(typed);
        }
    }
    keys.iter()
        .find_map(|k| device.properties.get(*k).and_then(number))
        .filter(|v| *v > 0.0)
}

/// Typical IE3 four-pole efficiency by shaft power (IEC 60034-30-1), used
/// only when the plate gives no current.
pub fn typical_efficiency(power_kw: f64) -> f64 {
    const TABLE: [(f64, f64); 21] = [
        (0.75, 0.825),
        (1.1, 0.841),
        (1.5, 0.853),
        (2.2, 0.867),
        (3.0, 0.877),
        (4.0, 0.886),
        (5.5, 0.896),
        (7.5, 0.904),
        (11.0, 0.914),
        (15.0, 0.921),
        (18.5, 0.926),
        (22.0, 0.930),
        (30.0, 0.936),
        (37.0, 0.939),
        (45.0, 0.942),
        (55.0, 0.946),
        (75.0, 0.950),
        (90.0, 0.952),
        (110.0, 0.954),
        (132.0, 0.956),
        (200.0, 0.960),
    ];
    TABLE
        .iter()
        .find(|(p, _)| power_kw <= *p)
        .map_or(0.96, |(_, e)| *e)
}

/// Typical power factor at full load by size.
pub fn typical_cos_phi(power_kw: f64) -> f64 {
    match power_kw {
        p if p <= 1.5 => 0.78,
        p if p <= 4.0 => 0.80,
        p if p <= 7.5 => 0.81,
        p if p <= 11.0 => 0.82,
        p if p <= 22.0 => 0.84,
        p if p <= 37.0 => 0.85,
        p if p <= 75.0 => 0.86,
        _ => 0.87,
    }
}

/// The full-load current of a three-phase motor from its shaft power, with the typical
/// efficiency and power factor above.
pub fn motor_current(kw: f64, volts: f64) -> f64 {
    kw * 1000.0 / (3f64.sqrt() * volts * typical_efficiency(kw) * typical_cos_phi(kw))
}

/// What `device` has to carry, when it says: a stated current, else a
/// motor power for the kinds of device that sit in a motor feeder (400 V
/// unless the device states `voltage_v`).
pub fn demand(device: &Device, role: Option<Role>) -> Option<Demand> {
    if let Some(amps) = first_number(device, &["current_a", "load_current_a", "flc_a"]) {
        return Some(Demand {
            amps,
            estimated: false,
        });
    }
    if !is_rated(role) || matches!(role, Some(Role::PowerSupply)) {
        return None;
    }
    let kw = first_number(device, &["power_kw", "rated_power_kw"])?;
    let volts = first_number(device, &["voltage_v", "rated_voltage_v", "voltage"]).unwrap_or(400.0);
    Some(Demand {
        amps: motor_current(kw, volts),
        estimated: true,
    })
}

/// What a part states it can carry.
pub fn limit(part: &CatalogPart, role: Option<Role>) -> Option<Limit> {
    let get = |k: &str| part.data.get(k).and_then(number).filter(|v| *v > 0.0);
    if let (Some(min), Some(max)) = (get("setting_min_a"), get("setting_max_a")) {
        return Some(Limit::Range(min, max));
    }
    let keys: &[&str] = match role {
        Some(Role::Contactor) => &["ac3_current_a", "rated_current_a", "current_a"],
        Some(Role::PowerSupply) => &["output_current_a", "rated_current_a", "current_a"],
        _ => &["rated_current_a", "current_a"],
    };
    keys.iter().find_map(|k| get(k)).map(Limit::Upto)
}

fn amps(a: f64) -> String {
    if (a - a.round()).abs() < 0.05 {
        format!("{} A", a.round())
    } else {
        format!("{a:.1} A")
    }
}

/// How `part` is sized for `device` on current alone.
fn current_sizing(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    if !is_rated(role) {
        return Sizing::Unchecked(String::new());
    }
    let demand = demand(device, role);
    let limit = limit(part, role);
    // A part that states the power the device asks for is sized for it
    // (drives, soft starters: their data is the power, not a current).
    let wants_power = first_number(device, &["power_kw", "rated_power_kw"]);
    let part_power = ["power_kw", "rated_power_kw"]
        .iter()
        .find_map(|k| part.data.get(*k).and_then(number));
    if let (Some(want), Some(have)) = (wants_power, part_power)
        && (want - have).abs() <= 1e-9 * want.max(1.0)
    {
        return Sizing::Fits(format!("{want} kW, as the device asks"));
    }
    match (demand, limit) {
        (Some(d), Some(Limit::Range(lo, hi))) => {
            let tol = if d.estimated { ESTIMATE_TOLERANCE } else { 1.0 };
            let (lo_ok, hi_ok) = (d.amps >= lo / tol - 1e-9, d.amps <= hi * tol + 1e-9);
            let est = if d.estimated { "about " } else { "" };
            if lo_ok && hi_ok {
                Sizing::Fits(format!(
                    "sets {}-{}, the load draws {est}{}",
                    lo,
                    amps(hi),
                    amps(d.amps)
                ))
            } else {
                Sizing::TooSmall(format!(
                    "sets {}-{}, the load draws {est}{}: the range is {} the load",
                    lo,
                    amps(hi),
                    amps(d.amps),
                    if hi_ok { "above" } else { "below" }
                ))
            }
        }
        (Some(d), Some(Limit::Upto(rated))) => {
            let tol = if d.estimated { ESTIMATE_TOLERANCE } else { 1.0 };
            let est = if d.estimated { "about " } else { "" };
            if rated * tol + 1e-9 >= d.amps {
                Sizing::Fits(format!(
                    "rated {}, the load draws {est}{}",
                    amps(rated),
                    amps(d.amps)
                ))
            } else {
                Sizing::TooSmall(format!(
                    "rated {}, the load draws {est}{}",
                    amps(rated),
                    amps(d.amps)
                ))
            }
        }
        (Some(_), None) => Sizing::Unchecked("the part states no rating, not checked".to_owned()),
        (None, Some(_)) => {
            Sizing::Unchecked("the device states no size, rating not checked".to_owned())
        }
        (None, None) => Sizing::Unchecked(String::new()),
    }
}

/// The roles that switch or break the circuit: their rated voltage must be
/// at least the circuit's, and a breaker's breaking capacity at least the
/// prospective short-circuit current.
fn is_switching(role: Option<Role>) -> bool {
    matches!(
        role,
        Some(Role::Mcb | Role::Mpcb | Role::FuseHolder | Role::Contactor | Role::Disconnector)
    )
}

/// The roles that must state a breaking capacity.
fn breaks_faults(role: Option<Role>) -> bool {
    matches!(role, Some(Role::Mcb | Role::Mpcb))
}

/// The lowest and highest voltage a rating text covers: `400 V`,
/// `3 x 400 V AC`, `230/400 V`, `0.6/1 kV`, `100 to 240 V AC`. Only numbers
/// tied to a volt unit count: in `400 V 50 Hz` the 50 is a frequency.
pub fn volt_range(text: &str) -> Option<(f64, f64)> {
    let lower = text.to_lowercase();
    let tail = lower.rsplit(" x ").next().unwrap_or(&lower);
    let chars: Vec<char> = tail.chars().collect();
    let mut range: Option<(f64, f64)> = None;
    let mut group: Vec<f64> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if let Ok(n) = chars[start..i].iter().collect::<String>().parse::<f64>() {
                group.push(n);
            }
            continue;
        }
        // Separators inside a group: `/`, `-`, `to`, spaces.
        let rest: String = chars[i..].iter().collect();
        let rest_trim = rest.trim_start();
        let is_sep = c == '/' || c == '-' || c == ' ' || rest.starts_with("to ");
        let unit = rest_trim
            .strip_prefix("kv")
            .filter(|r| !r.starts_with('a'))
            .map(|r| (1000.0, r))
            .or_else(|| {
                rest_trim
                    .strip_prefix('v')
                    .filter(|r| !r.starts_with('a') && !r.starts_with("ar"))
                    .map(|r| (1.0, r))
            });
        if !group.is_empty()
            && let Some((k, _)) = unit
        {
            // A volt unit closes the group.
            for n in group.drain(..) {
                let v = n * k;
                range = Some(range.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
            }
            // Skip past the unit letters.
            while i < chars.len() && (chars[i] == ' ' || chars[i] == 'k' || chars[i] == 'v') {
                i += 1;
            }
            continue;
        }
        if !group.is_empty() && !is_sep {
            // Some other unit (Hz, A, kW): its numbers are not volts.
            group.clear();
        }
        i += if rest.starts_with("to ") { 3 } else { 1 };
    }
    range
}

/// The highest voltage a rating text covers.
pub fn rated_volts(text: &str) -> Option<f64> {
    volt_range(text).map(|(_, hi)| hi)
}

/// " (estimate)" when the part's value for `key` is an estimate, not a
/// maker or typed value.
fn estimate_tag(part: &CatalogPart, key: &str) -> &'static str {
    if part.source_of(key) == crate::DataSource::Estimated {
        " (estimate)"
    } else {
        ""
    }
}

fn part_volts(part: &CatalogPart) -> Option<(f64, &'static str)> {
    ["rated_voltage_v", "ue_v", "rated_voltage"]
        .iter()
        .find_map(|k| {
            let v = match part.data.get(*k)? {
                Value::Text(t) => rated_volts(t),
                v => number(v),
            }?;
            (v > 0.0).then_some((v, *k))
        })
        .map(|(v, k)| (v, estimate_tag(part, k)))
}

fn voltage_check(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    if !is_switching(role) {
        return Sizing::Unchecked(String::new());
    }
    let Some(need) = first_number(device, &["voltage_v", "rated_voltage_v"]) else {
        return Sizing::Unchecked(String::new());
    };
    match part_volts(part) {
        None => Sizing::Unchecked("the part states no voltage rating, not checked".to_owned()),
        Some((have, est)) if have + 1e-9 >= need => {
            Sizing::Fits(format!("rated {have} V{est}, the circuit has {need} V"))
        }
        Some((have, est)) => Sizing::TooSmall(format!(
            "rated {have} V{est}, the circuit has {need} V: the voltage is above its rating"
        )),
    }
}

fn breaking_check(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    if !breaks_faults(role) {
        return Sizing::Unchecked(String::new());
    }
    let Some(ik) = first_number(device, &["ik_ka"]) else {
        return Sizing::Unchecked(String::new());
    };
    let have = [
        "breaking_capacity_ka",
        "breaking_ka",
        "icu_ka",
        "icn_ka",
        "ics_ka",
    ]
    .iter()
    .find_map(|k| {
        let v = part.data.get(*k).and_then(number).filter(|v| *v > 0.0)?;
        Some((v, estimate_tag(part, k)))
    });
    match have {
        None => Sizing::Unchecked("the part states no breaking capacity, not checked".to_owned()),
        Some((have, est)) if have + 1e-9 >= ik => {
            Sizing::Fits(format!("breaks {have} kA{est}, the fault is {ik} kA"))
        }
        Some((have, est)) => Sizing::TooSmall(format!(
            "breaks {have} kA{est}, the fault is {ik} kA: it cannot break the short circuit"
        )),
    }
}

/// The roles whose parts are loads: they have to be made for the circuit's
/// voltage and, where the device states it, the power.
pub fn is_load(role: Option<Role>) -> bool {
    matches!(role, Some(Role::Motor | Role::Fan | Role::Lamp))
}

/// A load's tolerance on its supply voltage (IEC 60034-1 asks for 5 %;
/// 10 % covers the nominal 230/240 V and 400/415 V pairs).
const SUPPLY_TOLERANCE: f64 = 1.10;

fn load_check(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    if !is_load(role) {
        return Sizing::Unchecked(String::new());
    }
    let stated_voltage = first_number(device, &["voltage_v", "rated_voltage_v"]);
    let stated_power = first_number(device, &["power_kw", "rated_power_kw"]);
    let stated_current = first_number(device, &["current_a", "load_current_a", "flc_a"]);
    if stated_voltage.is_none() && stated_power.is_none() && stated_current.is_none() {
        return Sizing::Unchecked("the device states no voltage or size, not checked".to_owned());
    }
    let Some(volts) = stated_voltage else {
        return Sizing::Unchecked(String::new());
    };
    let range = [
        "rated_voltage_v",
        "ue_v",
        "rated_voltage",
        "supply_voltage_v",
        "coil_voltage",
    ]
    .iter()
    .find_map(|k| {
        let r = match part.data.get(*k)? {
            Value::Text(t) => volt_range(t),
            v => number(v).map(|n| (n, n)),
        }?;
        (r.1 > 0.0).then_some((r, estimate_tag(part, k)))
    });
    match range {
        None => Sizing::Unchecked("the part states no supply voltage, not checked".to_owned()),
        Some(((lo, hi), est))
            if volts >= lo / SUPPLY_TOLERANCE && volts <= hi * SUPPLY_TOLERANCE =>
        {
            Sizing::Fits(format!(
                "made for {}{est}, the supply is {volts} V",
                span(lo, hi)
            ))
        }
        Some(((lo, hi), est)) => Sizing::TooSmall(format!(
            "made for {}{est}, the supply is {volts} V: the voltage does not fit",
            span(lo, hi)
        )),
    }
}

/// Device key for the voltage a power supply or drive is fed with. It is its
/// own key because `voltage_v` can mean the output of such a device (a 24 V
/// supply on a 230 V feeder), so it is never read as the input.
pub const INPUT_VOLTAGE_KEY: &str = "input_voltage_v";

pub fn takes_input_voltage(role: Option<Role>) -> bool {
    matches!(
        role,
        Some(Role::PowerSupply | Role::Drive | Role::SoftStarter)
    )
}

/// A supply or drive fed from a mains voltage outside what its part accepts.
/// Only the explicit `input_voltage_v` of the device is compared; a device
/// without it is left alone (as before) rather than guessed from `voltage_v`.
fn input_check(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    if !takes_input_voltage(role) {
        return Sizing::Unchecked(String::new());
    }
    let Some(volts) = first_number(device, &[INPUT_VOLTAGE_KEY]) else {
        return Sizing::Unchecked(String::new());
    };
    let range = [
        "input",
        "input_voltage",
        "rated_input_voltage",
        "supply_voltage_v",
    ]
    .iter()
    .find_map(|k| {
        let r = match part.data.get(*k)? {
            Value::Text(t) => volt_range(t),
            v => number(v).map(|n| (n, n)),
        }?;
        (r.1 > 0.0).then_some((r, estimate_tag(part, k)))
    });
    match range {
        None => Sizing::Unchecked("the part states no input voltage, not checked".to_owned()),
        Some(((lo, hi), est))
            if volts >= lo / SUPPLY_TOLERANCE && volts <= hi * SUPPLY_TOLERANCE =>
        {
            Sizing::Fits(format!(
                "input {}{est}, the feed is {volts} V",
                span(lo, hi)
            ))
        }
        Some(((lo, hi), est)) => Sizing::TooSmall(format!(
            "input {}{est}, the feed is {volts} V: the voltage does not fit",
            span(lo, hi)
        )),
    }
}

fn span(lo: f64, hi: f64) -> String {
    if (lo - hi).abs() < 1e-9 {
        format!("{hi} V")
    } else {
        format!("{lo} to {hi} V")
    }
}

/// How `part` is sized for `device`: current, then voltage rating, then
/// breaking capacity. One check that fails rules the part out; one that
/// cannot be made (the part is silent where the device states a value)
/// keeps it from being certain.
pub fn sizing(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
    let all = [
        current_sizing(part, device, role),
        voltage_check(part, device, role),
        breaking_check(part, device, role),
        load_check(part, device, role),
        input_check(part, device, role),
    ];
    let mut fits = Vec::new();
    let mut unchecked = Vec::new();
    for s in all {
        match s {
            Sizing::TooSmall(t) => return Sizing::TooSmall(t),
            Sizing::Fits(t) => fits.push(t),
            Sizing::Unchecked(t) if !t.is_empty() => unchecked.push(t),
            Sizing::Unchecked(_) => {}
        }
    }
    if !unchecked.is_empty() {
        Sizing::Unchecked(unchecked.join("; "))
    } else if !fits.is_empty() {
        Sizing::Fits(fits.join("; "))
    } else {
        Sizing::Unchecked(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voltage_texts_are_read() {
        assert_eq!(rated_volts("400 V"), Some(400.0));
        assert_eq!(rated_volts("3 x 400 V AC"), Some(400.0));
        assert_eq!(rated_volts("230/400 V"), Some(400.0));
        assert_eq!(rated_volts("0.6/1 kV"), Some(1000.0));
        assert_eq!(rated_volts("100 to 240 V AC"), Some(240.0));
        assert_eq!(rated_volts("12 kV"), Some(12000.0));
        assert_eq!(rated_volts("none"), None);
        assert_eq!(volt_range("230/400 V"), Some((230.0, 400.0)));
        assert_eq!(volt_range("100 to 240 V AC"), Some((100.0, 240.0)));
        assert_eq!(volt_range("400 V 50 Hz"), Some((400.0, 400.0)));
        assert_eq!(volt_range("50 Hz 400 V"), Some((400.0, 400.0)));
        assert_eq!(volt_range("400V, 50/60 Hz"), Some((400.0, 400.0)));
        assert_eq!(volt_range("24VDC"), Some((24.0, 24.0)));
        assert_eq!(volt_range("5 kVA"), None);
        assert_eq!(volt_range("230 V AC, 50/60 Hz"), Some((230.0, 230.0)));
        assert_eq!(volt_range("400 V / 50 Hz"), Some((400.0, 400.0)));
        assert_eq!(volt_range("16 A"), None);
        assert_eq!(volt_range("24"), None);
        assert_eq!(rated_volts("3 x 400 V 50 Hz"), Some(400.0));
    }
}
