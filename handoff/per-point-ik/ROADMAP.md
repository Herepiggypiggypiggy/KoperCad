# Per-point Ik: roadmap
Scope: prospective short-circuit current at each protective device from the supply impedance plus the feeder cables (IEC 60909 low-voltage simplification).
Done: engine `novo-checks/src/protection/feeder.rs` (`Study::points`), hand-calculated tests `tests/feeder_ik.rs`, assembly device table (Ik max, Ik min, basis) and protection report use the same points, QA scenario 61443.
Next (not started): disconnection time / instantaneous pickup check at the device's Ik min; parallel cores and busbar impedance in segments; motor contribution; earth-fault (Ik1 min) with PE data; Ik min column in the PDF sheet; Calculations window use of the same points.
