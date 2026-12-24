# Protective conductor check and let-through energy

Finding (live simulation thread, PR 3295): the Calculations row "Protective conductor" failed 2.5 mm² PE on the
building kit boards. It used the fault current squared times the 0.1 s bound of a magnetic trip.

Fixed in `novo-checks/src/calc/circuit.rs` (`protective_conductor`):
- trip within 0.1 s and `let_through_i2t` given: S = √(I²t)/k, marked estimate (figure is stated at the device);
- trip within 0.1 s and no figure: the 0.1 s bound can prove a pass, not a fail (status Unknown, says estimate);
- slower trips: unchanged.

No energy-limiting class limits from a standard are used. Maker data sheet values (with a source link) go in the
part's `let_through_i2t`. The two boards belong to the building kit thread.

## Where a figure comes from (follow-up)
`let_through_i2t_source` = `maker` or `estimated` on the device or part (parts: from `sources["let_through_i2t"]`;
Inspector: "Let-through I²t source"). Unset reads "source not stated". The source belongs to the figure: a device's
own value takes the device's source, else the part's. Examples that ship estimates set the flag as `estimated`.
