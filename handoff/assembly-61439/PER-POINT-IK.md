# Per-point prospective current down the feeder: where it hooks in

Today the assembly study uses ONE current everywhere: `supply.short_circuit_ka` (project info property), read as `Study::supply_ka` in `crates/novo-checks/src/protection/model.rs` (`Study::read`, field `supply_ka`, line ~232 and ~443). That is an upper bound: cable impedance lowers the current down the feeder.

Hook points (all in `crates/novo-checks/`):

1. `src/assembly/breakers.rs::rows()`: each device row takes `ik_ka: at.or(study.supply_ka)` where `at` is the device property `ik_ka` (typed by the user), and sets `ik_at_supply: at.is_none()`. Per-point computation replaces the `study.supply_ka` fallback with a calculated value at that device (keep a typed `ik_ka` winning, keep `ik_at_supply = false` when calculated, and keep the "(estimate)" label in the message built near line 110).
2. `src/protection/model.rs::Study::report()`: "The fault current at every device is taken as the supply's" (line ~486): the chain analysis (coordination, selectivity, breaking capacity findings `ProtRule::BreakingCapacity`) uses one `ik` for all nodes. Per-point values must feed here too or the two checks will disagree (assembly `analysis::analyse` reads `icu_fail` from this report).
3. `src/assembly/analysis.rs::analyse`: the 10.11 assessment uses `study.supply_ka` for the assembly (that stays the supply value: the busbar system takes the highest current at its incoming end); only the device table needs per-device values.

Data needed per feeder segment: the cable or busbar between a device and its upstream device (length, section, material, conductors in parallel). Sources in the repo: `novo-core` cables and wires (`Study::devices[i].upstream` gives the parent index, `Study::chains()` the paths), wire sizing in `crates/novo-checks/src/calc/` (wire resistance, voltage-drop code from the wire-size lane) and `novo-thermal::wires` (`COPPER_RHO_20C`). The source impedance comes from the supply current: Z_source = c·Un / (sqrt(3)·Ik_supply) (Un from `assembly.un`, else the project supply voltage); add the segment impedances in series (vector sum if R and X are both known, else R only and say so) and take Ik = c·Un / (sqrt(3)·|Z|). Label it an estimate; motor contribution is not in it.

Tests to write: a feeder with a long thin cable gives a lower Ik than the supply and clears an Icu check that the supply value would fail; a typed `ik_ka` still wins; a device with no cable data keeps the supply value and says so.
Where the user finds it: File > Project settings > Assembly (IEC 61439), Short-circuit tab (the device table; the findings say "at the supply" or "at the device"), and the Protection study.
