//! Claims of the ALU-309 motor start window lesson (docs/learning/CURRICULUM.md): the numbers it
//! quotes from Simulate > Motor start on the built-in motor starter, with the window's defaults.

use super::*;

/// The window's run for the example motor with its defaults: 100 % constant torque load,
/// 1 x the motor inertia on top, 6 kA supply.
fn run_for(starter: StarterChoice, load: LoadChoice) -> (Motor, StartResult) {
    let mut doc = crate::backend::new_document("Example").unwrap();
    crate::app::example::build_example(&mut doc).unwrap();
    let project = doc.project();
    let symbol = project
        .symbols()
        .find(|s| novo_sim::is_motor(s))
        .map(|s| s.id)
        .expect("motor symbol");
    let (motor, _) = motor_of(project, &project.netlist(), symbol).expect("motor");
    let z = motor.rated_ll / 3f64.sqrt() / 6_000.0;
    let r = z / 101f64.sqrt();
    let supply = Supply {
        v_ll: motor.rated_ll,
        source: Complex::new(r, 10.0 * r),
    };
    let j = motor_inertia(&motor) * (1.0 + 1.0);
    let result = start(
        &motor,
        supply,
        starter.starter(),
        load_for(load, &motor, 100.0),
        j,
        40.0,
        time_step(SimQuality::Balanced),
    );
    (motor, result)
}

fn up(r: &StartResult) -> String {
    r.start_time
        .map_or_else(|| String::from("not within 40 s"), |t| format!("{t:.1} s"))
}

fn peak(m: &Motor, r: &StartResult) -> String {
    format!(
        "{:.0} A ({:.1} \u{d7} rated {:.1} A)",
        r.peak_line_current,
        r.peak_line_current / m.rated_current(),
        m.rated_current()
    )
}

#[test]
fn alu309_motor_start_sim_quotes_direct_star_delta_and_soft_start() {
    assert_eq!(StarterChoice::Direct.label(), "Direct on line");
    assert_eq!(StarterChoice::StarDelta.label(), "Star-delta");
    assert_eq!(
        StarterChoice::SoftStart.label(),
        "Soft starter (40 % to 100 % in 8 s)"
    );
    assert_eq!(
        LoadChoice::Constant.label(),
        "Constant torque (conveyor, compressor)"
    );
    let (m, d) = run_for(StarterChoice::Direct, LoadChoice::Constant);
    assert_eq!(up(&d), "0.1 s");
    assert_eq!(peak(&m, &d), "32 A (7.0 \u{d7} rated 4.6 A)");
    assert!(!d.stalled);
    let (m, sd) = run_for(StarterChoice::StarDelta, LoadChoice::Constant);
    assert_eq!(up(&sd), "not within 40 s");
    assert!(!sd.stalled);
    assert_eq!(peak(&m, &sd), "11 A (2.3 \u{d7} rated 4.6 A)");
    // The changeover waits for 85 % of the synchronous speed (1500 rpm), the load holds the
    // motor in star below that.
    assert!(sd.final_rpm < 0.85 * 1500.0, "{}", sd.final_rpm);
    // Calculations still estimates a start of 0.4 s at 10 A and the window flags the difference.
    let mut doc = crate::backend::new_document("Example").unwrap();
    crate::app::example::build_example(&mut doc).unwrap();
    let project = doc.project();
    let symbol = project
        .symbols()
        .find(|s| novo_sim::is_motor(s))
        .map(|s| s.id)
        .unwrap();
    let e = crate::app::sim::start_link::estimate_of(project, symbol, StarterChoice::StarDelta)
        .expect("estimate");
    assert_eq!(format!("{:.1} s", e.start_time_s.unwrap()), "0.4 s");
    assert_eq!(format!("{:.0} A", e.peak_a), "10 A");
    assert!(crate::app::sim::start_link::disagree(
        &e,
        sd.start_time,
        sd.stalled,
        sd.peak_line_current
    ));
    let (m, so) = run_for(StarterChoice::SoftStart, LoadChoice::Constant);
    assert_eq!(up(&so), "6.4 s");
    assert_eq!(peak(&m, &so), "16 A (3.5 \u{d7} rated 4.6 A)");
}
