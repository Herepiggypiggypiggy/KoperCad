//! Free helpers of the editor.

use super::*;

/// The direction of the axis-parallel stretch from `a` towards `b`.
fn arm(a: Point, b: Point) -> Option<Direction> {
    if a.approx_eq(b, EPS) {
        None
    } else if (a.x - b.x).abs() < EPS {
        Some(if b.y > a.y {
            Direction::Down
        } else {
            Direction::Up
        })
    } else if (a.y - b.y).abs() < EPS {
        Some(if b.x > a.x {
            Direction::Right
        } else {
            Direction::Left
        })
    } else {
        None
    }
}

/// The part under the pointer: the placed symbol on `page` whose pins,
/// widened by a few millimetres, contain `p`; the smallest one wins so a
/// small part inside a big frame is still reachable.
pub(super) fn part_at(project: &Project, page: PageId, p: Point) -> Option<SymbolId> {
    const MARGIN: f64 = 6.0;
    project
        .page_contents(page)
        .symbols
        .into_iter()
        .filter_map(|id| {
            let s = project.symbol(id)?;
            let points: Vec<Point> = (0..s.pins.len() as u16)
                .filter_map(|i| s.pin_position(i))
                .chain([s.placement.origin])
                .collect();
            let min_x = points.iter().map(|q| q.x).fold(f64::MAX, f64::min) - MARGIN;
            let max_x = points.iter().map(|q| q.x).fold(f64::MIN, f64::max) + MARGIN;
            let min_y = points.iter().map(|q| q.y).fold(f64::MAX, f64::min) - MARGIN;
            let max_y = points.iter().map(|q| q.y).fold(f64::MIN, f64::max) + MARGIN;
            ((min_x..=max_x).contains(&p.x) && (min_y..=max_y).contains(&p.y))
                .then_some((id, (max_x - min_x) * (max_y - min_y)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Whether the segments `a`-`b` and `c`-`d` cross or come within `tolerance`.
pub(super) fn segments_touch(a: Point, b: Point, c: Point, d: Point, tolerance: f64) -> bool {
    let cross =
        |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    let near = |p: Point, a: Point, b: Point| {
        let (q, _) = geometry::closest_on_segment(p, a, b);
        (q.x - p.x).hypot(q.y - p.y) <= tolerance
    };
    near(a, c, d) || near(b, c, d) || near(c, a, b) || near(d, a, b)
}

/// The pin nearest `p`.
/// Whether the part that holds the start pin of `w` is in `selection`, itself or as its device.
pub(super) fn picked_part_selected(doc: &Document, w: &WireTool, selection: &[AnyId]) -> bool {
    let Some(Target::Endpoint(Endpoint::Pin { symbol, .. }, _)) = w.start else {
        return false;
    };
    let device = doc.project().symbol(symbol).and_then(|s| s.device());
    selection.iter().any(|id| match id {
        AnyId::Symbol(s) => *s == symbol,
        AnyId::Device(d) => Some(*d) == device,
        _ => false,
    })
}

pub(super) fn nearest_pin(pins: &[(u16, Point)], p: Point) -> (u16, Point) {
    pins.iter()
        .copied()
        .min_by(|a, b| {
            let d = |q: Point| (q.x - p.x).hypot(q.y - p.y);
            d(a.1).total_cmp(&d(b.1))
        })
        .expect("callers pass at least one pin")
}

/// The piece at the last bend of `path` (start, bends, pointer), or the T
/// piece at the pointer when it is on another wire: the branch points back
/// the way the wire came, the other two arms run along the wire joined.
pub(super) fn pending_piece(
    project: &Project,
    page: PageId,
    path: &[Point],
    on: Option<Target>,
) -> Option<WirePiece> {
    let n = path.len();
    if let Some(Target::Wire(w, at)) = on {
        let branch = arm(at, *path.get(n.checked_sub(2)?)?)?;
        let (_, seg) = geometry::wires_through(project, page, at)
            .into_iter()
            .find(|(id, _)| *id == w)?;
        let pts = geometry::wire_points(project, w)?;
        let (a, b) = (arm(at, pts[seg])?, arm(at, pts[seg + 1])?);
        return Some(WirePiece {
            at,
            arms: vec![branch, a, b],
        });
    }
    if n < 3 {
        return None;
    }
    let (prev, at, next) = (path[n - 3], path[n - 2], path[n - 1]);
    let arms = vec![arm(at, prev)?, arm(at, next)?];
    // Two arms on one line are a straight stretch, not a corner.
    (arms[0].vector() != -arms[1].vector()).then_some(WirePiece { at, arms })
}

/// The pin a target is, if it is one.
pub(super) fn pin_of(target: Target) -> Option<Endpoint> {
    match target {
        Target::Endpoint(e @ Endpoint::Pin { .. }, _) => Some(e),
        _ => None,
    }
}

/// The reason shown when a wire is started on nothing.
pub(super) const START_NOTICE: &str = "Start a wire on a pin, junction or wire";

/// The reason shown when a line would run back over the wire being drawn.
pub(super) const SELF_OVERLAP_NOTICE: &str = "A line cannot run back over the wire";

/// What dropping the single selected contact on `target` would link: the
/// contact, the coil it joins and the coil's tag. `None` for any other drop.
pub(super) fn link_target(
    project: &Project,
    selection: &[AnyId],
    target: AnyId,
) -> Option<(SymbolId, SymbolId, DeviceTag)> {
    let ([AnyId::Symbol(mine)], AnyId::Symbol(coil)) = (selection, target) else {
        return None;
    };
    let (a, b) = (project.symbol(*mine)?, project.symbol(coil)?);
    let (
        SymbolRole::Device { main: false, .. } | SymbolRole::Unassigned,
        SymbolRole::Device { device, main: true },
    ) = (&a.role, &b.role)
    else {
        return None;
    };
    if a.id == b.id || a.device() == Some(*device) {
        return None;
    }
    Some((*mine, coil, project.device(*device)?.tag.clone()))
}

/// What giving `device` the tag `tag` of another device would link: the
/// symbols of `device` and the first symbol of the device that has the tag
/// (its coil, when it has one). `None` when there is nothing to link.
pub(super) fn link_plan(
    project: &Project,
    device: DeviceId,
    tag: &DeviceTag,
) -> Option<(Vec<SymbolId>, SymbolId)> {
    let other = *project.devices_by_tag(tag).iter().find(|&&d| d != device)?;
    let mine: Vec<SymbolId> = project
        .symbols_of_device(device)
        .iter()
        .map(|s| s.id)
        .collect();
    let partner = project.symbols_of_device(other).first().map(|s| s.id)?;
    (!mine.is_empty()).then_some((mine, partner))
}

/// How far apart (mm, vertically) two symbols' origins may be and still count
/// as standing on the same row.
const ROW_TOLERANCE: f64 = 5.0;

/// What clearing the tag of `device` joins: its symbols and the device on its
/// left. Left means the nearest symbol of another device, on the same page,
/// whose origin is further left than the device's leftmost symbol and no more
/// than [`ROW_TOLERANCE`] above or below it. A tie in distance goes to the
/// closer row, then the lower symbol id. Following the chain makes K1, K2, K3
/// side by side all end up on K1 when K2 and K3 are cleared. The reason when
/// there is nothing on the left is plain words.
pub(super) fn join_left_plan(
    project: &Project,
    device: DeviceId,
) -> Result<(Vec<SymbolId>, SymbolId, DeviceId), String> {
    let mine: Vec<&SymbolInstance> = project.symbols_of_device(device);
    let Some(anchor) = mine
        .iter()
        .min_by(|a, b| {
            a.placement
                .origin
                .x
                .total_cmp(&b.placement.origin.x)
                .then(a.id.cmp(&b.id))
        })
        .copied()
    else {
        return Err("A tag cannot be empty: nothing is drawn for this device to join".into());
    };
    let origin = anchor.placement.origin;
    let found = project
        .page_contents(anchor.page)
        .symbols
        .into_iter()
        .filter_map(|id| project.symbol(id))
        .filter_map(|s| match s.role {
            SymbolRole::Device { device: d, .. } if d != device => Some((s, d)),
            _ => None,
        })
        .filter(|(s, _)| {
            let o = s.placement.origin;
            o.x < origin.x && (o.y - origin.y).abs() <= ROW_TOLERANCE
        })
        .min_by(|(a, _), (b, _)| {
            let key = |s: &SymbolInstance| {
                (
                    origin.x - s.placement.origin.x,
                    (s.placement.origin.y - origin.y).abs(),
                )
            };
            let (ka, kb) = (key(a), key(b));
            ka.0.total_cmp(&kb.0)
                .then(ka.1.total_cmp(&kb.1))
                .then(a.id.cmp(&b.id))
        });
    match found {
        Some((s, d)) => Ok((mine.iter().map(|s| s.id).collect(), s.id, d)),
        None => Err(
            "A tag cannot be empty: there is no device on its left to join (clear it \
             only next to the device it belongs to)"
                .into(),
        ),
    }
}

/// Whether `device` already has two or more symbols side by side on one row
/// of a page: clearing its tag there has nothing left to join, because they
/// are one device already (a drag of contacts places them that way).
pub(super) fn already_joined(project: &Project, device: DeviceId) -> bool {
    let mine = project.symbols_of_device(device);
    mine.iter().any(|a| {
        mine.iter().any(|b| {
            a.id != b.id
                && a.page == b.page
                && (a.placement.origin.y - b.placement.origin.y).abs() <= ROW_TOLERANCE
        })
    })
}

/// Starts of the notices that say an edit worked.
pub(super) const SUCCESS_NOTICES: &[&str] = &["Linked to", "Merge "];

/// The reason shown when a line would lie over another wire.
/// Why a wire between these two ends is refused: the two pins are already
/// wired together, or both are pins of one device with at most two pins
/// (a wire across it shorts it). `replacing` is the wire being moved, which
/// does not count.
pub(super) fn redundant_wire_reason(
    project: &Project,
    replacing: Option<WireId>,
    start: Target,
    end: Target,
) -> Option<String> {
    let pin = |t: Target| match t {
        Target::Endpoint(Endpoint::Pin { symbol, pin }, _) => Some(PinRef::new(symbol, pin)),
        _ => None,
    };
    let (a, b) = (pin(start)?, pin(end)?);
    if a.symbol == b.symbol && project.symbol(a.symbol).is_some_and(|s| s.pins.len() <= 2) {
        return Some("A wire across one device would short it".into());
    }
    let twin = project.wires().any(|w| {
        Some(w.id) != replacing
            && matches!((w.from.as_pin(), w.to.as_pin()),
                (Some(f), Some(t)) if (f, t) == (a, b) || (f, t) == (b, a))
    });
    twin.then(|| "These pins are already wired together".into())
}

pub(super) fn overlap_notice(_refusal: &Refusal) -> String {
    "Overlaps another wire".into()
}

/// What a wiring target is, in a few words: a pin by its device tag and pin
/// name, a junction, or a wire by its number.
/// The pins of the page's symbols that have no wire on them.
pub fn free_pins(project: &novo_core::Project, page: PageId) -> Vec<Point> {
    let mut out = Vec::new();
    for &sid in &project.page_contents(page).symbols {
        let Some(sym) = project.symbol(sid) else {
            continue;
        };
        for pin in 0..sym.pins.len() {
            let pin = pin as u16;
            if let Some(q) = sym.pin_position(pin)
                && project.wires_at(Endpoint::pin(sid, pin)).next().is_none()
            {
                out.push(q);
            }
        }
    }
    out
}

pub(crate) fn target_label(project: &novo_core::Project, target: Target) -> Option<String> {
    match target {
        Target::Endpoint(Endpoint::Pin { symbol, pin }, _) => {
            let s = project.symbol(symbol)?;
            let name = &s.pins.get(pin as usize)?.name;
            Some(match s.device().and_then(|d| project.device(d)) {
                Some(d) if !d.tag.is_empty() => format!("{} {name}", d.tag),
                _ => name.clone(),
            })
        }
        Target::Endpoint(Endpoint::Junction { .. }, _) => Some("Junction".into()),
        Target::Endpoint(Endpoint::Free { .. }, _) => None,
        Target::Wire(w, _) => Some(match project.wire(w)?.number.as_deref() {
            Some(n) if !n.is_empty() => format!("Wire {n}"),
            _ => "Wire".into(),
        }),
    }
}

/// `-K1 A2 to -M1 U1` for a facing pair.
pub(super) fn pair_name(project: &novo_core::Project, w: &edit::FacingWire) -> String {
    let end = |e: novo_core::Endpoint| {
        e.as_pin()
            .and_then(|r| {
                let s = project.symbol(r.symbol)?;
                let tag = s
                    .device()
                    .and_then(|d| project.device(d))
                    .map_or_else(String::new, |d| format!("{} ", d.tag));
                Some(format!("{tag}{}", s.pins.get(r.pin as usize)?.name))
            })
            .unwrap_or_default()
    };
    format!("{} to {}", end(w.from), end(w.to))
}

/// The status line for pairs that were not wired on their own.
pub(super) fn held_notice(
    project: &novo_core::Project,
    doubts: &[String],
    refused: &[&edit::HeldWire],
    doubt_lead: &str,
) -> Option<String> {
    let mut parts = Vec::new();
    if !doubts.is_empty() {
        parts.push(format!("{doubt_lead}: {}", doubts.join("; ")));
    }
    if !refused.is_empty() {
        let list: Vec<String> = refused
            .iter()
            .map(|h| format!("{} ({})", pair_name(project, &h.wire), h.reason))
            .collect();
        parts.push(format!(
            "Not wired: {}. Draw it with W if you mean it",
            list.join("; ")
        ));
    }
    (!parts.is_empty()).then(|| parts.join(". "))
}

/// The moved symbols as they would be with the pointer at `cursor`.
pub(super) fn move_ghosts(
    project: &novo_core::Project,
    m: &MoveTool,
    cursor: Point,
    grid: f64,
) -> Vec<SymbolInstance> {
    let delta = cursor - m.from;
    let mut ghosts: Vec<SymbolInstance> = m
        .ids
        .iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => project.symbol(*s).cloned(),
            _ => None,
        })
        .collect();
    for g in &mut ghosts {
        g.placement.origin = g.placement.origin + delta;
    }
    let pivot = edit::pivot(project, &m.ids, grid).map(|c| c + delta);
    if let Some(c) = pivot {
        for g in &mut ghosts {
            for _ in 0..m.turns {
                g.placement.origin = c + Rotation::R90.apply(g.placement.origin - c);
                g.placement.rotation = g.placement.rotation.then(Rotation::R90);
            }
            if m.mirrored {
                g.placement.origin =
                    Point::new(2.0 * c.x - g.placement.origin.x, g.placement.origin.y);
                g.placement.rotation =
                    Rotation::from_degrees(-i32::from(g.placement.rotation.degrees()))
                        .expect("quarter turn");
                g.placement.mirrored = !g.placement.mirrored;
            }
        }
    }
    // Drawn where the drop will leave them: on the grid.
    if grid > 0.0 {
        for g in &mut ghosts {
            g.placement.origin = snap(g.placement.origin, grid);
        }
    }
    ghosts
}
