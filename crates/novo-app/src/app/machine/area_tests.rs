//! Machine options on the drawing: the documents follow the current choice
//! (cut list, reports, generated pages, PDF, bench, 3D), the status bar says
//! which options are on, and `option`, `tie` and `untie` switch and tag.

use novo_core::{DeviceTag, Endpoint, Pin, Placement, Point, SymbolId, SymbolRole, Value};
use novo_workflow::options::{self, OptionDef};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// What the tests need to find again.
struct Ids {
    main: novo_core::PageId,
    k9: SymbolId,
    m1: SymbolId,
}

/// A machine with a cabinet `+CAB1`: page 1 has contactors K1 and K9 wired
/// together, page 2 (the Conveyor, only with the conveyor option) has K2
/// and the belt motor M1 wired together. The contactors carry a part with
/// a loss of 4 W.
fn machine(d: &mut Drive) -> Ids {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let ids = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Machine", |tx| {
            tx.add_structure(tag("+CAB1"), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "power_loss_w", Some(Value::Float(4.0)))?;
            let main = tx.add_page("1")?;
            let conv = tx.add_page("2")?;
            tx.update::<novo_core::Page>(conv, |p| p.title = "Conveyor".into())?;
            let pins = || vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)];
            let place = |tx: &mut novo_core::Tx<'_>, page, t: &str, y: f64, part| {
                let dev = tx.add_device(tag(t), "")?;
                if let Some(part) = part {
                    tx.assign_part(dev, part)?;
                }
                tx.place_symbol(
                    page,
                    "x",
                    Placement::at(Point::new(30.0, y)),
                    pins(),
                    SymbolRole::Device {
                        device: dev,
                        main: true,
                    },
                )
            };
            let k1 = place(tx, main, "=A1+CAB1-K1", 40.0, Some(part))?;
            let k9 = place(tx, main, "=A1+CAB1-K9", 80.0, Some(part))?;
            let k2 = place(tx, conv, "=A1+CAB1-K2", 40.0, Some(part))?;
            let m1 = place(tx, conv, "=A1+FIELD-M1", 80.0, None)?;
            tx.connect(Endpoint::pin(k1, 1), Endpoint::pin(k9, 0))?;
            tx.connect(Endpoint::pin(k2, 1), Endpoint::pin(m1, 0))?;
            options::define_option(tx, OptionDef::yes_no("conveyor", "Conveyor", false))?;
            options::define_option(tx, OptionDef::yes_no("fan", "Fan", false))?;
            options::set_condition(tx, conv, Some("opt.conveyor"))?;
            Ok(Ids { main, k9, m1 })
        })
        .unwrap()
        .0;
    d.app.show_page(ids.main);
    d.frame();
    ids
}

fn lines(path: &std::path::Path) -> usize {
    std::fs::read_to_string(path).unwrap().lines().count()
}

fn say(d: &Drive, text: &str) -> bool {
    d.app.messages.iter().any(|m| m.text.contains(text))
}

#[test]
fn the_cut_list_follows_the_switch_and_the_working_project_keeps_everything() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    let (wires, pages) = {
        let p = d.app.backend.document().unwrap().project();
        (p.wires().count(), p.pages().count())
    };

    let off = dir.path().join("off.csv");
    d.app.export_wire_cut_to(&off).unwrap();
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    d.frame();
    let on = dir.path().join("on.csv");
    d.app.export_wire_cut_to(&on).unwrap();
    assert!(
        lines(&on) > lines(&off),
        "the conveyor's wire is cut only with the conveyor: {} vs {}",
        lines(&on),
        lines(&off)
    );
    // Switching back loses nothing.
    d.app
        .run_command(&ctx, "project.option", Some("conveyor off"));
    d.frame();
    let p = d.app.backend.document().unwrap().project();
    assert_eq!((p.wires().count(), p.pages().count()), (wires, pages));
    let again = dir.path().join("again.csv");
    d.app.export_wire_cut_to(&again).unwrap();
    assert_eq!(lines(&again), lines(&off));
}

#[test]
fn a_switch_says_what_it_added_and_a_wrong_name_says_what_exists() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    assert!(
        say(&d, "Conveyor on: adds 1 page and 2 devices"),
        "{:?}",
        d.app.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
    );
    // One undo step.
    let depth = d.app.document().unwrap().undo_depth();
    d.app.run_command(&ctx, "project.option", Some("fan"));
    assert_eq!(d.app.document().unwrap().undo_depth(), depth + 1);
    let now = options::current(d.app.backend.document().unwrap().project());
    assert_eq!(
        now["fan"],
        Value::Bool(true),
        "no value flips a yes/no option"
    );
    d.app.run_command(&ctx, "project.option", Some("moat on"));
    assert!(say(
        &d,
        "No option 'moat on'. This project has: conveyor, fan"
    ));
    d.app
        .run_command(&ctx, "project.option", Some("conveyor maybe"));
    assert!(say(&d, "say on or off"));
}

#[test]
fn the_status_bar_chip_names_the_choice_and_counts_what_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let before = d.app.machine_info();
    assert!(before.is_none(), "no chip without options");
    machine(&mut d);
    let info = d.app.machine_info().unwrap();
    assert_eq!(info.summary, "no Conveyor, no Fan");
    assert_eq!((info.off.pages, info.off.devices), (1, 2));
    assert!(info.left_out().contains("1 page, 2 devices"));
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    let info = d.app.machine_info().unwrap();
    assert_eq!(info.summary, "Conveyor, no Fan");
    assert!(info.off.nothing(), "{info:?}");
    // The chip is drawn in every workspace: a frame in Reports does not panic and keeps it.
    d.app.show_report("wires");
    d.frame();
    assert!(d.app.machine_info().is_some());
}

#[test]
fn reports_and_pages_follow_the_choice_and_say_which_machine() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    let wires = |d: &mut Drive| {
        let (reports, project) = d.app.machine_reports().unwrap();
        let out = reports
            .live(&project)
            .get(&project, "wires")
            .unwrap()
            .clone();
        (
            novo_reports::headline_count("wires", &out).0,
            project.info().name.clone(),
        )
    };
    let (off, off_name) = wires(&mut d);
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    let (on, on_name) = wires(&mut d);
    assert_eq!(on, off + 1);
    assert!(off_name.ends_with("[no Conveyor, no Fan]"), "{off_name}");
    assert!(on_name.ends_with("[Conveyor, no Fan]"), "{on_name}");
    // The title the documents print carries the choice too.
    assert!(
        d.app
            .machine_title()
            .unwrap()
            .ends_with("[Conveyor, no Fan]")
    );
}

#[test]
fn the_pdf_of_the_project_is_the_machine_of_the_choice() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    let pages = |p: &std::path::Path| {
        let bytes = std::fs::read(p).unwrap();
        bytes.windows(11).filter(|w| w == b"/Type /Page").count()
    };
    let off = dir.path().join("off.pdf");
    assert!(d.app.export_pdf_to(&off).is_some());
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    let on = dir.path().join("on.pdf");
    assert!(d.app.export_pdf_to(&on).is_some());
    assert!(
        pages(&on) > pages(&off),
        "{} vs {}",
        pages(&on),
        pages(&off)
    );
}

#[test]
fn tying_a_device_or_a_wire_to_an_option_from_the_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    // K9 on page 1 is tied to the fan: it is a contactor of the fan.
    d.select(ids.k9);
    d.app.run_command(&ctx, "project.tie", Some("fan"));
    let device = {
        let p = d.app.backend.document().unwrap().project();
        let dev = p
            .devices()
            .find(|x| x.tag.to_string().ends_with("-K9"))
            .unwrap()
            .id;
        assert_eq!(options::describe_condition(p, dev).as_deref(), Some("Fan"));
        dev
    };
    assert!(say(&d, "-K9 now appear only with: Fan"));
    let machine_has_k9 = |d: &Drive| d.app.machine().unwrap().device(device).is_some();
    assert!(!machine_has_k9(&d), "the fan is off");
    d.app.run_command(&ctx, "project.option", Some("fan on"));
    assert!(machine_has_k9(&d));
    d.select(ids.k9);
    d.app.run_command(&ctx, "project.untie", None);
    d.app.run_command(&ctx, "project.option", Some("fan off"));
    assert!(machine_has_k9(&d), "untied, it always appears");
    // With nothing selected, tie warns and ties nothing (it used to tie the page).
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    d.frame();
    let tied_before = d
        .app
        .messages
        .iter()
        .filter(|m| m.text.contains("now appear only with"))
        .count();
    d.app.run_command(&ctx, "project.tie", Some("fan"));
    assert!(say(&d, "Nothing is selected, so nothing was tied"));
    let tied_after = d
        .app
        .messages
        .iter()
        .filter(|m| m.text.contains("now appear only with"))
        .count();
    assert_eq!(tied_before, tied_after, "no page was tied");
    // A choice that is not an option is explained.
    d.select(ids.m1);
    d.app.run_command(&ctx, "project.tie", Some("moat"));
    assert!(say(&d, "No option 'moat'"));
}

#[test]
fn the_cabinet_heat_of_a_choice_is_the_sum_of_the_device_losses() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    machine(&mut d);
    let project = d.app.backend.document().unwrap().project().clone();
    let off = options::current(&project);
    let mut on = off.clone();
    on.insert("conveyor".into(), Value::Bool(true));
    let heat_off = crate::app::variants::cabinet_heat(&project, &off).unwrap();
    let heat_on = crate::app::variants::cabinet_heat(&project, &on).unwrap();
    assert_eq!(heat_off.watts, 8.0, "K1 and K9, 4 W each");
    assert_eq!(heat_on.watts, 12.0, "the conveyor adds K2");
    assert_eq!(heat_on.without_figure, 0);
}

// ----- the QA fixture ------------------------------------------------------

/// The committed project the QA scenario opens: the example motor starter
/// plus a cooling-fan page (breaker and fan motor, only with the Cooling fan
/// option) and a 480 V control transformer on page 1 (only with Supply 480V).
fn fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/machine-options.novo")
}

fn build_fixture(doc: &mut novo_core::Document) {
    crate::app::example::build_example_with(doc, |tx| {
        let pins = |list: &[(&str, f64, f64)]| -> Vec<Pin> {
            list.iter().map(|&(n, x, y)| Pin::new(n, x, y)).collect()
        };
        let part_of = |tx: &novo_core::Tx<'_>, order: &str| {
            tx.project()
                .parts()
                .find(|p| p.order_number == order)
                .map(|p| p.id)
        };
        let breaker = part_of(tx, "5SY6106-7");
        let contactor = part_of(tx, "3RT2016-1AP01");
        let fan = tx.add_page("3")?;
        tx.update::<novo_core::Page>(fan, |p| {
            p.title = "Cooling fan".into();
            p.structure = tag("=A1+CAB");
        })?;
        let q9 = tx.add_device(tag("=A1+CAB-Q9"), "Fan breaker")?;
        let m9 = tx.add_device(tag("=A1+CAB-M9"), "Cabinet fan")?;
        if let Some(part) = breaker {
            tx.assign_part(q9, part)?;
        }
        let at = |x, y| Placement::at(Point::new(x, y));
        let three = || {
            pins(&[
                ("1", 0.0, 0.0),
                ("2", 0.0, 16.0),
                ("3", 8.0, 0.0),
                ("4", 8.0, 16.0),
                ("5", 16.0, 0.0),
                ("6", 16.0, 16.0),
            ])
        };
        let q = tx.place_symbol(
            fan,
            "iec/protection/fuse_3p",
            at(40.0, 40.0),
            three(),
            SymbolRole::Device {
                device: q9,
                main: true,
            },
        )?;
        let m = tx.place_symbol(
            fan,
            "iec/motors/motor_3ph",
            at(40.0, 90.0),
            pins(&[
                ("U1", 0.0, 0.0),
                ("V1", 8.0, 0.0),
                ("W1", 16.0, 0.0),
                ("PE", 24.0, 0.0),
            ]),
            SymbolRole::Device {
                device: m9,
                main: true,
            },
        )?;
        for (from, to) in [(1, 0), (3, 1), (5, 2)] {
            tx.connect(Endpoint::pin(q, from), Endpoint::pin(m, to))?;
        }
        novo_numbering::number_new_wires(tx)?;
        // A 480 V control transformer on the main circuit page.
        let page1 = tx
            .project()
            .pages_in_order()
            .first()
            .map(|p| p.id)
            .expect("the example has pages");
        let t9 = tx.add_device(tag("=A1+CAB-T9"), "Control transformer 480 V")?;
        if let Some(part) = contactor {
            tx.assign_part(t9, part)?;
        }
        tx.place_symbol(
            page1,
            "iec/contactors/main_3p",
            at(120.0, 72.0),
            three(),
            SymbolRole::Device {
                device: t9,
                main: true,
            },
        )?;
        options::define_option(tx, OptionDef::yes_no("fan", "Cooling fan", false))?;
        options::define_option(
            tx,
            OptionDef::choice("supply", "Supply", &["400V", "480V"], "400V"),
        )?;
        options::set_condition(tx, fan, Some("opt.fan"))?;
        options::set_condition(tx, t9, Some("opt.supply == '480V'"))?;
        options::save_variant(tx, "Standard", "")?;
        options::set_option(tx, "fan", Value::Bool(true))?;
        options::set_option(tx, "supply", Value::Text("480V".into()))?;
        options::save_variant(tx, "Export with fan", "")?;
        options::set_option(tx, "fan", Value::Bool(false))?;
        options::set_option(tx, "supply", Value::Text("400V".into()))
    })
    .unwrap();
}

/// Rewrites the fixture: `cargo test -p novo-app write_machine_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/machine-options.novo"]
fn write_machine_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Machine options (example)").unwrap();
    build_fixture(backend.document_mut().unwrap());
    let path = fixture_path();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

#[test]
fn the_committed_fixture_opens_with_its_options() {
    use crate::backend::ProjectBackend;
    let path = fixture_path();
    assert!(path.exists(), "run write_machine_fixture");
    // Open a copy: opening takes a lock and may write beside the file.
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("fixture.novo");
    std::fs::copy(&path, &copy).unwrap();
    let mut backend = crate::backend::StorageBackend::default();
    backend.open(&copy).unwrap();
    let project = backend.document().unwrap().project();
    let defs = options::options(project);
    assert_eq!(
        defs.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        ["fan", "supply"]
    );
    assert_eq!(options::variants(project).len(), 2);
    let standard = options::variant_assignment(project, "Standard").unwrap();
    let off = options::variant_project(project, &standard).unwrap();
    let export = options::variant_assignment(project, "Export with fan").unwrap();
    let on = options::variant_project(project, &export).unwrap();
    assert_eq!(on.pages().count(), off.pages().count() + 1);
    assert_eq!(on.devices().count(), off.devices().count() + 3);
    assert!(options::lint(project).is_empty());
}

fn page_of(d: &Drive, name: &str) -> novo_core::PageId {
    d.app
        .backend
        .document()
        .unwrap()
        .project()
        .pages()
        .find(|p| p.name == name)
        .unwrap()
        .id
}

#[test]
fn what_the_choice_leaves_out_is_ghosted_on_its_page_and_only_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let conveyor = page_of(&d, "2");
    let kinds = |d: &Drive, page| d.app.left_out_marks(page);
    // Conveyor off: its two symbols and the straight wire between them.
    let marks = kinds(&d, conveyor);
    assert_eq!(marks.len(), 3, "{marks:?}");
    use novo_canvas::MarkKind::{LeftOut, LeftOutPath};
    assert_eq!(marks.iter().filter(|m| m.kind == LeftOut).count(), 2);
    assert_eq!(
        marks.iter().filter(|m| m.kind == LeftOutPath).count(),
        1,
        "a wire is veiled along its strokes"
    );
    assert!(
        marks
            .iter()
            .all(|m| m.text == "Left out: only with Conveyor"),
        "{marks:?}"
    );
    // The main page is untouched.
    assert!(kinds(&d, ids.main).is_empty());
    // Conveyor on: nothing is ghosted.
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    d.frame();
    assert!(kinds(&d, conveyor).is_empty());
    // A device tied to a different option names that option.
    d.app
        .run_command(&ctx, "project.option", Some("conveyor off"));
    let k9 = {
        let p = d.app.backend.document().unwrap().project();
        match &p.symbol(ids.k9).unwrap().role {
            SymbolRole::Device { device, .. } => *device,
            _ => unreachable!(),
        }
    };
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Tie K9", |tx| {
            options::set_condition(tx, k9, Some("opt.fan"))
        })
        .unwrap();
    d.frame();
    let marks = kinds(&d, ids.main);
    assert_eq!(marks.len(), 2, "K9's symbol and the wire to it: {marks:?}");
    assert!(marks.iter().all(|m| m.text == "Left out: only with Fan"));
}

#[test]
fn the_lists_say_which_option_a_row_needs_and_stay_plain_without_options() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let k9 = {
        let p = d.app.backend.document().unwrap().project();
        match &p.symbol(ids.k9).unwrap().role {
            SymbolRole::Device { device, .. } => *device,
            _ => unreachable!(),
        }
    };
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Tie K9", |tx| {
            options::set_condition(tx, k9, Some("opt.fan"))
        })
        .unwrap();
    d.app.run_command(&ctx, "project.option", Some("fan on"));
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    d.frame();
    let output = d.app.report_output("devices").unwrap();
    let section = &output.sections[0];
    let option = section.column("option").expect("an Option column");
    let tag = section.column("tag").unwrap();
    let text = |row: &novo_reports::Row, c: usize| row.cells[c].to_string();
    let by_tag = |t: &str| {
        section
            .rows
            .iter()
            .find(|r| text(r, tag).ends_with(t))
            .unwrap_or_else(|| panic!("{t} in {:?}", section.text_rows()))
    };
    assert_eq!(text(by_tag("-K9"), option), "Fan");
    assert_eq!(text(by_tag("-K2"), option), "Conveyor");
    assert_eq!(text(by_tag("-K1"), option), "");
    // The wire list names the option of the device at its end.
    let wires = d.app.report_output("wires").unwrap();
    let section = &wires.sections[0];
    let option = section.column("option").expect("an Option column");
    let said: Vec<String> = section
        .rows
        .iter()
        .map(|r| r.cells[option].to_string())
        .collect();
    assert!(said.iter().any(|t| t == "Fan"), "{said:?}");
    assert!(said.iter().any(|t| t == "Conveyor"), "{said:?}");
}

#[test]
fn a_project_without_options_prints_no_option_column() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Drop options", |tx| {
            options::remove_option(tx, "conveyor")?;
            options::remove_option(tx, "fan")
        })
        .unwrap();
    d.frame();
    let _ = ctx;
    let output = d.app.report_output("devices").unwrap();
    assert!(output.sections.iter().all(|s| s.column("option").is_none()));
}

fn device_of_symbol(d: &Drive, s: SymbolId) -> novo_core::DeviceId {
    let p = d.app.backend.document().unwrap().project();
    match &p.symbol(s).unwrap().role {
        SymbolRole::Device { device, .. } => *device,
        _ => unreachable!(),
    }
}

#[test]
fn the_plate_veils_the_spot_of_a_left_out_device_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let k9 = device_of_symbol(&d, ids.k9);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Tie K9", |tx| {
            options::set_condition(tx, k9, Some("opt.fan"))
        })
        .unwrap();
    d.frame();
    let mut layout = novo_layout::state::CabinetLayout::new(novo_layout::Plate {
        width: 600.0,
        height: 800.0,
        margin: 10.0,
    });
    let on_plate = |id: u64, x: f64| novo_layout::Placement {
        id,
        x,
        y: 100.0,
        rotated: false,
        size: novo_layout::Size {
            width: 40.0,
            height: 60.0,
            guessed: false,
        },
        clearance: None,
        margins: Default::default(),
        rail: None,
    };
    layout.placements = vec![on_plate(k9.raw(), 50.0), on_plate(1, 200.0)];
    let project = d.app.backend.document().unwrap().project();
    let veiled = super::left_out_boxes(project, &d.app.machine_inactive(), &layout);
    assert_eq!(veiled.len(), 1, "{veiled:?}");
    assert_eq!(veiled[0].footprint.0, 50.0);
    assert_eq!(veiled[0].text, "Left out: only with Fan");
    // With the fan on nothing is veiled.
    d.app.run_command(&ctx, "project.option", Some("fan on"));
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    assert!(super::left_out_boxes(project, &d.app.machine_inactive(), &layout).is_empty());
}

#[test]
fn the_commissioning_report_lists_only_what_the_choice_includes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    d.app.run_command(&ctx, "view.commissioning", None);
    d.frame();
    let write = |d: &mut Drive, name: &str| {
        let path = dir.path().join(name);
        d.app
            .write_commissioning_report(novo_pdf::ReportFileFormat::Csv(Default::default()), &path)
            .expect("written");
        std::fs::read_to_string(path).unwrap()
    };
    let off = write(&mut d, "off.csv");
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    d.frame();
    let on = write(&mut d, "on.csv");
    assert!(
        !off.contains("-M1"),
        "the conveyor motor is left out: {off}"
    );
    assert!(on.contains("-M1"), "{on}");
    assert!(
        on.contains("[Conveyor"),
        "the choice names the report: {on}"
    );
}

#[test]
fn the_ghost_switch_hides_the_veil_and_the_header_names_what_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let conveyor = page_of(&d, "2");
    d.app.show_page(conveyor);
    d.frame();
    let marks = |d: &mut Drive| {
        d.app.update_marks();
        d.app
            .canvas
            .schematic()
            .map(|v| {
                v.canvas
                    .marks
                    .list
                    .iter()
                    .filter(|m| {
                        matches!(
                            m.kind,
                            novo_canvas::MarkKind::LeftOut | novo_canvas::MarkKind::LeftOutPath
                        )
                    })
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(marks(&mut d), 3);
    d.app.run_command(&ctx, "view.left_out", None);
    assert_eq!(marks(&mut d), 0, "the switch hides the veil");
    d.app.run_command(&ctx, "view.left_out", None);
    assert_eq!(marks(&mut d), 3);
    let names = d.app.left_out_names();
    assert!(names.contains("Page 2 Conveyor"), "{names}");
    assert!(names.contains("-K2") && names.contains("-M1"), "{names}");
    assert!(!names.contains("-K1"), "{names}");
    let _ = ids;
}

#[test]
fn commissioning_counts_follow_a_switch_of_option_without_any_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    machine(&mut d);
    d.app.run_command(&ctx, "view.commissioning", None);
    d.frame();
    let total = |d: &mut Drive| d.app.commissioning_progress().unwrap().total;
    let off = total(&mut d);
    d.app
        .run_command(&ctx, "project.option", Some("conveyor on"));
    d.frame();
    let on = total(&mut d);
    assert!(on > off, "the conveyor adds checks: {on} vs {off}");
    d.app
        .run_command(&ctx, "project.option", Some("conveyor off"));
    d.frame();
    assert_eq!(total(&mut d), off, "and takes them away again");
}

#[test]
fn every_way_a_list_leaves_the_program_carries_the_option_column() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let k9 = device_of_symbol(&d, ids.k9);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Tie K9", |tx| {
            options::set_condition(tx, k9, Some("opt.fan"))
        })
        .unwrap();
    d.app.run_command(&ctx, "project.option", Some("fan on"));
    d.frame();
    d.app.add_report_page("devices");
    d.app.add_report_page("wires");
    d.frame();
    // The outputs every export reads (Export all, PDF, generated pages).
    let (reports, project) = d.app.machine_reports().unwrap();
    let all: Vec<_> = reports
        .live(&project)
        .all(&project)
        .into_iter()
        .cloned()
        .collect();
    let devices = all.iter().find(|o| o.report == "devices").unwrap();
    assert!(
        devices.sections[0].column("option").is_some(),
        "{:?}",
        devices.sections[0].columns
    );
    // The sheet drawn for a generated page (what the PDF prints) has it.
    let page = project
        .pages()
        .find(|p| {
            matches!(&p.kind, novo_core::PageKind::Generated { generator } if generator == "devices")
        })
        .map(|p| p.id);
    let live = reports.live(&project);
    let sheets = page
        .map(|p| live.sheets_of_page(&project, p))
        .unwrap_or_default();
    let sheet = sheets.first().expect("a generated device list page");
    let layout = live.layout_sheet(&project, sheet).unwrap();
    assert!(format!("{layout:?}").contains("Option"));
    // The wire list sheet keeps every column header whole beside the new
    // column (a header wider than its cell is cut off on the sheet and PDF).
    let wires = project
        .pages()
        .find(|p| {
            matches!(&p.kind, novo_core::PageKind::Generated { generator } if generator == "wires")
        })
        .map(|p| p.id)
        .expect("a generated wire list page");
    let live = reports.live(&project);
    let sheet = live.sheets_of_page(&project, wires).remove(0);
    let layout = live.layout_sheet(&project, &sheet).unwrap();
    let headers: Vec<_> = layout.texts.iter().filter(|t| t.bold).collect();
    assert!(
        headers.iter().any(|t| t.text == "Route length mm"),
        "{headers:?}"
    );
    for t in headers
        .iter()
        .filter(|t| t.y < 60.0 && t.text.chars().count() < 20)
    {
        let needed = t.text.chars().count() as f64 * t.text_mm * 0.72;
        assert!(
            t.width + 1e-6 >= needed,
            "{} is cut off: {} < {needed}",
            t.text,
            t.width
        );
    }
}

#[test]
fn a_generated_page_does_not_get_the_empty_page_hint() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.empty_page_hint().is_some());
    let _ = machine(&mut d);
    d.app.add_report_page("devices");
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let page = project
        .pages()
        .find(|p| matches!(p.kind, novo_core::PageKind::Generated { .. }))
        .unwrap()
        .id;
    assert!(
        crate::app::tips::page_hint(&d.app.settings, &d.app.wb.keymap, project, page).is_none()
    );
}

/// The Option column is cached with the report, so an edit it reads must
/// drop the cached output: this fills the cache first, then edits, and
/// reads the same `LiveReports` again each time.
#[test]
fn the_option_column_follows_edits_after_the_cache_is_filled() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    let ids = machine(&mut d);
    let k9 = device_of_symbol(&d, ids.k9);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Tie K9", |tx| {
            options::set_condition(tx, k9, Some("opt.fan"))
        })
        .unwrap();
    d.app.run_command(&ctx, "project.option", Some("fan on"));
    d.frame();
    let column = |d: &mut Drive| -> Option<Vec<String>> {
        let project = d.app.backend.document().unwrap().project().clone();
        let out = d
            .app
            .wb
            .reports
            .live(&project)
            .get(&project, "devices")?
            .clone();
        let section = &out.sections[0];
        let at = section.column("option")?;
        Some(
            section
                .rows
                .iter()
                .map(|r| r.cells.get(at).map(ToString::to_string).unwrap_or_default())
                .collect(),
        )
    };
    let edit = |d: &mut Drive,
                label: &str,
                f: &dyn Fn(&mut novo_core::Tx<'_>) -> novo_core::Result<()>| {
        let doc = d.app.backend.document_mut().unwrap();
        let ((), changes) = doc.transact(label, |tx| f(tx)).unwrap();
        d.app.changed_outside_canvas(&changes);
    };
    let first = column(&mut d).expect("the column exists");
    assert!(first.iter().any(|t| t.contains("Fan")), "{first:?}");
    // (a) renaming an option's label
    edit(&mut d, "Rename", &|tx| {
        options::define_option(tx, OptionDef::yes_no("fan", "Cooling", false))
    });
    let renamed = column(&mut d).unwrap();
    assert!(renamed.iter().any(|t| t.contains("Cooling")), "{renamed:?}");
    assert!(!renamed.iter().any(|t| t.contains("Fan")), "{renamed:?}");
    // (b) a condition on a page
    let page = ids.main;
    let before = column(&mut d).unwrap();
    edit(&mut d, "Tie page", &|tx| {
        options::set_condition(tx, page, Some("opt.fan"))
    });
    let tied = column(&mut d).unwrap();
    assert_ne!(before, tied, "tying a page changes the column");
    // (c) removing the options
    edit(&mut d, "Remove", &|tx| {
        options::remove_option(tx, "conveyor")?;
        options::remove_option(tx, "fan")
    });
    assert!(column(&mut d).is_none(), "no options, no column");
}

#[test]
fn a_routed_wire_of_a_left_out_page_is_ghosted_too() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let _ = machine(&mut d);
    let conveyor = page_of(&d, "2");
    let wire = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .wires()
        .find(|w| w.page == conveyor)
        .unwrap()
        .id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Route", |tx| {
            tx.update::<novo_core::Wire>(wire, |w| {
                w.route = vec![novo_core::Point::new(50.0, 50.0)];
            })
        })
        .unwrap();
    let marks = d.app.left_out_marks(conveyor);
    assert_eq!(
        marks
            .iter()
            .filter(|m| m.kind == novo_canvas::MarkKind::LeftOutPath)
            .count(),
        1,
        "{marks:?}"
    );
}
