//! The PLC programs shipped with the PLC examples run against the drawn circuit: buttons and
//! sensors are read through the I/O list's channels, outputs switch the contactors.

use std::collections::BTreeSet;

use novo_core::{Document, Project, SymbolId};
use novo_plc::PlcIndex;
use novo_sim::program::{Bench, ClosedLoop, IoMap, Program};
use novo_sim::{PoleState, rest_state};
use novo_symbols::{Library, Pack};

struct Rig {
    doc: Document,
    sim: ClosedLoop,
    netlist: std::sync::Arc<novo_core::Netlist>,
    hand: PoleState,
    rest: PoleState,
}

impl Rig {
    fn new(id: &str) -> Rig {
        let entry = novo_examples::registry()
            .into_iter()
            .find(|s| s.id == id)
            .unwrap();
        let mut doc = Document::new(Project::new(""));
        (entry.build)(&mut doc).unwrap();
        let path = format!(
            "{}/../../examples/{id}/plc/program.st",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let program = Program::parse(&text).unwrap_or_else(|e| panic!("{id} program: {e}"));
        let project = doc.project();
        let index = PlcIndex::build(project, Library::shared(Pack::Iec));
        let mut map = IoMap::new();
        for row in index.io_rows(project) {
            let (Some(address), Some((_, novo_core::AnyId::Symbol(symbol)))) =
                (row.address.as_deref(), row.drawn_at)
            else {
                continue;
            };
            match row.kind {
                novo_plc::ChannelType::DigitalInput => {
                    map.add_input(address, symbol);
                }
                novo_plc::ChannelType::DigitalOutput | novo_plc::ChannelType::RelayOutput => {
                    map.add_output(address, symbol);
                }
                _ => {}
            }
        }
        let bench = Bench::new(program, map);
        assert!(bench.unbound().is_empty(), "{id}: {:?}", bench.unbound());
        let rest = rest_state(project);
        let netlist = project.netlist();
        Rig {
            hand: rest.clone(),
            rest,
            sim: ClosedLoop::new(bench),
            netlist,
            doc,
        }
    }

    fn symbols_of(&self, tag: &str) -> Vec<SymbolId> {
        let p = self.doc.project();
        let device = p
            .devices()
            .find(|d| d.tag.to_string() == tag)
            .unwrap_or_else(|| panic!("no device {tag}"))
            .id;
        p.symbols()
            .filter(|s| s.device() == Some(device))
            .map(|s| s.id)
            .collect()
    }

    /// Holds (`true`) or lets go of a hand device: its poles go to the opposite of rest.
    fn hold(&mut self, tag: &str, operated: bool) {
        for s in self.symbols_of(tag) {
            let groups = self
                .doc
                .project()
                .symbol(s)
                .map_or(0, |x| x.pass_through.len());
            for g in 0..groups {
                let rest = self.rest.is_closed(s, g);
                self.hand.set(s, g, rest != operated);
            }
        }
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.05).round() as usize {
            self.sim.step(
                self.doc.project(),
                &self.netlist,
                &self.hand,
                &BTreeSet::new(),
                0.05,
            );
        }
    }

    /// Whether the program drives the output channel at `address` after the last scan.
    fn out(&self, address: &str) -> bool {
        let a = novo_sim::program::Address::parse(address).expect("an address");
        let symbol = self
            .sim
            .bench
            .map()
            .output_symbol(a)
            .expect("a drawn output");
        self.sim.bench.outputs_on().contains(&symbol)
    }
}

#[test]
fn the_plc_cabinet_program_runs_the_conveyor_and_mixer() {
    let mut r = Rig::new("plc-cabinet");
    r.run(0.5);
    assert!(!r.out("%QX0.0") && !r.out("%QX0.1"), "at rest nothing runs");

    r.hold("=PLC+OP-S1", true);
    r.run(0.3);
    r.hold("=PLC+OP-S1", false);
    r.run(0.5);
    assert!(r.out("%QX0.0") && r.out("%QX0.1"), "start seals in");
    assert!(!r.out("%QX0.2"), "the tank is not low: no water");

    r.hold("=PLC+FLD-B4", true);
    r.run(0.5);
    assert!(r.out("%QX0.2"), "low level opens the inlet valve");
    r.hold("=PLC+FLD-B4", false);
    r.run(0.5);
    assert!(!r.out("%QX0.2"));

    r.hold("=PLC+OP-S2", true);
    r.run(0.5);
    assert!(!r.out("%QX0.0") && !r.out("%QX0.1"), "stop drops both");
    r.hold("=PLC+OP-S2", false);

    // A mixer motor over-temperature is a fault that needs a reset.
    r.hold("=PLC+OP-S1", true);
    r.run(0.3);
    r.hold("=PLC+OP-S1", false);
    r.run(0.3);
    assert!(r.out("%QX0.1"));
    r.hold("=PLC+FLD-B8", true);
    r.run(0.5);
    assert!(!r.out("%QX0.1"), "thermistor trips the line");
    r.hold("=PLC+FLD-B8", false);
    r.run(0.5);
    assert!(!r.out("%QX0.1"), "still latched until reset");
    r.hold("=PLC+OP-S3", true);
    r.run(0.3);
    r.hold("=PLC+OP-S3", false);
    r.hold("=PLC+OP-S1", true);
    r.run(0.3);
    r.hold("=PLC+OP-S1", false);
    r.run(0.3);
    assert!(r.out("%QX0.1"), "reset and start run again");
}

#[test]
fn the_filling_line_program_runs_the_line_and_the_fill_cycle() {
    let mut r = Rig::new("bottle-filling-line");
    // At rest the motor protection breakers are on, so their 13-14 contacts report "ok" (B5-64).
    r.run(0.5);
    for a in ["%QX0.0", "%QX0.4", "%QX0.6", "%QX0.7"] {
        assert!(!r.out(a), "at rest {a} is off");
    }
    // Start without the automatic selector does nothing.
    r.hold("=FIL+OP-S1", true);
    r.run(0.3);
    r.hold("=FIL+OP-S1", false);
    r.run(0.3);
    assert!(!r.out("%QX0.0"), "automatic is not selected");

    r.hold("=FIL+OP-S4", true);
    r.hold("=FIL+OP-S1", true);
    r.run(0.3);
    r.hold("=FIL+OP-S1", false);
    r.run(0.5);
    for a in ["%QX0.0", "%QX0.1", "%QX0.2", "%QX0.3", "%QX0.4", "%QX0.7"] {
        assert!(r.out(a), "{a} runs");
    }
    assert!(!r.out("%QX0.6"), "no bottle at the filler: valve shut");

    r.hold("=FIL+FLD-B2", true);
    r.run(0.5);
    assert!(
        r.out("%QX0.6") && r.out("%QX0.5"),
        "bottle at the filler: valve and pump run"
    );
    r.run(4.0);
    assert!(!r.out("%QX0.6"), "the fill time is over");
    r.hold("=FIL+FLD-B2", false);
    r.run(0.3);
    r.hold("=FIL+FLD-B2", true);
    r.run(0.3);
    assert!(r.out("%QX0.6"), "the next bottle fills again");
    r.hold("=FIL+FLD-B2", false);

    // The emergency stop drops the line and it does not restart by itself.
    r.hold("=FIL+OP-S0", true);
    r.run(0.5);
    assert!(!r.out("%QX0.0") && !r.out("%QX0.4"), "emergency stop");
    r.hold("=FIL+OP-S0", false);
    r.run(0.5);
    assert!(!r.out("%QX0.0"), "released: still stopped until START");

    // A breaker switched off takes its "ok" away and the line stops.
    r.hold("=FIL+OP-S1", true);
    r.run(0.3);
    r.hold("=FIL+OP-S1", false);
    r.run(0.5);
    assert!(
        r.out("%QX0.0"),
        "running before the breaker is switched off"
    );
    r.hold("=FIL+CAB-Q1", true);
    r.run(0.5);
    assert!(!r.out("%QX0.0"), "Q1 off stops the line");
}

#[test]
fn a_training_plant_is_built_from_the_io_list_of_the_plc_cabinet() {
    let entry = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "plc-cabinet")
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    (entry.build)(&mut doc).unwrap();
    let project = doc.project();
    let index = PlcIndex::build(project, Library::shared(Pack::Iec));
    let rows = index.io_rows(project);
    let built = novo_examples::plant::from_io::from_io_list(&rows)
        .expect("the cabinet has digital channels");
    let digital = rows
        .iter()
        .filter(|r| !r.signal.is_empty() && r.address.is_some())
        .filter(|r| {
            !matches!(
                r.kind,
                novo_plc::ChannelType::AnalogInput | novo_plc::ChannelType::AnalogOutput
            )
        })
        .count();
    assert!(digital > 0);
    assert_eq!(
        built.plant.block_names().len() + built.gaps.iter().filter(|g| g.address.is_some()).count(),
        digital
            + built
                .gaps
                .iter()
                .filter(|g| g.reason.contains("analog") && g.address.is_some())
                .count(),
        "every digital row is a block or a named gap: {:?}",
        built.gaps
    );
}

/// The contactors of `tags` that are energised: what really runs, whatever the program says.
fn contactors(r: &Rig, tags: &[&str]) -> Vec<String> {
    let settled = r.sim.settled().expect("stepped");
    tags.iter()
        .filter(|t| {
            r.symbols_of(t)
                .iter()
                .any(|s| settled.energized.contains(s))
        })
        .map(|t| t.to_string())
        .collect()
}

fn press(r: &mut Rig, tag: &str) {
    r.hold(tag, true);
    r.run(0.3);
    r.hold(tag, false);
    r.run(0.5);
}

/// After an emergency stop, a tripped breaker or overload, or a lost supply, putting things back
/// must not start anything; only a reset (where the program latches) and a new Start do.
#[test]
fn nothing_restarts_by_itself_on_the_plc_cabinet() {
    const LINE: [&str; 2] = ["=PLC+CAB-K21", "=PLC+CAB-K22"];
    // Incoming breaker, input and output supply branches, mixer thermistor.
    for trip in ["=PLC+CAB-Q1", "=PLC+CAB-Q12", "=PLC+CAB-Q13", "=PLC+FLD-B8"] {
        let mut r = Rig::new("plc-cabinet");
        r.run(0.5);
        press(&mut r, "=PLC+OP-S1");
        assert_eq!(contactors(&r, &LINE), LINE, "{trip}: the line runs");
        r.hold(trip, true);
        r.run(1.0);
        r.hold(trip, false);
        r.run(1.0);
        assert!(
            contactors(&r, &LINE).is_empty(),
            "{trip}: restarted by itself"
        );
        press(&mut r, "=PLC+OP-S1");
        assert!(
            contactors(&r, &LINE).is_empty(),
            "{trip}: ran without a reset"
        );
        press(&mut r, "=PLC+OP-S3");
        assert!(
            contactors(&r, &LINE).is_empty(),
            "{trip}: the reset started it"
        );
        press(&mut r, "=PLC+OP-S1");
        assert_eq!(
            contactors(&r, &LINE),
            LINE,
            "{trip}: reset and Start run it"
        );
    }
}

#[test]
fn nothing_restarts_by_itself_on_the_filling_line() {
    const LINE: [&str; 5] = [
        "=FIL+CAB-K1",
        "=FIL+CAB-K2",
        "=FIL+CAB-K3",
        "=FIL+CAB-K4",
        "=FIL+CAB-K5",
    ];
    // Emergency stop, main and control breakers, input and output supply branches, and the motor
    // protection of each drive.
    for trip in [
        "=FIL+OP-S0",
        "=FIL+CAB-Q0",
        "=FIL+CAB-Q10",
        "=FIL+CAB-Q22",
        "=FIL+CAB-Q23",
        "=FIL+CAB-Q1",
        "=FIL+CAB-Q2",
        "=FIL+CAB-Q3",
        "=FIL+CAB-Q4",
        "=FIL+CAB-Q5",
    ] {
        let mut r = Rig::new("bottle-filling-line");
        r.hold("=FIL+OP-S4", true);
        r.run(0.5);
        press(&mut r, "=FIL+OP-S1");
        assert_eq!(contactors(&r, &LINE), LINE, "{trip}: the line runs");
        r.hold(trip, true);
        r.run(1.0);
        r.hold(trip, false);
        r.run(1.0);
        assert!(
            contactors(&r, &LINE).is_empty(),
            "{trip}: restarted by itself"
        );
        press(&mut r, "=FIL+OP-S1");
        assert_eq!(contactors(&r, &LINE), LINE, "{trip}: a new Start runs it");
    }
}

/// Only a new press of Start runs a line: a button held, or stuck, while the fault is reset or the
/// emergency stop released starts nothing.
#[test]
fn a_held_start_does_not_run_either_line() {
    let mut r = Rig::new("plc-cabinet");
    r.run(0.5);
    r.hold("=PLC+FLD-B8", true);
    r.run(0.5);
    r.hold("=PLC+FLD-B8", false);
    r.hold("=PLC+OP-S1", true);
    r.run(0.5);
    press(&mut r, "=PLC+OP-S3");
    r.run(1.0);
    assert!(contactors(&r, &["=PLC+CAB-K21", "=PLC+CAB-K22"]).is_empty());
    r.hold("=PLC+OP-S1", false);
    r.run(0.5);
    press(&mut r, "=PLC+OP-S1");
    assert!(!contactors(&r, &["=PLC+CAB-K21"]).is_empty());

    let mut r = Rig::new("bottle-filling-line");
    r.hold("=FIL+OP-S4", true);
    r.run(0.5);
    r.hold("=FIL+OP-S0", true);
    r.run(0.5);
    r.hold("=FIL+OP-S1", true);
    r.run(0.5);
    r.hold("=FIL+OP-S0", false);
    r.run(1.0);
    assert!(contactors(&r, &["=FIL+CAB-K1", "=FIL+CAB-K5"]).is_empty());
    r.hold("=FIL+OP-S1", false);
    r.run(0.5);
    press(&mut r, "=FIL+OP-S1");
    assert!(!contactors(&r, &["=FIL+CAB-K1"]).is_empty());
}
