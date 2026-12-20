//! The three plant examples (roller door, conveyor line, filling line) build
//! clean and are complete: every wire routed through the ducts, a laid-out
//! cabinet, heat, drilling, a parts list without gaps.

use novo_core::{DeviceTag, Document, Result as ModelResult};
use novo_layout::model::load;
use novo_thermal::bridge::{BridgeOptions, scenario_from_project};
use novo_thermal::{Options, simulate_steady_with};

type Build = fn(&mut Document) -> ModelResult<novo_core::ChangeSet>;

const NEW: &[(&str, Build)] = &[
    (
        "door",
        crate::app::example::door::build_door_example as Build,
    ),
    (
        "conveyor",
        crate::app::example::conveyor::build_conveyor_example as Build,
    ),
    (
        "filling",
        crate::app::example::filling::build_filling_example as Build,
    ),
];

fn built(build: Build) -> Document {
    let mut doc = Document::default();
    build(&mut doc).unwrap();
    doc
}

fn cabinet(doc: &Document) -> novo_core::StructureId {
    let tag = DeviceTag::parse("+CAB").unwrap();
    doc.project()
        .structures()
        .find(|s| s.tag == tag)
        .expect("a cabinet")
        .id
}

#[test]
fn the_new_examples_open_without_a_warning_or_an_error() {
    for (name, build) in NEW {
        let doc = built(*build);
        let bad: Vec<_> = novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| p.severity != novo_checks::Severity::Info)
            .map(|p| format!("{:?}: {}", p.severity, p.message))
            .collect();
        assert!(bad.is_empty(), "{name}: {bad:#?}");
    }
}

#[test]
fn the_new_examples_have_every_device_placed_and_every_wire_routed() {
    for (name, build) in NEW {
        let doc = built(*build);
        let p = doc.project();
        let cab = cabinet(&doc);
        let layout = load(p, cab).expect("a plate");
        assert!(
            !layout.ducts.is_empty() && !layout.rails.is_empty(),
            "{name}"
        );
        let overlaps = novo_layout::duct_overlaps(&layout.ducts, &layout.rails, &layout.placements);
        assert!(overlaps.is_empty(), "{name}: {overlaps:?}");
        let placed: std::collections::BTreeSet<u64> =
            layout.placements.iter().map(|q| q.id).collect();
        let loc = DeviceTag::parse("+CAB").unwrap().location;
        for d in p.devices() {
            if d.tag.location == loc {
                assert!(placed.contains(&d.id.raw()), "{name}: {} not placed", d.tag);
            }
        }
        let routed = novo_routing::model::route_project(p);
        println!(
            "{name}: {} routes, {} unrouted, {} cross legs, {} unknown height, {} estimated",
            routed.routes.len(),
            routed.unrouted.len(),
            routed.cross_legs.len(),
            routed.unknown_height.len(),
            routed.estimated.len()
        );
        for (_, plan) in &routed.plans {
            println!("{name}: plan problems {:?}", plan.problems);
        }
        // Every wire between two devices of the cabinet is routed. (Wires
        // to the field devices leave the plate and wires to potential feeds
        // are drawing conventions; neither has a route on the plate.)
        let in_cabinet = |pin: novo_core::PinRef| {
            novo_routing::model::device_of_pin(p, pin)
                .and_then(|d| p.device(d))
                .is_some_and(|d| d.tag.location == loc)
        };
        let missing: Vec<_> = novo_routing::model::wire_connections(p)
            .into_iter()
            .filter(|c| in_cabinet(c.from) && in_cabinet(c.to))
            .filter(|c| routed.unrouted.contains(&c.id))
            .map(|c| c.id)
            .collect();
        assert!(missing.is_empty(), "{name}: unrouted {missing:?}");
        let inside = novo_routing::model::wire_connections(p)
            .into_iter()
            .filter(|c| in_cabinet(c.from) && in_cabinet(c.to))
            .count();
        assert!(inside >= 10, "{name}: only {inside} cabinet wires");
    }
}

#[test]
fn the_new_examples_have_heat_inside_limits_drilling_and_a_parts_list_without_gaps() {
    use novo_reports::Report;
    for (name, build) in NEW {
        let doc = built(*build);
        let cab = cabinet(&doc);
        let layout = load(doc.project(), cab).expect("a plate");
        assert!(
            !novo_layout::drill::drill_table(&layout, &[])
                .summary()
                .is_empty(),
            "{name}: no drilling"
        );
        let bridge = scenario_from_project(doc.project(), cab, &BridgeOptions::default())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let result = simulate_steady_with(
            &bridge.scenario,
            Options {
                bands: false,
                advice: false,
            },
        )
        .unwrap();
        let tightest = result
            .devices
            .iter()
            .filter_map(|d| d.margin_k)
            .fold(f64::INFINITY, f64::min);
        assert!(tightest >= 0.0, "{name}: tightest margin {tightest:.1} K");
        let out = novo_reports::BillOfMaterials.generate(doc.project());
        let sections: Vec<_> = out
            .sections
            .iter()
            .map(|s| (s.key.clone(), s.rows.len()))
            .collect();
        assert!(
            sections.iter().any(|(k, n)| k == "parts" && *n >= 10),
            "{name}: {sections:?}"
        );
        assert!(
            sections.iter().all(|(k, _)| k != "without_parts"),
            "{name}: {sections:?}"
        );
    }
}

/// Union-find over wire ends: the net of every pin, junction and potential.
struct Nets {
    parent: std::collections::HashMap<(u8, u64, u16), (u8, u64, u16)>,
}

type Node = (u8, u64, u16);

impl Nets {
    fn find(&mut self, n: Node) -> Node {
        let p = *self.parent.entry(n).or_insert(n);
        if p == n {
            return n;
        }
        let r = self.find(p);
        self.parent.insert(n, r);
        r
    }
    fn union(&mut self, a: Node, b: Node) {
        let (a, b) = (self.find(a), self.find(b));
        self.parent.insert(a, b);
    }
    fn of(p: &novo_core::Project) -> Nets {
        use novo_core::{Endpoint, SymbolRole};
        let node = |e: &Endpoint| -> Node {
            match e {
                Endpoint::Pin { symbol, pin } => (0, symbol.raw(), *pin),
                Endpoint::Junction { junction } => (1, junction.raw(), 0),
                _ => (9, 0, 0),
            }
        };
        let mut nets = Nets {
            parent: Default::default(),
        };
        for w in p.wires() {
            nets.union(node(&w.from), node(&w.to));
        }
        let mut points: std::collections::BTreeMap<String, u64> = Default::default();
        for s in p.symbols() {
            if let SymbolRole::PotentialFeed { potential } = s.role {
                nets.union((0, s.id.raw(), 0), (2, potential.raw(), 0));
            }
            // Every interruption point of one name is one node.
            if let SymbolRole::Interruption { name } = &s.role {
                let next = u64::try_from(points.len()).expect("few names");
                let index = *points.entry(name.clone()).or_insert(next);
                nets.union((0, s.id.raw(), 0), (3, index, 0));
            }
        }
        nets
    }
}

/// For each phase (the net feeding a pole of `contactor`), the net its pole
/// leaves on. Poles are pin pairs (0,1), (2,3), (4,5).
fn pole_map(
    p: &novo_core::Project,
    nets: &mut Nets,
    tag: &str,
) -> std::collections::BTreeMap<Node, Node> {
    let device = p.devices_by_tag(&DeviceTag::parse(tag).unwrap())[0];
    let main = p
        .symbols_of_device(device)
        .into_iter()
        .find(|s| s.pins.len() == 6)
        .expect("the main contacts");
    (0..3)
        .map(|i| {
            let a = nets.find((0, main.id.raw(), 2 * i));
            let b = nets.find((0, main.id.raw(), 2 * i + 1));
            (a, b)
        })
        .collect()
}

/// Two contactors reverse a motor when the same three phases reach the same
/// three output nets with exactly two of them exchanged.
fn assert_reverses(p: &novo_core::Project, forward: &str, backward: &str) {
    let mut nets = Nets::of(p);
    let f = pole_map(p, &mut nets, forward);
    let b = pole_map(p, &mut nets, backward);
    assert_eq!(f.len(), 3, "{forward}: three phases");
    assert_eq!(
        f.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "same three phases"
    );
    let outs = |m: &std::collections::BTreeMap<Node, Node>| {
        m.values()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(outs(&f), outs(&b), "both reach the same three output nets");
    assert_eq!(outs(&f).len(), 3, "three separate output nets");
    let same = f.iter().filter(|(k, v)| b[*k] == **v).count();
    assert_eq!(
        same, 1,
        "exactly one phase keeps its output, two are swapped"
    );
}

#[test]
fn the_door_contactors_reverse_the_motor() {
    let doc = built(crate::app::example::door::build_door_example as Build);
    assert_reverses(doc.project(), "=DOR+CAB-K1", "=DOR+CAB-K2");
}

#[test]
fn the_hoist_contactors_reverse_the_motor() {
    let doc = built(crate::app::example::hoist_basic::build_hoist_basic_example as Build);
    assert_reverses(doc.project(), "=HST+CAB-K1", "=HST+CAB-K2");
}

#[test]
fn the_site_cabinet_sections_are_one_row_and_the_control_link_crosses_the_walls() {
    let doc = built(crate::app::example::site::build_site_example);
    let p = doc.project();
    let rows = novo_routing::lineup::rows(p);
    assert_eq!(rows.len(), 1, "one row");
    assert_eq!(rows[0].1.len(), 7, "seven sections");
    // Every neighbouring pair has a transit with known widths (the sections chose enclosures), so a
    // wire added between them gets an exact length.
    for pair in rows[0].1.windows(2) {
        let t = novo_routing::lineup::transit(p, pair[0].1, pair[1].1).expect("neighbours");
        assert_eq!((t.walls, t.between.len(), t.estimate), (1, 0, false));
        assert!(novo_routing::lineup::link_point(p, pair[0].1, true).is_some());
    }
    let far = novo_routing::lineup::transit(p, rows[0].1[0].1, rows[0].1[6].1).unwrap();
    assert_eq!((far.walls, far.between.len()), (6, 5));
    // The feeds: every feeder section is fed from the incoming one through the walls (the plate
    // shows the wires of every potential, not only the 24 V control link).
    let routed = novo_routing::model::route_project(p);
    assert_eq!(
        routed.transits.len(),
        48,
        "eight wires (supply and the 24 V control link) to each of six sections"
    );
    for (id, t) in &routed.transits {
        assert!(!routed.unrouted.contains(id), "wire {id} is routed");
        assert!(!t.estimate, "the sections have chosen enclosures");
        assert!(routed.whole_length(*id).unwrap() > t.length_mm);
    }
    let far = routed.transits.values().map(|t| t.walls).max();
    assert_eq!(far, Some(6), "the last section is six walls away");
}
