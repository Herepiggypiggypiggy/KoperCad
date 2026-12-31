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
    // And the duct that was selected stays.
    let duct = ducts_along(project_of(&d), enclosure)[0].id.raw();
    let mut added = 0;
    for spot in on_a_device {
        d.app.cabinet.picked_wire = None;
        d.app.cabinet.view.selection.clear();
        d.app.cabinet.rails.selected = Some(duct);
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
            assert_eq!(d.app.cabinet.rails.selected, Some(duct), "at {spot:?}");
        }
    }
    assert!(added > 0, "no Ctrl+click reached a run");
}

fn project_of(d: &Drive) -> &novo_core::Project {
    d.app.backend.document().unwrap().project()
}

/// The level wire ducts of an enclosure.
fn ducts_along(project: &novo_core::Project, at: novo_core::StructureId) -> Vec<&novo_core::Rail> {
    project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == at && r.kind == novo_core::RailKind::Duct && !r.vertical)
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Trim,
    Entries,
    Menu,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum On {
    Wire,
    Device,
    Duct,
}

/// What is picked on the plate: devices, the duct or rail, and the wire.
fn plate_pick(app: &NovoApp) -> (BTreeSet<u64>, Option<u64>, Option<u64>) {
    (plate(app).0, app.cabinet.rails.selected, plate(app).1)
}

/// One real click on the plate of a split with the routes drawn, on a run, a
/// device or a duct, with and without a tool. Without it the click picks what
/// it is on; with it nothing picked changes. The Entries tab is a side tab and
/// takes only its rings and the plate edge, so away from those it changes nothing.
fn tool_row(tool: Tool, on: On) {
    use crate::app::cabinet::menu::{Face, PlateMenu, Target};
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
    let overlay = cache.get(project, enclosure).clone();
    let inside = |f: &novo_layout::Rect, x: f64, y: f64| {
        x > f.x && x < f.right() && y > f.y && y < f.bottom()
    };
    let ducts = ducts_along(project, enclosure);
    let duct = ducts[0].id.raw();
    // How far a point is from the nearest run.
    let off_runs = |x: f64, y: f64| {
        overlay
            .routes
            .iter()
            .flat_map(|r| r.lane_points.windows(2))
            .map(|w| {
                let (a, b) = (egui::pos2(w[0].0, w[0].1), egui::pos2(w[1].0, w[1].1));
                let p = egui::pos2(x as f32, y as f32);
                let along = b - a;
                let t = ((p - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
                p.distance(a + along * t)
            })
            .fold(f32::MAX, f32::min)
    };
    // Points of a grid over the plate: the one of the wanted kind furthest from
    // any run, or for a run, one in a duct and off every device.
    let spots: Vec<(f64, f64)> = (20..200)
        .flat_map(|i| (20..200).map(move |j| (f64::from(i) * 3.0, f64::from(j) * 3.0)))
        .collect();
    let on_device = |x: f64, y: f64| {
        stored
            .placements
            .iter()
            .any(|p| inside(&p.footprint(), x, y))
    };
    let on_duct = |x: f64, y: f64| {
        ducts[0].x < x && x < ducts[0].x + ducts[0].length && (y - ducts[0].y).abs() < 8.0
    };
    let spot = match on {
        On::Wire => spots
            .iter()
            .copied()
            .find(|&(x, y)| off_runs(x, y) < 1.0 && on_duct(x, y) && !on_device(x, y)),
        On::Device => spots
            .iter()
            .copied()
            .filter(|&(x, y)| on_device(x, y))
            .max_by(|a, b| off_runs(a.0, a.1).total_cmp(&off_runs(b.0, b.1))),
        On::Duct => spots
            .iter()
            .copied()
            .filter(|&(x, y)| on_duct(x, y) && !on_device(x, y))
            .max_by(|a, b| off_runs(a.0, a.1).total_cmp(&off_runs(b.0, b.1))),
    }
    .expect("a spot of that kind");
    if on != On::Wire {
        assert!(off_runs(spot.0, spot.1) > 6.0, "{on:?} spot is on a run");
    }

    // The Entries tab takes the plate edge: the spots are well inside it.
    assert!(
        spot.0 >= 60.0 && spot.1 >= 60.0,
        "{on:?} spot by the edge: {spot:?}"
    );
    // The click with no tool, then with it, from the same start.
    let mut plain = None;
    for with_tool in [false, true] {
        d.app.cabinet.view.selection.clear();
        d.app.cabinet.picked_wire = None;
        // The Entries tab puts the routes away: a run is then on the plate only
        // for a wire that is followed, the one the click is on.
        if tool == Tool::Entries {
            d.app.cabinet.routes = false;
            d.app.cabinet.picked_wire = (on == On::Wire).then(|| {
                let at = egui::pos2(spot.0 as f32, spot.1 as f32);
                overlay
                    .routes
                    .iter()
                    .find(|r| {
                        r.lane_points.windows(2).any(|w| {
                            let (a, b) = (egui::pos2(w[0].0, w[0].1), egui::pos2(w[1].0, w[1].1));
                            let along = b - a;
                            let t =
                                ((at - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
                            at.distance(a + along * t) < 1.0
                        })
                    })
                    .expect("the run under the spot")
                    .wire
            });
        }
        d.app.cabinet.rails.selected = (on != On::Duct).then_some(duct);
        d.app.cabinet.rails.trim = with_tool && tool == Tool::Trim;
        d.app.cabinet.entries_open = with_tool && tool == Tool::Entries;
        frames(&mut d);
        if with_tool && tool == Tool::Trim && on == On::Duct {
            d.app.cabinet.rails.selected = Some(duct);
            frames(&mut d);
        }
        if with_tool && tool == Tool::Menu {
            d.app.cabinet.menu = Some(PlateMenu::new(
                Face::Plate,
                Target::Plate,
                egui::pos2(1.0, 1.0),
            ));
        }
        let before = plate_pick(&d.app);
        let length = |d: &Drive| ducts_along(project_of(d), enclosure)[0].length;
        let uncut = length(&d);
        let canvas = d.app.cabinet.canvas_rect.unwrap();
        let at = d
            .app
            .cabinet
            .view
            .viewport
            .world_to_screen(novo_canvas::vec2(spot.0 as f32, spot.1 as f32));
        click_at(
            &mut d,
            egui::pos2(canvas.left() + at.x, canvas.top() + at.y),
        );
        let after = plate_pick(&d.app);
        if with_tool && tool == Tool::Entries {
            assert_eq!(
                Some(&after),
                plain.as_ref(),
                "the tab takes the {on:?} click"
            );
        } else if with_tool {
            assert_eq!(after, before, "{tool:?} on {on:?} changed the pick");
            // On the duct the tool still works: it cuts, and stays ready to cut again.
            if tool == Tool::Trim && on != On::Device {
                assert!(length(&d) < uncut, "the duct was not cut");
                assert!(d.app.cabinet.rails.trim);
            }
        } else {
            assert_ne!(after, before, "the {on:?} click reaches the plate");
            plain = Some(after);
        }
    }
}

macro_rules! tool_rows {
    ($($name:ident: $tool:ident $on:ident;)*) => {$(
        #[test]
        fn $name() {
            tool_row(Tool::$tool, On::$on);
        }
    )*};
}

tool_rows! {
    trim_takes_a_click_on_a_wire: Trim Wire;
    trim_takes_a_click_on_a_device: Trim Device;
    trim_takes_a_click_on_a_duct: Trim Duct;
    the_entries_tab_leaves_a_click_on_a_wire: Entries Wire;
    the_entries_tab_leaves_a_click_on_a_device: Entries Device;
    the_entries_tab_leaves_a_click_on_a_duct: Entries Duct;
    an_open_menu_takes_a_click_on_a_wire: Menu Wire;
    an_open_menu_takes_a_click_on_a_device: Menu Device;
    an_open_menu_takes_a_click_on_a_duct: Menu Duct;
}

/// One frame of the window of `frames`, and the width and colour of the lines it
/// paints.
fn line_paint(d: &mut Drive) -> Vec<(f32, egui::epaint::ColorMode)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(f32, egui::epaint::ColorMode)>) {
        match shape {
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            egui::Shape::Path(path) => out.push((path.stroke.width, path.stroke.color.clone())),
            _ => {}
        }
    }
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        ..Default::default()
    };
    let app = &mut d.app;
    app.hand_input(&d.ctx, &mut input);
    let mut output = d.ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    let mut paint = Vec::new();
    output
        .shapes
        .iter()
        .for_each(|s| walk(&s.shape, &mut paint));
    paint
}

/// The colours of the wide lines: the runs and their halos.
fn run_colours(d: &mut Drive) -> Vec<String> {
    let mut colours: Vec<String> = line_paint(d)
        .into_iter()
        .filter(|(width, _)| *width > 4.0)
        .map(|(_, colour)| format!("{colour:?}"))
        .collect();
    colours.sort();
    colours.dedup();
    colours
}

/// Whether a line of this width is painted: 11 is the lit run's.
fn painted_wide(d: &mut Drive, width: f32) -> bool {
    line_paint(d).iter().any(|(w, _)| *w == width)
}

/// With the routes closed the plate lights the followed wire and its click keeps
/// to what is lit; Live mode draws the plate its own way.
#[test]
fn a_followed_wire_is_lit_and_alone_takes_clicks_while_the_routes_are_closed() {
    use crate::app::cabinet::routes::{OverlayCache, lit};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    d.app.cabinet.routes = false;
    let project = d.app.backend.document().unwrap().project();
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project, panel)
        .unwrap()
        .id;
    let stored = novo_layout::model::load(project, enclosure).unwrap();
    let mut cache = OverlayCache::default();
    let overlay = cache.get(project, enclosure).clone();
    let followed = overlay.routes.iter().find(|r| !r.free_air).unwrap().wire;
    let shown = lit(project, &overlay, Some(followed)).0;
    let segments = |wanted: bool| -> Vec<[egui::Pos2; 2]> {
        overlay
            .routes
            .iter()
            .filter(|r| shown.contains(&r.wire) == wanted)
            .flat_map(|r| r.lane_points.windows(2))
            .map(|w| [egui::pos2(w[0].0, w[0].1), egui::pos2(w[1].0, w[1].1)])
            .collect()
    };
    let lit_runs = segments(true);
    // A point on a run that is not lit, well away from every lit one and every device.
    let away = |p: egui::Pos2| {
        lit_runs.iter().all(|&[a, b]| {
            let along = b - a;
            let t = ((p - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a + along * t) > 12.0
        })
    };
    let dark = segments(false)
        .into_iter()
        .flat_map(|w| [0.2, 0.5, 0.8].map(|t| w[0].lerp(w[1], t)))
        .find(|&p| {
            away(p)
                && !stored.placements.iter().any(|d| {
                    let f = d.footprint();
                    f64::from(p.x) > f.x
                        && f64::from(p.x) < f.right()
                        && f64::from(p.y) > f.y
                        && f64::from(p.y) < f.bottom()
                })
        })
        .expect("a run that is not lit");

    let click_dark = |d: &mut Drive| {
        d.app.cabinet.picked_wire = Some(followed);
        d.app.cabinet.view.selection.clear();
        frames(d);
        let canvas = d.app.cabinet.canvas_rect.unwrap();
        let at = d
            .app
            .cabinet
            .view
            .viewport
            .world_to_screen(novo_canvas::vec2(dark.x, dark.y));
        click_at(d, egui::pos2(canvas.left() + at.x, canvas.top() + at.y));
        d.app.cabinet.picked_wire
    };

    d.app.cabinet.picked_wire = Some(followed);
    frames(&mut d);
    assert!(painted_wide(&mut d, 11.0), "the run is lit");
    assert_eq!(click_dark(&mut d), None, "a run that is not shown");

    d.app.cabinet.routes = true;
    let other = click_dark(&mut d);
    assert!(
        other.is_some_and(|w| w != followed),
        "a shown run: {other:?}"
    );

    d.app.cabinet.picked_wire = Some(followed);
    d.app.wb.live.on = true;
    frames(&mut d);
    assert!(!painted_wide(&mut d, 11.0), "lit in Live mode");
}

/// With one view a wire picked in 3D goes when the Cabinet's selection changes:
/// only in a split does a followed wire stay.
#[test]
fn with_one_view_the_cabinets_pick_replaces_a_wire_in_3d() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    d.app.switch_workspace(Workspace::View3d);
    frames(&mut d);
    d.app.view3d.view.state.selection = [novo_view3d::ItemId::new(ItemKind::Wire, cast.followed)]
        .into_iter()
        .collect();
    frames(&mut d);
    assert_eq!(model(&d.app).1.len(), 1);
    d.app.cabinet.view.selection.apply(
        [novo_canvas::cabinet::box_item(cast.near.1)],
        novo_canvas::SelectOp::Replace,
    );
    frames(&mut d);
    assert!(model(&d.app).1.is_empty(), "{:?}", model(&d.app));
}

/// With the Entries tab open a click on a ring or by the plate edge is the
/// entry's: what was picked stays, with a split and with one view.
fn entry_keeps_the_pick(split: bool) {
    use crate::app::cabinet::entries::EntriesView;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    if split {
        d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    } else {
        d.app.switch_workspace(Workspace::Cabinet);
    }
    frames(&mut d);
    let panel = d.app.cabinet.location.as_ref().unwrap();
    let enclosure = novo_layout::model::panel_enclosure(project_of(&d), panel)
        .unwrap()
        .id;
    let duct = ducts_along(project_of(&d), enclosure)[0].id.raw();
    let entries = |d: &Drive| {
        EntriesView::of(project_of(d), enclosure)
            .unwrap()
            .entries
            .len()
    };
    let plate_height = EntriesView::of(project_of(&d), enclosure).unwrap().plate.1;
    d.app.cabinet.entries_open = true;
    d.app.cabinet.rails.selected = Some(duct);
    frames(&mut d);
    let had = entries(&d);
    // By the left edge, a third of the way down: a new entry goes in.
    let click = |d: &mut Drive, x: f64, y: f64| {
        let canvas = d.app.cabinet.canvas_rect.unwrap();
        let at = d
            .app
            .cabinet
            .view
            .viewport
            .world_to_screen(novo_canvas::vec2(x as f32, y as f32));
        click_at(d, egui::pos2(canvas.left() + at.x, canvas.top() + at.y));
    };
    let before = plate_pick(&d.app);
    click(&mut d, 1.0, plate_height / 3.0);
    assert_eq!(entries(&d), had + 1, "the edge click adds an entry");
    assert_eq!(plate_pick(&d.app), before, "by the edge");
    let data = EntriesView::of(project_of(&d), enclosure).unwrap();
    let new = data.entries.last().unwrap();
    let ring = data.ring_at(new, (new.x, new.y));
    d.app.cabinet.entries.selected = None;
    frames(&mut d);
    click(&mut d, ring.0, ring.1);
    assert!(
        d.app.cabinet.entries.selected.is_some(),
        "the ring is picked"
    );
    assert_eq!(entries(&d), had + 1);
    assert_eq!(plate_pick(&d.app), before, "on a ring");
    // A ring reaches no further than its hole and a few pixels.
    d.app.cabinet.entries.selected = None;
    frames(&mut d);
    click(&mut d, ring.0 + 40.0, ring.1);
    assert!(d.app.cabinet.entries.selected.is_none(), "beside the ring");
    // Away from the rings and the edge the click is the plate's, tab or no tab.
    let project = project_of(&d);
    let stored = novo_layout::model::load(project, enclosure).unwrap();
    let device = stored
        .placements
        .iter()
        .map(|p| p.footprint())
        .map(|f| (f.x + f.w / 2.0, f.y + f.h / 2.0))
        .find(|&(x, y)| x > 60.0 && y > 60.0)
        .unwrap();
    d.app.cabinet.view.selection.clear();
    frames(&mut d);
    click(&mut d, device.0, device.1);
    assert!(!plate_pick(&d.app).0.is_empty(), "a device is picked");
}

#[test]
fn a_cable_entry_click_keeps_the_pick_in_a_split() {
    entry_keeps_the_pick(true);
}

#[test]
fn a_cable_entry_click_keeps_the_pick_with_one_view() {
    entry_keeps_the_pick(false);
}

/// A device picked from a list or a command in a pane that has no focus is a
/// pick like any other.
#[test]
fn a_pick_made_in_a_pane_without_focus_reaches_the_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    let drawing = panes(&d.app, Workspace::Schematic)[0];
    d.app.focus_pane(drawing);
    frames(&mut d);
    d.app.cabinet.view.selection.apply(
        [novo_canvas::cabinet::box_item(cast.near.1)],
        novo_canvas::SelectOp::Replace,
    );
    frames(&mut d);
    assert_eq!(drawings(&mut d.app)[0].1.0, BTreeSet::from([cast.near.1]));
}

/// A plain pick in a second drawing leaves the front drawing on its page.
#[test]
fn a_pick_in_a_second_drawing_does_not_turn_the_front_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    d.app
        .open_in_split(Workspace::Schematic, None, Zone::Bottom);
    frames(&mut d);
    let first = panes(&d.app, Workspace::Schematic)[0];
    d.app.current_page = Some(cast.there);
    frames(&mut d);
    d.app.focus_pane(first);
    frames(&mut d);
    assert_eq!(d.app.current_page, Some(cast.here));
    let (_, _, symbol) = cast.far;
    let canvas = d
        .app
        .split
        .panes
        .iter_mut()
        .find_map(|p| match &mut p.own {
            Some(ViewState::Schematic { canvas, .. }) => Some(canvas),
            _ => None,
        })
        .expect("the second drawing");
    canvas
        .schematic()
        .unwrap()
        .canvas
        .selection
        .apply([item_id(AnyId::Symbol(symbol))], SelectOp::Replace);
    frames(&mut d);
    assert_eq!(d.app.current_page, Some(cast.here));
}

/// The routes keep their Live colours only while Live shows colours.
#[test]
fn live_colours_the_runs_and_switched_off_they_are_as_without_live() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    d.app.switch_workspace(Workspace::Cabinet);
    d.app.cabinet.routes = true;
    frames(&mut d);
    let plain = run_colours(&mut d);
    d.app.wb.live.on = true;
    frames(&mut d);
    let coloured = run_colours(&mut d);
    assert_ne!(coloured, plain, "Live colours the runs");
}

/// A lesson that hides Live's colours leaves the runs as they are without Live.
#[test]
fn a_blind_lesson_leaves_the_runs_as_without_live() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("tin-fault-ctl-overload-contact");
    let ctx = d.ctx.clone();
    for _ in 0..12 {
        d.frame();
        d.frame();
        if d.app.wb.live.defects.any_masked() {
            break;
        }
        d.app.learn_skip(&ctx);
    }
    d.app.switch_workspace(Workspace::Cabinet);
    d.app.cabinet.routes = true;
    frames(&mut d);
    assert!(d.app.wb.live.on && d.app.wb.live.cabinet.parts.colours_off);
    let blind = run_colours(&mut d);
    d.app.wb.live.on = false;
    frames(&mut d);
    assert_eq!(blind, run_colours(&mut d));
}

/// In a split only the followed wire is kept beside what the Cabinet picks.
#[test]
fn in_a_split_the_cabinets_pick_keeps_only_the_wire_in_3d() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    frames(&mut d);
    let cast = cast(&d.app);
    d.app.switch_workspace(Workspace::View3d);
    d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
    frames(&mut d);
    d.app.view3d.view.state.selection = [
        novo_view3d::ItemId::new(ItemKind::Rail, 424_242),
        novo_view3d::ItemId::new(ItemKind::Wire, cast.followed),
    ]
    .into_iter()
    .collect();
    d.app.cabinet.view.selection.apply(
        [novo_canvas::cabinet::box_item(cast.near.1)],
        novo_canvas::SelectOp::Replace,
    );
    frames(&mut d);
    assert!(
        d.app
            .view3d
            .view
            .state
            .selection
            .iter()
            .all(|i| i.kind != ItemKind::Rail),
        "{:?}",
        d.app.view3d.view.state.selection
    );
}
