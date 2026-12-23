//! Problem triangles on the schematic (lane T0b).

use crate::actions::Action;
use crate::app::flags::{draft, drafts, title};
use crate::app::gate1_tests::Drive;
use novo_canvas::MarkKind;
use novo_checks::{Problem, ProblemKind, Severity};
use novo_core::{AnyId, SymbolId};
use novo_flags::{Flag, Severity as Sev};

fn problem(kind: ProblemKind, severity: Severity, at: Vec<AnyId>, message: &str) -> Problem {
    Problem {
        detail: None,
        severity,
        ..Problem::new(kind, at, message.to_owned())
    }
}

#[test]
fn every_kind_has_a_title_that_fits_the_flag() {
    for kind in ProblemKind::ALL {
        let t = title(kind);
        assert!(!t.is_empty(), "{kind:?}");
        assert!(t.chars().count() <= 28, "{kind:?}: {t}");
    }
}

#[test]
fn errors_are_red_warnings_yellow_and_info_is_no_flag() {
    let at = vec![AnyId::Symbol(SymbolId(1))];
    let e = draft(&problem(
        ProblemKind::DuplicateTag,
        Severity::Error,
        at.clone(),
        "x",
    ))
    .unwrap();
    let w = draft(&problem(
        ProblemKind::UnconnectedPin,
        Severity::Warning,
        at.clone(),
        "x",
    ))
    .unwrap();
    assert_eq!(e.severity, Sev::Red);
    assert_eq!(w.severity, Sev::Yellow);
    assert!(draft(&problem(ProblemKind::SameShortTag, Severity::Info, at, "x")).is_none());
}

#[test]
fn missing_data_kinds_are_dashed() {
    let at = vec![AnyId::Symbol(SymbolId(1))];
    let d = draft(&problem(
        ProblemKind::DepthUnknown,
        Severity::Warning,
        at,
        "x",
    ))
    .unwrap();
    assert!(d.unchecked);
}

#[test]
fn a_flag_keeps_its_id_when_only_the_numbers_in_the_text_change() {
    let at = vec![AnyId::Symbol(SymbolId(7))];
    let a = problem(
        ProblemKind::VoltageDrop,
        Severity::Warning,
        at.clone(),
        "3.1 % drop",
    );
    let b = problem(
        ProblemKind::VoltageDrop,
        Severity::Warning,
        at,
        "3.4 % drop",
    );
    let (a, b) = (drafts(&[a]), drafts(&[b]));
    assert_eq!(
        Flag::from_draft(a[0].1.clone()).id,
        Flag::from_draft(b[0].1.clone()).id
    );
}

#[test]
fn a_problem_without_a_drawn_object_is_anchored_on_the_project() {
    let d = draft(&problem(
        ProblemKind::DuplicatePage,
        Severity::Warning,
        vec![],
        "x",
    ))
    .unwrap();
    assert_eq!(d.anchors, vec![novo_flags::Anchor::Project]);
}

#[test]
fn a_drawn_problem_gets_a_triangle_with_a_key_and_a_popover() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.app.current_page().expect("a page is shown");
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("A contact with free points", |tx| {
            tx.place_symbol(
                page,
                "iec/contacts/no",
                novo_core::Placement::at(novo_core::Point::new(40.0, 40.0)),
                vec![
                    novo_core::Pin::new("1", 0.0, 0.0),
                    novo_core::Pin::new("2", 0.0, 10.0),
                ],
                novo_core::SymbolRole::Unassigned,
            )?;
            Ok(())
        })
        .unwrap();
    d.frame();
    d.frame();
    // Unfinished work is quiet: free points warn only once asked for.
    let is_triangle = |m: &&novo_canvas::Mark| {
        matches!(
            m.kind,
            MarkKind::Warning | MarkKind::Error | MarkKind::Unchecked
        )
    };
    let marks = &d.app.canvas.schematic_ref().unwrap().canvas.marks.list;
    assert!(marks.iter().find(is_triangle).is_none());
    d.app.reveal_problems();
    d.frame();
    d.frame();
    let marks = &d.app.canvas.schematic_ref().unwrap().canvas.marks.list;
    let triangles: Vec<_> = marks
        .iter()
        .filter(|m| {
            matches!(
                m.kind,
                MarkKind::Warning | MarkKind::Error | MarkKind::Unchecked
            )
        })
        .collect();
    assert!(!triangles.is_empty(), "the free points are flagged");
    // On the symbol's corner, not on a pin.
    assert!(
        triangles
            .iter()
            .all(|m| matches!(m.target, novo_canvas::MarkTarget::Item(_)))
    );
    // The reason shows only in the popover: a mark carries no hover text.
    assert!(triangles.iter().all(|m| m.key != 0 && m.text.is_empty()));
    let id = novo_flags::FlagId(triangles[0].key);
    assert!(
        d.app.wb.flags.store.get(id).is_some(),
        "the key names a flag"
    );
    // The popover opens and closes on Esc without disturbing the frame.
    d.app.wb.flags.open = Some((id, eframe::egui::pos2(300.0, 300.0)));
    d.frame();
    assert!(d.app.wb.flags.open.is_some());
    d.key(eframe::egui::Key::Escape, eframe::egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.wb.flags.open.is_none());
}

// Lane T11: EMC, safety, calculation and standards findings.

#[test]
fn emc_safety_and_calc_findings_get_their_own_source_and_window() {
    use crate::app::flags::{caveat, home_of};
    use novo_flags::Source;
    let at = vec![AnyId::Device(novo_core::DeviceId(3))];
    let cases = [
        (ProblemKind::Emc, Source::Emc, "check.emc"),
        (
            ProblemKind::SafetyLevelNotMet,
            Source::Safety,
            "check.safety",
        ),
        (ProblemKind::SafetyBinding, Source::Safety, "check.safety"),
        (ProblemKind::CableRating, Source::Calc, "check.calculations"),
        (
            ProblemKind::ShortCircuit,
            Source::Calc,
            "check.calculations",
        ),
        (
            ProblemKind::Standard,
            Source::Issues(ProblemKind::Standard.key().into()),
            "check.standards",
        ),
    ];
    for (kind, source, command) in cases {
        let d = draft(&problem(kind, Severity::Warning, at.clone(), "x")).unwrap();
        assert_eq!(d.source, source, "{kind:?}");
        let flag = Flag::from_draft(d);
        assert_eq!(home_of(&flag).map(|h| h.0), Some(command), "{kind:?}");
        // Every one of them says it is a design aid, behind the "?".
        assert!(caveat(&flag).is_some(), "{kind:?}");
    }
    // Other checks have no extra window and no caveat.
    let d = draft(&problem(
        ProblemKind::DuplicateTag,
        Severity::Error,
        at,
        "x",
    ))
    .unwrap();
    let flag = Flag::from_draft(d);
    assert!(home_of(&flag).is_none() && caveat(&flag).is_none());
}

#[test]
fn an_emc_finding_offers_the_fix_preview_and_keeps_its_waiver_key() {
    let at = vec![AnyId::Wire(novo_core::WireId(4))];
    let mut p = problem(ProblemKind::Emc, Severity::Warning, at, "x");
    p.rule = Some("EMC-07");
    let d = draft(&p).unwrap();
    assert!(d.actions.contains(&novo_flags::Action::Fix(
        crate::app::flags::FIX_EMC_PREVIEW.into()
    )));
    assert_eq!(d.rule, "EMC-07");
    assert_eq!(d.waiver_key.as_deref(), Some(p.waiver_key().as_str()));
}

#[test]
fn the_engines_replace_only_their_own_flags() {
    use novo_flags::FlagStore;
    let at = vec![AnyId::Wire(novo_core::WireId(4))];
    let mut emc = problem(ProblemKind::Emc, Severity::Warning, at.clone(), "x");
    emc.rule = Some("EMC-01");
    let dup = problem(ProblemKind::DuplicateTag, Severity::Error, at, "y");
    let built = drafts(&[emc, dup]);
    let mut store = FlagStore::new();
    store.replace_source(
        &novo_flags::Source::Emc,
        built.iter().map(|(_, d)| d.clone()).collect(),
    );
    // Only the EMC draft is taken by the EMC engine.
    assert_eq!(store.list(false).len(), 1);
}

#[test]
fn every_emc_rule_has_a_short_title() {
    for rule in novo_emc::RULES {
        let t = crate::app::flags::emc_title(rule.id);
        assert!(t != "EMC finding", "{}", rule.id);
        assert!(t.chars().count() <= 28, "{}: {t}", rule.id);
    }
}

#[test]
fn an_open_wire_end_is_flagged_at_its_cap_not_on_the_wire() {
    use novo_core::{PageId, Point, WireId};
    let mut p = problem(
        ProblemKind::OpenWire,
        Severity::Warning,
        vec![AnyId::Wire(WireId(7))],
        "The wire has an open end at 10.0, 20.0 mm",
    );
    p.page = Some(PageId(3));
    p.mark_at = Some(Point::new(10.0, 20.0));
    let flag = draft(&p).unwrap();
    assert_eq!(
        flag.anchors,
        vec![novo_flags::Anchor::Page("3".into(), [10, 20])]
    );
}

#[test]
fn a_single_open_pin_is_flagged_at_the_pin_and_keeps_its_symbol() {
    use novo_core::{PageId, Point};
    let mut p = problem(
        ProblemKind::UnconnectedPin,
        Severity::Warning,
        vec![AnyId::Symbol(SymbolId(1))],
        "-F3: 2 not connected",
    );
    p.page = Some(PageId(3));
    p.mark_at = Some(Point::new(10.0, 20.0));
    let flag = draft(&p).unwrap();
    assert_eq!(
        flag.anchors,
        vec![
            novo_flags::Anchor::Symbol("1".into()),
            novo_flags::Anchor::Page("3".into(), [10, 20])
        ]
    );
}

#[test]
fn a_clicked_glyph_gives_each_flag_once_errors_first() {
    use crate::app::flags::group_of;
    let at = vec![AnyId::Symbol(SymbolId(1))];
    let mut store = novo_flags::FlagStore::new();
    let warning = store.set(
        draft(&problem(
            ProblemKind::UnconnectedPin,
            Severity::Warning,
            at.clone(),
            "A1 not connected",
        ))
        .unwrap(),
    );
    let error = store.set(
        draft(&problem(
            ProblemKind::DuplicateTag,
            Severity::Error,
            at,
            "-K1 is used by 2 devices",
        ))
        .unwrap(),
    );
    let gone = 999_999_999;
    // The warning first, twice (not adjacent), a key the store lacks.
    let keys = vec![warning.0, error.0, warning.0, gone];
    assert_eq!(group_of(keys, &store), vec![error, warning]);
    assert_eq!(Sev::Red.rank(), 0);
    assert!(Sev::Red.rank() < Sev::Yellow.rank());
    assert!(group_of(vec![gone], &store).is_empty());
}
