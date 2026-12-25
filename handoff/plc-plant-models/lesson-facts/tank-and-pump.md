# Tank and pump (DemoKind::TankAndPump, tab "Tank and pump")

## What it does
A 1 m2 tank, 2 m high, with a fill pump and a draw-off outlet. Two level switches and a 4-20 mA level transmitter tell the PLC the level. The sample program fills when the level falls below the low switch and stops at the high switch (a latch between two switches); the outlet follows a switch the learner sets.

## I/O list (addresses as the sample program uses them)
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| S1 low level | %IX0.0 | in | TRUE while the level is above 0.4 m |
| S2 high level | %IX0.1 | in | TRUE from 1.6 m |
| S3 auto | %IX0.3 | in | switch the learner sets |
| S4 draw off | %IX0.4 | in | switch the learner sets |
| (level transmitter) | %IW64 | in | 0..2 m as 4-20 mA, raw counts 0..27648 (0 = 4 mA is the empty tank; a cut wire reads 0 mA, below zero after scaling) |
| M1 pump | %QX0.0 | out | fill pump |
| Y1 outlet valve | %QX0.1 | out | draw-off valve |
| H1 alarm | %QX0.2 | out | alarm lamp |

## Normal sequence
Run plant at 1x or 5x. Set Auto. The tank starts empty, so S1 is FALSE: the pump runs until S2 is TRUE. With Draw off on, the outlet empties the tank and the pump starts again when S1 falls.

## Numbers a lesson can check by hand
- Filling with the outlet closed: pump 20 L/s = 0.02 m3/s into 1 m2, so 0.4 m to 1.6 m (1.2 m3) takes 60 s.
- Draining with the pump off: dh/dt = -0.01 sqrt(h), so t = 2 (sqrt(1.6) - sqrt(0.4)) / 0.01 = 126.5 s from the high to the low switch.
- With the pump and the outlet on together the level settles where 0.01 sqrt(h) = 0.02, which is h = 4 m, above the tank: the pump always wins and the tank overflows past the high switch unless the program stops the pump (a lesson on why the high switch must stop the pump, not only the sequence).

## Faults (Plant a fault) and what the learner sees
| Fault | Symptom | What a good program does |
| --- | --- | --- |
| Low level wire broken | S1 reads FALSE (dry) at every level: the sample program keeps `fill` TRUE, the pump runs until S2 | a lesson on why a low switch wired closed-when-OK (fail-safe) matters |
| High level wire broken | S2 never reports full: the pump never stops, the level rises past 1.6 m to the top | a second, independent stop: the level transmitter (`level` above a counts value) |
| Level transmitter wire broken | the analog word reads below zero: the sample program trips `fault` and the alarm lamp H1 turns on, the pump stops | live-zero (4 mA) detection: the 4 mA offset is why a broken wire is distinguishable from an empty tank |

## Modelled versus estimated
Modelled: volume balance (pump flow in, Torricelli-like outlet 0.01 sqrt(h) out), switch levels, the 4-20 mA scaling to 27648 counts, valve and pump delays (small). Estimated and round numbers: pump flow, outlet coefficient, switch positions, no switch hysteresis or bounce. The picture is a teaching scene, not a P&ID.
