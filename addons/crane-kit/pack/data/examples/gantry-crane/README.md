# Gantry crane cabinet

Control cabinet of a single-girder gantry crane: a two-speed hoist (pole-changing motor, spring brake
on a rectifier), a trolley on the girder and long travel on two legs, each leg with its own frequency
drive, line contactor, motor protection and screened motor cable. The two legs take one set of radio
commands (forward, back, fast), so the legs run together; their drives are not electrically coupled
beyond that. A 48 V AC control circuit comes from a 400 / 48 V transformer and a radio receiver (three
blocks) gives a slow and a fast step per motion. The emergency-stop chain and the main key of the radio
sit in the main contactor rung, so a dropped chain drops every motion. End limits stop the fast step
only. Ten pages (the last is control on): supply, hoist power, travel power (leg A, trolley, leg B), hoist control, travel
control, drive commands, wind monitor, rail clamps and cable reel.

What makes it a gantry, against the overhead crane cabinet it grows from:

- Long travel on two legs: `-U21`/`-M21` (leg A) and `-U23`/`-M23` (leg B) with their own `-Q21`/`-Q23`
  and `-K21`/`-K29`; the leg B commands (`-X3`, `U23.FWD`, `U23.REV`, `U23.FAST`) come from the same
  relays as leg A.
- Wind monitor on page 7: the wind switch `-B2` (opens at the wind limit or on a broken cable, so a
  failure also stops the legs) holds the wind relay `-K31`. In a storm it drops both legs and lights
  `-H3`, while the trolley and the hoist keep running so the load can be set down. `-H4` shows the
  monitor healthy.
- Skew switch `-S31` on page 5 sits in the same long travel rung and drops both legs when the legs run
  apart (30 mm, a planning value: an estimate, not a measured or calculated skew).
- Rail clamps `-Y31`/`-Y32` (page 8) are spring applied and released by a 48 V AC coil through the wind
  relay, so a storm or a failed wind monitor closes them; their sensors `-S32`/`-S33` sit in the long
  travel rung and block long travel while a clamp is applied.
- Cable reel `-M41` (page 8): a torque motor behind `-Q41`/`-K41`, switched on with long travel through
  the interruption point `LT_OK`.

Two devices run Cogs (Simulate > Cogs), as in the crane cabinet: the phase monitoring relay `-B1` and the
safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset with `-S1`, lamp `-H2`).
A simulation aid, not a safety function.

Built from this spec folder by the crane kit add-on. Find it in the app after installing the crane kit (File > Add-ons): the example card
"Gantry crane cabinet (example)" in the Start centre, or Ctrl+K "Open example: Gantry crane cabinet". The
walk-through `walkthroughs/radio-drive.json` runs in Simulate and is checked by the example gate. It
covers the radio, both legs, the wind trip, the skew trip, the phase failure and the emergency stop.

Safety: the project carries the crane kit's emergency stop, travel end limit and radio loss functions,
bound to this cabinet's devices (Check > Safety functions; the rest of the set can be added from
Check > Safety functions > From add-on set), plus a wind and skew stop that is not in the set. B10d and
MTTFd values are planning figures, so every level shown is an estimate and no risk assessment stands
behind it.

Control on (page 10): after an emergency stop, a lost supply, a phase failure or a tripped motor breaker the main contactor stays out until the radio main key has been released and pressed again, so a motion button that is still held, or a stuck main key, cannot start the crane by itself. The motor breakers in this chain each need an auxiliary make contact block, which the part list does not pick yet. A functional measure, not part of the rated safety function.

Parts: as in the crane cabinet; the wind switch is a generic article with its reason in `devices.toml`.

Limits: illustration only. Ratings, cable lengths, the 400 V / 10 kA supply and the wind limit are
planning values and the heat figures are estimates; the protection settings are not a verified design.
Not modelled: the rail and its earthing, a festoon, measured leg position and electronic gearing of the two legs (a real gantry of this size needs skew control from the drives or a
PLC). A model of the wiring, not a safety function. The enclosure is derived from the parts.

Rebuild after changing the generator: `python3 addons/crane-kit/tools/gen_gantry_example.py`, then
`kopercad-cli example update-golden gantry-crane`.

The long travel motors (`-M21`, `-M23`) and the trolley motor (`-M22`) carry the travel drive properties and the
radio profile is embedded, so Simulate > Drive run drives them from the drawing (Controller: Main, reset with `-S1`,
then Bridge for the long travel, Trolley for the trolley). A model with generic values, not a measurement.

Safe torque off and trips: two interface relays, `-K17` (safety relay contact 23/24) and `-K18` (contact 33/34), stand for the two
channels of the travel drives (energised means torque allowed), and the phase fault lamp `-H1` is the external fault input
(`trav_ext_fault`) of the three motors. When the cabinet emergency stop `-S0` drops the safety relay, both channels open: the Drive run lists
"Safe torque off", the drives make no torque at once and the brakes close, so the axes run out on the brakes alone. The same press also
drops the main contactor, so the drives running at that moment report the lost mains as a trip too. The discrepancy time is 0.5 s,
estimated (`trav_sto_discrepancy_s`), no norm value. A behavioural model, no performance level or SIL is evaluated.

Safe torque off wiring (page 9): a contact of `-K17` feeds input STO_A and a contact of `-K18` feeds input
STO_B of the three travel drives, from the drive 24 V. The inputs of several drives are looped through from one
contact per channel.
