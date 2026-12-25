//! A generated lineup feeder starts from its push button, stays in, and drops out when its
//! motor protection is switched off: the breaker's auxiliary contact in the control circuit has to
//! agree with the simulation (a 13-14 contact is closed while the breaker is on).

use std::collections::BTreeSet;

use novo_core::{Document, Project, SymbolId};
use novo_sim::cog::CogBench;
use novo_sim::{Clock, Faults, PoleState, loads_on, rest_state};

fn symbols_of(project: &Project, product: &str) -> Vec<SymbolId> {
    let device = project
        .devices()
        .find(|d| d.tag.product.first().is_some_and(|p| p == product))
        .unwrap_or_else(|| panic!("no device {product}"))
        .id;
    project
        .symbols()
        .filter(|s| s.device() == Some(device))
        .map(|s| s.id)
        .collect()
}

struct Rig {
    doc: Document,
    bench: CogBench,
    netlist: std::sync::Arc<novo_core::Netlist>,
    rest: PoleState,
    hand: PoleState,
    clock: Clock,
    held: BTreeSet<SymbolId>,
    last: Option<novo_sim::Settled>,
}

impl Rig {
    fn new(doc: Document) -> Rig {
        let project = doc.project();
        let mut bench = CogBench::new();
        bench.sync(project, &|_| Err("no files".into()));
        let rest = rest_state(project);
        let rig = Rig {
            netlist: project.netlist(),
            hand: rest.clone(),
            rest,
            bench,
            clock: Clock::new(),
            held: BTreeSet::new(),
            last: None,
            doc,
        };
        let mut rig = rig;
        rig.run(0.3);
        rig
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as usize {
            let s = self.bench.run(
                self.doc.project(),
                &self.netlist,
                &self.hand,
                &BTreeSet::new(),
                &self.held,
                &mut self.clock,
                &Faults::default(),
                0.02,
            );
            self.held = s.energized.clone();
            self.last = Some(s);
        }
    }

    /// Operates (`true`) or releases a hand device: its poles go to the opposite of rest.
    fn hold(&mut self, product: &str, operated: bool) {
        for s in symbols_of(self.doc.project(), product) {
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

    fn lit(&self, product: &str) -> bool {
        let s = self.last.as_ref().unwrap();
        let loads = loads_on(self.doc.project(), &self.netlist, &s.solution);
        symbols_of(self.doc.project(), product)
            .iter()
            .any(|x| loads.contains(x))
    }
}

fn one_feeder(starter: &str, kw: f64) -> Document {
    use novo_examples::lineup::{FeederRow, SupplyInput, lineup_from_rows};
    let rows = vec![FeederRow {
        name: "Fan".into(),
        count: 1,
        power_kw: kw,
        starter: starter.into(),
        control: "local".into(),
        length_m: 20.0,
        heater: false,
        spare: false,
        section: String::new(),
    }];
    let supply = SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = lineup_from_rows(&rows, &supply).unwrap();
    let mut doc = Document::new(Project::default());
    novo_examples::build::build_spec(&mut doc, &made.lineup.build_spec().unwrap()).unwrap();
    doc
}

#[test]
fn a_generated_feeder_starts_stays_in_and_trips_with_its_breaker() {
    for (starter, kw) in [("dol", 4.0), ("drive", 2.2)] {
        starts_and_trips(starter, kw);
    }
}

fn starts_and_trips(starter: &str, kw: f64) {
    let mut r = Rig::new(one_feeder(starter, kw));
    assert!(!r.lit("H11"), "{starter}: stopped at rest");
    r.hold("S112", true);
    r.run(0.4);
    r.hold("S112", false);
    r.run(0.4);
    assert!(
        r.lit("H11"),
        "{starter}: the start button pulls the contactor in and it holds"
    );
    // The motor protection switched off drops it out again.
    r.hold("Q11", true);
    r.run(0.4);
    assert!(
        !r.lit("H11"),
        "{starter}: the breaker off drops the feeder out"
    );
}
