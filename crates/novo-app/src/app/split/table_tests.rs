//! Every way of picking while a wire is followed, one test per row of the
//! table in the split view's pull request. Each row starts with a wire
//! followed, picks once, and reads back what every view holds.

use std::collections::BTreeSet;

use eframe::egui;
use novo_canvas::SelectOp;
use novo_canvas::model::{WirePart, WirePartKind, item_id};
use novo_core::{AnyId, DeviceId, PageId, SymbolId, WireId};
use novo_view3d::{ItemId as SceneId, ItemKind};

use super::ViewState;
use super::layout::{PaneId, Zone};
use crate::app::Action;
use crate::app::NovoApp;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Click,
    Add,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Wire,
    Device,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Same,
    Other,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum In {
    Drawing,
    Plate,
    Model,
}

/// What a view holds: devices and wires.
type Holds = (BTreeSet<u64>, BTreeSet<u64>);

fn holds(devices: &[u64], wires: &[u64]) -> Holds {
    (
        devices.iter().copied().collect(),
        wires.iter().copied().collect(),
    )
}

/// The wire followed at the start, what there is to pick, and the two pages.
struct Cast {
    followed: u64,
    /// Another wire and a device on the followed wire's page.
    near: (u64, u64, SymbolId),
    /// A wire and a device on another page, the device on no other.
    far: (u64, u64, SymbolId),
    here: PageId,
    there: PageId,
}

fn cast(app: &NovoApp) -> Cast {
    let project = app.backend.document().unwrap().project();
    let here = app.current_page.unwrap();
    let wires_on = |page| {
        project
            .wires()
            .filter(move |w| w.page == page)
            .map(|w| w.id.raw())
    };
    let symbol_on = |page: PageId| {
        project.symbols().find_map(|s| {
            let device = s.device()?;
            let elsewhere = project
                .symbols()
                .any(|o| o.device() == Some(device) && o.page != page);
            (s.page == page && !elsewhere).then_some((device.raw(), s.id))
        })
    };
    let mut mine = wires_on(here);
    let followed = mine.next().unwrap();
    let near = mine.next().unwrap();
    let (device, symbol) = symbol_on(here).unwrap();
    let (there, far_wire, far_device, far_symbol) = project
        .symbols()
        .map(|s| s.page)
        .filter(|p| *p != here)
        .find_map(|p| {
            let (device, symbol) = symbol_on(p)?;
            Some((p, wires_on(p).next()?, device, symbol))
        })
        .unwrap();
    Cast {
        followed,
        near: (near, device, symbol),
        far: (far_wire, far_device, far_symbol),
        here,
        there,
    }
}

fn frames(d: &mut Drive) {
    for _ in 0..6 {
        d.frame();
    }
}

fn panes(app: &NovoApp, kind: Workspace) -> Vec<PaneId> {
    app.split
        .panes
        .iter()
        .filter(|p| p.kind == kind)
        .map(|p| p.id)
        .collect()
}

/// The page and the content of each drawing pane, the first one first.
fn drawings(app: &mut NovoApp) -> Vec<(PageId, Holds)> {
    let project = app.backend.document().unwrap().project();
    let mut out = Vec::new();
    for pane in app.split.panes.iter_mut() {
        if pane.kind != Workspace::Schematic {
            continue;
        }
        let (canvas, page) = match &mut pane.own {
            Some(ViewState::Schematic { canvas, page }) => (canvas, *page),
            _ => (&mut app.canvas, app.current_page),
        };
        let view = canvas.schematic().unwrap();
        let mut ids = view.selection();
        if ids.is_empty() {
            ids.extend(view.picked_wire_part().map(AnyId::Wire));
        }
        let mut now = Holds::default();
        for id in ids {
            match id {
                AnyId::Symbol(s) => {
                    now.0
                        .extend(project.symbol(s).and_then(|s| s.device()).map(|d| d.raw()));
                }
                AnyId::Wire(w) => {
                    now.1.insert(w.raw());
                }
                _ => {}
            }
        }
        out.push((page.unwrap(), now));
    }
    out
}

fn plate(app: &NovoApp) -> (BTreeSet<u64>, Option<u64>) {
    let devices = app
        .cabinet
        .view
        .selection
        .ids()
        .iter()
        .filter_map(|i| novo_canvas::cabinet::box_of(*i))
        .collect();
    (devices, app.cabinet.picked_wire)
}

fn model(app: &NovoApp) -> Holds {
    let of = |kind| {
        app.view3d
            .view
            .state
            .selection
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| i.raw)
            .collect()
    };
    (of(ItemKind::Device), of(ItemKind::Wire))
}

fn part(wire: u64) -> Option<WirePart> {
    Some(WirePart {
        wire: WireId::from(wire),
        kind: WirePartKind::Segment(0),
    })
}

/// Sets the focused pane as its own click would, for one frame.
fn pick(d: &mut Drive, how: How, what: What, pane: In, wire: u64, device: u64, symbol: SymbolId) {
    match pane {
        In::Drawing => {
            let view = d.app.canvas.schematic().unwrap();
            let mut items = Vec::new();
            if how == How::Add {
                items = view.selection();
                // Ctrl+click: the picked run joins the selection as its wire.
                items.extend(view.picked_wire_part().map(AnyId::Wire));
            }
            view.pick_wire_part(None);
            view.canvas.selection.clear();
            match what {
                What::Wire if how == How::Click => view.pick_wire_part(part(wire)),
                What::Wire => items.push(AnyId::Wire(WireId::from(wire))),
                What::Device => items.push(AnyId::Symbol(symbol)),
            }
            view.canvas
                .selection
                .apply(items.into_iter().map(item_id), SelectOp::Replace);
        }
        In::Plate => {
            let selection = &mut d.app.cabinet.view.selection;
            match what {
                What::Wire => {
                    // A click on a run lets the devices go, a Ctrl+click keeps them.
                    if how == How::Click {
                        selection.clear();
                    }
                    d.app.cabinet.picked_wire = Some(wire);
                }
                What::Device => {
                    let op = if how == How::Add {
                        SelectOp::Add
                    } else {
                        SelectOp::Replace
                    };
                    let id = DeviceId::from(device);
                    selection.apply([novo_canvas::cabinet::box_item(id.raw())], op);
                    // A plain click off the run lets the plate's run go.
                    if how == How::Click {
                        d.app.cabinet.picked_wire = None;
                    }
                }
            }
        }
        In::Model => {
            let item = match what {
                What::Wire => SceneId::new(ItemKind::Wire, wire),
                What::Device => SceneId::new(ItemKind::Device, device),
            };
            let selection = &mut d.app.view3d.view.state.selection;
            if how == How::Click {
                selection.clear();
            }
            selection.insert(item);
        }
    }
    let held = if how == How::Add {
        egui::Modifiers::COMMAND
    } else {
        egui::Modifiers::NONE
    };
    d.frame_held(held, Vec::new());
    d.frame_held(egui::Modifiers::NONE, Vec::new());
}

fn row(how: How, what: What, page: Page, pane: In, two: bool) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    d.app.open_in_split(Workspace::View3d, None, Zone::Bottom);
    frames(&mut d);
    let first = panes(&d.app, Workspace::Schematic)[0];
    if two {
        d.app.focus_pane(first);
        d.app
            .open_in_split(Workspace::Schematic, None, Zone::Bottom);
        frames(&mut d);
        d.app.current_page = Some(if page == Page::Other {
            cast.there
        } else {
            cast.here
        });
        frames(&mut d);
    }
    d.app.focus_pane(first);
    frames(&mut d);

    // The start: the wire is clicked in the first drawing.
    let view = d.app.canvas.schematic().unwrap();
    view.pick_wire_part(part(cast.followed));
    frames(&mut d);
    assert_eq!(plate(&d.app).1, Some(cast.followed), "the start");
    assert_eq!(model(&d.app), holds(&[], &[cast.followed]), "the start");

    match pane {
        In::Drawing if page == Page::Other && two => {
            let second = panes(&d.app, Workspace::Schematic)[1];
            d.app.focus_pane(second);
        }
        In::Drawing if page == Page::Other => d.app.current_page = Some(cast.there),
        In::Drawing => {}
        In::Plate => d.app.focus_pane(panes(&d.app, Workspace::Cabinet)[0]),
        In::Model => d.app.focus_pane(panes(&d.app, Workspace::View3d)[0]),
    }
    frames(&mut d);
    assert_eq!(
        plate(&d.app).1,
        Some(cast.followed),
        "going there lets nothing go"
    );

    let (wire, device, symbol) = match page {
        Page::Same => cast.near,
        Page::Other => cast.far,
    };
    pick(&mut d, how, what, pane, wire, device, symbol);
    frames(&mut d);

    // What every view should hold, and the wire the plate shows.
    let (devices, wires, shown) = match (how, what) {
        (How::Click, What::Wire) => (vec![], vec![wire], Some(wire)),
        (How::Click, What::Device) => (vec![device], vec![], None),
        (How::Add, What::Wire) => (vec![], vec![cast.followed, wire], Some(wire)),
        (How::Add, What::Device) => (vec![device], vec![cast.followed], Some(cast.followed)),
    };
    assert_eq!(model(&d.app), holds(&devices, &wires), "3D");
    assert_eq!(
        plate(&d.app),
        (devices.iter().copied().collect(), shown),
        "the plate"
    );
    // A drawing holds the part of it that is on its page.
    let on_page = |app: &NovoApp, at: PageId| {
        let project = app.backend.document().unwrap().project();
        let devices: Vec<u64> = devices
            .iter()
            .copied()
            .filter(|&id| {
                project
                    .symbols()
                    .any(|s| s.page == at && s.device().is_some_and(|d| d.raw() == id))
            })
            .collect();
        let wires: Vec<u64> = wires
            .iter()
            .copied()
            .filter(|&id| project.wire(WireId::from(id)).unwrap().page == at)
            .collect();
        holds(&devices, &wires)
    };
    // Which page each drawing shows: only a plain pick outside the drawings
    // turns the front one.
    let turned = pane != In::Drawing && how == How::Click && page == Page::Other;
    let front = match pane {
        In::Drawing if page == Page::Other => cast.there,
        _ if turned => cast.there,
        _ => cast.here,
    };
    let mut pages = vec![front];
    if two {
        let second = if page == Page::Other {
            cast.there
        } else {
            cast.here
        };
        pages = if pane == In::Drawing && page == Page::Other {
            vec![cast.here, cast.there]
        } else {
            vec![front, second]
        };
    }
    let want: Vec<(PageId, Holds)> = pages.iter().map(|&p| (p, on_page(&d.app, p))).collect();
    assert_eq!(drawings(&mut d.app), want, "the drawings");
}

macro_rules! rows {
    ($($name:ident: $how:ident $what:ident $page:ident $pane:ident;)*) => {$(
        mod $name {
            use super::*;
            #[test]
            fn one_drawing() {
                row(How::$how, What::$what, Page::$page, In::$pane, false);
            }
            #[test]
            fn two_drawings() {
                row(How::$how, What::$what, Page::$page, In::$pane, true);
            }
        }
    )*};
}

rows! {
    click_wire_same_page_drawing: Click Wire Same Drawing;
    click_wire_same_page_plate: Click Wire Same Plate;
    click_wire_same_page_3d: Click Wire Same Model;
    click_wire_other_page_drawing: Click Wire Other Drawing;
    click_wire_other_page_plate: Click Wire Other Plate;
    click_wire_other_page_3d: Click Wire Other Model;
    click_device_same_page_drawing: Click Device Same Drawing;
    click_device_same_page_plate: Click Device Same Plate;
    click_device_same_page_3d: Click Device Same Model;
    click_device_other_page_drawing: Click Device Other Drawing;
    click_device_other_page_plate: Click Device Other Plate;
    click_device_other_page_3d: Click Device Other Model;
    add_wire_same_page_drawing: Add Wire Same Drawing;
    add_wire_same_page_plate: Add Wire Same Plate;
    add_wire_same_page_3d: Add Wire Same Model;
    add_wire_other_page_drawing: Add Wire Other Drawing;
    add_wire_other_page_plate: Add Wire Other Plate;
    add_wire_other_page_3d: Add Wire Other Model;
    add_device_same_page_drawing: Add Device Same Drawing;
    add_device_same_page_plate: Add Device Same Plate;
    add_device_same_page_3d: Add Device Same Model;
    add_device_other_page_drawing: Add Device Other Drawing;
    add_device_other_page_plate: Add Device Other Plate;
    add_device_other_page_3d: Add Device Other Model;
}

/// Following off is one view filling the window: nothing is picked anywhere else.
#[test]
fn with_one_view_nothing_is_followed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    let view = d.app.canvas.schematic().unwrap();
    view.pick_wire_part(part(cast.followed));
    frames(&mut d);
    assert_eq!(plate(&d.app), (BTreeSet::new(), None));
    let (wire, _, symbol) = cast.near;
    let view = d.app.canvas.schematic().unwrap();
    view.pick_wire_part(None);
    view.canvas.selection.apply(
        [
            item_id(AnyId::Symbol(symbol)),
            item_id(AnyId::Wire(WireId::from(wire))),
        ],
        SelectOp::Replace,
    );
    frames(&mut d);
    assert_eq!(plate(&d.app), (BTreeSet::new(), None));
    assert_eq!(model(&d.app), Holds::default());
}

/// The starter example with the Cabinet beside the drawing, a wire of page 1
/// followed, and the door shown. Gives a device of the door drawn on another
/// page only, with that page.
fn door_beside(d: &mut Drive) -> (u64, u64, PageId) {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(d);
    let followed = cast(&d.app).followed;
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(d);
    d.app.focus_pane(panes(&d.app, Workspace::Schematic)[0]);
    frames(d);
    let view = d.app.canvas.schematic().unwrap();
    view.pick_wire_part(part(followed));
    frames(d);
    d.app.focus_pane(panes(&d.app, Workspace::Cabinet)[0]);
    d.app.cabinet.pick_surface(Some("door".to_owned()));
    frames(d);
    assert_eq!(d.app.cabinet.picked_wire, Some(followed), "the start");
    let here = d.app.current_page.unwrap();
    let project = d.app.backend.document().unwrap().project();
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project, panel)
        .unwrap()
        .id;
    let stored = novo_layout::model::load(project, enclosure).unwrap();
    let (device, there) = stored
        .off_plate
        .iter()
        .filter(|(_, surface)| surface.as_str() == "door")
        .find_map(|(device, _)| {
            let symbols: Vec<PageId> = project
                .symbols()
                .filter(|s| s.device().is_some_and(|d| d.raw() == *device))
                .map(|s| s.page)
                .collect();
            let there = *symbols.first()?;
            (!symbols.contains(&here)).then_some((*device, there))
        })
        .expect("a door device drawn on another page");
    (followed, device, there)
}

fn click_at(d: &mut Drive, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![button(false)]);
    frames(d);
}

/// Where the middle of a door device is on screen.
fn on_door(d: &Drive, device: u64) -> egui::Pos2 {
    let project = d.app.backend.document().unwrap().project();
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project, panel)
        .unwrap()
        .id;
    let stored = novo_layout::model::load(project, enclosure).unwrap();
    let summary = crate::app::cabinet::surfaces::summarize(project, enclosure).unwrap();
    let door = crate::app::cabinet::surfaces::surface_layout(&stored, &summary, "door").unwrap();
    let p = door.placements.iter().find(|p| p.id == device).unwrap();
    let canvas = d.app.cabinet.plate_rect.expect("the door was shown");
    let at = d
        .app
        .cabinet
        .view
        .viewport
        .world_to_screen(novo_canvas::vec2((p.x + 8.0) as f32, (p.y + 8.0) as f32));
    egui::pos2(canvas.left() + at.x, canvas.top() + at.y)
}

#[test]
fn a_device_clicked_on_the_door_lets_the_wire_go() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (_, device, there) = door_beside(&mut d);
    let at = on_door(&d, device);
    click_at(&mut d, at);
    assert_eq!(plate(&d.app), ([device].into(), None), "the click");
    assert_eq!(d.app.current_page, Some(there), "the drawing turns to it");
    assert_eq!(drawings(&mut d.app), [(there, holds(&[device], &[]))]);
}

#[test]
fn a_click_on_the_bare_door_lets_the_wire_go() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    door_beside(&mut d);
    let canvas = d.app.cabinet.plate_rect.expect("the door was shown");
    click_at(&mut d, canvas.left_bottom() + egui::vec2(20.0, -20.0));
    assert_eq!(plate(&d.app), (BTreeSet::new(), None));
    assert_eq!(drawings(&mut d.app)[0].1, Holds::default());
}

/// A row of the list beside the plate selects its device without a click on the
/// plate, so nothing there lets the plate's wire go.
#[test]
fn a_device_picked_from_the_list_lets_the_wire_go() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (_, device, there) = door_beside(&mut d);
    d.app
        .cabinet
        .view
        .selection
        .apply([novo_canvas::cabinet::box_item(device)], SelectOp::Replace);
    frames(&mut d);
    assert_eq!(plate(&d.app), ([device].into(), None));
    assert_eq!(d.app.current_page, Some(there));
}

/// The same with the pointer and Ctrl held, as a person does it: the keys are
/// read in the frame the click lands.
#[test]
fn a_real_ctrl_click_on_the_door_adds_the_device_beside_the_wire() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (followed, device, _) = door_beside(&mut d);
    let here = d.app.current_page;
    let at = on_door(&d, device);
    let held = egui::Modifiers::COMMAND;
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: held,
    };
    d.frame_held(held, vec![egui::Event::PointerMoved(at)]);
    d.frame_held(held, vec![button(true)]);
    d.frame_held(held, vec![button(false)]);
    d.frame_held(egui::Modifiers::NONE, Vec::new());
    frames(&mut d);
    assert_eq!(plate(&d.app), ([device].into(), Some(followed)));
    assert_eq!(model(&d.app).1, [followed].into());
    assert_eq!(d.app.current_page, here, "adding never turns the page");
}

/// Ctrl or Shift on the bare plate or door adds nothing and takes nothing out.
#[test]
fn a_ctrl_click_on_bare_plate_or_door_keeps_the_wire() {
    for door in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let (followed, _, _) = door_beside(&mut d);
        if !door {
            d.app.cabinet.pick_surface(None);
            frames(&mut d);
        }
        let canvas = d.app.cabinet.plate_rect.filter(|_| door);
        let canvas = canvas.or(d.app.cabinet.canvas_rect).unwrap();
        let at = canvas.left_bottom() + egui::vec2(20.0, -20.0);
        for held in [egui::Modifiers::COMMAND, egui::Modifiers::SHIFT] {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: held,
            };
            d.frame_held(held, vec![egui::Event::PointerMoved(at)]);
            d.frame_held(held, vec![button(true)]);
            d.frame_held(held, vec![button(false)]);
            d.frame_held(egui::Modifiers::NONE, Vec::new());
            frames(&mut d);
            assert_eq!(plate(&d.app).1, Some(followed), "door {door}");
            assert_eq!(model(&d.app).1, [followed].into(), "door {door}");
        }
    }
}

/// A run between two sections of a line-up exists in 3D only: it stays picked.
#[test]
fn a_run_between_cabinet_sections_stays_picked_in_3d() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::View3d, None, Zone::Right);
    frames(&mut d);
    let between = (1u64 << 50) + 3;
    d.app
        .view3d
        .view
        .state
        .selection
        .insert(SceneId::new(ItemKind::Wire, between));
    frames(&mut d);
    assert_eq!(model(&d.app), holds(&[], &[between]));
    assert_eq!(plate(&d.app).1, None);
}

/// A wire with no run of its own lights the runs of its connection, and one with
/// no duct path says so.
#[test]
fn every_followed_wire_gets_a_true_word_on_the_plate() {
    use crate::app::cabinet::routes::{OverlayCache, lit};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let project = d.app.backend.document().unwrap().project();
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project, panel)
        .unwrap()
        .id;
    let mut cache = OverlayCache::default();
    let overlay = cache.get(project, enclosure);
    let has_own = |w: u64| overlay.routes.iter().any(|r| r.wire == w);
    let at_junction =
        |end: novo_core::Endpoint| matches!(end, novo_core::Endpoint::Junction { .. });
    let mut joined = [0, 0];
    for w in project.wires() {
        let id = w.id.raw();
        let ends = usize::from(at_junction(w.from)) + usize::from(at_junction(w.to));
        if ends == 0 || has_own(id) {
            continue;
        }
        let (runs, note) = lit(project, overlay, Some(id));
        if !runs.is_empty() {
            joined[ends - 1] += 1;
            assert!(
                note.unwrap()
                    .contains("on this plate: the runs of its connection")
            );
        }
    }
    assert!(joined[0] > 0, "a wire from a pin to a junction: {joined:?}");
    // The starter's plate has a duct path for every run: take one away from one.
    let mut cut = overlay.clone();
    cut.routes[0].free_air = true;
    let free = cut.routes[0].wire;
    let (runs, note) = lit(project, &cut, Some(free));
    assert_eq!(runs, [free]);
    assert!(note.unwrap().contains("through free air"));
    // A wire between two junctions has no pin of its own: its neighbour's run stands for it.
    let pins: Vec<_> = project
        .wires()
        .filter_map(|w| w.from.as_pin())
        .take(2)
        .collect();
    let page = project.symbol(pins[0].symbol).unwrap().page;
    let mut joined_up = project.clone();
    let ((middle, end), _) = joined_up
        .transact("junctions", |tx| {
            let a = tx.add_junction(page, novo_core::Point::new(10.0, 10.0))?;
            let b = tx.add_junction(page, novo_core::Point::new(20.0, 10.0))?;
            tx.connect_on(page, novo_core::Endpoint::junction(a), pins[0])?;
            let middle = tx.connect_on(
                page,
                novo_core::Endpoint::junction(a),
                novo_core::Endpoint::junction(b),
            )?;
            let end = tx.connect_on(page, novo_core::Endpoint::junction(b), pins[0])?;
            Ok((middle, end))
        })
        .unwrap();
    let mut one = overlay.clone();
    one.routes.truncate(1);
    one.routes[0].wire = end.raw();
    let (runs, note) = lit(&joined_up, &one, Some(middle.raw()));
    assert_eq!(runs, [end.raw()]);
    assert!(
        note.unwrap()
            .contains("on this plate: the runs of its connection")
    );
    let ducted = overlay.routes.iter().find(|r| !r.free_air).unwrap().wire;
    assert_eq!(lit(project, overlay, Some(ducted)), (vec![ducted], None));
    println!("joined at one or two junctions: {joined:?}");
}

/// A real click on every stretch of the runs: whatever lies under it, a click
/// picks the run alone, or what is under it alone.
#[test]
fn one_click_on_the_plate_picks_one_thing() {
    use crate::app::cabinet::routes::OverlayCache;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    d.app.cabinet.routes = true;
    frames(&mut d);
    let project = d.app.backend.document().unwrap().project();
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project, panel)
        .unwrap()
        .id;
    let stored = novo_layout::model::load(project, enclosure).unwrap();
    let mut cache = OverlayCache::default();
    let mut spots = Vec::new();
    for route in cache.get(project, enclosure).routes.iter() {
        for pair in route.lane_points.windows(2) {
            for t in [0.2, 0.5, 0.8] {
                spots.push(novo_canvas::vec2(
                    pair[0].0 + (pair[1].0 - pair[0].0) * t,
                    pair[0].1 + (pair[1].1 - pair[0].1) * t,
                ));
            }
        }
    }
    let devices: Vec<_> = stored.placements.iter().map(|p| p.footprint()).collect();
    let over_device = |at: (f64, f64)| {
        devices
            .iter()
            .any(|f| at.0 > f.x && at.0 < f.right() && at.1 > f.y && at.1 < f.bottom())
    };
    // Runs over a device, and runs elsewhere (in the ducts).
    let mut picked = [0, 0];
    let mut on_a_device = Vec::new();
    for spot in spots {
        d.app.cabinet.view.selection.clear();
        d.app.cabinet.rails.selected = None;
        d.app.cabinet.picked_wire = None;
        frames(&mut d);
        let canvas = d.app.cabinet.canvas_rect.unwrap();
        let at = d.app.cabinet.view.viewport.world_to_screen(spot);
        click_at(
            &mut d,
            egui::pos2(canvas.left() + at.x, canvas.top() + at.y),
        );
        if d.app.cabinet.picked_wire.is_some() {
            let over = over_device((spot.x.into(), spot.y.into()));
            picked[usize::from(!over)] += 1;
            if over {
                on_a_device.push(spot);
            }
            assert_eq!(plate(&d.app).0, BTreeSet::new(), "a device at {spot:?}");
            assert_eq!(d.app.cabinet.rails.selected, None, "a duct at {spot:?}");
            assert_eq!(model(&d.app).0, BTreeSet::new(), "3D at {spot:?}");
        }
    }
    assert!(
        picked[0] > 0 && picked[1] > 0,
        "over and off devices: {picked:?}"
    );

    // Ctrl on a run over a device adds the wire and not the device under it.
    let held = egui::Modifiers::COMMAND;
    let mut added = 0;
    for spot in on_a_device {
        d.app.cabinet.picked_wire = None;
        d.app.cabinet.view.selection.clear();
        frames(&mut d);
        let canvas = d.app.cabinet.canvas_rect.unwrap();
        let at = d.app.cabinet.view.viewport.world_to_screen(spot);
        let at = egui::pos2(canvas.left() + at.x, canvas.top() + at.y);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: held,
        };
        // The keys go down first, then the pointer's own frames, as `click_at` has them.
        d.frame_with(vec![
            egui::Event::ModifiersChanged(held),
            egui::Event::PointerMoved(at),
        ]);
        d.frame_with(vec![button(true)]);
        d.frame_with(vec![button(false)]);
        d.frame_with(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        frames(&mut d);
        if plate(&d.app).1.is_some() {
            added += 1;
            assert_eq!(plate(&d.app).0, BTreeSet::new(), "a device at {spot:?}");
        }
    }
    assert!(added > 0, "no Ctrl+click reached a run");
}
