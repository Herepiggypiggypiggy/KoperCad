# Hoist, basic

The small machine example: one hoist and nothing else. A 1.5 kW motor with a spring holding brake lifts a
250 kg hook through a drum and two rope falls. A reversing starter (up and down contactors, mutually
interlocked) runs it, a brake contactor and rectifier release the brake whenever a direction is on, an
upper and a lower limit switch cut the matching direction, and an emergency stop opens the control
circuit. 24 V DC control, a laid-out cabinet with heat, drilling and parts list over four pages.

The motor `-M1` carries the hoist data (hook load, drum, falls, gear, brake torque) and the links to its
brake feed `-K3`, overload contact `-Q1` and limits `-B1` and `-B2`, so Simulate > Hoist run and
Simulate > Hoist in 3D run the hook from the drawn circuit. There is no travel and no radio: the crane
examples of the Crane kit add those.

Built from this spec folder (`kopercad-cli example build examples/hoist-basic out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Hoist, basic (example)". The walk-through `walkthroughs/up-and-down.json` is checked by
the example gate.

No cogs: nothing in this example asks for an Allow prompt.

Limits: illustration only. The brake rectifier hangs on the brake contactor without a breaker of its own, to keep the cabinet in the smallest standard box; a real design fuses the brake supply (the crane examples do). Masses, ratios, speeds and the brake torque are planning values, the parts are
generic articles (no maker data except the contactors and push buttons), and the limit switches and the
emergency stop are drawn as examples, not assessed. A model of the wiring and the mechanics for a lesson or
a trial run: not a safety function and not a lifting design (EN 13001 and EN 14492 apply to a real hoist).
