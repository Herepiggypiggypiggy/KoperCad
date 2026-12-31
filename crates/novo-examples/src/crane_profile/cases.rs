//! The synthetic reference cases of the standard profile, run against the pure rules.

use super::naming::*;
use super::pairing::*;
use super::profile::StandardProfile;
use super::terminals::*;
use toml::Value;

const PROFILE: &str = include_str!("data/neutral-crane-basic.standard.toml");
const CASES: &str = include_str!("data/profile-cases.toml");

fn cases() -> Value {
    Value::Table(CASES.parse::<toml::Table>().unwrap())
}

fn rows(c: &Value, k: &str) -> Vec<Value> {
    c.get(k).unwrap().as_array().unwrap().clone()
}

fn int(v: &Value, k: &str) -> u32 {
    v.get(k).unwrap().as_integer().unwrap() as u32
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).unwrap().as_str().unwrap().to_owned()
}

#[test]
fn device_tags_follow_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let c = &rows(&cases(), "naming")[0];
    let slots: Vec<TagSlot> = c["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| TagSlot {
            letters: text(d, "letters"),
            page: int(d, "page"),
            col: int(d, "col"),
        })
        .collect();
    let got: Vec<String> = device_tags(&slots, &p)
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let want: Vec<String> = c["expected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
}

#[test]
fn unknown_letters_and_columns_give_no_tag() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let slot = |l: &str, col| TagSlot {
        letters: l.into(),
        page: 1,
        col,
    };
    assert_eq!(
        device_tags(&[slot("ZZ", 1), slot("Q", 0), slot("Q", 12)], &p),
        vec![None, None, None]
    );
}

#[test]
fn page_columns_follow_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let c = &rows(&cases(), "naming")[1];
    let xs: Vec<f64> = c["input_x_mm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x.as_float()
                .or_else(|| x.as_integer().map(|i| i as f64))
                .unwrap()
        })
        .collect();
    let want: Vec<u32> = c["expected_col"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_integer().unwrap() as u32)
        .collect();
    let got: Vec<u32> = xs.iter().map(|x| column(*x, &p.frame)).collect();
    assert_eq!(got, want);
}

#[test]
fn cable_numbers_follow_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let c = &rows(&cases(), "cables")[0];
    for (inp, exp) in c["input"]
        .as_array()
        .unwrap()
        .iter()
        .zip(c["expected"].as_array().unwrap())
    {
        let name = cable_name(&text(inp, "cls"), int(inp, "index"), &p).unwrap();
        let loc = location(int(inp, "crane"), int(inp, "unit"), &p).unwrap();
        assert_eq!(name, exp[0].as_str().unwrap());
        assert_eq!(loc, exp[1].as_str().unwrap());
    }
    assert_eq!(cable_name("?", 1, &p), None);
    assert_eq!(cable_name("M", 0, &p), None);
}

fn terminal_case(id: &str) -> Value {
    rows(&cases(), "terminals")
        .into_iter()
        .find(|t| t["id"].as_str() == Some(id))
        .unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn limits_strip_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let t = terminal_case("limits");
    let strip = p.strip(&text(&t["input"], "strip")).unwrap();
    let chosen = strings(&t["input"]["chosen"]);
    let refs: Vec<&str> = chosen.iter().map(String::as_str).collect();
    let motion = text(&t["input"], "motion");
    assert_eq!(
        limits_labels(strip, &motion, &refs),
        strings(&t["expected"])
    );
}

#[test]
fn temperature_strip_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let t = terminal_case("ptc-blocks");
    let inp = &t["input"];
    let strip = p.strip(&text(inp, "strip")).unwrap();
    let labels = motor_template_labels(strip, int(inp, "motors"), &text(inp, "motion"));
    assert_eq!(labels, strings(&t["expected"]));
    let nums: Vec<u32> = (1..=labels.len() as u32).collect();
    let want: Vec<u32> = t["expected_numbers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_integer().unwrap() as u32)
        .collect();
    assert_eq!(nums, want);
}

#[test]
fn feeder_strip_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let t = &terminal_case("feeder-blocks");
    let feeders: Vec<String> = t["input"]["feeders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    let refs: Vec<&str> = feeders.iter().map(String::as_str).collect();
    let alloc = allocate(&feeder_labels(p.strip("-T1").unwrap(), &refs, false));
    let labels: Vec<&str> = alloc.iter().map(|(l, _)| l.as_str()).collect();
    let want: Vec<String> = t["expected_labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(labels, want.iter().map(String::as_str).collect::<Vec<_>>());
    let pos: Vec<Vec<u32>> = alloc.into_iter().map(|(_, p)| p).collect();
    let want_pos: Vec<Vec<u32>> = t["expected_positions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_integer().unwrap() as u32)
                .collect()
        })
        .collect();
    assert_eq!(pos, want_pos);
}

#[test]
fn motor_lead_strip_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let t = &terminal_case("motor-leads");
    let got = per_motor_labels(p.strip("-T2").unwrap(), int(&t["input"], "motors"), false);
    let want: Vec<String> = t["expected_labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
}

#[test]
fn facing_follows_the_cases() {
    for f in rows(&cases(), "facing") {
        let got = facing(int(&f["input"], "crane"));
        let side = |s: Side| if s == Side::Ahead { "ahead" } else { "astern" };
        assert_eq!(side(got.collision), text(&f["expected"], "collision"));
        assert_eq!(side(got.end_limits), text(&f["expected"], "end_limits"));
    }
}

#[test]
fn interruption_pairs_follow_the_case() {
    let c = &rows(&cases(), "interruption")[0];
    let pts: Vec<Point> = c["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| Point {
            name: text(p, "name"),
            page: int(p, "page"),
        })
        .collect();
    let (pairs, left) = pair(&pts);
    let want_pairs: Vec<[usize; 2]> = c["expected_pairs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let r = r.as_array().unwrap();
            [
                r[0].as_integer().unwrap() as usize,
                r[1].as_integer().unwrap() as usize,
            ]
        })
        .collect();
    let want_left: Vec<usize> = c["expected_unpaired"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_integer().unwrap() as usize)
        .collect();
    assert_eq!((pairs, left), (want_pairs, want_left));
}

#[test]
fn each_crane_pairs_its_own_points_before_any_across_cranes() {
    // Two cranes, a radio page each (1, 2) and an E-stop page each (5, 6), the same point on all.
    let pt = |page| Point {
        name: "ES".into(),
        page,
    };
    let pts = vec![pt(1), pt(2), pt(5), pt(6)];
    let crane = [(1, 1), (2, 1), (1, 1), (2, 1)];
    let (pairs, left) = pair_scoped(&pts, &crane);
    assert_eq!(pairs, vec![[0, 2], [1, 3]]);
    assert!(left.is_empty());
    // The plain pairing runs between the cranes, which is the fault this guards against.
    assert_ne!(pair(&pts).0, pairs);
    // A point a crane cannot pair itself stays an end of that crane: pairing it with the other
    // crane's would wire one crane's commands into the other's.
    let two = [(1, 1), (2, 1)];
    let (pairs, left) = pair_scoped(&[pt(1), pt(2)], &two);
    assert_eq!((pairs, left), (vec![], vec![0, 1]));
    // Only the status signals of the tandem link go from crane to crane.
    let link = |page| Point {
        name: "TDM_STATUS_FWD_STOP".into(),
        page,
    };
    let (pairs, left) = pair_scoped(&[link(1), link(2)], &two);
    assert_eq!((pairs, left), (vec![[0, 1]], vec![]));
}

#[test]
fn the_hoist_units_of_one_crane_pair_their_own_points() {
    // Control pages (1, 2) and limits pages (5, 6) of two units: unit 1 pairs 1 with 5, unit 2 pairs 2 with 6.
    let pt = |page| Point {
        name: "CMD".into(),
        page,
    };
    let pts = vec![pt(1), pt(2), pt(5), pt(6)];
    let scope = [(1, 1), (1, 2), (1, 1), (1, 2)];
    assert_eq!(pair_scoped(&pts, &scope).0, vec![[0, 2], [1, 3]]);
}

#[test]
fn a_pair_on_one_page_is_reported() {
    let pts = vec![
        Point {
            name: "=A".into(),
            page: 3,
        },
        Point {
            name: "=A".into(),
            page: 3,
        },
    ];
    let (pairs, _) = pair(&pts);
    assert_eq!(same_page(&pts, &pairs), vec![[0, 1]]);
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

#[test]
fn optional_terminals_follow_their_option() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let brake = terminal_case("motor-leads-brake");
    let got = per_motor_labels(
        p.strip("-T2").unwrap(),
        int(&brake["input"], "motors"),
        flag(&brake["input"], "brake_feed"),
    );
    assert_eq!(got, strings(&brake["expected_labels"]));
    let neutral = terminal_case("feeder-neutral");
    let feeders = strings(&neutral["input"]["feeders"]);
    let refs: Vec<&str> = feeders.iter().map(String::as_str).collect();
    let alloc = feeder_labels(
        p.strip("-T1").unwrap(),
        &refs,
        flag(&neutral["input"], "neutral"),
    );
    let labels: Vec<String> = allocate(&alloc).into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, strings(&neutral["expected_labels"]));
    let dev = terminal_case("device-230v");
    let got = per_motor_labels(p.strip("-T10").unwrap(), 1, flag(&dev["input"], "neutral"));
    assert_eq!(got, strings(&dev["expected_labels"]));
    // Without the option the optional terminals stay out.
    assert!(!per_motor_labels(p.strip("-T10").unwrap(), 1, false).contains(&"N".to_owned()));
}

#[test]
fn tandem_signal_strip_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let t = terminal_case("tandem-signal");
    let signals = strings(&t["input"]["signals"]);
    let refs: Vec<&str> = signals.iter().map(String::as_str).collect();
    assert_eq!(
        signal_labels(p.strip("-T9").unwrap(), &refs),
        strings(&t["expected_labels"])
    );
}

#[test]
fn reel_cable_class_follows_the_case() {
    let p = StandardProfile::parse(PROFILE).unwrap();
    let c = rows(&cases(), "cables")
        .into_iter()
        .find(|c| c["id"].as_str() == Some("reel-cable"))
        .unwrap();
    for (inp, exp) in c["input"]
        .as_array()
        .unwrap()
        .iter()
        .zip(c["expected"].as_array().unwrap())
    {
        assert_eq!(
            cable_name(&text(inp, "cls"), int(inp, "index"), &p).unwrap(),
            exp[0].as_str().unwrap()
        );
        assert_eq!(
            location(int(inp, "crane"), int(inp, "unit"), &p).unwrap(),
            exp[1].as_str().unwrap()
        );
    }
}
