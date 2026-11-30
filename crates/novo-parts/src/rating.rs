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
    keys.iter()
        .find_map(|k| device.properties.get(*k).and_then(number))
        .filter(|v| *v > 0.0)
}

/// Full-load current of a three-phase motor of `kw` at `volts`, from typical
/// efficiency and power factor for its size (IEC 60034-30-1, four pole).
pub fn motor_current(kw: f64, volts: f64) -> f64 {
    let (eta, cos_phi) = if kw <= 5.5 {
        (0.85, 0.80)
    } else if kw <= 22.0 {
        (0.90, 0.84)
    } else {
        (0.93, 0.86)
    };
    kw * 1000.0 / (3f64.sqrt() * volts * eta * cos_phi)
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

/// How `part` is sized for `device`.
pub fn sizing(part: &CatalogPart, device: &Device, role: Option<Role>) -> Sizing {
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
