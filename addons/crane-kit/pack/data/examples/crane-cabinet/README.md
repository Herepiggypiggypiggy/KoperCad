# Overhead crane cabinet

Control cabinet of a 1 t overhead crane on a 24 m runway: a two-speed hoist (pole-changing motor,
spring brake on a rectifier), bridge and crab travel each on a frequency drive with a screened motor
cable, a 48 V AC control circuit from a 400 / 48 V transformer and a radio receiver (three blocks)
with a slow and a fast step per motion. The emergency-stop chain and the main key of the radio sit
in the main contactor rung, so a dropped chain drops every motion. End limits stop the fast step
only. Seven pages: supply, hoist power, travel power, hoist control, travel control, drive commands, control on.

Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` (it drops the main contactor on a lost phase, back after one second of healthy phases, lamp `-H1`) and the safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset with `-S1`, lamp `-H2`). Their contacts gate the main contactor rung through the interruption points `RUN_OK`. The cog files are embedded in the project (`example.toml`, `[properties]`). A simulation aid, not a safety function.

Built from this spec folder (`kopercad-cli example build examples/crane-cabinet out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Overhead crane cabinet (example)". The walk-through `walkthroughs/radio-drive.json`
runs in Simulate (radio on, hoist up, bridge forward, emergency stop) and is checked by the example
gate. The radio controller ships bound to the receiver pins (Controller card, Simulate), all 14 signals, so a press on "Bind by pin names" is not needed. The same cabinet with the machine model is the crane simulation example.

Control on (page 7): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: the 48 V AC contactors, the pole-changing hoist motor, the brake rectifier, the control
transformer, the radio blocks and the limit switches are generic planning articles with a reason in
`devices.toml`; the starter catalogue has no maker data for them yet.

Limits: illustration only. Ratings, cable lengths and the 400 V / 10 kA supply are planning values, the
heat figures are estimates and the protection settings are not a verified design. A model of the
wiring, not a safety function. The enclosure is derived from the parts.
