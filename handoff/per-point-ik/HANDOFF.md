# Per-point Ik: handoff
Branch claude/project-thread-2ama73 (repo kopercad). Engine: `Study::points()` in `crates/novo-checks/src/protection/feeder.rs`; `Study::report` and `assembly::breakers::rows` both call it, so table and report agree.
How it works: `Study::read` stores per neighbouring pair a `Segment` (cold/hot phase impedance of the wires between the two devices, through contactor poles; hops in series, strongest phase for max, weakest for min) and `typed_ik_ka`. `points()` rebuilds a `calc::network::Network` per chain from `supply_ka` (so the protection window's typed supply moves every device), `supply.min_short_circuit_ka` for the minimum.
Rules: typed device `ik_ka` wins and restarts the feeder below it; a path with no cable data keeps the supply value (origin Supply, "at the supply"); partial gaps listed in `Origin::Calculated.gaps`. Min = phase-to-phase, weakest source, hot conductors; without a stated minimum supply the min is optimistic (the max source is used).
Where: File > Project settings > Assembly (IEC 61439) > Short-circuit tab (Ik max, Ik min, Ik basis); Protection study findings use the device's own current.
Limits: copper only, one core per phase, no busbars/terminals/switch impedance, no motors, no earth-fault loop.
Resume: `cargo test -p novo-checks --test feeder_ik`; QA `scripts/qa.sh` scenario 61443.
