//! Rooms of a floor plan page: a named outline, its floor area and the
//! points inside it.

use novo_core::{Command, Page, PageId, Project, Value};
use serde::{Deserialize, Serialize};

use super::{points, scale_of, switching};
use novo_symbols::Pack;

/// Page property holding the rooms, as JSON text.
pub const KEY_ROOMS: &str = "plan.rooms";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub name: String,
    /// Corners in page millimetres; the outline closes by itself.
    pub points: Vec<(f64, f64)>,
}

impl Room {
    /// Floor area in square metres at a drawing scale of 1:`scale`.
    pub fn area_m2(&self, scale: f64) -> f64 {
        let mut twice = 0.0;
        for (i, a) in self.points.iter().enumerate() {
            let b = self.points[(i + 1) % self.points.len()];
            twice += a.0 * b.1 - b.0 * a.1;
        }
        let m_per_mm = scale / 1000.0;
        twice.abs() / 2.0 * m_per_mm * m_per_mm
    }

    /// Whether a page position is inside the outline.
    pub fn contains(&self, at: (f64, f64)) -> bool {
        let mut inside = false;
        for (i, a) in self.points.iter().enumerate() {
            let b = self.points[(i + 1) % self.points.len()];
            if (a.1 > at.1) != (b.1 > at.1) && at.0 < a.0 + (at.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)
            {
                inside = !inside;
            }
        }
        inside
    }

    /// Whether `p` is in the room or on its outline: a socket sits on a wall.
    pub fn holds(&self, p: (f64, f64)) -> bool {
        self.contains(p) || self.on_outline(p)
    }

    /// Within half a millimetre of page of a side of the room.
    fn on_outline(&self, p: (f64, f64)) -> bool {
        self.points.iter().enumerate().any(|(i, &a)| {
            let b = self.points[(i + 1) % self.points.len()];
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
}

/// The room a point is counted in: the one around it, else the first with a
/// side under it.
pub fn room_of(rooms: &[Room], at: (f64, f64)) -> Option<usize> {
    rooms
        .iter()
        .position(|r| r.contains(at))
        .or_else(|| rooms.iter().position(|r| r.holds(at)))
}

/// The rooms of a page. A damaged property reads as none.
pub fn rooms(page: &Page) -> Vec<Room> {
    let Some(Value::Text(json)) = page.properties.get(KEY_ROOMS) else {
        return Vec::new();
    };
    let mut rooms: Vec<Room> = serde_json::from_str(json).unwrap_or_default();
    rooms.retain(|r| {
        r.points.len() >= 3 && r.points.iter().all(|p| p.0.is_finite() && p.1.is_finite())
    });
    rooms
}

/// The command that stores the rooms of a page.
pub fn set_rooms(page: PageId, rooms: &[Room]) -> Command {
    let text = serde_json::to_string(rooms).unwrap_or_default();
    Command::SetProperty {
        target: page.into(),
        key: KEY_ROOMS.into(),
        value: (!rooms.is_empty()).then_some(Value::Text(text)),
    }
}

/// `Room 1`, `Room 2`, ...: the first not taken on the page.
pub fn free_name(rooms: &[Room]) -> String {
    (1..)
        .map(|n| format!("Room {n}"))
        .find(|name| rooms.iter().all(|r| &r.name != name))
        .unwrap_or_default()
}

/// A room of the project with what stands in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub page: PageId,
    pub name: String,
    pub area_m2: f64,
    pub sockets: usize,
    pub lights: usize,
    pub switches: usize,
}

/// Every room of every plan page, in page and drawing order. A double socket
/// is one socket outlet here, as in the circuit table.
pub fn summaries(project: &Project) -> Vec<Summary> {
    let mut out = Vec::new();
    for page in project.pages() {
        let Some(scale) = scale_of(page) else {
            continue;
        };
        let drawn = rooms(page);
        for (index, room) in drawn.iter().enumerate() {
            let mut summary = Summary {
                page: page.id,
                area_m2: room.area_m2(scale),
                name: room.name.clone(),
                sockets: 0,
                lights: 0,
                switches: 0,
            };
            for p in points(project, Some(page.id)) {
                let at = (p.placement.origin.x, p.placement.origin.y);
                if room_of(&drawn, at) != Some(index) {
                    continue;
                }
                let path = Pack::path_of(&p.symbol.0);
                if path.starts_with("installation/socket") {
                    summary.sockets += 1;
                }
                match switching::kind(p) {
                    Some(switching::Kind::Light) => summary.lights += 1,
                    Some(_) => summary.switches += 1,
                    None => {}
                }
            }
            out.push(summary);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_knows_its_area_and_what_is_inside() {
        // An L shape on paper at 1:50: 80 x 60 mm less a 40 x 20 mm notch.
        let room = Room {
            name: "Kitchen".into(),
            points: vec![
                (0.0, 0.0),
                (80.0, 0.0),
                (80.0, 40.0),
                (40.0, 40.0),
                (40.0, 60.0),
                (0.0, 60.0),
            ],
        };
        // 4000 mm² of paper, 0.05 m a millimetre.
        assert!((room.area_m2(50.0) - 10.0).abs() < 1e-9);
        assert!(room.contains((20.0, 50.0)));
        assert!(!room.contains((60.0, 50.0)));
    }
}
