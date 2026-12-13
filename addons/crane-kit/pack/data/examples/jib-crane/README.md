# Jib crane, hoist and slewing

A wall-mounted slewing jib crane that you can run from the circuit: 1 t at 6 m outreach, a two-speed
hoist (pole-changing motor, spring brake on a rectifier) and a slew drive on a frequency drive with a
screened motor cable, about 260 degrees of slewing between two end limits. Control is 48 V AC from a
400 / 48 V transformer; a radio receiver (two blocks) gives a slow and a fast step per motion. The
emergency-stop chain and the main key of the radio sit in the main contactor rung, so a dropped chain
drops every motion. The slew end limits stop the fast step only, as on a real two-step crane.
Six pages: supply, hoist power, slew power, hoist control, slew control, drive commands.

It is the crane simulation with the travel axes cut down to one: the slew takes the place of the bridge,
and there is no crab. Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` and the
safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset `-S1`, lamps `-H1`
and `-H2`). Their contacts gate the main contactor rung through the interruption points `RUN_OK`.
A simulation aid, not a safety function.

A virtual radio (Simulate > Controller) is bound to the pins of the two receiver blocks; the drawn relays
and contactors answer, the hoist and the slew move. The hoist motor `-M11` carries a hook load and the
links to its main contactor, brake feed, limits and overload contact. The slew motor `-M21` carries an
equivalent mass at the pitch circle of the slew ring (radius 1.0 m, about 50 t, from the inertia of the
jib and the load at 6 m outreach) and its drive inputs, for Simulate > Drive run: the position in metres
along that circle is the slew angle in radians. The mass, the gear ratio (150) and the end positions
(plus and minus 4.5 m, about 258 degrees) are planning values and an estimate.

Safety: Check > Safety functions > From add-on set offers the crane safety set of this kit
(emergency stop, hoist ultimate limits, brake monitoring, safe torque off, radio loss); its "Travel end limit" function is the one the slew end limits `-S21` and `-S22` stand for.

Built from this spec folder (`kopercad-cli example build addons/crane-kit/pack/data/examples/jib-crane
out.kopercad`); find it in the app under Ctrl+K, "Open example: Jib crane, hoist and slewing (example)",
when the crane kit is installed (File > Add-ons). The walk-through `walkthroughs/radio-drive.json` (radio
on, hoist up, slew both ways, end limit, phase failure, emergency stops) is checked by the example gate.
The spec is generated from the crane simulation by `addons/crane-kit/tools/gen_jib_crane.py`.

Parts: as in the crane cabinet example; the starter catalogue has no maker data for the 48 V AC
contactors, the pole-changing motor, the brake rectifier, the slew drive or the radio blocks.

Limits: a model of the wiring and the mechanics for a lesson or a trial run, not a safety function.
Masses, gear ratios, speeds and the 400 V / 10 kA supply are planning values. The 3D crane picture
shows the hoist only; the slew has no picture yet.
