//! What a bathroom on a floor plan says about the circuit that feeds it: an
//! RCD of 30 mA or less, unless it is SELV or PELV (at most 50 V AC or 120 V
//! DC, NEN 1010 701.415.1). Each limit is tried on both sides.

use novo_checks::plan::{self, wet};
use novo_core::*;

struct Feed {
    kind: PotentialKind,
    volts: Option<f64>,
}

const fn dc(volts: f64) -> Feed {
    Feed {
        kind: PotentialKind::DcPositive,
        volts: Some(volts),
    }
}

const fn ac(volts: f64) -> Feed {
    Feed {
        kind: PotentialKind::Line,
        volts: Some(volts),
    }
}

fn pins() -> Vec<Pin> {
    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 8.0, 0.0)]
}

/// A breaker `-F1` fed by `line`, with a lamp on the board and a socket in a
/// bath's zone 2 on the plan; `load` is a potential on the breaker's far side.
fn bathroom(line: Feed, load: Option<Feed>, rated: bool, rcd_ma: Option<f64>) -> Vec<String> {
    let mut doc = Document::default();
    let (plan_page, socket, breaker) = doc
        .transact("Draw", |tx| {
            let board = tx.add_page("1")?;
            let potential = |tx: &mut Tx<'_>, name: &str, feed: &Feed| {
                let id = tx.add_potential(name, feed.kind)?;
                let volts = feed.volts;
                tx.update::<Potential>(id, |p| p.voltage = volts)?;
                Ok::<_, ModelError>(id)
            };
            let supply = potential(tx, "IN", &line)?;
            let q = tx.add_device(DeviceTag::product("F1"), "")?;
            if rated {
                tx.set_property(q, "rated_current_a", Some(Value::Float(16.0)))?;
            }
            if let Some(ma) = rcd_ma {
                tx.set_property(q, "rcd_ma", Some(Value::Float(ma)))?;
            }
            let device = |d| SymbolRole::Device {
                device: d,
                main: true,
            };
            let breaker = tx.place_symbol(
                board,
                "iec/protection/mcb_1p",
                Placement::at(Point::new(0.0, 0.0)),
                pins(),
                device(q),
            )?;
            tx.update::<SymbolInstance>(breaker, |s| s.pass_through = vec![vec![0, 1]])?;
            let feed = tx.place_symbol(
                board,
                "t/feed",
                Placement::at(Point::new(0.0, -20.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: supply },
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(breaker, 0))?;
            let lamp = tx.add_device(DeviceTag::product("H1"), "")?;
            let lamp = tx.place_symbol(
                board,
                "t/lamp",
                Placement::at(Point::new(0.0, 20.0)),
                pins(),
                device(lamp),
            )?;
            let wire = tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(lamp, 0))?;
            if let Some(load) = &load {
                let far = potential(tx, "OUT", load)?;
                tx.update::<Wire>(wire, |w| w.potential = Some(far))?;
            }
            let plan_page = tx.add_page("2")?;
            let socket = tx.add_device(DeviceTag::product("XS1"), "")?;
            let socket = tx.place_symbol(
                plan_page,
                "iec/installation/socket",
                Placement::at(Point::new(50.0, 20.0)),
                Vec::new(),
                device(socket),
            )?;
            Ok((plan_page, socket, q))
        })
        .expect("draw")
        .0;
    doc.execute(plan::set_scale(plan_page, 50.0))
        .expect("scale");
    let bath = wet::Wet::Tray {
        a: (10.0, 10.0),
        b: (44.0, 25.0),
    };
    doc.execute(wet::set_wet(plan_page, &[bath])).expect("bath");
    for command in plan::assign(&[socket], Some(breaker)) {
        doc.execute(command).expect("assign");
    }
    wet::problems(doc.project())
        .into_iter()
        .map(|p| p.0)
        .filter(|t| t.starts_with("F1: "))
        .collect()
}

fn says(notes: &[String], what: &str) -> bool {
    notes.len() == 1 && notes[0].contains(what)
}

const HIGH: &str = "above extra-low voltage (over 50 V AC or 120 V DC)";
const NO_RCD: &str = "without an RCD of 30 mA or less";
const UNCHECKED: &str = "check that it has an RCD of 30 mA or less";

#[test]
fn a_mains_bathroom_circuit_needs_a_30_ma_rcd() {
    assert!(says(&bathroom(ac(230.0), None, true, None), NO_RCD));
    assert!(bathroom(ac(230.0), None, true, Some(30.0)).is_empty());
    assert!(says(&bathroom(ac(230.0), None, true, Some(31.0)), NO_RCD));
}

#[test]
fn an_unchecked_mains_circuit_says_so_unless_its_own_rcd_is_30_ma() {
    assert!(says(&bathroom(ac(230.0), None, false, None), UNCHECKED));
    assert!(says(
        &bathroom(ac(230.0), None, false, Some(31.0)),
        UNCHECKED
    ));
    assert!(bathroom(ac(230.0), None, false, Some(30.0)).is_empty());
}

#[test]
fn direct_current_is_extra_low_up_to_120_v() {
    for rated in [true, false] {
        assert!(bathroom(dc(24.0), None, rated, None).is_empty());
        assert!(bathroom(dc(120.0), None, rated, None).is_empty());
        assert!(says(&bathroom(dc(121.0), None, rated, None), HIGH));
        assert!(says(&bathroom(dc(220.0), None, rated, None), HIGH));
        // The far side of the breaker counts as much as the line side.
        assert!(says(
            &bathroom(dc(121.0), Some(dc(24.0)), rated, None),
            HIGH
        ));
        assert!(says(
            &bathroom(dc(24.0), Some(dc(121.0)), rated, None),
            HIGH
        ));
    }
}

#[test]
fn alternating_current_is_extra_low_up_to_50_v() {
    for rated in [true, false] {
        assert!(bathroom(ac(50.0), None, rated, None).is_empty());
    }
    assert!(says(&bathroom(ac(51.0), None, true, None), NO_RCD));
    // Next to a direct current side, the alternating voltage still counts.
    assert!(bathroom(dc(24.0), Some(ac(50.0)), true, None).is_empty());
    assert!(says(&bathroom(dc(24.0), Some(ac(51.0)), true, None), HIGH));
}

/// A plan page at 1:50 with the given points `(symbol, tag, x, y)`, none on a
/// circuit yet.
fn page_with(
    doc: &mut Document,
    name: &str,
    points: &[(&str, &str, f64, f64)],
) -> (PageId, Vec<SymbolId>) {
    let (page, ids) = doc
        .transact("Plan", |tx| {
            let page = tx.add_page(name)?;
            let mut ids = Vec::new();
            for &(symbol, tag, x, y) in points {
                let device = tx.add_device(DeviceTag::product(tag), "")?;
                ids.push(
                    tx.place_symbol(
                        page,
                        if symbol.contains('/') {
                            symbol.to_owned()
                        } else {
                            format!("iec/installation/{symbol}")
                        }
                        .as_str(),
                        Placement::at(Point::new(x, y)),
                        Vec::new(),
                        SymbolRole::Device { device, main: true },
                    )?,
                );
            }
            Ok((page, ids))
        })
        .expect("draw")
        .0;
    doc.execute(plan::set_scale(page, 50.0)).expect("scale");
    (page, ids)
}

fn room(name: &str, from: f64, to: f64) -> plan::rooms::Room {
    plan::rooms::Room {
        name: name.into(),
        points: vec![(from, from), (to, from), (to, to), (from, to)],
    }
}

/// The note about the point with this tag, after `height` mm when given.
fn note_about(symbol: &str, at: (f64, f64), height: Option<f64>) -> Vec<String> {
    let mut doc = Document::default();
    let (page, ids) = page_with(&mut doc, "1", &[(symbol, "P1", at.0, at.1)]);
    let bath = wet::Wet::Tray {
        a: (10.0, 10.0),
        b: (44.0, 25.0),
    };
    doc.execute(wet::set_wet(page, &[bath])).expect("bath");
    for command in plan::switching::set_height(&ids, height) {
        doc.execute(command).expect("height");
    }
    wet::problems(doc.project())
        .into_iter()
        .map(|p| p.0)
        .collect()
}

#[test]
fn each_kind_of_point_hears_the_rule_of_its_zone() {
    let inside = (20.0, 20.0);
    // 11 mm of paper beside the bath is 0.55 m: zone 2.
    let beside = (55.0, 20.0);
    let one = |symbol, at, what: &str| {
        let notes = note_about(symbol, at, None);
        assert_eq!(notes, [what], "{symbol}");
    };
    for socket in ["socket", "data_outlet"] {
        one(
            socket,
            inside,
            "P1: no socket outlet in zone 1, only SELV or PELV up to 25 V AC or 60 V DC \
             with its source outside the zone (NEN 1010 701.512.102)",
        );
        one(
            socket,
            beside,
            "P1: no socket outlet in zone 2, unless it is a shaver socket, SELV or PELV \
             (NEN 1010 701.512.102)",
        );
    }
    one(
        "light_ceiling",
        inside,
        "P1: in zone 1 only a fixed light, IPX4 or better, made for the zone or on SELV or \
         PELV up to 25 V AC or 60 V DC (NEN 1010 701.550.101, 701.512.2)",
    );
    one(
        "light_ceiling",
        beside,
        "P1: in zone 2 the light needs at least IPX4 (NEN 1010 701.512.2)",
    );
    one(
        "switch_single",
        inside,
        "P1: no switch in zone 1, only SELV or PELV up to 25 V AC or 60 V DC with its source \
         outside the zone (NEN 1010 701.512.102)",
    );
    one(
        "switch_single",
        beside,
        "P1: in zone 2 the switch needs at least IPX4 (NEN 1010 701.512.2)",
    );
    assert!(note_about("junction_box", inside, None).is_empty());
    // Outside the zones, and above them: nothing.
    assert!(note_about("socket", (57.0, 20.0), None).is_empty());
    assert!(!note_about("socket", inside, Some(2250.0)).is_empty());
    assert!(note_about("socket", inside, Some(2251.0)).is_empty());
}

#[test]
fn the_edges_of_the_zones_belong_to_them() {
    let bath = wet::Wet::Tray {
        a: (10.0, 10.0),
        b: (44.0, 25.0),
    };
    assert_eq!(bath.zone((44.0, 20.0), 50.0), Some(1));
    // Half a millimetre in the room beyond the edge is zone 2 already.
    assert_eq!(bath.zone((44.01, 20.0), 50.0), Some(2));
    // 12 mm of paper is 600 mm in the room, 24 mm is 1200 mm.
    assert_eq!(bath.zone((56.0, 20.0), 50.0), Some(2));
    assert_eq!(bath.zone((56.1, 20.0), 50.0), None);
    let open = wet::Wet::Open { at: (10.0, 10.0) };
    assert_eq!(open.zone((34.0, 10.0), 50.0), Some(1));
    assert_eq!(open.zone((34.1, 10.0), 50.0), None);
    assert_eq!(bath.centre(), (27.0, 17.5));
    assert_eq!(open.centre(), (10.0, 10.0));
}

/// Two breakers without rating; the sockets at `at` hang on them in turn.
fn rcd_notes(at: &[(f64, f64)], rooms: &[plan::rooms::Room]) -> Vec<String> {
    let mut doc = Document::default();
    let breakers: Vec<DeviceId> = ["F1", "F2"]
        .iter()
        .map(|tag| {
            doc.transact("Board", |tx| {
                let q = tx.add_device(DeviceTag::product(*tag), "")?;
                let board = tx.add_page(*tag)?;
                tx.place_symbol(
                    board,
                    "iec/protection/mcb_1p",
                    Placement::at(Point::new(0.0, 0.0)),
                    pins(),
                    SymbolRole::Device {
                        device: q,
                        main: true,
                    },
                )?;
                Ok(q)
            })
            .expect("breaker")
            .0
        })
        .collect();
    let points: Vec<(&str, &str, f64, f64)> = at
        .iter()
        .zip(["XS1", "XS2"])
        .map(|(p, tag)| ("socket", tag, p.0, p.1))
        .collect();
    let (page, ids) = page_with(&mut doc, "9", &points);
    let bath = wet::Wet::Tray {
        a: (10.0, 10.0),
        b: (44.0, 25.0),
    };
    doc.execute(wet::set_wet(page, &[bath])).expect("bath");
    doc.execute(plan::rooms::set_rooms(page, rooms))
        .expect("rooms");
    for (id, breaker) in ids.iter().zip(&breakers) {
        for command in plan::assign(&[*id], Some(*breaker)) {
            doc.execute(command).expect("assign");
        }
    }
    wet::problems(doc.project())
        .into_iter()
        .map(|p| p.0)
        .filter(|t| t.contains("bathroom"))
        .map(|t| t.split(':').next().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn the_whole_room_with_a_bath_in_it_is_the_bathroom() {
    let far = (100.0, 100.0);
    let outside = (200.0, 200.0);
    // A room round the bath and the far socket, and one that does not hold the bath.
    let bathroom = room("Bath", 5.0, 120.0);
    assert_eq!(rcd_notes(&[far, outside], &[bathroom]), ["F1"]);
    assert!(rcd_notes(&[far, outside], &[]).is_empty());
    assert!(rcd_notes(&[far, outside], &[room("Hall", 90.0, 120.0)]).is_empty());
    // In a zone counts without any room.
    assert_eq!(rcd_notes(&[outside, (20.0, 20.0)], &[]), ["F2"]);
}

#[test]
fn an_rcd_of_no_residual_current_is_no_rcd() {
    assert!(says(
        &bathroom(ac(230.0), None, false, Some(0.0)),
        UNCHECKED
    ));
    assert!(bathroom(ac(230.0), None, false, Some(0.5)).is_empty());
}

#[test]
fn the_baths_of_a_page_are_kept_until_the_last_one_goes() {
    let mut doc = Document::default();
    let (page, _) = page_with(&mut doc, "1", &[]);
    let open = wet::Wet::Open { at: (5.0, 6.0) };
    doc.execute(wet::set_wet(page, &[open])).expect("set");
    assert_eq!(wet::wet(doc.project().page(page).expect("page")), [open]);
    doc.execute(wet::set_wet(page, &[])).expect("clear");
    let props = &doc.project().page(page).expect("page").properties;
    assert!(!props.contains_key(wet::KEY_WET));
}

#[test]
fn rooms_of_one_name_on_two_pages_stay_apart_in_the_materials_list() {
    let mut doc = Document::default();
    let add = |doc: &mut Document, name: &str, rooms: &[plan::rooms::Room]| {
        let (page, _) = page_with(
            doc,
            name,
            &[
                ("socket", name, 20.0, 20.0),
                ("light_ceiling", "E", 120.0, 120.0),
                ("switch_single", "S", 130.0, 130.0),
            ],
        );
        doc.execute(plan::rooms::set_rooms(page, rooms))
            .expect("rooms");
    };
    add(
        &mut doc,
        "7",
        &[room("Hall", 0.0, 40.0), room("Attic", 100.0, 140.0)],
    );
    add(&mut doc, "8", &[room("Hall", 0.0, 40.0)]);
    let rows: Vec<(String, String, f64)> = plan::materials::list(doc.project())
        .into_iter()
        .map(|l| (l.room, l.item, l.quantity))
        .collect();
    let rooms: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        rooms,
        [
            "Hall (page 7)",
            "Hall (page 7)",
            "Attic",
            "Attic",
            "Attic",
            "Hall (page 8)",
            "Hall (page 8)",
            "Not in a room",
            "Not in a room",
            "Not in a room",
        ],
        "{rows:?}"
    );
    // A box for each socket and switch, none for a light.
    let boxes: f64 = rows
        .iter()
        .filter(|r| r.1.starts_with("Flush box"))
        .map(|r| r.2)
        .sum();
    assert_eq!(boxes, 4.0, "{rows:?}");
    let count = |item: &str| {
        rows.iter()
            .filter(|r| r.1 == item)
            .map(|r| r.2)
            .sum::<f64>()
    };
    assert_eq!(count("Socket outlet"), 2.0, "{rows:?}");
}

#[test]
fn routed_cable_without_a_size_is_counted_apart() {
    use plan::{cable, route};
    let mut doc = Document::default();
    let breaker = doc
        .transact("Board", |tx| tx.add_device(DeviceTag::product("F1"), ""))
        .expect("breaker")
        .0;
    let (page, _) = page_with(&mut doc, "1", &[]);
    let run = route::Route {
        circuit: breaker.raw(),
        points: vec![(0.0, 0.0), (100.0, 0.0)],
    };
    doc.execute(route::set_routes(page, &[run])).expect("route");
    let runs = route::runs(doc.project());
    let total = runs[&breaker].total_m;
    assert!(total > 0.0);
    assert_eq!(cable::unsized_m(doc.project(), &runs), total);
    let loose = |doc: &Document| {
        plan::materials::list(doc.project())
            .into_iter()
            .filter(|l| l.item == "Cable, size not chosen (estimate)")
            .map(|l| (l.quantity, l.unit))
            .collect::<Vec<_>>()
    };
    assert_eq!(loose(&doc), [(total, "m")]);
    doc.transact("Size", |tx| cable::set_section(tx, breaker, Some(2.5)))
        .expect("size");
    assert_eq!(cable::unsized_m(doc.project(), &runs), 0.0);
    assert!(loose(&doc).is_empty());
}

#[test]
fn only_drawn_cable_without_a_size_counts() {
    use plan::{cable, route};
    let mut doc = Document::default();
    let circuit = doc
        .transact("Board", |tx| tx.add_device(DeviceTag::product("F1"), ""))
        .expect("breaker")
        .0;
    let run = |drawn_m: f64| {
        let run = route::Run {
            circuit,
            drawn_m,
            total_m: 5.0,
            farthest_m: None,
            unreached: 0,
        };
        std::collections::BTreeMap::from([(circuit, run)])
    };
    assert_eq!(cable::unsized_m(doc.project(), &run(0.0)), 0.0);
    assert_eq!(cable::unsized_m(doc.project(), &run(0.5)), 5.0);
    // Half a metre of cable is listed as well.
    let (page, _) = page_with(&mut doc, "1", &[]);
    let short = route::Route {
        circuit: circuit.raw(),
        points: vec![(0.0, 0.0), (10.0, 0.0)],
    };
    doc.execute(route::set_routes(page, &[short]))
        .expect("route");
    let listed: Vec<f64> = plan::materials::list(doc.project())
        .into_iter()
        .filter(|l| l.item.starts_with("Cable"))
        .map(|l| l.quantity)
        .collect();
    assert_eq!(listed, [0.5]);
}

#[test]
fn an_nfpa_point_is_listed_by_its_own_name() {
    let mut doc = Document::default();
    page_with(
        &mut doc,
        "1",
        &[("nfpa/installation/light_ceiling", "E1", 1.0, 1.0)],
    );
    let items: Vec<String> = plan::materials::list(doc.project())
        .into_iter()
        .map(|l| l.item)
        .collect();
    assert_eq!(items.len(), 1);
    assert!(!items[0].contains('/'), "{items:?}");
}

#[test]
fn a_data_outlet_is_set_in_a_flush_box_too() {
    let mut doc = Document::default();
    page_with(&mut doc, "7", &[("data_outlet", "X", 20.0, 20.0)]);
    let boxes: f64 = plan::materials::list(doc.project())
        .into_iter()
        .filter(|l| l.item.starts_with("Flush box"))
        .map(|l| l.quantity)
        .sum();
    assert_eq!(boxes, 1.0);
}

#[test]
fn a_wall_between_two_drawn_rooms_ends_the_zone() {
    // The bath ends at x 44; the shared wall is at x 48; 1 mm is 50 mm.
    let side = |name: &str, from: f64, to: f64| plan::rooms::Room {
        name: name.into(),
        points: vec![(from, 5.0), (to, 5.0), (to, 48.0), (from, 48.0)],
    };
    let rooms = [side("Bath", 5.0, 48.0), side("Bedroom", 48.0, 90.0)];
    let notes = |x: f64, rooms: &[plan::rooms::Room]| {
        let mut doc = Document::default();
        let (page, _) = page_with(&mut doc, "1", &[("socket", "P1", x, 20.0)]);
        let bath = wet::Wet::Tray {
            a: (10.0, 10.0),
            b: (44.0, 25.0),
        };
        doc.execute(wet::set_wet(page, &[bath])).expect("bath");
        doc.execute(plan::rooms::set_rooms(page, rooms))
            .expect("rooms");
        wet::problems(doc.project()).len()
    };
    // 350 mm beside the bath: zone 2 unless a wall is between.
    assert_eq!(notes(51.0, &[]), 1);
    assert_eq!(notes(51.0, &rooms), 0);
    // On the wall itself and on the bathroom's side of it, still zone 2.
    assert_eq!(notes(48.0, &rooms), 1);
    assert_eq!(notes(46.0, &rooms), 1);
    // Outside the bathroom but in no other room: not known to be walled off.
    assert_eq!(notes(51.0, &rooms[..1]), 1);
}

#[test]
fn a_shower_whose_outlet_sits_on_a_wall_keeps_its_own_room() {
    let side = |name: &str, x0: f64, y0: f64, x1: f64, y1: f64| plan::rooms::Room {
        name: name.into(),
        points: vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
    };
    let bath = side("Bath", 40.0, 40.0, 80.0, 80.0);
    let neighbours = [
        side("Right", 80.0, 40.0, 120.0, 80.0),
        side("Below", 40.0, 80.0, 80.0, 120.0),
        side("Left", 0.0, 40.0, 40.0, 80.0),
        side("Above", 40.0, 0.0, 80.0, 40.0),
        side("Corner", 80.0, 80.0, 120.0, 120.0),
    ];
    // The outlet on each wall and in the corner; the socket 8 mm of paper
    // (400 mm) from it, inside the bathroom.
    for (at, socket) in [
        ((80.0, 60.0), (72.0, 60.0)),
        ((60.0, 80.0), (60.0, 72.0)),
        ((40.0, 60.0), (48.0, 60.0)),
        ((60.0, 40.0), (60.0, 48.0)),
        ((80.0, 80.0), (74.0, 74.0)),
    ] {
        let mut doc = Document::default();
        let (page, ids) = page_with(&mut doc, "1", &[("socket", "P1", socket.0, socket.1)]);
        doc.transact("Circuit", |tx| {
            let q = tx.add_device(DeviceTag::product("F1"), "")?;
            let q = Value::Int(i64::try_from(q.raw()).unwrap_or_default());
            tx.set_property(ids[0], plan::KEY_CIRCUIT, Some(q))
        })
        .expect("circuit");
        doc.execute(wet::set_wet(page, &[wet::Wet::Open { at }]))
            .expect("shower");
        let mut rooms = vec![bath.clone()];
        rooms.extend(neighbours.iter().cloned());
        doc.execute(plan::rooms::set_rooms(page, &rooms))
            .expect("rooms");
        let notes: Vec<String> = wet::problems(doc.project())
            .into_iter()
            .map(|n| n.0)
            .collect();
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("P1: no socket outlet in zone 1")),
            "{at:?}: {notes:?}"
        );
        assert!(
            notes.iter().any(|n| n.starts_with("F1: feeds a bathroom")),
            "{at:?}: {notes:?}"
        );
    }
}

#[test]
fn a_socket_on_any_wall_of_a_bathroom_is_in_it() {
    let bath = plan::rooms::Room {
        name: "Bath".into(),
        points: vec![(40.0, 40.0), (160.0, 40.0), (160.0, 160.0), (40.0, 160.0)],
    };
    // Each far outside zone 2.
    for (x, y) in [(160.0, 100.0), (100.0, 160.0), (40.0, 100.0), (100.0, 40.0)] {
        let mut doc = Document::default();
        let (page, ids) = page_with(&mut doc, "1", &[("socket", "P1", x, y)]);
        doc.transact("Circuit", |tx| {
            let q = tx.add_device(DeviceTag::product("F1"), "")?;
            let q = Value::Int(i64::try_from(q.raw()).unwrap_or_default());
            tx.set_property(ids[0], plan::KEY_CIRCUIT, Some(q))
        })
        .expect("circuit");
        let tray = wet::Wet::Tray {
            a: (90.0, 90.0),
            b: (110.0, 110.0),
        };
        doc.execute(wet::set_wet(page, &[tray])).expect("bath");
        doc.execute(plan::rooms::set_rooms(page, std::slice::from_ref(&bath)))
            .expect("rooms");
        let notes: Vec<String> = wet::problems(doc.project())
            .into_iter()
            .map(|n| n.0)
            .collect();
        assert!(
            notes.iter().any(|n| n.starts_with("F1: feeds a bathroom")),
            "{x} {y}: {notes:?}"
        );
        let summary = &plan::rooms::summaries(doc.project())[0];
        assert_eq!(summary.sockets, 1, "{x} {y}");
        let rows = plan::materials::list(doc.project());
        assert!(
            rows.iter().any(|r| r.room.starts_with("Bath")),
            "{x} {y}: {:?}",
            rows.iter().map(|r| &r.room).collect::<Vec<_>>()
        );
    }
}
