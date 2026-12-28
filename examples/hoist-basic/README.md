# Hoist, basic

The small machine example: one hoist and nothing else. A 1.5 kW motor with a spring holding brake lifts a
250 kg hook through a drum and two rope falls. A reversing starter (up and down contactors, mutually
interlocked) runs it, a brake rectifier in the motor terminal box, fed from the motor terminals (so the motor breaker protects it), lifts the brake whenever the motor is energised, an
upper and a lower limit switch cut the matching direction, and an emergency stop opens the control
circuit. A button kept pressed or stuck does not restart the hoist after
an emergency stop, a trip, a limit switch or a lost supply: release relays -K4 and -K5 come in only while
their button is up. 24 V DC control, a laid-out cabinet with heat, drilling and parts list over four pages.

The motor `-M1` carries the hoist data (hook load, drum, falls, gear, brake torque) and the links to its
overload contact `-Q1` and limits `-B1` and `-B2`, so Simulate > Hoist run and
Simulate > Hoist in 3D run the hook from the drawn circuit. There is no travel and no radio: the crane
examples of the Crane kit add those.

Built from this spec folder (`kopercad-cli example build examples/hoist-basic out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Hoist, basic (example)". The walk-through `walkthroughs/up-and-down.json` is checked by
the example gate.

No cogs: nothing in this example asks for an Allow prompt.

Limits: illustration only. Masses, ratios, speeds and the brake torque are planning values, the parts are
generic articles (no maker data except the contactors and push buttons), and the limit switches and the
emergency stop are drawn as examples, not assessed. A model of the wiring and the mechanics for a lesson or
a trial run: not a safety function and not a lifting design (EN 13001 and EN 14492 apply to a real hoist).
