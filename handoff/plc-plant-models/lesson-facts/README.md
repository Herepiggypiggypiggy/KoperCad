# Facts sheets for the lesson writer: training plants

One sheet per plant: what it does, its I/O list, the normal sequence, the plantable faults with what the learner sees, and what is modelled versus estimated. Numbers are checked against the plant tests (`crates/novo-examples/src/plant/`). Where a sheet gives a hand calculation, the plant test or the arithmetic is named.

Where learners find a plant: Simulate > PLC program > "Training plants...", pick the tab, press Run plant. "Run on the drawing's PLC" binds the plant to the drawing's program instead of the sample program. Faults are planted in the section "Plant a fault" (PR 4070 for the faults of the newer plants, PR 4080 for the oven and the tank).

Sheets: `tank-and-pump.md`, `oven.md`, `car-park-barrier.md` (first three, suit learners best), `pick-and-place.md`, `bottle-filler.md`, `neutralisation-tank.md`. Faults for the oven, tank, door, press, filler, car park and lift are in PR 4080.
