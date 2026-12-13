# Gantry crane cabinet

Control cabinet of a single-girder gantry crane: a two-speed hoist (pole-changing motor, spring brake
on a rectifier), a trolley on the girder and long travel on two legs, each leg with its own frequency
drive, line contactor, motor protection and screened motor cable. The two legs take one set of radio
commands (forward, back, fast), so the legs run together; their drives are not electrically coupled
beyond that. A 48 V AC control circuit comes from a 400 / 48 V transformer and a radio receiver (three
blocks) gives a slow and a fast step per motion. The emergency-stop chain and the main key of the radio
sit in the main contactor rung, so a dropped chain drops every motion. End limits stop the fast step
only. Seven pages: supply, hoist power, travel power (leg A, trolley, leg B), hoist control, travel
control, drive commands, wind monitor.

What makes it a gantry, against the overhead crane cabinet it grows from:

- Long travel on two legs: `-U21`/`-M21` (leg A) and `-U23`/`-M23` (leg B) with their own `-Q21`/`-Q23`
  and `-K21`/`-K29`; the leg B commands (`-X3`, `U23.FWD`, `U23.REV`, `U23.FAST`) come from the same
  relays as leg A.
- Wind monitor on page 7: the wind switch `-B2` (opens at the wind limit or on a broken cable, so a
  failure also stops the legs) holds the wind relay `-K31`. In a storm it drops both legs and lights
  `-H3`, while the trolley and the hoist keep running so the load can be set down. `-H4` shows the
  monitor healthy.
- Skew switch `-S31` on page 5 sits in the same long travel rung and drops both legs when the legs run
  apart.

Two devices run Cogs (Simulate > Cogs), as in the crane cabinet: the phase monitoring relay `-B1` and the
safety relay `-K1` behind the two-channel emergency stop `-S0` (monitored reset with `-S1`, lamp `-H2`).
A simulation aid, not a safety function.

Built from this spec folder by the crane kit add-on. Find it in the app after installing the crane kit (File > Add-ons): the example card
"Gantry crane cabinet (example)" in the Start centre, or Ctrl+K "Open example: Gantry crane cabinet". The
walk-through `walkthroughs/radio-drive.json` runs in Simulate and is checked by the example gate. It
covers the radio, both legs, the wind trip, the skew trip, the phase failure and the emergency stop.

Safety: the crane safety function set of the kit (Check > Safety functions > From add-on set) can be
added to this cabinet and bound to its devices: emergency stop to `-S0`, `-K1` and `-K0`, travel end
limit to `-S21` to `-S24`, hoist limits to `-S11` and `-S12`, radio loss to the radio `-A1`. The
project carries no safety function of its own yet. Wind and skew are not in the set: they protect the
machine, with no risk assessment behind them here.

Parts: as in the crane cabinet; the wind switch is a generic article with its reason in `devices.toml`.

Limits: illustration only. Ratings, cable lengths, the 400 V / 10 kA supply and the wind limit are
planning values and the heat figures are estimates; the protection settings are not a verified design.
Not modelled: rail clamps and storm anchors, a cable reel or festoon, the rail and its earthing, and
electronic gearing of the two legs (a real gantry of this size needs skew control from the drives or a
PLC). A model of the wiring, not a safety function. The enclosure is derived from the parts.

Rebuild after changing the generator: `python3 addons/crane-kit/tools/gen_gantry_example.py`, then
`kopercad-cli example update-golden gantry-crane`.
