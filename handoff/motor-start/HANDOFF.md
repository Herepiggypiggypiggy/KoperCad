# Handoff: motor starting and voltage dip

Branch `claude/project-thread-f1i8nh`. Engine: `crates/novo-checks/src/calc/start.rs` (pure, complex solve of source + feeder + locked-rotor impedance; soft starter and drive are current limits). Reader: `crates/novo-checks/src/motor_start.rs` (keys in its header table). Problem: `ProblemKind::MotorStart` (warning) from `calc_checks::motor_start_dip`. View: `StarterEntry.starting`, drawn in `app/calculations/mod.rs` (`starting`). Tests: unit in start.rs, `crates/novo-checks/tests/motor_start.rs`.

Model versus exact: solve and torque ~ V^2 exact for the inputs; locked-rotor ratios typical unless stated (marked estimate), running load constant current, drive torque 150 % assumed, changeover spike not modelled, source impedance from the weakest supply without c (about 5 %).
Limits: `check.start_dip_pct` (10), `check.start_min_bus_pct` (85, as the transformer pull-in level).
Traps: ProblemKind::ALL length constant; the check judges only motors with a supply stated and a size.
