# Conveyor line

Three belts (1.1, 1.1 and 2.2 kW) on direct-on-line starters that start one after the other from the
discharge end: belt 3 at once, belt 2 after 3 s, belt 1 after a further 4 s. Main switch, 24 V control
supply with its power supply, an emergency stop, a line start and stop, a collective motor-protection
relay, three photoelectric sensors that stop a belt when it backs up, indication and a signal to a master
controller. Five pages: supply and 24 V, belt feeders, sensors, control, protection and indication.

Built from this spec folder (`kopercad-cli example build examples/conveyor-line out.kopercad`); the app builds
the same spec from the copy embedded in the program. Find it in the app under Start centre, example gallery,
"Conveyor line (example)". A start button that is kept pressed or stuck starts nothing again after an emergency stop, a tripped breaker or a lost supply: a start release relay (K17) comes in only while the start button is up, and the run relay can only start through it. The walk-through `walkthroughs/held-start-restarts-nothing.json` checks it. The walk-through `walkthroughs/start-sequence.json` runs in Simulate (line start,
belt sequence, a blocked belt 1, emergency stop) and is checked by the example gate.

The sensors are drawn as two-wire switching outputs (a contact), so the simulation can block them. A real
three-wire PNP sensor is a load with a signal pin that the simulation does not switch.

Parts: generic planning articles with their reason in `devices.toml`. The starter catalogue has no 1.1 kW motor,
no 4 to 6.3 A motor protection breaker and no photoelectric sensor, so those stay planning articles; the terminal
blocks are Phoenix Contact UT 2,5 (the heat limit +110 C is the maker's operating range).

Limits: illustration only. Ratings, cable lengths and the 400 V / 10 kA supply are planning values, the heat
figures are estimates, and the protection settings are not a verified design. The enclosure is derived from the
parts.
