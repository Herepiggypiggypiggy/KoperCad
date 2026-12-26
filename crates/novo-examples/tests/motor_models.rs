//! Every motor of the shipped small machines can be simulated at frequency (PC2-179).

#[test]
fn the_motors_of_the_shipped_machines_fit_a_motor_model() {
    for id in ["roller-door", "conveyor-line", "motor-starter"] {
        let example = novo_examples::registry()
            .into_iter()
            .find(|e| e.id == id)
            .unwrap_or_else(|| panic!("no example {id}"));
        let mut doc = novo_core::Document::new(novo_core::Project::new(id));
        (example.build)(&mut doc).unwrap();
        let project = doc.project();
        let netlist = project.netlist();
        let motors: Vec<_> = project
            .symbols()
            .filter(|s| novo_sim::is_motor(s))
            .collect();
        assert!(!motors.is_empty(), "{id} has no motor");
        for motor in motors {
            if let Err(why) = novo_sim::network::motor_of(project, &netlist, motor.id) {
                panic!("{id}: {why}");
            }
        }
    }
}
