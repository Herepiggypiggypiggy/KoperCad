//! The outline's tree, driven the way a person drives it: clicks on rows and
//! empty space, keys, drops, and the edits the menus make.

use eframe::egui;
use novo_core::{DeviceTag, PageId};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::outline::tree::{Act, Item, Target, menu};
use crate::app::outline::{Rename, RenameOf};
use crate::app::pages::PageView;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.app.run(&ctx, Action::PinOutline);
    d.app.settings.outline_pinned = Some(true);
    d.frame();
    d.frame();
    (dir, d)
}

fn click(d: &mut Drive, pos: egui::Pos2, button: egui::PointerButton) {
    let m = egui::Modifiers::NONE;
    d.frame_with(vec![egui::Event::PointerMoved(pos)]);
    d.frame_with(vec![egui::Event::PointerButton {
        pos,
        button,
        pressed: true,
        modifiers: m,
    }]);
    d.frame_with(vec![egui::Event::PointerButton {
        pos,
        button,
        pressed: false,
        modifiers: m,
    }]);
    d.frame();
}

fn key(d: &mut Drive, key: egui::Key, modifiers: egui::Modifiers) {
    d.frame_with(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]);
    d.frame();
}

fn pages(d: &Drive) -> Vec<String> {
    d.doc()
        .project()
        .pages_in_order()
        .into_iter()
        .map(|p| {
            format!("{} {} [{}]", p.name, p.title, p.structure)
                .trim()
                .to_owned()
        })
        .collect()
}

fn row_pos(d: &Drive, key_part: &str) -> egui::Pos2 {
    let (_, rect) = d
        .app
        .ol
        .rects
        .iter()
        .find(|(k, _)| k.contains(key_part))
        .unwrap_or_else(|| panic!("no row {key_part}: {:?}", d.app.ol.rects.keys()));
    rect.center()
}

fn popup_open(d: &Drive) -> bool {
    egui::Popup::is_any_open(&d.ctx)
}

fn page_named(d: &Drive, title: &str) -> PageId {
    d.doc()
        .project()
        .pages()
        .find(|p| p.title == title)
        .unwrap_or_else(|| panic!("no page titled {title}: {:?}", pages(d)))
        .id
}

#[test]
fn right_click_on_empty_space_opens_a_menu() {
    let (_dir, mut d) = drive();
    let space = d.app.ol.empty_space.expect("the empty space is drawn");
    click(&mut d, space.center(), egui::PointerButton::Secondary);
    assert!(popup_open(&d), "a menu opens on empty space");
    // And it is not empty: new page, group, cabinet, expand and collapse.
    let items = menu(d.doc().project(), &Target::Background);
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|i| match i {
            Item::Entry { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        labels,
        [
            "New page",
            "New page group",
            "New cabinet…",
            "Expand all",
            "Collapse all"
        ]
    );
}

#[test]
fn right_click_on_a_page_a_group_and_a_cabinet_opens_their_menus() {
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.frame();
    d.frame();
    d.app.ol.rename = None;
    d.frame();
    // A page row.
    let pos = row_pos(&d, "p:");
    click(&mut d, pos, egui::PointerButton::Secondary);
    assert!(popup_open(&d), "page menu");
    key(&mut d, egui::Key::Escape, egui::Modifiers::NONE);
    // The group row.
    let pos = row_pos(&d, "g:G1");
    click(&mut d, pos, egui::PointerButton::Secondary);
    assert!(popup_open(&d), "group menu");
}

#[test]
fn new_group_page_and_cabinet_name_themselves() {
    let (_dir, mut d) = drive();
    let before = d.doc().project().pages().count();
    // A group: =G1 with its first page, name box open to change it.
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.frame();
    d.frame();
    assert!(
        d.doc()
            .project()
            .page_groups()
            .iter()
            .any(|g| g.to_string() == "=G1")
    );
    assert_eq!(d.doc().project().pages().count(), before + 1);
    assert!(matches!(
        d.app.ol.rename,
        Some(Rename {
            of: RenameOf::Group(_),
            ..
        })
    ));
    d.app.ol.rename = None;
    // The next one continues the pattern.
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.frame();
    assert!(
        d.doc()
            .project()
            .page_groups()
            .iter()
            .any(|g| g.to_string() == "=G2")
    );
    d.app.ol.rename = None;

    // A cabinet: a window with the next name filled in and a plate chosen.
    d.app.perform(Act::NewCabinet {
        in_group: Some(vec!["G1".into()]),
    });
    d.frame();
    d.frame();
    let form = d.app.ol.cabinet_form.as_ref().expect("the window is open");
    assert_eq!(d.app.naming().next_cabinet(d.doc().project()), "CAB1");
    let _ = form;
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.ol.cabinet_form.is_none(), "Enter creates");
    let cab = d
        .doc()
        .project()
        .structure_by_tag(&DeviceTag::parse("+CAB1").unwrap())
        .expect("cabinet +CAB1");
    assert!(cab.enclosure);
    assert!(cab.plate.is_some());
    let page = d
        .doc()
        .project()
        .pages()
        .find(|p| p.structure.to_string() == "=G1+CAB1")
        .expect("its first page sits in the group");
    assert_eq!(page.name, "1");
    // The next cabinet is +CAB2 without typing anything.
    assert_eq!(d.app.naming().next_cabinet(d.doc().project()), "CAB2");
    // One undo takes the cabinet back, plate and page together.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert!(
        d.doc()
            .project()
            .structure_by_tag(&DeviceTag::parse("+CAB1").unwrap())
            .is_none()
    );
}

#[test]
fn a_new_page_opens_its_title_box_and_the_title_sticks() {
    let (_dir, mut d) = drive();
    let here = d.app.new_here();
    d.app.perform(Act::NewPage {
        structure: here,
        after: None,
    });
    d.frame();
    d.frame();
    let Some(Rename {
        of: RenameOf::Page(page),
        ..
    }) = d.app.ol.rename.clone()
    else {
        panic!("a title box opens on the new page");
    };
    // Type a title and press Enter, as the person does.
    d.frame_with(vec![egui::Event::Text("Motor circuit".into())]);
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert_eq!(d.doc().project().page(page).unwrap().title, "Motor circuit");
}

#[test]
fn ctrl_k_in_the_new_cabinet_window_opens_command_search_instead_of_typing() {
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    assert!(d.app.ol.cabinet_form.is_some());
    key(&mut d, egui::Key::K, egui::Modifiers::COMMAND);
    assert!(d.app.ol.cabinet_form.is_none(), "the window closes");
    assert!(d.app.wb.field.is_open(), "command search opens");
}

#[test]
fn keys_rename_delete_and_move_the_selected_row() {
    let (_dir, mut d) = drive();
    let here = d.app.new_here();
    for title in ["One", "Two"] {
        d.app.perform(Act::NewPage {
            structure: here.clone(),
            after: None,
        });
        d.frame();
        d.frame();
        d.frame_with(vec![egui::Event::Text(title.into())]);
        key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    }
    d.app.ol.rename = None;
    d.frame();
    let two = page_named(&d, "Two");
    let one = page_named(&d, "One");
    let before = pages(&d);

    // Click the row of "One": it is selected and the keys act on it.
    let pos = row_pos(&d, &format!("p:{}:0", one.0));
    click(&mut d, pos, egui::PointerButton::Primary);
    assert!(d.app.ol.focused);

    // Ctrl+Down moves it below "Two".
    key(&mut d, egui::Key::ArrowDown, egui::Modifiers::COMMAND);
    d.frame();
    let order = d.doc().project().sibling_pages(one);
    assert!(
        order.iter().position(|p| *p == one) > order.iter().position(|p| *p == two),
        "{order:?}"
    );

    // F2 opens the title box, Escape closes it without a change.
    key(&mut d, egui::Key::F2, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.ol.rename.is_some(), "F2 renames");
    key(&mut d, egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.ol.rename.is_none());
    assert_eq!(d.doc().project().page(one).unwrap().title, "One");

    // Delete removes the page, and Ctrl+Z brings it back.
    let count = d.doc().project().pages().count();
    key(&mut d, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!(
        d.doc().project().pages().count(),
        count,
        "Delete asks first"
    );
    d.app.accept_confirm();
    assert_eq!(d.doc().project().pages().count(), count - 1);
    assert!(d.doc().project().page(one).is_none());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert_eq!(d.doc().project().pages().count(), count);
    let _ = before;
}

#[test]
fn delete_on_the_canvas_still_belongs_to_the_canvas() {
    // With the tree not focused, Delete is not taken by the outline.
    let (_dir, mut d) = drive();
    d.app.ol.focused = false;
    d.app.ol.selected = None;
    let count = d.doc().project().pages().count();
    key(&mut d, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!(d.doc().project().pages().count(), count);
}

#[test]
fn grouping_moves_pages_and_numbering_follows() {
    let (_dir, mut d) = drive();
    // Two groups with a page each, both numbered 1.
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.app.ol.rename = None;
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.app.ol.rename = None;
    d.frame();
    let in_g2 = d
        .doc()
        .project()
        .pages()
        .find(|p| p.structure.to_string() == "=G2")
        .unwrap()
        .id;
    assert_eq!(d.doc().project().page(in_g2).unwrap().name, "1");
    d.app.perform(Act::MoveTo {
        page: in_g2,
        function: Some(vec!["G1".into()]),
        location: None,
    });
    d.frame();
    let p = d.doc().project().page(in_g2).unwrap();
    assert_eq!(p.structure.to_string(), "=G1");
    assert_eq!(p.name, "2", "took the next number in the group it joined");
    d.app
        .perform(Act::Renumber(DeviceTag::parse("=G1").unwrap()));
    assert!(pages(&d).iter().any(|p| p.starts_with("2 ")));
}

#[test]
fn collapse_and_expand_all_fold_the_tree() {
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.app.ol.rename = None;
    d.frame();
    let open_rows = d.app.ol.rows.len();
    d.app.perform(Act::FoldAll(true));
    d.frame();
    assert!(d.app.ol.rows.len() < open_rows, "folded");
    d.app.perform(Act::FoldAll(false));
    d.frame();
    assert_eq!(d.app.ol.rows.len(), open_rows);
}

#[test]
fn deleting_a_group_asks_first_and_undoes() {
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewGroup { in_cabinet: None });
    d.app.ol.rename = None;
    d.frame();
    let before = d.doc().project().pages().count();
    d.app.perform(Act::DeleteLevelAndPages(
        novo_core::Aspect::Function,
        vec!["G1".into()],
    ));
    d.frame();
    assert!(d.app.ol.confirm.is_some(), "asks first");
    assert_eq!(d.doc().project().pages().count(), before, "nothing yet");
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.ol.confirm.is_none());
    assert_eq!(d.doc().project().pages().count(), before - 1);
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert_eq!(d.doc().project().pages().count(), before);
}

#[test]
fn a_page_dragged_onto_a_cabinet_is_filed_there() {
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    d.frame();
    // The new page sits in +CAB1; make a loose page and drag it there.
    let here = DeviceTag::default();
    d.app.perform(Act::NewPage {
        structure: here,
        after: None,
    });
    d.frame();
    d.frame();
    d.frame_with(vec![egui::Event::Text("Loose".into())]);
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.app.ol.rename = None;
    d.frame();
    d.frame();
    let loose = page_named(&d, "Loose");
    let from = row_pos(&d, &format!("p:{}:0", loose.0));
    let to = row_pos(&d, "c:CAB1");
    let m = egui::Modifiers::NONE;
    d.frame_with(vec![egui::Event::PointerMoved(from)]);
    d.frame_with(vec![egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: m,
    }]);
    for step in 1..=8 {
        let t = step as f32 / 8.0;
        d.frame_with(vec![egui::Event::PointerMoved(from.lerp(to, t))]);
    }
    d.frame_with(vec![egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: m,
    }]);
    d.frame();
    d.frame();
    assert_eq!(
        d.doc().project().page(loose).unwrap().structure.to_string(),
        "+CAB1",
        "dropped on the cabinet row"
    );
}

#[test]
fn the_example_project_shows_as_a_tree_in_both_views() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.frame();
    let dump = |d: &Drive| -> Vec<String> {
        d.app
            .ol
            .rows
            .iter()
            .map(|r| format!("{}{:?}", "  ".repeat(r.depth), r.key))
            .collect()
    };
    let groups = dump(&d);
    assert!(!groups.is_empty());
    d.app.page_view = PageView::Location;
    d.frame();
    d.frame();
    let cabinets = dump(&d);
    assert!(!cabinets.is_empty());
    eprintln!(
        "groups view:\n{}\ncabinets view:\n{}",
        groups.join("\n"),
        cabinets.join("\n")
    );
}

#[test]
fn the_example_project_is_filed_by_its_tags() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.frame();
    let shape: Vec<String> = d
        .app
        .ol
        .rows
        .iter()
        .filter(|r| r.key.contains("g:") || r.key.contains("c:"))
        .map(|r| r.key.clone())
        .collect();
    assert!(
        shape.iter().any(|k| k.contains("g:A1")),
        "group =A1 in the tree: {shape:?}"
    );
    assert!(
        shape
            .iter()
            .any(|k| k.contains("/c:CAB") || k.contains("c:CAB")),
        "cabinet +CAB in the tree: {shape:?}"
    );
    // Nothing left to offer.
    assert!(
        crate::app::outline::tree::suggest_filing(d.doc().project()).is_empty(),
        "the example's drawn pages are all filed"
    );
}

#[test]
fn unfiled_pages_are_offered_a_home_from_their_devices() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    // Unfile the example's pages, as an imported project would be.
    let ids: Vec<PageId> = d
        .doc()
        .project()
        .pages()
        .filter(|p| !matches!(p.kind, novo_core::PageKind::Generated { .. }))
        .map(|p| p.id)
        .collect();
    for page in &ids {
        d.app.perform(Act::MoveTo {
            page: *page,
            function: Some(Vec::new()),
            location: Some(Vec::new()),
        });
    }
    d.frame();
    let plan = crate::app::outline::tree::suggest_filing(d.doc().project());
    assert_eq!(plan.len(), ids.len());
    assert!(plan.iter().all(|(_, s)| s.function == ["A1"]));
    d.app.perform(Act::AutoFile);
    d.frame();
    assert!(crate::app::outline::tree::suggest_filing(d.doc().project()).is_empty());
    assert!(
        d.doc()
            .project()
            .pages()
            .any(|p| p.structure.function == ["A1"] && !p.structure.location.is_empty())
    );
    // One undo puts them back.
    d.app.run(&ctx, Action::Undo);
    assert_eq!(
        crate::app::outline::tree::suggest_filing(d.doc().project()).len(),
        ids.len()
    );
}

#[test]
fn naming_prefixes_start_a_project_that_has_no_names() {
    let (_dir, mut d) = drive();
    d.app.settings.group_prefix = "Sec".into();
    d.app.settings.cabinet_prefix = "K".into();
    let n = d.app.naming();
    // A new project has no group or cabinet to continue.
    let project = d.doc().project();
    assert!(crate::app::outline::tree::group_names(project).is_empty());
    assert_eq!(n.next_group(project), "Sec1");
    assert_eq!(n.next_cabinet(project), "K1");
}

#[test]
fn the_outline_lists_wires_and_cables_and_a_click_goes_to_the_wire() {
    use novo_core::{CableCore, Endpoint, Point, Wire};
    let (_dir, mut d) = drive();
    let page = d.app.current_page.unwrap();
    let ((wire, cable), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Wire and cable", |tx| {
            let a = tx.add_junction(page, Point::new(0.0, 0.0))?;
            let b = tx.add_junction(page, Point::new(20.0, 0.0))?;
            let wire = tx.insert(|id| {
                let mut w = Wire::new(id, page, Endpoint::junction(a), Endpoint::junction(b));
                w.number = Some("105".into());
                w
            })?;
            let cable =
                tx.add_cable(DeviceTag::parse("-W1").unwrap(), vec![CableCore::new("1")])?;
            tx.assign_core(cable, 0, Some(wire))?;
            Ok((wire, cable))
        })
        .unwrap();
    d.app.page_filter = "105".into();
    d.frame();
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let groups = crate::app::outline::items::wire_groups(project, "105");
    assert_eq!(groups[0].wires[0].id, wire);
    let cables = crate::app::outline::items::cable_items(project, "");
    assert_eq!(cables[0].id, cable);
    assert_eq!(cables[0].first_wire, Some(wire));
    // What a click on either row does.
    d.app.go_to_wire(wire);
    assert_eq!(
        d.app.wb.jump.item,
        Some((page, novo_core::AnyId::Wire(wire)))
    );
    d.frame();
    assert!(d.app.wb.jump.item.is_none(), "the wire was selected");
}

#[test]
fn a_cable_row_selects_all_its_wired_cores_on_the_page() {
    use novo_core::{AnyId, CableCore, Endpoint, Point, Wire};
    let (_dir, mut d) = drive();
    let page = d.app.current_page.unwrap();
    let ((w1, w2, cable), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Cable with two wired cores", |tx| {
            let a = tx.add_junction(page, Point::new(0.0, 0.0))?;
            let b = tx.add_junction(page, Point::new(20.0, 0.0))?;
            let wire = |tx: &mut novo_core::Tx<'_>, n: &str| {
                tx.insert(|id| {
                    let mut w = Wire::new(id, page, Endpoint::junction(a), Endpoint::junction(b));
                    w.number = Some(n.into());
                    w
                })
            };
            let w1 = wire(tx, "1")?;
            let w2 = wire(tx, "2")?;
            let cores = vec![
                CableCore::new("1"),
                CableCore::new("2"),
                CableCore::new("3"),
            ];
            let cable = tx.add_cable(DeviceTag::parse("-W1").unwrap(), cores)?;
            tx.assign_core(cable, 0, Some(w1))?;
            tx.assign_core(cable, 2, Some(w2))?;
            Ok((w1, w2, cable))
        })
        .unwrap();
    let project = d.app.backend.document().unwrap().project();
    let item = &crate::app::outline::items::cable_items(project, "")[0];
    assert_eq!(item.id, cable);
    assert_eq!(
        item.wires,
        vec![w1, w2],
        "core order, unwired cores skipped"
    );
    // What a click on the row does.
    d.app.go_to_cable_wires(&item.wires.clone());
    d.frame();
    d.frame();
    assert!(d.app.wb.jump.items.is_none(), "the wires were selected");
    let view = d.app.canvas.schematic().unwrap();
    for w in [w1, w2] {
        assert!(
            view.canvas
                .selection
                .contains(novo_canvas::model::item_id(AnyId::Wire(w)))
        );
    }
    assert_eq!(view.canvas.selection.len(), 2);
}

// ---------------------------------------------------------------------
// Several pages at once

/// A click with `held` down.
fn click_held(d: &mut Drive, pos: egui::Pos2, held: egui::Modifiers) {
    let button = egui::PointerButton::Primary;
    d.frame_held(held, vec![egui::Event::PointerMoved(pos)]);
    d.frame_held(
        held,
        vec![egui::Event::PointerButton {
            pos,
            button,
            pressed: true,
            modifiers: held,
        }],
    );
    d.frame_held(
        held,
        vec![egui::Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: held,
        }],
    );
    d.frame_held(egui::Modifiers::NONE, Vec::new());
}

fn click_page(d: &mut Drive, page: PageId, held: egui::Modifiers) {
    // Rows that moved leave old rectangles behind: look at this frame's.
    d.app.ol.rects.clear();
    d.frame();
    let pos = row_of(d, page);
    click_held(d, pos, held);
}

/// Five pages in one group, numbered 1 to 5 in the tree.
fn five_pages() -> (tempfile::TempDir, Drive, Vec<PageId>) {
    let (dir, mut d) = drive();
    for _ in 0..4 {
        d.app.perform(Act::NewPage {
            structure: DeviceTag::default(),
            after: None,
        });
        d.app.ol.rename = None;
        d.frame();
        d.frame();
    }
    let ids: Vec<PageId> = d
        .doc()
        .project()
        .pages_in_order()
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids.len(), 5, "{:?}", pages(&d));
    (dir, d, ids)
}

fn row_of(d: &Drive, page: PageId) -> egui::Pos2 {
    row_pos(d, &format!("p:{}:0", page.0))
}

fn picked(d: &Drive) -> Vec<PageId> {
    d.app.ol.chosen_pages()
}

#[test]
fn ctrl_and_shift_click_select_several_pages_without_opening_them() {
    let (_dir, mut d, ids) = five_pages();
    let ctrl = egui::Modifiers::COMMAND;
    let shift = egui::Modifiers::SHIFT;
    click_page(&mut d, ids[0], egui::Modifiers::NONE);
    assert_eq!(d.app.current_page, Some(ids[0]));
    // Ctrl+click adds, and keeps the page that was selected.
    click_page(&mut d, ids[2], ctrl);
    assert_eq!(picked(&d), [ids[0], ids[2]]);
    assert_eq!(
        d.app.current_page,
        Some(ids[0]),
        "a Ctrl click opens nothing"
    );
    // Ctrl+click on a picked page takes it out.
    click_page(&mut d, ids[0], ctrl);
    assert_eq!(picked(&d), [ids[2]]);
    // Shift+click takes the range from the last plain or Ctrl click.
    click_page(&mut d, ids[4], shift);
    assert_eq!(
        picked(&d),
        ids,
        "from the last click, even one that took a page out"
    );
    click_page(&mut d, ids[1], shift);
    assert_eq!(picked(&d), [ids[0], ids[1]]);
    // A plain click goes back to one page.
    click_page(&mut d, ids[3], egui::Modifiers::NONE);
    assert_eq!(picked(&d), [ids[3]]);
    assert!(d.app.ol.picked.is_empty());
}

#[test]
fn ctrl_a_selects_every_page_and_escape_clears_it() {
    let (_dir, mut d, ids) = five_pages();
    click_page(&mut d, ids[1], egui::Modifiers::NONE);
    key(&mut d, egui::Key::A, egui::Modifiers::COMMAND);
    assert_eq!(picked(&d), ids);
    key(&mut d, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(d.app.ol.picked.is_empty());
}

/// Drags `from` to `to` with the pointer, in steps.
fn drag(d: &mut Drive, from: egui::Pos2, to: egui::Pos2) {
    let m = egui::Modifiers::NONE;
    d.frame_with(vec![egui::Event::PointerMoved(from)]);
    d.frame_with(vec![egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: m,
    }]);
    for step in 1..=8 {
        let t = step as f32 / 8.0;
        d.frame_with(vec![egui::Event::PointerMoved(from.lerp(to, t))]);
    }
    d.frame_with(vec![egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: m,
    }]);
    d.frame();
    d.frame();
}

fn order(d: &Drive) -> Vec<PageId> {
    d.doc()
        .project()
        .pages_in_order()
        .into_iter()
        .map(|p| p.id)
        .collect()
}

#[test]
fn dragging_one_selected_page_drags_them_all_as_one_undo_step() {
    let (_dir, mut d, ids) = five_pages();
    click_page(&mut d, ids[0], egui::Modifiers::NONE);
    click_page(&mut d, ids[1], egui::Modifiers::COMMAND);
    assert_eq!(picked(&d), [ids[0], ids[1]]);
    let from = row_of(&d, ids[1]);
    let mut to = row_of(&d, ids[3]);
    to.y += 8.0; // the lower half: after page 4
    drag(&mut d, from, to);
    assert_eq!(order(&d), [ids[2], ids[3], ids[0], ids[1], ids[4]]);
    // The pages keep their names, so references that print them stay right.
    let names: Vec<String> = ids
        .iter()
        .map(|id| d.doc().project().page(*id).unwrap().name.clone())
        .collect();
    assert_eq!(names, ["1", "2", "3", "4", "5"]);
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert_eq!(order(&d), ids, "one undo puts the whole block back");
}

#[test]
fn a_dragged_page_outside_the_selection_moves_alone() {
    let (_dir, mut d, ids) = five_pages();
    click_page(&mut d, ids[0], egui::Modifiers::NONE);
    click_page(&mut d, ids[1], egui::Modifiers::COMMAND);
    let from = row_of(&d, ids[4]);
    let mut to = row_of(&d, ids[2]);
    to.y -= 8.0;
    drag(&mut d, from, to);
    assert_eq!(order(&d), [ids[0], ids[1], ids[4], ids[2], ids[3]]);
}

#[test]
fn selected_pages_are_filed_duplicated_and_deleted_together() {
    let (_dir, mut d, ids) = five_pages();
    d.app.perform(Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    d.frame();
    click_page(&mut d, ids[1], egui::Modifiers::NONE);
    click_page(&mut d, ids[3], egui::Modifiers::COMMAND);
    // Dropped on the cabinet row: both are filed there, in one step.
    let from = row_of(&d, ids[3]);
    let to = row_pos(&d, "c:CAB1");
    drag(&mut d, from, to);
    for id in [ids[1], ids[3]] {
        assert_eq!(
            d.doc().project().page(id).unwrap().structure.to_string(),
            "+CAB1"
        );
    }
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    for id in [ids[1], ids[3]] {
        assert_eq!(
            d.doc().project().page(id).unwrap().structure.to_string(),
            ""
        );
    }

    let before = d.doc().project().pages().count();
    key(&mut d, egui::Key::D, egui::Modifiers::COMMAND);
    assert_eq!(d.doc().project().pages().count(), before + 2, "two copies");
    d.app.run(&ctx, Action::Undo);
    assert_eq!(d.doc().project().pages().count(), before);

    d.app.ol.focused = true;
    click_page(&mut d, ids[1], egui::Modifiers::NONE);
    click_page(&mut d, ids[3], egui::Modifiers::COMMAND);
    key(&mut d, egui::Key::Delete, egui::Modifiers::NONE);
    d.app.accept_confirm();
    assert_eq!(d.doc().project().pages().count(), before - 2);
    assert!(d.doc().project().page(ids[1]).is_none());
    d.app.run(&ctx, Action::Undo);
    assert_eq!(
        d.doc().project().pages().count(),
        before,
        "one undo brings both back"
    );
}

#[test]
fn ctrl_arrow_moves_the_selected_block_one_place() {
    let (_dir, mut d, ids) = five_pages();
    click_page(&mut d, ids[2], egui::Modifiers::NONE);
    click_page(&mut d, ids[3], egui::Modifiers::COMMAND);
    key(&mut d, egui::Key::ArrowUp, egui::Modifiers::COMMAND);
    assert_eq!(order(&d), [ids[0], ids[2], ids[3], ids[1], ids[4]]);
    key(&mut d, egui::Key::ArrowDown, egui::Modifiers::COMMAND);
    assert_eq!(order(&d), ids);
}

#[test]
fn a_picked_enclosure_gives_the_cabinet_its_plate_and_a_record_with_sources() {
    use novo_layout::spec::{EnclosureSpec, Source};
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    let list = [novo_layout::sizing::EnclosureSize {
        name: "Test box".into(),
        width: 600.0,
        height: 800.0,
        depth: 300.0,
        plate_width: 500.0,
        plate_height: 700.0,
        margin: 5.0,
        material: novo_layout::sizing::Material::Steel,
        wall: 0.0,
        ip: String::new(),
    }];
    {
        let form = d.app.ol.cabinet_form.as_mut().expect("window open");
        form.choices = crate::app::enclosure_pick::from_list(&list);
        form.picker.picked = Some(0);
    }
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    let cab = d
        .doc()
        .project()
        .structure_by_tag(&DeviceTag::parse("+CAB1").unwrap())
        .expect("cabinet +CAB1");
    let plate = cab.plate.expect("plate");
    assert_eq!(
        (plate.width, plate.height, plate.margin),
        (500.0, 700.0, 5.0)
    );
    let spec = EnclosureSpec::read(&cab.properties);
    assert_eq!(spec.width.unwrap().value, 600.0);
    assert_eq!(spec.depth.unwrap().source, Source::Typed);
    assert_eq!(
        cab.properties.get("depth_mm"),
        Some(&novo_core::Value::Float(300.0))
    );
    // One undo removes the cabinet and its record together.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert!(
        d.doc()
            .project()
            .structure_by_tag(&DeviceTag::parse("+CAB1").unwrap())
            .is_none()
    );
}

#[test]
fn a_cabinet_made_from_a_step_file_keeps_its_sizes_name_and_hash() {
    use novo_layout::spec::{EnclosureSpec, Source};
    let (_dir, mut d) = drive();
    d.app.perform(Act::NewCabinet { in_group: None });
    d.frame();
    d.frame();
    let bytes = include_bytes!("../../../../../../qa/fixtures/enclosure-step/TS-600x1800x500.stp")
        .as_slice();
    let read =
        crate::app::enclosure_pick::read_step_bytes("TS-600x1800x500.stp", bytes, "").unwrap();
    let sha = read.sha256.clone();
    d.app
        .ol
        .cabinet_form
        .as_mut()
        .expect("window open")
        .step
        .read = Some(read);
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    let cab = d
        .doc()
        .project()
        .structure_by_tag(&DeviceTag::parse("+CAB1").unwrap())
        .expect("cabinet +CAB1");
    let plate = cab.plate.expect("plate");
    assert_eq!((plate.width, plate.height), (500.0, 1600.0));
    let spec = EnclosureSpec::read(&cab.properties);
    assert_eq!(spec.height.unwrap().value, 1800.0);
    assert_eq!(spec.height.unwrap().source, Source::Step);
    assert_eq!(spec.step_name, "TS-600x1800x500.stp");
    assert_eq!(spec.step_sha256, sha);
    assert_eq!(
        cab.properties.get("depth_mm"),
        Some(&novo_core::Value::Float(500.0))
    );
}

#[test]
fn a_page_added_after_another_gets_a_name_that_sorts_between() {
    let (_dir, mut d) = drive();
    let here = d.app.new_here();
    for _ in 0..2 {
        d.app.perform(Act::NewPage {
            structure: here.clone(),
            after: None,
        });
    }
    let first = d
        .doc()
        .project()
        .pages_in_order()
        .first()
        .map(|p| p.id)
        .expect("a first page");
    d.app.perform(Act::NewPage {
        structure: here,
        after: Some(first),
    });
    let names: Vec<String> = d
        .doc()
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let mut sorted = names.clone();
    sorted.sort_by(|a, b| novo_core::natural_cmp(a, b));
    assert_eq!(names, sorted, "the list order and the numbers agree");
}

#[test]
fn a_page_number_with_a_dot_is_refused_and_the_form_stays_open() {
    let (_dir, mut d) = drive();
    let page = d.doc().project().pages().next().unwrap().id;
    let name = d.doc().project().page(page).unwrap().name.clone();
    d.app
        .perform(Act::Properties(crate::app::outline::tree::Key::Page(page)));
    d.frame();
    let Some(crate::app::outline::PropsForm::Page { number, .. }) = d.app.ol.props.as_mut() else {
        panic!("the page form opens");
    };
    *number = "3.4".into();
    key(&mut d, egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert_eq!(
        d.doc().project().page(page).unwrap().name,
        name,
        "unchanged"
    );
    assert!(d.app.ol.props.is_some(), "the form stays open");
}

#[test]
fn a_cabinet_item_row_opens_the_cabinet_on_that_surface() {
    use crate::app::outline::tree::{CabinetItem, RowKind};
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.page_view = PageView::Location;
    d.frame();
    d.frame();
    let items: Vec<_> = d
        .app
        .ol
        .rows
        .iter()
        .filter(|r| matches!(r.kind, RowKind::Item { .. }))
        .map(|r| (r.key.clone(), r.kind.clone()))
        .collect();
    assert!(
        items.iter().any(|(_, k)| matches!(
            k,
            RowKind::Item {
                item: CabinetItem::Cabinet,
                ..
            }
        )),
        "the example's cabinet is in the tree: {items:?}"
    );
    let (key, _) = items
        .iter()
        .find(|(_, k)| {
            matches!(
                k,
                RowKind::Item {
                    item: CabinetItem::Surface(_),
                    ..
                }
            )
        })
        .expect("a surface row")
        .clone();
    let rect = d.app.ol.rects[&key];
    assert_ne!(d.app.workspace(), crate::app::workspace::Workspace::Cabinet);
    click(&mut d, rect.center(), egui::PointerButton::Primary);
    assert_eq!(d.app.workspace(), crate::app::workspace::Workspace::Cabinet);
    assert!(d.app.cabinet.location.is_some());
}

#[test]
fn the_chevron_folds_the_cabinet_and_its_plate_and_the_row_still_opens_it() {
    use crate::app::outline::tree::{CabinetItem, RowKind};
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.page_view = PageView::Location;
    d.frame();
    d.frame();
    let foldable_item = |d: &Drive, want_cabinet: bool| {
        d.app
            .ol
            .rows
            .iter()
            .find(|r| match &r.kind {
                RowKind::Item { item, .. } => {
                    r.foldable && (matches!(item, CabinetItem::Cabinet) == want_cabinet)
                }
                _ => false,
            })
            .map(|r| (r.key.clone(), r.depth))
    };
    for want_cabinet in [true, false] {
        let (key, depth) = foldable_item(&d, want_cabinet).expect("a foldable item row");
        let rect = d.app.ol.rects[&key];
        let x0 = rect.left() + 4.0 + depth as f32 * super::super::INDENT;
        let chevron = egui::pos2(x0 + 6.0, rect.center().y);
        assert!(!d.app.ol.collapsed.contains(&key));
        click(&mut d, chevron, egui::PointerButton::Primary);
        assert!(d.app.ol.collapsed.contains(&key), "chevron folds {key}");
        let rect = d.app.ol.rects[&key];
        click(
            &mut d,
            egui::pos2(x0 + 6.0, rect.center().y),
            egui::PointerButton::Primary,
        );
        assert!(!d.app.ol.collapsed.contains(&key), "chevron unfolds {key}");
    }
}

#[test]
fn a_project_with_only_a_cabinet_lands_in_cabinet_and_the_breadcrumb_follows() {
    use crate::app::outline::tree::{CabinetSpec, add_cabinet};
    use crate::app::workspace::Workspace;
    let (_dir, mut d) = drive();
    // The new project starts with a page: a project with pages lands in Schematic.
    d.app.land_on_cabinet_when_only_cabinet();
    assert_eq!(d.app.workspace(), Workspace::Schematic);
    let pages: Vec<_> = d
        .doc()
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.id)
        .collect();
    d.app.edit("Cabinet", |tx| {
        for p in &pages {
            tx.delete_page(*p)?;
        }
        add_cabinet(
            tx,
            &CabinetSpec {
                name: "A1".into(),
                group: Vec::new(),
                plate: crate::app::outline::tree::DEFAULT_PLATE,
                first_page: false,
            },
        )?;
        Ok(())
    });
    d.app.land_on_cabinet_when_only_cabinet();
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    assert_eq!(
        d.app.cabinet.location.as_ref().map(|l| l.to_string()),
        Some("+A1".to_owned())
    );
}

#[test]
fn the_current_row_follows_the_workspace() {
    use crate::app::outline::tree::{CabinetItem, RowKind};
    use crate::app::workspace::Workspace;
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.page_view = PageView::Location;
    d.frame();
    d.frame();
    let cabinet = d
        .app
        .ol
        .rows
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
        .cloned()
        .expect("the cabinet row");
    // Schematic: the page row is the current one, the cabinet row is not.
    assert!(d.app.page_row_is_current_here());
    assert!(!d.app.item_is_shown(&cabinet));
    // Cabinet: the cabinet row, not a page.
    d.app.open_cabinet_item(
        match &cabinet.kind {
            RowKind::Item { structure, .. } => *structure,
            _ => unreachable!(),
        },
        &CabinetItem::Cabinet,
    );
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    assert!(!d.app.page_row_is_current_here());
    assert!(d.app.item_is_shown(&cabinet));
    // 3D shows the same enclosure: its cabinet row is current, no page row is.
    d.app.switch_workspace(Workspace::View3d);
    d.frame();
    assert!(!d.app.page_row_is_current_here());
    assert!(d.app.item_is_shown(&cabinet), "3D shows the cabinet row");
    // Reports are about no page.
    d.app.switch_workspace(Workspace::Reports);
    d.frame();
    assert!(!d.app.page_row_is_current_here());
    assert!(!d.app.item_is_shown(&cabinet));
    // Commissioning walks a page.
    d.app.switch_workspace(Workspace::Commissioning);
    d.frame();
    assert!(d.app.page_row_is_current_here());
}
