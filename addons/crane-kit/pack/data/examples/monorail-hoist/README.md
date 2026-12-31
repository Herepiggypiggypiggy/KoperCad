# Monorail hoist

Control cabinet of a 2 t wire rope hoist on a monorail beam: a two-speed hoist (pole-changing motor, spring
brake on a rectifier) rides a trolley that travels the 14 m beam on a frequency drive with a screened motor
cable on a festoon. 48 V AC control from a 400 / 48 V transformer and a radio receiver (two blocks) with a slow
and a fast step per motion. The emergency-stop chain and the main key of the radio sit in the main contactor
rung, so a dropped chain drops every motion. End limits stop the fast step only. Seven pages (the last is control on): supply, hoist
power, travel power, hoist control, travel control, drive commands. There is no bridge: the beam is fixed, so
Simulate > Hoist in 3D shows the generic crane with its bridge parked and the trolley as the beam travel.

The emergency stop is built to hold a PL d claim on paper: the two-channel stop `-S0` goes into the safety relay
`-K1` (monitored reset with `-S1`, lamp `-H2`), whose second contact feeds the coil of a second main contactor
`-K2` in series with the main contactor `-K0`; the reset only works while the read-back contacts of both
contactors are closed. The project carries the function "Emergency stop" from the kit's safety set
(Check > Safety functions > From add-on set, "Crane safety functions"), bound to `-S0`, `-K1`, `-K0` and `-K2`:
the window rates PL d, against the PL d the set asks for. The reliability values (B10d 100 000 for the stop
buttons, 1.3 million for the contactors, MTTFd 100 years for the relay) are illustrative starting values to
replace with the maker's data, and the contactors must carry mirror-contact auxiliary blocks for the read-back
claim. Nothing else of the set is added here: Set coverage lists the ten other functions (ultimate limits,
overload, slack rope, travel end limit and so on) as not added yet, which is the to-do list of a real design.

Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` (it drops the main contactor on a lost
phase, back after one second of healthy phases, lamp `-H1`) and the safety relay `-K1`. Their contacts gate the
main contactor rung through the interruption points `RUN_OK`. The cog files are embedded in the project
(`example.toml`, `[properties]`). A simulation aid, not a safety function.

Machine model: the hoist motor `-M11` carries the hoist data (2 t, drum, falls, gear, brake) and the trolley
motor `-M21` the travel data (4.2 t moving mass, gear, wheels, end limits `-S21` and `-S22`), so Simulate > Hoist
run and Simulate > Hoist in 3D run the hook and the trolley from the drawn circuit. The radio is the profile
"Radio, hoist and trolley, 2-step" in the project (Simulate > Controller panel).

Built from this spec folder (`kopercad-cli example build addons/crane-kit/pack/data/examples/monorail-hoist out.kopercad`).
Install the crane kit add-on (File > Add-ons > Available), then find it in the Start centre as "Monorail hoist
(example)" or with Ctrl+K "Open example: monorail hoist". The walk-through `walkthroughs/radio-drive.json`
(radio, hoist and trolley steps, interlocks, emergency stop, phase failure, monitored reset) is checked by the
example gate.

Control on (page 7): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: the contactors, the breakers, the motor protection and the safety relay are real maker articles (see the
crane kit parts); the pole-changing hoist motor, the brake rectifier, the control transformer, the radio blocks,
the limit switches and the drive are generic planning articles with a reason in `devices.toml`.

Limits: illustration only. Ratings, cable lengths, the 400 V / 10 kA supply, masses, speeds and the beam length are
planning values, the heat figures are estimates and the protection settings are not a verified design. A model
of the wiring and the mechanics: not a lifting design (EN 13001, EN 14492 and EN 15011 apply to a real hoist) and
not a certified safety function; the 3 kW travel drive is larger than a 2 t trolley needs, to keep the maker
breaker and contactor data of the kit. The enclosure is derived from the parts.
