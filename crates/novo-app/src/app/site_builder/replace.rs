//! Safe replace of generated drawings. What a generator appended is stamped in the project
//! (which objects, and a hash of them). A later Generate with other answers replaces the
//! drawings only when they are exactly as generated and nothing of the user's depends on
//! them; otherwise they are left alone and the preview says so.

use std::collections::BTreeSet;

use novo_core::{AnyId, Project, Result as CoreResult, Tx, Value};
use novo_site::model::regen::{Owner, hash_bytes, object_hash};

fn property(owner: Owner, key: &str) -> String {
    let who = match owner {
        Owner::Site => "site".to_owned(),
        Owner::Instance(id) => format!("machine-{id}"),
        Owner::Link(id) => format!("link-{id}"),
    };
    format!("site.drawn.{who}.{key}")
}

/// Whether a mark stands for generated drawings (and not for a summary page).
pub(super) fn drawing(key: &str) -> bool {
    matches!(
        key,
        super::logic::PROJECT_KEY | super::feeders::KEY | super::plc_pages::KEY
    )
}

/// Parts, potentials and structure names are shared with the rest of the project: they are
/// never removed and do not count as part of a drawing.
fn shared(id: AnyId) -> bool {
    matches!(
        id,
        AnyId::Part(_) | AnyId::Potential(_) | AnyId::PotentialSystem(_) | AnyId::Structure(_)
    )
}

fn hash_of(project: &Project, ids: &[AnyId]) -> Option<u64> {
    let mut all = Vec::with_capacity(ids.len() * 8);
    for &id in ids {
        all.extend_from_slice(&object_hash(project, id)?.to_le_bytes());
    }
    Some(hash_bytes(&all))
}

/// Remembers what was just appended for `owner` and `key`.
pub(super) fn stamp(
    tx: &mut Tx<'_>,
    owner: Owner,
    key: &str,
    appended: &[AnyId],
) -> CoreResult<()> {
    let ids: Vec<AnyId> = appended.iter().copied().filter(|&id| !shared(id)).collect();
    let (Some(hash), Ok(list)) = (hash_of(tx.project(), &ids), serde_json::to_string(&ids)) else {
        return Ok(());
    };
    let name = property(owner, key);
    tx.set_info(|info| {
        info.properties
            .insert(name, Value::from(format!("{hash} {list}")));
    })
}

/// The objects of a stamped drawing when it is still exactly as generated and nothing else
/// points at it; `None` when there is no stamp or the user has worked on it.
pub(super) fn untouched(project: &Project, owner: Owner, key: &str) -> Option<Vec<AnyId>> {
    let text = match project.info().properties.get(&property(owner, key))? {
        Value::Text(t) => t,
        _ => return None,
    };
    let (hash, list) = text.split_once(' ')?;
    let ids: Vec<AnyId> = serde_json::from_str(list).ok()?;
    if hash_of(project, &ids)? != hash.parse::<u64>().ok()? {
        return None;
    }
    let mine: BTreeSet<AnyId> = ids.iter().copied().collect();
    let alone = ids
        .iter()
        .all(|&id| project.referrers(id).all(|r| mine.contains(&r)));
    alone.then_some(ids)
}

/// Removes a drawing found by [`untouched`].
pub(super) fn remove(tx: &mut Tx<'_>, ids: &[AnyId]) -> CoreResult<()> {
    for &id in ids {
        // An earlier removal may have taken it along.
        if tx.project().contains(id) {
            tx.remove(id)?;
        }
    }
    Ok(())
}
