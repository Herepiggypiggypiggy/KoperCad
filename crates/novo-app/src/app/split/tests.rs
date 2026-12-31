//! Split view through the real frame loop.

use eframe::egui;

use super::ViewState;
use super::layout::Zone;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;
use crate::app::{Action, NovoApp};

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

fn frames(d: &mut Drive) {
    for _ in 0..4 {
        d.frame();
    }
}

fn pane_kinds(app: &NovoApp) -> Vec<Workspace> {
    app.split
        .tree
        .iter()
        .flat_map(super::layout::Node::panes)
        .filter_map(|id| app.split.pane(id).map(|p| p.kind))
        .collect()
}

#[test]
fn a_view_opened_beside_takes_the_focus_and_closing_it_goes_back() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    assert_eq!(
        pane_kinds(&d.app),
        [Workspace::Schematic, Workspace::Cabinet]
    );
    assert_eq!(d.app.workspace(), Workspace::Cabinet);

    let focus = d.app.split.focus;
    d.app.close_pane(focus);
    frames(&mut d);
    assert!(!d.app.split.active());
    assert_eq!(d.app.workspace(), Workspace::Schematic);
    assert!(d.app.settings.split_view.is_empty());
}

#[test]
fn a_second_3d_view_keeps_its_own_display_switches() {
    let (_dir, mut d) = drive();
    d.app.switch_workspace(Workspace::View3d);
    d.app.open_in_split(Workspace::View3d, None, Zone::Right);
    frames(&mut d);
    assert_eq!(pane_kinds(&d.app), [Workspace::View3d, Workspace::View3d]);
    let second = d.app.split.focus;
    d.app.view3d.heat.lines = true;
    d.app.focus_pane(1);
    frames(&mut d);
    assert!(!d.app.view3d.heat.lines, "the first view keeps its own");
    d.app.focus_pane(second);
    assert!(d.app.view3d.heat.lines);

    // Closing the first view leaves the second with its settings.
    d.app.focus_pane(1);
    d.app.close_pane(1);
    frames(&mut d);
    assert!(d.app.view3d.heat.lines);
}

#[test]
fn going_to_a_view_focuses_its_pane_or_replaces_the_focused_one() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    d.app.switch_workspace(Workspace::Schematic);
    assert_eq!(d.app.split.focus, 1);
    d.app.switch_workspace(Workspace::View3d);
    frames(&mut d);
    assert_eq!(pane_kinds(&d.app), [Workspace::View3d, Workspace::Cabinet]);
    d.app.switch_workspace(Workspace::Commissioning);
    frames(&mut d);
    assert!(
        !d.app.split.active(),
        "commissioning takes the whole window"
    );
}

#[test]
fn two_schematic_panes_show_their_own_page() {
    let (_dir, mut d) = drive();
    let first = d.app.current_page;
    d.app
        .open_in_split(Workspace::Schematic, None, Zone::Bottom);
    frames(&mut d);
    let second = d.app.split.focus;
    d.app.current_page = None;
    d.app.focus_pane(1);
    assert_eq!(d.app.current_page, first);
    d.app.focus_pane(second);
    assert_eq!(d.app.current_page, None);
    // Drawn again, a pane without a page is given one.
    frames(&mut d);
    assert_eq!(d.app.current_page, first);
}

#[test]
fn the_split_is_put_back_from_the_settings() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    d.app.open_in_split(Workspace::View3d, None, Zone::Bottom);
    frames(&mut d);
    let saved = d.app.settings.split_view.clone();
    let kinds = pane_kinds(&d.app);
    d.app.split = Default::default();
    d.app.settings.split_view = saved;
    d.app.restore_split();
    frames(&mut d);
    assert_eq!(pane_kinds(&d.app), kinds);
    assert_eq!(d.app.workspace(), Workspace::View3d);
}

#[test]
fn a_click_in_the_other_pane_focuses_it() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let first = d.app.split.rects[0].1;
    assert_eq!(d.app.split.rects[0].0, 1);
    let at = first.center();
    for pressed in [true, false] {
        d.frame_with(vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    frames(&mut d);
    assert_eq!(d.app.split.focus, 1);
    assert_eq!(d.app.workspace(), Workspace::Schematic);
}

#[test]
fn the_first_click_on_an_unfocused_pane_s_menu_opens_it() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let pane = d.app.split.rects[0].1;
    // The view menu stands at the left of the first pane's header.
    let at = pane.min + egui::vec2(30.0, 12.0);
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        d.frame_with(vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    frames(&mut d);
    assert_eq!(d.app.split.focus, 1);
    assert!(
        egui::Popup::is_any_open(&d.ctx),
        "the menu opened on that click"
    );
}

#[test]
fn a_device_picked_in_one_drawing_is_picked_in_the_other() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Schematic, None, Zone::Right);
    frames(&mut d);
    let project = d.app.backend.document().unwrap().project();
    let page = d.app.current_page.unwrap();
    let symbol = project
        .symbols()
        .find(|s| s.page == page && s.device().is_some())
        .unwrap();
    let item = novo_canvas::model::item_id(novo_core::AnyId::Symbol(symbol.id));
    d.app
        .canvas
        .schematic()
        .unwrap()
        .canvas
        .selection
        .apply([item], novo_canvas::SelectOp::Replace);
    frames(&mut d);
    let other = d
        .app
        .split
        .panes
        .iter_mut()
        .find_map(|p| match &mut p.own {
            Some(ViewState::Schematic { canvas, .. }) => canvas.schematic(),
            _ => None,
        })
        .unwrap();
    assert!(other.canvas.selection.ids().contains(&item));
}

#[test]
fn the_pointer_on_a_drawing_is_marked_in_the_other() {
    let (_dir, mut d) = drive();
    d.app.open_in_split(Workspace::Schematic, None, Zone::Right);
    frames(&mut d);
    let (id, rect) = d.app.split.rects[0];
    let at = rect.center();
    for _ in 0..3 {
        d.frame_with(vec![egui::Event::PointerMoved(at)]);
    }
    let hover = d.app.split.linked.shown.expect("a hover");
    assert_eq!(hover.pane, id);
    assert!(hover.sheet.is_some());
}

#[test]
fn a_wire_picked_in_the_drawing_is_picked_on_the_plate() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let project = d.app.backend.document().unwrap().project();
    let page = d.app.current_page;
    let wire = project.wires().find(|w| Some(w.page) == page).unwrap().id;
    let item = novo_canvas::model::item_id(novo_core::AnyId::Wire(wire));
    d.app.focus_pane(1);
    d.app
        .canvas
        .schematic()
        .unwrap()
        .canvas
        .selection
        .apply([item], novo_canvas::SelectOp::Replace);
    frames(&mut d);
    assert_eq!(d.app.cabinet.picked_wire, Some(wire.raw()));
    assert!(!d.app.cabinet.routes, "the routes panel stays closed");
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    frames(&mut d);
    assert_eq!(d.app.cabinet.picked_wire, None);
}

/// A click on a wire picks one run of it and selects nothing: the plate follows that too.
#[test]
fn a_wire_clicked_in_the_drawing_is_followed_though_nothing_is_selected() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let project = d.app.backend.document().unwrap().project();
    let page = d.app.current_page;
    let wire = project.wires().find(|w| Some(w.page) == page).unwrap().id;
    d.app.focus_pane(0);
    let view = d.app.canvas.schematic().unwrap();
    view.pick_wire_part(Some(novo_canvas::model::WirePart {
        wire,
        kind: novo_canvas::model::WirePartKind::Segment(0),
    }));
    frames(&mut d);
    assert!(d.app.selection().is_empty());
    assert_eq!(d.app.cabinet.picked_wire, Some(wire.raw()));
}

/// winit takes the pointer away in the same frame a finger lifts: the view
/// dragged from the top bar must still land.
#[test]
fn a_view_dragged_by_finger_lands_where_it_lifts() {
    let (_dir, mut d) = drive();
    let size = egui::vec2(1366.0, 768.0);
    d.frame_sized(size, Vec::new());
    let at = egui::pos2(1200.0, 400.0);
    let touch = |phase| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos: at,
        force: None,
    };
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(
        size,
        vec![
            touch(egui::TouchPhase::Start),
            egui::Event::PointerMoved(at),
            button(true),
        ],
    );
    d.app.split.dragging = Some(Workspace::Cabinet);
    d.frame_sized(size, Vec::new());
    d.frame_sized(
        size,
        vec![
            touch(egui::TouchPhase::End),
            button(false),
            egui::Event::PointerGone,
        ],
    );
    frames(&mut d);
    assert_eq!(
        pane_kinds(&d.app),
        [Workspace::Schematic, Workspace::Cabinet]
    );
}

/// The starter example with a second pane of `other`, and one wire and one device
/// symbol of the page in view.
fn wire_split(other: Workspace) -> (tempfile::TempDir, Drive, u64, novo_core::SymbolId) {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(other, None, Zone::Right);
    frames(&mut d);
    focus(&mut d, Workspace::Schematic);
    let page = d.app.current_page;
    let project = d.app.backend.document().unwrap().project();
    let wire = project.wires().find(|w| Some(w.page) == page).unwrap().id;
    let symbol = project
        .symbols()
        .find(|s| Some(s.page) == page && s.device().is_some())
        .unwrap()
        .id;
    (dir, d, wire.raw(), symbol)
}

fn select_in_drawing(d: &mut Drive, items: Vec<novo_core::AnyId>) {
    let view = d.app.canvas.schematic().unwrap();
    view.canvas.selection.clear();
    view.canvas.selection.apply(
        items.into_iter().map(novo_canvas::model::item_id),
        novo_canvas::SelectOp::Replace,
    );
    frames(d);
    frames(d);
}

fn model_items(d: &Drive) -> (Vec<u64>, usize) {
    let selection = &d.app.view3d.view.state.selection;
    let wires = selection
        .iter()
        .filter(|i| i.kind == novo_view3d::ItemKind::Wire)
        .map(|i| i.raw)
        .collect();
    let devices = selection
        .iter()
        .filter(|i| i.kind == novo_view3d::ItemKind::Device)
        .count();
    (wires, devices)
}

#[test]
fn a_wire_clicked_after_a_device_stays_picked_beside_3d() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    select_in_drawing(&mut d, vec![novo_core::AnyId::Symbol(symbol)]);
    assert_eq!(model_items(&d).1, 1);
    // A click on a wire: the selection empties and one run is picked.
    let view = d.app.canvas.schematic().unwrap();
    view.canvas.selection.clear();
    view.pick_wire_part(Some(novo_canvas::model::WirePart {
        wire: novo_core::WireId::from(wire),
        kind: novo_canvas::model::WirePartKind::Segment(0),
    }));
    for _ in 0..4 {
        frames(&mut d);
    }
    assert_eq!(model_items(&d).0, [wire]);
    assert_eq!(d.app.cabinet.picked_wire, Some(wire));
}

#[test]
fn a_device_and_a_wire_selected_in_the_drawing_both_reach_3d() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    let items = vec![
        novo_core::AnyId::Symbol(symbol),
        novo_core::AnyId::Wire(novo_core::WireId::from(wire)),
    ];
    select_in_drawing(&mut d, items);
    assert_eq!(model_items(&d), (vec![wire], 1));
    assert_eq!(d.app.selection().len(), 2);
}

#[test]
fn a_wire_picked_on_the_plate_is_picked_in_the_drawing() {
    let (_dir, mut d, wire, _) = wire_split(Workspace::Cabinet);
    // The click on the plate focuses that pane.
    focus(&mut d, Workspace::Cabinet);
    d.app.cabinet.picked_wire = Some(wire);
    frames(&mut d);
    frames(&mut d);
    let id = novo_core::AnyId::Wire(novo_core::WireId::from(wire));
    assert_eq!(d.app.selection(), [id]);
    d.app.cabinet.picked_wire = None;
    frames(&mut d);
    frames(&mut d);
    assert!(d.app.selection().is_empty());
}

#[test]
fn wires_and_devices_picked_in_3d_stay_picked_and_reach_the_drawing() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    select_in_drawing(&mut d, vec![novo_core::AnyId::Symbol(symbol)]);
    let other = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .wires()
        .map(|w| w.id.raw())
        .find(|w| *w != wire)
        .unwrap();
    // As a click in 3D does: the view's own selection grows.
    for w in [wire, other] {
        d.app
            .view3d
            .view
            .state
            .selection
            .insert(novo_view3d::ItemId::new(novo_view3d::ItemKind::Wire, w));
    }
    for _ in 0..4 {
        frames(&mut d);
    }
    let (wires, devices) = model_items(&d);
    assert_eq!((wires.len(), devices), (2, 1));
    assert!(d.app.cabinet.picked_wire.is_some());
    assert!(
        d.app
            .selection()
            .iter()
            .any(|i| matches!(i, novo_core::AnyId::Wire(_))),
        "the drawing has the wire"
    );
}

#[test]
fn a_wire_of_another_page_picked_on_the_plate_is_selected_there() {
    let (_dir, mut d, _, _) = wire_split(Workspace::Cabinet);
    focus(&mut d, Workspace::Cabinet);
    let page = d.app.current_page;
    let project = d.app.backend.document().unwrap().project();
    let wire = project.wires().find(|w| Some(w.page) != page).unwrap().id;
    d.app.cabinet.picked_wire = Some(wire.raw());
    for _ in 0..4 {
        frames(&mut d);
    }
    assert_ne!(d.app.current_page, page);
    assert_eq!(d.app.cabinet.picked_wire, Some(wire.raw()));
    assert_eq!(d.app.selection(), [novo_core::AnyId::Wire(wire)]);
}

fn focus(d: &mut Drive, kind: Workspace) {
    let id = d
        .app
        .split
        .panes
        .iter()
        .find(|p| p.kind == kind)
        .unwrap()
        .id;
    d.app.focus_pane(id);
    frames(d);
}

fn other_wire(d: &Drive, wire: u64) -> u64 {
    let page = d.app.current_page;
    let project = d.app.backend.document().unwrap().project();
    project
        .wires()
        .find(|w| Some(w.page) == page && w.id.raw() != wire)
        .unwrap()
        .id
        .raw()
}

/// A device and a wire picked together, then another wire clicked: that one wins.
#[test]
fn a_wire_clicked_in_3d_wins_over_a_device_and_wire_picked_before() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    let next = other_wire(&d, wire);
    let items = vec![
        novo_core::AnyId::Symbol(symbol),
        novo_core::AnyId::Wire(novo_core::WireId::from(wire)),
    ];
    select_in_drawing(&mut d, items);
    focus(&mut d, Workspace::View3d);
    // A click in 3D replaces the view's selection.
    let item = novo_view3d::ItemId::new(novo_view3d::ItemKind::Wire, next);
    d.app.view3d.view.state.selection = [item].into_iter().collect();
    for _ in 0..4 {
        frames(&mut d);
    }
    assert_eq!(model_items(&d).0, [next]);
    assert_eq!(d.app.cabinet.picked_wire, Some(next));
}

#[test]
fn a_run_clicked_on_the_plate_wins_over_a_device_and_wire_picked_before() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::Cabinet);
    let next = other_wire(&d, wire);
    let items = vec![
        novo_core::AnyId::Symbol(symbol),
        novo_core::AnyId::Wire(novo_core::WireId::from(wire)),
    ];
    select_in_drawing(&mut d, items);
    focus(&mut d, Workspace::Cabinet);
    // A click on a run also lets the plate's device selection go.
    d.app.cabinet.view.selection.clear();
    d.app.cabinet.picked_wire = Some(next);
    for _ in 0..4 {
        frames(&mut d);
    }
    assert_eq!(d.app.cabinet.picked_wire, Some(next));
    let id = novo_core::AnyId::Wire(novo_core::WireId::from(next));
    assert_eq!(d.app.selection(), [id]);
}

#[test]
fn the_plates_run_is_not_drawn_over_the_door() {
    let (_dir, mut d, _, _) = wire_split(Workspace::Cabinet);
    // A wire with a run on the plate.
    let wire = {
        let project = d.app.backend.document().unwrap().project();
        let panel = d.app.cabinet.location.as_ref().unwrap();
        let plate = novo_layout::model::panel_enclosure(project, panel)
            .unwrap()
            .id;
        let mut cache = crate::app::cabinet::routes::OverlayCache::default();
        let overlay = cache.get(project, plate);
        overlay.routes.iter().find(|r| !r.free_air).unwrap().wire
    };
    d.app.cabinet.pick_surface(Some("door".to_owned()));
    frames(&mut d);
    d.app.cabinet.wires_seen = Default::default();
    d.app.cabinet.picked_wire = Some(wire);
    frames(&mut d);
    frames(&mut d);
    assert_eq!(d.app.cabinet.surface.as_deref(), Some("door"));
    assert!(d.app.cabinet.wires_seen.2.is_none(), "no run over the door");
    d.app.cabinet.pick_surface(None);
    frames(&mut d);
    frames(&mut d);
    assert_eq!(d.app.cabinet.picked_wire, Some(wire), "still picked");
    assert!(d.app.cabinet.wires_seen.2.is_some(), "the plate shows it");
}

/// The wire selected in each drawing pane, the focused one first.
fn drawing_wires(d: &mut Drive) -> Vec<Vec<novo_core::AnyId>> {
    let mut seen = vec![d.app.selection()];
    for pane in &mut d.app.split.panes {
        if let Some(super::ViewState::Schematic { canvas, .. }) = &mut pane.own {
            seen.push(
                canvas
                    .schematic()
                    .map(|v| v.selection())
                    .unwrap_or_default(),
            );
        }
    }
    seen
}

#[test]
fn a_wire_picked_in_one_drawing_shows_in_the_other_and_stays_when_it_is_pressed() {
    let (_dir, mut d, wire, _) = wire_split(Workspace::Cabinet);
    d.app
        .open_in_split(Workspace::Schematic, None, Zone::Bottom);
    frames(&mut d);
    let id = novo_core::AnyId::Wire(novo_core::WireId::from(wire));
    select_in_drawing(&mut d, vec![id]);
    assert_eq!(drawing_wires(&mut d), [vec![id], vec![id]]);
    // Pressing in the other drawing, on a page that does not have the wire.
    let second = {
        let project = d.app.backend.document().unwrap().project();
        project
            .wires()
            .map(|w| w.page)
            .find(|p| Some(*p) != d.app.current_page)
            .unwrap()
    };
    for pane in &mut d.app.split.panes {
        if let Some(super::ViewState::Schematic { page, .. }) = &mut pane.own {
            *page = Some(second);
        }
    }
    frames(&mut d);
    let unfocused = d
        .app
        .split
        .panes
        .iter()
        .find(|p| matches!(p.own, Some(super::ViewState::Schematic { .. })))
        .unwrap()
        .id;
    d.app.focus_pane(unfocused);
    for _ in 0..4 {
        frames(&mut d);
    }
    assert_eq!(d.app.current_page, Some(second));
    assert_eq!(d.app.cabinet.picked_wire, Some(wire));
}

fn wire_id(wire: u64) -> novo_core::AnyId {
    novo_core::AnyId::Wire(novo_core::WireId::from(wire))
}

fn click_run(d: &mut Drive, wire: u64) {
    let view = d.app.canvas.schematic().unwrap();
    view.canvas.selection.clear();
    view.pick_wire_part(Some(novo_canvas::model::WirePart {
        wire: novo_core::WireId::from(wire),
        kind: novo_canvas::model::WirePartKind::Segment(0),
    }));
    frames(d);
    frames(d);
}

/// The device of `symbol` as the 3D view names it.
fn device_item(d: &Drive, symbol: novo_core::SymbolId) -> novo_view3d::ItemId {
    let project = d.app.backend.document().unwrap().project();
    let device = project
        .symbols()
        .find(|s| s.id == symbol)
        .and_then(|s| s.device())
        .unwrap();
    novo_view3d::ItemId::new(novo_view3d::ItemKind::Device, device.raw())
}

fn pick_in_3d(d: &mut Drive, items: &[novo_view3d::ItemId]) {
    d.app.view3d.view.state.selection = items.iter().copied().collect();
    for _ in 0..4 {
        frames(d);
    }
}

fn wire_item(wire: u64) -> novo_view3d::ItemId {
    novo_view3d::ItemId::new(novo_view3d::ItemKind::Wire, wire)
}

#[test]
fn a_device_added_in_the_drawing_keeps_the_wire() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    click_run(&mut d, wire);
    // Ctrl+click on a device: the picked run joins the selection.
    let items = vec![novo_core::AnyId::Symbol(symbol), wire_id(wire)];
    select_in_drawing(&mut d, items);
    frames(&mut d);
    assert_eq!(model_items(&d), (vec![wire], 1));
    assert!(d.app.selection().contains(&wire_id(wire)));
    assert_eq!(d.app.cabinet.picked_wire, Some(wire));
}

#[test]
fn a_device_added_in_3d_keeps_the_wire() {
    for picked_run in [false, true] {
        let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
        let device = device_item(&d, symbol);
        if picked_run {
            click_run(&mut d, wire);
            focus(&mut d, Workspace::View3d);
        } else {
            focus(&mut d, Workspace::View3d);
            pick_in_3d(&mut d, &[wire_item(wire)]);
        }
        pick_in_3d(&mut d, &[wire_item(wire), device]);
        assert_eq!(model_items(&d), (vec![wire], 1), "run {picked_run}");
        assert!(
            d.app.selection().contains(&wire_id(wire)),
            "run {picked_run}"
        );
        assert_eq!(d.app.cabinet.picked_wire, Some(wire), "run {picked_run}");
    }
}

#[test]
fn a_plain_click_on_the_wire_among_a_device_and_wire_keeps_it() {
    let (_dir, mut d, wire, symbol) = wire_split(Workspace::View3d);
    let device = device_item(&d, symbol);
    let both = vec![novo_core::AnyId::Symbol(symbol), wire_id(wire)];
    select_in_drawing(&mut d, both);
    focus(&mut d, Workspace::View3d);
    pick_in_3d(&mut d, &[wire_item(wire)]);
    assert_eq!(model_items(&d), (vec![wire], 0));
    assert_eq!(d.app.selection(), [wire_id(wire)]);
    assert_eq!(d.app.cabinet.picked_wire, Some(wire));
    // And a click on a device alone still lets the wire go.
    pick_in_3d(&mut d, &[device]);
    assert_eq!(model_items(&d), (vec![], 1));
    assert_eq!(d.app.cabinet.picked_wire, None);
}

/// A device whose symbols are all on another page than `wire`, with that page.
fn device_elsewhere(d: &Drive, wire: u64) -> (u64, novo_core::PageId) {
    let project = d.app.backend.document().unwrap().project();
    let page = project.wire(novo_core::WireId::from(wire)).unwrap().page;
    project
        .symbols()
        .filter_map(|s| Some((s.device()?, s.page)))
        .find(|(device, _)| {
            project
                .symbols()
                .filter(|s| s.device() == Some(*device))
                .all(|s| s.page != page)
        })
        .map(|(device, there)| (device.raw(), there))
        .unwrap()
}

#[test]
fn a_device_clicked_after_a_wire_turns_the_drawing_to_its_page() {
    for plate in [false, true] {
        let other = if plate {
            Workspace::Cabinet
        } else {
            Workspace::View3d
        };
        let (_dir, mut d, wire, _) = wire_split(other);
        let (device, there) = device_elsewhere(&d, wire);
        focus(&mut d, other);
        if plate {
            d.app.cabinet.picked_wire = Some(wire);
            frames(&mut d);
            frames(&mut d);
            // A click on a device selects it and lets the run go.
            d.app.cabinet.view.selection.apply(
                [novo_canvas::cabinet::box_item(device)],
                novo_canvas::SelectOp::Replace,
            );
            d.app.cabinet.picked_wire = None;
        } else {
            pick_in_3d(&mut d, &[wire_item(wire)]);
            let item = novo_view3d::ItemId::new(novo_view3d::ItemKind::Device, device);
            d.app.view3d.view.state.selection = [item].into_iter().collect();
        }
        for _ in 0..6 {
            frames(&mut d);
        }
        assert_eq!(d.app.current_page, Some(there), "plate {plate}");
        assert!(!d.app.selection().is_empty(), "lit, plate {plate}");
        assert!(!d.app.selection().contains(&wire_id(wire)), "plate {plate}");
        assert_eq!(d.app.cabinet.picked_wire, None, "plate {plate}");
    }
}
