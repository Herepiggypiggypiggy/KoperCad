use std::collections::BTreeSet;

use novo_core::{DeviceTag, Document, MountingPlate, Project, RailKind};

use super::*;
use crate::app::outline::tree::{CabinetSpec, add_cabinet, add_page, build, ensure_nodes};
use crate::app::pages::PageView;

fn spec(name: &str, group: &[&str]) -> CabinetSpec {
    CabinetSpec {
        name: name.into(),
        group: group.iter().map(|s| s.to_string()).collect(),
        plate: MountingPlate {
            width: 600.0,
            height: 800.0,
            margin: 10.0,
        },
        first_page: true,
    }
}

fn mixed() -> Document {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        add_cabinet(tx, &spec("A1", &["G1"]))?;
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
        tx.add_rail(cab, 50.0, 300.0, 400.0, RailKind::Duct)?;
        add_page(tx, &DeviceTag::parse("=G3+FIELD")?, "Field", None)?;
        Ok(())
    })
    .unwrap();
    doc
}

fn rows(doc: &Document, collapsed: &BTreeSet<String>) -> Vec<TreeRow> {
    let page_rows =
        crate::backend::page_rows(doc.project(), &mut novo_reports::LiveReports::default());
    let base = build(doc.project(), &page_rows, PageView::Location, collapsed);
    with_cabinet_items(doc.project(), base, collapsed)
}

fn shape(rows: &[TreeRow]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            let t = match &r.kind {
                RowKind::Item { label, .. } => format!("item {label}"),
                RowKind::Cabinet { location, .. } => format!("loc {}", location.join("+")),
                RowKind::Group { function, .. } => format!("group {}", function.join("=")),
                RowKind::Page { label, .. } => format!("page {label}"),
                _ => "other".into(),
            };
            format!("{}{t}", "  ".repeat(r.depth))
        })
        .collect()
}

#[test]
fn an_enclosure_location_lists_its_cabinet_after_its_pages() {
    let doc = mixed();
    let s = shape(&rows(&doc, &BTreeSet::new()));
    let at = s.iter().position(|l| l == "loc A1").unwrap();
    let after: Vec<&str> = s[at + 1..]
        .iter()
        .map(String::as_str)
        .take_while(|l| l.starts_with("  "))
        .collect();
    // Its own groups and pages first, the cabinet last.
    let cab = after
        .iter()
        .position(|l| l.starts_with("  item Cabinet"))
        .unwrap();
    assert!(after[..cab].iter().all(|l| !l.contains("item")));
    assert!(after[cab..].iter().any(|l| l.trim() == "item plate"));
    assert!(after[cab..].iter().any(|l| l.trim() == "item Rail 1"));
    assert!(after[cab..].iter().any(|l| l.trim() == "item Duct 1"));
    // A location that is not an enclosure has no cabinet.
    let field = s.iter().position(|l| l == "loc FIELD").unwrap();
    assert!(
        !s[field + 1..]
            .iter()
            .take_while(|l| l.starts_with("  "))
            .any(|l| l.contains("item"))
    );
}

#[test]
fn folding_the_cabinet_hides_its_surfaces_and_folding_the_location_hides_it() {
    let doc = mixed();
    let open = rows(&doc, &BTreeSet::new());
    let cab_key = open
        .iter()
        .find(|r| {
            matches!(
                r.kind,
                RowKind::Item {
                    item: CabinetItem::Cabinet,
                    ..
                }
            )
        })
        .unwrap()
        .key
        .clone();
    let shut = rows(&doc, &BTreeSet::from([cab_key]));
    assert!(shut.iter().any(|r| matches!(
        r.kind,
        RowKind::Item {
            item: CabinetItem::Cabinet,
            ..
        }
    )));
    assert!(!shut.iter().any(|r| matches!(
        r.kind,
        RowKind::Item {
            item: CabinetItem::Surface(_),
            ..
        }
    )));
    let loc = open
        .iter()
        .find(|r| matches!(&r.kind, RowKind::Cabinet { location, .. } if location == &["A1"]))
        .unwrap();
    let none = rows(&doc, &BTreeSet::from([loc.key.clone()]));
    assert!(!none.iter().any(|r| matches!(r.kind, RowKind::Item { .. })));
}

#[test]
fn a_cabinet_with_no_location_tag_stands_at_the_top() {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        tx.add_structure(DeviceTag::parse("=G1")?, "", true)?;
        add_page(tx, &DeviceTag::default(), "Loose", None)?;
        Ok(())
    })
    .unwrap();
    let r = rows(&doc, &BTreeSet::new());
    let top = r
        .iter()
        .filter(|x| {
            x.depth == 0
                && matches!(
                    x.kind,
                    RowKind::Item {
                        item: CabinetItem::Cabinet,
                        ..
                    }
                )
        })
        .count();
    assert_eq!(top, 1);
}

#[test]
fn a_schematic_only_project_gets_no_items() {
    let mut doc = Document::new(Project::default());
    doc.transact("setup", |tx| {
        let s = DeviceTag::parse("=G1")?;
        ensure_nodes(tx, &s)?;
        add_page(tx, &s, "Motor", None)?;
        Ok(())
    })
    .unwrap();
    assert!(
        !rows(&doc, &BTreeSet::new())
            .iter()
            .any(|r| matches!(r.kind, RowKind::Item { .. }))
    );
}

#[test]
fn the_filter_shows_pages_only_or_cabinet_items_only() {
    use crate::app::project_tree::Filter;
    let doc = mixed();
    let all = rows(&doc, &BTreeSet::new());
    let pages = apply_filter(all.clone(), Filter::Schematic);
    assert!(!pages.iter().any(|r| matches!(r.kind, RowKind::Item { .. })));
    assert!(pages.iter().any(|r| matches!(r.kind, RowKind::Page { .. })));
    let cab = apply_filter(all.clone(), Filter::Cabinet);
    assert!(
        !cab.iter()
            .any(|r| matches!(r.kind, RowKind::Page { .. } | RowKind::Group { .. }))
    );
    // The enclosure location stays as the way to its cabinet; FIELD goes.
    assert!(shape(&cab).contains(&"loc A1".to_owned()));
    assert!(!shape(&cab).contains(&"loc FIELD".to_owned()));
    assert!(cab.iter().any(|r| matches!(
        r.kind,
        RowKind::Item {
            item: CabinetItem::Cabinet,
            ..
        }
    )));
    assert_eq!(apply_filter(all.clone(), Filter::All), all);
}

#[test]
fn cabinet_items_have_their_own_menus() {
    use crate::app::outline::target_of;
    use crate::app::outline::tree::{Item, menu};
    let doc = mixed();
    let all = rows(&doc, &BTreeSet::new());
    let labels = |pred: &dyn Fn(&CabinetItem) -> bool| -> Vec<String> {
        let row = all
            .iter()
            .find(|r| matches!(&r.kind, RowKind::Item { item, .. } if pred(item)))
            .unwrap();
        menu(doc.project(), &target_of(row).unwrap())
            .into_iter()
            .filter_map(|i| match i {
                Item::Entry { label, .. } => Some(label),
                _ => None,
            })
            .collect()
    };
    let cab = labels(&|i| matches!(i, CabinetItem::Cabinet));
    assert_eq!(cab, ["Open cabinet", "Open in 3D", "Rename", "Properties…"]);
    let surf = labels(&|i| matches!(i, CabinetItem::Surface(_)));
    assert_eq!(surf, ["Show this surface", "Open in 3D"]);
    let duct = labels(&|i| matches!(i, CabinetItem::Rail { duct: true, .. }));
    assert_eq!(duct, ["Select this duct", "Open in 3D"]);
}

#[test]
fn devices_not_on_the_plate_are_listed_under_the_cabinet() {
    let mut doc = mixed();
    // Every device is placed: no folder.
    assert!(!rows(&doc, &BTreeSet::new()).iter().any(|r| matches!(
        r.kind,
        RowKind::Item {
            item: CabinetItem::Unplaced,
            ..
        }
    )));
    doc.transact("devices", |tx| {
        tx.add_device(DeviceTag::parse("+A1-K1")?, "")?;
        tx.add_device(DeviceTag::parse("+A1-K2")?, "")?;
        Ok(())
    })
    .unwrap();
    let open = rows(&doc, &BTreeSet::new());
    let folder = open
        .iter()
        .find(|r| {
            matches!(
                r.kind,
                RowKind::Item {
                    item: CabinetItem::Unplaced,
                    ..
                }
            )
        })
        .expect("the folder");
    assert!(matches!(&folder.kind, RowKind::Item { label, .. } if label == "Not on the plate (2)"));
    let devices: Vec<&str> = open
        .iter()
        .filter_map(|r| match &r.kind {
            RowKind::Item {
                item: CabinetItem::Device(_),
                label,
                ..
            } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(devices.len(), 2, "{devices:?}");
    // Folded: the devices go, the folder stays.
    let shut = rows(&doc, &BTreeSet::from([folder.key.clone()]));
    assert!(!shut.iter().any(|r| matches!(
        r.kind,
        RowKind::Item {
            item: CabinetItem::Device(_),
            ..
        }
    )));
    assert!(shut.iter().any(|r| r.key == folder.key));
}

#[test]
fn the_not_on_the_plate_folder_offers_place_all() {
    use crate::app::outline::target_of;
    use crate::app::outline::tree::{Act, Item, menu};
    let mut doc = mixed();
    doc.transact("devices", |tx| {
        tx.add_device(DeviceTag::parse("+A1-K1")?, "")?;
        Ok(())
    })
    .unwrap();
    let all = rows(&doc, &BTreeSet::new());
    let folder = all
        .iter()
        .find(|r| {
            matches!(
                r.kind,
                RowKind::Item {
                    item: CabinetItem::Unplaced,
                    ..
                }
            )
        })
        .unwrap();
    let items = menu(doc.project(), &target_of(folder).unwrap());
    assert!(items.iter().any(|i| matches!(
        i,
        Item::Entry {
            label,
            act: Act::PlaceAllUnplaced(_),
            ..
        } if label == "Place all"
    )));
    // A cabinet row does not offer it.
    let cab = all
        .iter()
        .find(|r| {
            matches!(
                &r.kind,
                RowKind::Item {
                    item: CabinetItem::Cabinet,
                    ..
                }
            )
        })
        .unwrap();
    assert!(
        !menu(doc.project(), &target_of(cab).unwrap())
            .iter()
            .any(|i| matches!(
                i,
                Item::Entry {
                    act: Act::PlaceAllUnplaced(_),
                    ..
                }
            ))
    );
}
