# MCC and switchgear kit: roadmap

Plan: `handoff/kits/mcc-kit-plan.md` on the project mount (threads T1 to T17, decisions in its section 7).
This thread owns T1 (core generator `generate.mcc_lineup`). Later threads are started by the coordinator.

Done: T1 step 1: `novo-examples/src/lineup.rs`, Rust port of `scripts/examples/gen_feeder_plant.py` for one enclosure (DOL and drive feeders); `hall()` reproduces `examples/production-hall-mcc` byte for byte (test `tests/lineup.rs`).
Done (T1 step 2): star-delta feeders, sections (`Lineup.sections`), PLC section, `process_site()` preset byte for byte against `examples/process-site`.
Next (T1): register as host generator `generate.mcc_lineup` with `ParamKind::Rows` columns (name, count, power_kw, starter, control, length_m, heater, spare) once the K0 table field PR is on main; sizing from the core engines (cable sizing, Ik, selectivity) instead of fixed catalogue keys; QA scenario for the table form.
Then: T3 move of the hall into the kit (needs the host kinds), T4 configurator UI.
