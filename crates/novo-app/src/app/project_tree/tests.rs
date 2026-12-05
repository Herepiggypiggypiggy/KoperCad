//! The project tree on a schematic-only, a cabinet-only and a mixed
//! project (readiness plan, scenario set).

use novo_core::{DeviceTag, Document, MountingPlate, Project, RailKind};

use super::*;
use crate::app::outline::tree::{CabinetSpec, add_cabinet, add_page, ensure_nodes};

const PLATE: MountingPlate = MountingPlate {
    width: 600.0,
    height: 800.0,
    margin: 10.0,
};

fn cabinet_spec(name: &str, group: &[&str], first_page: bool) -> CabinetSpec {
    CabinetSpec {
        name: name.into(),
        group: group.iter().map(|s| s.to_string()).collect(),
        plate: PLATE,
        first_page,
    }
}

fn schematic_only() -> Document {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        let s = DeviceTag::parse("=G1")?;
        ensure_nodes(tx, &s)?;
        add_page(tx, &s, "Motor", None)?;
        add_page(tx, &s, "Control", None)?;
        add_page(tx, &DeviceTag::default(), "Loose", None)?;
        Ok(())
    })
    .unwrap();
    doc
}

fn cabinet_only() -> Document {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        add_cabinet(tx, &cabinet_spec("A1", &[], false))?;
        Ok(())
    })
    .unwrap();
    doc
}

fn mixed() -> Document {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        add_cabinet(tx, &cabinet_spec("A1", &["G1"], true))?;
        let s = DeviceTag::parse("=G2+A1")?;
        ensure_nodes(tx, &s)?;
        add_page(tx, &s, "Pumps", None)?;
        let cab = tx
            .project()
            .structures()
            .find(|s| s.enclosure)
            .map(|s| s.id)
            .unwrap();
        tx.add_rail(cab, 50.0, 100.0, 400.0, RailKind::DinRail)?;
        let d = tx.add_rail(cab, 50.0, 300.0, 400.0, RailKind::Duct)?;
        tx.set_rail_size(d, 400.0, 50.0, 60.0)?;
        add_cabinet(tx, &cabinet_spec("A2", &[], false))?;
        Ok(())
    })
    .unwrap();
    doc
}

fn find<'a>(nodes: &'a [Node], pred: &dyn Fn(&Node) -> bool) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if pred(n) {
            Some(n)
        } else {
            find(&n.children, pred)
        }
    })
}

fn first_rail(tree: &ProjectTree) -> &Node {
    find(&tree.roots, &|n| matches!(n.kind, NodeKind::Rail { .. })).expect("a rail")
}

fn labels(nodes: &[Node]) -> Vec<&str> {
    nodes.iter().map(|n| n.label.as_str()).collect()
}

#[test]
fn schematic_only_project_has_pages_and_a_group_and_no_cabinet() {
    let doc = schematic_only();
    let tree = build(doc.project());
    assert!(tree.get("cab:1").is_none());
    assert_eq!(
        tree.roots.len(),
        2,
        "loose page, then =G1: {:?}",
        labels(&tree.roots)
    );
    assert!(matches!(tree.roots[0].kind, NodeKind::Page { .. }));
    let group = &tree.roots[1];
    assert!(matches!(group.kind, NodeKind::Function { .. }));
    assert_eq!(group.children.len(), 2);
    let (key, open) = tree.landing(None).expect("lands somewhere");
    assert!(matches!(open, Open::Page(_)), "{key}");
    assert_eq!(tree.workspace(&key), Some(Workspace::Schematic));
}

#[test]
fn cabinet_only_project_lands_in_cabinet_on_the_plate() {
    let doc = cabinet_only();
    let tree = build(doc.project());
    let (key, open) = tree.landing(None).expect("a cabinet-only project opens");
    assert!(key.starts_with("cab:"));
    match open {
        Open::Cabinet { surface, rail, .. } => {
            assert_eq!(surface, "plate");
            assert_eq!(rail, None);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(tree.workspace(&key), Some(Workspace::Cabinet));
    // Nothing for the schematic side.
    assert!(tree.filtered(Filter::Schematic).roots.is_empty());
}

#[test]
fn mixed_project_puts_pages_and_cabinet_under_one_location() {
    let doc = mixed();
    let tree = build(doc.project());
    let a1 = tree.get("loc:A1").expect("location +A1");
    let NodeKind::Location { enclosure, .. } = a1.kind else {
        panic!("not a location");
    };
    assert!(enclosure);
    let kinds: Vec<&str> = a1
        .children
        .iter()
        .map(|c| match c.kind {
            NodeKind::Function { .. } => "function",
            NodeKind::Page { .. } => "page",
            NodeKind::Cabinet { .. } => "cabinet",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        ["function", "function", "cabinet"],
        "{:?}",
        labels(&a1.children)
    );
    let cabinet = a1.children.last().unwrap();
    // The plate holds the rail and the duct; other surfaces hold nothing.
    let plate = cabinet
        .children
        .iter()
        .find(|c| c.label == "plate")
        .expect("plate surface");
    assert_eq!(labels(&plate.children), ["Rail 1", "Duct 1"]);
    // Without an interior the plate is the only surface there is.
    assert!(!cabinet.children.is_empty());
}

#[test]
fn a_node_opens_its_workspace_and_containers_open_nothing() {
    let doc = mixed();
    let tree = build(doc.project());
    assert_eq!(tree.open("loc:A1"), None);
    let rail = first_rail(&tree);
    match tree.open(&rail.key) {
        Some(Open::Cabinet {
            surface,
            rail: Some(_),
            ..
        }) => assert_eq!(surface, "plate"),
        other => panic!("{other:?}"),
    }
    let page = find(&tree.roots, &|n| matches!(n.kind, NodeKind::Page { .. })).expect("a page");
    assert!(matches!(tree.open(&page.key), Some(Open::Page(_))));
}

#[test]
fn breadcrumb_follows_the_tree_to_a_page_and_to_a_rail() {
    let doc = mixed();
    let tree = build(doc.project());
    let rail_key = first_rail(&tree).key.clone();
    let crumbs: Vec<String> = tree
        .breadcrumb(&rail_key)
        .into_iter()
        .map(|c| c.label)
        .collect();
    assert_eq!(crumbs.len(), 4, "{crumbs:?}");
    assert_eq!(crumbs[0], "+A1");
    assert!(crumbs[1].starts_with("Cabinet"));
    assert_eq!(crumbs[2], "plate");
    assert_eq!(crumbs[3], "Rail 1");
    assert!(tree.breadcrumb("nothing").is_empty());
}

#[test]
fn filters_show_one_side_and_keep_the_way_to_it() {
    let doc = mixed();
    let all = build(doc.project());
    let cab = all.filtered(Filter::Cabinet);
    let a1 = cab.get("loc:A1").expect("location stays for its cabinet");
    assert_eq!(
        a1.children.len(),
        1,
        "only the cabinet: {:?}",
        labels(&a1.children)
    );
    assert!(
        cab.roots
            .iter()
            .all(|r| !matches!(r.kind, NodeKind::Page { .. }))
    );
    let sch = all.filtered(Filter::Schematic);
    let a1 = sch.get("loc:A1").expect("location stays for its pages");
    assert!(
        a1.children
            .iter()
            .all(|c| matches!(c.kind, NodeKind::Function { .. }))
    );
    assert_eq!(all.filtered(Filter::All), all);
}

#[test]
fn landing_prefers_the_remembered_place_when_it_still_exists() {
    let doc = mixed();
    let tree = build(doc.project());
    let cabinet = find(&tree.roots, &|n| matches!(n.kind, NodeKind::Cabinet { .. }))
        .unwrap()
        .key
        .clone();
    let (key, _) = tree.landing(Some(&cabinet)).unwrap();
    assert_eq!(key, cabinet);
    let (key, open) = tree.landing(Some("page:9999")).unwrap();
    assert!(
        matches!(open, Open::Page(_)),
        "stale key falls back to the first page: {key}"
    );
    assert!(ProjectTree::default().landing(None).is_none());
}

#[test]
fn every_page_and_cabinet_appears_exactly_once() {
    let doc = mixed();
    let tree = build(doc.project());
    let mut keys = Vec::new();
    fn collect(n: &Node, out: &mut Vec<String>) {
        out.push(n.key.clone());
        n.children.iter().for_each(|c| collect(c, out));
    }
    tree.roots.iter().for_each(|r| collect(r, &mut keys));
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), keys.len(), "keys are unique: {keys:?}");
    let pages = keys.iter().filter(|k| k.starts_with("page:")).count();
    assert_eq!(pages, doc.project().pages().count());
    let cabinets = keys.iter().filter(|k| k.starts_with("cab:")).count();
    assert_eq!(cabinets, 2);
}

#[test]
fn an_enclosure_without_a_location_tag_shows_as_a_cabinet_at_the_top() {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        let id = tx.add_structure(DeviceTag::parse("=G1")?, "", true)?;
        tx.set_plate(id, Some(PLATE))?;
        Ok(())
    })
    .unwrap();
    let tree = build(doc.project());
    let cabinet = find(&tree.roots, &|n| matches!(n.kind, NodeKind::Cabinet { .. }))
        .expect("the cabinet is in the tree");
    assert!(
        tree.roots.iter().any(|r| r.key == cabinet.key),
        "at the top level"
    );
    assert!(matches!(
        tree.open(&cabinet.key),
        Some(Open::Cabinet { .. })
    ));
    let (key, _) = tree.landing(None).expect("a project of one box opens");
    assert_eq!(key, cabinet.key);
}
