use super::render::proposal_item;
use super::*;

#[test]
fn new_art_makes_the_next_frame_draw_the_page_again() {
    // A scene built with placeholder art (the library lacked a symbol)
    // must not outlive a refresh with the library that has it.
    let mut view = SchematicView {
        revision: Some(7),
        ..SchematicView::default()
    };
    view.refresh_art();
    assert_eq!(view.revision, None);
    assert!(view.scene.is_none());
}

#[test]
fn proposals_are_dashed_and_the_highlighted_one_stronger_with_the_hint() {
    let proposals = [
        (Point::new(0.0, 0.0), Point::new(40.0, 0.0)),
        (Point::new(0.0, 10.0), Point::new(40.0, 10.0)),
    ];
    let color = Color::rgba(70, 110, 160, 140);
    for current in [None, Some(0), Some(1)] {
        let item = proposal_item(novo_canvas::LayerId(0), &proposals, current, 4.0, color);
        for (i, &(a, b)) in proposals.iter().enumerate() {
            let y = a.y as f32;
            let mine: Vec<_> = item
                .primitives
                .iter()
                .filter(|p| match &p.shape {
                    Shape::Line { a, b } => a.y == y && b.y == y,
                    _ => false,
                })
                .collect();
            // Never solid: each 40 mm proposal is several dashes.
            assert!(mine.len() > 1, "proposal {i} is not dashed ({current:?})");
            let full = model::vec(a).distance(model::vec(b));
            for p in &mine {
                let Shape::Line { a, b } = &p.shape else {
                    unreachable!()
                };
                assert!(a.distance(*b) < full * 0.5);
                let s = p.stroke.unwrap();
                assert_eq!(&s.color.0[..3], &color.0[..3]);
                assert_eq!(s.unit, novo_canvas::WidthUnit::Screen);
                if current == Some(i) {
                    assert_eq!(s.color.0[3], 255);
                    assert_eq!(s.width, 2.0);
                } else {
                    assert_eq!(s.color, color);
                    assert_eq!(s.width, 1.0);
                }
            }
        }
        // One hint, on the highlighted proposal only, 11 px at any zoom.
        assert_eq!(item.labels.len(), usize::from(current.is_some()));
        if let (Some(i), Some(l)) = (current, item.labels.first()) {
            assert_eq!(l.text, PROPOSAL_HINT);
            assert_eq!(l.height * 4.0, HINT_PX);
            assert!((l.pos.y - proposals[i].0.y as f32).abs() < 2.0);
        }
    }
}

use crate::tool::Tool;
use novo_core::SymbolRole;

struct Harness {
    ctx: egui::Context,
    view: SchematicView,
    doc: Document,
    page: PageId,
    /// Everything `show` reported, for the shell's save path.
    reported: ChangeSet,
    /// Shows a panel beside the canvas while something is selected, as the
    /// app's Inspector does: it narrows the canvas and goes mid-gesture.
    side_panel: bool,
}

impl Harness {
    fn new() -> Self {
        let mut doc = Document::default();
        let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
        let mut h = Harness {
            ctx: egui::Context::default(),
            view: SchematicView::default(),
            doc,
            page,
            reported: ChangeSet::default(),
            side_panel: false,
        };
        h.frame(Vec::new());
        h.frame(Vec::new());
        h
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let (view, doc, page) = (&mut self.view, &mut self.doc, self.page);
        let mut changes = ChangeSet::default();
        let panel = self.side_panel && !view.canvas.selection.is_empty();
        let mut out = self.ctx.run_ui(input, |ui| {
            if panel {
                egui::Panel::right("test_inspector")
                    .exact_size(360.0)
                    .show(ui, |ui| ui.label("Inspector"));
            }
            changes = view.show(ui, doc, page);
        });
        self.reported.merge(&changes);
        out.textures_delta.clear();
    }

    fn screen(&self, x: f64, y: f64) -> egui::Pos2 {
        let s = self
            .view
            .canvas
            .viewport
            .world_to_screen(Vec2::new(x as f32, y as f32));
        self.view.rect.min + egui::vec2(s.x, s.y)
    }

    fn key(&mut self, key: Key) {
        self.frame(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        let a = self.screen(from.0, from.1);
        let b = self.screen(to.0, to.1);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(a)]);
        self.frame(vec![button(a, true)]);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            self.frame(vec![egui::Event::PointerMoved(a + (b - a) * t)]);
        }
        self.frame(vec![button(b, false)]);
        self.frame(Vec::new());
    }

    fn hover(&mut self, x: f64, y: f64) {
        let pos = self.screen(x, y);
        self.frame(vec![egui::Event::PointerMoved(pos)]);
    }

    fn click(&mut self, x: f64, y: f64, button: egui::PointerButton) {
        let pos = self.screen(x, y);
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
        self.frame(Vec::new());
    }
}

#[test]
fn insert_search_then_clicks_place_devices() {
    let mut h = Harness::new();
    h.hover(100.0, 100.0);
    h.key(Key::I);
    assert!(h.view.insert.is_some());
    h.frame(vec![egui::Event::Text("coil".into())]);
    assert_eq!(h.view.insert.as_ref().unwrap().query, "coil");
    h.key(Key::Enter);
    assert!(h.view.insert.is_none());
    assert!(h.view.editor.tool_active());
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    h.click(140.0, 100.0, egui::PointerButton::Primary);
    let tags: Vec<String> = h
        .doc
        .project()
        .devices()
        .map(|d| d.tag.to_string())
        .collect();
    assert_eq!(tags, ["-K1", "-K2"]);
    // The shell hears of every edit, so storage can record it.
    for s in h.doc.project().symbols() {
        assert!(h.reported.added.contains(&AnyId::Symbol(s.id)));
    }
    // The scene shows both symbols, and the status bar the next tag.
    let scene = h.view.scene.as_ref().unwrap();
    for s in h.doc.project().symbols() {
        assert!(scene.scene().contains(item_id(s.id)));
    }
    assert!(h.view.status_text().unwrap().contains("-K3"));
    // Escape leaves the tool.
    h.hover(120.0, 120.0);
    h.key(Key::Escape);
    assert!(!h.view.editor.tool_active());
}

#[test]
fn favourite_digit_picks_a_symbol() {
    let mut h = Harness::new();
    h.hover(100.0, 100.0);
    h.key(Key::I);
    h.key(Key::Num2);
    assert!(h.view.insert.is_none());
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    let s = h.doc.project().symbols().next().unwrap();
    assert_eq!(s.symbol.0, "iec/contacts/no");
    assert!(matches!(s.role, SymbolRole::Device { main: false, .. }));
}

#[test]
fn undo_from_the_shell_redraws_the_page() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    let sym = h.doc.project().symbols().next().unwrap().id;
    assert!(
        h.view
            .scene
            .as_ref()
            .unwrap()
            .scene()
            .contains(item_id(sym))
    );
    let changes = h.doc.undo().unwrap().unwrap();
    h.view.document_changed(&h.doc, &changes);
    h.frame(Vec::new());
    assert!(
        !h.view
            .scene
            .as_ref()
            .unwrap()
            .scene()
            .contains(item_id(sym))
    );
}

#[test]
fn f2_with_several_objects_selected_is_refused_with_a_reason() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    h.click(140.0, 100.0, egui::PointerButton::Primary);
    h.hover(150.0, 150.0);
    h.key(Key::Escape);
    let all: Vec<_> = h.doc.project().symbols().map(|s| item_id(s.id)).collect();
    h.view
        .canvas
        .selection
        .apply(all, novo_canvas::SelectOp::Replace);
    h.frame(Vec::new());
    h.key(Key::F2);
    assert!(h.view.rename.is_none(), "no rename box for two devices");
    assert_eq!(h.view.editor.notice(), Some("Select one device first"));
}

#[test]
fn f2_renames_in_place_and_refuses_a_used_tag() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    h.click(140.0, 100.0, egui::PointerButton::Primary);
    h.hover(150.0, 150.0);
    h.key(Key::Escape);
    // The last placed device is selected; F2 opens the rename box.
    h.key(Key::F2);
    let rename = h.view.rename.as_mut().expect("rename box");
    assert_eq!(rename.text, "-K2");
    rename.text = "-K1".into();
    h.key(Key::Enter);
    assert!(
        h.view
            .rename
            .as_ref()
            .unwrap()
            .error
            .as_ref()
            .unwrap()
            .contains("already used")
    );
    h.view.rename.as_mut().unwrap().text = "-K7".into();
    h.key(Key::Enter);
    assert!(h.view.rename.is_none());
    let mut tags: Vec<String> = h
        .doc
        .project()
        .devices()
        .map(|d| d.tag.to_string())
        .collect();
    tags.sort();
    assert_eq!(tags, ["-K1", "-K7"]);
}

#[test]
fn right_click_on_a_free_pin_opens_its_device_menu_not_the_canvas_menu() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/contactors/main_3p", None);
    h.click(40.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let symbol = h.doc.project().symbols().next().expect("placed").id;
    let pin = h
        .doc
        .project()
        .symbol(symbol)
        .and_then(|s| {
            h.view
                .editor
                .catalog
                .get(&s.symbol.0)
                .map(|d| d.connections[0].at)
        })
        .expect("a pin");
    let at = h
        .doc
        .project()
        .symbol(symbol)
        .map(|s| s.placement.apply(novo_core::Point::new(pin[0], pin[1])))
        .unwrap();
    h.click(at.x, at.y, egui::PointerButton::Secondary);
    let menu = h.view.menu.as_ref().expect("a context menu opened");
    assert!(!menu.empty, "the pin belongs to the part: its own menu");
    assert!(
        menu.connect.is_some(),
        "the pin under the pointer is offered"
    );
    // Kit rows, grouped: Connect from here, Rename, Properties, Choose part,
    // Go to partner, Rotate, Delete and More, not a stack of 26 buttons.
    h.frame(Vec::new());
    let menu = h.view.menu.as_ref().expect("still open");
    eprintln!("pin menu height {}", menu.size.y);
    assert!(
        menu.size.y < 12.0 * 30.0 + 40.0,
        "the pin menu shows at most twelve rows, was {} px tall",
        menu.size.y
    );
}

#[test]
fn right_click_on_three_wires_offers_three_phase_first() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/protection/fuse_3p", None);
    h.click(40.0, 40.0, egui::PointerButton::Primary);
    h.view.editor.begin_place("iec/contactors/main_3p", None);
    h.click(40.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.begin_wire();
    for x in [40.0, 48.0, 56.0] {
        h.click(x, 56.0, egui::PointerButton::Primary);
        h.click(x, 120.0, egui::PointerButton::Primary);
    }
    h.view.editor.leave_tool();
    assert_eq!(h.doc.project().wires().count(), 3);
    let wires: Vec<AnyId> = h.doc.project().wires().map(|w| AnyId::Wire(w.id)).collect();
    h.view.select(&wires);
    h.click(48.0, 88.0, egui::PointerButton::Secondary);
    let menu = h.view.menu.as_ref().expect("context menu");
    assert_eq!(
        menu.potentials.declare[0].label,
        "Declare source: 3~ 400 V (L1, L2, L3)"
    );
    assert!(!menu.empty);
}

/// Right-click a feed placed at screen height `y_from_bottom` above the
/// canvas bottom, click the chip `name`, and report the feed's potential.
fn pick_chip_at(y_from_bottom: f32, name: &str) -> String {
    let mut h = Harness::new();
    h.view
        .editor
        .begin_place("iec/connectivity/potential_feed", None);
    let bottom = h.view.rect.height() - y_from_bottom;
    // Feeds stay on the sheet: pan so that a point on it lies where the
    // test wants the feed on the screen.
    let on_sheet = h
        .view
        .canvas
        .viewport
        .world_to_screen(Vec2::new(100.0, 100.0));
    h.view
        .canvas
        .viewport
        .pan_by_screen(Vec2::new(200.0, bottom) - on_sheet);
    let world = h
        .view
        .canvas
        .viewport
        .screen_to_world(Vec2::new(200.0, bottom));
    let (x, y) = (f64::from(world.x), f64::from(world.y));
    h.click(x, y, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let feed = h.doc.project().symbols().next().expect("feed").id;
    h.view.select(&[AnyId::Symbol(feed)]);
    h.click(x, y, egui::PointerButton::Secondary);
    h.frame(Vec::new());
    let menu = h.view.menu.as_ref().expect("context menu");
    let at = menu
        .feed
        .as_ref()
        .and_then(|f| f.chips.iter().position(|c| c.name == name))
        .expect("chip");
    let rect = menu.chip_rects[at];
    assert!(
        h.ctx.content_rect().contains_rect(rect),
        "chip {rect:?} is off screen"
    );
    let pos = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![egui::Event::PointerMoved(pos)]);
    h.frame(vec![button(true)]);
    h.frame(vec![button(false)]);
    h.frame(Vec::new());
    let SymbolRole::PotentialFeed { potential } =
        h.doc.project().symbol(feed).unwrap().role.clone()
    else {
        panic!("not a feed");
    };
    h.doc.project().potential(potential).unwrap().name.clone()
}

#[test]
fn the_feed_menu_keeps_its_place_and_size_from_frame_to_frame() {
    let mut h = Harness::new();
    h.view
        .editor
        .begin_place("iec/connectivity/potential_feed", None);
    let low = Vec2::new(200.0, h.view.rect.height() - 30.0);
    let on_sheet = h
        .view
        .canvas
        .viewport
        .world_to_screen(Vec2::new(100.0, 100.0));
    h.view.canvas.viewport.pan_by_screen(low - on_sheet);
    let world = h.view.canvas.viewport.screen_to_world(low);
    let (x, y) = (f64::from(world.x), f64::from(world.y));
    h.click(x, y, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let feed = h.doc.project().symbols().next().unwrap().id;
    h.view.select(&[AnyId::Symbol(feed)]);
    h.click(x, y, egui::PointerButton::Secondary);
    let mut seen = Vec::new();
    for _ in 0..8 {
        h.frame(Vec::new());
        let menu = h.view.menu.as_ref().unwrap();
        seen.push((menu.size, menu.chip_rects.clone()));
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
}

#[test]
fn a_chip_of_the_feed_menu_works_near_the_top_of_the_canvas() {
    assert_eq!(pick_chip_at(700.0, "+24 V"), "+24 V");
}

#[test]
fn a_chip_of_the_feed_menu_works_low_on_the_canvas() {
    assert_eq!(pick_chip_at(30.0, "+24 V"), "+24 V");
    assert_eq!(pick_chip_at(30.0, "L3"), "L3");
}

/// Places a fuse and a contactor facing it at `x`, which leaves
/// proposals.
fn with_proposals(h: &mut Harness, x: f64) {
    h.view
        .editor
        .set_connect_mode(crate::tool::ConnectMode::Ask);
    h.view.editor.begin_place("iec/protection/fuse_3p", None);
    h.click(x, 40.0, egui::PointerButton::Primary);
    h.view.editor.begin_place("iec/contactors/main_3p", None);
    h.click(x, 120.0, egui::PointerButton::Primary);
    assert_eq!(h.view.editor.proposals().len(), 3);
    assert_eq!(h.doc.project().wires().count(), 0);
}

#[test]
fn select_where_it_goes_selects_while_show_only_lights() {
    let mut h = Harness::new();
    h.view.show_where(vec![ItemId(7), ItemId(8)], false);
    assert!(h.view.canvas.selection.is_empty());
    assert_eq!(h.view.where_lit(), vec![ItemId(7), ItemId(8)]);
    h.view.show_where(vec![ItemId(7), ItemId(8)], true);
    assert_eq!(h.view.canvas.selection.ids(), [ItemId(7), ItemId(8)]);
    assert!(h.view.where_lit().is_empty());
}

#[test]
fn the_lit_potential_goes_out_when_the_selection_changes() {
    let mut h = Harness::new();
    let lit = vec![ItemId(7)];
    h.view.where_shown = Some((lit.clone(), Vec::new()));
    assert_eq!(h.view.where_lit(), lit);
    h.view
        .canvas
        .selection
        .apply([ItemId(3)], SelectOp::Replace);
    assert!(h.view.where_lit().is_empty());
    assert!(h.view.where_shown.is_none());
}

#[test]
fn the_highlight_follows_the_pointer_tab_holds_it_and_delete_declines() {
    let mut h = Harness::new();
    with_proposals(&mut h, 40.0);
    let mid = |h: &Harness, i: usize| {
        let f = &h.view.editor.proposals()[i];
        ((f.a.x + f.b.x) / 2.0, (f.a.y + f.b.y) / 2.0)
    };
    let px = 1.0 / f64::from(h.view.canvas.viewport.zoom);
    // The pointer picks the nearest proposal.
    let (x, y) = mid(&h, 2);
    h.hover(x, y);
    assert_eq!(h.view.editor.highlighted(), Some(2));
    // Tab moves on and holds there while the pointer stays near...
    h.key(Key::Tab);
    assert_eq!(h.view.editor.highlighted(), Some(0));
    h.hover(x, y + 10.0 * px);
    assert_eq!(h.view.editor.highlighted(), Some(0));
    // ...and lets go once it travels more than 24 px.
    h.hover(x, y + 30.0 * px);
    assert_eq!(h.view.editor.highlighted(), Some(2));
    // Delete on the highlighted one declines it and draws nothing.
    h.key(Key::Delete);
    assert_eq!(h.view.editor.proposals().len(), 2);
    assert_eq!(h.doc.project().wires().count(), 0);
    assert!(h.doc.project().symbols().count() == 2);
    // Enter takes the highlighted one, the one under the pointer.
    let (x, y) = mid(&h, 1);
    h.hover(x, y);
    let target = h.view.editor.proposals()[1];
    h.key(Key::Enter);
    assert_eq!(h.doc.project().wires().count(), 1);
    let wire = h.doc.project().wires().next().unwrap();
    let ends = [wire.from, wire.to];
    assert!(ends.contains(&target.from) && ends.contains(&target.to));
    // Away from the highlighted proposal Delete is the usual delete: it
    // removes the selection (the contactor just placed), not a proposal.
    let selected = h.view.selection();
    assert!(!selected.is_empty());
    h.hover(x + 60.0 * px, y);
    let before = h.doc.project().symbols().count();
    h.key(Key::Delete);
    assert_eq!(h.doc.project().symbols().count(), before - 1);
}

#[test]
fn a_page_change_drops_the_proposals() {
    let mut h = Harness::new();
    let first = h.page;
    let page = h.view.editor.new_page(&mut h.doc, first).unwrap();
    with_proposals(&mut h, 40.0);
    h.hover(150.0, 150.0);
    h.key(Key::PageDown);
    assert_eq!(h.view.take_page_request(), Some(page));
    assert!(h.view.editor.proposals().is_empty());
    h.page = page;
    h.frame(Vec::new());
    h.key(Key::Enter);
    assert_eq!(h.doc.project().wires().count(), 0);
    // A page the shell opens some other way (the page list) does too.
    h.page = first;
    h.frame(Vec::new());
    with_proposals(&mut h, 120.0);
    h.page = page;
    h.frame(Vec::new());
    assert!(h.view.editor.proposals().is_empty());
    h.key(Key::Enter);
    assert_eq!(h.doc.project().wires().count(), 0);
}

#[test]
fn undo_drops_the_proposals() {
    let mut h = Harness::new();
    with_proposals(&mut h, 40.0);
    let changes = h.doc.undo().unwrap().unwrap();
    h.view.document_changed(&h.doc, &changes);
    assert!(h.view.editor.proposals().is_empty());
    let changes = h.doc.redo().unwrap().unwrap();
    h.view.document_changed(&h.doc, &changes);
    h.frame(Vec::new());
    h.key(Key::Enter);
    assert_eq!(h.doc.project().wires().count(), 0);
}

#[test]
fn new_page_then_page_up_and_down() {
    let mut h = Harness::new();
    let first = h.page;
    h.click(100.0, 100.0, egui::PointerButton::Secondary);
    assert_eq!(h.view.menu.as_ref().map(|m| m.page), Some(first));
    h.view.menu = None;
    let page = h.view.editor.new_page(&mut h.doc, first).unwrap();
    assert_eq!(h.doc.project().page(page).unwrap().name, "2");
    h.hover(100.0, 100.0);
    h.key(Key::PageDown);
    assert_eq!(h.view.take_page_request(), Some(page));
    h.page = page;
    h.frame(Vec::new());
    h.hover(100.0, 100.0);
    h.key(Key::PageUp);
    assert_eq!(h.view.take_page_request(), Some(first));
    // The shell reports the key as its command, so a lesson step hears it.
    assert_eq!(h.view.take_page_key(), Some("nav.previous_page"));
    h.page = first;
    h.frame(Vec::new());
    h.key(Key::PageUp);
    assert_eq!(h.view.take_page_request(), None);
    assert_eq!(h.view.take_page_key(), None);
}

#[test]
fn enter_does_not_repeat_and_empty_canvas_menu_offers_repeat() {
    let mut h = Harness::new();
    h.view.editor.begin_wire();
    h.hover(100.0, 100.0);
    h.key(Key::Escape);
    assert!(!h.view.editor.tool_active());
    // Enter is for proposals, not repeat-last-tool.
    h.key(Key::Enter);
    assert!(!h.view.editor.tool_active());
    h.click(100.0, 100.0, egui::PointerButton::Secondary);
    let menu = h.view.menu.as_ref().expect("context menu");
    assert!(menu.empty);
    assert!(h.view.editor.repeat_label().is_some());
}

fn pin_at(doc: &Document, origin: Point, name: &str) -> Point {
    let s = doc
        .project()
        .symbols()
        .find(|s| s.placement.origin == origin)
        .unwrap();
    s.pin_position(s.pin_index(name).unwrap()).unwrap()
}

/// A coil with one wire leaving its first pin up, along a bend, to an
/// open end; returns the wire and the bend.
fn wire_with_a_corner(h: &mut Harness) -> (novo_core::WireId, Point) {
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let sym = h.doc.project().symbols().next().unwrap().id;
    let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
    let a1 = pin_at(&h.doc, origin, "A1");
    let corner = Point::new(a1.x, a1.y - 30.0);
    let page = h.page;
    let (wire, _) = h
        .doc
        .transact("Wire", |tx| {
            let wire = tx.connect_on(
                page,
                novo_core::Endpoint::pin(sym, 0),
                novo_core::Endpoint::Free {
                    at: Point::new(a1.x + 40.0, a1.y - 30.0),
                },
            )?;
            tx.update::<novo_core::Wire>(wire, |w| w.route = vec![corner])?;
            Ok(wire)
        })
        .unwrap();
    h.frame(Vec::new());
    h.frame(Vec::new());
    (wire, corner)
}

#[test]
fn a_click_selects_a_corner_or_a_run_and_a_double_click_the_wire() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    // On the run beyond the bend: that run, not the wire.
    h.click(corner.x + 20.0, corner.y, egui::PointerButton::Primary);
    assert_eq!(
        h.view.wire_part,
        Some(WirePart {
            wire,
            kind: WirePartKind::Segment(1)
        })
    );
    assert!(h.view.canvas.selection.is_empty());
    // On the bend itself: the corner.
    h.click(corner.x, corner.y, egui::PointerButton::Primary);
    assert_eq!(
        h.view.wire_part,
        Some(WirePart {
            wire,
            kind: WirePartKind::Corner(0)
        })
    );
    // Esc drops the part before anything else.
    h.key(Key::Escape);
    assert_eq!(h.view.wire_part, None);
    // A double click selects the whole wire. Let the earlier clicks age
    // out, or egui counts these as a triple.
    for _ in 0..60 {
        h.frame(Vec::new());
    }
    let pos = h.screen(corner.x + 20.0, corner.y);
    h.frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false, true, false] {
        h.frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    h.frame(Vec::new());
    assert_eq!(h.view.canvas.selection.ids(), [item_id(wire)]);
    assert_eq!(h.view.wire_part, None);
}

#[test]
fn dragging_a_corner_moves_it_and_dragging_an_end_run_slides_its_corner() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    let route = |h: &Harness| h.doc.project().wire(wire).unwrap().route.clone();
    // Every stretch of the wire runs horizontally or vertically.
    let orthogonal = |h: &Harness| {
        let p = h.doc.project();
        let w = p.wire(wire).unwrap();
        let mut pts = vec![p.endpoint_position(w.from).unwrap()];
        pts.extend(w.route.iter().copied());
        pts.push(p.endpoint_position(w.to).unwrap());
        pts.windows(2)
            .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
    };
    let near = |h: &Harness, at: Point, tol: f64| {
        route(h)
            .iter()
            .find(|c| (c.x - at.x).abs() <= tol && (c.y - at.y).abs() <= tol)
            .copied()
    };
    assert!(orthogonal(&h));
    let depth = h.doc.undo_depth();
    let step = h.view.editor.grid;
    // The run reaching the open end slides its corner along itself, and
    // the run to the pin stays vertical.
    h.drag(
        (corner.x + 20.0, corner.y),
        (corner.x + 30.0, corner.y + 10.0),
    );
    assert!(orthogonal(&h));
    let slid = near(&h, Point::new(corner.x + 10.0, corner.y), step).expect("the slid corner");
    assert!((slid.y - corner.y).abs() < 1e-6, "{slid:?}");
    assert_eq!(h.doc.undo_depth(), depth + 1);
    // The corner itself follows the pointer, in one undo step, and the
    // stretches at it stay straight.
    h.drag((slid.x, slid.y), (slid.x - 10.0, slid.y - 10.0));
    assert!(orthogonal(&h));
    let first = near(&h, Point::new(slid.x - 10.0, slid.y - 10.0), step).expect("the corner");
    assert_eq!(h.doc.undo_depth(), depth + 2);
    let after = first;
    // Esc mid-drag puts it back.
    let before = route(&h);
    let a = h.screen(after.x, after.y);
    let b = h.screen(after.x + 10.0, after.y + 10.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![egui::Event::PointerMoved(a)]);
    h.frame(vec![button(a, true)]);
    for i in 1..=4 {
        h.frame(vec![egui::Event::PointerMoved(
            a + (b - a) * (i as f32 / 4.0),
        )]);
    }
    assert!(h.view.part_drag.is_some());
    h.key(Key::Escape);
    h.frame(vec![button(b, false)]);
    assert_eq!(route(&h), before);
}

#[test]
fn right_click_on_a_wire_selects_the_whole_wire() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    h.click(corner.x + 20.0, corner.y, egui::PointerButton::Secondary);
    assert_eq!(h.view.canvas.selection.ids(), [item_id(wire)]);
    assert!(h.view.menu.is_some());
}

#[test]
fn delete_on_a_selected_run_deletes_the_wire() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    h.click(corner.x + 20.0, corner.y, egui::PointerButton::Primary);
    h.key(Key::Delete);
    assert!(h.doc.project().wire(wire).is_none());
    assert_eq!(h.view.wire_part, None);
}

#[test]
fn a_double_click_on_a_wire_does_not_start_a_new_one() {
    let mut h = Harness::new();
    let (_, corner) = wire_with_a_corner(&mut h);
    for _ in 0..60 {
        h.frame(Vec::new());
    }
    let pos = h.screen(corner.x + 20.0, corner.y);
    h.frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false, true, false] {
        h.frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    h.frame(Vec::new());
    assert!(!h.view.editor.tool_active());
    assert_eq!(h.doc.project().wires().count(), 1);
}

#[test]
fn delete_on_a_corner_the_wire_needs_is_refused_with_a_reason() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    let depth = h.doc.undo_depth();
    h.click(corner.x, corner.y, egui::PointerButton::Primary);
    h.key(Key::Delete);
    // The only bend of an L cannot go without a diagonal.
    assert_eq!(h.doc.project().wire(wire).unwrap().route.len(), 1);
    assert_eq!(h.doc.undo_depth(), depth, "no empty undo step");
    assert!(
        h.view
            .editor
            .notice()
            .is_some_and(|n| n.contains("right angles")),
        "{:?}",
        h.view.editor.notice()
    );
    assert_eq!(h.view.wire_part, None);
}

#[test]
fn a_drag_from_a_pin_connects_without_w() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(140.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
    // Hovering the pin shows it can be dragged from.
    h.hover(a.x, a.y);
    assert!(h.view.editor.pin_hovered());
    h.drag((a.x, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    assert!(!h.view.editor.tool_active());
}

/// PC2-117: the pin hint goes when the pointer leaves the drawing.
#[test]
fn the_pin_hint_goes_when_the_pointer_leaves() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    h.hover(a.x, a.y);
    assert!(h.view.editor.pin_hovered());
    h.frame(vec![egui::Event::PointerGone]);
    assert!(!h.view.editor.pin_hovered());
}

/// A drag that begins with something selected closes the Inspector, so the
/// canvas widens mid-gesture. The release must still reach it: otherwise the
/// wire stays on the pointer and the next drag's release ends it, wiring the
/// first pin to the second drag's end.
#[test]
fn a_drag_that_closes_the_side_panel_connects_the_pins_it_was_drawn_between() {
    // Zoom factor and page offset in points, on top of the first view.
    for (zoom, pan) in [
        (1.0, 0.0),
        (0.6, 0.0),
        (1.8, 0.0),
        (1.0, 90.0),
        (1.4, -60.0),
    ] {
        let mut h = Harness::new();
        h.side_panel = true;
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.click(140.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        h.view.canvas.viewport.zoom *= zoom;
        h.view.canvas.viewport.center.x += pan / h.view.canvas.viewport.zoom;
        h.view.canvas.viewport.center.y += pan / h.view.canvas.viewport.zoom;
        h.frame(Vec::new());
        let at = |h: &Harness, x, name| pin_at(&h.doc, Point::new(x, x), name);
        let pairs = [
            (
                at(&h, 60.0, "A2"),
                pin_at(&h.doc, Point::new(140.0, 120.0), "A1"),
            ),
            (
                at(&h, 60.0, "A1"),
                pin_at(&h.doc, Point::new(140.0, 120.0), "A2"),
            ),
        ];
        for (a, b) in pairs {
            // What placing leaves behind: a selected symbol, so the panel shows.
            let first = h.view.scene.as_ref().unwrap();
            let id = item_id(h.doc.project().symbols().next().unwrap().id);
            assert!(first.scene().contains(id));
            h.view.canvas.selection.apply(vec![id], SelectOp::Replace);
            h.frame(Vec::new());
            h.frame(Vec::new());
            let narrow = h.view.rect.width();
            h.drag((a.x, a.y), (b.x, b.y));
            assert!(h.view.rect.width() > narrow, "the panel did not close");
            assert!(
                !h.view.editor.tool_active(),
                "zoom {zoom}: the release was lost"
            );
        }
        let project = h.doc.project();
        let mut drawn: Vec<_> = project
            .wires()
            .map(|w| {
                (
                    project.endpoint_position(w.from).unwrap(),
                    project.endpoint_position(w.to).unwrap(),
                )
            })
            .collect();
        assert_eq!(drawn.len(), 2, "zoom {zoom}");
        for (a, b) in pairs {
            let i = drawn
                .iter()
                .position(|&(f, t)| (f, t) == (a, b) || (f, t) == (b, a))
                .unwrap_or_else(|| panic!("zoom {zoom}: no wire from {a:?} to {b:?}: {drawn:?}"));
            drawn.remove(i);
        }
    }
}

/// The other way round: dragging an unselected device selects it, the
/// Inspector opens and the canvas narrows. The release must still drop it.
#[test]
fn a_drag_that_opens_the_side_panel_drops_the_device_on_release() {
    let mut h = Harness::new();
    h.side_panel = true;
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    h.view.canvas.selection.clear();
    h.frame(Vec::new());
    h.frame(Vec::new());
    let wide = h.view.rect.width();
    let symbol = h.doc.project().symbols().next().unwrap().id;
    let grab = body_point(&h, symbol);
    h.drag(grab, (grab.0 + 40.0, grab.1 + 20.0));
    assert!(h.view.rect.width() < wide, "the panel did not open");
    assert!(!h.view.editor.tool_active(), "the release was lost");
    let at = h.doc.project().symbol(symbol).unwrap().placement.origin;
    assert_eq!((at.x, at.y), (100.0, 80.0));
}

/// However a drag was broken off, the next one connects only its own pins.
#[test]
fn a_broken_off_drag_never_joins_the_next_one() {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for broken in ["release lost", "window left", "focus lost", "escape"] {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.click(140.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let near = |h: &Harness, x, y, n| pin_at(&h.doc, Point::new(x, y), n);
        let (a, b) = (near(&h, 60.0, 60.0, "A2"), near(&h, 140.0, 120.0, "A1"));
        let (c, d) = (near(&h, 60.0, 60.0, "A1"), near(&h, 140.0, 120.0, "A2"));
        let (from, to) = (h.screen(a.x, a.y), h.screen(b.x, b.y));
        h.frame(vec![egui::Event::PointerMoved(from)]);
        h.frame(vec![button(from, true)]);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            h.frame(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
        }
        assert!(h.view.editor.dragging(), "{broken}: no drag to break");
        match broken {
            // The release never arrives.
            "release lost" => {}
            "window left" => {
                let out = egui::pos2(-50.0, -50.0);
                h.frame(vec![
                    egui::Event::PointerMoved(out),
                    button(out, false),
                    egui::Event::PointerGone,
                ]);
            }
            "focus lost" => h.frame(vec![egui::Event::WindowFocused(false)]),
            _ => {
                h.key(Key::Escape);
                h.frame(vec![button(to, false)]);
                // The wire tool stays armed after a cancelled drag.
                h.key(Key::Escape);
            }
        }
        h.frame(Vec::new());
        h.drag((c.x, c.y), (d.x, d.y));
        let project = h.doc.project();
        let wires: Vec<_> = project
            .wires()
            .map(|w| {
                (
                    project.endpoint_position(w.from).unwrap(),
                    project.endpoint_position(w.to).unwrap(),
                )
            })
            .collect();
        if broken == "release lost" || broken == "focus lost" {
            // Where no release comes, the toolkit takes the second press for
            // the first drag still going, so
            // nothing may be drawn; what must not happen is a joined wire.
            assert!(
                wires.is_empty() || wires == vec![(c, d)],
                "{broken}: {wires:?}"
            );
        } else {
            assert_eq!(wires, vec![(c, d)], "{broken}");
        }
        assert!(!h.view.editor.tool_active(), "{broken}");
    }
}

/// A drag from `from` to `to` whose release never arrives, then a click
/// elsewhere: the lost drag must be dropped, not finished by that release.
fn lose_a_drag_then_click(h: &mut Harness, from: (f64, f64), to: (f64, f64)) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (from, to) = (h.screen(from.0, from.1), h.screen(to.0, to.1));
    let elsewhere = to + egui::vec2(90.0, 90.0);
    h.frame(vec![egui::Event::PointerMoved(from)]);
    h.frame(vec![button(from, true)]);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.frame(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
    }
    h.frame(vec![egui::Event::PointerMoved(elsewhere)]);
    h.frame(vec![button(elsewhere, true)]);
    h.frame(vec![button(elsewhere, false)]);
    h.frame(Vec::new());
}

#[test]
fn a_lost_text_move_is_dropped() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let sym = h.doc.project().symbols().next().unwrap().id;
    let depth = h.doc.undo_depth();
    let scene = h.view.scene.as_ref().unwrap().scene();
    let tag = scene.get(item_id(AnyId::Symbol(sym))).unwrap().labels[0].clone();
    let grab = tag.bounds().center();
    let grab = (f64::from(grab.x), f64::from(grab.y));
    lose_a_drag_then_click(&mut h, grab, (grab.0 + 20.0, grab.1 + 10.0));
    assert_eq!(h.doc.undo_depth(), depth);
}

#[test]
fn a_lost_wire_corner_move_is_dropped() {
    let mut h = Harness::new();
    let (wire, corner) = wire_with_a_corner(&mut h);
    let route = h.doc.project().wire(wire).unwrap().route.clone();
    let depth = h.doc.undo_depth();
    lose_a_drag_then_click(
        &mut h,
        (corner.x, corner.y),
        (corner.x - 20.0, corner.y - 20.0),
    );
    assert_eq!(h.doc.undo_depth(), depth);
    assert_eq!(h.doc.project().wire(wire).unwrap().route, route);
}

#[test]
fn a_press_just_off_a_pin_starts_a_wire_and_does_not_box_select() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(140.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
    // Within the pin target but outside the old, smaller one.
    let off = f64::from(PIN_RADIUS - 1.0) / f64::from(h.view.canvas.viewport.zoom);
    h.drag((a.x - off, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    assert!(h.view.canvas.selection.is_empty());
}

/// B7-01, B5-09: a press just off the pin, on no symbol, still starts the wire.
#[test]
fn a_press_on_bare_sheet_just_off_a_pin_starts_the_wire() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(140.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
    let off = 13.0 / f64::from(h.view.canvas.viewport.zoom);
    h.drag((a.x - off, a.y + off / 4.0), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    assert!(h.view.canvas.selection.is_empty());
}

#[test]
fn dragging_an_object_moves_it_without_m() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let at = |h: &Harness| h.doc.project().symbols().next().unwrap().placement.origin;
    let before = at(&h);
    // Press on the body between the pins, drag 40 mm right, 20 down.
    let (a1, a2) = (pin_at(&h.doc, before, "A1"), pin_at(&h.doc, before, "A2"));
    // A point on the symbol's body that the canvas picks and no pin
    // target covers.
    let tol = h
        .view
        .canvas
        .viewport
        .screen_to_world_len(h.view.canvas.pick_tolerance);
    let zoom = h.view.canvas.viewport.zoom;
    let scene = h.view.scene.as_ref().unwrap().scene();
    let mid = (0..200)
        .map(|i| {
            (
                a1.x - 20.0 + f64::from(i % 20) * 2.0,
                a1.y + f64::from(i / 20) * 1.6,
            )
        })
        .find(|&(x, y)| {
            let far = |p: Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
            far(a1)
                && far(a2)
                && scene
                    .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                    .is_some()
        })
        .expect("a pickable body point");
    h.drag(mid, (mid.0 + 40.0, mid.1 + 20.0));
    let after = at(&h);
    assert_eq!(after, Point::new(before.x + 40.0, before.y + 20.0));
    assert!(!h.view.editor.tool_active());
}

#[test]
fn double_clicking_a_strip_tag_renames_the_strip_in_place() {
    use novo_core::{DeviceTag, Endpoint, Pin, Placement, Terminal};

    let mut h = Harness::new();
    let page = h.page;
    let old = "=G1+CAB1-X1";
    let new = "=G2+CAB2-X1";
    let ((strip, terminal, symbol, wire, part), changes) = h
        .doc
        .transact("Draw terminal strip", |tx| {
            tx.execute(Command::SetPageStructure {
                page,
                structure: DeviceTag::parse("=G1+CAB1")?,
            })?;
            let strip = tx.add_terminal_strip(DeviceTag::parse(old)?)?;
            let terminal = tx.add_terminal(strip, "1")?;
            let part = tx.add_part("Example", "TB1")?;
            tx.assign_part(strip, part)?;
            tx.update::<Terminal>(terminal, |t| t.part = Some(part))?;
            let symbol = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(100.0, 60.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?;
            let wire = tx.connect(
                Endpoint::pin(symbol, 0),
                Endpoint::Free {
                    at: Point::new(100.0, 30.0),
                },
            )?;
            Ok((strip, terminal, symbol, wire, part))
        })
        .unwrap();
    h.view.document_changed(&h.doc, &changes);
    h.frame(Vec::new());

    let label_center = |h: &Harness, text: &str| {
        h.view
            .scene
            .as_ref()
            .unwrap()
            .scene()
            .get(item_id(symbol))
            .unwrap()
            .labels
            .iter()
            .find(|label| label.text == text)
            .unwrap()
            .bounds()
            .center()
    };
    let at = label_center(&h, "-X1");
    for _ in 0..2 {
        h.click(
            f64::from(at.x),
            f64::from(at.y),
            egui::PointerButton::Primary,
        );
    }
    let rename = h
        .view
        .rename
        .as_ref()
        .expect("strip tag opens the rename field");
    assert!(matches!(rename.target, RenameTarget::Device(d) if d == strip));
    assert_eq!(rename.text, old);

    let before = h.doc.project().terminal(terminal).unwrap().clone();
    let connection = h.doc.project().wire(wire).unwrap().clone();
    let depth = h.doc.undo_depth();
    h.frame(vec![egui::Event::Text(new.into())]);
    h.key(Key::Enter);
    h.frame(Vec::new());
    assert!(h.view.rename.is_none());
    let project = h.doc.project();
    let device = project.device(strip).unwrap();
    assert_eq!(device.tag.to_string(), new);
    assert_eq!(device.parts, [part]);
    assert_eq!(project.terminal(terminal), Some(&before));
    assert_eq!(project.wire(wire), Some(&connection));
    assert_eq!(h.doc.undo_depth(), depth + 1);
    label_center(&h, new);
    label_center(&h, "1");
}

#[test]
fn dragging_a_tag_moves_the_text_and_not_the_device() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let sym = h.doc.project().symbols().next().unwrap().id;
    let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
    let depth = h.doc.undo_depth();
    let scene = h.view.scene.as_ref().unwrap().scene();
    let id = item_id(AnyId::Symbol(sym));
    let tag = scene.get(id).unwrap().labels[0].clone();
    let grab = tag.bounds().center();
    let grab = (f64::from(grab.x), f64::from(grab.y));
    h.drag(grab, (grab.0 + 20.0, grab.1 + 10.0));
    assert_eq!(
        h.doc.project().symbol(sym).unwrap().placement.origin,
        origin
    );
    assert_eq!(h.doc.undo_depth(), depth + 1);
    let record = h.doc.project().texts_of(sym).into_iter().next().unwrap();
    let at = h.doc.project().text_position(record).unwrap();
    // The move snaps to the grid, so it is within one step of the drag.
    let step = h.view.editor.grid;
    assert!(
        (at.x - (f64::from(tag.pos.x) + 20.0)).abs() <= step,
        "{at:?}"
    );
    assert!(
        (at.y - (f64::from(tag.pos.y) + 10.0)).abs() <= step,
        "{at:?}"
    );
    assert!(at.x > f64::from(tag.pos.x) && at.y > f64::from(tag.pos.y));
    assert!(h.view.label_drag.is_none());
}

#[test]
fn dragging_a_note_stores_an_offset_and_leaves_the_device() {
    use novo_canvas::model::{NOTE_DX, NOTE_DY, NoteAnchor, NoteDensity, SymbolNote};
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let sym = h.doc.project().symbols().next().unwrap().id;
    h.view.set_notes(vec![SymbolNote {
        symbol: sym,
        lines: vec!["13-14 2.1".into()],
        warning: false,
        anchor: NoteAnchor::Right,
        rows: Vec::new(),
        density: NoteDensity::default(),
        fade: Default::default(),
    }]);
    h.frame(vec![]);
    let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
    let depth = h.doc.undo_depth();
    let note_at = |h: &Harness| {
        let scene = h.view.scene.as_ref().unwrap().scene();
        let item = scene.get(item_id(AnyId::Symbol(sym))).unwrap();
        item.labels.last().unwrap().bounds()
    };
    let before = note_at(&h);
    let grab = before.center();
    let grab = (f64::from(grab.x), f64::from(grab.y));
    h.drag(grab, (grab.0 + 20.0, grab.1 + 10.0));
    h.frame(vec![]);
    let s = h.doc.project().symbol(sym).unwrap();
    assert_eq!(s.placement.origin, origin, "the device stays");
    assert_eq!(h.doc.undo_depth(), depth + 1);
    assert!(s.properties.contains_key(NOTE_DX) && s.properties.contains_key(NOTE_DY));
    // The note now sits where it was dragged to (within a grid step).
    let after = note_at(&h);
    let step = h.view.editor.grid as f32;
    assert!(
        (after.min.x - before.min.x - 20.0).abs() <= step
            && (after.min.y - before.min.y - 10.0).abs() <= step,
        "{before:?} -> {after:?}"
    );
    assert!(h.view.label_drag.is_none());
}

/// A point the canvas picks as `sym` that no pin target covers.
fn body_point(h: &Harness, sym: novo_core::SymbolId) -> (f64, f64) {
    let tol = h
        .view
        .canvas
        .viewport
        .screen_to_world_len(h.view.canvas.pick_tolerance);
    let zoom = h.view.canvas.viewport.zoom;
    let scene = h.view.scene.as_ref().unwrap();
    let s = h.doc.project().symbol(sym).unwrap();
    let pins: Vec<Point> = (0..s.pins.len() as u16)
        .filter_map(|i| s.pin_position(i))
        .collect();
    let o = s.placement.origin;
    (0..1600)
        .map(|i| {
            (
                o.x - 20.0 + f64::from(i % 40),
                o.y - 20.0 + f64::from(i / 40),
            )
        })
        .find(|&(x, y)| {
            let far = |p: &Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
            pins.iter().all(far)
                && scene
                    .scene()
                    .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                    .and_then(|hit| scene.model_id(hit.id))
                    == Some(AnyId::Symbol(sym))
        })
        .expect("a pickable body point")
}

#[test]
fn dragging_a_contact_onto_a_coil_links_it_in_one_step() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.begin_place("iec/contacts/no", None);
    h.click(160.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let mut syms: Vec<_> = h
        .doc
        .project()
        .symbols()
        .map(|s| (s.id, s.placement.origin))
        .collect();
    syms.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let (coil, contact) = (syms[0].0, syms[1].0);
    let before = h.doc.project().devices().count();
    let depth = h.doc.undo_depth();
    h.drag(body_point(&h, contact), body_point(&h, coil));
    let device = h.doc.project().symbol(coil).unwrap().device();
    assert_eq!(h.doc.project().symbol(contact).unwrap().device(), device);
    assert_eq!(h.doc.project().devices().count(), before - 1);
    assert_eq!(h.doc.undo_depth(), depth + 1);
    assert!(
        h.view
            .editor
            .notice()
            .is_some_and(|n| n.starts_with("Linked to"))
    );
    assert!(
        !h.view.editor.notice_is_refusal(),
        "a link that worked is not drawn as an error"
    );
}

#[test]
fn refusal_mark_fades_only_at_the_end_and_never_with_reduced_motion() {
    let ms = Duration::from_millis;
    assert_eq!(refusal_alpha(ms(0), false), 1.0);
    assert_eq!(refusal_alpha(ms(5500), false), 1.0);
    let end = refusal_alpha(ms(5925), false);
    assert!(end > 0.3 && end < 0.7, "{end}");
    assert_eq!(refusal_alpha(ms(6000), false), 0.0);
    assert_eq!(refusal_alpha(ms(5990), true), 1.0);
    assert_eq!(refusal_alpha(ms(6000), true), 0.0);
}

#[test]
fn a_refused_wire_start_leaves_a_mark_with_the_reason_and_a_good_click_clears_it() {
    let mut h = Harness::new();
    h.view.editor.begin_wire();
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    let mark = h.view.refusal.as_ref().expect("a refused click is marked");
    assert!(!mark.reason.is_empty());
    assert_eq!(Some(mark.reason.as_str()), h.view.editor.notice());
    h.view.editor.leave_tool();
    h.view.editor.begin_place("iec/contacts/no", None);
    h.click(220.0, 60.0, egui::PointerButton::Primary);
    assert!(h.view.refusal.is_none());
}

#[test]
fn the_wire_tool_labels_the_pin_it_would_connect_to_and_only_then() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let origin = h.doc.project().symbols().next().unwrap().placement.origin;
    let pin = pin_at(&h.doc, origin, "A1");
    h.view.editor.begin_wire();
    h.hover(pin.x, pin.y);
    h.frame(vec![]);
    let (_, text) = h.view.snap_label.as_ref().expect("a label on the pin");
    assert!(text.ends_with("A1"), "{text}");
    // Away from every pin there is no label.
    h.hover(200.0, 150.0);
    h.frame(vec![]);
    assert!(h.view.snap_label.is_none());
    // And the Select tool never shows one.
    h.view.editor.leave_tool();
    h.hover(pin.x, pin.y);
    h.frame(vec![]);
    assert!(h.view.snap_label.is_none());
}

#[test]
fn dragging_with_a_symbol_on_the_pointer_places_a_row() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/contacts/no", None);
    let depth = h.doc.undo_depth();
    h.drag((60.0, 60.0), (220.0, 62.0));
    let n = h.doc.project().symbols().count();
    assert!(n >= 3, "{n} symbols");
    assert_eq!(h.doc.undo_depth(), depth + 1);
    assert!(h.view.canvas.selection.is_empty());
    // The symbol stays on the pointer for the next one.
    assert!(matches!(h.view.editor.tool(), Tool::Place(_)));
}

#[test]
fn the_wheel_during_a_row_drag_changes_the_pitch_and_does_not_zoom() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/contacts/no", None);
    let a = h.screen(60.0, 60.0);
    let b = h.screen(220.0, 62.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![egui::Event::PointerMoved(a)]);
    h.frame(vec![button(a, true)]);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        h.frame(vec![egui::Event::PointerMoved(a + (b - a) * t)]);
    }
    assert!(h.view.editor.row_active(), "a row is in progress");
    let zoom = h.view.canvas.viewport.zoom;
    let wheel = |dy: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![wheel(1.0)]);
    h.frame(vec![wheel(1.0)]);
    assert_eq!(h.view.canvas.viewport.zoom, zoom, "the wheel did not zoom");
    let wide = h.view.editor.status(&h.doc, h.page);
    h.frame(vec![wheel(-1.0)]);
    h.frame(vec![wheel(-1.0)]);
    h.frame(vec![wheel(-1.0)]);
    assert_eq!(h.view.canvas.viewport.zoom, zoom);
    let narrow = h.view.editor.status(&h.doc, h.page);
    assert_ne!(
        wide, narrow,
        "the hint shows another pitch: {wide:?} {narrow:?}"
    );
    // The status bar shows only the first clause (R1-3): the pitch has to be in it.
    let lead = narrow.split(" \u{b7} ").next().unwrap_or_default();
    assert!(
        lead.contains("pitch"),
        "the pitch is hidden behind the ?: {narrow:?}"
    );
}

#[test]
fn the_click_that_closes_a_menu_does_not_place() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(100.0, 100.0, egui::PointerButton::Secondary);
    assert!(h.view.menu.is_some());
    // Outside the menu, whatever rows it has.
    h.click(400.0, 400.0, egui::PointerButton::Primary);
    assert!(h.view.menu.is_none());
    assert_eq!(h.doc.project().symbols().count(), 0);
    // The next click places as usual.
    h.click(160.0, 160.0, egui::PointerButton::Primary);
    assert_eq!(h.doc.project().symbols().count(), 1);
}

#[test]
fn shift_r_is_not_r() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/coils/relay", None);
    h.hover(100.0, 100.0);
    h.frame(vec![egui::Event::Key {
        key: Key::R,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    }]);
    assert!(
        matches!(h.view.editor.tool(), Tool::Place(p) if p.rotation == novo_core::Rotation::R0)
    );
    h.key(Key::R);
    assert!(
        matches!(h.view.editor.tool(), Tool::Place(p) if p.rotation == novo_core::Rotation::R90)
    );
}

/// A second page added the way the shell does it (not through the
/// editor, which would leave the tool itself), with a relay on the
/// first page at (100, 100). Returns the new page and the relay.
fn two_pages(h: &mut Harness) -> (PageId, novo_core::SymbolId) {
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(100.0, 100.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let sym = h.doc.project().symbols().next().unwrap().id;
    let (page, _) = h.doc.transact("Add page", |tx| tx.add_page("2")).unwrap();
    (page, sym)
}

fn placement(h: &Harness, sym: novo_core::SymbolId) -> novo_core::Placement {
    h.doc.project().symbol(sym).unwrap().placement
}

#[test]
fn a_move_in_hand_does_not_survive_a_page_change() {
    let mut h = Harness::new();
    let (page, sym) = two_pages(&mut h);
    let before = placement(&h, sym);
    h.view.select(&[AnyId::Symbol(sym)]);
    h.hover(100.0, 100.0);
    h.key(Key::M);
    assert!(matches!(h.view.editor.tool(), Tool::Move(_)));
    let depth = h.doc.undo_depth();
    // The shell opens the other page (the page list).
    h.page = page;
    h.frame(Vec::new());
    assert!(!h.view.editor.tool_active());
    assert!(!h.view.editor.in_progress());
    h.click(160.0, 160.0, egui::PointerButton::Primary);
    assert_eq!(placement(&h, sym), before);
    assert_eq!(h.doc.undo_depth(), depth);
}

#[test]
fn a_wire_in_progress_does_not_survive_a_page_change() {
    let mut h = Harness::new();
    let (page, _) = two_pages(&mut h);
    let a2 = pin_at(&h.doc, Point::new(100.0, 100.0), "A2");
    h.view.editor.begin_wire();
    h.click(a2.x, a2.y, egui::PointerButton::Primary);
    assert!(h.view.editor.in_progress());
    let depth = h.doc.undo_depth();
    h.page = page;
    h.frame(Vec::new());
    assert!(!h.view.editor.tool_active());
    assert!(h.view.editor.preview(&h.doc, page).wire.is_empty());
    h.click(160.0, 160.0, egui::PointerButton::Primary);
    h.click(160.0, 200.0, egui::PointerButton::Primary);
    assert_eq!(h.doc.project().wires().count(), 0);
    assert_eq!(h.doc.undo_depth(), depth);
}

#[test]
fn the_selection_does_not_survive_a_page_change() {
    let mut h = Harness::new();
    let (page, sym) = two_pages(&mut h);
    let before = placement(&h, sym);
    h.view.select(&[AnyId::Symbol(sym)]);
    assert_eq!(h.view.selection(), [AnyId::Symbol(sym)]);
    h.click(100.0, 100.0, egui::PointerButton::Secondary);
    assert!(h.view.menu.is_some());
    let depth = h.doc.undo_depth();
    h.page = page;
    h.frame(Vec::new());
    assert!(h.view.selection().is_empty());
    assert!(h.view.menu.is_none());
    // Keys on the new page have nothing of the old page to act on.
    h.hover(100.0, 100.0);
    for key in [Key::R, Key::X, Key::M, Key::Delete] {
        h.key(key);
    }
    h.click(160.0, 160.0, egui::PointerButton::Primary);
    assert_eq!(placement(&h, sym), before);
    assert!(h.doc.project().symbol(sym).is_some());
    assert_eq!(h.doc.undo_depth(), depth);
}

#[test]
fn a_single_click_on_a_symbol_selects_it() {
    let mut h = Harness::new();
    h.view.editor.begin_place("iec/contactors/main_3p", None);
    h.click(60.0, 80.0, egui::PointerButton::Primary);
    h.key(Key::Escape);
    let sym = h.doc.project().symbols().next().unwrap().id;
    let body = h
        .view
        .editor
        .body(h.doc.project().symbol(sym).unwrap())
        .unwrap();
    let (x, y) = ((body.0.x + body.1.x) / 2.0, (body.0.y + body.1.y) / 2.0);
    h.click(x, y, egui::PointerButton::Primary);
    h.frame(Vec::new());
    assert_eq!(h.view.selection(), [AnyId::Symbol(sym)]);
}

#[test]
fn pin_rings_keep_their_size_on_the_screen_at_any_zoom() {
    // 57 % zoom is 0.57 px per mm here: the ring is as big in pixels as at 100 %.
    for zoom in [0.57_f32, 1.0, 2.0] {
        let px = ring_mm(PIN_TARGET_PX, zoom, 1.2) * zoom;
        assert!(px >= PIN_TARGET_PX - 0.01, "zoom {zoom}: {px} px");
    }
    // Zoomed far in the drawn pin's own size is the floor.
    assert!((ring_mm(PIN_TARGET_PX, 50.0, 1.2) - 1.2).abs() < 1e-6);
}

#[test]
fn a_connected_wire_flashes_once_where_it_ended() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let origins: Vec<_> = h
        .doc
        .project()
        .symbols()
        .map(|s| s.placement.origin)
        .collect();
    let a = pin_at(&h.doc, origins[0], "A2");
    let b = pin_at(&h.doc, origins[1], "A1");
    h.view.editor.begin_wire();
    h.click(a.x, a.y, egui::PointerButton::Primary);
    h.frame(Vec::new());
    assert!(
        h.view.connect_flash.is_none(),
        "starting a wire is not a connection"
    );
    h.click(b.x, b.y, egui::PointerButton::Primary);
    h.frame(Vec::new());
    assert_eq!(h.doc.project().wires().count(), 1);
    assert!(h.view.connect_flash.is_some(), "the finished wire flashes");
}

/// B7-206: going back shows a page as it was left, not the whole sheet.
#[test]
fn going_back_to_a_page_restores_the_view_it_was_left_at() {
    let mut h = Harness::new();
    h.frame(Vec::new());
    let first = h.page;
    let second = h.view.editor.new_page(&mut h.doc, first).unwrap();
    h.view
        .canvas
        .set_view(novo_canvas::Vec2::new(50.0, 40.0), 6.0);
    h.frame(Vec::new());
    h.page = second;
    h.frame(Vec::new());
    h.view.restore_view_on_next_page();
    h.page = first;
    h.frame(Vec::new());
    h.frame(Vec::new());
    assert_eq!(
        h.view.canvas.view(),
        (novo_canvas::Vec2::new(50.0, 40.0), 6.0)
    );
}

#[test]
fn two_selected_devices_swap_their_tags_in_one_undo_step() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(100.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let ids: Vec<_> = h.doc.project().symbols().map(|s| s.id).collect();
    let pair = h.view.editor.swappable_devices(&h.doc, &ids).unwrap();
    let tag = |h: &Harness, i: usize| h.doc.project().device(pair[i]).unwrap().tag.to_string();
    let (a, b) = (tag(&h, 0), tag(&h, 1));
    assert_ne!(a, b);
    assert!(h.view.editor.swap_tags(&mut h.doc, pair));
    assert_eq!((tag(&h, 0), tag(&h, 1)), (b.clone(), a.clone()));
    let _ = h.doc.undo();
    assert_eq!((tag(&h, 0), tag(&h, 1)), (a, b));
}

#[test]
fn a_second_finger_puts_a_dragged_symbol_back() {
    use egui::TouchPhase::{End, Start};
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let at = |h: &Harness| h.doc.project().symbols().next().unwrap().placement.origin;
    let before = at(&h);
    let (a1, a2) = (pin_at(&h.doc, before, "A1"), pin_at(&h.doc, before, "A2"));
    let (tol, zoom) = (
        h.view
            .canvas
            .viewport
            .screen_to_world_len(h.view.canvas.pick_tolerance),
        h.view.canvas.viewport.zoom,
    );
    let scene = h.view.scene.as_ref().unwrap().scene();
    let mid = (0..200)
        .map(|i| {
            (
                a1.x - 20.0 + f64::from(i % 20) * 2.0,
                a1.y + f64::from(i / 20) * 1.6,
            )
        })
        .find(|&(x, y)| {
            let far = |p: Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
            far(a1)
                && far(a2)
                && scene
                    .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                    .is_some()
        })
        .expect("a pickable body point");
    let a = h.screen(mid.0, mid.1);
    let b = h.screen(mid.0 + 40.0, mid.1 + 20.0);
    let finger = |id, phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    };
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![
        finger(1, Start, a),
        egui::Event::PointerMoved(a),
        button(a, true),
    ]);
    h.frame(vec![egui::Event::PointerMoved(a.lerp(b, 0.5))]);
    h.frame(vec![egui::Event::PointerMoved(b)]);
    assert!(h.view.editor.tool_active(), "the symbol is in hand");
    h.frame(vec![finger(2, Start, a + egui::vec2(200.0, 0.0))]);
    assert!(!h.view.editor.tool_active());
    h.frame(vec![finger(2, End, a + egui::vec2(200.0, 0.0))]);
    h.frame(vec![
        finger(1, End, b),
        button(b, false),
        egui::Event::PointerGone,
    ]);
    h.frame(Vec::new());
    assert_eq!(at(&h), before);
}

/// A finger press, moves and lift as winit delivers them: the pointer is
/// gone in the same frame as the release.
fn finger_drag(h: &mut Harness, from: (f64, f64), to: (f64, f64)) {
    use egui::TouchPhase::{End, Move, Start};
    let (a, b) = (h.screen(from.0, from.1), h.screen(to.0, to.1));
    let finger = |phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(7),
        phase,
        pos,
        force: None,
    };
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![
        finger(Start, a),
        egui::Event::PointerMoved(a),
        button(a, true),
    ]);
    if from != to {
        for i in 1..=8 {
            let p = a.lerp(b, i as f32 / 8.0);
            h.frame(vec![finger(Move, p), egui::Event::PointerMoved(p)]);
        }
    }
    h.frame(vec![
        finger(End, b),
        button(b, false),
        egui::Event::PointerGone,
    ]);
    h.frame(Vec::new());
}

#[test]
fn a_finger_taps_a_symbol_down_and_drags_it() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    finger_drag(&mut h, (60.0, 60.0), (60.0, 60.0));
    assert_eq!(h.doc.project().symbols().count(), 1, "a tap places it");
    h.view.editor.leave_tool();
    let at = |h: &Harness| h.doc.project().symbols().next().unwrap().placement.origin;
    let before = at(&h);
    let (a1, a2) = (pin_at(&h.doc, before, "A1"), pin_at(&h.doc, before, "A2"));
    let (tol, zoom) = (
        h.view
            .canvas
            .viewport
            .screen_to_world_len(h.view.canvas.pick_tolerance),
        h.view.canvas.viewport.zoom,
    );
    let scene = h.view.scene.as_ref().unwrap().scene();
    let mid = (0..200)
        .map(|i| {
            (
                a1.x - 20.0 + f64::from(i % 20) * 2.0,
                a1.y + f64::from(i / 20) * 1.6,
            )
        })
        .find(|&(x, y)| {
            let far = |p: Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
            far(a1)
                && far(a2)
                && scene
                    .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                    .is_some()
        })
        .expect("a pickable body point");
    finger_drag(&mut h, mid, (mid.0 + 40.0, mid.1 + 20.0));
    assert_eq!(at(&h), Point::new(before.x + 40.0, before.y + 20.0));
}

#[test]
fn a_finger_drag_from_pin_to_pin_draws_a_wire() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    finger_drag(&mut h, (60.0, 60.0), (60.0, 60.0));
    finger_drag(&mut h, (120.0, 60.0), (120.0, 60.0));
    h.view.editor.leave_tool();
    let origins: Vec<Point> = h
        .doc
        .project()
        .symbols()
        .map(|s| s.placement.origin)
        .collect();
    assert_eq!(origins.len(), 2);
    let a = pin_at(&h.doc, origins[0], "A2");
    let b = pin_at(&h.doc, origins[1], "A2");
    finger_drag(&mut h, (a.x, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
}

#[test]
fn a_drawing_given_the_keys_takes_w_without_a_click_or_the_pointer() {
    let mut h = Harness::new();
    h.view.grab_keys();
    h.frame(vec![egui::Event::PointerGone]);
    h.frame(vec![egui::Event::PointerGone]);
    h.frame(vec![egui::Event::Key {
        key: egui::Key::W,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(h.view.editor.tool_active(), "W started the wire tool");
}

/// B7-226: the middle of a wire so short that both pins reach all of it is the wire's.
#[test]
fn a_click_in_the_middle_of_a_short_wire_picks_the_wire_not_a_pin() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(60.0, 80.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(60.0, 80.0), "A1");
    h.drag((a.x, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    h.click(a.x, (a.y + b.y) / 2.0, egui::PointerButton::Primary);
    assert!(
        !h.view.editor.tool_active(),
        "gap {} mm at zoom {}: the click started a wire",
        b.y - a.y,
        h.view.canvas.viewport.zoom
    );
    let wire = h.doc.project().wires().next().map(|w| w.id);
    assert_eq!(h.view.wire_part.map(|p| p.wire), wire, "the wire is picked");
    assert!(h.view.selection().is_empty(), "not the coil beside it");
}

/// Three wires of their own, side by side; returns them with a point on each.
fn three_wires(h: &mut Harness) -> [(novo_core::WireId, f64, f64); 3] {
    let page = h.page;
    let at = |i: usize| (120.0 + 20.0 * i as f64, 60.0);
    let (wires, _) = h
        .doc
        .transact("Wires", |tx| {
            let mut wires = Vec::new();
            for i in 0..3 {
                let (x, y) = at(i);
                wires.push(tx.connect_on(
                    page,
                    novo_core::Endpoint::Free {
                        at: Point::new(x, y - 20.0),
                    },
                    novo_core::Endpoint::Free {
                        at: Point::new(x, y + 20.0),
                    },
                )?);
            }
            Ok(wires)
        })
        .unwrap();
    h.frame(Vec::new());
    h.frame(Vec::new());
    std::array::from_fn(|i| (wires[i], at(i).0, at(i).1))
}

fn click_held(h: &mut Harness, x: f64, y: f64, modifiers: Modifiers) {
    // Old clicks age out, or two in a row count as a double click.
    for _ in 0..60 {
        h.frame(Vec::new());
    }
    let pos = h.screen(x, y);
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    h.frame(vec![egui::Event::PointerMoved(pos)]);
    h.frame(vec![press(true)]);
    h.frame(vec![press(false)]);
    h.frame(Vec::new());
}

fn selected(h: &Harness, wire: novo_core::WireId) -> bool {
    h.view
        .canvas
        .selection
        .contains(item_id(novo_core::AnyId::Wire(wire)))
}

/// CHW-181: a modified click on a wire kept only the last wire picked.
#[test]
fn ctrl_and_shift_clicks_gather_wires() {
    for modifiers in [Modifiers::COMMAND, Modifiers::SHIFT] {
        let mut h = Harness::new();
        let [a, b, c] = three_wires(&mut h);
        click_held(&mut h, a.1, a.2, Modifiers::NONE);
        click_held(&mut h, b.1, b.2, modifiers);
        click_held(&mut h, c.1, c.2, modifiers);
        assert!(
            selected(&h, a.0) && selected(&h, b.0) && selected(&h, c.0),
            "{modifiers:?}"
        );
        // A second modified click takes a wire out again.
        click_held(&mut h, b.1, b.2, modifiers);
        assert!(
            selected(&h, a.0) && !selected(&h, b.0) && selected(&h, c.0),
            "{modifiers:?}"
        );
    }
}

/// B7-56: with the wire tool in hand a drag from pin to pin did nothing at all.
#[test]
fn a_drag_from_pin_to_pin_with_the_wire_tool_connects_and_keeps_the_tool() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(140.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
    h.view.editor.begin_wire();
    h.frame(Vec::new());
    h.drag((a.x, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    assert!(h.view.editor.tool_active(), "the wire tool stays in hand");
    assert!(!h.view.editor.line_in_progress());
    assert!(h.view.canvas.selection.is_empty());
}

/// A press that ends where it began (a slow click) keeps the wire started; a drag that ends
/// outside the canvas does not leave the wire hanging on the pointer.
#[test]
fn a_wire_drag_ending_on_its_start_or_outside_the_canvas_does_not_connect() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    h.view.editor.begin_wire();
    h.frame(Vec::new());
    h.drag((a.x, a.y), (a.x, a.y));
    assert_eq!(h.doc.project().wires().count(), 0);
    assert!(h.view.editor.line_in_progress(), "the wire is started");
    h.view.editor.cancel_step();
    h.drag((a.x, a.y), (-500.0, -500.0));
    assert_eq!(h.doc.project().wires().count(), 0);
    assert!(
        !h.view.editor.line_in_progress(),
        "nothing hangs on the pointer"
    );
}

/// A drag that the second click would refuse says why, as the two clicks do.
#[test]
fn a_wire_drag_between_wired_pins_is_refused_with_the_reason() {
    let mut h = Harness::new();
    h.view.editor.auto_connect = false;
    h.view.editor.begin_place("iec/coils/relay", None);
    h.click(60.0, 60.0, egui::PointerButton::Primary);
    h.click(140.0, 120.0, egui::PointerButton::Primary);
    h.view.editor.leave_tool();
    let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
    let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
    h.view.editor.begin_wire();
    h.frame(Vec::new());
    h.drag((a.x, a.y), (b.x, b.y));
    h.drag((a.x, a.y), (b.x, b.y));
    assert_eq!(h.doc.project().wires().count(), 1);
    let refusal = h.view.refusal.as_ref().expect("the reason is shown");
    assert!(
        refusal.reason.contains("already wired"),
        "{}",
        refusal.reason
    );
    // A refused drag leaves nothing started: a drag from another pin connects.
    assert!(!h.view.editor.line_in_progress());
    let c = pin_at(&h.doc, Point::new(60.0, 60.0), "A1");
    let d = pin_at(&h.doc, Point::new(140.0, 120.0), "A2");
    h.drag((c.x, c.y), (d.x, d.y));
    assert_eq!(h.doc.project().wires().count(), 2);
}
