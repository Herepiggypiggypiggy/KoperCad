//! Adapter part 4: facts from the drawn geometry (B02 facing points and blockers, B03 stacked
//! terminals, B10 crossings). Positions are in hundredths of a millimetre.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{Direction, Endpoint, PageId, Project, SymbolId, SymbolRole, TerminalId, WireId};

use super::{Blocker, Crossing, Dir, FacingPoint, Model, Pos, Rect, StackedTerminals};

fn pos(p: novo_core::Point) -> Pos {
    ((p.x * 100.0).round() as i64, (p.y * 100.0).round() as i64)
}

fn dir(d: Direction) -> Dir {
    match d {
        Direction::Up => Dir::Up,
        Direction::Down => Dir::Down,
        Direction::Left => Dir::Left,
        Direction::Right => Dir::Right,
    }
}

/// Distance along the shared axis when `a` points at `b`.
fn toward(a: Pos, d: Dir, b: Pos) -> Option<i64> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    match d {
        Dir::Right if dy == 0 && dx > 0 => Some(dx),
        Dir::Left if dy == 0 && dx < 0 => Some(-dx),
        Dir::Down if dx == 0 && dy > 0 => Some(dy),
        Dir::Up if dx == 0 && dy < 0 => Some(-dy),
        _ => None,
    }
}

type Seg = (Pos, Pos);

/// Hull of the pins of a symbol: its body as far as the model knows it.
fn hull(points: &[Pos]) -> Option<Rect> {
    if points.len() < 2 {
        return None;
    }
    let r = Rect {
        x0: points.iter().map(|p| p.0).min()?,
        y0: points.iter().map(|p| p.1).min()?,
        x1: points.iter().map(|p| p.0).max()?,
        y1: points.iter().map(|p| p.1).max()?,
    };
    (r.x0 != r.x1 || r.y0 != r.y1).then_some(r)
}

fn strictly_between(a: Pos, b: Pos, r: &Rect) -> bool {
    if a.0 == b.0 {
        a.0 >= r.x0 && a.0 <= r.x1 && a.1.min(b.1) < r.y1 && a.1.max(b.1) > r.y0
    } else {
        a.1 >= r.y0 && a.1 <= r.y1 && a.0.min(b.0) < r.x1 && a.0.max(b.0) > r.x0
    }
}

pub(super) fn fill(project: &Project, model: &mut Model) {
    let numbers: BTreeMap<PageId, u32> = project
        .pages()
        .enumerate()
        .map(|(i, p)| (p.id, p.name.trim().parse().unwrap_or(i as u32 + 1)))
        .collect();
    let mut wired: BTreeSet<Endpoint> = BTreeSet::new();
    for w in project.wires() {
        wired.insert(w.from);
        wired.insert(w.to);
    }

    // B02: every pin with a direction is a facing point; pin hulls of symbols block.
    let mut next_id = 1u64;
    let mut hulls: BTreeMap<SymbolId, (u32, Rect)> = BTreeMap::new();
    for s in project.symbols() {
        let page = numbers.get(&s.page).copied().unwrap_or(0);
        let all: Vec<Pos> = (0..s.pins.len())
            .filter_map(|i| s.pin_position(i as u16).map(pos))
            .collect();
        if let Some(r) = hull(&all) {
            hulls.insert(s.id, (page, r));
            model.blockers.push(Blocker { page, rect: r });
        }
        for i in 0..s.pins.len() {
            let i = i as u16;
            let (Some(at), Some(d)) = (s.pin_position(i), s.pin_direction(i)) else {
                continue;
            };
            let label = match &s.role {
                SymbolRole::Device { device, .. } => project
                    .device(*device)
                    .map(|d| format!("{}:{}", d.tag, s.pins[usize::from(i)].name)),
                SymbolRole::Terminal { .. } => s
                    .terminal_of_pin(i)
                    .and_then(|t| project.terminal(t))
                    .and_then(|t| {
                        project
                            .device(t.strip)
                            .map(|d| format!("{}:{} (terminal)", d.tag, t.name))
                    }),
                SymbolRole::PotentialFeed { potential } => project
                    .potential(*potential)
                    .map(|p| format!("feed {}", p.name)),
                _ => None,
            }
            .unwrap_or_else(|| format!("{}:{}", s.symbol.0, s.pins[usize::from(i)].name));
            model.facing_points.push(FacingPoint {
                id: next_id,
                label,
                page,
                at: pos(at),
                dir: dir(d),
                wired: wired.contains(&Endpoint::pin(s.id, i)),
            });
            next_id += 1;
        }
    }

    stacked(project, &numbers, &wired, &hulls, model);
    crossings(project, &numbers, model);
}

/// B03: terminals of one strip and position on consecutive levels.
fn stacked(
    project: &Project,
    numbers: &BTreeMap<PageId, u32>,
    wired: &BTreeSet<Endpoint>,
    hulls: &BTreeMap<SymbolId, (u32, Rect)>,
    model: &mut Model,
) {
    // Terminal -> its pins (symbol, pin index).
    let mut pins_of: BTreeMap<TerminalId, Vec<(SymbolId, u16)>> = BTreeMap::new();
    let core_wires: BTreeSet<WireId> = project
        .cables()
        .flat_map(|c| c.cores.iter().filter_map(|k| k.wire))
        .collect();
    for s in project.symbols() {
        if !matches!(s.role, SymbolRole::Terminal { .. }) {
            continue;
        }
        for i in 0..s.pins.len() {
            if let Some(t) = s.terminal_of_pin(i as u16) {
                pins_of.entry(t).or_default().push((s.id, i as u16));
            }
        }
    }
    let mut groups: BTreeMap<(novo_core::DeviceId, i64), Vec<&novo_core::Terminal>> =
        BTreeMap::new();
    for t in project.terminals() {
        groups.entry((t.strip, t.order)).or_default().push(t);
    }
    let has_core = |t: TerminalId| {
        pins_of.get(&t).is_some_and(|ps| {
            project.wires().any(|w| {
                core_wires.contains(&w.id)
                    && ps
                        .iter()
                        .any(|&(s, i)| w.from == Endpoint::pin(s, i) || w.to == Endpoint::pin(s, i))
            })
        })
    };
    for ((strip, _), mut ts) in groups {
        ts.sort_by_key(|t| t.level);
        for pair in ts.windows(2) {
            let (up, lo) = (pair[0], pair[1]);
            if lo.level != up.level + 1 {
                continue;
            }
            let (Some(pu), Some(pl)) = (pins_of.get(&up.id), pins_of.get(&lo.id)) else {
                continue;
            };
            let strip_tag = project
                .device(strip)
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            let (page, nothing_between) = between(project, pu, pl, wired, hulls, numbers);
            let Some(page) = page else { continue };
            model.stacked_terminals.push(StackedTerminals {
                strip: strip_tag,
                upper: up.name.clone(),
                lower: lo.name.clone(),
                page,
                nothing_between,
                field_device_cores_drawn: has_core(up.id) || has_core(lo.id),
            });
        }
    }
}

/// Page and whether the field sides of two terminals face each other with nothing between.
fn between(
    project: &Project,
    upper: &[(SymbolId, u16)],
    lower: &[(SymbolId, u16)],
    wired: &BTreeSet<Endpoint>,
    hulls: &BTreeMap<SymbolId, (u32, Rect)>,
    numbers: &BTreeMap<PageId, u32>,
) -> (Option<u32>, bool) {
    // Drawn in one symbol: nothing can be between.
    for &(a, _) in upper {
        if lower.iter().any(|&(b, _)| a == b) {
            let page = project
                .symbol(a)
                .and_then(|s| numbers.get(&s.page).copied());
            return (page, true);
        }
    }
    for &(sa, ia) in upper {
        for &(sb, ib) in lower {
            let (Some(a), Some(b)) = (project.symbol(sa), project.symbol(sb)) else {
                continue;
            };
            if a.page != b.page {
                continue;
            }
            let (Some(pa), Some(da), Some(pb), Some(db)) = (
                a.pin_position(ia).map(pos),
                a.pin_direction(ia).map(dir),
                b.pin_position(ib).map(pos),
                b.pin_direction(ib).map(dir),
            ) else {
                continue;
            };
            if toward(pa, da, pb).is_none() || toward(pb, db, pa).is_none() {
                continue;
            }
            let page = numbers.get(&a.page).copied();
            let free = !wired.contains(&Endpoint::pin(sa, ia))
                && !wired.contains(&Endpoint::pin(sb, ib))
                && !hulls
                    .iter()
                    .any(|(id, (_, r))| *id != sa && *id != sb && strictly_between(pa, pb, r));
            return (page, free);
        }
    }
    (None, false)
}

fn segments(project: &Project, w: &novo_core::Wire) -> Vec<Seg> {
    let mut pts = Vec::new();
    if let Some(p) = project.endpoint_position(w.from) {
        pts.push(pos(p));
    }
    pts.extend(w.route.iter().copied().map(pos));
    if let Some(p) = project.endpoint_position(w.to) {
        pts.push(pos(p));
    }
    pts.windows(2).map(|p| (p[0], p[1])).collect()
}

/// B10: horizontal and vertical wire segments that cross strictly inside both.
fn crossings(project: &Project, numbers: &BTreeMap<PageId, u32>, model: &mut Model) {
    let mut by_page: BTreeMap<PageId, Vec<(String, Vec<Seg>)>> = BTreeMap::new();
    for w in project.wires() {
        let label = w.number.clone().unwrap_or_else(|| format!("{}", w.id));
        by_page
            .entry(w.page)
            .or_default()
            .push((label, segments(project, w)));
    }
    for (page, wires) in by_page {
        let junctions: BTreeSet<Pos> = project
            .junctions()
            .filter(|j| j.page == page)
            .map(|j| pos(j.position))
            .collect();
        let n = numbers.get(&page).copied().unwrap_or(0);
        for (i, (la, sa)) in wires.iter().enumerate() {
            for (lb, sb) in &wires[i + 1..] {
                for &(a0, a1) in sa {
                    for &(b0, b1) in sb {
                        let Some(at) = cross(a0, a1, b0, b1) else {
                            continue;
                        };
                        model.crossings.push(Crossing {
                            page: n,
                            a: la.clone(),
                            b: lb.clone(),
                            junction: junctions.contains(&at),
                        });
                    }
                }
            }
        }
    }
}

/// The crossing point of a horizontal and a vertical segment, strictly inside both.
fn cross(a0: Pos, a1: Pos, b0: Pos, b1: Pos) -> Option<Pos> {
    let (h, v) = if a0.1 == a1.1 && b0.0 == b1.0 {
        ((a0, a1), (b0, b1))
    } else if b0.1 == b1.1 && a0.0 == a1.0 {
        ((b0, b1), (a0, a1))
    } else {
        return None;
    };
    let (x, y) = (v.0.0, h.0.1);
    let inside = |lo: i64, hi: i64, t: i64| t > lo.min(hi) && t < lo.max(hi);
    (inside(h.0.0, h.1.0, x) && inside(v.0.1, v.1.1, y)).then_some((x, y))
}
