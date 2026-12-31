//! Numbers the conveyor course lessons quote, checked against the example they start from
//! (`addons/conveyor-kit/pack/data/examples/conveyor-line-three-belts`).

fn devices() -> toml::Table {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../addons/conveyor-kit/pack/data/examples/conveyor-line-three-belts/devices.toml",
    );
    std::fs::read_to_string(path).unwrap().parse().unwrap()
}

/// The part of the device with this tag.
fn part_of(all: &toml::Table, tag: &str) -> toml::Table {
    let rows = |key: &str| {
        all[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_table().unwrap())
    };
    let article = rows("device")
        .find(|d| d["tag"].as_str() == Some(tag))
        .unwrap_or_else(|| panic!("no device {tag}"))["article"]
        .as_str()
        .unwrap();
    rows("article")
        .find(|a| a["id"].as_str() == Some(article))
        .unwrap_or_else(|| panic!("no part {article}"))
        .clone()
}

fn prop(part: &toml::Table, key: &str) -> f64 {
    part["props"][key].as_float().unwrap()
}

/// conveyor-motor-feeders: 0.37 kW, 1.0 A, a breaker set from 0.63 to 1 A.
#[test]
fn the_discharge_motor_and_its_breaker_are_what_the_lesson_says() {
    let all = devices();
    let motor = part_of(&all, "=CNV+FLD-M13");
    assert_eq!(prop(&motor, "rated_power_kw"), 0.37);
    assert_eq!(prop(&motor, "rated_current_a"), 1.0);
    let breaker = part_of(&all, "=CNV+CAB-Q13");
    assert!(
        breaker["description"]
            .as_str()
            .unwrap()
            .contains("0.63 to 1 A")
    );
}

/// conveyor-supply-and-24v: the main switch of the three-belt line is 16 A.
#[test]
fn the_main_switch_is_the_16_a_one_the_lesson_predicts() {
    assert_eq!(
        prop(&part_of(&devices(), "=CNV+CAB-Q0"), "rated_current_a"),
        16.0
    );
}
