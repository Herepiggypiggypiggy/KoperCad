//! Baths and showers on a floor plan, the zones around them and what may
//! stand in those, after NEN 1010 part 701.
//!
//! Zone 1 is above the bath or shower tray, or within 1.2 m of the water
//! outlet of a shower without a tray. Zone 2 is the 0.6 m around a bath or
//! tray. Both are judged up to 2.25 m high. With a shower head fixed higher
//! they reach up to the head, which the plan does not know; the panel says so.
//! A fixed partition wall cuts off the zones (NEN 1010 figure 701.1). Only the
//! outlines of drawn rooms count as such walls; screens and single wall lines
//! do not, so a plan with those can be marked stricter than it is.

use std::collections::BTreeSet;

use novo_core::{Command, Page, PageId, Project, SymbolId, SymbolRole, Value};
use novo_symbols::Pack;
use serde::{Deserialize, Serialize};

use super::{circuit_of, points, rooms, scale_of, switching};
use crate::protection::earth_fault::{self, Supply};
use crate::protection::rcd;

/// Page property holding the baths and showers, as JSON text.
pub const KEY_WET: &str = "plan.wet";
/// How far zone 2 reaches around a bath or tray, mm in the room.
pub const ZONE_2_MM: f64 = 600.0;
/// Radius of zone 1 around the outlet of a shower without a tray, mm.
pub const OPEN_SHOWER_MM: f64 = 1200.0;
/// Height the zones reach, mm above the floor.
pub const ZONE_HEIGHT_MM: f64 = 2250.0;
/// Largest rated residual current for circuits of a bathroom.
const BATHROOM_RCD_MA: f64 = 30.0;

/// A bath, shower tray or open shower; positions in page millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Wet {
    /// Bath or shower tray: two opposite corners.
    Tray { a: (f64, f64), b: (f64, f64) },
    /// Shower without a tray: its water outlet.
    Open { at: (f64, f64) },
}

impl Wet {
    /// The zone (1 or 2) a page position is in, at a scale of 1:`scale`.
    pub fn zone(&self, p: (f64, f64), scale: f64) -> Option<u8> {
        match *self {
            Wet::Tray { a, b } => {
                let outside = |v: f64, x: f64, y: f64| (x.min(y) - v).max(v - x.max(y)).max(0.0);
                let d = outside(p.0, a.0, b.0).hypot(outside(p.1, a.1, b.1)) * scale;
                if d <= 0.0 {
                    Some(1)
                } else {
                    (d <= ZONE_2_MM).then_some(2)
                }
            }
            Wet::Open { at } => {
                ((p.0 - at.0).hypot(p.1 - at.1) * scale <= OPEN_SHOWER_MM).then_some(1)
            }
        }
    }

    pub fn centre(&self) -> (f64, f64) {
        match *self {
            Wet::Tray { a, b } => ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
            Wet::Open { at } => at,
        }
    }
}

/// The baths and showers of a page. A damaged property reads as none.
pub fn wet(page: &Page) -> Vec<Wet> {
    let Some(Value::Text(json)) = page.properties.get(KEY_WET) else {
        return Vec::new();
    };
    serde_json::from_str(json).unwrap_or_default()
}

/// The command that stores the baths and showers of a page.
pub fn set_wet(page: PageId, wet: &[Wet]) -> Command {
    let text = serde_json::to_string(wet).unwrap_or_default();
    Command::SetProperty {
        target: page.into(),
        key: KEY_WET.into(),
        value: (!wet.is_empty()).then_some(Value::Text(text)),
    }
}

/// Whether `p` is in the room or on its outline. A shower's outlet usually
/// sits on a wall, so both rooms of that wall count as its own.
fn holds(room: &rooms::Room, p: (f64, f64)) -> bool {
    room.contains(p) || on_outline(room, p)
}

/// Whether `at` is in another room than the bath or shower at `centre`. A
/// point on the outline of the bath's own room is still on its side.
fn walled_off(rooms: &[rooms::Room], centre: (f64, f64), at: (f64, f64)) -> bool {
    let (home, other): (Vec<_>, Vec<_>) = rooms.iter().partition(|r| holds(r, centre));
    !home.is_empty() && !home.iter().any(|r| holds(r, at)) && other.iter().any(|r| r.contains(at))
}

/// Within half a millimetre of page of a side of the room.
fn on_outline(room: &rooms::Room, p: (f64, f64)) -> bool {
    room.points.iter().enumerate().any(|(i, &a)| {
        let b = room.points[(i + 1) % room.points.len()];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        let t = if length > 0.0 {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy) <= 0.5
    })
}

/// What the zones and the RCD rule say about the plan: text and the points it
/// is about.
pub fn problems(project: &Project) -> Vec<(String, Vec<SymbolId>)> {
    let mut out = Vec::new();
    let mut bathroom_circuits = BTreeSet::new();
    for page in project.pages() {
        let Some(scale) = scale_of(page) else {
            continue;
        };
        let wet = wet(page);
        if wet.is_empty() {
            continue;
        }
        let drawn = rooms::rooms(page);
        let bathrooms: Vec<&rooms::Room> = drawn
            .iter()
            .filter(|r| wet.iter().any(|w| holds(r, w.centre())))
            .collect();
        for point in points(project, Some(page.id)) {
            let at = (point.placement.origin.x, point.placement.origin.y);
            let zone = wet
                .iter()
                .filter(|w| !walled_off(&drawn, w.centre(), at))
                .filter_map(|w| w.zone(at, scale))
                .min();
            let in_bathroom = zone.is_some() || bathrooms.iter().any(|r| r.contains(at));
            if in_bathroom && let Some(circuit) = circuit_of(project, point) {
                bathroom_circuits.insert(circuit);
            }
            let above = switching::height_of(point).is_some_and(|h| h > ZONE_HEIGHT_MM);
            let Some(zone) = zone.filter(|_| !above) else {
                continue;
            };
            let path = Pack::path_of(&point.symbol.0);
            let socket =
                path.starts_with("installation/socket") || path == "installation/data_outlet";
            let what = match (socket, switching::kind(point), zone) {
                (true, _, 1) => Some(
                    "no socket outlet in zone 1, only SELV or PELV up to 25 V AC or 60 V DC with \
                     its source outside the zone (NEN 1010 701.512.102)",
                ),
                (true, _, _) => Some(
                    "no socket outlet in zone 2, unless it is a shaver socket, SELV or PELV \
                     (NEN 1010 701.512.102)",
                ),
                (_, Some(switching::Kind::Light), 1) => Some(
                    "in zone 1 only a fixed light made for it, IPX4 or better, SELV or PELV \
                     up to 25 V AC or 60 V DC (NEN 1010 701.550.101, 701.512.2)",
                ),
                (_, Some(switching::Kind::Light), _) => {
                    Some("in zone 2 the light needs at least IPX4 (NEN 1010 701.512.2)")
                }
                (_, Some(_), 1) => Some(
                    "no switch in zone 1, only SELV or PELV up to 25 V AC or 60 V DC with its \
                     source outside the zone (NEN 1010 701.512.102)",
                ),
                (_, Some(_), _) => {
                    Some("in zone 2 the switch needs at least IPX4 (NEN 1010 701.512.2)")
                }
                _ => None,
            };
            if let Some(what) = what {
                let tag = match point.role {
                    SymbolRole::Device { device, .. } => project.device(device),
                    _ => None,
                }
                .map_or_else(String::new, |d| {
                    d.tag.to_string().trim_start_matches('-').to_owned()
                });
                out.push((format!("{tag}: {what}"), vec![point.id]));
            }
        }
    }
    if bathroom_circuits.is_empty() {
        return out;
    }
    let netlist = project.netlist();
    let studied = earth_fault::study(project, &netlist);
    for circuit in super::circuits(project) {
        if !bathroom_circuits.contains(&circuit.device) {
            continue;
        }
        let checked = studied.iter().find(|s| s.device == circuit.device);
        // The study leaves out a breaker with no rating or no wires, so only
        // the residual current on the breaker itself can be read then.
        let own = crate::calc_checks::device_number(project, circuit.device, rcd::RCD_MA)
            .is_some_and(|ma| ma > 0.0 && ma <= BATHROOM_RCD_MA);
        let text = match checked {
            Some(c) if c.protected_by_rcd(BATHROOM_RCD_MA) => continue,
            Some(_) => "feeds a bathroom without an RCD of 30 mA or less",
            None if own => continue,
            None => match earth_fault::supply_of(project, &netlist, circuit.device) {
                // SELV and PELV circuits need no RCD (701.415.1).
                Supply::ExtraLow => continue,
                Supply::AboveExtraLow => {
                    "feeds a bathroom above extra-low voltage (over 50 V AC or 120 V DC) and the \
                     RCD check does not cover it: check its protection"
                }
                Supply::Other => {
                    "feeds a bathroom and the RCD check could not run (it needs a rated \
                     current and wires on the breaker): check that it has an RCD of 30 mA or less"
                }
            },
        };
        out.push((
            format!(
                "{}: {text} (NEN 1010 701.415.1)",
                circuit.tag.trim_start_matches('-')
            ),
            circuit.points,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_follow_the_distance_in_the_room() {
        // A 1.7 x 0.75 m bath at 1:50.
        let bath = Wet::Tray {
            a: (10.0, 10.0),
            b: (44.0, 25.0),
        };
        assert_eq!(bath.zone((20.0, 20.0), 50.0), Some(1));
        // 11 mm of paper is 0.55 m, 13 mm is 0.65 m.
        assert_eq!(bath.zone((55.0, 20.0), 50.0), Some(2));
        assert_eq!(bath.zone((57.0, 20.0), 50.0), None);
        // Corners are round: 0.45 m along both is 0.64 m away.
        assert_eq!(bath.zone((53.0, 34.0), 50.0), None);
        let open = Wet::Open { at: (10.0, 10.0) };
        assert_eq!(open.zone((33.0, 10.0), 50.0), Some(1));
        assert_eq!(open.zone((35.0, 10.0), 50.0), None);
    }
}
