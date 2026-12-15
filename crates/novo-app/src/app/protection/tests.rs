//! The Protection window: the command, what it reads from the project, and
//! that it draws.

use novo_checks::protection::sccr::Verdict;
use novo_core::{Device, Value};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let d = Drive::new(&dir.path().join("untitled"));
    (dir, d)
}

#[test]
fn protection_needs_a_project_and_opens_a_window() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    assert!(!d.app.is_enabled(Action::Protection));
    assert!(Action::from_id("view.protection").is_some());
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(d.app.is_enabled(Action::Protection));
    d.app.run(&ctx, Action::Protection);
    d.frame();
    assert!(d.app.protection.open);
    // The example's catalogue parts carry ratings, so there is something to plot.
    let (_, study) = d.app.protection.study.as_ref().expect("study read");
    assert!(!study.devices.is_empty());
}

#[test]
fn protection_reads_the_devices_and_draws_every_tab() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let ids: Vec<(String, novo_core::DeviceId)> = d
        .doc()
        .project()
        .devices()
        .map(|dev| (dev.tag.to_string(), dev.id))
        .collect();
    let find = |t: &str| ids.iter().find(|(tag, _)| tag == t).unwrap().1;
    let (f1, f2) = (find("=A1+CAB-F1"), find("=A1+CAB-F2"));
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Ratings", |tx| {
            for (device, rated) in [(f1, 25.0), (f2, 6.3)] {
                tx.update::<Device>(device, |dev| {
                    dev.properties
                        .insert("rated_current_a".into(), Value::Float(rated));
                    dev.properties
                        .insert("breaking_capacity_ka".into(), Value::Float(50.0));
                })?;
            }
            tx.set_info(|i| {
                i.properties
                    .insert("supply.short_circuit_ka".into(), Value::Float(10.0));
            })
        })
        .unwrap();
    d.app.run(&ctx, Action::Protection);
    d.frame();
    let (_, study) = d.app.protection.study.as_ref().expect("study");
    // -F1 and -F2 as set here, and -F3 from its catalogue rating.
    assert_eq!(study.devices.len(), 3);
    assert_eq!(d.app.protection.shown.len(), 3);
    let results = d.app.protection.results.as_ref().expect("analysed");
    assert_eq!(results.chain.pairs.len(), 2);
    // The map holds every pair of the chains, the starters their rows.
    assert!(results.map.cells.len() >= results.chain.pairs.len());
    // Fuse holder default 10 kA, relay and breaker defaults 5 kA: below
    // the 10 kA available.
    assert_eq!(results.rating.verdict, Verdict::Insufficient);
    // Every tab draws without panicking.
    for tab in [super::Tab::Selectivity, super::Tab::Map, super::Tab::Rating] {
        d.app.protection.tab = tab;
        d.frame();
    }
    d.app.protection.tab = super::Tab::Curves;
    d.frame();
}

fn first_device(d: &Drive) -> novo_core::DeviceId {
    d.doc().project().devices().next().unwrap().id
}

fn supply_property(d: &Drive) -> Option<Value> {
    d.doc()
        .project()
        .info()
        .properties
        .get("supply.short_circuit_ka")
        .cloned()
}

#[test]
fn the_fault_current_typed_in_the_window_is_saved_with_the_project() {
    use super::Edit;
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    // The example states a 6 kA supply.
    assert_eq!(supply_property(&d), Some(Value::Float(6.0)));
    // The box is being dragged: the value is live but not yet saved.
    d.app.protection.set_supply_for_test(Some(12.5));
    assert_eq!(supply_property(&d), Some(Value::Float(6.0)));
    assert!(d.app.apply_protection_edit(Edit::Supply(Some(12.5))));
    assert_eq!(supply_property(&d), Some(Value::Float(12.5)));
    d.app.run(&ctx, Action::Protection);
    d.frame();
    let (_, study) = d.app.protection.study.as_ref().expect("study");
    assert_eq!(study.supply_ka, Some(12.5), "shown again from the project");
    // One undo step, and zero clears it.
    d.app.run(&ctx, Action::Undo);
    assert_eq!(supply_property(&d), Some(Value::Float(6.0)));
    assert!(d.app.apply_protection_edit(Edit::Supply(Some(8.0))));
    assert!(d.app.apply_protection_edit(Edit::Supply(None)));
    assert_eq!(supply_property(&d), None);
}

#[test]
fn limiter_credit_entries_are_checked_and_saved_on_the_device() {
    use super::{Edit, limiter_value};
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let dev = first_device(&d);
    let table = "10000:5000:5e4; 100000:20000:4e5".to_string();
    assert!(d.app.apply_protection_edit(Edit::Device(
        dev,
        novo_checks::protection::model::LET_THROUGH,
        table.clone()
    )));
    assert!(d.app.apply_protection_edit(Edit::Flag(
        dev,
        novo_checks::protection::model::CURRENT_LIMITING,
        true
    )));
    let props = &d.doc().project().device(dev).unwrap().properties;
    assert_eq!(props.get("let_through"), Some(&Value::Text(table)));
    assert_eq!(props.get("current_limiting"), Some(&Value::Bool(true)));
    // A bad table or number is refused and nothing is written.
    assert!(
        !d.app
            .apply_protection_edit(Edit::Device(dev, "let_through", "1000:800".into()))
    );
    assert!(limiter_value("withstand_i2t", "-3").is_err());
    assert!(limiter_value("withstand_i2t", "abc").is_err());
    assert_eq!(limiter_value("withstand_i2t", "").unwrap(), None);
    assert_eq!(
        limiter_value("withstand_peak_ka", "2,5").unwrap(),
        Some(Value::Float(2.5))
    );
    // The Panel rating tab draws the table.
    d.app.run(&ctx, Action::Protection);
    d.app.protection.tab = super::Tab::Rating;
    d.frame();
}

#[test]
fn the_curves_tab_draws_cable_and_motor_curves_behind_the_devices() {
    use novo_checks::protection::plot::CheckKind;
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let f1 = d
        .doc()
        .project()
        .devices()
        .find(|dev| dev.tag.to_string() == "=A1+CAB-F1")
        .unwrap()
        .id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Rating", |tx| {
            tx.update::<Device>(f1, |dev| {
                dev.properties
                    .insert("rated_current_a".into(), Value::Float(16.0));
            })
        })
        .unwrap();
    d.app.run(&ctx, Action::Protection);
    d.frame();
    let (_, study) = d.app.protection.study.as_ref().expect("study");
    let f1_index = study
        .devices
        .iter()
        .position(|x| x.id == f1)
        .expect("F1 read");
    let plot = &d.app.protection.results.as_ref().expect("analysed").plot;
    // The motor behind the fuse: its start is drawn and checked against it.
    assert_eq!(plot.motors.len(), 1, "{plot:?}");
    let motor = &plot.motors[0];
    assert!(motor.start_a > motor.rated_a);
    assert!(
        motor.ratio_assumed && motor.time_assumed,
        "typical values are marked"
    );
    assert!(motor.devices.contains(&f1_index));
    assert!(
        plot.checks
            .iter()
            .any(|c| c.device == f1_index && c.kind == CheckKind::MotorStart)
    );
    // The 1.5 mm2 run behind the fuse has a damage curve.
    let cable = plot
        .cables
        .iter()
        .find(|c| c.device == f1_index)
        .expect("cable curve");
    assert_eq!(cable.section_mm2, 1.5);
    assert!(
        plot.checks
            .iter()
            .any(|c| c.device == f1_index && c.kind == CheckKind::Cable)
    );
    // Drawn with the groups on and off, and with the fuse unticked.
    d.frame();
    d.app.protection.show_cables = false;
    d.app.protection.show_motors = false;
    d.frame();
    d.app.protection.show_cables = true;
    d.app.protection.show_motors = true;
    d.app.protection.shown.clear();
    d.frame();
}

#[test]
fn maker_data_on_the_parts_reaches_the_map_and_a_bad_entry_is_shown() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let find = |d: &Drive, t: &str| {
        d.doc()
            .project()
            .devices()
            .find(|dev| dev.tag.to_string() == t)
            .unwrap()
            .id
    };
    let (f1, f2) = (find(&d, "=A1+CAB-F1"), find(&d, "=A1+CAB-F2"));
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Maker data", |tx| {
            for (device, rated) in [(f1, 25.0), (f2, 6.3)] {
                tx.update::<Device>(device, |dev| {
                    dev.properties
                        .insert("rated_current_a".into(), Value::Float(rated));
                    dev.properties
                        .insert("breaking_capacity_ka".into(), Value::Float(50.0));
                })?;
            }
            tx.update::<Device>(f1, |dev| {
                dev.properties
                    .insert("type_designation".into(), Value::Text("FUSE-X".into()));
            })?;
            tx.update::<Device>(f2, |dev| {
                dev.properties.insert(
                    "selectivity_pairs".into(),
                    Value::Text("FUSE-X=T; broken".into()),
                );
            })
        })
        .unwrap();
    d.app.run(&ctx, Action::Protection);
    d.app.protection.tab = super::Tab::Map;
    d.frame();
    d.frame();
    let results = d.app.protection.results.as_ref().expect("analysed");
    assert!(
        results.map.cells.iter().any(|c| !c.is_estimate()),
        "the part's table decides the pair"
    );
    assert_eq!(d.app.protection.project_notes.len(), 1);
    assert!(
        d.app.protection.parts_rows == 0 || d.app.protection.project_notes[0].contains("broken")
    );
}

// ---------------------------------------------------------------------------------------------
// Claims of the ALU-307 lessons (`alu307-selectivity`, `alu307-backup`), read against the window.
// ---------------------------------------------------------------------------------------------

fn feeder_chain() -> (tempfile::TempDir, Drive) {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenFeederChainExample);
    d.frame();
    (dir, d)
}

fn pair_of<'a>(
    d: &'a Drive,
    up: &str,
    down: &str,
) -> (
    &'a novo_checks::protection::model::StudyPair,
    &'a novo_checks::protection::model::Study,
) {
    let (_, study) = d.app.protection.study.as_ref().expect("study");
    let results = d.app.protection.results.as_ref().expect("analysed");
    let pair = results
        .chain
        .pairs
        .iter()
        .find(|p| {
            study.devices[p.upstream].tag.ends_with(up)
                && study.devices[p.downstream].tag.ends_with(down)
        })
        .unwrap_or_else(|| panic!("no pair {up} -> {down}"));
    (pair, study)
}

#[test]
fn alu307_selectivity_quotes_the_ratings_and_the_limits_the_window_shows() {
    use novo_checks::protection::map::CellClass;
    use novo_checks::protection::selectivity::Verdict as Sel;
    let (_dir, mut d) = feeder_chain();
    let ctx = d.ctx.clone();
    // The lesson says: 63 A main breaker, 25 A distribution breaker, 10 kA supply.
    let rating = |tag_end: &str| {
        let p = d.doc().project();
        let dev = p
            .devices()
            .find(|dev| dev.tag.to_string().ends_with(tag_end))
            .unwrap_or_else(|| panic!("no device {tag_end}"));
        p.rated_current_a(dev.id)
    };
    assert_eq!(rating("-Q10"), Some(63.0));
    assert_eq!(rating("-Q11"), Some(25.0));
    assert_eq!(supply_property(&d), Some(Value::Float(10.0)));
    d.app.run(&ctx, Action::Protection);
    d.frame();
    // "Behind -Q10, -Q11 is selective only up to about 315 A; behind -Q11, -Q1 up to about 125 A."
    let (up_down, study) = pair_of(&d, "-Q10", "-Q11");
    assert_eq!(up_down.selectivity.verdict, Sel::Partial);
    assert_eq!(super::fmt_current(up_down.selectivity.limit_a), "315 A");
    let (down_motor, _) = pair_of(&d, "-Q11", "-Q1");
    assert_eq!(down_motor.selectivity.verdict, Sel::Partial);
    assert_eq!(super::fmt_current(down_motor.selectivity.limit_a), "125 A");
    assert_eq!(study.supply_ka, Some(10.0));
    // "All three pairs here are Gap", each shown as the limit "of" the current, as an estimate.
    let map = &d.app.protection.results.as_ref().unwrap().map;
    assert_eq!(map.cells.len(), 3);
    assert_eq!(map.count(CellClass::Gap), 3);
    let cell = map
        .cells
        .iter()
        .find(|c| study.devices[c.upstream].tag.ends_with("-Q10") && study.devices[c.downstream].tag.ends_with("-Q11"))
        .unwrap();
    let head = format!(
        "{} of {}",
        super::fmt_current(cell.selectivity.limit_a),
        super::fmt_current(cell.ik_ka.unwrap() * 1000.0)
    );
    assert_eq!(head, "315 A of 10.0 kA");
    assert!(cell.is_estimate(), "generic bands: the map says (estimate)");
    // The Selectivity, Map and Curves tabs draw.
    for tab in [super::Tab::Selectivity, super::Tab::Map, super::Tab::Curves] {
        d.app.protection.tab = tab;
        d.frame();
    }
}

#[test]
fn alu307_backup_quotes_the_breaking_capacities_and_the_finding_at_25_ka() {
    use super::Edit;
    use novo_checks::protection::selectivity::Backup;
    let (_dir, mut d) = feeder_chain();
    let ctx = d.ctx.clone();
    // "-Q10 can break 25 kA and -Q11 10 kA. The supply is 10 kA, so both are fine."
    d.app.run(&ctx, Action::Protection);
    d.frame();
    {
        let (_, study) = d.app.protection.study.as_ref().expect("study");
        let icu = |tag_end: &str| {
            study
                .devices
                .iter()
                .find(|x| x.tag.ends_with(tag_end))
                .map(|x| x.device.icu_a / 1000.0)
        };
        assert_eq!(icu("-Q10"), Some(25.0));
        assert_eq!(icu("-Q11"), Some(10.0));
    }
    {
        let (pair, _) = pair_of(&d, "-Q10", "-Q11");
        assert_eq!(pair.backup, Backup::NotNeeded);
    }
    // The learner raises the fault current at the supply to 25 kA.
    assert!(d.app.apply_protection_edit(Edit::Supply(Some(25.0))));
    d.frame();
    let (pair, study) = pair_of(&d, "-Q10", "-Q11");
    assert!(
        matches!(&pair.backup, Backup::NotCovered(why) if why.contains("add the maker's table")),
        "{:?}",
        pair.backup
    );
    assert_eq!(study.supply_ka, Some(25.0));
    let findings = &d.app.protection.results.as_ref().unwrap().chain.findings;
    assert!(
        findings.iter().any(|f| f.message.contains("-Q11 breaks 10 kA but the prospective short-circuit current at it is 25 kA")),
        "{findings:?}"
    );
    // Undo puts the 10 kA back.
    d.app.run(&ctx, Action::Undo);
    assert_eq!(supply_property(&d), Some(Value::Float(10.0)));
}
