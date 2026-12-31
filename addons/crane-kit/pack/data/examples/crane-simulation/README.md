# Overhead crane simulation

The crane cabinet with its machine model, so the whole crane can be run from the circuit. A virtual
radio (Simulate > Controller) is bound to the pins of the three receiver blocks and presses them; the
drawn relays and contactors answer, the two-speed hoist, the bridge and the crab move, and Simulate >
Hoist in 3D shows the crane. The hoist motor `-M11` carries a hook load and the links to its main
contactor, brake feed, limits and overload contact; the bridge `-M21` and the crab `-M22` carry a
moving mass and their drive inputs, for Simulate > Drive run. The 3D picture uses the `crane3d.*`
project properties. 1 t hoist, 24 m runway, 12 m span.

Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` (it drops the main contactor on a lost phase, back after one second of healthy phases, lamp `-H1`) and the safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset with `-S1`, lamp `-H2`). Their contacts gate the main contactor rung through the interruption points `RUN_OK`. The cog files are embedded in the project (`example.toml`, `[properties]`). A simulation aid, not a safety function.

Built from this spec folder (`kopercad-cli example build examples/crane-simulation out.kopercad`); the
app builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Overhead crane simulation (example)". The walk-through `walkthroughs/radio-drive.json`
(radio on, hoist up, bridge forward, crab back, emergency stop) is checked by the example gate. The
radio and its bindings are an `addon_block` of `example.toml`, the machine data are device properties.

Control on (page 7): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: as in the crane cabinet example; the starter catalogue has no maker data for the 48 V AC
contactors, the pole-changing motor, the brake rectifier or the radio blocks.

Limits: a model of the wiring and the mechanics for a lesson or a trial run, not a safety function.
Masses, gear ratios, speeds and the 400 V / 10 kA supply are planning values. The end limits stop the
fast step only; the slow step is still allowed past them, as on a real two-step crane.
