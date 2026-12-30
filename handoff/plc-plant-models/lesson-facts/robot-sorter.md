# Robot sorter: facts for the lesson writer

Where: Simulate > PLC program > "Training plants…" > tab "Robot sorter" (needs the plant stack, PR 4080).

What it teaches: a step machine (sequence) with timers per step, an analog setpoint (`%QW64`, 0..27648 = 0..1.2 m) and its feedback (`%IW64`), vacuum gripper with a timeout alarm, sorting by a sensor.

Signals
- In: `%IX0.0` arm up, `%IX0.1` arm down, `%IX0.2` part at pick, `%IX0.3` metal sensor (TRUE for metal), `%IX0.4` vacuum switch, `%IX1.0` auto, `%IW64` arm position.
- Out: `%QX0.0` arm down, `%QX0.1` vacuum, `%QX0.2` infeed belt, `%QX0.3` alarm lamp, `%QW64` arm setpoint.
- Operators: Feed part (momentary), Auto, Metal part (selects the kind of the next part).

Numbers (round teaching values, hand-checked in tests)
- Arm 1 m/s, 2 m/s2: 1 m takes 1.5 s. Stroke 0.2 m at 0.5 m/s = 0.4 s. Belt 0.3 m/s.
- Pick at 0.1 m, bin A (plastic) 0.7 m, bin B (metal) 1.1 m, bins +-40 mm, pick +-30 mm.
- Cups hold about 37.7 N; a 0.3 kg part at 2 m/s2 needs 7.1 N, a safety factor of 5.

Faults (Plant a fault): metal sensor dead (metal goes into bin A, counter "Sorted wrong"), arm encoder offset 40 mm (arm stops short, cups miss the part, alarm after 3 s), vacuum switch stuck off (alarm), weak vacuum (alarm).

Sample program latches the alarm until Auto is switched off. Picture, not measurement: no friction, boxes for parts.
