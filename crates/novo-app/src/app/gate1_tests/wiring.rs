//! Gate 1 window tests: wiring.

use super::*;

#[test]
fn delete_declines_a_terminal_proposal_until_undone() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let k = d.place("km3", 80.0, 96.0);
    let m = d.place("m3", 80.0, 172.0);
    {
        let device = novo_editor::edit::device_of(d.doc().project(), AnyId::Symbol(m)).unwrap();
        let ok = d
            .app
            .with_editor(|editor, doc| editor.rename(doc, device, "+FIELD-M1"));
        assert_eq!(ok, Some(Ok(())));
    }
    d.frame();
    d.editor_leave();
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    d.frame();
    assert!(d.app.selection().is_empty(), "{:?}", d.app.selection());
    let before = d.app.page_proposals().len();
    assert!(before > 0);
    let symbols = d.doc().project().symbols().count();

    // Away from the proposal, Delete declines nothing.
    let (_, rect) = d.app.wb.pointer.canvas_area.unwrap();
    d.frame_with(vec![egui::Event::PointerMoved(
        rect.left_top() + egui::vec2(2.0, 2.0),
    )]);
    d.key(egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!(d.app.page_proposals().len(), before, "pointer elsewhere");

    // With the pointer on the highlighted proposal, it declines it, even
    // with a symbol selected: the selection is left alone.
    d.select(k);
    d.frame();
    let at = d.app.page_proposals()[d.app.wb.jump.proposal.min(before - 1)].at;
    let view = &d.app.canvas.schematic_ref().unwrap().canvas.viewport;
    let p = view.world_to_screen(novo_canvas::Vec2::new(at.x as f32, at.y as f32));
    d.frame_with(vec![egui::Event::PointerMoved(
        rect.min + egui::vec2(p.x, p.y),
    )]);
    d.key(egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!(d.app.page_proposals().len(), before - 1, "declined");
    assert_eq!(
        d.doc().project().symbols().count(),
        symbols,
        "nothing deleted"
    );
    assert!(d.doc().project().symbol(k).is_some(), "the contactor stays");
    assert_eq!(d.app.selection(), vec![AnyId::Symbol(k)], "still selected");

    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(d.app.page_proposals().len(), before, "undo brings it back");
}

#[test]
fn link_joins_a_contact_to_a_coil_by_tags_or_by_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let inspector = || ctx.memory(|m| m.area_rect(super::super::panel::id("inspector")));
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    d.frame();
    d.frame();
    let layer = egui::LayerId::new(egui::Order::Middle, super::super::panel::id("inspector"));
    let shown = |ctx: &egui::Context| ctx.memory(|m| m.areas().visible_last_frame(&layer));
    assert!(!shown(&ctx), "nothing selected, no inspector");

    d.select(k);
    d.frame();
    assert!(shown(&ctx), "{:?}", inspector());
    let device = novo_editor::edit::device_of(d.doc().project(), AnyId::Symbol(k)).unwrap();
    let before = d
        .doc()
        .project()
        .device(device)
        .unwrap()
        .description
        .clone();

    // Type into the description and press Enter.
    ctx.memory_mut(|m| m.request_focus(egui::Id::new("inspector_description")));
    d.frame();
    d.frame_with(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        egui::Event::Text("Pump contactor".into()),
    ]);
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    let now = d
        .doc()
        .project()
        .device(device)
        .unwrap()
        .description
        .clone();
    assert_eq!(now, "Pump contactor");

    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(
        d.doc().project().device(device).unwrap().description,
        before
    );
    let coil = d.place("coil", 200.0, 144.0);
    let contact = d.place("no", 320.0, 144.0);
    let (coil_tag, contact_tag) = (d.tag_of(coil), d.tag_of(contact));
    assert_ne!(coil_tag, contact_tag);
    let last = |d: &Drive| d.app.messages().last().map(|m| m.text.clone()).unwrap();

    // A bare link with nothing selected asks for the two.
    d.app.run_command(&ctx, "xref.link", None);
    assert!(last(&d).contains("Pick the contact"), "{}", last(&d));
    // The tags name them: the contact joins the coil's device.
    let depth = d.doc().undo_depth();
    d.app.run_command(
        &ctx,
        "xref.link",
        Some(&format!("{contact_tag} {coil_tag}")),
    );
    assert_eq!(last(&d), "Linked");
    assert_eq!(d.tag_of(contact), coil_tag);
    assert_eq!(d.doc().undo_depth(), depth + 1);
    // Again: a refusal reads in plain words and changes nothing.
    d.app
        .run_command(&ctx, "xref.link", Some(&format!("{coil_tag} {coil_tag}")));
    assert!(!last(&d).is_empty() && last(&d) != "Linked", "{}", last(&d));
    assert_eq!(d.doc().undo_depth(), depth + 1);
}

#[test]
fn double_clicking_a_tag_opens_a_rename_box() {
    use novo_canvas::model::LabelKind;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let coil = d.place("coil", 200.0, 144.0);
    d.editor_leave();
    // Let the fit settle: the dock reports its height a frame after the sheet is laid out.
    for i in 0..3 {
        frame_at(&mut d, 40.0 + f64::from(i) * 0.1, vec![]);
    }

    // Find the tag on screen: the point whose pick is a device-tag label.
    let rect = d.app.wb.pointer.canvas_area.unwrap().1;
    let project = d.doc().project().clone();
    let view = d.app.canvas.schematic().unwrap();
    let origin = project.symbol(coil).unwrap().placement.origin;
    let scene = view.scene().unwrap();
    let zoom = view.canvas.viewport.zoom;
    let mut hits = Vec::new();
    for dy in -40..=40 {
        for dx in -40..=40 {
            let w =
                novo_canvas::Vec2::new(origin.x as f32 + dx as f32, origin.y as f32 + dy as f32);
            if let Some(hit) = scene.scene().pick(w, 2.0, zoom)
                && let Some(l) = scene.label_hit(&project, &hit)
                && l.kind == LabelKind::DeviceTag
            {
                hits.push(w);
            }
        }
    }
    // The middle of the label, not the first point that touches it: the edge
    // can belong to a neighbour at some zoom levels.
    let w = *hits.get(hits.len() / 2).expect("the coil shows a tag");
    let at = view.canvas.viewport.world_to_screen(w);
    let pos = rect.min + egui::vec2(at.x, at.y);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame_at(&mut d, 50.0, vec![egui::Event::PointerMoved(pos)]);
    for (i, t) in [50.1, 50.15, 50.2, 50.25].into_iter().enumerate() {
        frame_at(&mut d, t, vec![button(i % 2 == 0)]);
    }
    frame_at(&mut d, 50.3, vec![]);
    assert!(
        d.app.canvas.schematic().unwrap().renaming(),
        "the rename box is open on the tag"
    );
    assert_ne!(
        ctx.memory(|m| m.focused()),
        Some(egui::Id::new("inspector_tag")),
        "the properties do not also open and take the cursor"
    );
    assert!(d.app.wb.queued.is_empty(), "no properties command queued");
}

#[test]
fn double_clicking_a_terminal_a_feed_or_an_interruption_name_renames_it() {
    use novo_canvas::model::LabelKind;
    use novo_core::{Pin, Point, PotentialKind, SymbolRole, TerminalKind};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.doc().project().pages().next().unwrap().id;
    let (syms, _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("roles", |tx| {
            let x1 = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let pins = || vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)];
            let terminal = tx.place_symbol(
                page,
                "iec/terminals/end_bracket",
                novo_core::Placement::at(Point::new(100.0, 100.0)),
                pins(),
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let feed = tx.place_symbol(
                page,
                "iec/connectivity/potential_feed",
                novo_core::Placement::at(Point::new(200.0, 100.0)),
                vec![Pin::new("1", 0.0, 8.0)],
                SymbolRole::PotentialFeed { potential: l1 },
            )?;
            let _ = TerminalKind::Feedthrough;
            let jump = tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                novo_core::Placement::at(Point::new(300.0, 100.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption { name: "5".into() },
            )?;
            Ok((terminal, feed, jump))
        })
        .unwrap();
    // Let the fit settle: the dock reports its height a frame after the sheet is laid out.
    for _ in 0..3 {
        d.frame();
    }
    let (terminal, feed, jump) = syms;

    let double_click_label = |d: &mut Drive, sym, t0: f64| -> bool {
        let project = d.doc().project().clone();
        let rect = d.app.wb.pointer.canvas_area.unwrap().1;
        let view = d.app.canvas.schematic().unwrap();
        let origin = project.symbol(sym).unwrap().placement.origin;
        let scene = view.scene().unwrap();
        let zoom = view.canvas.viewport.zoom;
        // The tolerance the canvas itself picks with.
        let tol = view.canvas.viewport.screen_to_world_len(5.0);
        let mut hits = Vec::new();
        for dy in -80..=80 {
            for dx in -80..=80 {
                let w = novo_canvas::Vec2::new(
                    origin.x as f32 + dx as f32 * 0.5,
                    origin.y as f32 + dy as f32 * 0.5,
                );
                if let Some(hit) = scene.scene().pick(w, tol, zoom)
                    && let Some(l) = scene.label_hit(&project, &hit)
                    && matches!(
                        l.kind,
                        LabelKind::DeviceTag
                            | LabelKind::TerminalName
                            | LabelKind::InterruptionName
                            | LabelKind::Potential
                    )
                {
                    hits.push(w);
                }
            }
        }
        // The middle of the label, not the first point that touches it: the
        // edge can belong to a neighbour at some zoom levels.
        let found = hits.get(hits.len() / 2).copied();
        let Some(w) = found else { return false };
        let at = view.canvas.viewport.world_to_screen(w);
        let pos = rect.min + egui::vec2(at.x, at.y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame_at(d, t0, vec![egui::Event::PointerMoved(pos)]);
        for (i, dt) in [0.1, 0.15, 0.2, 0.25].into_iter().enumerate() {
            frame_at(d, t0 + dt, vec![button(i % 2 == 0)]);
        }
        frame_at(d, t0 + 0.3, vec![]);
        true
    };

    for (sym, t0, text) in [(terminal, 50.0, "7"), (feed, 60.0, "L3"), (jump, 70.0, "9")] {
        assert!(
            double_click_label(&mut d, sym, t0),
            "the label is on the canvas"
        );
        let view = d.app.canvas.schematic().unwrap();
        assert!(view.renaming(), "the rename box opens for {text}");
        view.set_rename_text(text);
        frame_at(&mut d, t0 + 1.0, vec![key_event(egui::Key::Enter, true)]);
        frame_at(&mut d, t0 + 1.1, vec![key_event(egui::Key::Enter, false)]);
        assert!(!d.app.canvas.schematic().unwrap().renaming(), "{text}");
    }
    let project = d.doc().project();
    let SymbolRole::Terminal { terminals } = &project.symbol(terminal).unwrap().role else {
        panic!()
    };
    assert_eq!(project.terminal(terminals[0]).unwrap().name, "7");
    let SymbolRole::PotentialFeed { potential } = project.symbol(feed).unwrap().role else {
        panic!()
    };
    assert_eq!(project.potential(potential).unwrap().name, "L3");
    let SymbolRole::Interruption { name } = &project.symbol(jump).unwrap().role else {
        panic!()
    };
    assert_eq!(name, "9");
}

#[test]
fn a_double_click_on_bare_grid_starts_a_wire_without_the_wire_tool() {
    use novo_editor::Tool;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.editor_leave();
    d.frame();
    assert!(matches!(
        d.app.canvas.schematic().unwrap().editor.tool(),
        Tool::Select
    ));
    let rect = d.app.wb.pointer.canvas_area.unwrap().1;
    let pos = rect.center() + egui::vec2(40.0, 30.0);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame_at(&mut d, 50.0, vec![egui::Event::PointerMoved(pos)]);
    for (i, t) in [50.1, 50.15, 50.2, 50.25].into_iter().enumerate() {
        frame_at(&mut d, t, vec![button(i % 2 == 0)]);
    }
    frame_at(&mut d, 50.3, vec![]);
    match d.app.canvas.schematic().unwrap().editor.tool() {
        Tool::Wire(w) => assert!(w.start.is_some(), "a wire is started"),
        other => panic!("expected the wire tool, got {other:?}"),
    }
}

#[test]
fn toggle_pe_is_a_command_and_an_earthing_wire_marks_terminals() {
    use novo_core::{Endpoint, Pin, Point, Rotation, SymbolRole, TerminalKind};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.doc().project().pages().next().unwrap().id;
    let ((term, earth), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            let x1 = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let pins = || vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)];
            let term = tx.place_symbol(
                page,
                "iec/terminals/end_bracket",
                novo_core::Placement::at(Point::new(100.0, 100.0)),
                pins(),
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let earth = tx.place_symbol(
                page,
                "iec/earth/earth",
                novo_core::Placement::at(Point::new(100.0, 140.0)),
                vec![Pin::new("1", 0.0, -2.5)],
                SymbolRole::Unassigned,
            )?;
            let _ = Rotation::R0;
            Ok((term, earth))
        })
        .unwrap();
    d.frame();
    let kind = |d: &Drive| {
        let p = d.doc().project();
        let SymbolRole::Terminal { terminals } = &p.symbol(term).unwrap().role else {
            panic!()
        };
        p.terminal(terminals[0]).unwrap().kind
    };
    assert_eq!(kind(&d), TerminalKind::Feedthrough);

    // The toggle works on the selected terminal and undoes in one step.
    d.select(term);
    d.frame();
    assert!(super::super::workbench::app_runs("terminal.toggle_pe"));
    d.app.run_command(&ctx, "terminal.toggle_pe", None);
    d.frame();
    assert_eq!(kind(&d), TerminalKind::ProtectiveEarth);
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(kind(&d), TerminalKind::Feedthrough);

    // A wire drawn to the earth symbol earths the terminal on its own, in
    // the same undo step as the wire.
    let (_, changes) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("wire", |tx| {
            tx.connect(Endpoint::pin(term, 1), Endpoint::pin(earth, 0))
        })
        .unwrap();
    d.app.mark_earthed_terminals(&changes);
    assert_eq!(kind(&d), TerminalKind::ProtectiveEarth);
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(kind(&d), TerminalKind::Feedthrough, "one undo takes both");
}

#[test]
fn number_automatically_renumbers_interruption_points_in_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let (_, _, _, jumps) = potentials_page(&mut d);
    d.frame();
    assert!(super::super::workbench::app_runs("interruption.renumber"));
    // Nothing selected: every point, reading order, the pair stays a pair.
    d.app.run_command(&ctx, "interruption.renumber", None);
    d.frame();
    assert_eq!(interruption_names(&d, &jumps), ["2", "2", "1"]);
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(interruption_names(&d, &jumps), ["7", "7", "3"]);
}

#[test]
fn shift_n_numbers_selected_feeds_l1_l2_l3_pe_and_n_only_for_five() {
    use novo_core::{Pin, PotentialKind, SymbolRole};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.app.current_page().unwrap();
    let (feeds, _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("feeds", |tx| {
            let mut ids = Vec::new();
            for i in 0..4 {
                let pot = tx.add_potential(&format!("X{i}"), PotentialKind::Line)?;
                ids.push(tx.place_symbol(
                    page,
                    novo_editor::potential::FEED_SYMBOL,
                    novo_core::Placement::at(Point::new(40.0 + 30.0 * f64::from(i), 60.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok(ids)
        })
        .unwrap();
    d.frame();
    let name = |d: &Drive, f: SymbolId| {
        let SymbolRole::PotentialFeed { potential } = d.doc().project().symbol(f).unwrap().role
        else {
            panic!()
        };
        d.doc().project().potential(potential).unwrap().name.clone()
    };
    {
        let view = d.app.canvas.schematic().expect("editor");
        view.canvas.selection.clear();
        view.canvas.selection.apply(
            feeds
                .iter()
                .map(|&f| novo_canvas::model::item_id(AnyId::Symbol(f))),
            novo_canvas::SelectOp::Replace,
        );
    }
    d.frame();
    d.key(egui::Key::N, egui::Modifiers::SHIFT);
    d.frame();
    let got: Vec<String> = feeds.iter().map(|&f| name(&d, f)).collect();
    assert_eq!(got, ["L1", "L2", "L3", "PE"], "four feeds: no N yet");
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(name(&d, feeds[0]), "X0", "one undo step");
}

#[test]
fn a_pe_terminal_set_by_hand_carries_the_override_diamond() {
    use novo_canvas::MarkKind;
    use novo_core::{PeOverride, SymbolRole, TerminalKind};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let (t1, _, _, _) = potentials_page(&mut d);
    d.select(t1);
    let terminal = |d: &Drive| {
        let SymbolRole::Terminal { terminals } = &d.doc().project().symbol(t1).unwrap().role else {
            panic!()
        };
        d.doc().project().terminal(terminals[0]).unwrap().clone()
    };
    assert!(super::super::workbench::app_runs("terminal.toggle_pe"));
    d.app.run_command(&ctx, "terminal.toggle_pe", None);
    d.frame();
    let t = terminal(&d);
    assert_eq!(t.kind, TerminalKind::ProtectiveEarth);
    assert_eq!(t.pe_override, PeOverride::ForcedPe);
    let marks = &d.app.canvas.schematic_ref().unwrap().canvas.marks.list;
    assert!(
        marks.iter().any(|m| m.kind == MarkKind::Override),
        "a by-hand PE terminal carries the override diamond"
    );
}

#[test]
fn the_moving_preference_and_shift_choose_whether_wires_go_along() {
    use novo_editor::Tool;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    d.select(k);
    d.frame();
    let carry = |d: &mut Drive| match d.app.canvas.schematic().unwrap().editor.tool() {
        Tool::Move(m) => m.carry,
        other => panic!("expected a move, got {other:?}"),
    };
    let hint = |d: &mut Drive| d.app.canvas.schematic().unwrap().status_text().unwrap();

    // Default: take the wires along; the hint offers Shift for the other one.
    d.app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .begin_move(&[AnyId::Symbol(k)]);
    d.frame();
    assert!(carry(&mut d));
    assert!(hint(&mut d).contains("Shift: leave the wires"));
    d.app.canvas.schematic().unwrap().editor.leave_tool();

    // Preference "leaves its wires": the hint flips.
    d.app.settings.move_leaves_wires = true;
    d.frame();
    d.app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .begin_move(&[AnyId::Symbol(k)]);
    d.frame();
    assert!(!carry(&mut d));
    assert!(hint(&mut d).contains("Shift: take the wires along"));
}

#[test]
fn c_draws_a_line_and_the_wires_it_touches_become_one_cable() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let a = d.place("mcb3", 80.0, 60.0);
    let b = d.place("mcb3", 200.0, 60.0);
    let pins = |d: &Drive, s: SymbolId| {
        let sym = d.doc().project().symbol(s).unwrap();
        (0..sym.pins.len() as u16)
            .map(|i| sym.pin_position(i).unwrap())
            .collect::<Vec<_>>()
    };
    let (pa, pb) = (pins(&d, a), pins(&d, b));
    // Bottom pins of A to top pins of B, three wires.
    let mut lower: Vec<Point> = pa.iter().copied().filter(|p| p.y > 60.0).collect();
    let mut upper: Vec<Point> = pb.iter().copied().filter(|p| p.y < 60.0 + 20.0).collect();
    lower.sort_by(|p, q| p.x.total_cmp(&q.x));
    upper.sort_by(|p, q| p.x.total_cmp(&q.x));
    for (from, to) in lower.iter().zip(&upper) {
        d.wire(*from, *to);
    }
    let wires: Vec<_> = d.doc().project().wires().map(|w| w.id).collect();
    assert!(wires.len() >= 2, "wired: {}", wires.len());
    assert_eq!(d.doc().project().cables().count(), 0);

    // C, a line across the wires between the two parts, Enter.
    d.app.run_command(&ctx, "tool.cable", None);
    let (x, y0, y1) = (140.0, 40.0, 140.0);
    d.click(Point::new(x, y0));
    d.click(Point::new(x, y1));
    {
        let app = &mut d.app;
        let view = app.canvas.schematic().expect("the editor canvas");
        let doc = app.backend.document_mut().expect("a project");
        assert!(view.editor.key(doc, novo_editor::EditorKey::Finish, &[]));
    }
    d.frame();

    let project = d.doc().project();
    assert_eq!(
        project.cables().count(),
        1,
        "one cable for the touched wires"
    );
    let cable = project.cables().next().unwrap();
    let on_cable = wires
        .iter()
        .filter(|&&w| project.cable_of_wire(w) == Some(cable.id))
        .count();
    assert_eq!(on_cable, wires.len());

    // One undo step takes the cable away again.
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(d.doc().project().cables().count(), 0);
}

#[test]
fn reconnecting_a_wire_to_earth_marks_the_terminal_too() {
    use novo_core::{AnyId, ChangeSet, Endpoint, Pin, Point, SymbolRole, TerminalKind};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.page();
    let ((term, wire), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            let x1 = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(x1, "1")?;
            let term = tx.place_symbol(
                page,
                "iec/terminals/end_bracket",
                novo_core::Placement::at(Point::new(100.0, 100.0)),
                vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            let earth = tx.place_symbol(
                page,
                "iec/earth/earth",
                novo_core::Placement::at(Point::new(100.0, 140.0)),
                vec![Pin::new("1", 0.0, -2.5)],
                SymbolRole::Unassigned,
            )?;
            let wire = tx.connect(Endpoint::pin(term, 1), Endpoint::pin(earth, 0))?;
            Ok((term, wire))
        })
        .unwrap();
    d.frame();
    let kind = |d: &Drive| {
        let p = d.doc().project();
        let SymbolRole::Terminal { terminals } = &p.symbol(term).unwrap().role else {
            panic!()
        };
        p.terminal(terminals[0]).unwrap().kind
    };
    assert_eq!(kind(&d), TerminalKind::Feedthrough);
    // The wire was changed, not added (an end moved onto the earth pin).
    let mut changes = ChangeSet::default();
    changes.modified.insert(AnyId::Wire(wire));
    d.app.mark_earthed_terminals(&changes);
    assert_eq!(kind(&d), TerminalKind::ProtectiveEarth);
}

#[test]
fn a_power_supply_placed_outside_the_canvas_names_its_nets_and_follows_its_part() {
    use novo_core::{Pin, Point, SymbolRole};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.doc().project().pages().next().unwrap().id;
    let ((psu, device), changes) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("macro", |tx| {
            let device = tx.add_device(novo_core::DeviceTag::parse("-T1")?, "")?;
            let pins = ["L", "N", "PE", "L+", "L-"]
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                .collect();
            let psu = tx.place_symbol(
                page,
                "iec/supplies/power_supply_dc",
                novo_core::Placement::at(Point::new(100.0, 100.0)),
                pins,
                SymbolRole::Device { device, main: true },
            )?;
            Ok((psu, device))
        })
        .unwrap();
    // A macro, a circuit or a paste reports its symbols; the app names the outputs.
    d.app.changed_outside_canvas(&changes);
    let outputs = |d: &Drive| {
        let p = d.doc().project();
        let s = p.symbol(psu).unwrap();
        s.feeds
            .iter()
            .map(|f| {
                let pot = p.potential(f.potential).unwrap();
                (
                    s.pins[usize::from(f.pin)].name.clone(),
                    pot.name.clone(),
                    pot.voltage,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        outputs(&d),
        [
            ("L+".to_owned(), "-T1:L+".to_owned(), None),
            ("L-".to_owned(), "-T1:L-".to_owned(), None)
        ]
    );
    // Choosing a part that states 12 V gives the net its voltage, in the same undo step.
    let steps = d.doc().undo_depth();
    let (_, changes) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("part", |tx| {
            let part = tx.add_part("Acme", "PSU-12")?;
            tx.set_property(part, "output_voltage_v", Some(12.0.into()))?;
            tx.assign_part(device, part)
        })
        .unwrap();
    d.app.changed_outside_canvas(&changes);
    assert_eq!(outputs(&d)[0].2, Some(12.0));
    assert_eq!(d.doc().undo_depth(), steps + 1, "joined the part's step");
}
