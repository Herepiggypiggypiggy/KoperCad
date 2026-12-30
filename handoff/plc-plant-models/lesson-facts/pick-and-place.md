# Pick and place with pneumatics (DemoKind::PickPlace, tab "Pick and place")

## What it does
A horizontal pneumatic axis carries a vertical pneumatic axis with a vacuum gripper (two cups). Start moves one part from the pick station to the place station: down, vacuum, up, over, down, release, up, home. The operator button "Feed part" puts a part on the pick station.

## I/O list
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| B1 axis at pick | %IX0.0 | in | horizontal axis at the pick station |
| B2 axis at place | %IX0.1 | in | horizontal axis at the place station |
| B3 lift up | %IX0.2 | in | vertical axis up |
| B4 lift down | %IX0.3 | in | vertical axis down |
| B5 vacuum switch | %IX0.4 | in | TRUE when the vacuum is below -0.4 bar |
| B6 part at pick | %IX0.5 | in | part present at the pick station |
| S1 start | %IX1.0 | in | start button |
| Y1 to place / Y2 to pick | %QX0.0 / %QX0.1 | out | horizontal axis, double acting valve |
| Y3 down / Y4 up | %QX0.2 / %QX0.3 | out | vertical axis |
| Y5 vacuum | %QX0.4 | out | vacuum generator on |
| H1 alarm lamp | %QX0.5 | out | alarm |

## Normal sequence
Feed part, then Start. The sample program moves through nine steps; a delivered cycle takes about 2.8 s of plant time. If the vacuum switch does not close within 3 s the program lifts and lights H1.

## Numbers to check by hand
- Cylinder force: bore 25 mm, area 4.909e-4 m2; at 6 bar gauge F = 6e5 x 4.909e-4 x 0.9 efficiency = 265 N (test value 265.07 N).
- Stroke time of the horizontal axis with the plant's acceleration limit and end cushioning: 0.85 s (test, +-0.04 s).
- Vacuum: builds with a time constant of 0.12 s toward -0.6 bar; the switch closes at -0.4 bar after t = -0.12 ln(1 - 0.4/0.6) = 0.13 s; holding force on two cups about 37.7 N, enough when force >= 2 m (g + a) (a safety factor of 2).

## Faults
| Fault | Symptom | Teaching point |
| --- | --- | --- |
| Low air pressure | the supply drops to 0.5 bar (the vertical axis needs about 0.72 bar for its own weight and friction): it cannot come back up, never reaches B3 or B4 | timeouts on every movement step, not only on the vacuum |
| Leaking cup | the cups reach only a fifth of the vacuum, the switch never closes: after 3 s the program lifts and H1 lights; Delivered stays 0 | a vacuum proof before moving; the alarm |
| Vacuum switch stuck off | the switch reads FALSE whatever the cups hold: same symptom as a leaking cup, but the part could have been gripped: the lesson shows why you need to look at both pressure and switch, and why a stuck-off switch is the fail-safe direction here |

## Modelled versus estimated
Modelled: force from pressure and area, friction and mass, gravity on the vertical axis, a limited acceleration and end cushioning, vacuum build-up with leakage, part held only if the grip force exceeds the load. Estimated: efficiency, friction and cup geometry are round teaching numbers; no valve switching delay, no hose volume, no air consumption. The 3D scene is schematic.
