# PLC cabinet

230 V incoming breaker, a 24 V DC supply with three protected branches (PLC, inputs, outputs), a CPU and three I/O
cards (16 digital inputs, 8 digital outputs, 4 analog inputs) with the field wiring on terminal strips, for a
conveyor and mixer line. Six pages: supply, PLC and cards, operator and machine inputs, outputs, analog inputs.
Every channel is a channel symbol of its card, so the I/O list (address, signal, terminal, spare channels) is read
from the drawing.

Built from this spec folder (`kopercad-cli example build examples/plc-cabinet out.kopercad`); the app builds the same
spec from the copy embedded in the program. Find it in the app under Start centre, example gallery, "PLC cabinet
(example)". Reports, I/O list: the Export centre.

Simulation: `walkthroughs/estop-relay.json` is checked by the example gate. `plc/program.st` is a Structured Text
program for the I/O list (start with seal-in, stop, level-controlled inlet valve, thermistor and air fault with
reset, no-flow fault); open it in Live, PLC program. The test `tests/plc_programs.rs` runs it against the drawing.

Limits: illustration only. Ratings and the 230 V / 6 kA supply are planning values, heat figures are estimates, parts
are generic planning articles with their reason in `devices.toml` (the starter catalogue has no I/O cards that carry a
channel layout), and the program is not a verified process design. The enclosure is derived from the parts.
