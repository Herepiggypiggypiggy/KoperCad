//! The example floor plan: a small ground floor with its three circuits, as
//! two pages added to the open project in one step, so Undo takes it away.

use novo_checks::plan::{self, cable, rooms, route, switching};
use novo_core::{DeviceId, ModelError, PageId, Point, Result, Tx, Value};
use novo_interop::underlay as bg;

/// The walls and room names, drawn by us; millimetres in the house.
const DRAWING: &[u8] = include_bytes!("example.dxf");

const BOARD: (f64, f64) = (140.0, 24.0);
/// A circuit: its breaker's name, its protection and its points, `(symbol, x, y)` in page mm.
type Circuit = (
    &'static str,
    Protection,
    &'static [(&'static str, f64, f64)],
);
/// Breaker rating in A and cable in mm², planning values.
type Protection = (f64, f64);
const CIRCUITS: [Circuit; 3] = [
    (
        "Sockets living room",
        (16.0, 2.5),
        &[
            ("socket_double_earthed", 24.0, 96.0),
            ("socket_double_earthed", 52.0, 96.0),
            ("socket_double_earthed", 80.0, 96.0),
        ],
    ),
    (
        "Lighting",
        (10.0, 1.5),
        &[
            ("light_ceiling", 48.0, 56.0),
            ("switch_single", 68.0, 44.0),
            ("light_ceiling", 120.0, 36.0),
            ("light_ceiling", 120.0, 76.0),
            ("switch_single", 104.0, 60.0),
        ],
    ),
    (
        "Sockets kitchen",
        (16.0, 2.5),
        &[
            ("socket_earthed", 196.0, 36.0),
            ("socket_earthed", 196.0, 60.0),
        ],
    ),
];

/// A room of the drawing: name and two opposite corners in page mm, on the
/// inner faces of its walls.
type Room = (&'static str, (f64, f64), (f64, f64));
const ROOMS: [Room; 3] = [
    ("Living room", (14.0, 14.0), (134.0, 154.0)),
    ("Kitchen", (134.0, 14.0), (214.0, 74.0)),
    ("Hall", (134.0, 74.0), (214.0, 154.0)),
];
/// The lighting points that switch each other: letter and position.
const SWITCHING: [(&str, (f64, f64)); 5] = [
    ("a", (48.0, 56.0)),
    ("a", (68.0, 44.0)),
    ("b", (104.0, 60.0)),
    ("b", (120.0, 36.0)),
    ("b", (120.0, 76.0)),
];

/// Adds the board page and the floor plan page after `after`; returns the
/// floor plan page.
pub(super) fn build(tx: &mut Tx<'_>, after: Option<PageId>) -> Result<PageId> {
    let (board_page, _) = novo_editor::pages::add_page(tx, after)?;
    tx.update::<novo_core::Page>(board_page, |p| p.title = "Board".into())?;
    let mut breakers: Vec<DeviceId> = Vec::new();
    for (i, &(name, (amps, mm2), _)) in CIRCUITS.iter().enumerate() {
        let x = 60.0 + 40.0 * i as f64;
        let breaker = super::board::breaker(tx, board_page, x, name)?;
        tx.set_property(breaker, cable::KEY_RATED, Some(Value::Float(amps)))?;
        cable::set_section(tx, breaker, Some(mm2))?;
        breakers.push(breaker);
    }

    let (page, _) = novo_editor::pages::add_page(tx, Some(board_page))?;
    tx.update::<novo_core::Page>(page, |p| p.title = "Floor plan".into())?;
    tx.set_property(
        page,
        plan::KEY_SCALE,
        Some(Value::Float(plan::DEFAULT_SCALE)),
    )?;
    let drawing =
        bg::import_underlay(DRAWING, "ground-floor.dxf").map_err(|e| refused(e.to_string()))?;
    for (key, value) in drawing.properties {
        let value = if key == bg::KEY_SCALE {
            Value::Float(1.0 / plan::DEFAULT_SCALE)
        } else {
            value
        };
        tx.set_property(page, key, Some(value))?;
    }
    super::board::place(tx, page, "iec/installation/distribution_board", BOARD, None)?;
    let mut routes = Vec::new();
    for ((_, _, points), breaker) in CIRCUITS.iter().zip(&breakers) {
        let mut at = Vec::new();
        for &(kind, x, y) in *points {
            let symbol =
                super::board::place(tx, page, &format!("iec/installation/{kind}"), (x, y), None)?;
            let circuit = i64::try_from(breaker.raw()).map(Value::Int).ok();
            tx.set_property(symbol, plan::KEY_CIRCUIT, circuit)?;
            if let Some(&(letter, _)) = SWITCHING.iter().find(|s| s.1 == (x, y)) {
                let letter = Some(Value::Text(letter.into()));
                tx.set_property(symbol, switching::KEY_GROUP, letter)?;
            }
            at.push(Point::new(x, y));
        }
        routes.push(route::Route {
            circuit: breaker.raw(),
            points: route::suggest(Point::new(BOARD.0, BOARD.1), &at),
        });
    }
    let json = match route::set_routes(page, &routes) {
        novo_core::Command::SetProperty { value, .. } => value,
        _ => None,
    };
    tx.set_property(page, route::KEY_ROUTES, json)?;
    let outlines: Vec<rooms::Room> = ROOMS
        .iter()
        .map(|&(name, (x0, y0), (x1, y1))| rooms::Room {
            name: name.into(),
            points: vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
        })
        .collect();
    if let novo_core::Command::SetProperty { value, .. } = rooms::set_rooms(page, &outlines) {
        tx.set_property(page, rooms::KEY_ROOMS, value)?;
    }
    Ok(page)
}

fn refused(reason: String) -> ModelError {
    ModelError::Refused {
        what: "Example floor plan".into(),
        reason,
    }
}
