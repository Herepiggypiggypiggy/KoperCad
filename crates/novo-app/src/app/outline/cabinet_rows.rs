//! The cabinet items of the unified project tree in the Navigator: under
//! an enclosure location its cabinet, the cabinet's surfaces (plate, door,
//! walls) and the rails and ducts on the plate. The items come from
//! [`crate::app::project_tree`]; this only lays them into the rows the
//! outline draws. Pure, tested on a plain [`Document`].

use std::collections::BTreeSet;

use novo_core::Project;

use super::tree::{CabinetItem, RowKind, TreeRow};
use crate::app::project_tree::{self, Filter, Node, NodeKind};

fn item_of(project: &Project, node: &Node) -> Option<RowKind> {
    let (structure, item) = match &node.kind {
        NodeKind::Cabinet { structure } => (*structure, CabinetItem::Cabinet),
        NodeKind::Surface { structure, name } => (*structure, CabinetItem::Surface(name.clone())),
        NodeKind::Rail {
            structure,
            rail,
            duct,
        } => (
            *structure,
            CabinetItem::Rail {
                rail: *rail,
                duct: *duct,
            },
        ),
        _ => return None,
    };
    let location = project
        .structures()
        .find(|s| s.id == structure)
        .map(|s| s.tag.location.clone())
        .unwrap_or_default();
    Some(RowKind::Item {
        structure,
        location,
        item,
        label: node.label.clone(),
    })
}

fn push(
    project: &Project,
    out: &mut Vec<TreeRow>,
    node: &Node,
    depth: usize,
    collapsed: &BTreeSet<String>,
) {
    let Some(kind) = item_of(project, node) else {
        return;
    };
    out.push(TreeRow {
        depth,
        key: node.key.clone(),
        kind,
        foldable: !node.children.is_empty(),
    });
    if !collapsed.contains(&node.key) {
        for c in &node.children {
            push(project, out, c, depth + 1, collapsed);
        }
    }
}

/// `rows` (the locations view) with each enclosure's cabinet items added
/// as the last children of its location row. An enclosure with no
/// `+location` tag has no row to sit under: its cabinet goes at the top,
/// before the generated pages.
pub fn with_cabinet_items(
    project: &Project,
    rows: Vec<TreeRow>,
    collapsed: &BTreeSet<String>,
) -> Vec<TreeRow> {
    let tree = project_tree::build(project);
    let cabinet_of = |location: &[String]| -> Option<&Node> {
        tree.roots
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Location { location: l, .. } if l == location))
            .and_then(|n| {
                n.children
                    .iter()
                    .find(|c| matches!(c.kind, NodeKind::Cabinet { .. }))
            })
    };
    let mut out: Vec<TreeRow> = Vec::with_capacity(rows.len());
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        out.push(row.clone());
        i += 1;
        let RowKind::Cabinet {
            location,
            enclosure: true,
            ..
        } = &row.kind
        else {
            continue;
        };
        // The rest of this row's subtree, then the items.
        while i < rows.len() && rows[i].depth > row.depth {
            out.push(rows[i].clone());
            i += 1;
        }
        if collapsed.contains(&row.key) {
            continue;
        }
        if let Some(cab) = cabinet_of(location) {
            push(project, &mut out, cab, row.depth + 1, collapsed);
        }
    }
    // Enclosures with no location tag.
    let at = out
        .iter()
        .position(|r| matches!(r.kind, RowKind::Generated { .. }))
        .unwrap_or(out.len());
    let mut loose: Vec<TreeRow> = Vec::new();
    for n in &tree.roots {
        if matches!(n.kind, NodeKind::Cabinet { .. }) {
            push(project, &mut loose, n, 0, collapsed);
        }
    }
    out.splice(at..at, loose);
    out
}

/// `rows` showing one side of the project: schematic pages only (no cabinet
/// items) or cabinet items only (locations that hold a cabinet, their
/// cabinet and its items). `All` leaves the rows as they are.
pub fn apply_filter(rows: Vec<TreeRow>, filter: Filter) -> Vec<TreeRow> {
    match filter {
        Filter::All => rows,
        Filter::Schematic => rows
            .into_iter()
            .filter(|r| !matches!(r.kind, RowKind::Item { .. }))
            .collect(),
        Filter::Cabinet => rows
            .into_iter()
            .filter(|r| {
                matches!(
                    r.kind,
                    RowKind::Item { .. }
                        | RowKind::Cabinet {
                            enclosure: true,
                            ..
                        }
                )
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
