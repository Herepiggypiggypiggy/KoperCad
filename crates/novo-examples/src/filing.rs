//! Files pages under the groups and cabinets their devices are tagged with (`=A1+CAB-K1`), headless.
//! The app's outline (`app/outline/tree.rs`) re-exports these, so the examples, the CLI and the
//! Navigator file pages the same way.

use std::collections::BTreeMap;

use novo_core::{Command, DeviceTag, PageId, PageKind, Project, Result, Tx};

/// One level name list, as `DeviceTag` stores it (`["G1"]` for `=G1`).
pub type Levels = Vec<String>;

pub fn group_tag(function: &[String]) -> DeviceTag {
    DeviceTag {
        function: function.to_vec(),
        ..Default::default()
    }
}

pub fn cabinet_tag(location: &[String]) -> DeviceTag {
    DeviceTag {
        location: location.to_vec(),
        ..Default::default()
    }
}

/// Is `name` free among the pages of `structure`, not counting page `except`?
pub fn free_name(project: &Project, structure: &DeviceTag, name: &str, except: PageId) -> bool {
    !project
        .pages()
        .any(|p| p.id != except && p.structure.same_structure(structure) && p.name == name)
}

/// Files `page` under another group and/or cabinet (`None` keeps that
/// level). A page whose number is taken at the new place takes the next
/// free one, so numbering follows the page. Returns the new structure.
pub fn move_page(
    tx: &mut Tx<'_>,
    page: PageId,
    function: Option<Levels>,
    location: Option<Levels>,
) -> Result<DeviceTag> {
    let p = tx
        .project()
        .page(page)
        .ok_or(novo_core::ModelError::NotFound(page.into()))?;
    let mut structure = p.structure.clone();
    let name = p.name.clone();
    let drawn = !matches!(p.kind, PageKind::Generated { .. });
    if let Some(f) = function {
        structure.function = f;
    }
    if let Some(l) = location {
        structure.location = l;
    }
    if structure == p.structure {
        return Ok(structure);
    }
    // Ensure the groups and cabinets named exist as nodes.
    ensure_nodes(tx, &structure)?;
    let taken = !free_name(tx.project(), &structure, &name, page);
    tx.execute(Command::SetPageStructure {
        page,
        structure: structure.clone(),
    })?;
    if taken && drawn {
        let next = tx.project().next_page_name(&structure);
        tx.execute(Command::RenamePage { page, name: next })?;
    }
    Ok(structure)
}

/// Adds the group node and the cabinet node of `structure` that do not
/// exist yet (a cabinet is an enclosure).
pub fn ensure_nodes(tx: &mut Tx<'_>, structure: &DeviceTag) -> Result<()> {
    if !structure.function.is_empty() {
        let tag = group_tag(&structure.function);
        if tx.project().structure_by_tag(&tag).is_none() {
            tx.add_structure(tag, "", false)?;
        }
    }
    if !structure.location.is_empty() {
        let tag = cabinet_tag(&structure.location);
        if tx.project().structure_by_tag(&tag).is_none() {
            tx.add_structure(tag, "", true)?;
        }
    }
    Ok(())
}

/// Where drawn pages that are in no group or cabinet belong by what is drawn
/// on them: the group and cabinet most of their devices are tagged with
/// (`=A1+CAB-K1`). Pages whose devices say nothing are left out.
pub fn suggest_filing(project: &Project) -> Vec<(PageId, DeviceTag)> {
    let mut out = Vec::new();
    for page in project.pages_in_order() {
        if matches!(page.kind, PageKind::Generated { .. }) || !page.structure.is_empty() {
            continue;
        }
        let mut votes: BTreeMap<(Levels, Levels), usize> = BTreeMap::new();
        for symbol in project.page_contents(page.id).symbols {
            let Some(novo_core::SymbolRole::Device { device, .. }) =
                project.symbol(symbol).map(|s| &s.role)
            else {
                continue;
            };
            let Some(device) = project.device(*device) else {
                continue;
            };
            let key = (device.tag.function.clone(), device.tag.location.clone());
            if !(key.0.is_empty() && key.1.is_empty()) {
                *votes.entry(key).or_default() += 1;
            }
        }
        // The most votes; on a tie the one with more levels named.
        let best = votes.into_iter().max_by_key(|((f, l), n)| {
            (*n, usize::from(!f.is_empty()) + usize::from(!l.is_empty()))
        });
        if let Some(((function, location), _)) = best {
            out.push((
                page.id,
                DeviceTag {
                    function,
                    location,
                    ..Default::default()
                },
            ));
        }
    }
    out
}

/// Files the pages as [`suggest_filing`] proposes, one undo step in a
/// transaction. Returns how many pages moved.
pub fn auto_file(tx: &mut Tx<'_>) -> Result<usize> {
    let plan = suggest_filing(tx.project());
    let count = plan.len();
    for (page, structure) in plan {
        move_page(tx, page, Some(structure.function), Some(structure.location))?;
    }
    Ok(count)
}
