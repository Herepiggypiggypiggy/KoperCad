# Handoff: motor starting and voltage dip

Branch `claude/project-thread-f1i8nh`. Engine: `crates/novo-checks/src/calc/start.rs` (pure, complex solve of source + feeder + locked-rotor impedance; soft starter and drive are current limits). Reader: `crates/novo-checks/src/motor_start.rs` (keys in its header table). Problem: `ProblemKind::MotorStart` (warning) from `calc_checks::motor_start_dip`. View: `StarterEntry.starting`, drawn in `app/calculations/mod.rs` (`starting`). Tests: unit in start.rs, `crates/novo-checks/tests/motor_start.rs`.

Model versus exact: solve and torque ~ V^2 exact for the inputs; locked-rotor ratios typical unless stated (marked estimate), running load constant current, drive torque 150 % assumed, changeover spike not modelled, source impedance from the weakest supply without c (about 5 %).
Limits: `check.start_dip_pct` (10), `check.start_min_bus_pct` (85, as the transformer pull-in level).
Traps: ProblemKind::ALL length constant; the check judges only motors with a supply stated and a size.

PR 2 (per-branch dip): `motor_start(cx, study, device)` takes the protection `Study` (read once by the caller; `None` without a supply). Paths: `paths()` gives the cumulative hot cable impedance root to each device (most impedance wins when a device has several parents); a branch's shared impedance is the prefix it has in common with the motor's path. The motor's own protective device is skipped, descendants of it are listed (they see the drop across the path to it). Fixture example `motor_start_branches_fixture`, QA 260032/260033.
