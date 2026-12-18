# Factory builder D1 (crane descriptors) handoff

Four `*.module.toml` in addons/crane-kit/pack/data/modules (crane.overhead, crane.gantry, crane.jib, crane.monorail), picked up by scripts/build-crane-kit-addon.sh as kind machine-module. Guard: crates/novo-tests/tests/crane_kit_modules.rs (valid, self_test clean, generator exists, every port has a source, registry offers them, off kit offers nothing).
All numbers are estimates with a source line; the sized values come from the crane project. Ports: supply (power in), estop, remote_select, fault, ready, in_zone (interlock crane_in_zone out), zone (lift-zone out); runway-end attach points except the jib.
Open: variants do not yet change ports; hoist/travel drive ports and a radio bus port wait for D7 (radio profiles) and the PLC lane; scene ids (crane-overhead etc.) must be matched by the M4 3D site scene builder.
