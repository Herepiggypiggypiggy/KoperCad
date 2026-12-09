# Drive and signals (EMC example)

A direct-on-line pump starter (page 1 and 2) plus a drive page (page 3): a 2.2 kW frequency converter
feeding a motor through an unshielded cable and terminal strip X2, a 24 V power supply, a PLC CPU and
an analog input card on the same plate. The layout is a typical bad first draft on purpose, with signal
wires beside the motor output, so the EMC view (View > EMC view, "Open EMC example") has findings to
show and fix.

Built from this spec folder (`kopercad-cli example build examples/emc out.kopercad`); the app builds the
same spec from the copy embedded in the program. Find it in the app under Start centre, example gallery,
"Drive and signals (EMC example)", and in the lesson "EMC net classes". The walk-through
`walkthroughs/start-hold-stop.json` runs the pump starter in Simulate and is checked by the example gate.

Parts: fuses, contactor, overload relay, push buttons, control breaker, motor, the 24 V supply and the
control cable are catalogue parts (Siemens, Phoenix Contact, Lapp). The drive, the PLC CPU, the analog
card and the supply and motor cables are generic planning articles (the starter catalogue has none);
each carries its reason in `devices.toml`.

Open on purpose or for lack of a symbol: the CPU's two Ethernet ports and its fieldbus port have no
cable drawn, the motor cable ends on terminal strip X2 and the sensor wire on X3 without the field
devices behind them, and the analog card is a drawn symbol without a PLC card part, so it has no
address. Check therefore reports two warnings and the wiring gate counts ten open pins; both gates stay
"partial" or "missing" until the example draws a bus, the motor and sensor, and a real card.

Limits: illustration only. The 400 V / 6 kA supply and ratings are planning values; heat figures are
estimates.
