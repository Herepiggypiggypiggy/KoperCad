//! A cabinet with many motor feeders: the planner has to size and place it, and every wire has
//! to route inside the ducts, however many feeders there are.

use novo_core::Document;
use novo_examples::spec::{DeviceSpec, Element, PageSpec, Spec, WireSpec};

/// The motor control centre example with `extra` more direct-on-line feeders (breaker,
/// contactor, three-wire motor feed through its own terminals), each on a page of its own.
fn hall_mcc(extra: usize) -> Spec {
    let mut spec = novo_examples::spec::embedded::motor_control_centre();
    let power = [
        "s70", "s71", "s72", "s83", "s74", "s76", "s85", "s87", "s89", "s91", "s97",
    ];
    let elements: Vec<Element> = spec
        .drawing
        .elements
        .iter()
        .filter(|e| e.page() == "2" && power.contains(&e.id()))
        .cloned()
        .collect();
    let wires: Vec<WireSpec> = spec
        .wiring
        .wires
        .iter()
        .filter(|w| {
            w.page == "2"
                && power.contains(&w.from.split(':').next().unwrap_or(""))
                && power.contains(&w.to.split(':').next().unwrap_or(""))
        })
        .cloned()
        .collect();
    let (q, k, m) = ("=MCC+CAB-Q1", "=MCC+CAB-K1", "=MCC+FLD-M1");
    let find = |tag: &str| {
        spec.devices
            .devices
            .iter()
            .find(|d| d.tag == tag)
            .cloned()
            .expect("device")
    };
    let (dq, dk, dm) = (find(q), find(k), find(m));
    for n in 0..extra {
        let page = format!("f{n}");
        spec.example.pages.push(PageSpec {
            properties: Default::default(),
            name: page.clone(),
            title: format!("Feeder {n}"),
            structure: "=MCC+CAB".into(),
        });
        let retag = |t: &str, from: &str, to: String| t.replace(from, to.as_str());
        let (tq, tk, tm) = (
            retag(q, "Q1", format!("Q{}", 100 + n)),
            retag(k, "K1", format!("K{}", 100 + n)),
            retag(m, "M1", format!("M{}", 100 + n)),
        );
        for (d, tag) in [(&dq, &tq), (&dk, &tk), (&dm, &tm)] {
            spec.devices.devices.push(DeviceSpec {
                tag: tag.clone(),
                ..d.clone()
            });
        }
        let id = |s: &str| format!("{s}_{n}");
        for e in &elements {
            let mut e = e.clone();
            match &mut e {
                Element::Symbol {
                    page: p,
                    id: i,
                    tag,
                    ..
                } => {
                    *p = page.clone();
                    *i = id(i);
                    *tag = if tag.as_str() == q {
                        tq.clone()
                    } else if tag.as_str() == k {
                        tk.clone()
                    } else {
                        tm.clone()
                    };
                }
                Element::Feed { page: p, id: i, .. } => {
                    *p = page.clone();
                    *i = id(i);
                }
                Element::Terminal {
                    page: p,
                    id: i,
                    name,
                    ..
                } => {
                    *p = page.clone();
                    *i = id(i);
                    *name = format!("{}{name}", 10 + n);
                }
                _ => {}
            }
            spec.drawing.elements.push(e);
        }
        for w in &wires {
            let end = |s: &str| {
                let (a, b) = s.split_once(':').unwrap();
                format!("{}:{b}", id(a))
            };
            spec.wiring.wires.push(WireSpec {
                page: page.clone(),
                from: end(&w.from),
                to: end(&w.to),
                cable: None,
                ..w.clone()
            });
        }
    }
    for s in &mut spec.example.strips {
        if s.tag.ends_with("X1") {
            s.blocks += 4 * extra;
        }
    }
    spec
}

/// Builds the hall with `extra` more feeders and returns the width of the cabinet's plate. It
/// only builds when every device is placed and every wire routes inside the ducts.
fn plate_width(extra: usize) -> f64 {
    let spec = hall_mcc(extra);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec)
        .unwrap_or_else(|e| panic!("{} feeders: {e}", 4 + extra));
    doc.project()
        .structures()
        .filter_map(|s| s.plate)
        .map(|p| p.width)
        .fold(0.0, f64::max)
}

#[test]
fn sixteen_feeders_route_in_one_enclosure() {
    // 16 feeders failed with one overfull trunk duct before the trunk was sized from the wires.
    assert!(plate_width(12) <= 1150.0);
}

#[test]
fn sixty_feeders_route_in_a_line_up() {
    // Wider than any single stock enclosure's plate (1150 mm).
    assert!(plate_width(56) > 1150.0);
}
