# Plant data and voltage drop: handoff

Branch `claude/project-thread-oyxyzr`, one PR from main (see PROGRESS.md for the number and head).

## State
Engine, checks, cut-list basis, cable proposals, Autopilot DC rule and UI are in; novo-checks, novo-cables, novo-reports and novo-app tests, clippy and fmt were green on this head. No novo-core change: everything is a property.

## Where things are
- `crates/novo-checks/src/plant.rs` (networks, checks, `remote_runs`), tests in `crates/novo-checks/tests/plant.rs`.
- `calc_checks.rs` (`wire_length`, `voltage_drop`), `calc_basis.rs` (`dc_power`).
- `novo-reports/src/lengths.rs` (`Basis::DeviceDistance`), `autopilot.rs` (DC unresolved).
- `novo-cables/src/propose.rs` (`is_remote`).
- `novo-app/src/app/electrical_plant.rs`, `inspector.rs` (`DEVICE_INPUTS`).

## Keys
Project: `plant.networks` (lines `name; volts; hertz|DC; phases`), `plant.earthing`, `plant.zone`, `plant.ip_min`, plus existing `supply.voltage_v`, `machine.frequency_hz`, `machine.phases`. Device: `network`, `distance_m`, `zone`, `ip_required`, `flc_a`, `power_w`. Part: `rated_voltage_v`, `frequency_hz`, `phases`, `ex_marking`, `ip_rating`.

## Traps
- A cable's stated length wins over a device distance; a cable much shorter than the distance is a PlantData warning.
- The part-voltage check only runs against an explicit network or Line potentials with a voltage, and only flags parts rated below the supply.
- Drop figures are a model (planning table, nominal voltage); the window says so.
- Cloud disk: use CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 and one target dir.
