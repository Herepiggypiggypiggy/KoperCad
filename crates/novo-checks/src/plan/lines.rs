//! Walls of a floor plan page, for those who have no DXF drawing, and
//! moving a corner of a wall or cable route.

use novo_core::{Command, Page, PageId, Value};

use super::rooms::{self, Room};
use super::route::{self, Route};

/// Page property holding the walls, as JSON text: one list of corners each.
pub const KEY_WALLS: &str = "plan.walls";

/// A click this close to a corner takes it (page mm).
const GRAB_MM: f64 = 4.0;
/// Corners this close to each other are one and move together (page mm).
const SAME_MM: f64 = 0.5;

pub type Wall = Vec<(f64, f64)>;

/// The walls of a page. A damaged property reads as none.
pub fn walls(page: &Page) -> Vec<Wall> {
    let Some(Value::Text(json)) = page.properties.get(KEY_WALLS) else {
        return Vec::new();
    };
    let mut walls: Vec<Wall> = serde_json::from_str(json).unwrap_or_default();
    walls.retain(|w| w.len() >= 2 && w.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
    walls
}

/// The command that stores the walls of a page.
pub fn set_walls(page: PageId, walls: &[Wall]) -> Command {
    let text = serde_json::to_string(walls).unwrap_or_default();
    Command::SetProperty {
        target: page.into(),
        key: KEY_WALLS.into(),
        value: (!walls.is_empty()).then_some(Value::Text(text)),
    }
}

/// Moves the corner nearest to `from` to `to`, on the walls and routes of
/// the page alike. Empty when no corner is near `from`.
pub fn move_corner(page: &Page, from: (f64, f64), to: (f64, f64)) -> Vec<Command> {
    let mut walls = walls(page);
    let mut routes: Vec<Route> = route::routes(page);
    let mut outlines: Vec<Room> = rooms::rooms(page);
    let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let nearest = walls
        .iter()
        .flatten()
        .chain(routes.iter().flat_map(|r| &r.points))
        .chain(outlines.iter().flat_map(|r| &r.points))
        .copied()
        .min_by(|&a, &b| far(a, from).total_cmp(&far(b, from)))
        .filter(|&p| far(p, from) <= GRAB_MM);
    let Some(corner) = nearest else {
        return Vec::new();
    };
    let (mut in_walls, mut in_routes, mut in_rooms) = (false, false, false);
    for p in walls.iter_mut().flatten() {
        if far(*p, corner) <= SAME_MM {
            *p = to;
            in_walls = true;
        }
    }
    for p in routes.iter_mut().flat_map(|r| &mut r.points) {
        if far(*p, corner) <= SAME_MM {
            *p = to;
            in_routes = true;
        }
    }
    for p in outlines.iter_mut().flat_map(|r| &mut r.points) {
        if far(*p, corner) <= SAME_MM {
            *p = to;
            in_rooms = true;
        }
    }
    let mut commands = Vec::new();
    if in_walls {
        commands.push(set_walls(page.id, &walls));
    }
    if in_routes {
        commands.push(route::set_routes(page.id, &routes));
    }
    if in_rooms {
        commands.push(rooms::set_rooms(page.id, &outlines));
    }
    commands
}
