//! What the KOP-402 fault forensics lessons say about the starter's live picture, checked against what the
//! simulator gives. The lesson text is the claim: which wires are lit, which are dark, what the coil does, with
//! which defect in the plant. The test runs the same plant the learner meets: the starter example, the live view on,
//! one defect, a start button held with the mouse.

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{Endpoint, PinRef};
use novo_learn::lesson::SolveOp;

use crate::app::gate1_tests::Drive;

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The starter with the live view on and a lesson open (a defect op needs one).
struct Rig {
    _dir: tempfile::TempDir,
    d: Drive,
}

impl Rig {
    fn new(defects: &[&str]) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        // The lesson must not move on by itself while the test works: a step that ticks advances after a
        // wall-clock pause (`advance_after`), and the next step plants another fault. On a slow machine
        // the frames outlast that pause, so the count and the lit pins differed from run to run.
        d.app.learn.advance_after = std::time::Duration::from_secs(3600);
        d.app.start_lesson("fault-start-dead");
        d.frame();
        let ctx = d.ctx.clone();
        d.app
            .solve_op(&ctx, &op(r#"{"command":"sim.live"}"#))
            .unwrap()
            .unwrap();
        d.frame();
        let mut rig = Rig { _dir: dir, d };
        for defect in defects {
            rig.defect(defect);
        }
        rig
    }

    fn defect(&mut self, json: &str) {
        let ctx = self.d.ctx.clone();
        self.d
            .app
            .solve_op(&ctx, &op(json))
            .unwrap()
            .unwrap_or_else(|e| panic!("{json}: {e}"));
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.d.frame();
        }
    }

    fn symbol_of(&self, tag: &str) -> novo_core::SymbolId {
        let project = self.d.app.backend.document().unwrap().project();
        let device = project
            .devices()
            .find(|x| x.tag.to_string().ends_with(tag))
            .unwrap_or_else(|| panic!("no device {tag}"))
            .id;
        project.symbols_of_device(device)[0].id
    }

    /// Holds a push button down, as the learner does with the mouse.
    fn hold(&mut self, tag: &str) {
        let symbol = self.symbol_of(tag);
        let project = self.d.app.backend.document().unwrap().project().clone();
        let before = self.d.app.learn_facts().live_closed.clone();
        self.d.app.wb.live.press(&project, symbol, 0);
        // A button springs back on the first frame without the mouse down, so keep it down.
        self.mouse(true);
        self.settle();
        assert_ne!(
            self.d.app.learn_facts().live_closed,
            before,
            "{tag} stays in while the mouse is down"
        );
    }

    /// The primary mouse button goes down or up, on an empty corner of the window.
    fn mouse(&mut self, pressed: bool) {
        let pos = egui::pos2(1590.0, 890.0);
        self.d.frame_with(vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }

    fn release(&mut self) {
        let project = self.d.app.backend.document().unwrap().project().clone();
        self.d.app.wb.live.release(&project);
        self.mouse(false);
        self.settle();
    }

    fn coil(&mut self) -> bool {
        self.d
            .app
            .learn_facts()
            .live_coils
            .iter()
            .any(|t| t.ends_with("-K1"))
    }

    /// The lit pins as `tag:pin` without the location prefix.
    fn lit(&mut self) -> BTreeSet<String> {
        self.d
            .app
            .learn_facts()
            .live_pins
            .iter()
            .map(|p| {
                p.rsplit_once('-')
                    .map_or(p.clone(), |(_, tail)| format!("-{tail}"))
            })
            .collect()
    }

    fn repair(&mut self) {
        self.defect(r#"{"repair":"*"}"#);
    }
}

fn has(lit: &BTreeSet<String>, pins: &[&str]) -> bool {
    pins.iter().all(|p| lit.contains(*p))
}

fn none(lit: &BTreeSet<String>, pins: &[&str]) -> bool {
    pins.iter().all(|p| !lit.contains(*p))
}

const STUCK_POLE: &str = r#"{"fault":{"defect":"contact_stuck_open","device":"-K1","pin":"1"}}"#;
const L1_LOST: &str = r#"{"fault":{"defect":"phase_lost","potential":"L1"}}"#;
const OPEN_AT_MOTOR: &str = r#"{"fault":{"defect":"conductor_open","at":"-M1:U1"}}"#;
const WIRE_3: &str = r#"{"fault":{"defect":"wire_broken","number":"3"}}"#;
const WELDED_HOLD: &str = r#"{"fault":{"defect":"contact_welded","device":"-K1","pin":"13"}}"#;
const STOP_WELDED: &str = r#"{"fault":{"defect":"contact_welded","device":"-S0","pin":"11"}}"#;
const EARTH_AT_U1: &str = r#"{"fault":{"defect":"earth_fault","at":"-M1:U1"}}"#;
const COIL_OPEN: &str = r#"{"fault":{"defect":"coil_open","device":"-K1"}}"#;
const OPEN_AT_A1: &str = r#"{"fault":{"defect":"conductor_open","at":"-K1:A1"}}"#;
const TRIPPED: &str = r#"{"fault":{"defect":"tripped","device":"-F2"}}"#;
const STOP_OPEN: &str = r#"{"fault":{"defect":"contact_stuck_open","device":"-S0"}}"#;

#[test]
fn the_wires_the_lessons_number_are_the_u_phase_wires_of_the_starter() {
    let rig = Rig::new(&[]);
    let project = rig.d.app.backend.document().unwrap().project();
    let ends = |number: &str| -> BTreeSet<String> {
        let wire = project
            .wires()
            .find(|w| w.number.as_deref() == Some(number))
            .unwrap_or_else(|| panic!("no wire {number}"));
        [wire.from, wire.to]
            .into_iter()
            .filter_map(|e| match e {
                Endpoint::Pin { symbol, pin } => project.pin_designation(PinRef::new(symbol, pin)),
                _ => None,
            })
            .map(|d| {
                d.rsplit_once('-')
                    .map_or(d.clone(), |(_, t)| format!("-{t}"))
            })
            .collect()
    };
    assert!(
        ends("2").contains("-K1:1"),
        "wire 2 ends at -K1:1: {:?}",
        ends("2")
    );
    assert!(
        ends("3").contains("-K1:2") && ends("3").contains("-F2:1"),
        "{:?}",
        ends("3")
    );
    assert!(
        ends("4").contains("-F2:2"),
        "wire 4 starts at -F2:2: {:?}",
        ends("4")
    );
    assert!(
        ends("18").contains("-F2:96") && ends("18").contains("-K1:A1"),
        "wire 18 runs from -F2:96 to the coil: {:?}",
        ends("18")
    );
}

#[test]
fn a_pole_that_never_closes_leaves_the_coil_in_and_one_motor_terminal_dead() {
    // kop402-symptoms-to-tree: start held, then let go.
    let mut rig = Rig::new(&[]);
    rig.defect(STUCK_POLE);
    rig.hold("-S1");
    rig.release();
    assert!(rig.coil(), "the contactor holds in");
    let lit = rig.lit();
    assert!(
        has(&lit, &["-M1:V1", "-M1:W1"]),
        "two terminals live: {lit:?}"
    );
    assert!(none(&lit, &["-M1:U1"]), "U1 dead");
    assert!(
        has(&lit, &["-F1:2", "-K1:1"]),
        "the phase is there above the pole"
    );
    assert!(none(&lit, &["-K1:2"]), "and gone below it");
    rig.repair();
    assert!(!rig.coil(), "a repair leaves the plant at rest");
    rig.hold("-S1");
    rig.release();
    let lit = rig.lit();
    assert!(
        has(&lit, &["-M1:U1", "-M1:V1", "-M1:W1"]),
        "all three after the repair"
    );
}

#[test]
fn each_hypothesis_of_the_test_lesson_matches_or_misses_the_report() {
    // kop402-test-a-branch-in-sim: report = wire 2 live, wires 3 and 4 dead, other phases fine, coil holding.
    // Wire 2 ends at -F1:2 and -K1:1, wire 3 at -K1:2 and -F2:1, wire 4 at -F2:2 and the motor terminal.
    let report = |defect: &str| {
        let mut rig = Rig::new(&[]);
        rig.defect(defect);
        rig.hold("-S1");
        let coil = rig.coil();
        let lit = rig.lit();
        (coil, lit)
    };
    let (coil, lit) = report(L1_LOST);
    assert!(coil);
    assert!(
        none(&lit, &["-F1:2", "-K1:1"]),
        "L1 lost: wire 2 is dead, the report says live: {lit:?}"
    );
    let (coil, lit) = report(OPEN_AT_MOTOR);
    assert!(coil);
    assert!(
        has(&lit, &["-K1:2", "-F2:1"]),
        "open at U1: wire 3 stays live, the report says dead"
    );
    assert!(none(&lit, &["-M1:U1"]));
    let (coil, lit) = report(WIRE_3);
    assert!(coil, "the coil holds");
    assert!(
        has(&lit, &["-F1:2", "-K1:1", "-M1:V1", "-M1:W1"]),
        "wire 2 and the other phases are live: {lit:?}"
    );
    assert!(
        none(&lit, &["-F2:1", "-F2:2", "-M1:U1"]),
        "wires 3 and 4 are dead: {lit:?}"
    );
}

#[test]
fn a_defect_that_is_the_only_one_is_counted_as_one() {
    let mut rig = Rig::new(&[]);
    rig.defect(L1_LOST);
    assert_eq!(rig.d.app.learn_facts().fault_count, 1);
    rig.repair();
    rig.defect(WIRE_3);
    assert_eq!(rig.d.app.learn_facts().fault_count, 1);
    assert!(
        rig.d
            .app
            .learn_facts()
            .faults
            .iter()
            .any(|n| n == "3" || n.ends_with(" 3") || n.contains('3'))
    );
}

#[test]
fn a_welded_holding_contact_pulls_the_coil_in_but_a_stuck_stop_button_does_not() {
    // kop402-intermittent-and-welded: the clue read at rest. What stop does while held and after the
    // release takes the contactor a second or so to show; the headless rig does not follow it for long, so
    // the real-input walk (QA 4422, both sizes) is the evidence for those two steps.
    let mut rig = Rig::new(&[WELDED_HOLD]);
    assert!(rig.coil(), "the coil is in before anyone presses start");
    let mut other = Rig::new(&[STOP_WELDED]);
    assert!(
        !other.coil(),
        "a stop button stuck closed: the coil starts out"
    );
    other.hold("-S1");
    other.release();
    assert!(other.coil(), "and start pulls it in as usual");
}

#[test]
fn an_earth_leak_lights_the_stretch_below_an_open_contactor_and_hides_when_the_pump_runs() {
    // kop402-earth-fault-and-nuisance-trip.
    let mut rig = Rig::new(&[EARTH_AT_U1]);
    assert!(!rig.coil());
    let lit = rig.lit();
    assert!(
        has(&lit, &["-K1:2", "-F2:1", "-F2:2", "-M1:U1"]),
        "the first phase is lit below the contactor: {lit:?}"
    );
    assert!(
        none(&lit, &["-K1:4", "-K1:6", "-M1:V1", "-M1:W1"]),
        "the other phases are dark: {lit:?}"
    );
    rig.hold("-S1");
    let lit = rig.lit();
    // The overload relay -F2 of the example is rated (4.8 A) and carries the fault current of the
    // leaking phase through its heater, so it trips within moments of the start and the contactor
    // falls: the leaking phase stays lit, the picture never settles with all three phases lit.
    assert!(
        has(&lit, &["-M1:U1"]),
        "the leaking phase is lit once start is pressed: {lit:?}"
    );
    for _ in 0..5 {
        if rig.d.app.learn_facts().tripped.contains("=A1+CAB-F2") {
            break;
        }
        rig.settle();
    }
    assert!(
        rig.d.app.learn_facts().tripped.contains("=A1+CAB-F2"),
        "the relay trips on the leak current"
    );
    rig.release();
    rig.hold("-S0");
    rig.release();
    rig.repair();
    let lit = rig.lit();
    assert!(
        none(&lit, &["-M1:U1", "-K1:2"]),
        "after the repair the stretch is dark again: {lit:?}"
    );
}

#[test]
fn a_tripped_overload_relay_leaves_start_doing_nothing_and_the_defect_does_not_say_why() {
    let mut rig = Rig::new(&[TRIPPED]);
    rig.hold("-S1");
    assert!(!rig.coil(), "the coil never pulls in");
    let defect = novo_sim::inject::Defect::Tripped {
        device: "-F2".into(),
    };
    assert!(
        defect.meaning().to_lowercase().contains("open"),
        "{}",
        defect.meaning()
    );
}

#[test]
fn an_open_coil_and_a_loose_terminal_light_wire_18_and_a_tripped_relay_does_not() {
    // kop402-what-would-change-the-conclusion.
    let picture = |defect: &str| {
        let mut rig = Rig::new(&[]);
        rig.defect(defect);
        rig.hold("-S1");
        (rig.coil(), rig.lit())
    };
    let coil_open = picture(COIL_OPEN);
    let loose = picture(OPEN_AT_A1);
    let tripped = picture(TRIPPED);
    assert!(!coil_open.0);
    // The broken pin itself is the only difference: the wire into it is lit in both.
    let mut wires = coil_open.1.clone();
    wires.remove("-K1:A1");
    assert_eq!(
        (coil_open.0, wires),
        loose,
        "a loose terminal at the coil looks like an open coil"
    );
    assert!(
        has(&coil_open.1, &["-S1:14", "-F2:95", "-F2:96", "-K1:A1"]),
        "voltage gets through -F2 to the coil: {:?}",
        coil_open.1
    );
    assert!(
        has(&tripped.1, &["-S1:14", "-F2:95"]) && none(&tripped.1, &["-F2:96", "-K1:A1"]),
        "a tripped relay stops it at -F2: {:?}",
        tripped.1
    );
    // A stop button that is open is not the same picture: the start button has no voltage then.
    let stop_open = picture(STOP_OPEN);
    assert_ne!(coil_open, stop_open);
    assert!(none(&stop_open.1, &["-S1:13"]), "{:?}", stop_open.1);
    // The Defects card names what an open coil was once it is repaired; the picture never did.
    let defect = novo_sim::inject::Defect::CoilOpen {
        device: "-K1".into(),
    };
    assert!(defect.label().to_lowercase().contains("coil open"));
}

#[test]
fn alu_323_earth_fault_on_the_start_button_trips_the_breaker_and_start_does_not_pull_in_the_contactor()
 {
    // The ALU-323 lesson plants "earth_fault at -S1:13" itself. The conductor is tied to earth at
    // once, the control breaker -F3 trips, and holding start must leave the coil dead: neutral and
    // protective earth are bonded and carry no voltage between them (the coil was counted as fed
    // and latched in through its own contact).
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::from_millis(0);
    d.app.start_lesson("alu-323-earth-fault");
    d.frame();
    let ctx = d.ctx.clone();
    d.app
        .solve_op(&ctx, &op(r#"{"command":"sim.live"}"#))
        .unwrap()
        .unwrap();
    for _ in 0..30 {
        d.frame();
    }
    let mut rig = Rig { _dir: dir, d };
    rig.settle();
    assert!(
        rig.d.app.learn_facts().tripped.contains("=A1+CAB-F3"),
        "the breaker trips on the short"
    );
    rig.hold("-S1");
    for _ in 0..5 {
        rig.settle();
        let f = rig.d.app.learn_facts();
        assert!(
            !f.live_coils.iter().any(|t| t.ends_with("-K1")),
            "{:?}",
            f.live_coils
        );
        assert!(
            !f.live_closed.iter().any(|t| t.ends_with("-K1")),
            "{:?}",
            f.live_closed
        );
    }
}
