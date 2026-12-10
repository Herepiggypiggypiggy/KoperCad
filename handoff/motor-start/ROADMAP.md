# Motor starting and voltage dip (power lane A)

Scope: starting methods (direct, star-delta, autotransformer, soft starter, drive) with line current, torque and the voltage dip at the busbar from the supply impedance; checks and a view. Source: `handoff/research/advanced-power-circuits.md` items 3 and 4 (project mount).

Done (PR 1): `novo-checks/src/calc/start.rs` engine, `motor_start.rs` reader, `ProblemKind::MotorStart`, Starting table in Calculations > Motor starters.

Done (PR 2, per-branch dip): `Outcome.voltage_behind`, `motor_start.rs` reads the protection `Study` cable tree and gives every other protective device its voltage while the motor starts (`StartEntry.branches`), a method that leaves a branch under the contactor level fails (`Fault::Branch`), issue text names the branch, Calculations lists the lowest four.

Done (PR 3, spike and start time): `calc/start_time.rs` steps the speed up with a piecewise torque and current curve through the supply solve (start time, stall, rotor slip heat against the locked-rotor withstand time), and `changeover_spike` for the star-delta reclosing; `Fault::Stall/Heat/Spike`; Starting table columns Start time and Rotor heat and a changeover line; inspector rows for motor load inertia and changeover time.

Done (PR 4, macros and interlock): starter macros `Drive with bypass` and `Autotransformer starter` (`novo-parts/src/macros/starter/more.rs`, both set the motor's `start_method`), and the `source_interlock` check.

Next:
- Repeated starts per hour and stator heating; closed-transition star-delta.
- Generator source (lane F); the supply still comes from the project's supply keys.
- Tie the numbers to the motor start simulation (T9, shared panel thread).
