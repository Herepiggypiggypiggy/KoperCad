//! Bench output from the app: the three PDFs, the window and its drafts.

use novo_reports::{FerruleStandard, LabelSettings};

use crate::actions::Action;
use crate::app::bench::Tab;
use crate::app::gate1_tests::Drive;
use crate::app::route_all_tests::wired_cabinet;

fn app_with_wires() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    wired_cabinet(&mut d);
    let wires: Vec<_> = d.doc().project().wires().map(|w| w.id).collect();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Sizes", |tx| {
            for id in wires {
                tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = Some(1.5))?;
            }
            Ok(())
        })
        .unwrap();
    (dir, d)
}

fn is_pdf(path: &std::path::Path) -> bool {
    std::fs::read(path).is_ok_and(|b| b.starts_with(b"%PDF"))
}

#[test]
fn nothing_to_cut_writes_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    for name in ["cut.pdf", "ferrules.pdf", "labels.pdf"] {
        let path = dir.path().join(name);
        assert_eq!(d.app.export_bench_cut_to(&path), None);
        assert_eq!(d.app.export_ferrules_to(&path), None);
        assert_eq!(d.app.export_labels_to(&path), None);
        assert!(!path.exists());
    }
}

#[test]
fn the_three_bench_pdfs_are_written() {
    let (dir, mut d) = app_with_wires();
    let cut = dir.path().join("cut.pdf");
    let r = d.app.export_bench_cut_to(&cut);
    assert_eq!(r, Some(cut.clone()), "{:?}", d.app.messages().last());
    assert!(is_pdf(&cut));
    let ferrules = dir.path().join("ferrules.pdf");
    assert_eq!(d.app.export_ferrules_to(&ferrules), Some(ferrules.clone()));
    assert!(is_pdf(&ferrules));
    // The default labels are the wire flags: two for the one wire.
    let labels = dir.path().join("labels.pdf");
    assert_eq!(d.app.export_labels_to(&labels), Some(labels.clone()));
    assert!(is_pdf(&labels));
    let msg = d.app.messages().last().expect("a message").text.clone();
    assert!(msg.contains("2 labels on 1 sheet"), "{msg}");
}

#[test]
fn cut_piece_labels_print_one_per_wire_to_cut() {
    let (dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    d.app.wb.modes.bench.as_mut().unwrap().labels.kinds = vec!["cuts".into()];
    let labels = dir.path().join("cuts.pdf");
    assert_eq!(d.app.export_labels_to(&labels), Some(labels.clone()));
    // The one wire is cut once: one piece label, where flags are two.
    let msg = d.app.messages().last().unwrap().text.clone();
    assert!(msg.contains("1 label on 1 sheet"), "{msg}");
}

#[test]
fn the_commands_export_a_pdf_each() {
    let (_dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    for (id, part) in [
        ("export.bench_cut", "bench cut list"),
        ("export.ferrules", "ferrules"),
    ] {
        d.app.wb.exports.last = None;
        d.app.run_command(&ctx, id, None);
        d.frame();
        // A project with no file exports to Documents, which a test box may lack.
        let Some(path) = d.app.wb.exports.last.clone() else {
            let msg = d.app.messages().last().unwrap().text.clone();
            assert!(msg.contains("Documents folder"), "{id}: {msg}");
            continue;
        };
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.contains(part) && name.ends_with(".pdf"), "{name}");
        assert!(is_pdf(&path), "{id}");
        let _ = std::fs::remove_file(&path);
    }
}

#[test]
fn the_window_opens_on_the_saved_settings_and_renders_every_tab() {
    let (_dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    let standard = FerruleStandard {
        spare_percent: 25.0,
        ..FerruleStandard::default()
    };
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Standard", |tx| FerruleStandard::store(tx, &standard))
        .unwrap();
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    for tab in [Tab::CutList, Tab::Ferrules, Tab::Labels] {
        d.app.wb.modes.bench.as_mut().expect("open").tab = tab;
        d.frame();
        d.frame();
    }
    let state = d.app.wb.modes.bench.as_ref().expect("open");
    assert_eq!(state.standard, standard);
    assert_eq!(state.labels, LabelSettings::default());
}

#[test]
fn exports_use_the_drafts_in_the_window_and_the_project_otherwise() {
    let (dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    // An invalid draft blocks the ferrule table but not the cut list.
    d.app
        .wb
        .modes
        .bench
        .as_mut()
        .unwrap()
        .standard
        .sizes
        .clear();
    d.app
        .wb
        .modes
        .bench
        .as_mut()
        .unwrap()
        .standard
        .sizes
        .push(novo_reports::FerruleSize {
            mm2: 0.0,
            colour: String::new(),
            length_mm: 0.0,
            crimp: Default::default(),
            die: String::new(),
            total_mm: None,
        });
    let ferrules = dir.path().join("f.pdf");
    assert_eq!(d.app.export_ferrules_to(&ferrules), None);
    assert!(!ferrules.exists());
    // A draft with a custom tape stock prints one page per label.
    let state = d.app.wb.modes.bench.as_mut().unwrap();
    state.standard = FerruleStandard::default();
    state.labels.stock = novo_reports::stock_presets().pop().unwrap();
    let labels = dir.path().join("tape.pdf");
    assert_eq!(d.app.export_labels_to(&labels), Some(labels.clone()));
    let msg = d.app.messages().last().unwrap().text.clone();
    assert!(msg.contains("2 labels on 2 pieces of tape"), "{msg}");
    // Closing the window goes back to the project's settings.
    d.app.wb.modes.bench = None;
    let again = dir.path().join("sheet.pdf");
    d.app.export_labels_to(&again);
    let msg = d.app.messages().last().unwrap().text.clone();
    assert!(msg.contains("1 sheet"), "{msg}");
}

#[test]
fn the_brother_csv_has_one_file_per_chosen_kind() {
    let (dir, mut d) = app_with_wires();
    let files = d.app.export_labels_csv_in(dir.path(), "p");
    assert_eq!(files.len(), 1);
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert_eq!(text.lines().count(), 2, "one row per wire end");
    assert!(files[0].starts_with(dir.path()));
}

#[test]
fn the_brother_csv_goes_where_the_dialog_chose() {
    let (dir, mut d) = app_with_wires();
    let chosen = dir.path().join("chosen name.csv");
    let files = d.app.export_labels_csv_to(&chosen);
    assert_eq!(files, vec![chosen.clone()]);
    assert!(chosen.exists());
}

#[test]
fn a_cancelled_label_dialog_writes_nothing() {
    let (dir, mut d) = app_with_wires();
    let before = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(d.app.export_labels(), None);
    assert!(d.app.export_labels_csv().is_empty());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), before);
}

#[test]
fn an_invalid_draft_blocks_the_cut_list_and_the_machine_csv_follows_the_draft() {
    let (dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    let state = d.app.wb.modes.bench.as_mut().unwrap();
    state.standard.sizes[3].length_mm = 0.0;
    let cut = dir.path().join("cut.pdf");
    let csv = dir.path().join("cut.csv");
    assert_eq!(d.app.export_bench_cut_to(&cut), None);
    assert_eq!(d.app.export_machine_csv_to(&csv), None);
    assert!(!cut.exists() && !csv.exists());
    // A valid draft with a longer contact length shows in the CSV (strip 14).
    let state = d.app.wb.modes.bench.as_mut().unwrap();
    state.standard.sizes[3].length_mm = 14.0;
    assert_eq!(d.app.export_machine_csv_to(&csv), Some(csv.clone()));
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.contains("A1.5-14"), "{text}");
}

#[test]
fn the_cut_table_rows_carry_a_tilde_exactly_when_the_length_is_an_estimate() {
    let (_dir, d) = app_with_wires();
    let jobs = novo_reports::bench_jobs(d.doc().project());
    assert!(!jobs.is_empty());
    for job in &jobs {
        let cells = crate::app::bench::cut_row_texts(job);
        assert_eq!(
            cells[5].starts_with('~'),
            novo_reports::is_estimate(&job.basis),
            "{cells:?}"
        );
        assert_eq!(cells[1], "1.5");
        assert_eq!(cells[6], job.basis);
        assert!(cells.iter().all(|c| !c.is_empty()), "{cells:?}");
    }
}

#[test]
fn the_readiness_strip_names_what_is_missing_and_clears_when_fixed() {
    let (_dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    let jobs = |d: &Drive| {
        let p = d.doc().project();
        novo_reports::wire_cut_jobs_with(p, &FerruleStandard::of(p))
    };
    let gaps = crate::app::bench::readiness(&jobs(&d), false);
    assert!(gaps.iter().any(|g| g.text.starts_with("No mounting plate")));
    assert!(
        gaps.iter()
            .any(|g| g.fix_pair() == Some(("Number wires", "wires.number")))
    );
    d.app.run_command(&ctx, "wires.number", None);
    d.frame();
    let gaps = crate::app::bench::readiness(&jobs(&d), true);
    assert!(
        !gaps.iter().any(|g| g.text.contains("have no number")),
        "{gaps:?}"
    );
    assert!(!gaps.iter().any(|g| g.text.contains("no cross-section")));
}

#[test]
fn the_default_size_is_filled_in_for_unsized_wires_in_one_undo_step() {
    let (_dir, mut d) = app_with_wires();
    // `app_with_wires` sized every wire; clear them again.
    let ids: Vec<_> = d.doc().project().wires().map(|w| w.id).collect();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Clear", |tx| {
            for id in ids {
                tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = None)?;
            }
            Ok(())
        })
        .unwrap();
    let before = novo_reports::unset_wires(d.doc().project());
    assert!(!before.no_size.is_empty());
    d.app.fill_wire_defaults(&novo_reports::WireDefaults {
        size_mm2: Some(2.5),
        ..novo_reports::WireDefaults::default()
    });
    let after = novo_reports::unset_wires(d.doc().project());
    assert!(after.no_size.is_empty());
    let msg = d.app.messages().last().expect("a message").text.clone();
    assert!(msg.contains("Set the size of"), "{msg}");
    // One undo gives the unsized wires back.
    assert!(
        d.app
            .backend
            .document_mut()
            .unwrap()
            .undo()
            .unwrap()
            .is_some(),
        "one step to undo"
    );
    assert_eq!(
        novo_reports::unset_wires(d.doc().project()).no_size.len(),
        before.no_size.len()
    );
}

#[test]
fn the_blocking_line_carries_a_size_button_with_the_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let p = d.doc().project();
    let jobs = novo_reports::wire_cut_jobs_with(p, &FerruleStandard::of(p));
    let gaps = crate::app::bench::readiness(&jobs, true);
    let gap = gaps
        .iter()
        .find(|g| g.text.ends_with("no cross-section"))
        .expect("wires without a size");
    let (label, command) = gap.fix_pair().expect("a fix");
    assert!(
        label.starts_with("Size ") && label.ends_with(" wires"),
        "{label}"
    );
    assert_eq!(command, "wires.autopilot");
    assert!(gap.detail.is_some(), "the reasoning sits behind the ?");
    assert!(
        !gap.text.contains("Autopilot"),
        "no explanation on the line"
    );
}

#[test]
fn an_invalid_ferrule_standard_makes_the_packet_a_job_flag_not_a_toast() {
    let (dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    d.app.wb.modes.bench.as_mut().unwrap().standard.sizes[3].length_mm = 0.0;
    let shown = |d: &Drive| d.app.messages().iter().filter(|m| !m.dismissed).count();
    let before = shown(&d);
    assert!(
        d.app
            .export_bench_packet_to(&dir.path().join("p.pdf"), &[])
            .is_none()
    );
    let flags = d.app.job_flags();
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0].title, "Ferrule standard invalid");
    assert_eq!(shown(&d), before, "no toast");
}

#[test]
fn filling_in_sizes_says_the_same_number_as_the_size_button() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let p = d.doc().project();
    let jobs = novo_reports::wire_cut_jobs_with(p, &FerruleStandard::of(p));
    let gaps = crate::app::bench::readiness(&jobs, true);
    let gap = gaps
        .iter()
        .find(|g| g.text.ends_with("no cross-section"))
        .expect("wires without a size");
    let (label, _) = gap.fix_pair().expect("a fix");
    let button = label.trim_start_matches("Size ").to_owned();
    d.app.fill_wire_defaults(&novo_reports::WireDefaults {
        size_mm2: Some(2.5),
        ..novo_reports::WireDefaults::default()
    });
    let msg = d.app.messages().last().expect("a message").text.clone();
    assert_eq!(msg, format!("Set the size of {button}"));
}

/// R2B36-1/2, R2B37-7: the Bench output window holds wide tables, and docked beside a Learn card
/// it cut the columns off and squeezed the card. During a lesson it opens floating, even where
/// dialogs dock by default; without a lesson it docks as before.
#[test]
fn the_bench_window_floats_during_a_lesson_and_docks_otherwise() {
    let (_dir, mut d) = app_with_wires();
    let ctx = d.ctx.clone();
    crate::app::panel_dock::set_dialogs_dock_by_default(&ctx, true);
    d.app.run_command(&ctx, "view.bench", None);
    d.frame();
    d.frame();
    assert!(d.app.wb.modes.bench.is_some(), "the window is open");
    assert!(
        crate::app::panel_dock::slot_of(&ctx, "window:Bench output").is_some(),
        "without a lesson Bench output docks"
    );
}

/// R2B36-2: the cut table says what to strip at each end; the lesson says the printed list has a
/// tick box for each wire.
#[test]
fn the_cut_table_gives_both_strip_lengths_and_the_printed_list_ticks_each_wire() {
    let (_dir, d) = app_with_wires();
    let project = d.doc().project();
    let jobs = novo_reports::wire_cut_jobs_with(project, &FerruleStandard::default());
    assert!(!jobs.is_empty());

    let mut job = jobs[0].clone();
    job.end_a.strip_mm = Some(8.0);
    job.end_b.strip_mm = Some(12.5);
    assert_eq!(crate::app::bench::strip_text(&job), "8 / 12.5");
    job.end_b.strip_mm = None;
    assert_eq!(crate::app::bench::strip_text(&job), "8 / -");

    let report = novo_reports::BenchCut::build(project, &jobs);
    let tick = novo_reports::Cell::text(novo_reports::TICK_BOX);
    let ticked = report
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .filter(|r| !r.sources.is_empty() && r.cells.first() == Some(&tick))
        .count();
    assert_eq!(ticked, jobs.len(), "one tick box per wire to cut");
}
