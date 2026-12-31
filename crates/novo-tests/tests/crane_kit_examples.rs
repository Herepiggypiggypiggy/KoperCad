//! The crane examples of the crane kit (`addons/crane-kit/pack/data/examples/<id>/`, kind
//! `example`): the program no longer carries them, the kit is their home. Each loads and builds
//! through the add-on reader, and the scorecard sees it through `novo_examples::external_registry`.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 7] = [
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

/// Examples the crane generator wrote (`crane_profile::run`): spec files, a README and goldens.
const GENERATED: [&str; 1] = ["default-crane"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, base, out);
        } else {
            out.push(p.strip_prefix(base).unwrap().to_owned());
        }
    }
}

#[test]
fn the_kit_examples_build_through_the_add_on_reader_and_are_on_the_scorecard() {
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let mut list = Vec::new();
        files(&kit, &kit, &mut list);
        assert!(list.len() >= 8, "{id}: the folder looks empty");
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(ex.id, id);
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project().devices().count() > 20,
            "{id}: too few devices"
        );
    }
    let ids: Vec<&str> = novo_examples::all_examples(&root())
        .iter()
        .map(|s| s.id)
        .collect();
    for id in IDS {
        assert!(ids.contains(&id), "{id} is not on the scorecard");
    }
}

#[test]
fn the_generated_kit_examples_build_and_are_on_the_scorecard() {
    for id in GENERATED {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(ex.id, id);
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project().devices().count() > 50,
            "{id}: too few devices"
        );
        // Built as the registry builds it: the drawing, then the planning values (walk row AC-12).
        novo_examples::calc_inputs::complete(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
        // The goldens are what the pack builds now (`example update-golden`).
        let mut committed: Vec<String> = std::fs::read_dir(kit.join("golden"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        committed.sort();
        let now = novo_examples::gates::golden_files(doc.project());
        assert_eq!(committed, now.keys().cloned().collect::<Vec<_>>(), "{id}");
        for (name, text) in now {
            let golden = std::fs::read_to_string(kit.join("golden").join(&name)).unwrap();
            assert!(
                golden.replace("\r\n", "\n") == text,
                "{id}: golden/{name} is out of date: example update-golden {id}"
            );
        }
        let ids: Vec<&str> = novo_examples::all_examples(&root())
            .iter()
            .map(|s| s.id)
            .collect();
        assert!(ids.contains(&id), "{id} is not on the scorecard");
    }
}

#[test]
fn the_default_crane_has_its_cabinet_on_the_plate_and_stands_still_at_rest() {
    let kit = root().join("addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", "default-crane/example.toml", &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    let project = doc.project();
    let unplaced: Vec<_> = novo_checks::check(project)
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::UnplacedDevice)
        .map(|p| p.message)
        .collect();
    assert!(unplaced.is_empty(), "{unplaced:?}");

    let netlist = project.netlist();
    let poles = novo_sim::rest_state(project);
    let none = Default::default();
    let rest = novo_sim::settle(project, &netlist, &poles, &none, &none);
    let running = |settled: &novo_sim::Settled| {
        novo_sim::device_states(project, &netlist, settled)
            .motors
            .values()
            .filter(|r| matches!(r, novo_sim::MotorRun::Running { .. }))
            .count()
    };
    assert_eq!(running(&rest), 0, "a motor runs with nothing pressed");
    // Monitoring relays (motor thermistors, load cell) are pulled in whenever the control supply
    // is healthy; no contactor or brake may be.
    let on: Vec<_> = rest
        .energized
        .iter()
        .filter_map(|s| project.symbol(*s))
        .filter(|s| {
            let kind = &s.symbol.0;
            !kind.ends_with("/ptc_relay") && !kind.ends_with("/load_cell_relay")
        })
        .map(|s| s.symbol.0.clone())
        .collect();
    assert!(on.is_empty(), "a coil or brake is on at rest: {on:?}");

    // The hoist still turns when the main contactor and two of its own are pulled in by hand.
    let coils = |prefix: &str| -> Vec<novo_core::SymbolId> {
        project
            .symbols()
            .filter(|s| {
                novo_sim::is_coil(s)
                    && s.device()
                        .and_then(|d| project.get::<novo_core::Device>(d))
                        .is_some_and(|d| d.tag.to_string().starts_with(prefix))
            })
            .map(|s| s.id)
            .collect()
    };
    let main = coils("=WCTL+A1P1-Q");
    let hoist = coils("=V1HST+A1P1-Q");
    let turns = hoist.iter().enumerate().any(|(i, a)| {
        hoist.iter().skip(i + 1).any(|b| {
            let forced = main.iter().copied().chain([*a, *b]).collect();
            let settled = novo_sim::settle(project, &netlist, &poles, &forced, &none);
            running(&settled) == 1
        })
    });
    assert!(turns, "no pair of hoist contactors turns the hoist motor");
}

/// Two phases that only reach the hoist page through the poles of the main contactor (L1.1 and
/// L3.1) are refused by the wire tool before the wire is drawn, like two defined feeds.
#[test]
fn the_wire_tool_refuses_joining_two_carried_phases_on_the_hoist_page() {
    use novo_core::{Endpoint, Point};
    use novo_editor::{clash::clash_between, geometry::Target};
    let id = "crane-cabinet";
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    let project = doc.project();
    let q11 = project
        .symbols()
        .find(|s| {
            s.device()
                .and_then(|d| project.device(d))
                .is_some_and(|d| d.tag.to_string().ends_with("-Q11"))
        })
        .expect("Q11")
        .id;
    let pin = |n: u16| Target::Endpoint(Endpoint::pin(q11, n), Point::new(0.0, 0.0));
    let nl = project.netlist();
    for n in [0, 2, 4] {
        let net = nl.net_of(Endpoint::pin(q11, n)).unwrap();
        eprintln!(
            "pin {n}: {:?} {:?}",
            nl.net(net).potentials,
            nl.net(net).endpoints.len()
        );
    }
    let clash = clash_between(project, pin(0), pin(4)).expect("L1.1 to L3.1 is refused");
    let mut names = [clash.a.name.clone(), clash.b.name.clone()];
    names.sort();
    assert_eq!(names, ["L1", "L3"]);
}

/// The control transformer takes its supply from behind the main switch -Q0. A supply arrow drawn
/// at the transformer's breaker makes a second source in front of the switch, so the 48 V side
/// stayed live with -Q0 open (ledger B7-26). The transformer's primary net may therefore define no
/// potential of its own and must be reached through the switch's poles.
#[test]
fn the_control_transformer_is_fed_from_behind_the_main_switch() {
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let p = doc.project();
        let netlist = p.netlist();
        let mut seen = 0;
        for s in p.symbols() {
            let tag = s
                .device()
                .and_then(|d| p.device(d))
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            if !tag.ends_with("-Q1") || s.pin_index("3").is_none() {
                continue;
            }
            seen += 1;
            for pin in ["1", "3"] {
                let net = netlist
                    .net_of(novo_core::Endpoint::pin(s.id, s.pin_index(pin).unwrap()))
                    .map(|n| netlist.net(n))
                    .unwrap_or_else(|| panic!("{id}: {tag} {pin} is not wired"));
                let on_arrow = net.endpoints.iter().any(|e| match e {
                    novo_core::Endpoint::Pin { symbol, .. } => p.symbol(*symbol).is_some_and(|x| {
                        matches!(x.role, novo_core::SymbolRole::PotentialFeed { .. })
                    }),
                    _ => false,
                });
                assert!(
                    !on_arrow,
                    "{id}: {tag} {pin} sits on a supply arrow in front of the main switch"
                );
                // Behind the switch the net carries the name of its phase; further on it
                // only carries what reaches it through a switch.
                let on_the_switch = net.endpoints.iter().any(|e| {
                    e.as_pin()
                        .and_then(|pin| p.pin_designation(pin))
                        .is_some_and(|d| {
                            ["-Q0:2", "-Q0:4", "-Q0:6"]
                                .iter()
                                .any(|load| d.ends_with(load))
                        })
                });
                assert!(
                    on_the_switch || !net.reachable.is_empty(),
                    "{id}: {tag} {pin} is not fed through any switch"
                );
            }
        }
        assert!(seen >= 1, "{id}: no transformer breaker -Q1 found");
    }
}

/// The hoist motor circuit behind -Q11 keeps one section from the breaker to the motor: no lead
/// of 0.75 mm² behind a breaker set for the fast winding (ledger B7-40). The speed contactors'
/// outputs and the motor's winding pins are checked; the built-in tables start at 1.5 mm², so a
/// thinner lead cannot be shown adequate at all, and 2.5 mm² matches the motor cable's cores.
#[test]
fn the_hoist_motor_leads_behind_the_motor_breaker_are_not_thinner_than_the_rest() {
    for id in IDS {
        if id == "crane-cabinet-vfd-hoist" {
            continue;
        }
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let p = doc.project();
        let mut seen = 0;
        for w in p.wires() {
            for end in [w.from, w.to] {
                let novo_core::Endpoint::Pin { symbol, pin } = end else {
                    continue;
                };
                let Some(s) = p.symbol(symbol) else { continue };
                let tag = s
                    .device()
                    .and_then(|d| p.device(d))
                    .map(|d| d.tag.to_string())
                    .unwrap_or_default();
                let name = s.pins.get(usize::from(pin)).map(|x| x.name.as_str());
                let motor = tag.ends_with("-M11")
                    && matches!(name, Some("1U" | "1V" | "1W" | "2U" | "2V" | "2W"));
                let contactor = (tag.ends_with("-K13") || tag.ends_with("-K14"))
                    && matches!(name, Some("2" | "4" | "6"));
                if motor || contactor {
                    seen += 1;
                    assert!(
                        w.cross_section_mm2.is_some_and(|x| x >= 2.5),
                        "{id}: a lead at {tag} {name:?} is {:?} mm2",
                        w.cross_section_mm2
                    );
                }
            }
        }
        assert!(seen >= 12, "{id}: only {seen} motor leads found");
    }
}

/// The generated crane sizes its power wires: the wires at the main switch carry the sum of the
/// motions and are at least as thick as any motion's, and the leads at a motor's winding pins are
/// thicker than the 1.5 mm2 default (the settings are 12 A and more). Before, the generator wrote
/// no section at all and every wire stayed at the default, so no check could judge one.
#[test]
fn the_generated_crane_sizes_its_power_wires_from_the_protection() {
    let id = "default-crane";
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
        .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
    let p = doc.project();
    let section_at = |key: &str| -> Vec<f64> {
        let mut out = Vec::new();
        for w in p.wires() {
            for end in [w.from, w.to] {
                let novo_core::Endpoint::Pin { symbol, .. } = end else {
                    continue;
                };
                if p.symbol(symbol).is_some_and(|s| s.symbol.0.contains(key)) {
                    out.push(w.cross_section_mm2.unwrap_or(1.5));
                }
            }
        }
        out
    };
    let switch = section_at("main_switch_3p");
    let breakers = section_at("motor_protection_breaker");
    let motors = section_at("motor_3ph");
    assert!(!switch.is_empty() && !breakers.is_empty() && !motors.is_empty());
    let thickest_motion = breakers.iter().cloned().fold(0.0, f64::max);
    assert!(
        switch.iter().all(|s| *s >= thickest_motion),
        "main switch {switch:?} thinner than a motion {breakers:?}"
    );
    assert!(
        motors.iter().filter(|s| **s <= 1.5).count() <= 8,
        "motor wires stayed at the default section: {motors:?}"
    );
}

/// Everything of a kit crane example is drawn inside the page frame (PW-B-081): symbol origins
/// and wire corners keep the frame margin plus half a symbol from the page edge. The
/// generated `default-crane` is the crane pages thread's and is not held to this here.
#[test]
fn the_kit_examples_draw_inside_the_page_frame() {
    const MARGIN: f64 = 10.0;
    const SYMBOL: f64 = 4.0;
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap();
        let p = doc.project();
        let size = |page| p.page(page).unwrap().format.size_mm();
        for s in p.symbols() {
            let (w, h) = size(s.page);
            let o = s.placement.origin;
            assert!(
                o.x >= MARGIN && o.x <= w - MARGIN - SYMBOL && o.y >= MARGIN && o.y <= h - MARGIN,
                "{id}: symbol {:?} at ({}, {}) is outside the page frame",
                s.id,
                o.x,
                o.y
            );
        }
        for wire in p.wires() {
            let (w, h) = size(wire.page);
            for c in &wire.route {
                assert!(
                    c.x >= MARGIN && c.x <= w - MARGIN && c.y >= MARGIN && c.y <= h - MARGIN,
                    "{id}: wire {:?} corner ({}, {}) is outside the page frame",
                    wire.id,
                    c.x,
                    c.y
                );
            }
        }
    }
}

/// The radio of every crane example that has one ships bound to the receiver pins (PW-B-103):
/// "Bind by pin names" binds one receiver by the profile's flat pin list, which the three-receiver
/// cabinet cannot satisfy.
#[test]
fn the_crane_cabinet_ships_its_radio_bound() {
    let text = std::fs::read_to_string(
        root().join("addons/crane-kit/pack/data/examples/crane-cabinet/example.toml"),
    )
    .unwrap();
    assert!(text.contains("profile = \"generic-radio-3x2\""));
    assert_eq!(text.matches("[[binding]]").count(), 14);
    for pin in ["=CRN+CAB-A1:M1", "=CRN+CAB-A1:E1"] {
        assert!(text.contains(pin), "{pin}");
    }
    // Bridge and crab signals go to their own receiver modules.
    assert!(text.contains("=CRN+CAB-A2:"));
    assert!(text.contains("=CRN+CAB-A3:"));
}

/// The cable list of the generated crane says where every motor cable goes, and prints no length
/// nobody has stated.
#[test]
fn the_generated_crane_motor_cables_name_their_far_end() {
    let id = "default-crane";
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
        .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
    let screens = novo_cables::cable_screens(doc.project());
    let motors: Vec<_> = screens.iter().filter(|s| s.tag.contains("-WM")).collect();
    assert!(!motors.is_empty());
    for s in &motors {
        assert!(
            !s.from.is_empty() && !s.to.is_empty(),
            "{}: {} -> {}",
            s.tag,
            s.from,
            s.to
        );
    }
    for s in &screens {
        assert_ne!(s.length_m, Some(0.0), "{} has a length of 0 m", s.tag);
    }
}
