# Motor control centre

A 400 V motor control centre in one cabinet: 63 A incoming switch, a control supply breaker and 24 V DC
power supply, three direct-on-line feeders (feed pump 4 kW, cooling fan 2.2 kW, compressor 4 kW) and one
star-delta feeder (screw compressor 11 kW). Each feeder has its motor protection breaker, contactor,
start and stop buttons and running lamp; the emergency stop drops all control circuits. Five pages:
supply and 24 V, power for the DOL feeders, power for the star-delta feeder, control of the DOL feeders,
control of the star-delta feeder.

Built from this spec folder (`kopercad-cli example build examples/motor-control-centre out.kopercad`);
the app builds the same spec from the copy embedded in the program. Find it in the app under Start
centre, example gallery, "Motor control centre (example)". The walk-through
`walkthroughs/feeders-and-star-delta.json` runs in Simulate (start, hold and stop of a feeder, the
star-to-delta changeover after the timer, emergency stop) and is checked by the example gate.

Cabinet: the enclosure is derived from the parts. Five named cable entries on the bottom wall (`e1`
supply, `e2`..`e4` the motor cables, `e5` the star-delta motor cable) are declared in `cabinet.toml`; their
position is a share along the wall, so they follow the derived plate.

Parts: the 24 V supply, motor protection breakers, contactors for the small feeders, push buttons, the
2.2 kW motor and three of the cables are catalogue parts (Siemens, Phoenix Contact, Lapp). The 63 A switch, the
25 A contactor, the 20 to 25 A protection breaker, the 4 kW and 11 kW motors, the emergency stop, the lamps, the timer
and the supply cable are generic planning articles (the starter catalogue has no article of that rating);
each carries its reason in `devices.toml`.

Limits: illustration only. Ratings, cable lengths and the 400 V / 10 kA supply are planning values. The
heat figures are estimates: the enclosure is the smallest standard size that holds the parts, and the
estimate puts its inside temperature above the 40 C target at 35 C ambient, so a real build needs a
fan or a larger steel enclosure (the heat gate stays "partial" until the example models that). Protection
settings and the star-delta timing are not a verified design.
