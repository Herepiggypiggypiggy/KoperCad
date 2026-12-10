# Motor starting and voltage dip (power lane A)

Scope: starting methods (direct, star-delta, autotransformer, soft starter, drive) with line current, torque and the voltage dip at the busbar from the supply impedance; checks and a view. Source: `handoff/research/advanced-power-circuits.md` items 3 and 4 (project mount).

Done (PR 1): `novo-checks/src/calc/start.rs` engine, `motor_start.rs` reader, `ProblemKind::MotorStart`, Starting table in Calculations > Motor starters.

Done (PR 2, per-branch dip): `Outcome.voltage_behind`, `motor_start.rs` reads the protection `Study` cable tree and gives every other protective device its voltage while the motor starts (`StartEntry.branches`), a method that leaves a branch under the contactor level fails (`Fault::Branch`), issue text names the branch, Calculations lists the lowest four.

Next:
- Inspector rows for start_method, locked-rotor ratios, load torque (today set as device properties).
- Star-delta changeover spike (open transition), start time and motor heating, repeated starts.
- Generator source (lane F); the supply still comes from the project's supply keys.
- Tie the numbers to the motor start simulation (T9, shared panel thread).
- Macros: drive with bypass, autotransformer start.
