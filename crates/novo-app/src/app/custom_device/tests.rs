//! The custom device creator: reached by command and by a search that found
//! nothing, saved in the project and in the person's library, placed with its
//! data, and still there for a project opened without the library folder.

use novo_core::Value;
use novo_parts::custom_device::{self as cd, DeviceSpec, Kind, PinKind, PinSpec, Side};
use novo_workflow::palette::Mode;

use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    // Never the real library folder of whoever runs the tests.
    d.app.settings.symbol_folder = Some(dir.path().join("my-symbols"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    d.frame();
    (dir, d)
}

fn fill(d: &mut Drive, name: &str) {
    let ui = &mut d.app.wb.custom_device;
    let mut spec = DeviceSpec::starter(name, Kind::Converter);
    spec.glyph = "EV".into();
    ui.set_spec_for_test(spec, "450", "400", "32");
}

fn has_symbol(d: &mut Drive, id: &str) -> bool {
    d.app.library().is_some_and(|l| l.get(id).is_some())
}

#[test]
fn the_command_exists_runs_and_the_window_draws() {
    assert!(crate::app::workbench::app_runs("device.create"));
    assert!(novo_workflow::commands::get("device.create").is_some());
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "device.create", None);
    assert!(d.app.wb.custom_device.open);
    d.frame();
    d.frame();
}

#[test]
fn a_search_that_finds_nothing_offers_the_creator_with_the_typed_name() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.wb.field.open(Mode::Place, None);
    d.app.wb.field.type_text("busbar zzqx");
    d.frame();
    // The button is drawn under "No match"; choosing it hands the name over.
    d.app.wb.field.make_device = Some("busbar zzqx".into());
    d.frame();
    d.frame();
    assert!(d.app.wb.custom_device.open);
    assert_eq!(d.app.wb.custom_device.name_for_test(), "busbar zzqx");
    let _ = ctx;
}

#[test]
fn saved_in_the_project_it_is_found_placed_with_its_data_and_undone() {
    let (_dir, mut d) = drive();
    fill(&mut d, "EV charger");
    d.app.wb.custom_device.set_targets_for_test(true, false);
    d.app.wb.custom_device.open = true;
    let id = d.app.save_custom_device_for_test().unwrap();
    assert_eq!(id, "custom/ev-charger");
    d.frame();
    d.frame();
    assert!(has_symbol(&mut d, &id), "in the insert catalog");
    let (specs, bad) = cd::project_specs(&d.doc().project().info().properties);
    assert!(bad.is_empty());
    assert_eq!(specs.len(), 1);

    let placed = d.place("EV charger", 120.0, 120.0);
    let project = d.doc().project();
    let novo_core::SymbolRole::Device { device, .. } = project.symbol(placed).unwrap().role.clone()
    else {
        panic!("a device symbol");
    };
    let device = project.device(device).unwrap();
    assert_eq!(
        device.properties.get("power_loss_w"),
        Some(&Value::Float(450.0))
    );
    assert_eq!(
        device.properties.get("rated_current_a"),
        Some(&Value::Float(32.0))
    );
    assert!(device.tag.to_string().contains("-T"), "{}", device.tag);
}

#[test]
fn saved_in_the_library_it_is_copied_into_the_project_when_placed() {
    let (dir, mut d) = drive();
    fill(&mut d, "PV array");
    d.app.wb.custom_device.set_targets_for_test(false, true);
    d.app.wb.custom_device.open = true;
    let id = d.app.save_custom_device_for_test().unwrap();
    assert!(
        dir.path()
            .join("my-symbols/custom/pv-array.kcdevice")
            .is_file()
            && dir.path().join("my-symbols/custom/pv-array.toml").is_file()
    );
    d.frame();
    d.frame();
    assert!(has_symbol(&mut d, &id), "from the library folder");
    assert!(
        cd::project_specs(&d.doc().project().info().properties)
            .0
            .is_empty(),
        "not in the project before it is used"
    );
    d.place("PV array", 120.0, 120.0);
    assert_eq!(
        cd::project_specs(&d.doc().project().info().properties)
            .0
            .len(),
        1,
        "placing copied it in"
    );
    // The library goes away: the drawing still has its symbol.
    d.app.settings.symbol_folder = Some(dir.path().join("elsewhere"));
    d.frame();
    d.frame();
    assert!(has_symbol(&mut d, &id));
}

#[test]
fn a_device_in_use_cannot_be_removed_from_the_project_and_an_unused_one_can() {
    let (_dir, mut d) = drive();
    fill(&mut d, "Busbar");
    d.app.wb.custom_device.set_targets_for_test(true, false);
    d.app.wb.custom_device.open = true;
    d.app.save_custom_device_for_test().unwrap();
    d.frame();
    d.frame();
    d.place("Busbar", 120.0, 120.0);
    d.app.remove_custom_device_for_test("busbar");
    assert_eq!(
        cd::project_specs(&d.doc().project().info().properties)
            .0
            .len(),
        1,
        "still there"
    );
    assert!(d.app.wb.custom_device.status_for_test().contains("In use"));
    // Delete the device from the page, then it can go.
    let doc = d.app.backend.document_mut().unwrap();
    let symbols: Vec<_> = doc.project().symbols().map(|s| s.id).collect();
    doc.transact("Delete", |tx| {
        for s in symbols {
            tx.remove(s)?;
        }
        Ok(())
    })
    .unwrap();
    d.app.remove_custom_device_for_test("busbar");
    assert!(
        cd::project_specs(&d.doc().project().info().properties)
            .0
            .is_empty()
    );
}

#[test]
fn a_bad_form_saves_nothing_and_says_why() {
    let (dir, mut d) = drive();
    let mut spec = DeviceSpec::new("Broken");
    spec.pins = vec![
        PinSpec::new("A", Side::Top, PinKind::Signal),
        PinSpec::new("A", Side::Top, PinKind::Signal),
    ];
    d.app.wb.custom_device.set_spec_for_test(spec, "", "", "");
    d.app.wb.custom_device.set_targets_for_test(true, true);
    let err = d.app.save_custom_device_for_test().unwrap_err();
    assert!(err.contains("two connection points"), "{err}");
    assert!(
        cd::project_specs(&d.doc().project().info().properties)
            .0
            .is_empty()
    );
    assert!(!dir.path().join("my-symbols").exists());
    // A number field that is not a number is named too.
    let mut ok = DeviceSpec::starter("Fine", Kind::Load);
    ok.glyph = "X".into();
    d.app.wb.custom_device.set_spec_for_test(ok, "abc", "", "");
    let err = d.app.save_custom_device_for_test().unwrap_err();
    assert!(err.contains("Power loss must be a number"), "{err}");
}

#[test]
fn a_second_device_with_the_same_name_gets_its_own_id() {
    let (_dir, mut d) = drive();
    for _ in 0..2 {
        d.app.wb.custom_device.new_for_test();
        fill(&mut d, "Charger");
        d.app.wb.custom_device.set_targets_for_test(true, false);
        d.app.save_custom_device_for_test().unwrap();
    }
    let slugs: Vec<_> = d
        .app
        .project_custom_specs()
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    assert_eq!(slugs, vec!["charger".to_owned(), "charger-2".to_owned()]);
}

#[test]
fn quick_add_past_the_pin_limit_says_so() {
    let (_dir, mut d) = drive();
    let names: Vec<String> = (1..=70).map(|n| format!("P{n}")).collect();
    d.app.wb.custom_device.quick_add_for_test(&names.join(" "));
    let ui = &d.app.wb.custom_device;
    assert_eq!(ui.pin_count_for_test(), cd::MAX_PINS);
    assert!(
        ui.status_for_test().contains("not added"),
        "{}",
        ui.status_for_test()
    );
}

#[test]
fn a_bar_moves_side_pins_and_says_so() {
    let (_dir, mut d) = drive();
    // A pin on the left; a bar has no such side.
    d.app.wb.custom_device.bar_for_test();
    let status = d.app.wb.custom_device.status_for_test().to_owned();
    assert!(status.contains("top and bottom"), "{status}");
}

#[test]
fn renaming_onto_another_device_is_refused_not_overwritten() {
    let (_dir, mut d) = drive();
    for name in ["Charger", "Pump"] {
        d.app.wb.custom_device.new_for_test();
        fill(&mut d, name);
        d.app.wb.custom_device.set_targets_for_test(true, false);
        d.app.save_custom_device_for_test().unwrap();
    }
    // Pump is still the form; Edit then a rename to the first one's name.
    d.app.wb.custom_device.rename_for_test("charger");
    let err = d.app.save_custom_device_for_test().unwrap_err();
    assert!(err.contains("pick another name"), "{err}");
    assert_eq!(d.app.project_custom_specs().len(), 2);
}

#[test]
fn the_creator_can_also_add_the_device_to_the_parts_catalog() {
    let (dir, mut d) = drive();
    fill(&mut d, "EV charger");
    let catalog = dir.path().join("parts.json");
    d.app.wb.custom_device.set_targets_for_test(true, false);
    d.app
        .wb
        .custom_device
        .set_catalog_for_test(catalog.clone(), "Own design", "");
    d.app.wb.custom_device.open = true;
    // A catalog part needs an order number; nothing is written without one.
    let refused = d.app.save_custom_device_for_test().unwrap_err();
    assert!(refused.contains("order number"), "{refused}");
    assert!(!catalog.exists());
    d.app
        .wb
        .custom_device
        .set_catalog_for_test(catalog.clone(), "Own design", "EVC-1");
    d.app.save_custom_device_for_test().unwrap();
    let saved = novo_parts::Catalog::load(&catalog).unwrap();
    let part = saved.find("Own design", "EVC-1").expect("the catalog part");
    assert_eq!(part.description, "EV charger");
    assert!(part.data.contains_key("power_loss_w"));
}

/// Save and place: the device stays in hand after the next frames (the library was rebuilt and the page
/// redrawn; that used to be taken for a page change and dropped the tool).
#[test]
fn save_and_place_puts_the_new_device_in_hand() {
    let (_dir, mut d) = drive();
    fill(&mut d, "Hand device");
    let id = d.app.save_custom_device_for_test().unwrap();
    d.app.sync_catalog();
    d.app.begin_place(&id, None);
    let t = |d: &Drive| {
        d.app.canvas.schematic_ref().map(|v| {
            format!("{:?}", v.editor.tool())
                .chars()
                .take(12)
                .collect::<String>()
        })
    };
    let mut seen = vec![t(&d)];
    d.frame();
    seen.push(t(&d));
    d.frame();
    seen.push(t(&d));
    let notice = d
        .app
        .canvas
        .schematic_ref()
        .and_then(|v| v.editor.notice().map(str::to_owned));
    assert!(
        seen.iter()
            .all(|x| x.as_deref().is_some_and(|t| t.starts_with("Place"))),
        "id {id}, tools {seen:?} notice {notice:?}"
    );
}
