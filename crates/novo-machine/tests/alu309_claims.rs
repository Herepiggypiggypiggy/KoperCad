//! Claims of the ALU-309 braking resistor lesson (docs/learning/CURRICULUM.md): the DC bus
//! voltage, the regenerated power and the overvoltage trip it quotes from the winch scenarios.

use novo_machine::winch_scenarios::{Params, ScenarioId, run};

fn cycle(resistor: bool, load_kg: f64) -> novo_machine::winch_scenarios::Trace {
    let p = Params {
        braking_resistor: resistor,
        load_kg,
        ..Params::default()
    };
    run(ScenarioId::Cycle, &p).unwrap()
}

fn summary(t: &novo_machine::winch_scenarios::Trace, key: &str) -> String {
    t.summary
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| panic!("no `{key}` in {:?}", t.summary))
}

#[test]
fn alu309_braking_resistor_quotes_the_bus_voltage_the_trip_and_the_power() {
    assert_eq!(Params::default().load_kg, 2500.0);
    assert!(Params::default().braking_resistor);
    assert_eq!(ScenarioId::Cycle.title(), "One winch: lift and lower cycle");
    let with = cycle(true, 2500.0);
    assert_eq!(summary(&with, "Highest DC bus voltage"), "780 V (model)");
    assert!(with.events.iter().all(|e| !e.text.contains("OBV")));
    let without = cycle(false, 2500.0);
    assert_eq!(summary(&without, "Highest DC bus voltage"), "821 V (model)");
    assert!(
        without.events.iter().any(
            |e| e.text == "Fault OBV: DC bus overvoltage (regenerating without enough braking)"
        )
    );
    assert!(without.findings.iter().any(|f| f.text
        == "Lowering this load at rated speed returns about 19.5 kW to the DC bus and there is no braking resistor or regenerative front end: the bus trips on overvoltage."));
    let light = cycle(false, 500.0);
    assert_eq!(summary(&light, "Highest DC bus voltage"), "820 V (model)");
    assert!(
        light
            .findings
            .iter()
            .any(|f| f.text.contains("about 3.9 kW"))
    );
    assert!(light.events.iter().any(|e| e.text.contains("Fault OBV")));
}
