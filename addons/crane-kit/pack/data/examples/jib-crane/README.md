# Jib crane, hoist and slewing

A wall-mounted slewing jib crane that you can run from the circuit: 1 t at 6 m outreach, a two-speed
hoist (pole-changing motor, spring brake on a rectifier) and a slew drive on a frequency drive with a
screened motor cable, about 260 degrees of slewing between two end limits. Control is 48 V AC from a
400 / 48 V transformer; a radio receiver (two blocks) gives a slow and a fast step per motion. The
emergency-stop chain and the main key of the radio sit in the main contactor rung, so a dropped chain
drops every motion. The slew end limits stop the fast step only, as on a real two-step crane.
Seven pages: supply, hoist power, slew power, hoist control, slew control, drive commands, control on.

It is the crane simulation with the travel axes cut down to one: the slew takes the place of the bridge,
and there is no crab. Two devices run Cogs (Simulate > Cogs): the phase monitoring relay `-B1` and the
safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset `-S1`, lamps `-H1`
and `-H2`). Their contacts gate the main contactor rung through the interruption points `RUN_OK`.
A simulation aid, not a safety function.

A virtual radio (Simulate > Controller) is bound to the pins of the two receiver blocks; the drawn relays
and contactors answer, the hoist and the slew move. The hoist motor `-M11` carries a hook load and the
links to its main contactor, brake feed, limits and overload contact.

The slew is modelled in rotational numbers (Inspector, motor `-M21`, "Slew drive"): inertia about the
slew axis 51 400 kg m² (jib 600 kg with its centre at 3 m, hoist and trolley 400 kg at 5 m, the 1 t load at
6 m), slew ring pitch radius 0.9 m, pinion pitch radius 0.09 m, gear 120 from the motor to the pinion,
bearing friction 150 N m, end limits at plus and minus 258 degrees. The engine runs it through its exact
equivalent at the pitch circle of the ring (mass J / R², friction and wind force as torque over R, an
angle as an arc), so the position in Drive run is metres along the ring: divide by 0.9 for radians. The
numbers are checked against a hand calculation in `crates/novo-machine/tests/slew_axis.rs` (inertia on the
motor shaft, friction torque, synchronous ring speed 7.5 degrees per second). They are planning values;
no wind and no rope-induced load swing torque are in the run, the hook swing in the 3D picture is a
pendulum model.

The slew has a spring brake (`-Y21`, 40 N m on the motor shaft) on a rectifier `-G3` behind the contactor
`-K27`; the drive's brake output R2 (a contact of `-U21`, page 5) closes `-K27`, so the brake opens when
the drive runs and applies when it stops (a test shows the jib does not turn without that path). The
hoist motor and the hoist brake reach the jib through the slip ring `-X5` on the slew column: cables
`-W11` and `-W12` up to the ring, `-W13` and `-W14` on the jib. The slew end limits `-S21` and `-S22`
stop the working sector, not the cable: the slip ring allows full turns.

Simulate > Hoist in 3D shows the jib: mast on its foundation, slew ring, jib with counterweight, the
hoist at its outreach, the hook and the load; it turns with the slew axis picked under "Slew driven by"
(set in this example) and the two slew limits stand as flags on the foundation (red clockwise, amber the
other way). The hook leans against the turn (pendulum). Not drawn: the jib's tie rod, the slew drive's
real size, the wall.

Safety: Check > Safety functions > From add-on set offers the crane safety set of this kit
(emergency stop, hoist ultimate limits, brake monitoring, safe torque off, radio loss); its "Travel end limit" function is the one the slew end limits `-S21` and `-S22` stand for.

Built from this spec folder (`kopercad-cli example build addons/crane-kit/pack/data/examples/jib-crane
out.kopercad`); find it in the app under Ctrl+K, "Open example: Jib crane, hoist and slewing (example)",
when the crane kit is installed (File > Add-ons). The walk-through `walkthroughs/radio-drive.json` (radio
on, hoist up, slew both ways, end limit, phase failure, emergency stops) is checked by the example gate.
The spec is generated from the crane simulation by `addons/crane-kit/tools/gen_jib_crane.py`.

Control on (page 7): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: as in the crane cabinet example; the starter catalogue has no maker data for the 48 V AC
contactors, the pole-changing motor, the brake rectifier, the slew drive or the radio blocks.

Limits: a model of the wiring and the mechanics for a lesson or a trial run, not a safety function.
Masses, gear ratios, speeds and the 400 V / 10 kA supply are planning values. The plate is the
smallest standard floor box the fit engine finds for these devices (fill 16 %, a warning, not an error).
