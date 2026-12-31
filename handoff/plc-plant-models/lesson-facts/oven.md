# Oven with a thermostat (DemoKind::OvenThermostat, tab "Oven")

## What it does
A 1500 W oven with a heater contactor, a door switch and a temperature probe on an analog input. The sample program switches the heater on below 78 C and off above 82 C (a two-point controller with 2 K hysteresis around 80 C), stops the heater while the door is open and trips an alarm when the probe wire breaks. (The PID oven is a separate tab with the same oven on an analog heater output.)

## I/O list
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| S1 auto | %IX0.0 | in | AUTO switch |
| S2 door open | %IX0.1 | in | door switch |
| B1 temperature | %IW64 | in | 0..200 C as raw counts 0..27648 |
| E1 heater | %QX0.0 | out | heater contactor |
| H1 alarm | %QX0.1 | out | alarm lamp |

## Plant constants
Heat capacity 2250 J/K, heater 1500 W, loss 15 W/K to the room (30 W/K with the door open), room 20 C, transport delay heater to probe 5 s.

## Numbers a lesson can check by hand
- The first-order model: C dT/dt = 1500 - 15 (T - 20). Time constant C/15 = 150 s, final value 20 + 1500/15 = 120 C.
- Cold start 20 C to 78 C: t = 150 ln(100 / 42) = 130 s (plus the 5 s delay).
- Switching cycle at 80 C: heating 78 to 82 C takes 150 ln(42 / 38) = 15.0 s, cooling 82 to 78 C with the heater off takes 150 ln(62 / 58) = 10.0 s. The heater is on 15 s of every 25 s in that ideal band: 60 percent, which is the loss at 80 C, 15 x 60 = 900 W, divided by 1500 W. With the sample program the probe sees the heater 5 s late, so the measured cycle is longer: the heater is on 26.7 s and off 18.0 s, 44.7 s between heater starts (still 60 percent: measured 58.9 percent on over a 300 s run). The measured band is 76.1 to 83.3 C, wider than 78 to 82 because of the probe lag; do not teach 25 s. With probe noise the contactor switched 2706 times in 300 s.
- Raw counts: 80 C = 80/200 x 27648 = 11059; the program compares in counts or scales to degrees (the sample does the scaling).

## Faults
| Fault | Symptom | Good program |
| --- | --- | --- |
| Probe wire broken | the temperature word is below zero (a 0 mA loop is under the live zero): the sample program sets `fault`, the alarm lamp H1 lights and the heater stays off until AUTO is switched off | check for a value below 0 counts before using the temperature |
| Probe noise | the reading jitters by up to 3 degrees: with 2 K hysteresis the thermostat chatters (measured: the contactor switched 2706 times in 300 s, about nine times a second); the learner sees the heater column flicker and the status line "Heater" change | widen the hysteresis, or filter the value, and say why contactors must not chatter |

Also testable without the fault list: the Door open switch (the loss doubles, the temperature falls faster).

## Modelled versus estimated
Modelled: first-order thermal model with a transport delay, probe scaling and live zero. Estimated: all constants are round teaching numbers (an oven this small with a 1500 W heater is plausible, not a datasheet). No thermal gradients, no heater element lag, no sensor lag beyond the 5 s delay.
