# Car park barrier (DemoKind::CarPark, tab "Car park barrier")

## What it does
An entrance with a boom barrier. A car drives up on the road, waits at the stop line, and the learner presses Ticket. The program opens the boom, keeps it open while the safety loop under the boom is occupied, and closes it 1 s after the car has gone. A traffic light shows red when the boom is not fully up and green when it is.

## I/O list
| Signal | Address | Direction | Meaning |
| --- | --- | --- | --- |
| B1 arrival loop | %IX0.0 | in | a car is at the stop line (inductive loop) |
| B2 safety loop | %IX0.1 | in | a car is under the boom |
| B3 boom up | %IX0.2 | in | boom at the upper end switch |
| B4 boom down | %IX0.3 | in | boom at the lower end switch |
| S1 ticket | %IX1.0 | in | ticket button (the operator button "Ticket") |
| Y1 boom up | %QX0.0 | out | raise |
| Y2 boom down | %QX0.1 | out | lower |
| H1 red | %QX0.2 | out | red light |
| H2 green | %QX0.3 | out | green light |
Operator buttons in the window: "Car arrives" (puts a car on the road, %IX1.1 is the window's own input, not read by the sample program) and "Ticket" (%IX1.0).

## Normal sequence (sample program, a step machine)
0 wait for Ticket and a car on the arrival loop; 1 raise until B3; 2 open: wait for the car to reach the safety loop (or 20 s idle: close again); 3 car under the boom; 4 car gone, wait 1 s; 5 lower until B4. A car that appears on the safety loop while lowering sends the program back to step 1 (reopen).

## Numbers a lesson can check
- The boom turns 60 degrees per second: 90 degrees takes 1.5 s, so the lamps change 1.5 s after the output.
- Cars accelerate at 1.5 m/s2 to 3 m/s, brake at 3 m/s2; a car is 4.2 m long. A car that has passed the stop line is committed and cannot stop for a closing boom: the plant counts it as "Struck by boom" if the boom comes down on it.
- The window shows the counters: Cars through, Struck by boom, Boom angle, Cars waiting.

## Faults
The fault list has two entries (Safety loop dead and "Arrival loop dead"). "Safety loop dead": the loop reads FALSE; the sample program waits 20 s and then closes, so cars are not struck; a program that is wrong on purpose (the plant test does this), a timer-only program that closes the boom after a fixed time without watching the safety loop strikes cars. Symptom: "Struck by boom" counts up. Teaching point: a safety loop is a safety function, not a convenience, and the lesson should say that real barriers also have a force-limited drive and a light barrier.

## Modelled versus estimated
Modelled: car kinematics (accelerate, brake, committed past the stop line), boom angle with end switches, loops as geometry (a loop is TRUE while any car overlaps its zone). Estimated: all speeds and the idle time; no real barrier is 1.5 s per 90 degrees for a long boom; no detector delay or loop sensitivity. This plant is not a safety function demonstration: the learner's program is a teaching exercise.
