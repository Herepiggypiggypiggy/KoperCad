# Bottle filler (DemoKind::BottleFiller, tab "Bottle filler")

## What it does
Bottles ride a belt to a filler. A stopper cylinder holds the bottle under the nozzle, a solenoid valve fills it, a flow meter on an analog input adds up the volume, the program closes the valve at 500 mL and lets the bottle go. The window counts good bottles, under/over fills and spilled volume.

## I/O list
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| B1 bottle at filler | %IX0.0 | in | photo-eye, TRUE while a bottle blocks it |
| S1 start | %IX0.1 | in | start button |
| S2 stop (NC) | %IX0.2 | in | stop button, TRUE while healthy (pressing opens the contact) |
| F1 flow meter | %IW66 | in | 0..200 mL/s as raw counts 0..27648 |
| M1 belt motor | %QX0.0 | out | belt |
| Y1 stopper | %QX0.1 | out | stopper extended = holds the bottle |
| Y2 fill valve | %QX0.2 | out | fill valve |

## Normal sequence (sample program)
Start runs the belt. A bottle held by the stopper for 0.5 s is filled until the integrated flow reaches 500 mL, the valve closes, the stopper retracts for 1 s and the bottle leaves.

## Numbers to check by hand
- Open valve: 100 mL/s, so 500 mL takes 5.0 s; the flow meter then reads 100/200 x 27648 = 13824 counts.
- Bottle capacity 550 mL; a fill above 550 mL spills the excess (counted). The target 500 mL counts as good within +-5 mL: the program sees 500 mL up to one 10 ms scan late (1 mL) and the solenoid valve then closes over 50 ms (another 2.5 mL at 100 mL/s), so the overrun is about 3.5 mL, so a correct program is good, a program that closes after a fixed 5 s timer is good only while the flow is exactly 100 mL/s.
- The program must integrate flow itself: volume += rate_mL_s x 0.01 s per scan (rate = counts x 200 / 27648).

## Faults
| Fault | Symptom | Teaching point |
| --- | --- | --- |
| Bottle sensor wire broken | the photo-eye reads FALSE at every position: the program never sees the bottle, nothing is filled and the belt keeps the bottle at the stopper | a check that a bottle that was waiting is not there any more is a plausibility check; a timeout alarm |

## Modelled versus estimated
Modelled: belt and stopper geometry (bottles are 0.1 m long, queue behind the stopper), valve flow, volume per bottle by identity, flow meter scaling. Estimated: round numbers for speed (0.3 m/s), flow (100 mL/s), no flow noise, no meter delay, no drips after the valve closes.
