//! Cable entries and the project (`docs/design/cable-entries.md`, slice E4): reading the
//! entries of an enclosure, editing them as one undo step each, and finding the cables that
//! leave the enclosure with what assignment needs to know about them. The Cabinet window's
//! Entries tab, the 3D view and Ask Claude all go through here, so they agree.

use std::collections::BTreeSet;

use novo_core::{
    CableId, DeviceId, Endpoint, ModelError, Project, Result, Structure, StructureId, SymbolRole,
    Tx, Value,
};

use crate::entries::{self, Assignment, CableNeed, ENTRY_PREFIX, Entry, Side, Size, Source, gland};

/// Longest entry name.
const NAME_MAX: usize = 24;

/// Every `entry.<name>` of the enclosure, in name order, and the properties that could not be
/// read (a sentence each; nothing is dropped silently).
pub fn read(project: &Project, structure: StructureId) -> (Vec<Entry>, Vec<String>) {
    let Some(s) = project.get::<Structure>(structure) else {
        return (Vec::new(), Vec::new());
    };
    let props: Vec<(String, String)> = s
        .properties
        .iter()
        .filter_map(|(k, v)| {
            let name = k.strip_prefix(ENTRY_PREFIX)?;
            match v {
                Value::Text(t) => Some((name.to_owned(), t.clone())),
                _ => Some((name.to_owned(), String::new())),
            }
        })
        .collect();
    entries::parse_all(&props)
}

/// A name for a new entry: `e1`, `e2`, ... the first one that is free.
pub fn next_name(entries: &[Entry]) -> String {
    (1..)
        .map(|i| format!("e{i}"))
        .find(|n| entries.iter().all(|e| &e.name != n))
        .unwrap_or_default()
}

/// A valid entry name: letters, digits, `-` and `_`, not one of the single-entry keys.
pub fn valid_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= NAME_MAX
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !["x_mm", "y_mm", "wall", "outside_mm"].contains(&name.to_ascii_lowercase().as_str());
    if ok {
        Ok(())
    } else {
        Err(ModelError::Refused {
            what: "Cable entry".into(),
            reason: format!(
                "\"{name}\" is not a name: letters, digits, - and _ up to {NAME_MAX} characters"
            ),
        })
    }
}

fn refuse(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Cable entry".into(),
        reason: reason.into(),
    }
}

/// Where on its wall an entry can be: the plate's own extent for the four sides, the
/// enclosure's footprint is not known here so a roof or floor entry takes any point of the plate.
fn check_position(tx: &Tx<'_>, structure: StructureId, e: &Entry) -> Result<()> {
    if !(e.x.is_finite() && e.y.is_finite()) {
        return Err(refuse("the position must be numbers"));
    }
    let plate = tx
        .project()
        .get::<Structure>(structure)
        .ok_or(ModelError::NotFound(structure.into()))?
        .plate
        .ok_or_else(|| refuse("the enclosure has no mounting plate yet"))?;
    if !(0.0..=plate.width).contains(&e.x) || !(0.0..=plate.height).contains(&e.y) {
        return Err(refuse(format!(
            "{} x {} is off the plate ({} x {} mm)",
            e.x, e.y, plate.width, plate.height
        )));
    }
    if let Size::Hole { dia_mm } = e.size
        && !(dia_mm.is_finite() && dia_mm > 0.0 && dia_mm <= 200.0)
    {
        return Err(refuse("a hole is between 0 and 200 mm"));
    }
    Ok(())
}

/// Adds or replaces the entry `e` of the enclosure.
pub fn set_entry(tx: &mut Tx<'_>, structure: StructureId, e: &Entry) -> Result<()> {
    valid_name(&e.name)?;
    check_position(tx, structure, e)?;
    tx.set_property(
        structure,
        entries::key(&e.name),
        Some(Value::Text(e.to_text())),
    )
}

/// Takes the entry called `name` away; its cables fall back to the proposal.
pub fn remove_entry(tx: &mut Tx<'_>, structure: StructureId, name: &str) -> Result<()> {
    let key = entries::key(name);
    let there = tx
        .project()
        .get::<Structure>(structure)
        .is_some_and(|s| s.properties.contains_key(&key));
    if !there {
        return Err(refuse(format!("there is no entry {name}")));
    }
    tx.set_property(structure, key, None)
}

/// Writes a proposal into the entries' `cables` lists (the designer's "Assign cables"). Cables
/// already named stay where they are; every proposed cable is added to its entry.
pub fn write_assignment(
    tx: &mut Tx<'_>,
    structure: StructureId,
    assignment: &Assignment,
) -> Result<usize> {
    let (mut list, _) = read(tx.project(), structure);
    let mut written = 0;
    for a in assignment
        .assigned
        .iter()
        .filter(|a| a.source == Source::Proposed)
    {
        if let Some(e) = list.iter_mut().find(|e| e.name == a.entry)
            && !e.cables.contains(&a.cable)
        {
            e.cables.push(a.cable.clone());
            written += 1;
        }
    }
    for e in &list {
        tx.set_property(
            structure,
            entries::key(&e.name),
            Some(Value::Text(e.to_text())),
        )?;
    }
    Ok(written)
}

/// Takes `cable` out of every entry that lists it and, when `entry` is given, puts it in that one.
pub fn move_cable(
    tx: &mut Tx<'_>,
    structure: StructureId,
    cable: &str,
    entry: Option<&str>,
) -> Result<()> {
    let (mut list, _) = read(tx.project(), structure);
    if let Some(n) = entry
        && list.iter().all(|e| e.name != n)
    {
        return Err(refuse(format!("there is no entry {n}")));
    }
    for e in list.iter_mut() {
        let before = e.cables.len();
        e.cables.retain(|c| c != cable);
        if entry == Some(e.name.as_str()) {
            e.cables.push(cable.to_owned());
        } else if e.cables.len() == before {
            continue;
        }
        tx.set_property(
            structure,
            entries::key(&e.name),
            Some(Value::Text(e.to_text())),
        )?;
    }
    if let Some(n) = entry
        && let Some(e) = list.iter().find(|e| e.name == n)
        && !e.cables.iter().any(|c| c == cable)
    {
        return Err(refuse("the cable was not written"));
    }
    Ok(())
}

/// The device a pin belongs to: a device symbol's device, or a terminal's strip.
pub fn owner(project: &Project, end: Endpoint) -> Option<DeviceId> {
    let pin = end.as_pin()?;
    let symbol = project.symbol(pin.symbol)?;
    match &symbol.role {
        SymbolRole::Device { device, .. } => Some(*device),
        SymbolRole::Terminal { .. } => {
            let t = symbol.terminal_of_pin(pin.pin)?;
            Some(project.terminal(t)?.strip)
        }
        _ => None,
    }
}

/// The cables of the project that leave the enclosure, each with the point of the plate where
/// it starts (the middle of the first of its devices that is placed, else the bottom middle).
/// What assignment needs to know about a cable (diameter, shield, class) is read by
/// `novo_routing::entry::cable_need`, the one place that decides it for routing and this tab.
pub fn leaving(project: &Project, structure: StructureId) -> Vec<(CableId, (f64, f64))> {
    let inside: BTreeSet<DeviceId> = crate::model::belonging(project, structure)
        .iter()
        .map(|d| d.id)
        .collect();
    let layout = crate::model::load(project, structure);
    let plate = project.get::<Structure>(structure).and_then(|s| s.plate);
    let mut out = Vec::new();
    for cable in project.cables() {
        let mut ends_in = Vec::new();
        let mut outside = false;
        for core in &cable.cores {
            let Some(w) = core.wire.and_then(|w| project.wire(w)) else {
                continue;
            };
            for end in [w.from, w.to] {
                match owner(project, end) {
                    Some(d) if inside.contains(&d) => ends_in.push(d),
                    Some(_) => outside = true,
                    None => {}
                }
            }
        }
        if ends_in.is_empty() || !outside {
            continue;
        }
        let near = ends_in
            .iter()
            .find_map(|d| {
                layout
                    .as_ref()?
                    .placements
                    .iter()
                    .find(|p| p.id == d.raw())
                    .map(|p| {
                        let f = p.footprint();
                        (f.x + f.w / 2.0, f.y + f.h / 2.0)
                    })
            })
            .or_else(|| plate.map(|p| (p.width / 2.0, p.height)))
            .unwrap_or((0.0, 0.0));
        out.push((cable.id, near));
    }
    out.sort_by_key(|(id, _)| project.cable(*id).map(|c| c.tag.to_string()));
    out
}

/// "Propose entries": one entry per cable along the bottom edge of the
/// plate, the gland of each from the cables' outside diameters, an EMC gland for a shielded one.
/// Where one row would make the lock nuts touch, the glands alternate over two or more rows.
/// Cables that already have an entry are left out; nothing is written here.
pub fn propose_entries(
    project: &Project,
    structure: StructureId,
    needs: &[CableNeed],
) -> Vec<Entry> {
    let (existing, _) = read(project, structure);
    let Some(plate) = project.get::<Structure>(structure).and_then(|s| s.plate) else {
        return Vec::new();
    };
    let assigned = entries::assign(&existing, needs);
    let mut rest: Vec<&CableNeed> = needs
        .iter()
        .filter(|c| assigned.entry_of(&c.tag).is_none())
        .filter(|c| c.od_mm.is_some())
        .collect();
    rest.sort_by(|a, b| (a.class, &a.tag).cmp(&(b.class, &b.tag)));
    let count = rest.len();
    if count == 0 {
        return Vec::new();
    }
    // Room along the bottom edge: spread the glands, 40 mm clear of the corners.
    let span = (plate.width - 80.0).max(0.0);
    let step = if count > 1 {
        span / (count - 1) as f64
    } else {
        0.0
    };
    let crowded = existing
        .iter()
        .any(|e| matches!(e.side, Side::Bottom | Side::Floor));
    let mut names = existing.clone();
    let mut out = Vec::new();
    for (i, c) in rest.into_iter().enumerate() {
        let size = c
            .od_mm
            .and_then(entries::gland_for)
            .map(Size::Gland)
            .unwrap_or(Size::Gland(gland("M25").unwrap_or(entries::GLANDS[0])));
        let name = next_name(&names);
        let x = if count == 1 {
            plate.width / 2.0
        } else {
            40.0 + step * i as f64
        };
        // Beside entries that exist: not onto one of them (or one proposed before this one), the
        // nearest free room. With none on the bottom wall the even spread stays, which `stagger`
        // needs.
        let x = if crowded {
            clear_x(x, size, &names, plate.width)
        } else {
            x
        };
        let e = Entry {
            name,
            side: Side::Bottom,
            x: x.round(),
            y: plate.height,
            size,
            plate: None,
            depth_mm: None,
            part: None,
            shield: c.shielded,
            cables: vec![c.tag.clone()],
        };
        names.push(e.clone());
        out.push(e);
    }
    out.sort_by(|a, b| a.x.total_cmp(&b.x));
    let depth = crate::model::load(project, structure)
        .and_then(|l| l.enclosure)
        .map(|e| e.depth);
    if let Some(depth) = depth {
        stagger(&mut out, depth);
    }
    out
}

/// Free room between two lock nuts, mm.
const NUT_GAP_MM: f64 = 3.0;

/// The position along the bottom edge nearest to `x` where a gland of `size` leaves the lock nuts
/// of the entries in `taken` free, whatever their depth in the wall (40 mm clear of the corners). `x` itself when it is free, or
/// when no position is (the drilling plan then names the glands that touch).
fn clear_x(x: f64, size: Size, taken: &[Entry], width: f64) -> f64 {
    let nut = |s: Size| crate::entry_work::footprint_mm(s);
    let free = |at: f64| {
        taken
            .iter()
            .filter(|e| matches!(e.side, Side::Bottom | Side::Floor))
            .all(|e| (at - e.x).abs() >= (nut(size) + nut(e.size)) / 2.0 + NUT_GAP_MM)
    };
    if free(x) {
        return x;
    }
    let (lo, hi) = (40.0, (width - 40.0).max(40.0));
    let mut d = 1.0;
    while d <= width {
        for at in [x - d, x + d] {
            if (lo..=hi).contains(&at) && free(at) {
                return at;
            }
        }
        d += 1.0;
    }
    x
}

/// Spreads a row of glands whose lock nuts would touch over as many rows as needed, taking turns,
/// around the middle of the wall's depth. A row with room enough stays as it is, and so does one
/// that fits in no number of rows (the drilling plan then names the glands that touch).
fn stagger(row: &mut [Entry], depth: f64) {
    let nut = |e: &Entry| crate::entry_work::footprint_mm(e.size);
    let touching = row
        .windows(2)
        .any(|w| w[1].x - w[0].x < (nut(&w[0]) + nut(&w[1])) / 2.0);
    if !touching {
        return;
    }
    let pitch = row.iter().map(nut).fold(0.0, f64::max) + NUT_GAP_MM;
    let rows = (2..row.len()).find(|n| row.windows(n + 1).all(|w| w[*n].x - w[0].x >= pitch));
    let Some(rows) = rows.filter(|n| *n as f64 * pitch <= depth) else {
        return;
    };
    for (i, e) in row.iter_mut().enumerate() {
        let off = (i % rows) as f64 - (rows - 1) as f64 / 2.0;
        e.depth_mm = Some((depth / 2.0 + off * pitch).round());
    }
}

/// A short label of an entry's size for lists: `M25` or `hole 22`.
pub fn size_label(size: Size) -> String {
    match size {
        Size::Gland(g) => g.name.to_owned(),
        Size::Hole { dia_mm } => format!("hole {dia_mm}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(count: usize, step: f64, size: &str) -> Vec<Entry> {
        (0..count)
            .map(|i| Entry {
                name: format!("e{i}"),
                side: Side::Bottom,
                x: 40.0 + step * i as f64,
                y: 500.0,
                size: Size::Gland(gland(size).unwrap()),
                plate: None,
                depth_mm: None,
                part: None,
                shield: false,
                cables: Vec::new(),
            })
            .collect()
    }

    #[test]
    fn a_gland_goes_beside_an_entry_that_exists() {
        let taken = row(1, 0.0, "M32");
        let size = Size::Gland(gland("M20").unwrap());
        // On top of the entry at x 40: moved clear of it, 40 mm from the corner at least.
        let x = clear_x(40.0, size, &taken, 400.0);
        let need = (crate::entry_work::footprint_mm(size)
            + crate::entry_work::footprint_mm(taken[0].size))
            / 2.0
            + NUT_GAP_MM;
        assert!((x - 40.0).abs() >= need && x >= 40.0, "{x}");
        // Free room stays where it was asked for.
        assert_eq!(clear_x(300.0, size, &taken, 400.0), 300.0);
    }

    #[test]
    fn a_gland_beside_a_staggered_row_clears_every_entry_of_it() {
        let mut taken = row(10, 14.0, "M25");
        stagger(&mut taken, 210.0);
        assert!(taken.iter().any(|e| e.depth_mm.is_some()));
        let size = Size::Gland(gland("M25").unwrap());
        for want in [60.0, 100.0, 140.0, 190.0] {
            let x = clear_x(want, size, &taken, 400.0);
            for e in &taken {
                let need = (crate::entry_work::footprint_mm(size)
                    + crate::entry_work::footprint_mm(e.size))
                    / 2.0
                    + NUT_GAP_MM;
                assert!((x - e.x).abs() >= need, "x {x} against {}", e.x);
            }
        }
    }

    fn closest(row: &[Entry]) -> f64 {
        let mut least = f64::MAX;
        for (i, a) in row.iter().enumerate() {
            for b in &row[i + 1..] {
                let depth = a.depth_mm.unwrap_or(0.0) - b.depth_mm.unwrap_or(0.0);
                least = least.min((a.x - b.x).hypot(depth));
            }
        }
        least
    }

    #[test]
    fn glands_that_would_touch_take_turns_over_rows() {
        for step in [31.0, 14.0] {
            let mut r = row(12, step, "M25");
            let nut = crate::entry_work::footprint_mm(r[0].size);
            assert!(step < nut);
            stagger(&mut r, 210.0);
            assert!(closest(&r) >= nut, "{} at {step}", closest(&r));
            assert!(r.iter().all(|e| {
                let d = e.depth_mm.unwrap();
                d >= nut / 2.0 && d <= 210.0 - nut / 2.0
            }));
        }
    }

    #[test]
    fn a_row_with_room_stays_one_row_and_a_hopeless_one_is_left_alone() {
        let mut wide = row(4, 60.0, "M25");
        stagger(&mut wide, 210.0);
        assert!(wide.iter().all(|e| e.depth_mm.is_none()));
        let mut hopeless = row(40, 2.0, "M25");
        stagger(&mut hopeless, 210.0);
        assert!(hopeless.iter().all(|e| e.depth_mm.is_none()));
    }
}
