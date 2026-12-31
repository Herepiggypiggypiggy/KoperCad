//! The live signal recorder on the shipped star-delta starter: the changeover,
//! the 8 s star timer, the interlock between star and delta, the trigger and
//! the exports.

use std::collections::BTreeSet;

use novo_core::{Project, SymbolId};
use novo_sim::recorder::{Edge, Recorder, SignalKey, SignalKind, Trigger, to_csv};
use novo_sim::timing::{DigitalChannel, Level};
use novo_sim::{Clock, PoleState, rest_state, settle_timed};

const DT: f64 = 0.05;

fn star_delta() -> Project {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/lessons/star-delta-starter/finished.json"
    );
    let json = std::fs::read_to_string(path).expect("the shipped lesson project");
    Project::from_json(&json).expect("loads")
}

/// The circuit run frame by frame, the way the live view runs it.
struct Bench {
    project: Project,
    poles: PoleState,
    clock: Clock,
    held: BTreeSet<SymbolId>,
    /// Coils held in by the bench, for what the circuit solver alone does not run.
    forced: BTreeSet<SymbolId>,
    recorder: Recorder,
}

impl Bench {
    fn new(project: Project) -> Self {
        Self {
            poles: rest_state(&project),
            project,
            clock: Clock::new(),
            held: BTreeSet::new(),
            forced: BTreeSet::new(),
            recorder: Recorder::new(),
        }
    }

    fn frame(&mut self) {
        self.clock.advance(DT);
        let netlist = self.project.netlist();
        let settled = settle_timed(
            &self.project,
            &netlist,
            &self.poles,
            &self.forced,
            &self.held,
            &mut self.clock,
        );
        self.held = settled.energized.clone();
        self.recorder
            .sample(&self.project, &netlist, &settled, &[], DT);
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            self.frame();
        }
    }

    fn symbol(&self, tag: &str, key: &str) -> SymbolId {
        self.project
            .symbols()
            .find(|s| {
                s.symbol.0.ends_with(key)
                    && s.device()
                        .and_then(|d| self.project.device(d))
                        .is_some_and(|d| d.tag.to_string() == tag)
            })
            .unwrap_or_else(|| panic!("no {key} of {tag}"))
            .id
    }

    /// Holds a push button for a quarter of a second.
    fn press(&mut self, tag: &str) {
        let id = self
            .project
            .symbols()
            .find(|s| {
                s.symbol.0.contains("/operators/")
                    && s.device()
                        .and_then(|d| self.project.device(d))
                        .is_some_and(|d| d.tag.to_string() == tag)
            })
            .unwrap_or_else(|| panic!("no button {tag}"))
            .id;
        let before = self.poles.clone();
        let groups = self.project.symbol(id).expect("button").pass_through.len();
        for g in 0..groups {
            self.poles.set(id, g, !before.is_closed(id, g));
        }
        self.run(0.25);
        self.poles = before;
    }

    fn channel(&self, kind: SignalKind, symbol: SymbolId) -> &DigitalChannel {
        &self
            .recorder
            .signal(SignalKey { kind, symbol })
            .unwrap_or_else(|| panic!("no {kind:?} row"))
            .channel
    }

    fn coil(&self, tag: &str) -> &DigitalChannel {
        self.channel(SignalKind::Coil, self.symbol(tag, "contactor"))
    }
}

/// Start, run past the changeover, stop.
fn starter_run() -> Bench {
    let mut bench = Bench::new(star_delta());
    bench.run(1.0);
    bench.press("-S2");
    bench.run(10.0);
    bench.press("-S1");
    bench.run(1.0);
    bench
}

fn rises(c: &DigitalChannel) -> Vec<f64> {
    c.times_to(Level::High)
        .into_iter()
        .filter(|&t| t > 0.0)
        .collect()
}

#[test]
fn the_changeover_happens_eight_seconds_after_the_start_and_never_overlaps() {
    let bench = starter_run();
    let (line, delta, star) = (bench.coil("-K1"), bench.coil("-K2"), bench.coil("-K3"));
    assert_eq!(rises(line).len(), 1);
    assert_eq!(rises(star).len(), 1);
    assert_eq!(rises(delta).len(), 1);
    let start = rises(line)[0];
    assert!(
        (rises(star)[0] - start).abs() <= DT + 1e-9,
        "star with line"
    );
    let changeover = rises(delta)[0] - start;
    assert!(
        (changeover - 8.0).abs() <= 3.0 * DT,
        "delta after {changeover} s"
    );
    // The interlock: at no recorded instant are star and delta both in.
    for c in [star, delta] {
        for &(t, _) in &c.edges {
            assert!(
                !(star.level_at(t) == Level::High && delta.level_at(t) == Level::High),
                "star and delta together at {t} s"
            );
        }
    }
    // Stop drops everything.
    let end = bench.recorder.now();
    assert!(
        [line, delta, star]
            .iter()
            .all(|c| c.level_at(end) == Level::Low)
    );
}

#[test]
fn the_timer_contacts_motor_and_buttons_are_recorded() {
    let bench = starter_run();
    let (diagram, keys) = bench.recorder.diagram(|_| true, |_| true);
    assert_eq!(diagram.channels.len(), keys.len());
    let names = |group: &str| -> Vec<String> {
        diagram
            .channels
            .iter()
            .filter(|c| c.group == group)
            .map(|c| c.name.clone())
            .collect()
    };
    assert!(names("Inputs").contains(&"-S2".to_owned()));
    assert!(names("Inputs").contains(&"-S1".to_owned()));
    assert!(names("Coils").contains(&"-K4".to_owned()));
    assert!(
        names("Contacts").iter().any(|n| n.starts_with("-K4 ")),
        "{:?}",
        names("Contacts")
    );
    assert!(
        names("Contacts").iter().any(|n| n.ends_with("(3 poles)")),
        "{:?}",
        names("Contacts")
    );
    let timed = bench.channel(SignalKind::Contact, bench.symbol("-K4", "nc_delay_on"));
    assert_eq!(timed.level_at(2.0), Level::High, "closed until the delay");
    assert_eq!(timed.level_at(10.0), Level::Low);
    let motor = diagram
        .channels
        .iter()
        .find(|c| c.group == "Motors")
        .expect("a motor row");
    assert_eq!(motor.level_at(5.0), Level::High);
    assert_eq!(motor.level_at(bench.recorder.now()), Level::Low);
}

#[test]
fn a_trigger_stops_the_recording_after_the_event() {
    let mut bench = Bench::new(star_delta());
    let delta = SignalKey {
        kind: SignalKind::Coil,
        symbol: bench.symbol("-K2", "contactor"),
    };
    bench
        .recorder
        .set_trigger(Some(Trigger::on_edge(delta, Edge::Rise, 1.0)));
    bench.run(1.0);
    bench.press("-S2");
    bench.run(20.0);
    let fired = bench.recorder.fired().expect("the delta coil came in");
    assert!(bench.recorder.paused());
    assert!((bench.recorder.now() - fired - 1.0).abs() <= DT + 1e-9);
    // Resuming takes the recording up again and marks the break.
    bench.recorder.set_paused(false);
    let at = bench.recorder.now();
    bench.run(1.0);
    assert!(bench.recorder.now() > at + 0.9);
    assert_eq!(bench.recorder.breaks(), [at]);
}

#[test]
fn a_new_or_removed_trigger_drops_the_marks_of_the_one_before() {
    let mut bench = Bench::new(star_delta());
    let delta = SignalKey {
        kind: SignalKind::Coil,
        symbol: bench.symbol("-K2", "contactor"),
    };
    let marking = Trigger {
        stop: false,
        ..Trigger::on_edge(delta, Edge::Rise, 0.0)
    };
    bench.recorder.set_trigger(Some(marking.clone()));
    bench.run(1.0);
    bench.press("-S2");
    bench.run(20.0);
    assert_eq!(bench.recorder.marks().len(), 1);
    bench.recorder.set_trigger(Some(marking.clone()));
    assert!(bench.recorder.marks().is_empty(), "armed again");
    bench.recorder.set_trigger(None);
    assert!(bench.recorder.marks().is_empty(), "removed");
}

#[test]
fn only_the_kept_history_is_stored() {
    let mut bench = Bench::new(star_delta());
    bench.run(1.0);
    bench.press("-S2");
    let netlist = bench.project.netlist();
    let settled = settle_timed(
        &bench.project,
        &netlist,
        &bench.poles,
        &BTreeSet::new(),
        &bench.held,
        &mut bench.clock,
    );
    for _ in 0..700 {
        bench
            .recorder
            .sample(&bench.project, &netlist, &settled, &[], 1.0);
    }
    let start = bench.recorder.start();
    assert!(start > 0.0);
    let line = bench.coil("-K1");
    assert_eq!(line.level_at(start), Level::High);
    assert!(line.edges.len() <= 2, "{:?}", line.edges);
}

#[test]
fn the_csv_has_a_row_per_change_and_the_vcd_names_the_signals() {
    let bench = starter_run();
    let (diagram, _) = bench
        .recorder
        .diagram(|s| s.key.kind == SignalKind::Coil, |_| false);
    let csv = to_csv(&diagram);
    let mut lines = csv.lines();
    let header = lines.next().expect("a header");
    assert!(header.starts_with("time_s,\"Coils -K1\""), "{header}");
    let columns = header.split(',').count();
    let rows: Vec<&str> = lines.collect();
    assert!(rows.len() >= 4, "{csv}");
    assert!(rows.iter().all(|r| r.split(',').count() == columns));
    assert!(diagram.to_vcd().contains("-K1"));
}

#[test]
fn the_conveyor_line_mixer_changes_over_after_its_eight_seconds_too() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/lessons/conveyor-line/finished.json"
    );
    let json = std::fs::read_to_string(path).expect("the shipped lesson project");
    let mut bench = Bench::new(Project::from_json(&json).expect("loads"));
    // The motors' supply runs through the safety contactors. The safety relay that pulls them
    // in is a program the circuit solver alone does not run, so the bench holds them in.
    bench.forced = ["-K8", "-K9"]
        .map(|tag| bench.symbol(tag, "contactor"))
        .into();
    bench.run(1.0);
    bench.press("-S5");
    bench.run(10.0);
    let line = rises(bench.coil("-K3"))[0];
    let delta = rises(bench.coil("-K4"))[0];
    assert!(
        (delta - line - 8.0).abs() <= 3.0 * DT,
        "delta after {} s",
        delta - line
    );
}

#[test]
fn program_variables_are_recorded_on_the_circuit_clock_and_shown_with_it() {
    use novo_sim::recorder::{PROGRAM_GROUP, ProgramValue};
    let mut b = Bench::new(star_delta());
    for i in 0..40 {
        b.frame();
        let on = i >= 10;
        b.recorder.sample_program(&[
            ("run_cmd".to_owned(), ProgramValue::Bool(on)),
            ("speed".to_owned(), ProgramValue::Number(f64::from(i) * 2.0)),
        ]);
    }
    let (diagram, keys) = b.recorder.diagram_with(|_| true, |_| true, |_, _| true);
    assert!(
        diagram.channels.len() > keys.len(),
        "program rows follow the circuit rows"
    );
    let row = diagram.channel("run_cmd").expect("the switch row");
    assert_eq!(row.group, PROGRAM_GROUP);
    // Off at the start, on from frame 10: 10 frames of 0.05 s after the first sample.
    assert_eq!(row.edges.first().map(|e| e.1), Some(Level::Low));
    let rise = row.edges.iter().find(|e| e.1 == Level::High).unwrap().0;
    assert!((rise - 0.5).abs() < 1e-9, "{rise}");
    let speed = diagram.analog.iter().find(|t| t.name == "speed").unwrap();
    assert_eq!(speed.v.last().copied(), Some(78.0));
    // The filter leaves the program rows out, and the names list switches first.
    let (plain, _) = b.recorder.diagram_with(|_| true, |_| true, |_, _| false);
    assert!(plain.channel("run_cmd").is_none() && plain.analog.iter().all(|t| t.name != "speed"));
    assert_eq!(
        b.recorder.program_names(),
        vec![("run_cmd".to_owned(), true), ("speed".to_owned(), false)]
    );
    // A paused recorder takes nothing.
    b.recorder.set_paused(true);
    b.recorder
        .sample_program(&[("late".to_owned(), ProgramValue::Bool(true))]);
    assert_eq!(b.recorder.program_names().len(), 2);
    // The CSV export carries the program rows.
    let csv = to_csv(&diagram);
    assert!(csv.contains("run_cmd") && csv.contains("speed"), "{csv}");
}

#[test]
fn a_program_switch_row_goes_low_when_the_program_stops_sampling_it() {
    use novo_sim::recorder::ProgramValue;
    let mut b = Bench::new(star_delta());
    for _ in 0..10 {
        b.frame();
        b.recorder
            .sample_program(&[("run_cmd".to_owned(), ProgramValue::Bool(true))]);
    }
    // The CPU stops: nothing is sampled any more, the row must not stay drawn on.
    for _ in 0..10 {
        b.frame();
        b.recorder.sample_program(&[]);
    }
    let (diagram, _) = b.recorder.diagram_with(|_| true, |_| true, |_, _| true);
    let row = diagram.channel("run_cmd").expect("the switch row");
    assert_eq!(
        row.edges.last().map(|e| e.1),
        Some(Level::Low),
        "after Stop the row ends low: {:?}",
        row.edges
    );
}

#[test]
fn only_rows_that_changed_also_filters_the_program_rows() {
    use novo_sim::recorder::ProgramValue;
    let mut b = Bench::new(star_delta());
    for i in 0..20 {
        b.frame();
        b.recorder.sample_program(&[
            ("flips".to_owned(), ProgramValue::Bool(i >= 10)),
            ("still".to_owned(), ProgramValue::Bool(true)),
            ("ramp".to_owned(), ProgramValue::Number(f64::from(i))),
            ("flat".to_owned(), ProgramValue::Number(5.0)),
        ]);
    }
    let (d, _) = b
        .recorder
        .diagram_with(|_| true, |_| true, |_, changed| changed);
    assert!(d.channel("flips").is_some() && d.analog.iter().any(|t| t.name == "ramp"));
    assert!(d.channel("still").is_none(), "a switch that never moved");
    assert!(d.analog.iter().all(|t| t.name != "flat"), "a flat number");
}

#[test]
fn a_row_that_is_unticked_while_the_program_runs_is_taken_away_not_dropped_low() {
    use novo_sim::recorder::ProgramValue;
    let mut b = Bench::new(star_delta());
    for _ in 0..5 {
        b.frame();
        b.recorder.sample_program(&[
            ("keep".to_owned(), ProgramValue::Bool(true)),
            ("gone".to_owned(), ProgramValue::Bool(true)),
        ]);
    }
    let still = [("keep".to_owned(), ProgramValue::Bool(true))];
    b.frame();
    b.recorder.forget_unticked_program_rows(&still);
    b.recorder.sample_program(&still);
    let (d, _) = b.recorder.diagram_with(|_| true, |_| true, |_, _| true);
    assert!(d.channel("gone").is_none());
    assert!(d.channel("keep").is_some());
}

#[test]
fn rows_captured_by_a_stopped_recording_stay_when_the_program_changes() {
    use novo_sim::recorder::ProgramValue;
    let mut b = Bench::new(star_delta());
    for _ in 0..5 {
        b.frame();
        b.recorder
            .sample_program(&[("old".to_owned(), ProgramValue::Bool(true))]);
    }
    b.recorder.set_paused(true);
    // Another program is started while the recording stands still: its rows do not wipe the
    // captured ones.
    b.recorder
        .forget_unticked_program_rows(&[("new".to_owned(), ProgramValue::Bool(true))]);
    let (d, _) = b.recorder.diagram_with(|_| true, |_| true, |_, _| true);
    assert!(d.channel("old").is_some());
}
