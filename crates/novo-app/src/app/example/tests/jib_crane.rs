//! The jib crane example of the crane kit runs: a radio presses the receiver contacts, the drawn
//! relays answer, the hoist and the slew (with its brake) move through Simulate > Hoist run and
//! Simulate > Drive run, and the 3D picture is set to the jib.

use novo_controller::{Action, Target};
use novo_core::Document;
use novo_machine::cosim::StepConfig;
use novo_machine::hoist_loop::HoistLoop;

use super::cabinet_fit::kit_example;
use crate::app::controller::live::{Resolved, resolve_target};
use crate::app::drive_run::{self, DriveRun};
use crate::app::hoist_run::{self, HoistRun};
use crate::app::live::LiveView;

/// The radio of the example (the controller profile instance on the machine).
const RADIO: &str = "radio-1";

struct Rig {
    doc: Document,
    live: LiveView,
    hoist: HoistRun,
    drive: DriveRun,
}

fn rig() -> Rig {
    rig_with(|_| {})
}

fn rig_with(edit: impl FnOnce(&mut Document)) -> Rig {
    let mut doc = Document::default();
    kit_example("jib-crane", &mut doc);
    edit(&mut doc);
    let project = doc.project();
    let (hoists, notes) = hoist_run::hoists_of(project);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(hoists.len(), 1, "one hoist");
    let (axes, notes) = drive_run::axes_of(project);
    assert!(
        notes
            .iter()
            .all(|(l, _)| matches!(l, crate::app::Level::Info)),
        "{notes:?}"
    );
    assert_eq!(axes.len(), 1, "the slew");
    let mut lp = HoistLoop::new(StepConfig::default()).unwrap();
    lp.hoists = hoists;
    let mut live = LiveView::default();
    live.on = true;
    live.reset_poles(project);
    // The first frame reads the controllers from the project.
    live.solved(project, 0.0);
    // The cogs of the example came with the project: the person allows them once.
    live.cogs.allow_pending_for_test();
    live.solved(project, 0.0);
    Rig {
        hoist: HoistRun::for_test(lp),
        drive: DriveRun::for_test(axes, Vec::new()),
        live,
        doc,
    }
}

impl Rig {
    fn act(&mut self, action: Action) {
        self.live.ctl.act(RADIO, action);
    }

    fn set(&mut self, control: &str, position: &str) {
        self.act(Action::SetPosition {
            control: control.into(),
            position: position.into(),
        });
    }

    fn run(&mut self, seconds: f64) {
        let project = self.doc.project();
        for _ in 0..(seconds / 0.016) as usize {
            hoist_run::advance(&mut self.hoist, &mut self.live, project, 0.016);
            drive_run::advance(&mut self.drive, &mut self.live, project, 0.016);
        }
    }

    /// The monitored reset of the safety relay: the reset button is pressed and let go once.
    fn reset(&mut self) {
        let symbol = {
            let project = self.doc.project();
            let tag = novo_core::DeviceTag::parse("=CRN+CAB-S1").unwrap();
            let device = project.devices_by_tag(&tag)[0];
            project.symbols_of_device(device)[0].id
        };
        self.live.press(self.doc.project(), symbol, 0);
        self.run(0.4);
        self.live.release(self.doc.project());
        self.run(0.4);
    }

    fn start(&mut self) {
        self.reset();
        self.act(Action::Press {
            control: "start".into(),
        });
        self.run(0.5);
    }
}

#[test]
fn every_radio_signal_reaches_a_receiver_contact_of_the_drawing() {
    use novo_controller::SignalKey;
    let mut r = rig();
    r.live.solved(r.doc.project(), 0.0);
    for signal in [
        "ESTOP_OK",
        "MAIN",
        "HOIST_UP_SLOW",
        "HOIST_UP_FAST",
        "HOIST_DN_SLOW",
        "HOIST_DN_FAST",
        "SLEW_CW_SLOW",
        "SLEW_CW_FAST",
        "SLEW_CCW_SLOW",
        "SLEW_CCW_FAST",
    ] {
        let targets: Vec<Target> = r
            .live
            .ctl
            .table
            .targets_of(&SignalKey::new(RADIO, signal))
            .cloned()
            .collect();
        assert_eq!(targets.len(), 1, "{signal}: {targets:?}");
        let resolved = resolve_target(r.doc.project(), &targets[0]);
        assert!(
            matches!(resolved, Resolved::Pole(_)),
            "{signal} -> {}: {resolved:?}",
            targets[0]
        );
    }
}

#[test]
fn the_slew_does_not_move_before_the_radio_is_started() {
    let mut r = rig();
    r.set("slew", "forward2");
    r.run(5.0);
    assert!(r.drive.axis_position_m(0).abs() < 0.01);
}

#[test]
fn the_slew_brake_opens_through_the_drawn_relay_and_contactor_and_holds_when_the_slew_stops() {
    let mut r = rig();
    r.start();
    // Slow step clockwise: the drive's brake output (R2, a contact of -U21) feeds the brake
    // contactor -K27 in the drawing; without that path the brake would stay applied and the jib
    // could not move.
    r.set("slew", "forward1");
    r.run(30.0);
    let moved = r.drive.axis_position_m(0);
    assert!(moved > 0.1, "the jib turned {moved} m along the ring");
    r.set("slew", "off");
    r.run(20.0);
    let rest = r.drive.axis_position_m(0);
    r.run(10.0);
    assert!(
        (r.drive.axis_position_m(0) - rest).abs() < 0.005,
        "the brake holds"
    );
    assert!(
        rest > moved,
        "it coasted to a stop beyond where it was let go"
    );
}

#[test]
fn the_slew_runs_both_ways_and_the_end_limit_drops_the_fast_step_only() {
    let mut r = rig();
    r.start();
    r.set("slew", "forward2");
    r.run(60.0);
    // 258 degrees at the ring radius of 0.9 m is 4.05 m of arc; the fast step is cut there and the
    // slow step goes on (as for the hoist limit).
    let ring = 0.9;
    let at = r.drive.axis_position_m(0) / ring;
    assert!(
        at.to_degrees() > 255.0,
        "reached the limit region: {} deg",
        at.to_degrees()
    );
    let speed = r.drive.axis_speed_m_s(0).abs() / ring;
    let fast = 2.0 * std::f64::consts::PI * 25.0 / 1200.0;
    assert!(
        speed < 0.5 * fast,
        "the fast step is cut: {speed} rad/s of {fast}"
    );
    r.set("slew", "back2");
    r.run(120.0);
    assert!(r.drive.axis_position_m(0) < at * ring, "it turned back");
}

#[test]
fn the_radio_lifts_the_hook_while_the_jib_turns() {
    let mut r = rig();
    r.start();
    r.set("hoist", "up2");
    r.set("slew", "forward1");
    r.run(8.0);
    assert!(r.hoist.height_m(0) > 0.3, "{}", r.hoist.height_m(0));
    assert!(
        r.drive.axis_position_m(0) > 0.02,
        "{}",
        r.drive.axis_position_m(0)
    );
}

#[test]
fn the_emergency_stop_of_the_radio_stops_the_hoist_and_the_slew() {
    let mut r = rig();
    r.start();
    r.set("hoist", "up2");
    r.set("slew", "forward2");
    r.run(4.0);
    r.act(Action::Press {
        control: "estop".into(),
    });
    r.run(15.0);
    let (h, b) = (r.hoist.height_m(0), r.drive.axis_position_m(0));
    r.run(5.0);
    assert!((r.hoist.height_m(0) - h).abs() < 0.02);
    assert!((r.drive.axis_position_m(0) - b).abs() < 0.02);
}

#[test]
fn the_3d_picture_is_a_jib_set_to_the_slew_with_its_two_end_limits() {
    let r = rig();
    let project = r.doc.project();
    let setup = crate::app::crane::setup::CraneSetup::from_properties(&project.info().properties);
    let jib = setup.jib.expect("the example is a jib crane");
    assert_eq!(jib.slew_axis.as_deref(), Some("=CRN+FLD-M21"));
    assert!(jib.outreach_m <= jib.reach_m);
    let axes = drive_run::travel_ids(project);
    assert_eq!(axes, vec!["=CRN+FLD-M21".to_owned()]);
    let limits = drive_run::travel_limits_of(project, "=CRN+FLD-M21");
    assert_eq!(limits.len(), 2, "{limits:?}");
    let ring = drive_run::slew_ring_m(project, "=CRN+FLD-M21");
    assert_eq!(ring, 0.9);
    // Plus and minus 258 degrees as arcs at the ring.
    for (forward, m) in limits {
        let deg = (m / ring).to_degrees();
        assert!(
            (deg - if forward { 258.0 } else { -258.0 }).abs() < 1e-6,
            "{deg}"
        );
    }
}

#[test]
fn the_example_has_six_pages_the_slew_brake_and_the_slip_ring() {
    let mut doc = Document::default();
    kit_example("jib-crane", &mut doc);
    let p = doc.project();
    let pages = p
        .pages()
        .filter(|p| !matches!(p.kind, novo_core::PageKind::Generated { .. }))
        .count();
    // Six pages plus the Control on page.
    assert_eq!(pages, 7);
    let tags: Vec<String> = p.devices().map(|d| d.tag.to_string()).collect();
    for want in ["=CRN+FLD-Y21", "=CRN+CAB-K27", "=CRN+CAB-G3", "=CRN+FLD-X5"] {
        assert!(tags.iter().any(|t| t == want), "{want} in {tags:?}");
    }
}

#[test]
fn without_the_drives_brake_output_the_brake_stays_applied_and_the_jib_does_not_turn() {
    // The same run with the drive no longer writing its brake relay (R2): the contactor -K27 never
    // pulls in, the spring brake stays on. This is what the drawn path is worth.
    let mut r = rig_with(|doc| {
        let motor = {
            let tag = novo_core::DeviceTag::parse("=CRN+FLD-M21").unwrap();
            doc.project().devices_by_tag(&tag)[0]
        };
        doc.transact("No brake relay", |tx| {
            tx.set_property(motor, "trav_brake_relay", None)
        })
        .unwrap();
    });
    r.start();
    r.set("slew", "forward1");
    r.run(30.0);
    assert!(
        r.drive.axis_position_m(0).abs() < 0.05,
        "{}",
        r.drive.axis_position_m(0)
    );
}
