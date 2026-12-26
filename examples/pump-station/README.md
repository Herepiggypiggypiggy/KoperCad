# Pump station

Two 2.2 kW pumps on frequency drives for a pressure-boosting station: 25 A incoming switch with a
5G10 supply cable, control supply breaker and 24 V DC power supply, a motor protection breaker, line
contactor and drive per pump, screened motor cables with the screen bonded to PE at both ends, a
pressure transmitter (4 to 20 mA into drive 1, the duty pump follows it) and a dry-run float switch.
The float switch is a break contact: its output is the `LVL` net that releases the pump run relays,
so low level stops both pumps. The emergency stop opens both line contactors. After an emergency stop, a tripped breaker or a lost
supply nothing starts by itself: press reset (S1), then the start button of each pump (S10, S20). A start button that is kept pressed or stuck starts nothing: relay K14 (pump 1) or
K24 (pump 2) comes in only while the button is up, and only then can a press start the pump. Six
pages: supply and 24 V, pump drives, sensors, control, drive fault signals, reset and start.

Built from this spec folder (`kopercad-cli example build examples/pump-station out.kopercad`); the app
builds the same spec from the copy embedded in the program. Find it in the app under Start centre,
example gallery, "Pump station (example)". The walk-through `walkthroughs/level-and-estop.json` runs
in Simulate (reset and start, selector on, low level, emergency stop and its release) and is checked by the example gate.

Parts: contactors, motor protection breakers, run relays, motors and the power supply are catalogue
parts (Siemens, Phoenix Contact); the drives, main switch and lamps are the starter catalogue's generic
articles; the control breaker, emergency stop, selector, transmitter, float switch and the cables are
generic planning articles with their reason in `devices.toml`.

Limits: illustration only. Ratings, cable lengths and the 400 V / 10 kA supply are planning values, the
heat figures are estimates, and the protection and drive settings are not a verified design. The
enclosure is derived from the parts.
