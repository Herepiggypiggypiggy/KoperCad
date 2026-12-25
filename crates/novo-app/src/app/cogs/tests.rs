//! Cogs in the app: the command and window, assigning a cog to a device
//! (the project keeps a copy), and the live view running it on a drawn
//! safety relay with monitored start.

use novo_core::{
    DeviceId, DeviceTag, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
    Value,
};
use novo_sim::cog::{COG_KEY, Cog};

use super::{embedded, toml_key};
use crate::app::gate1_tests::Drive;

const TOML: &str = include_str!("../../../assets/cogs/pnoz-x3p.cog.toml");
const ST: &str = include_str!("../../../assets/cogs/pnoz-x3p.st");
const FILE: &str = "pnoz-x3p.cog.toml";

const PINS: [&str; 21] = [
    "A1", "A2", "S11", "S12", "S21", "S22", "S31", "S32", "S33", "S34", "Y30", "Y31", "Y32", "13",
    "14", "23", "24", "33", "34", "41", "42",
];

fn pin_of(name: &str) -> u16 {
    PINS.iter().position(|p| *p == name).unwrap() as u16
}

struct Plant {
    relay: DeviceId,
    relay_symbol: SymbolId,
    estop: SymbolId,
    start: SymbolId,
    lamp: SymbolId,
}

fn contact(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, y: f64) -> SymbolId {
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(100.0, y)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
            SymbolRole::Unassigned,
        )
        .unwrap();
    tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
        .unwrap();
    id
}

fn draw(d: &mut Drive) -> Plant {
    let doc = d.app.backend.document_mut().unwrap();
    let (plant, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("cog test")?;
            let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let relay = tx.add_device(DeviceTag::product("K1"), "")?;
            let pins = PINS
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, 0.0, i as f64 * 8.0))
                .collect();
            let k = tx.place_symbol(
                page,
                "t/safety_relay",
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device {
                    device: relay,
                    main: true,
                },
            )?;
            let groups = [("13", "14"), ("23", "24"), ("33", "34"), ("41", "42")]
                .iter()
                .map(|(a, b)| vec![pin_of(a), pin_of(b)])
                .collect();
            tx.update::<novo_core::SymbolInstance>(k, |s| s.pass_through = groups)?;
            let feed = |tx: &mut Tx<'_>, y, p| {
                tx.place_symbol(
                    page,
                    "t/feed",
                    Placement::at(Point::new(300.0, y)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential: p },
                )
            };
            let (f24, f0) = (feed(tx, 0.0, v24)?, feed(tx, 10.0, v0)?);
            let (p24, p0) = (Endpoint::pin(f24, 1), Endpoint::pin(f0, 1));
            let kp = |n: &str| Endpoint::pin(k, pin_of(n));
            for n in ["A1", "Y31", "13"] {
                tx.connect(p24, kp(n))?;
            }
            for n in ["A2", "Y30"] {
                tx.connect(p0, kp(n))?;
            }
            let estop = contact(tx, page, "t/contact/nc", 20.0);
            let start = contact(tx, page, "t/contact/no", 40.0);
            tx.connect(kp("S11"), Endpoint::pin(estop, 0))?;
            tx.connect(Endpoint::pin(estop, 1), kp("S12"))?;
            tx.connect(kp("S21"), kp("S22"))?;
            tx.connect(kp("S31"), kp("S32"))?;
            tx.connect(kp("S33"), Endpoint::pin(start, 0))?;
            tx.connect(Endpoint::pin(start, 1), kp("S34"))?;
            let lamp_device = tx.add_device(DeviceTag::product("H1"), "")?;
            let lamp = tx.place_symbol(
                page,
                "t/lamp",
                Placement::at(Point::new(200.0, 50.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Device {
                    device: lamp_device,
                    main: true,
                },
            )?;
            tx.connect(kp("14"), Endpoint::pin(lamp, 0))?;
            tx.connect(Endpoint::pin(lamp, 1), p0)?;
            Ok(Plant {
                relay,
                relay_symbol: k,
                estop,
                start,
                lamp,
            })
        })
        .unwrap();
    plant
}

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    d.frame();
    (dir, d)
}

fn hold(d: &mut Drive, symbol: SymbolId, closed: bool) {
    let project = d.app.backend.document().unwrap().project();
    d.app.wb.live.poles.set_all(project, symbol, closed);
}

fn rest(d: &mut Drive) {
    let project = d.app.backend.document().unwrap().project();
    d.app.wb.live.reset_poles(project);
}

/// Runs `n` live steps of 20 ms and returns whether the lamp is lit at the end.
fn steps(d: &mut Drive, n: usize) -> bool {
    let project = d.app.backend.document().unwrap().project();
    let mut lit = false;
    for _ in 0..n {
        let solved = d.app.wb.live.solved(project, 0.02);
        lit = !novo_sim::loads_on(project, &solved.netlist, &solved.settled.solution).is_empty();
    }
    lit
}

#[test]
fn the_command_exists_and_the_window_draws() {
    assert!(crate::app::workbench::app_runs("sim.cogs"));
    assert!(novo_workflow::commands::get("sim.cogs").is_some());
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.cogs", None);
    assert!(d.app.wb.live.cogs.window);
    d.frame();
    d.frame();
}

#[test]
fn assigning_a_cog_keeps_a_copy_in_the_project_and_can_be_undone() {
    let (_dir, mut d) = drive();
    let plant = draw(&mut d);
    d.app
        .wb
        .live
        .cogs
        .library
        .push((FILE.into(), Cog::from_texts(FILE, TOML, ST)));
    d.app.assign_cog(plant.relay, Some(FILE));
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(
        project.device(plant.relay).unwrap().properties.get(COG_KEY),
        Some(&Value::Text(FILE.into()))
    );
    assert!(embedded(project, FILE).is_some_and(|r| r.is_ok()));
    assert!(project.info().properties.contains_key(&toml_key(FILE)));
    d.app.assign_cog(plant.relay, None);
    let project = d.app.backend.document().unwrap().project();
    let has = project
        .device(plant.relay)
        .unwrap()
        .properties
        .contains_key(COG_KEY);
    assert!(!has);
}

#[test]
fn a_cog_runs_in_the_live_view_with_monitored_start() {
    let (_dir, mut d) = drive();
    let plant = draw(&mut d);
    d.app
        .wb
        .live
        .cogs
        .library
        .push((FILE.into(), Cog::from_texts(FILE, TOML, ST)));
    d.app.wb.live.cogs.loaded = true;
    d.app.assign_cog(plant.relay, Some(FILE));
    rest(&mut d);
    assert!(!steps(&mut d, 10), "lamp off at rest");
    assert!(d.app.wb.live.cogs.running());
    hold(&mut d, plant.start, true);
    assert!(steps(&mut d, 10), "start closes 13-14 and the lamp lights");
    hold(&mut d, plant.start, false);
    assert!(steps(&mut d, 10), "it holds after the button is released");
    hold(&mut d, plant.estop, false);
    assert!(!steps(&mut d, 10), "the channel opens and it drops out");
    hold(&mut d, plant.estop, true);
    assert!(
        !steps(&mut d, 10),
        "closing the channel does not restart it"
    );
    hold(&mut d, plant.start, true);
    assert!(steps(&mut d, 10), "a start after a healthy scan works");
    let _ = (plant.lamp, plant.relay_symbol);
    // The monitor shows the cog's inputs and outputs.
    let m = d.app.wb.live.cogs.bench_mut().monitor(plant.relay).unwrap();
    assert!(!m.inputs.is_empty() && m.fault.is_none());
}

#[test]
fn a_missing_cog_is_reported_and_the_device_stays_at_rest() {
    let (_dir, mut d) = drive();
    let plant = draw(&mut d);
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("name a cog", |tx| {
        tx.set_property(
            plant.relay,
            COG_KEY,
            Some(Value::Text("gone.cog.toml".into())),
        )
    })
    .unwrap();
    rest(&mut d);
    assert!(!steps(&mut d, 3));
    let issues = d.app.wb.live.cogs.bench_mut().issues();
    assert_eq!(issues.len(), 1);
    assert!(
        issues[0].text.contains("gone.cog.toml"),
        "{}",
        issues[0].text
    );
}

#[test]
fn a_cog_that_ships_with_the_program_needs_no_allowance_but_an_edited_copy_does() {
    let none = std::collections::BTreeSet::new();
    for (file, _, toml, st) in super::EXAMPLES {
        let shipped = Cog::from_texts(file, toml, st).unwrap();
        assert!(super::trusted(&[], &none, file, &shipped), "{file}");
        let edited = Cog::from_texts(file, toml, &format!("{st}\n(* edited *)")).unwrap();
        assert!(!super::trusted(&[], &none, file, &edited), "{file} edited");
    }
}

#[test]
fn every_example_cog_loads() {
    for (file, _, toml, st) in super::EXAMPLES {
        Cog::from_texts(file, toml, st).unwrap_or_else(|e| panic!("{file}: {e}"));
    }
}

fn example(file: &str) -> Cog {
    let (_, _, toml, st) = super::EXAMPLES.iter().find(|e| e.0 == file).unwrap();
    Cog::from_texts(file, toml, st).unwrap()
}

fn scan(r: &mut novo_sim::program::Runtime, seconds: f64) {
    for _ in 0..(seconds / 0.02).round() as usize {
        r.scan(20_000).unwrap();
    }
}

fn bit(r: &novo_sim::program::Runtime, a: &str) -> bool {
    r.output_bool(novo_sim::program::Address::parse(a).unwrap())
}

fn input(r: &mut novo_sim::program::Runtime, a: &str, v: bool) {
    r.set_input_bool(novo_sim::program::Address::parse(a).unwrap(), v);
}

#[test]
fn the_ats_example_transfers_breaks_before_it_makes_and_returns() {
    let cog = example("ats-3p.cog.toml");
    let mut r = cog.runtime();
    for (a, v) in [("%IX0.0", true), ("%IX0.1", true), ("%IX0.2", true)] {
        input(&mut r, a, v);
    }
    scan(&mut r, 0.2);
    assert!(bit(&r, "%QX0.0") && !bit(&r, "%QX0.1"), "on mains");
    input(&mut r, "%IX0.0", false);
    scan(&mut r, 1.5);
    assert!(
        bit(&r, "%QX0.0"),
        "mains loss shorter than the delay: stays"
    );
    scan(&mut r, 0.7);
    assert!(
        !bit(&r, "%QX0.0") && !bit(&r, "%QX0.1"),
        "open between sources"
    );
    scan(&mut r, 0.6);
    assert!(!bit(&r, "%QX0.0") && bit(&r, "%QX0.1"), "on the generator");
    input(&mut r, "%IX0.0", true);
    scan(&mut r, 4.0);
    assert!(bit(&r, "%QX0.1"), "mains must be back for the return delay");
    scan(&mut r, 2.0);
    scan(&mut r, 0.6);
    assert!(bit(&r, "%QX0.0") && !bit(&r, "%QX0.1"), "back on mains");
    // Never both at once, at any scan of a full transfer cycle.
    let mut r = cog.runtime();
    for (a, v) in [("%IX0.0", true), ("%IX0.1", true), ("%IX0.2", true)] {
        input(&mut r, a, v);
    }
    for step in 0..2000 {
        input(&mut r, "%IX0.0", (step / 400) % 2 == 0);
        scan(&mut r, 0.02);
        assert!(!(bit(&r, "%QX0.0") && bit(&r, "%QX0.1")));
    }
}

#[test]
fn the_phase_monitor_example_waits_for_both_pairs_and_drops_at_once() {
    let cog = example("phase-monitor-relay.cog.toml");
    let mut r = cog.runtime();
    assert!(r.set("settle", novo_sim::program::Value::Int(1_000_000)));
    input(&mut r, "%IX0.0", true);
    input(&mut r, "%IX0.1", true);
    scan(&mut r, 0.9);
    assert!(!bit(&r, "%QX0.0") && bit(&r, "%QX0.1"));
    scan(&mut r, 0.3);
    assert!(bit(&r, "%QX0.0") && !bit(&r, "%QX0.1"));
    input(&mut r, "%IX0.1", false);
    scan(&mut r, 0.04);
    assert!(!bit(&r, "%QX0.0") && bit(&r, "%QX0.1"));
}

#[test]
fn importing_never_replaces_a_file_or_borrows_another_cogs_program() {
    let dir = tempfile::tempdir().unwrap();
    let cog = Cog::from_texts(FILE, TOML, ST).unwrap();
    super::write_cog(dir.path(), &cog).unwrap();
    // The same cog again is refused and the first stays as it was.
    let again = Cog::from_texts(FILE, TOML, &format!("{ST}\n(* changed *)")).unwrap();
    let e = super::write_cog(dir.path(), &again).unwrap_err();
    assert!(e.contains("already"), "{e}");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("pnoz-x3p.st")).unwrap(),
        ST
    );
    // A cog that names the trusted cog's program is refused.
    let hostile = Cog::from_texts("evil.cog.toml", TOML, ST).unwrap();
    let e = super::write_cog(dir.path(), &hostile).unwrap_err();
    assert!(e.contains("evil.st"), "{e}");
    assert!(!dir.path().join("evil.cog.toml").exists());
}

#[test]
fn a_reopened_project_runs_its_embedded_cog_without_a_library_and_a_hostile_file_is_a_row() {
    let (_dir, mut d) = drive();
    let plant = draw(&mut d);
    d.app.wb.live.cogs.library.push((
        FILE.into(),
        Cog::from_texts(FILE, TOML, &format!("{ST}\n(* edited *)")),
    ));
    d.app.assign_cog(plant.relay, Some(FILE));
    // The library is gone (a project opened on another computer) and holds a hostile file.
    let hostile = Cog::from_texts("evil.cog.toml", "program = \"../../x.st\"", "");
    assert!(hostile.is_err());
    let cogs = &mut d.app.wb.live.cogs;
    cogs.library.clear();
    cogs.library.push(("evil.cog.toml".into(), hostile));
    cogs.loaded = true;
    cogs.synced = None;
    d.app.wb.live.cogs.window = true;
    d.frame();
    d.frame();
    rest(&mut d);
    hold(&mut d, plant.start, true);
    // A copy that came with the project does not run until the person allows it.
    d.app.wb.live.cogs.window = false;
    assert!(!steps(&mut d, 10), "an unknown embedded cog stays at rest");
    assert_eq!(d.app.wb.live.cogs.pending.len(), 1);
    assert!(d.app.wb.live.cogs.window, "the Cogs window opens to ask");
    assert_eq!(d.app.wb.live.cogs.bench_mut().issues().len(), 1);
    // Live folds Setup, so the question stands outside it: the button must be on screen.
    d.frame();
    d.frame();
    assert!(
        d.app.learn_drawn("cogs.allow").is_some(),
        "Allow is not drawn"
    );
    let id = d.app.wb.live.cogs.pending[0].1.clone();
    d.app.wb.live.cogs.folder = None; // no trust file is written by the test
    d.app.wb.live.cogs.allow(&id);
    // Monitored start: a healthy scan with the start loop open comes first.
    hold(&mut d, plant.start, false);
    steps(&mut d, 5);
    hold(&mut d, plant.start, true);
    assert!(
        steps(&mut d, 10),
        "once allowed, the embedded copy runs the device"
    );
    assert!(d.app.wb.live.cogs.pending.is_empty());
    assert!(
        !d.app.wb.live.cogs.window,
        "it opened by itself, so it closes with the answer"
    );
    assert!(d.app.wb.live.cogs.bench_mut().issues().is_empty());
}

#[test]
fn adding_the_examples_raises_the_lesson_signal_and_the_buttons_have_anchors() {
    assert!(crate::app::learn::SIGNALS.contains(&"cogs_examples_added"));
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.cogs", None);
    d.frame();
    d.frame();
    for id in ["cogs.add_examples", "cogs.import"] {
        assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
    }
    d.app.cogs_add_examples();
    assert!(
        d.app.wb.live.cogs.note.contains("example cogs added"),
        "{}",
        d.app.wb.live.cogs.note
    );
}
