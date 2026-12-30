//! Where a click in the PDF goes.
//!
//! - Every printed cross reference (`3.4` in a contact table, at a contact, at an interruption
//!   point) goes to the symbol it names, and not only the symbol as a whole to its first partner.
//! - Every row of a generated list (parts, devices, wires, terminals, cables, contents) goes to
//!   the place on the drawing of what it describes.
//! - The bookmarks list every device, so a tag read off a nameplate is found without a search.

use std::collections::{BTreeSet, HashMap};

use novo_canvas::Aabb;
use novo_canvas::model::PageScene;
use novo_canvas::scene::Item;
use novo_core::{AnyId, CrossReference, DeviceId, PageId, Project, SymbolId, SymbolRole};

/// Where a click on a sheet lands: the index of the page in the export and the point on it, mm.
pub(crate) type Target = (usize, (f32, f32));

/// The place on the drawing of a model object, when its page is exported.
pub(crate) fn place_of(
    project: &Project,
    id: AnyId,
    index_of: &HashMap<PageId, usize>,
) -> Option<Target> {
    let symbol = |s: SymbolId| {
        let s = project.symbol(s)?;
        let at = s.placement.origin;
        Some((*index_of.get(&s.page)?, (at.x as f32, at.y as f32)))
    };
    match id {
        AnyId::Page(p) => index_of.get(&p).map(|&i| (i, (0.0, 0.0))),
        AnyId::Symbol(s) => symbol(s),
        AnyId::Device(d) => device_place(project, d, index_of),
        AnyId::Terminal(t) => project
            .symbols_of_terminal(t)
            .iter()
            .find_map(|s| symbol(s.id)),
        AnyId::Wire(w) => {
            let wire = project.wire(w)?;
            let at = project.endpoint_position(wire.from)?;
            Some((*index_of.get(&wire.page)?, (at.x as f32, at.y as f32)))
        }
        AnyId::Cable(c) => project
            .cable(c)?
            .cores
            .iter()
            .filter_map(|core| core.wire)
            .find_map(|w| place_of(project, w.into(), index_of)),
        AnyId::Junction(j) => {
            let j = project.junction(j)?;
            let at = j.position;
            Some((*index_of.get(&j.page)?, (at.x as f32, at.y as f32)))
        }
        _ => None,
    }
}

/// The main symbol of a device (the coil, the first terminal of a strip), else its first symbol
/// on an exported page.
fn device_place(
    project: &Project,
    device: DeviceId,
    index_of: &HashMap<PageId, usize>,
) -> Option<Target> {
    let refs = project.cross_references(device);
    refs.iter()
        .filter(|r| r.main)
        .chain(&refs)
        .find_map(|r| place_of(project, r.symbol.into(), index_of))
}

/// Every place a symbol's printed references can name.
fn references_of(project: &Project, symbol: SymbolId) -> Vec<CrossReference> {
    let mut refs = match project.symbol(symbol).map(|s| &s.role) {
        Some(SymbolRole::Device { device, .. }) => project.cross_references(*device),
        Some(SymbolRole::Interruption { .. }) => project.interruption_partners(symbol),
        Some(SymbolRole::Terminal { terminals }) => terminals
            .iter()
            .filter_map(|&t| project.terminal(t))
            .flat_map(|t| project.symbols_of_terminal(t.id))
            .filter_map(|s| {
                Some(CrossReference {
                    symbol: s.id,
                    main: false,
                    terminal: None,
                    location: project.location_of(s.id)?,
                })
            })
            .collect(),
        _ => Vec::new(),
    };
    refs.retain(|r| r.symbol != symbol);
    refs
}

/// Whether `text` names `place` (`3.4`) as a word: `13.4` and `3.41` are other places.
fn names(text: &str, place: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '.');
    text.match_indices(place).any(|(i, m)| {
        !part(text[..i].chars().next_back()) && !part(text[i + m.len()..].chars().next())
    })
}

/// One link for each printed reference of `item`, over its text.
pub(crate) fn reference_links(
    project: &Project,
    scene: &PageScene,
    model: AnyId,
    item: &Item,
    index_of: &HashMap<PageId, usize>,
) -> Vec<(Aabb, Target)> {
    let AnyId::Symbol(symbol) = model else {
        return Vec::new();
    };
    let Some(reader) = project.page(scene.page()).map(|p| p.structure.clone()) else {
        return Vec::new();
    };
    if item.labels.is_empty() {
        return Vec::new();
    }
    let refs: Vec<(String, SymbolId)> = references_of(project, symbol)
        .into_iter()
        .map(|r| (r.location.qualified(&reader), r.symbol))
        .collect();
    let mut used: BTreeSet<SymbolId> = BTreeSet::new();
    let mut out = Vec::new();
    for label in &item.labels {
        let fitting = || refs.iter().filter(|(text, _)| names(&label.text, text));
        // Two contacts in one column print the same place; each line gets its own.
        let Some((_, to)) = fitting()
            .find(|(_, s)| !used.contains(s))
            .or(fitting().next())
        else {
            continue;
        };
        used.insert(*to);
        if let Some(target) = place_of(project, (*to).into(), index_of) {
            out.push((label.bounds(), target));
        }
    }
    out
}

/// Every device that is drawn on an exported page, by tag.
pub(crate) fn device_bookmarks(
    project: &Project,
    index_of: &HashMap<PageId, usize>,
) -> Vec<(String, Target)> {
    let mut out: Vec<(String, Target)> = project
        .devices()
        .filter_map(|d| Some((d.tag.to_string(), device_place(project, d.id, index_of)?)))
        .collect();
    out.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.0.cmp(&b.1.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn a_place_is_named_as_a_whole_word() {
        for text in ["3.4", "13-14  3.4", "=A2/3.4", "3.4, 5.1", "(3.4)"] {
            assert!(names(text, "3.4"), "{text}");
        }
        for text in ["13.4", "3.41", "3.4.1", "A3.4", ""] {
            assert!(!names(text, "3.4"), "{text}");
        }
    }
}
