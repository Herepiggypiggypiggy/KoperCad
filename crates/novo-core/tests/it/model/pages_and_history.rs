//! Part of the former single-file `model.rs`; no behaviour change.

use super::*;

#[test]
fn tag_queries() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let p = doc.project();
    assert_eq!(p.next_tag_number(&tag("=A1"), "K"), 2);
    assert_eq!(p.next_tag_number(&tag("=A2"), "K"), 1);
    assert_eq!(p.next_tag_number(&tag("=A1"), "S"), 2);
    assert!(p.duplicate_tags().is_empty());
    assert_eq!(p.devices_by_tag(&tag("=A1-K1")), vec![s.k1]);

    doc.transact("dup", |tx| tx.add_cable(tag("=A1-K1"), vec![]))
        .unwrap();
    let dups = doc.project().duplicate_tags();
    assert_eq!(dups.len(), 1);
    assert_eq!(dups[0].0, tag("=A1-K1"));
    assert_eq!(dups[0].1.len(), 2);
}

#[test]
fn page_order_is_natural() {
    let mut doc = Document::default();
    doc.transact("pages", |tx| {
        for name in ["10", "2", "1", "2.1"] {
            tx.add_page(name)?;
        }
        Ok(())
    })
    .unwrap();
    let names: Vec<&str> = doc
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["1", "2", "2.1", "10"]);
}

#[test]
fn generated_pages_follow_every_drawn_page() {
    let mut doc = Document::default();
    doc.transact("pages", |tx| {
        for (name, structure, generated) in [
            ("1", "=A1", false),
            ("20", "", true),
            ("2", "=A2", false),
            ("21", "=A1", true),
            ("0", "", true),
        ] {
            let page = tx.add_page(name)?;
            tx.update::<Page>(page, |p| {
                p.structure = if structure.is_empty() {
                    DeviceTag::default()
                } else {
                    tag(structure)
                };
                if generated {
                    let generator = if name == "0" {
                        CONTENTS_GENERATOR
                    } else {
                        "bom"
                    };
                    p.kind = PageKind::Generated {
                        generator: generator.into(),
                    };
                }
            })?;
        }
        Ok(())
    })
    .unwrap();
    let names: Vec<&str> = doc
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    // The contents list opens the set; a report without a structure no
    // longer jumps ahead of the drawing.
    assert_eq!(names, ["0", "1", "2", "20", "21"]);
}

#[test]
fn deleting_a_generated_page_turns_its_kind_off() {
    assert!(ProjectRules::default().wants_generated("bom"));
    let mut doc = Document::default();
    let ((drawn, bom), _) = doc
        .transact("Pages", |tx| {
            let drawn = tx.add_page("1")?;
            let bom = tx.add_page("20")?;
            tx.update::<Page>(bom, |p| {
                p.kind = PageKind::Generated {
                    generator: "bom".into(),
                }
            })?;
            Ok((drawn, bom))
        })
        .unwrap();

    let before = doc.project().info().rules.clone();
    doc.execute(Command::DeletePage { page: drawn }).unwrap();
    assert_eq!(doc.project().info().rules, before);
    doc.execute(Command::DeletePage { page: bom }).unwrap();
    let rules = &doc.project().info().rules;
    assert!(!rules.wants_generated("bom"));
    assert!(rules.wants_generated("terminals"));
    let back = Project::from_json(&doc.project().to_json()).unwrap();
    assert_eq!(&back.info().rules, rules);

    // One undo step brings the page and the kind back.
    doc.undo().unwrap();
    assert!(doc.project().page(bom).is_some());
    assert!(doc.project().info().rules.wants_generated("bom"));
}

#[test]
fn change_sets_name_touched_pages() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let (_, changes) = doc
        .transact("move", |tx| tx.move_symbol(s.coil, at(80.0, 80.0)))
        .unwrap();
    assert_eq!(
        changes.modified.iter().copied().collect::<Vec<_>>(),
        vec![AnyId::Symbol(s.coil)]
    );
    assert_eq!(
        changes.pages.iter().copied().collect::<Vec<_>>(),
        vec![s.page2]
    );
    assert!(changes.touches(EntityKind::Symbol));
    assert!(!changes.touches(EntityKind::Wire));

    // Adding then removing inside one edit nets out to nothing visible.
    let (_, changes) = doc
        .transact("noop", |tx| {
            let d = tx.add_device(tag("-Q9"), "")?;
            tx.remove(d)
        })
        .unwrap();
    assert!(changes.added.is_empty() && changes.removed.is_empty());

    // Editing to the same value records nothing.
    let depth = doc.undo_depth();
    doc.transact("same", |tx| tx.set_tag(s.k1, tag("=A1-K1")))
        .unwrap();
    assert_eq!(doc.undo_depth(), depth);

    let undo = doc.undo().unwrap().unwrap();
    assert!(undo.removed.is_empty());
}

#[test]
fn dirty_tracking_follows_undo() {
    let mut doc = Document::default();
    assert!(!doc.is_dirty());
    doc.transact("a", |tx| tx.add_page("1")).unwrap();
    assert!(doc.is_dirty());
    doc.mark_saved();
    assert!(!doc.is_dirty());
    doc.transact("b", |tx| tx.add_page("2")).unwrap();
    assert!(doc.is_dirty());
    doc.undo().unwrap();
    assert!(!doc.is_dirty(), "back at the saved state");
    doc.undo().unwrap();
    assert!(doc.is_dirty());
    doc.transact("c", |tx| tx.add_page("3")).unwrap();
    doc.undo().unwrap();
    doc.redo().unwrap();
    assert!(doc.is_dirty(), "the saved state is no longer reachable");
}

#[test]
fn history_limit_drops_oldest_steps() {
    let mut doc = Document::default();
    doc.set_history_limit(3);
    for i in 0..5 {
        doc.transact("page", |tx| tx.add_page(i.to_string()))
            .unwrap();
    }
    assert_eq!(doc.undo_depth(), 3);
    while doc.undo().unwrap().is_some() {}
    assert_eq!(doc.project().pages().count(), 2);
}

/// Random edits, then undo everything: the project must come back exactly.
#[test]
fn random_edits_undo_to_the_start() {
    let mut rng = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move |n: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng % n
    };
    let mut doc = Document::default();
    build_starter(&mut doc);
    doc.clear_history();
    let start = state(doc.project());
    let mut snapshots = vec![start.clone()];
    for _ in 0..300 {
        let p = doc.project();
        let symbols: Vec<SymbolId> = p.symbols().map(|s| s.id).collect();
        let pages: Vec<PageId> = p.pages().map(|p| p.id).collect();
        let ids: Vec<AnyId> = p.records().map(|r| r.id()).collect();
        let result = doc.transact("random", |tx| match next(5) {
            0 if !pages.is_empty() => {
                let page = pages[next(pages.len() as u64) as usize];
                tx.place_symbol(
                    page,
                    "iec/contact_no",
                    at(next(400) as f64, next(280) as f64),
                    two_pins(),
                    SymbolRole::Unassigned,
                )
                .map(|_| ())
            }
            1 if symbols.len() >= 2 => {
                let a = symbols[next(symbols.len() as u64) as usize];
                let b = symbols[next(symbols.len() as u64) as usize];
                tx.connect(
                    Endpoint::pin(a, next(2) as u16),
                    Endpoint::pin(b, next(2) as u16),
                )
                .map(|_| ())
            }
            2 if !ids.is_empty() => tx.remove(ids[next(ids.len() as u64) as usize]),
            3 if !symbols.is_empty() => {
                let s = symbols[next(symbols.len() as u64) as usize];
                let rotation = Rotation::from_degrees(90 * next(4) as i32).unwrap();
                tx.update::<SymbolInstance>(s, |sym| sym.placement.rotation = rotation)
            }
            _ => tx.add_page(format!("{}", next(100))).map(|_| ()),
        });
        if result.is_ok() && doc.undo_depth() == snapshots.len() {
            snapshots.push(state(doc.project()));
        }
        // Every state must reload cleanly.
        Project::from_json(&doc.project().to_json()).unwrap();
    }
    // Walk back through every recorded state.
    while doc.can_undo() {
        doc.undo().unwrap();
        assert_eq!(state(doc.project()), snapshots[doc.undo_depth()]);
    }
    assert_eq!(state(doc.project()), start);
}
