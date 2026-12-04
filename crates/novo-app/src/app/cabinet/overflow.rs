//! A cabinet whose plate is full at its biggest gets a next cabinet for the
//! devices that did not fit. Place all uses it so that nothing is left
//! without a home. Reach it: Cabinet, Place all (all panels). The new
//! cabinet is the old location with the next free number (`+CAB` gives
//! `+CAB2`); the devices that moved take that location in their tags.

use novo_core::{Device, DeviceId, DeviceTag, Result, StructureId, Tx};
use novo_layout::model::{load, set_plate};

/// The tag of the next cabinet after `tag`: its last location level with the
/// next free number after the digits it ends in.
fn next_tag(tx: &Tx<'_>, tag: &DeviceTag) -> Option<DeviceTag> {
    let last = tag.location.last()?;
    let stem = last.trim_end_matches(|c: char| c.is_ascii_digit());
    let number: u32 = last[stem.len()..].parse().unwrap_or(1);
    (number + 1..number + 100).find_map(|n| {
        let mut next = tag.clone();
        *next.location.last_mut()? = format!("{stem}{n}");
        let free = tx.project().structures().all(|s| s.tag != next);
        free.then_some(next)
    })
}

/// Makes the next cabinet after `from` with the plate size of `from` and
/// moves the devices `left` to it by their tag. Returns the new cabinet, its
/// tag and how many devices moved; `None` when no tag is free or none could
/// move (a tag already taken there).
pub(in crate::app) fn move_to_next(
    tx: &mut Tx<'_>,
    from: StructureId,
    left: &[u64],
) -> Result<Option<(StructureId, DeviceTag, usize)>> {
    let Some(source) = tx.project().structures().find(|s| s.id == from).cloned() else {
        return Ok(None);
    };
    let Some(tag) = next_tag(tx, &source.tag) else {
        return Ok(None);
    };
    // Which devices can take the new location without clashing with a tag.
    let mut moves: Vec<(DeviceId, DeviceTag)> = Vec::new();
    for &raw in left {
        let id = DeviceId::from(raw);
        let Some(device) = tx.project().get::<Device>(id) else {
            continue;
        };
        let mut moved = device.tag.clone();
        moved.location = tag.location.clone();
        if tx.project().devices_by_tag(&moved).is_empty() {
            moves.push((id, moved));
        }
    }
    if moves.is_empty() {
        return Ok(None);
    }
    let next = tx.add_structure(tag.clone(), &source.description, true)?;
    if let Some(layout) = load(tx.project(), from) {
        let plate = novo_core::MountingPlate {
            width: layout.plate.width,
            height: layout.plate.height,
            margin: layout.plate.margin,
        };
        set_plate(tx, next, plate)?;
    }
    let count = moves.len();
    for (id, moved) in moves {
        tx.set_tag(id, moved)?;
    }
    Ok(Some((next, tag, count)))
}
