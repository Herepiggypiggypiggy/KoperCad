//! What the lesson alu-305-bus-timing says about the Bus timing section.

use novo_sim::program::bus;

#[test]
fn the_example_bus_lines_behave_as_the_bus_timing_lesson_says() {
    let ui = include_str!("../plc/bus_ui.rs");
    for quoted in ["Example buses", "Bus timing", "MODBUS 19.2", "(estimate)"] {
        assert!(ui.contains(quoted), "{quoted}");
    }
    let text = |speed: &str| {
        format!(
            "BUS \"Meters\" MODBUS {speed}\n    DEVICE \"Energy meter\" IN 16\n    DEVICE \"Flow meter\" IN 4\n"
        )
    };
    let pass = |speed: &str| bus::parse(&text(speed)).unwrap()[0].timing().cycle_us;
    assert!(pass("19.2") > 30_000.0);
    assert!(pass("57.6") > 10_000.0);
    assert!(pass("115.2") < 10_000.0);
    // Twice the speed wins less than half: the reply time of each device stays.
    assert!(pass("230.4") > pass("115.2") / 2.0);
    assert!(pass("230.4") < pass("115.2"));
}
