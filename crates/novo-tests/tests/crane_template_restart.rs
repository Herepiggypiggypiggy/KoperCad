//! The shipped Overhead crane template does not start a motion again by itself (walk row PW-B-131):
//! a motion button that is held, a Start button that is stuck, an emergency stop that is reset and
//! a trip that is put back all need a fresh Start with the controls released.

use std::collections::BTreeSet;

use novo_core::{Document, Endpoint, Project, SymbolId};
use novo_examples::gallery::template::crane::{CraneOptions, Drive, build_crane_template_on};
use novo_sim::{Live, PoleState, rest_state, settle};

struct Crane {
    doc: Document,
    poles: PoleState,
    energized: BTreeSet<SymbolId>,
}

fn is_nc(key: &str) -> bool {
    key.ends_with("_nc") || key.ends_with("contacts/nc") || key.ends_with("emergency_stop")
}

impl Crane {
    fn new(options: CraneOptions) -> Crane {
        let mut doc = Document::new(Project::new(""));
        build_crane_template_on(&mut doc, "2026-12-26", options).unwrap();
        let poles = rest_state(doc.project());
        let mut crane = Crane {
            doc,
            poles,
            energized: BTreeSet::new(),
        };
        crane.settle();
        crane
    }

    fn settle(&mut self) {
        let project = self.doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        for _ in 0..12 {
            let now = settle(project, &netlist, &self.poles, &none, &self.energized);
            if now.energized == self.energized {
                break;
            }
            self.energized = now.energized;
        }
    }

    /// The symbols of a device (its tag ends with `tag`).
    fn symbols(&self, tag: &str) -> Vec<(SymbolId, String)> {
        let project = self.doc.project();
        project
            .symbols()
            .filter(|s| {
                s.device()
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| d.tag.to_string() == tag)
            })
            .map(|s| (s.id, s.symbol.0.clone()))
            .collect()
    }

    /// Operates a button, e-stop or protective device: `on` is actuated (pressed, tripped).
    fn actuate(&mut self, tag: &str, on: bool) {
        for (id, key) in self.symbols(tag) {
            let closed = if is_nc(&key) { !on } else { on };
            self.poles.set_all(self.doc.project(), id, closed);
        }
        self.settle();
    }

    /// Trips (or puts back) a breaker or temperature switch: all its contacts open when tripped.
    fn trip(&mut self, tag: &str, on: bool) {
        for (id, _) in self.symbols(tag) {
            self.poles.set_all(self.doc.project(), id, !on);
        }
        self.settle();
    }

    /// Whether a coil of the device is pulled in.
    fn pulled(&self, tag: &str) -> bool {
        self.symbols(tag)
            .iter()
            .any(|(id, key)| key.ends_with("coils/contactor") && self.energized.contains(id))
    }

    /// Whether a motion is commanded: the main contactor is in and a motion button is held. (The
    /// live view has no model of a frequency converter, whose command inputs the buttons feed.)
    fn running(&self) -> bool {
        let project = self.doc.project();
        let main = project.pages().find(|p| p.name == "2").unwrap().id;
        self.pulled(MAIN)
            && project
                .symbols()
                .filter(|s| s.page != main && s.symbol.0.ends_with("operators/pushbutton_no"))
                .any(|s| self.poles.is_closed(s.id, 0))
    }

    /// Whether the output of the first pole of `button` carries voltage (it feeds a coil).
    fn fed(&self, button: &str) -> bool {
        let project = self.doc.project();
        let netlist = project.netlist();
        let none = BTreeSet::new();
        let now = settle(project, &netlist, &self.poles, &none, &self.energized);
        self.symbols(button)
            .iter()
            .filter(|(_, key)| key.ends_with("operators/pushbutton_no"))
            .filter_map(|(id, _)| netlist.net_of(Endpoint::pin(*id, 1)))
            .any(|net| *now.solution.net(net) != Live::Dead)
    }

    /// The motion buttons: every push button that is not on the main page.
    fn buttons(&self) -> Vec<String> {
        let project = self.doc.project();
        let main = project.pages().find(|p| p.name == "2").unwrap().id;
        let mut tags: Vec<String> = project
            .symbols()
            .filter(|s| s.page != main && s.symbol.0.ends_with("operators/pushbutton_no"))
            .filter_map(|s| Some(project.device(s.device()?)?.tag.to_string()))
            .collect();
        tags.sort();
        tags.dedup();
        tags
    }

    /// Tags of the protective devices of the motions (breakers) and their temperature contacts.
    fn protective(&self) -> Vec<String> {
        let project = self.doc.project();
        let main = project.pages().find(|p| p.name == "2").unwrap().id;
        let mut tags: Vec<String> = project
            .symbols()
            .filter(|s| {
                s.page != main
                    && (s.symbol.0.ends_with("motor_protection_breaker")
                        || s.symbol.0.ends_with("protection/mcb_3p")
                        || s.symbol.0.ends_with("sensors/temperature_nc"))
            })
            .filter_map(|s| Some(project.device(s.device()?)?.tag.to_string()))
            .collect();
        tags.sort();
        tags.dedup();
        tags
    }
}

const START: &str = "=CRN+GIR+MCC-S3";
const ESTOP: [&str; 2] = ["=CRN+GIR+MCC-S1", "=CRN+GIR+MCC-S2"];
const MAIN: &str = "=CRN+GIR+MCC-K1";

fn variants() -> Vec<CraneOptions> {
    let mut all = Vec::new();
    for hoist_drive in [Drive::TwoSpeed, Drive::Frequency] {
        for travel_drive in [Drive::TwoSpeed, Drive::Frequency] {
            all.push(CraneOptions {
                hoist_units: 1,
                hoist_drive,
                travel_drive,
            });
        }
    }
    all.push(CraneOptions {
        hoist_units: 2,
        ..CraneOptions::default()
    });
    all
}

fn press_start(c: &mut Crane) {
    c.actuate(START, true);
    c.actuate(START, false);
}

#[test]
fn a_normal_start_and_motion_still_work() {
    for options in variants() {
        let mut c = Crane::new(options);
        assert!(!c.pulled(MAIN));
        press_start(&mut c);
        assert!(
            c.pulled(MAIN),
            "{options:?}: Start pulls in the main contactor"
        );
        for b in c.buttons() {
            c.actuate(&b, true);
            assert!(c.running(), "{options:?}: {b} is commanded");
            c.actuate(&b, false);
            assert!(!c.running(), "{options:?}: {b} released stops it");
            assert!(
                c.pulled(MAIN),
                "{options:?}: pressing a motion keeps the main contactor in"
            );
        }
    }
}

#[test]
fn a_held_button_does_not_start_when_start_is_pressed() {
    for options in variants() {
        let mut c = Crane::new(options);
        for b in c.buttons() {
            c.actuate(&b, true);
            press_start(&mut c);
            assert!(!c.pulled(MAIN), "{options:?}: Start with {b} held");
            assert!(!c.running(), "{options:?}: {b} held, nothing runs");
            c.actuate(&b, false);
            assert!(
                !c.pulled(MAIN),
                "{options:?}: releasing {b} alone starts nothing"
            );
            press_start(&mut c);
            assert!(
                c.pulled(MAIN),
                "{options:?}: a fresh Start with {b} released"
            );
            c.actuate(ESTOP[0], true);
            c.actuate(ESTOP[0], false);
        }
    }
}

#[test]
fn a_held_button_does_not_restart_after_an_emergency_stop() {
    for options in variants() {
        let mut c = Crane::new(options);
        for b in c.buttons() {
            press_start(&mut c);
            c.actuate(&b, true);
            assert!(c.running(), "{options:?}: {b} runs");
            for e in ESTOP {
                c.actuate(e, true);
                assert!(
                    !c.pulled(MAIN) && !c.running(),
                    "{options:?}: {e} stops {b}"
                );
                c.actuate(e, false);
                assert!(!c.pulled(MAIN), "{options:?}: reset of {e} with {b} held");
                assert!(!c.running(), "{options:?}: {b} still held after {e}");
                press_start(&mut c);
                assert!(
                    !c.pulled(MAIN),
                    "{options:?}: Start with {b} held after {e}"
                );
            }
            c.actuate(&b, false);
            press_start(&mut c);
            assert!(
                c.pulled(MAIN),
                "{options:?}: fresh Start after {b} released"
            );
            c.actuate(ESTOP[0], true);
            c.actuate(ESTOP[0], false);
        }
    }
}

#[test]
fn a_stuck_start_button_does_not_switch_on() {
    for options in variants() {
        let mut c = Crane::new(options);
        // Supply back with Start closed: nothing was pulled in before.
        c.actuate(START, true);
        c.energized.clear();
        c.settle();
        assert!(!c.pulled(MAIN), "{options:?}: Start closed at power-up");
        c.actuate(START, false);
        assert!(!c.pulled(MAIN));
        press_start(&mut c);
        assert!(c.pulled(MAIN));
        // Start stays closed through an emergency stop and its reset.
        c.actuate(START, true);
        c.actuate(ESTOP[0], true);
        assert!(!c.pulled(MAIN));
        c.actuate(ESTOP[0], false);
        assert!(!c.pulled(MAIN), "{options:?}: stuck Start after reset");
        c.actuate(START, false);
        assert!(!c.pulled(MAIN), "{options:?}: releasing Start alone");
        press_start(&mut c);
        assert!(c.pulled(MAIN), "{options:?}: fresh Start");
    }
}

#[test]
fn a_trip_put_back_does_not_restart_a_held_motion() {
    for options in variants() {
        let mut c = Crane::new(options);
        let held = c.buttons();
        for p in c.protective() {
            for b in &held {
                press_start(&mut c);
                c.actuate(b, true);
                c.trip(&p, true);
                assert!(
                    !c.pulled(MAIN),
                    "{options:?}: {p} tripped drops the main contactor"
                );
                c.trip(&p, false);
                assert!(!c.pulled(MAIN), "{options:?}: {p} put back with {b} held");
                assert!(!c.running(), "{options:?}: {p} put back with {b} held runs");
                c.actuate(b, false);
                press_start(&mut c);
                assert!(c.pulled(MAIN), "{options:?}: fresh Start after {p} and {b}");
                c.actuate(ESTOP[0], true);
                c.actuate(ESTOP[0], false);
            }
        }
    }
}

#[test]
fn the_two_speed_buttons_still_reach_their_coils() {
    let mut c = Crane::new(CraneOptions::default());
    press_start(&mut c);
    for b in ["=CRN+HU1+CTL-S1", "=CRN+HU1+CTL-S3"] {
        c.actuate(b, true);
        assert!(c.fed(b), "{b} feeds its contactor coil");
        c.actuate(b, false);
        assert!(!c.fed(b), "{b} released feeds nothing");
    }
}
